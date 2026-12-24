pub use d_err_derive::{FnTransit, RootCause};
use std::fmt::{self, Debug, Display};
extern crate self as d_err_lib;

pub trait RootCause: Debug + Send + Sync + 'static {}
pub trait FnTransit: Debug + Send + Sync + 'static {}

pub trait DErrNode: Debug + Display + Send + Sync + 'static {
    fn to_string_rec(&self) -> String;
}

#[derive(Debug)]
pub enum DErr<FT: FnTransit, RC: RootCause> {
    RootError(FT, i8, RC),
    // 👇 DOIT être Box<dyn DErrNode>, et NON Box<DErr<FT, RC>> !
    PassError(FT, i8, Box<dyn DErrNode>),
}

impl<FT: FnTransit, RC: RootCause> DErr<FT, RC> {
    pub fn to_string_rec(&self) -> String {
        match self {
            Self::RootError(f, id, e) => format!("{:?}[{}]=>{:?}", f, id, e),
            Self::PassError(f, id, cause) => {
                format!("{:?}[{}]/{}", f, id, cause.to_string_rec())
            }
        }
    }

    pub fn wrap<NextFT: FnTransit, NextRC: RootCause>(
        self,
        ft: NextFT,
        id: i8,
    ) -> DErr<NextFT, NextRC> {
        DErr::<NextFT, NextRC>::PassError(ft, id, Box::new(self))
    }
}

impl<FT: FnTransit, RC: RootCause> DErrNode for DErr<FT, RC> {
    fn to_string_rec(&self) -> String {
        self.to_string_rec()
    }
}

impl<FT: FnTransit, RC: RootCause> Display for DErr<FT, RC> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string_rec())
    }
}

impl<FT: FnTransit, RC: RootCause> std::error::Error for DErr<FT, RC> {}

pub trait ResultExt<T, FT: FnTransit, RC: RootCause> {
    fn pass<NextFT: FnTransit, NextRC: RootCause>(
        self,
        ft: NextFT,
        id: i8,
    ) -> Result<T, DErr<NextFT, NextRC>>;
}

impl<T, FT: FnTransit, RC: RootCause> ResultExt<T, FT, RC> for Result<T, DErr<FT, RC>> {
    fn pass<NextFT: FnTransit, NextRC: RootCause>(
        self,
        ft: NextFT,
        id: i8,
    ) -> Result<T, DErr<NextFT, NextRC>> {
        self.map_err(|e| e.wrap(ft, id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- Simulation de la Crate A (ex: accès données / fichier) ---
    mod crate_a {
        use super::{DErr, FnTransit, RootCause};


        #[derive(Debug)]
        pub enum FeA {
            OpenFile,
            ParseHeader,
        }
        impl FnTransit for FeA {}

        #[derive(Debug)]
        pub enum RcA {
            NotFound,
            Corrupted,
        }
        impl RootCause for RcA {}

        pub fn read_config(fail_at_parse: bool) -> Result<String, DErr<FeA, RcA>> {
            if fail_at_parse {
                Err(DErr::RootError(FeA::ParseHeader, 2, RcA::Corrupted))
            } else {
                Err(DErr::RootError(FeA::OpenFile, 1, RcA::NotFound))
            }
        }
    }

    // --- Simulation de la Crate B (ex: logique métier qui appelle Crate A) ---
    mod crate_b {
        use super::crate_a;
        use super::{DErr, FnTransit, ResultExt, RootCause};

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

        fn load_settings() -> Result<String, DErr<FeB, RcB>> {
            // Propagation inter-crates : DErr<FeA, RcA> -> DErr<FeB, RcB>
            crate_a::read_config(true).pass(FeB::LoadSettings, 10)
        }

        pub fn boot_app() -> Result<String, DErr<FeB, RcB>> {
            // Propagation intra-crate : DErr<FeB, RcB> -> DErr<FeB, RcB>
            load_settings().pass(FeB::BootApp, 20)?;
            Ok("ready".into())
        }
    }

    #[test]
    fn test_inter_crate_error_chain() {
        let err = crate_b::boot_app().unwrap_err();

        // Vérifie toute la trace : Crate B (20) -> Crate B (10) -> Crate A (2) => Cause
        let expected = "BootApp[20]/LoadSettings[10]/ParseHeader[2]=>Corrupted";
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
