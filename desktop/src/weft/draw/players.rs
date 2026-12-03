//! A view's `<audio>` and `<video>` (docs/weft-spec.md, "Audio and video"): loom's own
//! players, the same as the iPhone's and the web's. A sound is a row: a round play
//! button, its waveform as the scrubber (the played part in ink, the rest faint) and the
//! time. A video is its picture with a bar under it, never over it: play, the scrubber,
//! the time, volume and full screen. Each plays once the person presses its play (a
//! video with `autoplay` plays muted by itself), and moves only while its view is on
//! screen in a window that's shown; a video is muted until its volume is pressed; and
//! whether it's heard is the sound's to say (`audio`, "What the app asks"). Its sound
//! plays through the view's mixer, whose clock says which of the video's frames shows.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::audio;
use super::super::paint::F as _;
use super::super::video::{Clip, Frame};
use super::{Draw, Kind, Len, Look, Node};
use crate::app::Palette;

/// A player not drawn for this long is let go, as its view's sounds are.
const AWAY: Duration = Duration::from_secs(60);
/// How often a held scrubber sends the video where it is.
const SCRUB_EVERY: Duration = Duration::from_millis(80);
/// How long a player waits for its file's first frame or its waveform, drawing again
/// each frame meanwhile.
const WAIT_MOST: Duration = Duration::from_secs(10);

thread_local! {
    /// Each player as it is here, by its view's key and its node's id.
    static PLAYERS: RefCell<HashMap<String, Player>> = RefCell::new(HashMap::new());
}

/// One `<audio>` or `<video>` as the person has it.
struct Player {
    /// The file it plays: another starts it again.
    file: String,
    /// The person pressed play, or it played by itself, and it hasn't been paused since.
    wanted: bool,
    /// It has played: a video's poster gives way to its frames.
    began: bool,
    /// A video's sound is off until its volume is pressed.
    quiet: bool,
    /// Where it is, in seconds: where its track was last drawn, or where it starts from
    /// while it has none.
    at: f64,
    /// For a video that comes round: its length for each time round, and where its
    /// track was last drawn, to see it come round.
    lap: f64,
    last: f64,
    /// The scrubber's held, where it holds it, and when the video was last sent there.
    held: bool,
    scrub: Option<f64>,
    sent: Option<Instant>,
    /// The video's frames, decoded, and the one shown, in GPUI's atlas.
    clip: Option<Arc<Clip>>,
    image: Option<(Arc<RenderImage>, u32, u32)>,
    /// Since when it waits for a frame, or for its waveform.
    waiting: Option<Instant>,
    /// Where its scrubber is on the screen, as it was drawn last.
    rail: Rc<Cell<Bounds<Pixels>>>,
    /// Shown over the whole window.
    full: bool,
    drawn: Instant,
}

impl Player {
    fn new(file: &str) -> Player {
        Player {
            file: file.to_string(),
            wanted: false,
            began: false,
            quiet: true,
            at: 0.0,
            lap: 0.0,
            last: 0.0,
            held: false,
            scrub: None,
            sent: None,
            clip: None,
            image: None,
            waiting: Some(Instant::now()),
            rail: Rc::default(),
            full: false,
            drawn: Instant::now(),
        }
    }

    /// Sends it to `secs`: its track, its frames and its clock.
    fn send(&mut self, key: &str, node: &str, secs: f64) {
        self.at = secs;
        self.lap = 0.0;
        self.last = secs;
        if let Some(c) = &self.clip {
            c.seek(secs);
            self.waiting = Some(Instant::now());
        }
        audio::media_seek(key, node, secs);
    }
}

/// Where a player is as it's drawn: in seconds of its file, how long the file is (0
/// until it's known), and whether it plays and has ended.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    pub at: f64,
    pub secs: f64,
    pub playing: bool,
    pub ended: bool,
}

/// Where a player whose track is at `at` seconds is, for a file `secs` long that comes
/// round where it's `looped`. A video whose sound loom can't decode keeps a clock past
/// its end, which comes round on the clip's count (`lap`) and ends where it doesn't.
pub fn shown_at(at: f64, lap: f64, secs: f64, looped: bool) -> (f64, bool) {
    if secs <= 0.0 {
        return (at, false);
    }
    if looped {
        return ((lap + at) % secs, false);
    }
    (at.min(secs), at >= secs)
}

