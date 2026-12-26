use proc_macro::TokenStream;

#[proc_macro_derive(FnTransit)]
pub fn derive_fn_transit(input: TokenStream) -> TokenStream {
    let src = input.to_string();
    let name = extract_type_name(&src);
    format!("impl ::d_err_lib::FnTransit for {name} {{}}")
        .parse()
        .unwrap()
}

#[proc_macro_derive(RootCause)]
pub fn derive_root_cause(input: TokenStream) -> TokenStream {
    let src = input.to_string();
    let name = extract_type_name(&src);
    format!("impl ::d_err_lib::RootCause for {name} {{}}")
        .parse()
        .unwrap()
}
#[proc_macro_derive(ModulePass)]
pub fn derive_module_pass(input: TokenStream) -> TokenStream {
    let src = input.to_string();
    let name = extract_type_name(&src);
    format!("impl ::d_err_lib::ModulePass for {name} {{}}")
        .parse()
        .unwrap()
}

fn extract_type_name(src: &str) -> String {
    let mut tokens = src.split_whitespace();
    while let Some(tok) = tokens.next() {
        if tok == "enum" || tok == "struct" {
            return tokens
                .next()
                .unwrap()
                .trim_end_matches(['{', '<', '('])
                .to_string();
        }
    }
    panic!("FnTransit/RootCause ne peut être dérivé que sur un enum ou une struct");
}
