//! `loom-web`: the web view of one of loom's panels or agents' pages on Linux
//! (docs/plugins.md, "The panel sandbox"). wry's WebKitGTK needs GTK's loop, which GPUI
//! doesn't run, and can't go in a Wayland window, so loom starts this program for each
//! panel or page it shows, which draws the page offscreen and sends its pixels back, and
//! takes the person's pointer and keys from loom. loom itself links no GTK, and starts
//! where WebKitGTK isn't installed, where only panels and pages don't open.
//!
//! It talks over its standard input and output, in messages of a kind byte, a length (a
//! little-endian u32) and that many bytes: kind 0 is a JSON object, kind 1 a frame, its
//! width and height (u32s) and its pixels, BGRA, as GPUI takes them, and kind 2 a picture
//! of the page, the number it was asked for under (a u32) and a PNG.
//! desktop/src/panel_linux.rs is the other end, and says what each message is.
//!
//! The page is held as on every system: its own scheme, the policy and rule list of
//! `panel_policy.rs`, the prelude loom gives it, no storage, no windows, downloads or
//! permissions, and every navigation but its own refused. Past them, its requests go to
//! a proxy that isn't there.

#[cfg(target_os = "linux")]
#[path = "../../src/panel_policy.rs"]
#[allow(dead_code)]
mod policy;

#[cfg(target_os = "linux")]
mod web;

#[cfg(target_os = "linux")]
fn main() {
    std::process::exit(web::run());
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("loom-web is loom's web view on Linux");
    std::process::exit(2);
}
