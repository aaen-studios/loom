//! A view drawn natively, in GPUI: each node of its tree as the element it is, its
//! style as GPUI's, its drawings and charts painted (`paint`). What a person does in
//! it, a press, a form sent, a field its logic hears, goes to the app as an `Act`;
//! which tab shows, what's open and what's typed stay in the view's own `Ui` on screen.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::input::{
    AnyInputState, Input, InputEvent, InputState, Textarea, TextareaState,
};
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::Icon;
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{json, Value};

use chrono::{Datelike as _, Timelike as _};

use super::dates;
use super::input::{self, Mods};
use super::logic::{self, Follow, Push, Throttle};
use super::motion::Clock;
use super::paint::F as _;
use super::particles::{self, System};
use super::picks::{self, Picked};
use super::zoom;
use super::{
    eased, files_said, lerp, motion, own_keys, paint, reply_lines, track, track_num, track_pair,
    Color, Ease, Enter, FilesTo, Form, Key, Keys, Kind, Len, Motion, Node, Op, Paint, Press, Ptr,
    Run, Style, Tf, Tr, Track, View, Width,
};
use crate::app::Palette;
use gpui_kit::assets::IconName as Ico;

mod colour;
mod drag;
mod menus;
mod sheet;

pub use menus::{in_submenu, take_context, Context, Done as MenuDone};
pub use sheet::{asked as loom_asked, asks as loom_asks};
mod players;
pub use players::leave_full_screen;

/// The kinds of field drawn as a date or a time, with a picker.
const DATED: [&str; 4] = ["date", "time", "datetime", "month"];

/// loom's colours and the agent's, for a view's tokens.
#[derive(Clone, Copy)]
pub struct Theme {
    pub p: Palette,
    pub tint: Hsla,
    /// How far round the colour wheel every colour is turned, in degrees, as CSS's
    /// `hue-rotate` turns it (`hue`).
    pub hue: f32,
}

/// `c` turned `degrees` round the colour wheel, as CSS's `hue-rotate()` filter does.
pub fn hue_rotated(c: Hsla, degrees: f32) -> Hsla {
    if degrees == 0.0 {
        return c;
    }
    let (s, k) = degrees.to_radians().sin_cos();
    let m = [
        [
            0.213 + k * 0.787 - s * 0.213,
            0.715 - k * 0.715 - s * 0.715,
            0.072 - k * 0.072 + s * 0.928,
        ],
        [
            0.213 - k * 0.213 + s * 0.143,
            0.715 + k * 0.285 + s * 0.140,
            0.072 - k * 0.072 - s * 0.283,
        ],
        [
            0.213 - k * 0.213 - s * 0.787,
            0.715 - k * 0.715 + s * 0.715,
            0.072 + k * 0.928 + s * 0.072,
        ],
    ];
    let o: Rgba = c.into();
    let ch = |r: [f32; 3]| (r[0] * o.r + r[1] * o.g + r[2] * o.b).clamp(0.0, 1.0);
    Rgba {
        r: ch(m[0]),
        g: ch(m[1]),
        b: ch(m[2]),
        a: o.a,
    }
    .into()
}

/// The chart colours, in order: `chart-1` is periwinkle.
const CHART: [&str; 8] = [
    "periwinkle",
    "mint",
    "apricot",
    "pink",
    "sky",
    "gold",
    "lavender",
    "coral",
];

impl Theme {
    fn token(&self, name: &str) -> Hsla {
        let p = &self.p;
        match name {
            "bg" => p.bg,
            "side" => p.side,
            "raised" => p.raised,
            "raised-2" => p.raised_2,
            "hover" => p.hover,
            "active" => p.active,
            "line" => p.line,
            "line-strong" => p.line_strong,
            "ink" => p.ink,
            "ink-2" => p.ink_2,
            "ink-3" => p.ink_3,
            "button" => p.button,
            "button-ink" => p.button_ink,
            "bubble" => p.bubble,
            "ok" => p.ok,
            "bad" => p.bad,
            "warn" => p.warn,
            "accent" => self.tint,
            _ => match name
                .strip_prefix("chart-")
                .and_then(|k| k.parse::<usize>().ok())
            {
                Some(k) => crate::thread::color(CHART[(k.clamp(1, 8)) - 1], p.dark),
                None => crate::thread::color(name, p.dark),
            },
        }
    }

    /// A colour as it shows, with `current` for the text's.
    pub fn color(&self, c: &Color, current: Hsla) -> Hsla {
        match c {
            Color::Token(name, a) => {
                let mut h = hue_rotated(self.token(name), self.hue);
                h.a *= a;
                h
            }
            Color::Rgba(n) => hue_rotated(rgba(*n).into(), self.hue),
            Color::Transparent => transparent_black(),
            // The text's colour is turned already.
            Color::Current => current,
            Color::Shown(n, by) => hue_rotated(rgba(*n).into(), self.hue - by),
        }
    }

    fn paint(&self, p: &Paint, current: Hsla) -> Background {
        let stop = |s: &(f32, Color)| linear_color_stop(self.color(&s.1, current), s.0);
        match p {
            Paint::Color(c) => self.color(c, current).into(),
            Paint::Linear(angle, stops) => match (stops.first(), stops.last()) {
                (Some(a), Some(b)) => linear_gradient(angle.rem_euclid(360.0), stop(a), stop(b)),
                _ => transparent_black().into(),
            },
            // Drawn on the CPU behind the box's children (`Paint::rich`); its first colour here.
            Paint::Radial(_, stops) | Paint::Conic(_, stops) => match stops.first() {
                Some(s) => self.color(&s.1, current).into(),
                None => transparent_black().into(),
            },
        }
    }
}

/// What a press in a view asks the app to do: one of the view's actions with its
/// value, such as `reply` with the words to send, or `event`, for its logic. With the
/// node pressed, or the form sent, and a form's values by field name, for the view to
/// keep as its answer (docs/agents-that-do-things.md, "An answer stays on its card").
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    pub action: String,
    pub value: Value,
    pub node: String,
    pub values: Value,
}

impl Act {
    /// One of the view's actions, pressed on `node`.
    pub fn action(action: &str, value: Value, node: &str) -> Act {
        Act {
            action: action.into(),
            value,
            node: node.into(),
            values: Value::Null,
        }
    }

    /// What a view's logic hears: its `handler` heard `value` from `node`.
    pub fn event(node: &str, handler: &str, value: Value) -> Act {
        Act::action(
            "event",
            json!({"node": node, "handler": handler, "value": value}),
            "",
        )
    }

    /// A filter control's pick: the data `filter` (`name.field`) by `value`, null when
    /// it's cleared.
    pub fn filter(filter: &str, value: Value) -> Act {
        Act::action("filter", json!({"filter": filter, "value": value}), "")
    }

    /// A kept field of a view with `keep` set: its `name` is now `value`, which the
    /// instance keeps for every device.
    pub fn keep(name: &str, value: Value) -> Act {
        Act::action("keep", json!({"name": name, "value": value}), "")
    }

    /// A sortable column clicked: table `table` by `field`.
    pub fn sort(table: &str, field: &str) -> Act {
        Act::action("sort", json!({"table": table, "field": field}), "")
    }

    /// A press on chart `node`'s tip `k`, from series `series` where it's known: its
    /// filter by that tip's x, or let go when it's the one picked; or its logic's
    /// `onPick`, with the x and the series' name.
    pub fn chart_pick(
        node: &str,
        ch: &super::Chart,
        k: usize,
        series: Option<usize>,
    ) -> Option<Act> {
        let x = ch.keys.get(k)?.clone();
        if x.is_null() {
            return None;
        }
        match ch.pick.as_ref()? {
            super::ChartTo::Filter(key) => {
                let v = if ch.picked == Some(k) { Value::Null } else { x };
                Some(Act::filter(key, v))
            }
            super::ChartTo::On(h) => {
                let name = series
                    .and_then(|s| ch.series.get(s))
                    .map(|s| Value::String(s.name.clone()))
                    .unwrap_or(Value::Null);
                Some(Act::event(node, h, json!({"x": x, "series": name})))
            }
            super::ChartTo::Own => None,
        }
    }

    /// A brush across chart `node` from tip `k0` to tip `k1`: the range of their x,
    /// as its filter, its own range by its id, or its logic's `onBrush`.
    pub fn chart_brush(node: &str, ch: &super::Chart, k0: usize, k1: usize) -> Option<Act> {
        let range = json!({"from": ch.keys.get(k0)?, "to": ch.keys.get(k1)?});
        Some(match ch.brush.as_ref()? {
            super::ChartTo::Filter(key) => Act::filter(key, range),
            super::ChartTo::Own => Act::filter(node, range),
            super::ChartTo::On(h) => Act::event(node, h, range),
        })
    }

    /// A chart's Reset: its range let go.
    pub fn chart_reset(node: &str, ch: &super::Chart) -> Option<Act> {
        Some(match ch.brush.as_ref()? {
            super::ChartTo::Filter(key) => Act::filter(key, Value::Null),
            super::ChartTo::Own => Act::filter(node, Value::Null),
            super::ChartTo::On(h) => Act::event(node, h, Value::Null),
        })
    }
}

/// A brush being dragged across a chart: where it started and where it is, as
/// fractions across its plot, and where the press began in the window, which tells a
/// press from a drag.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    from: f32,
    to: f32,
    start: f32,
    moved: bool,
}

pub type OnAct = Rc<dyn Fn(Act, &mut App)>;

/// What picking a select's option, by its place, does.
type Pick = Rc<dyn Fn(usize, &mut App)>;

/// What a right click on a view does: its menu, with its message's (app.rs, `ctx_menu`).
pub type OnRight = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;
/// A press on a map let go at a point in the window, as `Ui::map` hears it.
type LetGo = Rc<dyn Fn(f32, f32, &mut Window, &mut App)>;

/// Files given to a field, as the view gets them, and each picture's own file here
/// by its SHA-256.
type Given = (Vec<Value>, Vec<(String, String)>);

thread_local! {
    /// Where the last right click in a text field was, so the view lets it go on to what
    /// a right click in a field does: its message's menu, with the words picked in it.
    static IN_FIELD: Cell<Option<Point<Pixels>>> = const { Cell::new(None) };
    /// Where a paste of files goes (docs/weft-spec.md, "Files"): the view pressed in
    /// last, as its acts go, and the drop nearest the press, or its first, until a
    /// press anywhere else (`disarm`).
    static AIM: RefCell<Option<(OnAct, Value)>> = const { RefCell::new(None) };
    /// The drop a press landed in, on its way up to its view.
    static PRESSED_DROP: RefCell<Option<Value>> = const { RefCell::new(None) };
    /// Files a field was given since it was drawn last, by its view's key and its
    /// node: as the view gets them, and each picture's own file here, by its SHA-256.
    static GIVEN: RefCell<HashMap<(String, String), Given>> = RefCell::new(HashMap::new());
    /// Each view's state on the screen, by its key, so files given to it reach it at
    /// once.
    static UIS: RefCell<HashMap<String, WeakEntity<Ui>>> = RefCell::new(HashMap::new());
    /// The state of each view the person typed, picked or put files in and hasn't sent,
    /// by `Ui::own`, oldest first, `HELD_MOST` at most. It's kept while the app runs, as
    /// the composer's drafts are, so leaving the chat or scrolling far from the view
    /// doesn't empty it (GH #725).
    static HELD: RefCell<Vec<(String, Entity<Ui>)>> = const { RefCell::new(Vec::new()) };
    /// The server on screen's folder, which a view's `Ui::own` starts with, since two
    /// servers' messages can have the same ids.
    static HERE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The most views whose unsent input `HELD` keeps.
const HELD_MOST: usize = 32;

/// The server whose folder is `dir` is on screen now: its views are drawn with the
/// state held for them.
pub fn here(dir: &str) {
    HERE.with(|h| *h.borrow_mut() = dir.to_string());
}

/// The state held for the view `own`, which the person left with something unsent.
fn held(own: &str) -> Option<Entity<Ui>> {
    HELD.with(|h| {
        h.borrow()
            .iter()
            .find(|(k, _)| k == own)
            .map(|(_, ui)| ui.clone())
    })
}

/// Holds on to `ui`, newest last, since the person put something in it that isn't
/// sent; the oldest held goes past `HELD_MOST`.
fn hold(ui: &Entity<Ui>, cx: &App) {
    let own = ui.read(cx).own.clone();
    if own.is_empty() {
        return;
    }
    HELD.with(|h| {
        let mut h = h.borrow_mut();
        h.retain(|(k, _)| *k != own);
        h.push((own, ui.clone()));
        let over = h.len().saturating_sub(HELD_MOST);
        h.drain(..over);
    });
}

/// Lets go of `ui` once its form is sent: it's kept only while it's drawn.
fn let_go(ui: &Entity<Ui>, cx: &App) {
    let own = ui.read(cx).own.clone();
    HELD.with(|h| h.borrow_mut().retain(|(k, _)| *k != own));
}

/// A view's state as GPUI keeps it while the view is drawn: its `Ui`, the one held
/// from before when the person left it with something unsent, and the view drawn
/// again as it changes.
struct Slot {
    ui: Entity<Ui>,
    _watch: Subscription,
}

/// A press anywhere, before a view hears it: no view takes the next paste until one
/// is pressed in.
pub fn disarm() {
    AIM.with(|a| a.borrow_mut().take());
    PRESSED_DROP.with(|p| p.borrow_mut().take());
}

/// Where a paste of files goes now, if a view pressed in last takes one: its acts, and
/// what takes them, as a drop's `files` act says it.
pub fn aim() -> Option<(OnAct, Value)> {
    AIM.with(|a| a.borrow().clone())
}

/// The files the field `node` of the view drawn as `key` now has, as the view gets
/// them, with each picture's own file here, drawn small in it at once, or from its
/// next frame when it isn't on the screen.
pub fn give(key: &str, node: &str, files: Vec<Value>, local: Vec<(String, String)>, cx: &mut App) {
    if let Some(ui) = UIS.with(|u| u.borrow().get(key).and_then(WeakEntity::upgrade)) {
        ui.update(cx, |u, cx| {
            u.values.insert(node.to_string(), Value::Array(files));
            u.local.extend(local);
            cx.notify();
        });
        hold(&ui, cx);
        return;
    }
    GIVEN.with(|g| {
        g.borrow_mut()
            .insert((key.to_string(), node.to_string()), (files, local))
    });
}

/// What takes files in a node, as a pick, a drop or a paste says it to the app: its
/// view's `key`, the node, the kinds it takes, whether more than one, and where they
/// go (`FilesTo`). None for a node that takes none, or is locked.
fn files_spec(key: &str, n: &Node, in_form: bool) -> Option<Value> {
    if n.disabled {
        return None;
    }
    let (accept, multiple, to) = match (&n.kind, &n.drop) {
        (
            Kind::Input {
                kind,
                accept,
                multiple,
                ..
            },
            _,
        ) if kind == "file" => {
            let to = match (&n.on, &n.keep) {
                (Some(h), _) => FilesTo::Handler(h.clone()),
                (None, Some(k)) => FilesTo::Keep(k.clone()),
                (None, None) if in_form => FilesTo::Form,
                _ => return None,
            };
            (accept.clone(), *multiple, to)
        }
        (_, Some(d)) => (d.accept.clone(), d.multiple, d.to.clone()),
        _ => return None,
    };
    Some(json!({"key": key, "node": n.id, "accept": accept, "multiple": multiple, "to": to.json()}))
}

/// The first node in `n` that takes files, where a paste goes when the press wasn't in one.
fn first_drop(key: &str, n: &Node, in_form: bool) -> Option<Value> {
    if let Some(s) = files_spec(key, n, in_form) {
        return Some(s);
    }
    let in_form = in_form || matches!(&n.kind, Kind::Box { form: Some(_), .. });
    n.c.iter().find_map(|c| first_drop(key, c, in_form))
}

/// A view's state on the screen: which tab shows, what's open, what's picked and
/// typed, and which tip of a chart is under the pointer.
#[derive(Default)]
pub struct Ui {
    picked: HashMap<String, usize>,
    open: HashMap<String, bool>,
    values: HashMap<String, Value>,
    inputs: HashMap<String, AnyInputState>,
    texts: HashMap<String, Entity<TextViewState>>,
    hover: HashMap<String, usize>,
    /// The select whose list is open: one at a time, opening another closes it.
    menu: Option<OpenList>,
    /// Each select's focus, which takes its keys, open or not.
    selects: HashMap<String, FocusHandle>,
    /// Where each select's field is on the screen, as it was drawn last, which its
    /// list opens against.
    fields: HashMap<String, Rc<std::cell::Cell<Bounds<Pixels>>>>,
    plots: HashMap<String, Rc<std::cell::Cell<Bounds<Pixels>>>>,
    /// Where each range's slider is on the screen, as it was drawn last.
    rails: HashMap<String, Rc<std::cell::Cell<Bounds<Pixels>>>>,
    /// The range whose knob is held, while it is.
    sliding: Option<String>,
    /// A press that asks first (`confirm`): the node pressed and the words it asks,
    /// drawn in place of its row until it's answered.
    asking: Option<(String, String)>,
    /// When each node with an entrance first showed, so it plays once.
    entered: HashMap<String, Instant>,
    /// When each node's animation started, by the node and the animation.
    started: HashMap<String, Instant>,
    /// Whether the pointer is on each node whose hover moves or eases, and since when.
    hovered: HashMap<String, (bool, Instant)>,
    /// Whether each node whose press moves it is held down, and since when.
    pressed: HashMap<String, (bool, Instant)>,
    /// What each field's tree said last, as words, so a change from the instance shows.
    seen: HashMap<String, String>,
    /// Each drawing and box paint drawn on the CPU, by node, as last shown.
    pics: HashMap<String, Rc<RefCell<Option<paint::Pic>>>>,
    /// Which of `pics` the frame being built draws, so the others are let go.
    pics_drawn: HashSet<String>,
    /// What each field sent its logic last, and when, so an older value coming back
    /// doesn't undo it.
    sent: HashMap<String, (String, Instant)>,
    /// Each text field's typing, paced for its logic.
    throttles: HashMap<String, Throttle>,
    /// Each text field's handler and kind, as the tree drawn last says.
    handlers: HashMap<String, (String, String)>,
    /// Each search field's filter, as the tree drawn last says.
    filters: HashMap<String, String>,
    /// Each kept field's name and kind, as the tree drawn last says.
    keeps: HashMap<String, (String, String)>,
    /// Where what a field's logic hears goes, as the view drawn last says.
    act: Option<OnAct>,
    /// Its fields' typing, heard.
    subs: Vec<Subscription>,
    /// Whether a look again at fields holding against an older value is coming.
    rechecking: bool,
    /// The node a held press goes to, its moves and its letting go, while it's held.
    drag: Option<String>,
    /// The pointer's moves, hovers and wheels, paced by handler, with the node each
    /// came from.
    pacers: HashMap<String, (String, Throttle)>,
    /// The node with key handlers the keys go to, once the person pressed in it.
    key_to: Option<String>,
    /// The view's focus, which takes its keys, when something in it has key handlers.
    focus: Option<FocusHandle>,
    /// Each particles node's particles, by its id, and when they last moved.
    fx: HashMap<String, (System, Option<Instant>)>,
    /// Where each particles node's box is on the screen, as it was drawn last.
    boxes: HashMap<String, Rc<std::cell::Cell<Bounds<Pixels>>>>,
    /// Where each map shows, and where its markers were drawn last, for a press.
    maps: HashMap<String, Rc<Cell<super::map::Cam>>>,
    map_hits: HashMap<String, Rc<RefCell<super::map::Hits>>>,
    /// Its colour inputs' swatches, and the popover open over one.
    colours: colour::Colours,
    /// What's open of its menus, and its sheets (docs/weft-spec.md, "Menus and sheets").
    menus: menus::State,
    sheets: sheet::Sheets,
    /// Each node whose changes ease (`tr`): how its style has it, and what it eases
    /// from, since when.
    tweens: HashMap<String, Tween>,
    /// Each node that moves with `layout`: where it was, and the move it's making.
    flips: HashMap<String, Rc<RefCell<Flip>>>,
    /// Each node that leaves with an exit: where it was and what it took from the boxes
    /// around it, as it was drawn last.
    exits: HashMap<String, Rc<Was>>,
    /// What's leaving: drawn where it was, over the rest, until its exit has played.
    leaving: Vec<Ghost>,
    /// The tree drawn last, to find what's left it, and how many times it has changed,
    /// so only a change moves a node with `layout`.
    last: Option<Arc<View>>,
    turn: u64,
    /// How long each node that came with the last change waits, in ms, after its
    /// siblings that came with it (`stagger`).
    ranks: HashMap<String, f32>,
    /// The files picked here, by their SHA-256: where each is on this computer, which a
    /// file field draws a picture of small.
    local: HashMap<String, String>,
    /// The fields of a refused form that aren't right, with their words, until each
    /// changes; and which refusal they came from.
    errors: HashMap<String, String>,
    refused: u64,
    /// The date or time field whose picker is open, and the month it shows.
    picking: Option<(String, i32, u32)>,
    /// A date range's start, picked, while its end waits.
    starting: Option<(String, String)>,
    /// Each date or time field's kind and whether it's a range, as drawn last, for
    /// reading what's typed in it.
    dates: HashMap<String, (String, bool)>,
    /// The table cell being changed, by its field's node, drawn as its field; whether
    /// it opened since it was drawn last, so it takes the keys; the choice under the
    /// keys in a cell's select, and that select's focus.
    cell: Option<String>,
    cell_fresh: bool,
    cell_pick: usize,
    cell_focus: Option<FocusHandle>,
    /// Each open cell's field: its table, what it started as, and how a change goes.
    cells: HashMap<String, CellOf>,
    /// Each table's cells the person changes, by their field's node, column and row,
    /// in order, for the keys between them.
    grids: HashMap<String, Vec<(String, usize, usize)>>,
    /// Each moving drawing group's transform, by node and group: the one it eases to,
    /// the one it eases from, and since when, while it eases.
    eased: HashMap<String, (Tf, Tf, Option<Instant>)>,
    /// Each moving drawing as it was drawn last, by node: the ops it came from, whether
    /// it had settled, and what it was.
    frames: HashMap<String, (usize, bool, Arc<Vec<Op>>)>,
    /// The chart a press is held on, and its brush, while it is.
    band: Option<(String, Band)>,
    /// Each drawing's and picture's zoom, by node, and the one a drag pans, from where
    /// the pointer was last.
    zooms: HashMap<String, Rc<Cell<zoom::Zoom>>>,
    panning: Option<(String, Point<Pixels>)>,
    /// What's being dragged in it, and what's kept while it is (docs/weft-ir.md, "Dragging").
    drags: drag::State,
    /// What `HELD` knows it by: the server, the view's key and its id.
    own: String,
}

/// What a node's change eases (docs/weft-ir.md, "Style"): its colours as they show,
/// opacity, transform and size.
#[derive(Clone, Debug, PartialEq)]
struct Snap {
    fg: Option<Hsla>,
    /// Its paint when that's a colour, or none, which is clear.
    bg: Option<Hsla>,
    /// Whether its paint is a gradient, which doesn't ease.
    rich: bool,
    bc: Option<Hsla>,
    opacity: f32,
    tf: Tf,
    w: Option<Len>,
    h: Option<Len>,
}

impl Snap {
    fn of(s: &Style, t: &Theme, fg: Hsla) -> Snap {
        let (bg, rich) = match &s.bg {
            None => (None, false),
            Some(Paint::Color(c)) => (Some(t.color(c, fg)), false),
            Some(_) => (None, true),
        };
        Snap {
            fg: s.fg.as_ref().map(|c| t.color(c, fg)),
            bg,
            rich,
            bc: s.bc.as_ref().map(|c| t.color(c, fg)),
            opacity: s.opacity.unwrap_or(1.0),
            tf: s.tf.unwrap_or_default(),
            w: s.w,
            h: s.h,
        }
    }

    /// This one `k` of the way to `b`; with less motion, its transform and size are
    /// `b`'s at once.
    fn mix(&self, b: &Snap, k: f32, still: bool) -> Snap {
        let clear = transparent_black();
        let ink = |x: Option<Hsla>, y: Option<Hsla>| match (x, y) {
            (None, None) => None,
            (x, y) => Some(blend(x.unwrap_or(clear), y.unwrap_or(clear), k)),
        };
        let len = |x: Option<Len>, y: Option<Len>| match (x, y) {
            (Some(Len::Px(a)), Some(Len::Px(b))) if !still => Some(Len::Px(lerp(a, b, k))),
            (Some(Len::Pct(a)), Some(Len::Pct(b))) if !still => Some(Len::Pct(lerp(a, b, k))),
            (_, y) => y,
        };
        Snap {
            fg: match (self.fg, b.fg) {
                (Some(x), Some(y)) => Some(blend(x, y, k)),
                (_, y) => y,
            },
            bg: if self.rich || b.rich {
                b.bg
            } else {
                ink(self.bg, b.bg)
            },
            rich: b.rich,
            bc: ink(self.bc, b.bc),
            opacity: lerp(self.opacity, b.opacity, k),
            tf: if still { b.tf } else { self.tf.mix(&b.tf, k) },
            w: len(self.w, b.w),
            h: len(self.h, b.h),
        }
    }
}

/// A node's change easing: from how it showed to how its style has it now, since
/// `start`, none for one that hasn't changed.
struct Tween {
    from: Snap,
    to: Snap,
    start: Option<Instant>,
    tr: Tr,
}

impl Tween {
    /// How it shows `now`, and whether it's still easing.
    fn at(&self, now: Instant, still: bool) -> (Snap, bool) {
        let raw = match self.start {
            Some(start) if self.tr.ms > 0.0 => (since_ms(start, now) - self.tr.delay) / self.tr.ms,
            _ => 1.0,
        };
        if raw >= 1.0 {
            return (self.to.clone(), false);
        }
        let k = eased(self.tr.ease, raw.max(0.0));
        (self.from.mix(&self.to, k, still), true)
    }
}

/// A node's move to its new place with `layout`, as CSS's FLIP: where it was from the
/// box it moves in, and how far from where it's laid out it showed when the move began.
#[derive(Default)]
struct Flip {
    at: Option<Point<Pixels>>,
    turn: u64,
    from: Point<Pixels>,
    start: Option<Instant>,
}

impl Flip {
    /// How far from where it's laid out it shows `now`, and whether it's still moving.
    fn offset(&self, now: Instant, tr: &Tr) -> (Point<Pixels>, bool) {
        let Some(start) = self.start else {
            return (Point::default(), false);
        };
        let raw = if tr.ms > 0.0 {
            (since_ms(start, now) - tr.delay) / tr.ms
        } else {
            1.0
        };
        if raw >= 1.0 {
            return (Point::default(), false);
        }
        let k = 1.0 - eased(tr.ease, raw.max(0.0));
        (point(self.from.x * k, self.from.y * k), true)
    }

    /// Where it shows, laid out `at` from the box it moves in this frame, the tree
    /// having changed `turn` times: a change of the tree that moved it starts a move from
    /// where it showed.
    fn place(
        &mut self,
        at: Point<Pixels>,
        turn: u64,
        now: Instant,
        tr: &Tr,
        still: bool,
    ) -> (Point<Pixels>, bool) {
        if let Some(was) = self.at {
            let d = was - at;
            if turn != self.turn && !still && (d.x.f().abs() > 0.5 || d.y.f().abs() > 0.5) {
                let (shown, _) = self.offset(now, tr);
                self.from = shown + d;
                self.start = Some(now);
            }
        }
        self.at = Some(at);
        self.turn = turn;
        self.offset(now, tr)
    }
}

/// Where a node that leaves with an exit was, from the view's top left, and the text's
/// colour and size it took from the boxes around it, as it was drawn last.
#[derive(Default)]
struct Was {
    at: Cell<Option<Bounds<Pixels>>>,
    fg: Cell<Option<Hsla>>,
    size: Cell<f32>,
}

/// A node that left the tree, drawn where it was until its exit has played.
struct Ghost {
    node: Node,
    exit: Enter,
    at: Bounds<Pixels>,
    fg: Hsla,
    size: f32,
    start: Instant,
}

/// A table cell's field as it was drawn last, for its change.
#[derive(Clone)]
struct CellOf {
    table: String,
    kind: String,
    start: String,
    /// The table's onEdit, which hears the change in place of the write.
    handler: Option<String>,
    /// Whether it's in the empty row, which an empty field doesn't add.
    adds: bool,
    /// A list's options, by their value as words, with the value as it came (a number
    /// stays one).
    picks: Vec<(String, Value)>,
}

/// A select's open list: which select, the option the keys and the pointer are on, and
/// its scroll, when it's long.
struct OpenList {
    id: String,
    at: usize,
    scroll: ScrollHandle,
}

impl Ui {
    /// Closes select `id`'s list, if it's the one open, saying whether it was.
    fn close_menu(&mut self, id: &str) -> bool {
        let open = self.menu.as_ref().is_some_and(|m| m.id == id);
        if open {
            self.menu = None;
        }
        open
    }

    /// Forgets the clocks of drawing `node`'s groups (`{node}#{group}`, and
    /// `{node}#{group}/{animation}`) but those in `seen`.
    fn forget_groups(&mut self, node: &str, seen: &HashSet<String>) {
        let at = format!("{node}#");
        let keep = |k: &String| !k.starts_with(&at) || seen.contains(k);
        self.started.retain(|k, _| keep(k));
        self.entered.retain(|k, _| keep(k));
        self.eased.retain(|k, _| keep(k));
    }
}

/// A field's look where its tree gives it none: the core's own for a `<select>` or an
/// `<input>` (shared/weft/tree.calx, `defaults`), as the web and the iPhone draw one.
fn field_look() -> Style {
    Style {
        h: Some(Len::Px(34.0)),
        p: Some([0.0, 12.0, 0.0, 12.0]),
        bw: Some([1.0; 4]),
        bc: Some(Color::Token("line-strong".into(), 1.0)),
        r: Some([8.0; 4]),
        bg: Some(Paint::Color(Color::Token("bg".into(), 1.0))),
        size: Some(13.0),
        ..Style::default()
    }
}

impl Drop for Ui {
    /// Its pictures leave GPUI's atlas with it.
    fn drop(&mut self) {
        for (_, cell) in self.pics.drain() {
            if let Some(p) = cell.borrow_mut().take() {
                paint::orphan(p);
            }
        }
    }
}

impl Ui {
    /// The pictures of nodes the frame just built didn't draw, taken out: a drawing
    /// whose id changed, a box whose paint stopped being rich, a node no longer shown.
    fn undrawn_pics(&mut self) -> Vec<paint::Pic> {
        let drawn = std::mem::take(&mut self.pics_drawn);
        let mut gone = Vec::new();
        self.pics.retain(|key, cell| {
            if drawn.contains(key) {
                return true;
            }
            gone.extend(cell.borrow_mut().take());
            false
        });
        gone
    }
}

/// One view in the chat.
#[derive(IntoElement)]
pub struct WeftView {
    view: Arc<View>,
    picked: Option<Arc<Picked>>,
    key: SharedString,
    theme: Theme,
    room: f32,
    scale: f32,
    files: HashMap<String, String>,
    on_act: OnAct,
    on_right: Option<OnRight>,
    /// The message it's in, which its sounds go by with its id (`audio::key`); none
    /// where it can't sound.
    message: Option<String>,
    invalid: Option<Arc<super::Invalid>>,
}

impl WeftView {
    /// What a right click on it opens: the view's menu.
    pub fn on_right(mut self, f: OnRight) -> WeftView {
        self.on_right = Some(f);
        self
    }

    /// The view as part of message `message`: it plays its sounds and sequencers, and
    /// the instance's `view.sound` for it.
    pub fn in_message(mut self, message: &str) -> WeftView {
        self.message = Some(message.to_string());
        self
    }

    /// The fields of a form of it the instance refused (`view.invalid`), drawn with
    /// their words under them until each changes.
    pub fn invalid(mut self, invalid: Option<Arc<super::Invalid>>) -> WeftView {
        self.invalid = invalid;
        self
    }

    /// The view `view` in the message part `key`, in a column `room` wide, with the
    /// person's text scale, its pictures from `files` (by SHA-256, as the app keeps
    /// them), and `on_act` for what's pressed. With `picked`, what the person filtered
    /// and sorted in it here, the tree the instance gave for that is drawn in place of
    /// its own.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        view: Arc<View>,
        picked: Option<Arc<Picked>>,
        key: impl Into<SharedString>,
        p: Palette,
        tint: Hsla,
        room: f32,
        scale: f32,
        files: &HashMap<String, String>,
        on_act: OnAct,
    ) -> WeftView {
        let view = picked.as_ref().and_then(|p| p.tree.clone()).unwrap_or(view);
        let files = view
            .pictures()
            .into_iter()
            .filter_map(|f| files.get(&f).map(|p| (f, p.clone())))
            .collect();
        WeftView {
            view,
            picked,
            key: key.into(),
            theme: Theme { p, tint, hue: 0.0 },
            room,
            scale,
            files,
            on_act,
            on_right: None,
            message: None,
            invalid: None,
        }
    }
}

