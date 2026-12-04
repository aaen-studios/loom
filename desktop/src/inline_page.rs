//! Agents' pages in the chat (docs/agents-that-do-things.md, "Pages in the chat"): each drawn in its place in
//! the message by a web view of its own, walled off as a panel is (panel.rs), with no
//! door. A web view is a window of the system's laid over the app's, which draws over
//! everything, so it's shown only while its place is in view, has been still a moment,
//! and nothing of the app's is over the chat, and cut to the part of its place inside the
//! chat's view (`Panel::place`); where it can't be cut, only while all of its place is
//! in view. While the chat scrolls, and before it has loaded, a picture of the page is
//! drawn in its place: the web view's own, taken once it has shown at that size, or the
//! one the server took.
//!
//! A page is laid out at all the width its place has, and says how tall it is there and
//! how wide what's drawn in it is (design/page.js), so a small chart's place is only as
//! wide as the chart, cut from the page as it's laid out, which never lays out again at
//! another width. It says so again whenever that changes, and its place follows.
//!
//! The chat draws each place (`painted`, from the place's paint), and the window's
//! render keeps the web views as the places want them (`sync`). Making a web view holds
//! the window up for a quarter of a second, so one is made only once the chat has been
//! still a while, one at a time, and kept, hidden, while its page is out of view, at most
//! LIVE_MOST of them (LOO-481).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::{Bounds, Pixels, RenderImage};

use crate::model::PageSize;
use crate::panel::{Message, Panel, Source};

/// How many pages have a web view at once.
const LIVE_MOST: usize = 6;
/// How often a page in view is asked its size, which it also says itself as it changes
/// while it draws; this is for one that's hidden, or hasn't loaded.
const MEASURE_EVERY: Duration = Duration::from_millis(800);
/// How often a page that hasn't said its size yet is asked, while its picture stands
/// in for it.
const FIRST_MEASURE_EVERY: Duration = Duration::from_millis(100);
/// How long a place is still before its web view shows over it: a wheel's turns come a
/// little apart, and showing and hiding a web view between them costs more than a frame.
const SETTLE: Duration = Duration::from_millis(150);
/// How long the chat is still before a web view is made, which holds the window up.
const OPEN_AFTER: Duration = Duration::from_millis(350);
/// How long a web view has shown at its size before its picture is taken.
const SNAP_AFTER: Duration = Duration::from_millis(300);

/// A page's place in a message, as the chat drew it.
struct Place {
    /// The page's file, and where it is on this computer.
    file: String,
    path: String,
    /// Where its page is laid out, in the window's logical pixels: x, y, width and
    /// height. What shows of it is its first `wide` pixels across.
    at: [f32; 4],
    wide: f32,
    /// The part of what shows inside the chat's view, empty when none of it is.
    seen: [f32; 4],
    /// Whether all of it was inside the chat's view, clear of what the app draws over
    /// the chat's bottom.
    whole: bool,
    /// Whether some of what's seen of it is under what the app draws over the chat's
    /// bottom (`chat_view`), so its web view can't show there.
    under: bool,
    /// Since when it's been where it is.
    since: Instant,
    /// The frame it was drawn in.
    frame: u64,
}

/// A page's web view.
struct Live {
    panel: std::rc::Rc<Panel>,
    file: String,
    /// Where its place is, for the wheels it passes on; where it was put, its place and
    /// the part of that in view, none until it's first put there; and since when it has
    /// shown, if it does.
    at: [f32; 4],
    put: Option<([f32; 4], [f32; 4])>,
    shown: Option<Instant>,
    /// Whether it has said its size at its place's width, so it has loaded there.
    measured: bool,
    asked: Option<Instant>,
    dark: bool,
    /// The size its picture was last taken at, and whether one is being taken.
    snapped: Option<[f32; 2]>,
    snapping: bool,
    /// The frame its place was last drawn in.
    drawn: u64,
    /// Which page it has open, as `Panel::load` opened it: its URL's query, empty for
    /// the one it was made with.
    load: String,
}

