use proc_macro::{Delimiter, Group, TokenStream, TokenTree};

#[proc_macro_derive(DFromDBuff, attributes(dbuf))]
pub fn derive_d_from_dbuff(input: TokenStream) -> TokenStream {
    match expand(input) {
        Ok(output) => match output.parse() {
            Ok(tokens) => tokens,
            Err(_) => compile_error("DFromDBuff could not generate the implementation"),
        },
        Err(message) => compile_error(&message),
    }
}

struct Field {
    name: String,
    ty: String,
    cid: u16,
    child: bool,
}

fn expand(input: TokenStream) -> Result<String, String> {
    let mut trees = input.into_iter();
    let mut name = None;
    let mut body = None;
    while let Some(tree) = trees.next() {
        if !is_ident(&tree, "struct") {
            continue;
        }
        let Some(TokenTree::Ident(ident)) = trees.next() else {
            return Err("DFromDBuff expected a struct name".to_string());
        };
        name = Some(ident.to_string());
        for tree in trees {
            if matches!(&tree, TokenTree::Punct(punct) if punct.as_char() == '<') {
                return Err("DFromDBuff does not support generic structs".to_string());
            }
            if let TokenTree::Group(group) = tree {
                if group.delimiter() == Delimiter::Brace {
                    body = Some(group);
                    break;
                }
                return Err("DFromDBuff only supports structs with named fields".to_string());
            }
        }
        break;
    }
    let name = name.ok_or_else(|| "DFromDBuff can only be derived for structs".to_string())?;
    let body = body.ok_or_else(|| "DFromDBuff could not find the struct body".to_string())?;
    let fields = parse_fields(body.stream())?;
    let fields = fields.iter().map(generate_field).collect::<Result<Vec<_>, _>>()?;
    Ok(format!(
        "impl ::d_buffer_lib::DFromDBuff for {name} {{
            fn from_dbuff_row(buffer: &::d_buffer_lib::DBufTOTO, table_id: ::d_buffer_lib::Tid, row_index: ::d_buffer_lib::Rcapa) -> ::d_buffer_lib::DBufferRe<Self> {{
                Ok(Self {{ {} }}) }}
        }}",
        fields.join(", ")
    ))
}

fn parse_fields(stream: TokenStream) -> Result<Vec<Field>, String> {
    let mut fields = Vec::new();
    for chunk in split_fields(stream) {
        if chunk.is_empty() {
            continue;
        }
        fields.push(parse_field(chunk)?);
    }
    Ok(fields)
}