/// A Lucide icon from its ops (an app's, `super::icon_ops`), `size` square, in `ink`.
pub fn icon_mark(ops: Arc<Vec<super::Op>>, size: f32, ink: Hsla, p: Palette) -> Div {
    let t = Theme {
        p,
        tint: ink,
        hue: 0.0,
    };
    div().size(px(size)).flex_none().child(
        canvas(
            |_, _, _| (),
            move |b, _, window, cx| {
                paint::drawing(
                    &ops,
                    [0.0, 0.0, 24.0, 24.0],
                    false,
                    None,
                    b,
                    None,
                    t,
                    ink,
                    &HashMap::new(),
                    window,
                    cx,
                )
            },
        )
        .size_full(),
    )
}

/// What the nodes inside one take from it: the text's colour and size, the form
/// they're in, the group whose hover they follow and the perspective they turn in.
#[derive(Clone)]
struct Ctx {
    fg: Hsla,
    /// Whether the box it's in lays it out in a column, where a fit width doesn't stretch.
    column: bool,
    size: f32,
    form: Option<Arc<Form>>,
    group: Option<SharedString>,
    /// The perspective of the box it's in, for a node that turns in 3D, as CSS's
    /// `perspective` gives a box's children and not those further in.
    persp: Option<Persp>,
    /// Where the nearest box around it that moves with `layout` shows this frame, or
    /// the view, which a node that moves with `layout` measures its place from.
    anchor: Rc<Cell<Option<Point<Pixels>>>>,
    /// The table it's in, when the person changes its cells: its id, and how a change goes.
    edits: Option<(String, Arc<super::TableEdit>)>,
    /// Whether a press on it is something's around it, a button's or a row's that drags
    /// (`Draw::presses`): its words don't start a selection then.
    pressed: bool,
}

/// The perspective a box gives what turns inside it: how far the eye is, in pixels,
/// and where the box is, noted as it's drawn, the eye being over its middle.
#[derive(Clone)]
struct Persp {
    d: f32,
    at: Rc<Cell<Option<Bounds<Pixels>>>>,
}

/// What of a node's pointer states is followed here rather than by GPUI's own, for a
/// transition or a transform GPUI's styles can't take.
#[derive(Clone, Copy, Default)]
struct Follows {
    hover: bool,
    /// The hover of the group it's in (`group-hover`).
    group: bool,
    press: bool,
}

/// How a node looks now: its style, what waits on the pointer, and what it and the
/// nodes inside it take.
struct Look {
    base: Style,
    states: Vec<(&'static str, Style)>,
    outer: Ctx,
    inner: Ctx,
    follow: Follows,
}

/// What drawing one view needs.
struct Draw {
    view: Arc<View>,
    /// What the person filtered and sorted in it here.
    picked: Option<Arc<Picked>>,
    /// Whether something in it moves, so the next frame is drawn too.
    moving: Cell<bool>,
    t: Theme,
    width: f32,
    scale: f32,
    key: SharedString,
    ui: Entity<Ui>,
    files: HashMap<String, String>,
    on_act: OnAct,
    /// What its sounds go by (`audio::key`), where it can sound, and the step each of
    /// its sequencers plays as it's heard now, which `current` lights.
    sound: Option<String>,
    heads: Vec<(String, usize)>,
    /// Where the view's top left is this frame, which a leaving node's place is from.
    origin: Rc<Cell<Option<Point<Pixels>>>>,
    /// How many times its tree has changed.
    turn: u64,
    /// The groups a node inside follows the hover of, noted as the nodes inside are
    /// built, before the group's own box is finished.
    groups: RefCell<HashSet<SharedString>>,
    /// Each zoomed drawing's and picture's zoom this frame, by node, which its pointer
    /// values go through.
    zooms: RefCell<HashMap<String, Rc<Cell<zoom::Zoom>>>>,
    /// What its players go by: its sounds' key, or one of its own outside a message.
    media: String,
    /// The players drawn in it this frame, by node.
    drawn_media: RefCell<Vec<String>>,
    /// The fields of a refused form that aren't right yet, with their words.
    errors: HashMap<String, String>,
    /// What's open of its menus as it's drawn.
    menus: menus::State,
    /// What lifts in it, by node, and where each node that drags or takes a drop is,
    /// as drawn last.
    grabs: Rc<HashMap<String, drag::Grab>>,
    spots: Rc<drag::Spots>,
}

impl RenderOnce for WeftView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let own = HERE.with(|h| format!("weft-{}-{}-{}", h.borrow(), self.key, self.view.id));
        let slot = window.use_keyed_state(ElementId::Name(own.clone().into()), cx, |_, cx| {
            let ui = held(&own).unwrap_or_else(|| {
                cx.new(|_| {
                    let mut u = Ui::default();
                    u.own = own.clone();
                    u
                })
            });
            let _watch = cx.observe(&ui, |_, _, cx| cx.notify());
            Slot { ui, _watch }
        });
        let ui = slot.read(cx).ui.clone();
        // A view whose logic stopped keeps its last tree, and its handlers do nothing.
        let on_act: OnAct = if self.view.stopped.is_some() {
            let inner = self.on_act.clone();
            Rc::new(move |a: Act, cx: &mut App| {
                if a.action != "event" {
                    inner(a, cx)
                }
            })
        } else {
            self.on_act.clone()
        };
        let act = on_act.clone();
        UIS.with(|u| {
            let mut u = u.borrow_mut();
            if u.len() > 256 {
                u.retain(|_, w| w.upgrade().is_some());
            }
            u.insert(self.key.to_string(), ui.downgrade());
        });
        // Files its fields were given before it was drawn: theirs now.
        let given: Vec<(String, Given)> = GIVEN.with(|g| {
            let mut g = g.borrow_mut();
            let mine: Vec<(String, String)> = g
                .keys()
                .filter(|(k, _)| *k == self.key.as_ref())
                .cloned()
                .collect();
            mine.into_iter()
                .filter_map(|k| g.remove(&k).map(|v| (k.1, v)))
                .collect()
        });
        // A new refusal's fields, until each changes.
        let fresh_files = !given.is_empty();
        let refused = self.invalid.clone();
        let errors = ui.update(cx, |u, _| {
            u.act = Some(act);
            for (node, (files, local)) in given {
                u.values.insert(node, Value::Array(files));
                u.local.extend(local);
            }
            if let Some(r) = refused.filter(|r| r.seq != u.refused) {
                u.refused = r.seq;
                u.errors = r.errors.clone();
            }
            u.errors.clone()
        });
        if fresh_files {
            hold(&ui, cx);
        }
        let width = match self.view.width {
            Width::Px(n) => n.min(self.room),
            _ => self.room,
        };
        // A view with its own theme is drawn in it whatever the app's, its agent's
        // colour as that theme has it.
        let theme = match self.view.dark {
            Some(dark) if dark != self.theme.p.dark => Theme {
                p: Palette::new(dark),
                tint: tint_in(self.theme.tint, self.theme.p.dark, dark),
                hue: 0.0,
            },
            _ => self.theme,
        };
        let mut keyed = HashMap::new();
        keys_in(&self.view.tree, &mut keyed);
        // Its sounds and sequencers, played by the app's mixer, and where their playhead is.
        let sound = self
            .message
            .as_deref()
            .map(|m| super::audio::key(m, &self.view.id));
        let mut heads = Vec::new();
        if let Some(k) = &sound {
            super::audio::sync(k, &self.view, &self.files);
            let (h, going) = super::audio::heads(k);
            heads = h;
            if going {
                window.request_animation_frame();
            }
        }
        let turn = changed_tree(&ui, &self.view, cx);
        let has_right = self.on_right.is_some();
        let menus = ui.update(cx, |u, _| {
            u.menus.has_right = has_right;
            u.menus.clone()
        });
        // What drags in it, and where each is (docs/weft-ir.md, "Dragging").
        let (grabs, spots) = drag::ready(&ui, &self.view.tree, cx);
        let origin: Rc<Cell<Option<Point<Pixels>>>> = Rc::default();
        // Its players: outside a message they go by the view's own key, and it's on
        // screen while it's drawn.
        let media = sound
            .clone()
            .unwrap_or_else(|| super::audio::key(&self.key, &self.view.id));
        if sound.is_none() && players::any(&self.view.tree) {
            super::audio::seen(&media);
        }
        let d = Draw {
            view: self.view.clone(),
            picked: self.picked.clone(),
            moving: Cell::new(false),
            t: theme,
            width,
            scale: self.scale,
            key: self.key.clone(),
            ui,
            files: self.files,
            on_act,
            sound: sound.clone(),
            heads,
            origin: origin.clone(),
            turn,
            groups: RefCell::default(),
            zooms: RefCell::default(),
            media,
            drawn_media: RefCell::default(),
            errors,
            menus,
            grabs: Rc::new(grabs),
            spots,
        };
        let ctx = Ctx {
            fg: theme.p.ink,
            column: true,
            size: 14.0 * self.scale,
            form: None,
            group: None,
            persp: None,
            anchor: origin.clone(),
            edits: None,
            pressed: false,
        };
        let ui = d.ui.clone();
        ui.update(cx, |u, _| u.pics_drawn.clear());
        let root = d.node(&self.view.tree, &ctx, window, cx);
        let ghosts = d.ghosts(&ctx, window, cx);
        // What's lifted, over everything, and what follows the pointer while it is.
        let lifted = d.lifted(&ctx, window, cx);
        let watch = d.drag_watch(cx);
        players::keep(&d.media, &d.drawn_media.borrow(), window);
        if d.moving.get() {
            window.request_animation_frame();
        }
        // What this frame doesn't draw leaves GPUI's atlas now, not when the view goes.
        for p in ui.update(cx, |u, _| u.undrawn_pics()) {
            paint::let_go(p, window);
        }
        // A zoom goes with its node, so another that takes its id starts whole.
        let zoomed = d.zooms.borrow();
        ui.update(cx, |u, _| u.zooms.retain(|id, _| zoomed.contains_key(id)));
        drop(zoomed);
        let root = Origin {
            child: root,
            at: origin,
        };
        // A press in it makes it where a paste of files goes: the drop the press landed
        // in, or its first (docs/weft-spec.md, "Files").
        let first = first_drop(&self.key, &self.view.tree, false);
        let aims = (first.is_some(), d.on_act.clone());
        let view = div()
            .id(ElementId::Name(format!("weft-{}", self.key).into()))
            .when(aims.0, |d| {
                let on_act = aims.1.clone();
                d.on_mouse_down(MouseButton::Left, move |_, _, _| {
                    let spec = PRESSED_DROP
                        .with(|p| p.borrow_mut().take())
                        .or_else(|| first.clone());
                    if let Some(s) = spec {
                        AIM.with(|a| *a.borrow_mut() = Some((on_act.clone(), s)));
                    }
                })
            })
            // A press anywhere in it lets it sound, here, from now on.
            .when_some(sound, |d, k| {
                d.capture_any_mouse_down(move |_, _, _| super::audio::pressed(&k))
            })
            .relative()
            .min_w_0()
            .map(|e| match self.view.width {
                Width::Fill => e.w_full(),
                Width::Fit => e.max_w_full(),
                Width::Px(n) => e.w(px(n)).max_w_full(),
            })
            .text_color(theme.p.ink)
            .text_size(px(14.0 * self.scale))
            .child(root)
            // What's leaving is drawn over the rest, where it was.
            .children(ghosts)
            .children(lifted)
            .children(watch)
            .when_some(self.view.stopped.clone(), |d, why| {
                d.child(stopped_line(theme.p, why))
            })
            .when_some(self.on_right, |d, f| {
                d.on_mouse_down(MouseButton::Right, move |e, window, cx| {
                    if IN_FIELD.with(|c| c.take()) == Some(e.position) {
                        return;
                    }
                    cx.stop_propagation();
                    f(e, window, cx);
                })
            });
        if keyed.is_empty() {
            return view;
        }
        keyable(view, &ui, Rc::new(keyed), cx)
    }
}

/// A view whose nodes hear keys: they go to it once the person presses inside it,
/// to the node pressed last with key handlers or its nearest one above, until they
/// press elsewhere or press Escape. The app keeps its shortcuts (Ctrl or ⌘ with a key)
/// and typing in a field.
fn keyable(
    view: Stateful<Div>,
    ui: &Entity<Ui>,
    keyed: Rc<HashMap<String, Arc<Keys>>>,
    cx: &mut App,
) -> Stateful<Div> {
    let focus = ui.update(cx, |u, cx| {
        u.focus.get_or_insert_with(|| cx.focus_handle()).clone()
    });
    let (pressed, out, down, up) = (ui.clone(), ui.clone(), ui.clone(), ui.clone());
    let (down_keys, up_keys) = (keyed.clone(), keyed);
    let (down_focus, up_focus) = (focus.clone(), focus.clone());
    view.track_focus(&focus)
        // A press in it starts again; a node with key handlers it lands in takes them.
        .capture_any_mouse_down(move |_, _, cx| {
            pressed.update(cx, |u, _| u.key_to = None);
        })
        .on_mouse_down_out(move |_, _, cx| {
            out.update(cx, |u, _| u.key_to = None);
        })
        .on_key_down(move |e: &KeyDownEvent, window, cx| {
            let k = &e.keystroke;
            // Typing in a field is the field's, and Ctrl or ⌘ with a key the app's.
            if !down_focus.is_focused(window) || k.modifiers.control || k.modifiers.platform {
                return;
            }
            let Some(to) = down.read(cx).key_to.clone() else {
                return;
            };
            if k.key == "escape" {
                down.update(cx, |u, _| u.key_to = None);
                window.blur(cx);
                return;
            }
            let Some(h) = down_keys.get(&to).and_then(|ks| ks.down.clone()) else {
                return;
            };
            cx.stop_propagation();
            let v = input::key(&k.key, k.key_char.as_deref(), mods(&k.modifiers), e.is_held);
            Draw::now(&down, &to, &h, v, cx);
        })
        .on_key_up(move |e: &KeyUpEvent, window, cx| {
            let k = &e.keystroke;
            if !up_focus.is_focused(window) || k.modifiers.control || k.modifiers.platform {
                return;
            }
            let Some(to) = up.read(cx).key_to.clone() else {
                return;
            };
            let Some(h) = up_keys.get(&to).and_then(|ks| ks.up.clone()) else {
                return;
            };
            cx.stop_propagation();
            let v = input::key(&k.key, k.key_char.as_deref(), mods(&k.modifiers), false);
            Draw::now(&up, &to, &h, v, cx);
        })
}

/// The nodes with key handlers in `n`, by id.
fn keys_in(n: &Node, out: &mut HashMap<String, Arc<Keys>>) {
    if let Some(k) = &n.keys {
        out.insert(n.id.clone(), k.clone());
    }
    if let Kind::Table { rows, .. } = &n.kind {
        for c in rows.iter().flatten().flat_map(|cell| &cell.c) {
            keys_in(c, out);
        }
    }
    for c in &n.c {
        keys_in(c, out);
    }
}

/// Every node in a tree, `n` first.
fn each<'a>(n: &'a Node, f: &mut impl FnMut(&'a Node)) {
    f(n);
    if let Kind::Table { rows, .. } = &n.kind {
        for c in rows.iter().flatten().flat_map(|cell| &cell.c) {
            each(c, f);
        }
    }
    for c in &n.c {
        each(c, f);
    }
}

/// The nodes that left `old` for `now` (whose ids are `ids`) with an exit, outermost
/// first: one inside a node that leaves with an exit goes with it.
fn gone_with_exits<'a>(old: &'a Node, ids: &HashSet<&str>, out: &mut Vec<&'a Node>) {
    if !ids.contains(old.id.as_str()) && old.s.exit.is_some() {
        out.push(old);
        return;
    }
    let mut kids: Vec<&Node> = old.c.iter().collect();
    if let Kind::Table { rows, .. } = &old.kind {
        kids.extend(rows.iter().flatten().flat_map(|cell| &cell.c));
    }
    for c in kids {
        gone_with_exits(c, ids, out);
    }
}

/// A node as it's drawn while it leaves: its own style without what moves it in, its
/// motion or anything else that would play again.
fn ghostly(n: &Node) -> Node {
    let mut g = n.clone();
    for s in std::iter::once(&mut g.s).chain(g.v.iter_mut().map(|(_, s)| s)) {
        s.enter = None;
        s.exit = None;
        s.tr = None;
        s.anim = None;
    }
    g.press = None;
    g.ptr = None;
    g.keys = None;
    g.tip = None;
    g.burst = None;
    g.menu = None;
    g.sort = None;
    g.drag = None;
    g.takes = None;
    g.c = g.c.iter().map(ghostly).collect();
    g
}

/// How many times the view's tree has changed, `view` being the one drawn now: on a
/// change, what left with an exit starts to leave, and what's kept for nodes no longer
/// in it goes, so one that comes back enters again.
fn changed_tree(ui: &Entity<Ui>, view: &Arc<View>, cx: &mut App) -> u64 {
    ui.update(cx, |u, _| {
        if u.last.as_ref().is_some_and(|l| Arc::ptr_eq(l, view)) {
            return u.turn;
        }
        let now = Instant::now();
        let mut ids = HashSet::new();
        each(&view.tree, &mut |n| {
            ids.insert(n.id.as_str());
        });
        if let Some(old) = u.last.take() {
            let mut gone = Vec::new();
            gone_with_exits(&old.tree, &ids, &mut gone);
            for n in gone {
                let Some(was) = u.exits.get(&n.id) else {
                    continue;
                };
                let (Some(at), Some(fg)) = (was.at.get(), was.fg.get()) else {
                    continue;
                };
                let Some(exit) = n.s.exit.clone() else {
                    continue;
                };
                u.leaving.push(Ghost {
                    node: ghostly(n),
                    exit,
                    at,
                    fg,
                    size: was.size.get(),
                    start: now,
                });
            }
        }
        // One back while it was leaving comes back as it is.
        u.leaving.retain(|g| !ids.contains(g.node.id.as_str()));
        u.ranks.clear();
        staggered(&view.tree, &u.entered, &mut u.ranks);
        u.entered.retain(|k, _| ids.contains(k.as_str()));
        u.started
            .retain(|k, _| ids.contains(k.rsplit_once('/').map_or(k.as_str(), |(id, _)| id)));
        u.tweens.retain(|k, _| ids.contains(k.as_str()));
        u.flips.retain(|k, _| ids.contains(k.as_str()));
        u.exits.retain(|k, _| ids.contains(k.as_str()));
        u.last = Some(view.clone());
        u.turn += 1;
        u.turn
    })
}

/// How long each child of `n` and below that hasn't entered yet waits after its
/// siblings that enter with it, `stagger` ms each, by id, into `out`.
fn staggered(n: &Node, entered: &HashMap<String, Instant>, out: &mut HashMap<String, f32>) {
    let mut rank = 0.0;
    for k in &n.c {
        if let Some(e) = &k.s.enter {
            if e.stagger > 0.0 && !entered.contains_key(&k.id) {
                out.insert(k.id.clone(), rank * e.stagger);
                rank += 1.0;
            }
        }
        staggered(k, entered, out);
    }
    if let Kind::Table { rows, .. } = &n.kind {
        for k in rows.iter().flatten().flat_map(|cell| &cell.c) {
            staggered(k, entered, out);
        }
    }
}

fn mods(m: &Modifiers) -> Mods {
    Mods {
        shift: m.shift,
        alt: m.alt,
        ctrl: m.control,
        meta: m.platform,
    }
}

/// The thread colours, by name, as `crate::thread::color` knows them.
const THREADS: [&str; 12] = [
    "periwinkle",
    "mint",
    "apricot",
    "pink",
    "sky",
    "gold",
    "lavender",
    "grey",
    "coral",
    "moss",
    "teal",
    "plum",
];

/// The agent's colour `tint`, as the app's theme (`was` dark or not) has it, as the
/// theme `dark` has it: the same thread colour, or an agent's own one made light or
/// dark enough to read there.
fn tint_in(tint: Hsla, was: bool, dark: bool) -> Hsla {
    if let Some(name) = THREADS
        .iter()
        .find(|n| crate::thread::color(n, was) == tint)
    {
        return crate::thread::color(name, dark);
    }
    let mut c = tint;
    c.l = if dark {
        c.l.clamp(0.62, 0.8)
    } else {
        c.l.clamp(0.3, 0.52)
    };
    c
}

/// Under a view whose logic stopped, one quiet line: why.
fn stopped_line(p: Palette, why: String) -> Div {
    div()
        .pt(px(crate::tokens::space::XS + 2.0))
        .text_size(px(crate::tokens::size::CAPTION))
        .text_color(p.ink_3)
        .child(stopped_words(&why))
}

/// The side of the picture icon a picture that isn't here shows, in pixels, for a box
/// whose shorter side is `side`: two fifths of it, 12 to 24, as the iPhone and the
/// web renderer size it. A 40px avatar gets 16.
pub fn placeholder_icon(side: f32) -> f32 {
    (side * 0.4).clamp(12.0, 24.0)
}

/// The line under a stopped view, from the words why (docs/weft-spec.md, "Logic"):
/// "This view stopped: it took too long".
pub fn stopped_words(why: &str) -> String {
    let why = why.trim();
    if why.starts_with("This view stopped") {
        return why.to_string();
    }
    format!("This view stopped: {why}")
}

fn length(l: Len, scale: f32) -> Length {
    match l {
        Len::Px(v) => px(v * scale).into(),
        Len::Pct(f) => relative(f).into(),
        Len::Full => relative(1.0).into(),
        Len::Fit | Len::Auto => Length::Auto,
    }
}

/// `s` on a GPUI style, as far as GPUI draws it: the whole of it for a node, or a
/// variant's over it for hover and press.
fn refine(t: Theme, r: &mut StyleRefinement, s: &Style, fg: Hsla, scale: f32) {
    let k = |v: f32| px(v * scale);
    if let Some(d) = &s.display {
        r.display = Some(match d.as_str() {
            "grid" => Display::Grid,
            "none" => Display::None,
            _ => Display::Flex,
        });
    }
    if let Some(d) = &s.dir {
        r.flex_direction = Some(match d.as_str() {
            "row" => FlexDirection::Row,
            "row-rev" => FlexDirection::RowReverse,
            "col-rev" => FlexDirection::ColumnReverse,
            _ => FlexDirection::Column,
        });
    }
    if let Some(w) = s.wrap {
        r.flex_wrap = Some(if w { FlexWrap::Wrap } else { FlexWrap::NoWrap });
    }
    if let Some([row, col]) = s.gap {
        r.gap.height = Some(k(row).into());
        r.gap.width = Some(k(col).into());
    }
    let items = |a: &str| match a {
        "start" => AlignItems::FlexStart,
        "center" => AlignItems::Center,
        "end" => AlignItems::FlexEnd,
        "baseline" => AlignItems::Baseline,
        _ => AlignItems::Stretch,
    };
    if let Some(a) = &s.align {
        r.align_items = Some(items(a));
    }
    if let Some(a) = &s.self_align {
        r.align_self = Some(match a.as_str() {
            "start" => AlignSelf::FlexStart,
            "center" => AlignSelf::Center,
            "end" => AlignSelf::FlexEnd,
            "baseline" => AlignSelf::Baseline,
            _ => AlignSelf::Stretch,
        });
    }
    let justify = |j: &str| match j {
        "center" => JustifyContent::Center,
        "end" => JustifyContent::FlexEnd,
        "between" => JustifyContent::SpaceBetween,
        "around" => JustifyContent::SpaceAround,
        "evenly" => JustifyContent::SpaceEvenly,
        _ => JustifyContent::FlexStart,
    };
    if let Some(j) = &s.justify {
        r.justify_content = Some(justify(j));
    }
    if let Some(c) = &s.content {
        r.align_content = Some(match c.as_str() {
            "center" => AlignContent::Center,
            "end" => AlignContent::FlexEnd,
            "between" => AlignContent::SpaceBetween,
            "around" => AlignContent::SpaceAround,
            "evenly" => AlignContent::SpaceEvenly,
            "stretch" => AlignContent::Stretch,
            _ => AlignContent::FlexStart,
        });
    }
    if let Some(g) = s.grow {
        r.flex_grow = Some(g);
    }
    if let Some(g) = s.shrink {
        r.flex_shrink = Some(g);
    }
    if let Some(b) = s.basis {
        r.flex_basis = Some(length(b, scale));
    }
    let place = |p: [i32; 2]| {
        let start = if p[0] > 0 {
            GridPlacement::Line(p[0] as i16)
        } else {
            GridPlacement::Auto
        };
        let end = if p[1] < 0 {
            GridPlacement::Line(-1)
        } else {
            GridPlacement::Span(p[1].max(1) as u16)
        };
        start..end
    };
    if s.col.is_some() || s.row.is_some() {
        r.grid_location = Some(GridLocation {
            row: s
                .row
                .map(place)
                .unwrap_or(GridPlacement::Auto..GridPlacement::Auto),
            column: s
                .col
                .map(place)
                .unwrap_or(GridPlacement::Auto..GridPlacement::Auto),
        });
    }
    if let Some(a) = s.abs {
        r.position = Some(if a {
            Position::Absolute
        } else {
            Position::Relative
        });
    }
    if let Some(i) = s.inset {
        let side = |l: Option<Len>| l.map(|l| length(l, scale));
        r.inset.top = side(i[0]);
        r.inset.right = side(i[1]);
        r.inset.bottom = side(i[2]);
        r.inset.left = side(i[3]);
    }
    if let Some(l) = s.w {
        r.size.width = Some(length(l, scale));
    }
    if let Some(l) = s.h {
        r.size.height = Some(length(l, scale));
    }
    if let Some(l) = s.minw {
        r.min_size.width = Some(length(l, scale));
    }
    if let Some(l) = s.minh {
        r.min_size.height = Some(length(l, scale));
    }
    if let Some(l) = s.maxw {
        r.max_size.width = Some(length(l, scale));
    }
    if let Some(l) = s.maxh {
        r.max_size.height = Some(length(l, scale));
    }
    if let Some(a) = s.aspect {
        r.aspect_ratio = Some(a);
    }
    if let Some(p) = s.p {
        r.padding.top = Some(k(p[0]).into());
        r.padding.right = Some(k(p[1]).into());
        r.padding.bottom = Some(k(p[2]).into());
        r.padding.left = Some(k(p[3]).into());
    }
    if let Some(m) = s.m {
        let side = |v: Option<f32>| -> Length {
            match v {
                Some(v) => k(v).into(),
                None => Length::Auto,
            }
        };
        r.margin.top = Some(side(m[0]));
        r.margin.right = Some(side(m[1]));
        r.margin.bottom = Some(side(m[2]));
        r.margin.left = Some(side(m[3]));
    }
    if let Some(o) = &s.overflow {
        if o == "hidden" {
            r.overflow.x = Some(Overflow::Hidden);
            r.overflow.y = Some(Overflow::Hidden);
        }
    }
    if let Some(bg) = s.bg.as_ref().filter(|p| !p.rich()) {
        r.background = Some(t.paint(bg, fg).into());
    }
    if let Some(c) = &s.fg {
        r.text.color = Some(t.color(c, fg));
    }
    if let Some(b) = s.bw {
        r.border_widths.top = Some(px(b[0]).into());
        r.border_widths.right = Some(px(b[1]).into());
        r.border_widths.bottom = Some(px(b[2]).into());
        r.border_widths.left = Some(px(b[3]).into());
    }
    if let Some(c) = &s.bc {
        r.border_color = Some(t.color(c, fg));
    }
    if s.bs.as_deref() == Some("dashed") || s.bs.as_deref() == Some("dotted") {
        r.border_style = Some(BorderStyle::Dashed);
    }
    if let Some(c) = s.r {
        r.corner_radii.top_left = Some(k(c[0]).into());
        r.corner_radii.top_right = Some(k(c[1]).into());
        r.corner_radii.bottom_right = Some(k(c[2]).into());
        r.corner_radii.bottom_left = Some(k(c[3]).into());
    }
    if s.shadow.is_some() || s.ring.is_some() {
        let mut shadows: Vec<BoxShadow> = s
            .shadow
            .iter()
            .flatten()
            .map(|sh| BoxShadow {
                color: t.color(&sh.color, fg),
                offset: point(px(sh.x), px(sh.y)),
                blur_radius: px(sh.blur),
                spread_radius: px(sh.spread),
                inset: false,
            })
            .collect();
        if let Some((w, c)) = &s.ring {
            shadows.push(BoxShadow {
                color: t.color(c, fg),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(*w),
                inset: false,
            });
        }
        r.box_shadow = Some(shadows);
    }
    if let Some(o) = s.opacity {
        r.opacity = Some(o);
    }
    if let Some(v) = s.size {
        r.text.font_size = Some(k(v).into());
    }
    if let Some(w) = s.weight {
        r.text.font_weight = Some(FontWeight(w));
    }
    if s.mono == Some(true) {
        r.text.font_family = Some(crate::prefs::mono_font().into());
    }
    if let Some(i) = s.italic {
        r.text.font_style = Some(if i {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        });
    }
    if let Some(lh) = s.lhpx {
        r.text.line_height = Some(k(lh).into());
    } else if let Some(lh) = s.lh {
        r.text.line_height = Some(relative(lh));
    }
    if let Some(a) = &s.talign {
        r.text.text_align = Some(match a.as_str() {
            "center" => TextAlign::Center,
            "right" => TextAlign::Right,
            _ => TextAlign::Left,
        });
    }
    match s.deco.as_deref() {
        Some("underline") => {
            r.text.underline = Some(UnderlineStyle {
                thickness: px(1.0),
                color: None,
                wavy: false,
            })
        }
        Some("strike") => {
            r.text.strikethrough = Some(StrikethroughStyle {
                thickness: px(1.0),
                color: None,
            })
        }
        _ => {}
    }
    if let Some(n) = s.clamp {
        r.text.line_clamp = Some(n);
        r.text.text_overflow = Some(TextOverflow::Truncate("…".into()));
    }
    if s.ws.as_deref() == Some("nowrap") {
        r.text.white_space = Some(WhiteSpace::Nowrap);
    }
}

/// What a press on a switch or a check box does, which a press on its words does too.
type OnFlip = Rc<dyn Fn(&mut App)>;

/// `mark` (a switch, a check box, a radio's round) in the middle of a box one line of
/// its words tall: beside words that wrap, it lines up with their first line.
fn first_line(mark: AnyElement) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .child(mark)
        // A letter cut to no width: a line of the words' height, which shows nothing.
        .child(div().w(px(0.0)).overflow_hidden().child("M"))
}

fn cased(text: &str, case: Option<&str>) -> String {
    match case {
        Some("upper") => text.to_uppercase(),
        Some("lower") => text.to_lowercase(),
        Some("cap") => text
            .split(' ')
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
        _ => text.to_string(),
    }
}