/// The player's place, as its track has it, its clock come round where it has.
fn tick(p: &mut Player, key: &str, node: &str, video: bool, looped: bool, secs: f64) -> Now {
    let Some((at, playing, ended)) = audio::media_at(key, node) else {
        // Its track was let go, with its view's sounds: it starts again from where it was.
        p.wanted = false;
        let at = p.scrub.unwrap_or(p.at);
        return Now {
            at: shown_at(at, 0.0, secs, looped).0,
            secs,
            playing: false,
            ended: false,
        };
    };
    if looped && secs > 0.0 && at + 0.25 < p.last && p.scrub.is_none() {
        p.lap += secs;
    }
    p.last = at;
    p.at = at;
    let (shown, past) = shown_at(at, p.lap, secs, looped);
    let mut now = Now {
        at: p.scrub.unwrap_or(shown),
        secs,
        playing,
        ended: ended || past,
    };
    if video && past && playing {
        audio::media_pause(key, node);
        now.playing = false;
    }
    if now.ended {
        p.wanted = false;
    }
    now
}

/// "m:ss", as the players say a time.
pub fn clock(secs: f64) -> String {
    let s = if secs.is_finite() {
        secs.max(0.0) as u64
    } else {
        0
    };
    format!("{}:{:02}", s / 60, s % 60)
}

/// How many bars a waveform `width` wide has, each about 3 wide and 2 apart, and how
/// loud each is, the loudest of its part of the file.
pub fn wave_bars(peaks: &[f32], width: f32) -> Vec<f32> {
    let count = ((width + 2.0) / 5.0).round().max(8.0) as usize;
    (0..count)
        .map(|i| {
            if peaks.is_empty() {
                return 0.0;
            }
            let a = i * peaks.len() / count;
            let z = ((i + 1) * peaks.len() / count).max(a + 1).min(peaks.len());
            peaks[a..z].iter().copied().fold(0.0, f32::max)
        })
        .collect()
}

/// Where a frame `w` × `h` is drawn in `b`, as `fit` says (`contain`, `cover` or `fill`).
pub fn fitted(b: Bounds<Pixels>, w: u32, h: u32, fit: Fit) -> Bounds<Pixels> {
    let (bw, bh) = (b.size.width.f(), b.size.height.f());
    if fit == Fit::Fill || w == 0 || h == 0 {
        return b;
    }
    let (sx, sy) = (bw / w as f32, bh / h as f32);
    let k = if fit == Fit::Cover {
        sx.max(sy)
    } else {
        sx.min(sy)
    };
    let (iw, ih) = (w as f32 * k, h as f32 * k);
    Bounds::new(
        point(
            px(b.origin.x.f() + (bw - iw) / 2.0),
            px(b.origin.y.f() + (bh - ih) / 2.0),
        ),
        size(px(iw), px(ih)),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fit {
    Contain,
    Cover,
    Fill,
}

/// Whether the tree has a sound's or a video's player in it.
pub fn any(n: &Node) -> bool {
    match &n.kind {
        Kind::Media { .. } => true,
        Kind::Table { rows, .. } if rows.iter().flatten().flat_map(|cell| &cell.c).any(any) => true,
        _ => n.c.iter().any(any),
    }
}

/// Leaves a video's full screen, with Escape: whether one was.
pub fn leave_full_screen() -> bool {
    PLAYERS.with(|ps| {
        let mut left = false;
        for p in ps.borrow_mut().values_mut() {
            left |= std::mem::take(&mut p.full);
        }
        left
    })
}

/// After the view `key` is drawn: its players not drawn now go, their tracks with them,
/// and so does any player not drawn for `AWAY`.
pub fn keep(key: &str, drawn: &[String], window: &mut Window) {
    let prefix = format!("{key}\u{1f}");
    let gone: Vec<(String, Player)> = PLAYERS.with(|ps| {
        let mut ps = ps.borrow_mut();
        if ps.is_empty() {
            return Vec::new();
        }
        let old: Vec<String> = ps
            .iter()
            .filter(|(k, p)| {
                p.drawn.elapsed() >= AWAY
                    || k.strip_prefix(&prefix)
                        .is_some_and(|node| !drawn.iter().any(|d| d == node))
            })
            .map(|(k, _)| k.clone())
            .collect();
        old.into_iter()
            .filter_map(|k| ps.remove_entry(&k))
            .collect()
    });
    for (k, p) in gone {
        if let Some((view, node)) = k.rsplit_once('\u{1f}') {
            audio::media_stop(view, node);
        }
        if let Some((image, _, _)) = p.image {
            let _ = window.drop_image(image);
        }
    }
}

/// A filled play or pause, `side` square, as loom's players draw them.
fn glyph(pause: bool, side: f32, ink: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let (x, y, k) = (b.origin.x.f(), b.origin.y.f(), b.size.width.f() / 24.0);
            let at = |u: f32, v: f32| point(px(x + u * k), px(y + v * k));
            if pause {
                for left in [6.0, 14.0] {
                    let bar = Bounds::new(at(left, 4.5), size(px(4.0 * k), px(15.0 * k)));
                    window.paint_quad(fill(bar, ink).corner_radii(px(k)));
                }
                return;
            }
            let mut p = PathBuilder::fill();
            p.move_to(at(7.0, 4.5));
            p.line_to(at(19.0, 12.0));
            p.line_to(at(7.0, 19.5));
            p.close();
            if let Ok(p) = p.build() {
                window.paint_path(p, ink);
            }
        },
    )
    .size(px(side))
    .flex_none()
}