/// A picture of a page as its web view showed it, `size` logical pixels big.
#[derive(Clone)]
pub struct Snap {
    pub image: Arc<RenderImage>,
    pub size: [f32; 2],
}

#[derive(Default)]
struct Pages {
    places: HashMap<String, Place>,
    live: HashMap<String, Live>,
    /// The place whose web view is being made.
    opening: Option<String>,
    /// How big each page said it is, by its place's key: the same page placed twice,
    /// inside words and beside them, is laid out at two widths.
    sizes: HashMap<String, PageSize>,
    /// Each page's picture as its web view showed it, by its place's key.
    snaps: HashMap<String, Snap>,
    /// How wide each place's page was laid out last, by its key, in logical pixels.
    widths: HashMap<String, f32>,
    /// The wheels pages passed on to the chat: where, in the window, and how far.
    wheels: Vec<([f32; 2], [f32; 3])>,
    frame: u64,
    /// When a place last moved, which is the chat scrolling, or something in it moving.
    moved: Option<Instant>,
    /// The window's scale, pixels to a logical one, as the chat last drew a place in it.
    scale: f32,
    /// Whether something of the app's is over the chat, so no web view shows.
    covered: bool,
    /// The chat's list, how much of its bottom the app draws over, and the frame it was
    /// laid out in (`chat_view`).
    chat: Option<([f32; 4], f32, u64)>,
    dark: bool,
    made: u64,
    context: Option<crate::panel::WebContext>,
    /// Places whose web view couldn't be made, which get their picture for good.
    refused: std::collections::HashSet<String>,
    /// When the window is to draw again, as `Wanted::wake_in` asked last.
    waking: Option<Instant>,
    /// Whether the window has drawn since the last `sync`.
    drew: bool,
    /// How big each page was once ready, by its file and the width it was laid out at
    /// (`known_key`), kept on disk (KNOWN_FILE) so a page seen before takes its place at
    /// once, with no picture's size to leave (LOO-482); read from there on first use.
    known: Option<HashMap<String, PageSize>>,
}

/// Where `Pages::known` is kept in the app's data folder.
const KNOWN_FILE: &str = "page-sizes.json";
/// How many sizes it keeps; past that it starts again from the newest.
const KNOWN_MOST: usize = 4000;

/// The key a page's size is known by: its file and the width it was laid out at, to the
/// pixel.
fn known_key(file: &str, laid: f32) -> String {
    format!("{file}@{}", laid.round() as i64)
}

impl Pages {
    fn known(&mut self) -> &mut HashMap<String, PageSize> {
        self.known.get_or_insert_with(|| {
            if cfg!(test) {
                return HashMap::new();
            }
            let path = std::path::Path::new(&crate::app::data_dir()).join(KNOWN_FILE);
            std::fs::read(path)
                .ok()
                .and_then(|b| serde_json::from_slice::<HashMap<String, [f32; 3]>>(&b).ok())
                .map(|m| {
                    m.into_iter()
                        .map(|(k, [tall, laid, wide])| (k, PageSize { tall, laid, wide }))
                        .collect()
                })
                .unwrap_or_default()
        })
    }

    /// Keeps that the page `file` laid out `s.laid` wide was `s`, on disk too, away from
    /// the window's thread.
    fn know(&mut self, file: &str, s: PageSize) {
        let known = self.known();
        if known.get(&known_key(file, s.laid)) == Some(&s) {
            return;
        }
        if known.len() >= KNOWN_MOST {
            known.clear();
        }
        known.insert(known_key(file, s.laid), s);
        if cfg!(test) {
            return;
        }
        let all: HashMap<&String, [f32; 3]> = known
            .iter()
            .map(|(k, s)| (k, [s.tall, s.laid, s.wide]))
            .collect();
        let Ok(bytes) = serde_json::to_vec(&all) else {
            return;
        };
        std::thread::spawn(move || {
            let dir = std::path::PathBuf::from(crate::app::data_dir());
            let part = dir.join(format!("{KNOWN_FILE}.part"));
            if std::fs::write(&part, bytes).is_ok() {
                let _ = std::fs::rename(part, dir.join(KNOWN_FILE));
            }
        });
    }
}

