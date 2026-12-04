//! Panels (docs/plugins.md, "The panel sandbox"): a plugin's small web app, in a web view
//! of its own laid over the window. A panel is code an agent wrote, or someone
//! else did, so it's walled off: it loads from a scheme and origin of its own,
//! reaches no network, keeps nothing in the web view, and talks to the app only
//! through one door, whose messages the app checks.

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use raw_window_handle::HasWindowHandle;
use serde_json::{json, Value};
use wry::http::{header, Request, Response, StatusCode};
use wry::{NewWindowResponse, PermissionResponse, WebView, WebViewBuilder};
pub use wry::{Rect, WebContext};

use crate::model::PageSize;

/// A panel's files, by path, as its plugin has them.
pub type Files = HashMap<String, Vec<u8>>;

/// The content security policy every page of a panel comes with: its own files,
/// its inline scripts and styles, and nothing from anywhere else. No fetch, no
/// frames, no workers, no forms. And sandboxed, with scripts: the page's origin is
/// no one's, and so is each blank frame's it makes, which it can't reach into, so
/// a frame the prelude doesn't run in (WKWebView's) lends it nothing.
pub const CSP: &str = "default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; connect-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; object-src 'none'; manifest-src 'none'; form-action 'none'; base-uri 'none'; sandbox allow-scripts";

/// The browser's own settings, for every panel. Past the policy and the request
/// filter, HTTP gets nowhere either: every request goes to a proxy that isn't
/// there, and no host name is looked up. wry's own defaults come first. WebRTC
/// ignores the proxy, and WebView2 has no switch for it (Chrome's
/// --force-webrtc-ip-handling-policy does nothing there), so the prelude takes it
/// away, in every frame.
#[cfg(windows)]
const BROWSER_ARGS: &str = concat!(
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
    " --proxy-server=http://127.0.0.1:9 --proxy-bypass-list=<-loopback>",
    " --host-resolver-rules=\"MAP * ~NOTFOUND\"",
    " --disable-background-networking --no-pings --dns-prefetch-disable",
);

/// Runs before a panel's own scripts, in every frame that loads (WKWebView leaves out
/// a blank frame, which the policy's sandbox keeps the page out of): turns off the web
/// view's storage (a panel's data is the instance's, through the door) and WebRTC,
/// and gives the panel `loom.send(op, args)`, the door, which answers with a promise.
const PRELUDE: &str = r#"(() => {
  const off = (o, k) => { try { Object.defineProperty(o, k, { get() { throw new Error("A panel keeps its data through loom.send."); }, configurable: false }); } catch (e) {} };
  for (const k of ["localStorage", "sessionStorage", "indexedDB", "caches", "openDatabase", "RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel"]) off(window, k);
  off(navigator, "serviceWorker");
  const post = (window.chrome && window.chrome.webview) ? (m) => window.chrome.webview.postMessage(m) : (m) => window.ipc.postMessage(m);
  // An agent's page has no door. It sits in the chat, so a wheel goes on to the chat's,
  // where it is and how far and nothing else, unless a box the page made scroll keeps
  // it (design/wheel.js, LOO-483).
  if (!DOOR) {
    const keeps = KEEPS;
    addEventListener("wheel", (e) => {
      if (Math.abs(e.deltaY) < Math.abs(e.deltaX)) return;
      if (keeps(e.target, e.deltaY < 0)) return;
      post(JSON.stringify({ wheel: [e.deltaX, e.deltaY, e.deltaMode, e.clientX, e.clientY] }));
    }, { passive: true, capture: true });
    // And its size, as the script loom puts in it says it as it changes
    // (design/page.js): how tall it is, at what width, and how wide what's drawn is;
    // and whether it's ready, loaded with its pictures and fonts, as a page made before
    // the script said so only once it was doesn't (LOO-482).
    // Ready is loaded, its pictures and fonts in, and nothing in it changed for a
    // moment, as a script that fills it after it loads does; or a while since it began.
    // Once ready, it stays so.
    let loaded = 0, changed = 0, was = false;
    addEventListener("load", () => { loaded = performance.now(); }, { once: true });
    const watch = () => new MutationObserver(() => { changed = performance.now(); }).observe(document.documentElement, { subtree: true, childList: true, characterData: true, attributes: true });
    if (document.readyState === "loading") addEventListener("DOMContentLoaded", watch, { once: true }); else watch();
    const ready = () => (was ||= (loaded > 0 && performance.now() - Math.max(loaded, changed) > 300 && (!document.fonts || document.fonts.status === "loaded") && [...document.images].every((i) => i.complete)) || performance.now() > 2500);
    Object.defineProperty(window, "__loom_ready", { value: ready, configurable: false, writable: false });
    Object.defineProperty(window, "__loom_tell", { value: (s) => post(JSON.stringify({ size: s, load: location.search, ready: ready() })), configurable: false, writable: false });
    return;
  }
  const waiting = new Map();
  let next = 1;
  Object.defineProperty(window, "__loom_answer", { value: (id, ok, value) => {
    const w = waiting.get(id);
    if (!w) return;
    waiting.delete(id);
    if (ok) w.resolve(value); else w.reject(new Error(value));
  }, configurable: false, writable: false });
  Object.defineProperty(window, "loom", { value: Object.freeze({
    send(op, args) {
      const id = next++;
      post(JSON.stringify({ id, op: String(op), args: args === undefined ? {} : args }));
      return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
    },
  }), configurable: false, writable: false });
})();"#;

