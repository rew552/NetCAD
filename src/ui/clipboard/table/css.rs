//! Only flat Excel cell declarations. Compile each rule once so a class
//! referenced by many cells cannot repeatedly expand its declaration text.
use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Rules {
    bytes: usize,
    selector_count: usize,
    selectors: HashMap<String, Vec<usize>>,
    formats: Vec<Format>,
}

#[derive(Default, Clone)]
struct Format {
    style: Style,
    // None inherits, Off explicitly cancels an earlier border.
    edges: [Option<Edge>; 4],
    skipped: BTreeSet<&'static str>,
}

#[derive(Clone, PartialEq)]
enum Edge {
    Off,
    Unknown,
    Line {
        width: u8,
        dashed: bool,
        color: String,
    },
}

// Only split flat rules and declarations at top level. Quoted number
// formats, escapes, comments and URL arguments can all contain punctuation.
fn split_css(input: &str, delimiter: char) -> impl Iterator<Item = String> {
    let mut chars = input.chars().peekable();
    std::iter::from_fn(move || {
        chars.peek()?;
        let mut part = String::new();
        let mut quote = None;
        let mut depth = 0usize;
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                part.push(ch);
                if let Some(next) = chars.next() {
                    part.push(next);
                }
                continue;
            }
            if let Some(q) = quote {
                if ch == q {
                    quote = None;
                }
            } else {
                match ch {
                    '\'' | '"' => quote = Some(ch),
                    '/' if chars.next_if_eq(&'*').is_some() => {
                        while let Some(c) = chars.next() {
                            if c == '*' && chars.next_if_eq(&'/').is_some() {
                                break;
                            }
                        }
                        part.push(' ');
                        continue;
                    }
                    '(' => depth += 1,
                    ')' => depth = depth.saturating_sub(1),
                    _ if depth == 0 && ch == delimiter => break,
                    _ => {}
                }
            }
            part.push(ch);
        }
        Some(part)
    })
}

impl Rules {
    pub fn add(&mut self, css: &str) -> Result<()> {
        self.bytes += css.len();
        ensure!(
            self.bytes <= 128 * 1024,
            "書式の定義が 128 KiB を超えています。"
        );
        let css = css
            .trim()
            .trim_start_matches("<!--")
            .trim_end_matches("-->");
        for block in split_css(css, '}') {
            let Some((names, declarations)) = block.split_once('{') else {
                continue;
            };
            let first = self.selector_count;
            for name in names.split(',').map(str::trim) {
                let name = name.to_ascii_lowercase();
                if matches!(name.as_str(), "td" | "th")
                    || name
                        .strip_prefix("td")
                        .or_else(|| name.strip_prefix("th"))
                        .unwrap_or(&name)
                        .strip_prefix('.')
                        .is_some_and(|class| {
                            !class.is_empty()
                                && class.len() <= 128
                                && class
                                    .chars()
                                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                        })
                {
                    self.selector_count += 1;
                    ensure!(self.selector_count <= 2048, "書式の種類が多すぎます。");
                    self.selectors
                        .entry(name)
                        .or_default()
                        .push(self.formats.len());
                }
            }
            if self.selector_count != first {
                let mut format = Format::default();
                format.read(declarations);
                self.formats.push(format);
            }
        }
        Ok(())
    }

    pub fn cell(
        &self,
        tag: &StartTag<usize>,
        omitted: &mut BTreeSet<&'static str>,
    ) -> Result<Style> {
        let mut fmt = Format::default();
        for (key, name) in [
            ("bgcolor", "background-color"),
            ("align", "text-align"),
            ("valign", "vertical-align"),
        ] {
            if let Some(value) = attr(tag, key.as_bytes()) {
                fmt.set(name, value);
            }
        }
        let element = if tag.name == b"th" { "th" } else { "td" };
        if let Some(rules) = self.selectors.get(element) {
            for &index in rules {
                fmt.apply(&self.formats[index]);
            }
        }
        // Within a specificity level, CSS source order wins. A selector
        // may recur in several rules and a single rule can match twice.
        let classes = attr(tag, b"class").unwrap_or("").to_ascii_lowercase();
        let classes: BTreeSet<_> = classes.split_ascii_whitespace().collect();
        for prefix in ["", element] {
            let mut matching = Vec::new();
            for name in &classes {
                if let Some(rules) = self.selectors.get(&format!("{prefix}.{name}")) {
                    matching.extend_from_slice(rules);
                }
            }
            matching.sort_unstable();
            matching.dedup();
            for index in matching {
                fmt.apply(&self.formats[index]);
            }
        }
        fmt.read(attr(tag, b"style").unwrap_or(""));
        fmt.finish(omitted)
    }
}

