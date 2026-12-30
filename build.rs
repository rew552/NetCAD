//! Embed the same standalone product libraries that ship in the portable ZIP.
use std::{env, fmt::Write, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    embed("resources/libraries", "libraries.rs")?;
    embed("resources/icons", "icons.rs")
}

fn embed(dir: &str, output: &str) -> io::Result<()> {
    println!("cargo:rerun-if-changed={dir}");
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file() && path.extension().is_some_and(|ext| ext == "ncadlib") {
            let name = entry
                .file_name()
                .into_string()
                .expect("Use a UTF-8 library filename");
            files.push(name);
        }
    }
    files.sort();
    let mut list = String::from("&[\n");
    for file in files {
        let label = file.trim_end_matches(".ncadlib").replace('_', " ");
        // Quote both literals. File contents are data and never interpreted as code.
        writeln!(
            list,
            r#"({label:?}, include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/{dir}/", {file:?})) as &[u8]),"#
        )
        .unwrap();
    }
    list.push(']');
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(output),
        list,
    )
}