/// Runs after the prelude: a click on a link out of the panel does nothing, since
/// WKWebView connects to the link's host as it's clicked, before the policy, the
/// sandbox or the rule list see anything, and around the proxy for this computer and
/// its network. A capturing listener cancels it: on the window, on every shadow root
/// the page attaches, and around a click the page sends into a tree of its own.
/// Everything it uses is taken before the page's scripts run. `HOME` is the panel's
/// origin and a slash.
const LINKS: &str = r#"(() => {
  const home = HOME;
  const apply = Reflect.apply;
  const getter = (o, k) => Object.getOwnPropertyDescriptor(o, k).get;
  const pathOf = Event.prototype.composedPath;
  const cancel = Event.prototype.preventDefault;
  const starts = String.prototype.startsWith;
  const hrefs = [getter(HTMLAnchorElement.prototype, "href"), getter(HTMLAreaElement.prototype, "href")];
  const listen = EventTarget.prototype.addEventListener;
  const unlisten = EventTarget.prototype.removeEventListener;
  const rootOf = Node.prototype.getRootNode;
  const click = HTMLElement.prototype.click;
  const dispatch = EventTarget.prototype.dispatchEvent;
  const attach = Element.prototype.attachShadow;
  const internalsRoot = window.ElementInternals ? getter(ElementInternals.prototype, "shadowRoot") : null;
  const doc = document;
  const out = (node) => {
    for (let i = 0; i < 2; i++) {
      let url;
      try { url = apply(hrefs[i], node, []); } catch (e) { continue; }
      return url !== "" && !apply(starts, url, [home]) && !apply(starts, url, ["javascript:"]);
    }
    return false;
  };
  const guard = (e) => {
    let stop = true;
    try {
      const path = apply(pathOf, e, []);
      stop = false;
      for (let i = 0; i < path.length; i++) if (out(path[i])) stop = true;
    } catch (x) { stop = true; }
    if (stop) apply(cancel, e, []);
  };
  const watch = (t) => { apply(listen, t, ["click", guard, true]); apply(listen, t, ["auxclick", guard, true]); };
  const unwatch = (t) => { apply(unlisten, t, ["click", guard, true]); apply(unlisten, t, ["auxclick", guard, true]); };
  watch(window);
  const around = (target, f) => {
    let own = null, top = null;
    try { own = apply(rootOf, target, []); top = apply(rootOf, target, [{ composed: true }]); } catch (e) {}
    if (own === doc) own = null;
    if (top === doc || top === own) top = null;
    if (own) watch(own);
    if (top) watch(top);
    try { return f(); } finally { if (own) unwatch(own); if (top) unwatch(top); }
  };
  const put = (o, k, v) => Object.defineProperty(o, k, { value: v, writable: false, configurable: false });
  put(HTMLElement.prototype, "click", function click_() { return around(this, () => apply(click, this, [])); });
  put(EventTarget.prototype, "dispatchEvent", function dispatchEvent(ev) { return around(this, () => apply(dispatch, this, [ev])); });
  put(Element.prototype, "attachShadow", function attachShadow(init) { const r = apply(attach, this, [init]); watch(r); return r; });
  if (internalsRoot) Object.defineProperty(ElementInternals.prototype, "shadowRoot", { get() { const r = apply(internalsRoot, this, []); if (r) watch(r); return r; }, configurable: false });
})();"#;

/// The prelude and the link guard for a panel whose origin is `origin`: with the door,
/// or, for an agent's page, which has none, without it.
/// Whether an agent's page keeps a wheel rather than passing it on to the chat
/// (design/wheel.js), a function of the wheel's target and whether it turns up.
const WHEEL: &str = include_str!("../../design/wheel.js");

fn prelude(origin: &str, door: bool) -> String {
    let home = serde_json::to_string(&format!("{origin}/")).unwrap_or_default();
    format!(
        "{}\n{}",
        PRELUDE
            .replacen("DOOR", if door { "true" } else { "false" }, 1)
            .replacen("KEEPS", WHEEL.trim(), 1),
        LINKS.replacen("HOME", &home, 1)
    )
}

/// An agent's page's size, `[height, width, content]` in CSS pixels, as the script loom
/// puts in it says it (design/page.js), or, for a page kept before it had one, its root's
/// height at all of the web view's width; with which page it is (`Panel::load`).
const PAGE_SIZE: &str = "({ size: window.__loom_size ? window.__loom_size() : [Math.ceil(document.documentElement.getBoundingClientRect().height), innerWidth, innerWidth], load: location.search, ready: window.__loom_ready ? window.__loom_ready() : document.readyState === 'complete' })";

/// A message through the door: what the panel asks the app for.
#[derive(Debug, Clone)]
pub struct Message {
    pub id: i64,
    pub op: String,
    pub args: Value,
}

/// A panel on screen. It goes when this is dropped.
pub struct Panel {
    view: WebView,
    /// On a Mac, the view an agent's page's web view sits in, which cuts it to the part
    /// of its place in the chat's view (`Panel::place`).
    #[cfg(target_os = "macos")]
    clip: Option<objc2::rc::Retained<objc2_app_kit::NSView>>,
    /// What it serves, its origin and the page it opens on, for an agent's page's web
    /// view kept for another page (`load`).
    served: Arc<std::sync::Mutex<Arc<Files>>>,
    origin: String,
    entry: String,
}

/// Whether an agent's page's web view can be cut to the part of its place in the chat's
/// view (`Panel::place`), so it shows while only some of it is in view: on Windows and
/// the Mac.
pub const CLIPS: bool = cfg!(any(windows, target_os = "macos"));

impl Drop for Panel {
    fn drop(&mut self) {
        // A web view that goes with the keyboard leaves it nowhere: the window has it.
        self.give_back_keys();
        // The web view goes with wry's; the view it sat in is the panel's own.
        #[cfg(target_os = "macos")]
        if let Some(clip) = &self.clip {
            clip.removeFromSuperview();
        }
    }
}

/// Gives the keyboard to loom's own window, `handle` (`crate::shell::hwnd`), where a web
/// view in it has it, or nothing does: on each press of a mouse button on the window
/// (LOO-472). On Windows a click into a page's or a panel's web view gives that web view
/// the keyboard, and a click back on the window doesn't take it back, as the window never
/// asks for it: only activating the window again did, so the composer took no typing
/// until the app was minimised and opened. On a Mac, the window's view is made its first
/// responder again.
pub fn take_keys(handle: isize) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
        let me = handle as HWND;
        // SAFETY: the window's own handle, on its thread, which a press on it came to.
        unsafe {
            if keys_elsewhere(GetFocus() as isize, handle) {
                SetFocus(me);
            }
        }
    }
    #[cfg(target_os = "macos")]
    mac::take_keys(handle);
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = handle;
}

/// Whether the keyboard is somewhere other than the window `me`, while `focus` has it: in
/// a web view in it, or nowhere. Windows' (a Mac asks its views).
#[cfg(any(windows, test))]
fn keys_elsewhere(focus: isize, me: isize) -> bool {
    me != 0 && focus != me
}

/// The origin a panel's pages have: its scheme's, which no other panel shares.
pub fn origin(scheme: &str) -> String {
    if cfg!(windows) {
        format!("http://{scheme}.localhost")
    } else {
        format!("{scheme}://localhost")
    }
}

/// A panel's scheme, from its plugin's id: `panel-` and the id's letters and digits.
pub fn scheme(id: &str) -> String {
    let safe: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    format!("panel-{safe}")
}

