use d_err_lib::{DErr, FnTransit, ResultExt, RootCause};
use d_utils_lib::d_recurse_lib::RecurseDepth;
use crate::serializer::DTableBox;
use crate::table::{DBufTable, Rcapa};
use crate::{RollingVersion, Token, ModulePass};
#[cfg(test)]
use std::fmt;

#[derive(Debug, FnTransit)]
pub enum Fe {
    NewDBuf,
    NewBasic,
    FromBytes,
    BuildTables,
    BuildTablesRec,
    PushTable,
    BuildRowValues,
}

#[derive(Debug, RootCause)]
pub enum Rc {
    BufferTooSmall,
    CapacityExceeded,
}

pub type Re<T> = Result<T, DErr<Fe, Rc, ModulePass>>;

pub type Bsize = usize;   // type of position in buffer, (must contain the maximum buffer length) Within the colum it could be replaced by the ID of the child, the index position of the child in the buffer...
pub type Bpos = Bsize;
pub type Rsize = usize;
pub type Vsize = u8;            // type of rolling versions



pub struct DBufTOTO {
    pub rolling_version: RollingVersion,
    pub d_buf_id: u16,
    pub app_token: Token,
    pub user_token: Token,
    pub tables: Vec<DBufTable>,
    pub raw_values: Vec<u8>,
}
impl DBufTOTO {
    pub fn new(structure :DTableBox,d_buf_id : u16, rolling_version : RollingVersion, app_token :Token, user_token :Token, max_depth: u8 ) -> Re<Self> {
        let mut myself =  DBufTOTO{d_buf_id,rolling_version,app_token,user_token,tables: vec![], raw_values: vec![] };
        myself.build_tables(&structure,max_depth).transit(Fe::NewDBuf,1)?;
        Ok(myself)
    }
    pub fn new_basic(structure : DTableBox,max_depth : u8) -> Re<Self> {
        DBufTOTO::new(structure, 1,RollingVersion::Current, Token::None, Token::None, max_depth).transit(Fe::NewBasic,1)
    }
    pub fn from_bytes(bytes: Vec<u8>) -> Re<DBufTOTO> {
        //todo read th child  headers, create a specific function in the builder? in the table?
        let tables = vec![DBufTable::from_bytes(&bytes).pass(Fe::FromBytes,1,ModulePass::Table)?];
        let table_size = tables[0].calculate_header_size();
        if bytes.len() < table_size { return Err(DErr::RootError(Fe::FromBytes, 2, Rc::BufferTooSmall)); }
        let expected_data_size = tables[0].row_count as usize * tables[0].row_size as usize;
        let actual_data_size = bytes.len() - table_size;
        if actual_data_size < expected_data_size { return Err(DErr::RootError(Fe::FromBytes, 3, Rc::BufferTooSmall)); }
        let  rolling_version = RollingVersion::Current; //todo!()
        Ok(DBufTOTO { d_buf_id: 0, rolling_version ,app_token:Token::None, user_token: Token::None, tables,  raw_values: bytes })
    }
    pub fn build_tables(&mut self, table_in: &DTableBox,max_depth :u8) -> Re<()> {
        self.build_tables_rec(table_in,&mut RecurseDepth::new(max_depth)).transit(Fe::BuildTables,1)?;
        self.set_tables_positions();
        self.build_rowvalues(table_in,max_depth).transit(Fe::BuildTables,2)?;
        Ok(())
    }

