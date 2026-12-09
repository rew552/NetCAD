use std::{
    error::Error,
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
};

use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

fn append_parts(
    root: &Path,
    directory: &Path,
    archive: &mut ZipWriter<File>,
) -> Result<(), Box<dyn Error>> {
    let mut entries = fs::read_dir(directory)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            append_parts(root, &path, archive)?;
        } else if kind.is_file() {
            let name = path.strip_prefix(root)?.to_str().ok_or("non-UTF-8 part name")?;
            let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            archive.start_file(name.replace('\\', "/"), options)?;
            io::copy(&mut File::open(path)?, archive)?;
        } else {
            return Err("unexpected non-regular part".into());
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let [source, output] = args.as_slice() else {
        return Err("Usage: netcad-p03 <generated parts directory> <new workbook.xlsx>".into());
    };
    let root = PathBuf::from(source).canonicalize()?;
    let output = PathBuf::from(output);
    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !root.join("[Content_Types].xml").is_file() || parent.canonicalize()?.starts_with(&root) {
        return Err("use the generated parts directory and an output outside it".into());
    }
    let file = OpenOptions::new().write(true).create_new(true).open(&output)?;
    let result = (|| {
        let mut archive = ZipWriter::new(file);
        append_parts(&root, &root, &mut archive)?;
        archive.finish()?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(output);
    }
    result
}