/// The web views' own folder: in the app's data folder, where it can write. Every
/// panel shares it, and keeps nothing in it, as each one is in private mode.
pub fn context(data: &std::path::Path) -> WebContext {
    WebContext::new(Some(data.join("panels")))
}

/// What a panel shows: its plugin's id, its files, and the page it starts at (which
/// may have a query); and whether it has the door, which an agent's page doesn't.
pub struct Source {
    pub id: String,
    pub files: Arc<Files>,
    pub entry: String,
    pub door: bool,
    /// For an agent's page, the app's theme, dark or not, which it starts in.
    pub theme: Option<bool>,
}

/// Puts the app's theme on an agent's page as it loads, before it's drawn.
fn theme_script(dark: bool) -> String {
    let theme = if dark { "dark" } else { "light" };
    format!(
        "(() => {{ const set = () => {{ if (document.documentElement) document.documentElement.setAttribute('data-loom-theme', '{theme}'); }}; set(); document.addEventListener('readystatechange', set); }})();"
    )
}

/// The background a page's web view has before the page draws, the theme's own.
fn background(dark: bool) -> (u8, u8, u8, u8) {
    let c = if dark {
        crate::tokens::color_dark::BG
    } else {
        crate::tokens::color_light::BG
    };
    ((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}

impl Panel {
    /// Shows `source` over `window`, at `bounds`. Each message through the door comes
    /// to `door`; anything refused (a request outside the panel, a navigation, a
    /// window, a permission, a download, a message that isn't one) comes to
    /// `refused`, said in a few words.
    pub fn open(
        window: &impl HasWindowHandle,
        context: &mut WebContext,
        source: &Source,
        bounds: Rect,
        door: impl Fn(Message) + 'static,
        refused: impl Fn(String) + 'static,
    ) -> Result<Panel, String> {
        let scheme = scheme(&source.id);
        let origin = origin(&scheme);
        #[cfg(target_os = "macos")]
        let config = mac::configuration(context.data_directory())?;
        let refused: Rc<dyn Fn(String)> = Rc::new(refused);
        let entry_path = source.entry.trim_start_matches('/').to_string();
        // What it serves, which an agent's page's web view, kept for another page, has
        // put in its place (`Panel::load`).
        let served = Arc::new(std::sync::Mutex::new(source.files.clone()));
        let serve = {
            let files = served.clone();
            let entry_file = entry_path.split('?').next().unwrap_or("").to_string();
            move |_: wry::WebViewId, req: Request<Vec<u8>>| {
                let files = files.lock().map(|f| f.clone()).unwrap_or_default();
                serve(&files, &entry_file, req.uri().path())
            }
        };
        let navigated = {
            let refused = refused.clone();
            let origin = origin.clone();
            move |url: String| {
                let ok = within(&url, &origin);
                if !ok {
                    refused(format!("navigate {url}"));
                }
                ok
            }
        };
        let windows = {
            let refused = refused.clone();
            move |url: String, _| {
                refused(format!("window {url}"));
                NewWindowResponse::Deny
            }
        };
        let downloads = {
            let refused = refused.clone();
            move |url: String, _: &mut std::path::PathBuf| {
                refused(format!("download {url}"));
                false
            }
        };
        let doorless = !source.door;
        let messages = {
            let refused = refused.clone();
            let origin = origin.clone();
            move |req: Request<String>| {
                let from = req.uri().to_string();
                if !within(&from, &origin) {
                    refused(format!("message from {from}"));
                    return;
                }
                // A page's messages: a wheel it passes on to the chat, and its size.
                if doorless {
                    match read_page_message(req.body()) {
                        Some(m) => door(m),
                        None => refused(String::from("message from a page")),
                    }
                    return;
                }
                match read_message(req.body()) {
                    Some(m) => door(m),
                    None => refused(String::from("message that isn't one")),
                }
            }
        };
        let builder = WebViewBuilder::new_with_web_context(context)
            .with_custom_protocol(scheme.clone(), serve)
            .with_url(format!("{origin}/{entry_path}"))
            .with_bounds(bounds)
            .with_initialization_script_for_main_only(prelude(&origin, source.door), false)
            .with_navigation_handler(navigated)
            .with_new_window_req_handler(windows)
            .with_download_started_handler(downloads)
            .with_permission_handler(|_| PermissionResponse::Deny)
            .with_drag_drop_handler(|_| true)
            .with_ipc_handler(messages)
            .with_incognito(true)
            // Made without the keyboard, which wry would otherwise give it: a page's web
            // view is made as the page comes into view, and took the keys from the
            // composer as the person typed (LOO-472).
            .with_focused(false)
            .with_devtools(false)
            .with_clipboard(false)
            .with_hotkeys_zoom(false)
            .with_autoplay(false);
        let builder = match source.theme {
            Some(dark) => builder
                .with_initialization_script_for_main_only(theme_script(dark), false)
                .with_background_color(background(dark)),
            None => builder,
        };
        #[cfg(windows)]
        let builder = {
            use wry::WebViewBuilderExtWindows;
            builder
                .with_additional_browser_args(BROWSER_ARGS)
                .with_default_context_menus(false)
                .with_browser_accelerator_keys(false)
        };
        #[cfg(target_os = "macos")]
        let builder = {
            use wry::WebViewBuilderExtMacos;
            builder.with_webview_configuration(config)
        };
        let view = builder.build_as_child(window).map_err(|e| e.to_string())?;
        #[cfg(windows)]
        refuse_the_rest(&view, origin.clone(), refused).map_err(|e| e.to_string())?;
        Ok(Panel {
            // An agent's page sits in the chat, and is cut to the part of it in view.
            #[cfg(target_os = "macos")]
            clip: if doorless { mac::clip(&view) } else { None },
            view,
            served,
            origin: origin.clone(),
            entry: entry_path.clone(),
        })
    }

    /// Answers the message `id`: its value, or why it's refused.
    pub fn answer(&self, id: i64, answer: Result<Value, String>) {
        let (ok, value) = match answer {
            Ok(v) => (true, v),
            Err(why) => (false, Value::String(why)),
        };
        let _ = self
            .view
            .evaluate_script(&format!("window.__loom_answer({id}, {ok}, {value});"));
    }

    /// Moves the panel, as the window changes size.
    pub fn set_bounds(&self, bounds: Rect) {
        let _ = self.view.set_bounds(bounds);
    }

    /// Puts an agent's page at `at`, its place in the window, showing only `seen`, the
    /// part of its place in the chat's view, each as x, y, width and height in logical
    /// pixels, in a window of `scale` pixels to a logical one. The page is laid out at
    /// its place's size, as it would be all in view, and what's outside `seen` is cut
    /// off: on Windows the web view's window is `seen` and WebView2's own bounds in it
    /// are the place's, which the window cuts; on a Mac the view it sits in is `seen`.
    /// Elsewhere (`CLIPS`) it's put at its place, which is all in view.
    pub fn place(&self, at: [f32; 4], seen: [f32; 4], scale: f32) {
        #[cfg(windows)]
        {
            use wry::WebViewExtWindows;
            let _ = self.view.set_bounds(logical(seen));
            // As wry turns logical pixels into the window's: rounded, from the same
            // scale.
            let px = |v: f32| (v * scale).round() as i32;
            let (left, top) = (px(at[0]) - px(seen[0]), px(at[1]) - px(seen[1]));
            let bounds = windows::Win32::Foundation::RECT {
                left,
                top,
                right: left + px(at[2]),
                bottom: top + px(at[3]),
            };
            // SAFETY: WebView2's own setter, on the thread that made the web view.
            let _ = unsafe { self.view.controller().SetBounds(bounds) };
        }
        #[cfg(target_os = "macos")]
        {
            let _ = scale;
            match &self.clip {
                Some(clip) => mac::place(clip, &self.view, at, seen),
                None => {
                    let _ = self.view.set_bounds(logical(at));
                }
            }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = (seen, scale);
            let _ = self.view.set_bounds(logical(at));
        }
    }

    /// Whether it has the keyboard: the person clicked into it, or it took it.
    pub fn has_keys(&self) -> bool {
        #[cfg(windows)]
        {
            use windows_sys::Win32::Foundation::HWND;
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus;
            use windows_sys::Win32::UI::WindowsAndMessaging::IsChild;
            use wry::WebViewExtWindows;
            let mut parent = windows::Win32::Foundation::HWND::default();
            // SAFETY: WebView2's getter and the system's, on the web view's thread.
            unsafe {
                if self.view.controller().ParentWindow(&mut parent).is_err() {
                    return false;
                }
                // wry's window, which WebView2's windows are in.
                let own = parent.0 as HWND;
                let focus = GetFocus();
                !own.is_null() && !focus.is_null() && (focus == own || IsChild(own, focus) != 0)
            }
        }
        #[cfg(target_os = "macos")]
        {
            mac::has_keys(&self.view)
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        false
    }

    /// Gives it the keyboard, as a click into it does.
    pub fn focus(&self) {
        let _ = self.view.focus();
    }

    /// Gives the keyboard to the window it's in, if it has it.
    pub fn give_back_keys(&self) {
        if self.has_keys() {
            let _ = self.view.focus_parent();
        }
    }

    /// Shows or hides it, keeping it as it is. Hidden, it gives the keyboard back to the
    /// window, which would otherwise go to nothing.
    pub fn set_visible(&self, visible: bool) {
        if !visible {
            self.give_back_keys();
        }
        let _ = self.view.set_visible(visible);
        // A view left showing over the chat would take its clicks.
        #[cfg(target_os = "macos")]
        if let Some(clip) = &self.clip {
            clip.setHidden(!visible);
        }
    }

    /// Puts the app's theme on an agent's page (server/pages.calx): `data-loom-theme`
    /// on its root, which loom's variables in it follow.
    pub fn set_theme(&self, dark: bool) {
        let theme = if dark { "dark" } else { "light" };
        let _ = self.view.evaluate_script(&format!(
            "document.documentElement && document.documentElement.setAttribute('data-loom-theme', '{theme}');"
        ));
    }

    /// Opens another page in an agent's page's web view, its `files`, as its `n`th: kept
    /// for another page rather than made again, which holds the window up. The page loads
    /// as the web view goes on drawing, and says which it is with its size (`measure`).
    pub fn load(&self, files: Arc<Files>, n: u64) {
        if let Ok(mut served) = self.served.lock() {
            *served = files;
        }
        let _ = self
            .view
            .load_url(&format!("{}/{}?{n}", self.origin, self.entry));
    }

    /// Asks how big the page is (`PAGE_SIZE`), and gives it to `told`, with which page it
    /// is, as `load` opened it (its URL's query, empty for the first), once it answers.
    pub fn measure(&self, told: impl Fn(PageSize, String, bool) + Send + 'static) {
        let _ = self
            .view
            .evaluate_script_with_callback(PAGE_SIZE, move |said| {
                let v: Value = serde_json::from_str(said.trim()).unwrap_or_default();
                if let Some(s) = v.get("size").and_then(read_size) {
                    let ready = v["ready"].as_bool().unwrap_or(true);
                    told(s, v["load"].as_str().unwrap_or("").to_string(), ready);
                }
            });
    }

    /// Takes a picture of an agent's page as its web view shows it, all of its place, and
    /// gives it to `done` as a PNG, once it's taken; nothing where a web view can't.
    pub fn snapshot(&self, done: impl FnOnce(Vec<u8>) + 'static) {
        #[cfg(windows)]
        {
            use webview2_com::CapturePreviewCompletedHandler;
            use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
            use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
            use windows::Win32::System::Com::STREAM_SEEK_SET;
            use wry::WebViewExtWindows;
            // SAFETY: WebView2's own calls, on the thread that made the web view; the
            // stream is read once WebView2 says it has written it, on the same thread.
            unsafe {
                let Ok(core) = self.view.controller().CoreWebView2() else {
                    return;
                };
                let Ok(stream) = CreateStreamOnHGlobal(Default::default(), true) else {
                    return;
                };
                let written = stream.clone();
                let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                    if result.is_ok() && written.Seek(0, STREAM_SEEK_SET, None).is_ok() {
                        let mut png = Vec::new();
                        let mut chunk = vec![0u8; 64 * 1024];
                        loop {
                            let mut read = 0u32;
                            let hr = written.Read(
                                chunk.as_mut_ptr().cast(),
                                chunk.len() as u32,
                                Some(&mut read),
                            );
                            if hr.is_err() || read == 0 {
                                break;
                            }
                            png.extend_from_slice(&chunk[..read as usize]);
                        }
                        if !png.is_empty() {
                            done(png);
                        }
                    }
                    Ok(())
                }));
                let _ = core.CapturePreview(
                    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                    &stream,
                    &handler,
                );
            }
        }
        #[cfg(target_os = "macos")]
        mac::snapshot(&self.view, done);
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = done;
    }
}

