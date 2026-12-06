//! The web view, offscreen, and the messages to and from loom (main.rs says how they're
//! framed, and desktop/src/panel_linux.rs what each one is).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use webkit2gtk::{SettingsExt, WebViewExt, WebsiteDataManagerExt};
use webkit2gtk_sys as wk;
use wry::http::{header, Request, Response, StatusCode};
use wry::{
    NewWindowResponse, PermissionResponse, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtUnix, WebViewExtUnix,
};

use crate::policy::{mime, CSP, RULES};

/// A panel's files, by path.
type Files = HashMap<String, Vec<u8>>;

/// The kinds of message: a JSON object, a frame of pixels, and a picture of the page
/// as a PNG with the number it was asked for under.
const JSON: u8 = 0;
const FRAME: u8 = 1;
const PNG: u8 = 2;

/// The most a message from loom may be: a panel's files are its largest.
const MOST_IN: usize = 256 << 20;

/// How often it looks at what loom sent and at what the page drew, and how often a
/// frame goes back at most.
const TICK: Duration = Duration::from_millis(8);
const FRAME_EVERY: Duration = Duration::from_millis(16);

/// How far one notch of a wheel scrolls a page in WebKitGTK, in pixels: what a smooth
/// scroll's delta of 1 is.
const NOTCH: f64 = 40.0;

/// A message, framed: its kind, its length and its bytes.
fn framed(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(body.len() + 5);
    m.push(kind);
    m.extend_from_slice(&(body.len() as u32).to_le_bytes());
    m.extend_from_slice(body);
    m
}

/// The next message on `input`: its kind and its bytes, or none once it's closed.
fn next(input: &mut impl Read) -> Option<(u8, Vec<u8>)> {
    let mut head = [0u8; 5];
    input.read_exact(&mut head).ok()?;
    let len = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if len > MOST_IN {
        return None;
    }
    let mut body = vec![0u8; len];
    input.read_exact(&mut body).ok()?;
    Some((head[0], body))
}

/// What goes back to loom, written in order by a thread of its own.
#[derive(Clone)]
struct Out(mpsc::Sender<Vec<u8>>);

impl Out {
    fn json(&self, v: Value) {
        let _ = self.0.send(framed(JSON, v.to_string().as_bytes()));
    }

    fn refused(&self, what: String) {
        self.json(json!({"t": "refused", "what": what}));
    }
}

/// Whether `url` is the panel's own: its origin, then a path or nothing.
fn within(url: &str, origin: &str) -> bool {
    url == origin || url.starts_with(&format!("{origin}/"))
}

/// A file of the panel's, with the policy, or 404: as panel.rs serves one on Windows and
/// the Mac.
fn serve(files: &Files, entry: &str, path: &str) -> Response<std::borrow::Cow<'static, [u8]>> {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { entry } else { path };
    let Some(bytes) = files.get(path) else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_SECURITY_POLICY, CSP)
            .body(std::borrow::Cow::Borrowed(&b""[..]))
            .expect("a response");
    };
    Response::builder()
        .header(header::CONTENT_TYPE, mime(path))
        .header(header::CONTENT_SECURITY_POLICY, CSP)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header("Referrer-Policy", "no-referrer")
        .header("X-DNS-Prefetch-Control", "off")
        .body(std::borrow::Cow::Owned(bytes.clone()))
        .expect("a response")
}

/// The files in a message: each path's bytes, as base64.
fn files_in(v: &Value) -> Files {
    let mut files = Files::new();
    if let Some(m) = v.as_object() {
        for (path, b64) in m {
            if let Some(bytes) = b64
                .as_str()
                .and_then(|s| base64::engine::general_purpose::STANDARD.decode(s).ok())
            {
                files.insert(path.clone(), bytes);
            }
        }
    }
    files
}

/// A scheme a panel may have: `panel-` and letters and digits (panel.rs, `scheme`).
fn fair_scheme(s: &str) -> bool {
    s.strip_prefix("panel-").is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}

