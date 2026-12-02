//! Weft's tree, as the instance sends it for a view (docs/weft-ir.md), read once when
//! the message comes, and drawn natively by `draw` (PLAN.md, "Weft"). Nothing here
//! decides anything: the instance built, checked and resolved the view, and this only
//! holds it in types the renderer reads fast.

pub mod draw;
mod paint;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use serde_json::Value;

/// The most nodes, deepness, ops in a drawing and points in a chart an app draws
/// (docs/weft-ir.md, "Limits").
/// The newest Weft version this renderer draws (docs/weft-spec.md), which `hello` says.
pub const VERSION: i64 = 1;
const MOST_NODES: usize = 5000;
const MOST_DEPTH: usize = 64;
const MOST_OPS: usize = 5000;
const MOST_POINTS: usize = 2000;

/// A view, as its block in a message keeps it.
#[derive(Debug)]
pub struct View {
    pub id: String,
    pub width: Width,
    pub tree: Node,
    /// Its tree as it came, hashed, so a message with the same view compares equal.
    sum: u64,
}

impl PartialEq for View {
    fn eq(&self, other: &View) -> bool {
        self.sum == other.sum
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    Fill,
    Fit,
    Px(f32),
}

impl View {
    /// The view a block's `view` holds, or none when it isn't one an app can draw.
    pub fn of(v: &Value) -> Option<View> {
        let tree = v.get("tree")?;
        let mut count = 0;
        let tree = Node::of(tree, 0, &mut count)?;
        let mut h = DefaultHasher::new();
        v.to_string().hash(&mut h);
        Some(View {
            id: text(v, "id"),
            width: match v.get("width") {
                Some(Value::String(s)) if s == "fit" => Width::Fit,
                Some(Value::Number(n)) => Width::Px(n.as_f64().unwrap_or(0.0) as f32),
                _ => Width::Fill,
            },
            tree,
            sum: h.finish(),
        })
    }
}

fn text(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn num(v: &Value, k: &str) -> Option<f32> {
    v.get(k).and_then(Value::as_f64).map(|n| n as f32)
}

fn nums(v: Option<&Value>) -> Vec<f32> {
    match v {
        Some(Value::Array(a)) => a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect(),
        _ => Vec::new(),
    }
}

fn four(v: Option<&Value>) -> Option<[f32; 4]> {
    let n = nums(v);
    (n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
}

/// A length: pixels, a percent of the box it's in, or as big as what's in it, `auto`,
/// or all of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    Px(f32),
    Pct(f32),
    Fit,
    Auto,
    Full,
}

impl Len {
    fn of(v: &Value) -> Option<Len> {
        match v {
            Value::Number(n) => Some(Len::Px(n.as_f64()? as f32)),
            Value::String(s) => match s.as_str() {
                "fit" => Some(Len::Fit),
                "auto" => Some(Len::Auto),
                "full" => Some(Len::Full),
                _ => s
                    .strip_suffix('%')
                    .and_then(|p| p.parse::<f32>().ok())
                    .map(|p| Len::Pct(p / 100.0)),
            },
            _ => None,
        }
    }
}

/// A colour: one of loom's tokens, with how opaque, or a fixed one, or none, or the
/// text's.
#[derive(Clone, Debug, PartialEq)]
pub enum Color {
    Token(String, f32),
    Rgba(u32),
    Transparent,
    Current,
}

impl Color {
    pub fn of(v: &Value) -> Option<Color> {
        let s = v.as_str()?;
        if s == "transparent" {
            return Some(Color::Transparent);
        }
        if s == "current" || s == "currentColor" {
            return Some(Color::Current);
        }
        if let Some(t) = s.strip_prefix('@') {
            let (name, alpha) = match t.split_once('/') {
                Some((n, a)) => (n, a.parse::<f32>().unwrap_or(1.0)),
                None => (t, 1.0),
            };
            return Some(Color::Token(name.to_string(), alpha));
        }
        let hex = s.strip_prefix('#')?;
        let n = u32::from_str_radix(hex, 16).ok()?;
        match hex.len() {
            6 => Some(Color::Rgba((n << 8) | 0xff)),
            8 => Some(Color::Rgba(n)),
            _ => None,
        }
    }
}

/// A box's paint: a colour or a gradient across it.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Color(Color),
    Linear(f32, Vec<(f32, Color)>),
    Radial([f32; 2], Vec<(f32, Color)>),
}

fn stops(v: Option<&Value>) -> Vec<(f32, Color)> {
    let Some(Value::Array(a)) = v else {
        return Vec::new();
    };
    a.iter()
        .filter_map(|s| {
            let at = s.get(0)?.as_f64()? as f32;
            Some((at, Color::of(s.get(1)?)?))
        })
        .collect()
}

impl Paint {
    fn of(v: &Value) -> Option<Paint> {
        if v.is_string() {
            return Color::of(v).map(Paint::Color);
        }
        if let Some(a) = v.get("linear").and_then(Value::as_f64) {
            return Some(Paint::Linear(a as f32, stops(v.get("stops"))));
        }
        if let Some(c) = four(v.get("radial")).map(|f| [f[0], f[1]]).or_else(|| {
            let n = nums(v.get("radial"));
            (n.len() == 2).then(|| [n[0], n[1]])
        }) {
            return Some(Paint::Radial(c, stops(v.get("stops"))));
        }
        None
    }
}

/// A paint in a drawing, in the drawing's own space.
#[derive(Clone, Debug, PartialEq)]
pub enum Ink {
    Color(Color),
    Linear([f32; 4], Vec<(f32, Color)>),
    Radial([f32; 3], Vec<(f32, Color)>),
}

impl Ink {
    fn of(v: &Value) -> Option<Ink> {
        if v.is_string() {
            return Color::of(v).map(Ink::Color);
        }
        if let Some(f) = four(v.get("linear")) {
            return Some(Ink::Linear(f, stops(v.get("stops"))));
        }
        let n = nums(v.get("radial"));
        if n.len() == 3 {
            return Some(Ink::Radial([n[0], n[1], n[2]], stops(v.get("stops"))));
        }
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
}

/// A grid's track.
#[derive(Clone, Debug, PartialEq)]
pub enum Track {
    Px(f32),
    Fr(f32),
    Auto,
}

impl Track {
    fn of(v: &Value) -> Track {
        match v {
            Value::Number(n) => Track::Px(n.as_f64().unwrap_or(0.0) as f32),
            Value::String(s) => match s.strip_suffix("fr").and_then(|f| f.parse::<f32>().ok()) {
                Some(f) => Track::Fr(f),
                None => Track::Auto,
            },
            Value::Object(o) => match o.get("minmax").and_then(|m| m.get(1)) {
                Some(hi) => Track::of(hi),
                None => Track::Auto,
            },
            _ => Track::Auto,
        }
    }
}

/// A node's style: only what it sets (docs/weft-ir.md, "Style").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub display: Option<String>,
    pub dir: Option<String>,
    pub wrap: Option<bool>,
    pub gap: Option<[f32; 2]>,
    pub align: Option<String>,
    pub justify: Option<String>,
    pub self_align: Option<String>,
    pub content: Option<String>,
    pub grow: Option<f32>,
    pub shrink: Option<f32>,
    pub basis: Option<Len>,
    pub cols: Option<Vec<Track>>,
    pub rows: Option<Vec<Track>>,
    pub col: Option<[i32; 2]>,
    pub row: Option<[i32; 2]>,
    pub abs: Option<bool>,
    pub inset: Option<[Option<Len>; 4]>,
    pub w: Option<Len>,
    pub h: Option<Len>,
    pub minw: Option<Len>,
    pub minh: Option<Len>,
    pub maxw: Option<Len>,
    pub maxh: Option<Len>,
    pub aspect: Option<f32>,
    pub p: Option<[f32; 4]>,
    /// Margins, `None` for `auto`.
    pub m: Option<[Option<f32>; 4]>,
    pub overflow: Option<String>,
    pub bg: Option<Paint>,
    pub fg: Option<Color>,
    pub bw: Option<[f32; 4]>,
    pub bc: Option<Color>,
    pub bs: Option<String>,
    pub r: Option<[f32; 4]>,
    pub ring: Option<(f32, Color)>,
    pub shadow: Option<Vec<Shadow>>,
    pub opacity: Option<f32>,
    pub size: Option<f32>,
    pub weight: Option<f32>,
    pub mono: Option<bool>,
    pub italic: Option<bool>,
    pub lh: Option<f32>,
    pub lhpx: Option<f32>,
    pub talign: Option<String>,
    pub case: Option<String>,
    pub deco: Option<String>,
    pub clamp: Option<usize>,
    pub ws: Option<String>,
    pub group: Option<bool>,
    pub anim: Option<String>,
}

macro_rules! over {
    ($a:ident, $b:ident; $($f:ident),*) => {
        $( if $b.$f.is_some() { $a.$f = $b.$f.clone(); } )*
    };
}

impl Style {
    fn of(v: &Value) -> Style {
        if !v.is_object() {
            return Style::default();
        }
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        let len = |k: &str| v.get(k).and_then(Len::of);
        let pair = |k: &str| {
            let n = nums(v.get(k));
            (n.len() == 2).then(|| [n[0] as i32, n[1] as i32])
        };
        let tracks = |k: &str| match v.get(k) {
            Some(Value::Array(a)) => Some(a.iter().map(Track::of).collect()),
            _ => None,
        };
        Style {
            display: s("display"),
            dir: s("dir"),
            wrap: v.get("wrap").and_then(Value::as_bool),
            gap: {
                let n = nums(v.get("gap"));
                (n.len() == 2).then(|| [n[0], n[1]])
            },
            align: s("align"),
            justify: s("justify"),
            self_align: s("self"),
            content: s("content"),
            grow: num(v, "grow"),
            shrink: num(v, "shrink"),
            basis: len("basis"),
            cols: tracks("cols"),
            rows: tracks("rows"),
            col: pair("col"),
            row: pair("row"),
            abs: s("pos").map(|p| p == "abs"),
            inset: match v.get("inset") {
                Some(Value::Array(a)) if a.len() == 4 => Some([0, 1, 2, 3].map(|i| Len::of(&a[i]))),
                _ => None,
            },
            w: len("w"),
            h: len("h"),
            minw: len("minw"),
            minh: len("minh"),
            maxw: len("maxw"),
            maxh: len("maxh"),
            aspect: num(v, "aspect"),
            p: four(v.get("p")),
            m: match v.get("m") {
                Some(Value::Array(a)) if a.len() == 4 => {
                    Some([0, 1, 2, 3].map(|i| a[i].as_f64().map(|n| n as f32)))
                }
                _ => None,
            },
            overflow: s("overflow"),
            bg: v.get("bg").and_then(Paint::of),
            fg: v.get("fg").and_then(Color::of),
            bw: four(v.get("bw")),
            bc: v.get("bc").and_then(Color::of),
            bs: s("bs"),
            r: four(v.get("r")),
            ring: v.get("ring").and_then(|r| {
                Some((
                    r.get("w").and_then(Value::as_f64).unwrap_or(1.0) as f32,
                    Color::of(r.get("color")?)?,
                ))
            }),
            shadow: match v.get("shadow") {
                Some(Value::Array(a)) => Some(
                    a.iter()
                        .filter_map(|x| {
                            Some(Shadow {
                                x: num(x, "x").unwrap_or(0.0),
                                y: num(x, "y").unwrap_or(0.0),
                                blur: num(x, "blur").unwrap_or(0.0),
                                spread: num(x, "spread").unwrap_or(0.0),
                                color: Color::of(x.get("color")?)?,
                            })
                        })
                        .collect(),
                ),
                _ => None,
            },
            opacity: num(v, "opacity"),
            size: num(v, "size"),
            weight: num(v, "weight"),
            mono: s("font").map(|f| f == "mono"),
            italic: v.get("italic").and_then(Value::as_bool),
            lh: num(v, "lh"),
            lhpx: num(v, "lhpx"),
            talign: s("talign"),
            case: s("case"),
            deco: s("deco"),
            clamp: v.get("clamp").and_then(Value::as_u64).map(|n| n as usize),
            ws: s("ws"),
            group: v.get("group").and_then(Value::as_bool),
            anim: v
                .get("anim")
                .and_then(|a| a.get("name"))
                .and_then(Value::as_str)
                .map(str::to_string),
        }
    }

