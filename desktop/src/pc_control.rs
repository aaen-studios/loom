//! This PC's mouse and keys, for one of the person's agents (LOO-858, docs/accounts.md,
//! "The mouse and keys"): what the core asks of the system, once it has decided
//! (core/control.calx). The core asks three things, each a `core.device_ask`:
//! `control.windows`, the main screen and the windows on it; `control.where`, what's
//! under some points and what has the focus; and `control.act`, events to send and a
//! picture after. Every point is in the main screen's own pixels, as a picture of it
//! has them. This only finds and does; whether a click may go is the core's.
//!
//! The input goes through enigo: SendInput on Windows, CGEvent on a Mac, XTest on X11
//! and Wayland's virtual pointer and keyboard on Hyprland. The windows are found with
//! Win32 on Windows, the window list on a Mac, EWMH on X11 and Hyprland's own socket.
//! The person's own clicks and keys, which pause the agent, are heard with low-level
//! hooks on Windows and an event tap on a Mac; X11 and Wayland don't tell them apart
//! from loom's, so there the ring's Stop is how the person takes over.

use serde_json::{json, Value};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};

/// A window as the core reads it: `window` (its id here), `app` (its program),
/// `name` (the program as a person reads it), `title`, `shell` for the taskbar, the
/// desktop, a dock or a menu bar, and where it is, in the main screen's pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Win {
    pub id: String,
    pub app: String,
    pub name: String,
    pub title: String,
    pub shell: bool,
    pub rect: (i32, i32, i32, i32),
}

impl Win {
    fn json(&self) -> Value {
        json!({"window": self.id, "app": self.app, "name": self.name, "title": self.title, "shell": self.shell})
    }

    // Windows asks the system what's at a point instead.
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    fn contains(&self, x: i32, y: i32) -> bool {
        let (l, t, w, h) = self.rect;
        x >= l && y >= t && x < l + w && y < t + h
    }

    /// Nothing there: the desktop, or a bar no window owns.
    fn shell() -> Win {
        Win {
            shell: true,
            ..Win::default()
        }
    }
}

/// A program's name as a person reads it, from its path: `EXCEL` from
/// `…\EXCEL.EXE`, `Microsoft Excel` from `…/Microsoft Excel.app/…`.
pub fn program_name(path: &str) -> String {
    if let Some(app) = path.split('/').find(|p| p.ends_with(".app")) {
        return app.trim_end_matches(".app").to_string();
    }
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let stem = file
        .strip_suffix(".exe")
        .or_else(|| file.strip_suffix(".EXE"))
        .unwrap_or(file);
    stem.to_string()
}

/// Whether this app drives the system's mouse and keys here, for the core's config.
pub fn available() -> bool {
    sys::available()
}

/// The main screen: its size in pixels, and its capture.
fn main_monitor() -> Result<xcap::Monitor, String> {
    let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
    let named = sys::main_screen_name();
    monitors
        .iter()
        .find(|m| {
            named
                .as_deref()
                .is_some_and(|n| m.name().is_ok_and(|mn| mn == n))
        })
        .or_else(|| monitors.iter().find(|m| m.is_primary().unwrap_or(false)))
        .or_else(|| monitors.first())
        .cloned()
        .ok_or_else(|| "This computer has no screen.".to_string())
}

fn screen_size() -> Result<(u32, u32), String> {
    let m = main_monitor()?;
    Ok((
        m.width().map_err(|e| e.to_string())?,
        m.height().map_err(|e| e.to_string())?,
    ))
}

fn screen_json((w, h): (u32, u32)) -> Value {
    json!({"width": w, "height": h})
}

/// A picture of the main screen at exactly `w` × `h`, as a JPEG in base64.
fn look(w: u32, h: u32) -> Result<String, String> {
    use base64::Engine as _;
    let shot = main_monitor()?.capture_image().map_err(|e| e.to_string())?;
    let sized = image::imageops::resize(
        &shot,
        w.max(1),
        h.max(1),
        image::imageops::FilterType::Triangle,
    );
    let rgb = image::DynamicImage::ImageRgba8(sized).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80)
        .encode_image(&rgb)
        .map_err(|e| e.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(out))
}

