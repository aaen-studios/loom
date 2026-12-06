//! Panels and agents' pages on Linux (docs/plugins.md, "The panel sandbox"). wry's
//! WebKitGTK needs GTK's loop, which GPUI doesn't run, and can't go in a Wayland window,
//! so each panel or page is a `loom-web` (desktop/web) of its own: a web view drawn
//! offscreen, whose pixels come back as frames, which loom draws where the web view
//! goes (`overlay`), sending it the pointer and the keys. loom links no GTK, and starts
//! where WebKitGTK isn't installed: only panels and pages don't open then.
//!
//! This is panel.rs's surface. The page is held as on every system (panel_common.rs,
//! panel_policy.rs), and loom reads and checks every message from it, as panel.rs does.
//!
//! The messages, framed as desktop/web/src/main.rs says. To `loom-web`, JSON: `open`
//! (`scheme`, `entry`, `files` as base64, `scripts` to run first, `background`, `w`, `h`,
//! `filters`, the folder its rule list is compiled into), `size` (`w`, `h`), `visible`
//! (`on`), `run` (`script`), `eval` (`n`, `script`), `load` (`files`, `n`), `snapshot`
//! (`n`), `focus` (`on`), `pointer` (`kind`: down, up, move or leave; `x`, `y`, `button`,
//! `clicks`, `mods`), `scroll` (`x`, `y`, `dx`, `dy` in pixels, down and right positive,
//! `mods`), `key` (`down`, `key` and `text` as GPUI has them, `mods`) and `close`. From it:
//! JSON `ready`, `message` (`from`, `body`, what the page said through `window.ipc`),
//! `refused` (`what`), `evaluated` (`n`, `said`) and `failed` (`why`); frames; and PNGs.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use gpui_kit::{
    div, img, px, App, Div, FocusHandle, InteractiveElement as _, KeyDownEvent, KeyUpEvent,
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit,
    ParentElement as _, RenderImage, ScrollEvent, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window,
};
use raw_window_handle::HasWindowHandle;
use serde_json::{json, Value};

use crate::model::PageSize;
pub use crate::panel_common::*;

/// The kinds of message (desktop/web/src/main.rs).
const JSON: u8 = 0;
const FRAME: u8 = 1;
const PNG: u8 = 2;

/// The most a message from `loom-web` may be: a frame of a page the size of a large
/// screen, twice over.
const MOST_IN: usize = 128 << 20;

/// How long `loom-web` may take to start, with GTK, before a panel counts as not opening.
const STARTS_WITHIN: Duration = Duration::from_secs(10);

/// The web views' own folder: in the app's data folder, where `loom-web` compiles the
/// rule list once.
pub struct WebContext {
    filters: std::path::PathBuf,
}

pub fn context(data: &std::path::Path) -> WebContext {
    WebContext {
        filters: data.join("panels").join("rules"),
    }
}

/// A panel's place, in logical pixels: x, y, width and height.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect(pub [f32; 4]);

/// `r`, x, y, width and height in logical pixels.
pub fn logical(r: [f32; 4]) -> Rect {
    Rect([r[0], r[1], r[2].max(0.0), r[3].max(0.0)])
}

/// An agent's page is drawn here, so it's cut to the part of its place in view, as on
/// Windows and the Mac (`Panel::place`).
pub const CLIPS: bool = true;

/// `loom-web`: `LOOM_WEB` when it names one, else the one beside this program, as the
/// AppImage and the tarball carry it; in a build from source, the one desktop/web built.
pub fn helper() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("LOOM_WEB").filter(|p| !p.is_empty()) {
        return Some(p.into());
    }
    let beside = std::env::current_exe().ok()?.parent()?.join("loom-web");
    if beside.is_file() {
        return Some(beside);
    }
    if cfg!(debug_assertions) {
        let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web/target");
        for profile in ["debug", "release"] {
            let built = web.join(profile).join("loom-web");
            if built.is_file() {
                return Some(built);
            }
        }
    }
    None
}

