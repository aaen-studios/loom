//! Agents' pages in the chat (PLAN.md, "Pages in the chat"): each drawn in its place in
//! the message by a web view of its own, walled off as a panel is (panel.rs), with no
//! door. A web view is a window of the system's laid over the app's, which draws over
//! everything, so it's shown only while its place is in view, still, and nothing of the
//! app's is over the chat, and cut to the part of its place inside the chat's view
//! (`Panel::place`); where it can't be cut, only while all of its place is in view.
//! While the chat scrolls, and before it has loaded, the page's picture is drawn in its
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
/// How often a page that shows is asked its height, which its scripts can change. It
/// says so itself as it changes, while it draws; this is for one that's hidden.
const MEASURE_EVERY: Duration = Duration::from_millis(800);
/// How often a page that hasn't said its height yet is asked, while its picture stands
/// in for it.
const FIRST_MEASURE_EVERY: Duration = Duration::from_millis(100);

/// A page's place in a message, as the chat drew it.
struct Place {
    /// The page's file, and where it is on this computer.
    file: String,
    path: String,
    /// Where it was drawn, in the window's logical pixels: x, y, width and height.
    at: [f32; 4],
    /// The part of it inside the chat's view, empty when none of it is.
    seen: [f32; 4],
    /// Whether all of it was inside the chat's view, clear of what the app draws over
    /// the chat's bottom.
    whole: bool,
    /// Whether some of what's seen of it is under what the app draws over the chat's
    /// bottom (`chat_view`), so its web view can't show: cut off there, it would meet
    /// its picture, laid out at another width, mid-page.
    under: bool,
    /// Whether it was where it was the frame before.
    still: bool,
    /// The frame it was drawn in.
    frame: u64,
}

/// A page's web view.
struct Live {
    panel: std::rc::Rc<Panel>,
    file: String,
    /// Where its place is, for the wheels it passes on; where it was put, its place and
    /// the part of that in view, none until it's first put there; and whether it shows.
    at: [f32; 4],
    put: Option<([f32; 4], [f32; 4])>,
    shown: bool,
    /// Whether it has said its height at its place's width, so it has loaded there.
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
    /// How tall each page said it is, by its place's key, in CSS pixels: the same page
    /// placed twice, inside words and beside them, is laid out at two widths.
    heights: HashMap<String, f32>,
    /// How wide each place was drawn last, by its key, in logical pixels.
    widths: HashMap<String, f32>,
    /// The wheels pages passed on to the chat: where, in the window, and how far.
    wheels: Vec<([f32; 2], [f32; 3])>,
    frame: u64,
    /// The window's scale, pixels to a logical one, as the chat last drew a place in it.
    scale: f32,
    /// Whether something of the app's is over the chat, so no web view shows.
    covered: bool,
    /// The chat's list, how much of its bottom the app draws over, and the frame it was
    /// laid out in (`chat_view`).
    chat: Option<([f32; 4], f32, u64)>,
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

/// The chat's list was laid out at `bounds`, with `cut` of its bottom under something
/// of the app's (the fade and the button that goes down to the newest message, while
/// it's scrolled up), which a web view mustn't cover: a page with some of what's seen of
/// it there shows its picture.
pub fn chat_view(bounds: Bounds<Pixels>, cut: f32) {
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        p.chat = Some((rect(bounds), cut, p.frame));
    });
}

/// What's seen of a place at `at`, drawn inside `mask`, in a chat whose list is `chat`,
/// `cut` of whose bottom the app draws over: the part in view, whether all of it is in
/// view clear of the cut, and whether some of what's seen is under the cut.
fn seen_of(at: [f32; 4], mask: [f32; 4], chat: [f32; 4], cut: f32) -> ([f32; 4], bool, bool) {
    let view = overlap(mask, chat);
    let seen = overlap(at, view);
    let clear = [chat[0], chat[1], chat[2], (chat[3] - cut).max(0.0)];
    let band = [chat[0], chat[1] + clear[3], chat[2], chat[3] - clear[3]];
    let under = cut > 0.0 && overlap(seen, band)[3] > 0.0;
    (seen, inside(at, view) && inside(at, clear), under)
}