impl Format {
    fn apply(&mut self, other: &Self) {
        self.style.patch(&other.style);
        for (old, new) in self.edges.iter_mut().zip(&other.edges) {
            if new.is_some() {
                old.clone_from(new);
            }
        }
        self.skipped.extend(&other.skipped);
    }

    fn read(&mut self, declarations: &str) {
        for declaration in split_css(declarations, ';') {
            if let Some((name, value)) = declaration.split_once(':') {
                self.set(&name.trim().to_ascii_lowercase(), value.trim());
            }
        }
    }

    fn set(&mut self, name: &str, value: &str) {
        if self.property(name, value).is_none() {
            self.skipped.insert(match name {
                "background" | "background-color" => "塗り",
                "font" | "font-family" | "font-size" => "フォント・サイズ",
                "text-align" | "vertical-align" | "white-space" => "配置",
                // A longhand can invalidate just one side of a shorthand.
                // The model cannot represent that as a uniform border.
                _ if name.starts_with("border") => {
                    self.edges.fill(Some(Edge::Unknown));
                    return;
                }
                _ => "一部の書式",
            });
        }
    }

    fn property(&mut self, name: &str, raw: &str) -> Option<()> {
        let value = raw.to_ascii_lowercase();
        let v = value.as_str();
        let s = &mut self.style;
        match name {
            "background" | "background-color" => {
                s.fill = Some(match v {
                    "transparent" | "none" => "none".to_owned(),
                    _ => color(v)?,
                })
            }
            "color" => s.color = Some(color(v)?),
            "font-family" => {
                let font = raw.split(',').next()?.trim().trim_matches(['\'', '"']);
                if font.is_empty()
                    || font.encode_utf16().count() > 64
                    || !font
                        .chars()
                        .all(|c| c.is_alphanumeric() || " _-.".contains(c))
                {
                    return None;
                }
                s.font = Some(font.to_owned());
            }
            "font-size" => {
                let size = pixels(v)?;
                if !(6.0..=96.0).contains(&size) {
                    return None;
                }
                s.size = Some(size.round() as u8);
            }
            "font-weight" => {
                s.bold = Some(match v {
                    "bold" | "700" => true,
                    "normal" | "400" => false,
                    _ => return None,
                })
            }
            "font-style" => {
                s.italic = Some(match v {
                    "italic" => true,
                    "normal" => false,
                    _ => return None,
                })
            }
            "text-decoration" | "text-decoration-line" => {
                if !v
                    .split_ascii_whitespace()
                    .all(|w| matches!(w, "none" | "underline" | "line-through"))
                {
                    return None;
                }
                s.underline = Some(v.contains("underline"));
                s.strike = Some(v.contains("line-through"));
            }
            "text-align" => {
                s.align = match v {
                    "left" => Some(Align::Left),
                    "center" => Some(Align::Center),
                    "right" => Some(Align::Right),
                    "general" => return Some(()),
                    _ => return None,
                }
            }
            "vertical-align" => {
                s.vertical = Some(match v {
                    "top" => Vertical::Top,
                    "middle" => Vertical::Middle,
                    "bottom" => Vertical::Bottom,
                    _ => return None,
                })
            }
            "white-space" => {
                s.wrap = Some(match v {
                    "normal" | "pre-wrap" => true,
                    "nowrap" => false,
                    _ => return None,
                })
            }
            "border" => self.edges.fill(Some(edge(v))),
            "border-top" => self.edges[0] = Some(edge(v)),
            "border-right" => self.edges[1] = Some(edge(v)),
            "border-bottom" => self.edges[2] = Some(edge(v)),
            "border-left" => self.edges[3] = Some(edge(v)),
            "height" | "width" | "mso-number-format" | "mso-ignore" | "mso-font-charset"
            | "mso-style-parent" | "mso-style-name" | "mso-data-placement" => {}
            "mso-rotate" if v == "0" => {}
            "mso-pattern" if v.ends_with(" none") => {}
            _ if name.starts_with("padding") => {}
            _ => return None,
        }
        Some(())
    }