/// Pictures taken of web views, decoded away from the window's thread, for `sync` to
/// keep: each place's key, the size it was taken at, and the picture.
type Taken = Vec<(String, [f32; 2], Arc<RenderImage>)>;
static TAKEN: Mutex<Taken> = Mutex::new(Vec::new());

/// What the window's render is to do for pages: the web view to make, with its place's
/// key, the page's file and its source, and whether to draw again in a while.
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
    PAGES.with(|p| p.borrow_mut().waking = None);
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

/// How wide the page in the place `key` was laid out last, which its size follows.
pub fn width(key: &str) -> Option<f32> {
    PAGES.with(|p| p.borrow().widths.get(key).copied())
}

/// How big the page in the place `key` said it is, once it has; else how big the page
/// `file` was when it was last ready laid out `laid` wide, here, if it has been.
pub fn size(key: &str, file: &str, laid: f32) -> Option<PageSize> {
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        if let Some(s) = p.sizes.get(key) {
            return Some(*s);
        }
        p.known().get(&known_key(file, laid)).copied()
    })
}

/// Whether the place `key` couldn't have a web view, so its page is only its picture.
pub fn refused(key: &str) -> bool {
    PAGES.with(|p| p.borrow().refused.contains(key))
}

/// The page in the place `key` as its web view showed it, once it has.
pub fn snap(key: &str) -> Option<Snap> {
    PAGES.with(|p| p.borrow().snaps.get(key).cloned())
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

/// Whether a place has been still long enough for its web view to show over it.
fn settled(place: &Place, now: Instant) -> bool {
    now.duration_since(place.since) >= SETTLE
}

/// Whether a web view shows over its place: a place drawn this frame, in the chat's view
/// and still a moment, with nothing over the chat, once the page has loaded.
fn shows(place: &Place, frame: u64, covered: bool, measured: bool, now: Instant) -> bool {
    place.frame == frame && in_view(place) && settled(place, now) && !covered && measured
}

/// The chat drew the page `file`, which is at `path`, in its place `key`, laid out at
/// `bounds` with its first `wide` pixels across showing, inside `view`, the part of the
/// chat that shows, in a window of `scale` pixels to a logical one. Its web view, if it
/// has one, goes over it, cut to the part in view, or away while it doesn't show; one
/// that shows stays as its place grows or shrinks, as a page that opens something does.
/// Gives whether the window should draw again, for a place that moved and may settle.
#[allow(clippy::too_many_arguments)]
pub fn painted(
    key: &str,
    file: &str,
    path: &str,
    bounds: Bounds<Pixels>,
    wide: f32,
    view: Bounds<Pixels>,
    scale: f32,
) -> bool {
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        let now = Instant::now();
        let at = rect(bounds);
        let wide = wide.clamp(0.0, at[2]);
        let shown = [at[0], at[1], wide, at[3]];
        let frame = p.frame;
        // The chat's list, and how much of its bottom the app draws over.
        let mask = rect(view);
        let (chat, cut) = match p.chat {
            Some((chat, cut, laid)) if laid == frame => (chat, cut),
            _ => (mask, 0.0),
        };
        let (seen, whole, under) = seen_of(shown, mask, chat, cut);
        let old = p.places.get(key);
        let moved = old.is_none_or(|o| o.at[0] != at[0] || o.at[1] != at[1]);
        let resized = old.is_some_and(|o| o.at[2] != at[2] || o.at[3] != at[3] || o.wide != wide);
        let showing = p.live.get(key).is_some_and(|l| l.shown.is_some());
        // A page that kept no place until it was ready (app.rs, page_view) shows as its
        // place opens, with nothing drawn there before it (LOO-482).
        let opening = old.is_some_and(|o| o.at[3] <= crate::model::PAGE_UNKNOWN + 0.5)
            && p.live.get(key).is_some_and(|l| l.measured);
        // A web view that shows stays as its page grows or shrinks: what moves with it
        // isn't the chat scrolling.
        let keep = (showing || opening) && resized;
        let since = match old {
            Some(o) if keep || !(moved || resized) => o.since,
            _ => now,
        };
        if moved && old.is_some() && !keep {
            p.moved = Some(now);
        }
        p.scale = scale;
        p.widths.insert(key.to_string(), at[2]);
        p.places.insert(
            key.to_string(),
            Place {
                file: file.to_string(),
                path: path.to_string(),
                at,
                wide,
                seen,
                whole,
                under,
                since,
                frame,
            },
        );
        let covered = p.covered;
        let place = &p.places[key];
        let wanted = in_view(place);
        let waiting = wanted && !settled(place, now);
        let show = p.live.get(key).is_some_and(|l| {
            shows(place, frame, covered, l.measured, now)
                || keep && place.frame == frame && in_view(place) && !covered
        });
        if let Some(l) = p.live.get_mut(key) {
            l.drawn = frame;
            if show {
                if l.put != Some((at, seen)) {
                    crate::perf::step("page:place", || l.panel.place(at, seen, scale));
                    l.put = Some((at, seen));
                }
                l.at = at;
                if l.shown.is_none() {
                    crate::perf::step("page:show", || l.panel.set_visible(true));
                    l.shown = Some(now);
                }
            } else {
                if l.shown.is_some() {
                    crate::perf::step("page:hide", || l.panel.set_visible(false));
                    l.shown = None;
                }
                // Hidden, it's kept the size of its place, so it's laid out as it will
                // show and says its size at that width; where its place is goes with it
                // once it shows.
                if l.put
                    .is_none_or(|(was, _)| was[2] != at[2] || was[3] != at[3])
                {
                    crate::perf::step("page:place", || l.panel.place(at, seen, scale));
                    l.put = Some((at, seen));
                }
            }
        }
        waiting
    })
}

