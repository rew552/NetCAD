//! Stable, versioned data. Selection, layout primitives and history live elsewhere.
use crate::{Error, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub use uuid::Uuid as Id;
pub const SCHEMA_VERSION: u32 = 2;
pub const COLS: i32 = 16384;
pub const ROWS: i32 = 1_048_576;
pub const MAX_CELLS: usize = 250_000;
pub const MAX_OBJECTS: usize = 20_000;
pub const MAX_PORTS: usize = 512;
pub const MAX_DOCUMENT: usize = 32 * 1024 * 1024;
pub type Attributes = BTreeMap<String, String>;

#[derive(
    Default,
    Copy,
    Clone,
    Debug,
    Hash,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}
pub const fn pt(x: i32, y: i32) -> Point {
    Point { x, y }
}
impl Point {
    pub fn inside(self) -> bool {
        (0..=COLS).contains(&self.x) && (0..=ROWS).contains(&self.y)
    }
    pub fn cell(self) -> bool {
        (0..COLS).contains(&self.x) && (0..ROWS).contains(&self.y)
    }
    pub fn shifted(self, d: Self) -> Self {
        pt(self.x.saturating_add(d.x), self.y.saturating_add(d.y))
    }
    pub fn delta(self, origin: Self) -> Self {
        pt(
            self.x.saturating_sub(origin.x),
            self.y.saturating_sub(origin.y),
        )
    }
}
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub const fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn between(a: Point, b: Point) -> Self {
        rect(
            a.x.min(b.x),
            a.y.min(b.y),
            a.x.abs_diff(b.x).min(i32::MAX as u32 - 1) as i32 + 1,
            a.y.abs_diff(b.y).min(i32::MAX as u32 - 1) as i32 + 1,
        )
    }
    pub fn origin(self) -> Point {
        pt(self.x, self.y)
    }
    pub fn right(self) -> i32 {
        self.x.saturating_add(self.w)
    }
    pub fn bottom(self) -> i32 {
        self.y.saturating_add(self.h)
    }
    pub fn end(self) -> Point {
        pt(self.right(), self.bottom())
    }
    pub fn last(self) -> Point {
        pt(self.right() - 1, self.bottom() - 1)
    }
    pub fn center(self) -> Point {
        pt(self.x + self.w / 2, self.y + self.h / 2)
    }
    pub fn valid(self) -> bool {
        self.w > 0 && self.h > 0 && self.origin().cell() && self.end().inside()
    }
    pub fn contains(self, p: Point) -> bool {
        (self.x..self.right()).contains(&p.x) && (self.y..self.bottom()).contains(&p.y)
    }
    pub fn covers(self, p: Point) -> bool {
        (self.x..=self.right()).contains(&p.x) && (self.y..=self.bottom()).contains(&p.y)
    }
    pub fn encloses(self, b: Self) -> bool {
        self.covers(b.origin()) && self.covers(b.end())
    }
    pub fn intersects(self, b: Self) -> bool {
        self.x < b.right() && b.x < self.right() && self.y < b.bottom() && b.y < self.bottom()
    }
    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        rect(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }
    pub fn shifted(self, d: Point) -> Self {
        let p = self.origin().shifted(d);
        Self {
            x: p.x,
            y: p.y,
            ..self
        }
    }
    pub fn cells(self) -> Result<impl Iterator<Item = Point>> {
        ensure!(
            self.valid() && i64::from(self.w) * i64::from(self.h) <= MAX_CELLS as i64,
            "一度に編集する範囲を {MAX_CELLS} セル以内にしてください"
        );
        Ok(
            (self.y..self.bottom())
                .flat_map(move |y| (self.x..self.right()).map(move |x| pt(x, y))),
        )
    }
}