    /// This style with `b`'s over it, where `b` says something.
    pub fn with(&self, b: &Style) -> Style {
        let mut a = self.clone();
        over!(a, b; display, dir, wrap, gap, align, justify, self_align, content, grow, shrink,
            basis, cols, rows, col, row, abs, inset, w, h, minw, minh, maxw, maxh, aspect, p, m,
            overflow, bg, fg, bw, bc, bs, r, ring, shadow, opacity, size, weight, mono, italic,
            lh, lhpx, talign, case, deco, clamp, ws, group, anim);
        a
    }
}

/// A piece of a text, and what's different about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: Option<f32>,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub mark: bool,
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub href: Option<String>,
}

fn runs(v: Option<&Value>) -> Vec<Run> {
    let Some(Value::Array(a)) = v else {
        return Vec::new();
    };
    a.iter()
        .map(|r| {
            let flag = |k: &str| r.get(k).and_then(Value::as_bool) == Some(true);
            Run {
                text: text(r, "text"),
                bold: match r.get("b") {
                    Some(Value::Bool(true)) => Some(700.0),
                    Some(Value::Number(n)) => n.as_f64().map(|n| n as f32),
                    _ => None,
                },
                italic: flag("i"),
                underline: flag("u"),
                strike: flag("strike"),
                code: flag("code") || flag("kbd"),
                mark: flag("mark"),
                fg: r.get("fg").and_then(Color::of),
                bg: r.get("bg").and_then(Color::of),
                href: r
                    .get("href")
                    .and_then(Value::as_str)
                    .filter(|h| h.starts_with("https://") || h.starts_with("http://"))
                    .map(str::to_string),
            }
        })
        .collect()
}