/// How wide the place `key` was drawn last, which its height follows.
pub fn width(key: &str) -> Option<f32> {
    PAGES.with(|p| p.borrow().widths.get(key).copied())
}

/// How tall the page in the place `key` said it is, once it has.
pub fn height(key: &str) -> Option<f32> {
    PAGES.with(|p| p.borrow().heights.get(key).copied())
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

/// The part of `inner` inside `outer`, with no width or height when they don't meet.
fn overlap(inner: [f32; 4], outer: [f32; 4]) -> [f32; 4] {
    let x = inner[0].max(outer[0]);
    let y = inner[1].max(outer[1]);
    let right = (inner[0] + inner[2]).min(outer[0] + outer[2]);
    let bottom = (inner[1] + inner[3]).min(outer[1] + outer[3]);
    [x, y, (right - x).max(0.0), (bottom - y).max(0.0)]
}

/// Whether a place can have its web view: some of it in view, at least a pixel's height
/// of it, where a web view can be cut to that part (`Panel::place`), or all of it; and
/// none of what's seen under what the app draws over the chat.
fn in_view(place: &Place) -> bool {
    if place.under {
        return false;
    }
    if crate::panel::CLIPS {
        place.seen[2] >= 1.0 && place.seen[3] >= 1.0
    } else {
        place.whole
    }
}

/// Whether a web view shows over its place: a place drawn this frame, in the chat's view
/// and where it was, with nothing over the chat, once the page has loaded.
fn shows(place: &Place, frame: u64, covered: bool, measured: bool) -> bool {
    place.frame == frame && in_view(place) && place.still && !covered && measured
}

/// The chat drew the page `file`, which is at `path`, in its place `key`, at `bounds`,
/// inside `view`, the part of the chat that shows, in a window of `scale` pixels to a
/// logical one. Its web view, if it has one, goes over it, cut to the part in view, or
/// away while it doesn't show. Gives whether the window should draw again, for a place
/// that moved and may be still next time.
pub fn painted(
    key: &str,
    file: &str,
    path: &str,
    bounds: Bounds<Pixels>,
    view: Bounds<Pixels>,
    scale: f32,
) -> bool {
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        let at = rect(bounds);
        let frame = p.frame;
        // The chat's list, and how much of its bottom the app draws over.
        let mask = rect(view);
        let (chat, cut) = match p.chat {
            Some((chat, cut, laid)) if laid == frame => (chat, cut),
            _ => (mask, 0.0),
        };
        let (seen, whole, under) = seen_of(at, mask, chat, cut);
        let still = p.places.get(key).is_some_and(|old| old.at == at);
        p.scale = scale;
        p.widths.insert(key.to_string(), at[2]);
        p.places.insert(
            key.to_string(),
            Place {
                file: file.to_string(),
                path: path.to_string(),
                at,
                seen,
                whole,
                under,
                still,
                frame,
            },
        );
        let covered = p.covered;
        let place = &p.places[key];
        let wanted = in_view(place);
        let show = p
            .live
            .get(key)
            .is_some_and(|l| shows(place, frame, covered, l.measured));
        if let Some(l) = p.live.get_mut(key) {
            if show {
                if l.put != Some((at, seen)) {
                    l.panel.place(at, seen, scale);
                    l.put = Some((at, seen));
                }
                l.at = at;
                if !l.shown {
                    l.panel.set_visible(true);
                    l.shown = true;
                }
            } else {
                if l.shown {
                    l.panel.set_visible(false);
                    l.shown = false;
                }
                // Hidden, it's kept the size of its place, so it's laid out as it will
                // show and says its height at that width; where its place is goes with
                // it once it shows.
                if l.put
                    .is_none_or(|(was, _)| was[2] != at[2] || was[3] != at[3])
                {
                    l.panel.place(at, seen, scale);
                    l.put = Some((at, seen));
                }
            }
        }
        wanted && !still
    })
}