/// The page shown, offscreen.
struct Shown {
    window: gtk::OffscreenWindow,
    view: WebView,
    _context: WebContext,
    served: Arc<Mutex<Files>>,
    origin: String,
    entry: String,
    /// It drew since the last frame went back.
    dirty: Rc<Cell<bool>>,
    visible: bool,
    last_frame: Instant,
    /// The mouse buttons down, as GDK's state has them, and whether the pointer is over it.
    buttons: u32,
    inside: bool,
    started: Instant,
}

pub fn run() -> i32 {
    // WebKitGTK draws with a GL context, which an offscreen window hasn't got: without
    // its DMA-BUF renderer and accelerated compositing, it draws on the CPU, into the
    // window, which can then be read.
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
    if let Err(e) = gtk::init() {
        eprintln!("loom-web: GTK didn't start: {e}");
        return 3;
    }
    // On X11, GTK asks X about the pointer over a window that has none of its own, as the
    // offscreen window is, and X answers with an error, which GDK ends the program for. Its
    // windows are never on screen, so X's errors are nothing to it: they're caught for as
    // long as it runs.
    // SAFETY: GDK's own call, after it started, on its thread; the trap is never popped.
    unsafe { gdk::ffi::gdk_error_trap_push() };
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut out = std::io::stdout().lock();
        for m in rx {
            if out.write_all(&m).and_then(|_| out.flush()).is_err() {
                // loom has gone.
                std::process::exit(0);
            }
        }
    });
    let out = Out(tx);
    out.json(json!({"t": "ready"}));
    let inbox: Arc<Mutex<VecDeque<Value>>> = Arc::default();
    let closed = Arc::new(AtomicBool::new(false));
    {
        let (inbox, closed) = (inbox.clone(), closed.clone());
        std::thread::spawn(move || {
            let mut input = std::io::stdin().lock();
            while let Some((kind, body)) = next(&mut input) {
                if kind != JSON {
                    continue;
                }
                if let Ok(v) = serde_json::from_slice::<Value>(&body) {
                    if let Ok(mut q) = inbox.lock() {
                        q.push_back(v);
                    }
                }
            }
            closed.store(true, Ordering::SeqCst);
        });
    }
    let shown: Rc<RefCell<Option<Shown>>> = Rc::default();
    glib::timeout_add_local(TICK, move || {
        if closed.load(Ordering::SeqCst) {
            gtk::main_quit();
            return glib::ControlFlow::Break;
        }
        let came: Vec<Value> = inbox
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default();
        for cmd in came {
            if !handle(&cmd, &shown, &out) {
                gtk::main_quit();
                return glib::ControlFlow::Break;
            }
        }
        if let Some(s) = shown.borrow_mut().as_mut() {
            if s.visible && s.dirty.get() && s.last_frame.elapsed() >= FRAME_EVERY {
                s.dirty.set(false);
                s.last_frame = Instant::now();
                send_frame(s, &out);
            }
        }
        glib::ControlFlow::Continue
    });
    gtk::main();
    0
}

