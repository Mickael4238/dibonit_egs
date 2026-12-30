use d_err_lib::{DErr, FnTransit, ResultExt, RootCause};
use d_utils_lib::d_recurse_lib::RecurseDepth;
use crate::column::{ChildCol, Cid, DColumn};
use crate::table::{DBufTable, Rcapa, Tid};
use crate::buffer::Bsize;
use crate::ModulePass;

#[derive(Debug, FnTransit)]
pub enum Fe {
    PushBoxValueRec,
    PushRowValues,
    PushChildRec,
    ToBytesV,
    ToAsciiBytes,
    ToCharBytes,
    FromSlice,
    PatchChildLink,
}

#[derive(Debug, RootCause)]
pub enum Rc {
    TableNotFound(Tid),
    NotStringColumn(Cid),
    NonAsciiString(String),
    StringTooBig(String, usize),
    BufferTooSmall,
    ColumnNotFound(Cid),
}

pub type Re<T> = Result<T, DErr<Fe, Rc, ModulePass>>;

pub type DTableBox = Box<dyn DBuffTablesTrait>;


pub trait DBuffTablesTrait{
    fn get_children_table(&self, cid: Cid, rid :Rcapa) -> crate::Re<DTableBox>;
    fn get_table_info(&self) -> crate::Re<(Tid, Vec<DColumn>)>;
    fn get_capa(&self) -> Rcapa;
    fn get_val_as_byte_slice(&self, col: &DColumn, rid :Rcapa)-> crate::Re<Vec<u8>>;

    fn push_struct_for_current_table_rec(
        &self,
        rv: &mut Vec<u8>,
        cur_tid: Tid,
        d_table: &mut Vec<DBufTable>,
        rec: &mut RecurseDepth,
        parent_link: Option<(usize, Rcapa, Cid)>,
        row_counters: &mut [Rcapa],
        header_size: Bsize,
    ) -> Re<()> {
        if let Some(mut next_rec) = rec.go_down_rec() {
            let (table_id, cols) = self.get_table_info().pass(Fe::PushBoxValueRec,1,ModulePass::Lib)?;
            let tcapa = self.get_capa();
            let table_index = d_table.iter().position(|table| table.table_id == table_id)
                .ok_or(DErr::RootError(Fe::PushBoxValueRec, 1, Rc::TableNotFound(table_id)))?;
            let row_base = {
                let counter = row_counters.get_mut(table_index)
                    .ok_or(DErr::RootError(Fe::PushBoxValueRec, 2, Rc::TableNotFound(table_id)))?;
                let base = *counter;
                *counter += tcapa;
                base
            };
            if table_id == cur_tid {
                if let Some((parent_tidx, parent_row, cid)) = parent_link {
                    patch_child_link(rv, d_table, header_size, parent_tidx, parent_row, cid, row_base, tcapa)
                        .transit(Fe::PushBoxValueRec, 2)?;
                }
                self.push_struct(rv,d_table,tcapa,&cols).transit(Fe::PushBoxValueRec,3)?;
            }
            self.push_children_struct(
                rv,
                cur_tid,
                d_table,
                tcapa,
                &cols,
                &mut next_rec,
                table_index,
                row_base,
                header_size,
                row_counters,
            ).transit(Fe::PushBoxValueRec,4)
        } else {
            Ok(())
        }
    }

    fn push_struct(&self, rv: &mut Vec<u8>, d_table: &mut Vec<DBufTable>, tcapa : Rcapa, cols :&Vec<DColumn> ) ->Re<()>{
        for rid in 0..tcapa {
            for column in cols {
                if let Some((cid,col_tid,_)) = column.is_child_get_col_info() {
                    if !d_table.iter().any(|table| table.table_id == col_tid) {
                        return Err(DErr::RootError(Fe::PushRowValues,3,Rc::TableNotFound(col_tid)));
                    }
                    let number_of_row_for_child = self.get_children_table(cid, rid)
                        .pass(Fe::PushRowValues,1,ModulePass::Lib)?.get_capa();
                    let mut child_col_slice = [0u8; size_of::<Rcapa>()*2];
                    child_col_slice[size_of::<Rcapa>()..].copy_from_slice(&number_of_row_for_child.to_le_bytes());
                    column.add_slice_to_buffer(&child_col_slice,rv).pass(Fe::PushRowValues,2,ModulePass::Column)?;
                } else {
                    let mut row_slice = self.get_val_as_byte_slice(column, rid)
                        .pass(Fe::PushRowValues,7,ModulePass::Lib)?;
                    rv.append(&mut row_slice);
                }
            }
        }
        Ok(())
    }