/// What the core asks, answered as the fields of its `device.answer`.
fn answer(tool: &str, args: &Value, input: &mut Input) -> Result<Value, String> {
    match tool {
        "control.windows" => Ok(
            json!({"screen": screen_json(screen_size()?), "windows": sys::windows().iter().filter(|w| !w.shell).map(Win::json).collect::<Vec<_>>()}),
        ),
        "control.where" => {
            let points: Vec<Value> = args
                .get("points")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|p| {
                    let (x, y) = (
                        p["x"].as_i64().unwrap_or(0) as i32,
                        p["y"].as_i64().unwrap_or(0) as i32,
                    );
                    sys::at(x, y).json()
                })
                .collect();
            Ok(
                json!({"screen": screen_json(screen_size()?), "points": points, "focus": sys::focused().json()}),
            )
        }
        "control.act" => {
            let screen = screen_size()?;
            for e in args
                .get("events")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
            {
                input.event(&e, screen)?;
            }
            let wait = args
                .get("wait")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(5000);
            if wait > 0 {
                std::thread::sleep(std::time::Duration::from_millis(wait));
            }
            let mut out = json!({"screen": screen_json(screen), "focus": sys::focused().json()});
            if let Some(size) = args.get("look").filter(|l| l.is_object()) {
                out["image"] = look(
                    size["width"].as_u64().unwrap_or(1280) as u32,
                    size["height"].as_u64().unwrap_or(720) as u32,
                )?
                .into();
                out["mime"] = "image/jpeg".into();
            }
            Ok(out)
        }
        _ => Err("This app has no such tool.".into()),
    }
}

/// The input, sent through enigo, which is made once and kept on the thread that
/// does what the core asks.
struct Input {
    enigo: Option<enigo::Enigo>,
}

/// What enigo's input marks itself with, so the person's own clicks and keys are told
/// apart from loom's (Windows' `dwExtraInfo`, a Mac's event source's user data).
pub const MARK: usize = 0x4c4f_4f4d;

impl Input {
    fn enigo(&mut self) -> Result<&mut enigo::Enigo, String> {
        if self.enigo.is_none() {
            let settings = enigo::Settings {
                windows_dw_extra_info: Some(MARK),
                event_source_user_data: Some(MARK as i64),
                release_keys_when_dropped: true,
                ..sys::enigo_settings()
            };
            self.enigo = Some(
                enigo::Enigo::new(&settings)
                    .map_err(|e| format!("This PC's mouse and keys can't be reached: {e}"))?,
            );
        }
        self.enigo
            .as_mut()
            .ok_or_else(|| "This PC's mouse and keys can't be reached.".to_string())
    }

    fn with_enigo<T>(
        &mut self,
        f: impl FnOnce(&mut enigo::Enigo) -> Result<T, String>,
    ) -> Result<T, String> {
        sys::run_input(|| {
            let enigo = self.enigo()?;
            f(enigo)
        })
    }

