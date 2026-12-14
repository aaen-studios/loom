//! The mouse and keys on Linux (pc_control.rs): on Hyprland, its windows from its own
//! socket and the input through Wayland's virtual pointer and keyboard; on X11, the
//! windows from EWMH and the input through XTest. Other Wayland desktops give an app
//! neither the windows nor a way in, so there loom doesn't lend them yet. Neither tells
//! the person's own clicks from loom's, so nothing pauses the agent here: the ring's
//! Stop does.

use super::{program_name, Win};
use serde_json::Value;
use std::io::{Read, Write};
use std::sync::mpsc::Sender;

fn hyprland_socket() -> Option<std::path::PathBuf> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    [
        format!("{runtime}/hypr/{sig}/.socket.sock"),
        format!("/tmp/hypr/{sig}/.socket.sock"),
    ]
    .into_iter()
    .map(std::path::PathBuf::from)
    .find(|p| p.exists())
}

/// What Hyprland says to `ask` (`j/clients`, `j/monitors`), as JSON.
fn hyprland(ask: &str) -> Option<Value> {
    let mut s = std::os::unix::net::UnixStream::connect(hyprland_socket()?).ok()?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(2)))
        .ok()?;
    s.write_all(ask.as_bytes()).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    serde_json::from_str(&out).ok()
}

fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

pub fn available() -> bool {
    if wayland() {
        return hyprland_socket().is_some();
    }
    std::env::var_os("DISPLAY").is_some() && x11::connect().is_some()
}

/// Hyprland's monitor the main screen is: the focused one, with where it is in the
/// layout and its scale.
fn monitor() -> Option<(String, f64, f64, f64, i64)> {
    let all = hyprland("j/monitors")?;
    let list = all.as_array()?;
    let m = list
        .iter()
        .find(|m| m["focused"].as_bool() == Some(true))
        .or(list.first())?;
    Some((
        m["name"].as_str()?.to_string(),
        m["x"].as_f64()?,
        m["y"].as_f64()?,
        m["scale"].as_f64().unwrap_or(1.0),
        m["activeWorkspace"]["id"].as_i64().unwrap_or(0),
    ))
}

pub fn main_screen_name() -> Option<String> {
    if wayland() {
        return monitor().map(|m| m.0);
    }
    None
}

/// The windows on the main screen, front to back.
pub fn windows() -> Vec<Win> {
    if !wayland() {
        return x11::windows();
    }
    let (Some((_, mx, my, scale, workspace)), Some(clients)) = (monitor(), hyprland("j/clients"))
    else {
        return Vec::new();
    };
    let mut shown: Vec<&Value> = clients
        .as_array()
        .map(|c| {
            c.iter()
                .filter(|c| {
                    c["mapped"].as_bool() == Some(true)
                        && c["hidden"].as_bool() != Some(true)
                        && c["workspace"]["id"].as_i64() == Some(workspace)
                })
                .collect()
        })
        .unwrap_or_default();
    // Floating windows are over tiled ones, and the one used last is in front.
    shown.sort_by_key(|c| {
        (
            c["floating"].as_bool() != Some(true),
            c["focusHistoryID"].as_i64().unwrap_or(i64::MAX),
        )
    });
    shown
        .iter()
        .map(|c| {
            let at = |k: &str, i: usize| c[k][i].as_f64().unwrap_or(0.0);
            let pid = c["pid"].as_i64().unwrap_or(0);
            let app = std::fs::read_link(format!("/proc/{pid}/exe"))
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|_| c["class"].as_str().unwrap_or_default().to_string());
            let class = c["class"].as_str().unwrap_or_default();
            Win {
                id: c["address"].as_str().unwrap_or_default().to_string(),
                name: if class.is_empty() {
                    program_name(&app)
                } else {
                    class.to_string()
                },
                app,
                title: c["title"].as_str().unwrap_or_default().to_string(),
                shell: false,
                rect: (
                    ((at("at", 0) - mx) * scale) as i32,
                    ((at("at", 1) - my) * scale) as i32,
                    (at("size", 0) * scale) as i32,
                    (at("size", 1) * scale) as i32,
                ),
            }
        })
        .collect()
}

pub fn at(x: i32, y: i32) -> Win {
    windows()
        .into_iter()
        .find(|w| w.contains(x, y))
        .unwrap_or_else(Win::shell)
}

pub fn focused() -> Win {
    if !wayland() {
        return x11::focused();
    }
    let Some(active) = hyprland("j/activewindow") else {
        return Win::shell();
    };
    let id = active["address"].as_str().unwrap_or_default();
    windows()
        .into_iter()
        .find(|w| w.id == id)
        .unwrap_or_else(Win::shell)
}