    fn push_children_struct(
        &self,
        rv: &mut Vec<u8>,
        cur_tid: Tid,
        d_table: &mut Vec<DBufTable>,
        tcapa: Rcapa,
        cols: &Vec<DColumn>,
        rec: &mut RecurseDepth,
        table_index: usize,
        row_base: Rcapa,
        header_size: Bsize,
        row_counters: &mut [Rcapa],
    ) -> Re<()> {
        for rid in 0..tcapa {
            for column in cols {
                if let Some((cid,_,_)) = column.is_child_get_col_info() {
                    let child_table = self.get_children_table(cid, rid)
                        .pass(Fe::PushChildRec,1,ModulePass::Lib)?;
                    let parent_link = Some((table_index, row_base.saturating_add(rid), cid));
                    child_table.push_struct_for_current_table_rec(
                        rv,
                        cur_tid,
                        d_table,
                        rec,
                        parent_link,
                        row_counters,
                        header_size,
                    ).transit(Fe::PushChildRec,2)?;
                }
            }
        }
        Ok(())
    }
}

fn patch_child_link(
    rv: &mut Vec<u8>,
    d_table: &[DBufTable],
    header_size: Bsize,
    parent_tidx: usize,
    parent_row: Rcapa,
    cid: Cid,
    offset: Rcapa,
    count: Rcapa,
) -> Re<()> {
    let previous_tables = d_table.get(..parent_tidx)
        .ok_or(DErr::RootError(Fe::PatchChildLink, 1, Rc::BufferTooSmall))?;
    let parent_table = d_table.get(parent_tidx)
        .ok_or(DErr::RootError(Fe::PatchChildLink, 2, Rc::BufferTooSmall))?;
    let column_offset = column_offset(&parent_table.columns, cid)?;
    let table_offset = header_size + previous_tables.iter().map(|table| table.calculate_size()).sum::<Bsize>();
    let row_offset = table_offset + parent_table.calculate_header_size()
        + parent_row as Bsize * parent_table.row_size as Bsize;
    let link_offset = row_offset + column_offset;
    let link = rv.get_mut(link_offset..link_offset + 4)
        .ok_or(DErr::RootError(Fe::PatchChildLink, 3, Rc::BufferTooSmall))?;
    link[..2].copy_from_slice(&offset.to_le_bytes());
    link[2..].copy_from_slice(&count.to_le_bytes());
    Ok(())
}

fn column_offset(columns: &[DColumn], cid: Cid) -> Re<Bsize> {
    let mut offset = 0;
    for column in columns {
        if column.cid() == cid {
            return Ok(offset);
        }
        offset += column.size_of_val() as Bsize;
    }
    Err(DErr::RootError(Fe::PatchChildLink, 4, Rc::ColumnNotFound(cid)))
}

pub trait serialize_num{
    /// return a typed variable from a slice, error when the slice is too short
    fn from_slice(slice :  &[u8]) -> Re<Self> where Self: Sized;
    fn to_d_vec(&self) -> Vec<u8>;
}

macro_rules! impl_serialize_num {
    ($t:ty) => {
        impl serialize_num for $t {
            fn from_slice(slice: &[u8]) -> Re<Self> {
                if slice.len() < size_of::<$t>() {
                    Err(DErr::RootError(Fe::FromSlice, 1, Rc::BufferTooSmall))
                } else {
                    let bytes: [u8; size_of::<$t>()] = slice[..size_of::<$t>()].try_into().map_err(|_| DErr::RootError(Fe::FromSlice, 1, Rc::BufferTooSmall))?;
                    Ok(<$t>::from_le_bytes(bytes))
                }
            }
            fn to_d_vec(&self) -> Vec<u8> {
                self.to_le_bytes().to_vec()
            }
        }
    };
}

impl_serialize_num!(u8);
impl_serialize_num!(u16);
impl_serialize_num!(u32);
impl_serialize_num!(u64);
impl_serialize_num!(i8);
impl_serialize_num!(i16);
impl_serialize_num!(i32);
impl_serialize_num!(i64);
impl_serialize_num!(f32);
impl_serialize_num!(f64);
impl_serialize_num!(usize);