    fn build_tables_rec(&mut self, table_in: &DTableBox, rec: &RecurseDepth) -> Re<()> {
        if let Some (next_rec) = rec.go_down_rec() {
            // Use instance method (delegates to static internally, no instance data used)
            let (table_id, columns) = table_in.get_table_info().pass(Fe::BuildTablesRec,1,ModulePass::Lib)?;
            let capa = table_in.get_capa();
            let table: DBufTable = DBufTable::new(table_id, columns,capa,false).pass(Fe::BuildTablesRec,2,ModulePass::Table)?;
            // Collect child column IDs before pushing the table
            let child_column_ids: Vec<_> = table.columns.iter()
                .filter(|c| c.is_child_get_col_info().is_some())
                .map(|c| c.cid())
                .collect();
            self.push_table(table).transit(Fe::BuildTablesRec,3)?;
            // Process children recursively
            for cid in child_column_ids {
                for rid in 0..capa {
                    let child_table = table_in.get_children_table(cid,rid).pass(Fe::BuildTablesRec,4,ModulePass::Lib)?;
                    self.build_tables_rec(&child_table,&next_rec).transit(Fe::BuildTablesRec,5)?;
                }
            }
            Ok(())
        }else{
            Ok(()) //End of recursivity
        }
    }
    fn push_table(&mut self, table: DBufTable)-> Re<()>  {
        match self.tables.iter_mut().find(|t| t.table_id == table.table_id) {
            Some(t) => {
                if t.row_capacity <=  Rcapa::MAX - table.row_capacity  {
                    t.row_capacity += table.row_capacity;
                    Ok(())
                }else{Err(DErr::RootError(Fe::PushTable,1,Rc::CapacityExceeded))}
            },
            None => {
                self.tables.push(table);
                Ok(())
            }
        } // note to the future: if a table is full (a page from the table), we could push a new table to the buffer here...
    }
    fn set_tables_positions(&mut self ) {
        let mut current_table_pos = 0;
        self.tables.iter().for_each(|table| {
            self.tables.iter().for_each(|table| {
                table.set_table_position_for_columns(table.table_id,current_table_pos)
            });
            current_table_pos = current_table_pos + table.calculate_size();
        })
    }

    fn build_rowvalues(&mut self, table_in : &DTableBox ,max_depth : u8) -> Re<()> {
        //let mut raw_values: Vec<u8> = Vec::with_capacity(self.calculate_total_size()); //todo the calculation could be done at build tables?
        self.raw_values = Vec::with_capacity(self.calculate_total_size());

        self.push_header_rowvalues();
        let tables_ids: Vec<_> = self.tables.iter().enumerate().map(|(i, t)| (t.table_id, i)).collect();
        let mut rec = &mut RecurseDepth::new(max_depth);
        for (tid,tidx) in tables_ids {
            println!("BUFFER PUSH TABLE {}.{}",tidx,tid);
            self.tables[tidx].push_header_rowvalues(&mut self.raw_values).pass(Fe::BuildRowValues,1,ModulePass::Table)?;
            table_in.push_struct_for_current_table_rec(&mut self.raw_values,tid,tidx,&mut self.tables,rec.iter_on_same()).pass(Fe::BuildRowValues,2,ModulePass::Serializer)?;
        }
        Ok(())
    }