/// Does what loom asked. Gives false when it's to end.
fn handle(cmd: &Value, shown: &Rc<RefCell<Option<Shown>>>, out: &Out) -> bool {
    let t = cmd["t"].as_str().unwrap_or_default();
    if t == "close" {
        return false;
    }
    if t == "open" {
        match open(cmd, out) {
            Ok(s) => *shown.borrow_mut() = Some(s),
            Err(e) => out.json(json!({"t": "failed", "why": e})),
        }
        return true;
    }
    let mut guard = shown.borrow_mut();
    let Some(s) = guard.as_mut() else {
        return true;
    };
    let at = |k: &str| cmd[k].as_f64().unwrap_or(0.0);
    match t {
        "size" => {
            let (w, h) = (at("w").max(1.0) as i32, at("h").max(1.0) as i32);
            s.window.set_size_request(w, h);
            s.window.resize(w, h);
            s.dirty.set(true);
        }
        "visible" => {
            s.visible = cmd["on"].as_bool().unwrap_or(true);
            s.dirty.set(true);
        }
        "run" => {
            let _ = s
                .view
                .evaluate_script(cmd["script"].as_str().unwrap_or_default());
        }
        "eval" => {
            let n = cmd["n"].clone();
            let out = out.clone();
            let _ = s.view.evaluate_script_with_callback(
                cmd["script"].as_str().unwrap_or_default(),
                move |said| out.json(json!({"t": "evaluated", "n": n, "said": said})),
            );
        }
        "load" => {
            if let Ok(mut served) = s.served.lock() {
                *served = files_in(&cmd["files"]);
            }
            let n = cmd["n"].as_u64().unwrap_or(0);
            let _ = s.view.load_url(&format!("{}/{}?{n}", s.origin, s.entry));
        }
        "snapshot" => {
            let n = cmd["n"].as_u64().unwrap_or(0) as u32;
            if let Some(png) = s
                .window
                .pixbuf()
                .and_then(|p| p.save_to_bufferv("png", &[]).ok())
            {
                let mut body = n.to_le_bytes().to_vec();
                body.extend_from_slice(&png);
                let _ = out.0.send(framed(PNG, &body));
            }
        }
        "focus" => focus(s, cmd["on"].as_bool().unwrap_or(false)),
        "pointer" => pointer(s, cmd),
        "scroll" => scroll(s, at("x"), at("y"), at("dx"), at("dy"), mods(cmd)),
        "key" => key(s, cmd),
        _ => {}
    }
    true
}

/// Shows the panel `cmd` describes, offscreen, held as on every system.
fn open(cmd: &Value, out: &Out) -> Result<Shown, String> {
    let scheme = cmd["scheme"].as_str().unwrap_or_default().to_string();
    if !fair_scheme(&scheme) {
        return Err(format!("{scheme} isn't a panel's scheme"));
    }
    let origin = format!("{scheme}://localhost");
    let entry = cmd["entry"]
        .as_str()
        .unwrap_or_default()
        .trim_start_matches('/')
        .to_string();
    let entry_file = entry.split('?').next().unwrap_or("").to_string();
    let served = Arc::new(Mutex::new(files_in(&cmd["files"])));
    let (w, h) = (
        cmd["w"].as_f64().unwrap_or(1.0).max(1.0) as i32,
        cmd["h"].as_f64().unwrap_or(1.0).max(1.0) as i32,
    );
    let filters = cmd["filters"].as_str().map(std::path::PathBuf::from);
    // The rule list, compiled before the web view loads anything.
    let rules = rule_list(filters)?;

    let window = gtk::OffscreenWindow::new();
    window.set_default_size(w, h);
    window.set_size_request(w, h);
    let holder = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.add(&holder);
    let mut context = WebContext::new(None);
    let serve_files = {
        let files = served.clone();
        move |_: wry::WebViewId, req: Request<Vec<u8>>| {
            let files = files.lock().map(|f| f.clone()).unwrap_or_default();
            serve(&files, &entry_file, req.uri().path())
        }
    };
    let navigated = {
        let (out, origin) = (out.clone(), origin.clone());
        move |url: String| {
            let ok = within(&url, &origin);
            if !ok {
                out.refused(format!("navigate {url}"));
            }
            ok
        }
    };
    let windows = {
        let out = out.clone();
        move |url: String, _| {
            out.refused(format!("window {url}"));
            NewWindowResponse::Deny
        }
    };
    let downloads = {
        let out = out.clone();
        move |url: String, _: &mut std::path::PathBuf| {
            out.refused(format!("download {url}"));
            false
        }
    };
    // What the page says through `window.ipc`, with where it came from, which loom
    // checks and reads (panel_common.rs).
    let messages = {
        let out = out.clone();
        move |req: Request<String>| {
            out.json(json!({"t": "message", "from": req.uri().to_string(), "body": req.body()}));
        }
    };
    let mut builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol(scheme.clone(), serve_files)
        .with_url(format!("{origin}/{entry}"))
        .with_navigation_handler(navigated)
        .with_new_window_req_handler(windows)
        .with_download_started_handler(downloads)
        .with_permission_handler(|_| PermissionResponse::Deny)
        .with_drag_drop_handler(|_| true)
        .with_ipc_handler(messages)
        .with_incognito(true)
        .with_focused(false)
        .with_devtools(false)
        .with_clipboard(false)
        .with_hotkeys_zoom(false)
        .with_autoplay(false);
    for script in cmd["scripts"].as_array().into_iter().flatten() {
        if let Some(s) = script.as_str() {
            builder = builder.with_initialization_script_for_main_only(s, false);
        }
    }
    if let Some(c) = cmd["background"].as_array() {
        let n = |i: usize| c.get(i).and_then(Value::as_u64).unwrap_or(255) as u8;
        builder = builder.with_background_color((n(0), n(1), n(2), n(3)));
    }
    let view = builder.build_gtk(&holder).map_err(|e| e.to_string())?;
    harden(&view.webview(), &rules);
    let dirty = Rc::new(Cell::new(true));
    {
        let dirty = dirty.clone();
        window.connect_damage_event(move |_, _| {
            dirty.set(true);
            false
        });
    }
    window.show_all();
    Ok(Shown {
        window,
        view,
        _context: context,
        served,
        origin,
        entry,
        dirty,
        visible: true,
        last_frame: Instant::now(),
        buttons: 0,
        inside: false,
        started: Instant::now(),
    })
}