/// Whether a panel can open here: `loom-web` is there. Whether WebKitGTK is, it says
/// as it starts (`Panel::open`).
pub fn can_open() -> bool {
    helper().is_some()
}

pub fn cant_open() -> &'static str {
    "Panels and pages need loom-web, which comes with loom. Download loom again from loom.rip."
}

/// What the app says when `loom-web` starts but WebKitGTK isn't there.
const NO_WEBKIT: &str = "Panels and pages need WebKitGTK 4.1: install webkit2gtk-4.1 (Arch) or libwebkit2gtk-4.1-0 (Debian and Ubuntu).";

/// What `loom-web` sent, read on a thread of its own.
enum Came {
    Json(Value),
    Frame(u32, u32, Vec<u8>),
    Png(u32, Vec<u8>),
    Gone,
}

/// A message, framed.
fn framed(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(body.len() + 5);
    m.push(kind);
    m.extend_from_slice(&(body.len() as u32).to_le_bytes());
    m.extend_from_slice(body);
    m
}

/// The next message on `input`, read as `Came`, or none once it's closed.
fn next(input: &mut impl Read) -> Option<Came> {
    let mut head = [0u8; 5];
    input.read_exact(&mut head).ok()?;
    let len = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if len > MOST_IN {
        return None;
    }
    let mut body = vec![0u8; len];
    input.read_exact(&mut body).ok()?;
    let u32_at = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(body.get(i..i + 4)?.try_into().ok()?))
    };
    Some(match head[0] {
        JSON => Came::Json(serde_json::from_slice(&body).ok()?),
        FRAME => {
            let (w, h) = (u32_at(0)?, u32_at(4)?);
            if (w as usize) * (h as usize) * 4 != body.len() - 8 {
                return None;
            }
            Came::Frame(w, h, body[8..].to_vec())
        }
        PNG => Came::Png(u32_at(0)?, body[4..].to_vec()),
        _ => return None,
    })
}

/// The files, as `loom-web` takes them: each path's bytes as base64.
fn files_json(files: &Files) -> Value {
    let b64 = base64::engine::general_purpose::STANDARD;
    Value::Object(
        files
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(b64.encode(v))))
            .collect(),
    )
}

/// The modifiers down, as `loom-web` takes them.
fn mods(m: &Modifiers) -> Value {
    let mut out = Vec::new();
    for (on, name) in [
        (m.shift, "shift"),
        (m.control, "control"),
        (m.alt, "alt"),
        (m.platform, "super"),
    ] {
        if on {
            out.push(name);
        }
    }
    json!(out)
}

fn button(b: MouseButton) -> u8 {
    match b {
        MouseButton::Middle => 2,
        MouseButton::Right => 3,
        _ => 1,
    }
}

/// What waits for a script's answer, and for a picture of the page.
type Evaluated = Box<dyn FnOnce(String)>;
type Taken = Box<dyn FnOnce(Vec<u8>)>;

/// A panel on screen: its `loom-web`, what's waiting from it, and its place.
struct Inner {
    input: RefCell<Option<ChildStdin>>,
    child: RefCell<Option<Child>>,
    came: Arc<Mutex<VecDeque<Came>>>,
    origin: String,
    door_on: bool,
    door: Box<dyn Fn(Message)>,
    refused: Box<dyn Fn(String)>,
    evals: RefCell<HashMap<u64, Evaluated>>,
    shots: RefCell<HashMap<u32, Taken>>,
    next: Cell<u64>,
    /// What it shows now, and what it showed, for the window to let go of.
    frame: RefCell<Option<Arc<RenderImage>>>,
    retired: RefCell<Vec<Arc<RenderImage>>>,
    /// Its place in the window, the part of it in view, and the size `loom-web` draws.
    at: Cell<[f32; 4]>,
    seen: Cell<[f32; 4]>,
    sized: Cell<(i32, i32)>,
    visible: Cell<bool>,
    keys: Cell<bool>,
    focus: RefCell<Option<FocusHandle>>,
    gone: Cell<bool>,
}

