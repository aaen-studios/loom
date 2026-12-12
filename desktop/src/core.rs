//! The Calx core, through its C boundary: JSON in with `send`, JSON out
//! through a callback on the core's own thread, parsed there and handed to the UI
//! thread over
//! a channel, so a burst of frames isn't parsed on the UI thread. A browser's frame,
//! and a computer's, comes as its JSON head, a newline and the JPEG, and goes over a
//! channel of its own.

use std::sync::mpsc::{channel, Receiver, Sender};

extern "C" {
    fn calx_init();
    fn loom_core_start(
        config: *const u8,
        len: usize,
        on_event: extern "C" fn(*const u8, usize, *mut u8),
        ctx: *mut u8,
    ) -> *mut u8;
    fn loom_core_send(core: *mut u8, json: *const u8, len: usize);
    fn loom_core_stop(core: *mut u8);
    fn loom_mcp() -> i32;
    #[cfg(target_os = "macos")]
    fn loom_check_voice_runtime() -> i32;
}

/// A picture of an agent's browser, as the instance sent it: its head
/// (`browser.frame`'s `agent`, `width` and `height`) and the JPEG.
pub struct Page {
    pub head: serde_json::Value,
    pub jpeg: Vec<u8>,
}

/// Where the core's callback hands what it says.
struct Sinks {
    events: Sender<serde_json::Value>,
    pages: Sender<Page>,
}

/// The newest of each kind of picture (its head's `t`: `browser.frame` or
/// `computer.frame`), in the order they came.
fn newest_of_each(pages: impl Iterator<Item = Page>) -> Vec<Page> {
    let mut out: Vec<Page> = Vec::new();
    for page in pages {
        out.retain(|p| p.head.get("t") != page.head.get("t"));
        out.push(page);
    }
    out
}

/// A binary message from the core, its JSON head and what follows its newline, or
/// None if it isn't one.
#[cfg(test)]
pub fn page_of(bytes: &[u8]) -> Option<Page> {
    let nl = bytes.iter().position(|&b| b == b'\n')?;
    page_of_at(bytes, nl)
}

fn page_of_at(bytes: &[u8], nl: usize) -> Option<Page> {
    let head: serde_json::Value = serde_json::from_slice(&bytes[..nl]).ok()?;
    head.is_object().then(|| Page {
        head,
        jpeg: bytes[nl + 1..].to_vec(),
    })
}

extern "C" fn on_event(json: *const u8, len: usize, ctx: *mut u8) {
    // SAFETY: the core passes `len` bytes at `json`, and the ctx we gave it,
    // which points at the Sinks, which live as long as the Core.
    let bytes = unsafe { std::slice::from_raw_parts(json, len) };
    let sinks = unsafe { &*(ctx as *const Sinks) };
    if let Some(nl) = bytes.iter().position(|&b| b == b'\n') {
        if nl + 1 < bytes.len() {
            if let Some(page) = page_of_at(bytes, nl) {
                let _ = sinks.pages.send(page);
                crate::wake::wake();
                return;
            }
        }
    }
    if let Ok(v) = serde_json::from_slice(bytes) {
        let _ = sinks.events.send(v);
    }
    crate::wake::wake();
}

pub struct Core {
    handle: *mut u8,
    _sinks: Box<Sinks>,
    /// The browser frames that came, the newest last.
    pub pages: Receiver<Page>,
}

// The handle is only used through the core's functions, which take any thread.
unsafe impl Send for Core {}

/// The frame each core is given as it starts (`set_first_frame`).
static FIRST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Gives every core started from now `frame` first: the app's sound prefs, which a
/// server added later has from its start.
pub fn set_first_frame(frame: &str) {
    if let Ok(mut first) = FIRST.lock() {
        *first = frame.to_string();
    }
}

impl Core {
    /// Starts the core. Its events come out of the receiver, and its browser frames
    /// out of `pages`.
    pub fn start(config: &str) -> (Core, Receiver<serde_json::Value>) {
        let (tx, rx) = channel();
        let (pages_tx, pages) = channel();
        let sinks = Box::new(Sinks {
            events: tx,
            pages: pages_tx,
        });
        let ctx = &*sinks as *const Sinks as *mut u8;
        // The Calx runtime starts once, however many cores (one for each server) start.
        static INIT: std::sync::Once = std::sync::Once::new();
        INIT.call_once(|| unsafe { calx_init() });
        let handle = unsafe { loom_core_start(config.as_ptr(), config.len(), on_event, ctx) };
        // What every core is told as it starts: the sound prefs.
        if let Ok(first) = FIRST.lock() {
            if !first.is_empty() {
                unsafe { loom_core_send(handle, first.as_ptr(), first.len()) }
            }
        }
        (
            Core {
                handle,
                _sinks: sinks,
                pages,
            },
            rx,
        )
    }

    pub fn send(&self, json: &str) {
        unsafe { loom_core_send(self.handle, json.as_ptr(), json.len()) }
    }

    /// The newest browser frame and the newest computer frame that came since the
    /// last call, if any: the ones before them are no longer the page or the screen.
    pub fn newest_pages(&self) -> Vec<Page> {
        newest_of_each(std::iter::from_fn(|| self.pages.try_recv().ok()))
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        unsafe { loom_core_stop(self.handle) }
    }
}

#[cfg(target_os = "macos")]
pub fn check_voice_runtime() -> i32 {
    // SAFETY: this packaging check runs before any other use of the core.
    unsafe {
        calx_init();
        loom_check_voice_runtime()
    }
}

/// Runs `loom mcp`, loom's own tools for an agent, on standard input and output,
/// as the instance in this app starts it. Gives the exit status.
pub fn mcp() -> i32 {
    // SAFETY: the Calx runtime is started once, before the core is called, and
    // nothing else in this process uses it.
    unsafe {
        calx_init();
        loom_mcp()
    }
}

#[cfg(test)]
mod tests {
    use super::{newest_of_each, page_of};

    #[test]
    fn the_newest_page_and_the_newest_screen_both_come() {
        let page = |t: &str, n: u8| {
            let mut m = format!(r#"{{"t":"{t}","agent":"a_1"}}"#).into_bytes();
            m.push(b'\n');
            m.push(n);
            page_of(&m).unwrap()
        };
        let got = newest_of_each(
            [
                page("browser.frame", 1),
                page("computer.frame", 2),
                page("browser.frame", 3),
                page("computer.frame", 4),
                page("computer.frame", 5),
            ]
            .into_iter(),
        );
        assert_eq!(got.len(), 2);
        assert_eq!(
            (got[0].head["t"].as_str(), got[0].jpeg[0]),
            (Some("browser.frame"), 3)
        );
        assert_eq!(
            (got[1].head["t"].as_str(), got[1].jpeg[0]),
            (Some("computer.frame"), 5)
        );
    }

    #[test]
    fn a_binary_message_is_its_head_and_its_jpeg() {
        let mut m = br#"{"t":"browser.frame","agent":"a_1","width":1264,"height":705}"#.to_vec();
        m.push(b'\n');
        m.extend_from_slice(&[0xFF, 0xD8, b'\n', 0xFF, 0xD9]);
        let page = page_of(&m).expect("a page");
        assert_eq!(page.head["agent"], "a_1");
        assert_eq!(page.head["width"], 1264);
        assert_eq!(page.jpeg, [0xFF, 0xD8, b'\n', 0xFF, 0xD9]);
        assert!(page_of(b"not a frame").is_none());
        assert!(page_of(b"[1]\n\xFF").is_none());
    }
}