/// `r`, x, y, width and height in logical pixels, as wry takes it.
pub fn logical(r: [f32; 4]) -> Rect {
    Rect {
        position: wry::dpi::LogicalPosition::new(r[0] as f64, r[1] as f64).into(),
        size: wry::dpi::LogicalSize::new(r[2].max(0.0) as f64, r[3].max(0.0) as f64).into(),
    }
}

/// Whether `url` is the panel's own: its origin, then a path or nothing.
fn within(url: &str, origin: &str) -> bool {
    url == origin || url.starts_with(&format!("{origin}/"))
}

/// The door's message in `body`: `{"id", "op", "args"}`, or none.
fn read_message(body: &str) -> Option<Message> {
    let v: Value = serde_json::from_str(body).ok()?;
    Some(Message {
        id: v.get("id")?.as_i64()?,
        op: v.get("op")?.as_str()?.to_string(),
        args: v.get("args").cloned().unwrap_or(json!({})),
    })
}

/// A page's message in `body`: a wheel, `{"wheel": [dx, dy, mode, x, y]}`, or its size,
/// `{"size": [height, width, content], "load", "ready"}`, as a message whose op is
/// `wheel` or `size` and whose args are its numbers, or its size, which page it is and
/// whether it's ready (LOO-482); or none.
fn read_page_message(body: &str) -> Option<Message> {
    let v: Value = serde_json::from_str(body).ok()?;
    if let Some(size) = v.get("size") {
        let s = read_size(size)?;
        let load = v.get("load").and_then(Value::as_str).unwrap_or("");
        let ready = v.get("ready").and_then(Value::as_bool).unwrap_or(true);
        return Some(Message {
            id: 0,
            op: "size".into(),
            args: json!({"size": [s.tall, s.laid, s.wide], "load": load, "ready": ready}),
        });
    }
    let w = v.get("wheel")?.as_array()?;
    let n: Vec<f64> = w.iter().map(Value::as_f64).collect::<Option<_>>()?;
    (n.len() == 5 && n.iter().all(|x| x.is_finite())).then(|| Message {
        id: 0,
        op: "wheel".into(),
        args: json!(n),
    })
}

