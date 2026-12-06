//! What a panel is on every system (panel.rs, and panel_linux.rs on Linux): its files,
//! the prelude and link guard that run before its scripts, its origin, what it shows,
//! and the messages through its door, read and checked.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{json, Value};

use crate::model::PageSize;

/// A panel's files, by path, as its plugin has them.
pub type Files = HashMap<String, Vec<u8>>;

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

pub fn prelude(origin: &str, door: bool) -> String {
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
pub const PAGE_SIZE: &str = "({ size: window.__loom_size ? window.__loom_size() : [Math.ceil(document.documentElement.getBoundingClientRect().height), innerWidth, innerWidth], load: location.search, ready: window.__loom_ready ? window.__loom_ready() : document.readyState === 'complete' })";

/// A message through the door: what the panel asks the app for.
#[derive(Debug, Clone)]
pub struct Message {
    pub id: i64,
    pub op: String,
    pub args: Value,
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
pub fn theme_script(dark: bool) -> String {
    let theme = if dark { "dark" } else { "light" };
    format!(
        "(() => {{ const set = () => {{ if (document.documentElement) document.documentElement.setAttribute('data-loom-theme', '{theme}'); }}; set(); document.addEventListener('readystatechange', set); }})();"
    )
}

/// The background a page's web view has before the page draws, the theme's own.
pub fn background(dark: bool) -> (u8, u8, u8, u8) {
    let c = if dark {
        crate::tokens::color_dark::BG
    } else {
        crate::tokens::color_light::BG
    };
    ((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}

/// Whether `url` is the panel's own: its origin, then a path or nothing.
pub fn within(url: &str, origin: &str) -> bool {
    url == origin || url.starts_with(&format!("{origin}/"))
}

/// The door's message in `body`: `{"id", "op", "args"}`, or none.
pub fn read_message(body: &str) -> Option<Message> {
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
pub fn read_page_message(body: &str) -> Option<Message> {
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
pub fn read_size(v: &Value) -> Option<PageSize> {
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