/// What the window's render does for pages, before the chat draws: notes whether the
/// app is `dark` and whether anything is `covered`ing the chat, hides the web views of
/// places that weren't drawn last frame, asks those in view their size now and then,
/// takes a picture of those that have shown a while, and once the chat has been still a
/// while, makes a web view for a place in view that has none, one at a time, dropping
/// the one drawn longest ago when there are LIVE_MOST.
pub fn sync(dark: bool, covered: bool) -> Wanted {
    let (out, ask, take, wake_in) = PAGES.with(|p| {
        let mut guard = p.borrow_mut();
        let p = &mut *guard;
        let now = Instant::now();
        // A frame is over once the window has drawn it; until then this render is
        // still for the same one.
        let drew = std::mem::take(&mut p.drew);
        let last = p.frame;
        if drew {
            p.frame += 1;
        }
        p.covered = covered;
        p.dark = dark;
        // Pictures taken meanwhile.
        let taken = std::mem::take(&mut *TAKEN.lock().unwrap_or_else(|e| e.into_inner()));
        for (key, size, image) in taken {
            if let Some(l) = p.live.get_mut(&key) {
                l.snapping = false;
                l.snapped = Some(size);
            }
            p.snaps.insert(key, Snap { image, size });
        }
        // The places drawn last frame; the rest are gone from the chat, or off its list.
        if drew {
            p.places.retain(|_, place| place.frame == last);
        }
        let idle = p.moved.is_none_or(|t| now.duration_since(t) >= OPEN_AFTER);
        let mut gone = Vec::new();
        for (key, l) in p.live.iter_mut() {
            if l.dark != dark {
                l.panel.set_theme(dark);
                l.dark = dark;
            }
            match p.places.get(key) {
                Some(place) if place.file != l.file => gone.push(key.clone()),
                Some(place) => {
                    if drew && l.shown.is_some() && !shows(place, last, covered, l.measured, now) {
                        crate::perf::step("page:hide", || l.panel.set_visible(false));
                        l.shown = None;
                    }
                }
                // Out of view: kept, hidden, for when it comes back.
                None if drew && l.shown.is_some() => {
                    crate::perf::step("page:hide", || l.panel.set_visible(false));
                    l.shown = None;
                }
                None => {}
            }
        }
        for key in gone {
            crate::perf::step("page:drop", || drop(p.live.remove(&key)));
        }
        // Sizes, from those in view and still, and those that haven't said one yet,
        // asked once the borrow's over (below); and pictures of those that have shown at
        // their size a while.
        let mut ask = Vec::new();
        let mut take = Vec::new();
        let mut snapping = false;
        for (key, l) in p.live.iter_mut() {
            let Some(place) = p.places.get(key) else {
                continue;
            };
            let every = if l.measured {
                MEASURE_EVERY
            } else {
                FIRST_MEASURE_EVERY
            };
            let due = l.asked.is_none_or(|t| now.duration_since(t) >= every);
            if due && in_view(place) && (settled(place, now) || !l.measured) {
                l.asked = Some(now);
                ask.push((key.clone(), l.panel.clone()));
            }
            let size = [place.at[2], place.at[3]];
            let long = l.shown.is_some_and(|t| now.duration_since(t) >= SNAP_AFTER);
            let stale = l.shown.is_some() && !l.snapping && l.snapped != Some(size);
            snapping |= stale;
            if long && idle && stale {
                l.snapping = true;
                take.push((key.clone(), size, l.panel.clone()));
            }
        }
        // A web view for the place in view nearest the top that has none, so the page
        // being read is first, once it's been still a moment. Making one holds the window
        // up, so one is made only once the chat has been still a while, and only up to
        // LIVE_MOST; past that, or meanwhile, the one drawn longest ago whose page is out
        // of view opens this page instead, which doesn't.
        let mut out = Vec::new();
        let mut want: Vec<(&String, &Place)> = p
            .places
            .iter()
            .filter(|(k, pl)| {
                in_view(pl)
                    && settled(pl, now)
                    && !p.live.contains_key(*k)
                    && !p.refused.contains(*k)
            })
            .collect();
        want.sort_by(|a, b| a.1.at[1].total_cmp(&b.1.at[1]));
        let picked = want.first().map(|(k, pl)| {
            (
                (*k).clone(),
                pl.file.clone(),
                pl.path.clone(),
                pl.at,
                pl.seen,
            )
        });
        if let Some((key, file, path, at, seen)) = picked {
            let make = idle && p.opening.is_none() && p.live.len() < LIVE_MOST;
            let spare = p
                .live
                .iter()
                .filter(|(k, _)| !p.places.get(*k).is_some_and(in_view))
                .min_by_key(|(_, l)| l.drawn)
                .map(|(k, _)| k.clone());
            let html = std::fs::read(&path).ok();
            match (html, spare) {
                (Some(html), _) if make => {
                    p.made += 1;
                    p.opening = Some(key.clone());
                    out.push((
                        key,
                        file.clone(),
                        Source {
                            id: format!("page{}{}", p.made, file.get(..12).unwrap_or(&file)),
                            files: Arc::new(HashMap::from([("index.html".to_string(), html)])),
                            entry: "index.html".into(),
                            door: false,
                            theme: Some(dark),
                        },
                    ));
                }
                (Some(html), Some(spare)) => {
                    if let Some(mut l) = p.live.remove(&spare) {
                        p.made += 1;
                        let n = p.made;
                        let files = Arc::new(HashMap::from([("index.html".to_string(), html)]));
                        crate::perf::step("page:load", || l.panel.load(files, n));
                        if l.shown.take().is_some() {
                            l.panel.set_visible(false);
                        }
                        crate::perf::step("page:place", || l.panel.place(at, seen, p.scale));
                        l.file = file;
                        l.load = format!("?{n}");
                        l.at = at;
                        l.put = Some((at, seen));
                        l.measured = false;
                        l.asked = None;
                        l.snapped = None;
                        l.snapping = false;
                        l.drawn = p.frame;
                        p.live.insert(key, l);
                    }
                }
                _ => {}
            }
        }
        // Drawn again for what waits on time: a page that hasn't said its size, the chat
        // being still long enough to make a web view, or a picture to take.
        let pending = p.live.values().any(|l| !l.measured);
        let wanting = p
            .places
            .iter()
            .any(|(k, pl)| in_view(pl) && !p.live.contains_key(k) && !p.refused.contains(k));
        let mut wait: Option<Duration> = None;
        let mut sooner = |d: Duration| wait = Some(wait.map_or(d, |w| w.min(d)));
        if pending {
            sooner(FIRST_MEASURE_EVERY);
        }
        if wanting || snapping {
            let since_move = p.moved.map_or(OPEN_AFTER, |t| now.duration_since(t));
            sooner(
                OPEN_AFTER
                    .saturating_sub(since_move)
                    .max(Duration::from_millis(16)),
            );
        }
        if snapping {
            sooner(SNAP_AFTER);
        }
        let wake_in = wait.filter(|_| p.waking.is_none_or(|t| t <= now));
        if let Some(d) = wake_in {
            p.waking = Some(now + d);
        }
        (out, ask, take, wake_in)
    });
    for (key, panel) in ask {
        crate::perf::step("page:measure", || {
            panel.measure(move |s, load, ready| sized(&key, &load, s, ready));
        });
    }
    for (key, size, panel) in take {
        crate::perf::step("page:snap", || {
            panel.snapshot(move |png| took(key, size, png))
        });
    }
    Wanted { make: out, wake_in }
}

