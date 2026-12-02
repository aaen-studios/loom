//! What a view's pointer, wheel and key handlers hear (docs/weft-ir.md, "Input"), as
//! the web names it: where on the node, in its own pixels or its drawing's space, and
//! which keys, so a view's logic reads the same from each app.

use serde_json::{json, Value};

/// Moves, hovers and wheels go at most this often (a frame at 60 a second).
pub const FRAME: std::time::Duration = std::time::Duration::from_millis(16);
/// Pixels a wheel's line turns, as the web counts one.
pub const LINE: f32 = 16.0;

/// The keys held with a pointer or a key: `meta` is ⌘, or the Windows key.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mods {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub meta: bool,
}

fn round2(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

/// Where `at` (the window's pixels) is on a node drawn at `origin`, `size` big, with
/// the person's text `scale`: in its own pixels from its top left, or, for a drawing
/// (`vb`, and whether it fills its box rather than fits in it), in its viewBox space.
pub fn local(
    at: (f32, f32),
    origin: (f32, f32),
    size: (f32, f32),
    scale: f32,
    drawing: Option<([f32; 4], bool)>,
) -> (f64, f64) {
    let (x, y) = (at.0 - origin.0, at.1 - origin.1);
    let (w, h) = (size.0.max(1e-6), size.1.max(1e-6));
    let (x, y) = match drawing {
        Some(([vx, vy, vw, vh], true)) => (vx + x / w * vw, vy + y / h * vh),
        Some(([vx, vy, vw, vh], false)) => {
            let k = (w / vw.max(1e-6)).min(h / vh.max(1e-6)).max(1e-6);
            (
                vx + (x - (w - vw * k) / 2.0) / k,
                vy + (y - (h - vh * k) / 2.0) / k,
            )
        }
        None => (x / scale.max(1e-6), y / scale.max(1e-6)),
    };
    (round2(x), round2(y))
}

/// A pointer's value: `{x, y, id, kind, buttons, shift, alt, ctrl, meta}`. The desktop
/// has one pointer, the mouse.
pub fn pointer((x, y): (f64, f64), pressed: bool, m: Mods) -> Value {
    json!({
        "x": x, "y": y, "id": 1, "kind": "mouse", "buttons": u8::from(pressed),
        "shift": m.shift, "alt": m.alt, "ctrl": m.ctrl, "meta": m.meta,
    })
}

/// A wheel's value: `{x, y, dx, dy, shift, alt, ctrl, meta}`, `dy` more than 0 turned
/// towards the person, as the web's.
pub fn wheel((x, y): (f64, f64), (dx, dy): (f32, f32), m: Mods) -> Value {
    json!({
        "x": x, "y": y, "dx": round2(dx), "dy": round2(dy),
        "shift": m.shift, "alt": m.alt, "ctrl": m.ctrl, "meta": m.meta,
    })
}

/// A wheel's value with the turns of one waiting before it added in, so a frame's
/// turns go as one.
pub fn add_turns(had: Option<&Value>, now: Value) -> Value {
    let (Some(had), Value::Object(mut o)) = (had, now.clone()) else {
        return now;
    };
    for k in ["dx", "dy"] {
        let sum = had.get(k).and_then(Value::as_f64).unwrap_or(0.0)
            + o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        o.insert(k.into(), json!((sum * 100.0).round() / 100.0));
    }
    Value::Object(o)
}

/// A key's value: `{key, code, shift, alt, ctrl, meta, repeat}`, named as the web
/// names them, from the app's `key` (`a`, `enter`, `left`) and what it types.
pub fn key(key: &str, typed: Option<&str>, m: Mods, repeat: bool) -> Value {
    let (name, code) = names(key, typed, m.shift);
    json!({
        "key": name, "code": code,
        "shift": m.shift, "alt": m.alt, "ctrl": m.ctrl, "meta": m.meta, "repeat": repeat,
    })
}

/// The web's `key` and `code` for the app's key.
fn names(key: &str, typed: Option<&str>, shift: bool) -> (String, String) {
    let named = |k: &str, c: &str| (k.to_string(), c.to_string());
    match key {
        "enter" => return named("Enter", "Enter"),
        "escape" => return named("Escape", "Escape"),
        "backspace" => return named("Backspace", "Backspace"),
        "tab" => return named("Tab", "Tab"),
        "space" => return named(" ", "Space"),
        "delete" => return named("Delete", "Delete"),
        "insert" => return named("Insert", "Insert"),
        "home" => return named("Home", "Home"),
        "end" => return named("End", "End"),
        "pageup" => return named("PageUp", "PageUp"),
        "pagedown" => return named("PageDown", "PageDown"),
        "left" => return named("ArrowLeft", "ArrowLeft"),
        "right" => return named("ArrowRight", "ArrowRight"),
        "up" => return named("ArrowUp", "ArrowUp"),
        "down" => return named("ArrowDown", "ArrowDown"),
        _ => {}
    }
    if let Some(n) = key.strip_prefix('f').filter(|n| n.parse::<u8>().is_ok()) {
        let f = format!("F{n}");
        return (f.clone(), f);
    }
    let mut chars = key.chars();
    let one = match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    };
    let code = match one {
        Some(c) if c.is_ascii_alphabetic() => format!("Key{}", c.to_ascii_uppercase()),
        Some(c) if c.is_ascii_digit() => format!("Digit{c}"),
        Some(c) => match c {
            '-' => "Minus",
            '=' => "Equal",
            '[' => "BracketLeft",
            ']' => "BracketRight",
            '\\' => "Backslash",
            ';' => "Semicolon",
            '\'' => "Quote",
            ',' => "Comma",
            '.' => "Period",
            '/' => "Slash",
            '`' => "Backquote",
            _ => "",
        }
        .to_string(),
        None => String::new(),
    };
    let name = match (typed.filter(|t| !t.is_empty()), one) {
        (Some(t), _) => t.to_string(),
        (None, Some(c)) if shift => c.to_uppercase().to_string(),
        _ => key.to_string(),
    };
    (name, code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pointer_is_in_the_nodes_own_pixels() {
        assert_eq!(
            local((130.0, 70.0), (100.0, 50.0), (200.0, 100.0), 1.0, None),
            (30.0, 20.0)
        );
        // At a bigger text scale the node is drawn bigger: its pixels are the view's.
        assert_eq!(
            local((160.0, 90.0), (100.0, 50.0), (250.0, 125.0), 1.25, None),
            (48.0, 32.0)
        );
    }

    #[test]
    fn on_a_drawing_it_is_in_the_viewbox() {
        // 262 by 238 drawn 524 wide: twice its size.
        let at = local(
            (100.0 + 48.0, 10.0 + 96.0),
            (100.0, 10.0),
            (524.0, 476.0),
            1.0,
            Some(([0.0, 0.0, 262.0, 238.0], false)),
        );
        assert_eq!(at, (24.0, 48.0));
        // Fitted in a wider box, it's in the middle.
        let at = local(
            (50.0, 0.0),
            (0.0, 0.0),
            (200.0, 100.0),
            1.0,
            Some(([0.0, 0.0, 100.0, 100.0], false)),
        );
        assert_eq!(at, (0.0, 0.0));
        // Filling, each side stretches.
        let at = local(
            (100.0, 50.0),
            (0.0, 0.0),
            (200.0, 100.0),
            1.0,
            Some(([0.0, 0.0, 100.0, 100.0], true)),
        );
        assert_eq!(at, (50.0, 50.0));
    }

    #[test]
    fn values_are_named_as_the_webs() {
        let m = Mods {
            shift: true,
            ..Mods::default()
        };
        let p = pointer((1.5, 2.0), true, m);
        assert_eq!(p["kind"], "mouse");
        assert_eq!(p["buttons"], 1);
        assert_eq!(p["id"], 1);
        assert_eq!(p["shift"], true);
        assert_eq!(
            key("left", None, Mods::default(), false)["key"],
            "ArrowLeft"
        );
        assert_eq!(key("a", Some("A"), m, false)["key"], "A");
        assert_eq!(key("a", Some("A"), m, false)["code"], "KeyA");
        assert_eq!(
            key("space", Some(" "), Mods::default(), true)["code"],
            "Space"
        );
        assert_eq!(
            key("7", Some("7"), Mods::default(), false)["code"],
            "Digit7"
        );
        assert_eq!(key("f5", None, Mods::default(), false)["key"], "F5");
    }

    #[test]
    fn a_frames_turns_add_up() {
        let a = wheel((1.0, 1.0), (0.0, 30.0), Mods::default());
        let b = wheel((2.0, 2.0), (4.0, 12.5), Mods::default());
        let both = add_turns(Some(&a), b);
        assert_eq!(both["dy"], 42.5);
        assert_eq!(both["dx"], 4.0);
        assert_eq!(both["x"], 2.0);
    }
}