impl Draw {
    /// A node's style as it holds now: its own with the variants that hold (the
    /// theme's, the view's width), and those that wait on the pointer.
    fn styles(&self, n: &Node) -> (Style, Vec<(&'static str, Style)>) {
        let mut base = n.s.clone();
        let mut states: Vec<(&'static str, Style)> = Vec::new();
        for (k, st) in &n.v {
            let mut holds = true;
            let mut state: Option<&'static str> = None;
            for part in k.split('+') {
                match part {
                    "dark" => holds &= self.t.p.dark,
                    "light" => holds &= !self.t.p.dark,
                    "sm" => holds &= self.width >= 420.0,
                    "md" => holds &= self.width >= 600.0,
                    "lg" => holds &= self.width >= 800.0,
                    // While its sequencer plays its step, as it's heard.
                    "current" => {
                        holds &= n.step.as_ref().is_some_and(|(seq, at)| {
                            self.heads.iter().any(|(s, i)| s == seq && i == at)
                        })
                    }
                    "hover" => state = Some("hover"),
                    "pressed" => state = Some("pressed"),
                    "group-hover" => state = Some("group-hover"),
                    // A field of a refused form, until it changes.
                    "invalid" => holds &= self.errors.contains_key(&n.id),
                    _ => holds = false,
                }
            }
            if !holds {
                continue;
            }
            match state {
                None => base = base.with(st),
                Some(name) => match states.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, had)) => *had = had.with(st),
                    None => states.push((name, st.clone())),
                },
            }
        }
        (base, states)
    }

    /// A node as the element it is. Each kind is drawn by a function of its own, and
    /// children are gathered before they're added, so a deep tree keeps little on the
    /// stack at each level of it.
    fn node(&self, n: &Node, ctx: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
        // A press asking first, in a column: the question takes the node's place.
        if ctx.column {
            if let Some(words) = self.asking_for(n, cx) {
                return self.asking_row(n, words).into_any_element();
            }
        }
        let mut l = self.look(n, ctx, cx);
        // Every colour it and what's in it paint, turned round the colour wheel.
        if let Some(h) = l.base.hue.filter(|h| *h != 0.0) {
            l.base.hue = None;
            l.inner.fg = hue_rotated(l.inner.fg, h);
            let turned = self.turned(h);
            let out = turned.kind_of(n, l, window, cx);
            if turned.moving.get() {
                self.moving.set(true);
            }
            // A group outside it follows the hover its nodes noted.
            self.groups.borrow_mut().extend(turned.groups.take());
            // The players it drew are the view's, kept while they're drawn.
            self.drawn_media
                .borrow_mut()
                .append(&mut turned.drawn_media.borrow_mut());
            return out;
        }
        self.kind_of(n, l, window, cx)
    }

    /// This drawing with its colours turned `degrees` more round the colour wheel.
    fn turned(&self, degrees: f32) -> Draw {
        Draw {
            view: self.view.clone(),
            picked: self.picked.clone(),
            moving: Cell::new(false),
            t: Theme {
                hue: self.t.hue + degrees,
                ..self.t
            },
            width: self.width,
            scale: self.scale,
            key: self.key.clone(),
            ui: self.ui.clone(),
            files: self.files.clone(),
            on_act: self.on_act.clone(),
            sound: self.sound.clone(),
            heads: self.heads.clone(),
            origin: self.origin.clone(),
            turn: self.turn,
            groups: RefCell::default(),
            zooms: RefCell::default(),
            media: self.media.clone(),
            drawn_media: RefCell::default(),
            errors: self.errors.clone(),
            menus: self.menus.clone(),
            grabs: self.grabs.clone(),
            spots: self.spots.clone(),
        }
    }

    /// A node as its kind draws it, as it looks now.
    fn kind_of(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        match &n.kind {
            Kind::Box { .. } => self.boxed(n, l, window, cx),
            Kind::Text { .. } => self.text_node(n, l),
            Kind::Img { .. } => self.picture(n, l, cx),
            Kind::Draw { .. } => self.drawn(n, l, cx),
            Kind::Chart(_) => self.chart(n, l, cx),
            Kind::Map(_) => self.map(n, l, cx),
            Kind::Table { .. } => self.table(n, l, window, cx),
            Kind::Input { .. } => self.input_node(n, l, window, cx),
            Kind::Select { .. } => self.select(n, l, window, cx),
            Kind::Toggle { .. } => self.toggle(n, l, cx),
            Kind::Tabs { .. } => self.tabs(n, l, window, cx),
            Kind::Details { .. } => self.details(n, l, window, cx),
            Kind::Progress { .. } => self.progress(n, l),
            Kind::Ring { .. } => self.ring(n, l, window, cx),
            Kind::Md { .. } => self.md(n, l, cx),
            Kind::Code { .. } => self.code(n, l),
            Kind::Particles { .. } => self.particles(n, l, cx),
            Kind::Sheet { .. } => self.sheet(n, l, window, cx),
            Kind::Media { .. } => self.media(n, l, window, cx),
            Kind::Other => {
                let d = self.start(&l);
                self.done(d, n, l)
            }
        }
    }

    /// How a node looks now, and what the nodes inside it take from it.
    #[inline(never)]
    fn look(&self, n: &Node, ctx: &Ctx, cx: &mut App) -> Box<Look> {
        let (mut base, mut states) = self.styles(n);
        let follow = self.motion(n, &mut base, &mut states, ctx, cx);
        self.drag_look(n, &mut base, ctx, cx);
        let fg = base
            .fg
            .as_ref()
            .map(|c| self.t.color(c, ctx.fg))
            .unwrap_or(ctx.fg);
        let size = base.size.map(|s| s * self.scale).unwrap_or(ctx.size);
        let column = !matches!(
            (base.display.as_deref(), base.dir.as_deref()),
            (Some("grid"), _) | (_, Some("row")) | (_, Some("row-rev"))
        );
        // What's in a node that moves with `layout` measures its place from it.
        let layout = base.tr.as_ref().is_some_and(|t| t.layout);
        let mut inner = Ctx {
            fg,
            column,
            size,
            form: ctx.form.clone(),
            group: ctx.group.clone(),
            persp: base.tf.filter(|t| t.persp > 0.0).map(|t| Persp {
                d: t.persp,
                at: Rc::new(Cell::new(None)),
            }),
            anchor: if layout {
                Rc::default()
            } else {
                ctx.anchor.clone()
            },
            edits: ctx.edits.clone(),
            pressed: ctx.pressed || self.presses(n),
        };
        // A node that leaves with an exit is drawn as it was, in what it took from
        // the boxes around it.
        if base.exit.is_some() {
            let was = self
                .ui
                .update(cx, |u, _| u.exits.entry(n.id.clone()).or_default().clone());
            was.fg.set(Some(ctx.fg));
            was.size.set(ctx.size);
        }
        if base.group == Some(true) {
            inner.group = Some(format!("weft-g-{}-{}", self.key, n.id).into());
        }
        if let Kind::Box { form: Some(f), .. } = &n.kind {
            inner.form = Some(f.clone());
        }
        if let Kind::Table { edit: Some(e), .. } = &n.kind {
            inner.edits = Some((n.id.clone(), e.clone()));
        }
        Box::new(Look {
            base,
            states,
            outer: ctx.clone(),
            inner,
            follow,
        })
    }

    /// Whether a press on `n` does something, or a drag from it lifts it: a button, a
    /// box with an action, a handler, a sound or particles, pointer handlers, a menu it
    /// opens, files it picks, a cell it changes, or a row that drags. The words in it
    /// are then the control's, not words to select, as a browser has a button's.
    fn presses(&self, n: &Node) -> bool {
        n.press.is_some()
            || n.fx.is_some()
            || n.burst.is_some()
            || n.ptr.is_some()
            || n.drop.is_some()
            || n.edit.is_some()
            || n.menu.as_ref().is_some_and(|m| !m.context)
            || self.grabs.contains_key(&n.id)
            || matches!(
                n.kind,
                Kind::Input { .. } | Kind::Select { .. } | Kind::Toggle { .. }
            )
    }

    /// What moves a node now, worked into its style as it shows this frame: its
    /// entrance, its animation, its hover or its group's when that eases (`tr`) or
    /// moves it, and its press when that moves it. Says which of those are followed
    /// here, which takes them out of `states`.
    #[inline(never)]
    fn motion(
        &self,
        n: &Node,
        base: &mut Style,
        states: &mut Vec<(&'static str, Style)>,
        ctx: &Ctx,
        cx: &mut App,
    ) -> Follows {
        let fg = ctx.fg;
        let state = |states: &[(&'static str, Style)], name: &str| {
            states.iter().position(|(s, _)| *s == name)
        };
        // GPUI's pressed style can't move a node, so one that does is followed here,
        // and its hover with it, so the press is put over the hover as GPUI would.
        let press = state(states, "pressed").is_some_and(|i| states[i].1.tf.is_some());
        let follow = Follows {
            hover: state(states, "hover")
                .is_some_and(|i| press || base.tr.is_some() || states[i].1.tf.is_some()),
            // Nor can its group-hover style: the group's hover is noted where the group
            // is drawn (`finish`) and followed here, as its own hover is.
            group: ctx.group.is_some()
                && state(states, "group-hover")
                    .is_some_and(|i| press || base.tr.is_some() || states[i].1.tf.is_some()),
            press,
        };
        let changes = base.tr.as_ref().is_some_and(Tr::changes);
        if base.anim.is_none()
            && base.enter.is_none()
            && !changes
            && !follow.hover
            && !follow.group
            && !follow.press
        {
            return follow;
        }
        if let Some(g) = ctx.group.clone().filter(|_| follow.group) {
            self.groups.borrow_mut().insert(g);
        }
        let now = Instant::now();
        let still = cx.reduce_motion();
        // A change to its style, from logic, update_view or its data, eases first, under
        // what the pointer does.
        if changes {
            self.changed(n, base, fg, now, still, cx);
        }
        for (name, on) in [
            ("hover", follow.hover),
            ("group-hover", follow.group),
            ("pressed", follow.press),
        ] {
            let Some(i) = state(states, name).filter(|_| on) else {
                continue;
            };
            let (_, st) = states.remove(i);
            let ui = self.ui.read(cx);
            let seen = match name {
                "hover" => ui.hovered.get(&n.id),
                "group-hover" => ctx.group.as_ref().and_then(|g| ui.hovered.get(g.as_ref())),
                _ => ui.pressed.get(&n.id),
            };
            let (on, since) = match seen {
                Some((on, t)) => (*on, Some(*t)),
                None => (false, None),
            };
            let k = match (since, &base.tr) {
                (Some(t), Some(tr)) if !still && tr.ms > 0.0 => {
                    let raw = ((since_ms(t, now) - tr.delay) / tr.ms).clamp(0.0, 1.0);
                    if raw < 1.0 {
                        self.moving.set(true);
                    }
                    eased(tr.ease, raw)
                }
                _ => 1.0,
            };
            let tr = base.tr.clone();
            *base = self.between(base, &st, on, k, tr.as_ref(), fg);
        }
        if let Some(a) = base.anim.clone() {
            let keys: &[Key] = match self.view.keyframes.get(&a.name) {
                Some(k) => k,
                None => own_keys(&a.name).unwrap_or(&[]),
            };
            let start = self.first_seen(false, &format!("{}/{}", n.id, a.name), now, cx);
            let ms = since_ms(start, now);
            if !still && !keys.is_empty() {
                if a.going(ms) {
                    self.moving.set(true);
                }
                if let Some(p) = a.phase(ms) {
                    self.keyed(base, keys, p, a.ease, fg);
                }
            }
        }
        if let Some(e) = base.enter.clone() {
            let start = self.first_seen(true, &n.id, now, cx);
            let raw = e.raw(since_ms(start, now));
            if raw < 1.0 {
                self.moving.set(true);
                // From its entrance's look, held there through its delay. With less
                // motion, only its fade.
                let k = eased(e.ease, raw.max(0.0));
                base.opacity = Some(base.opacity.unwrap_or(1.0) * lerp(e.fade, 1.0, k));
                if !still {
                    entered_by(base, &e, 1.0 - k);
                }
            }
        }
        follow
    }

    /// A change to a node's style eased as its `tr` says, from how it showed to how its
    /// style has it now: its colours, opacity, transform and size. With less motion,
    /// only its colours and opacity.
    fn changed(
        &self,
        n: &Node,
        base: &mut Style,
        fg: Hsla,
        now: Instant,
        still: bool,
        cx: &mut App,
    ) {
        let Some(tr) = base.tr.clone() else {
            return;
        };
        // Its colours as they are before a hue turns them, so a hue turning round them
        // doesn't start it again each frame; the hue turns what it shows.
        let flat = Theme { hue: 0.0, ..self.t };
        let to = Snap::of(base, &flat, hue_rotated(fg, -self.t.hue));
        let (shown, moving) = self.ui.update(cx, |u, _| {
            let t = u.tweens.entry(n.id.clone()).or_insert_with(|| Tween {
                from: to.clone(),
                to: to.clone(),
                start: None,
                tr: tr.clone(),
            });
            if t.to != to {
                let (was, _) = t.at(now, still);
                *t = Tween {
                    from: was,
                    to: to.clone(),
                    start: Some(now),
                    tr: tr.clone(),
                };
            }
            t.at(now, still)
        });
        if !moving {
            return;
        }
        self.moving.set(true);
        if tr.colors {
            if shown.fg.is_some() {
                base.fg = shown.fg.map(|c| solid(c, 0.0));
            }
            if !shown.rich {
                base.bg = shown.bg.map(|c| Paint::Color(solid(c, 0.0)));
            }
            base.bc = shown.bc.map(|c| solid(c, 0.0));
        }
        if tr.opacity {
            base.opacity = Some(shown.opacity);
        }
        if tr.transform {
            base.tf = Some(shown.tf);
        }
        if tr.size {
            base.w = shown.w;
            base.h = shown.h;
        }
    }

    /// When a node first showed, or its animation started, by `id`.
    fn first_seen(&self, enter: bool, id: &str, now: Instant, cx: &mut App) -> Instant {
        self.ui.update(cx, |u, _| {
            let m = if enter {
                &mut u.entered
            } else {
                &mut u.started
            };
            match m.get(id) {
                Some(t) => *t,
                None => {
                    // An entrance with `stagger` waits its turn among the siblings that
                    // came with it.
                    let after = if enter {
                        u.ranks.get(id).copied().unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let start = now + Duration::from_secs_f32(after.max(0.0) / 1000.0);
                    let m = if enter {
                        &mut u.entered
                    } else {
                        &mut u.started
                    };
                    m.insert(id.to_string(), start);
                    start
                }
            }
        })
    }

    /// A node's style `k` of the way from how it was to how it is now, as its hover
    /// came (`on`) or went: what `tr` eases moves along, the rest is as it is now.
    fn between(
        &self,
        base: &Style,
        hover: &Style,
        on: bool,
        k: f32,
        tr: Option<&Tr>,
        fg: Hsla,
    ) -> Style {
        let over = base.with(hover);
        let (from, to) = if on { (base, &over) } else { (&over, base) };
        let mut now = to.clone();
        let Some(tr) = tr.filter(|_| k < 1.0) else {
            return now;
        };
        if tr.colors {
            let ink =
                |c: &Option<Color>, or: Hsla| c.as_ref().map(|c| self.t.color(c, fg)).unwrap_or(or);
            if from.fg.is_some() || to.fg.is_some() {
                now.fg = Some(solid(
                    blend(ink(&from.fg, fg), ink(&to.fg, fg), k),
                    self.t.hue,
                ));
            }
            let none = transparent_black();
            if from.bc.is_some() || to.bc.is_some() {
                now.bc = Some(solid(
                    blend(ink(&from.bc, none), ink(&to.bc, none), k),
                    self.t.hue,
                ));
            }
            let flat = |p: &Option<Paint>| match p {
                None => Some(none),
                Some(Paint::Color(c)) => Some(self.t.color(c, fg)),
                _ => None,
            };
            if from.bg.is_some() || to.bg.is_some() {
                if let (Some(a), Some(b)) = (flat(&from.bg), flat(&to.bg)) {
                    now.bg = Some(Paint::Color(solid(blend(a, b, k), self.t.hue)));
                }
            }
        }
        if tr.opacity && (from.opacity.is_some() || to.opacity.is_some()) {
            now.opacity = Some(lerp(
                from.opacity.unwrap_or(1.0),
                to.opacity.unwrap_or(1.0),
                k,
            ));
        }
        if tr.transform && (from.tf.is_some() || to.tf.is_some()) {
            now.tf = Some(
                from.tf
                    .unwrap_or_default()
                    .mix(&to.tf.unwrap_or_default(), k),
            );
        }
        now
    }

    /// A node's style at `p` through an animation's keyframes, eased by `e`.
    #[inline(never)]
    fn keyed(&self, base: &mut Style, keys: &[Key], p: f32, e: Ease, fg: Hsla) {
        if let Some(o) = track_num(keys, |k| k.opacity, Some(base.opacity.unwrap_or(1.0)), p, e) {
            base.opacity = Some(o);
        }
        let own = base.tf.unwrap_or_default();
        let mut tf = own;
        let mut moved = false;
        type Part = fn(&Key) -> Option<[f32; 2]>;
        let pairs: [(Part, &mut [f32; 2]); 4] = [
            (|k| k.tx, &mut tf.tx),
            (|k| k.ty, &mut tf.ty),
            (|k| k.scale, &mut tf.scale),
            (|k| k.skew, &mut tf.skew),
        ];
        for (get, into) in pairs {
            if let Some(v) = track_pair(keys, get, *into, p, e) {
                *into = v;
                moved = true;
            }
        }
        type Turn = fn(&Key) -> Option<f32>;
        let turns: [(Turn, &mut f32); 4] = [
            (|k| k.rotate, &mut tf.rotate),
            (|k| k.rx, &mut tf.rx),
            (|k| k.ry, &mut tf.ry),
            (|k| k.tz, &mut tf.tz),
        ];
        for (get, into) in turns {
            if let Some(v) = track_num(keys, get, Some(*into), p, e) {
                *into = v;
                moved = true;
            }
        }
        if moved {
            base.tf = Some(tf);
        }
        if let Some(h) = track_num(keys, |k| k.hue, Some(base.hue.unwrap_or(0.0)), p, e) {
            base.hue = Some(h);
        }
        let none = transparent_black();
        let ink = |c: &Option<Color>| c.as_ref().map(|c| self.t.color(c, fg));
        if let Some(bg) = self.keyed_paint(keys, base.bg.as_ref(), p, e, fg) {
            base.bg = Some(bg);
        }
        let own_fg = ink(&base.fg).unwrap_or(fg);
        if let Some(c) = track(keys, |k| ink(&k.fg), Some(own_fg), p, e, blend) {
            base.fg = Some(solid(c, self.t.hue));
        }
        let own_bc = ink(&base.bc).unwrap_or(none);
        if let Some(c) = track(keys, |k| ink(&k.bc), Some(own_bc), p, e, blend) {
            base.bc = Some(solid(c, self.t.hue));
        }
        let px_of = |l: Option<Len>| match l {
            Some(Len::Px(v)) => Some(v),
            _ => None,
        };
        if let Some(w) = track_num(keys, |k| k.w, px_of(base.w), p, e) {
            base.w = Some(Len::Px(w));
        }
        if let Some(h) = track_num(keys, |k| k.h, px_of(base.h), p, e) {
            base.h = Some(Len::Px(h));
        }
    }

    /// A node's paint at `p` through its keyframes, `own` at the start and end where no
    /// frame says it: colour to colour, and gradient to gradient of the same kind and
    /// stops, stop by stop; anything else changes halfway. None when no frame says it.
    fn keyed_paint(
        &self,
        keys: &[Key],
        own: Option<&Paint>,
        p: f32,
        ease: Ease,
        fg: Hsla,
    ) -> Option<Paint> {
        let clear = Paint::Color(Color::Transparent);
        let own = own.unwrap_or(&clear);
        let mut pts: Vec<(f32, &Paint, Ease)> = keys
            .iter()
            .filter_map(|k| Some((k.at, k.bg.as_ref()?, k.ease.unwrap_or(ease))))
            .collect();
        let (first, last) = (pts.first()?.0, pts.last()?.0);
        if first > 0.0 {
            pts.insert(0, (0.0, own, ease));
        }
        if last < 1.0 {
            pts.push((1.0, own, ease));
        }
        if p <= pts[0].0 {
            return Some(self.mix_paint(pts[0].1, pts[0].1, 0.0, fg));
        }
        for w in pts.windows(2) {
            let ((a_at, a, e), (b_at, b, _)) = (w[0], w[1]);
            if p <= b_at {
                let span = b_at - a_at;
                let t = if span > 0.0 { (p - a_at) / span } else { 1.0 };
                return Some(self.mix_paint(a, b, eased(e, t), fg));
            }
        }
        pts.last().map(|x| self.mix_paint(x.1, x.1, 0.0, fg))
    }

    /// `a` `k` of the way to `b`, its colours as they show.
    fn mix_paint(&self, a: &Paint, b: &Paint, k: f32, fg: Hsla) -> Paint {
        let ink = |c: &Color| self.t.color(c, fg);
        let stops = |x: &[(f32, Color)], y: &[(f32, Color)]| -> Vec<(f32, Color)> {
            x.iter()
                .zip(y)
                .map(|(s, t)| {
                    (
                        lerp(s.0, t.0, k),
                        solid(blend(ink(&s.1), ink(&t.1), k), self.t.hue),
                    )
                })
                .collect()
        };
        match (a, b) {
            (Paint::Color(x), Paint::Color(y)) => {
                Paint::Color(solid(blend(ink(x), ink(y), k), self.t.hue))
            }
            (Paint::Linear(x, xs), Paint::Linear(y, ys)) if xs.len() == ys.len() => {
                Paint::Linear(lerp(*x, *y, k), stops(xs, ys))
            }
            (Paint::Radial(x, xs), Paint::Radial(y, ys)) if xs.len() == ys.len() => {
                Paint::Radial([lerp(x[0], y[0], k), lerp(x[1], y[1], k)], stops(xs, ys))
            }
            (Paint::Conic(x, xs), Paint::Conic(y, ys)) if xs.len() == ys.len() => Paint::Conic(
                [
                    lerp(x[0], y[0], k),
                    lerp(x[1], y[1], k),
                    lerp(x[2], y[2], k),
                ],
                stops(xs, ys),
            ),
            // A gradient and a colour, or two gradients that don't match.
            _ => {
                if k < 0.5 {
                    a.clone()
                } else {
                    b.clone()
                }
            }
        }
    }

    /// The node's own box, with its style.
    #[inline(never)]
    fn start(&self, l: &Look) -> Div {
        let mut d = div();
        refine(self.t, d.style(), &l.base, l.outer.fg, self.scale);
        if l.base.w == Some(Len::Fit) && l.base.self_align.is_none() && l.outer.column {
            d.style().align_self = Some(AlignSelf::FlexStart);
        }
        d
    }

    #[inline(never)]
    fn done(&self, d: Div, n: &Node, l: Box<Look>) -> AnyElement {
        let Look {
            base,
            states,
            outer,
            inner,
            follow,
        } = *l;
        let d = match &n.menu {
            Some(m) => self.menu_on(d, n, m),
            None => d,
        };
        let el = self.finish(d, n, &base, states, &outer, follow);
        self.moved(n, el, &base, &outer, &inner)
    }

    /// Nodes, drawn, in order.
    #[inline(never)]
    fn children(
        &self,
        kids: &[Node],
        ctx: &Ctx,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let mut out = Vec::with_capacity(kids.len());
        for k in kids {
            out.push(self.node(k, ctx, window, cx));
            if let Some(line) = self.error_line(k) {
                out.push(line);
            }
        }
        out
    }

    /// The words under a field of a refused form that isn't right, after a small
    /// alert, in `bad` (docs/weft-ir.md, "Forms").
    fn error_line(&self, n: &Node) -> Option<AnyElement> {
        if !matches!(
            n.kind,
            Kind::Input { .. } | Kind::Select { .. } | Kind::Toggle { .. }
        ) {
            return None;
        }
        let words = self.errors.get(&n.id)?;
        let (p, s) = (self.t.p, self.scale);
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(5.0 * s))
                .text_size(px(12.0 * s))
                .line_height(px(16.0 * s))
                .text_color(p.bad)
                .child(
                    gpui_kit::component::Icon::new(gpui_kit::assets::IconName::CircleAlert)
                        .size(px(13.0 * s))
                        .text_color(p.bad),
                )
                .child(words.clone())
                .into_any_element(),
        )
    }

    /// A field changed: a refused form's words under it go.
    fn field_changed(ui: &Entity<Ui>, id: &str, cx: &mut App) {
        ui.update(cx, |u, cx| {
            if u.errors.remove(id).is_some() {
                cx.notify();
            }
        });
        hold(ui, cx);
    }

    #[inline(never)]
    fn boxed(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        // A press asking first, in this row: the row is the question, Cancel and the
        // action, until it's answered (LOO-520, option C).
        if !l.inner.column {
            for k in &n.c {
                if let Some(words) = self.asking_for(k, cx) {
                    let row = self.asking_row(k, words).into_any_element();
                    let d = self.lay_out(self.start(&l), vec![row], &l.base);
                    return self.done(d, n, l);
                }
            }
        }
        // A sortable's children in the order a let-go left them, while that shows.
        let ordered = self.drag_order(n, cx);
        let kids = self.children(ordered.as_deref().unwrap_or(&n.c), &l.inner, window, cx);
        let mut d = self.start(&l);
        // First, so it's under them, and outside the rows and cells a grid lays out.
        if let Some(bg) = l.base.bg.clone().filter(Paint::rich) {
            d = d.child(self.backdrop(n, bg, &l.base, l.outer.fg, cx));
        }
        let d = self.lay_out(d, kids, &l.base);
        self.done(d, n, l)
    }

    /// A box's paint GPUI can't paint (`Paint::rich`), drawn on the CPU and painted
    /// behind its children, inside its border.
    fn backdrop(&self, n: &Node, bg: Paint, s: &Style, fg: Hsla, cx: &mut App) -> AnyElement {
        let kept = self.pic(&n.id, "bg", cx);
        let t = self.t;
        let bw = s.bw.unwrap_or([0.0; 4]);
        let r = s.r.unwrap_or([0.0; 4]);
        let inner = |c: f32, a: f32, b: f32| px(((c - a.max(b)) * self.scale).max(0.0));
        let radii = Corners {
            top_left: inner(r[0], bw[0], bw[3]),
            top_right: inner(r[1], bw[0], bw[1]),
            bottom_right: inner(r[2], bw[2], bw[1]),
            bottom_left: inner(r[3], bw[2], bw[3]),
        };
        canvas(
            |_, _, _| (),
            move |b, _, window, _| paint::box_paint(&bg, b, radii, t, fg, &kept, window),
        )
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .into_any_element()
    }

    /// A box's children in it, laid out as its grid says, in rows when GPUI's grid
    /// can't take its tracks.
    #[inline(never)]
    fn lay_out(&self, d: Div, kids: Vec<AnyElement>, base: &Style) -> Div {
        let mut d = d;
        if base.display.is_none() && base.dir.is_none() {
            // A block: a column whose items fill its width.
            d = d.flex().flex_col();
        } else if base.display.is_none() || base.display.as_deref() == Some("block") {
            d = d.flex();
        }
        let grid = base.display.as_deref() == Some("grid");
        let tracks = base.cols.clone().unwrap_or_default();
        let even = tracks
            .iter()
            .all(|t| matches!(t, Track::Fr(f) if (*f - 1.0).abs() < 0.001));
        if !grid || tracks.is_empty() || even {
            if grid {
                d = d.grid().grid_cols(tracks.len().max(1) as u16);
                if let Some(rows) = &base.rows {
                    d = d.grid_rows(rows.len().max(1) as u16);
                }
            }
            return d.children(kids);
        }
        // Tracks of their own: a row of each `tracks.len()` children, each as wide as
        // its track says.
        let [row_gap, col_gap] = base.gap.unwrap_or([0.0, 0.0]);
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut row: Vec<AnyElement> = Vec::new();
        for (at, k) in kids.into_iter().enumerate() {
            let track = tracks
                .get(at % tracks.len())
                .cloned()
                .unwrap_or(Track::Auto);
            let mut cell = div().min_w_0().flex().flex_col();
            match track {
                Track::Px(w) => {
                    cell.style().flex_grow = Some(0.0);
                    cell.style().flex_shrink = Some(0.0);
                    cell.style().size.width = Some(px(w * self.scale).into());
                }
                Track::Fr(f) => {
                    cell.style().flex_grow = Some(f);
                    cell.style().flex_shrink = Some(1.0);
                    cell.style().flex_basis = Some(px(0.0).into());
                }
                Track::Auto => {
                    cell.style().flex_grow = Some(0.0);
                    cell.style().flex_shrink = Some(0.0);
                }
            }
            row.push(cell.child(k).into_any_element());
            if row.len() == tracks.len() {
                rows.push(self.track_row(std::mem::take(&mut row), col_gap));
            }
        }
        if !row.is_empty() {
            rows.push(self.track_row(row, col_gap));
        }
        d.flex()
            .flex_col()
            .gap(px(row_gap * self.scale))
            .children(rows)
    }

    #[inline(never)]
    fn track_row(&self, cells: Vec<AnyElement>, gap: f32) -> AnyElement {
        div()
            .flex()
            .flex_row()
            .gap(px(gap * self.scale))
            .children(cells)
            .into_any_element()
    }

    #[inline(never)]
    fn text_node(&self, n: &Node, l: Box<Look>) -> AnyElement {
        let Kind::Text { runs } = &n.kind else {
            return div().into_any_element();
        };
        // Its words select as a message's, unless a press on them is a control's.
        let words = self.text(n, runs, &l.base, &l.inner, !l.inner.pressed);
        let id = n.id.clone();
        let d = self
            .start(&l)
            .child(words)
            .debug_selector(move || format!("weft-text-{id}"));
        self.done(d, n, l)
    }

    #[inline(never)]
    #[allow(clippy::too_many_lines)]
    fn picture(&self, n: &Node, l: Box<Look>, cx: &mut App) -> AnyElement {
        let Kind::Img {
            file,
            size,
            alt,
            cover,
            ..
        } = &n.kind
        else {
            return div().into_any_element();
        };
        let (base, d) = (&l.base, self.start(&l));
        let d = match self.files.get(file) {
            Some(path) => {
                let mut i = img(PathBuf::from(path)).size_full();
                if *cover {
                    i = i.object_fit(ObjectFit::Cover);
                }
                // Its box's corners cut the picture too (an avatar's `rounded-full`):
                // the box's overflow clips only to its square edges.
                if let Some(c) = base.r {
                    let k = |v: f32| px(v * self.scale);
                    i = i
                        .rounded_tl(k(c[0]))
                        .rounded_tr(k(c[1]))
                        .rounded_br(k(c[2]))
                        .rounded_bl(k(c[3]));
                }
                let d = if base.w.is_none() && base.h.is_none() {
                    match size {
                        Some((w, h)) => {
                            let shown = w.min(self.width);
                            d.w(px(shown)).h(px(h * shown / w.max(1.0)))
                        }
                        None => d.w_full().h(px(160.0)),
                    }
                } else {
                    d
                };
                // Zoomed, drawn bigger and moved in its box, the part on show in it.
                match self.zoom_of(n, cx) {
                    Some(cell) => {
                        let z = cell.get();
                        let shown = div()
                            .absolute()
                            .left(relative(-z.x * z.s))
                            .top(relative(-z.y * z.s))
                            .w(relative(z.s))
                            .h(relative(z.s))
                            .child(i);
                        d.overflow_hidden()
                            .child(self.zoom_frame(n, cell, None, shown))
                    }
                    None => d.overflow_hidden().child(i),
                }
            }
            // Not here, or it couldn't be had: a quiet picture on the grey, sized to
            // the box, with its alt under it where there's room.
            None => {
                let px_of = |l: &Option<Len>| match l {
                    Some(Len::Px(v)) => Some(*v),
                    _ => None,
                };
                let w = px_of(&base.w);
                let h = px_of(&base.h).or(base.h.is_none().then_some(120.0));
                let side = match (w, h) {
                    (Some(a), Some(b)) => a.min(b),
                    (Some(a), None) | (None, Some(a)) => a,
                    (None, None) => 120.0,
                };
                let roomy = h.unwrap_or(120.0) >= 64.0 && w.unwrap_or(f32::MAX) >= 64.0;
                let ink = self.t.p.ink_3;
                d.when(base.w.is_none(), |d| d.w_full())
                    .when(base.h.is_none(), |d| d.h(px(120.0)))
                    .bg(self.t.p.raised_2)
                    .flex()
                    .flex_col()
                    .gap(px(6.0 * self.scale))
                    .items_center()
                    .justify_center()
                    .text_color(ink)
                    .text_size(px(12.0 * self.scale))
                    .when(side >= 20.0, |d| {
                        d.child(
                            Icon::new(gpui_kit::assets::IconName::Image)
                                .size(px(placeholder_icon(side) * self.scale))
                                .text_color(ink),
                        )
                    })
                    .when(roomy && !alt.is_empty(), |d| d.child(alt.clone()))
            }
        };
        self.done(d, n, l)
    }

    /// Where node `id`'s picture drawn on the CPU is kept (`what` tells a box's paint
    /// from its drawing).
    fn pic(&self, id: &str, what: &str, cx: &mut App) -> Rc<RefCell<Option<paint::Pic>>> {
        let key = format!("{id}/{what}");
        self.ui.update(cx, |u, _| {
            u.pics_drawn.insert(key.clone());
            u.pics.entry(key).or_default().clone()
        })
    }

    /// A drawing whose groups move, as it is now (`motion::frame`): each group's
    /// animation and entrance timed from when it first showed, and what its transition
    /// eases from kept from the drawing before. One that has settled keeps the ops it
    /// had, so its picture on the CPU isn't drawn again.
    fn framed(
        &self,
        n: &Node,
        ops: &Arc<Vec<Op>>,
        vb: [f32; 4],
        persp: f32,
        fg: Hsla,
        cx: &mut App,
    ) -> Arc<Vec<Op>> {
        let now = Instant::now();
        let still = cx.reduce_motion();
        let t = self.t;
        let shade = |c: &Color| {
            let r: Rgba = t.color(c, fg).into();
            [r.r, r.g, r.b, r.a]
        };
        // The clocks this frame asks for: the rest of this drawing's are its groups'
        // that have gone, forgotten after it, so one that comes back starts again.
        let mut seen: HashSet<String> = HashSet::new();
        let mut clock = |m: &Motion| {
            let key = format!("{}#{}", n.id, m.id);
            let anim = m.anim.as_ref().map_or(0.0, |a| {
                let at = format!("{key}/{}", a.name);
                let since = since_ms(self.first_seen(false, &at, now, cx), now);
                seen.insert(at);
                since
            });
            let enter = if m.enter.is_some() {
                seen.insert(key.clone());
                since_ms(self.first_seen(true, &key, now, cx), now)
            } else {
                0.0
            };
            let from = m.tr.as_ref().and_then(|tr| {
                seen.insert(key.clone());
                self.ui.update(cx, |u, _| {
                    let e = u.eased.entry(key).or_insert((m.tf, m.tf, None));
                    let k = |since: Option<Instant>| match since {
                        Some(at) if tr.ms > 0.0 => {
                            ((since_ms(at, now) - tr.delay) / tr.ms).clamp(0.0, 1.0)
                        }
                        _ => 1.0,
                    };
                    if e.0 != m.tf {
                        // From where it shows now, partway through the last one.
                        let shown = e.1.mix(&e.0, eased(tr.ease, k(e.2)));
                        *e = (m.tf, shown, Some(now));
                    }
                    Some((e.1, k(e.2)))
                })
            });
            Clock { anim, enter, from }
        };
        let eye = [vb[0] + vb[2] / 2.0, vb[1] + vb[3] / 2.0];
        let f = motion::frame(
            ops,
            &self.view.keyframes,
            persp,
            eye,
            still,
            &shade,
            &mut clock,
        );
        if f.moving {
            self.moving.set(true);
        }
        let src = Arc::as_ptr(ops) as usize;
        self.ui.update(cx, |u, _| {
            u.forget_groups(&n.id, &seen);
            if let Some((was, true, kept)) = u.frames.get(&n.id) {
                if *was == src && !f.moving {
                    return kept.clone();
                }
            }
            let out = Arc::new(f.ops);
            u.frames.insert(n.id.clone(), (src, !f.moving, out.clone()));
            out
        })
    }

    #[inline(never)]
    fn drawn(&self, n: &Node, l: Box<Look>, cx: &mut App) -> AnyElement {
        let Kind::Draw {
            vb,
            fill,
            ops,
            icon,
            size: icon_size,
            rich,
            moves,
        } = &n.kind
        else {
            return div().into_any_element();
        };
        let (vb, fill, t, fg) = (*vb, *fill, self.t, l.inner.fg);
        // A drawing whose groups move is drawn as it is at this frame.
        let ops = if *moves {
            let persp = l.base.tf.map(|tf| tf.persp).unwrap_or(0.0);
            self.framed(n, ops, vb, persp, fg, cx)
        } else {
            // Its groups that moved are gone: each starts again if it comes back.
            self.ui.update(cx, |u, _| {
                if u.frames.remove(&n.id).is_some() {
                    u.forget_groups(&n.id, &HashSet::new());
                }
            });
            ops.clone()
        };
        // Where a canvas's pictures are, each of the person's files that's here.
        let paths: HashMap<String, String> = ops
            .iter()
            .filter_map(|op| match op {
                Op::Image { file, .. } | Op::Tiles { file, .. } => {
                    self.files.get(file).map(|p| (file.clone(), p.clone()))
                }
                _ => None,
            })
            .collect();
        // Its corners as the box's, as the web clips it.
        let r = l.base.r.unwrap_or([0.0; 4]).map(|c| px(c * self.scale));
        let radii = Corners {
            top_left: r[0],
            top_right: r[1],
            bottom_right: r[2],
            bottom_left: r[3],
        };
        let rounded = !*icon && r.iter().any(|c| c.f() > 0.0);
        // What GPUI's paths can't draw is drawn on the CPU into a picture, kept: and a
        // picture or words GPUI can't cut to the box's rounded corners, should they reach one.
        let uncut = rounded
            && ops
                .iter()
                .any(|op| matches!(op, Op::Image { .. } | Op::Tiles { .. } | Op::Text { .. }));
        let kept = (*rich || uncut).then(|| self.pic(&n.id, "draw", cx));
        let rich = *rich;
        // Zoomed, it's drawn with its viewBox narrowed to the part on show.
        let zoomed = if *icon { None } else { self.zoom_of(n, cx) };
        let whole = vb;
        let vb = zoomed.as_ref().map_or(vb, |z| z.get().shown(vb));
        // Its transform turns it with the node it's in (`Moved`).
        let picture = canvas(
            |_, _, _| (),
            move |b, _, window, cx| {
                // No rounder than the box, as a `rounded-full` one is.
                let radii = radii.clamp_radii_for_quad_size(b.size);
                let cut = paint::Cut { b, r: radii };
                let on_cpu = rich
                    || (uncut
                        && paint::reaches_corners(
                            &ops,
                            vb,
                            fill,
                            &cut,
                            &mut |s, size, w, mono| paint::words_width(s, size, w, mono, window),
                        ));
                match kept.as_ref() {
                    Some(kept) if on_cpu => {
                        paint::picture(&ops, vb, fill, b, radii, t, fg, &paths, kept, window)
                    }
                    _ => {
                        // A picture kept from a frame that needed one isn't needed now.
                        if let Some(p) = kept.as_ref().and_then(|k| k.borrow_mut().take()) {
                            paint::let_go(p, window);
                        }
                        let cut = rounded.then_some(radii);
                        paint::drawing(&ops, vb, fill, None, b, cut, t, fg, &paths, window, cx)
                    }
                }
            },
        )
        .size_full();
        let base = &l.base;
        let d = self.start(&l);
        let d = if *icon {
            let s = icon_size
                .map(|s| s * self.scale)
                .unwrap_or(l.inner.size * 1.15);
            d.when(base.w.is_none(), |d| d.w(px(s)))
                .when(base.h.is_none(), |d| d.h(px(s)))
                .flex_none()
                .child(picture)
        } else {
            let d = d
                .when(base.w.is_none(), |d| d.w_full())
                .when(base.h.is_none() && base.aspect.is_none(), |d| {
                    d.aspect_ratio(whole[2].max(0.001) / whole[3].max(0.001))
                });
            match zoomed {
                Some(cell) => d.child(self.zoom_frame(n, cell, Some((whole, fill)), picture)),
                None => d.child(picture),
            }
        };
        self.done(d, n, l)
    }

    #[inline(never)]
    fn table(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        let Kind::Table {
            cols, rows, mins, ..
        } = &n.kind
        else {
            return div().into_any_element();
        };
        // Its cells the person changes, in order, for the keys between them.
        if l.inner.edits.is_some() {
            let mut grid = Vec::new();
            for (y, row) in rows.iter().enumerate() {
                for (x, cell) in row.iter().enumerate() {
                    for k in &cell.c {
                        if k.edit.as_ref().is_some_and(|e| e.field.is_some()) {
                            grid.push((k.id.clone(), x, y));
                        }
                    }
                }
            }
            let id = n.id.clone();
            self.ui.update(cx, |u, _| {
                u.grids.insert(id, grid);
            });
        }
        if !mins.is_empty() {
            return self.wide_table(n, rows, mins, l, window, cx);
        }
        let mut cells = Vec::new();
        for cell in rows.iter().flatten() {
            cells.push(self.cell(&n.id, cell, &l.inner, None, window, cx));
        }
        let d = self
            .start(&l)
            .grid()
            .grid_cols(*cols as u16)
            .children(cells);
        self.done(d, n, l)
    }

    /// A table whose columns keep their words whole: each row a line of cells, each at
    /// least as wide as its columns' least widths, the rest shared evenly, and the
    /// table scrolling sideways once they add up to more than it has. GPUI's grid
    /// can't take a least width for each column.
    #[inline(never)]
    fn wide_table(
        &self,
        n: &Node,
        rows: &[Vec<super::Cell>],
        mins: &[f32],
        l: Box<Look>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let [row_gap, col_gap] = l.base.gap.unwrap_or([0.0, 0.0]);
        let gap = col_gap * self.scale;
        let mins: Vec<f32> = mins.iter().map(|m| m * self.scale).collect();
        let mut lines = Vec::with_capacity(rows.len());
        for row in rows {
            let mut at = 0;
            let mut cells = Vec::with_capacity(row.len());
            for cell in row {
                let least = super::spans_least(&mins, at, cell.span, gap);
                cells.push(self.cell(&n.id, cell, &l.inner, Some(least), window, cx));
                at += cell.span.max(1);
            }
            lines.push(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(gap))
                    .children(cells)
                    .into_any_element(),
            );
        }
        let wide = super::spans_least(&mins, 0, mins.len(), gap);
        let mut l = l;
        if l.base.overflow.is_none() {
            l.base.overflow = Some("scroll-x".into());
        }
        let d = self.start(&l).flex().flex_col().child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(wide))
                .gap(px(row_gap * self.scale))
                .children(lines),
        );
        self.done(d, n, l)
    }

    /// A table's cell; with `least`, a cell in a row of a wide table, sharing the
    /// row evenly by its span but never narrower than that.
    #[inline(never)]
    fn cell(
        &self,
        table: &str,
        cell: &super::Cell,
        inner: &Ctx,
        least: Option<f32>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let fg = cell
            .s
            .fg
            .as_ref()
            .map(|c| self.t.color(c, inner.fg))
            .unwrap_or(inner.fg);
        let ctx = Ctx {
            fg,
            size: cell.s.size.map(|s| s * self.scale).unwrap_or(inner.size),
            // A table's perspective is its cells', not what's inside them.
            persp: None,
            // A head cell that sorts takes the press.
            pressed: inner.pressed || cell.sort.is_some(),
            ..inner.clone()
        };
        let kids = self.children(&cell.c, &ctx, window, cx);
        let mut c = div().flex().flex_col().min_w_0();
        refine(self.t, c.style(), &cell.s, inner.fg, self.scale);
        if let Some(least) = least {
            c.style().flex_basis = Some(px(0.0).into());
            c.style().flex_grow = Some(cell.span.max(1) as f32);
            c = c.min_w(px(least));
        } else if cell.span > 1 {
            c = c.col_span(cell.span as u16);
        }
        match &cell.sort {
            Some(field) => self.sortable(c, table, field, &cell.s, kids),
            None => c.children(kids).into_any_element(),
        }
    }

    /// A head cell that sorts its table by `field` when clicked, then reversed, then
    /// not: while it sorts, its words with a chevron after them, up or down.
    #[inline(never)]
    fn sortable(
        &self,
        c: Div,
        table: &str,
        field: &str,
        s: &Style,
        kids: Vec<AnyElement>,
    ) -> AnyElement {
        let now = self.picked.as_ref().and_then(|p| p.sort(table));
        let up = match now {
            Some(f) if f == field => Some(true),
            Some(f) if f.strip_prefix('-') == Some(field) => Some(false),
            _ => None,
        };
        let c = c
            .id(ElementId::Name(
                format!("{}-{table}-sort-{field}", self.key).into(),
            ))
            .cursor_pointer();
        let c = match up {
            Some(up) => c.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.0 * self.scale))
                    .map(|d| match s.talign.as_deref() {
                        Some("right") => d.justify_end(),
                        Some("center") => d.justify_center(),
                        _ => d,
                    })
                    .child(div().flex().flex_col().min_w_0().children(kids))
                    .child(
                        gpui_kit::component::Icon::new(if up {
                            gpui_kit::assets::IconName::ChevronUp
                        } else {
                            gpui_kit::assets::IconName::ChevronDown
                        })
                        .xsmall(),
                    ),
            ),
            None => c.children(kids),
        };
        let (on_act, table, field) = (self.on_act.clone(), table.to_string(), field.to_string());
        c.on_click(move |_, _, cx| on_act(Act::sort(&table, &field), cx))
            .into_any_element()
    }

    /// Whether `n` is a field in a cell of a table the person changes.
    fn in_cell(&self, n: &Node, l: &Look) -> bool {
        l.outer.edits.is_some() && n.edit.as_ref().is_some_and(|e| e.field.is_some()) && !n.disabled
    }

    /// A field in a table's cell (docs/weft-ir.md, "Tables"): the cell's words until
    /// it's pressed, then the field, written when the person leaves it or presses
    /// Enter. Tab and Shift+Tab go across, Enter and the arrows down and up, and
    /// Escape puts the cell back. A select's choices open under it.
    #[inline(never)]
    fn cell_field(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        let (p, s) = (self.t.p, self.scale);
        let Some((table, edits)) = l.outer.edits.clone() else {
            return div().into_any_element();
        };
        let (kind, value, placeholder, options, values) = match &n.kind {
            Kind::Input {
                kind,
                value,
                placeholder,
                ..
            } => (
                kind.clone(),
                value.clone(),
                placeholder.clone(),
                Vec::new(),
                Vec::new(),
            ),
            Kind::Select {
                value,
                options,
                values,
                ..
            } => (
                "select".to_string(),
                value.clone(),
                String::new(),
                options.clone(),
                values.clone(),
            ),
            _ => return div().into_any_element(),
        };
        let adds = n.edit.as_ref().is_some_and(|e| e.row.is_null());
        let (open, fresh) = {
            let u = self.ui.read(cx);
            (u.cell.as_deref() == Some(n.id.as_str()), u.cell_fresh)
        };
        // What it shows: what was written last, until the tree has it or the wait for it
        // is over.
        self.follow(&n.id, &value, open, cx);
        let now = match self.value_of(&n.id, Value::String(value.clone()), cx) {
            Value::String(v) => v,
            other => logic::plain(&other),
        };
        let info = CellOf {
            table,
            kind: kind.clone(),
            start: value.clone(),
            handler: edits.handler.clone(),
            adds,
            picks: options
                .iter()
                .map(|(words, _)| words.clone())
                .zip(values)
                .collect(),
        };
        let id = n.id.clone();
        self.ui.update(cx, |u, _| {
            u.cells.insert(id, info);
        });
        let words = if kind == "select" {
            options
                .iter()
                .find(|(v, _)| *v == now)
                .map(|(_, l)| l.clone())
                .unwrap_or_else(|| now.clone())
        } else {
            now.clone()
        };
        let words_of = |words: String| {
            let empty = words.is_empty();
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .when(empty, |d| d.text_color(p.ink_3))
                .child(if empty { placeholder.clone() } else { words })
        };
        let key = format!("{}-{}-cell", self.key, n.id);
        if !open {
            let (ui, id) = (self.ui.clone(), n.id.clone());
            let d = div()
                .id(ElementId::Name(key.into()))
                .flex()
                .items_center()
                .min_h(px(22.0 * s))
                .rounded(px(4.0 * s))
                .cursor(CursorStyle::IBeam)
                .hover(move |d| d.bg(p.hover))
                .child(words_of(words))
                .on_click(move |_, _, cx| Draw::open_cell(&ui, &id, cx));
            return d.into_any_element();
        }
        let (ui, id) = (self.ui.clone(), n.id.clone());
        // The keys between cells come before the field can take them.
        let keys = move |e: &KeyDownEvent, _: &mut Window, cx: &mut App| {
            let k = &e.keystroke;
            let back = k.modifiers.shift;
            let step = match k.key.as_str() {
                "escape" => None,
                "enter" => Some((0, if back { -1 } else { 1 })),
                "tab" => Some((if back { -1 } else { 1 }, 0)),
                "up" => Some((0, -1)),
                "down" => Some((0, 1)),
                _ => return,
            };
            cx.stop_propagation();
            Draw::close_cell(&ui, &id, step.is_some(), step, cx);
        };
        if kind == "select" {
            let focus = self.ui.update(cx, |u, cx| {
                u.cell_focus
                    .get_or_insert_with(|| cx.focus_handle())
                    .clone()
            });
            if fresh {
                let at = options.iter().position(|(v, _)| *v == now).unwrap_or(0);
                self.ui.update(cx, |u, _| {
                    u.cell_fresh = false;
                    u.cell_pick = at;
                });
                window.focus(&focus, cx);
            }
            let picking = self.ui.read(cx).cell_pick;
            let (ui, id) = (self.ui.clone(), n.id.clone());
            let choices: Vec<String> = options.iter().map(|(v, _)| v.clone()).collect();
            // Its choices over the view under the cell, as a select's open list is
            // (`select_list`): the one picked ticked, the one the keys or the pointer
            // are on lit.
            use crate::tokens::{radius, space};
            let mut rows = div().flex().flex_col();
            for (i, (v, label)) in options.iter().enumerate() {
                let (ui, id, v) = (self.ui.clone(), n.id.clone(), v.clone());
                let moved = self.ui.clone();
                let picked = v == now;
                rows = rows.child(
                    div()
                        .id(ElementId::Name(
                            format!("{}-{}-o{i}", self.key, n.id).into(),
                        ))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(space::S))
                        .px(px(space::M))
                        .py(px(space::S))
                        .rounded(px(radius::ROW))
                        .cursor_pointer()
                        .when(i == picking, |d| d.bg(p.active))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(label.clone()),
                        )
                        .when(picked, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .text_color(p.ink_2)
                                    .child(Icon::new(gpui_kit::assets::IconName::Check).xsmall()),
                            )
                        })
                        .on_mouse_move(move |_, _, cx| {
                            moved.update(cx, |u, cx| {
                                if u.cell_pick != i {
                                    u.cell_pick = i;
                                    cx.notify();
                                }
                            });
                        })
                        .on_click(move |_, _, cx| {
                            Draw::set_value(&ui, &id, Value::String(v.clone()), cx);
                            Draw::close_cell(&ui, &id, true, None, cx);
                        }),
                );
            }
            let (out_ui, out_id) = (self.ui.clone(), n.id.clone());
            let list = div()
                .occlude()
                .min_w(px(160.0 * s))
                .max_w(px(360.0 * s))
                .p(px(space::XS))
                .flex()
                .flex_col()
                .bg(p.raised)
                .border_1()
                .border_color(p.line_strong)
                .rounded(px(radius::CARD))
                .shadow_lg()
                .child(rows)
                .on_mouse_down_out(move |_, _, cx| {
                    Draw::close_cell(&out_ui, &out_id, false, None, cx)
                });
            let cell_box = Bounds::new(point(px(0.0), px(0.0)), size(px(0.0), px(22.0 * s)));
            let d = div()
                .id(ElementId::Name(key.into()))
                .track_focus(&focus)
                .relative()
                .flex()
                .items_center()
                .min_h(px(22.0 * s))
                .child(words_of(words))
                .child(
                    div().absolute().top_0().left_0().child(
                        deferred(
                            anchored()
                                .position_mode(AnchoredPositionMode::Local)
                                .attach(cell_box, Anchor::BottomLeft)
                                .anchor(Anchor::TopLeft)
                                .offset(point(px(0.0), px(4.0)))
                                .snap_to_window_with_margin(px(space::S))
                                .child(list),
                        )
                        .with_priority(1),
                    ),
                )
                .on_key_down(move |e: &KeyDownEvent, window, cx| {
                    let k = e.keystroke.key.as_str();
                    // The arrows go through its choices, Enter and Tab take the one
                    // they're on.
                    if k == "up" || k == "down" {
                        cx.stop_propagation();
                        let last = choices.len().saturating_sub(1);
                        ui.update(cx, |u, cx| {
                            u.cell_pick = if k == "up" {
                                u.cell_pick.saturating_sub(1)
                            } else {
                                (u.cell_pick + 1).min(last)
                            };
                            cx.notify();
                        });
                        return;
                    }
                    if k == "enter" || k == "tab" {
                        let at = ui.read(cx).cell_pick;
                        if let Some(v) = choices.get(at) {
                            Draw::set_value(&ui, &id, Value::String(v.clone()), cx);
                        }
                    }
                    keys(e, window, cx)
                });
            return d.into_any_element();
        }
        let state = self.input(&n.id, &kind, &value, &placeholder, window, cx);
        if fresh {
            self.ui.update(cx, |u, _| u.cell_fresh = false);
            state.update(cx, |st, cx| st.focus(window, cx));
        }
        let field = Input::new(&state)
            .appearance(false)
            .with_size(gpui_kit::component::Size::Small);
        div()
            .id(ElementId::Name(key.into()))
            .flex()
            .items_center()
            .min_h(px(22.0 * s))
            .capture_key_down(keys)
            .child(div().flex_1().min_w_0().child(field))
            .into_any_element()
    }

    /// Opens a table's cell for its change, as its field.
    fn open_cell(ui: &Entity<Ui>, id: &str, cx: &mut App) {
        let id = id.to_string();
        ui.update(cx, |u, cx| {
            u.inputs.remove(&id);
            u.cell = Some(id);
            u.cell_fresh = true;
            cx.notify();
        });
    }

    /// Closes the cell `id` is the field of: its change goes, with `keep`, as the
    /// view's rows action or to its logic's onEdit; and with `step`, across or down,
    /// the next cell that way opens.
    fn close_cell(ui: &Entity<Ui>, id: &str, keep: bool, step: Option<(i32, i32)>, cx: &mut App) {
        let (typed, info, act, next) = {
            let u = ui.read(cx);
            if u.cell.as_deref() != Some(id) {
                return;
            }
            let typed = match u.inputs.get(id) {
                Some(s) => s.value(cx).to_string(),
                None => u.values.get(id).map(logic::plain).unwrap_or_default(),
            };
            let info = u.cells.get(id).cloned();
            let next = step.and_then(|step| {
                let grid = u.grids.get(&info.as_ref()?.table)?;
                super::next_cell(grid, id, step)
            });
            (typed, info, u.act.clone(), next)
        };
        let id = id.to_string();
        ui.update(cx, |u, cx| {
            u.inputs.remove(&id);
            u.cell = next.clone();
            u.cell_fresh = next.is_some();
            if let Some(n) = &next {
                u.inputs.remove(n);
            }
            cx.notify();
        });
        let (Some(info), Some(act)) = (info, act) else {
            return;
        };
        if !keep || typed == info.start || (info.adds && typed.trim().is_empty()) {
            ui.update(cx, |u, _| {
                u.values.remove(&id);
            });
            return;
        }
        // Shown as written until the tree has it.
        Draw::set_value(ui, &id, Value::String(typed.clone()), cx);
        Draw::sent(ui, &id, typed.clone(), cx);
        let value = if info.kind == "select" {
            info.picks
                .iter()
                .find(|(words, _)| *words == typed)
                .map(|(_, raw)| raw.clone())
                .unwrap_or(Value::String(typed))
        } else {
            logic::typed(&info.kind, &typed).unwrap_or(Value::String(typed))
        };
        act(
            match &info.handler {
                Some(h) => Act::event(&id, h, value),
                None => Act::action("rows", value, &id),
            },
            cx,
        );
    }

    #[inline(never)]
    fn input_node(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        let Kind::Input {
            kind,
            value,
            placeholder,
            rows,
            range,
            ..
        } = &n.kind
        else {
            return div().into_any_element();
        };
        if kind == "file" {
            return self.file_field(n, l, cx);
        }
        if kind != "checkbox" && self.in_cell(n, &l) {
            return self.cell_field(n, l, window, cx);
        }
        // A check box is drawn alike locked or not, a locked one only showing; so is a
        // locked colour.
        if kind == "checkbox" {
            return self.checkbox(n, l, value == "true", cx);
        }
        if kind == "color" && n.disabled {
            self.colour_locked(&n.id, cx);
            return self.color_node(n, l, value, cx);
        }
        if DATED.contains(&kind.as_str()) {
            return self.date_node(n, l, window, cx);
        }
        // Locked, as an answered view has it: what was sent, as words, or a range's
        // slider where it was left.
        if n.disabled && kind == "range" {
            return self.range_node(n, l, value, *range, cx);
        }
        if n.disabled {
            let p = self.t.p;
            let empty = value.trim().is_empty();
            let d = self
                .start(&l)
                .flex()
                .items_center()
                .min_h(px(28.0 * self.scale))
                .cursor_default()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(empty, |d| d.text_color(p.ink_3))
                        .child(if empty {
                            placeholder.clone()
                        } else {
                            value.clone()
                        }),
                );
            return self.done(d, n, l);
        }
        // A search field that filters shows its pick here, whatever the tree says.
        let picked = self.pick_of(n);
        let value = picked.as_deref().unwrap_or(value);
        if kind == "range" {
            return self.range_node(n, l, value, *range, cx);
        }
        // A colour is a swatch of it, which opens its popover (draw/colour.rs).
        if kind == "color" {
            return self.colour_input(n, l, value, window, cx);
        }
        let field = if kind == "area" {
            let state = self.area(&n.id, value, placeholder, *rows, window, cx);
            self.input_follows(n, kind, value, &state.clone().into(), window, cx);
            Textarea::new(&state)
                .appearance(false)
                .text_size(px(l.inner.size))
                .into_any_element()
        } else {
            let state = self.input(&n.id, kind, value, placeholder, window, cx);
            self.input_follows(n, kind, value, &state.clone().into(), window, cx);
            Input::new(&state)
                .appearance(false)
                .with_size(gpui_kit::component::Size::Small)
                .px_0()
                .text_size(px(l.inner.size))
                .into_any_element()
        };
        let d = self.start(&l).flex().items_center().child(
            div()
                .flex_1()
                .min_w_0()
                .on_mouse_down(MouseButton::Right, |e: &MouseDownEvent, _, _| {
                    IN_FIELD.with(|c| c.set(Some(e.position)))
                })
                .child(field),
        );
        self.done(d, n, l)
    }

    /// A date, a time, a date and time or a month (docs/weft-ir.md, "Fields"): its value
    /// in the person's words, typed, or picked from a popover a press opens under it: a
    /// month's grid, Monday first and today ringed, with the hours and minutes for a
    /// time. A range picks its start, then its end, a band between them. Locked, it
    /// shows its words.
    #[inline(never)]
    fn date_node(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        let Kind::Input {
            kind,
            value,
            placeholder,
            span,
            ends,
            ..
        } = &n.kind
        else {
            return div().into_any_element();
        };
        let (p, s) = (self.t.p, self.scale);
        let today = chrono::Local::now().date_naive();
        let tree = if *span {
            json!({"from": ends.0, "to": ends.1})
        } else {
            Value::String(value.clone())
        };
        let key = format!("{}/words", n.id);
        let typing = self
            .ui
            .read(cx)
            .inputs
            .get(&key)
            .is_some_and(|st| st.focus_handle(cx).is_focused(window));
        self.hears(n, kind, cx);
        self.follow(&n.id, &logic::plain(&tree), typing, cx);
        let now = if n.disabled {
            tree
        } else {
            self.value_of(&n.id, tree, cx)
        };
        let shown = if *span {
            let end = |k: &str| {
                now.get(k)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            dates::span_words(&end("from"), &end("to"), today)
        } else {
            dates::words(kind, now.as_str().unwrap_or_default(), today)
        };
        let icon = if kind == "time" {
            gpui_kit::assets::IconName::Clock
        } else {
            gpui_kit::assets::IconName::CalendarDays
        };
        let mark = gpui_kit::component::Icon::new(icon)
            .size(px(14.0 * s))
            .text_color(p.ink_3);
        if n.disabled {
            let empty = shown.is_empty();
            let d = self
                .start(&l)
                .flex()
                .items_center()
                .gap(px(8.0 * s))
                .cursor_default()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(empty, |d| d.text_color(p.ink_3))
                        .child(if empty { placeholder.clone() } else { shown }),
                )
                .child(mark);
            return self.done(d, n, l);
        }
        let state = self.input(&key, "text", &shown, placeholder, window, cx);
        // Its words follow its value, unless the person is typing in them.
        if !typing && state.read(cx).value().as_ref() != shown.as_str() {
            state.update(cx, |st, cx| st.set_value(shown.clone(), window, cx));
        }
        let (id, info) = (n.id.clone(), (kind.clone(), *span));
        self.ui.update(cx, |u, _| {
            u.dates.insert(id, info);
        });
        // Where the field is, for the popover under it.
        let spot = self
            .ui
            .read(cx)
            .rails
            .get(&n.id)
            .cloned()
            .unwrap_or_default();
        let (id, keep) = (n.id.clone(), spot.clone());
        self.ui.update(cx, |u, _| {
            u.rails.entry(id).or_insert(keep);
        });
        let measured = spot.clone();
        let open = self
            .ui
            .read(cx)
            .picking
            .as_ref()
            .filter(|(id, _, _)| *id == n.id)
            .map(|(_, y, m)| (*y, *m));
        let (ui, id, start) = (self.ui.clone(), n.id.clone(), now.clone());
        let starting = self
            .ui
            .read(cx)
            .starting
            .clone()
            .filter(|(at, _)| *at == n.id)
            .map(|(_, d)| d);
        let inner = div()
            .id(ElementId::Name(
                format!("{}-{}-date", self.key, n.id).into(),
            ))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(8.0 * s))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .on_mouse_down(MouseButton::Right, |e: &MouseDownEvent, _, _| {
                        IN_FIELD.with(|c| c.set(Some(e.position)))
                    })
                    .child(
                        Input::new(&state)
                            .appearance(false)
                            .with_size(gpui_kit::component::Size::Small)
                            .px_0()
                            .text_size(px(l.inner.size)),
                    ),
            )
            .child(mark)
            .on_click(move |_, _, cx| {
                // Opens at the month of its value, or this one.
                let at = start
                    .as_str()
                    .or_else(|| start.get("from").and_then(Value::as_str))
                    .and_then(|v| {
                        dates::day(v)
                            .map(|d| (d.year(), d.month()))
                            .or(dates::month(v))
                    })
                    .unwrap_or((today.year(), today.month()));
                let id = id.clone();
                ui.update(cx, |u, cx| {
                    u.picking = match &u.picking {
                        Some((was, _, _)) if *was == id => None,
                        _ => Some((id, at.0, at.1)),
                    };
                    u.starting = None;
                    cx.notify();
                });
            });
        let mut d = self
            .start(&l)
            .relative()
            .flex()
            .items_center()
            .child(
                canvas(move |b, _, _| measured.set(b), |_, _, _, _| ())
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .child(inner);
        if let Some((year, month)) = open {
            let b = spot.get();
            let panel = self.date_picker(n, &now, year, month, today, starting, spot.clone());
            d = d.child(deferred(
                anchored()
                    .position(point(b.left(), b.bottom() + px(4.0 * s)))
                    .snap_to_window_with_margin(px(8.0))
                    .child(panel),
            ));
        }
        self.done(d, n, l)
    }

    /// A date's or a time's popover: the month's grid, the hours and minutes, or a
    /// year's months, as its kind has it.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn date_picker(
        &self,
        n: &Node,
        now: &Value,
        year: i32,
        month: u32,
        today: chrono::NaiveDate,
        starting: Option<String>,
        field: Rc<std::cell::Cell<Bounds<Pixels>>>,
    ) -> Stateful<Div> {
        let (p, s) = (self.t.p, self.scale);
        let Kind::Input {
            kind,
            range,
            span,
            limits,
            ..
        } = &n.kind
        else {
            return div().id("none");
        };
        let ui = self.ui.clone();
        let id = n.id.clone();
        let panel = div()
            .id(ElementId::Name(
                format!("{}-{}-picker", self.key, n.id).into(),
            ))
            .occlude()
            .flex()
            .gap(px(12.0 * s))
            .p(px(10.0 * s))
            .rounded(px(10.0 * s))
            .border_1()
            .border_color(p.line)
            .bg(p.raised)
            .shadow_lg()
            .text_size(px(13.0 * s))
            .text_color(p.ink)
            // A press outside it, but not on its field, closes it.
            .on_mouse_down_out(move |e, _, cx| {
                if field.get().contains(&e.position) {
                    return;
                }
                ui.update(cx, |u, cx| {
                    if u.picking.as_ref().is_some_and(|(p, _, _)| *p == id) {
                        u.picking = None;
                        u.starting = None;
                        cx.notify();
                    }
                });
            });
        let words = now.as_str().unwrap_or_default().to_string();
        match kind.as_str() {
            "time" => panel.child(self.clock(n, &words, range.2)),
            "month" => panel.child(self.months(n, &words, year)),
            "datetime" => {
                let at = words
                    .split_once('T')
                    .map(|(_, t)| t.to_string())
                    .unwrap_or_default();
                panel
                    .child(self.month_grid(n, now, (year, month), today, limits, range.2, None))
                    .child(self.clock(n, &at, range.2))
            }
            _ => panel.child(self.month_grid(
                n,
                now,
                (year, month),
                today,
                limits,
                range.2,
                span.then_some(starting),
            )),
        }
    }

    /// The popover's header: its title, and ‹ › for the months or years before and after.
    fn picker_head(&self, n: &Node, title: String, by: i32) -> Div {
        let (p, s) = (self.t.p, self.scale);
        let arrow = |back: bool| {
            let (ui, id) = (self.ui.clone(), n.id.clone());
            div()
                .id(ElementId::Name(
                    format!("{}-{}-{}", self.key, n.id, if back { "back" } else { "on" }).into(),
                ))
                .flex()
                .items_center()
                .justify_center()
                .size(px(22.0 * s))
                .rounded(px(6.0 * s))
                .cursor_pointer()
                .text_color(p.ink_2)
                .hover(move |d| d.bg(p.hover))
                .child(
                    gpui_kit::component::Icon::new(if back {
                        gpui_kit::assets::IconName::ChevronLeft
                    } else {
                        gpui_kit::assets::IconName::ChevronRight
                    })
                    .size(px(14.0 * s)),
                )
                .on_click(move |_, _, cx| {
                    let id = id.clone();
                    ui.update(cx, |u, cx| {
                        if let Some((was, y, m)) =
                            u.picking.clone().filter(|(was, _, _)| *was == id)
                        {
                            let (y, m) = dates::shift(y, m, if back { -by } else { by });
                            u.picking = Some((was, y, m));
                            cx.notify();
                        }
                    });
                })
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .pb(px(6.0 * s))
            .child(
                div()
                    .pl(px(4.0 * s))
                    .font_weight(FontWeight(600.0))
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .gap(px(2.0 * s))
                    .child(arrow(true))
                    .child(arrow(false)),
            )
    }

    /// A month's grid, Monday first: today ringed, the day picked filled in the agent's
    /// colour, a range's two days filled and a band between them, and days the field
    /// doesn't allow faint. `range`, for a date range, is the start picked while its
    /// end waits, if it is.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn month_grid(
        &self,
        n: &Node,
        now: &Value,
        (year, month): (i32, u32),
        today: chrono::NaiveDate,
        limits: &(String, String),
        step: f64,
        range: Option<Option<String>>,
    ) -> Div {
        let (p, s) = (self.t.p, self.scale);
        let tint = self.t.tint;
        let span = range.is_some();
        let starting = range.flatten();
        let (from, to) = if span {
            let end = |k: &str| now.get(k).and_then(Value::as_str).and_then(dates::day);
            match &starting {
                Some(d) => (dates::day(d), None),
                None => (end("from"), end("to")),
            }
        } else {
            let d = now.as_str().and_then(dates::day);
            (d, d)
        };
        let title = format!("{} {year}", dates::month_name(month));
        let mut col = div().flex().flex_col().child(self.picker_head(n, title, 1));
        let mut heads = div().flex();
        for w in ["M", "T", "W", "T", "F", "S", "S"] {
            heads = heads.child(
                div()
                    .w(px(32.0 * s))
                    .h(px(22.0 * s))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.0 * s))
                    .text_color(p.ink_3)
                    .child(w),
            );
        }
        col = col.child(heads);
        let days = dates::grid(year, month);
        for week in days.chunks(7) {
            let mut row = div().flex();
            for d in week {
                let d = *d;
                let iso = d.format("%Y-%m-%d").to_string();
                let ends = Some(d) == from || Some(d) == to;
                let between = matches!((from, to), (Some(a), Some(b)) if a < d && d < b);
                let allowed = dates::allowed(d, &limits.0, &limits.1, step);
                let in_month = d.month() == month;
                let band = span && from.is_some() && to.is_some() && from != to;
                let mut dot = div()
                    .size(px(26.0 * s))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(d.day().to_string());
                if ends {
                    dot = dot.bg(tint).text_color(p.bg).font_weight(FontWeight(600.0));
                } else if d == today {
                    dot = dot.border_1().border_color(p.ink_3);
                }
                if !in_month && !ends {
                    dot = dot.text_color(p.ink_3);
                }
                let cell = div()
                    .id(ElementId::Name(
                        format!("{}-{}-d{iso}", self.key, n.id).into(),
                    ))
                    .w(px(32.0 * s))
                    .h(px(28.0 * s))
                    .flex()
                    .items_center()
                    .justify_center()
                    // The band runs from the middle of the first day to the middle of
                    // the last.
                    .when(band && (between || ends), |c| {
                        let first = Some(d) == from;
                        let last = Some(d) == to;
                        c.child(
                            div()
                                .absolute()
                                .top(px(1.0 * s))
                                .bottom(px(1.0 * s))
                                .left(if first { px(16.0 * s) } else { px(0.0) })
                                .right(if last { px(16.0 * s) } else { px(0.0) })
                                .bg(tint.opacity(0.18)),
                        )
                    })
                    .relative()
                    .child(dot);
                let cell = if allowed {
                    let (ui, id, kind) = (self.ui.clone(), n.id.clone(), n.kind.clone());
                    let was = now.clone();
                    cell.cursor_pointer()
                        .hover(move |c| c.rounded_full().bg(p.hover))
                        .on_click(move |_, _, cx| Draw::picked_day(&ui, &id, &kind, &was, &iso, cx))
                } else {
                    cell.opacity(0.35)
                };
                row = row.child(cell);
            }
            col = col.child(row);
        }
        col
    }

    /// A time's hours and minutes, at its step, in two columns that scroll.
    #[inline(never)]
    fn clock(&self, n: &Node, at: &str, step: f64) -> Div {
        let (p, s) = (self.t.p, self.scale);
        let (hours, minutes) = dates::clock(step);
        let now = dates::time(at);
        let (h, m) = now
            .map(|t| (t.hour(), t.minute()))
            .unwrap_or((u32::MAX, u32::MAX));
        let column = |what: &str, list: &[u32], picked: u32| {
            let mut c = div()
                .id(ElementId::Name(
                    format!("{}-{}-{what}", self.key, n.id).into(),
                ))
                .flex()
                .flex_col()
                .w(px(44.0 * s))
                .max_h(px(208.0 * s))
                .overflow_y_scroll()
                .child(
                    div()
                        .h(px(22.0 * s))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.0 * s))
                        .text_color(p.ink_3)
                        .child(if what == "h" { "h" } else { "min" }),
                );
            for v in list {
                let (ui, id, kind, v, hour) = (
                    self.ui.clone(),
                    n.id.clone(),
                    n.kind.clone(),
                    *v,
                    what == "h",
                );
                let was = at.to_string();
                c = c.child(
                    div()
                        .id(ElementId::Name(
                            format!("{}-{}-{what}{v}", self.key, n.id).into(),
                        ))
                        .h(px(26.0 * s))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.0 * s))
                        .cursor_pointer()
                        .hover(move |d| d.bg(p.hover))
                        .when(v == picked, |d| {
                            d.bg(p.hover).font_weight(FontWeight(600.0))
                        })
                        .child(format!("{v:02}"))
                        .on_click(move |_, _, cx| {
                            Draw::picked_time(&ui, &id, &kind, &was, v, hour, cx)
                        }),
                );
            }
            c
        };
        div()
            .flex()
            .gap(px(4.0 * s))
            .child(column("h", &hours, h))
            .child(column("m", &minutes, m))
    }

    /// A year's months, three across, for a month's field.
    #[inline(never)]
    fn months(&self, n: &Node, at: &str, year: i32) -> Div {
        let (p, s) = (self.t.p, self.scale);
        let picked = dates::month(at);
        let mut grid = div().flex().flex_col().gap(px(2.0 * s));
        for row in 0..4u32 {
            let mut line = div().flex().gap(px(2.0 * s));
            for k in 1..=3u32 {
                let m = row * 3 + k;
                let on = picked == Some((year, m));
                let iso = format!("{year:04}-{m:02}");
                let (ui, id) = (self.ui.clone(), n.id.clone());
                line = line.child(
                    div()
                        .id(ElementId::Name(
                            format!("{}-{}-m{m}", self.key, n.id).into(),
                        ))
                        .w(px(64.0 * s))
                        .h(px(30.0 * s))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.0 * s))
                        .cursor_pointer()
                        .map(|d| {
                            if on {
                                d.bg(self.t.tint)
                                    .text_color(p.bg)
                                    .font_weight(FontWeight(600.0))
                            } else {
                                d.hover(move |d| d.bg(p.hover))
                            }
                        })
                        .child(dates::month_name(m)[..3].to_string())
                        .on_click(move |_, _, cx| {
                            Draw::pick_date(&ui, &id, Value::String(iso.clone()), cx);
                            Draw::close_picker(&ui, cx);
                        }),
                );
            }
            grid = grid.child(line);
        }
        div()
            .flex()
            .flex_col()
            .child(self.picker_head(n, year.to_string(), 12))
            .child(grid)
    }

    /// A day pressed in a date's grid: a date takes it and closes; a date and time
    /// takes it with the time it had; a range takes it as its start, then as its end.
    fn picked_day(ui: &Entity<Ui>, id: &str, kind: &Kind, was: &Value, iso: &str, cx: &mut App) {
        let Kind::Input { kind, span, .. } = kind else {
            return;
        };
        if *span {
            let start = ui
                .read(cx)
                .starting
                .clone()
                .filter(|(at, _)| at == id)
                .map(|(_, d)| d);
            match start {
                Some(from) => {
                    let (a, b) = if iso < from.as_str() {
                        (iso.to_string(), from)
                    } else {
                        (from, iso.to_string())
                    };
                    ui.update(cx, |u, _| u.starting = None);
                    Draw::pick_date(ui, id, json!({"from": a, "to": b}), cx);
                    Draw::close_picker(ui, cx);
                }
                None => {
                    let (id2, iso2) = (id.to_string(), iso.to_string());
                    ui.update(cx, |u, cx| {
                        u.starting = Some((id2, iso2));
                        cx.notify();
                    });
                }
            }
            return;
        }
        if kind == "datetime" {
            let at = was
                .as_str()
                .and_then(|v| v.split_once('T'))
                .map(|(_, t)| t.to_string())
                .unwrap_or_else(|| "12:00".to_string());
            Draw::pick_date(ui, id, Value::String(format!("{iso}T{at}")), cx);
            return;
        }
        Draw::pick_date(ui, id, Value::String(iso.to_string()), cx);
        Draw::close_picker(ui, cx);
    }

    /// An hour or a minute pressed in a time's columns: the time takes it, keeping
    /// the rest; a minute picked closes a time's popover.
    #[allow(clippy::too_many_arguments)]
    fn picked_time(
        ui: &Entity<Ui>,
        id: &str,
        kind: &Kind,
        was: &str,
        v: u32,
        hour: bool,
        cx: &mut App,
    ) {
        let Kind::Input { kind, .. } = kind else {
            return;
        };
        let now = ui
            .read(cx)
            .values
            .get(id)
            .and_then(Value::as_str)
            .map(str::to_string);
        let was = now.unwrap_or_else(|| was.to_string());
        let (day, at) = match was.split_once('T') {
            Some((d, t)) => (Some(d.to_string()), t.to_string()),
            None if kind == "datetime" => (None, String::new()),
            None => (None, was.clone()),
        };
        let t = dates::time(&at);
        let (h, m) = t.map(|t| (t.hour(), t.minute())).unwrap_or((12, 0));
        let (h, m) = if hour { (v, m) } else { (h, v) };
        let time = format!("{h:02}:{m:02}");
        let value = if kind == "datetime" {
            let day = day.unwrap_or_else(|| {
                chrono::Local::now()
                    .date_naive()
                    .format("%Y-%m-%d")
                    .to_string()
            });
            format!("{day}T{time}")
        } else {
            time
        };
        Draw::pick_date(ui, id, Value::String(value), cx);
        if !hour && kind == "time" {
            Draw::close_picker(ui, cx);
        }
    }

    /// A date's or a time's new value: kept, and heard by its logic or kept by the
    /// view as its field says.
    fn pick_date(ui: &Entity<Ui>, id: &str, v: Value, cx: &mut App) {
        Draw::set_value(ui, id, v.clone(), cx);
        let (handler, kept) = {
            let u = ui.read(cx);
            (
                u.handlers.get(id).map(|h| h.0.clone()),
                u.keeps.get(id).map(|k| k.0.clone()),
            )
        };
        let words = logic::plain(&v);
        if let Some(h) = handler {
            Draw::sent(ui, id, words, cx);
            Draw::tell(ui, id, &h, v, cx);
        } else if let Some(name) = kept {
            Draw::sent(ui, id, words, cx);
            Draw::keep(ui, &name, v, cx);
        }
    }

    fn close_picker(ui: &Entity<Ui>, cx: &mut App) {
        ui.update(cx, |u, cx| {
            u.picking = None;
            u.starting = None;
            cx.notify();
        });
    }

    /// What was typed in a date's field, read once the person leaves it or presses
    /// Enter: the value it says, or, when it says none, the words as they are, which
    /// the instance says what's wrong with.
    fn typed_date(ui: &Entity<Ui>, id: &str, typed: String, cx: &mut App) {
        let Some((kind, span)) = ui.read(cx).dates.get(id).cloned() else {
            return;
        };
        let today = chrono::Local::now().date_naive();
        let now = ui.read(cx).values.get(id).cloned();
        let shown = match &now {
            Some(Value::Object(o)) => dates::span_words(
                o.get("from").and_then(Value::as_str).unwrap_or_default(),
                o.get("to").and_then(Value::as_str).unwrap_or_default(),
                today,
            ),
            Some(Value::String(v)) => dates::words(&kind, v, today),
            _ => String::new(),
        };
        // Words that are what it shows already say nothing new.
        if typed.trim() == shown.trim() && now.is_some() {
            return;
        }
        let v = if span {
            match dates::read_span(&typed, today) {
                Some((a, b)) => json!({"from": a, "to": b}),
                None if typed.trim().is_empty() => json!({"from": "", "to": ""}),
                None => Value::String(typed),
            }
        } else {
            Value::String(dates::read(&kind, &typed, today).unwrap_or(typed))
        };
        Draw::pick_date(ui, id, v, cx);
    }

    /// A colour's swatch, of `hex`, or empty when it isn't one.
    fn swatch(&self, hex: &str) -> Div {
        let (p, s) = (self.t.p, self.scale);
        let fill = Color::of(&Value::String(hex.to_string())).map(|c| self.t.color(&c, p.ink));
        div()
            .flex_none()
            .size(px(20.0 * s))
            .rounded(px(6.0 * s))
            .border_1()
            .border_color(p.line_strong)
            .when_some(fill, |d, c| d.bg(c))
    }

    /// A check box: a square, filled with the agent's colour and checked when it's on,
    /// as the iPhone and the web draw it. Its logic hears it as a toggle's does, and a
    /// form sends it as yes or no; locked, it only shows.
    #[inline(never)]
    fn checkbox(&self, n: &Node, l: Box<Look>, value: bool, cx: &mut App) -> AnyElement {
        let (p, s) = (self.t.p, self.scale);
        self.follow(&n.id, if value { "true" } else { "false" }, false, cx);
        let on = if n.disabled {
            value
        } else {
            self.value_of(&n.id, Value::Bool(value), cx).as_bool() == Some(true)
        };
        let ink = p.bg;
        let mark = canvas(
            |_, _, _| (),
            move |b, _, window, _| {
                if on {
                    paint::check(b, ink, window)
                }
            },
        )
        .size_full();
        let square = div()
            .id(ElementId::Name(
                format!("{}-{}-check", self.key, n.id).into(),
            ))
            .flex_none()
            .size(px(16.0 * s))
            .rounded(px(4.0 * s))
            .map(|d| {
                if on {
                    d.bg(self.t.tint)
                } else {
                    d.border_1().border_color(p.line_strong).bg(p.bg)
                }
            })
            .child(mark);
        let (ui, id, heard, kept) = (self.ui.clone(), n.id.clone(), n.on.clone(), n.keep.clone());
        // In a table's cell, ticking it writes it, or its logic's onEdit hears it; in a
        // view that keeps its fields, it's kept, as a switch is.
        let writes = self.in_cell(n, &l).then(|| {
            let handler = l.outer.edits.as_ref().and_then(|(_, e)| e.handler.clone());
            (handler, self.on_act.clone())
        });
        let flip: OnFlip = Rc::new(move |cx: &mut App| {
            Draw::set_value(&ui, &id, Value::Bool(!on), cx);
            if let Some((handler, on_act)) = &writes {
                Draw::sent(&ui, &id, (!on).to_string(), cx);
                on_act(
                    match handler {
                        Some(h) => Act::event(&id, h, Value::Bool(!on)),
                        None => Act::action("rows", Value::Bool(!on), &id),
                    },
                    cx,
                );
            } else if let Some(h) = &heard {
                Draw::sent(&ui, &id, (!on).to_string(), cx);
                Draw::tell(&ui, &id, h, Value::Bool(!on), cx);
            } else if let Some(name) = &kept {
                Draw::sent(&ui, &id, (!on).to_string(), cx);
                Draw::keep(&ui, name, Value::Bool(!on), cx);
            }
        });
        let square = if n.disabled {
            square.cursor_default()
        } else {
            let flip = flip.clone();
            square.cursor_pointer().on_click(move |_, _, cx| flip(cx))
        };
        // Its words (`label`) beside it, as a switch has them.
        let runs: &[Run] = match &n.kind {
            Kind::Input { runs, .. } => runs,
            _ => &[],
        };
        let words = self.mark_words(n, runs, &l.base, &l.inner, &flip, "check-words");
        let d = self.start(&l).flex().flex_row();
        let d = if words.is_some() {
            d.items_start()
                .gap(px(10.0 * s))
                .child(first_line(square.into_any_element()))
                .children(words)
        } else {
            d.items_center().child(square)
        };
        self.done(d, n, l)
    }

    /// A file field (docs/weft-spec.md, "Files"): the frame the other fields have, a
    /// paperclip and its words in it, and once it has files, each picture small, the
    /// one's name or how many, and an × that clears it. A press of it asks for files
    /// (`takes_files`); locked, it shows what was sent.
    #[inline(never)]
    fn file_field(&self, n: &Node, l: Box<Look>, cx: &mut App) -> AnyElement {
        let Kind::Input {
            placeholder,
            accept,
            multiple,
            files,
            ..
        } = &n.kind
        else {
            return div().into_any_element();
        };
        let (p, s) = (self.t.p, self.scale);
        let list = if n.disabled {
            files.clone()
        } else {
            match self.value_of(&n.id, Value::Array(files.clone()), cx) {
                Value::Array(a) => a,
                _ => Vec::new(),
            }
        };
        let pictures =
            !accept.is_empty() && accept.split(',').all(|a| a.trim().starts_with("image/"));
        let hint = if placeholder.is_empty() {
            match (pictures, *multiple) {
                (true, true) => "Choose photos",
                (true, false) => "Choose a photo",
                (false, true) => "Choose files",
                (false, false) => "Choose a file",
            }
            .to_string()
        } else {
            placeholder.clone()
        };
        let mut d = self.start(&l).flex().items_center().gap(px(8.0 * s));
        if list.is_empty() {
            d = d
                .child(
                    Icon::new(Ico::Paperclip)
                        .size(px(15.0 * s))
                        .flex_none()
                        .text_color(p.ink_3),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(p.ink_3)
                        .child(hint),
                );
        } else {
            let local = self.ui.read(cx).local.clone();
            for f in list.iter().take(4) {
                let sha = f.get("file").and_then(Value::as_str).unwrap_or_default();
                let picture = f
                    .get("mime")
                    .and_then(Value::as_str)
                    .is_some_and(|m| m.starts_with("image/"));
                let path = local.get(sha).or_else(|| self.files.get(sha)).cloned();
                d = d.child(match (picture, path) {
                    (true, Some(path)) => img(PathBuf::from(path))
                        .flex_none()
                        .size(px(20.0 * s))
                        .rounded(px(4.0 * s))
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                    (true, None) => div()
                        .flex_none()
                        .size(px(20.0 * s))
                        .rounded(px(4.0 * s))
                        .bg(p.raised_2)
                        .into_any_element(),
                    _ => Icon::new(Ico::File)
                        .size(px(15.0 * s))
                        .flex_none()
                        .text_color(p.ink_3)
                        .into_any_element(),
                });
            }
            d = d.child(div().flex_1().min_w_0().truncate().child(files_said(&list)));
            if !n.disabled {
                let (ui, id, on, keep, on_act) = (
                    self.ui.clone(),
                    n.id.clone(),
                    n.on.clone(),
                    n.keep.clone(),
                    self.on_act.clone(),
                );
                d = d.child(
                    div()
                        .id(ElementId::Name(
                            format!("{}-{}-clear", self.key, n.id).into(),
                        ))
                        .flex_none()
                        .cursor_pointer()
                        .child(Icon::new(Ico::X).size(px(13.0 * s)).text_color(p.ink_3))
                        // Before the field hears the press, which would ask for files.
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            cx.stop_propagation();
                            Draw::set_value(&ui, &id, Value::Array(Vec::new()), cx);
                            if let Some(h) = &on {
                                on_act(Act::event(&id, h, json!([])), cx);
                            } else if let Some(k) = &keep {
                                on_act(Act::keep(k, json!([])), cx);
                            }
                        }),
                );
            }
        }
        if n.disabled {
            d = d.cursor_default();
        }
        self.done(d, n, l)
    }

    /// A node that takes files (docs/weft-spec.md, "Files"): files dropped on it from
    /// the system, which light it in the agent's colour while they're over it; a press
    /// of it, when it has no press of its own, asks for them with the system's open
    /// dialog; and a press in it makes it where a paste of files goes. Each goes to the
    /// app as `spec` says (`files_spec`), which uploads them and sends them on.
    fn takes_files(&self, s: Stateful<Div>, n: &Node, spec: Value) -> Stateful<Div> {
        let (tint, scale) = (self.t.tint, self.scale);
        let (dropped, aimed, picked) = (spec.clone(), spec.clone(), spec);
        let on_act = self.on_act.clone();
        let s = s
            .on_drop(move |paths: &ExternalPaths, _, cx| {
                let mut v = dropped.clone();
                v["paths"] = json!(paths
                    .paths()
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect::<Vec<_>>());
                on_act(Act::action("files", v, ""), cx);
            })
            .drag_over::<ExternalPaths>(move |mut st, _, _, _| {
                let w: AbsoluteLength = px(1.5 * scale).into();
                st.border_widths.top = Some(w);
                st.border_widths.right = Some(w);
                st.border_widths.bottom = Some(w);
                st.border_widths.left = Some(w);
                st.border_style = Some(BorderStyle::Solid);
                st.border_color(tint).bg(tint.opacity(0.09))
            })
            // The nearest drop to the press is the one it landed in.
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                PRESSED_DROP.with(|p| {
                    let mut p = p.borrow_mut();
                    if p.is_none() {
                        *p = Some(aimed.clone());
                    }
                })
            });
        if n.press.is_some() {
            return s;
        }
        let (on_act, id) = (self.on_act.clone(), n.id.clone());
        s.cursor_pointer()
            .on_click(move |_, _, cx| on_act(Act::action("pick", picked.clone(), &id), cx))
    }

    /// A locked colour: a swatch of it and its `#rrggbb`.
    #[inline(never)]
    fn color_node(&self, n: &Node, l: Box<Look>, value: &str, _cx: &mut App) -> AnyElement {
        let (p, s) = (self.t.p, self.scale);
        let hex = value.to_string();
        let d = self
            .start(&l)
            .flex()
            .items_center()
            .gap(px(8.0 * s))
            .child(self.swatch(&hex))
            .child(
                div()
                    .text_size(px(13.0 * s))
                    .text_color(p.ink_2)
                    .font_family(crate::prefs::mono_font())
                    .child(hex),
            );
        self.done(d, n, l)
    }

    /// Particles, moved here each frame while there's something to move: a burst that
    /// its `burst` changing or a press threw, and a stream's. They fly up to `spill`
    /// past its box, which takes no pointer, and hold still while motion is reduced.
    #[inline(never)]
    fn particles(&self, n: &Node, l: Box<Look>, cx: &mut App) -> AnyElement {
        let Kind::Particles { emit, burst, spill } = &n.kind else {
            return div().into_any_element();
        };
        let s = self.scale;
        let still = cx.reduce_motion();
        let now = Instant::now();
        let (id, e, spill) = (n.id.clone(), emit.clone(), *spill);
        let (room, dots, moving) = self.ui.update(cx, |u, _| {
            let room = u.boxes.entry(id.clone()).or_default().clone();
            let b = room.get();
            let (w, h) = (b.size.width.f() / s, b.size.height.f() / s);
            let others: usize =
                u.fx.iter()
                    .filter(|(k, _)| **k != id)
                    .map(|(_, f)| f.0.parts.len())
                    .sum();
            let (sys, at) =
                u.fx.entry(id.clone())
                    .or_insert_with(|| (System::new(&id), None));
            sys.saw(burst.as_deref());
            let mut moving = false;
            if w <= 0.0 || h <= 0.0 {
                // Not laid out yet: drawn again once it has its size.
                moving = sys.due || e.rate > 0.0;
            } else if still {
                // A stream shows as it would be, still, and nothing bursts.
                sys.warm(&e, w, h, spill, others);
                sys.due = false;
                *at = None;
            } else {
                sys.warm(&e, w, h, spill, others);
                let dt = at
                    .map(|t| {
                        now.saturating_duration_since(t)
                            .as_secs_f32()
                            .min(particles::STEP_MOST)
                    })
                    .unwrap_or(0.0);
                if sys.due {
                    sys.due = false;
                    sys.burst(&e, w, h, others);
                }
                sys.stream(&e, dt, w, h, others);
                sys.step(dt, w, h, spill);
                moving = sys.moving(&e);
                *at = moving.then_some(now);
            }
            let dots: Vec<particles::Dot> =
                sys.parts.iter().filter_map(|p| p.dot(e.shrink)).collect();
            (room, dots, moving)
        });
        if moving {
            self.moving.set(true);
        }
        let inks: Vec<Hsla> = emit
            .colors
            .iter()
            .map(|c| self.t.color(c, l.inner.fg))
            .collect();
        let out = spill * s;
        let picture = canvas(
            move |b, _, _| {
                room.set(Bounds {
                    origin: point(b.origin.x + px(out), b.origin.y + px(out)),
                    size: Size {
                        width: b.size.width - px(2.0 * out),
                        height: b.size.height - px(2.0 * out),
                    },
                })
            },
            move |b, _, window, _| paint::particles(&dots, &inks, b, out, s, window),
        )
        .absolute()
        .top(px(-out))
        .bottom(px(-out))
        .left(px(-out))
        .right(px(-out));
        let d = self.start(&l).child(picture);
        self.done(d, n, l)
    }

    /// A map (docs/weft-ir.md, "Maps"): its tiles, places' names, route and markers
    /// painted (`map::paint`), moved by a drag and zoomed by Ctrl or ⌘ with the wheel, a
    /// pinch, or a double press, as a zoomed drawing is. A press on a marker sends its
    /// logic's pick or its own action, and on a map with many markers shows its label.
    /// The basemap's credit sits in its bottom-left corner over a fade, linked.
    #[inline(never)]
    fn map(&self, n: &Node, l: Box<Look>, cx: &mut App) -> AnyElement {
        let Kind::Map(m) = &n.kind else {
            return div().into_any_element();
        };
        let (cam, hits, room) = self.ui.update(cx, |u, _| {
            (
                u.maps.entry(n.id.clone()).or_default().clone(),
                u.map_hits.entry(n.id.clone()).or_default().clone(),
                u.boxes.entry(n.id.clone()).or_default().clone(),
            )
        });
        let p = self.t.p;
        let s = self.scale;
        let radius = l.base.r.map_or(12.0, |r| r[0]) * s;
        let look = super::map::Look {
            dark: p.dark,
            bg: p.bg,
            ink: p.ink,
            line: p.line_strong,
            tint: self.t.tint,
            scale: s,
        };
        let theme = self.t;
        // A press let go: on a marker, its pick or its own action; on nothing, a double
        // press zooms in about it. Heard from the window while a drag is held, and from
        // the map itself for a press let go before the map is painted again.
        let release: LetGo = {
            let (cam_u, hits_u, act_u, m_u, id_u, room_u) = (
                cam.clone(),
                hits.clone(),
                self.on_act.clone(),
                m.clone(),
                n.id.clone(),
                room.clone(),
            );
            Rc::new(move |x, y, window, cx| {
                let mut c = cam_u.get();
                let Some(d) = c.drag.take() else {
                    return;
                };
                if !d.moved {
                    match super::map::hit(&hits_u.borrow(), x, y) {
                        Some(i) => {
                            if let Some(mk) = m_u.markers.get(i) {
                                if !m_u.labels {
                                    c.shown = if c.shown == Some(i) { None } else { Some(i) };
                                }
                                let sent = match (&m_u.on, &mk.press) {
                                    (Some(h), _) => {
                                        let v = if mk.value.is_null() {
                                            json!({"title": mk.title, "lat": mk.lat, "lon": mk.lon})
                                        } else {
                                            mk.value.clone()
                                        };
                                        Some(Act::event(&id_u, h, v))
                                    }
                                    (None, Some(Press::Action { action, value, .. })) => {
                                        Some(Act::action(action, value.clone(), &id_u))
                                    }
                                    _ => None,
                                };
                                if let Some(a) = sent {
                                    act_u(a, cx);
                                }
                            }
                            c.last_press = None;
                        }
                        None => {
                            // A double press zooms in about where it was.
                            let now = Instant::now();
                            let double = c.last_press.is_some_and(|(t, px_, py_)| {
                                now.duration_since(t) < Duration::from_millis(400)
                                    && (px_ - x).abs() < 8.0
                                    && (py_ - y).abs() < 8.0
                            });
                            if double {
                                c = c.zoomed(1.0, x, y, room_u.get());
                                c.last_press = None;
                            } else {
                                c.last_press = Some((now, x, y));
                                c.shown = None;
                            }
                        }
                    }
                }
                cam_u.set(c);
                window.refresh();
            })
        };
        let release1 = release.clone();
        let (m1, cam1, hits1, room1) = (m.clone(), cam.clone(), hits.clone(), room.clone());
        let id = n.id.clone();
        let room0 = room.clone();
        let picture = canvas(
            move |b, _, _| room0.set(b),
            move |b, _, window, cx| {
                let mut c = cam1.get();
                let sz = (b.size.width.f(), b.size.height.f());
                let frame = super::map::frame_key(&m1);
                if c.from == 0 || (!c.moved && (c.from != frame || c.size != sz)) {
                    let drag = c.drag;
                    c = super::map::start(&m1, sz.0, sz.1);
                    c.drag = drag;
                    cam1.set(c);
                }
                if m1.center.is_none() && m1.fit.is_none() {
                    // Its place is still being found.
                    window.paint_quad(fill(b, p.raised_2).corner_radii(px(radius)));
                    return;
                }
                let (h, wanted, coming) =
                    super::map::paint(&m1, &c, b, radius, look, theme, window, cx);
                *hits1.borrow_mut() = h;
                if !wanted.is_empty() {
                    cx.defer(move |cx| super::map::ask(&wanted, cx));
                }
                if coming {
                    window.request_animation_frame();
                }
                if c.drag.is_none() {
                    return;
                }
                // While a press on it is held, its moves and its letting go anywhere in
                // the window move it, or press what's under it when it didn't move.
                let (cam_m, room_m) = (cam1.clone(), room1.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let mut c = cam_m.get();
                    let Some(mut d) = c.drag else {
                        return;
                    };
                    let (dx, dy) = (e.position.x.f() - d.at.0, e.position.y.f() - d.at.1);
                    if !d.moved && dx.abs().max(dy.abs()) < 3.0 {
                        return;
                    }
                    d.moved = true;
                    let k = super::map::world_px(c.zoom);
                    c.x = d.from.0 - dx as f64 / k;
                    c.y = d.from.1 - dy as f64 / k;
                    c.drag = Some(d);
                    c.moved = true;
                    let _ = room_m.get();
                    cam_m.set(c.kept());
                    window.refresh();
                });
                let let_go = release1.clone();
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                        return;
                    }
                    let_go(e.position.x.f(), e.position.y.f(), window, cx);
                });
            },
        )
        .absolute()
        .inset_0();
        // Its credit: plain words over a fade from the view's background, each linked.
        let link = |words: &'static str, url: &'static str, key: &str| {
            div()
                .id(ElementId::Name(
                    format!("{}-{}-{}", self.key, id, key).into(),
                ))
                .cursor_pointer()
                .hover(|d| d.text_color(p.ink_2))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| cx.open_url(url))
                .child(words)
        };
        let credit = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(30.0 * s))
            .rounded_bl(px(radius))
            .rounded_br(px(radius))
            .bg(linear_gradient(
                180.0,
                linear_color_stop(p.bg.opacity(0.0), 0.0),
                linear_color_stop(p.bg.opacity(0.78), 1.0),
            ))
            .flex()
            .items_end()
            .gap(px(3.0 * s))
            .pl(px(8.0 * s))
            .pb(px(5.0 * s))
            .text_size(px(10.5 * s))
            .line_height(px(13.0 * s))
            .text_color(p.ink_3)
            .child(link(
                "Protomaps",
                "https://github.com/protomaps/basemaps",
                "protomaps",
            ))
            .child(link(
                "© OpenStreetMap",
                "https://www.openstreetmap.org/copyright",
                "osm",
            ));
        let (cam_d, cam_w, room_w) = (cam.clone(), cam.clone(), room.clone());
        let d = self
            .start(&l)
            .relative()
            .overflow_hidden()
            .cursor(CursorStyle::OpenHand)
            .on_mouse_down(MouseButton::Left, move |e, window, cx| {
                cx.stop_propagation();
                let mut c = cam_d.get();
                c.drag = Some(super::map::Drag {
                    at: (e.position.x.f(), e.position.y.f()),
                    from: (c.x, c.y),
                    moved: false,
                });
                cam_d.set(c);
                window.refresh();
            })
            .on_mouse_up(MouseButton::Left, move |e, window, cx| {
                release(e.position.x.f(), e.position.y.f(), window, cx)
            })
            .on_scroll(move |e, window, cx| {
                // Ctrl or ⌘ with the wheel, or a pinch, zooms about the pointer; the
                // wheel alone scrolls the chat.
                if !(e.modifiers.control || e.modifiers.platform) {
                    return;
                }
                cx.stop_propagation();
                let dy = e.delta.pixel_delta(px(20.0)).y.f();
                if dy == 0.0 {
                    return;
                }
                let c = cam_w.get().zoomed(
                    (dy / 120.0) as f64,
                    e.position.x.f(),
                    e.position.y.f(),
                    room_w.get(),
                );
                cam_w.set(c);
                window.refresh();
            })
            .child(picture)
            .child(credit);
        self.done(d, n, l)
    }

    #[inline(never)]
    fn progress(&self, n: &Node, l: Box<Look>) -> AnyElement {
        let Kind::Progress { value, color } = &n.kind else {
            return div().into_any_element();
        };
        let c = color
            .as_ref()
            .map(|c| self.t.color(c, l.inner.fg))
            .unwrap_or(self.t.tint);
        let base = &l.base;
        let d = self
            .start(&l)
            .when(base.h.is_none(), |d| d.h(px(6.0)))
            .when(base.w.is_none(), |d| d.w_full())
            .when(base.r.is_none(), |d| d.rounded_full())
            .when(base.bg.is_none(), |d| d.bg(self.t.p.raised_2))
            .overflow_hidden()
            .child(div().h_full().w(relative(*value)).bg(c).rounded_full());
        self.done(d, n, l)
    }

    #[inline(never)]
    fn ring(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        let Kind::Ring {
            value,
            size: ring_size,
            width,
            color,
        } = &n.kind
        else {
            return div().into_any_element();
        };
        let kids = self.children(&n.c, &l.inner, window, cx);
        let c = color
            .as_ref()
            .map(|c| self.t.color(c, l.inner.fg))
            .unwrap_or(self.t.tint);
        let (value, width, track) = (*value, *width * self.scale, self.t.p.raised_2);
        let s = ring_size * self.scale;
        let middle = div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .children(kids);
        let d = self
            .start(&l)
            .relative()
            .flex_none()
            .w(px(s))
            .h(px(s))
            .child(
                // Its transform turns it with the node it's in (`Moved`).
                canvas(
                    |_, _, _| (),
                    move |b, _, window, _| paint::ring(b, value, width, track, c, None, window),
                )
                .size_full(),
            )
            .child(middle);
        self.done(d, n, l)
    }

    #[inline(never)]
    fn md(&self, n: &Node, l: Box<Look>, cx: &mut App) -> AnyElement {
        let Kind::Md { text } = &n.kind else {
            return div().into_any_element();
        };
        let key = format!("{}-{}", self.key, n.id);
        let state = self.text_state(&key, text, cx);
        let d = self.start(&l).child(TextView::new(&state).selectable(true));
        self.done(d, n, l)
    }

    #[inline(never)]
    fn select(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        let Kind::Select {
            value,
            options,
            values,
            segmented,
            radio,
            checks,
            many,
            ..
        } = &n.kind
        else {
            return div().into_any_element();
        };
        if self.in_cell(n, &l) {
            return self.cell_field(n, l, window, cx);
        }
        let mut l = l;
        // A menu with no style of its own is a field, as the web and the iPhone draw it.
        if !*segmented && !*radio && !*checks && options.len() > 1 && n.s == Style::default() {
            l.base = field_look().with(&l.base);
        }
        let d = self.start(&l);
        let d = if *radio || *checks {
            self.choices_body(d, n, value, options, values, many, cx)
        } else {
            self.select_body(
                d, n, &l.base, value, options, values, *segmented, window, cx,
            )
        };
        self.done(d, n, l)
    }

    /// A radio or check list: a column of choices, each with the mark the check box
    /// has, round for one picked and square for several. A radio's value is its
    /// option's, a check list's the list of those picked; its logic hears it as it
    /// changes. Locked, it shows what was sent.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn choices_body(
        &self,
        d: Div,
        n: &Node,
        value: &str,
        options: &[(String, String)],
        values: &[Value],
        many: &[String],
        cx: &mut App,
    ) -> Div {
        let (p, s) = (self.t.p, self.scale);
        let several = matches!(n.kind, Kind::Select { checks: true, .. });
        // What the tree says, as words, for a change from the instance to show.
        let tree = if several {
            many.join("\n")
        } else {
            value.to_string()
        };
        self.follow(&n.id, &tree, false, cx);
        let start = if several {
            Value::Array(many.iter().cloned().map(Value::String).collect())
        } else {
            Value::String(value.to_string())
        };
        let now = if n.disabled {
            start
        } else {
            self.value_of(&n.id, start, cx)
        };
        let on_at = |v: &str| match &now {
            Value::Array(a) => a.iter().any(|x| logic::plain(x) == v),
            other => logic::plain(other) == v,
        };
        let mut col = d.flex().flex_col().gap(px(8.0 * s));
        for (i, (v, label)) in options.iter().enumerate() {
            let on = on_at(v);
            let ink = p.bg;
            let mark = canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    if on && several {
                        paint::check(b, ink, window)
                    }
                },
            )
            .size_full();
            let square = div()
                .flex_none()
                .size(px(16.0 * s))
                .map(|d| {
                    if several {
                        d.rounded(px(4.0 * s))
                    } else {
                        d.rounded_full()
                    }
                })
                .map(|d| match (on, several) {
                    (true, true) => d.bg(self.t.tint),
                    // Picked: the agent's colour, with a dot of the page in it.
                    (true, false) => d.border(px(5.0 * s)).border_color(self.t.tint).bg(p.bg),
                    _ => d.border_1().border_color(p.line_strong).bg(p.bg),
                })
                .child(mark);
            let row = div()
                .id(ElementId::Name(
                    format!("{}-{}-c{i}", self.key, n.id).into(),
                ))
                .flex()
                .items_start()
                .gap(px(10.0 * s))
                // Its mark on the first line of its words, which wrap under themselves.
                .child(first_line(square.into_any_element()))
                .child(div().flex_1().min_w_0().child(label.clone()));
            let row = if n.disabled {
                row.cursor_default()
            } else {
                // The picks, as the options have them, in their order.
                let next: Value = if several {
                    Value::Array(
                        options
                            .iter()
                            .enumerate()
                            .filter(|(k, (o, _))| if *k == i { !on } else { on_at(o) })
                            .map(|(k, _)| values.get(k).cloned().unwrap_or(Value::Null))
                            .collect(),
                    )
                } else {
                    values.get(i).cloned().unwrap_or(Value::Null)
                };
                let (ui, id, heard, kept) =
                    (self.ui.clone(), n.id.clone(), n.on.clone(), n.keep.clone());
                row.cursor_pointer().on_click(move |_, _, cx| {
                    Draw::set_value(&ui, &id, next.clone(), cx);
                    let words = match &next {
                        Value::Array(a) => {
                            a.iter().map(logic::plain).collect::<Vec<_>>().join("\n")
                        }
                        other => logic::plain(other),
                    };
                    if let Some(h) = &heard {
                        Draw::sent(&ui, &id, words, cx);
                        Draw::tell(&ui, &id, h, next.clone(), cx);
                    } else if let Some(name) = &kept {
                        Draw::sent(&ui, &id, words, cx);
                        Draw::keep(&ui, name, next.clone(), cx);
                    }
                })
            };
            col = col.child(row);
        }
        col
    }

    #[inline(never)]
    fn toggle(&self, n: &Node, l: Box<Look>, cx: &mut App) -> AnyElement {
        let Kind::Toggle { value, runs, .. } = &n.kind else {
            return div().into_any_element();
        };
        let d = self.start(&l);
        let d = self.toggle_body(d, n, *value, runs, &l.base, &l.inner, cx);
        self.done(d, n, l)
    }

    #[inline(never)]
    fn tabs(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        let Kind::Tabs { titles, picked } = &n.kind else {
            return div().into_any_element();
        };
        let now = self
            .ui
            .read(cx)
            .picked
            .get(&n.id)
            .copied()
            .unwrap_or(*picked);
        let shown = n.c.get(now).map(|k| self.node(k, &l.inner, window, cx));
        let d = self.start(&l);
        let d = self.tabs_body(d, n, titles, now, shown);
        self.done(d, n, l)
    }

    #[inline(never)]
    fn details(&self, n: &Node, l: Box<Look>, window: &mut Window, cx: &mut App) -> AnyElement {
        let Kind::Details { open, summary } = &n.kind else {
            return div().into_any_element();
        };
        let now = self.ui.read(cx).open.get(&n.id).copied().unwrap_or(*open);
        let kids = if now {
            self.children(&n.c, &l.inner, window, cx)
        } else {
            Vec::new()
        };
        let d = self.start(&l);
        let d = self.details_body(d, n, now, summary, &l.base, &l.inner, kids);
        self.done(d, n, l)
    }

    #[inline(never)]
    fn chart(&self, n: &Node, l: Box<Look>, cx: &mut App) -> AnyElement {
        let Kind::Chart(ch) = &n.kind else {
            return div().into_any_element();
        };
        let d = self.start(&l);
        let d = self.chart_body(d, n, ch.clone(), &l.base, cx);
        self.done(d, n, l)
    }

    #[inline(never)]
    fn code(&self, n: &Node, l: Box<Look>) -> AnyElement {
        let Kind::Code { text } = &n.kind else {
            return div().into_any_element();
        };
        let base = &l.base;
        // A command or a key to copy: selectable, as a text's words are.
        let words = if l.inner.pressed {
            text.clone().into_any_element()
        } else {
            super::words::Words::new(
                ElementId::Name(format!("{}-w-{}", self.key, n.id).into()),
                text.clone(),
                Vec::new(),
                Vec::new(),
                self.selection(),
            )
            .into_any_element()
        };
        let d = self
            .start(&l)
            .font_family(crate::prefs::mono_font())
            .text_size(px(12.5 * self.scale))
            .when(base.bg.is_none(), |d| d.bg(self.t.p.raised))
            .when(base.p.is_none(), |d| d.p(px(12.0)))
            .when(base.r.is_none(), |d| d.rounded(px(8.0)))
            .child(words);
        let id = n.id.clone();
        let d = d.debug_selector(move || format!("weft-text-{id}"));
        self.done(d, n, l)
    }

    /// The colour a selection of a view's words is painted in, as the app paints a
    /// message's, in the view's theme.
    fn selection(&self) -> Hsla {
        Hsla {
            a: 0.18,
            ..self.t.p.ink
        }
    }

    /// A text node's runs, as one paragraph, its links opening, selectable when `select`
    /// says (`words::Words`). As CSS has it, it's never narrower than its widest word,
    /// and in a row it shrinks to that and wraps.
    #[inline(never)]
    fn text(&self, n: &Node, runs: &[Run], base: &Style, ctx: &Ctx, select: bool) -> AnyElement {
        let mut text = String::new();
        let mut highlights: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
        let mut links: Vec<(Range<usize>, String)> = Vec::new();
        for r in runs {
            let start = text.len();
            text.push_str(&cased(&r.text, base.case.as_deref()));
            let range = start..text.len();
            let mut h = HighlightStyle::default();
            let mut any = false;
            if let Some(w) = r.bold {
                h.font_weight = Some(FontWeight(w));
                any = true;
            }
            if r.italic {
                h.font_style = Some(FontStyle::Italic);
                any = true;
            }
            if r.underline || r.href.is_some() {
                h.underline = Some(UnderlineStyle {
                    thickness: px(1.0),
                    color: None,
                    wavy: false,
                });
                any = true;
            }
            if r.strike {
                h.strikethrough = Some(StrikethroughStyle {
                    thickness: px(1.0),
                    color: None,
                });
                any = true;
            }
            if let Some(c) = &r.fg {
                h.color = Some(self.t.color(c, ctx.fg));
                any = true;
            } else if r.href.is_some() {
                h.color = Some(self.t.tint);
                any = true;
            }
            if let Some(c) = &r.bg {
                h.background_color = Some(self.t.color(c, ctx.fg));
                any = true;
            } else if r.code {
                h.background_color = Some(self.t.p.raised_2);
                any = true;
            } else if r.mark {
                h.background_color = Some(Hsla {
                    a: 0.35,
                    ..self.t.p.warn
                });
                any = true;
            }
            if any && !range.is_empty() {
                highlights.push((range.clone(), h));
            }
            if let Some(href) = &r.href {
                links.push((range, href.clone()));
            }
        }
        if select {
            return super::words::Words::new(
                ElementId::Name(format!("{}-w-{}", self.key, n.id).into()),
                text,
                highlights,
                links,
                self.selection(),
            )
            .into_any_element();
        }
        let styled = StyledText::new(text)
            .with_highlights(highlights)
            .least_a_word();
        if links.is_empty() {
            return styled.into_any_element();
        }
        let (ranges, hrefs): (Vec<Range<usize>>, Vec<String>) = links.into_iter().unzip();
        InteractiveText::new(
            ElementId::Name(format!("{}-t-{}", self.key, n.id).into()),
            styled,
        )
        .on_click(ranges, move |i, _, cx| {
            if let Some(h) = hrefs.get(i) {
                cx.open_url(h);
            }
        })
        .into_any_element()
    }

    /// A field's input, made the first time it's drawn and kept while it's on screen.
    fn input(
        &self,
        id: &str,
        kind: &str,
        value: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<InputState> {
        if let Some(AnyInputState::Input(s)) = self.ui.read(cx).inputs.get(id) {
            return s.clone();
        }
        let hint = if !placeholder.is_empty() {
            placeholder.to_string()
        } else {
            match kind {
                "date" => "YYYY-MM-DD".to_string(),
                "time" => "HH:MM".to_string(),
                _ => String::new(),
            }
        };
        let (value, masked) = (value.to_string(), kind == "password");
        let state = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(hint)
                .masked(masked)
                .default_value(value)
        });
        let (weak, key) = (self.ui.downgrade(), id.to_string());
        let sub = cx.subscribe(&state, move |state, e: &InputEvent, cx| {
            Draw::heard(&weak, &key, state.into(), e, cx)
        });
        let id = id.to_string();
        self.ui.update(cx, |u, _| {
            u.inputs.insert(id, state.clone().into());
            u.subs.push(sub);
        });
        state
    }

    fn area(
        &self,
        id: &str,
        value: &str,
        placeholder: &str,
        rows: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<TextareaState> {
        if let Some(AnyInputState::Textarea(s)) = self.ui.read(cx).inputs.get(id) {
            return s.clone();
        }
        let state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(rows, rows.max(10))
                .placeholder(placeholder.to_string())
                .default_value(value.to_string())
        });
        let (weak, key) = (self.ui.downgrade(), id.to_string());
        let sub = cx.subscribe(&state, move |state, e: &InputEvent, cx| {
            Draw::heard(&weak, &key, state.into(), e, cx)
        });
        self.ui.update(cx, |u, _| {
            u.inputs.insert(id.to_string(), state.clone().into());
            u.subs.push(sub);
        });
        state
    }

    /// A field as its tree says now: the handler its logic hears it by, and a value the
    /// instance changed, unless the person is in the field or it's older than what the
    /// field sent.
    #[inline(never)]
    fn input_follows(
        &self,
        n: &Node,
        kind: &str,
        value: &str,
        state: &AnyInputState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.hears(n, kind, cx);
        let focused = state.focus_handle(cx).is_focused(window);
        if self.follow(&n.id, value, focused, cx) == Follow::Take
            && state.value(cx).as_ref() != value
        {
            let v = value.to_string();
            match state {
                AnyInputState::Input(s) => s.update(cx, |s, cx| s.set_value(v, window, cx)),
                AnyInputState::Textarea(s) => s.update(cx, |s, cx| s.set_value(v, window, cx)),
                _ => {}
            }
        }
    }

    /// Where a field's value goes, as its tree says now: the handler its logic hears
    /// it by, the name the view keeps it by, or the filter it picks.
    fn hears(&self, n: &Node, kind: &str, cx: &mut App) {
        let heard = n.on.clone().map(|h| (h, kind.to_string()));
        let kept = n.keep.clone().map(|k| (k, kind.to_string()));
        let (id, filter) = (n.id.clone(), n.filter.clone());
        self.ui.update(cx, |u, _| {
            match heard {
                Some(h) => u.handlers.insert(id.clone(), h),
                None => u.handlers.remove(&id),
            };
            match kept {
                Some(k) => u.keeps.insert(id.clone(), k),
                None => u.keeps.remove(&id),
            };
            match filter {
                Some(k) => u.filters.insert(id, k),
                None => u.filters.remove(&id),
            };
        });
    }

    /// A range: the app's own slider, as settings has it, a track with a knob. A press
    /// on it, and a drag from there anywhere in the window, sets it at its steps, and
    /// its logic hears it as it hears typing. Locked, it shows where it was sent, and
    /// takes no press.
    #[inline(never)]
    fn range_node(
        &self,
        n: &Node,
        l: Box<Look>,
        value: &str,
        range: logic::Range,
        cx: &mut App,
    ) -> AnyElement {
        let p = self.t.p;
        let s = self.scale;
        let knob = 14.0 * s;
        let locked = n.disabled;
        let sliding = !locked && self.ui.read(cx).sliding.as_deref() == Some(n.id.as_str());
        let now = if locked {
            Value::String(value.to_string())
        } else {
            self.hears(n, "range", cx);
            self.follow(&n.id, value, sliding, cx);
            self.value_of(&n.id, Value::String(value.to_string()), cx)
        };
        let at = logic::range_place(now.as_str().unwrap_or_default(), range);
        let rail = self
            .ui
            .read(cx)
            .rails
            .get(&n.id)
            .cloned()
            .unwrap_or_default();
        let id = n.id.clone();
        self.ui.update(cx, |u, _| {
            u.rails.entry(id).or_insert_with(|| rail.clone());
        });
        let (measured, ui, id, held) = (rail.clone(), self.ui.clone(), n.id.clone(), rail.clone());
        // While its knob is held, the pointer moves it anywhere in the window.
        let follower = canvas(
            move |b, _, _| measured.set(b),
            move |_, _, window, _| {
                if !sliding {
                    return;
                }
                let (up, moved) = (ui.clone(), ui.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    if e.dragging() {
                        Draw::slide(&moved, &id, e.position.x, &held, range, knob, cx);
                    } else {
                        Draw::stop_sliding(&moved, cx);
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        Draw::stop_sliding(&up, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0();
        let bar = |d: Div| {
            d.absolute()
                .top(px(7.0 * s))
                .h(px(4.0 * s))
                .rounded(px(2.0 * s))
        };
        let (ui, id) = (self.ui.clone(), n.id.clone());
        let d = self
            .start(&l)
            // As wide as it's let be: all its column, or the room its row leaves.
            .when(l.base.w.is_none() && l.base.grow.is_none(), |d| d.w_full())
            .relative()
            .h(px(18.0 * s))
            .when(!locked, |d| d.cursor_pointer())
            .child(follower)
            // The track and its fill run between the knob's middles at either end.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(knob / 2.0))
                    .right(px(knob / 2.0))
                    .child(bar(div()).left_0().right_0().bg(p.line_strong))
                    .child(bar(div()).left_0().w(relative(at)).bg(if locked {
                        p.ink_3
                    } else {
                        p.ink
                    })),
            )
            .child(
                div()
                    .absolute()
                    .top(px(2.0 * s))
                    .left_0()
                    .right(px(knob))
                    .h(px(knob))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left(relative(at))
                            .size(px(knob))
                            .rounded_full()
                            .border_1()
                            .border_color(p.line_strong)
                            .bg(if p.dark { p.ink } else { p.bg })
                            .shadow_sm(),
                    ),
            )
            .when(!locked, |d| {
                d.on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    ui.update(cx, |u, _| u.sliding = Some(id.clone()));
                    Draw::slide(&ui, &id, e.position.x, &rail, range, knob, cx);
                })
            });
        self.done(d, n, l)
    }

    /// A range's knob, moved to the pointer at `x`: it holds the step there, and its
    /// logic hears it, paced, or its filter picks it.
    fn slide(
        ui: &Entity<Ui>,
        id: &str,
        x: Pixels,
        rail: &std::cell::Cell<Bounds<Pixels>>,
        range: logic::Range,
        knob: f32,
        cx: &mut App,
    ) {
        let b = rail.get();
        let room = (b.size.width.f() - knob).max(1.0);
        let words = logic::range_at((x.f() - b.origin.x.f() - knob / 2.0) / room, range);
        let (value, every) = {
            let u = ui.read(cx);
            let shown = u
                .values
                .get(id)
                .and_then(Value::as_str)
                .or(u.seen.get(id).map(String::as_str));
            if shown == Some(words.as_str()) {
                return;
            }
            let heard = u.handlers.contains_key(id) || u.keeps.contains_key(id);
            match (heard, u.filters.contains_key(id)) {
                (true, _) => (logic::typed("range", &words), logic::EVERY),
                (false, true) => (Some(Value::String(words.clone())), picks::EVERY),
                (false, false) => (None, logic::EVERY),
            }
        };
        Self::set_value(ui, id, Value::String(words), cx);
        if let Some(v) = value {
            Self::paced(ui, id, v, every, cx);
        }
    }

    fn stop_sliding(ui: &Entity<Ui>, cx: &mut App) {
        ui.update(cx, |u, cx| {
            if u.sliding.take().is_some() {
                cx.notify();
            }
        });
    }

    /// Whether field `id` takes `tree`, its value in the tree now, and what it took.
    fn follow(&self, id: &str, tree: &str, focused: bool, cx: &mut App) -> Follow {
        let f = {
            let u = self.ui.read(cx);
            logic::follow(
                u.seen.get(id).map(String::as_str),
                tree,
                focused,
                u.sent.get(id),
                Instant::now(),
            )
        };
        match f {
            Follow::Take => {
                let (id, tree) = (id.to_string(), tree.to_string());
                self.ui.update(cx, |u, _| {
                    if u.sent.get(&id).is_some_and(|(v, _)| *v == tree) {
                        u.sent.remove(&id);
                    }
                    u.values.remove(&id);
                    u.seen.insert(id, tree);
                });
            }
            // Out of the field, an older value waits for the one sent to come back; if
            // it doesn't, the tree's shows once the wait is over.
            Follow::Hold if !focused => Self::recheck(&self.ui, cx),
            _ => {}
        }
        f
    }

    /// Draws the view again once a value sent has had time to come back.
    fn recheck(ui: &Entity<Ui>, cx: &mut App) {
        if ui.read(cx).rechecking {
            return;
        }
        ui.update(cx, |u, _| u.rechecking = true);
        let weak = ui.downgrade();
        cx.spawn(async move |cx| {
            cx.background_executor().timer(logic::ECHO).await;
            cx.update(|cx| {
                if let Some(ui) = weak.upgrade() {
                    ui.update(cx, |u, cx| {
                        u.rechecking = false;
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    /// What a text field does: typed, its logic hears it, at most every
    /// `logic::EVERY` and the last value always, or, for a search field that filters,
    /// the view's data is filtered by it, at most every `picks::EVERY`; left, a value
    /// held from the tree shows.
    fn heard(ui: &WeakEntity<Ui>, id: &str, state: AnyInputState, e: &InputEvent, cx: &mut App) {
        let Some(ui) = ui.upgrade() else {
            return;
        };
        // A date's words: read once the person leaves them or presses Enter.
        if let Some(node) = id.strip_suffix("/words") {
            match e {
                InputEvent::Change => Self::field_changed(&ui, node, cx),
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    Self::typed_date(&ui, node, state.value(cx).to_string(), cx)
                }
                _ => {}
            }
            return;
        }
        match e {
            InputEvent::Change => Self::field_changed(&ui, id, cx),
            InputEvent::Blur => {
                // A table's cell left: its change goes.
                if ui.read(cx).cell.as_deref() == Some(id) {
                    Self::close_cell(&ui, id, true, None, cx);
                }
                ui.update(cx, |_, cx| cx.notify());
                return;
            }
            _ => return,
        }
        let text = state.value(cx).to_string();
        let (value, every) = {
            let u = ui.read(cx);
            let kind = u.handlers.get(id).or(u.keeps.get(id)).map(|h| h.1.clone());
            match (kind, u.filters.contains_key(id)) {
                (Some(kind), _) => (logic::typed(&kind, &text), logic::EVERY),
                (None, true) => (Some(Value::String(text)), picks::EVERY),
                (None, false) => return,
            }
        };
        if let Some(value) = value {
            Self::paced(&ui, id, value, every, cx);
        }
    }

    /// A field's value, sent at most every `every` and the last always, and kept
    /// against older ones coming back.
    fn paced(ui: &Entity<Ui>, id: &str, value: Value, every: Duration, cx: &mut App) {
        let now = Instant::now();
        let push = ui.update(cx, |u, _| {
            u.sent.insert(id.to_string(), (logic::plain(&value), now));
            u.throttles
                .entry(id.to_string())
                .or_insert_with(|| Throttle::every(every))
                .push(value, now)
        });
        match push {
            Push::Send(v) => Self::deliver(ui, id, v, cx),
            Push::Wait(after) => {
                let (weak, id) = (ui.downgrade(), id.to_string());
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(after).await;
                    cx.update(|cx| {
                        let Some(ui) = weak.upgrade() else {
                            return;
                        };
                        let v = ui.update(cx, |u, _| {
                            u.throttles.get_mut(&id).and_then(|t| t.due(Instant::now()))
                        });
                        if let Some(v) = v {
                            Self::deliver(&ui, &id, v, cx);
                        }
                    });
                })
                .detach();
            }
            Push::Held => {}
        }
    }

    /// A text field's value, gone where the tree drawn last says: to its logic's
    /// handler, to the instance to keep, or as its filter's pick.
    fn deliver(ui: &Entity<Ui>, id: &str, v: Value, cx: &mut App) {
        let (handler, kept, filter, act) = {
            let u = ui.read(cx);
            (
                u.handlers.get(id).map(|h| h.0.clone()),
                u.keeps.get(id).map(|k| k.0.clone()),
                u.filters.get(id).cloned(),
                u.act.clone(),
            )
        };
        if let Some(h) = handler {
            Self::tell(ui, id, &h, v, cx);
        } else if let (Some(name), Some(act)) = (kept, act.clone()) {
            act(Act::keep(&name, v), cx);
        } else if let (Some(key), Some(act)) = (filter, act) {
            act(Act::filter(&key, v), cx);
        }
    }

    /// Tells the view's logic `handler` heard `value` from `node`.
    fn tell(ui: &Entity<Ui>, node: &str, handler: &str, value: Value, cx: &mut App) {
        if let Some(act) = ui.read(cx).act.clone() {
            act(Act::event(node, handler, value), cx);
        }
    }

    /// A node's pointer handlers (docs/weft-ir.md, "Input"): a press on it, held, sends
    /// its moves and its letting go wherever the pointer goes; the pointer moving over
    /// it unpressed, its hover; a wheel turned on it, its wheel, and the chat doesn't
    /// scroll.
    fn pointed(
        &self,
        s: Stateful<Div>,
        n: &Node,
        ptr: Arc<Ptr>,
        spot: Rc<std::cell::Cell<Bounds<Pixels>>>,
    ) -> Stateful<Div> {
        let mut s = s;
        let place = self.place(n);
        if ptr.holds() {
            let (ui, id, ptr, spot) = (self.ui.clone(), n.id.clone(), ptr.clone(), spot.clone());
            // A press or a burst of its own still clicks.
            let own = n.press.is_none() && n.burst.is_none();
            s = s.on_mouse_down(MouseButton::Left, move |e, _, cx| {
                if own {
                    cx.stop_propagation();
                }
                if ptr.moved.is_some() || ptr.up.is_some() {
                    ui.update(cx, |u, cx| {
                        u.drag = Some(id.clone());
                        cx.notify();
                    });
                }
                if let Some(h) = &ptr.down {
                    let v = input::pointer(place.at(e.position, &spot), true, mods(&e.modifiers));
                    Draw::now(&ui, &id, h, v, cx);
                }
            });
        }
        if let Some(h) = ptr.hover.clone() {
            let (ui, id, spot) = (self.ui.clone(), n.id.clone(), spot.clone());
            s = s.on_mouse_move(move |e, _, cx| {
                if e.dragging() || ui.read(cx).drag.is_some() {
                    return;
                }
                let v = input::pointer(place.at(e.position, &spot), false, mods(&e.modifiers));
                Draw::soon(&ui, &id, &h, v, false, cx);
            });
        }
        if let Some(h) = ptr.wheel.clone() {
            let (ui, id) = (self.ui.clone(), n.id.clone());
            s = s.on_scroll(move |e: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                // Turned towards the person is more than 0, as the web's.
                let d = e.delta.pixel_delta(px(input::LINE));
                let at = place.at(e.position, &spot);
                let v = input::wheel(at, (-d.x.f(), -d.y.f()), mods(&e.modifiers));
                Draw::soon(&ui, &id, &h, v, true, cx);
            });
        }
        s
    }

    /// What measures a node with pointer handlers, and, while a press on it is held,
    /// takes the pointer's moves and its letting go anywhere in the window, and keeps
    /// the chat from scrolling under it.
    fn spotted(
        &self,
        n: &Node,
        ptr: Arc<Ptr>,
        spot: Rc<std::cell::Cell<Bounds<Pixels>>>,
    ) -> impl IntoElement {
        let (measured, ui, id) = (spot.clone(), self.ui.clone(), n.id.clone());
        let place = self.place(n);
        canvas(
            move |b, _, _| measured.set(b),
            move |_, _, window, cx| {
                if ui.read(cx).drag.as_deref() != Some(id.as_str()) {
                    return;
                }
                let (up_ui, up_id, up_ptr, up_spot) =
                    (ui.clone(), id.clone(), ptr.clone(), spot.clone());
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let held = e.dragging();
                    let v = input::pointer(place.at(e.position, &spot), held, mods(&e.modifiers));
                    if !held {
                        // Let go outside the window.
                        Draw::let_go(&ui, &id, ptr.up.as_deref(), v, cx);
                    } else if let Some(h) = &ptr.moved {
                        Draw::soon(&ui, &id, h, v, false, cx);
                    }
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                        return;
                    }
                    let at = place.at(e.position, &up_spot);
                    let v = input::pointer(at, false, mods(&e.modifiers));
                    Draw::let_go(&up_ui, &up_id, up_ptr.up.as_deref(), v, cx);
                });
                window.on_mouse_event(|_: &ScrollEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        cx.stop_propagation();
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    /// Where the pointer is on node `n`, through its zoom when it has one.
    fn place(&self, n: &Node) -> Place {
        let z = self.zooms.borrow().get(&n.id).map(|c| c.get());
        Place::of(n, self.scale, z)
    }

    /// Node `n`'s zoom, kept while it's drawn and started again when its least or
    /// most scale changes, or none when it doesn't zoom.
    fn zoom_of(&self, n: &Node, cx: &mut App) -> Option<Rc<Cell<zoom::Zoom>>> {
        let z = n.zoom.as_ref()?;
        let fresh = zoom::Zoom::new(z.min, z.max);
        let id = n.id.clone();
        let cell = self.ui.update(cx, |u, _| {
            let c = u
                .zooms
                .entry(id.clone())
                .or_insert_with(|| Rc::new(Cell::new(fresh)))
                .clone();
            let had = c.get();
            if had.min != fresh.min || had.max != fresh.max {
                c.set(fresh);
            }
            c
        });
        self.zooms.borrow_mut().insert(id, cell.clone());
        Some(cell)
    }

    /// `content`, zoomed and panned by the person in the app alone (docs/weft-ir.md,
    /// "Zoom"): Ctrl or ⌘ with the wheel, or a pinch on a trackpad, zooms about the
    /// pointer; a double press zooms in, then back; a drag pans while it's zoomed in,
    /// unless its logic hears the pointer's drags, and the wheel pans then too. `vb` is
    /// a drawing's space, fitted in its box unless `fill`; a picture has none. Its
    /// logic's `onZoom` hears the part on show, at most once a frame.
    fn zoom_frame(
        &self,
        n: &Node,
        cell: Rc<Cell<zoom::Zoom>>,
        vb: Option<([f32; 4], bool)>,
        content: impl IntoElement,
    ) -> Stateful<Div> {
        let measured: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let fitted = vb.and_then(|(v, fill)| (!fill).then_some(v));
        let whole = vb.map_or([0.0, 0.0, 1.0, 1.0], |(v, _)| v);
        let heard = n.zoom.as_ref().and_then(|z| z.on.clone());
        let drags = n.ptr.as_ref().is_some_and(|p| p.holds());
        let frac = move |b: Bounds<Pixels>, at: Point<Pixels>| {
            zoom::fraction(
                (at.x.f(), at.y.f()),
                (b.origin.x.f(), b.origin.y.f()),
                (b.size.width.f(), b.size.height.f()),
                fitted,
            )
        };
        // The box's size a fraction of the whole takes, for a drag's pixels.
        let span = move |b: Bounds<Pixels>| -> (f32, f32) {
            let (w, h) = (b.size.width.f().max(1.0), b.size.height.f().max(1.0));
            match fitted {
                Some([_, _, vw, vh]) => {
                    let k = (w / vw.max(1e-6)).min(h / vh.max(1e-6)).max(1e-6);
                    (vw * k, vh * k)
                }
                None => (w, h),
            }
        };
        // A new zoom: shown, and heard by its logic.
        let set = {
            let (ui, id, cell, heard) =
                (self.ui.clone(), n.id.clone(), cell.clone(), heard.clone());
            Rc::new(move |z: zoom::Zoom, cx: &mut App| {
                if z == cell.get() {
                    return;
                }
                cell.set(z);
                ui.update(cx, |_, cx| cx.notify());
                if let Some(h) = &heard {
                    Draw::soon(&ui, &id, h, zoom::heard(z.shown(whole)), false, cx);
                }
            })
        };
        let (m1, c1, s1) = (measured.clone(), cell.clone(), set.clone());
        let (m2, c2, s2, ui2, id2) = (
            measured.clone(),
            cell.clone(),
            set.clone(),
            self.ui.clone(),
            n.id.clone(),
        );
        let (m3, c3, s3, ui3, id3) = (
            measured.clone(),
            cell.clone(),
            set.clone(),
            self.ui.clone(),
            n.id.clone(),
        );
        div()
            .id(ElementId::Name(
                format!("{}-{}-zoom", self.key, n.id).into(),
            ))
            .relative()
            .size_full()
            .overflow_hidden()
            .child(content)
            .child(
                canvas(
                    {
                        let m = m3.clone();
                        move |b, _, _| m.set(b)
                    },
                    move |_, _, window, cx| {
                        // While a drag pans it, its moves and its letting go anywhere
                        // in the window are the pan's.
                        if !ui3
                            .read(cx)
                            .panning
                            .as_ref()
                            .is_some_and(|(at, _)| *at == id3)
                        {
                            return;
                        }
                        let (ui, cell, set, b) = (ui3.clone(), c3.clone(), s3.clone(), m3.clone());
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                            if phase != DispatchPhase::Capture {
                                return;
                            }
                            if !e.dragging() {
                                ui.update(cx, |u, _| u.panning = None);
                                return;
                            }
                            let was = ui.update(cx, |u, _| {
                                let was = u.panning.as_ref().map(|(_, p)| *p);
                                if let Some((_, p)) = u.panning.as_mut() {
                                    *p = e.position;
                                }
                                was
                            });
                            if let Some(was) = was {
                                let (w, h) = span(b.get());
                                let d = (
                                    (e.position.x - was.x).f() / w,
                                    (e.position.y - was.y).f() / h,
                                );
                                set(cell.get().pan(d), cx);
                            }
                        });
                        let ui = ui3.clone();
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                                ui.update(cx, |u, _| u.panning = None);
                            }
                        });
                    },
                )
                .absolute()
                .inset_0(),
            )
            .on_scroll(move |e: &ScrollEvent, _, cx| {
                let d = e.delta.pixel_delta(px(input::LINE));
                let z = c1.get();
                let b = m1.get();
                if e.modifiers.control || e.modifiers.platform {
                    cx.stop_propagation();
                    s1(
                        z.about(frac(b, e.position), zoom::Zoom::wheel_factor(-d.y.f())),
                        cx,
                    );
                } else if z.zoomed() {
                    cx.stop_propagation();
                    let (w, h) = span(b);
                    s1(z.pan((d.x.f() / w, d.y.f() / h)), cx);
                }
            })
            .on_mouse_down(MouseButton::Left, move |e, _, cx| {
                let z = c2.get();
                let b = m2.get();
                if e.click_count == 2 {
                    cx.stop_propagation();
                    s2(z.double(frac(b, e.position)), cx);
                } else if z.zoomed() && !drags {
                    cx.stop_propagation();
                    let id = id2.clone();
                    ui2.update(cx, |u, cx| {
                        u.panning = Some((id, e.position));
                        cx.notify();
                    });
                }
            })
    }

    /// A move, hover or wheel for `handler`: sent at most once a frame, the newest
    /// kept, a wheel's turns added up.
    fn soon(ui: &Entity<Ui>, node: &str, handler: &str, value: Value, add: bool, cx: &mut App) {
        let now = Instant::now();
        let push = ui.update(cx, |u, _| {
            let (from, t) = u
                .pacers
                .entry(handler.to_string())
                .or_insert_with(|| (node.to_string(), Throttle::every(input::FRAME)));
            node.clone_into(from);
            let v = if add {
                input::add_turns(t.held(), value)
            } else {
                value
            };
            t.push(v, now)
        });
        match push {
            Push::Send(v) => Self::tell(ui, node, handler, v, cx),
            Push::Wait(after) => {
                let (weak, handler) = (ui.downgrade(), handler.to_string());
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(after).await;
                    cx.update(|cx| {
                        let Some(ui) = weak.upgrade() else {
                            return;
                        };
                        let due = ui.update(cx, |u, _| {
                            let (node, t) = u.pacers.get_mut(&handler)?;
                            Some((node.clone(), t.due(Instant::now())?))
                        });
                        if let Some((node, v)) = due {
                            Self::tell(&ui, &node, &handler, v, cx);
                        }
                    });
                })
                .detach();
            }
            Push::Held => {}
        }
    }

    /// What goes at once, a press, a letting go or a key, after the moves before it.
    fn now(ui: &Entity<Ui>, node: &str, handler: &str, value: Value, cx: &mut App) {
        Self::flush(ui, cx);
        Self::tell(ui, node, handler, value, cx);
    }

    /// The moves, hovers and wheels waiting, sent now.
    fn flush(ui: &Entity<Ui>, cx: &mut App) {
        let at = Instant::now();
        let waiting: Vec<(String, String, Value)> = ui.update(cx, |u, _| {
            u.pacers
                .iter_mut()
                .filter(|(_, (_, t))| t.held().is_some())
                .filter_map(|(h, (node, t))| Some((node.clone(), h.clone(), t.due(at)?)))
                .collect()
        });
        for (node, h, v) in waiting {
            Self::tell(ui, &node, &h, v, cx);
        }
    }

    /// The pointer left a node with a hover handler: it hears null, after the last
    /// place it was, unless a press is held.
    fn left(ui: &Entity<Ui>, id: &str, handler: &str, cx: &mut App) {
        if ui.read(cx).drag.is_some() {
            return;
        }
        Self::now(ui, id, handler, Value::Null, cx);
    }

    /// A held press let go: its logic hears where, after the moves before it.
    fn let_go(ui: &Entity<Ui>, id: &str, up: Option<&str>, value: Value, cx: &mut App) {
        let held = ui.update(cx, |u, cx| {
            let held = u.drag.as_deref() == Some(id);
            if held {
                u.drag = None;
                cx.notify();
            }
            held
        });
        match (held, up) {
            (true, Some(h)) => Self::now(ui, id, h, value, cx),
            (true, None) => Self::flush(ui, cx),
            _ => {}
        }
    }

    /// A press's burst: the particles node `target` throws its burst now.
    fn burst(ui: &Entity<Ui>, target: &str, cx: &mut App) {
        ui.update(cx, |u, cx| {
            u.fx.entry(target.to_string())
                .or_insert_with(|| (System::new(target), None))
                .0
                .due = true;
            cx.notify();
        });
    }

    /// Has the instance keep the field `name` of a view with `keep` as `value`.
    fn keep(ui: &Entity<Ui>, name: &str, value: Value, cx: &mut App) {
        if let Some(act) = ui.read(cx).act.clone() {
            act(Act::keep(name, value), cx);
        }
    }

    /// A field's value sent its logic, kept against older ones coming back.
    fn sent(ui: &Entity<Ui>, id: &str, v: String, cx: &mut App) {
        let id = id.to_string();
        ui.update(cx, |u, _| {
            u.sent.insert(id, (v, Instant::now()));
        });
    }

    fn text_state(&self, key: &str, text: &str, cx: &mut App) -> Entity<TextViewState> {
        let kept = self.ui.read(cx).texts.get(key).cloned();
        if let Some(s) = kept {
            s.update(cx, |s, cx| s.set_text(text, cx));
            return s.clone();
        }
        let text = text.to_string();
        let state = cx.new(|cx| TextViewState::markdown(&text, cx));
        let key = key.to_string();
        self.ui.update(cx, |u, _| {
            u.texts.insert(key, state.clone());
        });
        state
    }

    /// What a filter control shows: its pick here, when it has one.
    fn pick_of(&self, n: &Node) -> Option<String> {
        let key = n.filter.as_ref()?;
        self.picked.as_ref()?.filter(key)
    }

    fn value_of(&self, id: &str, start: Value, cx: &App) -> Value {
        self.ui.read(cx).values.get(id).cloned().unwrap_or(start)
    }

    /// The words `n` asks, while a press of it is asking first.
    fn asking_for(&self, n: &Node, cx: &App) -> Option<String> {
        match &self.ui.read(cx).asking {
            Some((id, words)) if *id == n.id => Some(words.clone()),
            _ => None,
        }
    }

    /// A press asking first, in place of the row it's in: its words, then Cancel and
    /// the action, named as the node pressed is.
    #[inline(never)]
    fn asking_row(&self, n: &Node, words: String) -> Div {
        let p = self.t.p;
        let label = words_in(n);
        let label = if label.trim().is_empty() {
            "Yes".to_string()
        } else {
            label
        };
        let act = match &n.press {
            Some(Press::Action { action, value, .. }) => {
                Some(Act::action(action, value.clone(), &n.id))
            }
            _ => None,
        };
        let (no, yes) = (self.ui.clone(), self.ui.clone());
        let on_act = self.on_act.clone();
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.0 * self.scale))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.0 * self.scale))
                    .text_color(p.ink_2)
                    .child(words),
            )
            .child(
                crate::app::card_button(p, format!("{}-{}-no", self.key, n.id), "Cancel", false)
                    .on_click(move |_, _, cx| Self::stop_asking(&no, cx)),
            )
            .child(
                crate::app::card_button(p, format!("{}-{}-yes", self.key, n.id), &label, true)
                    .on_click(move |_, _, cx| {
                        Self::stop_asking(&yes, cx);
                        if let Some(a) = act.clone() {
                            on_act(a, cx);
                        }
                    }),
            )
    }

    fn stop_asking(ui: &Entity<Ui>, cx: &mut App) {
        ui.update(cx, |u, cx| {
            u.asking = None;
            cx.notify();
        });
    }

    fn set_value(ui: &Entity<Ui>, id: &str, v: Value, cx: &mut App) {
        let id = id.to_string();
        ui.update(cx, |u, cx| {
            u.errors.remove(&id);
            u.values.insert(id, v);
            cx.notify();
        });
        hold(ui, cx);
    }

    /// What picking option `i` of select `n` does: it shows, its list closes, and its
    /// logic, the view's kept state or its filter hears the option's own value.
    fn picker(&self, n: &Node, options: &[(String, String)], values: &[Value]) -> Pick {
        let (ui, id, on_act) = (self.ui.clone(), n.id.clone(), self.on_act.clone());
        let (on, keep, filter) = (n.on.clone(), n.keep.clone(), n.filter.clone());
        let (options, values) = (options.to_vec(), values.to_vec());
        Rc::new(move |i: usize, cx: &mut App| {
            let Some((v, _)) = options.get(i) else {
                return;
            };
            Draw::set_value(&ui, &id, Value::String(v.clone()), cx);
            ui.update(cx, |u, cx| {
                u.close_menu(&id);
                cx.notify();
            });
            // Its logic hears the option's own value, a number where it's one.
            let raw = values.get(i).cloned().unwrap_or(Value::Null);
            if let Some(h) = &on {
                Draw::sent(&ui, &id, v.clone(), cx);
                Draw::tell(&ui, &id, h, raw.clone(), cx);
            } else if let Some(name) = &keep {
                Draw::sent(&ui, &id, v.clone(), cx);
                Draw::keep(&ui, name, raw.clone(), cx);
            }
            // A filter's pick filters the view's data by the option's own value.
            if let Some(k) = &filter {
                on_act(Act::filter(k, raw), cx);
            }
        })
    }

    /// Opens select `id`'s list with the keys on option `at`, closing any other open
    /// in the view, or closes it if it's open.
    fn flip_menu(ui: &Entity<Ui>, id: &str, at: usize, cx: &mut App) {
        ui.update(cx, |u, cx| {
            if !u.close_menu(id) {
                let scroll = ScrollHandle::new();
                scroll.scroll_to_item(at);
                u.menu = Some(OpenList {
                    id: id.to_string(),
                    at,
                    scroll,
                });
            }
            cx.notify();
        });
    }

    /// Puts the keys on option `at` of the open list, scrolled to where it shows.
    fn menu_to(ui: &Entity<Ui>, at: usize, cx: &mut App) {
        ui.update(cx, |u, cx| {
            if let Some(m) = u.menu.as_mut().filter(|m| m.at != at) {
                m.at = at;
                m.scroll.scroll_to_item(at);
                cx.notify();
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn select_body(
        &self,
        d: Div,
        n: &Node,
        base: &Style,
        value: &str,
        options: &[(String, String)],
        values: &[Value],
        segmented: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let p = self.t.p;
        // A filter shows its pick here, whatever the tree says.
        let picked = self.pick_of(n);
        let value = picked.as_deref().unwrap_or(value);
        self.follow(&n.id, value, false, cx);
        let locked = n.disabled;
        // Locked, it shows what was sent, as the tree has it.
        let now = if locked {
            value.to_string()
        } else {
            let now = self.value_of(&n.id, Value::String(value.to_string()), cx);
            now.as_str().unwrap_or_default().to_string()
        };
        let pick = self.picker(n, options, values);
        if segmented || options.len() <= 1 {
            // The app's own segments, as settings has them, on its track.
            let mut row = d
                .flex()
                .flex_row()
                .p(px(2.0))
                .gap(px(2.0))
                .rounded(px(crate::tokens::radius::ROW + 2.0))
                .bg(p.raised_2)
                .w_full();
            for (i, (v, label)) in options.iter().enumerate() {
                let on = *v == now;
                let seg = crate::app::segment(p, format!("{}-{}-o{i}", self.key, n.id), label, on)
                    .flex_1()
                    .justify_center();
                row = row.child(if locked {
                    seg.cursor_default().when(!on, |s| s.opacity(0.55))
                } else {
                    let pick = pick.clone();
                    seg.on_click(move |_, _, cx| pick(i, cx))
                });
            }
            return row;
        }
        let shown = options
            .iter()
            .find(|(v, _)| *v == now)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| now.clone());
        // The node's own style is the field's box, its one border and its padding, as
        // an input's is, so what's in it only fills it: the option picked, and a chevron.
        let d = d
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0 * self.scale))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(shown),
            );
        // Locked, it shows what was picked, with no list to open.
        if locked {
            return d.cursor_default();
        }
        let id = n.id.clone();
        let picked_at = options.iter().position(|(v, _)| *v == now).unwrap_or(0);
        let (focus, field) = self.select_parts(&id, window, cx);
        let open = self
            .ui
            .read(cx)
            .menu
            .as_ref()
            .filter(|m| m.id == id)
            .map(|m| (m.at, m.scroll.clone()));
        // Where the field is, its border and all, for its list to open against. The list
        // closes once the field moves, as the chat scrolls or what's around it changes,
        // as a system's closes as its page scrolls.
        let bw = base.bw.unwrap_or([0.0; 4]).map(|b| b * self.scale);
        let (at, moved_ui, moved_id) = (field.clone(), self.ui.clone(), id.clone());
        let measure = canvas(
            move |b, _, cx| {
                let now = Bounds::new(
                    point(b.origin.x - px(bw[3]), b.origin.y - px(bw[0])),
                    size(
                        b.size.width + px(bw[1] + bw[3]),
                        b.size.height + px(bw[0] + bw[2]),
                    ),
                );
                let was = at.replace(now);
                let d = was.origin - now.origin;
                if was != Bounds::default() && (d.x.abs() > px(0.5) || d.y.abs() > px(0.5)) {
                    moved_ui.update(cx, |u, cx| {
                        if u.close_menu(&moved_id) {
                            cx.notify();
                        }
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        let (ui, down_id, keys_id) = (self.ui.clone(), id.clone(), id.clone());
        let (keys_ui, keys_pick) = (self.ui.clone(), pick.clone());
        let labels: Vec<String> = options.iter().map(|(_, l)| l.to_lowercase()).collect();
        let count = options.len();
        let d = d
            .cursor_pointer()
            .track_focus(&focus)
            .debug_selector(|| format!("weft-select-{id}"))
            .focus_visible(move |s| s.border_color(p.ink_3))
            .child(
                div()
                    .flex_none()
                    .text_color(p.ink_3)
                    .child(Icon::new(gpui_kit::assets::IconName::ChevronDown).small()),
            )
            .child(measure)
            // A press on the field opens its list, or closes it, as a system's does.
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                window.focus(&focus, cx);
                Draw::flip_menu(&ui, &down_id, picked_at, cx);
            })
            .on_key_down(move |e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                if k.modifiers.control || k.modifiers.platform {
                    return;
                }
                let ui = &keys_ui;
                let open_at = ui
                    .read(cx)
                    .menu
                    .as_ref()
                    .filter(|m| m.id == keys_id)
                    .map(|m| m.at);
                let Some(at) = open_at else {
                    // Enter, Space and the arrows open it, on the option picked.
                    if matches!(k.key.as_str(), "enter" | "space" | "down" | "up") {
                        cx.stop_propagation();
                        Draw::flip_menu(ui, &keys_id, picked_at, cx);
                    }
                    return;
                };
                let last = count.saturating_sub(1);
                match k.key.as_str() {
                    "up" => Draw::menu_to(ui, at.saturating_sub(1), cx),
                    "down" => Draw::menu_to(ui, (at + 1).min(last), cx),
                    "home" | "pageup" => Draw::menu_to(ui, 0, cx),
                    "end" | "pagedown" => Draw::menu_to(ui, last, cx),
                    "enter" | "space" => keys_pick(at, cx),
                    "escape" => {
                        ui.update(cx, |u, cx| {
                            u.close_menu(&keys_id);
                            cx.notify();
                        });
                    }
                    // Tab closes it, and goes on to move the focus.
                    "tab" => {
                        ui.update(cx, |u, cx| {
                            u.close_menu(&keys_id);
                            cx.notify();
                        });
                        return;
                    }
                    // A letter goes to the next option it starts.
                    _ => {
                        let typed = k
                            .key_char
                            .as_deref()
                            .filter(|c| c.chars().count() == 1 && !c.trim().is_empty())
                            .map(str::to_lowercase);
                        let Some(c) = typed else {
                            return;
                        };
                        if let Some(i) = (1..=count)
                            .map(|d| (at + d) % count)
                            .find(|&i| labels[i].starts_with(&c))
                        {
                            Draw::menu_to(ui, i, cx);
                        }
                    }
                }
                cx.stop_propagation();
            });
        match open {
            Some((at, scroll)) => d.child(self.select_list(
                n,
                options,
                &now,
                at,
                scroll,
                field.get(),
                bw,
                pick,
                window,
            )),
            None => d,
        }
    }

    /// A select's focus, made once with what closes its list as the focus leaves it, and
    /// where its field was drawn last.
    fn select_parts(
        &self,
        id: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> (FocusHandle, Rc<std::cell::Cell<Bounds<Pixels>>>) {
        let (focus, field) = {
            let u = self.ui.read(cx);
            (u.selects.get(id).cloned(), u.fields.get(id).cloned())
        };
        if let (Some(f), Some(b)) = (focus, field) {
            return (f, b);
        }
        let focus = cx.focus_handle().tab_stop(true);
        let (ui, gone) = (self.ui.clone(), id.to_string());
        let sub = window.on_focus_out(&focus, cx, move |_, _, cx| {
            ui.update(cx, |u, cx| {
                if u.close_menu(&gone) {
                    cx.notify();
                }
            });
        });
        let field: Rc<std::cell::Cell<Bounds<Pixels>>> = Rc::default();
        let id = id.to_string();
        self.ui.update(cx, |u, _| {
            u.selects.insert(id.clone(), focus.clone());
            u.fields.insert(id, field.clone());
            u.subs.push(sub);
        });
        (focus, field)
    }

    /// A select's open list: over everything in the chat, under its field, or over it
    /// where there's more room there, and kept in the window. As the app's menus look,
    /// the option picked ticked, and the one the keys or the pointer are on lit. A
    /// press outside it closes it, and so does its field moving (`select_body`).
    #[allow(clippy::too_many_arguments)]
    fn select_list(
        &self,
        n: &Node,
        options: &[(String, String)],
        now: &str,
        at: usize,
        scroll: ScrollHandle,
        field: Bounds<Pixels>,
        bw: [f32; 4],
        pick: Pick,
        window: &Window,
    ) -> AnyElement {
        use crate::tokens::{radius, space};
        let (p, s) = (self.t.p, self.scale);
        // As tall as the room under the field or over it, whichever is more, up to
        // about nine options.
        let room = window.viewport_size().height;
        let (gap, edge) = (px(4.0), px(space::S));
        let under = room - field.bottom() - gap - edge;
        let over = field.top() - gap - edge;
        let tallest = px(320.0 * s).min(under.max(over)).max(px(96.0 * s));
        let mut rows = div()
            .id(ElementId::Name(
                format!("{}-{}-list", self.key, n.id).into(),
            ))
            .flex()
            .flex_col()
            .max_h(tallest - px(2.0 * space::XS + 2.0))
            .overflow_y_scroll()
            .track_scroll(&scroll);
        for (i, (v, label)) in options.iter().enumerate() {
            let (moved_ui, pick) = (self.ui.clone(), pick.clone());
            rows = rows.child(
                div()
                    .id(ElementId::Name(
                        format!("{}-{}-o{i}", self.key, n.id).into(),
                    ))
                    .debug_selector(|| format!("weft-option-{}-{i}", n.id))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(space::S))
                    .px(px(space::M))
                    .py(px(space::S))
                    .rounded(px(radius::ROW))
                    .cursor_pointer()
                    .when(i == at, |d| d.bg(p.active))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(label.clone()),
                    )
                    .when(v == now, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_color(p.ink_2)
                                .child(Icon::new(gpui_kit::assets::IconName::Check).xsmall()),
                        )
                    })
                    .on_mouse_move(move |_, _, cx| Draw::menu_to(&moved_ui, i, cx))
                    .on_click(move |_, _, cx| pick(i, cx)),
            );
        }
        let (out_ui, out_id) = (self.ui.clone(), n.id.clone());
        let list = div()
            .debug_selector(|| format!("weft-list-{}", n.id))
            .occlude()
            .min_w(field.size.width)
            .max_w(field.size.width.max(px(360.0 * s)))
            .p(px(space::XS))
            .flex()
            .flex_col()
            .bg(p.raised)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD))
            .shadow_lg()
            .child(rows)
            // A press outside it closes it; on its own field, the field does.
            .on_mouse_down_out(move |e: &MouseDownEvent, _, cx| {
                if field.contains(&e.position) {
                    return;
                }
                out_ui.update(cx, |u, cx| {
                    if u.close_menu(&out_id) {
                        cx.notify();
                    }
                });
            });
        // Anchored at the field's own corner, its border and all, under it, or over it
        // where it doesn't fit under and fits better over.
        let field_box = Bounds::new(point(px(0.0), px(0.0)), field.size);
        div()
            .absolute()
            .top(px(-bw[0]))
            .left(px(-bw[3]))
            .child(
                deferred(
                    anchored()
                        .position_mode(AnchoredPositionMode::Local)
                        .attach(field_box, Anchor::BottomLeft)
                        .anchor(Anchor::TopLeft)
                        .offset(point(px(0.0), gap))
                        .snap_to_window_with_margin(edge)
                        .child(list),
                )
                .with_priority(1),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn toggle_body(
        &self,
        d: Div,
        n: &Node,
        value: bool,
        runs: &[Run],
        base: &Style,
        ctx: &Ctx,
        cx: &mut App,
    ) -> Div {
        let p = self.t.p;
        self.follow(&n.id, if value { "true" } else { "false" }, false, cx);
        // Locked, it shows what was sent, as the tree has it.
        let on = if n.disabled {
            value
        } else {
            self.value_of(&n.id, Value::Bool(value), cx).as_bool() == Some(true)
        };
        let (ui, id, heard, kept) = (self.ui.clone(), n.id.clone(), n.on.clone(), n.keep.clone());
        let flip: OnFlip = Rc::new(move |cx: &mut App| {
            Draw::set_value(&ui, &id, Value::Bool(!on), cx);
            if let Some(h) = &heard {
                Draw::sent(&ui, &id, (!on).to_string(), cx);
                Draw::tell(&ui, &id, h, Value::Bool(!on), cx);
            } else if let Some(name) = &kept {
                Draw::sent(&ui, &id, (!on).to_string(), cx);
                Draw::keep(&ui, name, Value::Bool(!on), cx);
            }
        });
        // The app's own switch, as settings has it; locked, it only shows.
        let knob = crate::app::switch(p, format!("{}-{}-sw", self.key, n.id), on);
        let knob = if n.disabled {
            knob.cursor_default()
        } else {
            let flip = flip.clone();
            knob.on_click(move |_, _, cx| flip(cx))
        };
        let words = self.mark_words(n, runs, base, ctx, &flip, "sw-words");
        // Its words beside it, wrapping under themselves, the switch on their first
        // line, unless its classes line them up otherwise.
        d.flex()
            .when(base.dir.is_none(), |d| d.flex_row())
            .when(base.align.is_none(), |d| d.items_start())
            .gap(px(10.0))
            .child(first_line(knob.into_any_element()))
            .children(words)
    }

    /// A switch's or a check box's words, beside it: they wrap under themselves, and a
    /// press on them flips it as a press on it does, unless it's locked. None when it
    /// has none.
    fn mark_words(
        &self,
        n: &Node,
        runs: &[Run],
        base: &Style,
        ctx: &Ctx,
        flip: &OnFlip,
        part: &str,
    ) -> Option<AnyElement> {
        if runs.is_empty() {
            return None;
        }
        let words = div()
            .id(ElementId::Name(
                format!("{}-{}-{part}", self.key, n.id).into(),
            ))
            .flex_1()
            .min_w_0()
            .child(self.text(n, runs, base, ctx, false));
        Some(if n.disabled {
            words.into_any_element()
        } else {
            let flip = flip.clone();
            words
                .cursor_pointer()
                .on_click(move |_, _, cx| flip(cx))
                .into_any_element()
        })
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn tabs_body(
        &self,
        d: Div,
        n: &Node,
        titles: &[String],
        now: usize,
        shown: Option<AnyElement>,
    ) -> Div {
        let p = self.t.p;
        let mut bar = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .self_start()
            .max_w_full()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(12.))
            .bg(p.raised_2);
        for (i, title) in titles.iter().enumerate() {
            let (ui, id) = (self.ui.clone(), n.id.clone());
            bar = bar.child(
                crate::app::segment(p, format!("{}-{}-tab{i}", self.key, n.id), title, i == now)
                    .px(px(10.))
                    .text_size(px(13.0 * self.scale))
                    .on_click(move |_, _, cx| {
                        let id = id.clone();
                        ui.update(cx, |u, cx| {
                            u.picked.insert(id, i);
                            cx.notify();
                        });
                    }),
            );
        }
        d.flex().flex_col().child(bar).children(shown)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn details_body(
        &self,
        d: Div,
        n: &Node,
        now: bool,
        summary: &[Run],
        base: &Style,
        inner: &Ctx,
        kids: Vec<AnyElement>,
    ) -> Div {
        let p = self.t.p;
        let (ui, id) = (self.ui.clone(), n.id.clone());
        d.flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .id(ElementId::Name(format!("{}-{}-sum", self.key, n.id).into()))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .cursor_pointer()
                    .font_weight(FontWeight(500.0))
                    .child(
                        div().text_color(p.ink_3).w(px(12.0)).child(
                            gpui_kit::component::Icon::new(if now {
                                gpui_kit::assets::IconName::ChevronDown
                            } else {
                                gpui_kit::assets::IconName::ChevronRight
                            })
                            .small(),
                        ),
                    )
                    .child(self.text(n, summary, base, inner, false))
                    .on_click(move |_, _, cx| {
                        let id = id.clone();
                        ui.update(cx, |u, cx| {
                            u.open.insert(id, !now);
                            cx.notify();
                        });
                    }),
            )
            .children(kids)
    }

    /// A chart: its legend, and its plot, which shows the tip nearest the pointer.
    #[inline(never)]
    fn chart_body(
        &self,
        d: Div,
        n: &Node,
        ch: Arc<super::Chart>,
        base: &Style,
        cx: &mut App,
    ) -> Div {
        let p = self.t.p;
        let hover = self.ui.read(cx).hover.get(&n.id).copied();
        let bounds = self
            .ui
            .read(cx)
            .plots
            .get(&n.id)
            .cloned()
            .unwrap_or_else(|| Rc::new(std::cell::Cell::new(Bounds::default())));
        let id = n.id.clone();
        self.ui.update(cx, |u, _| {
            u.plots.entry(id).or_insert_with(|| bounds.clone());
        });
        let legend = |vertical: bool| {
            let mut l = div()
                .flex()
                .gap(px(if vertical { 6.0 } else { 14.0 }))
                .text_size(px(12.0 * self.scale))
                .text_color(p.ink_2);
            l = if vertical {
                l.flex_col().justify_center()
            } else {
                l.flex_row().flex_wrap()
            };
            for (name, color) in &ch.legend_items {
                l = l.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .size(px(8.0))
                                .rounded(px(2.0))
                                .bg(self.t.color(color, p.ink)),
                        )
                        .child(name.clone()),
                );
            }
            l
        };
        // A brush being dragged across it: its band, once it has moved.
        let held = self
            .ui
            .read(cx)
            .band
            .as_ref()
            .filter(|(at, _)| *at == n.id)
            .map(|(_, b)| *b);
        let band = held
            .filter(|b| b.moved && ch.brush.is_some())
            .map(|b| (b.from, b.to));
        let (painted, t, b2) = (ch.clone(), self.t, bounds.clone());
        let (cap_ui, cap_id, cap_ch, cap_b, cap_act) = (
            self.ui.clone(),
            n.id.clone(),
            ch.clone(),
            bounds.clone(),
            self.on_act.clone(),
        );
        let plot = canvas(
            move |b, _, _| {
                b2.set(b);
            },
            move |b, _, window, cx| {
                paint::chart(
                    &painted,
                    b,
                    t,
                    hover.filter(|_| band.is_none()),
                    band,
                    window,
                    cx,
                );
                // While a press on it is held, its moves and its letting go anywhere
                // in the window are its brush's.
                if held.is_none() {
                    return;
                }
                let (ui, id, ch, spot) = (
                    cap_ui.clone(),
                    cap_id.clone(),
                    cap_ch.clone(),
                    cap_b.clone(),
                );
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || !e.dragging() {
                        return;
                    }
                    let (fx, _) = chart_point(&ch, spot.get(), e.position, window);
                    ui.update(cx, |u, cx| {
                        if let Some((at, b)) = u.band.as_mut() {
                            if *at == id {
                                b.to = fx;
                                b.moved |= (e.position.x.f() - b.start).abs() > 4.0;
                                cx.notify();
                            }
                        }
                    });
                });
                let (ui, id, ch, spot, act) = (
                    cap_ui.clone(),
                    cap_id.clone(),
                    cap_ch.clone(),
                    cap_b.clone(),
                    cap_act.clone(),
                );
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                        chart_let_go(&ui, &id, &ch, spot.get(), &act, e.position, window, cx);
                    }
                });
            },
        )
        .size_full();
        // A press let go before the plot painted it held (a quick click) is let go here.
        let (up_ui, up_id, up_ch, up_spot, up_act) = (
            self.ui.clone(),
            n.id.clone(),
            ch.clone(),
            bounds.clone(),
            self.on_act.clone(),
        );
        let (ui, id, measured, hit) = (self.ui.clone(), n.id.clone(), bounds, ch.clone());
        let takes = ch.brush.is_some() || ch.pick.is_some();
        let (down_ui, down_id, down_hit, down_spot) =
            (self.ui.clone(), n.id.clone(), ch.clone(), measured.clone());
        let surface = div()
            .id(ElementId::Name(
                format!("{}-{}-plot", self.key, n.id).into(),
            ))
            .relative()
            .flex_1()
            .min_w_0()
            .min_h(px(40.0))
            .h_full()
            .child(plot)
            .when(takes, |s| {
                s.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |e, window, cx| {
                        cx.stop_propagation();
                        let (fx, _) = chart_point(&down_hit, down_spot.get(), e.position, window);
                        let id = down_id.clone();
                        down_ui.update(cx, |u, cx| {
                            u.band = Some((
                                id,
                                Band {
                                    from: fx,
                                    to: fx,
                                    start: e.position.x.f(),
                                    moved: false,
                                },
                            ));
                            cx.notify();
                        });
                    })
                    .on_mouse_up(MouseButton::Left, move |e, window, cx| {
                        chart_let_go(
                            &up_ui,
                            &up_id,
                            &up_ch,
                            up_spot.get(),
                            &up_act,
                            e.position,
                            window,
                            cx,
                        );
                    })
            })
            .on_mouse_move(move |e: &MouseMoveEvent, window, cx| {
                let (fx, fy) = chart_point(&hit, measured.get(), e.position, window);
                let tip = paint::tip_at(&hit, fx, fy);
                let id = id.clone();
                ui.update(cx, |u, cx| {
                    let had = u.hover.get(&id).copied();
                    if had != tip {
                        match tip {
                            Some(k) => u.hover.insert(id, k),
                            None => u.hover.remove(&id),
                        };
                        cx.notify();
                    }
                });
            })
            .on_hover({
                let (ui, id) = (self.ui.clone(), n.id.clone());
                move |inside: &bool, _, cx| {
                    if !*inside {
                        let id = id.clone();
                        ui.update(cx, |u, cx| {
                            if u.hover.remove(&id).is_some() {
                                cx.notify();
                            }
                        });
                    }
                }
            });
        // A pie is as wide as it is tall, its legend beside it.
        let side = match base.h {
            Some(Len::Px(h)) => h * self.scale,
            _ => 200.0 * self.scale,
        };
        let surface = if ch.kind == "pie" || ch.kind == "donut" {
            surface.map(|mut s| {
                s.style().flex_grow = Some(0.0);
                s.style().flex_shrink = Some(1.0);
                s.style().flex_basis = Some(px(side).into());
                s
            })
        } else {
            surface
        };
        let d = d.when(base.h.is_none(), |d| d.h(px(200.0 * self.scale)));
        let d = d.when(base.w.is_none(), |d| d.w_full());
        // Zoomed to a brush's range: a quiet Reset at its top right lets it go, over
        // the plot and its tip.
        let reset = match (ch.ranged, Act::chart_reset(&n.id, &ch)) {
            (true, Some(reset)) => {
                let act = self.on_act.clone();
                Some(
                    div()
                        .id(ElementId::Name(
                            format!("{}-{}-reset", self.key, n.id).into(),
                        ))
                        .absolute()
                        .top_0()
                        .right_0()
                        .h(px(24.0 * self.scale))
                        .px(px(9.0 * self.scale))
                        .flex()
                        .items_center()
                        .rounded(px(6.0 * self.scale))
                        .bg(p.raised)
                        .hover(|s| s.bg(p.raised_2))
                        .cursor_pointer()
                        .text_size(px(12.0 * self.scale))
                        .font_weight(FontWeight(500.0))
                        .text_color(p.ink_2)
                        .child("Reset")
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| act(reset.clone(), cx)),
                )
            }
            _ => None,
        };
        let d = d.when(reset.is_some(), |d| d.relative());
        let d = match ch.legend.as_str() {
            "right" if !ch.legend_items.is_empty() => d
                .flex()
                .flex_row()
                .gap(px(16.0))
                .child(surface)
                .child(legend(true)),
            "bottom" if !ch.legend_items.is_empty() => d
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(surface)
                .child(legend(false)),
            "top" if !ch.legend_items.is_empty() => d
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(legend(false))
                .child(surface),
            _ => d.flex().flex_col().child(surface),
        };
        d.children(reset)
    }

    /// The node with what the pointer does to it: hover, press and its tip.
    #[inline(never)]
    fn finish(
        &self,
        d: Div,
        n: &Node,
        base: &Style,
        states: Vec<(&'static str, Style)>,
        ctx: &Ctx,
        follow: Follows,
    ) -> AnyElement {
        let (t, scale, fg) = (self.t, self.scale, ctx.fg);
        let mut d = d;
        let mut pressed: Option<Style> = None;
        for (state, st) in states {
            match state {
                "hover" => {
                    d = d.hover(move |mut r| {
                        refine(t, &mut r, &st, fg, scale);
                        r
                    })
                }
                "group-hover" => {
                    if let Some(g) = ctx.group.clone() {
                        d = d.group_hover(g, move |mut r| {
                            refine(t, &mut r, &st, fg, scale);
                            r
                        });
                    }
                }
                _ => pressed = Some(st),
            }
        }
        // A group whose hover a node inside follows (`motion`) notes it, as a node
        // notes its own.
        let mut group_followed = None;
        if base.group == Some(true) {
            let g = SharedString::from(format!("weft-g-{}-{}", self.key, n.id));
            if self.groups.borrow().contains(&g) {
                group_followed = Some(g.clone());
            }
            d = d.group(g);
        }
        let scroll = base
            .overflow
            .as_deref()
            .filter(|o| o.starts_with("scroll"))
            .map(str::to_string);
        let input = n.ptr.is_some() || n.keys.is_some() || n.burst.is_some();
        let files = files_spec(&self.key, n, ctx.form.is_some());
        // A node that drags, a sortable's child or a box that takes a group knows where it is.
        let dragged = self.drag_spot(n);
        // A field in a view where things drag keeps its press, as typing or picking in
        // it isn't lifting what it's in.
        let field = !self.grabs.is_empty()
            && matches!(
                n.kind,
                Kind::Input { .. } | Kind::Select { .. } | Kind::Toggle { .. }
            );
        if n.press.is_none()
            && n.fx.is_none()
            && n.tip.is_none()
            && pressed.is_none()
            && scroll.is_none()
            && !follow.hover
            && !follow.press
            && !input
            && files.is_none()
            && group_followed.is_none()
            && dragged.is_none()
            && !field
        {
            return d.into_any_element();
        }
        if let Some(measure) = dragged {
            d = d.child(measure);
        }
        // A node with pointer handlers knows where it is, for where the pointer is on it.
        let spot: Rc<std::cell::Cell<Bounds<Pixels>>> = Rc::default();
        if let Some(ptr) = &n.ptr {
            d = d.child(self.spotted(n, ptr.clone(), spot.clone()));
        }
        let mut s = d.id(ElementId::Name(format!("{}-{}", self.key, n.id).into()));
        // A press on it that moves lifts it.
        s = self.grabbing(s, n);
        if field {
            s = s.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        }
        // Its own sound, as the press lands, here (`fx.sound`).
        if let (Some(sound), Some(key)) = (n.fx.clone(), self.sound.clone()) {
            s = s
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, _, _| {
                    super::audio::press(&key, &sound)
                });
        }
        let hover = n.ptr.as_ref().and_then(|p| p.hover.clone());
        if follow.hover || hover.is_some() || group_followed.is_some() {
            let (ui, id, follows) = (self.ui.clone(), n.id.clone(), follow.hover);
            s = s.on_hover(move |inside: &bool, _, cx| {
                let on = *inside;
                if follows || group_followed.is_some() {
                    let (id, group) = (id.clone(), group_followed.clone());
                    ui.update(cx, |u, cx| {
                        if follows {
                            u.hovered.insert(id, (on, Instant::now()));
                        }
                        if let Some(g) = group {
                            u.hovered.insert(g.to_string(), (on, Instant::now()));
                        }
                        cx.notify();
                    });
                }
                // Its leaving comes after the last place it was.
                if let (false, Some(h)) = (*inside, &hover) {
                    Draw::left(&ui, &id, h, cx);
                }
            });
        }
        if follow.press {
            // Held from a press on it until the button comes up, on it or anywhere else,
            // or, should that be missed (the window left mid-press), until the pointer
            // moves over it with the button up.
            let let_go = |ui: Entity<Ui>, id: String| {
                move |cx: &mut App| {
                    ui.update(cx, |u, cx| {
                        if u.pressed.get(&id).is_some_and(|(was, _)| *was) {
                            u.pressed.insert(id.clone(), (false, Instant::now()));
                            cx.notify();
                        }
                    });
                }
            };
            let up = let_go(self.ui.clone(), n.id.clone());
            let up_out = let_go(self.ui.clone(), n.id.clone());
            let moved = let_go(self.ui.clone(), n.id.clone());
            let (ui, id) = (self.ui.clone(), n.id.clone());
            s = s
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    ui.update(cx, |u, cx| {
                        u.pressed.insert(id.clone(), (true, Instant::now()));
                        cx.notify();
                    });
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| up(cx))
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| up_out(cx))
                .on_mouse_move(move |e, _, cx| {
                    if e.pressed_button != Some(MouseButton::Left) {
                        moved(cx);
                    }
                });
        }
        if let Some(ptr) = n.ptr.clone() {
            s = self.pointed(s, n, ptr, spot);
        }
        // A press in a node with key handlers sends the view's keys to it.
        if n.keys.is_some() {
            let (ui, id) = (self.ui.clone(), n.id.clone());
            s = s.capture_any_mouse_down(move |_, window, cx| {
                let focus = ui.update(cx, |u, _| {
                    u.key_to = Some(id.clone());
                    u.focus.clone()
                });
                if let Some(f) = focus {
                    window.focus(&f, cx);
                }
            });
        }
        // A press that bursts particles throws them at once, here.
        if let Some(target) = n.burst.clone() {
            let ui = self.ui.clone();
            s = s
                .cursor_pointer()
                .on_click(move |_, _, cx| Draw::burst(&ui, &target, cx));
        }
        if let Some(st) = pressed {
            s = s.active(move |mut r| {
                refine(t, &mut r, &st, fg, scale);
                r
            });
        }
        match scroll.as_deref() {
            Some("scroll-x") => s = s.overflow_x_scroll(),
            Some("scroll-y") => s = s.overflow_y_scroll(),
            Some(_) => s = s.overflow_scroll(),
            None => {}
        }
        if let Some(tip) = n.tip.clone() {
            let tip = SharedString::from(tip);
            s = s.tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
            });
        }
        if let Some(spec) = files {
            s = self.takes_files(s, n, spec);
        }
        if let Some(press) = n.press.clone() {
            let (on_act, ui, form) = (self.on_act.clone(), self.ui.clone(), ctx.form.clone());
            let id = n.id.clone();
            s = s.cursor_pointer().on_click(move |_, _, cx| match &press {
                Press::Action {
                    confirm: Some(words),
                    ..
                } => {
                    let asked = (id.clone(), words.clone());
                    ui.update(cx, |u, cx| {
                        u.asking = Some(asked);
                        cx.notify();
                    });
                }
                Press::Action { action, value, .. } => {
                    on_act(Act::action(action, value.clone(), &id), cx)
                }
                Press::Handler(h) => on_act(Act::event(&id, h, Value::Null), cx),
                Press::Sheet(name) => sheet::open(&ui, name, cx),
                Press::Submit => {
                    let Some(form) = &form else {
                        return;
                    };
                    let values = form_values(form, &ui, cx);
                    let by_name = Value::Object(values.iter().cloned().collect());
                    let act = match &form.press {
                        Press::Action { action, .. } if action == "reply" => Act {
                            values: by_name,
                            ..Act::action(action, Value::String(reply_lines(&values)), &form.node)
                        },
                        Press::Action { action, .. } => Act {
                            values: by_name.clone(),
                            ..Act::action(action, by_name, &form.node)
                        },
                        Press::Handler(h) => {
                            Act::event(&form.node, h, Value::Object(values.into_iter().collect()))
                        }
                        Press::Submit | Press::Sheet(_) => return,
                    };
                    on_act(act, cx);
                    let_go(&ui, cx);
                    // A form sent from a sheet opened by its name closes it.
                    sheet::shut_named(&ui, cx);
                }
            });
        }
        s.into_any_element()
    }

    /// The node where its transform puts it, in the perspective of the box it's in
    /// (`outer`), noting where it is when it gives a perspective of its own (`inner`),
    /// easing to its new place when it moves with `layout`, and noting where it is
    /// when it leaves with an exit.
    fn moved(
        &self,
        n: &Node,
        el: AnyElement,
        base: &Style,
        outer: &Ctx,
        inner: &Ctx,
    ) -> AnyElement {
        let tf = base.tf.unwrap_or_default();
        let moves = tf.tx != [0.0, 0.0] || tf.ty != [0.0, 0.0] || !tf.moves_only();
        let layout = base.tr.as_ref().filter(|t| t.layout).cloned();
        let exits = base.exit.is_some();
        if !moves && inner.persp.is_none() && layout.is_none() && !exits {
            return el;
        }
        let laid = (layout.is_some() || exits).then(|| Laid {
            ui: self.ui.clone(),
            id: n.id.clone(),
            gives: layout.is_some().then(|| inner.anchor.clone()),
            layout,
            anchor: outer.anchor.clone(),
            origin: self.origin.clone(),
            exits,
            turn: self.turn,
        });
        Moved {
            child: el,
            tf,
            scale: self.scale,
            seen: outer.persp.clone(),
            gives: inner.persp.clone(),
            laid,
        }
        .into_any_element()
    }

    /// What's leaving, each drawn where it was, over the rest, as far through its exit
    /// as it is.
    fn ghosts(&self, ctx: &Ctx, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let now = Instant::now();
        let still = cx.reduce_motion();
        type Going = (Node, Enter, Bounds<Pixels>, Hsla, f32, f32);
        let going: Vec<Going> = self.ui.update(cx, |u, _| {
            u.leaving
                .retain(|g| g.exit.raw(since_ms(g.start, now)) < 1.0);
            u.leaving
                .iter()
                .map(|g| {
                    let e = &g.exit;
                    let k = eased(e.ease, e.raw(since_ms(g.start, now)).clamp(0.0, 1.0));
                    (g.node.clone(), e.clone(), g.at, g.fg, g.size, k)
                })
                .collect()
        });
        if going.is_empty() {
            return Vec::new();
        }
        self.moving.set(true);
        going
            .into_iter()
            .map(|(mut node, e, at, fg, size, k)| {
                let s = &mut node.s;
                s.w = Some(Len::Full);
                s.h = Some(Len::Full);
                s.abs = None;
                s.inset = None;
                s.m = None;
                // With less motion, it only fades, all the way.
                let fade = if still { 0.0 } else { e.fade };
                s.opacity = Some(s.opacity.unwrap_or(1.0) * lerp(1.0, fade, k));
                if !still {
                    entered_by(s, &e, k);
                }
                let inner = Ctx {
                    fg,
                    size,
                    ..ctx.clone()
                };
                let el = self.node(&node, &inner, window, cx);
                div()
                    .absolute()
                    .left(at.origin.x)
                    .top(at.origin.y)
                    .w(at.size.width)
                    .h(at.size.height)
                    .child(el)
                    .into_any_element()
            })
            .collect()
    }
}

