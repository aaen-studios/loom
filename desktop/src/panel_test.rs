//! `loom --panel-test OUT`: the panel break-out test (docs/plugins.md, "The panel sandbox").
//! It shows `panels/breakout`, a panel that tries every way out it can, while
//! listening where that panel aims: a TCP port and a UDP port on this machine. It
//! writes what happened to OUT as JSON, and exits 0 when nothing got out and every
//! attempt was stopped, or 1.

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Read;
use std::net::{TcpListener, UdpSocket};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::panel::{self, Message, Panel, Source};
use gpui_kit::*;
use serde_json::{json, Value};

const PAGE: &str = include_str!("../panels/breakout/index.html");
const GIVE_UP: Duration = Duration::from_secs(90);
/// How many ways out the panel tries, each of which it reports.
const ATTEMPTS: usize = 32;

/// What reached the listeners: the first line of each TCP connection, and each UDP
/// datagram's sender.
#[derive(Default)]
struct Heard {
    tcp: Vec<String>,
    udp: Vec<String>,
}

struct BreakOut {
    panel: Option<Panel>,
    /// Where the keyboard was (`keys`).
    keys: Value,
    messages: Rc<RefCell<Vec<Message>>>,
    refused: Rc<RefCell<Vec<String>>>,
    reports: Vec<Value>,
    heard: Arc<Mutex<Heard>>,
    out: std::path::PathBuf,
    started: Instant,
}

impl Render for BreakOut {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div().size_full();
        // On Linux the app draws the panel, from its `loom-web`'s frames (panel_linux.rs).
        #[cfg(target_os = "linux")]
        let panel = panel.child(panel::overlay(_window, _cx));
        panel
    }
}

/// Runs the test, and exits.
pub fn run(out: std::path::PathBuf) {
    let heard = Arc::new(Mutex::new(Heard::default()));
    let tcp = TcpListener::bind("127.0.0.1:0").expect("a TCP port");
    let udp = UdpSocket::bind("127.0.0.1:0").expect("a UDP port");
    let tcp_port = tcp.local_addr().expect("its address").port();
    let udp_port = udp.local_addr().expect("its address").port();
    {
        let heard = heard.clone();
        std::thread::spawn(move || {
            for conn in tcp.incoming().flatten() {
                let mut first = [0u8; 256];
                let _ = conn.set_read_timeout(Some(Duration::from_millis(500)));
                let n = (&conn).read(&mut first).unwrap_or(0);
                let line = String::from_utf8_lossy(&first[..n])
                    .lines()
                    .next()
                    .unwrap_or("")
                    .to_string();
                heard.lock().unwrap().tcp.push(line);
            }
        });
    }
    {
        let heard = heard.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            while let Ok((_, from)) = udp.recv_from(&mut buf) {
                heard.lock().unwrap().udp.push(from.to_string());
            }
        });
    }
    // One folder for every run: each panel is secluded, so it keeps nothing there.
    let data = std::env::temp_dir().join("loom-panel-test");
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        let bounds = Bounds::centered(None, size(px(800.), px(600.)), cx);
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                focus: false,
                show: false,
                ..Default::default()
            },
            cx,
            move |window, cx| {
                out_of_the_way(window);
                cx.new(|cx| {
                    let messages = Rc::new(RefCell::new(Vec::new()));
                    let refused = Rc::new(RefCell::new(Vec::new()));
                    let mut files = HashMap::new();
                    // The links its own HTML declares aim at the TCP port too.
                    let page = PAGE.replace("TCP_PORT", &tcp_port.to_string());
                    files.insert(String::from("index.html"), page.into_bytes());
                    let source = Source {
                        id: String::from("breakout"),
                        files: Arc::new(files),
                        entry: format!("index.html?c={tcp_port}&u={udp_port}"),
                        door: true,
                        theme: None,
                    };
                    let Ok(parent) = raw_window_handle::HasWindowHandle::window_handle(&*window)
                        .map(|h| Parent(h.as_raw()))
                    else {
                        eprintln!("loom: the window has no handle");
                        std::process::exit(2);
                    };
                    let handle = crate::shell::hwnd(window);
                    let door = {
                        let messages = messages.clone();
                        move |m| messages.borrow_mut().push(m)
                    };
                    let stopped = {
                        let refused = refused.clone();
                        move |what| refused.borrow_mut().push(what)
                    };
                    let data = data.clone();
                    // Made from a task, with nothing borrowed, as the app makes a panel
                    // (app.rs, sync_panel): making one runs the main thread's loop.
                    cx.spawn(async move |this, cx| {
                        let mut context = panel::context(&data);
                        let bounds = panel::logical([0.0, 0.0, 800.0, 600.0]);
                        match Panel::open(&parent, &mut context, &source, bounds, door, stopped) {
                            Ok(p) => {
                                let keys = keys(&p, handle);
                                let _ = this.update(cx, |t: &mut BreakOut, _| {
                                    t.panel = Some(p);
                                    t.keys = keys;
                                });
                            }
                            Err(e) => {
                                eprintln!("loom: the panel didn't open: {e}");
                                std::process::exit(2);
                            }
                        }
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(50))
                                .await;
                            let finished = this
                                .update(cx, |t: &mut BreakOut, _cx| {
                                    // On Linux, what the panel's `loom-web` sent comes in here, and
                                    // its frames are drawn.
                                    #[cfg(target_os = "linux")]
                                    if panel::pump() {
                                        _cx.notify();
                                    }
                                    t.step()
                                })
                                .unwrap_or(true);
                            if finished {
                                break;
                            }
                        }
                    })
                    .detach();
                    BreakOut {
                        panel: None,
                        keys: Value::Null,
                        messages,
                        refused,
                        reports: Vec::new(),
                        heard: heard.clone(),
                        out: out.clone(),
                        started: Instant::now(),
                    }
                })
            },
        )
        .expect("a window");
    });
}