/// What a press on a player's parts does.
#[derive(Clone)]
struct Press {
    /// The player's key in `PLAYERS`, its view's key and its node's id.
    pk: String,
    key: String,
    node: String,
    path: Option<PathBuf>,
    video: bool,
    looped: bool,
    now: Now,
}

impl Press {
    /// Play, or pause: from the start again once it ended.
    fn toggle(&self) {
        audio::pressed(&self.key);
        let Some(path) = &self.path else {
            return;
        };
        PLAYERS.with(|ps| {
            let mut ps = ps.borrow_mut();
            let Some(p) = ps.get_mut(&self.pk) else {
                return;
            };
            let track = audio::media_at(&self.key, &self.node);
            if track.is_some_and(|t| t.1) && !self.now.ended {
                audio::media_pause(&self.key, &self.node);
                p.wanted = false;
                return;
            }
            if self.now.ended {
                p.send(&self.key, &self.node, 0.0);
            } else if track.is_none() && p.began {
                // Its track was let go: it starts again where it was.
                let at = p.at;
                p.send(&self.key, &self.node, at);
            }
            let gain = if self.video && p.quiet { 0.0 } else { 1.0 };
            audio::media_play(
                &self.key,
                &self.node,
                path,
                self.looped,
                p.at,
                gain,
                self.video,
            );
            p.wanted = true;
            p.began = true;
        });
    }

    /// The video's sound on, or off again.
    fn volume(&self) {
        audio::pressed(&self.key);
        PLAYERS.with(|ps| {
            if let Some(p) = ps.borrow_mut().get_mut(&self.pk) {
                p.quiet = !p.quiet;
                audio::media_gain(&self.key, &self.node, if p.quiet { 0.0 } else { 1.0 });
            }
        });
    }

    fn full(&self) {
        PLAYERS.with(|ps| {
            if let Some(p) = ps.borrow_mut().get_mut(&self.pk) {
                p.full = !p.full;
            }
        });
    }

    /// The scrubber held at `x`, or let go there (`done`): it sends the file there, as
    /// often as `SCRUB_EVERY` while it's held.
    fn scrub(&self, x: Pixels, done: bool) {
        let secs = self.now.secs;
        PLAYERS.with(|ps| {
            let mut ps = ps.borrow_mut();
            let Some(p) = ps.get_mut(&self.pk) else {
                return;
            };
            p.held = !done;
            let b = p.rail.get();
            let w = b.size.width.f();
            if w <= 0.0 || secs <= 0.0 {
                p.scrub = None;
                return;
            }
            let to = f64::from(((x.f() - b.origin.x.f()) / w).clamp(0.0, 1.0)) * secs;
            p.scrub = (!done).then_some(to);
            if done || p.sent.is_none_or(|t| t.elapsed() >= SCRUB_EVERY) {
                p.sent = Some(Instant::now());
                p.send(&self.key, &self.node, to);
            }
            if done {
                p.sent = None;
            }
        });
    }
}

