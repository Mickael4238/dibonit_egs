use d_err_lib::{DErr, FnTransit, ResultExt, RootCause};
use d_utils_lib::d_recurse_lib::RecurseDepth;
use crate::column::{ChildCol, Cid, DColumn};
use crate::table::{DBufTable, Rcapa, Tid};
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
}

#[derive(Debug, RootCause)]
pub enum Rc {
    TableNotFound(Tid),
    NotStringColumn(Cid),
    NonAsciiString(String),
    StringTooBig(String, usize),
    BufferTooSmall,
}

pub type Re<T> = Result<T, DErr<Fe, Rc, ModulePass>>;

pub type DTableBox = Box<dyn DBuffTablesTrait>;


pub trait DBuffTablesTrait{
    fn get_children_table(&self, cid: Cid, rid :Rcapa) -> crate::Re<DTableBox>;
    fn get_table_info(&self) -> crate::Re<(Tid, Vec<DColumn>)>;
    fn get_capa(&self) -> Rcapa;
    fn get_val_as_byte_slice(&self, col: &DColumn, rid :Rcapa)-> crate::Re<Vec<u8>>;
    fn push_box_value_rec(&self, rv : &mut Vec<u8>, cur_tid: Tid, cur_tidx : usize,d_table : &mut Vec<DBufTable>, rec: &mut RecurseDepth) -> Re<()> {
        if let Some(mut next_rec) = rec.go_down_rec() {
            // todo here I already know the table... why to get it second time? maybe i should save it before in a temp variable?
            let (table_id, cols) = self.get_table_info().pass(Fe::PushBoxValueRec,1,ModulePass::Lib)?;
            let tcapa = self.get_capa();//shoould maybe be get count... as the capa for a table is the sum of all the counts for each childs of the same table
            println!("push_box_value_rec {}[{}] on table[{}]",cur_tid,rec,d_table[cur_tidx]);
            if (table_id == cur_tid){
                d_table[cur_tidx].increment_row_count(tcapa);
                self.push_rowvalues(rv,d_table,tcapa,&cols).transit(Fe::PushBoxValueRec,2)?;
            }
            println!("ON EST SORTIS...");
            // Process children recursively even if the table is not the current one... because a child of a child could be the current table!
            self.push_child_rec(rv,cur_tid,cur_tidx,d_table,tcapa,&cols,&mut next_rec).transit(Fe::PushBoxValueRec,3)
        }else{Ok(())}//End of recursivity
    }
    fn push_rowvalues(&self, rv: &mut Vec<u8>, d_table: &mut Vec<DBufTable>, tcapa : Rcapa, cols :&Vec<DColumn> ) ->Re<()>{
        println!("\tTABLE PUSH  {} ROWS {} COLUMNS]",tcapa,cols.len());
        for rid in 0..tcapa {
            println!("\t\tROW {} PUSH {} COLUMNS]",rid,cols.len());
            for column in cols {
                if let Some((cid,col_tid,_)) = column.is_child_get_col_info() {
                    println!("\t\t\t COL {} is CHILD",cid );
                    if let Some(col_table) = d_table.iter_mut().filter(|t|t.table_id == col_tid).last(){
                        //Getting the DTable of the child to get and increment its row count
                        println!("\t\t\t COL {} is CHILD of {} TABLE",cid ,col_table.table_id);

                        let mut child_col_slice = [0u8; size_of::<Rcapa>()*2];
                        child_col_slice[..size_of::<Rcapa>()].copy_from_slice(&col_table.row_count.to_le_bytes());
                        //todo maybe better way to get the child capa? we should already have it..
                        child_col_slice[size_of::<Rcapa>()..].copy_from_slice(&self.get_children_table(cid, rid).pass(Fe::PushRowValues,1,ModulePass::Lib)?.get_capa().to_le_bytes());


                        column.add_slice_to_buffer(&child_col_slice,rv).pass(Fe::PushRowValues,2,ModulePass::Column)?;
                        /*let child_offset_in_table = col_table.row_count;
                        //todo:there should be a faster way to do this
                        //TODO : hehe we increment for child... but not for US .... so root is not incremented...
                        let number_of_row_for_child = self.get_children_table(column.id(), rid).unwrap().get_capa();
                        println!("\t\t\t COL {} is CHILD has CAPA {}",column.id() ,number_of_row_for_child);
                        col_table.increment_row_count(number_of_row_for_child);
                        println!("{}\t{}\t{}\t{:?}pushing column start offset ",rv.len(), &child_offset_in_table.to_bytes_v().len(),rv.capacity(),&child_offset_in_table.to_bytes_v());
                        rv.extend_from_slice(&child_offset_in_table.to_bytes_v());
                        println!("{}\t{}\t{}\t{:?}pushing column number of child ",rv.len(), &number_of_row_for_child.to_bytes_v().len(),rv.capacity(),&number_of_row_for_child.to_bytes_v());
                        rv.extend_from_slice(&number_of_row_for_child.to_bytes_v());*/
                    }else{
                        return Err(DErr::RootError(Fe::PushRowValues,3,Rc::TableNotFound(col_tid)));
                    }

                } else {
                    println!("{}\t{}\t{}\t{:?}pushing row value - table[{:?}], col[{}] ", rv.len(), self.get_val_as_byte_slice(column, rid).pass(Fe::PushRowValues,4,ModulePass::Lib)?.len(), rv.capacity(), self.get_val_as_byte_slice(column, rid).pass(Fe::PushRowValues,5,ModulePass::Lib)?, self.get_table_info().pass(Fe::PushRowValues,6,ModulePass::Lib)?, column.cid());
                    rv.append(&mut self.get_val_as_byte_slice(column, rid).pass(Fe::PushRowValues,7,ModulePass::Lib)?);
                }
            }
        }
        Ok(())
    }
    fn push_child_rec(&self, rv: &mut Vec<u8>, cur_tid: Tid, cur_tidx : usize, d_table : &mut Vec<DBufTable>,tcapa : Rcapa, cols :&Vec<DColumn> , rec: &mut RecurseDepth)->Re<()>{
        for rid in 0..tcapa {
            for column in cols {
                match column.is_child_get_col_info(){
                    Some((cid,_,_)) => {
                        let child_table = self.get_children_table(cid, rid).pass(Fe::PushChildRec,1,ModulePass::Lib)?;
                        child_table.push_box_value_rec(rv,cur_tid, cur_tidx,d_table,rec).transit(Fe::PushChildRec,2)?
                    }
                    None => {}
                }
            }
        }
        Ok(())
    }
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
