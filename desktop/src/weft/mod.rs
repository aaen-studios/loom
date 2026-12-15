//! Weft's tree, as the instance sends it for a view (docs/weft-ir.md), read once when
//! the message comes, and drawn natively by `draw` (docs/weft.md, "Weft"). Nothing here
//! decides anything: the instance built, checked and resolved the view, and this only
//! holds it in types the renderer reads fast.

pub mod audio;
pub mod dates;
pub mod draw;
#[cfg(test)]
mod held_tests;
pub mod input;
pub mod logic;
pub mod map;
mod motion;
mod paint;
pub mod particles;
pub mod picks;
mod raster;
#[cfg(test)]
mod select_tests;
pub mod sound;
pub mod video;
mod words;
#[cfg(test)]
mod words_tests;
pub mod zoom;

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use serde_json::{json, Value};

/// The most nodes, deepness, ops in a drawing and points in a chart an app draws
/// (docs/weft-ir.md, "Limits").
/// The newest Weft version this renderer draws (docs/weft-spec.md), which `hello` says.
pub const VERSION: i64 = 2;
const MOST_NODES: usize = 5000;
const MOST_DEPTH: usize = 64;
const MOST_OPS: usize = 20000;
const MOST_POINTS: usize = 2000;
/// The most cells a side a pixels op has.
const MOST_SIDE: u32 = 256;

/// A view, as its block in a message keeps it.
#[derive(Debug)]
pub struct View {
    pub id: String,
    /// Its title, which a picture of it is named by.
    pub title: String,
    pub width: Width,
    pub tree: Node,
    /// Its own keyframes, by name, for `anim`.
    pub keyframes: HashMap<String, Vec<Key>>,
    /// How many times it has changed.
    pub rev: i64,
    /// Whether it has a script, run on the instance, which wants to know it's on screen.
    pub logic: bool,
    /// Whether it shows data from outside loom, which the instance reads again only while
    /// it's on screen, so it wants to know that too.
    pub outside: bool,
    /// What its data from outside waits on: the person's yes to reading a host.
    pub asks: Vec<Ask>,
    /// Why its script stopped, when it has: it shows its last tree with this under it.
    pub stopped: Option<String>,
    /// Its reminders, soonest first, which its menu lists (docs/weft-spec.md,
    /// "Reminders").
    pub reminders: Vec<Reminder>,
    /// Its tree as it came, which a frame's changes apply to.
    raw: Arc<Value>,
    /// The person's app it's open from (docs/weft-spec.md, "Apps"), whose one state it
    /// shows: `app.changed` changes it wherever it's open.
    pub app: Option<AppOf>,
    /// The theme it's drawn in whatever the app's (`scheme`): dark, light, or none to
    /// follow the app.
    pub dark: Option<bool>,
    /// Its sounds and sequencers (docs/weft-ir.md, "Sound"), which `audio` plays, and
    /// them as they came, hashed, so they're taken again only when they change.
    pub sounds: Arc<HashMap<String, sound::Sound>>,
    pub seqs: Arc<Vec<(String, sound::Seq)>>,
    pub sound_sum: u64,
    /// Its live badge, when it keeps itself up to date (protocol.md, "Live views").
    pub live: Option<Arc<crate::model::live_views::Live>>,
    /// Its tree as it came, hashed, so a message with the same view compares equal.
    pub(crate) sum: u64,
}

/// The app a view is open from: its id, name and Lucide icon, with the icon's ops.
#[derive(Clone, Debug, PartialEq)]
pub struct AppOf {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub icon_ops: Arc<Vec<Op>>,
}

impl AppOf {
    fn of(v: &Value) -> Option<AppOf> {
        let a = v.get("app")?;
        let id = text(a, "id");
        if id.is_empty() {
            return None;
        }
        Some(AppOf {
            id,
            name: text(a, "name"),
            icon: text(a, "icon"),
            icon_ops: icon_ops(a),
        })
    }
}

/// The ops of an app's icon (protocol.md, "Apps"), as an `icon` node has them: none
/// when they don't come or can't be drawn.
pub fn icon_ops(a: &Value) -> Arc<Vec<Op>> {
    Arc::new(ops(a.get("icon_ops")).unwrap_or_default())
}

/// An `app` block (protocol.md, "Apps"): the app the reply saved, which opens it, and
/// whether it's been removed since.
#[derive(Clone, Debug, PartialEq)]
pub struct AppChip {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub icon_ops: Arc<Vec<Op>>,
    pub agent: String,
    pub gone: bool,
}

impl AppChip {
    /// The block's `app`, or none without an id.
    pub fn of(b: &Value) -> Option<AppChip> {
        let a = b.get("app")?;
        let id = text(a, "id");
        if id.is_empty() {
            return None;
        }
        Some(AppChip {
            id,
            name: text(a, "name"),
            icon: text(a, "icon"),
            icon_ops: icon_ops(a),
            agent: text(a, "agent"),
            gone: a.get("gone").and_then(Value::as_bool) == Some(true),
        })
    }
}