/// A frame as GPUI shows it.
fn image_of(f: Frame) -> Option<(Arc<RenderImage>, u32, u32)> {
    let (w, h) = (f.w, f.h);
    let buffer = image::RgbaImage::from_raw(w, h, f.bgra)?;
    Some((
        Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])),
        w,
        h,
    ))
}

/// The video's frame now, painted in its box as `fit` says, its corners `radii` where
/// it reaches them.
fn frame_canvas(pk: String, fit: Fit, radii: Corners<Pixels>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let Some((image, w, h)) =
                PLAYERS.with(|ps| ps.borrow().get(&pk).and_then(|p| p.image.clone()))
            else {
                return;
            };
            let ib = fitted(b, w, h, fit);
            let near = |a: Pixels, z: Pixels| (a.f() - z.f()).abs() < 0.5;
            let (l, t) = (near(ib.origin.x, b.origin.x), near(ib.origin.y, b.origin.y));
            let (r, bt) = (
                near(ib.origin.x + ib.size.width, b.origin.x + b.size.width),
                near(ib.origin.y + ib.size.height, b.origin.y + b.size.height),
            );
            let cut = |c: Pixels, on: bool| {
                if on || fit != Fit::Contain {
                    c
                } else {
                    px(0.0)
                }
            };
            let r = Corners {
                top_left: cut(radii.top_left, l && t),
                top_right: cut(radii.top_right, r && t),
                bottom_right: cut(radii.bottom_right, r && bt),
                bottom_left: cut(radii.bottom_left, l && bt),
            };
            let _ = window.paint_image(b, ib, r, image, 0, false);
        },
    )
    .absolute()
    .inset_0()
}

