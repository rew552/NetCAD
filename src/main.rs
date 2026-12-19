#![cfg_attr(all(windows, feature = "desktop"), windows_subsystem = "windows")]
#![forbid(unsafe_code)]
use std::process::ExitCode;
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    netcad::integration::run(args)
}