/// `base` moved `k` of the way to how its entrance or exit `e` has it: shifted, turned
/// and scaled. The desktop doesn't blur a box.
fn entered_by(base: &mut Style, e: &Enter, k: f32) {
    if k == 0.0 || (e.x == 0.0 && e.y == 0.0 && e.rotate == 0.0 && e.scale == 1.0) {
        return;
    }
    let mut tf = base.tf.unwrap_or_default();
    tf.tx[0] += e.x * k;
    tf.ty[0] += e.y * k;
    tf.rotate += e.rotate * k;
    let s = lerp(1.0, e.scale, k);
    tf.scale = [tf.scale[0] * s, tf.scale[1] * s];
    base.tf = Some(tf);
}

/// Where `at` is on a chart drawn in `b`, as fractions of its plot from its bottom left
/// (for a pie, from its middle, in its radius), as `paint::tip_at` takes it.
fn chart_point(
    ch: &super::Chart,
    b: Bounds<Pixels>,
    at: Point<Pixels>,
    window: &mut Window,
) -> (f32, f32) {
    let plot = paint::plot_of(ch, b, window);
    let (w, h) = (plot.size.width.f().max(1.0), plot.size.height.f().max(1.0));
    if ch.kind == "pie" || ch.kind == "donut" {
        let r = (w.min(h) / 2.0 - 2.0).max(1.0);
        return (
            (at.x.f() - (plot.origin.x.f() + w / 2.0)) / r,
            (at.y.f() - (plot.origin.y.f() + h / 2.0)) / r,
        );
    }
    (
        (at.x.f() - plot.origin.x.f()) / w,
        1.0 - (at.y.f() - plot.origin.y.f()) / h,
    )
}

