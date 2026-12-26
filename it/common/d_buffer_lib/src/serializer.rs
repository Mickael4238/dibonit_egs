use crate::*;
use std::any::Any;
use d_err_lib::{DErr, DErrMap};
use crate::{DColumn, Fe, Rc, Re};
use crate::buffer::{Bpos, Bsize};
use crate::column::{ChildCol, Cid, Csize};
use crate::table::{DBufTable, Rcapa, Tid};
pub type DTableBox = Box<dyn DBuffTablesTrait>;


pub trait DBuffTablesTrait{
    fn get_children_table(&self, cid: Cid, rid :Rcapa) -> Re<DTableBox>;
    fn get_table_info(&self) -> Re<(Tid, Vec<DColumn>)>;
    fn get_capa(&self) -> Rcapa;
    fn get_val_as_byte_slice(&self, col: &DColumn, rid :Rcapa)-> Re<Vec<u8>>;
    fn push_box_value_rec(&self, rv : &mut Vec<u8>, cur_tid: Tid, cur_tidx : usize,d_table : &mut Vec<DBufTable>, rec: &mut RecurseDepth) -> Re<()> {
        if let Some(mut next_rec) = rec.go_down_rec() {
            // todo here I already know the table... why to get it second time? maybe i should save it before in a temp variable?
            let (table_id, cols) = self.get_table_info().d_err_map(Fe::BuildHeaders,1)?;
            let tcapa = self.get_capa();//shoould maybe be get count... as the capa for a table is the sum of all the counts for each childs of the same table
            println!("push_box_value_rec {}[{}] on table[{}]",cur_tid,rec,d_table[cur_tidx]);
            if rec.is_first_call() {d_table[cur_tidx].increment_row_count(tcapa);}
            if (table_id == cur_tid){ self.push_rowvalues(rv,d_table,tcapa,&cols).d_err_map(Fe::BuildHeaders,1)?;}
            println!("ON EST SORTIS...");
            // Process children recursively even if the table is not the current one... because a child of a child could be the current table!
            self.push_child_rec(rv,cur_tid,cur_tidx,d_table,tcapa,&cols,&mut next_rec).d_err_map(Fe::BuildHeaders,1)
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
                        child_col_slice[size_of::<Rcapa>()..].copy_from_slice(&self.get_children_table(cid, rid).unwrap().get_capa().to_le_bytes());


                        column.add_slice_to_buffer(&child_col_slice,rv);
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
                        return Err(DErr::RootError(Fe::MaxDepthExceeded,1,Rc::CapacityExceeded));
                    }

                } else {
                    println!("{}\t{}\t{}\t{:?}pushing row value - table[{:?}], col[{}] ", rv.len(), self.get_val_as_byte_slice(column, rid)?.len(), rv.capacity(), self.get_val_as_byte_slice(column, rid)?, self.get_table_info()?, column.cid());
                    let mut slice :&[u8];
                    rv.append(&mut self.get_val_as_byte_slice(column, rid)?);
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
                        let child_table = self.get_children_table(cid, rid).d_err_map(Fe::BuildHeaders, 1)?;
                        child_table.push_box_value_rec(rv,cur_tid, cur_tidx,d_table,rec)?
                    }
                    None => {}
                }
            }
        }
        Ok(())
    }
}
pub trait serialize_num{
    /// return a typed variable from a slice, panic when the slice is too short
    fn from_slice(slice :  &[u8]) -> Self;
    fn to_d_vec(&self) -> Vec<u8>;
}
impl serialize_num for u8{
    fn from_slice(slice :  &[u8]) ->u8{
        slice[0]
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for u16{
    fn from_slice(slice :  &[u8]) ->u16{
        let bytes_array: [u8; size_of::<u16>()] = slice[0..size_of::<u16>()].try_into().unwrap();
        u16::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for u32{
    fn from_slice(slice :  &[u8]) ->u32{
        let bytes_array: [u8; size_of::<u32>()] = slice[0..size_of::<u32>()].try_into().unwrap();
        u32::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for u64{
    fn from_slice(slice :  &[u8]) ->u64{
        let bytes_array: [u8; size_of::<u64>()] = slice[0..size_of::<u64>()].try_into().unwrap();
        u64::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for i8{
    fn from_slice(slice :  &[u8]) ->i8{
        let bytes_array: [u8; size_of::<i8>()] = slice[0..size_of::<i8>()].try_into().unwrap();
        i8::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for i16{
    fn from_slice(slice :  &[u8]) ->i16{
        let bytes_array: [u8; size_of::<i16>()] = slice[0..size_of::<i16>()].try_into().unwrap();
        i16::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for i32{
    fn from_slice(slice :  &[u8]) ->i32{
        let bytes_array: [u8; size_of::<i32>()] = slice[0..size_of::<i32>()].try_into().unwrap();
        i32::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for i64{
    fn from_slice(slice :  &[u8]) ->i64{
        let bytes_array: [u8; size_of::<i64>()] = slice[0..size_of::<f64>()].try_into().unwrap();
        i64::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for f32{
    fn from_slice(slice :  &[u8]) ->f32{
        let bytes_array: [u8; size_of::<f32>()] = slice[0..size_of::<f32>()].try_into().unwrap();
        f32::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for f64{
    fn from_slice(slice :  &[u8]) ->f64{
        let bytes_array: [u8; size_of::<f64>()] = slice[0..size_of::<f64>()].try_into().unwrap();
        f64::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self)  ->  Vec<u8>{
        self.to_le_bytes().to_vec()
    }
}
impl serialize_num for usize {
    fn from_slice(slice: &[u8]) -> usize {
        let bytes_array: [u8; size_of::<usize>()] = slice[0..size_of::<usize>()].try_into().unwrap();
        usize::from_le_bytes(bytes_array)
    }
    fn to_d_vec(&self) -> Vec<u8> {
        self.to_le_bytes().to_vec()
    }
}

impl serialize_num for ChildCol {
    fn from_slice(slice: &[u8]) -> ChildCol {
        let pos  = Rcapa::from_slice(&slice[0..size_of::<Rcapa>()]);
        let count= Rcapa::from_slice(&slice[size_of::<Rcapa>()..size_of::<Rcapa>()*2]);
        (pos, count)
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
                self.to_char_bytes(*size as usize)
            }
            DColumn::Ascii(_, size) => {
                self.to_ascii_bytes(*size as usize)
            }
            _ => {  Err(DErr::RootError(Fe::GetChildrenTable, 1, Rc::ColumnNotRow(col.cid())))}
        }
    }
}
impl serialize_str for String{
    fn to_ascii_bytes(&self, size: usize) ->  Re<Vec<u8>> {
        if !self.is_ascii() { Err(DErr::RootError(Fe::ToAsciiBytes, 1, Rc::NonAsciiString(self.clone())))}
        else {self.to_char_bytes(size).d_err_map(Fe::ToAsciiBytes, 1)}
    }
    fn to_char_bytes(&self, size: usize) ->   Re<Vec<u8>>{
        if self.len() > size {  Err(DErr::RootError(Fe::ToCharBytes, 1, Rc::StringTooBig(self.clone(), size)))}
        else{
            let mut bytes = self.as_bytes().iter().copied().collect::<Vec<u8>>();
            bytes.resize(size, 255);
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
        let result  = u8::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_u16() {
        let input :u16 = 256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = u16::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_u32() {
        let input :u32 = 256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = u32::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_u64() {
        let input :u64 = 256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = u64::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_i8() {
        let input :i8 = -54;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = i8::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_i16() {
        let input :i16 = -256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = i16::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_i32() {
        let input :i32 = -256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = i32::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_i64() {
        let input :i64 = -256;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = i64::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_f32() {
        let input :f32 = -256.354;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = f32::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_num_f64() {
        let input :f64 = -256.354;
        let mut  vec = vec![];
        vec.append(& mut input.to_d_vec());
        vec.push(55);
        let result  = f64::from_slice((&vec[0..]));
        assert_eq!(input,result);
    }
    #[test]
    fn test_serialize_str_ascii() {
        assert_eq!("Hi Toto 9 ! :-)".to_string().to_ascii_bytes(17).unwrap(), vec![72, 105, 32, 84, 111, 116, 111, 32, 57, 32, 33, 32, 58, 45, 41, 0, 0]);

        match "Hi Toto 9 ! :-)".to_string().to_ascii_bytes(14) {
            Ok(_) => { assert_eq!("","Error: expected to fail, but it didn't")}
            Err(e) => {assert_eq!(e.to_string_chain(),"ToAsciiBytes[1]/ToCharBytes[1]=>StringTooBig(\"Hi Toto 9 ! :-)\", 14)".to_string())}
        }
        match "Hi Toto 9 ! :-)Ƣ".to_string().to_ascii_bytes(30) {
            Ok(_) => { assert_eq!("","Error: expected to fail, but it didn't")}
            Err(e) => {assert_eq!(e.to_string_chain(),"ToAsciiBytes[1]=>NonAsciiString(\"Hi Toto 9 ! :-)Ƣ\")".to_string())}
        }
    }
    #[test]
    fn test_serialize_str_char() {
        assert_eq!("Hi Toto 9 ! :-)Ƣ".to_string().to_char_bytes(17).unwrap(), vec![72, 105, 32, 84, 111, 116, 111, 32, 57, 32, 33, 32, 58, 45, 41, 198, 162]);
        match "Ƣ".to_string().to_char_bytes(1) {
            Ok(_) => { assert_eq!("","Error: expected to fail, but it didn't")}
            Err(e) => {assert_eq!(e.to_string_chain(),"ToCharBytes[1]=>StringTooBig(\"Ƣ\", 1)".to_string())}
        }
    }
}
