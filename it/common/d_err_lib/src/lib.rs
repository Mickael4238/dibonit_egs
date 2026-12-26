mod error;
pub use d_err_derive::{FnTransit, RootCause, ModulePass};
pub use error::{DErr,FnTransit, ResultExt, RootCause, ModulePass};
extern crate self as d_err_lib;
#[derive(Debug,ModulePass)]
pub enum ModPass {
    Md1,
    Md2,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Debug,ModulePass)]
    pub enum ModPass {
        A,
    }
    mod crate_a {
        use super::*;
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
        #[derive(Debug,RootCause)]
        pub enum RcB {}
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
        let expected = "BootApp[20]~>A->LoadSettings[10]/ParseHeader[2]=>Corrupted";
        assert_eq!(err.to_string_rec(), expected);
        assert_eq!(err.to_string(), expected); // Vérifie aussi impl Display
    }

    #[test]
    fn test_std_error_compatibility() {
        fn run_in_main() -> Result<(), Box<dyn std::error::Error>> {
            crate_b::boot_app()?;
            Ok(())
        }
        assert!(run_in_main().is_err());
    }
}