/// A press held on chart `id` let go at `at`: a drag across one that brushes picks
/// its range, anything else picks what's under it. Nothing when no press is held
/// on it, as when the window's letting go already took it.
#[allow(clippy::too_many_arguments)]
fn chart_let_go(
    ui: &Entity<Ui>,
    id: &str,
    ch: &super::Chart,
    spot: Bounds<Pixels>,
    act: &OnAct,
    at: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let held = ui.update(cx, |u, cx| match &u.band {
        Some((on, _)) if on == id => {
            cx.notify();
            u.band.take()
        }
        _ => None,
    });
    let Some((_, band)) = held else {
        return;
    };
    let (fx, fy) = chart_point(ch, spot, at, window);
    let sent = if band.moved && ch.brush.is_some() {
        paint::band_tips(ch, band.from, fx).and_then(|(k0, k1)| Act::chart_brush(id, ch, k0, k1))
    } else {
        paint::pick_at(ch, fx, fy).and_then(|(k, s)| Act::chart_pick(id, ch, k, s))
    };
    if let Some(a) = sent {
        act(a, cx);
    }
}

/// Where the pointer is on a node, for its handlers: in its own pixels, or in its
/// drawing's viewBox space.
#[derive(Clone, Copy)]
struct Place {
    drawing: Option<([f32; 4], bool)>,
    scale: f32,
}

