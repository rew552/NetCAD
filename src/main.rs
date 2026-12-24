#![cfg_attr(all(windows, feature = "desktop"), windows_subsystem = "windows")]
#![forbid(unsafe_code)]
#[cfg(feature = "desktop")]
mod ui;
use std::process::ExitCode;
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    #[cfg(feature = "desktop")]
    let example = match args.as_slice() {
        [flag, key] if flag == "--example" => key
            .to_str()
            .and_then(|key| netcad::sample::example_info(key).ok()),
        _ => None,
    };
    #[cfg(feature = "desktop")]
    if example.is_some()
        || args.is_empty()
        || (args.len() == 1
            && std::path::Path::new(&args[0])
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("ncad")))
    {
        if let Err(err) = ui::run(args.first().map(std::path::PathBuf::from), example) {
            let _ = rfd::MessageDialog::new()
                .set_title("NetCAD")
                .set_level(rfd::MessageLevel::Error)
                .set_description(format!("画面を開けません。{err}"))
                .show();
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    netcad::integration::run(args)
}