/// What pressing a node does.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    /// One of the view's actions, with its value, asked first when `confirm` says so.
    Action {
        action: String,
        value: Value,
        confirm: Option<String>,
    },
    /// A handler of the view's logic.
    Handler(String),
    /// Sends the form it's in.
    Submit,
}

impl Press {
    fn of(v: &Value) -> Option<Press> {
        if v.get("submit").and_then(Value::as_bool) == Some(true) {
            return Some(Press::Submit);
        }
        if let Some(h) = v.get("handler").and_then(Value::as_str) {
            return Some(Press::Handler(h.to_string()));
        }
        Some(Press::Action {
            action: v.get("action")?.as_str()?.to_string(),
            value: v.get("value").cloned().unwrap_or(Value::Null),
            confirm: v.get("confirm").and_then(Value::as_str).map(str::to_string),
        })
    }
}

/// A field of a form: its node, the name its value goes back by, and what it starts as.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub node: String,
    pub name: String,
    pub start: Value,
}

/// A form: what sending it does, and its fields, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub press: Press,
    pub fields: Vec<Field>,
}

/// A drawing's op, in the drawing's space.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Path {
        d: Vec<Seg>,
        fill: Option<Ink>,
        stroke: Option<Ink>,
        sw: f32,
        dash: Vec<f32>,
        /// Round ends and corners, as Lucide's icons have.
        round_cap: bool,
        round_join: bool,
        alpha: f32,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        weight: f32,
        mono: bool,
        fill: Option<Ink>,
        anchor: String,
        base: String,
        alpha: f32,
    },
    Push {
        m: [f32; 6],
        alpha: f32,
    },
    Pop,
}