/// Only one way in: Wayland's, or X11's, so nothing is sent twice.
pub fn enigo_settings() -> enigo::Settings {
    if wayland() {
        enigo::Settings {
            x11_display: Some(":loom-no-x11".into()),
            ..Default::default()
        }
    } else {
        enigo::Settings {
            wayland_display: Some("loom-no-wayland".into()),
            ..Default::default()
        }
    }
}

/// Where the main screen starts in what the input's points are in.
pub fn input_origin() -> (i32, i32) {
    if wayland() {
        return (0, 0);
    }
    x11::main_origin()
}

pub fn run_input<T, F: FnOnce() -> T>(f: F) -> T {
    f()
}

pub fn hear_person(_on: bool, _to: Sender<Value>) {}

mod x11 {
    use super::{program_name, Win};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, Window};
    use x11rb::rust_connection::RustConnection;

    pub fn connect() -> Option<(RustConnection, Window)> {
        let (conn, n) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(n)?.root;
        Some((conn, root))
    }

    fn atom(conn: &RustConnection, name: &str) -> u32 {
        conn.intern_atom(false, name.as_bytes())
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| r.atom)
            .unwrap_or(0)
    }

    fn words(conn: &RustConnection, w: Window, prop: u32, kind: u32) -> Vec<u32> {
        conn.get_property(false, w, prop, kind, 0, 4096)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|r| r.value32().map(|v| v.collect()))
            .unwrap_or_default()
    }

    fn text(conn: &RustConnection, w: Window, prop: u32) -> String {
        conn.get_property(false, w, prop, AtomEnum::ANY, 0, 1024)
            .ok()
            .and_then(|c| c.reply().ok())
            .map(|r| String::from_utf8_lossy(&r.value).into_owned())
            .unwrap_or_default()
    }

    /// Where the main screen starts on the root window.
    pub fn main_origin() -> (i32, i32) {
        xcap::Monitor::all()
            .ok()
            .and_then(|ms| ms.into_iter().find(|m| m.is_primary().unwrap_or(false)))
            .map(|m| (m.x().unwrap_or(0), m.y().unwrap_or(0)))
            .unwrap_or((0, 0))
    }

    pub fn windows() -> Vec<Win> {
        let Some((conn, root)) = connect() else {
            return Vec::new();
        };
        let (ox, oy) = main_origin();
        let stacking = atom(&conn, "_NET_CLIENT_LIST_STACKING");
        let (name_atom, utf8, pid_atom, kind_atom) = (
            atom(&conn, "_NET_WM_NAME"),
            atom(&conn, "UTF8_STRING"),
            atom(&conn, "_NET_WM_PID"),
            atom(&conn, "_NET_WM_WINDOW_TYPE"),
        );
        let shells = [
            atom(&conn, "_NET_WM_WINDOW_TYPE_DOCK"),
            atom(&conn, "_NET_WM_WINDOW_TYPE_DESKTOP"),
        ];
        let mut list = words(&conn, root, stacking, AtomEnum::WINDOW.into());
        list.reverse();
        list.into_iter()
            .filter_map(|w| {
                let g = conn.get_geometry(w).ok()?.reply().ok()?;
                let t = conn
                    .translate_coordinates(w, root, 0, 0)
                    .ok()?
                    .reply()
                    .ok()?;
                let class = text(&conn, w, AtomEnum::WM_CLASS.into());
                let class = class.split('\0').nth(1).unwrap_or_default().to_string();
                let pid = words(&conn, w, pid_atom, AtomEnum::CARDINAL.into())
                    .first()
                    .copied()
                    .unwrap_or(0);
                let app = std::fs::read_link(format!("/proc/{pid}/exe"))
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|_| class.clone());
                let title = conn
                    .get_property(false, w, name_atom, utf8, 0, 1024)
                    .ok()
                    .and_then(|c| c.reply().ok())
                    .map(|r| String::from_utf8_lossy(&r.value).into_owned())
                    .unwrap_or_default();
                Some(Win {
                    id: format!("0x{w:x}"),
                    name: if class.is_empty() {
                        program_name(&app)
                    } else {
                        class
                    },
                    app,
                    title,
                    shell: words(&conn, w, kind_atom, AtomEnum::ATOM.into())
                        .iter()
                        .any(|k| shells.contains(k)),
                    rect: (
                        i32::from(t.dst_x) - ox,
                        i32::from(t.dst_y) - oy,
                        i32::from(g.width),
                        i32::from(g.height),
                    ),
                })
            })
            .collect()
    }

    pub fn focused() -> Win {
        let Some((conn, root)) = connect() else {
            return Win::shell();
        };
        let active = words(
            &conn,
            root,
            atom(&conn, "_NET_ACTIVE_WINDOW"),
            AtomEnum::WINDOW.into(),
        )
        .first()
        .copied()
        .unwrap_or(0);
        let id = format!("0x{active:x}");
        windows()
            .into_iter()
            .find(|w| w.id == id)
            .unwrap_or_else(Win::shell)
    }
}