    fn finish(mut self, omitted: &mut BTreeSet<&'static str>) -> Result<Style> {
        omitted.extend(self.skipped);
        let mut line = None;
        let mut mask = 0;
        for (i, side) in self.edges.iter().enumerate() {
            let Some(side) = side else { continue };
            if side == &Edge::Off {
                continue;
            }
            if side == &Edge::Unknown || line.is_some_and(|l| l != side) {
                // NetCAD stores one color, width and pattern per cell.
                omitted.insert("罫線");
                line = None;
                break;
            }
            mask |= 1 << i;
            line = Some(side);
        }
        if let Some(Edge::Line {
            width,
            dashed,
            color,
        }) = line
        {
            self.style.borders = Some(mask);
            self.style.width = Some(*width);
            self.style.dashed = Some(*dashed);
            self.style.stroke = Some(color.clone());
        }
        self.style.validate()?;
        Ok(self.style)
    }
}

fn pixels(value: &str) -> Option<f32> {
    if let Some(pt) = value.strip_suffix("pt") {
        Some(pt.parse::<f32>().ok()? * 4. / 3.)
    } else {
        value.strip_suffix("px")?.parse().ok()
    }
}

fn edge(value: &str) -> Edge {
    if matches!(value, "none" | "0" | "0px" | "0pt") {
        return Edge::Off;
    }
    let mut dashed = None;
    let mut width = 1;
    let mut stroke = None;
    let value = value.replace(", ", ",");
    for token in value.split_ascii_whitespace() {
        match token {
            "solid" => dashed = Some(false),
            "dashed" => dashed = Some(true),
            "thin" => width = 1,
            "medium" => width = 2,
            _ => {
                if let Some(size) = pixels(token) {
                    if !(0.5..=2.0).contains(&size) {
                        return Edge::Unknown;
                    }
                    width = if size > 1. { 2 } else { 1 };
                } else if let Some(rgb) = color(token) {
                    stroke = Some(rgb);
                } else {
                    return Edge::Unknown;
                }
            }
        }
    }
    let Some(dashed) = dashed else {
        return Edge::Unknown;
    };
    Edge::Line {
        width,
        dashed,
        color: stroke.unwrap_or_else(|| "#000000".to_owned()),
    }
}

fn color(value: &str) -> Option<String> {
    if let Some(hex) = value.strip_prefix('#') {
        if !hex.as_bytes().iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        return match hex.len() {
            3 => Some(format!(
                "#{}",
                hex.chars()
                    .flat_map(|c| [c, c])
                    .collect::<String>()
                    .to_ascii_uppercase()
            )),
            6 => Some(value.to_ascii_uppercase()),
            _ => None,
        };
    }
    if let Some(rgb) = value.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let mut parts = rgb.split(',').map(|v| v.trim().parse::<u8>().ok());
        let (r, g, b) = (parts.next()??, parts.next()??, parts.next()??);
        return parts
            .next()
            .is_none()
            .then(|| format!("#{r:02X}{g:02X}{b:02X}"));
    }
    Some(
        match value {
            "black" | "windowtext" => "#000000",
            "white" => "#FFFFFF",
            "red" => "#FF0000",
            "green" => "#008000",
            "blue" => "#0000FF",
            "yellow" => "#FFFF00",
            "gray" | "grey" => "#808080",
            "silver" => "#C0C0C0",
            "navy" => "#000080",
            "maroon" => "#800000",
            "purple" => "#800080",
            "teal" => "#008080",
            "aqua" | "cyan" => "#00FFFF",
            "lime" => "#00FF00",
            "olive" => "#808000",
            "fuchsia" | "magenta" => "#FF00FF",
            "orange" => "#FFA500",
            _ => return None,
        }
        .to_owned(),
    )
}
