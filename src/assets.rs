//! A closed set of inline SVG geometry. Never fetch resources or expand external content.
use crate::{Error, Result};
use resvg::usvg;

pub const MAX_SVG_BYTES: usize = 512 * 1024;

pub fn validate_svg(svg: &str) -> Result<()> {
    ensure!(
        svg.len() <= MAX_SVG_BYTES,
        "SVG は 512 KiB 以下の図形にしてください"
    );
    let tree = roxmltree::Document::parse_with_options(
        svg,
        roxmltree::ParsingOptions {
            nodes_limit: 4096,
            allow_dtd: false,
        },
    )
    .map_err(|e| Error::invalid(format!("SVG を解析できません。{e}")))?;
    ensure!(
        !tree.descendants().any(|n| n.is_pi()),
        "SVG に処理命令を含めることはできません"
    );
    let root = tree.root_element();
    ensure!(
        root.tag_name().name() == "svg"
            && root.tag_name().namespace() == Some("http://www.w3.org/2000/svg"),
        "SVG の名前空間が不正です"
    );
    for node in tree.descendants().filter(|n| n.is_element()) {
        ensure!(
            node.ancestors().take(33).count() < 33
                && node.tag_name().namespace() == root.tag_name().namespace(),
            "SVG の階層または名前空間が不正です"
        );
        ensure!(
            matches!(
                node.tag_name().name(),
                "svg"
                    | "g"
                    | "path"
                    | "rect"
                    | "line"
                    | "circle"
                    | "ellipse"
                    | "polygon"
                    | "polyline"
                    | "title"
                    | "desc"
            ),
            "SVG に未対応の要素 {} があります",
            node.tag_name().name()
        );
        for attr in node.attributes() {
            let value = attr.value().to_ascii_lowercase();
            ensure!(
                attr.namespace().is_none()
                    && matches!(
                        attr.name(),
                        "viewBox"
                            | "preserveAspectRatio"
                            | "version"
                            | "id"
                            | "d"
                            | "points"
                            | "x"
                            | "y"
                            | "width"
                            | "height"
                            | "x1"
                            | "y1"
                            | "x2"
                            | "y2"
                            | "rx"
                            | "ry"
                            | "cx"
                            | "cy"
                            | "r"
                            | "fill"
                            | "stroke"
                            | "stroke-width"
                            | "fill-rule"
                            | "opacity"
                            | "stroke-opacity"
                            | "fill-opacity"
                            | "stroke-linejoin"
                            | "stroke-linecap"
                            | "stroke-dasharray"
                            | "transform"
                            | "color"
                    )
                    && !value.contains("url")
                    && !value.contains([':', '\\', ';']),
                "SVG 属性 {} は使用できません",
                attr.name()
            );
        }
    }
    // Check geometry with the same parser used for display, without allocating
    // a raster of the dimensions requested by the file.
    let mut options = usvg::Options::default();
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let drawing = usvg::Tree::from_str(svg, &options)
        .map_err(|e| Error::invalid(format!("SVG を描画できません。{e}")))?;
    ensure!(
        !drawing.root().children().is_empty(),
        "SVG に描画できる図形がありません"
    );
    Ok(())
}
