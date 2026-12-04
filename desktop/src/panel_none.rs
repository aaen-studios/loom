//! Panels on Linux: none yet. wry draws a web view on Linux with WebKitGTK, which needs
//! GTK's loop (GPUI runs its own) and can't go in a Wayland window, so the Linux app
//! leaves wry out and links no WebKitGTK. This is panel.rs's surface, where nothing
//! opens: `can_open` is false, and the app says so where a panel or page would be.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::Arc;

use raw_window_handle::HasWindowHandle;
use serde_json::Value;

use crate::model::PageSize;

/// A panel's files, by path, as its plugin has them.
pub type Files = HashMap<String, Vec<u8>>;

/// A message through the door: what the panel asks the app for.
#[derive(Debug, Clone)]
pub struct Message {
    pub id: i64,
    pub op: String,
    pub args: Value,
}

/// What a panel shows (panel.rs).
pub struct Source {
    pub id: String,
    pub files: Arc<Files>,
    pub entry: String,
    pub door: bool,
    pub theme: Option<bool>,
}

/// The web views' own folder, which Linux has no web views for.
pub struct WebContext;

/// A panel's place, in logical pixels.
#[derive(Debug, Clone, Copy)]
pub struct Rect;

/// No agent's page's web view is cut to what's in view here: there is none.
pub const CLIPS: bool = false;

pub fn can_open() -> bool {
    false
}

pub fn cant_open() -> &'static str {
    "Panels and pages don't open on Linux yet."
}

pub fn take_keys(_handle: isize) {}

pub fn context(_data: &std::path::Path) -> WebContext {
    WebContext
}

/// `r`, x, y, width and height in logical pixels.
pub fn logical(_r: [f32; 4]) -> Rect {
    Rect
}

/// A panel on screen, which there never is on Linux.
pub struct Panel {
    never: std::convert::Infallible,
}

impl Panel {
    pub fn open(
        _window: &impl HasWindowHandle,
        _context: &mut WebContext,
        _source: &Source,
        _bounds: Rect,
        _door: impl Fn(Message) + 'static,
        _refused: impl Fn(String) + 'static,
    ) -> Result<Panel, String> {
        Err(cant_open().into())
    }

    pub fn answer(&self, _id: i64, _answer: Result<Value, String>) {
        match self.never {}
    }

    pub fn set_bounds(&self, _bounds: Rect) {
        match self.never {}
    }

    pub fn place(&self, _at: [f32; 4], _seen: [f32; 4], _scale: f32) {
        match self.never {}
    }

    pub fn has_keys(&self) -> bool {
        match self.never {}
    }

    pub fn focus(&self) {
        match self.never {}
    }

    pub fn give_back_keys(&self) {
        match self.never {}
    }

    pub fn set_visible(&self, _visible: bool) {
        match self.never {}
    }

    pub fn set_theme(&self, _dark: bool) {
        match self.never {}
    }

    pub fn load(&self, _files: Arc<Files>, _n: u64) {
        match self.never {}
    }

    pub fn measure(&self, _told: impl Fn(PageSize, String, bool) + Send + 'static) {
        match self.never {}
    }

    pub fn snapshot(&self, _done: impl FnOnce(Vec<u8>) + 'static) {
        match self.never {}
    }
}