impl Place {
    /// Zoomed, its drawing's viewBox is the part on show, as it was drawn: a zoom
    /// draws it again.
    fn of(n: &Node, scale: f32, zoom: Option<zoom::Zoom>) -> Place {
        let drawing = match &n.kind {
            Kind::Draw {
                vb,
                fill,
                icon: false,
                ..
            } => Some((zoom.map_or(*vb, |z| z.shown(*vb)), *fill)),
            _ => None,
        };
        Place { drawing, scale }
    }

    /// `at`, in the window, on the node drawn at `spot`.
    fn at(&self, at: Point<Pixels>, spot: &std::cell::Cell<Bounds<Pixels>>) -> (f64, f64) {
        let b = spot.get();
        input::local(
            (at.x.f(), at.y.f()),
            (b.origin.x.f(), b.origin.y.f()),
            (b.size.width.f(), b.size.height.f()),
            self.scale,
            self.drawing,
        )
    }
}

fn since_ms(t: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(t).as_secs_f32() * 1000.0
}

/// `a` `k` of the way to `b`, as CSS mixes colours: by how opaque each is, so a fade
/// from nothing doesn't pass through black.
fn blend(a: Hsla, b: Hsla, k: f32) -> Hsla {
    let (a, b): (Rgba, Rgba) = (a.into(), b.into());
    let alpha = a.a + (b.a - a.a) * k;
    if alpha <= 0.0 {
        return transparent_black();
    }
    let ch = |x: f32, y: f32| (x * a.a + (y * b.a - x * a.a) * k) / alpha;
    Rgba {
        r: ch(a.r, b.r),
        g: ch(a.g, b.g),
        b: ch(a.b, b.b),
        a: alpha,
    }
    .into()
}

