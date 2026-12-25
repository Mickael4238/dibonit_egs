pub use d_err_derive::{FnTransit, RootCause,ModulePass};
use std::fmt::{self, Debug, Display, Formatter};
extern crate self as d_err_lib;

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

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Debug,ModulePass)]
    pub enum ModPass {
        A,
        B,
    }
    mod crate_a {
        use crate::tests::crate_b::{FeB, RcB};
        use super::{DErr, FnTransit, ModPass, RootCause};

        type DRes<T> = Result<T, DErr<FeA, RcA,ModPass>>;

        #[derive(Debug,FnTransit)]
        pub enum FeA {
            OpenFile,
            ParseHeader,
        }

        #[derive(Debug,RootCause)]
        pub enum RcA {
            NotFound,
            Corrupted,
        }

        pub fn read_config(fail_at_parse: bool) -> DRes<String>  {
            if fail_at_parse {
                Err(DErr::RootError(FeA::ParseHeader, 2, RcA::Corrupted))
            } else {
                Err(DErr::RootError(FeA::OpenFile, 1, RcA::NotFound))
            }
        }
    }
    mod crate_b {
        use super::{crate_a, ModPass};
        use super::{DErr, FnTransit, ResultExt, RootCause};

        type DRes<T> = Result<T, DErr<FeB, RcB,ModPass>>;

        #[derive(Debug,FnTransit)]
        pub enum FeB {
            LoadSettings,
            BootApp,
        }
        //impl FnTransit for FeB {}

        #[derive(Debug,RootCause)]
        pub enum RcB {
            InvalidState,
        }
        // impl RootCause for RcB {}

        fn load_settings() -> DRes<String> {
            // Propagation inter-crates : DErr<FeA, RcA> -> DErr<FeB, RcB>
            crate_a::read_config(true).pass(FeB::LoadSettings, 10,ModPass::A)
        }

        pub fn boot_app() -> DRes<String> {
            // Propagation intra-crate : DErr<FeB, RcB> -> DErr<FeB, RcB>
            load_settings().transit(FeB::BootApp, 20)?;
            Ok("ready".into())
        }
    }

    #[test]
    fn test_inter_crate_error_chain() {
        let err = crate_b::boot_app().unwrap_err();

        // Vérifie toute la trace : Crate B (20) -> Crate B (10) -> Crate A (2) => Cause
        let expected = "BootApp[20]~>A->LoadSettings[10]/ParseHeader[2]=>Corrupted";
        assert_eq!(err.to_string_rec(), expected);
        assert_eq!(err.to_string(), expected); // Vérifie aussi impl Display
    }

    #[test]
    fn test_std_error_compatibility() {
        fn run_in_main() -> Result<(), Box<dyn std::error::Error>> {
            crate_b::boot_app()?; // Vérifie que '?' fonctionne avec std::error::Error
            Ok(())
        }

        assert!(run_in_main().is_err());
    }
}