/// The rule list, compiled: WebKit's, which the web view's content manager takes.
struct RuleList(*mut wk::WebKitUserContentFilter);

impl Drop for RuleList {
    fn drop(&mut self) {
        // SAFETY: the filter WebKit gave, with this one reference of ours.
        unsafe { wk::webkit_user_content_filter_unref(self.0) }
    }
}

/// What WebKit's compiler answered, filled in by `compiled`.
type Compiling = RefCell<Option<Result<RuleList, String>>>;

/// WebKit's answer to `rule_list`'s save.
///
/// # Safety
/// Called by GIO with the store `rule_list` saved through, and `data` its `Compiling`,
/// which lives until the answer has come.
unsafe extern "C" fn compiled(
    store: *mut glib::gobject_ffi::GObject,
    result: *mut gtk::gio::ffi::GAsyncResult,
    data: glib::ffi::gpointer,
) {
    unsafe {
        let mut error: *mut glib::ffi::GError = std::ptr::null_mut();
        let filter =
            wk::webkit_user_content_filter_store_save_finish(store.cast(), result, &mut error);
        let answer = if filter.is_null() {
            let why = if error.is_null() {
                String::from("WebKit didn't compile the rule list")
            } else {
                let e: glib::Error = glib::translate::from_glib_full(error);
                e.to_string()
            };
            Err(why)
        } else {
            Ok(RuleList(filter))
        };
        *(*(data as *const Compiling)).borrow_mut() = Some(answer);
    }
}