macro_rules! values {
    ($name:ident, $first:ident $(,$val:ident)*)=>{
        #[derive(Debug,Default,Copy,Clone,PartialEq,Eq,Hash,Serialize,Deserialize,JsonSchema)]
        #[serde(rename_all="snake_case")]
        pub enum $name { #[default] $first, $($val),* }
        impl $name { pub const ALL:&'static [Self]=&[Self::$first,$(Self::$val),*]; }
    };
}
values!(Side, Top, Bottom, Left, Right);
values!(Align, Left, Center, Right);
values!(Vertical, Middle, Top, Bottom);
values!(
    Kind, Rectangle, RoundRect, Ellipse, Arrow, Line, Text, Region, Device, Icon, Segment, Lag,
    Team, Legend, AutoShape, Trunk
);
values!(LogicalRole, Interface, Vrf);
// A component's purpose survives renaming, changing the icon, copying to
// another drawing and opening a document without its originating library.
values!(
    ComponentKind,
    Hardware,
    Interface,
    Virtual,
    Vm,
    PortGroup,
    Storage,
    StorageInterface,
    Share,
    Lun,
    Mount
);
values!(Category, Network, Physical, Format);
values!(PathMode, Orthogonal, Straight);
values!(NetworkLabel, Vlan, Subnet, Both);
values!(MarkerKind, None, Arrow, Circle);
values!(MarkerSize, Medium, Small, Large);

/// A line end is an independent local format. An explicit "none" can
/// suppress the default arrow of a flow or an arrow shape.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct LineMarker {
    pub kind: MarkerKind,
    pub size: MarkerSize,
}
// A logical association and the physical cable carrying it have separate lifecycles.
values!(Relation, Physical, Network, Storage);
impl Relation {
    pub fn title(self) -> &'static str {
        match self {
            Self::Physical => "物理配線",
            Self::Network => "論理接続",
            Self::Storage => "ストレージ利用",
        }
    }
}
values!(
    LineDirection,
    DownRight,
    DownLeft,
    UpRight,
    UpLeft,
    Left,
    Right,
    Up,
    Down
);
impl Kind {
    pub fn is_bundle(self) -> bool {
        matches!(self, Self::Lag | Self::Team)
    }
    pub fn connectable(self) -> bool {
        // A decorative line has no grid-aligned face to attach a link to.
        !matches!(
            self,
            Self::Lag
                | Self::Team
                | Self::Trunk
                | Self::Region
                | Self::Legend
                | Self::Line
                | Self::Arrow
        )
    }
}
impl Side {
    pub fn horizontal(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
    pub fn normal(self) -> Point {
        match self {
            Self::Top => pt(0, -1),
            Self::Bottom => pt(0, 1),
            Self::Left => pt(-1, 0),
            Self::Right => pt(1, 0),
        }
    }
    pub fn opposite(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
    pub fn length(self, r: Rect) -> i32 {
        if self.horizontal() { r.w } else { r.h }
    }
    pub fn point(self, r: Rect, i: i32) -> Point {
        let i = i.clamp(0, self.length(r).max(0));
        match self {
            Self::Top => pt(r.x + i, r.y),
            Self::Bottom => pt(r.x + i, r.bottom()),
            Self::Left => pt(r.x, r.y + i),
            Self::Right => pt(r.right(), r.y + i),
        }
    }
}

macro_rules! style {
    ($($field:ident:$ty:ty),* $(,)?)=>{
        #[derive(Debug,Default,Clone,PartialEq,Eq,Hash,Serialize,Deserialize,JsonSchema)]
        #[serde(default,deny_unknown_fields)]
        pub struct Style { $(#[serde(skip_serializing_if="Option::is_none")]pub $field:Option<$ty>),* }
        impl Style {
            pub fn patch(&mut self,other:&Self) {
                $(if other.$field.is_some(){self.$field.clone_from(&other.$field);})*
            }
            pub fn with(mut self,other:&Self)->Self{self.patch(other);self}
        }
    };
}
// Optional fields are local overrides. Borders are four bits (top, right, bottom, left).
style!(stroke:String,fill:String,color:String,width:u8,dashed:bool,font:String,size:u8,bold:bool,italic:bool,underline:bool,strike:bool,align:Align,vertical:Vertical,wrap:bool,borders:u8,
       start_marker:LineMarker,end_marker:LineMarker);

impl Style {
    pub fn markers(&self, arrow: bool) -> [LineMarker; 2] {
        [
            self.start_marker.unwrap_or_default(),
            self.end_marker.unwrap_or(LineMarker {
                kind: if arrow {
                    MarkerKind::Arrow
                } else {
                    MarkerKind::None
                },
                ..Default::default()
            }),
        ]
    }

    pub fn without_markers(mut self) -> Self {
        self.start_marker = None;
        self.end_marker = None;
        self
    }

    pub fn markers_only(&self) -> Self {
        Self {
            start_marker: self.start_marker,
            end_marker: self.end_marker,
            ..Self::default()
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    pub at: Point,
    pub text: String,
    #[serde(default)]
    pub style: Style,
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Port {
    pub id: Id,
    pub name: String,
    pub side: Side,
    pub transceiver: String,
    pub show_transceiver: bool,
    pub row: u32,
}
impl Port {
    pub fn label(&self) -> String {
        if self.show_transceiver && !self.transceiver.is_empty() {
            format!("{}  {}", self.name, self.transceiver)
        } else {
            self.name.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LegendSample {
    // An internally tagged unit variant silently accepts additional fields.
    // Keep the same JSON while rejecting attributes this version cannot save.
    Region {},
    Link {
        relation: Relation,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        trunk: bool,
    },
    Breakout {
        output: Box<Style>,
    },
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Entry {
    pub preset: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sample: Option<LegendSample>,
    pub style: Style,
    pub attrs: Attributes,
    pub description: String,
    pub hide_details: bool,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Preset {
    pub id: Id,
    pub category: Category,
    pub name: String,
    pub style: Style,
    pub attrs: Attributes,
    pub hidden: bool,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Shape {
    pub id: Id,
    /// Ownership is explicit, independent of groups and geometric overlap.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<Id>,
    pub container: bool,
    /// Keep the heading upright below the space for internal components.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub heading_bottom: bool,
    /// Reserved rows when a linked style or attribute overrides the local title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_rows: Option<i32>,
    /// Optional library lookup hint. Geometry, wiring and labels are embedded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
    pub kind: Kind,
    /// Logical component behaviour travels with a drawing or custom library,
    /// independent of the name, originating part ID and installed libraries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logical_role: Option<LogicalRole>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component: Option<ComponentKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_shape: Option<crate::AutoShape>,
    pub name: String,
    pub bounds: Rect,
    pub style: Style,
    pub preset: Option<Id>,
    pub attrs: Attributes,
    pub locked: bool,
    pub show_details: bool,
    pub icon: String,
    pub asset: Option<Id>,
    pub hide_icon: bool,
    pub ports: Vec<Port>,
    pub depths: [i32; 4],
    pub vertical: bool,
    pub thin: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_direction: Option<LineDirection>,
    pub members: Vec<Id>,
    /// Read-only input from earlier test drawings of this same file version.
    /// Converted to a plain note on open. Never part of a command or a saved frame.
    #[doc(hidden)]
    #[schemars(skip)]
    #[serde(rename = "extra_networks", skip_serializing)]
    pub imported_networks: Vec<Id>,
    /// A moved or resized group uses its own enclosure instead of following its links.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub manual_bundle: bool,
    pub entries: Vec<Entry>,
}
impl Shape {
    pub fn is_lan_line(&self) -> bool {
        self.kind == Kind::Segment && self.thin
    }

    /// Axis-aligned lines occupy one row/column for selection and layout.
    /// Their actual endpoints lie on the first grid line of that row/column.
    pub fn line_points(&self) -> (Point, Point) {
        use LineDirection::*;
        let r = self.bounds;
        let (tl, tr, bl, br) = (r.origin(), pt(r.right(), r.y), pt(r.x, r.bottom()), r.end());
        if self.is_lan_line() {
            return (tl, if self.vertical { bl } else { tr });
        }
        match self.line_direction.unwrap_or_default() {
            DownRight => (tl, br),
            DownLeft => (tr, bl),
            UpRight => (bl, tr),
            UpLeft => (br, tl),
            Right => (tl, tr),
            Left => (tr, tl),
            Up => (bl, tl),
            Down => (tl, bl),
        }
    }

    pub fn set_line(&mut self, a: Point, b: Point) {
        use LineDirection::*;
        let d = b.delta(a);
        let direction = match (d.x.signum(), d.y.signum()) {
            (0, 0) => return,
            (0, 1) => Down,
            (0, _) => Up,
            (1, 0) => Right,
            (-1, 0) => Left,
            (1, 1) => DownRight,
            (1, _) => UpRight,
            (_, 1) => DownLeft,
            _ => UpLeft,
        };
        self.bounds = rect(
            a.x.min(b.x),
            a.y.min(b.y),
            d.x.saturating_abs().max(1),
            d.y.saturating_abs().max(1),
        );
        self.line_direction = Some(direction);
    }

    pub fn new(kind: Kind, name: impl Into<String>, bounds: Rect) -> Self {
        Self {
            id: Id::new_v4(),
            kind,
            name: name.into(),
            bounds,
            ..Default::default()
        }
    }
    pub fn port(&self, id: Id) -> Result<&Port> {
        self.ports
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::invalid("この機器に指定したポートがありません"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Endpoint {
    /// Distance along a link, measured in billionths of its entire route.
    Tap {
        link: Id,
        position: u32,
    },
    Free {
        at: Point,
    },
    Port {
        shape: Id,
        port: Id,
    },
    Anchor {
        shape: Id,
        side: Side,
        offset: i32,
    },
}
impl Default for Endpoint {
    fn default() -> Self {
        Self::Free { at: pt(0, 0) }
    }
}
impl Endpoint {
    pub fn tap_link(&self) -> Option<Id> {
        if let Self::Tap { link, .. } = self {
            Some(*link)
        } else {
            None
        }
    }
    /// A connection can target either a device/segment or an explicit wire tap.
    pub fn target_id(&self) -> Option<Id> {
        self.owner().or_else(|| self.tap_link())
    }
    pub fn owner(&self) -> Option<Id> {
        match self {
            Self::Port { shape, .. } | Self::Anchor { shape, .. } => Some(*shape),
            _ => None,
        }
    }
    pub fn port_id(&self) -> Option<Id> {
        if let Self::Port { port, .. } = self {
            Some(*port)
        } else {
            None
        }
    }
    pub fn free(x: i32, y: i32) -> Self {
        Self::Free { at: pt(x, y) }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Route {
    pub points: Vec<Point>,
    pub via: Vec<Point>,
    pub unresolved: bool,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Link {
    pub id: Id,
    pub relation: Relation,
    pub name: String,
    pub start: Endpoint,
    pub end: Endpoint,
    pub mode: PathMode,
    pub route: Route,
    pub preset: Option<Id>,
    pub style: Style,
    pub attrs: Attributes,
    /// A trunk may be drawn without enumerating VLANs, and its optional
    /// list survives switching back to the original single-network line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trunk_enabled: Option<bool>,
    pub trunk: Vec<Id>,
    /// Detailed diagrams may opt into listing allowed networks on the wire.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub show_trunk_vlans: bool,
    /// The direction belongs to the connection, including after a reroute.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub arrow: bool,
    /// Suppress the generated route summary while retaining the user's name.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_summary: bool,
    /// Automatic when omitted. An explicit choice can also label a LAN branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network_label: Option<NetworkLabel>,
    pub locked: bool,
    pub show_details: bool,
}
impl Link {
    pub fn is_trunk(&self) -> bool {
        // Storage usage keeps the previous wire settings for switching back.
        self.relation != Relation::Storage && self.trunk_enabled.unwrap_or(!self.trunk.is_empty())
    }

    pub fn set_trunk(&mut self, enabled: bool) {
        self.trunk_enabled = (enabled == self.trunk.is_empty()).then_some(enabled);
    }

    pub fn allowed_networks(&self) -> &[Id] {
        if self.is_trunk() { &self.trunk } else { &[] }
    }

    /// Local drawing annotations, independent of the shared network definition.
    pub const START_FIELDS: [&str; 2] = ["start_interface", "start_ip"];
    pub const END_FIELDS: [&str; 2] = ["end_interface", "end_ip"];

    pub fn interface_labels(&self) -> [String; 2] {
        [Self::START_FIELDS, Self::END_FIELDS].map(|keys| {
            keys.into_iter()
                .filter_map(|key| self.attrs.get(key))
                .map(|v| v.trim())
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join("  ")
        })
    }

    pub fn new(start: Endpoint, end: Endpoint) -> Self {
        Self {
            id: Id::new_v4(),
            start,
            end,
            ..Default::default()
        }
    }
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Branch {
    pub id: Id,
    pub end: Endpoint,
    pub route: Route,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Breakout {
    pub id: Id,
    pub name: String,
    pub input: Branch,
    pub outputs: Vec<Branch>,
    pub junction: Point,
    pub direction: Side,
    pub preset: Option<Id>,
    pub style: Style,
    pub output_style: Style,
    pub attrs: Attributes,
    pub locked: bool,
}
impl Breakout {
    pub fn ends(&self) -> impl Iterator<Item = &Branch> {
        std::iter::once(&self.input).chain(&self.outputs)
    }
    pub fn ends_mut(&mut self) -> impl Iterator<Item = &mut Branch> {
        std::iter::once(&mut self.input).chain(&mut self.outputs)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: Id,
    pub members: Vec<Id>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub id: Id,
    pub name: String,
    pub svg: String,
}

#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    pub id: Id,
    pub name: String,
    pub cells: Vec<Cell>,
    pub merges: Vec<Rect>,
    pub shapes: Vec<Shape>,
    pub links: Vec<Link>,
    pub breakouts: Vec<Breakout>,
    pub order: Vec<Id>,
    pub groups: Vec<Group>,
}
impl Sheet {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Id::new_v4(),
            name: name.into(),
            ..Default::default()
        }
    }
    pub fn shape(&self, id: Id) -> Result<&Shape> {
        self.shapes
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| Error::invalid("図形が見つかりません"))
    }
    pub fn link(&self, id: Id) -> Result<&Link> {
        self.links
            .iter()
            .find(|l| l.id == id)
            .ok_or_else(|| Error::invalid("リンクが見つかりません"))
    }
    pub fn cable(&self, id: Id) -> Result<&Breakout> {
        self.breakouts
            .iter()
            .find(|c| c.id == id)
            .ok_or_else(|| Error::invalid("ブレークアウトが見つかりません"))
    }
    pub fn cell(&self, at: Point) -> Option<&Cell> {
        self.cells
            .binary_search_by_key(&(at.y, at.x), |c| (c.at.y, c.at.x))
            .ok()
            .map(|i| &self.cells[i])
    }
    pub fn merged(&self, at: Point) -> Option<Rect> {
        self.merges.iter().find(|r| r.contains(at)).copied()
    }
    pub fn cell_rect(&self, at: Point) -> Rect {
        self.merged(at).unwrap_or(rect(at.x, at.y, 1, 1))
    }
    pub fn used_cells(&self) -> Option<Rect> {
        self.cells
            .iter()
            .map(|c| rect(c.at.x, c.at.y, 1, 1))
            .chain(self.merges.iter().copied())
            .reduce(Rect::union)
    }
    pub fn locked(&self, id: Id) -> bool {
        self.shapes.iter().any(|s| s.id == id && s.locked)
            || self.links.iter().any(|l| l.id == id && l.locked)
            || self.breakouts.iter().any(|b| b.id == id && b.locked)
    }
    pub fn empty(&self) -> bool {
        self.cells.is_empty() && self.merges.is_empty() && self.order.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Document {
    pub schema_version: u32,
    pub sheets: Vec<Sheet>,
    pub presets: Vec<Preset>,
    pub assets: Vec<Asset>,
}
impl Default for Document {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            sheets: vec![Sheet::new("Sheet1")],
            presets: crate::palette::defaults(),
            assets: vec![],
        }
    }
}
impl Document {
    pub fn sheet_index(&self, id: Id) -> Result<usize> {
        self.sheets
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| Error::invalid("シートが見つかりません"))
    }
    pub fn preset(&self, id: Id) -> Result<&Preset> {
        self.presets
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| Error::invalid("定義が見つかりません"))
    }
}

values!(Axis, Column, Row);
values!(
    Border,
    All,
    Outline,
    Inside,
    Top,
    Right,
    Bottom,
    Left,
    None,
    ClearOutline
);
values!(
    Layout,
    Left,
    Right,
    Top,
    Bottom,
    CenterX,
    CenterY,
    DistributeX,
    DistributeY,
    MirrorX,
    MirrorY,
    Front,
    Back,
    Forward,
    Backward
);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Selection {
    Cells { range: Rect },
    Objects { ids: Vec<Id> },
}
impl Selection {
    pub fn cells(range: Rect) -> Self {
        Self::Cells { range }
    }
    pub fn objects(ids: Vec<Id>) -> Self {
        Self::Objects { ids }
    }
    pub fn ids(&self) -> &[Id] {
        match self {
            Self::Cells { .. } => &[],
            Self::Objects { ids } => ids,
        }
    }
    pub fn range(&self) -> Option<Rect> {
        match self {
            Self::Cells { range } => Some(*range),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fragment {
    pub content: Sheet,
    pub area: Rect,
    pub with_cells: bool,
}

pub fn column_name(x: i32) -> String {
    let mut n = x + 1;
    let mut label = String::new();
    while n > 0 {
        n -= 1;
        label.insert(0, (b'A' + (n % 26) as u8) as char);
        n /= 26;
    }
    label
}
pub fn cell_name(at: Point) -> String {
    format!("{}{}", column_name(at.x), at.y + 1)
}