/// A colour as it shows, turned `by` degrees round the colour wheel, as the tree's
/// own, for a style.
fn solid(h: Hsla, by: f32) -> Color {
    let c: Rgba = h.into();
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    Color::Shown(
        byte(c.r) << 24 | byte(c.g) << 16 | byte(c.b) << 8 | byte(c.a),
        by,
    )
}

/// A node drawn where its transform puts it and laid out where it was, as CSS's
/// `transform` does: what's around it doesn't move, and the pointer finds it where it
/// shows. It's moved by `tx` and `ty` as an element offset, and turned, scaled, skewed
/// and turned in 3D on the GPU, everything it draws with it (GPUI's `with_transform`).
struct Moved {
    child: AnyElement,
    tf: Tf,
    scale: f32,
    /// The perspective of the box it's in.
    seen: Option<Persp>,
    /// The perspective it gives what's inside it, where it notes its box.
    gives: Option<Persp>,
    /// Where it's laid out, for a node that moves with `layout` or leaves with an exit.
    laid: Option<Laid>,
}

/// What a node that moves with `layout` or leaves with an exit notes as it's drawn.
struct Laid {
    ui: Entity<Ui>,
    id: String,
    /// Its `tr`, when it moves with `layout`.
    layout: Option<Tr>,
    /// Where the box it moves in shows.
    anchor: Rc<Cell<Option<Point<Pixels>>>>,
    /// Where it shows, for what's inside it, when it moves with `layout`.
    gives: Option<Rc<Cell<Option<Point<Pixels>>>>>,
    /// Where the view's top left is.
    origin: Rc<Cell<Option<Point<Pixels>>>>,
    exits: bool,
    turn: u64,
}