/// While the scrubber's held, the pointer moves it anywhere in the window.
fn follower(
    press: Press,
    rail: Rc<Cell<Bounds<Pixels>>>,
    held: bool,
    measure: bool,
) -> impl IntoElement {
    canvas(
        move |b, _, _| {
            if measure {
                rail.set(b);
            }
        },
        move |_, _, window, _| {
            if !held {
                return;
            }
            let (moved, up) = (press.clone(), press);
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                moved.scrub(e.position.x, !e.dragging());
                window.refresh();
            });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, _| {
                if phase == DispatchPhase::Capture {
                    up.scrub(e.position.x, true);
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

impl Draw {
    /// An `<audio>` or a `<video>`, with its player.
    #[inline(never)]
    pub(super) fn media(
        &self,
        n: &Node,
        l: Box<Look>,
        window: &mut Window,
        _cx: &mut App,
    ) -> AnyElement {
        let Kind::Media {
            video,
            file,
            poster,
            looped,
            controls,
            autoplay,
            cover,
            fill: filled,
            aspect,
            ..
        } = &n.kind
        else {
            return div().into_any_element();
        };
        let (video, looped) = (*video, *looped);
        let key = self.media.clone();
        let pk = format!("{key}\u{1f}{}", n.id);
        self.drawn_media.borrow_mut().push(n.id.clone());
        let path = self.files.get(file).map(PathBuf::from);
        let look = (!video)
            .then(|| path.as_ref().and_then(|p| audio::look(file, p)))
            .flatten();
        // The player as the person has it, and where it is now.
        let (now, began, quiet, held, full, waiting, rail) = PLAYERS.with(|ps| {
            let mut ps = ps.borrow_mut();
            let p = ps.entry(pk.clone()).or_insert_with(|| Player::new(file));
            if p.file != *file {
                audio::media_stop(&key, &n.id);
                if let Some((image, _, _)) = p.image.take() {
                    let _ = window.drop_image(image);
                }
                *p = Player::new(file);
            }
            p.drawn = Instant::now();
            if video && p.clip.is_none() {
                if let Some(path) = &path {
                    p.clip = Some(Clip::open(path, looped, p.at));
                }
            }
            let secs = if video {
                p.clip.as_ref().and_then(|c| c.secs())
            } else {
                look.as_ref().map(|l| l.secs)
            }
            .unwrap_or(0.0);
            let now = tick(p, &key, &n.id, video, looped, secs);
            // A video that plays by itself does once it's on screen, muted.
            if video && *autoplay && !p.began && audio::shown(&key) {
                if let Some(path) = &path {
                    audio::media_play(&key, &n.id, path, looped, p.at, 0.0, true);
                    p.wanted = true;
                    p.began = true;
                }
            }
            // The video's frame due now, the one before let go of.
            if let Some(c) = p.clip.clone() {
                let t = if now.playing {
                    p.lap + p.at
                } else {
                    p.lap + p.at + 0.1
                };
                if let Some(f) = c.due(t).and_then(image_of) {
                    if let Some((old, _, _)) = p.image.replace(f) {
                        let _ = window.drop_image(old);
                    }
                    p.waiting = None;
                }
                if c.failed.load(Ordering::Relaxed) || c.done.load(Ordering::Relaxed) {
                    p.waiting = None;
                }
            } else if look.is_some() {
                p.waiting = None;
            }
            let waiting = p.waiting.is_some_and(|t| t.elapsed() < WAIT_MOST);
            (
                now,
                p.began,
                p.quiet,
                p.held,
                p.full,
                waiting,
                p.rail.clone(),
            )
        });
        if (now.playing && audio::shown(&key)) || waiting || held {
            self.moving.set(true);
        }
        let press = Press {
            pk: pk.clone(),
            key,
            node: n.id.clone(),
            path: path.clone(),
            video,
            looped,
            now,
        };
        let s = self.scale;
        let p = self.t.p;
        let r = l.base.r.unwrap_or([0.0; 4]).map(|c| px(c * s));
        let d = self.start(&l).min_w_0();
        if !video {
            let peaks = look.map(|l| l.peaks.clone()).unwrap_or_default();
            let row = d
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0 * s))
                .child(self.round_play(&press, now.playing, path.is_some()))
                .child(self.wave(&press, peaks, now, held, rail))
                .child(time_text(now, s, p));
            return self.done(row, n, l);
        }
        let fit = if *cover {
            Fit::Cover
        } else if *filled {
            Fit::Fill
        } else {
            Fit::Contain
        };
        let poster = (!began)
            .then(|| self.files.get(poster).map(PathBuf::from))
            .flatten();
        let tall = matches!(l.base.h, Some(Len::Px(_) | Len::Pct(_) | Len::Full));
        let bar = *controls;
        let pic_radii = Corners {
            top_left: r[0],
            top_right: r[1],
            bottom_right: if bar { px(0.0) } else { r[2] },
            bottom_left: if bar { px(0.0) } else { r[3] },
        };
        let inline = self
            .screen(&press, fit, pic_radii, poster.clone())
            .w_full()
            .map(|d| {
                if tall {
                    d.flex_1().min_h_0()
                } else {
                    d.aspect_ratio(*aspect)
                }
            });
        let mut d = d.flex().flex_col().child(inline);
        if bar {
            let state = (now, quiet, held, rail.clone());
            d = d.child(
                self.video_bar(&press, state, !full)
                    .rounded_bl(r[3])
                    .rounded_br(r[2]),
            );
        }
        if full {
            let vw = window.viewport_size();
            let none = Corners::all(px(0.0));
            let over = div()
                .id(ElementId::Name(format!("weft-full-{pk}").into()))
                .occlude()
                .w(vw.width)
                .h(vw.height)
                .bg(gpui::black())
                .flex()
                .flex_col()
                .child(
                    self.screen(&press, fit, none, poster)
                        .w_full()
                        .flex_1()
                        .min_h_0(),
                )
                .when(bar, |o| {
                    o.child(self.video_bar(&press, (now, quiet, held, rail), true))
                });
            d = d.child(
                deferred(anchored().position(point(px(0.0), px(0.0))).child(over)).with_priority(9),
            );
        }
        self.done(d, n, l)
    }

    /// The round play button of a sound's row.
    fn round_play(&self, press: &Press, playing: bool, here: bool) -> Div {
        let (p, s) = (self.t.p, self.scale);
        let press = press.clone();
        div()
            .flex_none()
            .size(px(30.0 * s))
            .rounded_full()
            .bg(if here { p.button } else { p.raised_2 })
            .flex()
            .items_center()
            .justify_center()
            .when(here, |d| d.cursor_pointer())
            .child(glyph(
                playing,
                13.0 * s,
                if here { p.button_ink } else { p.ink_3 },
            ))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                press.toggle();
                window.refresh();
            })
    }

    /// A sound's waveform, which is its scrubber: the played part in ink, the rest faint.
    fn wave(
        &self,
        press: &Press,
        peaks: Vec<f32>,
        now: Now,
        held: bool,
        rail: Rc<Cell<Bounds<Pixels>>>,
    ) -> Div {
        let (p, s) = (self.t.p, self.scale);
        let at = if now.secs > 0.0 {
            (now.at / now.secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let (lit, faint) = (p.ink, p.ink_3.opacity(0.45));
        let bars = canvas(
            |_, _, _| (),
            move |b, _, window, _| {
                let (w, h) = (b.size.width.f(), b.size.height.f());
                let levels = wave_bars(&peaks, w);
                let n = levels.len() as f32;
                let gap = 2.0 * (h / 30.0);
                let bw = ((w - gap * (n - 1.0)) / n).max(0.5);
                for (i, lv) in levels.iter().enumerate() {
                    let tall = (lv * h).max(3.0 * h / 30.0);
                    let played = (i as f32 + 0.5) / n <= at;
                    let x = b.origin.x.f() + i as f32 * (bw + gap);
                    let y = b.origin.y.f() + (h - tall) / 2.0;
                    let bar = Bounds::new(point(px(x), px(y)), size(px(bw), px(tall)));
                    window.paint_quad(
                        fill(bar, if played { lit } else { faint }).corner_radii(px(1.0)),
                    );
                }
            },
        )
        .absolute()
        .inset_0();
        let down = press.clone();
        let here = press.path.is_some();
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(30.0 * s))
            .when(here, |d| d.cursor_pointer())
            .child(bars)
            .child(follower(press.clone(), rail, held, true))
            .when(here, |d| {
                d.on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    audio::pressed(&down.key);
                    down.scrub(e.position.x, false);
                    window.refresh();
                })
            })
    }

    /// A video's picture: its poster until it plays, then its frames; a press plays or
    /// pauses it.
    fn screen(
        &self,
        press: &Press,
        fit: Fit,
        radii: Corners<Pixels>,
        poster: Option<PathBuf>,
    ) -> Div {
        let here = press.path.is_some();
        let toggle = press.clone();
        div()
            .relative()
            .overflow_hidden()
            .bg(gpui::black())
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_br(radii.bottom_right)
            .rounded_bl(radii.bottom_left)
            .when(here, |d| d.cursor_pointer())
            .child(frame_canvas(press.pk.clone(), fit, radii))
            .when_some(poster, |d, path| {
                let i = img(path)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(match fit {
                        Fit::Contain => ObjectFit::Contain,
                        Fit::Cover => ObjectFit::Cover,
                        Fit::Fill => ObjectFit::Fill,
                    })
                    .rounded_tl(radii.top_left)
                    .rounded_tr(radii.top_right)
                    .rounded_br(radii.bottom_right)
                    .rounded_bl(radii.bottom_left);
                d.child(div().absolute().inset_0().bg(gpui::black()).child(i))
            })
            .when(here, |d| {
                d.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    toggle.toggle();
                    window.refresh();
                })
            })
    }

    /// The bar under a video: play, the scrubber, the time, volume and full screen.
    fn video_bar(
        &self,
        press: &Press,
        state: (Now, bool, bool, Rc<Cell<Bounds<Pixels>>>),
        measure: bool,
    ) -> Div {
        let (now, quiet, held, rail) = state;
        let (p, s) = (self.t.p, self.scale);
        let here = press.path.is_some();
        let ink = if here { p.ink_2 } else { p.ink_3 };
        let at = if now.secs > 0.0 {
            (now.at / now.secs).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let button = |d: Div, f: Rc<dyn Fn()>| {
            d.flex_none()
                .when(here, |d| d.cursor_pointer())
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    f();
                    window.refresh();
                })
        };
        let line = |d: Div| {
            d.absolute()
                .top(px(6.0 * s))
                .h(px(4.0 * s))
                .rounded(px(2.0 * s))
        };
        let (t, v, f, down) = (press.clone(), press.clone(), press.clone(), press.clone());
        let track = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(16.0 * s))
            .when(here, |d| d.cursor_pointer())
            .child(follower(press.clone(), rail, held, measure))
            .child(line(div()).left_0().right_0().bg(p.line_strong))
            .child(line(div()).left_0().w(relative(at)).bg(ink))
            .child(
                div()
                    .absolute()
                    .top(px(2.0 * s))
                    .left(px(-6.0 * s))
                    .w_full()
                    .h(px(12.0 * s))
                    .child(
                        div()
                            .absolute()
                            .left(relative(at))
                            .size(px(12.0 * s))
                            .rounded_full()
                            .bg(if here { p.ink } else { p.ink_3 }),
                    ),
            )
            .when(here, |d| {
                d.on_mouse_down(MouseButton::Left, move |e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    audio::pressed(&down.key);
                    down.scrub(e.position.x, false);
                    window.refresh();
                })
            });
        let icon = |name: IconName| Icon::new(name).size(px(15.0 * s)).text_color(ink);
        div()
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0 * s))
            .h(px(38.0 * s))
            .px(px(10.0 * s))
            .bg(p.raised_2)
            .text_color(ink)
            .child(button(
                div().child(glyph(now.playing, 15.0 * s, ink)),
                Rc::new(move || t.toggle()),
            ))
            .child(track)
            .child(time_text(now, s, p))
            .child(button(
                div().child(icon(if quiet {
                    IconName::VolumeX
                } else {
                    IconName::Volume2
                })),
                Rc::new(move || v.volume()),
            ))
            .child(button(
                div().child(icon(IconName::Fullscreen)),
                Rc::new(move || f.full()),
            ))
    }
}