/// The rule list (`RULES`), compiled into `dir`, or a folder of its own for this run,
/// waiting for WebKit as it does.
fn rule_list(dir: Option<std::path::PathBuf>) -> Result<RuleList, String> {
    let dir = dir.unwrap_or_else(|| {
        std::env::temp_dir().join(format!("loom-web-rules-{}", std::process::id()))
    });
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path =
        std::ffi::CString::new(dir.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let done: Box<Compiling> = Box::default();
    let rules = glib::Bytes::from(RULES.as_bytes());
    // SAFETY: a store made and released here, saved through once with `done`, which
    // lives past its answer: the loop below runs until it comes, or gives up, and then
    // `done` is leaked rather than freed under a save still running.
    unsafe {
        let store = wk::webkit_user_content_filter_store_new(path.as_ptr());
        wk::webkit_user_content_filter_store_save(
            store,
            c"panels".as_ptr(),
            rules.to_glib_none().0,
            std::ptr::null_mut(),
            Some(compiled),
            (&*done as *const Compiling).cast_mut().cast(),
        );
        let context = glib::MainContext::default();
        let until = Instant::now() + Duration::from_secs(20);
        while done.borrow().is_none() && Instant::now() < until {
            context.iteration(true);
        }
        glib::gobject_ffi::g_object_unref(store.cast());
        let answer = done.borrow_mut().take();
        match answer {
            Some(a) => a,
            None => {
                std::mem::forget(done);
                Err("WebKit didn't compile the rule list in time".into())
            }
        }
    }
}

/// What WebKitGTK gives the page past what wry sets: the rule list, a proxy that isn't
/// there for every request, and none of its own reaching out: no DNS prefetching, WebRTC,
/// media capture, WebGL, local storage or databases, no page cache, and no windows a
/// script opens.
fn harden(view: &webkit2gtk::WebView, rules: &RuleList) {
    if let Some(m) = view.user_content_manager() {
        // SAFETY: the web view's content manager, and the compiled rule list, which it
        // takes a reference to.
        unsafe { wk::webkit_user_content_manager_add_filter(m.to_glib_none().0, rules.0) }
    }
    if let Some(data) = view.website_data_manager() {
        let mut proxy = webkit2gtk::NetworkProxySettings::new(Some("http://127.0.0.1:9"), &[]);
        data.set_network_proxy_settings(webkit2gtk::NetworkProxyMode::Custom, Some(&mut proxy));
    }
    if let Some(s) = WebViewExt::settings(view) {
        s.set_enable_dns_prefetching(false);
        s.set_enable_webrtc(false);
        s.set_enable_media_stream(false);
        s.set_enable_webgl(false);
        s.set_enable_html5_local_storage(false);
        s.set_enable_html5_database(false);
        s.set_enable_page_cache(false);
        s.set_javascript_can_open_windows_automatically(false);
        s.set_hardware_acceleration_policy(webkit2gtk::HardwareAccelerationPolicy::Never);
    }
}

/// What the page shows now, back to loom as a frame of BGRA pixels, as GPUI takes them.
fn send_frame(s: &Shown, out: &Out) {
    let Some(p) = s.window.pixbuf() else {
        return;
    };
    let (w, h) = (p.width().max(0) as usize, p.height().max(0) as usize);
    let (n, stride) = (p.n_channels() as usize, p.rowstride().max(0) as usize);
    let bytes = p.read_pixel_bytes();
    let src: &[u8] = &bytes;
    let mut body = Vec::with_capacity(8 + w * h * 4);
    body.extend_from_slice(&(w as u32).to_le_bytes());
    body.extend_from_slice(&(h as u32).to_le_bytes());
    for y in 0..h {
        for x in 0..w {
            let i = y * stride + x * n;
            let Some(px) = src.get(i..i + n.min(4)) else {
                body.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            };
            let a = if n >= 4 { px[3] } else { 255 };
            body.extend_from_slice(&[px[2], px[1], px[0], a]);
        }
    }
    let _ = out.0.send(framed(FRAME, &body));
}

/// GDK's state for the modifiers loom says are down.
fn mods(cmd: &Value) -> u32 {
    let has = |k: &str| {
        cmd["mods"]
            .as_array()
            .is_some_and(|m| m.iter().any(|x| x.as_str() == Some(k)))
    };
    let mut state = gdk::ModifierType::empty();
    if has("shift") {
        state |= gdk::ModifierType::SHIFT_MASK;
    }
    if has("control") {
        state |= gdk::ModifierType::CONTROL_MASK;
    }
    if has("alt") {
        state |= gdk::ModifierType::MOD1_MASK;
    }
    if has("super") {
        state |= gdk::ModifierType::SUPER_MASK;
    }
    state.bits()
}

/// The time an event happened, as GDK counts it.
fn time(s: &Shown) -> u32 {
    s.started.elapsed().as_millis() as u32
}

fn seat() -> Option<gdk::Seat> {
    gdk::Display::default()?.default_seat()
}

/// Hands `ev`, made here, to GTK as if it came from the system, and frees it.
///
/// # Safety
/// `ev` is an event `gdk_event_new` made, whose window holds a reference of its own.
unsafe fn dispatch(ev: *mut gdk::ffi::GdkEvent, device: Option<gdk::Device>) {
    unsafe {
        if let Some(d) = device {
            gdk::ffi::gdk_event_set_device(ev, d.to_glib_none().0);
        }
        gtk::ffi::gtk_main_do_event(ev);
        gdk::ffi::gdk_event_free(ev);
    }
}

/// The web view's own GDK window, which pointer events go to.
fn view_window(s: &Shown) -> Option<gdk::Window> {
    s.view.webview().window()
}

/// A press, a release or a move of the pointer, at x, y in the page's pixels.
fn pointer(s: &mut Shown, cmd: &Value) {
    let Some(win) = view_window(s) else {
        return;
    };
    let (x, y) = (
        cmd["x"].as_f64().unwrap_or(0.0),
        cmd["y"].as_f64().unwrap_or(0.0),
    );
    let kind = cmd["kind"].as_str().unwrap_or_default();
    let button = cmd["button"].as_u64().unwrap_or(1).clamp(1, 3) as u32;
    let mask = |b: u32| 1u32 << (7 + b);
    let state = mods(cmd) | s.buttons;
    let t = time(s);
    let pointer = seat().and_then(|seat| seat.pointer());
    if !s.inside && kind != "leave" {
        crossing(&win, gdk::ffi::GDK_ENTER_NOTIFY, x, y, t, pointer.clone());
        s.inside = true;
    }
    // SAFETY: events made here, each with its own reference to the window, handed to
    // GTK and freed (`dispatch`), on GTK's thread.
    unsafe {
        match kind {
            "down" | "up" => {
                let down = kind == "down";
                let types: &[gdk::ffi::GdkEventType] = match (down, cmd["clicks"].as_u64()) {
                    (true, Some(2)) => &[
                        gdk::ffi::GDK_BUTTON_PRESS,
                        gdk::ffi::GDK_DOUBLE_BUTTON_PRESS,
                    ],
                    (true, Some(3)) => &[
                        gdk::ffi::GDK_BUTTON_PRESS,
                        gdk::ffi::GDK_TRIPLE_BUTTON_PRESS,
                    ],
                    (true, _) => &[gdk::ffi::GDK_BUTTON_PRESS],
                    (false, _) => &[gdk::ffi::GDK_BUTTON_RELEASE],
                };
                for &ty in types {
                    let ev = gdk::ffi::gdk_event_new(ty);
                    let b = &mut *(ev as *mut gdk::ffi::GdkEventButton);
                    b.window = win.to_glib_full();
                    b.send_event = 1;
                    b.time = t;
                    b.x = x;
                    b.y = y;
                    b.x_root = x;
                    b.y_root = y;
                    b.state = state;
                    b.button = button;
                    dispatch(ev, pointer.clone());
                }
                if down {
                    s.buttons |= mask(button);
                    focus(s, true);
                } else {
                    s.buttons &= !mask(button);
                }
            }
            "move" => {
                let ev = gdk::ffi::gdk_event_new(gdk::ffi::GDK_MOTION_NOTIFY);
                let m = &mut *(ev as *mut gdk::ffi::GdkEventMotion);
                m.window = win.to_glib_full();
                m.send_event = 1;
                m.time = t;
                m.x = x;
                m.y = y;
                m.x_root = x;
                m.y_root = y;
                m.state = state;
                dispatch(ev, pointer);
            }
            "leave" if s.inside => {
                crossing(&win, gdk::ffi::GDK_LEAVE_NOTIFY, x, y, t, pointer);
                s.inside = false;
            }
            _ => {}
        }
    }
}

/// The pointer coming over the page, or leaving it.
fn crossing(
    win: &gdk::Window,
    ty: gdk::ffi::GdkEventType,
    x: f64,
    y: f64,
    t: u32,
    pointer: Option<gdk::Device>,
) {
    // SAFETY: as in `pointer`.
    unsafe {
        let ev = gdk::ffi::gdk_event_new(ty);
        let c = &mut *(ev as *mut gdk::ffi::GdkEventCrossing);
        c.window = win.to_glib_full();
        c.send_event = 1;
        c.time = t;
        c.x = x;
        c.y = y;
        c.x_root = x;
        c.y_root = y;
        c.mode = gdk::ffi::GDK_CROSSING_NORMAL;
        c.detail = gdk::ffi::GDK_NOTIFY_ANCESTOR;
        dispatch(ev, pointer);
    }
}

/// A turn of the wheel at x, y: `dx` and `dy` in pixels, down and right positive.
fn scroll(s: &mut Shown, x: f64, y: f64, dx: f64, dy: f64, state: u32) {
    let Some(win) = view_window(s) else {
        return;
    };
    let t = time(s);
    let pointer = seat().and_then(|seat| seat.pointer());
    // SAFETY: as in `pointer`.
    unsafe {
        let ev = gdk::ffi::gdk_event_new(gdk::ffi::GDK_SCROLL);
        let e = &mut *(ev as *mut gdk::ffi::GdkEventScroll);
        e.window = win.to_glib_full();
        e.send_event = 1;
        e.time = t;
        e.x = x;
        e.y = y;
        e.x_root = x;
        e.y_root = y;
        e.state = state | s.buttons;
        e.direction = gdk::ffi::GDK_SCROLL_SMOOTH;
        e.delta_x = dx / NOTCH;
        e.delta_y = dy / NOTCH;
        dispatch(ev, pointer);
    }
}

/// Gives the page the keyboard, or takes it away, as the window's focus coming in or
/// going out does.
fn focus(s: &mut Shown, on: bool) {
    let Some(win) = s.window.window() else {
        return;
    };
    if on {
        s.view.webview().grab_focus();
    }
    let keyboard = seat().and_then(|seat| seat.keyboard());
    // SAFETY: as in `pointer`.
    unsafe {
        let ev = gdk::ffi::gdk_event_new(gdk::ffi::GDK_FOCUS_CHANGE);
        let f = &mut *(ev as *mut gdk::ffi::GdkEventFocus);
        f.window = win.to_glib_full();
        f.send_event = 1;
        f.in_ = i16::from(on);
        dispatch(ev, keyboard);
    }
}

/// GDK's key value for a key as GPUI names it (`key`), or the character it typed
/// (`text`).
pub fn keyval(key: &str, text: Option<&str>) -> Option<u32> {
    let named = match key {
        "enter" => 0xff0d,
        "backspace" => 0xff08,
        "tab" => 0xff09,
        "escape" => 0xff1b,
        "delete" => 0xffff,
        "insert" => 0xff63,
        "left" => 0xff51,
        "up" => 0xff52,
        "right" => 0xff53,
        "down" => 0xff54,
        "home" => 0xff50,
        "end" => 0xff57,
        "pageup" => 0xff55,
        "pagedown" => 0xff56,
        "space" => 0x20,
        "shift" => 0xffe1,
        "control" => 0xffe3,
        "alt" => 0xffe9,
        "platform" | "super" => 0xffeb,
        _ => 0,
    };
    if named != 0 {
        return Some(named);
    }
    if let Some(n) = key.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        if (1..=24).contains(&n) {
            return Some(0xffbe + n - 1);
        }
    }
    let one = |s: &str| {
        let mut c = s.chars();
        let first = c.next()?;
        c.next().is_none().then_some(first)
    };
    let c = text.and_then(one).or_else(|| one(key))?;
    // Latin-1 is its own key value; everything else is Unicode's, with 0x01000000 set.
    Some(match c as u32 {
        n @ 0x20..=0x7e | n @ 0xa0..=0xff => n,
        n => 0x0100_0000 | n,
    })
}