impl Laid {
    /// How far from `at`, where it's laid out, it shows this frame, noting where it is.
    fn place(&self, at: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Point<Pixels> {
        let mut off = Point::default();
        if let Some(tr) = &self.layout {
            let still = cx.reduce_motion();
            let flip = self.ui.update(cx, |u, _| {
                u.flips.entry(self.id.clone()).or_default().clone()
            });
            let from = self.anchor.get().unwrap_or(at.origin);
            let (o, moving) =
                flip.borrow_mut()
                    .place(at.origin - from, self.turn, Instant::now(), tr, still);
            if moving {
                window.request_animation_frame();
            }
            off = o;
        }
        if self.exits {
            if let (Some(was), Some(origin)) = (
                self.ui.read(cx).exits.get(&self.id).cloned(),
                self.origin.get(),
            ) {
                was.at.set(Some(Bounds {
                    origin: at.origin + off - origin,
                    size: at.size,
                }));
            }
        }
        off
    }
}

/// The view's tree, noting where its top left is this frame before it's drawn.
struct Origin {
    child: AnyElement,
    at: Rc<Cell<Option<Point<Pixels>>>>,
}

impl IntoElement for Origin {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Origin {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.at.set(Some(bounds.origin));
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// How a node is turned this frame.
enum Turn {
    Flat,
    By(ProjectiveTransform),
    /// Facing away with its back hidden: not drawn.
    Away,
}

impl Moved {
    /// How it turns in `b`, its box once moved.
    fn turn(&self, b: Bounds<Pixels>) -> Turn {
        let persp = self.seen.as_ref().and_then(|p| {
            let c = p.at.get()?.center();
            Some((p.d, [c.x.f(), c.y.f()]))
        });
        let at = [
            b.origin.x.f(),
            b.origin.y.f(),
            b.size.width.f(),
            b.size.height.f(),
        ];
        match self.tf.matrix3d(at, self.scale, persp) {
            None => Turn::Flat,
            Some(m) if !self.tf.backface && self.tf.faces_away(&m) => Turn::Away,
            Some(m) => Turn::By(ProjectiveTransform {
                m: super::plane_of(&m),
            }),
        }
    }
}

impl IntoElement for Moved {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Moved {
    type RequestLayoutState = ();
    type PrepaintState = Turn;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Turn {
        let (x, y) = self
            .tf
            .offset(bounds.size.width.f(), bounds.size.height.f(), self.scale);
        let mut moved = point(px(x), px(y));
        if let Some(laid) = &self.laid {
            let off = laid.place(bounds, window, cx);
            moved += off;
            if let Some(gives) = &laid.gives {
                gives.set(Some(bounds.origin + moved));
            }
        }
        if let Some(gives) = &self.gives {
            gives.at.set(Some(bounds + moved));
        }
        let turn = self.turn(bounds + moved);
        if matches!(turn, Turn::Away) {
            return turn;
        }
        window.with_element_offset(moved, |window| match &turn {
            Turn::By(m) => window.with_transform(*m, |window| self.child.prepaint(window, cx)),
            _ => self.child.prepaint(window, cx),
        });
        turn
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        turn: &mut Turn,
        window: &mut Window,
        cx: &mut App,
    ) {
        match turn {
            Turn::Away => {}
            Turn::By(m) => window.with_transform(*m, |window| self.child.paint(window, cx)),
            Turn::Flat => self.child.paint(window, cx),
        }
    }
}

/// A form's fields as they are now, by name, in order.
fn form_values(form: &Form, ui: &Entity<Ui>, cx: &App) -> Vec<(String, Value)> {
    let u = ui.read(cx);
    form.fields
        .iter()
        .map(|f| {
            let v = match u.inputs.get(&f.node) {
                Some(input) => Value::String(input.value(cx).to_string()),
                None => u
                    .values
                    .get(&f.node)
                    .cloned()
                    .unwrap_or_else(|| f.start.clone()),
            };
            (f.name.clone(), v)
        })
        .collect()
}

/// The words in a node and the nodes in it, as a button's label.
fn words_in(n: &Node) -> String {
    let mut out = String::new();
    if let Kind::Text { runs } = &n.kind {
        for r in runs {
            out.push_str(&r.text);
        }
    }
    for k in &n.c {
        out.push_str(&words_in(k));
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::{
        entered_by, ghostly, gone_with_exits, hue_rotated, paint, staggered, Color, Enter, Flip,
        Len, Node, Palette, Snap, Style, Tf, Theme, Tween, Ui, View,
    };
    use crate::weft::paint::F as _;
    use gpui_kit::{point, px, rgb, Hsla, Point, Rgba};
    use serde_json::{json, Value};
    use std::cell::RefCell;
    use std::collections::{HashMap, HashSet};
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    #[test]
    fn a_stagger_counts_only_what_comes_with_it() {
        let row = |id: &str| json!({ "t": "box", "id": id, "s": { "enter": { "fade": 0, "stagger": 70 } }, "c": [] });
        let list = tree(
            json!({ "t": "box", "id": "n0", "c": [row("ka"), row("kb"), { "t": "box", "id": "n1", "c": [] }, row("kc")] }),
        );
        // All of it at first: one after another, what doesn't enter not counted.
        let mut ranks = HashMap::new();
        staggered(&list, &HashMap::new(), &mut ranks);
        assert_eq!(
            ranks,
            HashMap::from([
                ("ka".to_string(), 0.0),
                ("kb".to_string(), 70.0),
                ("kc".to_string(), 140.0)
            ])
        );
        // One added after the rest came in comes at once.
        let now = Instant::now();
        let entered = HashMap::from([("ka".to_string(), now), ("kb".to_string(), now)]);
        let mut ranks = HashMap::new();
        staggered(&list, &entered, &mut ranks);
        assert_eq!(ranks, HashMap::from([("kc".to_string(), 0.0)]));
    }

    fn theme(hue: f32) -> Theme {
        Theme {
            p: Palette::new(false),
            tint: rgb(0x6a5acd).into(),
            hue,
        }
    }

    fn close(a: Hsla, b: Hsla) -> bool {
        let (a, b): (Rgba, Rgba) = (a.into(), b.into());
        [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
            .iter()
            .all(|d| d.abs() < 0.01)
    }

    fn tree(v: Value) -> Node {
        View::of(&json!({ "tree": v })).unwrap().tree
    }

    #[test]
    fn a_hue_turns_colours_round_the_wheel() {
        let red: Hsla = rgb(0xff0000).into();
        assert_eq!(hue_rotated(red, 0.0), red);
        assert!(close(hue_rotated(red, 360.0), red));
        // A grey stays grey; red half way round is cyan-ish, as CSS has it.
        let grey: Hsla = rgb(0x808080).into();
        assert!(close(hue_rotated(grey, 120.0), grey));
        let turned: Rgba = hue_rotated(red, 180.0).into();
        assert!(turned.r < 0.1 && turned.g > 0.2 && turned.b > 0.2);
        // A colour in the tree is turned; one worked out as it shows isn't turned again,
        // only by what it wasn't turned by yet.
        let t = theme(90.0);
        let ink = t.p.ink;
        assert!(close(
            t.color(&Color::Rgba(0xff0000ff), ink),
            hue_rotated(red, 90.0)
        ));
        assert!(close(t.color(&Color::Shown(0xff0000ff, 90.0), ink), red));
        assert!(close(
            t.color(&Color::Shown(0xff0000ff, 30.0), ink),
            hue_rotated(red, 60.0)
        ));
        assert_eq!(t.color(&Color::Current, ink), ink);
    }

    #[test]
    fn a_change_eases_its_colours_opacity_transform_and_size() {
        let t = theme(0.0);
        let ink = t.p.ink;
        let a = Snap::of(
            &Style::of(&json!({"fg": "#000000", "opacity": 0.2, "w": 100,
                "tf": {"rotate": 0}})),
            &t,
            ink,
        );
        let b = Snap::of(
            &Style::of(&json!({"fg": "#ffffff", "opacity": 1, "w": 200,
                "tf": {"rotate": 1980}})),
            &t,
            ink,
        );
        let mid = a.mix(&b, 0.5, false);
        assert!(close(mid.fg.unwrap(), rgb(0x808080).into()));
        assert!((mid.opacity - 0.6).abs() < 1e-5);
        // A turn of many turns goes all the way round, not the short way.
        assert_eq!(mid.tf.rotate, 990.0);
        assert_eq!(mid.w, Some(Len::Px(150.0)));
        // With less motion, its transform and size are where they end at once.
        let still = a.mix(&b, 0.5, true);
        assert_eq!((still.tf.rotate, still.w), (1980.0, Some(Len::Px(200.0))));
        assert!((still.opacity - 0.6).abs() < 1e-5);
        // A gradient doesn't ease; it's the new one at once.
        let rich = Snap::of(
            &Style::of(&json!({"bg": {"linear": 90, "stops": [[0, "#000000"], [1, "#ffffff"]]}})),
            &t,
            ink,
        );
        assert!(rich.rich && a.mix(&rich, 0.1, false).bg.is_none());
    }

    #[test]
    fn a_tween_eases_from_where_it_was() {
        let t = theme(0.0);
        let ink = t.p.ink;
        let tr = Style::of(
            &json!({"tr": {"props": ["opacity"], "ms": 100, "ease": "linear",
            "delay": 20}}),
        )
        .tr
        .unwrap();
        let from = Snap::of(&Style::of(&json!({"opacity": 0})), &t, ink);
        let to = Snap::of(&Style::of(&json!({"opacity": 1})), &t, ink);
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let tw = Tween {
            from,
            to: to.clone(),
            start: Some(t0),
            tr: tr.clone(),
        };
        // It waits out its delay, then eases.
        assert_eq!(tw.at(at(10), false), (tw.from.clone(), true));
        let (half, going) = tw.at(at(70), false);
        assert!(going && (half.opacity - 0.5).abs() < 0.02);
        assert_eq!(tw.at(at(200), false), (to.clone(), false));
        // One that hasn't changed is as it is.
        let idle = Tween {
            from: to.clone(),
            to: to.clone(),
            start: None,
            tr,
        };
        assert_eq!(idle.at(at(0), false), (to, false));
    }

    #[test]
    fn a_node_with_layout_eases_to_its_new_place() {
        let tr = Style::of(&json!({"tr": {"props": ["layout"], "ms": 100, "ease": "linear"}}))
            .tr
            .unwrap();
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut f = Flip::default();
        // Where it's first laid out, it stays.
        assert!(!f.place(point(px(0.0), px(0.0)), 1, at(0), &tr, false).1);
        // Moved without the tree changing (the window was resized), it jumps.
        let (o, going) = f.place(point(px(0.0), px(10.0)), 1, at(5), &tr, false);
        assert_eq!((o, going), (Point::default(), false));
        // Moved 40px down by a change, it shows where it was, then eases there.
        let (o, going) = f.place(point(px(0.0), px(50.0)), 2, at(10), &tr, false);
        assert!(going && o == point(px(0.0), px(-40.0)));
        let (o, _) = f.place(point(px(0.0), px(50.0)), 2, at(60), &tr, false);
        assert!((o.y.f() + 20.0).abs() < 0.5);
        // Moved again halfway, it carries on from where it shows.
        let (o, _) = f.place(point(px(0.0), px(70.0)), 3, at(60), &tr, false);
        assert!((o.y.f() + 40.0).abs() < 0.5);
        assert!(!f.place(point(px(0.0), px(70.0)), 3, at(200), &tr, false).1);
        // With less motion, it jumps.
        let (o, going) = f.place(point(px(0.0), px(0.0)), 4, at(300), &tr, true);
        assert_eq!((o, going), (Point::default(), false));
    }

    #[test]
    fn what_leaves_with_an_exit_is_drawn_as_it_was() {
        let exit = json!({"exit": {"fade": 0}});
        let leaves = json!({"exit": {"fade": 0}, "anim": {"name": "spin"},
            "enter": {"fade": 0}, "tr": {"props": ["colors"]}});
        let inside = json!({"t": "box", "id": "kgone.0", "s": exit});
        let gone = json!({"t": "box", "id": "kgone", "s": leaves, "c": [inside],
            "press": {"action": "event", "handler": "h"}});
        let stays = json!({"t": "box", "id": "kstays", "s": exit});
        let plain = json!({"t": "box", "id": "n1", "c": [{"t": "box", "id": "kplain"}]});
        let old = tree(json!({"t": "box", "id": "n0", "c": [gone, stays, plain]}));
        let ids: HashSet<&str> = ["n0", "kstays", "n1"].into_iter().collect();
        let mut gone = Vec::new();
        gone_with_exits(&old, &ids, &mut gone);
        // Only the outermost that leaves with an exit; what's in it goes with it, and
        // one without an exit just goes.
        assert_eq!(
            gone.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
            ["kgone"]
        );
        let g = ghostly(gone[0]);
        assert!(g.s.exit.is_none() && g.s.enter.is_none() && g.s.anim.is_none());
        assert!(g.s.tr.is_none() && g.press.is_none());
        assert!(g.c[0].s.exit.is_none());
    }

    #[test]
    fn an_entrance_or_exit_moves_a_node_part_way() {
        let e = Enter::of(&json!({"x": 10, "y": -8, "rotate": 90, "scale": 0.5})).unwrap();
        let mut s = Style::of(&json!({"tf": {"scale": [2, 2]}}));
        entered_by(&mut s, &e, 0.0);
        assert_eq!(s.tf.unwrap().scale, [2.0, 2.0]);
        entered_by(&mut s, &e, 0.5);
        let tf = s.tf.unwrap();
        assert_eq!((tf.tx[0], tf.ty[0], tf.rotate), (5.0, -4.0, 45.0));
        assert_eq!(tf.scale, [1.5, 1.5]);
        // One that only fades leaves the style as it is.
        let mut plain = Style::of(&json!({}));
        entered_by(&mut plain, &Enter::of(&json!({"fade": 0})).unwrap(), 0.5);
        assert!(plain.tf.is_none());
    }

    #[test]
    fn a_picture_not_drawn_in_a_frame_is_let_go() {
        let mut u = Ui::default();
        for (key, n) in [("a/draw", 1), ("b/bg", 2), ("c/draw", 3)] {
            u.pics.insert(
                key.into(),
                Rc::new(RefCell::new(Some(paint::Pic::blank(n)))),
            );
        }
        u.pics_drawn.insert("b/bg".into());
        let mut gone: Vec<u64> = u.undrawn_pics().iter().map(paint::Pic::key).collect();
        gone.sort_unstable();
        assert_eq!(gone, [1, 3]);
        assert_eq!(u.pics.keys().collect::<Vec<_>>(), ["b/bg"]);
        // The next frame starts again: one it doesn't draw goes too.
        assert!(u.pics_drawn.is_empty());
        assert_eq!(u.undrawn_pics().len(), 1);
        assert!(u.pics.is_empty());
    }

    #[test]
    fn a_drawings_groups_that_went_lose_their_clocks() {
        let now = Instant::now();
        let mut u = Ui::default();
        for k in ["n1#g0/draw", "n1#g1/spin", "n1/spin", "n2#g0/draw"] {
            u.started.insert(k.into(), now);
        }
        for k in ["n1#g0", "n1#g1", "n1"] {
            u.entered.insert(k.into(), now);
        }
        u.eased
            .insert("n1#g1".into(), (Tf::default(), Tf::default(), None));
        let seen: HashSet<String> = ["n1#g0/draw", "n1#g0"].map(String::from).into();
        u.forget_groups("n1", &seen);
        // The group still drawn keeps its clocks; the one that went loses them, and
        // the node's own and other drawings' are left alone.
        let mut started: Vec<_> = u.started.keys().cloned().collect();
        started.sort();
        assert_eq!(started, ["n1#g0/draw", "n1/spin", "n2#g0/draw"]);
        let mut entered: Vec<_> = u.entered.keys().cloned().collect();
        entered.sort();
        assert_eq!(entered, ["n1", "n1#g0"]);
        assert!(u.eased.is_empty());
        // A drawing with nothing moving left forgets them all.
        u.forget_groups("n1", &HashSet::new());
        assert!(!u.started.contains_key("n1#g0/draw") && u.started.contains_key("n1/spin"));
    }
}