    fn push_header_rowvalues(&mut self) -> (){
        let start = self.raw_values.len();
        self.raw_values.push(self.rolling_version as u8 | self.app_token.has_token_as_row()| self.user_token.has_token_as_row());
        self.raw_values.extend_from_slice(&self.d_buf_id.to_le_bytes());
        if let Some(t) =  self.app_token.get() {self.raw_values.append(&mut t.clone())}  // todo check clone !!
        if let Some(t) =  self.user_token.get() {self.raw_values.append(&mut t.clone())}
        // for now there is no table info in header, we can only reach the first table (who links others)
        println!("BUFFER HEADER {} PUSHED from {} to {} - Capa : {} - Version : {}",self.d_buf_id,start,self.raw_values.len(),self.raw_values.capacity(),self.rolling_version as u8);
    }
    fn calculate_total_size(&self) -> Bsize {
        self.tables.iter().map(|v| v.calculate_size()).sum::<Bsize>()
            + self.calculate_header_size()
    }
    pub(crate) fn calculate_header_size(&self) -> Bsize {
        let rol_vers_tocken_info_size: Bsize = 1 ;
        let d_buf_id_size: Bsize = 2;
        let tokens_size =( self.app_token.size_of()  +  self.user_token.size_of() )as Bsize;
        // for now there is no table info in header, we can only reach the first table (who links others)
        //let nb_table_size: Bsize = size_of::<Tcapa>();
        rol_vers_tocken_info_size + d_buf_id_size + tokens_size //+ nb_table_size
    }
}
#[cfg(test)]
impl fmt::Display for DBufTOTO {
    #[cfg(test)]
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "BUFFER (id = {},capa = {}, count = {}, rolling version = {:?}, user token = {:?} , app token = {:?} )", self.d_buf_id,self.raw_values.capacity(),self.raw_values.len(), self.rolling_version, self.user_token, self.app_token);
        let mut start_index = self.calculate_header_size();
        for t in &self.tables {
            write!(f, "\r\n+ {}", t)?;
            if f.alternate() { // pretty-print mode on {:#}
                start_index = start_index + t.calculate_header_size();
                write!(f, "- startIndex = {} ", start_index)?;
                for r in 0..t.row_count{
                    write!(f, "\r\n\t{}", r)?;
                    for c in t.columns.iter() {
                        let end_index = start_index + c.size_of_val()as usize;
                        let row_slice = self.raw_values.get(start_index..end_index).ok_or(fmt::Error)?;
                        write!(f, "\t{:?}",c.to_string(row_slice).map_err(|_| fmt::Error)?)?;
                        start_index = end_index;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use d_err_lib::{DErr, ResultExt};
    use d_utils_lib::d_rolling_version::RollingVersion;
    use d_utils_lib::d_token::Token;
    use crate::column::{Cid, DColumn};
    use crate::{Fe, Rc, Re, ModulePass};
    use crate::buffer::{Bsize, DBufTOTO};
    use crate::serializer::{serialize_num, DBuffTablesTrait, DTableBox, serialize_str};
    use crate::table::{Rcapa, Tid};

    enum t {
        A,
    }

    impl DBuffTablesTrait for t {
        fn get_table_info  (&self)-> Re<(Tid,Vec<DColumn>)>{
            Ok((1,
                match self {
                    t::A    => {vec![
                        DColumn::U32(1),
                        DColumn::Char(2,4),
                    ]}
                }))
        }
        fn get_children_table(&self, cid: Cid,rid : Rcapa) -> Re<DTableBox> {
            Err(DErr::RootError(Fe::GetChildrenTable,1, Rc::ColumnNotChild(cid)))
        }
        fn get_capa(&self) -> Rcapa{
            match self {
                t::A    => {1}
            }
        }
        fn get_val_as_byte_slice(&self, col: &DColumn,rid : Rcapa)-> Re<Vec<u8>> { //todo("check col or only id to pass")
            match col.cid() {//to_bytes_v
                //    1 => col.convert_to_bytes_dynamic(&user.id).d_err_map(Fe::GetValAsByteSlice,1),
                1 => Ok(12u32.to_d_vec()),
                2 => Ok("TOTO".to_string().to_bytes_v(col).pass(Fe::GetValAsByteSlice,1,ModulePass::Serializer)?),
                _ => Err(DErr::RootError(Fe::GetValAsByteSlice, 2, Rc::ColumnNotRow(col.cid())))
            }
        }
    }
    #[test]
    fn test_buffer() {
        let a : DTableBox = Box::new(t::A);
        let col1 = a.get_val_as_byte_slice(&DColumn::U32(1), 1).unwrap();
        //let col1val = u32::from(col1);
        let col2 = a.get_val_as_byte_slice(&DColumn::Char(2,4),1).unwrap();
        let mut buffer = DBufTOTO::new(a,0,RollingVersion::Current,Token::None,Token::None,4).unwrap();
        let b_capa = buffer.raw_values.capacity();
        let h_size = buffer.calculate_header_size();
        let th_size = buffer.tables[0].calculate_header_size();
        let row_size =  buffer.tables[0].row_count *  buffer.tables[0].row_size;
        assert_eq!(b_capa, buffer.calculate_total_size());
        assert_eq!(b_capa, h_size+th_size+row_size as Bsize);

        assert_eq!([1, 0, 0], &buffer.raw_values[0..h_size]);
        let cl1fromb=&buffer.raw_values[h_size+th_size..h_size+th_size+4];
        assert_eq!(col1.as_slice(),cl1fromb);
        println!("{:#}",buffer);
    }
}
