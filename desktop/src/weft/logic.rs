//! The app's side of a view's logic (docs/weft-spec.md, "Logic"): when a field's
//! events go, whether a change from the instance shows in a field, and which views
//! are on screen. The script runs on the instance; this only paces what goes to it.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde_json::Value;

/// A field's typing goes at most this often.
pub const EVERY: Duration = Duration::from_millis(50);
/// How long a value a field sent holds against older ones coming back.
pub const ECHO: Duration = Duration::from_millis(1000);
/// How long which views are on screen stays the same before the instance is told.
pub const SETTLE: Duration = Duration::from_millis(250);

/// A field's typing, sent at most every `EVERY` (or as often as it's made to), the
/// last value always.
#[derive(Debug)]
pub struct Throttle {
    every: Duration,
    last: Option<Instant>,
    waiting: Option<Value>,
    armed: bool,
}

impl Default for Throttle {
    fn default() -> Throttle {
        Throttle::every(EVERY)
    }
}

#[derive(Debug, PartialEq)]
pub enum Push {
    /// Goes now.
    Send(Value),
    /// Waits: `due` sends it after this long.
    Wait(Duration),
    /// Waits for a `due` already coming.
    Held,
}

impl Throttle {
    /// Sends at most every `every`.
    pub fn every(every: Duration) -> Throttle {
        Throttle {
            every,
            last: None,
            waiting: None,
            armed: false,
        }
    }

    pub fn push(&mut self, v: Value, now: Instant) -> Push {
        let since = self.last.map(|t| now.saturating_duration_since(t));
        if !self.armed && since.is_none_or(|d| d >= self.every) {
            self.last = Some(now);
            return Push::Send(v);
        }
        self.waiting = Some(v);
        if self.armed {
            return Push::Held;
        }
        self.armed = true;
        Push::Wait(self.every - since.unwrap_or_default().min(self.every))
    }

    /// The value waiting, while one is.
    pub fn held(&self) -> Option<&Value> {
        self.waiting.as_ref()
    }

    /// The value that waited, once its time came.
    pub fn due(&mut self, now: Instant) -> Option<Value> {
        self.armed = false;
        let v = self.waiting.take()?;
        self.last = Some(now);
        Some(v)
    }
}

/// What a field does with the value its tree has now.
#[derive(Debug, PartialEq)]
pub enum Follow {
    /// The tree says what it said.
    Same,
    /// The tree changed it: the field shows it.
    Take,
    /// Not now: the person is in the field, or it's an older value than the one the
    /// field just sent.
    Hold,
}

/// Whether a field takes `tree`, its value in the tree now, given what the tree said
/// last (`seen`), whether the person is in it, and what it sent last and when.
pub fn follow(
    seen: Option<&str>,
    tree: &str,
    focused: bool,
    sent: Option<&(String, Instant)>,
    now: Instant,
) -> Follow {
    match seen {
        Some(s) if s == tree => return Follow::Same,
        None => return Follow::Take,
        Some(_) => {}
    }
    if focused {
        return Follow::Hold;
    }
    match sent {
        Some((v, at)) if v != tree && now.saturating_duration_since(*at) < ECHO => Follow::Hold,
        _ => Follow::Take,
    }
}