/// A view's sounds and sequencers as `v` has them, and their hash.
fn sounds_of(
    v: &Value,
) -> (
    HashMap<String, sound::Sound>,
    Vec<(String, sound::Seq)>,
    u64,
) {
    let mut h = DefaultHasher::new();
    v.get("sounds").map(Value::to_string).hash(&mut h);
    v.get("seqs").map(Value::to_string).hash(&mut h);
    (
        sound::sounds(v.get("sounds")),
        sound::seqs(v.get("seqs")),
        h.finish(),
    )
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
    // A file field's pictures, drawn small in it.
    if let Kind::Input { files, .. } = &n.kind {
        for f in files {
            let picture = f
                .get("mime")
                .and_then(Value::as_str)
                .is_some_and(|m| m.starts_with("image/"));
            if let Some(sha) = f.get("file").and_then(Value::as_str).filter(|_| picture) {
                if !out.iter().any(|o| o == sha) {
                    out.push(sha.to_string());
                }
            }
        }
    }
    // A sound's or a video's file, and a video's poster.
    if let Kind::Media { file, poster, .. } = &n.kind {
        for f in [file, poster] {
            if !f.is_empty() && !out.contains(f) {
                out.push(f.clone());
            }
        }
    }
    if let Kind::Draw { ops, .. } = &n.kind {
        for op in ops.iter() {
            if let Op::Image { file, .. } | Op::Tiles { file, .. } = op {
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
    /// Whether it's drawn on a surface of its own, a card, a fill or a border round it,
    /// rather than bare on the chat, as a chart alone is: its root has one, or the one
    /// node its root holds, all the way down. A reply's thread sits beside a view with
    /// one, and goes by what comes after a bare one (`app::reply`).
    pub fn has_surface(&self) -> bool {
        let mut n = &self.tree;
        loop {
            let framed = |s: &Style| {
                s.bg.is_some()
                    || s.bw.is_some_and(|w| w.iter().any(|b| *b > 0.0))
                    || s.ring.is_some()
                    || s.shadow.as_ref().is_some_and(|sh| !sh.is_empty())
            };
            if framed(&n.s) || n.v.iter().any(|(_, s)| framed(s)) {
                return true;
            }
            match n.c.as_slice() {
                [only] => n = only,
                _ => return false,
            }
        }
    }

    /// Only a bare, fluid control group gets Loom's reply card. A chart's
    /// tooltips alone don't make it a control, nor does a script updating text.
    pub fn reply_card(&self) -> bool {
        fn controls(n: &Node) -> bool {
            n.press.is_some()
                || n.drop.is_some()
                || n.sort.is_some()
                || match &n.kind {
                    Kind::Input { .. }
                    | Kind::Select { .. }
                    | Kind::Toggle { .. }
                    | Kind::Tabs { .. }
                    | Kind::Box { form: Some(_), .. } => true,
                    Kind::Table { edit, rows, .. } => {
                        edit.is_some()
                            || rows
                                .iter()
                                .flatten()
                                .any(|cell| cell.c.iter().any(controls))
                    }
                    Kind::Chart(chart) => chart.pick.is_some() || chart.brush.is_some(),
                    _ => false,
                }
                || n.c.iter().any(controls)
        }
        self.width == Width::Fill
            && self.dark.is_none()
            && !self.has_surface()
            && (self.live.is_some() || controls(&self.tree))
    }

    /// The person's files its pictures show, by SHA-256, each once: what the app
    /// fetches for it, whole, as the iPhone does.
    pub fn pictures(&self) -> Vec<String> {
        let mut out = Vec::new();
        pictures_in(&self.tree, &mut out);
        // And the files its sounds play.
        for s in self.sounds.values() {
            if let sound::Src::File(sha) = &s.src {
                if !out.contains(sha) {
                    out.push(sha.clone());
                }
            }
        }
        out
    }

    /// The names its sounds' and videos' files are kept by, by SHA-256, for those the
    /// instance named: a player's system decoder goes by the name's end.
    pub fn media_names(&self) -> HashMap<String, String> {
        fn walk(n: &Node, out: &mut HashMap<String, String>) {
            if let Kind::Media { file, name, .. } = &n.kind {
                if !file.is_empty() && !name.is_empty() {
                    out.insert(file.clone(), name.clone());
                }
            }
            for c in &n.c {
                walk(c, out);
            }
        }
        let mut out = HashMap::new();
        walk(&self.tree, &mut out);
        out
    }

    /// The view a block's `view` holds, or none when it isn't one an app can draw.
    pub fn of(v: &Value) -> Option<View> {
        let raw = v.get("tree")?;
        let mut count = 0;
        let tree = Node::of(raw, 0, &mut count)?;
        let mut h = DefaultHasher::new();
        v.to_string().hash(&mut h);
        let (sounds, seqs, sound_sum) = sounds_of(v);
        Some(View {
            raw: Arc::new(raw.clone()),
            sounds: Arc::new(sounds),
            seqs: Arc::new(seqs),
            sound_sum,
            id: text(v, "id"),
            title: text(v, "title"),
            width: match v.get("width") {
                Some(Value::String(s)) if s == "fit" => Width::Fit,
                Some(Value::Number(n)) => Width::Px(n.as_f64().unwrap_or(0.0) as f32),
                _ => Width::Fill,
            },
            tree,
            keyframes: keyframes(v.get("keyframes")),
            rev: v.get("rev").and_then(Value::as_i64).unwrap_or(0),
            logic: v.get("logic").and_then(Value::as_bool) == Some(true),
            outside: v.get("outside").and_then(Value::as_bool) == Some(true),
            asks: asks(v.get("asks")),
            stopped: stopped(v),
            reminders: reminders(v.get("reminders")),
            app: AppOf::of(v),
            dark: match v.get("scheme").and_then(Value::as_str) {
                Some("dark") => Some(true),
                Some("light") => Some(false),
                _ => None,
            },
            live: v
                .get("live")
                .and_then(crate::model::live_views::Live::of)
                .map(Arc::new),
            sum: h.finish(),
        })
    }

    /// The view after `view.changed` or `view.frame` (protocol.md, "Views"), or
    /// `app.changed` for the app it's open from: its new tree where one came, whole or as
    /// changes (`ops`) to the tree at `base`, at its new `rev`, or the whole of it as
    /// `app.changed`'s `view` has it, keeping its own id. None for a change older than
    /// what it shows, changes to a tree it doesn't have, or a tree that can't be drawn.
    /// Its `state` and `data` are the instance's: the tree has them.
    pub fn changed(&self, f: &Value) -> Option<View> {
        let rev = f.get("rev").and_then(Value::as_i64).unwrap_or(self.rev);
        if rev < self.rev {
            return None;
        }
        // view.changed's `view` is the view's id; app.changed's, when it has one, all of it.
        if let Some(whole) = f.get("view").filter(|v| v.is_object()) {
            let mut v = View::of(whole)?;
            v.id = self.id.clone();
            return Some(v);
        }
        let raw = match (f.get("tree"), f.get("ops")) {
            (Some(t), _) => Some(Arc::new(t.clone())),
            (None, Some(Value::Array(ops))) => {
                if f.get("base").and_then(Value::as_i64) != Some(self.rev) {
                    return None;
                }
                Some(Arc::new(apply(&self.raw, ops)))
            }
            _ => None,
        };
        let tree = match &raw {
            Some(t) => {
                let mut count = 0;
                Node::of(t, 0, &mut count)?
            }
            None => self.tree.clone(),
        };
        // Each change is told by its rev; one with no tree, as a stop, by what it says.
        let mut h = DefaultHasher::new();
        self.sum.hash(&mut h);
        rev.hash(&mut h);
        if raw.is_none() {
            f.to_string().hash(&mut h);
        }
        // Its sounds and sequencers as its logic draws them now, where they came.
        let (sounds, seqs, sound_sum) = if f.get("sounds").is_some() || f.get("seqs").is_some() {
            let (a, b, s) = sounds_of(f);
            (Arc::new(a), Arc::new(b), s)
        } else {
            (self.sounds.clone(), self.seqs.clone(), self.sound_sum)
        };
        Some(View {
            raw: raw.unwrap_or_else(|| self.raw.clone()),
            sounds,
            seqs,
            sound_sum,
            id: self.id.clone(),
            title: match f.get("title") {
                Some(_) => text(f, "title"),
                None => self.title.clone(),
            },
            width: self.width,
            tree,
            keyframes: match f.get("keyframes") {
                Some(k) => keyframes(Some(k)),
                None => self.keyframes.clone(),
            },
            rev,
            logic: self.logic,
            outside: self.outside,
            // Each change of a view with data from outside says what it waits on.
            asks: match f.get("asks") {
                Some(a) => asks(Some(a)),
                None => self.asks.clone(),
            },
            stopped: if f.get("stopped").is_some() {
                stopped(f)
            } else {
                self.stopped.clone()
            },
            // A change of its reminders says all of them.
            reminders: match f.get("reminders") {
                Some(r) => reminders(Some(r)),
                None => self.reminders.clone(),
            },
            app: self.app.clone(),
            dark: self.dark,
            live: self.live.clone(),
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
            raw: Arc::new(tree.clone()),
            sounds: self.sounds.clone(),
            seqs: self.seqs.clone(),
            sound_sum: self.sound_sum,
            id: self.id.clone(),
            title: self.title.clone(),
            width: self.width,
            tree: node,
            keyframes: self.keyframes.clone(),
            rev: self.rev,
            logic: self.logic,
            outside: self.outside,
            asks: self.asks.clone(),
            stopped: self.stopped.clone(),
            reminders: self.reminders.clone(),
            app: self.app.clone(),
            dark: self.dark,
            live: self.live.clone(),
            sum: h.finish(),
        })
    }

    /// This view with live badge `live` in place of its own (`live.changed`).
    pub fn with_live(&self, live: Option<Arc<crate::model::live_views::Live>>) -> View {
        let mut h = DefaultHasher::new();
        self.sum.hash(&mut h);
        format!("{live:?}").hash(&mut h);
        View {
            raw: self.raw.clone(),
            sounds: self.sounds.clone(),
            seqs: self.seqs.clone(),
            sound_sum: self.sound_sum,
            id: self.id.clone(),
            title: self.title.clone(),
            width: self.width,
            tree: self.tree.clone(),
            keyframes: self.keyframes.clone(),
            rev: self.rev,
            logic: self.logic,
            outside: self.outside,
            asks: self.asks.clone(),
            stopped: self.stopped.clone(),
            reminders: self.reminders.clone(),
            app: self.app.clone(),
            dark: self.dark,
            live,
            sum: h.finish(),
        }
    }

    /// This view with its line saying an update is running now, or not.
    pub fn with_updating(&self, on: bool) -> View {
        let live = self.live.as_ref().map(|l| {
            let mut l = (**l).clone();
            l.updating = on;
            Arc::new(l)
        });
        self.with_live(live)
    }
}

/// A frame's `ops` (docs/weft-ir.md, "Changes"), applied in order to a tree as it came:
/// `set` replaces the node with that id and all inside it, `style` its style, `runs` a
/// text's words, `draw` a drawing's ops.
pub fn apply(tree: &Value, ops: &[Value]) -> Value {
    let mut t = tree.clone();
    for op in ops {
        let Some(id) = op.get("id").and_then(Value::as_str) else {
            continue;
        };
        if let Some(n) = node_by_id(&mut t, id) {
            match op.get("op").and_then(Value::as_str) {
                Some("set") => *n = op.get("node").cloned().unwrap_or(Value::Null),
                Some("style") => {
                    if let Some(o) = n.as_object_mut() {
                        for k in ["s", "v"] {
                            match op.get(k) {
                                Some(Value::Null) | None => o.remove(k),
                                Some(x) => o.insert(k.to_string(), x.clone()),
                            };
                        }
                    }
                }
                Some(k @ ("runs" | "draw")) => {
                    let field = if k == "runs" { "runs" } else { "ops" };
                    if let (Some(o), Some(x)) = (n.as_object_mut(), op.get(field)) {
                        o.insert(field.to_string(), x.clone());
                    }
                }
                _ => {}
            }
        }
    }
    t
}

/// The node with `id` in a tree as it came, in its children and its table's cells.
fn node_by_id<'a>(n: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    if n.get("id").and_then(Value::as_str) == Some(id) {
        return Some(n);
    }
    let mut inside: Vec<&'a mut Value> = Vec::new();
    if let Some(o) = n.as_object_mut() {
        for (k, v) in o.iter_mut() {
            match (k.as_str(), v) {
                ("c", Value::Array(kids)) => inside.extend(kids.iter_mut()),
                ("rows", Value::Array(rows)) => {
                    for r in rows.iter_mut() {
                        if let Some(Value::Array(cells)) = r.get_mut("cells") {
                            for cell in cells.iter_mut() {
                                if let Some(Value::Array(kids)) = cell.get_mut("c") {
                                    inside.extend(kids.iter_mut());
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    inside.into_iter().find_map(|k| node_by_id(k, id))
}

/// A host a view's data from outside waits on the person's yes to read (protocol.md,
/// "Views"): its data's name, the host, and how often it's read, as the instance words
/// it ("every 5 min").
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub data: String,
    pub host: String,
    pub often: String,
}

fn asks(v: Option<&Value>) -> Vec<Ask> {
    match v {
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| Ask {
                data: text(x, "data"),
                host: text(x, "host"),
                often: text(x, "often"),
            })
            .filter(|x| !x.host.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// One of a view's reminders (docs/weft-ir.md, "The view"): its id, when it comes next
/// (Unix ms), how often it comes again ("day", "weekday", "week", or "" for once), and
/// its words.
#[derive(Clone, Debug, PartialEq)]
pub struct Reminder {
    pub id: String,
    pub at: i64,
    pub every: String,
    pub text: String,
}

fn reminders(v: Option<&Value>) -> Vec<Reminder> {
    match v {
        Some(Value::Array(a)) => a
            .iter()
            .map(|x| Reminder {
                id: text(x, "id"),
                at: x.get("at").and_then(Value::as_i64).unwrap_or(0),
                every: text(x, "every"),
                text: text(x, "text"),
            })
            .filter(|x| !x.id.is_empty())
            .collect(),
        _ => Vec::new(),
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
    /// A fixed one as it shows already, turned this many degrees round the colour
    /// wheel: what a change or an animation eases to, worked out as it's drawn.
    Shown(u32, f32),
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

/// A box's paint: a colour or a gradient across it: linear at an angle, radial about
/// a point, or conic about a point from an angle (fractions of the box, degrees).
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Color(Color),
    Linear(f32, Vec<(f32, Color)>),
    Radial([f32; 2], Vec<(f32, Color)>),
    Conic([f32; 3], Vec<(f32, Color)>),
}

impl Paint {
    /// Whether GPUI can't paint it itself, so it's drawn on the CPU: a gradient with
    /// more than two stops, a radial or a conic one.
    pub fn rich(&self) -> bool {
        match self {
            Paint::Color(_) => false,
            Paint::Linear(_, s) => s.len() > 2,
            Paint::Radial(..) | Paint::Conic(..) => true,
        }
    }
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
        let n = nums(v.get("conic"));
        if n.len() == 3 {
            return Some(Paint::Conic([n[0], n[1], n[2]], stops(v.get("stops"))));
        }
        None
    }
}

/// A paint in a drawing, in the drawing's own space: a colour, or a gradient from
/// `[x1, y1, x2, y2]`, about `[cx, cy, r]`, or about `[cx, cy]` from an angle.
#[derive(Clone, Debug, PartialEq)]
pub enum Ink {
    Color(Color),
    Linear([f32; 4], Vec<(f32, Color)>),
    Radial([f32; 3], Vec<(f32, Color)>),
    Conic([f32; 3], Vec<(f32, Color)>),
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
        let n = nums(v.get("conic"));
        if n.len() == 3 {
            return Some(Ink::Conic([n[0], n[1], n[2]], stops(v.get("stops"))));
        }
        None
    }

    /// Whether GPUI's paths can't paint it: anything but a colour or a gradient of two
    /// stops along a line.
    pub fn rich(&self) -> bool {
        match self {
            Ink::Color(_) => false,
            Ink::Linear(_, s) => s.len() > 2,
            Ink::Radial(..) | Ink::Conic(..) => true,
        }
    }
}

/// How an op or a group mixes with what's under it in its drawing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    Plus,
    Difference,
}

/// A shadow under an op or a group: moved by `x`, `y`, blurred by `blur` (a radius, as
/// a box's shadow has it), in `color`.
#[derive(Clone, Debug, PartialEq)]
pub struct FxShadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub color: Color,
}

/// An op's or a group's effects (docs/weft-ir.md, "Drawings"): a blur (its standard
/// deviation, in the drawing's units), a shadow, and how it mixes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fx {
    pub blur: f32,
    pub shadow: Option<FxShadow>,
    pub blend: Blend,
}

impl Fx {
    fn of(o: &Value) -> Fx {
        Fx {
            blur: num(o, "blur").unwrap_or(0.0).max(0.0),
            shadow: o.get("shadow").and_then(|s| {
                Some(FxShadow {
                    x: num(s, "x").unwrap_or(0.0),
                    y: num(s, "y").unwrap_or(0.0),
                    blur: num(s, "blur").unwrap_or(0.0).max(0.0),
                    color: Color::of(s.get("color")?)?,
                })
            }),
            blend: match o.get("blend").and_then(Value::as_str) {
                Some("multiply") => Blend::Multiply,
                Some("screen") => Blend::Screen,
                Some("overlay") => Blend::Overlay,
                Some("darken") => Blend::Darken,
                Some("lighten") => Blend::Lighten,
                Some("plus") => Blend::Plus,
                Some("difference") => Blend::Difference,
                _ => Blend::Normal,
            },
        }
    }

    /// Whether it has any effect at all.
    pub fn any(&self) -> bool {
        self.blur > 0.0 || self.shadow.is_some() || self.blend != Blend::Normal
    }
}

/// A pixels op's cells: each a colour of its palette by place (`None` is clear), or
/// RGBA bytes, four to a cell.
#[derive(Clone, Debug, PartialEq)]
pub enum Cells {
    Palette(Vec<Color>, Vec<Option<u8>>),
    Rgba(Arc<Vec<u8>>),
}

/// What a pixels op's `cells` say: the palette's colours by `0`–`9`, `a`–`z`, `A`–`Z`,
/// `-` and `_`, and `.` for clear.
fn cell(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'z' => Some(b - b'a' + 10),
        b'A'..=b'Z' => Some(b - b'A' + 36),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

fn tiles(o: &Value, alpha: f32) -> Option<Op> {
    let file = text(o, "file");
    let side = |k: &str| {
        o.get(k)
            .and_then(Value::as_u64)
            .filter(|n| (1..=MOST_SIDE as u64).contains(n))
            .map(|n| n as u32)
    };
    let (cols, rows) = (side("cols")?, side("rows")?);
    let (tw, th) = (num(o, "tw")?, num(o, "th")?);
    let cells: Vec<i32> = match o.get("cells") {
        Some(Value::Array(a)) => a
            .iter()
            .map(|c| c.as_i64().unwrap_or(-1).clamp(-1, i32::MAX as i64) as i32)
            .collect(),
        _ => Vec::new(),
    };
    if file.is_empty() || tw <= 0.0 || th <= 0.0 || cells.len() != (cols * rows) as usize {
        return None;
    }
    Some(Op::Tiles {
        file,
        tile: [tw, th],
        at: [
            num(o, "x").unwrap_or(0.0),
            num(o, "y").unwrap_or(0.0),
            num(o, "w").unwrap_or(tw * cols as f32),
            num(o, "h").unwrap_or(th * rows as f32),
        ],
        cols,
        rows,
        cells: Arc::new(cells),
        smooth: o.get("smooth").and_then(Value::as_bool) == Some(true),
        alpha,
    })
}

fn pixels(o: &Value) -> Option<Op> {
    let side = |k: &str| {
        o.get(k)
            .and_then(Value::as_u64)
            .filter(|n| (1..=MOST_SIDE as u64).contains(n))
            .map(|n| n as u32)
    };
    let (cols, rows) = (side("cols")?, side("rows")?);
    let count = (cols * rows) as usize;
    let cells = if let Some(b) = o.get("rgba").and_then(Value::as_str) {
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD.decode(b).ok()?;
        if bytes.len() != count * 4 {
            return None;
        }
        Cells::Rgba(Arc::new(bytes))
    } else {
        let palette: Vec<Color> = match o.get("palette") {
            Some(Value::Array(a)) => a.iter().filter_map(Color::of).collect(),
            _ => Vec::new(),
        };
        let text = o.get("cells").and_then(Value::as_str).unwrap_or_default();
        if text.len() != count {
            return None;
        }
        Cells::Palette(palette, text.bytes().map(cell).collect())
    };
    Some(Op::Pixels {
        at: [
            num(o, "x").unwrap_or(0.0),
            num(o, "y").unwrap_or(0.0),
            num(o, "w").unwrap_or(0.0),
            num(o, "h").unwrap_or(0.0),
        ],
        cols,
        rows,
        cells,
        smooth: o.get("smooth").and_then(Value::as_bool) == Some(true),
        alpha: num(o, "alpha").unwrap_or(1.0),
        fx: Fx::of(o),
    })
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
    /// What it eases to as it leaves the tree.
    pub exit: Option<Enter>,
    /// Every colour it and what's in it paint turned round the colour wheel, in degrees.
    pub hue: Option<f32>,
}

/// An easing, as CSS's `cubic-bezier(x1, y1, x2, y2)`; or a spring, `[-1, k, c, 0]`
/// (`spring`), which no curve can be as its x1 is never below 0.
pub type Ease = [f32; 4];

pub const LINEAR: Ease = [0.0, 0.0, 1.0, 1.0];
/// CSS's `ease`, what a transition or an animation without one has.
pub const EASE: Ease = [0.25, 0.1, 0.25, 1.0];
pub const EASE_OUT: Ease = [0.0, 0.0, 0.58, 1.0];
pub const EASE_IN: Ease = [0.42, 0.0, 1.0, 1.0];
pub const EASE_IN_OUT: Ease = [0.42, 0.0, 0.58, 1.0];

/// A spring of stiffness `k` and damping `c` (mass 1), as an easing.
pub fn spring(k: f32, c: f32) -> Ease {
    [-1.0, k.clamp(0.001, 2000.0), c.clamp(0.0, 200.0), 0.0]
}

/// Where a spring `e` let go from 0 towards 1, at rest, is `t` seconds on.
fn spring_at(e: Ease, t: f32) -> f32 {
    let (k, c, t) = (e[1] as f64, e[2] as f64, t as f64);
    let w = k.max(1e-6).sqrt();
    let z = c.max(0.0) / (2.0 * w);
    let x = if z < 1.0 {
        let wd = w * (1.0 - z * z).sqrt();
        1.0 - (-z * w * t).exp() * ((wd * t).cos() + (z * w / wd) * (wd * t).sin())
    } else if z == 1.0 {
        1.0 - (-w * t).exp() * (1.0 + w * t)
    } else {
        let s = (z * z - 1.0).sqrt();
        let (r1, r2) = (-w * (z - s), -w * (z + s));
        1.0 - (r2 * (r1 * t).exp() - r1 * (r2 * t).exp()) / (r2 - r1)
    };
    x as f32
}

/// How long a spring takes to settle within a thousandth of where it ends, in ms, 2 s at
/// most, whatever the transition it eases says; none for a curve. As design/weft.js
/// works it out.
pub fn spring_ms(e: Ease) -> Option<f32> {
    if e[0] >= 0.0 {
        return None;
    }
    thread_local! {
        static SETTLED: std::cell::RefCell<HashMap<(u32, u32), f32>> = Default::default();
    }
    let key = (e[1].to_bits(), e[2].to_bits());
    Some(SETTLED.with(|m| {
        *m.borrow_mut().entry(key).or_insert_with(|| {
            let mut ms = 1;
            for t in 1..=2000 {
                if (1.0 - spring_at(e, t as f32 / 1000.0)).abs() >= 0.001 {
                    ms = t + 1;
                }
            }
            ms.min(2000) as f32
        })
    }))
}

/// An easing in the tree (docs/weft-ir.md, "Style"): a name, `{"bezier": [x1, y1, x2,
/// y2]}` or `{"spring": [k, c]}`; or `or`.
fn ease_of(v: Option<&Value>, or: Ease) -> Ease {
    match v {
        Some(Value::String(s)) => match s.as_str() {
            "linear" => LINEAR,
            "in" | "ease-in" => EASE_IN,
            "out" | "ease-out" => EASE_OUT,
            "in-out" | "ease-in-out" => EASE_IN_OUT,
            "spring" => [0.34, 1.56, 0.64, 1.0],
            "ease" => EASE,
            _ => or,
        },
        Some(o) => {
            let b = nums(o.get("bezier"));
            let s = nums(o.get("spring"));
            if b.len() == 4 && (0.0..=1.0).contains(&b[0]) && (0.0..=1.0).contains(&b[2]) {
                [b[0], b[1], b[2], b[3]]
            } else if s.len() == 2 {
                spring(s[0], s[1])
            } else {
                or
            }
        }
        None => or,
    }
}

fn ease(v: &Value, or: Ease) -> Ease {
    ease_of(v.get("ease"), or)
}

/// How long something easing by `e` takes, given `ms`: a spring takes its own time.
fn lasting(e: Ease, ms: f32) -> f32 {
    spring_ms(e).unwrap_or(ms)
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
    if let Some(ms) = spring_ms(e) {
        return spring_at(e, t * ms / 1000.0);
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
/// (degrees), all about `origin`, fractions of its box. In 3D, turned `rx` and `ry`
/// degrees about the x and y axes and moved `tz` pixels toward the eye; `persp` is the
/// perspective, in pixels, its box gives what turns inside it (0 for none), and with
/// `backface` false it isn't drawn while it faces away (docs/weft-spec.md, "3D").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tf {
    pub tx: [f32; 2],
    pub ty: [f32; 2],
    pub rotate: f32,
    pub scale: [f32; 2],
    pub skew: [f32; 2],
    pub origin: [f32; 2],
    pub rx: f32,
    pub ry: f32,
    pub tz: f32,
    pub persp: f32,
    pub backface: bool,
    /// Which of its parts the tree gave it (`Tf::TX` and the rest), so a state's
    /// transform changes only those, as Tailwind keeps a box's rotate, scale and
    /// translate apart: `rotate-12 hover:scale-110` keeps the turn on hover.
    pub set: u16,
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
            rx: 0.0,
            ry: 0.0,
            tz: 0.0,
            persp: 0.0,
            backface: true,
            set: 0,
        }
    }
}

/// A 4 × 4 matrix, row by row, acting on columns (x, y, z, 1), as CSS's 3D transforms.
type M4 = [[f32; 4]; 4];

const M4_IDENTITY: M4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// `a` after `b`: what applying `b` and then `a` does.
fn m4_mul(a: &M4, b: &M4) -> M4 {
    let mut out = [[0.0; 4]; 4];
    for (r, row) in out.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    out
}

fn m4_translate(x: f32, y: f32, z: f32) -> M4 {
    let mut m = M4_IDENTITY;
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

/// A turn of `degrees` about the axis `axis` (0 for x, 1 for y, 2 for z), as CSS's
/// `rotateX`, `rotateY` and `rotate`: with y down and z toward the eye, `rotateX` takes
/// the top away and `rotateY` the right side.
fn m4_rotate(axis: usize, degrees: f32) -> M4 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (a, b) = match axis {
        0 => (1, 2),
        1 => (2, 0),
        _ => (0, 1),
    };
    let mut m = M4_IDENTITY;
    m[a][a] = cos;
    m[a][b] = -sin;
    m[b][a] = sin;
    m[b][b] = cos;
    m
}

impl Tf {
    pub const TX: u16 = 1;
    pub const TY: u16 = 1 << 1;
    pub const ROTATE: u16 = 1 << 2;
    pub const SCALE: u16 = 1 << 3;
    pub const SKEW: u16 = 1 << 4;
    pub const ORIGIN: u16 = 1 << 5;
    pub const RX: u16 = 1 << 6;
    pub const RY: u16 = 1 << 7;
    pub const TZ: u16 = 1 << 8;
    pub const PERSP: u16 = 1 << 9;
    pub const BACKFACE: u16 = 1 << 10;

    fn of(v: &Value) -> Option<Tf> {
        if !v.is_object() {
            return None;
        }
        let mut t = Tf::default();
        t.read(v);
        if let Some(o) = pair_or_one(v.get("origin")) {
            t.origin = o;
            t.set |= Tf::ORIGIN;
        }
        if let Some(p) = num(v, "persp") {
            t.persp = p.max(0.0);
            t.set |= Tf::PERSP;
        }
        if let Some(b) = v.get("backface").and_then(Value::as_bool) {
            t.backface = b;
            t.set |= Tf::BACKFACE;
        }
        Some(t)
    }

    /// What `v` says of a transform over this one: a style's `tf`, or a keyframe.
    fn read(&mut self, v: &Value) {
        if let Some(x) = v.get("tx").and_then(shift) {
            self.tx = x;
            self.set |= Tf::TX;
        }
        if let Some(y) = v.get("ty").and_then(shift) {
            self.ty = y;
            self.set |= Tf::TY;
        }
        if let Some(r) = num(v, "rotate") {
            self.rotate = r;
            self.set |= Tf::ROTATE;
        }
        if let Some(s) = pair_or_one(v.get("scale")) {
            self.scale = s;
            self.set |= Tf::SCALE;
        }
        if let Some(s) = pair_or_one(v.get("skew")) {
            self.skew = s;
            self.set |= Tf::SKEW;
        }
        if let Some(r) = num(v, "rx") {
            self.rx = r;
            self.set |= Tf::RX;
        }
        if let Some(r) = num(v, "ry") {
            self.ry = r;
            self.set |= Tf::RY;
        }
        if let Some(z) = num(v, "tz") {
            self.tz = z;
            self.set |= Tf::TZ;
        }
    }

    /// This transform with the parts `b` was given over it, the rest kept.
    pub fn over(&self, b: &Tf) -> Tf {
        let mut t = *self;
        let has = |part: u16| b.set & part != 0;
        if has(Tf::TX) {
            t.tx = b.tx;
        }
        if has(Tf::TY) {
            t.ty = b.ty;
        }
        if has(Tf::ROTATE) {
            t.rotate = b.rotate;
        }
        if has(Tf::SCALE) {
            t.scale = b.scale;
        }
        if has(Tf::SKEW) {
            t.skew = b.skew;
        }
        if has(Tf::ORIGIN) {
            t.origin = b.origin;
        }
        if has(Tf::RX) {
            t.rx = b.rx;
        }
        if has(Tf::RY) {
            t.ry = b.ry;
        }
        if has(Tf::TZ) {
            t.tz = b.tz;
        }
        if has(Tf::PERSP) {
            t.persp = b.persp;
        }
        if has(Tf::BACKFACE) {
            t.backface = b.backface;
        }
        t.set |= b.set;
        t
    }

    /// Whether it only moves the node in its plane, which any node can do.
    pub fn moves_only(&self) -> bool {
        self.rotate == 0.0
            && self.scale == [1.0, 1.0]
            && self.skew == [0.0, 0.0]
            && self.rx == 0.0
            && self.ry == 0.0
            && self.tz == 0.0
    }

    /// How far it moves a node `w` by `h`, with `scale` for its pixels.
    pub fn offset(&self, w: f32, h: f32, scale: f32) -> (f32, f32) {
        (
            self.tx[0] * scale + self.tx[1] * w,
            self.ty[0] * scale + self.ty[1] * h,
        )
    }

    /// Its turns, scale and skew about its origin in the box at (`x`, `y`), `w` by `h`,
    /// as a 4 × 4 matrix, with `scale` for its pixels, or none when it only moves. In
    /// CSS's order: moved toward the eye, turned about x, then y, then in the plane,
    /// scaled, then skewed. Seen in `persp`, the perspective of the box it's in, a
    /// distance in pixels about the point `eye`, the middle of that box.
    pub fn matrix3d(
        &self,
        [x, y, w, h]: [f32; 4],
        scale: f32,
        persp: Option<(f32, [f32; 2])>,
    ) -> Option<M4> {
        if self.moves_only() {
            return None;
        }
        let (ox, oy) = (x + self.origin[0] * w, y + self.origin[1] * h);
        let (kx, ky) = (
            self.skew[0].to_radians().tan(),
            self.skew[1].to_radians().tan(),
        );
        let mut skew = M4_IDENTITY;
        skew[0][1] = kx;
        skew[1][0] = ky;
        let mut scaled = M4_IDENTITY;
        scaled[0][0] = self.scale[0];
        scaled[1][1] = self.scale[1];
        let parts = [
            m4_translate(ox, oy, self.tz * scale),
            m4_rotate(0, self.rx),
            m4_rotate(1, self.ry),
            m4_rotate(2, self.rotate),
            scaled,
            skew,
            m4_translate(-ox, -oy, 0.0),
        ];
        let mut m = parts
            .iter()
            .fold(M4_IDENTITY, |done, part| m4_mul(&done, part));
        if let Some((d, [ex, ey])) = persp.filter(|(d, _)| *d > 0.0) {
            let mut seen = M4_IDENTITY;
            seen[3][2] = -1.0 / (d * scale);
            let around = [m4_translate(ex, ey, 0.0), seen, m4_translate(-ex, -ey, 0.0)];
            m = around
                .iter()
                .rev()
                .fold(m, |done, part| m4_mul(part, &done));
        }
        Some(m)
    }

    /// Whether, turned as `m` says, it faces away, which CSS tells by the third entry
    /// down the diagonal of the matrix's inverse being negative: the sign of the
    /// determinant of the matrix without its third row and column, times that of the
    /// whole, which only scale and skew change from 1.
    pub fn faces_away(&self, m: &M4) -> bool {
        let minor = m[0][0] * (m[1][1] * m[3][3] - m[1][3] * m[3][1])
            - m[0][1] * (m[1][0] * m[3][3] - m[1][3] * m[3][0])
            + m[0][3] * (m[1][0] * m[3][1] - m[1][1] * m[3][0]);
        let (kx, ky) = (
            self.skew[0].to_radians().tan(),
            self.skew[1].to_radians().tan(),
        );
        let whole = self.scale[0] * self.scale[1] * (1.0 - kx * ky);
        minor * whole < 0.0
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
            rx: lerp(self.rx, b.rx, k),
            ry: lerp(self.ry, b.ry, k),
            tz: lerp(self.tz, b.tz, k),
            // Eased in 1 / distance, as CSS's matrices ease it, none being 0, so going
            // to or from no perspective doesn't pass an eye up close.
            persp: {
                let near = |d: f32| if d > 0.0 { 1.0 / d } else { 0.0 };
                let n = lerp(near(self.persp), near(b.persp), k);
                if n > 0.0 {
                    1.0 / n
                } else {
                    0.0
                }
            },
            backface: b.backface,
            set: self.set | b.set,
        }
    }
}

/// The plane's part of a 4 × 4 matrix, as a 3 × 3 projective one row by row: what it
/// does to points with z = 0, seen along z.
pub fn plane_of(m: &M4) -> [f32; 9] {
    [
        m[0][0], m[0][1], m[0][3], m[1][0], m[1][1], m[1][3], m[3][0], m[3][1], m[3][3],
    ]
}

/// A transition: what eases between a node's styles, how long it takes and after what.
#[derive(Clone, Debug, PartialEq)]
pub struct Tr {
    pub colors: bool,
    pub opacity: bool,
    pub transform: bool,
    /// Its width and height, where both are in pixels, or both fractions.
    pub size: bool,
    /// Its place, when what's around it moves it (`layout`).
    pub layout: bool,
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
        let ease = ease(v, EASE);
        Some(Tr {
            colors: props.contains(&"colors"),
            opacity: props.contains(&"opacity"),
            transform: props.contains(&"transform"),
            size: props.contains(&"size"),
            layout: props.contains(&"layout"),
            ms: lasting(ease, num(v, "ms").unwrap_or(150.0).max(0.0)),
            ease,
            delay: num(v, "delay").unwrap_or(0.0).max(0.0),
        })
    }

    /// Whether it eases anything a change to the style moves.
    pub fn changes(&self) -> bool {
        self.colors || self.opacity || self.transform || self.size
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
        let ease = ease(v, EASE);
        Some(Anim {
            name: v.get("name")?.as_str()?.to_string(),
            ms: lasting(ease, num(v, "ms").unwrap_or(1000.0).max(0.0)),
            ease,
            delay: num(v, "delay").unwrap_or(0.0),
            iter: match v.get("iter") {
                Some(Value::String(s)) if s == "inf" => f32::INFINITY,
                Some(n) => n.as_f64().map(|n| n as f32).unwrap_or(1.0).max(0.0),
                None => 1.0,
            },
            dir: text(v, "dir"),
        })
    }

    /// Where it is `ms` after it started, as a fraction of its keyframes: at its first
    /// frame while it waits out its delay, as CSS's `backwards` holds it, and none once
    /// it's done, when the node is as its style says.
    pub fn phase(&self, ms: f32) -> Option<f32> {
        let t = ms - self.delay;
        if self.ms <= 0.0 {
            return None;
        }
        if t < 0.0 {
            return Some(match self.dir.as_str() {
                "reverse" | "alternate-reverse" => 1.0,
                _ => 0.0,
            });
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

/// An entrance, played once each time the node comes into the tree, from these to its
/// own style, after `delay`; or an exit (`exit`), played as it leaves, from its own
/// style to these.
#[derive(Clone, Debug, PartialEq)]
pub struct Enter {
    pub fade: f32,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    /// A turn, in degrees.
    pub rotate: f32,
    /// A blur, in pixels, which the desktop doesn't draw on a box.
    pub blur: f32,
    pub ms: f32,
    pub ease: Ease,
    pub delay: f32,
    /// How long after each sibling that enters with it it starts, in ms (`stagger`).
    pub stagger: f32,
}

impl Enter {
    fn of(v: &Value) -> Option<Enter> {
        Enter::with(v, 200.0, EASE_OUT)
    }

    fn exit(v: &Value) -> Option<Enter> {
        Enter::with(v, 150.0, EASE_IN)
    }

    fn with(v: &Value, ms: f32, or: Ease) -> Option<Enter> {
        if !v.is_object() {
            return None;
        }
        let ease = ease(v, or);
        Some(Enter {
            fade: num(v, "fade").unwrap_or(1.0).clamp(0.0, 1.0),
            x: num(v, "x").unwrap_or(0.0),
            y: num(v, "y").unwrap_or(0.0),
            scale: num(v, "scale").unwrap_or(1.0),
            rotate: num(v, "rotate").unwrap_or(0.0),
            blur: num(v, "blur").unwrap_or(0.0).max(0.0),
            ms: lasting(ease, num(v, "ms").unwrap_or(ms).max(0.0)),
            ease,
            delay: num(v, "delay").unwrap_or(0.0).max(0.0),
            stagger: num(v, "stagger").unwrap_or(0.0).max(0.0),
        })
    }

    /// How far through it is `ms` after it started, before its easing: below 0 while it
    /// waits out its delay.
    pub fn raw(&self, ms: f32) -> f32 {
        if self.ms <= 0.0 {
            return if ms < self.delay { -1.0 } else { 1.0 };
        }
        (ms - self.delay) / self.ms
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
    /// A paint: a colour, or a gradient that eases to the next frame's stop by stop.
    pub bg: Option<Paint>,
    pub fg: Option<Color>,
    pub bc: Option<Color>,
    pub w: Option<f32>,
    pub h: Option<f32>,
    pub ease: Option<Ease>,
    /// Turns about x and y (degrees), and a move toward the eye.
    pub rx: Option<f32>,
    pub ry: Option<f32>,
    pub tz: Option<f32>,
    /// Every colour the node paints turned round the colour wheel, in degrees.
    pub hue: Option<f32>,
    /// A blur, in pixels, which the desktop doesn't draw on a box.
    pub blur: Option<f32>,
    /// In a drawing: how much of a stroke is drawn, 0 to 1; a path's shape, made of the
    /// same commands as the animation's others by the instance; its fill and stroke.
    pub draw: Option<f32>,
    pub d: Option<Arc<Vec<Seg>>>,
    pub fill: Option<Color>,
    pub stroke: Option<Color>,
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
    rx: None,
    ry: None,
    tz: None,
    hue: None,
    blur: None,
    draw: None,
    d: None,
    fill: None,
    stroke: None,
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

const POP: [Key; 2] = [
    Key {
        at: 0.0,
        scale: Some([0.5, 0.5]),
        opacity: Some(0.0),
        ..KEY
    },
    Key {
        at: 1.0,
        scale: Some([1.0, 1.0]),
        opacity: Some(1.0),
        ..KEY
    },
];
const FLOAT: [Key; 3] = [
    Key {
        at: 0.0,
        ty: Some([0.0, 0.0]),
        ..KEY
    },
    Key {
        at: 0.5,
        ty: Some([-6.0, 0.0]),
        ..KEY
    },
    Key {
        at: 1.0,
        ty: Some([0.0, 0.0]),
        ..KEY
    },
];
const WIGGLE: [Key; 3] = [
    Key {
        at: 0.0,
        rotate: Some(-3.0),
        ..KEY
    },
    Key {
        at: 0.5,
        rotate: Some(3.0),
        ..KEY
    },
    Key {
        at: 1.0,
        rotate: Some(-3.0),
        ..KEY
    },
];
const SHAKE: [Key; 6] = [
    Key {
        at: 0.0,
        tx: Some([0.0, 0.0]),
        ..KEY
    },
    Key {
        at: 0.2,
        tx: Some([-4.0, 0.0]),
        ..KEY
    },
    Key {
        at: 0.4,
        tx: Some([4.0, 0.0]),
        ..KEY
    },
    Key {
        at: 0.6,
        tx: Some([-4.0, 0.0]),
        ..KEY
    },
    Key {
        at: 0.8,
        tx: Some([4.0, 0.0]),
        ..KEY
    },
    Key {
        at: 1.0,
        tx: Some([0.0, 0.0]),
        ..KEY
    },
];
const TWINKLE: [Key; 3] = [
    Key {
        at: 0.0,
        opacity: Some(1.0),
        scale: Some([1.0, 1.0]),
        ..KEY
    },
    Key {
        at: 0.5,
        opacity: Some(0.35),
        scale: Some([0.85, 0.85]),
        ..KEY
    },
    Key {
        at: 1.0,
        opacity: Some(1.0),
        scale: Some([1.0, 1.0]),
        ..KEY
    },
];
/// A stroke drawing itself in.
const DRAW: [Key; 2] = [
    Key {
        at: 0.0,
        draw: Some(0.0),
        ..KEY
    },
    Key {
        at: 1.0,
        draw: Some(1.0),
        ..KEY
    },
];

/// loom's own keyframes by name.
pub fn own_keys(name: &str) -> Option<&'static [Key]> {
    Some(match name {
        "spin" | "spin-slow" => &SPIN,
        "pulse" => &PULSE,
        "bounce" => &BOUNCE,
        "ping" => &PING,
        "shimmer" => &SHIMMER,
        "pop" => &POP,
        "float" => &FLOAT,
        "wiggle" => &WIGGLE,
        "shake" => &SHAKE,
        "twinkle" => &TWINKLE,
        "draw" => &DRAW,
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
            bg: s.get("bg").and_then(Paint::of),
            fg: color("fg"),
            bc: color("bc"),
            w: px("w"),
            h: px("h"),
            ease: s.get("ease").map(|e| ease_of(Some(e), EASE)),
            rx: has("rx").then_some(tf.rx),
            ry: has("ry").then_some(tf.ry),
            tz: has("tz").then_some(tf.tz),
            hue: num(s, "hue"),
            blur: num(s, "blur"),
            draw: num(s, "draw").map(|d| d.clamp(0.0, 1.0)),
            d: s.get("d")
                .filter(|d| d.is_array())
                .map(|d| Arc::new(segs(Some(d)))),
            fill: color("fill"),
            stroke: color("stroke"),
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
            exit: v.get("exit").and_then(Enter::exit),
            hue: num(v, "hue"),
        }
    }

    /// This style with `b`'s over it, where `b` says something.
    pub fn with(&self, b: &Style) -> Style {
        let mut a = self.clone();
        over!(a, b; display, dir, wrap, gap, align, justify, self_align, content, grow, shrink,
            basis, cols, rows, col, row, abs, inset, w, h, minw, minh, maxw, maxh, aspect, p, m,
            overflow, bg, fg, bw, bc, bs, r, ring, shadow, opacity, size, weight, mono, italic,
            lh, lhpx, talign, case, deco, clamp, ws, group, tr, anim, enter, exit, hue);
        // `b`'s transform changes only the parts it gives, as Tailwind's rotate, scale
        // and translate are apart, and as CSS's `perspective` and `backface-visibility`
        // stay under a state that changes `transform`.
        if let Some(over) = &b.tf {
            a.tf = Some(match &self.tf {
                Some(own) => own.over(over),
                None => *over,
            });
        }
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
    /// Opens the view's sheet of that name, here (docs/weft-ir.md, "Menus and sheets").
    Sheet(String),
}

impl Press {
    fn of(v: &Value) -> Option<Press> {
        if v.get("submit").and_then(Value::as_bool) == Some(true) {
            return Some(Press::Submit);
        }
        if let Some(s) = v.get("sheet").and_then(Value::as_str) {
            return Some(Press::Sheet(s.to_string()));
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

/// A node's menu (docs/weft-ir.md, "Menus and sheets"): opened by a press of the node,
/// or with `context` by a right click on it, its items before the view's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub context: bool,
    pub items: Vec<MenuItem>,
}

/// One of a menu's items, or a line between two groups of them.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem {
    Line,
    Item(Arc<Entry>),
}

/// A menu item: its words, icon and keys (shown only), whether it's ticked, locked or
/// in red, what pressing it does (asked first with `confirm`), and its submenu.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub label: String,
    pub icon: Option<Arc<Vec<Op>>>,
    pub keys: Option<String>,
    pub checked: Option<bool>,
    pub disabled: bool,
    pub danger: bool,
    pub press: Option<Press>,
    pub confirm: Option<String>,
    pub items: Vec<MenuItem>,
}

impl Menu {
    fn of(v: &Value) -> Option<Menu> {
        let items = MenuItem::all(v.get("items")?, 0);
        (!items.is_empty()).then(|| Menu {
            context: v.get("on").and_then(Value::as_str) == Some("context"),
            items,
        })
    }
}

impl MenuItem {
    fn all(v: &Value, depth: usize) -> Vec<MenuItem> {
        let Some(list) = v.as_array() else {
            return Vec::new();
        };
        list.iter()
            .filter_map(|i| {
                if i.get("divider").and_then(Value::as_bool) == Some(true) {
                    return Some(MenuItem::Line);
                }
                let label = words(i, "label")?;
                Some(MenuItem::Item(Arc::new(Entry {
                    label,
                    icon: ops(i.get("ops")).filter(|o| !o.is_empty()).map(Arc::new),
                    keys: words(i, "keys"),
                    checked: i.get("checked").and_then(Value::as_bool),
                    disabled: i.get("disabled").and_then(Value::as_bool) == Some(true),
                    danger: i.get("danger").and_then(Value::as_bool) == Some(true),
                    press: i.get("press").and_then(Press::of),
                    confirm: i.get("press").and_then(|p| words(p, "confirm")),
                    // One level deep, as the instance has them.
                    items: match (depth, i.get("items")) {
                        (0, Some(sub)) => MenuItem::all(sub, 1),
                        _ => Vec::new(),
                    },
                })))
            })
            .collect()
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
        /// Filled by the even-odd rule.
        even: bool,
        alpha: f32,
        fx: Fx,
        /// How much of its stroke is drawn, from its start, 0 to 1.
        draw: f32,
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
        fx: Fx,
    },
    /// A canvas's picture: one of the person's files, by SHA-256, in the rect
    /// `x, y, w, h`. The part `src` (`sx, sy, sw, sh`, in the picture's pixels) is
    /// stretched over it, or with none the whole picture covers it. Mirrored across
    /// (`flip[0]`) and down (`flip[1]`), sharp unless `smooth`.
    Image {
        file: String,
        r: [f32; 4],
        src: Option<[f32; 4]>,
        flip: [bool; 2],
        smooth: bool,
        alpha: f32,
    },
    /// A tile map: `cols` × `rows` tiles over `at` (`x, y, w, h`), each cell a tile of
    /// the picture `file`, `tile` (`tw, th`) of its pixels, numbered row by row from
    /// its top left; below 0 is none. Sharp unless `smooth`.
    Tiles {
        file: String,
        tile: [f32; 2],
        at: [f32; 4],
        cols: u32,
        rows: u32,
        cells: Arc<Vec<i32>>,
        smooth: bool,
        alpha: f32,
    },
    /// Circles, three numbers each (`x`, `y`, `r`), in one colour or each its own.
    Dots {
        xyr: Vec<f32>,
        fill: Option<Ink>,
        fills: Vec<Color>,
        alpha: f32,
        fx: Fx,
    },
    /// Rectangles, four numbers each (`x`, `y`, `w`, `h`), with corners `r`.
    Rects {
        xywh: Vec<f32>,
        r: f32,
        fill: Option<Ink>,
        fills: Vec<Color>,
        alpha: f32,
        fx: Fx,
    },
    /// A grid of `cols` × `rows` cells over `at` (`x`, `y`, `w`, `h`), sharp unless
    /// `smooth`.
    Pixels {
        at: [f32; 4],
        cols: u32,
        rows: u32,
        cells: Cells,
        smooth: bool,
        alpha: f32,
        fx: Fx,
    },
    /// A group: what's in it is moved by `m`, and with `alpha` and effects, drawn as
    /// one layer. One that moves has its `motion`, played each frame (`motion::frame`).
    Push {
        m: [f32; 6],
        alpha: f32,
        fx: Fx,
        motion: Option<Arc<Motion>>,
    },
    Pop,
}

/// What moves a drawing's group (docs/weft-ir.md, "Drawings"): `id`, which names it
/// for when it first showed and what it eased from; its animation, entrance and
/// transition; and its transform, about `origin`, in the space its ops are in, its
/// moves in that space's units.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub id: String,
    pub anim: Option<Anim>,
    pub enter: Option<Enter>,
    pub tr: Option<Tr>,
    pub tf: Tf,
    pub origin: [f32; 2],
}

impl Motion {
    fn of(o: &Value) -> Option<Motion> {
        let (anim, enter, tr) = (
            o.get("anim").and_then(Anim::of),
            o.get("enter").and_then(Enter::of),
            o.get("tr").and_then(Tr::of),
        );
        let tf = o.get("tf").and_then(Tf::of);
        if anim.is_none() && enter.is_none() && tr.is_none() && tf.is_none() {
            return None;
        }
        let mut tf = tf.unwrap_or_default();
        // A drawing's moves are numbers in its own units.
        tf.tx = [
            o.pointer("/tf/tx").and_then(Value::as_f64).unwrap_or(0.0) as f32,
            0.0,
        ];
        tf.ty = [
            o.pointer("/tf/ty").and_then(Value::as_f64).unwrap_or(0.0) as f32,
            0.0,
        ];
        Some(Motion {
            id: text(o, "id"),
            anim,
            enter,
            tr,
            tf,
            origin: pair_or_one(o.get("origin")).unwrap_or([0.0, 0.0]),
        })
    }
}

impl Op {
    /// Whether GPUI's paths can't draw it, so its drawing is drawn on the CPU: an
    /// effect, a gradient they don't have, pixels.
    pub fn rich(&self) -> bool {
        let ink = |i: &Option<Ink>| i.as_ref().is_some_and(Ink::rich);
        match self {
            Op::Path {
                fill, stroke, fx, ..
            } => fx.any() || ink(fill) || ink(stroke),
            Op::Text { fx, .. } => fx.any(),
            Op::Dots { fill, fx, .. } | Op::Rects { fill, fx, .. } => fx.any() || ink(fill),
            // GPUI samples pictures smoothly, and a part of one cut from the whole by
            // its texture's coordinates would take in the edge of the next.
            Op::Pixels { .. } | Op::Tiles { .. } => true,
            Op::Image {
                src, smooth, alpha, ..
            } => src.is_some() || !smooth || *alpha < 1.0,
            Op::Push { fx, .. } => fx.any(),
            Op::Pop => false,
        }
    }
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
                        even: o.get("even").and_then(Value::as_bool) == Some(true),
                        alpha,
                        fx: Fx::of(o),
                        draw: num(o, "draw").unwrap_or(1.0).clamp(0.0, 1.0),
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
                        fx: Fx::of(o),
                    },
                    "image" => {
                        let file = text(o, "file");
                        if file.is_empty() {
                            return None;
                        }
                        let src = nums(o.get("src"));
                        let flip = text(o, "flip");
                        Op::Image {
                            file,
                            r: [
                                num(o, "x").unwrap_or(0.0),
                                num(o, "y").unwrap_or(0.0),
                                num(o, "w").unwrap_or(0.0),
                                num(o, "h").unwrap_or(0.0),
                            ],
                            src: (src.len() == 4 && src[2] > 0.0 && src[3] > 0.0)
                                .then(|| [src[0], src[1], src[2], src[3]]),
                            flip: [flip.contains('x'), flip.contains('y')],
                            smooth: o.get("smooth").and_then(Value::as_bool) != Some(false),
                            alpha,
                        }
                    }
                    "tiles" => tiles(o, alpha)?,
                    "dots" | "rects" => {
                        let dots = o.get("op").and_then(Value::as_str) == Some("dots");
                        let mut list = nums(o.get(if dots { "xyr" } else { "xywh" }));
                        list.truncate(list.len() - list.len() % if dots { 3 } else { 4 });
                        let fill = o.get("fill").and_then(Ink::of);
                        let fills = match o.get("fills") {
                            Some(Value::Array(a)) => a.iter().filter_map(Color::of).collect(),
                            _ => Vec::new(),
                        };
                        let fx = Fx::of(o);
                        if dots {
                            Op::Dots {
                                xyr: list,
                                fill,
                                fills,
                                alpha,
                                fx,
                            }
                        } else {
                            Op::Rects {
                                xywh: list,
                                r: num(o, "r").unwrap_or(0.0),
                                fill,
                                fills,
                                alpha,
                                fx,
                            }
                        }
                    }
                    "pixels" => pixels(o)?,
                    "push" => {
                        let m = nums(o.get("m"));
                        Op::Push {
                            m: if m.len() == 6 {
                                [m[0], m[1], m[2], m[3], m[4], m[5]]
                            } else {
                                [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
                            },
                            alpha,
                            fx: Fx::of(o),
                            motion: Motion::of(o).map(Arc::new),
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
    /// Each tip's own x, as the data has it, which a press or a brush sends.
    pub keys: Vec<Value>,
    /// What a press on a bar, a slice or a point does, and the tip picked now.
    pub pick: Option<ChartTo>,
    pub picked: Option<usize>,
    /// What brushing across it does, and whether it's zoomed to a range (a Reset).
    pub brush: Option<ChartTo>,
    pub ranged: bool,
}

/// Where a chart's press or brush goes (docs/weft-ir.md, "Charts"): a filter on the
/// view's data by `name.field`, its own range by its id, or its logic's handler.
#[derive(Clone, Debug, PartialEq)]
pub enum ChartTo {
    Filter(String),
    Own,
    On(String),
}

impl ChartTo {
    fn of(v: Option<&Value>) -> Option<ChartTo> {
        let v = v?;
        if !v.is_object() {
            return None;
        }
        Some(match (words(v, "on"), words(v, "filter")) {
            (Some(h), _) => ChartTo::On(h),
            (None, Some(f)) => ChartTo::Filter(f),
            (None, None) => ChartTo::Own,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Series {
    pub name: String,
    pub color: Option<Color>,
    pub mark: String,
    pub smooth: bool,
    pub dots: bool,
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
                        dots: s.get("dots") == Some(&Value::Bool(true)),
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
            keys: match v.get("keys") {
                Some(Value::Array(a)) => a.iter().take(MOST_POINTS).cloned().collect(),
                _ => Vec::new(),
            },
            pick: ChartTo::of(v.get("pick")),
            picked: v
                .get("picked")
                .and_then(Value::as_u64)
                .and_then(|k| usize::try_from(k).ok()),
            brush: ChartTo::of(v.get("brush")),
            ranged: v.get("range").is_some_and(Value::is_object),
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

/// A table the person changes (docs/weft-ir.md, "Tables"): each cell's change goes as
/// the view's `rows` action, or, with logic, to its `onEdit`.
#[derive(Clone, Debug, PartialEq)]
pub struct TableEdit {
    /// The handler that hears each change in place of the write.
    pub handler: Option<String>,
}

/// What a field in a table's cell changes: its row (its id, or null in the empty row
/// that adds one) and its field; or, for a row's ×, the row it deletes.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub row: Value,
    pub field: Option<String>,
    pub delete: bool,
}

impl Edit {
    fn of(v: &Value) -> Option<Edit> {
        let o = v.as_object()?;
        Some(Edit {
            row: o.get("row").cloned().unwrap_or(Value::Null),
            field: o.get("field").and_then(Value::as_str).map(str::to_string),
            delete: o.get("delete") == Some(&Value::Bool(true)),
        })
    }
}

/// The cell a table's keys go to from cell `id` of `grid` (each cell the person changes,
/// by its field's node, column and row, in order): `step` across, the next or the one
/// before, or down or up, the nearest in its column. None at an end.
pub fn next_cell(grid: &[(String, usize, usize)], id: &str, step: (i32, i32)) -> Option<String> {
    let i = grid.iter().position(|c| c.0 == id)?;
    let (_, x, y) = &grid[i];
    let (dx, dy) = step;
    let found = if dx > 0 {
        grid.get(i + 1)
    } else if dx < 0 {
        i.checked_sub(1).and_then(|j| grid.get(j))
    } else if dy > 0 {
        grid.iter().find(|c| c.2 > *y && c.1 == *x)
    } else if dy < 0 {
        grid.iter().rev().find(|c| c.2 < *y && c.1 == *x)
    } else {
        None
    };
    found.map(|c| c.0.clone())
}

/// A form the instance refused (protocol.md, "Views", `view.invalid`): each field that
/// isn't right, by its node's id, with the words drawn under it until it changes;
/// `seq` tells one refusal from the next.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Invalid {
    pub seq: u64,
    pub errors: HashMap<String, String>,
}

impl Invalid {
    pub fn of(f: &Value, seq: u64) -> Invalid {
        let errors = match f.get("errors") {
            Some(Value::Object(o)) => o
                .iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect(),
            _ => HashMap::new(),
        };
        Invalid { seq, errors }
    }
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
        /// Whether GPUI's paths can't draw it, so it's drawn on the CPU (`Op::rich`).
        rich: bool,
        /// Whether a group in it moves, so it's worked out each frame (`motion::frame`).
        moves: bool,
    },
    Chart(Arc<Chart>),
    /// A map: its tiles, places, route and markers (`map`).
    Map(Arc<map::MapNode>),
    Table {
        cols: usize,
        rows: Vec<Vec<Cell>>,
        /// Each column's least width, which keeps its words whole, when the table
        /// scrolls sideways once they don't fit (`scroll: "x"`); empty otherwise.
        mins: Vec<f32>,
        /// Whether the person changes its cells, and how a change goes.
        edit: Option<Arc<TableEdit>>,
    },
    Input {
        kind: String,
        name: String,
        value: String,
        placeholder: String,
        rows: usize,
        /// A range's least, most and step: 0, 100 and 1 where it doesn't say. A time's
        /// step is in seconds, a date's in days and a month's in months.
        range: (f64, f64, f64),
        /// A file field's (docs/weft-ir.md, "Files"): the kinds it takes (`image/*,.csv`),
        /// whether more than one, and the files it holds, `{file, name, mime, size, w, h}`.
        accept: String,
        multiple: bool,
        files: Vec<Value>,
        /// A date that picks a start and an end (`range: true`), and its two ends.
        span: bool,
        ends: (String, String),
        /// A date's, a time's or a month's least and most, ISO, or empty.
        limits: (String, String),
        /// A check box's words, beside it (`label`), which tick it too.
        runs: Vec<Run>,
    },
    Select {
        name: String,
        value: String,
        /// Each option's value as words, and its label.
        options: Vec<(String, String)>,
        /// Each option's value as it came, a number or words, which a handler is sent.
        values: Vec<Value>,
        segmented: bool,
        /// A column of choices with one picked (`radio`), or with several (`checks`),
        /// whose picks are `many`, as words.
        radio: bool,
        checks: bool,
        many: Vec<String>,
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
    /// A box of particles the app moves itself (docs/weft-ir.md, "Particles").
    Particles {
        emit: Arc<particles::Emit>,
        /// Its `burst` as words: a burst comes when it changes.
        burst: Option<String>,
        /// How far past its box they may fly.
        spill: f32,
    },
    /// Part of the view drawn over the chat while it's open (docs/weft-ir.md, "Menus
    /// and sheets"): by a press naming it, or `open` from logic, with the handler its
    /// closing goes to.
    Sheet {
        name: Option<String>,
        title: String,
        open: Option<bool>,
        close: Option<String>,
    },
    /// A person's sound or video played with loom's own player (docs/weft-ir.md,
    /// "Audio and video"): `file` and a video's `poster` by SHA-256, empty where the
    /// instance couldn't keep it.
    Media {
        video: bool,
        file: String,
        /// The file's own name, which the app keeps it by, so the players know its kind.
        name: String,
        poster: String,
        looped: bool,
        /// A video's bar under its picture.
        controls: bool,
        /// A video that plays muted by itself while it's on screen.
        autoplay: bool,
        cover: bool,
        fill: bool,
        /// A video's picture's width over its height.
        aspect: f32,
    },
    /// What this app doesn't draw yet, such as a web page in a view.
    Other,
}

/// A node's pointer handlers (`ptr`), by what they hear.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ptr {
    pub down: Option<String>,
    pub moved: Option<String>,
    pub up: Option<String>,
    pub hover: Option<String>,
    pub wheel: Option<String>,
}

impl Ptr {
    fn of(v: &Value) -> Option<Ptr> {
        let p = Ptr {
            down: words(v, "down"),
            moved: words(v, "move"),
            up: words(v, "up"),
            hover: words(v, "hover"),
            wheel: words(v, "wheel"),
        };
        (p != Ptr::default()).then_some(p)
    }

    /// Whether a press on it is held as a drag, its moves and its letting go its own.
    pub fn holds(&self) -> bool {
        self.down.is_some() || self.moved.is_some() || self.up.is_some()
    }
}

/// A node's key handlers (`keys`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keys {
    pub down: Option<String>,
    pub up: Option<String>,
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
    /// The name a field of a view with `keep` is kept by (docs/weft-ir.md): its new
    /// value goes to the instance, which keeps it for every device.
    pub keep: Option<String>,
    /// A field locked, as an answered view has it (docs/weft-ir.md): it shows its value
    /// and takes no input.
    pub disabled: bool,
    /// Its pointer handlers, for its logic.
    pub ptr: Option<Arc<Ptr>>,
    /// Its key handlers, for its logic.
    pub keys: Option<Arc<Keys>>,
    /// The particles node a press of it bursts, at once (`fx.burst`).
    pub burst: Option<String>,
    /// The sequencer's step it lights while that step plays (`current`), and the sound
    /// a press on it plays at once, here (`fx.sound`).
    pub step: Option<(String, usize)>,
    pub fx: Option<String>,
    /// What it changes in a table's cell, or the row it deletes (`edit`).
    pub edit: Option<Arc<Edit>>,
    /// What it takes dropped on it, a box's (docs/weft-ir.md, "Files").
    pub drop: Option<Arc<DropBox>>,
    /// Its menu, by its press or a right click on it.
    pub menu: Option<Arc<Menu>>,
    /// What dragging does (docs/weft-ir.md, "Dragging"): a box's children dragged into
    /// a new order, the group it's dragged to a box of, and the group a box takes.
    pub sort: Option<SortTo>,
    pub drag: Option<String>,
    pub takes: Option<Arc<GroupDrop>>,
    /// How far a drawing or a picture zooms, and what hears the part on show.
    pub zoom: Option<Arc<Zooms>>,
}

/// A drawing or a picture the person zooms (docs/weft-ir.md, "Zoom"): its least and
/// most scale, and the handler that hears the part on show, for its logic.
#[derive(Clone, Debug, PartialEq)]
pub struct Zooms {
    pub min: f32,
    pub max: f32,
    pub on: Option<String>,
}

impl Zooms {
    fn of(v: &Value) -> Option<Zooms> {
        let z = nums(v.get("zoom"));
        let (min, max) = match z.as_slice() {
            [min, max, ..] => (*min, *max),
            _ => return None,
        };
        Some(Zooms {
            min,
            max,
            on: words(v, "on_zoom"),
        })
    }
}

/// What a box takes dropped on it, pasted into it or picked by a press of it: the kinds
/// (`image/*,.csv`), whether more than one, and where they go.
#[derive(Clone, Debug, PartialEq)]
pub struct DropBox {
    pub accept: String,
    pub multiple: bool,
    pub to: FilesTo,
}

impl DropBox {
    fn of(v: &Value) -> Option<DropBox> {
        // A drop of a group takes what's dragged in the view, not files.
        if v.get("group").is_some() {
            return None;
        }
        let to = match (words(v, "on"), v.get("press")) {
            (Some(h), _) => FilesTo::Handler(h),
            (None, Some(p)) => FilesTo::Action(
                words(p, "action")?,
                p.get("value").cloned().unwrap_or(Value::Null),
            ),
            _ => return None,
        };
        Some(DropBox {
            accept: text(v, "accept"),
            multiple: v.get("multiple") != Some(&Value::Bool(false)),
            to,
        })
    }
}

/// Where a sortable box's new order goes once it's let go (docs/weft-ir.md,
/// "Dragging"): its logic's handler, or the instance, which writes its table's rows.
#[derive(Clone, Debug, PartialEq)]
pub enum SortTo {
    Handler(String),
    Rows,
}

impl SortTo {
    fn of(v: &Value) -> Option<SortTo> {
        match (words(v, "on"), v.get("write")) {
            (Some(h), _) => Some(SortTo::Handler(h)),
            (None, Some(Value::Object(_))) => Some(SortTo::Rows),
            _ => None,
        }
    }
}

/// A box that takes what's dragged of its group: its logic's handler hears it, or
/// the instance does the box's action with it.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupDrop {
    pub group: String,
    pub to: DropTo,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DropTo {
    Handler(String),
    Action(String),
}

impl GroupDrop {
    fn of(v: &Value) -> Option<GroupDrop> {
        let group = words(v, "group")?;
        let to = match (words(v, "on"), v.get("press")) {
            (Some(h), _) => DropTo::Handler(h),
            (None, Some(p)) => DropTo::Action(words(p, "action")?),
            _ => return None,
        };
        Some(GroupDrop { group, to })
    }
}

/// Where a view's files go once they're up (docs/weft-spec.md, "Files"): its logic's
/// handler, a field the view keeps, the form the field's in, which sends them with
/// it, or, for a box without a script, one of the view's actions with its value.
#[derive(Clone, Debug, PartialEq)]
pub enum FilesTo {
    Handler(String),
    Keep(String),
    Form,
    Action(String, Value),
}

impl FilesTo {
    /// As the app is told it, with a pick or a drop: `{handler}`, `{keep}`, `{form}`
    /// or `{action, value}`.
    pub fn json(&self) -> Value {
        match self {
            FilesTo::Handler(h) => json!({"handler": h}),
            FilesTo::Keep(k) => json!({"keep": k}),
            FilesTo::Form => json!({"form": true}),
            FilesTo::Action(a, v) => json!({"action": a, "value": v}),
        }
    }

    pub fn of(v: &Value) -> Option<FilesTo> {
        if let Some(h) = words(v, "handler") {
            return Some(FilesTo::Handler(h));
        }
        if let Some(k) = words(v, "keep") {
            return Some(FilesTo::Keep(k));
        }
        if v.get("form") == Some(&Value::Bool(true)) {
            return Some(FilesTo::Form);
        }
        Some(FilesTo::Action(
            words(v, "action")?,
            v.get("value").cloned().unwrap_or(Value::Null),
        ))
    }
}

/// The most files a view takes at once, and the most bytes of each.
pub const FILES_MOST: usize = 10;
pub const FILE_BYTES_MOST: u64 = 25_000_000;

/// Whether `accept` (`image/*,.csv`, as the tree has it) takes a file called `name`, by
/// its ending and the type that ending has. An empty one takes any.
pub fn accepts(accept: &str, name: &str) -> bool {
    if accept.trim().is_empty() {
        return true;
    }
    let lower = name.to_lowercase();
    let mime = mime_of(&lower);
    accept.split(',').map(|p| p.trim().to_lowercase()).any(|p| {
        if p.is_empty() {
            false
        } else if p.starts_with('.') {
            lower.ends_with(&p)
        } else if let Some(kind) = p.strip_suffix("/*") {
            mime.split('/').next() == Some(kind)
        } else {
            mime == p
        }
    })
}

/// The type a file's name says it is, by its ending, as the instance would take it.
pub fn mime_of(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or_default().to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "avif" => "image/avif",
        "tif" | "tiff" => "image/tiff",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "csv" => "text/csv",
        "json" => "application/json",
        "txt" | "md" => "text/plain",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        _ => "application/octet-stream",
    }
}

/// The files of `paths` a field or box takes: of a kind it takes, 25 MB at most each,
/// 10 at most, one unless it takes more.
pub fn taken(
    paths: &[std::path::PathBuf],
    accept: &str,
    multiple: bool,
) -> Vec<std::path::PathBuf> {
    paths
        .iter()
        .filter(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            accepts(accept, &name)
                && std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() <= FILE_BYTES_MOST)
        })
        .take(if multiple { FILES_MOST } else { 1 })
        .cloned()
        .collect()
}

/// What a list of files says in one line: the one's name, or how many.
pub fn files_said(files: &[Value]) -> String {
    match files {
        [] => String::new(),
        [one] => one
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("file")
            .to_string(),
        many => {
            let pictures = many.iter().all(|f| {
                f.get("mime")
                    .and_then(Value::as_str)
                    .is_some_and(|m| m.starts_with("image/"))
            });
            format!(
                "{} {}",
                many.len(),
                if pictures { "photos" } else { "files" }
            )
        }
    }
}

impl Node {
    fn of(v: &Value, depth: usize, count: &mut usize) -> Option<Node> {
        *count += 1;
        if *count > MOST_NODES || depth > MOST_DEPTH {
            return None;
        }
        let c = Node::kids(v.get("c"), depth, count)?;
        Node::made(v, c, depth, count)
    }

    fn kids(v: Option<&Value>, depth: usize, count: &mut usize) -> Option<Vec<Node>> {
        match v {
            Some(Value::Array(a)) => a.iter().map(|c| Node::of(c, depth + 1, count)).collect(),
            _ => Some(Vec::new()),
        }
    }

    /// The node `v` is, with its children `c` read already. It's apart from `of`
    /// so each level of a deep tree takes a small frame on the stack while its
    /// children are read, not this one's.
    #[inline(never)]
    fn made(v: &Value, c: Vec<Node>, depth: usize, count: &mut usize) -> Option<Node> {
        let kids = |v: Option<&Value>, count: &mut usize| Node::kids(v, depth, count);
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
                rich: false,
                moves: false,
            },
            "draw" => {
                let ops = ops(v.get("ops"))?;
                Kind::Draw {
                    vb: four(v.get("vb")).unwrap_or([0.0, 0.0, 100.0, 100.0]),
                    fill: v.get("fit").and_then(Value::as_str) == Some("fill"),
                    rich: ops.iter().any(Op::rich),
                    moves: ops.iter().any(|o| {
                        matches!(
                            o,
                            Op::Push {
                                motion: Some(_),
                                ..
                            }
                        )
                    }),
                    ops: Arc::new(ops),
                    icon: false,
                    size: None,
                }
            }
            "chart" => Kind::Chart(Arc::new(Chart::of(v))),
            "map" => Kind::Map(Arc::new(map::MapNode::of(v, ops))),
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
                let edit = v.get("edit").filter(|e| e.is_object()).map(|e| {
                    Arc::new(TableEdit {
                        handler: words(e, "handler"),
                    })
                });
                Kind::Table {
                    cols,
                    rows,
                    mins,
                    edit,
                }
            }
            "input" => Kind::Input {
                kind: text(v, "kind"),
                name: text(v, "name"),
                rows: num(v, "rows").unwrap_or(3.).clamp(1., 20.) as usize,
                value: match v.get("value") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Number(n)) => n.to_string(),
                    // A checkbox's, as words: "true" or "false".
                    Some(Value::Bool(b)) => b.to_string(),
                    _ => String::new(),
                },
                placeholder: text(v, "placeholder"),
                range: {
                    let f = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
                    let min = f("min").unwrap_or(0.0);
                    let most = f("max").unwrap_or(100.0).max(min);
                    (min, most, f("step").filter(|s| *s > 0.0).unwrap_or(1.0))
                },
                accept: text(v, "accept"),
                multiple: v.get("multiple") == Some(&Value::Bool(true)),
                files: match v.get("value") {
                    Some(Value::Array(a)) => a
                        .iter()
                        .filter(|f| f.get("file").is_some())
                        .cloned()
                        .collect(),
                    _ => Vec::new(),
                },
                span: v.get("range") == Some(&Value::Bool(true)),
                ends: match v.get("value") {
                    Some(r @ Value::Object(_)) => (text(r, "from"), text(r, "to")),
                    _ => (String::new(), String::new()),
                },
                limits: (text(v, "min"), text(v, "max")),
                runs: runs(v.get("runs")),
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
                    radio: v.get("style").and_then(Value::as_str) == Some("radio"),
                    checks: v.get("style").and_then(Value::as_str) == Some("checks"),
                    many: match v.get("value") {
                        Some(Value::Array(a)) => a.iter().map(logic::plain).collect(),
                        _ => Vec::new(),
                    },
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
            "particles" => Kind::Particles {
                emit: Arc::new(particles::Emit::of(v.get("emit").unwrap_or(&Value::Null))),
                burst: v
                    .get("burst")
                    .filter(|b| !b.is_null())
                    .map(Value::to_string),
                spill: num(v, "spill")
                    .unwrap_or(0.0)
                    .clamp(0.0, particles::SPILL_MOST),
            },
            "sheet" => Kind::Sheet {
                name: words(v, "name"),
                title: text(v, "title"),
                open: v.get("open").and_then(Value::as_bool),
                close: words(v, "close"),
            },
            "media" => {
                let fit = v.get("fit").and_then(Value::as_str);
                Kind::Media {
                    video: v.get("kind").and_then(Value::as_str) == Some("video"),
                    file: text(v, "file"),
                    name: text(v, "name"),
                    poster: text(v, "poster"),
                    looped: v.get("loop").and_then(Value::as_bool) == Some(true),
                    controls: v.get("controls").and_then(Value::as_bool) != Some(false),
                    autoplay: v.get("autoplay").and_then(Value::as_bool) == Some(true),
                    cover: fit == Some("cover"),
                    fill: fit == Some("fill"),
                    aspect: num(v, "aspect")
                        .filter(|a| a.is_finite() && *a > 0.05 && *a < 20.0)
                        .unwrap_or(16.0 / 9.0),
                }
            }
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
            keep: words(v, "keep"),
            disabled: v.get("disabled") == Some(&Value::Bool(true)),
            ptr: v.get("ptr").and_then(Ptr::of).map(Arc::new),
            keys: v
                .get("keys")
                .map(|k| Keys {
                    down: words(k, "down"),
                    up: words(k, "up"),
                })
                .filter(|k| *k != Keys::default())
                .map(Arc::new),
            burst: v.get("fx").and_then(|f| words(f, "burst")),
            step: sound::step(v.get("step")),
            fx: sound::fx_sound(v.get("fx")),
            drop: v.get("drop").and_then(DropBox::of).map(Arc::new),
            edit: v.get("edit").and_then(Edit::of).map(Arc::new),
            menu: v.get("menu").and_then(Menu::of).map(Arc::new),
            zoom: Zooms::of(v).map(Arc::new),
            sort: v.get("sort").and_then(SortTo::of),
            drag: v.get("drag").and_then(|d| words(d, "group")),
            takes: v.get("drop").and_then(GroupDrop::of).map(Arc::new),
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
            Kind::Input {
                name, value, kind, ..
            } if !name.is_empty() && kind == "checkbox" => {
                out.push(field(name, Value::Bool(value == "true")))
            }
            Kind::Input {
                name, kind, files, ..
            } if !name.is_empty() && kind == "file" => {
                out.push(field(name, Value::Array(files.clone())))
            }
            // A date range's value is its two ends.
            Kind::Input {
                name,
                span: true,
                ends,
                ..
            } if !name.is_empty() => out.push(field(name, json!({"from": ends.0, "to": ends.1}))),
            Kind::Input { name, value, .. } if !name.is_empty() => {
                out.push(field(name, Value::String(value.clone())))
            }
            // A check list's value is a list of its picks; a radio's, none until one is.
            Kind::Select {
                name,
                checks: true,
                many,
                ..
            } if !name.is_empty() => out.push(field(
                name,
                Value::Array(many.iter().cloned().map(Value::String).collect()),
            )),
            Kind::Select {
                name,
                value,
                radio: true,
                ..
            } if !name.is_empty() && value.is_empty() => out.push(field(name, Value::Null)),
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
        .map(|(name, v)| format!("{name}: {}", said(v)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A field's value as a reply's line says it: a list as "a, b", a file field's files
/// by name, a date range as "from – to".
fn said(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "yes".to_string(),
        Value::Bool(false) => "no".to_string(),
        Value::Null => String::new(),
        Value::Array(a) => a
            .iter()
            .map(|f| match f {
                Value::Object(o) => o
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("file")
                    .to_string(),
                other => said(other),
            })
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(o) if o.contains_key("from") && o.contains_key("to") => {
            format!("{} – {}", said(&o["from"]), said(&o["to"]))
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::ProjectiveTransform;

    #[test]
    fn only_unframed_controls_get_a_reply_card() {
        let mut v = json!({"tree":{"t":"box","id":"root","c":[{"t":"chart","id":"plot"}]}});
        let card = |v: &Value| View::of(v).unwrap().reply_card();
        assert!(!card(&v));
        v["tree"]["c"][0] = json!({"t":"box","id":"form","form":{"action":"reply"}});
        assert!(card(&v));
        v["tree"]["c"][0]["s"] = json!({"bg":"@raised"});
        assert!(!card(&v));
        v["tree"]["c"][0] = json!({"t":"toggle","id":"check","name":"done"});
        assert!(card(&v));
        v["tree"]["v"] = json!({"dark":{"bg":"@bg"}});
        assert!(!card(&v));
        v["tree"]["v"] = json!({});
        v["width"] = json!(320);
        assert!(!card(&v));
        v["width"] = json!("fill");
        v["scheme"] = json!("dark");
        assert!(!card(&v));
    }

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

    /// A sound and a video are the person's files, which the app fetches by SHA-256 and
    /// keeps by their names, with the video's poster.
    #[test]
    fn reads_a_sound_and_a_video() {
        let (song, clip, still) = ("a".repeat(64), "b".repeat(64), "c".repeat(64));
        let v = View::of(&json!({"id": "v1", "v": 2, "tree": {"t": "box", "id": "n0", "c": [
            {"t": "media", "id": "n1", "kind": "audio", "file": song, "name": "tune.m4a", "loop": true},
            {"t": "media", "id": "n2", "kind": "video", "file": clip, "name": "voss.mp4",
             "poster": still, "autoplay": true, "controls": false, "fit": "cover", "aspect": 1.5},
            {"t": "media", "id": "n3", "kind": "video", "file": "", "aspect": 99}]}}))
        .unwrap();
        let Kind::Media {
            video,
            looped,
            controls,
            ..
        } = &v.tree.c[0].kind
        else {
            panic!("not media")
        };
        assert!(!video && *looped && *controls);
        let Kind::Media {
            video,
            poster,
            autoplay,
            controls,
            cover,
            fill,
            aspect,
            ..
        } = &v.tree.c[1].kind
        else {
            panic!("not media")
        };
        assert!(*video && *autoplay && !controls && *cover && !fill);
        assert_eq!((poster.as_str(), *aspect), (still.as_str(), 1.5));
        // A video's picture is 16:9 unless it says another it can be.
        let Kind::Media { aspect, .. } = &v.tree.c[2].kind else {
            panic!("not media")
        };
        assert!((aspect - 16.0 / 9.0).abs() < 0.001);
        assert_eq!(v.pictures(), vec![song.clone(), clip.clone(), still]);
        let names = v.media_names();
        assert_eq!(names.get(&song).map(String::as_str), Some("tune.m4a"));
        assert_eq!(names.get(&clip).map(String::as_str), Some("voss.mp4"));
        assert_eq!(names.len(), 2);
    }

    #[test]
    fn reads_dates_lists_and_a_tables_cells() {
        let v = View::of(&json!({"tree": {"t": "box", "id": "n0", "form": {"action": "reply"}, "c": [
            {"t": "input", "id": "n1", "kind": "date", "name": "Stay", "range": true, "min": "2026-12-03",
             "value": {"from": "2026-12-19", "to": "2026-12-22"}},
            {"t": "select", "id": "n2", "name": "Room", "style": "radio", "value": null,
             "options": [{"value": "Single", "label": "Single"}, {"value": "Double", "label": "Double"}]},
            {"t": "select", "id": "n3", "name": "Diet", "style": "checks", "value": ["Vegetarian"],
             "options": [{"value": "Vegetarian", "label": "Vegetarian"}, {"value": "Nut allergy", "label": "Nut allergy"}]},
            {"t": "table", "id": "n4", "cols": 1, "edit": {"table": "groceries", "add": true, "delete": true},
             "rows": [{"cells": [{"c": [{"t": "input", "id": "n5", "kind": "number", "value": 2, "edit": {"row": 7, "field": "qty"}}]}]}]}]}}))
        .unwrap();
        let Kind::Box { form: Some(f), .. } = &v.tree.kind else {
            panic!("no form")
        };
        let starts: Vec<Value> = f.fields.iter().map(|f| f.start.clone()).collect();
        assert_eq!(
            starts,
            [
                json!({"from": "2026-12-19", "to": "2026-12-22"}),
                Value::Null,
                json!(["Vegetarian"])
            ]
        );
        let Kind::Input { span, limits, .. } = &v.tree.c[0].kind else {
            panic!("not an input")
        };
        assert!(*span);
        assert_eq!(limits.0, "2026-12-03");
        let Kind::Table {
            edit: Some(e),
            rows,
            ..
        } = &v.tree.c[3].kind
        else {
            panic!("not a table the person changes")
        };
        assert_eq!(e.handler, None);
        let field = &rows[0][0].c[0];
        let edit = field.edit.as_ref().unwrap();
        assert_eq!(
            (edit.row.clone(), edit.field.as_deref()),
            (json!(7), Some("qty"))
        );
        assert_eq!(
            reply_lines(&[
                ("Diet".into(), json!(["Vegetarian", "Nut allergy"])),
                (
                    "Stay".into(),
                    json!({"from": "2026-12-19", "to": "2026-12-22"})
                )
            ]),
            "Diet: Vegetarian, Nut allergy\nStay: 2026-12-19 – 2026-12-22"
        );
        let invalid = Invalid::of(
            &json!({"t": "view.invalid", "errors": {"n2": "Pick one"}}),
            3,
        );
        assert_eq!(
            invalid.errors.get("n2").map(String::as_str),
            Some("Pick one")
        );
    }

    #[test]
    fn a_tables_keys_go_across_and_down() {
        // Two columns and an empty row with one field.
        let grid: Vec<(String, usize, usize)> = [
            ("a", 0, 1),
            ("b", 1, 1),
            ("c", 0, 2),
            ("d", 1, 2),
            ("e", 0, 3),
        ]
        .iter()
        .map(|(id, x, y)| (id.to_string(), *x, *y))
        .collect();
        assert_eq!(next_cell(&grid, "b", (1, 0)).as_deref(), Some("c"));
        assert_eq!(next_cell(&grid, "a", (-1, 0)), None);
        assert_eq!(next_cell(&grid, "a", (0, 1)).as_deref(), Some("c"));
        assert_eq!(next_cell(&grid, "c", (0, 1)).as_deref(), Some("e"));
        assert_eq!(next_cell(&grid, "d", (0, 1)), None);
        assert_eq!(next_cell(&grid, "d", (0, -1)).as_deref(), Some("b"));
    }

    #[test]
    fn reads_a_menu_and_a_sheet() {
        let v = View::of(&json!({"v": 2, "tree": {"t": "box", "id": "n0", "c": [
            {"t": "box", "id": "n1", "menu": {"on": "press", "items": [
                {"label": "Rename", "icon": "pencil", "ops": [{"op": "path", "d": [["M", 0, 0], ["L", 24, 24]]}],
                 "keys": "⌘R", "press": {"handler": "h1"}},
                {"label": "Pinned", "checked": true, "press": {"handler": "h2"}},
                {"label": "Move to", "items": [
                    {"label": "Dinner", "press": {"action": "reply", "value": "dinner"},
                     "items": [{"label": "Too deep"}]}]},
                {"divider": true},
                {"label": "Delete", "danger": true, "press": {"handler": "h3", "confirm": "Delete it?"}},
                {"label": "Add", "disabled": true, "press": {"sheet": "add"}}]}},
            {"t": "box", "id": "n2", "press": {"sheet": "add"}},
            {"t": "sheet", "id": "n3", "name": "add", "title": "New recipe", "c": []},
            {"t": "sheet", "id": "n4", "title": "Rename", "open": true, "close": "h4", "c": []}]}}))
        .unwrap();
        let m = v.tree.c[0].menu.as_ref().expect("a menu");
        assert!(!m.context);
        assert_eq!(m.items.len(), 6);
        let MenuItem::Item(rename) = &m.items[0] else {
            panic!("not an item")
        };
        assert_eq!(rename.label, "Rename");
        assert!(rename.icon.is_some());
        assert_eq!(rename.keys.as_deref(), Some("⌘R"));
        assert_eq!(rename.press, Some(Press::Handler("h1".into())));
        let MenuItem::Item(pinned) = &m.items[1] else {
            panic!("not an item")
        };
        assert_eq!(pinned.checked, Some(true));
        // A submenu, one level deep: its own items have none.
        let MenuItem::Item(move_to) = &m.items[2] else {
            panic!("not an item")
        };
        let MenuItem::Item(dinner) = &move_to.items[0] else {
            panic!("not an item")
        };
        assert!(dinner.items.is_empty());
        assert_eq!(m.items[3], MenuItem::Line);
        let MenuItem::Item(delete) = &m.items[4] else {
            panic!("not an item")
        };
        assert!(delete.danger);
        assert_eq!(delete.confirm.as_deref(), Some("Delete it?"));
        let MenuItem::Item(add) = &m.items[5] else {
            panic!("not an item")
        };
        assert!(add.disabled);
        assert_eq!(add.press, Some(Press::Sheet("add".into())));
        assert_eq!(v.tree.c[1].press, Some(Press::Sheet("add".into())));
        let Kind::Sheet {
            name, title, open, ..
        } = &v.tree.c[2].kind
        else {
            panic!("not a sheet")
        };
        assert_eq!(
            (name.as_deref(), title.as_str(), *open),
            (Some("add"), "New recipe", None)
        );
        let Kind::Sheet { open, close, .. } = &v.tree.c[3].kind else {
            panic!("not a sheet")
        };
        assert_eq!((*open, close.as_deref()), (Some(true), Some("h4")));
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
    fn a_chart_picks_and_brushes() {
        use super::draw::Act;
        let ch = Chart::of(&json!({"t": "chart", "id": "c0", "kind": "bar",
            "series": [{"name": "total", "mark": "bar", "bars": [[0.1, 0.4, 0, 0.8], [0.6, 0.9, 0, 0.4]]}],
            "tips": [{"at": 0.25, "title": "EU", "values": []}, {"at": 0.75, "title": "US", "values": []}],
            "keys": ["EU", "US"], "pick": {"filter": "s.r"}, "picked": 1, "brush": {}, "range": {"from": 1}}));
        assert_eq!(ch.pick, Some(ChartTo::Filter("s.r".into())));
        assert_eq!(
            (ch.picked, ch.brush.clone(), ch.ranged),
            (Some(1), Some(ChartTo::Own), true)
        );
        // A press on the first bar picks it, by its own x; on the one picked, lets go.
        let (k, s) = super::paint::pick_at(&ch, 0.2, 0.5).unwrap();
        assert_eq!((k, s), (0, Some(0)));
        let a = Act::chart_pick("c0", &ch, k, s).unwrap();
        assert_eq!(
            (a.action.as_str(), &a.value),
            ("filter", &json!({"filter": "s.r", "value": "EU"}))
        );
        let off = Act::chart_pick("c0", &ch, 1, None).unwrap();
        assert_eq!(off.value["value"], Value::Null);
        // A brush holds the tips inside it, its own range by the chart's id.
        assert_eq!(super::paint::band_tips(&ch, 0.9, 0.1), Some((0, 1)));
        assert_eq!(super::paint::band_tips(&ch, 0.4, 0.6), None);
        let b = Act::chart_brush("c0", &ch, 0, 1).unwrap();
        assert_eq!(
            b.value,
            json!({"filter": "c0", "value": {"from": "EU", "to": "US"}})
        );
        assert_eq!(
            Act::chart_reset("c0", &ch).unwrap().value["value"],
            Value::Null
        );
        // With logic, its handlers hear them.
        let logic = Chart::of(&json!({"kind": "line", "keys": [3],
            "series": [{"name": "api", "mark": "line", "points": [[0.5, 0.5]]}],
            "tips": [{"at": 0.5, "title": "3", "values": []}], "pick": {"on": "h1"}, "brush": {"on": "h2"}}));
        let p = Act::chart_pick("c1", &logic, 0, Some(0)).unwrap();
        assert_eq!(
            p.value,
            json!({"node": "c1", "handler": "h1", "value": {"x": 3, "series": "api"}})
        );
        assert_eq!(
            Act::chart_reset("c1", &logic).unwrap().value["handler"],
            "h2"
        );
        // Nothing picks without keys.
        assert!(Act::chart_pick("c2", &Chart::default(), 0, None).is_none());
    }

    #[test]
    fn a_drawing_or_picture_says_how_far_it_zooms() {
        let v = View::of(&json!({"tree": {"t": "box", "id": "n0", "c": [
            {"t": "draw", "id": "n1", "vb": [0, 0, 20, 10], "ops": [], "zoom": [1, 8], "on_zoom": "h0"},
            {"t": "img", "id": "n2", "file": "ab"}]}}))
        .unwrap();
        let z = v.tree.c[0].zoom.as_deref().unwrap();
        assert_eq!((z.min, z.max, z.on.as_deref()), (1.0, 8.0, Some("h0")));
        assert!(v.tree.c[1].zoom.is_none());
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
    fn reads_a_toggles_and_a_check_boxs_words() {
        let v = View::of(&json!({"id": "pick", "rev": 1,
            "tree": {"t": "box", "id": "n0", "c": [
                {"t": "toggle", "id": "n1", "name": "LOO-799", "value": false, "runs": [{"text": "LOO-799 · Print why a step failed"}]},
                {"t": "input", "id": "n2", "kind": "checkbox", "name": "pr", "value": true, "runs": [{"text": "Open a pull request"}]},
                {"t": "input", "id": "n3", "kind": "checkbox", "name": "bare"}]}}))
        .unwrap();
        let Kind::Toggle { runs, .. } = &v.tree.c[0].kind else {
            panic!("not a toggle")
        };
        assert_eq!(runs[0].text, "LOO-799 · Print why a step failed");
        let Kind::Input { kind, runs, .. } = &v.tree.c[1].kind else {
            panic!("not an input")
        };
        assert_eq!(
            (kind.as_str(), runs[0].text.as_str()),
            ("checkbox", "Open a pull request")
        );
        let Kind::Input { runs, .. } = &v.tree.c[2].kind else {
            panic!("not an input")
        };
        assert!(runs.is_empty());
    }

    #[test]
    fn reads_a_views_kept_fields_and_what_its_data_from_outside_waits_on() {
        let v = View::of(&json!({"id": "rates", "rev": 1, "outside": true, "keep": true,
            "asks": [{"data": "rates", "host": "api.example.com", "every": 300, "often": "every 5 min"}],
            "tree": {"t": "box", "id": "n0", "c": [
                {"t": "toggle", "id": "n1", "name": "boots", "keep": "boots", "value": true},
                {"t": "input", "id": "n2", "name": "note"}]}}))
        .unwrap();
        assert!(v.outside && !v.logic);
        assert_eq!(
            v.asks,
            vec![Ask {
                data: "rates".into(),
                host: "api.example.com".into(),
                often: "every 5 min".into()
            }]
        );
        assert_eq!(v.tree.c[0].keep.as_deref(), Some("boots"));
        assert_eq!(v.tree.c[1].keep, None);
        // A change says what it waits on now; one that doesn't say keeps what it had.
        let asked = v.changed(&json!({"rev": 2, "asks": []})).unwrap();
        assert!(asked.asks.is_empty() && asked.outside);
        let same = v.changed(&json!({"rev": 2})).unwrap();
        assert_eq!(same.asks.len(), 1);
    }

    #[test]
    fn reads_file_fields_and_boxes_that_take_a_drop() {
        let photo = json!({"file": "aa", "name": "IMG_1.jpg", "mime": "image/jpeg", "size": 9, "w": 4, "h": 3});
        let v = View::of(&json!({"id": "split", "v": 2, "tree": {"t": "box", "id": "n0", "c": [
            {"t": "box", "id": "n1", "form": {"action": "reply"}, "c": [
                {"t": "input", "id": "n2", "kind": "file", "name": "receipt", "accept": "image/*", "value": [photo.clone()]}]},
            {"t": "box", "id": "n3", "drop": {"accept": ".csv", "multiple": false, "press": {"action": "agent", "value": "the export"}}, "c": []},
            {"t": "box", "id": "n4", "drop": {"on": "h1"}, "c": []}]}}))
        .unwrap();
        let field = &v.tree.c[0].c[0];
        let Kind::Input {
            kind,
            accept,
            multiple,
            files,
            ..
        } = &field.kind
        else {
            panic!("it's a field")
        };
        assert_eq!(
            (kind.as_str(), accept.as_str(), *multiple),
            ("file", "image/*", false)
        );
        assert_eq!(files, &vec![photo.clone()]);
        // Its picture is fetched to draw small, and its form sends its files.
        assert_eq!(v.pictures(), vec!["aa".to_string()]);
        let Kind::Box {
            form: Some(form), ..
        } = &v.tree.c[0].kind
        else {
            panic!("it's a form")
        };
        assert_eq!(form.fields[0].start, json!([photo]));
        assert_eq!(
            reply_lines(&[(
                "receipt".into(),
                json!([{"name": "a.jpg"}, {"name": "b.jpg"}])
            )]),
            "receipt: a.jpg, b.jpg"
        );
        // A box without a script sends its action with them; with one, its handler hears them.
        let d = v.tree.c[1].drop.as_deref().unwrap();
        assert_eq!((d.accept.as_str(), d.multiple), (".csv", false));
        assert_eq!(d.to, FilesTo::Action("agent".into(), json!("the export")));
        let h = v.tree.c[2].drop.as_deref().unwrap();
        assert!(h.multiple && h.to == FilesTo::Handler("h1".into()));
        for to in [
            FilesTo::Handler("h1".into()),
            FilesTo::Keep("photos".into()),
            FilesTo::Form,
            FilesTo::Action("reply".into(), json!("x")),
        ] {
            assert_eq!(FilesTo::of(&to.json()), Some(to));
        }
    }

    #[test]
    fn takes_the_files_a_field_takes() {
        assert!(accepts("", "a.bin"));
        assert!(accepts("image/*,.csv", "IMG_1.JPG") && accepts("image/*,.csv", "Bank.CSV"));
        assert!(!accepts("image/*,.csv", "notes.txt"));
        assert!(accepts("application/json", "plan.json") && !accepts("image/png", "a.jpg"));
        let dir = std::env::temp_dir().join(format!("loom-weft-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let paths: Vec<std::path::PathBuf> = ["a.jpg", "b.png", "c.txt"]
            .iter()
            .map(|n| {
                let p = dir.join(n);
                std::fs::write(&p, b"x").unwrap();
                p
            })
            .collect();
        assert_eq!(taken(&paths, "image/*", true), paths[..2].to_vec());
        assert_eq!(taken(&paths, "image/*", false), paths[..1].to_vec());
        assert_eq!(
            taken(&[dir.join("gone.jpg")], "", true),
            Vec::<std::path::PathBuf>::new()
        );
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(files_said(&[json!({"name": "a.csv"})]), "a.csv");
        assert_eq!(
            files_said(&[json!({"mime": "image/png"}), json!({"mime": "image/jpeg"})]),
            "2 photos"
        );
        assert_eq!(
            files_said(&[json!({"mime": "image/png"}), json!({"mime": "text/csv"})]),
            "2 files"
        );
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
    fn a_frame_changes_what_it_says() {
        let v = View::of(
            &json!({"id": "v1", "rev": 3, "tree": {"t": "box", "id": "n0", "c": [
            {"t": "text", "id": "n1", "runs": [{"text": "3"}]},
            {"t": "draw", "id": "n2", "vb": [0, 0, 10, 10], "ops": []},
            {"t": "box", "id": "n3", "s": {"opacity": 0.5}, "v": {"hover": {"opacity": 1}}}]}}),
        )
        .unwrap();
        let f = json!({"t": "view.frame", "rev": 5, "base": 3, "ops": [
            {"op": "runs", "id": "n1", "runs": [{"text": "4"}]},
            {"op": "draw", "id": "n2", "ops": [{"op": "path", "d": [["M", 1, 1], ["L", 2, 2]], "stroke": "@ink"}]},
            {"op": "style", "id": "n3", "s": {"opacity": 1}, "v": null}]});
        let c = v.changed(&f).unwrap();
        assert_eq!(c.rev, 5);
        let Kind::Text { runs, .. } = &c.tree.c[0].kind else {
            panic!("not a text")
        };
        assert_eq!(runs[0].text, "4");
        let Kind::Draw { ops, .. } = &c.tree.c[1].kind else {
            panic!("not a drawing")
        };
        assert_eq!(ops.len(), 1);
        assert_eq!(c.tree.c[2].s.opacity, Some(1.0));
        assert!(c.tree.c[2].v.is_empty());
        // Changes to a tree it doesn't have are left for the next whole one.
        assert!(c
            .changed(&json!({"rev": 6, "base": 4, "ops": []}))
            .is_none());
        // And the next frame's changes are from the tree they made.
        let d = c
            .changed(&json!({"rev": 6, "base": 5, "ops": [{"op": "set", "id": "n1", "node": {"t": "text", "id": "n1", "runs": [{"text": "5"}]}}]}))
            .unwrap();
        let Kind::Text { runs, .. } = &d.tree.c[0].kind else {
            panic!("not a text")
        };
        assert_eq!(runs[0].text, "5");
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
        assert_eq!(
            k[1].bg,
            Some(Paint::Color(Color::Token("accent".into(), 1.0)))
        );
        // A style without them has none.
        let plain = Style::of(&json!({"opacity": 0.5}));
        assert!(plain.tf.is_none() && plain.tr.is_none() && plain.anim.is_none());
        assert!(plain.enter.is_none());
    }

    #[test]
    fn plays_an_animation() {
        let a = Anim::of(&json!({"name": "spin", "ms": 1000, "iter": 2, "delay": 100})).unwrap();
        assert_eq!(a.phase(50.0), Some(0.0));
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
    fn a_spring_takes_its_own_time() {
        // As design/weft.js and the iPhone work it out.
        let s = spring(170.0, 26.0);
        assert_eq!(spring_ms(s), Some(SPRING_170_26_MS));
        assert_eq!(spring_ms(EASE), None);
        assert_eq!((eased(s, 0.0), eased(s, 1.0)), (0.0, 1.0));
        assert!((eased(s, 0.99) - 1.0).abs() < 0.01);
        // A loose one overshoots and comes back; a critically damped one doesn't.
        let loose = spring(300.0, 8.0);
        assert!((1..100).any(|i| eased(loose, i as f32 / 100.0) > 1.05));
        let calm = spring(100.0, 20.0);
        assert!((1..100).all(|i| eased(calm, i as f32 / 100.0) <= 1.0));
        // Overdamped, it's slower still and doesn't overshoot either.
        let slow = spring(100.0, 60.0);
        assert!((1..100).all(|i| eased(slow, i as f32 / 100.0) <= 1.0));
        assert!(spring_ms(slow) > spring_ms(calm));
        // 2 s at most, however loose.
        assert_eq!(spring_ms(spring(1.0, 0.0)), Some(2000.0));
    }

    /// How long `spring(170, 26)` takes to settle, in every app.
    const SPRING_170_26_MS: f32 = 702.0;

    #[test]
    fn reads_the_rest_of_motion() {
        let s = Style::of(&json!({
            "tr": {"props": ["size", "layout"], "ms": 999, "ease": {"spring": [170, 26]}},
            "enter": {"fade": 0, "rotate": -90, "blur": 4, "delay": 120,
                "ease": {"bezier": [0.2, 0, 0, 1]}},
            "exit": {"fade": 0, "scale": 0.95, "y": 8},
            "hue": 45}));
        let tr = s.tr.as_ref().unwrap();
        assert!(tr.size && tr.layout && !tr.colors && tr.changes());
        // A spring takes its own time, whatever `ms` says.
        assert_eq!(tr.ms, SPRING_170_26_MS);
        let layout = Style::of(&json!({"tr": {"props": ["layout"]}}));
        assert!(!layout.tr.unwrap().changes());
        let e = s.enter.as_ref().unwrap();
        assert_eq!(
            (e.rotate, e.blur, e.delay, e.ms),
            (-90.0, 4.0, 120.0, 200.0)
        );
        assert_eq!(e.ease, [0.2, 0.0, 0.0, 1.0]);
        assert!(e.raw(60.0) < 0.0);
        assert_eq!(e.raw(220.0), 0.5);
        let x = s.exit.as_ref().unwrap();
        assert_eq!(
            (x.fade, x.scale, x.y, x.ms, x.ease),
            (0.0, 0.95, 8.0, 150.0, EASE_IN)
        );
        assert_eq!(s.hue, Some(45.0));
        // A curve that isn't one, and a name that isn't, are as it'd be without them.
        for bad in [
            json!({"bezier": [2, 0, 0, 1]}),
            json!("wobbly"),
            json!({"spring": [1]}),
        ] {
            let s = Style::of(&json!({"tr": {"ease": bad}}));
            assert_eq!(s.tr.unwrap().ease, EASE);
        }
        for (name, e) in [
            ("in", EASE_IN),
            ("out", EASE_OUT),
            ("in-out", EASE_IN_OUT),
            ("linear", LINEAR),
        ] {
            assert_eq!(
                Style::of(&json!({"tr": {"ease": name}})).tr.unwrap().ease,
                e
            );
        }
        // An entrance with nothing to wait out and no time is done at once.
        let now = Enter::of(&json!({"ms": 0})).unwrap();
        assert_eq!(now.raw(0.0), 1.0);
        let later = Enter::of(&json!({"ms": 0, "delay": 50})).unwrap();
        assert!(later.raw(10.0) < 0.0 && later.raw(60.0) == 1.0);
    }

    #[test]
    fn keyframes_turn_paint_and_draw() {
        let v = View::of(&json!({"keyframes": {"glow": [
                [0, {"rx": 10, "ry": -20, "hue": 0,
                    "bg": {"linear": 90, "stops": [[0, "#ff0000"], [1, "#0000ff"]]}}],
                [1, {"tf": {"rx": 0}, "tz": 12, "hue": 180, "blur": 2, "draw": 1.5,
                    "bg": {"linear": 180, "stops": [[0, "#00ff00"], [1, "#0000ff"]]}}]]},
            "tree": {"t": "box", "id": "n0"}}))
        .unwrap();
        let k = &v.keyframes["glow"];
        assert_eq!((k[0].rx, k[0].ry, k[0].tz), (Some(10.0), Some(-20.0), None));
        assert_eq!((k[1].rx, k[1].ry, k[1].tz), (Some(0.0), None, Some(12.0)));
        assert_eq!((k[0].hue, k[1].hue), (Some(0.0), Some(180.0)));
        assert_eq!((k[1].blur, k[1].draw), (Some(2.0), Some(1.0)));
        assert!(matches!(k[1].bg, Some(Paint::Linear(a, ref s)) if a == 180.0 && s.len() == 2));
        assert_eq!(track_num(k, |k| k.hue, Some(0.0), 0.5, LINEAR), Some(90.0));
        assert_eq!(track_num(k, |k| k.rx, Some(0.0), 0.25, LINEAR), Some(7.5));
    }

    #[test]
    fn plays_loom_s_own_animations() {
        for name in [
            "spin",
            "spin-slow",
            "pulse",
            "bounce",
            "ping",
            "shimmer",
            "pop",
            "float",
            "wiggle",
            "shake",
            "twinkle",
            "draw",
        ] {
            assert!(own_keys(name).is_some(), "{name}");
        }
        assert!(own_keys("jiggle").is_none());
        let at = |name, get: fn(&Key) -> Option<f32>, own, p| {
            track_num(own_keys(name).unwrap(), get, Some(own), p, LINEAR)
        };
        // Pop grows in from half its size, faded out.
        assert_eq!(at("pop", |k| k.opacity, 1.0, 0.0), Some(0.0));
        assert_eq!(at("pop", |k| k.scale.map(|s| s[0]), 1.0, 0.5), Some(0.75));
        // Float rises 6px and comes back.
        assert_eq!(at("float", |k| k.ty.map(|t| t[0]), 0.0, 0.5), Some(-6.0));
        assert_eq!(at("float", |k| k.ty.map(|t| t[0]), 0.0, 1.0), Some(0.0));
        // Wiggle turns 3° either way; shake moves 4px either way and stops where it was.
        assert_eq!(at("wiggle", |k| k.rotate, 0.0, 0.5), Some(3.0));
        assert_eq!(at("shake", |k| k.tx.map(|t| t[0]), 0.0, 0.2), Some(-4.0));
        assert_eq!(at("shake", |k| k.tx.map(|t| t[0]), 0.0, 1.0), Some(0.0));
        // Twinkle dims and shrinks a little halfway.
        assert!((at("twinkle", |k| k.opacity, 1.0, 0.5).unwrap() - 0.35).abs() < 1e-5);
        // Draw draws a stroke in.
        assert_eq!(at("draw", |k| k.draw, 1.0, 0.25), Some(0.25));
        // During its delay, an animation shows its first frame, or its last when it
        // plays backwards.
        let a = Anim::of(&json!({"name": "pop", "ms": 400, "delay": 300})).unwrap();
        assert_eq!(a.phase(100.0), Some(0.0));
        let back =
            Anim::of(&json!({"name": "pop", "ms": 400, "delay": 300, "dir": "reverse"})).unwrap();
        assert_eq!(back.phase(100.0), Some(1.0));
        assert_eq!(back.phase(400.0), Some(0.75));
    }

    #[test]
    fn a_transform_turns_about_its_origin() {
        let tf = Tf {
            rotate: 90.0,
            ..Tf::default()
        };
        let m = plane(&tf, [0.0, 0.0, 10.0, 10.0], None);
        // The middle stays; the top left corner goes to the top right.
        near(m.apply_xy(5.0, 5.0), (5.0, 5.0));
        near(m.apply_xy(0.0, 0.0), (10.0, 0.0));
        assert!(Tf::default()
            .matrix3d([0.0, 0.0, 10.0, 10.0], 1.0, None)
            .is_none());
        // About its top left corner instead, the bottom right goes down and left.
        let corner = Tf {
            origin: [0.0, 0.0],
            ..tf
        };
        near(
            plane(&corner, [0.0, 0.0, 10.0, 10.0], None).apply_xy(10.0, 10.0),
            (-10.0, 10.0),
        );
    }

    /// The plane's part of a node's transform in the box `b`, as GPUI draws it.
    fn plane(tf: &Tf, b: [f32; 4], persp: Option<(f32, [f32; 2])>) -> ProjectiveTransform {
        ProjectiveTransform {
            m: plane_of(&tf.matrix3d(b, 1.0, persp).unwrap()),
        }
    }

    fn near(got: Option<(f32, f32)>, want: (f32, f32)) {
        let got = got.expect("a point in front of the eye");
        assert!(
            (got.0 - want.0).abs() < 1e-3 && (got.1 - want.1).abs() < 1e-3,
            "{got:?} is not {want:?}"
        );
    }

    #[test]
    fn transforms_compose_in_order_and_undo() {
        let (move_by, double) = (
            ProjectiveTransform::translation(10.0, 0.0),
            ProjectiveTransform::scale(2.0, 2.0),
        );
        // Scaled, then moved; and moved, then scaled.
        near(move_by.compose(&double).apply_xy(1.0, 1.0), (12.0, 2.0));
        near(double.compose(&move_by).apply_xy(1.0, 1.0), (22.0, 2.0));
        let turned = ProjectiveTransform::rotation(gpui::Radians(std::f32::consts::FRAC_PI_2));
        near(turned.apply_xy(1.0, 0.0), (0.0, 1.0));
        // In perspective too, the inverse takes each point back, and composed with it
        // the transform leaves every point where it is.
        let card = Tf {
            ry: 35.0,
            rx: -20.0,
            rotate: 10.0,
            scale: [1.2, 0.9],
            skew: [8.0, 0.0],
            ..Tf::default()
        };
        let m = plane(
            &card,
            [40.0, 30.0, 200.0, 120.0],
            Some((500.0, [140.0, 90.0])),
        );
        let back = m.inverse().expect("a card turned less than a quarter turn");
        for (x, y) in [(40.0, 30.0), (240.0, 30.0), (140.0, 90.0), (90.0, 140.0)] {
            let (sx, sy) = m.apply_xy(x, y).unwrap();
            near(back.apply_xy(sx, sy), (x, y));
            near(m.compose(&back).apply_xy(x, y), (x, y));
        }
        assert!(ProjectiveTransform::identity()
            .inverse()
            .unwrap()
            .is_identity());
    }

    #[test]
    fn a_turn_in_perspective_brings_one_side_near() {
        let card = Tf {
            ry: 30.0,
            ..Tf::default()
        };
        let b = [0.0, 0.0, 200.0, 100.0];
        let m = plane(&card, b, Some((400.0, [100.0, 50.0])));
        // rotateY takes the right side away and brings the left near: the left edge
        // shows taller than the right.
        let height = |x: f32| m.apply_xy(x, 100.0).unwrap().1 - m.apply_xy(x, 0.0).unwrap().1;
        assert!(height(0.0) > 100.0 && height(200.0) < 100.0);
        // The middle stays where it was.
        near(m.apply_xy(100.0, 50.0), (100.0, 50.0));
        // Without perspective it only narrows, by the cosine.
        let flat = plane(&card, b, None);
        near(
            flat.apply_xy(200.0, 50.0),
            (100.0 + 100.0 * 30f32.to_radians().cos(), 50.0),
        );
        // Turned edge on, it's a line; scaled to nothing, there's nothing to undo.
        let edge = Tf {
            ry: 90.0,
            ..Tf::default()
        };
        let line = plane(&edge, b, None)
            .transform_bounds(gpui::Bounds::new(
                gpui::point(gpui::px(0.0), gpui::px(0.0)),
                gpui::size(gpui::px(200.0), gpui::px(100.0)),
            ))
            .unwrap();
        assert!(f32::from(line.size.width) < 1e-3);
        let gone = Tf {
            scale: [0.0, 0.0],
            ..Tf::default()
        };
        assert!(plane(&gone, b, None).inverse().is_none());
        // Moved toward the eye, it shows larger.
        let near_eye = Tf {
            tz: 100.0,
            ..Tf::default()
        };
        let m = plane(&near_eye, b, Some((400.0, [100.0, 50.0])));
        let (x, _) = m.apply_xy(200.0, 50.0).unwrap();
        assert!(x > 200.0);
    }

    #[test]
    fn a_turned_card_faces_away_past_a_quarter_turn() {
        let b = [0.0, 0.0, 100.0, 100.0];
        let away =
            |tf: Tf| tf.faces_away(&tf.matrix3d(b, 1.0, Some((300.0, [50.0, 50.0]))).unwrap());
        let turned = |ry: f32| Tf {
            ry,
            ..Tf::default()
        };
        assert!(!away(turned(60.0)));
        assert!(away(turned(120.0)));
        assert!(away(Tf {
            rx: 180.0,
            ..Tf::default()
        }));
        // A flip in the plane isn't facing away.
        assert!(!away(Tf {
            scale: [-1.0, 1.0],
            ..Tf::default()
        }));
        assert!(away(Tf {
            scale: [-1.0, 1.0],
            ..turned(180.0)
        }));
    }

    #[test]
    fn a_projective_transform_is_the_same_at_any_scale() {
        let card = Tf {
            ry: 25.0,
            ..Tf::default()
        };
        let m = plane(
            &card,
            [10.0, 10.0, 100.0, 60.0],
            Some((300.0, [60.0, 40.0])),
        );
        let doubled = m.scaled(2.0);
        let (x, y) = m.apply_xy(30.0, 20.0).unwrap();
        near(doubled.apply_xy(60.0, 40.0), (x * 2.0, y * 2.0));
        // Its box on the window holds every corner, and is none once part of it goes
        // behind the eye.
        let shown = m
            .transform_bounds(gpui::Bounds::new(
                gpui::point(gpui::px(10.0), gpui::px(10.0)),
                gpui::size(gpui::px(100.0), gpui::px(60.0)),
            ))
            .unwrap();
        let (o, e) = (shown.origin, shown.bottom_right());
        let inside = |v: f32, lo: gpui::Pixels, hi: gpui::Pixels| {
            v >= f32::from(lo) - 1e-3 && v <= f32::from(hi) + 1e-3
        };
        for (x, y) in [(10.0, 10.0), (110.0, 10.0), (10.0, 70.0), (110.0, 70.0)] {
            let (sx, sy) = m.apply_xy(x, y).unwrap();
            assert!(inside(sx, o.x, e.x) && inside(sy, o.y, e.y));
        }
        let past = Tf {
            ry: 80.0,
            ..Tf::default()
        };
        let m = plane(
            &past,
            [0.0, 0.0, 1000.0, 100.0],
            Some((100.0, [500.0, 50.0])),
        );
        assert!(m
            .transform_bounds(gpui::Bounds::new(
                gpui::point(gpui::px(0.0), gpui::px(0.0)),
                gpui::size(gpui::px(1000.0), gpui::px(100.0)),
            ))
            .is_none());
    }

    #[test]
    fn reads_a_3d_transform() {
        let tf = Tf::of(&json!({"rx": 12, "ry": -30, "tz": 8, "persp": 500, "backface": false}))
            .unwrap();
        assert_eq!(
            (tf.rx, tf.ry, tf.tz, tf.persp, tf.backface),
            (12.0, -30.0, 8.0, 500.0, false)
        );
        assert!(!tf.moves_only());
        let half = Tf::default().mix(&tf, 0.5);
        assert_eq!((half.rx, half.ry), (6.0, -15.0));
        // A perspective alone doesn't move the box it's on.
        assert!(Tf::of(&json!({"persp": 300})).unwrap().moves_only());
    }

    #[test]
    fn a_perspective_eases_without_bringing_the_eye_close() {
        let near = Tf {
            persp: 500.0,
            ..Tf::default()
        };
        let none = Tf::default();
        // Most of the way to none, the eye is far off, not 5 px away.
        assert!(near.mix(&none, 0.99).persp > 10_000.0);
        assert_eq!(near.mix(&none, 1.0).persp, 0.0);
        assert!(none.mix(&near, 0.01).persp > 10_000.0);
        assert!((near.mix(&near, 0.5).persp - 500.0).abs() < 0.01);
    }

    #[test]
    fn a_state_changes_only_the_parts_of_a_transform_it_gives() {
        // `rotate-12 hover:scale-110`: the turn stays on hover, as Tailwind keeps them.
        let own = Style::of(&json!({"tf": {"rotate": 12, "persp": 300, "backface": false}}));
        let hover = Style::of(&json!({"tf": {"scale": 1.1}}));
        let tf = own.with(&hover).tf.unwrap();
        assert_eq!((tf.rotate, tf.scale), (12.0, [1.1, 1.1]));
        assert_eq!((tf.persp, tf.backface), (300.0, false));
        // A part it does give is its own: here the turn, the perspective and the back.
        let flat = Style::of(&json!({"tf": {"rotate": 0, "persp": 800, "backface": true}}));
        let tf = own.with(&flat).tf.unwrap();
        assert_eq!((tf.rotate, tf.persp, tf.backface), (0.0, 800.0, true));
        // Pressed over hovered over its own, each with its part.
        let pressed = Style::of(&json!({"tf": {"ty": -2}}));
        let tf = own.with(&hover).with(&pressed).tf.unwrap();
        assert_eq!(
            (tf.rotate, tf.scale, tf.ty),
            (12.0, [1.1, 1.1], [-2.0, 0.0])
        );
        // With no transform of its own, a state's is taken as it is.
        let tf = Style::default().with(&hover).tf.unwrap();
        assert_eq!((tf.rotate, tf.scale), (0.0, [1.1, 1.1]));
    }

    /// GPUI's primitives are read by the shaders as these sizes: a change to them is a
    /// change to every renderer's structs.
    #[test]
    fn primitives_keep_the_shaders_sizes() {
        use std::mem::size_of;
        assert_eq!(size_of::<gpui::PlaneClip>(), 64);
        assert_eq!(size_of::<gpui::Projection>(), 128);
        assert_eq!(size_of::<gpui::PathPlane>(), 176);
        assert_eq!(size_of::<gpui::Quad>(), 288);
        assert_eq!(size_of::<gpui::Shadow>(), 240);
        assert_eq!(size_of::<gpui::Underline>(), 192);
        assert_eq!(size_of::<gpui::MonochromeSprite>(), 240);
        assert_eq!(size_of::<gpui::SubpixelSprite>(), 240);
        assert_eq!(size_of::<gpui::PolychromeSprite>(), 248);
    }

    #[test]
    fn draws_nothing_past_its_limits() {
        // On as much stack as the app's main thread has (build.rs): a test's own 2 MB is
        // short for an unoptimised build's frames, 64 nodes deep.
        std::thread::Builder::new()
            .stack_size(8 << 20)
            .spawn(|| {
                let mut deep = json!({"t": "box", "id": "n"});
                for _ in 0..70 {
                    deep = json!({"t": "box", "id": "n", "c": [deep]});
                }
                assert!(View::of(&json!({"tree": deep})).is_none());
            })
            .unwrap()
            .join()
            .unwrap();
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