/// A picture the web view of the place `key` took of itself, `size` logical pixels big,
/// as a PNG: decoded away from the window's thread, and kept by the next `sync`.
fn took(key: String, size: [f32; 2], png: Vec<u8>) {
    std::thread::spawn(move || {
        let Some(image) = bgra(&png) else {
            return;
        };
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(image)]));
        TAKEN
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((key, size, image));
        crate::wake::wake();
    });
}

/// A PNG's pixels in the order GPUI draws them, blue first.
fn bgra(png: &[u8]) -> Option<image::RgbaImage> {
    let mut image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .to_rgba8();
    for px in image.pixels_mut() {
        px.0.swap(0, 2);
    }
    Some(image)
}

/// The page in the place `key` said how big it is (design/page.js), in CSS pixels, which
/// are the window's logical ones. Only a size at the width of the place it's in counts:
/// one from before the web view was put there, or from a width it had before, would size
/// the place for another layout; only one from the page it has open (`load`), not the
/// one it had before it was kept for this one; and only once it's `ready`, loaded with
/// its pictures and fonts, so it doesn't show at a size it then leaves (LOO-482). A
/// page that was ready before keeps its place meanwhile, as it comes back into view.
fn sized(key: &str, load: &str, s: PageSize, ready: bool) {
    PAGES.with(|p| {
        let mut guard = p.borrow_mut();
        let p = &mut *guard;
        let Some(l) = p.live.get_mut(key) else {
            return;
        };
        if !ready || l.load != load || !fits(l.put, s.laid) {
            return;
        }
        let file = l.file.clone();
        let first = !l.measured;
        l.measured = true;
        // It opened in the theme it was made in: the app's now, once it has.
        if first {
            l.panel.set_theme(p.dark);
            l.dark = p.dark;
        }
        let changed = p.sizes.insert(key.to_string(), s) != Some(s);
        p.know(&file, s);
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
pub fn take_context(data: &std::path::Path) -> crate::panel::WebContext {
    PAGES
        .with(|p| p.borrow_mut().context.take())
        .unwrap_or_else(|| crate::panel::context(data))
}

pub fn give_context(context: crate::panel::WebContext) {
    PAGES.with(|p| p.borrow_mut().context = Some(context));
}

/// The web view made for place `key`, of the page `file`, or none if it couldn't be.
/// It starts hidden, until the page says its size, and is put in its place at once: it
/// was made with no size, and a page laid out at none says a size that's no one's.
pub fn opened(key: &str, file: &str, panel: Option<Panel>) {
    PAGES.with(|p| {
        let mut p = p.borrow_mut();
        if p.opening.as_deref() == Some(key) {
            p.opening = None;
        }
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
        let dark = p.dark;
        let frame = p.frame;
        p.live.insert(
            key.to_string(),
            Live {
                panel: std::rc::Rc::new(panel),
                file: file.to_string(),
                at,
                put: place,
                shown: None,
                measured: false,
                asked: None,
                dark,
                snapped: None,
                snapping: false,
                drawn: frame,
                load: String::new(),
            },
        );
    });
}

/// A message from a page's web view: a wheel it passes on, at `at` in the page, or its
/// size (design/page.js).
pub fn message(key: &str, m: Message) {
    let numbers = |v: &serde_json::Value| -> Vec<f32> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_f64())
                    .map(|v| v as f32)
                    .collect()
            })
            .unwrap_or_default()
    };
    if m.op == "size" {
        let n = numbers(&m.args["size"]);
        if let [tall, laid, wide] = n[..] {
            let load = m.args["load"].as_str().unwrap_or("");
            let ready = m.args["ready"].as_bool().unwrap_or(true);
            sized(key, load, PageSize { tall, laid, wide }, ready);
        }
        return;
    }
    let n = numbers(&m.args);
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
    /// draws over, still a while or only just come.
    fn place_cut(at: [f32; 4], view: [f32; 4], cut: f32, still: bool, frame: u64) -> Place {
        // Drawn in a box of its own, as the chat draws it, which cuts what's in it.
        let (seen, whole, under) = seen_of(at, overlap(at, view), view, cut);
        let now = Instant::now();
        Place {
            file: "f".into(),
            path: "p".into(),
            at,
            wide: at[2],
            seen,
            whole,
            under,
            since: if still {
                now - Duration::from_secs(1)
            } else {
                now
            },
            frame,
        }
    }

    fn place(at: [f32; 4], view: [f32; 4], still: bool, frame: u64) -> Place {
        place_cut(at, view, 0.0, still, frame)
    }

    fn shows_now(p: &Place, frame: u64, covered: bool, measured: bool) -> bool {
        shows(p, frame, covered, measured, Instant::now())
    }

    #[test]
    fn a_page_under_the_chats_fade_shows_its_picture() {
        // Scrolled up: the chat's bottom 48 pixels are its fade, with the button that
        // goes down to the newest message.
        let view = [0.0, 48.0, 800.0, 600.0];
        let clear = [10.0, 100.0, 700.0, 300.0];
        let p = place_cut(clear, view, 48.0, true, 3);
        assert!(p.whole && !p.under && shows_now(&p, 3, false, true));
        // Into the fade, or past it below the chat.
        for at in [[10.0, 320.0, 700.0, 300.0], [10.0, 400.0, 700.0, 630.0]] {
            let p = place_cut(at, view, 48.0, true, 3);
            assert!(p.under && !p.whole);
            assert!(!shows_now(&p, 3, false, true));
        }
        // Not scrolled up: no fade, and one past the chat's bottom is cut there.
        let p = place_cut([10.0, 400.0, 700.0, 630.0], view, 0.0, true, 3);
        assert!(!p.under);
        assert_eq!(shows_now(&p, 3, false, true), crate::panel::CLIPS);
        // Above the fade, with its top past the chat's top.
        let p = place_cut([10.0, -100.0, 700.0, 500.0], view, 48.0, true, 3);
        assert!(!p.under);
        assert_eq!(shows_now(&p, 3, false, true), crate::panel::CLIPS);
    }

    #[test]
    fn a_page_shows_while_in_view_still_a_moment_and_uncovered() {
        let view = [0.0, 48.0, 800.0, 600.0];
        let at = [10.0, 100.0, 700.0, 300.0];
        assert!(shows_now(&place(at, view, true, 3), 3, false, true));
        // Scrolling, or only just stopped, under a menu, drawn another frame, not
        // loaded yet.
        assert!(!shows_now(&place(at, view, false, 3), 3, false, true));
        assert!(!shows_now(&place(at, view, true, 3), 3, true, true));
        assert!(!shows_now(&place(at, view, true, 2), 3, false, true));
        assert!(!shows_now(&place(at, view, true, 3), 3, false, false));
        // Still for less than SETTLE, between two turns of a wheel, and then longer.
        let p = place(at, view, false, 3);
        assert!(!shows(&p, 3, false, true, p.since + SETTLE / 2));
        assert!(shows(&p, 3, false, true, p.since + SETTLE));
        // A tall page, more of it below the chat's view than in it, and one above it:
        // in view where the web view is cut to the part that shows, and only whole
        // where it isn't.
        let tall = [10.0, 300.0, 700.0, 630.0];
        let above = [10.0, -400.0, 700.0, 630.0];
        for at in [tall, above] {
            let p = place(at, view, true, 3);
            assert!(!p.whole);
            assert_eq!(shows_now(&p, 3, false, true), crate::panel::CLIPS);
        }
        // None of it in view, or a sliver less than a pixel tall.
        for at in [[10.0, 700.0, 700.0, 300.0], [10.0, 647.6, 700.0, 300.0]] {
            assert!(!shows_now(&place(at, view, true, 3), 3, false, true));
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
    fn a_size_counts_only_at_the_width_of_its_place() {
        let at = [10.0, 100.0, 716.0, 400.0];
        let put = Some((at, at));
        // Laid out at its place's width, or a pixel off as the scale rounds it.
        assert!(fits(put, 716.0) && fits(put, 715.2) && fits(put, 717.0));
        // Before the web view was put anywhere, at the width it was made with, or at
        // one its place had before (LOO-481).
        assert!(!fits(None, 716.0));
        assert!(!fits(put, 0.0) && !fits(put, 699.0) && !fits(put, 2561.0));
    }

    #[test]
    fn a_page_ready_before_keeps_its_size_at_that_width() {
        let s = PageSize {
            tall: 512.0,
            laid: 716.0,
            wide: 640.0,
        };
        PAGES.with(|p| p.borrow_mut().know("page-a", s));
        // In another place, laid out as wide to the pixel, before its web view has said.
        assert_eq!(size("m9/0/page-a", "page-a", 716.3), Some(s));
        // Not at another width, nor another page.
        assert_eq!(size("m9/0/page-a", "page-a", 600.0), None);
        assert_eq!(size("m9/0/page-b", "page-b", 716.0), None);
        assert_eq!(known_key("page-a", 715.6), "page-a@716");
    }

    #[test]
    fn a_web_views_picture_is_turned_to_gpuis_order() {
        let mut png = Vec::new();
        let red = image::RgbaImage::from_pixel(2, 1, image::Rgba([200, 10, 20, 255]));
        red.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let got = bgra(&png).unwrap();
        assert_eq!(got.get_pixel(1, 0).0, [20, 10, 200, 255]);
        assert!(bgra(b"not a picture").is_none());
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
