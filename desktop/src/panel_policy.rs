//! What a panel's web view is held to, on every system and in `loom-web`, the Linux web
//! view (desktop/web), which takes this file in as it is: the policy each page comes
//! with, the rule list that blocks every load but the panel's own, and each file's type.
//! It uses nothing else of loom's.

/// The content security policy every page of a panel comes with: its own files,
/// its inline scripts and styles, and nothing from anywhere else. No fetch, no
/// frames, no workers, no forms. And sandboxed, with scripts: the page's origin is
/// no one's, and so is each blank frame's it makes, which it can't reach into, so
/// a frame the prelude doesn't run in (WKWebView's) lends it nothing.
pub const CSP: &str = "default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; connect-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; object-src 'none'; manifest-src 'none'; form-action 'none'; base-uri 'none'; sandbox allow-scripts";

/// Blocks every load, then lets through the panel's own scheme and the data: and blob:
/// URLs its policy allows, which never leave the web view: WebKit's content rule list,
/// on a Mac and on Linux. A panel's web view has its own scheme and no other panel's,
/// so the one rule list does for all.
/// Windows has WebView2's request filter instead (panel.rs, `refuse_the_rest`).
#[cfg_attr(windows, allow(dead_code))]
pub const RULES: &str = r#"[
  {"trigger": {"url-filter": ".*"}, "action": {"type": "block"}},
  {"trigger": {"url-filter": "^panel-[a-z0-9]*://localhost/"}, "action": {"type": "ignore-previous-rules"}},
  {"trigger": {"url-filter": "^data:"}, "action": {"type": "ignore-previous-rules"}},
  {"trigger": {"url-filter": "^blob:"}, "action": {"type": "ignore-previous-rules"}}
]"#;

/// A panel's file's type, from its name.
pub fn mime(path: &str) -> &'static str {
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