fn split_fields(stream: TokenStream) -> Vec<TokenStream> {
    let mut chunks = Vec::new();
    let mut current = TokenStream::new();
    let mut angle_depth = 0usize;
    for tree in stream {
        match &tree {
            TokenTree::Punct(punct) if punct.as_char() == '<' => angle_depth += 1,
            TokenTree::Punct(punct) if punct.as_char() == '>' && angle_depth > 0 => angle_depth -= 1,
            TokenTree::Punct(punct) if punct.as_char() == ',' && angle_depth == 0 => {
                chunks.push(current);
                current = TokenStream::new();
                continue;
            }
            _ => {}
        }
        current.extend([tree]);
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

fn parse_field(chunk: TokenStream) -> Result<Field, String> {
    let trees: Vec<TokenTree> = chunk.into_iter().collect();
    let colon = trees.iter().position(|tree| matches!(tree, TokenTree::Punct(punct) if punct.as_char() == ':'))
        .ok_or_else(|| "DFromDBuff only supports named fields".to_string())?;
    let name = trees[..colon].iter().rev().find_map(|tree| match tree {
        TokenTree::Ident(ident) => Some(ident.to_string()),
        _ => None,
    }).ok_or_else(|| "DFromDBuff could not find a field name".to_string())?;
    let ty = trees[colon + 1..].iter().cloned().collect::<TokenStream>().to_string();
    let compact_ty = compact(&ty);
    let child_ty = vec_inner(&compact_ty);
    let mut column = None;
    let mut child = None;
    let mut index = 0;
    while index < colon {
        if matches!(&trees[index], TokenTree::Punct(punct) if punct.as_char() == '#') {
            if let Some(TokenTree::Group(group)) = trees.get(index + 1) {
                if group.delimiter() == Delimiter::Bracket {
                    if let Some((is_child, cid)) = parse_dbuf_attribute(group)? {
                        if is_child {
                            if child.replace(cid).is_some() {
                                return Err(format!("DFromDBuff field {name} has duplicate child attributes"));
                            }
                        } else if column.replace(cid).is_some() {
                            return Err(format!("DFromDBuff field {name} has duplicate column attributes"));
                        }
                    }
                    index += 2;
                    continue;
                }
            }
        }
        index += 1;
    }
    let cid = match (column, child) {
        (Some(cid), None) | (None, Some(cid)) => cid,
        (None, None) => return Err(format!("DFromDBuff field {name} needs #[dbuf(column = id)] or #[dbuf(child = id)]")),
        (Some(_), Some(_)) => return Err(format!("DFromDBuff field {name} cannot have both column and child attributes")),
    };
    if let Some(inner) = child_ty {
        if child.is_none() {
            return Err(format!("DFromDBuff Vec field {name} must use #[dbuf(child = id)]"));
        }
        Ok(Field { name, ty: inner, cid, child: true })
    } else {
        if child.is_some() {
            return Err(format!("DFromDBuff child field {name} must be a Vec<Structure>"));
        }
        validate_scalar(&compact_ty)?;
        Ok(Field { name, ty: compact_ty, cid, child: false })
    }
}

fn parse_dbuf_attribute(group: &Group) -> Result<Option<(bool, u16)>, String> {
    let mut trees = group.stream().into_iter();
    if !trees.next().as_ref().is_some_and(|tree| is_ident(tree, "dbuf")) {
        return Ok(None);
    }
    let Some(TokenTree::Group(arguments)) = trees.next() else {
        return Err("DFromDBuff expected #[dbuf(column = id)] or #[dbuf(child = id)]".to_string());
    };
    if arguments.delimiter() != Delimiter::Parenthesis {
        return Err("DFromDBuff received an invalid dbuf attribute".to_string());
    }
    let arguments: Vec<TokenTree> = arguments.stream().into_iter().collect();
    let Some(TokenTree::Ident(kind)) = arguments.first() else {
        return Err("DFromDBuff expected a column or child attribute".to_string());
    };
    let is_child = match kind.to_string().as_str() {
        "column" => false,
        "child" => true,
        _ => return Err(format!("DFromDBuff does not support dbuf attribute {kind}")),
    };
    if !matches!(arguments.get(1), Some(TokenTree::Punct(punct)) if punct.as_char() == '=') {
        return Err("DFromDBuff expected an equals sign in the dbuf attribute".to_string());
    }
    let Some(TokenTree::Literal(value)) = arguments.get(2) else {
        return Err("DFromDBuff expected an integer column id".to_string());
    };
    if arguments.iter().skip(3).any(|tree| !matches!(tree, TokenTree::Punct(punct) if punct.as_char() == ',')) {
        return Err("DFromDBuff received unexpected tokens in the dbuf attribute".to_string());
    }
    Ok(Some((is_child, parse_id(value)?)))
}

fn parse_id(literal: &proc_macro::Literal) -> Result<u16, String> {
    let raw = literal.to_string().replace('_', "");
    let suffixes = ["u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize"];
    let digits = suffixes.iter().find_map(|suffix| raw.strip_suffix(suffix)).unwrap_or(raw.as_str());
    let (radix, digits) = if let Some(digits) = digits.strip_prefix("0x") {
        (16, digits)
    } else {
        (10, digits)
    };
    u16::from_str_radix(digits, radix).map_err(|_| format!("DFromDBuff invalid column id {raw}"))
}

fn generate_field(field: &Field) -> Result<String, String> {
    let name = &field.name;
    let cid = field.cid;
    if field.child {
        return Ok(format!("{name}: buffer.read_children::<{}>(table_id, row_index, {cid})?", field.ty));
    }
    let compact = compact(&field.ty);
    let short = compact.rsplit("::").next().unwrap_or(compact.as_str());
    let call = match short {
        "String" => format!("buffer.read_string(table_id, row_index, {cid})?"),
        "bool" => format!("buffer.read_bool(table_id, row_index, {cid})?"),
        "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64" | "f32" | "f64" | "usize" => {
            format!("buffer.read_scalar::<{compact}>(table_id, row_index, {cid})?")
        }
        _ => return Err(format!("DFromDBuff does not support scalar type {compact}")),
    };
    Ok(format!("{name}: {call}"))
}

fn validate_scalar(ty: &str) -> Result<(), String> {
    let short = ty.rsplit("::").next().unwrap_or(ty);
    if matches!(short, "String" | "bool" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64" | "f32" | "f64" | "usize") {
        Ok(())
    } else {
        Err(format!("DFromDBuff does not support scalar type {ty}"))
    }
}

fn vec_inner(ty: &str) -> Option<String> {
    for prefix in ["Vec<", "std::vec::Vec<", "alloc::vec::Vec<"] {
        if let Some(inner) = ty.strip_prefix(prefix).and_then(|value| value.strip_suffix('>')) {
            if !inner.is_empty() {
                return Some(inner.to_string());
            }
        }
    }
    None
}

fn compact(ty: &str) -> String {
    ty.chars().filter(|character| !character.is_whitespace()).collect()
}

fn is_ident(tree: &TokenTree, expected: &str) -> bool {
    matches!(tree, TokenTree::Ident(ident) if ident.to_string() == expected)
}

fn compile_error(message: &str) -> TokenStream {
    let message = message.replace('\\', "\\\\").replace('"', "\\\"");
    match format!("compile_error!(\"{message}\");").parse() {
        Ok(tokens) => tokens,
        Err(_) => TokenStream::new(),
    }
}