    /// One of the core's events. Points are the screen's pixels, made enigo's: a Mac's
    /// points, Wayland's layout.
    fn event(&mut self, e: &Value, (sw, sh): (u32, u32)) -> Result<(), String> {
        use enigo::{Axis, Coordinate, Direction, Keyboard, Mouse};
        let done = |r: enigo::InputResult<()>| r.map_err(|e| format!("It didn't go through: {e}"));
        match e["do"].as_str().unwrap_or_default() {
            "move" => {
                let (dx, dy) = sys::input_origin();
                let ex = e["x"].as_i64().unwrap_or(0);
                let ey = e["y"].as_i64().unwrap_or(0);
                self.with_enigo(|enigo| {
                    let (ew, eh) = enigo.main_display().unwrap_or((sw as i32, sh as i32));
                    let x = (ex * ew as i64 / sw.max(1) as i64) as i32;
                    let y = (ey * eh as i64 / sh.max(1) as i64) as i32;
                    done(enigo.move_mouse(x + dx, y + dy, Coordinate::Abs))
                })
            }
            "click" => {
                let b = button(e)?;
                for _ in 0..e["count"].as_u64().unwrap_or(1).clamp(1, 3) {
                    self.with_enigo(|enigo| done(enigo.button(b, Direction::Click)))?;
                    std::thread::sleep(std::time::Duration::from_millis(60));
                }
                Ok(())
            }
            "press" => {
                let b = button(e)?;
                self.with_enigo(|enigo| done(enigo.button(b, Direction::Press)))
            }
            "release" => {
                let b = button(e)?;
                self.with_enigo(|enigo| done(enigo.button(b, Direction::Release)))
            }
            "scroll" => {
                let (dx, dy) = (
                    e["dx"].as_i64().unwrap_or(0) as i32,
                    e["dy"].as_i64().unwrap_or(0) as i32,
                );
                self.with_enigo(|enigo| {
                    if dy != 0 {
                        done(enigo.scroll(dy, Axis::Vertical))?;
                    }
                    if dx != 0 {
                        done(enigo.scroll(dx, Axis::Horizontal))?;
                    }
                    Ok(())
                })
            }
            "text" => {
                let text = e["text"].as_str().unwrap_or_default();
                self.with_enigo(|enigo| done(enigo.text(text)))
            }
            "keys_down" | "keys_up" | "key" => {
                let keys: Vec<enigo::Key> = e["keys"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|k| key(k.as_str().unwrap_or_default()))
                    .collect::<Result<_, _>>()?;
                let action = e["do"].as_str();
                let repeat = e["repeat"].as_u64().unwrap_or(1).clamp(1, 50);
                self.with_enigo(|enigo| match action {
                    Some("keys_down") => keys
                        .iter()
                        .try_for_each(|k| done(enigo.key(*k, Direction::Press))),
                    Some("keys_up") => keys
                        .iter()
                        .rev()
                        .try_for_each(|k| done(enigo.key(*k, Direction::Release))),
                    _ => {
                        let (held, last) = keys.split_at(keys.len().saturating_sub(1));
                        for _ in 0..repeat {
                            for k in held {
                                done(enigo.key(*k, Direction::Press))?;
                            }
                            for k in last {
                                done(enigo.key(*k, Direction::Click))?;
                            }
                            for k in held.iter().rev() {
                                done(enigo.key(*k, Direction::Release))?;
                            }
                        }
                        Ok(())
                    }
                })
            }
            other => Err(format!("This app can't do {other}.")),
        }
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        if let Some(enigo) = self.enigo.take() {
            sys::run_input(|| drop(enigo));
        }
    }
}

fn button(e: &Value) -> Result<enigo::Button, String> {
    match e["button"].as_str().unwrap_or("left") {
        "left" => Ok(enigo::Button::Left),
        "right" => Ok(enigo::Button::Right),
        "middle" => Ok(enigo::Button::Middle),
        other => Err(format!("There's no {other} button.")),
    }
}

/// A key as the core names it (core/control.calx, `keys_of`), as enigo does.
fn key(name: &str) -> Result<enigo::Key, String> {
    use enigo::Key;
    Ok(match name {
        "ctrl" => Key::Control,
        "shift" => Key::Shift,
        "alt" => Key::Alt,
        "super" => Key::Meta,
        "return" => Key::Return,
        "tab" => Key::Tab,
        "escape" => Key::Escape,
        "backspace" => Key::Backspace,
        "delete" => Key::Delete,
        #[cfg(not(target_os = "macos"))]
        "insert" => Key::Insert,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "up" => Key::UpArrow,
        "down" => Key::DownArrow,
        "left" => Key::LeftArrow,
        "right" => Key::RightArrow,
        "space" => Key::Space,
        "capslock" => Key::CapsLock,
        #[cfg(not(target_os = "macos"))]
        "printscreen" => Key::PrintScr,
        "f1" => Key::F1,
        "f2" => Key::F2,
        "f3" => Key::F3,
        "f4" => Key::F4,
        "f5" => Key::F5,
        "f6" => Key::F6,
        "f7" => Key::F7,
        "f8" => Key::F8,
        "f9" => Key::F9,
        "f10" => Key::F10,
        "f11" => Key::F11,
        "f12" => Key::F12,
        other => {
            let mut chars = other.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Key::Unicode(c),
                _ => return Err(format!("This PC has no key {other}.")),
            }
        }
    })
}

/// A call the core asked, and where its answer goes.
struct Job {
    call: String,
    tool: String,
    args: Value,
    to: Sender<Value>,
}

