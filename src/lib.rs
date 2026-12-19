//! Native network diagrams. All document mutations enter through Editor::apply.
#![forbid(unsafe_code)]
#[macro_export]
macro_rules! ensure {
    ($ok:expr, $($why:tt)*) => {
        if !$ok { return Err($crate::Error::invalid(format!($($why)*))) }
    }
}
pub mod command;
mod error;
pub mod model;
mod validation;

pub use command::{Command, Editor};
pub use error::{Error, Result};
pub use model::*;
pub mod assets;
pub mod geometry;
pub mod palette;
pub mod routing;
pub mod storage;
pub mod tsv;
