//! `loom-web` driven as loom drives it: a page opened, drawn, pressed into and typed in,
//! and what the page saw said back through its messages. It needs a display for GTK, so
//! with none it says it was skipped.

#![cfg(target_os = "linux")]

use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::{json, Value};

/// The page: a field it puts the keys into, which says what it holds, and where a press
/// came, through `window.ipc` as a panel's door does.
const PAGE: &str = r#"<!doctype html><body style="margin:0;background:#fff">
<input id="f" style="position:absolute;left:20px;top:20px;width:200px;height:30px">
<script>
const say = (m) => window.ipc.postMessage(JSON.stringify(m));
addEventListener("mousedown", (e) => say({ pressed: [e.clientX, e.clientY, e.button] }));
document.getElementById("f").addEventListener("input", (e) => say({ typed: e.target.value }));
addEventListener("load", () => say({ loaded: true }));
</script></body>"#;

fn framed(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut m = vec![kind];
    m.extend_from_slice(&(body.len() as u32).to_le_bytes());
    m.extend_from_slice(body);
    m
}

struct Web {
    child: Child,
    input: ChildStdin,
    came: mpsc::Receiver<(u8, Vec<u8>)>,
}

impl Web {
    fn start() -> Web {
        let mut child = Command::new(env!("CARGO_BIN_EXE_loom-web"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("loom-web starts");
        let input = child.stdin.take().unwrap();
        let mut output = child.stdout.take().unwrap();
        let (tx, came) = mpsc::channel();
        std::thread::spawn(move || loop {
            let mut head = [0u8; 5];
            if output.read_exact(&mut head).is_err() {
                return;
            }
            let len = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
            let mut body = vec![0u8; len];
            if output.read_exact(&mut body).is_err() || tx.send((head[0], body)).is_err() {
                return;
            }
        });
        Web { child, input, came }
    }

    fn send(&mut self, v: Value) {
        self.input
            .write_all(&framed(0, v.to_string().as_bytes()))
            .unwrap();
        self.input.flush().unwrap();
    }

    /// Waits up to 20 s for a message `found` gives a value for, passing over the rest;
    /// frames count each one.
    fn wait<T>(&self, frames: &mut usize, found: impl Fn(&Value) -> Option<T>) -> Option<T> {
        let until = Instant::now() + Duration::from_secs(20);
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match self.came.recv_timeout(left) {
                Ok((0, body)) => {
                    let v: Value = serde_json::from_slice(&body).unwrap();
                    if let Some(t) = found(&v) {
                        return Some(t);
                    }
                }
                Ok((1, _)) => *frames += 1,
                Ok(_) => {}
                Err(_) => return None,
            }
        }
        None
    }
}

/// What the page said in a `message`, as JSON.
fn page_said(v: &Value) -> Option<Value> {
    (v["t"] == "message").then(|| serde_json::from_str(v["body"].as_str()?).ok())?
}

#[test]
fn a_page_is_drawn_pressed_into_and_typed_in() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() && std::env::var_os("DISPLAY").is_none() {
        eprintln!("skipped: loom-web needs a display for GTK");
        return;
    }
    let mut web = Web::start();
    let mut frames = 0;
    assert!(web
        .wait(&mut frames, |v| (v["t"] == "ready").then_some(()))
        .is_some());
    let b64 = base64::engine::general_purpose::STANDARD.encode(PAGE);
    web.send(json!({
        "t": "open", "scheme": "panel-drive", "entry": "index.html",
        "files": {"index.html": b64}, "scripts": [], "w": 400, "h": 200,
    }));
    assert!(
        web.wait(&mut frames, |v| page_said(v)?.get("loaded").cloned())
            .is_some(),
        "the page loads"
    );
    // Drawn, as frames of its pixels.
    std::thread::sleep(Duration::from_millis(300));
    web.send(json!({"t": "pointer", "kind": "move", "x": 60, "y": 35}));
    let pressed = {
        web.send(
            json!({"t": "pointer", "kind": "down", "x": 60, "y": 35, "button": 1, "clicks": 1}),
        );
        web.send(json!({"t": "pointer", "kind": "up", "x": 60, "y": 35, "button": 1}));
        web.wait(&mut frames, |v| page_said(v)?.get("pressed").cloned())
    };
    assert_eq!(
        pressed,
        Some(json!([60, 35, 0])),
        "the press lands where it was"
    );
    for (key, text) in [("h", "h"), ("i", "i"), ("1", "!")] {
        let mods = if text == "!" {
            json!(["shift"])
        } else {
            json!([])
        };
        web.send(json!({"t": "key", "down": true, "key": key, "text": text, "mods": mods}));
        web.send(json!({"t": "key", "down": false, "key": key, "text": text, "mods": mods}));
    }
    let typed = web.wait(&mut frames, |v| {
        let s = page_said(v)?.get("typed")?.as_str()?.to_string();
        (s == "hi!").then_some(s)
    });
    assert_eq!(typed.as_deref(), Some("hi!"), "the keys go into the field");
    assert!(frames > 0, "it drew");
    web.send(json!({"t": "close"}));
    let _ = web.child.wait();
}