/// What the window's render does for pages, before the chat draws: notes whether the
/// app is `dark` and whether anything is `covered`ing the chat, hides the web views of
/// places that weren't drawn last frame, drops those that are gone, asks those in view
/// their height now and then, and gives the places that want a web view made, at most
/// LIVE_MOST at once.
pub fn sync(dark: bool, covered: bool) -> Wanted {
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
        // Heights, from those in view, asked once the borrow's over (below).
        let now = Instant::now();
        let mut ask = Vec::new();
        for (key, l) in p.live.iter_mut() {
            let every = if l.measured {
                MEASURE_EVERY
            } else {
                FIRST_MEASURE_EVERY
            };
            let due = l.asked.is_none_or(|t| now - t >= every);
            if due && p.places.get(key).is_some_and(in_view) {
                l.asked = Some(now);
                ask.push((key.clone(), l.panel.clone()));
            }
        }
        // Those that want one: in view and still, nearest the top first, so the page
        // being read is first.
        let mut want: Vec<(&String, &Place)> = p
            .places
            .iter()
            .filter(|(k, pl)| {
                in_view(pl)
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
        let wake_in = (pending && !p.waking).then_some(FIRST_MEASURE_EVERY);
        p.waking |= wake_in.is_some();
        (out, ask, wake_in)
    });
    for (key, panel) in ask {
        panel.measure(move |h, w| sized(&key, h, w));
    }
    Wanted { make: out, wake_in }
}

/// The page in the place `key` said it's `h` tall laid out `w` wide, in CSS
/// pixels, which are the window's logical ones. Only a height at the width of the place
/// it's in counts: one from before the web view was put there, or from a width it had
/// before, would size the place for another layout, and it would change again once the
/// page said its height at this one.
fn sized(key: &str, h: f32, w: f32) {
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        let Some(l) = p.live.get_mut(key) else {
            return;
        };
        if !fits(l.put, w) {
            return;
        }
        let first = !l.measured;
        l.measured = true;
        let changed = p.heights.insert(key.to_string(), h) != Some(h);
        if changed || first {
            crate::wake::wake();
        }
    });
}

/// Whether a page laid out `w` wide is at the width of the place it was `put` at, give
/// or take the pixel the window's scale rounds it by.
fn fits(put: Option<([f32; 4], [f32; 4])>, w: f32) -> bool {
    put.is_some_and(|(at, _)| (at[2] - w).abs() <= 1.0)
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
/// It starts hidden, until the page says its height, and is put in its place at once:
/// it was made with no size, and a page laid out at none says a height that's no one's
/// (LOO-481).
pub fn opened(key: &str, file: &str, panel: Option<Panel>) {
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        p.opening.retain(|k| k != key);
        let Some(panel) = panel else {
            p.refused.insert(key.to_string());
            return;
        };
        let place = p.places.get(key).map(|pl| (pl.at, pl.seen));
        let at = place.map_or([0.0; 4], |(at, _)| at);
        panel.set_visible(false);
        if let Some((at, seen)) = place {
            panel.place(at, seen, p.scale);
        }
        let put = place;
        let dark = p.dark;
        p.live.insert(
            key.to_string(),
            Live {
                panel: std::rc::Rc::new(panel),
                file: file.to_string(),
                at,
                put,
                shown: false,
                measured: false,
                asked: None,
                dark,
            },
        );
    });
}

