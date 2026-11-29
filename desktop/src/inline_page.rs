//! Agents' pages in the chat (PLAN.md, "Pages in the chat"): each drawn in its place in
//! the message by a web view of its own, walled off as a panel is (panel.rs), with no
//! door. A web view is a window of the system's laid over the app's, which draws over
//! everything and can't be clipped by the chat, so it's shown only while its place is
//! wholly in view, still, and nothing of the app's is over the chat. Everywhere else,
//! while the chat scrolls, and before it has loaded, the page's picture is drawn in its
//! place, which is what the web view would show there.
//!
//! The chat draws each place (`painted`, from the place's paint), and the window's
//! render keeps the web views as the places want them (`sync`): made for a place that
//! shows, at most LIVE_MOST at once, and dropped once their place is gone.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui_kit::{Bounds, Pixels};

use crate::panel::{Message, Panel, Source};

/// How many pages have a web view at once.
const LIVE_MOST: usize = 6;
/// How often a page that shows is asked its height, which its scripts can change.
const MEASURE_EVERY: Duration = Duration::from_millis(800);

/// A page's place in a message, as the chat drew it.
struct Place {
    /// The page's file, and where it is on this computer.
    file: String,
    path: String,
    /// Where it was drawn, in the window's logical pixels: x, y, width and height.
    at: [f32; 4],
    /// Whether all of it was inside the chat's view.
    whole: bool,
    /// Whether it was where it was the frame before.
    still: bool,
    /// The frame it was drawn in.
    frame: u64,
}

/// A page's web view.
struct Live {
    panel: std::rc::Rc<Panel>,
    file: String,
    /// Where it is, and whether it shows.
    at: [f32; 4],
    shown: bool,
    /// Whether it has said its height, so it has loaded.
    measured: bool,
    asked: Option<Instant>,
    dark: bool,
}

#[derive(Default)]
struct Pages {
    places: HashMap<String, Place>,
    live: HashMap<String, Live>,
    /// Places whose web view is being made.
    opening: Vec<String>,
    /// How tall each page said it is, by its file, in CSS pixels.
    heights: HashMap<String, f32>,
    /// How wide each place was drawn last, by its key, in logical pixels.
    widths: HashMap<String, f32>,
    /// The wheels pages passed on to the chat: where, in the window, and how far.
    wheels: Vec<([f32; 2], [f32; 3])>,
    frame: u64,
    /// The window's height, in logical pixels, which a page's place takes a share of.
    window: f32,
    /// Whether something of the app's is over the chat, so no web view shows.
    covered: bool,
    dark: bool,
    made: u64,
    context: Option<wry::WebContext>,
    /// Places whose web view couldn't be made, which get their picture for good.
    refused: std::collections::HashSet<String>,
    /// Whether the window is to draw again soon, to ask a page that hasn't said its
    /// height again: asking before it has loaded gets no answer.
    waking: bool,
    /// Whether the window has drawn since the last `sync`.
    drew: bool,
}

/// What the window's render is to do for pages: the web views to make, each with its
/// place's key, the page's file and its source, and whether to draw again in a while.
pub struct Wanted {
    pub make: Vec<(String, String, Source)>,
    pub wake_in: Option<Duration>,
}

/// The window drew a frame, with each page's place in it that it has. A window can
/// render more than once before it draws, so `sync` goes by this, not by renders.
pub fn drawn() {
    PAGES.with(|p| p.borrow_mut().drew = true);
}

/// The window drew again, as `Wanted::wake_in` asked.
pub fn woke() {
    PAGES.with(|p| p.borrow_mut().waking = false);
}

thread_local! {
    static PAGES: RefCell<Pages> = RefCell::new(Pages::default());
}

/// The window's height, as the last render had it.
pub fn window_height() -> f32 {
    PAGES.with(|p| p.borrow().window)
}

/// How wide the place `key` was drawn last, which its height follows.
pub fn width(key: &str) -> Option<f32> {
    PAGES.with(|p| p.borrow().widths.get(key).copied())
}

/// How tall the page `file` said it is, once it has.
pub fn height(file: &str) -> Option<f32> {
    PAGES.with(|p| p.borrow().heights.get(file).copied())
}

/// The wheels pages passed on since the last time, for the chat to scroll by: where in
/// the window, and the wheel's x, y and mode, as the page had them.
pub fn take_wheels() -> Vec<([f32; 2], [f32; 3])> {
    PAGES.with(|p| std::mem::take(&mut p.borrow_mut().wheels))
}

/// Whether `inner` is all inside `outer`, give or take half a pixel.
fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 0.5
        && inner[1] >= outer[1] - 0.5
        && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5
        && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5
}

