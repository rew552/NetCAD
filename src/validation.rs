use crate::*;
use std::collections::{HashMap, HashSet};

pub(crate) fn text(s: &str, limit: usize) -> Result<()> {
    ensure!(
        s.len() <= limit * 4 && s.encode_utf16().count() <= limit,
        "文字数の上限 {limit} を超えています"
    );
    ensure!(
        !s.chars()
            .any(|c| (c < ' ' && !matches!(c, '\t' | '\n' | '\r'))
                || matches!(c, '\u{fffe}' | '\u{ffff}')),
        "使用できない制御文字が含まれています"
    );
    Ok(())
}
pub fn valid_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
}
impl Style {
    pub fn validate(&self) -> Result<()> {
        for s in [&self.stroke, &self.fill, &self.color]
            .into_iter()
            .flatten()
        {
            ensure!(
                valid_color(s) || (s == "none" && self.color.as_ref() != Some(s)),
                "色を #RRGGBB で指定してください"
            );
        }
        if let Some(font) = &self.font {
            text(font, 64)?;
            ensure!(
                !font.trim().is_empty()
                    && !font.contains(['\r', '\n', '<', '>', '"', '\'', ';', '{', '}']),
                "フォント名が不正です"
            );
        }
        ensure!(
            self.size.is_none_or(|s| (6..=96).contains(&s))
                && self.width.is_none_or(|w| (1..=16).contains(&w))
                && self.borders.unwrap_or(0) <= 15,
            "文字サイズ・線幅・罫線指定を確認してください"
        );
        Ok(())
    }
}
fn attrs(a: &Attributes) -> Result<()> {
    ensure!(a.len() <= 64, "属性が多すぎます");
    for (k, v) in a {
        text(k, 64)?;
        text(v, 1024)?;
    }
    Ok(())
}
fn register(seen: &mut HashSet<Id>, id: Id) -> Result<()> {
    ensure!(
        !id.is_nil() && seen.insert(id),
        "ID が空または重複しています。{id}"
    );
    Ok(())
}
pub(crate) fn unique(ids: &[Id]) -> bool {
    let mut set = HashSet::with_capacity(ids.len());
    ids.iter().all(|id| set.insert(*id))
}
fn check_groups(sheet: &Sheet, ids: &HashSet<Id>, seen: &mut HashSet<Id>) -> Result<()> {
    let groups: HashSet<_> = sheet.groups.iter().map(|g| g.id).collect();
    let mut parent = HashMap::new();
    for g in &sheet.groups {
        register(seen, g.id)?;
        ensure!(g.members.len() >= 2, "グループには2つ以上の要素が必要です");
        for id in &g.members {
            ensure!(
                (ids.contains(id) || groups.contains(id)) && parent.insert(*id, g.id).is_none(),
                "グループの参照が不正です"
            );
        }
    }
    for id in groups {
        let mut child = id;
        let mut depth = 0;
        while let Some(p) = parent.get(&child) {
            depth += 1;
            ensure!(
                depth <= 32 && *p != id,
                "グループが循環しているか階層が深すぎます"
            );
            child = *p;
        }
    }
    Ok(())
}
impl Document {
    pub fn validate(&self) -> Result<()> {
        self.validate_sheets(&self.sheets)
    }
    pub(crate) fn validate_fragment(&self, fragment: &Fragment) -> Result<()> {
        let src = &fragment.content;
        ensure!(
            fragment.area.valid()
                && (fragment.with_cells || (src.cells.is_empty() && src.merges.is_empty()))
                && src
                    .shapes
                    .iter()
                    .all(|s| !fragment.with_cells && s.kind.is_bundle()
                        || fragment.area.encloses(s.bounds)),
            "クリップボードの内容と範囲が一致しません"
        );
        self.validate_sheets(std::slice::from_ref(src))
    }
    fn validate_sheets(&self, sheets: &[Sheet]) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(Error::new(
                "unsupported_version",
                format!(
                    "形式バージョン {} には対応していません。上書きできません",
                    self.schema_version
                ),
            ));
        }
        ensure!(
            !sheets.is_empty() && sheets.len() <= 256,
            "シート数は 1〜256 です"
        );
        ensure!(
            self.presets.len() <= 4096 && self.assets.len() <= 256,
            "定義または素材の上限を超えています"
        );
        let mut seen = HashSet::new();
        let mut names = HashSet::new();
        for p in &self.presets {
            register(&mut seen, p.id)?;
            ensure!(!p.name.trim().is_empty(), "定義名を入力してください");
            text(&p.name, 256)?;
            attrs(&p.attrs)?;
            p.style.validate()?;
        }
        for asset in &self.assets {
            register(&mut seen, asset.id)?;
            text(&asset.name, 256)?;
            crate::assets::validate_svg(&asset.svg)?;
        }
        for sheet in sheets {
            register(&mut seen, sheet.id)?;
            text(&sheet.name, 256)?;
            ensure!(
                !sheet.name.trim().is_empty()
                    && !sheet.name.contains(['\r', '\n'])
                    && names.insert(sheet.name.to_lowercase()),
                "シート名が空または重複しています"
            );
            ensure!(
                sheet.cells.len() <= MAX_CELLS && sheet.merges.len() <= 4096,
                "セル数または結合範囲の上限を超えています"
            );
            ensure!(
                sheet
                    .cells
                    .windows(2)
                    .all(|c| (c[0].at.y, c[0].at.x) < (c[1].at.y, c[1].at.x)),
                "セル座標が重複しているか順序が不正です"
            );
            for (i, r) in sheet.merges.iter().enumerate() {
                ensure!(
                    r.valid()
                        && (r.w > 1 || r.h > 1)
                        && !sheet.merges[..i].iter().any(|m| m.intersects(*r)),
                    "結合範囲の重なりまたは範囲外を検出しました"
                );
            }
            for c in &sheet.cells {
                ensure!(c.at.cell(), "セルが範囲外です");
                text(&c.text, 32767)?;
                c.style.validate()?;
                ensure!(
                    c.text.is_empty() || sheet.merged(c.at).is_none_or(|m| m.origin() == c.at),
                    "結合セルの左上以外に文字があります"
                );
            }
            let ids: HashSet<_> = sheet.order.iter().copied().collect();
            ensure!(
                sheet.order.len() <= MAX_OBJECTS
                    && ids.len() == sheet.order.len()
                    && ids.len() == sheet.shapes.len() + sheet.links.len() + sheet.breakouts.len(),
                "描画順が不正か要素数が多すぎます"
            );
            let mut item = |id: Id,
                            name: &str,
                            style: &Style,
                            preset: Option<Id>,
                            a: &Attributes|
             -> Result<()> {
                register(&mut seen, id)?;
                ensure!(ids.contains(&id), "描画順に存在しない要素です");
                text(name, 4096)?;
                style.validate()?;
                attrs(a)?;
                if let Some(id) = preset {
                    self.preset(id)?;
                }
                Ok(())
            };
            let mut trunk_members = HashSet::new();
            for s in &sheet.shapes {
                item(s.id, &s.name, &s.style, s.preset, &s.attrs)?;
                ensure!(s.bounds.valid(), "図形の大きさか位置が範囲外です");
                ensure!(
                    s.line_direction.is_none() || matches!(s.kind, Kind::Line | Kind::Arrow),
                    "線と矢印以外に線の向きは指定できません"
                );
                ensure!(
                    s.component.is_none() || s.kind == Kind::Device && s.logical_role.is_none(),
                    "内部部品の種類は通常の機器にだけ指定できます"
                );
                if let Some(role) = s.logical_role {
                    ensure!(
                        s.kind == Kind::Device
                            && s.ports.is_empty()
                            && s.container == (role == LogicalRole::Vrf),
                        "論理インターフェースと VRF の構造を確認してください"
                    );
                }
                ensure!(
                    !s.heading_bottom || s.container,
                    "下見出しは内部領域のある機器に指定してください"
                );
                ensure!(
                    s.auto_shape.is_some() == (s.kind == Kind::AutoShape),
                    "図形の種類とプリセットが一致しません"
                );
                text(&s.icon, 64)?;
                ensure!(
                    s.asset
                        .is_none_or(|id| self.assets.iter().any(|a| a.id == id)),
                    "図形の素材がありません"
                );
                ensure!(
                    s.ports.len() <= MAX_PORTS && (s.kind == Kind::Device || s.ports.is_empty()),
                    "ポート数または機器の種類が不正です"
                );
                ensure!(
                    s.depths.iter().all(|d| (0..=COLS).contains(d)),
                    "ポート帯の奥行きが不正です"
                );
                let preset = s.preset.and_then(|id| self.preset(id).ok());
                ensure!(
                    s.ports.is_empty() || s.font_size(preset, 13) <= 32,
                    "2セルのポート区画には32px以下の文字サイズを指定してください"
                );
                ensure!(
                    s.title_rows == s.preset_rows(preset),
                    "見出しの高さが書式と一致しません"
                );
                let required = s.required_depths(preset);
                ensure!(
                    required.iter().zip(s.depths).all(|(min, d)| if *min == 0 {
                        d == 0
                    } else {
                        d >= *min
                    }),
                    "機器のポート帯が不正です"
                );
                let size = s.min_size(preset);
                ensure!(
                    s.bounds.w >= size.x && s.bounds.h >= size.y,
                    "図形が最小外形を下回っています"
                );
                if s.kind == Kind::Trunk {
                    ensure!(
                        !s.manual_bundle,
                        "トランクの枠は配線に合わせて自動配置します"
                    );
                    ensure!(
                        s.members.iter().all(|id| trunk_members.insert(*id)
                            && sheet
                                .link(*id)
                                .is_ok_and(|l| l.relation == Relation::Network && !l.is_trunk())),
                        "トランクにはほかのトランクに属していない論理配線を指定してください"
                    );
                    ensure!(
                        unique(&s.extra_networks)
                            && s.extra_networks.iter().all(|id| self
                                .preset(*id)
                                .is_ok_and(|p| p.category == Category::Network)),
                        "トランクの追加ネットワークを確認してください"
                    );
                } else {
                    ensure!(
                        s.extra_networks.is_empty(),
                        "追加ネットワークはトランクにだけ指定できます"
                    );
                }
                if s.kind.is_bundle() {
                    ensure!(
                        s.members.len() >= 2
                            && unique(&s.members)
                            && s.members.iter().all(|m| sheet.link(*m).is_ok()),
                        "リンクグループの所属が不正です"
                    );
                } else {
                    ensure!(
                        s.members.is_empty() && !s.manual_bundle,
                        "所属リンクが不正です"
                    );
                }
                ensure!(
                    s.entries.len() <= 512 && (s.kind == Kind::Legend || s.entries.is_empty()),
                    "凡例の指定が不正です"
                );
                for e in &s.entries {
                    if let Some(id) = e.preset {
                        self.preset(id)?;
                    }
                    e.style.validate()?;
                    if let Some(LegendSample::Breakout { output }) = &e.sample {
                        output.validate()?;
                    }
                    attrs(&e.attrs)?;
                    text(&e.description, 1024)?;
                }
            }
            for l in &sheet.links {
                item(l.id, &l.name, &l.style, l.preset, &l.attrs)?;
                ensure!(
                    unique(&l.trunk)
                        && l.trunk.iter().all(|id| self
                            .preset(*id)
                            .is_ok_and(|p| p.category == Category::Network)),
                    "トランクの参照が不正です"
                );
            }
            for b in &sheet.breakouts {
                item(b.id, &b.name, &b.style, b.preset, &b.attrs)?;
                b.output_style.validate()?;
                ensure!(
                    b.junction.inside() && (2..=64).contains(&b.outputs.len()),
                    "分岐数または位置が不正です"
                );
            }
            for s in &sheet.shapes {
                for p in &s.ports {
                    register(&mut seen, p.id)?;
                    text(&p.name, 128)?;
                    text(&p.transceiver, 128)?;
                    ensure!(
                        !p.name.contains(['\r', '\n']) && !p.transceiver.contains(['\r', '\n']),
                        "ポート名に改行は使用できません"
                    );
                }
            }
            for b in &sheet.breakouts {
                for leg in b.ends() {
                    register(&mut seen, leg.id)?;
                }
            }
            sheet.check_ownership()?;
            check_groups(sheet, &ids, &mut seen)?;
            check_paths(sheet)?;
        }
        Ok(())
    }
}
fn check_paths(sheet: &Sheet) -> Result<()> {
    sheet.link_order()?;
    for (e, r) in sheet
        .links
        .iter()
        .flat_map(|l| [(&l.start, &l.route), (&l.end, &l.route)])
        .chain(
            sheet
                .breakouts
                .iter()
                .flat_map(|b| b.ends().map(|leg| (&leg.end, &leg.route))),
        )
    {
        match e {
            Endpoint::Tap { .. } => {
                sheet.resolve(e)?;
            }
            Endpoint::Free { at } => ensure!(at.inside(), "自由端点が範囲外です"),
            Endpoint::Port { shape, port } => {
                sheet.shape(*shape)?.port(*port)?;
            }
            Endpoint::Anchor {
                shape,
                side,
                offset,
            } => {
                let s = sheet.shape(*shape)?;
                ensure!(
                    s.kind.connectable() && (0..=side.length(s.bounds)).contains(offset),
                    "接続点の指定が不正です"
                );
            }
        }
        ensure!(
            (2..=4096).contains(&r.points.len())
                && r.via.len() <= 256
                && r.points.iter().chain(&r.via).all(|p| p.inside()),
            "配線経路が不正です"
        );
    }
    let valid = |r: &Route,
                 start: (Point, Option<Side>),
                 end: (Point, Option<Side>),
                 mode: PathMode|
     -> Result<()> {
        ensure!(
            r.points.first() == Some(&start.0) && r.points.last() == Some(&end.0),
            "経路と接続先が一致しません"
        );
        if mode == PathMode::Orthogonal {
            ensure!(
                r.points
                    .windows(2)
                    .all(|w| w[0].x == w[1].x || w[0].y == w[1].y),
                "カギ線に斜めの区間があります"
            );
            ensure!(
                r.unresolved || r.follows_via(),
                "手動経由点と通過順を確認してください"
            );
            ensure!(
                r.unresolved || r.leaves_outward(start.1, end.1),
                "カギ線が接続面から外向きに出ていません"
            );
        } else {
            ensure!(
                r.via.is_empty() && r.points.len() == 2,
                "直線の経路が不正です"
            );
        }
        Ok(())
    };
    for link in &sheet.links {
        valid(
            &link.route,
            sheet.resolve(&link.start)?,
            sheet.resolve(&link.end)?,
            link.mode,
        )?;
    }
    for b in &sheet.breakouts {
        for leg in b.ends() {
            valid(
                &leg.route,
                sheet.resolve(&leg.end)?,
                (
                    b.junction,
                    Some(if leg.id == b.input.id {
                        b.direction.opposite()
                    } else {
                        b.direction
                    }),
                ),
                PathMode::Orthogonal,
            )?;
        }
    }
    Ok(())
}
