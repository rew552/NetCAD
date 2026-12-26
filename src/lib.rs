//! Native network diagrams. All document mutations enter through Editor::apply.
#![forbid(unsafe_code)]
#[macro_export]
macro_rules! ensure {
    ($ok:expr, $($why:tt)*) => {
        if !$ok { return Err($crate::Error::invalid(format!($($why)*))) }
    }
}
pub mod autoshape;
mod bundles;
pub use autoshape::AutoShape;
pub mod command;
mod error;
pub mod model;
mod validation;

pub use command::{Command, Editor};
pub use error::{Error, Result};
pub use model::*;
pub mod assets;
pub mod export;
pub mod geometry;
pub mod integration;
pub mod palette;
pub mod parts;
pub mod render;
pub mod routing;
pub mod sample;
pub mod storage;
pub mod tsv;