impl Inner {
    fn send(&self, v: Value) {
        let mut input = self.input.borrow_mut();
        if let Some(i) = input.as_mut() {
            if i.write_all(&framed(JSON, v.to_string().as_bytes()))
                .and_then(|_| i.flush())
                .is_err()
            {
                *input = None;
            }
        }
    }

    fn number(&self) -> u64 {
        let n = self.next.get() + 1;
        self.next.set(n);
        n
    }

    /// Has `loom-web` draw at the place's size, when that changed.
    fn size_to(&self, w: f32, h: f32) {
        let size = (w.round().max(1.0) as i32, h.round().max(1.0) as i32);
        if self.sized.get() != size {
            self.sized.set(size);
            self.send(json!({"t": "size", "w": size.0, "h": size.1}));
        }
    }

    /// What came from `loom-web`, done: the page's messages read and checked, answers
    /// given, frames made pictures. Gives whether a new frame came.
    fn take(&self) -> bool {
        let came: Vec<Came> = self
            .came
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default();
        let mut drew = false;
        for c in came {
            match c {
                Came::Json(v) => self.said(&v),
                Came::Frame(w, h, bgra) => {
                    if let Some(image) = image::RgbaImage::from_raw(w, h, bgra) {
                        let frame = Arc::new(RenderImage::new(vec![image::Frame::new(image)]));
                        if let Some(old) = self.frame.borrow_mut().replace(frame) {
                            self.retired.borrow_mut().push(old);
                        }
                        drew = true;
                    }
                }
                Came::Png(n, png) => {
                    if let Some(done) = self.shots.borrow_mut().remove(&n) {
                        done(png);
                    }
                }
                Came::Gone => {
                    if !self.gone.replace(true) {
                        eprintln!("loom: a panel's loom-web ended");
                    }
                }
            }
        }
        drew
    }