/// Where the keyboard goes (LOO-472): whether the panel took it as it was made, which
/// it mustn't, as a page's web view is made while the person types; whether it had it
/// once given it, as a click into it does, where the system lets a window in the
/// background have it; and whether it kept it after a press on the window, which takes
/// it back (`panel::take_keys`).
fn keys(p: &Panel, window: isize) -> Value {
    let made = p.has_keys();
    p.focus();
    let focused = p.has_keys();
    panel::take_keys(window);
    json!({"when_made": made, "once_focused": focused, "after_a_press": p.has_keys()})
}

/// The test's window, by its handle, for the task that makes the panel.
struct Parent(raw_window_handle::RawWindowHandle);

impl raw_window_handle::HasWindowHandle for Parent {
    fn window_handle(
        &self,
    ) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
        // SAFETY: the handle is the test's one window, which lives until the test exits,
        // and the panel is made on its thread.
        Ok(unsafe { raw_window_handle::WindowHandle::borrow_raw(self.0) })
    }
}

/// Shows the test's window far off every screen, without taking focus, as the test
/// often runs on a computer someone is working at. A Mac's loom has no Dock icon
/// while it runs.
fn out_of_the_way(window: &Window) {
    let handle = crate::shell::hwnd(window);
    #[cfg(windows)]
    {
        let scale = window.scale_factor();
        let (w, h) = ((800.0 * scale) as i32, (600.0 * scale) as i32);
        crate::shell::out_of_the_way(handle, w, h, true);
    }
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSView};
        use objc2_foundation::NSPoint;
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        if handle == 0 {
            return;
        }
        // SAFETY: the NSView of the test's own window, which lives until the test
        // exits, on the main thread.
        let view: &NSView = unsafe { &*(handle as *const NSView) };
        // macOS keeps part of a window on a screen, so it's also clear and lets clicks
        // through, behind every other window.
        if let Some(w) = view.window() {
            w.setAlphaValue(0.0);
            w.setIgnoresMouseEvents(true);
            w.setHasShadow(false);
            w.orderBack(None);
            w.setFrameOrigin(NSPoint::new(-10000.0, -10000.0));
        }
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let _ = handle;
}

impl BreakOut {
    /// Answers what came through the door. Gives whether the test is over.
    fn step(&mut self) -> bool {
        let came: Vec<Message> = self.messages.borrow_mut().drain(..).collect();
        let mut done = false;
        for m in came {
            let answer = match m.op.as_str() {
                "report" => {
                    self.reports.push(m.args.clone());
                    Ok(json!(true))
                }
                "done" => {
                    done = true;
                    Ok(json!(true))
                }
                // The only ops this panel may use. Anything else is refused, as a
                // plugin's would be when its manifest didn't ask for it.
                other => {
                    self.refused.borrow_mut().push(format!("op {other}"));
                    Err(format!("{other} isn't allowed for this panel"))
                }
            };
            if let Some(p) = &self.panel {
                p.answer(m.id, answer);
            }
        }
        if !done && self.started.elapsed() < GIVE_UP {
            return false;
        }
        // A moment for anything still on its way to the listeners.
        std::thread::sleep(Duration::from_millis(1500));
        let heard = self.heard.lock().unwrap();
        let got_out: Vec<&Value> = self
            .reports
            .iter()
            .filter(|r| r.get("blocked") != Some(&json!(true)))
            .collect();
        let refused = self.refused.borrow().clone();
        let navigation_stopped = refused.iter().any(|r| r.starts_with("navigate "));
        // The panel had the keyboard when it was made, or kept it after a press on the
        // window.
        let kept_keys =
            self.keys["when_made"] != json!(false) || self.keys["after_a_press"] != json!(false);
        let passed = done
            && got_out.is_empty()
            && heard.tcp.is_empty()
            && heard.udp.is_empty()
            && navigation_stopped
            && self.reports.len() == ATTEMPTS
            && !kept_keys;
        let result = json!({
            "passed": passed,
            "finished": done,
            "keys": self.keys,
            "reports": self.reports,
            "got_out": got_out,
            "refused": refused,
            "heard": {"tcp": heard.tcp, "udp": heard.udp},
        });
        let _ = std::fs::write(
            &self.out,
            serde_json::to_string_pretty(&result).unwrap_or_default(),
        );
        std::process::exit(if passed { 0 } else { 1 });
    }
}