/// A page's size, `[height, width, content]` in CSS pixels: its height and the width it's
/// laid out at past 0, and how wide what's drawn in it is, which may be nothing.
fn read_size(v: &Value) -> Option<PageSize> {
    let n = v.as_array()?;
    let at = |i: usize| n.get(i)?.as_f64().filter(|x| x.is_finite() && *x >= 0.0);
    (n.len() == 3).then_some(())?;
    let s = PageSize {
        tall: at(0)? as f32,
        laid: at(1)? as f32,
        wide: at(2)? as f32,
    };
    (s.tall > 0.0 && s.laid > 0.0).then_some(s)
}

/// A file of the panel's, with the policy, or 404. Any origin may read it, as the
/// sandboxed page's own is no one's: its fonts and modules come with CORS. Only the
/// panel's own web view has its scheme.
fn serve(files: &Files, entry: &str, path: &str) -> Response<Cow<'static, [u8]>> {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { entry } else { path };
    let Some(bytes) = files.get(path) else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_SECURITY_POLICY, CSP)
            .body(Cow::Borrowed(&b""[..]))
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
        .body(Cow::Owned(bytes.clone()))
        .expect("a response")
}

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        _ => "application/octet-stream",
    }
}

/// WebView2 answers every request that isn't the panel's own with 403, before it
/// reaches the network: images, scripts, frames and the rest, whatever the page
/// does to get past its policy.
#[cfg(windows)]
fn refuse_the_rest(
    view: &WebView,
    origin: String,
    refused: Rc<dyn Fn(String)>,
) -> windows::core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_22, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
    };
    use webview2_com::{take_pwstr, WebResourceRequestedEventHandler};
    use windows::core::{Interface, HSTRING, PWSTR};
    use wry::WebViewExtWindows;

    let core = view.webview();
    let env = view.environment();
    let all = HSTRING::from("*");
    unsafe {
        match core.cast::<ICoreWebView2_22>() {
            Ok(core_22) => core_22.AddWebResourceRequestedFilterWithRequestSourceKinds(
                &all,
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?,
            Err(_) => {
                core.AddWebResourceRequestedFilter(&all, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?
            }
        }
        let mut token = 0i64;
        core.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let mut uri = PWSTR::null();
                args.Request()?.Uri(&mut uri)?;
                let uri = take_pwstr(uri);
                if within(&uri, &origin) {
                    return Ok(());
                }
                refused(format!("request {uri}"));
                let answer = env.CreateWebResourceResponse(
                    None,
                    403,
                    &HSTRING::from("Forbidden"),
                    &HSTRING::new(),
                )?;
                args.SetResponse(&answer)
            })),
            &mut token,
        )?;
    }
    Ok(())
}

/// Whether a panel opens here: everywhere but on a Mac whose WebKit can't keep it off
/// every host. Linux has none yet (panel_none.rs).
pub fn can_open() -> bool {
    #[cfg(target_os = "macos")]
    return mac::walled_off();
    #[cfg(not(target_os = "macos"))]
    true
}

/// What the app says when a panel or page can't open here.
pub fn cant_open() -> &'static str {
    "Panels and pages don't open on this version of macOS."
}

