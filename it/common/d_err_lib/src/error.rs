
use std::fmt::{self, Debug, Display, Formatter};


pub trait RootCause: Debug + Send + Sync + 'static {}

pub trait FnTransit: Debug + Send + Sync + 'static {}
pub trait ModulePass: Debug + Send + Sync + 'static {}

pub trait DErrNode: Debug + Display + Send + Sync + 'static {
    fn to_string_rec(&self) -> String;
}

#[derive(Debug)]
pub enum DErr<FT: FnTransit, RC: RootCause,MP :ModulePass> {
    /// root cause error (source function enum, id within source function, error enum)
    RootError(FT, i8, RC),
    /// transit error, on same module (transit function enum, id within source function, child DErr)
    TransitError(FT, i8, Box<DErr<FT, RC, MP>>),
    /// pass error, to parent module (transit function enum, id within source function, child DErr)
    PassError(FT, i8, Box<dyn DErrNode>,MP),
}

impl<FT: FnTransit, RC: RootCause, MP : ModulePass> DErr<FT, RC, MP> {
    pub fn to_string_rec(&self) -> String {
        match self {
            Self::RootError(f, id, e) =>{
                format!("{:?}[{}]=>{:?}", f, id, e)
            },
            Self::TransitError(f, id, e) => {
                format!("{:?}[{}]~>{}", f, id, e.to_string_rec())
            },
            Self::PassError(f, id, cause,mp) => {
                format!("{:?}->{:?}[{}]/{}", mp,f, id, cause.to_string_rec())
            }
        }
    }
    pub fn transit(
        self,
        ft: FT,
        id: i8,
    ) -> DErr<FT, RC, MP> {
        DErr::<FT, RC, MP>::TransitError(ft, id, Box::new(self))
    }

    pub fn pass<NextFT: FnTransit, NextRC: RootCause>(
        self,
        ft: NextFT,
        id: i8,
        mp: MP,
    ) -> DErr<NextFT, NextRC, MP> {
        DErr::<NextFT, NextRC, MP>::PassError(ft, id, Box::new(self),mp)
    }
}

impl<FT: FnTransit, RC: RootCause,MP : ModulePass> DErrNode for DErr<FT, RC, MP> {
    fn to_string_rec(&self) -> String {
        self.to_string_rec()
    }
}

impl<FT: FnTransit, RC: RootCause,MP : ModulePass> Display for DErr<FT, RC, MP> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string_rec())
    }
}

impl<FT: FnTransit, RC: RootCause,MP : ModulePass> std::error::Error for DErr<FT, RC,MP> {}

pub trait ResultExt<T, FT: FnTransit, RC: RootCause, MP : ModulePass> {
    fn pass<NextFT: FnTransit, NextRC: RootCause>(
        self,
        ft: NextFT,
        id: i8,
        mp: MP,
    ) -> Result<T, DErr<NextFT, NextRC, MP>>;
    fn transit(
        self,
        ft: FT,
        id: i8,
    ) -> Result<T, DErr<FT, RC, MP>>;
}

impl<T, FT: FnTransit, RC: RootCause, MP : ModulePass> ResultExt<T, FT, RC, MP> for Result<T, DErr<FT, RC, MP>> {
    fn pass<NextFT: FnTransit, NextRC: RootCause>(
        self,
        ft: NextFT,
        id: i8,
        mp: MP,
    ) -> Result<T, DErr<NextFT, NextRC, MP>> {
        self.map_err(|e| e.pass(ft, id,mp))
    }
    fn transit(
        self,
        ft: FT,
        id: i8,
    ) -> Result<T, DErr<FT, RC, MP>>{
        self.map_err(|e| e.transit(ft, id))
    }
}
