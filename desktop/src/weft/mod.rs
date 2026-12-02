//! Weft's tree, as the instance sends it for a view (docs/weft-ir.md), read once when
//! the message comes, and drawn natively by `draw` (PLAN.md, "Weft"). Nothing here
//! decides anything: the instance built, checked and resolved the view, and this only
//! holds it in types the renderer reads fast.

pub mod draw;
pub mod logic;
mod paint;
pub mod picks;

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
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
    /// Its own keyframes, by name, for `anim`.
    pub keyframes: HashMap<String, Vec<Key>>,
    /// How many times it has changed.
    pub rev: i64,
    /// Whether it has a script, run on the instance, which wants to know it's on screen.
    pub logic: bool,
    /// Why its script stopped, when it has: it shows its last tree with this under it.
    pub stopped: Option<String>,
    /// Its tree as it came, hashed, so a message with the same view compares equal.
    sum: u64,
}

impl PartialEq for View {
    fn eq(&self, other: &View) -> bool {
        self.sum == other.sum
    }
}

/// The files the pictures in `n` and what's in it show, each once.
fn pictures_in(n: &Node, out: &mut Vec<String>) {
    if let Kind::Img { file, .. } = &n.kind {
        if !file.is_empty() && !out.contains(file) {
            out.push(file.clone());
        }
    }
    if let Kind::Draw { ops, .. } = &n.kind {
        for op in ops.iter() {
            if let Op::Image { file, .. } = op {
                if !out.contains(file) {
                    out.push(file.clone());
                }
            }
        }
    }
    if let Kind::Table { rows, .. } = &n.kind {
        for c in rows.iter().flatten().flat_map(|cell| &cell.c) {
            pictures_in(c, out);
        }
    }
    for c in &n.c {
        pictures_in(c, out);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    Fill,
    Fit,
    Px(f32),
}

impl View {
    /// The person's files its pictures show, by SHA-256, each once: what the app
    /// fetches for it, whole, as the iPhone does.
    pub fn pictures(&self) -> Vec<String> {
        let mut out = Vec::new();
        pictures_in(&self.tree, &mut out);
        out
    }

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
            keyframes: keyframes(v.get("keyframes")),
            rev: v.get("rev").and_then(Value::as_i64).unwrap_or(0),
            logic: v.get("logic").and_then(Value::as_bool) == Some(true),
            stopped: stopped(v),
            sum: h.finish(),
        })
    }

    /// The view after `view.changed` (protocol.md, "Views"): its new tree where one came,
    /// at its new `rev`. None for a change older than what it shows, or a tree that
    /// can't be drawn. Its `state` and `data` are the instance's: the tree has them.
    pub fn changed(&self, f: &Value) -> Option<View> {
        let rev = f.get("rev").and_then(Value::as_i64).unwrap_or(self.rev);
        if rev < self.rev {
            return None;
        }
        let tree = match f.get("tree") {
            Some(t) => {
                let mut count = 0;
                Node::of(t, 0, &mut count)?
            }
            None => self.tree.clone(),
        };
        let mut h = DefaultHasher::new();
        self.sum.hash(&mut h);
        f.to_string().hash(&mut h);
        Some(View {
            id: self.id.clone(),
            width: self.width,
            tree,
            keyframes: match f.get("keyframes") {
                Some(k) => keyframes(Some(k)),
                None => self.keyframes.clone(),
            },
            rev,
            logic: self.logic,
            stopped: if f.get("stopped").is_some() {
                stopped(f)
            } else {
                self.stopped.clone()
            },
            sum: h.finish(),
        })
    }

    /// This view with the tree the instance gave for the person's filters and sorts
    /// (`view.filter`), or none when it can't be drawn.
    pub fn with_tree(&self, tree: &Value) -> Option<View> {
        let mut count = 0;
        let node = Node::of(tree, 0, &mut count)?;
        let mut h = DefaultHasher::new();
        self.sum.hash(&mut h);
        tree.to_string().hash(&mut h);
        Some(View {
            id: self.id.clone(),
            width: self.width,
            tree: node,
            keyframes: self.keyframes.clone(),
            rev: self.rev,
            logic: self.logic,
            stopped: self.stopped.clone(),
            sum: h.finish(),
        })
    }
}