/// A path's command, in absolute coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    M(f32, f32),
    L(f32, f32),
    C(f32, f32, f32, f32, f32, f32),
    Q(f32, f32, f32, f32),
    Z,
}

fn segs(v: Option<&Value>) -> Vec<Seg> {
    let Some(Value::Array(a)) = v else {
        return Vec::new();
    };
    a.iter()
        .filter_map(|c| {
            let c = c.as_array()?;
            let n = |i: usize| c.get(i).and_then(Value::as_f64).unwrap_or(0.0) as f32;
            Some(match c.first()?.as_str()? {
                "M" => Seg::M(n(1), n(2)),
                "L" => Seg::L(n(1), n(2)),
                "C" => Seg::C(n(1), n(2), n(3), n(4), n(5), n(6)),
                "Q" => Seg::Q(n(1), n(2), n(3), n(4)),
                "Z" => Seg::Z,
                _ => return None,
            })
        })
        .collect()
}

fn ops(v: Option<&Value>) -> Option<Vec<Op>> {
    let Some(Value::Array(a)) = v else {
        return Some(Vec::new());
    };
    if a.len() > MOST_OPS {
        return None;
    }
    Some(
        a.iter()
            .filter_map(|o| {
                let alpha = num(o, "alpha").unwrap_or(1.0);
                Some(match o.get("op")?.as_str()? {
                    "path" => Op::Path {
                        d: segs(o.get("d")),
                        fill: o.get("fill").and_then(Ink::of),
                        stroke: o.get("stroke").and_then(Ink::of),
                        sw: num(o, "sw").unwrap_or(1.0),
                        dash: nums(o.get("dash")),
                        round_cap: o.get("cap").and_then(Value::as_str) == Some("round"),
                        round_join: o.get("join").and_then(Value::as_str) == Some("round"),
                        alpha,
                    },
                    "text" => Op::Text {
                        x: num(o, "x").unwrap_or(0.0),
                        y: num(o, "y").unwrap_or(0.0),
                        text: text(o, "text"),
                        size: num(o, "size").unwrap_or(12.0),
                        weight: num(o, "weight").unwrap_or(400.0),
                        mono: o.get("font").and_then(Value::as_str) == Some("mono"),
                        fill: o.get("fill").and_then(Ink::of),
                        anchor: text(o, "anchor"),
                        base: text(o, "base"),
                        alpha,
                    },
                    "push" => {
                        let m = nums(o.get("m"));
                        Op::Push {
                            m: if m.len() == 6 {
                                [m[0], m[1], m[2], m[3], m[4], m[5]]
                            } else {
                                [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
                            },
                            alpha,
                        }
                    }
                    "pop" => Op::Pop,
                    _ => return None,
                })
            })
            .collect(),
    )
}

/// A chart, worked out by the instance to fractions of its plot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub kind: String,
    pub series: Vec<Series>,
    pub x: Vec<(f32, String)>,
    pub y: Vec<(f32, String)>,
    pub x_labels: bool,
    pub y_labels: bool,
    pub grid: String,
    pub legend: String,
    pub legend_items: Vec<(String, Color)>,
    pub goal: Option<(f32, String)>,
    pub tips: Vec<Tip>,
    pub hole: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Series {
    pub name: String,
    pub color: Option<Color>,
    pub mark: String,
    pub smooth: bool,
    pub points: Vec<[f32; 3]>,
    pub bars: Vec<[f32; 4]>,
    pub slices: Vec<[f32; 2]>,
    pub cells: Vec<[f32; 5]>,
    pub colors: Vec<Color>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tip {
    pub at: Option<f32>,
    pub title: String,
    pub values: Vec<String>,
}

fn rows_of<const N: usize>(v: Option<&Value>) -> Vec<[f32; N]> {
    let Some(Value::Array(a)) = v else {
        return Vec::new();
    };
    a.iter()
        .take(MOST_POINTS)
        .map(|p| {
            let n = nums(Some(p));
            std::array::from_fn(|i| n.get(i).copied().unwrap_or(0.0))
        })
        .collect()
}

fn ticks(v: Option<&Value>) -> (Vec<(f32, String)>, bool) {
    let Some(axis) = v else {
        return (Vec::new(), false);
    };
    let labels = axis.get("labels").and_then(Value::as_bool) != Some(false);
    let t = match axis.get("ticks") {
        Some(Value::Array(a)) => a
            .iter()
            .map(|t| (num(t, "at").unwrap_or(0.0), text(t, "label")))
            .collect(),
        _ => Vec::new(),
    };
    (t, labels)
}

impl Chart {
    fn of(v: &Value) -> Chart {
        let (x, x_labels) = ticks(v.get("x"));
        let (y, y_labels) = ticks(v.get("y"));
        let colors = |v: Option<&Value>| match v {
            Some(Value::Array(a)) => a.iter().filter_map(Color::of).collect(),
            _ => Vec::new(),
        };
        Chart {
            kind: text(v, "kind"),
            series: match v.get("series") {
                Some(Value::Array(a)) => a
                    .iter()
                    .take(12)
                    .map(|s| Series {
                        name: text(s, "name"),
                        color: s.get("color").and_then(Color::of),
                        mark: text(s, "mark"),
                        smooth: s.get("curve").and_then(Value::as_str) == Some("smooth"),
                        points: rows_of::<3>(s.get("points")),
                        bars: rows_of::<4>(s.get("bars")),
                        slices: rows_of::<2>(s.get("slices")),
                        cells: rows_of::<5>(s.get("cells")),
                        colors: colors(s.get("colors")),
                    })
                    .collect(),
                _ => Vec::new(),
            },
            x,
            y,
            x_labels,
            y_labels,
            grid: text(v, "grid"),
            legend: text(v, "legend"),
            legend_items: match v.get("legend_items") {
                Some(Value::Array(a)) => a
                    .iter()
                    .filter_map(|l| Some((text(l, "name"), Color::of(l.get("color")?)?)))
                    .collect(),
                _ => Vec::new(),
            },
            goal: v
                .get("goal")
                .and_then(|g| Some((num(g, "at")?, text(g, "label")))),
            tips: match v.get("tips") {
                Some(Value::Array(a)) => a
                    .iter()
                    .map(|t| Tip {
                        at: num(t, "at"),
                        title: text(t, "title"),
                        values: match t.get("values") {
                            Some(Value::Array(v)) => v
                                .iter()
                                .map(|x| x.as_str().unwrap_or_default().to_string())
                                .collect(),
                            _ => Vec::new(),
                        },
                    })
                    .collect(),
                _ => Vec::new(),
            },
            hole: num(v, "hole").unwrap_or(0.0),
        }
    }
}

/// A table's row: its cells, each with what's in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub c: Vec<Node>,
    pub s: Style,
    pub span: usize,
}

/// What a node is, with what's its own.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Box {
        heading: u8,
        form: Option<Arc<Form>>,
    },
    Text {
        runs: Vec<Run>,
    },
    Img {
        file: String,
        size: Option<(f32, f32)>,
        alt: String,
        cover: bool,
    },
    Draw {
        vb: [f32; 4],
        fill: bool,
        ops: Arc<Vec<Op>>,
        icon: bool,
        size: Option<f32>,
    },
    Chart(Arc<Chart>),
    Table {
        cols: usize,
        rows: Vec<Vec<Cell>>,
    },
    Input {
        kind: String,
        name: String,
        value: String,
        placeholder: String,
    },
    Select {
        name: String,
        value: String,
        options: Vec<(String, String)>,
        segmented: bool,
    },
    Toggle {
        name: String,
        value: bool,
        runs: Vec<Run>,
    },
    Tabs {
        titles: Vec<String>,
        picked: usize,
    },
    Details {
        open: bool,
        summary: Vec<Run>,
    },
    Progress {
        value: f32,
        color: Option<Color>,
    },
    Ring {
        value: f32,
        size: f32,
        width: f32,
        color: Option<Color>,
    },
    Md {
        text: String,
    },
    Code {
        text: String,
    },
    /// What this app doesn't draw yet, such as a web page in a view.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub kind: Kind,
    pub s: Style,
    /// Its style under each variant, by the variant's name (`hover`, `dark+hover`).
    pub v: Vec<(String, Style)>,
    pub c: Vec<Node>,
    pub tip: Option<String>,
    pub press: Option<Press>,
}

