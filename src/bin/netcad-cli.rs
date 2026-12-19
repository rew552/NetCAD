//! A console entry point for Windows shells, where the GUI executable may have no stdout.
#![forbid(unsafe_code)]
fn main() -> std::process::ExitCode {
    netcad::integration::run(std::env::args_os().skip(1).collect())
}