/// A value as words, to compare and to show: a number or a truth as JSON writes it.
pub fn plain(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// What a field of `kind` sends for `text` typed in it: a number for a number or a
/// range, None while what's typed isn't one yet; the words for the rest.
pub fn typed(kind: &str, text: &str) -> Option<Value> {
    if kind != "number" && kind != "range" {
        return Some(Value::String(text.to_string()));
    }
    let t = text.trim();
    if t.is_empty() {
        return Some(Value::Null);
    }
    if let Ok(i) = t.parse::<i64>() {
        return Some(i.into());
    }
    let f = t.parse::<f64>().ok().filter(|f| f.is_finite())?;
    serde_json::Number::from_f64(f).map(Value::Number)
}

/// A range's least, most and step.
pub type Range = (f64, f64, f64);

/// What a range holds with its knob at `at`, from 0 at its start to 1 at its end:
/// the step nearest, counted from its least and never past its most, as words with
/// no more places than its least and its step have.
pub fn range_at(at: f32, (min, most, step): Range) -> String {
    let span = (most - min).max(0.0);
    let n = (at.clamp(0.0, 1.0) as f64 * span / step)
        .round()
        .min((span / step).floor());
    let places = places(step).max(places(min));
    let words = format!("{:.*}", places, min + n * step);
    if words.trim_start_matches(['-', '0', '.']).is_empty() {
        return format!("{:.*}", places, 0.0);
    }
    words
}

/// Where a range holding `value` has its knob, from 0 to 1: halfway, as on the web,
/// while it holds no number.
pub fn range_place(value: &str, (min, most, _): Range) -> f32 {
    if most <= min {
        return 0.0;
    }
    let v = value.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    v.map_or(0.5, |v| ((v - min) / (most - min)).clamp(0.0, 1.0) as f32)
}

/// How many places after the point `x` is written with, at most 6.
fn places(x: f64) -> usize {
    let words = format!("{x}");
    words
        .split_once('.')
        .map_or(0, |(_, after)| after.len().min(6))
}

/// A view on screen, by its message and its id.
pub type Shown = (String, String);

/// Which views with logic the chat draws, frame by frame, and when the instance is
/// told: once the set has stayed the same for `SETTLE`.
#[derive(Debug, Default)]
pub struct Watch {
    drawing: BTreeSet<Shown>,
    settling: Option<BTreeSet<Shown>>,
    armed: bool,
}

#[derive(Debug, PartialEq)]
pub enum Check {
    /// Tell the instance these are on screen.
    Send(BTreeSet<Shown>),
    /// Look again after `SETTLE`.
    Again,
    /// Nothing to tell.
    Done,
}

impl Watch {
    /// A frame starts: what the last one drew is complete. Gives whether to look after
    /// `SETTLE`, when no look is coming already.
    pub fn frame(&mut self) -> bool {
        let drawn = std::mem::take(&mut self.drawing);
        if self.armed {
            return false;
        }
        self.armed = true;
        self.settling = Some(drawn);
        true
    }

    /// A view with logic drawn in this frame.
    pub fn saw(&mut self, message: &str, view: &str) {
        self.drawing.insert((message.to_string(), view.to_string()));
    }

    /// The look, between frames: what the last frame drew, against what the instance
    /// was told last (`told`, none when it was told nothing).
    pub fn check(&mut self, told: Option<&BTreeSet<Shown>>) -> Check {
        let now = &self.drawing;
        let same = match told {
            Some(t) => t == now,
            None => now.is_empty(),
        };
        if same {
            self.armed = false;
            self.settling = None;
            return Check::Done;
        }
        if self.settling.as_ref() == Some(now) {
            self.armed = false;
            self.settling = None;
            return Check::Send(now.clone());
        }
        self.settling = Some(now.clone());
        Check::Again
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn typing_goes_at_most_every_50_ms_and_the_last_always() {
        let t0 = Instant::now();
        let ms = |n: u64| t0 + Duration::from_millis(n);
        let mut t = Throttle::default();
        assert_eq!(t.push(json!("a"), t0), Push::Send(json!("a")));
        assert_eq!(
            t.push(json!("ab"), ms(10)),
            Push::Wait(Duration::from_millis(40))
        );
        assert_eq!(t.push(json!("abc"), ms(20)), Push::Held);
        assert_eq!(t.due(ms(50)), Some(json!("abc")));
        // Its time came with nothing new: nothing goes.
        assert_eq!(t.due(ms(60)), None);
        assert_eq!(
            t.push(json!("abcd"), ms(70)),
            Push::Wait(Duration::from_millis(30))
        );
        assert_eq!(t.due(ms(100)), Some(json!("abcd")));
        assert_eq!(t.push(json!("abcde"), ms(200)), Push::Send(json!("abcde")));
        // A search field's, every 150 ms.
        let mut s = Throttle::every(crate::weft::picks::EVERY);
        assert_eq!(s.push(json!("e"), t0), Push::Send(json!("e")));
        assert_eq!(
            s.push(json!("eu"), ms(100)),
            Push::Wait(Duration::from_millis(50))
        );
        assert_eq!(s.due(ms(150)), Some(json!("eu")));
    }

    #[test]
    fn a_range_holds_its_steps_and_no_more() {
        let pct = (0.0, 100.0, 1.0);
        assert_eq!(range_at(0.0, pct), "0");
        assert_eq!(range_at(0.374, pct), "37");
        assert_eq!(range_at(1.0, pct), "100");
        // Past its ends, it holds its ends.
        assert_eq!(range_at(-0.3, pct), "0");
        assert_eq!(range_at(1.4, pct), "100");
        // Its steps count from its least, and its most is the last step under it.
        assert_eq!(range_at(1.0, (1.0, 10.0, 4.0)), "9");
        assert_eq!(range_at(0.5, (1.0, 10.0, 4.0)), "5");
        // A step of a tenth holds tenths, written as they are.
        assert_eq!(range_at(0.3, (0.0, 1.0, 0.1)), "0.3");
        assert_eq!(range_at(0.5, (-1.0, 1.0, 0.25)), "0.00");
        assert_eq!(range_at(0.5, (0.5, 2.5, 1.0)), "1.5");
        assert_eq!(range_at(0.5, (2.0, 2.0, 1.0)), "2");

        assert_eq!(range_place("25", pct), 0.25);
        assert_eq!(range_place("250", pct), 1.0);
        assert_eq!(range_place("", pct), 0.5);
        assert_eq!(range_place("3", (3.0, 3.0, 1.0)), 0.0);
        // What it holds, it sends as a number.
        assert_eq!(
            typed("range", &range_at(0.3, (0.0, 1.0, 0.1))),
            Some(json!(0.3))
        );
    }

    #[test]
    fn a_field_keeps_what_is_typed_over_older_echoes() {
        let t0 = Instant::now();
        let sent = ("64".to_string(), t0);
        assert_eq!(follow(None, "640", false, None, t0), Follow::Take);
        assert_eq!(follow(Some("640"), "640", true, None, t0), Follow::Same);
        // While the person is in it, nothing from the tree goes in.
        assert_eq!(
            follow(Some("640"), "6", true, Some(&sent), t0),
            Follow::Hold
        );
        // Out of it, an older echo waits; its own value, or a later change, shows.
        let soon = t0 + Duration::from_millis(100);
        assert_eq!(
            follow(Some("640"), "6", false, Some(&sent), soon),
            Follow::Hold
        );
        assert_eq!(
            follow(Some("640"), "64", false, Some(&sent), soon),
            Follow::Take
        );
        let later = t0 + ECHO;
        assert_eq!(
            follow(Some("640"), "0", false, Some(&sent), later),
            Follow::Take
        );
    }

    #[test]
    fn fields_send_numbers_for_numbers() {
        assert_eq!(typed("number", "640"), Some(json!(640)));
        assert_eq!(typed("range", "1.5"), Some(json!(1.5)));
        assert_eq!(typed("number", ""), Some(Value::Null));
        assert_eq!(typed("number", "-"), None);
        assert_eq!(typed("text", "64"), Some(json!("64")));
        assert_eq!(plain(&json!(15)), "15");
        assert_eq!(plain(&json!("EU")), "EU");
        assert_eq!(plain(&json!(true)), "true");
    }

    #[test]
    fn the_watch_waits_for_scrolling_to_settle() {
        let one = ("m1".to_string(), "v1".to_string());
        let two = ("m2".to_string(), "v2".to_string());
        let mut w = Watch::default();
        // Nothing on screen, and nothing told: nothing goes.
        assert!(w.frame());
        assert_eq!(w.check(None), Check::Done);
        // A frame draws one; the look after it sends it.
        assert!(w.frame());
        w.saw("m1", "v1");
        assert!(!w.frame());
        w.saw("m1", "v1");
        w.saw("m1", "v1");
        assert_eq!(w.check(None), Check::Again);
        let told: BTreeSet<Shown> = [one.clone()].into();
        assert_eq!(w.check(None), Check::Send(told.clone()));
        // Scrolling: each look sees another set, so it waits until one holds.
        assert!(w.frame());
        w.saw("m2", "v2");
        assert_eq!(w.check(Some(&told)), Check::Again);
        assert!(!w.frame());
        w.saw("m1", "v1");
        w.saw("m2", "v2");
        assert_eq!(w.check(Some(&told)), Check::Again);
        let both: BTreeSet<Shown> = [one, two].into();
        assert_eq!(w.check(Some(&told)), Check::Send(both.clone()));
        // Scrolled away from both: an empty set is told.
        assert!(w.frame());
        assert!(!w.frame());
        assert_eq!(w.check(Some(&both)), Check::Again);
        assert_eq!(w.check(Some(&both)), Check::Send(BTreeSet::new()));
    }
}