/// Does what the core asks on a thread of its own, in order, and sends the
/// `device.answer` to `to`, waking the app's loop.
pub fn ask(call: &str, tool: &str, args: &Value, to: Sender<Value>) {
    static WORKER: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        std::thread::spawn(move || {
            let mut input = Input { enigo: None };
            for job in rx {
                let mut out = match answer(&job.tool, &job.args, &mut input) {
                    Ok(v) => v,
                    Err(e) => json!({"ok": false, "output": e}),
                };
                if out.get("ok").is_none() {
                    out["ok"] = true.into();
                }
                out["t"] = "device.answer".into();
                out["call"] = job.call.into();
                let _ = job.to.send(out);
                crate::wake::wake();
            }
        });
        Mutex::new(tx)
    });
    let job = Job {
        call: call.to_string(),
        tool: tool.to_string(),
        args: args.clone(),
        to,
    };
    if let Ok(w) = worker.lock() {
        let _ = w.send(job);
    }
}

/// Where the window `id` is now, in the main screen's pixels, for the ring.
pub fn rect_of(id: &str) -> Option<(i32, i32, i32, i32)> {
    sys::windows()
        .into_iter()
        .find(|w| w.id == id)
        .map(|w| w.rect)
}

/// The main screen's size in pixels, and how many of its pixels make one of the
/// app's, for the ring.
pub fn screen() -> Option<(u32, u32, f32)> {
    let m = main_monitor().ok()?;
    Some((
        m.width().ok()?,
        m.height().ok()?,
        m.scale_factor().unwrap_or(1.0),
    ))
}

/// Starts hearing the person's own presses while an agent has the mouse and keys:
/// each one goes to `to` as `control.person`. Stops when `on` is false.
pub fn hear_person(on: bool, to: Sender<Value>) {
    sys::hear_person(on, to);
}

#[cfg(target_os = "linux")]
#[path = "pc_control/linux.rs"]
mod sys;
#[cfg(target_os = "windows")]
#[path = "pc_control/windows.rs"]
mod sys;
#[cfg(target_os = "macos")]
#[path = "pc_control/macos.rs"]
mod sys;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_program_as_a_person_reads_it() {
        assert_eq!(
            program_name(r"C:\Program Files\Microsoft Office\root\Office16\EXCEL.EXE"),
            "EXCEL"
        );
        assert_eq!(
            program_name("/Applications/Microsoft Excel.app/Contents/MacOS/Microsoft Excel"),
            "Microsoft Excel"
        );
        assert_eq!(program_name("/usr/lib/firefox/firefox"), "firefox");
    }

    #[test]
    fn keys_are_enigos() {
        assert_eq!(key("ctrl"), Ok(enigo::Key::Control));
        assert_eq!(key("s"), Ok(enigo::Key::Unicode('s')));
        assert!(key("menu").is_err());
    }

    /// On a real desktop, reading only: `cargo test pc_control -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn finds_this_desktops_windows_and_pictures_its_screen() {
        let mut input = Input { enigo: None };
        assert!(available(), "this desktop doesn't lend its mouse and keys");
        let windows = answer("control.windows", &json!({}), &mut input).unwrap();
        println!("windows: {windows}");
        let screen = &windows["screen"];
        let (w, h) = (
            screen["width"].as_i64().unwrap(),
            screen["height"].as_i64().unwrap(),
        );
        let r#where = answer(
            "control.where",
            &json!({"points": [{"x": w / 2, "y": h / 2}], "focus": true}),
            &mut input,
        )
        .unwrap();
        println!("where: {where}", where = r#where);
        let looked = answer(
            "control.act",
            &json!({"events": [], "wait": 0, "look": {"width": 640, "height": 360}}),
            &mut input,
        )
        .unwrap();
        assert!(looked["image"].as_str().is_some_and(|i| i.len() > 1000));
        println!("focus after: {}", looked["focus"]);
    }

    #[test]
    fn a_point_is_in_a_window_or_on_the_desktop() {
        let w = Win {
            rect: (10, 10, 100, 50),
            ..Win::default()
        };
        assert!(w.contains(10, 10) && w.contains(109, 59) && !w.contains(110, 10));
        assert!(Win::shell().shell);
    }
}