fn rect(b: Bounds<Pixels>) -> [f32; 4] {
    [
        b.origin.x.as_f32(),
        b.origin.y.as_f32(),
        b.size.width.as_f32(),
        b.size.height.as_f32(),
    ]
}

/// Whether a web view shows over its place: a place drawn this frame, wholly in the
/// chat's view and where it was, with nothing over the chat, once the page has loaded.
fn shows(place: &Place, frame: u64, covered: bool, measured: bool) -> bool {
    place.frame == frame && place.whole && place.still && !covered && measured
}

/// The chat drew the page `file`, which is at `path`, in its place `key`, at `bounds`,
/// inside `view`, the part of the chat that shows. Its web view, if it has one, goes
/// over it, or away while it doesn't show. Gives whether the window should draw again,
/// for a place that moved and may be still next time.
pub fn painted(
    key: &str,
    file: &str,
    path: &str,
    bounds: Bounds<Pixels>,
    view: Bounds<Pixels>,
) -> bool {
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        let at = rect(bounds);
        let whole = inside(at, rect(view));
        let frame = p.frame;
        let still = p.places.get(key).is_some_and(|old| old.at == at);
        p.widths.insert(key.to_string(), at[2]);
        p.places.insert(
            key.to_string(),
            Place {
                file: file.to_string(),
                path: path.to_string(),
                at,
                whole,
                still,
                frame,
            },
        );
        let covered = p.covered;
        let place = &p.places[key];
        let show = p
            .live
            .get(key)
            .is_some_and(|l| shows(place, frame, covered, l.measured));
        if let Some(l) = p.live.get_mut(key) {
            if show {
                if l.at != at {
                    l.panel.set_bounds(bounds_of(at));
                    l.at = at;
                }
                if !l.shown {
                    l.panel.set_visible(true);
                    l.shown = true;
                }
            } else if l.shown {
                l.panel.set_visible(false);
                l.shown = false;
            }
        }
        whole && !still
    })
}

fn bounds_of(r: [f32; 4]) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::LogicalPosition::new(r[0] as f64, r[1] as f64).into(),
        size: wry::dpi::LogicalSize::new(r[2].max(0.0) as f64, r[3].max(0.0) as f64).into(),
    }
}

/// What the window's render does for pages, before the chat draws: notes whether the
/// app is `dark`, how tall the `window` is and whether anything is `covered`ing the
/// chat, hides the web views of places that weren't drawn last frame, drops those that
/// are gone, asks those that show their height now and then, and gives the places that
/// want a web view made, at most LIVE_MOST at once.
pub fn sync(dark: bool, window: f32, covered: bool) -> Wanted {
    let (out, ask, wake_in) = PAGES.with(|p| {
        let mut guard = p.borrow_mut();
        let p = &mut *guard;
        // A frame is over once the window has drawn it; until then this render is
        // still for the same one.
        let drew = std::mem::take(&mut p.drew);
        let last = p.frame;
        if drew {
            p.frame += 1;
        }
        p.window = window;
        p.covered = covered;
        p.dark = dark;
        // The places drawn last frame; the rest are gone from the chat, or off its list.
        if drew {
            p.places.retain(|_, place| place.frame == last);
        }
        let mut gone = Vec::new();
        for (key, l) in p.live.iter_mut() {
            if l.dark != dark {
                l.panel.set_theme(dark);
                l.dark = dark;
            }
            if !drew {
                continue;
            }
            match p.places.get(key) {
                Some(place) if place.file == l.file => {
                    if l.shown && !shows(place, last, covered, l.measured) {
                        l.panel.set_visible(false);
                        l.shown = false;
                    }
                }
                _ => gone.push(key.clone()),
            }
        }
        for key in gone {
            p.live.remove(&key);
        }
        // Heights, from those wholly in view, asked once the borrow's over (below).
        let now = Instant::now();
        let mut ask = Vec::new();
        for (key, l) in p.live.iter_mut() {
            let due = l.asked.is_none_or(|t| now - t >= MEASURE_EVERY);
            if due && p.places.get(key).is_some_and(|pl| pl.whole) {
                l.asked = Some(now);
                ask.push((key.clone(), l.file.clone(), l.panel.clone()));
            }
        }
        // Those that want one: wholly in view and still, nearest the top first, so
        // the page being read is first.
        let mut want: Vec<(&String, &Place)> = p
            .places
            .iter()
            .filter(|(k, pl)| {
                pl.whole
                    && pl.still
                    && !p.live.contains_key(*k)
                    && !p.opening.contains(k)
                    && !p.refused.contains(*k)
            })
            .collect();
        want.sort_by(|a, b| a.1.at[1].total_cmp(&b.1.at[1]));
        let room = LIVE_MOST.saturating_sub(p.live.len() + p.opening.len());
        let picked: Vec<(String, String, String)> = want
            .into_iter()
            .take(room)
            .map(|(k, pl)| (k.clone(), pl.file.clone(), pl.path.clone()))
            .collect();
        let mut out = Vec::new();
        for (key, file, path) in picked {
            let Ok(html) = std::fs::read(&path) else {
                continue;
            };
            p.made += 1;
            p.opening.push(key.clone());
            out.push((
                key,
                file.clone(),
                Source {
                    id: format!("page{}{}", p.made, file.get(..12).unwrap_or(&file)),
                    files: std::sync::Arc::new(HashMap::from([("index.html".to_string(), html)])),
                    entry: "index.html".into(),
                    door: false,
                    theme: Some(dark),
                },
            ));
        }
        let pending = p.live.values().any(|l| !l.measured);
        let wake_in = (pending && !p.waking).then_some(MEASURE_EVERY);
        p.waking |= wake_in.is_some();
        (out, ask, wake_in)
    });
    for (key, file, panel) in ask {
        panel.measure(move |h| {
            PAGES.with(|p| {
                let mut p = p.borrow_mut();
                let changed = p.heights.insert(file.clone(), h) != Some(h);
                let first = p.live.get_mut(&key).is_some_and(|l| {
                    let was = l.measured;
                    l.measured = true;
                    !was
                });
                if changed || first {
                    crate::wake::wake();
                }
            });
        });
    }
    Wanted { make: out, wake_in }
}