/// A key going down or up, as GPUI names it, with the text it types.
fn key(s: &mut Shown, cmd: &Value) {
    let Some(win) = s.window.window() else {
        return;
    };
    let text = cmd["text"].as_str();
    let Some(kv) = keyval(cmd["key"].as_str().unwrap_or_default(), text) else {
        return;
    };
    let down = cmd["down"].as_bool().unwrap_or(true);
    let t = time(s);
    // The key the keyboard has for it, which GTK's input method looks at.
    let code = gdk::Keymap::for_display(&win.display())
        .and_then(|k| k.entries_for_keyval(kv).first().map(|e| e.keycode() as u16))
        .unwrap_or(0);
    let keyboard = seat().and_then(|seat| seat.keyboard());
    // SAFETY: as in `pointer`; the string is GLib's own copy, which the event frees.
    unsafe {
        let ev = gdk::ffi::gdk_event_new(if down {
            gdk::ffi::GDK_KEY_PRESS
        } else {
            gdk::ffi::GDK_KEY_RELEASE
        });
        let k = &mut *(ev as *mut gdk::ffi::GdkEventKey);
        k.window = win.to_glib_full();
        k.send_event = 1;
        k.time = t;
        k.state = mods(cmd);
        k.keyval = kv;
        k.hardware_keycode = code;
        let typed = if down { text.unwrap_or("") } else { "" };
        let typed = std::ffi::CString::new(typed).unwrap_or_default();
        k.length = typed.as_bytes().len() as i32;
        k.string = glib::ffi::g_strdup(typed.as_ptr());
        dispatch(ev, keyboard);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_framed_and_read_back() {
        let mut bytes = framed(JSON, b"{\"t\":\"ready\"}");
        bytes.extend(framed(FRAME, &[1, 2, 3]));
        let mut r = std::io::Cursor::new(bytes);
        assert_eq!(next(&mut r), Some((JSON, b"{\"t\":\"ready\"}".to_vec())));
        assert_eq!(next(&mut r), Some((FRAME, vec![1, 2, 3])));
        assert_eq!(next(&mut r), None);
        // Longer than a panel's files may be.
        let mut huge = vec![JSON];
        huge.extend(((MOST_IN + 1) as u32).to_le_bytes());
        assert_eq!(next(&mut std::io::Cursor::new(huge)), None);
    }

    #[test]
    fn only_a_panels_scheme_and_files_are_its() {
        assert!(fair_scheme("panel-board2"));
        for s in [
            "http",
            "panel-",
            "panel-A",
            "panel-a.b",
            "file",
            "panel-a/b",
        ] {
            assert!(!fair_scheme(s), "{s}");
        }
        let o = "panel-a://localhost";
        assert!(within("panel-a://localhost/index.html", o));
        assert!(!within("panel-a://localhost.evil.com/x", o));
        let mut files = Files::new();
        files.insert("index.html".into(), b"<p>hi</p>".to_vec());
        let r = serve(&files, "index.html", "/");
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CONTENT_SECURITY_POLICY], CSP);
        assert_eq!(
            serve(&files, "index.html", "/../x").status(),
            StatusCode::NOT_FOUND
        );
        let b64 = base64::engine::general_purpose::STANDARD.encode(b"<p>hi</p>");
        assert_eq!(files_in(&json!({"index.html": b64, "bad": 3})), files);
    }

    #[test]
    fn keys_are_gdks() {
        assert_eq!(keyval("enter", None), Some(0xff0d));
        assert_eq!(keyval("a", Some("a")), Some(0x61));
        assert_eq!(keyval("a", Some("A")), Some(0x41));
        assert_eq!(keyval("f5", None), Some(0xffc2));
        assert_eq!(keyval("e", Some("é")), Some(0xe9));
        assert_eq!(keyval("x", Some("✓")), Some(0x0100_2713));
        assert_eq!(keyval("unknown", None), None);
    }
}