/// "0:12 / 0:48", in the players' small type.
fn time_text(now: Now, s: f32, p: Palette) -> Div {
    div()
        .flex_none()
        .whitespace_nowrap()
        .font_family(crate::prefs::mono_font())
        .text_size(px(11.5 * s))
        .line_height(px(14.0 * s))
        .text_color(p.ink_3)
        .child(format!("{} / {}", clock(now.at), clock(now.secs)))
}

#[cfg(test)]
mod tests {
    // Not GPUI's glob: its `test` would be this one's.
    use super::super::super::paint::F as _;
    use super::{clock, fitted, shown_at, wave_bars, Fit};
    use gpui_kit::{point, px, size, Bounds};

    #[test]
    fn a_time_is_minutes_and_seconds() {
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock(42.9), "0:42");
        assert_eq!(clock(135.0), "2:15");
        assert_eq!(clock(f64::NAN), "0:00");
        assert_eq!(clock(-3.0), "0:00");
    }

    #[test]
    fn a_waveform_has_a_bar_each_five_pixels_the_loudest_of_its_part() {
        let peaks = [0.1, 0.9, 0.2, 0.3, 0.4, 0.5, 1.0, 0.0];
        let bars = wave_bars(&peaks, 38.0);
        assert_eq!(bars.len(), 8);
        assert_eq!(bars[1], 0.9);
        let wide = wave_bars(&peaks, 198.0);
        assert_eq!(wide.len(), 40);
        assert!(wide.iter().all(|b| (0.0..=1.0).contains(b)));
        // Fewer peaks than bars: each bar the peak it falls in.
        assert_eq!(wide[0], 0.1);
        assert_eq!(wide[39], 0.0);
        // Not decoded yet: flat.
        assert!(wave_bars(&[], 100.0).iter().all(|b| *b == 0.0));
    }

    #[test]
    fn a_video_fits_its_box_as_fit_says() {
        let b = Bounds::new(point(px(0.0), px(0.0)), size(px(400.0), px(300.0)));
        let c = fitted(b, 1280, 720, Fit::Contain);
        assert_eq!((c.size.width.f(), c.size.height.f()), (400.0, 225.0));
        assert_eq!(c.origin.y.f(), 37.5);
        let v = fitted(b, 1280, 720, Fit::Cover);
        assert!((v.size.height.f() - 300.0).abs() < 0.01);
        assert!(v.origin.x.f() < 0.0);
        assert_eq!(fitted(b, 1280, 720, Fit::Fill), b);
    }

    #[test]
    fn a_clock_past_the_end_ends_or_comes_round() {
        // A video's sound came round: its lap counts on.
        assert_eq!(shown_at(1.0, 6.0, 6.0, true), (1.0, false));
        // No sound: its clock runs on past the end.
        assert_eq!(shown_at(13.5, 0.0, 6.0, true), (1.5, false));
        assert_eq!(shown_at(6.5, 0.0, 6.0, false), (6.0, true));
        assert_eq!(shown_at(3.0, 0.0, 6.0, false), (3.0, false));
        // Not known yet.
        assert_eq!(shown_at(3.0, 0.0, 0.0, true), (3.0, false));
    }
}