/// The web views' context, which the window takes to make one and gives back.
pub fn take_context(data: &std::path::Path) -> wry::WebContext {
    PAGES
        .with(|p| p.borrow_mut().context.take())
        .unwrap_or_else(|| crate::panel::context(data))
}

pub fn give_context(context: wry::WebContext) {
    PAGES.with(|p| p.borrow_mut().context = Some(context));
}

/// The web view made for place `key`, of the page `file`, or none if it couldn't be.
/// It starts hidden, at its place, until the page says its height.
pub fn opened(key: &str, file: &str, panel: Option<Panel>) {
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        p.opening.retain(|k| k != key);
        let Some(panel) = panel else {
            p.refused.insert(key.to_string());
            return;
        };
        let at = p.places.get(key).map_or([0.0; 4], |pl| pl.at);
        panel.set_visible(false);
        let dark = p.dark;
        p.live.insert(
            key.to_string(),
            Live {
                panel: std::rc::Rc::new(panel),
                file: file.to_string(),
                at,
                shown: false,
                measured: false,
                asked: None,
                dark,
            },
        );
    });
}

/// A message from a page's web view: a wheel it passes on, at `at` in the page.
pub fn message(key: &str, m: Message) {
    if m.op != "wheel" {
        return;
    }
    let n: Vec<f32> = m
        .args
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_f64())
                .map(|v| v as f32)
                .collect()
        })
        .unwrap_or_default();
    if n.len() != 5 {
        return;
    }
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        let Some(l) = p.live.get(key) else {
            return;
        };
        let at = [l.at[0] + n[3], l.at[1] + n[4]];
        p.wheels.push((at, [n[0], n[1], n[2]]));
    });
    crate::wake::wake();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(at: [f32; 4], whole: bool, still: bool, frame: u64) -> Place {
        Place {
            file: "f".into(),
            path: "p".into(),
            at,
            whole,
            still,
            frame,
        }
    }

    #[test]
    fn a_page_shows_only_whole_still_and_uncovered() {
        let at = [10.0, 20.0, 700.0, 300.0];
        assert!(shows(&place(at, true, true, 3), 3, false, true));
        // Scrolling, partly out of view, under a menu, drawn another frame, not loaded yet.
        assert!(!shows(&place(at, true, false, 3), 3, false, true));
        assert!(!shows(&place(at, false, true, 3), 3, false, true));
        assert!(!shows(&place(at, true, true, 3), 3, true, true));
        assert!(!shows(&place(at, true, true, 2), 3, false, true));
        assert!(!shows(&place(at, true, true, 3), 3, false, false));
    }

    #[test]
    fn a_place_is_whole_when_all_of_it_is_in_view() {
        let view = [0.0, 48.0, 800.0, 600.0];
        assert!(inside([20.0, 60.0, 700.0, 300.0], view));
        assert!(inside([20.0, 47.6, 700.0, 300.0], view));
        assert!(!inside([20.0, 40.0, 700.0, 300.0], view));
        assert!(!inside([20.0, 400.0, 700.0, 300.0], view));
    }
}
