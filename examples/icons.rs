//! Produce PNG representations of the built-in vector for the package script.
use netcad::{Error, Result};
use resvg::{tiny_skia, usvg};
use std::path::PathBuf;
fn main() -> Result<()> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or_else(|| Error::invalid("出力先を指定してください"))?,
    );
    std::fs::create_dir(&dir)?;
    let tree = usvg::Tree::from_str(
        include_str!("../resources/netcad.svg"),
        &usvg::Options::default(),
    )
    .map_err(|e| Error::invalid(e.to_string()))?;
    for side in [16, 24, 32, 48, 64, 128, 256, 512, 1024] {
        let mut pixmap = tiny_skia::Pixmap::new(side, side).unwrap();
        let scale = side as f32 / tree.size().width();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        pixmap
            .save_png(dir.join(format!("{side}.png")))
            .map_err(|e| Error::invalid(e.to_string()))?;
    }
    Ok(())
}