    fn said(&self, v: &Value) {
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        match v["t"].as_str().unwrap_or_default() {
            // What the page said, checked as panel.rs checks it: from the panel's own
            // origin, and a message of the door's, or a page's wheel or size.
            "message" => {
                let from = s("from");
                if !within(&from, &self.origin) {
                    (self.refused)(format!("message from {from}"));
                    return;
                }
                let body = s("body");
                let read = if self.door_on {
                    read_message(&body)
                } else {
                    read_page_message(&body)
                };
                match read {
                    Some(m) => (self.door)(m),
                    None if self.door_on => (self.refused)("message that isn't one".into()),
                    None => (self.refused)("message from a page".into()),
                }
            }
            "refused" => (self.refused)(s("what")),
            "failed" => (self.refused)(format!("open: {}", s("why"))),
            "evaluated" => {
                let n = v["n"].as_u64().unwrap_or(0);
                if let Some(done) = self.evals.borrow_mut().remove(&n) {
                    done(s("said"));
                }
            }
            _ => {}
        }
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.send(json!({"t": "close"}));
        self.input.borrow_mut().take();
        // Waited for off the window's thread, so it doesn't stay a zombie; killed if it
        // doesn't end on its own.
        if let Some(mut child) = self.child.borrow_mut().take() {
            std::thread::spawn(move || {
                let until = Instant::now() + Duration::from_secs(3);
                while Instant::now() < until {
                    if let Ok(Some(_)) = child.try_wait() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }
}

thread_local! {
    /// The panels and pages showing, for `pump` and `overlay`.
    static SHOWING: RefCell<Vec<Weak<Inner>>> = const { RefCell::new(Vec::new()) };
}

fn showing() -> Vec<Rc<Inner>> {
    SHOWING.with(|s| {
        let mut s = s.borrow_mut();
        s.retain(|w| w.strong_count() > 0);
        s.iter().filter_map(Weak::upgrade).collect()
    })
}

/// Does what came from every panel's `loom-web`, on the window's thread (app.rs, its
/// task). Gives whether one drew something new.
pub fn pump() -> bool {
    let mut drew = false;
    for p in showing() {
        drew |= p.take();
    }
    drew
}

/// Gives the keyboard back to the window from any panel or page that has it, on each
/// press of a mouse button on the window (LOO-472): a press in one gives it back.
pub fn take_keys(_handle: isize) {
    for p in showing() {
        if p.keys.replace(false) {
            p.send(json!({"t": "focus", "on": false}));
        }
    }
}

/// A panel on screen. It goes, with its `loom-web`, when this is dropped.
pub struct Panel(Rc<Inner>);

impl Panel {
    /// Shows `source` at `bounds`: starts its `loom-web`, waits for it to start, and has
    /// it open the page. Each message through the door comes to `door`, and anything
    /// refused to `refused`, from `pump`.
    pub fn open(
        _window: &impl HasWindowHandle,
        context: &mut WebContext,
        source: &Source,
        bounds: Rect,
        door: impl Fn(Message) + 'static,
        refused: impl Fn(String) + 'static,
    ) -> Result<Panel, String> {
        let program = helper().ok_or_else(|| cant_open().to_string())?;
        let mut child = Command::new(&program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("loom-web didn't start: {e}"))?;
        let came: Arc<Mutex<VecDeque<Came>>> = Arc::default();
        let mut output = child.stdout.take().ok_or("loom-web has no output")?;
        {
            let came = came.clone();
            std::thread::spawn(move || {
                while let Some(c) = next(&mut output) {
                    if let Ok(mut q) = came.lock() {
                        q.push_back(c);
                    }
                    crate::wake::wake();
                }
                if let Ok(mut q) = came.lock() {
                    q.push_back(Came::Gone);
                }
                crate::wake::wake();
            });
        }
        // What it says on its standard error, kept to say why when it doesn't start, and
        // passed on.
        let said: Arc<Mutex<String>> = Arc::default();
        if let Some(mut errors) = child.stderr.take() {
            let said = said.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                while let Ok(n) = errors.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    let text = String::from_utf8_lossy(&buf[..n]).into_owned();
                    eprint!("{text}");
                    if let Ok(mut s) = said.lock() {
                        if s.len() < 8192 {
                            s.push_str(&text);
                        }
                    }
                }
            });
        }
        // It says it's ready once GTK has started; one that ends first couldn't load
        // WebKitGTK or GTK.
        let until = Instant::now() + STARTS_WITHIN;
        loop {
            let first = came.lock().ok().and_then(|mut q| q.pop_front());
            match first {
                Some(Came::Json(v)) if v["t"] == "ready" => break,
                Some(Came::Gone) => {
                    let _ = child.wait();
                    let why = said.lock().map(|s| s.clone()).unwrap_or_default();
                    return Err(if why.contains("webkit2gtk") || why.contains("libwebkit") {
                        NO_WEBKIT.to_string()
                    } else {
                        format!("loom-web ended as it started: {}", why.trim())
                    });
                }
                Some(_) => {}
                None if Instant::now() > until => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("loom-web didn't start in time".into());
                }
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        let scheme = scheme(&source.id);
        let origin = origin(&scheme);
        let mut scripts = vec![prelude(&origin, source.door)];
        let mut background = Value::Null;
        if let Some(dark) = source.theme {
            scripts.push(theme_script(dark));
            let (r, g, b, a) = crate::panel_common::background(dark);
            background = json!([r, g, b, a]);
        }
        let [x, y, w, h] = bounds.0;
        let inner = Rc::new(Inner {
            input: RefCell::new(child.stdin.take()),
            child: RefCell::new(Some(child)),
            came,
            origin,
            door_on: source.door,
            door: Box::new(door),
            refused: Box::new(refused),
            evals: RefCell::default(),
            shots: RefCell::default(),
            next: Cell::new(0),
            frame: RefCell::new(None),
            retired: RefCell::default(),
            at: Cell::new([x, y, w, h]),
            seen: Cell::new([x, y, w, h]),
            sized: Cell::new((w.round().max(1.0) as i32, h.round().max(1.0) as i32)),
            visible: Cell::new(true),
            keys: Cell::new(false),
            focus: RefCell::new(None),
            gone: Cell::new(false),
        });
        let (sw, sh) = inner.sized.get();
        inner.send(json!({
            "t": "open",
            "scheme": scheme,
            "entry": source.entry,
            "files": files_json(&source.files),
            "scripts": scripts,
            "background": background,
            "w": sw,
            "h": sh,
            "filters": context.filters.to_string_lossy(),
        }));
        SHOWING.with(|s| s.borrow_mut().push(Rc::downgrade(&inner)));
        Ok(Panel(inner))
    }

    /// Answers the message `id`: its value, or why it's refused.
    pub fn answer(&self, id: i64, answer: Result<Value, String>) {
        let (ok, value) = match answer {
            Ok(v) => (true, v),
            Err(why) => (false, Value::String(why)),
        };
        self.0.send(
            json!({"t": "run", "script": format!("window.__loom_answer({id}, {ok}, {value});")}),
        );
    }

    /// Moves the panel, as the window changes size.
    pub fn set_bounds(&self, bounds: Rect) {
        self.0.at.set(bounds.0);
        self.0.seen.set(bounds.0);
        self.0.size_to(bounds.0[2], bounds.0[3]);
    }

    /// Puts an agent's page at `at`, its place in the window, showing only `seen`, the
    /// part of its place in the chat's view: laid out at its place's size, and drawn cut
    /// to `seen` (`overlay`).
    pub fn place(&self, at: [f32; 4], seen: [f32; 4], _scale: f32) {
        self.0.at.set(at);
        self.0.seen.set(seen);
        self.0.size_to(at[2], at[3]);
    }

    /// Whether it has the keyboard: the person clicked into it, or it was given it.
    pub fn has_keys(&self) -> bool {
        self.0.keys.get()
    }

    /// Gives it the keyboard, as a click into it does.
    pub fn focus(&self) {
        if !self.0.keys.replace(true) {
            self.0.send(json!({"t": "focus", "on": true}));
        }
    }

    /// Gives the keyboard back to the window, if it has it.
    pub fn give_back_keys(&self) {
        if self.0.keys.replace(false) {
            self.0.send(json!({"t": "focus", "on": false}));
        }
    }

    /// Shows or hides it, keeping it as it is. Hidden, it gives the keyboard back.
    pub fn set_visible(&self, visible: bool) {
        if !visible {
            self.give_back_keys();
        }
        if self.0.visible.replace(visible) != visible {
            self.0.send(json!({"t": "visible", "on": visible}));
        }
    }

    /// Puts the app's theme on an agent's page, as panel.rs does.
    pub fn set_theme(&self, dark: bool) {
        let theme = if dark { "dark" } else { "light" };
        self.0.send(json!({"t": "run", "script": format!(
            "document.documentElement && document.documentElement.setAttribute('data-loom-theme', '{theme}');"
        )}));
    }

    /// Opens another page in an agent's page's web view, its `files`, as its `n`th.
    pub fn load(&self, files: Arc<Files>, n: u64) {
        self.0
            .send(json!({"t": "load", "files": files_json(&files), "n": n}));
    }

    /// Asks how big the page is (`PAGE_SIZE`), and gives it to `told`, with which page
    /// it is and whether it's ready, once it answers.
    pub fn measure(&self, told: impl Fn(PageSize, String, bool) + Send + 'static) {
        let n = self.0.number();
        self.0.evals.borrow_mut().insert(
            n,
            Box::new(move |said: String| {
                let v: Value = serde_json::from_str(said.trim()).unwrap_or_default();
                if let Some(s) = v.get("size").and_then(read_size) {
                    let ready = v["ready"].as_bool().unwrap_or(true);
                    told(s, v["load"].as_str().unwrap_or("").to_string(), ready);
                }
            }),
        );
        self.0
            .send(json!({"t": "eval", "n": n, "script": PAGE_SIZE}));
    }

    /// A picture of the page as it's drawn, all of its place, as a PNG, once it's taken.
    pub fn snapshot(&self, done: impl FnOnce(Vec<u8>) + 'static) {
        let n = self.0.number() as u32;
        self.0.shots.borrow_mut().insert(n, Box::new(done));
        self.0.send(json!({"t": "snapshot", "n": n}));
    }
}

/// Where a press, a move or a wheel at `at` in the window is on the page, whose place is
/// `place`.
fn on_page(place: [f32; 4], at: gpui_kit::Point<gpui_kit::Pixels>) -> (f32, f32) {
    (f32::from(at.x) - place[0], f32::from(at.y) - place[1])
}

/// Every panel and page showing, drawn where its web view goes: its latest frame, at
/// its place, cut to the part in view, taking the pointer and, once pressed in, the keys,
/// which go on to its `loom-web`. Part of the window's root, over the chat and under
/// what the app puts over everything, which hides panels and pages as it opens.
pub fn overlay(window: &mut Window, cx: &mut App) -> Div {
    let mut out = div().absolute().top_0().left_0().size_0();
    for p in showing() {
        for old in p.retired.borrow_mut().drain(..) {
            let _ = window.drop_image(old);
        }
        let [sx, sy, sw, sh] = p.seen.get();
        let at = p.at.get();
        let frame = p.frame.borrow().clone();
        let Some(frame) = frame.filter(|_| p.visible.get() && sw > 0.0 && sh > 0.0) else {
            continue;
        };
        let focus = p
            .focus
            .borrow_mut()
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        if p.keys.get() && !focus.is_focused(window) {
            window.focus(&focus, cx);
        }
        let id = Rc::as_ptr(&p) as usize;
        let weak = Rc::downgrade(&p);
        let with = move |f: &dyn Fn(&Inner)| {
            if let Some(p) = weak.upgrade() {
                f(&p);
            }
        };
        let (down, up, up_out, moved, wheel, key_down, key_up, hover) = (
            with.clone(),
            with.clone(),
            with.clone(),
            with.clone(),
            with.clone(),
            with.clone(),
            with.clone(),
            with,
        );
        let held = focus.clone();
        out = out.child(
            div()
                .id(("loom-web", id))
                .absolute()
                .left(px(sx))
                .top(px(sy))
                .w(px(sw))
                .h(px(sh))
                .overflow_hidden()
                .track_focus(&focus)
                .child(
                    img(frame)
                        .absolute()
                        .left(px(at[0] - sx))
                        .top(px(at[1] - sy))
                        .w(px(at[2]))
                        .h(px(at[3]))
                        .object_fit(ObjectFit::Fill),
                )
                .on_any_mouse_down(move |e: &MouseDownEvent, window, cx| {
                    window.focus(&held, cx);
                    down(&|p| {
                        let (x, y) = on_page(p.at.get(), e.position);
                        if !p.keys.replace(true) {
                            p.send(json!({"t": "focus", "on": true}));
                        }
                        p.send(json!({"t": "pointer", "kind": "down", "x": x, "y": y, "button": button(e.button), "clicks": e.click_count, "mods": mods(&e.modifiers)}));
                    });
                    cx.stop_propagation();
                })
                .on_mouse_up(MouseButton::Left, move |e: &MouseUpEvent, _, _| {
                    up(&|p| {
                        let (x, y) = on_page(p.at.get(), e.position);
                        p.send(json!({"t": "pointer", "kind": "up", "x": x, "y": y, "button": button(e.button), "mods": mods(&e.modifiers)}));
                    })
                })
                .on_mouse_up_out(MouseButton::Left, move |e: &MouseUpEvent, _, _| {
                    up_out(&|p| {
                        let (x, y) = on_page(p.at.get(), e.position);
                        p.send(json!({"t": "pointer", "kind": "up", "x": x, "y": y, "button": 1, "mods": mods(&e.modifiers)}));
                    })
                })
                .on_mouse_move(move |e: &MouseMoveEvent, _, _| {
                    moved(&|p| {
                        let (x, y) = on_page(p.at.get(), e.position);
                        p.send(json!({"t": "pointer", "kind": "move", "x": x, "y": y, "mods": mods(&e.modifiers)}));
                    })
                })
                .on_scroll(move |e: &ScrollEvent, _, cx| {
                    wheel(&|p| {
                        let (x, y) = on_page(p.at.get(), e.position);
                        let d = e.delta.pixel_delta(px(20.0));
                        // GPUI's wheel down is a negative y; a page's is a positive one.
                        p.send(json!({"t": "scroll", "x": x, "y": y, "dx": -f32::from(d.x), "dy": -f32::from(d.y), "mods": mods(&e.modifiers)}));
                    });
                    cx.stop_propagation();
                })
                .on_key_down(move |e: &KeyDownEvent, _, cx| {
                    let took = Cell::new(false);
                    key_down(&|p| {
                        if p.keys.get() {
                            let k = &e.keystroke;
                            p.send(json!({"t": "key", "down": true, "key": k.key, "text": k.key_char, "mods": mods(&k.modifiers)}));
                            took.set(true);
                        }
                    });
                    // What the page took, the app doesn't also.
                    if took.get() {
                        cx.stop_propagation();
                    }
                })
                .on_key_up(move |e: &KeyUpEvent, _, _| {
                    key_up(&|p| {
                        if p.keys.get() {
                            let k = &e.keystroke;
                            p.send(json!({"t": "key", "down": false, "key": k.key, "text": k.key_char, "mods": mods(&k.modifiers)}));
                        }
                    })
                })
                .on_hover(move |over: &bool, _, _| {
                    if !*over {
                        hover(&|p| p.send(json!({"t": "pointer", "kind": "leave", "x": 0, "y": 0})));
                    }
                }),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_loom_web_sends_is_read_back() {
        let mut bytes = framed(JSON, br#"{"t":"ready"}"#);
        let mut frame = 2u32.to_le_bytes().to_vec();
        frame.extend(1u32.to_le_bytes());
        frame.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        bytes.extend(framed(FRAME, &frame));
        let mut png = 7u32.to_le_bytes().to_vec();
        png.extend(b"PNG");
        bytes.extend(framed(PNG, &png));
        // A frame whose pixels aren't its size ends what's read.
        let mut short = 2u32.to_le_bytes().to_vec();
        short.extend(2u32.to_le_bytes());
        bytes.extend(framed(FRAME, &short));
        let mut r = std::io::Cursor::new(bytes);
        assert!(matches!(next(&mut r), Some(Came::Json(v)) if v["t"] == "ready"));
        assert!(matches!(next(&mut r), Some(Came::Frame(2, 1, p)) if p.len() == 8));
        assert!(matches!(next(&mut r), Some(Came::Png(7, p)) if p == b"PNG"));
        assert!(next(&mut r).is_none());
    }

    #[test]
    fn files_go_as_base64_and_modifiers_by_name() {
        let mut files = Files::new();
        files.insert("index.html".into(), b"<p>hi</p>".to_vec());
        assert_eq!(files_json(&files), json!({"index.html": "PHA+aGk8L3A+"}));
        let m = Modifiers {
            shift: true,
            platform: true,
            ..Default::default()
        };
        assert_eq!(mods(&m), json!(["shift", "super"]));
        assert_eq!(logical([1.0, 2.0, -3.0, 4.0]), Rect([1.0, 2.0, 0.0, 4.0]));
    }
}