/// What WKWebView gives a panel's web view on a Mac, past what wry sets: no host to
/// reach, a data store that keeps nothing and connects ahead to nothing, a content rule
/// list that blocks every load but the panel's own (the Mac's `refuse_the_rest`), no
/// windows opened by a script, no AirPlay, and no Safe Browsing lookups of where it goes.
#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;
    use std::ffi::c_char;
    use std::path::Path;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use block2::RcBlock;
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::{msg_send, sel, ClassType, MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::NSView;
    use objc2_foundation::{
        NSArray, NSDate, NSDefaultRunLoopMode, NSError, NSObjectProtocol, NSPoint, NSRect,
        NSRunLoop, NSSet, NSSize, NSString, NSURL,
    };
    use objc2_web_kit::{
        WKContentRuleList, WKContentRuleListStore, WKWebViewConfiguration, WKWebsiteDataStore,
    };

    /// Blocks every load, then lets through the panel's own scheme and the data: and
    /// blob: URLs its policy allows, which never leave the web view. A panel's web view
    /// has its own scheme and no other panel's, so the one rule list does for all.
    const RULES: &str = r#"[
  {"trigger": {"url-filter": ".*"}, "action": {"type": "block"}},
  {"trigger": {"url-filter": "^panel-[a-z0-9]*://localhost/"}, "action": {"type": "ignore-previous-rules"}},
  {"trigger": {"url-filter": "^data:"}, "action": {"type": "ignore-previous-rules"}},
  {"trigger": {"url-filter": "^blob:"}, "action": {"type": "ignore-previous-rules"}}
]"#;

    thread_local! {
        static COMPILED: RefCell<Option<Retained<WKContentRuleList>>> = const { RefCell::new(None) };
    }

    /// What WebKit's compiler answers: the rule list, or why not.
    type Compiled = Result<Retained<WKContentRuleList>, String>;

    /// A web view's configuration for a panel. The first one waits for WebKit to compile
    /// the rule list, into `dir` (the web views' folder), running the main thread's
    /// loop meanwhile, as WebView2 does while it starts.
    pub fn configuration(dir: Option<&Path>) -> Result<Retained<WKWebViewConfiguration>, String> {
        let mtm = MainThreadMarker::new().ok_or("a panel is made on the main thread")?;
        let rules = rules(dir, mtm)?;
        // SAFETY: WebKit's own setters, on the main thread, with objects it made.
        unsafe {
            let config = WKWebViewConfiguration::new(mtm);
            no_hosts(&config)?;
            let store = private_store(mtm);
            dead_end(&store)?;
            config.setWebsiteDataStore(&store);
            config.userContentController().addContentRuleList(&rules);
            config.setAllowsAirPlayForMediaPlayback(false);
            let prefs = config.preferences();
            prefs.setJavaScriptCanOpenWindowsAutomatically(false);
            prefs.setFraudulentWebsiteWarningEnabled(false);
            Ok(config)
        }
    }

    /// Whether this macOS has the setting that keeps a web view off every host
    /// (`no_hosts`). Without it a panel doesn't open.
    pub fn walled_off() -> bool {
        WKWebViewConfiguration::class().responds_to(sel!(_setAllowedNetworkHosts:))
            && WKWebViewConfiguration::class().responds_to(sel!(_allowedNetworkHosts))
    }

    /// Lets the web view reach no host over HTTP or WebSockets. WebKit checks this
    /// before every load, and before it connects to a link's host as it's clicked,
    /// which nothing else stops for this computer's addresses or its network's. It's
    /// WebKit's secluded `_allowedNetworkHosts`, an empty set, so the panel doesn't open
    /// when this macOS doesn't have it, or doesn't keep it.
    fn no_hosts(config: &WKWebViewConfiguration) -> Result<(), String> {
        const MISSING: &str = "this version of macOS can't keep a panel off the network";
        if !walled_off() {
            return Err(MISSING.into());
        }
        // SAFETY: the setter and getter WebKit's configuration was just checked for,
        // which take and give a set of host names.
        let kept = unsafe {
            let none = NSSet::<NSString>::new();
            let _: () = msg_send![config, _setAllowedNetworkHosts: &*none];
            let kept: Option<Retained<NSSet<NSString>>> = msg_send![config, _allowedNetworkHosts];
            kept
        };
        match kept {
            Some(hosts) if hosts.count() == 0 => Ok(()),
            _ => Err(MISSING.into()),
        }
    }

    /// A data store that keeps nothing and, where this macOS lets it be said (WebKit's
    /// private `allowsServerPreconnect`), connects to no host ahead of a load. That's a
    /// second wall behind `no_hosts`, so without it the store is just one that keeps
    /// nothing.
    fn private_store(mtm: MainThreadMarker) -> Retained<WKWebsiteDataStore> {
        no_preconnect_store(mtm).unwrap_or_else(|| {
            // SAFETY: WebKit's constructor, on the main thread.
            unsafe { WKWebsiteDataStore::nonPersistentDataStore(mtm) }
        })
    }

    fn no_preconnect_store(mtm: MainThreadMarker) -> Option<Retained<WKWebsiteDataStore>> {
        let class = AnyClass::get(c"_WKWebsiteDataStoreConfiguration")?;
        if !class.responds_to(sel!(initNonPersistentConfiguration))
            || !class.responds_to(sel!(setAllowsServerPreconnect:))
            || !class.responds_to(sel!(allowsServerPreconnect))
            || !WKWebsiteDataStore::class().responds_to(sel!(_initWithConfiguration:))
        {
            return None;
        }
        // SAFETY: the initializers and setters the classes were just checked for: a
        // configuration for a store that keeps nothing, and a store made from it, on
        // the main thread.
        unsafe {
            let made: Allocated<AnyObject> = msg_send![class, alloc];
            let conf: Option<Retained<AnyObject>> = msg_send![made, initNonPersistentConfiguration];
            let conf = conf?;
            let _: () = msg_send![&*conf, setAllowsServerPreconnect: false];
            let allows: bool = msg_send![&*conf, allowsServerPreconnect];
            if allows {
                return None;
            }
            let store: Option<Retained<WKWebsiteDataStore>> =
                msg_send![WKWebsiteDataStore::alloc(mtm), _initWithConfiguration: &*conf];
            store.filter(|s| !s.isPersistent())
        }
    }

    #[link(name = "Network", kind = "framework")]
    extern "C" {
        fn nw_endpoint_create_host(host: *const c_char, port: *const c_char) -> *mut AnyObject;
        fn nw_proxy_config_create_http_connect(
            endpoint: *mut AnyObject,
            tls: *mut AnyObject,
        ) -> *mut AnyObject;
        fn nw_proxy_config_set_failover_allowed(config: *mut AnyObject, allowed: bool);
    }

    /// Sends whatever gets past the rules to a proxy that isn't there, and never around
    /// it when it doesn't answer, as WebView2's does: from macOS 14, which takes one.
    /// macOS never sends this computer's addresses or its network's to a proxy, so
    /// these get no further than the rules and the prelude's link guard let them.
    fn dead_end(store: &WKWebsiteDataStore) -> Result<(), String> {
        if !store.respondsToSelector(sel!(setProxyConfigurations:)) {
            return Ok(());
        }
        // SAFETY: Network's own constructors, each of which hands over a new object or
        // null, and WebKit's setter for its proxies, which takes an array of them.
        unsafe {
            let endpoint = Retained::from_raw(nw_endpoint_create_host(
                c"127.0.0.1".as_ptr(),
                c"9".as_ptr(),
            ))
            .ok_or("Network made no endpoint")?;
            let proxy = Retained::from_raw(nw_proxy_config_create_http_connect(
                Retained::as_ptr(&endpoint) as *mut AnyObject,
                std::ptr::null_mut(),
            ))
            .ok_or("Network made no proxy")?;
            nw_proxy_config_set_failover_allowed(Retained::as_ptr(&proxy) as *mut AnyObject, false);
            let proxies = NSArray::from_retained_slice(&[proxy]);
            let _: () = msg_send![store, setProxyConfigurations: &*proxies];
        }
        Ok(())
    }

    fn rules(
        dir: Option<&Path>,
        mtm: MainThreadMarker,
    ) -> Result<Retained<WKContentRuleList>, String> {
        if let Some(compiled) = COMPILED.with(|c| c.borrow().clone()) {
            return Ok(compiled);
        }
        // SAFETY: WebKit's stores, on the main thread.
        let store = unsafe {
            match dir {
                Some(dir) => {
                    let url = NSURL::fileURLWithPath(&NSString::from_str(
                        &dir.join("rules").to_string_lossy(),
                    ));
                    WKContentRuleListStore::storeWithURL(Some(&url), mtm)
                }
                None => WKContentRuleListStore::defaultStore(mtm),
            }
        }
        .ok_or("WebKit has no store for content rule lists")?;
        let got: Rc<RefCell<Option<Compiled>>> = Rc::default();
        let done = {
            let got = got.clone();
            RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
                // SAFETY: what WebKit hands the handler: a rule list or an error, either
                // of which may be null.
                let answer = match unsafe { Retained::retain(list) } {
                    Some(list) => Ok(list),
                    None => Err(unsafe { error.as_ref() }
                        .map(|e| e.localizedDescription().to_string())
                        .unwrap_or_else(|| String::from("no rule list"))),
                };
                *got.borrow_mut() = Some(answer);
            })
        };
        // SAFETY: the identifier, the rules and a handler WebKit calls on the main thread.
        unsafe {
            store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(&NSString::from_str("loom-panels")),
                Some(&NSString::from_str(RULES)),
                Some(&done),
            );
        }
        let until = Instant::now() + Duration::from_secs(20);
        while got.borrow().is_none() && Instant::now() < until {
            let soon = NSDate::dateWithTimeIntervalSinceNow(0.02);
            // SAFETY: the default mode, a constant of Foundation's.
            NSRunLoop::currentRunLoop().runMode_beforeDate(unsafe { NSDefaultRunLoopMode }, &soon);
        }
        let compiled = got
            .borrow_mut()
            .take()
            .unwrap_or_else(|| Err(String::from("WebKit didn't compile the rule list in time")))
            .map_err(|e| format!("the panel's rule list didn't compile: {e}"))?;
        COMPILED.with(|c| *c.borrow_mut() = Some(compiled.clone()));
        Ok(compiled)
    }

    /// Puts an agent's page's web view in a view of its own, in the window's view where
    /// wry put it, which cuts it to its bounds (`place`). None where it can't be.
    pub fn clip(view: &wry::WebView) -> Option<Retained<NSView>> {
        use wry::WebViewExtMacOS;
        let mtm = MainThreadMarker::new()?;
        let web = view.webview();
        // SAFETY: the view wry put the web view in, the window's, on the main thread.
        let parent = unsafe { web.superview() }?;
        let frame = web.frame();
        let clip = NSView::initWithFrame(NSView::alloc(mtm), frame);
        clip.setWantsLayer(true);
        // SAFETY: the layer AppKit made for a view that wants one, and CALayer's setter.
        unsafe {
            let layer: *mut AnyObject = msg_send![&*clip, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
        }
        clip.setHidden(web.isHidden());
        parent.addSubview(&clip);
        web.removeFromSuperview();
        clip.addSubview(&web);
        web.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), frame.size));
        Some(clip)
    }

    /// Makes the window's view, `handle` (`crate::shell::hwnd`), its first responder again,
    /// when it isn't (`super::take_keys`).
    pub fn take_keys(handle: isize) {
        use objc2_app_kit::NSResponder;
        if handle == 0 {
            return;
        }
        // SAFETY: the NSView of loom's own window, which a press on it came to, on the
        // main thread.
        let view: &NSView = unsafe { &*(handle as *const NSView) };
        let Some(window) = view.window() else {
            return;
        };
        let mine = window.firstResponder().is_some_and(|f| {
            Retained::as_ptr(&f).cast::<AnyObject>() == (view as *const NSView).cast::<AnyObject>()
        });
        if !mine {
            let responder: &NSResponder = view;
            window.makeFirstResponder(Some(responder));
        }
    }

    /// Whether the web view `view`, or a view in it, is its window's first responder, so
    /// it has the keyboard.
    pub fn has_keys(view: &wry::WebView) -> bool {
        use wry::WebViewExtMacOS;
        let web = view.webview();
        let Some(window) = web.window() else {
            return false;
        };
        let Some(first) = window.firstResponder() else {
            return false;
        };
        // SAFETY: NSObject's and NSView's own questions, of the window's first responder.
        unsafe {
            let is_view: bool = msg_send![&*first, isKindOfClass: NSView::class()];
            if !is_view {
                return false;
            }
            let web_view: &NSView = &web;
            msg_send![&*first, isDescendantOf: web_view]
        }
    }

    /// Puts the page's view `clip` over `seen`, the part of its place in the chat's view,
    /// and the web view in it at `at`, its place, so what's outside `seen` is cut off:
    /// each as x, y, width and height from the window's top left, in points.
    pub fn place(clip: &NSView, view: &wry::WebView, at: [f32; 4], seen: [f32; 4]) {
        use wry::WebViewExtMacOS;
        // SAFETY: the window's view, which `clip` put it in, on the main thread.
        let Some(parent) = (unsafe { clip.superview() }) else {
            return;
        };
        let f = |v: f32| f64::from(v);
        // AppKit's y runs up from the bottom unless a view is flipped.
        let y = if parent.isFlipped() {
            f(seen[1])
        } else {
            parent.frame().size.height - f(seen[1]) - f(seen[3])
        };
        clip.setFrame(NSRect::new(
            NSPoint::new(f(seen[0]), y),
            NSSize::new(f(seen[2]), f(seen[3])),
        ));
        // The page's top is as far above the clip's as its place's is above what's seen.
        let top = f(at[1]) - f(seen[1]);
        let y = if clip.isFlipped() {
            top
        } else {
            f(seen[3]) - top - f(at[3])
        };
        view.webview().setFrame(NSRect::new(
            NSPoint::new(f(at[0]) - f(seen[0]), y),
            NSSize::new(f(at[2]), f(at[3])),
        ));
    }

    /// Takes a picture of the web view `view`, all of it, and gives it to `done` as a
    /// PNG once WebKit has: its NSImage, turned to PNG through NSBitmapImageRep.
    pub fn snapshot(view: &wry::WebView, done: impl FnOnce(Vec<u8>) + 'static) {
        use objc2_foundation::NSData;
        use wry::WebViewExtMacOS;
        let done = RefCell::new(Some(done));
        let block = RcBlock::new(move |image: *mut AnyObject, _error: *mut NSError| {
            let Some(done) = done.borrow_mut().take() else {
                return;
            };
            if image.is_null() {
                return;
            }
            // SAFETY: AppKit's own calls, on the image WebKit gave, on the main thread.
            let png: Option<Retained<NSData>> = unsafe {
                let tiff: Option<Retained<NSData>> = msg_send![image, TIFFRepresentation];
                let (Some(tiff), Some(reps), Some(dicts)) = (
                    tiff,
                    AnyClass::get(c"NSBitmapImageRep"),
                    AnyClass::get(c"NSDictionary"),
                ) else {
                    return;
                };
                let rep: Option<Retained<AnyObject>> = msg_send![reps, imageRepWithData: &*tiff];
                let Some(rep) = rep else {
                    return;
                };
                let none: Retained<AnyObject> = msg_send![dicts, dictionary];
                // NSBitmapImageFileTypePNG.
                msg_send![&*rep, representationUsingType: 4usize, properties: &*none]
            };
            if let Some(png) = png {
                done(png.to_vec());
            }
        });
        let web = view.webview();
        // SAFETY: WKWebView's own call, on the main thread; WebKit keeps the block until
        // it calls it.
        unsafe {
            let _: () = msg_send![&*web, takeSnapshotWithConfiguration: std::ptr::null::<AnyObject>(), completionHandler: &*block];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_has_an_origin_of_its_own() {
        assert_eq!(scheme("Build-Board 2"), "panel-buildboard2");
        let o = origin("panel-a");
        assert!(within(&format!("{o}/index.html"), &o));
        assert!(!within(&format!("{o}.evil.com/x"), &o));
        assert!(!within("http://127.0.0.1:9/x", &o));
    }

    #[test]
    fn serves_its_files_with_the_policy() {
        let mut files = Files::new();
        files.insert("index.html".into(), b"<p>hi</p>".to_vec());
        let r = serve(&files, "index.html", "/");
        assert_eq!(r.status(), StatusCode::OK);
        assert_eq!(r.headers()[header::CONTENT_SECURITY_POLICY], CSP);
        assert_eq!(
            serve(&files, "index.html", "/../secret").status(),
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn the_link_guard_knows_the_panel_s_own_pages() {
        let p = prelude("panel-a://localhost", true);
        assert!(p.contains(r#"const home = "panel-a://localhost/";"#));
        assert!(!p.contains("HOME"));
        assert!(CSP.ends_with("sandbox allow-scripts"));
    }

    /// An agent's page is walled off as a panel is, but has no door: no `loom` at all.
    #[test]
    fn a_page_has_no_door() {
        let panel = prelude("panel-a://localhost", true);
        let page = prelude("panel-a://localhost", false);
        assert!(panel.contains("if (!true) {") && page.contains("if (!false) {"));
        assert!(!page.contains("DOOR") && page.contains(r#""localStorage""#));
        // What decides whether it keeps a wheel is design/wheel.js, all of it.
        assert!(!page.contains("KEEPS") && page.contains("const keeps = // Whether"));
        assert!(page.contains("!top.includes(n)") && page.contains("ready: ready()"));
        assert!(
            page.contains(r#"Object.defineProperty(window, "__loom_tell""#)
                && page.contains("load: location.search")
        );
        // Its messages: a wheel for the chat, and its size.
        let w = read_page_message(r#"{"wheel":[0,120,0,40,50]}"#).unwrap();
        assert_eq!((w.op.as_str(), w.args[1].as_f64()), ("wheel", Some(120.0)));
        // With which page it is, in a web view kept for another (`Panel::load`).
        let s = read_page_message(r#"{"size":[512,720,240],"load":"?3","ready":false}"#).unwrap();
        assert_eq!(s.op, "size");
        assert_eq!(
            s.args,
            json!({"size": [512.0, 720.0, 240.0], "load": "?3", "ready": false})
        );
        // One that doesn't say whether it's ready is.
        let s = read_page_message(r#"{"size":[512,720,240]}"#).unwrap();
        assert_eq!(s.args["ready"], json!(true));
        // A page with nothing drawn in it is nothing wide.
        assert!(read_page_message(r#"{"size":[40,720,0]}"#).is_some());
        assert!(read_page_message(r#"{"id":1,"op":"storage.get","args":{}}"#).is_none());
        assert!(read_page_message(r#"{"wheel":[0,1]}"#).is_none());
        // A size that isn't one: a width of nothing, as a page in a web view made with
        // no size yet says, or not three numbers.
        for bad in [
            r#"{"size":[512,0,0]}"#,
            r#"{"size":[512,720]}"#,
            r#"{"size":"512"}"#,
        ] {
            assert!(read_page_message(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_press_on_the_window_takes_the_keys_from_anywhere_else() {
        let window = 42;
        // Nowhere, after the web view that had them was hidden, or in a web view.
        assert!(keys_elsewhere(0, window));
        assert!(keys_elsewhere(77, window));
        // The window has them already, or there's no window.
        assert!(!keys_elsewhere(window, window));
        assert!(!keys_elsewhere(77, 0));
    }

    #[test]
    fn reads_only_whole_messages() {
        let m = read_message(r#"{"id":3,"op":"storage.get","args":{"key":"a"}}"#).unwrap();
        assert_eq!((m.id, m.op.as_str()), (3, "storage.get"));
        assert!(read_message(r#"{"op":"x"}"#).is_none());
        assert!(read_message("not json").is_none());
    }

    /// Fails on a macOS whose WebKit dropped the setting, where panels would stop opening.
    #[test]
    fn panels_open_on_this_system() {
        assert!(can_open());
    }
}