impl serialize_num for ChildCol {
    fn from_slice(slice: &[u8]) -> Re<Self> {
        if slice.len() < size_of::<Rcapa>() * 2 {
            Err(DErr::RootError(Fe::FromSlice, 1, Rc::BufferTooSmall))
        } else {
            let pos = Rcapa::from_slice(&slice[0..size_of::<Rcapa>()])?;
            let count = Rcapa::from_slice(&slice[size_of::<Rcapa>()..size_of::<Rcapa>()*2])?;
            Ok((pos, count))
        }
    }
    fn to_d_vec(&self) -> Vec<u8> {
        let mut v = self.0.to_le_bytes().to_vec();
        v.append(&mut self.1.to_le_bytes().to_vec());
        v
    }
}
pub trait serialize_str {
    fn to_ascii_bytes(&self, size: usize) ->  Re<Vec<u8>>;
    fn to_char_bytes(&self, size: usize) ->   Re<Vec<u8>>;
    fn to_bytes_v(&self, col: &DColumn) ->  Re<Vec<u8>>{
        match col {
            DColumn::Char(_, size) => {
                self.to_char_bytes(*size as usize).transit(Fe::ToBytesV,1)
            }
            DColumn::Ascii(_, size) => {
                self.to_ascii_bytes(*size as usize).transit(Fe::ToBytesV,2)
            }
            _ => {  Err(DErr::RootError(Fe::ToBytesV, 3, Rc::NotStringColumn(col.cid())))}
        }
    }
}
impl serialize_str for String{
    fn to_ascii_bytes(&self, size: usize) ->  Re<Vec<u8>> {
        if !self.is_ascii() { Err(DErr::RootError(Fe::ToAsciiBytes, 1, Rc::NonAsciiString(self.clone())))}
        else {self.to_char_bytes(size).transit(Fe::ToAsciiBytes, 2)}
    }
    fn to_char_bytes(&self, size: usize) ->   Re<Vec<u8>>{
        if self.len() > size {  Err(DErr::RootError(Fe::ToCharBytes, 1, Rc::StringTooBig(self.clone(), size)))}
        else{
            let mut bytes = self.as_bytes().iter().copied().collect::<Vec<u8>>();
            bytes.resize(size, 0);
            Ok(bytes)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_serialize_num_u8() {
        let input :u8 = 254;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = u8::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_u16() {
        let input :u16 = 256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = u16::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_u32() {
        let input :u32 = 256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = u32::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_u64() {
        let input :u64 = 256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = u64::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_i8() {
        let input :i8 = -54;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = i8::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_i16() {
        let input :i16 = -256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = i16::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_i32() {
        let input :i32 = -256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = i32::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_i64() {
        let input :i64 = -256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = i64::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_f32() {
        let input :f32 = -256.354;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = f32::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_f64() {
        let input :f64 = -256.354;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = f64::from_slice((&vec[0..])).unwrap();
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_str_ascii() {
        assert_eq!("Hi Toto 9 ! :-)".to_string().to_ascii_bytes(17).unwrap(), vec![72, 105, 32, 84, 111, 116, 111, 32, 57, 32, 33, 32, 58, 45, 41, 0, 0]);

        match "Hi Toto 9 ! :-)".to_string().to_ascii_bytes(14) {
            Ok(_) => { assert_eq!("","Error: expected to fail, but it didn't")}
            Err(e) => {assert_eq!(e.to_string_rec(),"ToAsciiBytes[2]~>ToCharBytes[1]=>StringTooBig(\"Hi Toto 9 ! :-)\", 14)".to_string())}
        }
        match "Hi Toto 9 ! :-)Ƣ".to_string().to_ascii_bytes(30) {
            Ok(_) => { assert_eq!("","Error: expected to fail, but it didn't")}
            Err(e) => {assert_eq!(e.to_string_rec(),"ToAsciiBytes[1]=>NonAsciiString(\"Hi Toto 9 ! :-)Ƣ\")".to_string())}
        }
    }
    #[test]
    fn test_serialize_str_char() {
        assert_eq!("Hi Toto 9 ! :-)Ƣ".to_string().to_char_bytes(17).unwrap(), vec![72, 105, 32, 84, 111, 116, 111, 32, 57, 32, 33, 32, 58, 45, 41, 198, 162]);
        match "Ƣ".to_string().to_char_bytes(1) {
            Ok(_) => { assert_eq!("","Error: expected to fail, but it didn't")}
            Err(e) => {assert_eq!(e.to_string_rec(),"ToCharBytes[1]=>StringTooBig(\"Ƣ\", 1)".to_string())}
        }
    }
}