impl Node {
    fn of(v: &Value, depth: usize, count: &mut usize) -> Option<Node> {
        *count += 1;
        if *count > MOST_NODES || depth > MOST_DEPTH {
            return None;
        }
        let kids = |v: Option<&Value>, count: &mut usize| -> Option<Vec<Node>> {
            match v {
                Some(Value::Array(a)) => a.iter().map(|c| Node::of(c, depth + 1, count)).collect(),
                _ => Some(Vec::new()),
            }
        };
        let c = kids(v.get("c"), count)?;
        let kind = match v.get("t").and_then(Value::as_str).unwrap_or("box") {
            "box" => Kind::Box {
                heading: v.get("heading").and_then(Value::as_u64).unwrap_or(0) as u8,
                form: v.get("form").and_then(Press::of).map(|press| {
                    let mut fields = Vec::new();
                    for k in &c {
                        k.fields(&mut fields);
                    }
                    Arc::new(Form { press, fields })
                }),
            },
            "text" => Kind::Text {
                runs: runs(v.get("runs")),
            },
            "img" => Kind::Img {
                file: text(v, "file"),
                size: num(v, "iw").zip(num(v, "ih")),
                alt: text(v, "alt"),
                cover: v.get("fit").and_then(Value::as_str) == Some("cover"),
            },
            "icon" => Kind::Draw {
                vb: [0.0, 0.0, 24.0, 24.0],
                fill: false,
                ops: Arc::new(ops(v.get("ops"))?),
                icon: true,
                size: num(v, "size"),
            },
            "draw" => Kind::Draw {
                vb: four(v.get("vb")).unwrap_or([0.0, 0.0, 100.0, 100.0]),
                fill: v.get("fit").and_then(Value::as_str) == Some("fill"),
                ops: Arc::new(ops(v.get("ops"))?),
                icon: false,
                size: None,
            },
            "chart" => Kind::Chart(Arc::new(Chart::of(v))),
            "table" => {
                let mut rows = Vec::new();
                if let Some(Value::Array(a)) = v.get("rows") {
                    for r in a {
                        let mut cells = Vec::new();
                        if let Some(Value::Array(cs)) = r.get("cells") {
                            for cell in cs {
                                cells.push(Cell {
                                    c: kids(cell.get("c"), count)?,
                                    s: Style::of(cell.get("s").unwrap_or(&Value::Null)),
                                    span: cell.get("span").and_then(Value::as_u64).unwrap_or(1)
                                        as usize,
                                });
                            }
                        }
                        rows.push(cells);
                    }
                }
                Kind::Table {
                    cols: v.get("cols").and_then(Value::as_u64).unwrap_or(1).max(1) as usize,
                    rows,
                }
            }
            "input" => Kind::Input {
                kind: text(v, "kind"),
                name: text(v, "name"),
                value: match v.get("value") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => String::new(),
                },
                placeholder: text(v, "placeholder"),
            },
            "select" => Kind::Select {
                name: text(v, "name"),
                value: text(v, "value"),
                options: match v.get("options") {
                    Some(Value::Array(a)) => a
                        .iter()
                        .map(|o| (text(o, "value"), text(o, "label")))
                        .collect(),
                    _ => Vec::new(),
                },
                segmented: v.get("style").and_then(Value::as_str) == Some("segmented"),
            },
            "toggle" => Kind::Toggle {
                name: text(v, "name"),
                value: v.get("value").and_then(Value::as_bool) == Some(true),
                runs: runs(v.get("runs")),
            },
            "tabs" => Kind::Tabs {
                titles: match v.get("titles") {
                    Some(Value::Array(a)) => a
                        .iter()
                        .map(|t| t.as_str().unwrap_or_default().to_string())
                        .collect(),
                    _ => Vec::new(),
                },
                picked: v.get("picked").and_then(Value::as_u64).unwrap_or(0) as usize,
            },
            "details" => Kind::Details {
                open: v.get("open").and_then(Value::as_bool) == Some(true),
                summary: runs(v.get("summary")),
            },
            "progress" => Kind::Progress {
                value: num(v, "value").unwrap_or(0.0).clamp(0.0, 1.0),
                color: v.get("color").and_then(Color::of),
            },
            "ring" => Kind::Ring {
                value: num(v, "value").unwrap_or(0.0).clamp(0.0, 1.0),
                size: num(v, "size").unwrap_or(64.0),
                width: num(v, "width").unwrap_or(6.0),
                color: v.get("color").and_then(Color::of),
            },
            "md" => Kind::Md {
                text: text(v, "text"),
            },
            "code" => Kind::Code {
                text: text(v, "text"),
            },
            _ => Kind::Other,
        };
        let mut variants = Vec::new();
        if let Some(Value::Object(o)) = v.get("v") {
            for (k, s) in o {
                variants.push((k.clone(), Style::of(s)));
            }
        }
        Some(Node {
            id: text(v, "id"),
            kind,
            s: Style::of(v.get("s").unwrap_or(&Value::Null)),
            v: variants,
            c,
            tip: v.get("tip").and_then(Value::as_str).map(str::to_string),
            press: v.get("press").and_then(Press::of),
        })
    }

    /// The fields in this node and inside it, in order, for the form it's in.
    fn fields(&self, out: &mut Vec<Field>) {
        let field = |name: &str, start: Value| Field {
            node: self.id.clone(),
            name: name.to_string(),
            start,
        };
        match &self.kind {
            Kind::Input { name, value, .. } if !name.is_empty() => {
                out.push(field(name, Value::String(value.clone())))
            }
            Kind::Select { name, value, .. } if !name.is_empty() => {
                out.push(field(name, Value::String(value.clone())))
            }
            Kind::Toggle { name, value, .. } if !name.is_empty() => {
                out.push(field(name, Value::Bool(*value)))
            }
            Kind::Table { rows, .. } => {
                for c in rows.iter().flatten().flat_map(|cell| &cell.c) {
                    c.fields(out);
                }
            }
            _ => {}
        }
        for c in &self.c {
            c.fields(out);
        }
    }
}