fn stopped(v: &Value) -> Option<String> {
    v.get("stopped")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

fn text(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Words at `k`, when there are any.
fn words(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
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
    pub tf: Option<Tf>,
    pub tr: Option<Tr>,
    pub anim: Option<Anim>,
    pub enter: Option<Enter>,
}

/// An easing, as CSS's `cubic-bezier(x1, y1, x2, y2)`.
pub type Ease = [f32; 4];

pub const LINEAR: Ease = [0.0, 0.0, 1.0, 1.0];
/// CSS's `ease`, what a transition or an animation without one has.
pub const EASE: Ease = [0.25, 0.1, 0.25, 1.0];
pub const EASE_OUT: Ease = [0.0, 0.0, 0.58, 1.0];

/// An easing by its name in the tree (docs/weft-ir.md, "Style"), or `or`.
fn ease(v: &Value, or: Ease) -> Ease {
    match v.get("ease").and_then(Value::as_str) {
        Some("linear") => LINEAR,
        Some("in") | Some("ease-in") => [0.42, 0.0, 1.0, 1.0],
        Some("out") | Some("ease-out") => EASE_OUT,
        Some("in-out") | Some("ease-in-out") => [0.42, 0.0, 0.58, 1.0],
        Some("spring") => [0.34, 1.56, 0.64, 1.0],
        Some("ease") => EASE,
        _ => or,
    }
}

/// How far an easing has got at `t`, from 0 to 1 (more or less, for a spring).
pub fn eased(e: Ease, t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    if e == LINEAR {
        return t;
    }
    let [x1, y1, x2, y2] = e;
    let curve = |a: f32, b: f32, s: f32| {
        let r = 1.0 - s;
        3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
    };
    // The point along the curve whose x is t: Newton's steps, then halving if they stray.
    let mut s = t;
    for _ in 0..8 {
        let x = curve(x1, x2, s) - t;
        if x.abs() < 1e-5 {
            return curve(y1, y2, s);
        }
        let r = 1.0 - s;
        let dx = 3.0 * r * r * x1 + 6.0 * r * s * (x2 - x1) + 3.0 * s * s * (1.0 - x2);
        if dx.abs() < 1e-6 {
            break;
        }
        s -= x / dx;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    s = t;
    for _ in 0..30 {
        let x = curve(x1, x2, s);
        if (x - t).abs() < 1e-5 {
            break;
        }
        if x < t {
            lo = s;
        } else {
            hi = s;
        }
        s = (lo + hi) / 2.0;
    }
    curve(y1, y2, s)
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn lerp2(a: [f32; 2], b: [f32; 2], k: f32) -> [f32; 2] {
    [lerp(a[0], b[0], k), lerp(a[1], b[1], k)]
}

/// A move along one axis: pixels, and a fraction of the node's own size, as
/// `translate-y-2` and `-translate-y-1/2` say.
fn shift(v: &Value) -> Option<[f32; 2]> {
    match Len::of(v)? {
        Len::Px(p) => Some([p, 0.0]),
        Len::Pct(f) => Some([0.0, f]),
        Len::Full => Some([0.0, 1.0]),
        Len::Fit | Len::Auto => Some([0.0, 0.0]),
    }
}

fn pair_or_one(v: Option<&Value>) -> Option<[f32; 2]> {
    match v? {
        Value::Number(n) => {
            let n = n.as_f64()? as f32;
            Some([n, n])
        }
        a => {
            let n = nums(Some(a));
            (n.len() == 2).then(|| [n[0], n[1]])
        }
    }
}

/// A transform: moved by `tx` and `ty`, turned `rotate` degrees, scaled and skewed
/// (degrees), all about `origin`, fractions of its box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tf {
    pub tx: [f32; 2],
    pub ty: [f32; 2],
    pub rotate: f32,
    pub scale: [f32; 2],
    pub skew: [f32; 2],
    pub origin: [f32; 2],
}

impl Default for Tf {
    fn default() -> Tf {
        Tf {
            tx: [0.0, 0.0],
            ty: [0.0, 0.0],
            rotate: 0.0,
            scale: [1.0, 1.0],
            skew: [0.0, 0.0],
            origin: [0.5, 0.5],
        }
    }
}

impl Tf {
    fn of(v: &Value) -> Option<Tf> {
        if !v.is_object() {
            return None;
        }
        let mut t = Tf::default();
        t.read(v);
        if let Some(o) = pair_or_one(v.get("origin")) {
            t.origin = o;
        }
        Some(t)
    }

    /// What `v` says of a transform over this one: a style's `tf`, or a keyframe.
    fn read(&mut self, v: &Value) {
        if let Some(x) = v.get("tx").and_then(shift) {
            self.tx = x;
        }
        if let Some(y) = v.get("ty").and_then(shift) {
            self.ty = y;
        }
        if let Some(r) = num(v, "rotate") {
            self.rotate = r;
        }
        if let Some(s) = pair_or_one(v.get("scale")) {
            self.scale = s;
        }
        if let Some(s) = pair_or_one(v.get("skew")) {
            self.skew = s;
        }
    }

    /// Whether it only moves the node, which any node can do.
    pub fn moves_only(&self) -> bool {
        self.rotate == 0.0 && self.scale == [1.0, 1.0] && self.skew == [0.0, 0.0]
    }

    /// How far it moves a node `w` by `h`, with `scale` for its pixels.
    pub fn offset(&self, w: f32, h: f32, scale: f32) -> (f32, f32) {
        (
            self.tx[0] * scale + self.tx[1] * w,
            self.ty[0] * scale + self.ty[1] * h,
        )
    }

    /// Its turn, scale and skew about its origin in the box at (x, y), `w` by `h`, as
    /// a matrix as SVG's, or none when it has none.
    pub fn matrix(&self, x: f32, y: f32, w: f32, h: f32) -> Option<[f32; 6]> {
        if self.moves_only() {
            return None;
        }
        let (ox, oy) = (x + self.origin[0] * w, y + self.origin[1] * h);
        let (sin, cos) = self.rotate.to_radians().sin_cos();
        let [sx, sy] = self.scale;
        let (kx, ky) = (
            self.skew[0].to_radians().tan(),
            self.skew[1].to_radians().tan(),
        );
        // rotate · scale · skew, as CSS's transform list says them.
        let rs = [cos * sx, sin * sx, -sin * sy, cos * sy];
        let a = rs[0] + rs[2] * ky;
        let b = rs[1] + rs[3] * ky;
        let c = rs[0] * kx + rs[2];
        let d = rs[1] * kx + rs[3];
        Some([a, b, c, d, ox - (a * ox + c * oy), oy - (b * ox + d * oy)])
    }

    /// This one `k` of the way to `b`.
    pub fn mix(&self, b: &Tf, k: f32) -> Tf {
        Tf {
            tx: lerp2(self.tx, b.tx, k),
            ty: lerp2(self.ty, b.ty, k),
            rotate: lerp(self.rotate, b.rotate, k),
            scale: lerp2(self.scale, b.scale, k),
            skew: lerp2(self.skew, b.skew, k),
            origin: b.origin,
        }
    }
}

/// A transition: what eases between a node's styles, how long it takes and after what.
#[derive(Clone, Debug, PartialEq)]
pub struct Tr {
    pub colors: bool,
    pub opacity: bool,
    pub transform: bool,
    pub ms: f32,
    pub ease: Ease,
    pub delay: f32,
}

impl Tr {
    fn of(v: &Value) -> Option<Tr> {
        if !v.is_object() {
            return None;
        }
        let props: Vec<&str> = match v.get("props") {
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
            _ => vec!["colors"],
        };
        Some(Tr {
            colors: props.contains(&"colors"),
            opacity: props.contains(&"opacity"),
            transform: props.contains(&"transform"),
            ms: num(v, "ms").unwrap_or(150.0).max(0.0),
            ease: ease(v, EASE),
            delay: num(v, "delay").unwrap_or(0.0).max(0.0),
        })
    }
}

/// An animation: one of the view's keyframes, or loom's own, played `iter` times (as
/// often as it likes when infinite), each `ms` long, after `delay`.
#[derive(Clone, Debug, PartialEq)]
pub struct Anim {
    pub name: String,
    pub ms: f32,
    pub ease: Ease,
    pub delay: f32,
    pub iter: f32,
    pub dir: String,
}

impl Anim {
    fn of(v: &Value) -> Option<Anim> {
        Some(Anim {
            name: v.get("name")?.as_str()?.to_string(),
            ms: num(v, "ms").unwrap_or(1000.0).max(0.0),
            ease: ease(v, EASE),
            delay: num(v, "delay").unwrap_or(0.0),
            iter: match v.get("iter") {
                Some(Value::String(s)) if s == "inf" => f32::INFINITY,
                Some(n) => n.as_f64().map(|n| n as f32).unwrap_or(1.0).max(0.0),
                None => 1.0,
            },
            dir: text(v, "dir"),
        })
    }

    /// Where it is `ms` after it started, as a fraction of its keyframes, or none while
    /// it waits out its delay and once it's done, when the node is as its style says.
    pub fn phase(&self, ms: f32) -> Option<f32> {
        let t = ms - self.delay;
        if t < 0.0 || self.ms <= 0.0 {
            return None;
        }
        let n = t / self.ms;
        if n >= self.iter {
            return None;
        }
        let (k, f) = (n.floor(), n - n.floor());
        let odd = (k as i64) % 2 == 1;
        Some(match self.dir.as_str() {
            "reverse" => 1.0 - f,
            "alternate" if odd => 1.0 - f,
            "alternate-reverse" if !odd => 1.0 - f,
            _ => f,
        })
    }

    /// Whether it's still to play, or playing, `ms` after it started.
    pub fn going(&self, ms: f32) -> bool {
        self.iter.is_infinite() || ms - self.delay < self.ms * self.iter
    }
}

/// An entrance, played once when the node first shows: from these to its own style.
#[derive(Clone, Debug, PartialEq)]
pub struct Enter {
    pub fade: f32,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub ms: f32,
    pub ease: Ease,
}

impl Enter {
    fn of(v: &Value) -> Option<Enter> {
        if !v.is_object() {
            return None;
        }
        Some(Enter {
            fade: num(v, "fade").unwrap_or(1.0).clamp(0.0, 1.0),
            x: num(v, "x").unwrap_or(0.0),
            y: num(v, "y").unwrap_or(0.0),
            scale: num(v, "scale").unwrap_or(1.0),
            ms: num(v, "ms").unwrap_or(200.0).max(0.0),
            ease: ease(v, EASE_OUT),
        })
    }
}

/// A keyframe: at what fraction of the animation, what it says, and how the stretch
/// after it eases, when not as the animation does.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub at: f32,
    pub opacity: Option<f32>,
    pub tx: Option<[f32; 2]>,
    pub ty: Option<[f32; 2]>,
    pub rotate: Option<f32>,
    pub scale: Option<[f32; 2]>,
    pub skew: Option<[f32; 2]>,
    pub bg: Option<Color>,
    pub fg: Option<Color>,
    pub bc: Option<Color>,
    pub w: Option<f32>,
    pub h: Option<f32>,
    pub ease: Option<Ease>,
}

const KEY: Key = Key {
    at: 0.0,
    opacity: None,
    tx: None,
    ty: None,
    rotate: None,
    scale: None,
    skew: None,
    bg: None,
    fg: None,
    bc: None,
    w: None,
    h: None,
    ease: None,
};

/// loom's own animations, as Weft's web renderer has them (design/weft.js).
const SPIN: [Key; 1] = [Key {
    at: 1.0,
    rotate: Some(360.0),
    ..KEY
}];
const PULSE: [Key; 1] = [Key {
    at: 0.5,
    opacity: Some(0.5),
    ..KEY
}];
const BOUNCE: [Key; 3] = [
    Key {
        at: 0.0,
        ty: Some([0.0, -0.25]),
        ease: Some([0.8, 0.0, 1.0, 1.0]),
        ..KEY
    },
    Key {
        at: 0.5,
        ty: Some([0.0, 0.0]),
        ease: Some([0.0, 0.0, 0.2, 1.0]),
        ..KEY
    },
    Key {
        at: 1.0,
        ty: Some([0.0, -0.25]),
        ease: Some([0.8, 0.0, 1.0, 1.0]),
        ..KEY
    },
];
const PING: [Key; 2] = [
    Key {
        at: 0.75,
        scale: Some([2.0, 2.0]),
        opacity: Some(0.0),
        ..KEY
    },
    Key {
        at: 1.0,
        scale: Some([2.0, 2.0]),
        opacity: Some(0.0),
        ..KEY
    },
];
const SHIMMER: [Key; 3] = [
    Key {
        at: 0.0,
        opacity: Some(1.0),
        ..KEY
    },
    Key {
        at: 0.5,
        opacity: Some(0.55),
        ..KEY
    },
    Key {
        at: 1.0,
        opacity: Some(1.0),
        ..KEY
    },
];

/// loom's own keyframes by name.
pub fn own_keys(name: &str) -> Option<&'static [Key]> {
    Some(match name {
        "spin" => &SPIN,
        "pulse" => &PULSE,
        "bounce" => &BOUNCE,
        "ping" => &PING,
        "shimmer" => &SHIMMER,
        _ => return None,
    })
}

impl Key {
    fn of(v: &Value) -> Option<Key> {
        let at = v.get(0)?.as_f64()? as f32;
        let s = v.get(1)?;
        // A transform's parts, at the top or in a `tf`.
        let inner = s.get("tf");
        let mut tf = Tf::default();
        tf.read(s);
        if let Some(i) = inner {
            tf.read(i);
        }
        let has = |k: &str| s.get(k).is_some() || inner.is_some_and(|i| i.get(k).is_some());
        let color = |k: &str| s.get(k).and_then(Color::of);
        let px = |k: &str| match s.get(k).and_then(Len::of) {
            Some(Len::Px(p)) => Some(p),
            _ => None,
        };
        Some(Key {
            at: at.clamp(0.0, 1.0),
            opacity: num(s, "opacity"),
            tx: has("tx").then_some(tf.tx),
            ty: has("ty").then_some(tf.ty),
            rotate: has("rotate").then_some(tf.rotate),
            scale: has("scale").then_some(tf.scale),
            skew: has("skew").then_some(tf.skew),
            bg: color("bg"),
            fg: color("fg"),
            bc: color("bc"),
            w: px("w"),
            h: px("h"),
            ease: None,
        })
    }
}

/// The view's own keyframes, by name, each in order.
fn keyframes(v: Option<&Value>) -> HashMap<String, Vec<Key>> {
    let mut out = HashMap::new();
    if let Some(Value::Object(o)) = v {
        for (name, frames) in o {
            let Value::Array(a) = frames else {
                continue;
            };
            let mut keys: Vec<Key> = a.iter().filter_map(Key::of).collect();
            keys.sort_by(|a, b| a.at.total_cmp(&b.at));
            out.insert(name.clone(), keys);
        }
    }
    out
}

/// A property through an animation's keyframes at `p`, from 0 to 1: from frame to frame,
/// each stretch eased as its first frame says or as the animation does, with the node's
/// own value (`own`) at the start and end where no frame says it. None when no frame
/// says it.
pub fn track<T: Copy>(
    keys: &[Key],
    get: impl Fn(&Key) -> Option<T>,
    own: Option<T>,
    p: f32,
    ease: Ease,
    mix: impl Fn(T, T, f32) -> T,
) -> Option<T> {
    let mut pts: Vec<(f32, T, Ease)> = keys
        .iter()
        .filter_map(|k| Some((k.at, get(k)?, k.ease.unwrap_or(ease))))
        .collect();
    let (first, last) = (pts.first()?.0, pts.last()?.0);
    if let Some(o) = own {
        if first > 0.0 {
            pts.insert(0, (0.0, o, ease));
        }
        if last < 1.0 {
            pts.push((1.0, o, ease));
        }
    }
    if p <= pts[0].0 {
        return Some(pts[0].1);
    }
    for w in pts.windows(2) {
        let ((a_at, a, e), (b_at, b, _)) = (w[0], w[1]);
        if p <= b_at {
            let span = b_at - a_at;
            let t = if span > 0.0 { (p - a_at) / span } else { 1.0 };
            return Some(mix(a, b, eased(e, t)));
        }
    }
    pts.last().map(|x| x.1)
}

/// `track` for a number.
pub fn track_num(
    keys: &[Key],
    get: impl Fn(&Key) -> Option<f32>,
    own: Option<f32>,
    p: f32,
    ease: Ease,
) -> Option<f32> {
    track(keys, get, own, p, ease, lerp)
}

/// `track` for a pair.
pub fn track_pair(
    keys: &[Key],
    get: impl Fn(&Key) -> Option<[f32; 2]>,
    own: [f32; 2],
    p: f32,
    ease: Ease,
) -> Option<[f32; 2]> {
    track(keys, get, Some(own), p, ease, lerp2)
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
            tf: v.get("tf").and_then(Tf::of),
            tr: v.get("tr").and_then(Tr::of),
            anim: v.get("anim").and_then(Anim::of),
            enter: v.get("enter").and_then(Enter::of),
        }
    }

    /// This style with `b`'s over it, where `b` says something.
    pub fn with(&self, b: &Style) -> Style {
        let mut a = self.clone();
        over!(a, b; display, dir, wrap, gap, align, justify, self_align, content, grow, shrink,
            basis, cols, rows, col, row, abs, inset, w, h, minw, minh, maxw, maxh, aspect, p, m,
            overflow, bg, fg, bw, bc, bs, r, ring, shadow, opacity, size, weight, mono, italic,
            lh, lhpx, talign, case, deco, clamp, ws, group, tf, tr, anim, enter);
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
    /// Its box, the node a handler hears it from.
    pub node: String,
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
    /// A canvas's picture: one of the person's files, by SHA-256, in the rect
    /// `x, y, w, h`.
    Image {
        file: String,
        r: [f32; 4],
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
                    "image" => {
                        let file = text(o, "file");
                        if file.is_empty() {
                            return None;
                        }
                        Op::Image {
                            file,
                            r: [
                                num(o, "x").unwrap_or(0.0),
                                num(o, "y").unwrap_or(0.0),
                                num(o, "w").unwrap_or(0.0),
                                num(o, "h").unwrap_or(0.0),
                            ],
                        }
                    }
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

/// How wide a cell across `span` columns from `at` must be: those columns' least
/// widths and the gaps between them.
pub fn spans_least(mins: &[f32], at: usize, span: usize, gap: f32) -> f32 {
    let end = (at + span.max(1)).min(mins.len());
    let taken = mins.get(at..end).unwrap_or(&[]);
    taken.iter().sum::<f32>() + gap * taken.len().saturating_sub(1) as f32
}

/// A table's row: its cells, each with what's in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub c: Vec<Node>,
    pub s: Style,
    pub span: usize,
    /// A head cell's column, which a click sorts its table by.
    pub sort: Option<String>,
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
        /// Each column's least width, which keeps its words whole, when the table
        /// scrolls sideways once they don't fit (`scroll: "x"`); empty otherwise.
        mins: Vec<f32>,
    },
    Input {
        kind: String,
        name: String,
        value: String,
        placeholder: String,
        /// A range's least, most and step: 0, 100 and 1 where it doesn't say.
        range: (f64, f64, f64),
    },
    Select {
        name: String,
        value: String,
        /// Each option's value as words, and its label.
        options: Vec<(String, String)>,
        /// Each option's value as it came, a number or words, which a handler is sent.
        values: Vec<Value>,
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
    /// A field's handler, which hears its new value as it changes.
    pub on: Option<String>,
    /// The data a `select`, `segmented` or search field filters, as `name.field`.
    pub filter: Option<String>,
    /// A field locked, as an answered view has it (docs/weft-ir.md): it shows its value
    /// and takes no input.
    pub disabled: bool,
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
                    Arc::new(Form {
                        node: text(v, "id"),
                        press,
                        fields,
                    })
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
                                    sort: words(cell, "sort"),
                                });
                            }
                        }
                        rows.push(cells);
                    }
                }
                let cols = v.get("cols").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
                let mins = match (v.get("scroll").and_then(Value::as_str), v.get("mins")) {
                    (Some("x"), Some(Value::Array(m))) => (0..cols)
                        .map(|i| m.get(i).and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as f32)
                        .collect(),
                    _ => Vec::new(),
                };
                Kind::Table { cols, rows, mins }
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
                range: {
                    let f = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
                    let min = f("min").unwrap_or(0.0);
                    let most = f("max").unwrap_or(100.0).max(min);
                    (min, most, f("step").filter(|s| *s > 0.0).unwrap_or(1.0))
                },
            },
            "select" => {
                let options: &[Value] = match v.get("options") {
                    Some(Value::Array(a)) => a,
                    _ => &[],
                };
                let raw = |o: &Value| o.get("value").cloned().unwrap_or(Value::Null);
                Kind::Select {
                    name: text(v, "name"),
                    value: logic::plain(v.get("value").unwrap_or(&Value::Null)),
                    options: options
                        .iter()
                        .map(|o| (logic::plain(&raw(o)), text(o, "label")))
                        .collect(),
                    values: options.iter().map(raw).collect(),
                    segmented: v.get("style").and_then(Value::as_str) == Some("segmented"),
                }
            }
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
            on: words(v, "on"),
            filter: words(v, "filter"),
            disabled: v.get("disabled") == Some(&Value::Bool(true)),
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
    fn hovering_bars_across_finds_the_row() {
        // Two steps' bars across, the first at the top (shared/weft/chart.calx): a tip
        // is found by how far up the plot the pointer is, whatever it is across.
        let ch = Chart::of(&json!({"t": "chart", "id": "n1", "kind": "hbar",
            "series": [{"name": "s", "mark": "bar", "bars": [[0, 0.78, 0.57, 0.93], [0, 0.31, 0.07, 0.43]]}],
            "tips": [{"at": 0.75, "title": "Before today", "values": ["235 s"]},
                     {"at": 0.25, "title": "+ vanilla cache", "values": ["31 s"]}]}));
        assert_eq!(super::paint::tip_at(&ch, 0.1, 0.8), Some(0));
        assert_eq!(super::paint::tip_at(&ch, 0.9, 0.8), Some(0));
        assert_eq!(super::paint::tip_at(&ch, 0.1, 0.2), Some(1));
        // A chart of columns still goes by how far across.
        let cols = Chart::of(&json!({"t": "chart", "id": "n2", "kind": "bar",
            "tips": [{"at": 0.25, "title": "a", "values": []}, {"at": 0.75, "title": "b", "values": []}]}));
        assert_eq!(super::paint::tip_at(&cols, 0.1, 0.8), Some(0));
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
    fn reads_a_ranges_ends_and_step() {
        let v = View::of(&json!({"tree": {"t": "box", "id": "n0", "c": [
            {"t": "input", "id": "n1", "kind": "range", "name": "Loan", "value": 3, "min": 1, "max": 10, "step": 0.5},
            {"t": "input", "id": "n2", "kind": "range", "min": 20, "max": 5, "step": 0},
            {"t": "input", "id": "n3", "kind": "range"}]}}))
        .unwrap();
        let ranges: Vec<_> = v
            .tree
            .c
            .iter()
            .map(|n| match &n.kind {
                Kind::Input { value, range, .. } => (value.as_str(), *range),
                _ => panic!("not a field"),
            })
            .collect();
        // A most under its least is its least, and a step that isn't one is 1.
        assert_eq!(
            ranges,
            [
                ("3", (1.0, 10.0, 0.5)),
                ("", (20.0, 20.0, 1.0)),
                ("", (0.0, 100.0, 1.0))
            ]
        );
    }

    #[test]
    fn reads_what_a_views_logic_hears() {
        let v = View::of(&json!({"id": "v1", "rev": 7, "logic": true, "stopped": "This view stopped: it took too long",
            "tree": {"t": "box", "id": "n0", "form": {"handler": "h4"}, "c": [
                {"t": "select", "id": "n1", "style": "segmented", "value": 15, "on": "h1",
                 "options": [{"value": 10, "label": "10%"}, {"value": 15, "label": "15%"}]},
                {"t": "box", "id": "n2", "press": {"handler": "h2"}}]}}))
        .unwrap();
        assert!(v.logic && v.rev == 7);
        assert_eq!(
            v.stopped.as_deref(),
            Some("This view stopped: it took too long")
        );
        let Kind::Box { form: Some(f), .. } = &v.tree.kind else {
            panic!("no form")
        };
        assert_eq!(
            (f.node.as_str(), &f.press),
            ("n0", &Press::Handler("h4".into()))
        );
        let n = &v.tree.c[0];
        assert_eq!(n.on.as_deref(), Some("h1"));
        let Kind::Select {
            value,
            options,
            values,
            ..
        } = &n.kind
        else {
            panic!("not a select")
        };
        // Shown and compared as words, sent as the numbers they are.
        assert_eq!(value, "15");
        assert_eq!(options[0], ("10".to_string(), "10%".to_string()));
        assert_eq!(values, &[json!(10), json!(15)]);
        assert_eq!(v.tree.c[1].press, Some(Press::Handler("h2".into())));
    }

    #[test]
    fn reads_filters_and_sortable_columns() {
        let v = View::of(&json!({"id": "v1", "rev": 3, "tree": {"t": "box", "id": "n0", "c": [
            {"t": "select", "id": "n1", "style": "segmented", "filter": "sales.region",
             "options": [{"value": "EU", "label": "EU"}]},
            {"t": "input", "id": "n2", "kind": "search", "filter": "sales.name"},
            {"t": "table", "id": "n3", "cols": 2, "rows": [
                {"head": true, "cells": [{"head": true, "sort": "day", "c": []}, {"head": true, "c": []}]}]}]}}))
        .unwrap();
        assert_eq!(v.tree.c[0].filter.as_deref(), Some("sales.region"));
        assert_eq!(v.tree.c[1].filter.as_deref(), Some("sales.name"));
        let Kind::Table { rows, .. } = &v.tree.c[2].kind else {
            panic!("not a table")
        };
        assert_eq!(rows[0][0].sort.as_deref(), Some("day"));
        assert_eq!(rows[0][1].sort, None);
        // The instance's tree for the picks, in the same view.
        let f = v
            .with_tree(&json!({"t": "box", "id": "n0", "c": [{"t": "text", "id": "n9"}]}))
            .unwrap();
        assert_eq!((f.id.as_str(), f.rev), ("v1", 3));
        assert_eq!(f.tree.c[0].id, "n9");
        assert!(f != v);
        // `view.changed` with the view's rows as well as its tree takes the tree.
        let c = v
            .changed(&json!({"rev": 4, "tree": {"t": "box", "id": "n0"}, "data": {"sales": [{"day": 1}]}}))
            .unwrap();
        assert_eq!((c.rev, c.tree.c.len()), (4, 0));
    }

    #[test]
    fn a_table_that_scrolls_keeps_its_columns_least_widths() {
        let table = |t: Value| {
            let v = View::of(&json!({"tree": {"t": "box", "id": "n0", "c": [t]}})).unwrap();
            match &v.tree.c[0].kind {
                Kind::Table { mins, .. } => mins.clone(),
                _ => panic!("not a table"),
            }
        };
        let rows = json!([{"cells": [{"c": []}, {"c": []}, {"c": []}]}]);
        assert_eq!(
            table(
                json!({"t": "table", "id": "t0", "cols": 3, "rows": rows, "mins": [110, 88], "scroll": "x"})
            ),
            vec![110.0, 88.0, 0.0]
        );
        // Without `scroll`, as an older instance sends it, its columns are even.
        assert!(table(
            json!({"t": "table", "id": "t0", "cols": 3, "rows": rows, "mins": [110, 88]})
        )
        .is_empty());
        let mins = [110.0, 88.0, 40.0];
        assert_eq!(spans_least(&mins, 1, 1, 8.0), 88.0);
        assert_eq!(spans_least(&mins, 0, 3, 8.0), 254.0);
        assert_eq!(spans_least(&mins, 2, 2, 8.0), 40.0);
        assert_eq!(spans_least(&mins, 3, 1, 8.0), 0.0);
    }

    #[test]
    fn reads_motion() {
        let v = View::of(&json!({"keyframes": {"breathe": [
                [1, {"scale": [1, 1]}], [0, {"scale": [1, 1], "opacity": 0.5}], [0.5, {"scale": [1.2, 1.2], "bg": "@accent"}]]},
            "tree": {"t": "box", "id": "n0", "s": {
                "tf": {"rotate": 45, "scale": [1.1, 1.1], "tx": 8, "ty": "-50%", "origin": [0, 1]},
                "tr": {"props": ["colors", "opacity"], "ms": 200, "ease": "spring", "delay": 50},
                "anim": {"name": "breathe", "ms": 3000, "ease": "in-out", "iter": "inf", "dir": "alternate"},
                "enter": {"fade": 0, "y": 8, "ms": 300}}}}))
        .unwrap();
        let s = &v.tree.s;
        let tf = s.tf.unwrap();
        assert_eq!(tf.rotate, 45.0);
        assert_eq!(tf.scale, [1.1, 1.1]);
        assert_eq!(tf.tx, [8.0, 0.0]);
        assert_eq!(tf.ty, [0.0, -0.5]);
        assert_eq!(tf.origin, [0.0, 1.0]);
        assert_eq!(tf.offset(100.0, 40.0, 1.0), (8.0, -20.0));
        let tr = s.tr.as_ref().unwrap();
        assert!(tr.colors && tr.opacity && !tr.transform);
        assert_eq!((tr.ms, tr.delay), (200.0, 50.0));
        let a = s.anim.as_ref().unwrap();
        assert_eq!(a.name, "breathe");
        assert!(a.iter.is_infinite());
        assert_eq!(a.dir, "alternate");
        let e = s.enter.as_ref().unwrap();
        assert_eq!(
            (e.fade, e.y, e.x, e.scale, e.ms),
            (0.0, 8.0, 0.0, 1.0, 300.0)
        );
        // Keyframes in order, with only what each says.
        let k = &v.keyframes["breathe"];
        assert_eq!(k.iter().map(|k| k.at).collect::<Vec<_>>(), [0.0, 0.5, 1.0]);
        assert_eq!(k[0].opacity, Some(0.5));
        assert_eq!(k[1].opacity, None);
        assert_eq!(k[1].scale, Some([1.2, 1.2]));
        assert_eq!(k[1].rotate, None);
        assert_eq!(k[1].bg, Some(Color::Token("accent".into(), 1.0)));
        // A style without them has none.
        let plain = Style::of(&json!({"opacity": 0.5}));
        assert!(plain.tf.is_none() && plain.tr.is_none() && plain.anim.is_none());
        assert!(plain.enter.is_none());
    }

    #[test]
    fn plays_an_animation() {
        let a = Anim::of(&json!({"name": "spin", "ms": 1000, "iter": 2, "delay": 100})).unwrap();
        assert_eq!(a.phase(50.0), None);
        assert_eq!(a.phase(600.0), Some(0.5));
        assert_eq!(a.phase(2200.0), None);
        assert!(a.going(2000.0) && !a.going(2200.0));
        let back =
            Anim::of(&json!({"name": "x", "ms": 100, "iter": "inf", "dir": "alternate"})).unwrap();
        assert!((back.phase(125.0).unwrap() - 0.75).abs() < 1e-4);
        assert!((back.phase(25.0).unwrap() - 0.25).abs() < 1e-4);
        // Spin turns a whole turn, from where it was.
        let spin = own_keys("spin").unwrap();
        assert_eq!(
            track_num(spin, |k| k.rotate, Some(0.0), 0.25, LINEAR),
            Some(90.0)
        );
        // Pulse fades to half and back.
        let pulse = own_keys("pulse").unwrap();
        assert_eq!(
            track_num(pulse, |k| k.opacity, Some(1.0), 0.5, LINEAR),
            Some(0.5)
        );
        assert_eq!(
            track_num(pulse, |k| k.opacity, Some(1.0), 1.0, LINEAR),
            Some(1.0)
        );
        // What no keyframe says isn't animated.
        assert_eq!(track_num(pulse, |k| k.rotate, Some(0.0), 0.5, LINEAR), None);
    }

    #[test]
    fn eases_as_css_does() {
        assert_eq!(eased(LINEAR, 0.3), 0.3);
        assert_eq!(eased(EASE, 0.0), 0.0);
        assert_eq!(eased(EASE, 1.0), 1.0);
        // CSS's ease is about 0.8 halfway.
        assert!((eased(EASE, 0.5) - 0.8024).abs() < 0.01);
        // A spring overshoots.
        let spring = [0.34, 1.56, 0.64, 1.0];
        assert!(eased(spring, 0.6) > 1.0);
    }

    #[test]
    fn a_transform_turns_about_its_origin() {
        let tf = Tf {
            rotate: 90.0,
            ..Tf::default()
        };
        let m = tf.matrix(0.0, 0.0, 10.0, 10.0).unwrap();
        // The middle stays; the top left corner goes to the top right.
        let at = |x: f32, y: f32| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
        let (mx, my) = at(5.0, 5.0);
        assert!((mx - 5.0).abs() < 1e-4 && (my - 5.0).abs() < 1e-4);
        let (cx, cy) = at(0.0, 0.0);
        assert!((cx - 10.0).abs() < 1e-4 && cy.abs() < 1e-4);
        assert!(Tf::default().matrix(0.0, 0.0, 10.0, 10.0).is_none());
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