/// A message from a page's web view: a wheel it passes on, at `at` in the page, or its
/// height and the width it's laid out at.
pub fn message(key: &str, m: Message) {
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
    if m.op == "size" && n.len() == 2 {
        sized(key, n[0], n[1]);
        return;
    }
    if m.op != "wheel" || n.len() != 5 {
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

    /// A place at `at` in a chat whose view is `view`, `cut` of whose bottom the app
    /// draws over.
    fn place_cut(at: [f32; 4], view: [f32; 4], cut: f32, still: bool, frame: u64) -> Place {
        // Drawn in a box of its own, as the chat draws it, which cuts what's in it.
        let (seen, whole, under) = seen_of(at, overlap(at, view), view, cut);
        Place {
            file: "f".into(),
            path: "p".into(),
            at,
            seen,
            whole,
            under,
            still,
            frame,
        }
    }

    fn place(at: [f32; 4], view: [f32; 4], still: bool, frame: u64) -> Place {
        place_cut(at, view, 0.0, still, frame)
    }

    #[test]
    fn a_page_under_the_chats_fade_shows_its_picture() {
        // Scrolled up: the chat's bottom 48 pixels are its fade, with the button that
        // goes down to the newest message.
        let view = [0.0, 48.0, 800.0, 600.0];
        let clear = [10.0, 100.0, 700.0, 300.0];
        let p = place_cut(clear, view, 48.0, true, 3);
        assert!(p.whole && !p.under && shows(&p, 3, false, true));
        // Into the fade, or past it below the chat: not cut off there beside its
        // picture, which is laid out at another width.
        for at in [[10.0, 320.0, 700.0, 300.0], [10.0, 400.0, 700.0, 630.0]] {
            let p = place_cut(at, view, 48.0, true, 3);
            assert!(p.under && !p.whole);
            assert!(!shows(&p, 3, false, true));
        }
        // Not scrolled up: no fade, and one past the chat's bottom is cut there.
        let p = place_cut([10.0, 400.0, 700.0, 630.0], view, 0.0, true, 3);
        assert!(!p.under);
        assert_eq!(shows(&p, 3, false, true), crate::panel::CLIPS);
        // Above the fade, with its top past the chat's top.
        let p = place_cut([10.0, -100.0, 700.0, 500.0], view, 48.0, true, 3);
        assert!(!p.under);
        assert_eq!(shows(&p, 3, false, true), crate::panel::CLIPS);
    }

    #[test]
    fn a_page_shows_while_in_view_still_and_uncovered() {
        let view = [0.0, 48.0, 800.0, 600.0];
        let at = [10.0, 100.0, 700.0, 300.0];
        assert!(shows(&place(at, view, true, 3), 3, false, true));
        // Scrolling, under a menu, drawn another frame, not loaded yet.
        assert!(!shows(&place(at, view, false, 3), 3, false, true));
        assert!(!shows(&place(at, view, true, 3), 3, true, true));
        assert!(!shows(&place(at, view, true, 2), 3, false, true));
        assert!(!shows(&place(at, view, true, 3), 3, false, false));
        // A tall page, more of it below the chat's view than in it, and one above it:
        // in view where the web view is cut to the part that shows, and only whole
        // where it isn't.
        let tall = [10.0, 300.0, 700.0, 630.0];
        let above = [10.0, -400.0, 700.0, 630.0];
        for at in [tall, above] {
            let p = place(at, view, true, 3);
            assert!(!p.whole);
            assert_eq!(shows(&p, 3, false, true), crate::panel::CLIPS);
        }
        // None of it in view, or a sliver less than a pixel tall.
        for at in [[10.0, 700.0, 700.0, 300.0], [10.0, 647.6, 700.0, 300.0]] {
            assert!(!shows(&place(at, view, true, 3), 3, false, true));
        }
    }

    #[test]
    fn the_part_of_a_place_in_view() {
        let view = [0.0, 48.0, 800.0, 600.0];
        assert_eq!(
            overlap([10.0, 300.0, 700.0, 630.0], view),
            [10.0, 300.0, 700.0, 348.0]
        );
        assert_eq!(
            overlap([10.0, -400.0, 700.0, 630.0], view),
            [10.0, 48.0, 700.0, 182.0]
        );
        assert_eq!(
            overlap([10.0, 100.0, 700.0, 300.0], view),
            [10.0, 100.0, 700.0, 300.0]
        );
        assert_eq!(overlap([10.0, 700.0, 700.0, 300.0], view)[3], 0.0);
    }

    #[test]
    fn a_height_counts_only_at_the_width_of_its_place() {
        let at = [10.0, 100.0, 716.0, 400.0];
        let put = Some((at, at));
        // Laid out at its place's width, or a pixel off as the scale rounds it.
        assert!(fits(put, 716.0) && fits(put, 715.2) && fits(put, 717.0));
        // Before the web view was put anywhere, at the width it was made with, or at
        // one its place had before (LOO-481).
        assert!(!fits(None, 716.0));
        assert!(!fits(put, 0.0) && !fits(put, 699.0) && !fits(put, 740.0));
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