/// What a form that replies sends: its fields as lines, `Name: value`, in order.
pub fn reply_lines(fields: &[(String, Value)]) -> String {
    fields
        .iter()
        .map(|(name, v)| {
            let said = match v {
                Value::String(s) => s.clone(),
                Value::Bool(true) => "yes".to_string(),
                Value::Bool(false) => "no".to_string(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            format!("{name}: {said}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_a_view() {
        let v = View::of(&json!({"id": "v1", "title": "Hi", "width": "fit", "rev": 2, "tree":
            {"t": "box", "id": "n0", "s": {"display": "flex", "dir": "col", "gap": [12, 12], "bg": "@raised/0.5", "p": [4, 8, 4, 8]},
             "v": {"hover": {"bg": "@hover"}},
             "c": [{"t": "text", "id": "n1", "runs": [{"text": "Hello "}, {"text": "you", "b": true, "href": "https://loom.rip"}]}]}}))
        .unwrap();
        assert_eq!(v.width, Width::Fit);
        assert_eq!(v.tree.s.gap, Some([12.0, 12.0]));
        assert_eq!(
            v.tree.s.bg,
            Some(Paint::Color(Color::Token("raised".into(), 0.5)))
        );
        assert_eq!(v.tree.v[0].0, "hover");
        let Kind::Text { runs } = &v.tree.c[0].kind else {
            panic!("not text")
        };
        assert_eq!(runs[1].bold, Some(700.0));
        assert_eq!(runs[1].href.as_deref(), Some("https://loom.rip"));
    }

    #[test]
    fn a_form_knows_its_fields() {
        let v = View::of(&json!({"tree": {"t": "box", "id": "n0", "form": {"action": "reply"}, "c": [
            {"t": "input", "id": "n1", "name": "From", "value": "Oslo"},
            {"t": "box", "id": "n2", "c": [{"t": "toggle", "id": "n3", "name": "Bike", "value": false}]},
            {"t": "box", "id": "n4", "press": {"submit": true}}]}}))
        .unwrap();
        let Kind::Box { form: Some(f), .. } = &v.tree.kind else {
            panic!("no form")
        };
        let names: Vec<&str> = f.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["From", "Bike"]);
        assert_eq!(
            reply_lines(&[("From".into(), json!("Oslo")), ("Bike".into(), json!(true))]),
            "From: Oslo\nBike: yes"
        );
    }

    #[test]
    fn draws_nothing_past_its_limits() {
        let mut deep = json!({"t": "box", "id": "n"});
        for _ in 0..70 {
            deep = json!({"t": "box", "id": "n", "c": [deep]});
        }
        assert!(View::of(&json!({"tree": deep})).is_none());
    }

    #[test]
    fn reads_the_gallery() {
        // Every example the instance builds reads, when the gallery's trees are there
        // (tests/weft/build.calx writes them to WEFT_IR).
        let Ok(dir) = std::env::var("WEFT_IR") else {
            return;
        };
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert!(View::of(&v).is_some(), "{}", path.display());
        }
    }
}
