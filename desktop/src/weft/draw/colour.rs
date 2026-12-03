//! The desktop's colour input (docs/weft-spec.md, "Controls"): a swatch that opens a
//! popover above it, its caret on the swatch, with a shade area and a hue bar for any
//! colour, loom's twelve, and the colour's `#rrggbb` beside an eyedropper that picks one
//! from the screen (`crate::eyedropper`). The popover owns the pointer: a press outside
//! it closes it, the swatch's too. Its logic hears the colour at most once a frame while
//! it's dragged.

use std::cell::Cell;
use std::collections::HashMap;
use std::f32::consts::FRAC_1_SQRT_2;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::Icon;
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use super::{Draw, Look, Ui};
use crate::app::Palette;
use crate::weft::paint::F as _;
use crate::weft::Node;

/// A drag's colour goes to its logic at most this often: once a frame.
const FRAME: Duration = Duration::from_millis(16);

// B2's sizes, in the view's pixels at the person's text scale (LOO-634).
/// The swatch that is the input.
const WELL: f32 = 24.0;
const WELL_R: f32 = 6.0;
/// The popover: its width, padding, the gaps between its rows, its corners, and how far
/// over the swatch it stands.
const POP_W: f32 = 300.0;
const PAD: f32 = 12.0;
const GAP: f32 = 12.0;
const POP_R: f32 = 10.0;
const LIFT: f32 = 14.0;
/// The shade area and its knob.
const SHADE_H: f32 = 150.0;
const SHADE_R: f32 = 8.0;
const KNOB: f32 = 15.0;
const KNOB_R: f32 = 4.0;
const KNOB_LINE: f32 = 2.5;
/// The hue bar and its handle.
const BAR_H: f32 = 14.0;
const BAR_R: f32 = 4.0;
const HANDLE_W: f32 = 8.0;
const HANDLE_H: f32 = 22.0;
const HANDLE_R: f32 = 3.0;
/// Loom's colours, and the ring round the one picked: a gap of the popover's own colour,
/// then a line of ink.
const CHIP_H: f32 = 20.0;
const CHIP_R: f32 = 5.0;
const CHIP_GAP: f32 = 4.0;
const RING_GAP: f32 = 2.0;
const RING: f32 = 1.5;
/// The row with the colour, its `#rrggbb` and the eyedropper.
const ROW_H: f32 = 30.0;
const SWATCH_R: f32 = 7.0;
const FIELD_R: f32 = 8.0;
const BUTTON: f32 = 28.0;
/// How far from the window's edges the popover keeps.
const MARGIN: f32 = 8.0;

/// Loom's twelve colours, in order, as the thread draws them.
const LOOM: [&str; 12] = [
    "periwinkle",
    "mint",
    "apricot",
    "pink",
    "sky",
    "gold",
    "lavender",
    "grey",
    "coral",
    "moss",
    "teal",
    "plum",
];

/// A colour as hue (degrees, 0 to 360), saturation and value (0 to 1 each), as the shade
/// area and the hue bar show it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsv {
    pub h: f64,
    pub s: f64,
    pub v: f64,
}

/// `#rrggbb` or `#rgb`, with or without its `#`, as its red, green and blue.
pub fn parse(text: &str) -> Option<[u8; 3]> {
    let t = text.trim();
    let t = t.strip_prefix('#').unwrap_or(t);
    if !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let full: String = match t.len() {
        3 => t.chars().flat_map(|c| [c, c]).collect(),
        6 => t.to_string(),
        _ => return None,
    };
    let n = u32::from_str_radix(&full, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// A colour as `#rrggbb`, in small letters.
pub fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// A colour as hue, saturation and value. A grey keeps the hue it `was`, and black its
/// saturation too, so the knob and the handle stay where they were.
pub fn to_hsv(c: [u8; 3], was: Hsv) -> Hsv {
    let [r, g, b] = c.map(|x| f64::from(x) / 255.0);
    let most = r.max(g).max(b);
    let least = r.min(g).min(b);
    let d = most - least;
    let h = if d == 0.0 {
        was.h
    } else if most == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if most == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if most > 0.0 { d / most } else { was.s };
    Hsv { h, s, v: most }
}

/// The colour at hue, saturation and value.
pub fn from_hsv(c: Hsv) -> [u8; 3] {
    let h = c.h.rem_euclid(360.0) / 60.0;
    let (s, v) = (c.s.clamp(0.0, 1.0), c.v.clamp(0.0, 1.0));
    let f = h - h.floor();
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match h.floor() as i32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [r, g, b].map(|x| (x * 255.0).round() as u8)
}

/// Loom's twelve colours as the theme (`dark` or not) draws them.
pub fn loom_colours(dark: bool) -> [[u8; 3]; 12] {
    use crate::tokens::{thread_color_dark as d, thread_color_light as l};
    let all = if dark {
        [
            d::PERIWINKLE,
            d::MINT,
            d::APRICOT,
            d::PINK,
            d::SKY,
            d::GOLD,
            d::LAVENDER,
            d::GREY,
            d::CORAL,
            d::MOSS,
            d::TEAL,
            d::PLUM,
        ]
    } else {
        [
            l::PERIWINKLE,
            l::MINT,
            l::APRICOT,
            l::PINK,
            l::SKY,
            l::GOLD,
            l::LAVENDER,
            l::GREY,
            l::CORAL,
            l::MOSS,
            l::TEAL,
            l::PLUM,
        ]
    };
    all.map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// Where a press at `x`, `y` (0 to 1 across and down) puts a colour: across the shade area,
/// its saturation and value; along the hue bar, its hue.
fn at_place(part: Part, was: Hsv, x: f32, y: f32) -> Hsv {
    let (x, y) = (f64::from(x.clamp(0.0, 1.0)), f64::from(y.clamp(0.0, 1.0)));
    match part {
        Part::Shade => Hsv {
            s: x,
            v: 1.0 - y,
            ..was
        },
        Part::Hue => Hsv {
            h: x * 360.0,
            ..was
        },
    }
}

fn fill(c: [u8; 3]) -> Hsla {
    rgb(u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])).into()
}

/// What the popover's pointer is on while it's held.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Shade,
    Hue,
}

/// A view's colour inputs: the one whose popover is open, and where each swatch is.
#[derive(Default)]
pub(super) struct Colours {
    open: Option<Pop>,
    /// Where each colour input's swatch is on the screen, as it was drawn last.
    wells: HashMap<String, Rc<Cell<Bounds<Pixels>>>>,
}

/// An open popover.
struct Pop {
    /// The input it's for.
    id: String,
    /// Its colour as the shade area and the hue bar show it, which keeps a grey's hue.
    hsv: Hsv,
    /// What the pointer holds, while it's held.
    drag: Option<Part>,
    /// Its `#rrggbb` field, and its typing heard.
    hex: Entity<InputState>,
    _typed: Subscription,
    /// Its keys: Escape closes it.
    focus: FocusHandle,
    /// Where its shade area and hue bar are on the screen, as they were drawn last.
    area: Rc<Cell<Bounds<Pixels>>>,
    bar: Rc<Cell<Bounds<Pixels>>>,
    /// Whether the eyedropper is picking.
    sampling: bool,
}

/// A line `w` wide round a box, inside its edge.
fn line(d: Div, w: f32, c: Hsla) -> Div {
    let mut d = d;
    let w: AbsoluteLength = px(w).into();
    let b = &mut d.style().border_widths;
    (b.top, b.right, b.bottom, b.left) = (Some(w), Some(w), Some(w), Some(w));
    d.border_color(c)
}

/// The ring round a picked colour, `r` its corners: `RING_GAP` of the popover's colour,
/// then `RING` of ink.
fn ring(p: Palette, r: f32, s: f32) -> Div {
    let out = -(RING_GAP + RING) * s;
    line(div(), RING * s, p.ink)
        .absolute()
        .top(px(out))
        .left(px(out))
        .right(px(out))
        .bottom(px(out))
        .rounded(px(r + (RING_GAP + RING) * s))
}

/// Notes where its box is, each time it's drawn.
fn measured(at: &Rc<Cell<Bounds<Pixels>>>) -> Canvas<()> {
    let at = at.clone();
    canvas(move |b, _, _| at.set(b), |_, _, _, _| {})
}

impl Draw {
    /// The colour input: a swatch of it, which opens its popover.
    #[inline(never)]
    pub(super) fn colour_input(
        &self,
        n: &Node,
        l: Box<Look>,
        tree: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (p, s) = (self.t.p, self.scale);
        self.hears(n, "color", cx);
        let open = self
            .ui
            .read(cx)
            .colours
            .open
            .as_ref()
            .is_some_and(|o| o.id == n.id);
        // While it's open the person is in it, and what the tree says waits.
        self.follow(&n.id, tree, open, cx);
        let now = self.value_of(&n.id, Value::String(tree.to_string()), cx);
        let now = now.as_str().and_then(parse);
        let at = self.ui.update(cx, |u, _| {
            u.colours.wells.entry(n.id.clone()).or_default().clone()
        });
        let (ui, id) = (self.ui.clone(), n.id.clone());
        let well = div()
            .id(ElementId::Name(
                format!("{}-{}-colour", self.key, n.id).into(),
            ))
            .relative()
            .flex_none()
            .size(px(WELL * s))
            .rounded(px(WELL_R * s))
            .when_some(now, |d, c| d.bg(fill(c)))
            .child(measured(&at).absolute().inset_0())
            .map(|d| {
                if open {
                    d.child(ring(p, WELL_R * s, s))
                } else {
                    d.border_1().border_color(p.line_strong)
                }
            })
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                Draw::open_colour(&ui, &id, now, window, cx);
            });
        let well = if open {
            well.child(self.colour_pop(&n.id, at.get(), now, window, cx))
        } else {
            well
        };
        let d = self.start(&l).flex().items_center().child(well);
        self.done(d, n, l)
    }

    /// Opens the popover of colour input `id`, at its colour `now`.
    fn open_colour(
        ui: &Entity<Ui>,
        id: &str,
        now: Option<[u8; 3]>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let start = now.unwrap_or([0, 0, 0]);
        let field = cx.new(|cx| InputState::new(window, cx).default_value(hex(start)));
        let (weak, key) = (ui.downgrade(), id.to_string());
        let typed = cx.subscribe(&field, move |state, e: &InputEvent, cx| {
            Draw::colour_typed(&weak, &key, &state, e, cx)
        });
        let focus = cx.focus_handle();
        let pop = Pop {
            id: id.to_string(),
            hsv: to_hsv(
                start,
                Hsv {
                    h: 0.0,
                    s: 0.0,
                    v: 0.0,
                },
            ),
            drag: None,
            hex: field,
            _typed: typed,
            focus: focus.clone(),
            area: Rc::default(),
            bar: Rc::default(),
            sampling: false,
        };
        ui.update(cx, |u, cx| {
            u.colours.open = Some(pop);
            cx.notify();
        });
        window.focus(&focus, cx);
    }

    fn close_colour(ui: &Entity<Ui>, cx: &mut App) {
        ui.update(cx, |u, cx| {
            if u.colours.open.take().is_some() {
                cx.notify();
            }
        });
    }

    /// Colour input `id` locked, as an answered view has it: its popover goes.
    pub(super) fn colour_locked(&self, id: &str, cx: &mut App) {
        self.ui.update(cx, |u, _| {
            if u.colours.open.as_ref().is_some_and(|o| o.id == id) {
                u.colours.open = None;
            }
        });
    }

    /// Input `id` at colour `c`, from the popover: shown at once, and its logic told,
    /// paced to a frame. `hsv` is where the knob and the handle go, when they were
    /// dragged there; otherwise it's worked out from `c`.
    fn set_colour(ui: &Entity<Ui>, id: &str, c: [u8; 3], hsv: Option<Hsv>, cx: &mut App) {
        let words = hex(c);
        let (changed, heard) = ui.update(cx, |u, _| {
            if let Some(o) = u.colours.open.as_mut().filter(|o| o.id == id) {
                o.hsv = hsv.unwrap_or_else(|| to_hsv(c, o.hsv));
            }
            let was = u
                .values
                .get(id)
                .and_then(Value::as_str)
                .or(u.seen.get(id).map(String::as_str))
                .and_then(parse);
            let heard = u.handlers.contains_key(id) || u.keeps.contains_key(id);
            (was != Some(c), heard)
        });
        Draw::set_value(ui, id, Value::String(words.clone()), cx);
        if changed && heard {
            Draw::paced(ui, id, Value::String(words), FRAME, cx);
        }
    }

    /// The popover's `#rrggbb` typed: a whole one is taken as it's typed, and a `#rgb`
    /// on Return, which closes it. `#e89` on the way to `#e893c9` isn't a colour picked.
    fn colour_typed(
        ui: &WeakEntity<Ui>,
        id: &str,
        state: &Entity<InputState>,
        e: &InputEvent,
        cx: &mut App,
    ) {
        let Some(ui) = ui.upgrade() else {
            return;
        };
        let typed = state.read(cx).value().to_string();
        let whole = typed.trim().trim_start_matches('#').len() == 6;
        let done = matches!(e, InputEvent::PressEnter { .. });
        if !matches!(e, InputEvent::Change) && !done {
            return;
        }
        if let Some(c) = parse(&typed).filter(|_| whole || done) {
            let now = ui
                .read(cx)
                .values
                .get(id)
                .and_then(Value::as_str)
                .and_then(parse);
            if now != Some(c) {
                Draw::set_colour(&ui, id, c, None, cx);
            }
        }
        if done {
            Draw::close_colour(&ui, cx);
        }
    }

    /// The pointer at `at` on the part it holds: the colour there.
    fn drag_colour(ui: &Entity<Ui>, id: &str, part: Part, at: Point<Pixels>, cx: &mut App) {
        let Some((was, b)) = ui.read(cx).colours.open.as_ref().map(|o| {
            let b = match part {
                Part::Shade => o.area.get(),
                Part::Hue => o.bar.get(),
            };
            (o.hsv, b)
        }) else {
            return;
        };
        let x = (at.x.f() - b.origin.x.f()) / b.size.width.f().max(1.0);
        let y = (at.y.f() - b.origin.y.f()) / b.size.height.f().max(1.0);
        let hsv = at_place(part, was, x, y);
        Draw::set_colour(ui, id, from_hsv(hsv), Some(hsv), cx);
    }

    /// The popover over colour input `id`, whose swatch is at `well`, its colour `now`.
    #[inline(never)]
    fn colour_pop(
        &self,
        id: &str,
        well: Bounds<Pixels>,
        now: Option<[u8; 3]>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let (p, s) = (self.t.p, self.scale);
        let Some((hsv, drag, field, focus, area, bar, sampling)) =
            self.ui.read(cx).colours.open.as_ref().map(|o| {
                (
                    o.hsv,
                    o.drag,
                    o.hex.clone(),
                    o.focus.clone(),
                    o.area.clone(),
                    o.bar.clone(),
                    o.sampling,
                )
            })
        else {
            return div().into_any_element();
        };
        // Its field shows the colour, unless the person is typing in it.
        let words = now.map(hex).unwrap_or_default();
        if !field.focus_handle(cx).is_focused(window) && field.read(cx).value() != words {
            field.update(cx, |f, cx| f.set_value(words.clone(), window, cx));
        }
        let shown = now.unwrap_or_else(|| from_hsv(hsv));

        // Above the swatch, its caret on the swatch's middle, as the window lets it; under
        // it where there's no room above.
        let half = crate::tokens::layout::CARET * FRAC_1_SQRT_2;
        let view = window.viewport_size();
        let at = crate::model::pop_under(
            (well.left().as_f32(), well.right().as_f32()),
            view.width.as_f32(),
            POP_W * s,
            MARGIN,
            POP_R * s + half,
        );
        let tall = pop_height(s);
        let above = well.top().as_f32() - LIFT * s - tall
            >= crate::tokens::layout::TITLEBAR + MARGIN
            || well.bottom().as_f32() + LIFT * s + tall > view.height.as_f32() - MARGIN;
        // How wide the shade area and the hue bar are, inside its padding and line.
        let inner = at.width - 2.0 * PAD * s - 2.0;

        // While the pointer holds the shade area or the hue bar, it moves it from anywhere.
        let follower = {
            let (ui, id) = (self.ui.clone(), id.to_string());
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    let Some(part) = drag else {
                        return;
                    };
                    let (moved, up) = (ui.clone(), ui.clone());
                    let key = id.clone();
                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        if e.dragging() {
                            Draw::drag_colour(&moved, &key, part, e.position, cx);
                        } else {
                            Draw::let_colour_go(&moved, cx);
                        }
                    });
                    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            Draw::let_colour_go(&up, cx);
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        };
        let press = |part: Part| {
            let (ui, id, focus) = (self.ui.clone(), id.to_string(), focus.clone());
            move |e: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                window.focus(&focus, cx);
                ui.update(cx, |u, _| {
                    if let Some(o) = u.colours.open.as_mut() {
                        o.drag = Some(part);
                    }
                });
                Draw::drag_colour(&ui, &id, part, e.position, cx);
            }
        };

        // The shade area: white to the hue across, black up from the bottom.
        let hue = fill(from_hsv(Hsv {
            s: 1.0,
            v: 1.0,
            ..hsv
        }));
        let (kx, ky) = (hsv.s as f32 * inner, (1.0 - hsv.v as f32) * SHADE_H * s);
        let knob = line(div(), KNOB_LINE * s, white())
            .absolute()
            .left(px(kx - KNOB * s / 2.0))
            .top(px(ky - KNOB * s / 2.0))
            .size(px(KNOB * s))
            .rounded(px(KNOB_R * s))
            .bg(fill(shown))
            .shadow(vec![
                BoxShadow {
                    color: black().opacity(0.35),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(1.0),
                    inset: false,
                },
                BoxShadow {
                    color: black().opacity(0.4),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(4.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]);
        let shade = div()
            .id(ElementId::Name(format!("{}-{id}-shade", self.key).into()))
            .relative()
            .w_full()
            .h(px(SHADE_H * s))
            .rounded(px(SHADE_R * s))
            .bg(linear_gradient(
                90.0,
                linear_color_stop(white(), 0.0),
                linear_color_stop(hue, 1.0),
            ))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(SHADE_R * s))
                    .bg(linear_gradient(
                        0.0,
                        linear_color_stop(black(), 0.0),
                        linear_color_stop(transparent_black(), 1.0),
                    )),
            )
            .child(measured(&area).absolute().inset_0())
            .child(knob)
            .on_mouse_down(MouseButton::Left, press(Part::Shade));

        // The hue bar: the six hues' gradients side by side, its handle upright on it.
        let hues: Vec<Hsla> = (0..=6)
            .map(|k| {
                fill(from_hsv(Hsv {
                    h: f64::from(k) * 60.0,
                    s: 1.0,
                    v: 1.0,
                }))
            })
            .collect();
        let mut strip = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px((HANDLE_H - BAR_H) / 2.0 * s))
            .h(px(BAR_H * s))
            .flex()
            .flex_row()
            .child(measured(&bar).absolute().inset_0());
        for k in 0..6 {
            let part = div().flex_1().h_full().bg(linear_gradient(
                90.0,
                linear_color_stop(hues[k], 0.0),
                linear_color_stop(hues[k + 1], 1.0),
            ));
            strip = strip.child(match k {
                0 => part.rounded_l(px(BAR_R * s)),
                5 => part.rounded_r(px(BAR_R * s)),
                _ => part,
            });
        }
        let hx = (hsv.h as f32 / 360.0).clamp(0.0, 1.0) * inner;
        let handle = div()
            .absolute()
            .left(px(hx - HANDLE_W * s / 2.0))
            .top_0()
            .w(px(HANDLE_W * s))
            .h(px(HANDLE_H * s))
            .rounded(px(HANDLE_R * s))
            .bg(white())
            .shadow(vec![
                BoxShadow {
                    color: black().opacity(0.22),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(1.0),
                    inset: false,
                },
                BoxShadow {
                    color: black().opacity(0.3),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(3.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]);
        // As tall as its handle, so the handle is easy to take, the gaps round it kept.
        let hue_row = div()
            .id(ElementId::Name(format!("{}-{id}-hue", self.key).into()))
            .relative()
            .w_full()
            .h(px(HANDLE_H * s))
            .my(px(-(HANDLE_H - BAR_H) / 2.0 * s))
            .child(strip)
            .child(handle)
            .on_mouse_down(MouseButton::Left, press(Part::Hue));

        // Loom's twelve, the one it is ringed.
        let mut chips = div().flex().flex_row().gap(px(CHIP_GAP * s));
        for (k, c) in loom_colours(p.dark).into_iter().enumerate() {
            let (ui, id, focus) = (self.ui.clone(), id.to_string(), focus.clone());
            chips = chips.child(
                div()
                    .id(ElementId::Name(
                        format!("{}-{id}-{}", self.key, LOOM[k]).into(),
                    ))
                    .relative()
                    .flex_1()
                    .h(px(CHIP_H * s))
                    .rounded(px(CHIP_R * s))
                    .bg(fill(c))
                    .cursor_pointer()
                    .when(now == Some(c), |d| d.child(ring(p, CHIP_R * s, s)))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        // Out of the field, so it shows the colour.
                        window.focus(&focus, cx);
                        Draw::set_colour(&ui, &id, c, None, cx);
                    }),
            );
        }

        // The colour, its #rrggbb and the eyedropper.
        let field_box = div()
            .flex_1()
            .min_w_0()
            .h(px(ROW_H * s))
            .flex()
            .items_center()
            // With the field's own, 10 in from its edge.
            .px(px(2.0 * s))
            .rounded(px(FIELD_R * s))
            .border_1()
            .border_color(p.line_strong)
            .bg(p.bg)
            .font_family(crate::prefs::mono_font())
            .text_size(px(13.0 * s))
            .child(
                Input::new(&field)
                    .appearance(false)
                    .with_size(gpui_kit::component::Size::Small),
            );
        let dropper = crate::eyedropper::can().then(|| {
            let (ui, id, focus) = (self.ui.clone(), id.to_string(), focus.clone());
            div()
                .id(ElementId::Name(format!("{}-{id}-dropper", self.key).into()))
                .flex_none()
                .size(px(BUTTON * s))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0 * s))
                .text_color(if sampling { p.ink } else { p.ink_2 })
                .when(sampling, |d| d.bg(p.active))
                .when(!sampling, |d| d.hover(|d| d.bg(p.hover)))
                .cursor_pointer()
                .child(Icon::new(gpui_kit::assets::IconName::Pipette).small())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    window.focus(&focus, cx);
                    Draw::sample_colour(&ui, &id, p.dark, cx)
                })
        });
        let row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0 * s))
            .child(
                div()
                    .flex_none()
                    .size(px(ROW_H * s))
                    .rounded(px(SWATCH_R * s))
                    .bg(fill(shown)),
            )
            .child(field_box)
            .children(dropper);

        let ui = self.ui.clone();
        let closer = self.ui.clone();
        let pop = div()
            .id(ElementId::Name(format!("{}-{id}-pop", self.key).into()))
            .occlude()
            .relative()
            .p(px(PAD * s))
            .flex()
            .flex_col()
            .gap(px(GAP * s))
            .rounded(px(POP_R * s))
            .border_1()
            .border_color(p.line_strong)
            .bg(p.raised)
            .shadow_lg()
            .text_color(p.ink)
            .track_focus(&focus)
            .on_key_down(move |e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    Draw::close_colour(&closer, cx);
                }
            })
            // It owns the pointer: a press anywhere else only closes it.
            .on_mouse_down_out(move |_, _, cx| {
                cx.stop_propagation();
                Draw::close_colour(&ui, cx);
            })
            .child(follower)
            .child(shade)
            .child(hue_row)
            .child(chips)
            .child(row);

        let (anchor, y) = if above {
            (Anchor::BottomLeft, well.top().as_f32() - LIFT * s)
        } else {
            (Anchor::TopLeft, well.bottom().as_f32() + LIFT * s)
        };
        deferred(
            anchored()
                .anchor(anchor)
                .position(point(px(at.left), px(y)))
                .child(pop.w(px(at.width)).child(caret(p, at.nub, above))),
        )
        .with_priority(1)
        .into_any_element()
    }

    fn let_colour_go(ui: &Entity<Ui>, cx: &mut App) {
        ui.update(cx, |u, cx| {
            if let Some(o) = u.colours.open.as_mut().filter(|o| o.drag.is_some()) {
                o.drag = None;
                cx.notify();
            }
        });
    }

    /// The eyedropper pressed: the colour the person picks from the screen, unless they
    /// let it be.
    fn sample_colour(ui: &Entity<Ui>, id: &str, dark: bool, cx: &mut App) {
        let Some(picked) = crate::eyedropper::pick(dark) else {
            return;
        };
        ui.update(cx, |u, cx| {
            if let Some(o) = u.colours.open.as_mut().filter(|o| o.id == id) {
                o.sampling = true;
                cx.notify();
            }
        });
        let (weak, id) = (ui.downgrade(), id.to_string());
        cx.spawn(async move |cx| {
            let got = picked.recv().await.ok().flatten();
            cx.update(|cx| {
                let Some(ui) = weak.upgrade() else {
                    return;
                };
                // Taken only while its popover is still open.
                let open = ui.update(cx, |u, cx| {
                    let o = u.colours.open.as_mut().filter(|o| o.id == id)?;
                    o.sampling = false;
                    cx.notify();
                    Some(())
                });
                if let Some(c) = got.filter(|_| open.is_some()) {
                    Draw::set_colour(&ui, &id, c, None, cx);
                }
            });
        })
        .detach();
    }
}

/// How tall the popover is, its line included.
fn pop_height(s: f32) -> f32 {
    2.0 * PAD * s + (SHADE_H + BAR_H + CHIP_H + ROW_H + 3.0 * GAP) * s + 2.0
}

/// The popover's caret, `at` from its left: half a square `layout::CARET` across turned
/// 45°, under its bottom edge pointing down at the swatch (or over its top, pointing up),
/// in its fill and over its line there, the line down its two outer sides, its tip a
/// little rounded.
fn caret(p: Palette, at: f32, down: bool) -> impl IntoElement {
    let half = crate::tokens::layout::CARET * FRAC_1_SQRT_2;
    // A pixel's room round it, for the line's edges.
    let room = 1.0;
    let toward = if down { 1.0 } else { -1.0 };
    let el = canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let x = b.origin.x + px(half + room);
            // Down the middle of the popover's line, where the caret's sides meet it.
            let edge = if down {
                b.origin.y + px(2.0 * room - 0.5)
            } else {
                b.origin.y + px(half + room + 0.5)
            };
            let tip = edge + px(toward * half);
            // The tip, rounded from this far along each side.
            let round = 2.5 * FRAC_1_SQRT_2;
            let sides = |b: &mut PathBuilder| {
                b.move_to(point(x - px(half), edge));
                b.line_to(point(x - px(round), tip - px(toward * round)));
                b.curve_to(
                    point(x + px(round), tip - px(toward * round)),
                    point(x, tip),
                );
                b.line_to(point(x + px(half), edge));
            };
            // Back past the popover's line, into its fill, so none of the line shows through.
            let mut body = PathBuilder::fill();
            sides(&mut body);
            body.line_to(point(x + px(half), edge - px(toward * 1.5)));
            body.line_to(point(x - px(half), edge - px(toward * 1.5)));
            body.close();
            if let Ok(path) = body.build() {
                window.paint_path(path, p.raised);
            }
            let mut edge_line = PathBuilder::stroke(px(1.0));
            sides(&mut edge_line);
            if let Ok(path) = edge_line.build() {
                window.paint_path(path, p.line_strong);
            }
        },
    )
    .absolute()
    .left(px(at - half - room))
    .w(px(2.0 * (half + room)))
    .h(px(half + 3.0 * room));
    if down {
        el.bottom(px(-half - room))
    } else {
        el.top(px(-half - room))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        at_place, from_hsv, hex, loom_colours, parse, pop_height, to_hsv, Hsv, Part, LOOM,
    };

    const NONE: Hsv = Hsv {
        h: 0.0,
        s: 0.0,
        v: 0.0,
    };

    #[test]
    fn colours_are_read_as_six_or_three_figures_with_or_without_their_hash() {
        assert_eq!(parse("#e893c9"), Some([0xe8, 0x93, 0xc9]));
        assert_eq!(parse("E893C9"), Some([0xe8, 0x93, 0xc9]));
        assert_eq!(parse(" #fa0 "), Some([0xff, 0xaa, 0x00]));
        for bad in ["", "#", "#e893c", "#e893c9f", "#gg0000", "red", "#e893c9 x"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(hex([0xe8, 0x93, 0xc9]), "#e893c9");
        assert_eq!(hex([0, 0, 0]), "#000000");
    }

    #[test]
    fn every_colour_comes_back_the_same_through_hue_saturation_and_value() {
        for r in (0..=255u8).step_by(3) {
            for g in (0..=255u8).step_by(5) {
                for b in (0..=255u8).step_by(7) {
                    let c = [r, g, b];
                    assert_eq!(from_hsv(to_hsv(c, NONE)), c, "{}", hex(c));
                }
            }
        }
        for c in loom_colours(true).into_iter().chain(loom_colours(false)) {
            assert_eq!(from_hsv(to_hsv(c, NONE)), c, "{}", hex(c));
        }
    }

    #[test]
    fn the_primaries_have_their_hues() {
        let h = |c| to_hsv(c, NONE).h;
        assert_eq!(h([255, 0, 0]), 0.0);
        assert_eq!(h([255, 255, 0]), 60.0);
        assert_eq!(h([0, 255, 0]), 120.0);
        assert_eq!(h([0, 255, 255]), 180.0);
        assert_eq!(h([0, 0, 255]), 240.0);
        assert_eq!(h([255, 0, 255]), 300.0);
        // The bar's far end is red again.
        let end = Hsv {
            h: 360.0,
            s: 1.0,
            v: 1.0,
        };
        assert_eq!(from_hsv(end), [255, 0, 0]);
    }

    #[test]
    fn a_grey_keeps_the_hue_it_had_and_black_its_saturation_too() {
        let pink = to_hsv([0xe8, 0x93, 0xc9], NONE);
        let grey = to_hsv([0x80, 0x80, 0x80], pink);
        assert_eq!((grey.h, grey.s), (pink.h, 0.0));
        let black = to_hsv([0, 0, 0], pink);
        assert_eq!((black.h, black.s, black.v), (pink.h, pink.s, 0.0));
    }

    #[test]
    fn the_shade_area_sets_saturation_and_value_and_the_bar_the_hue() {
        let was = Hsv {
            h: 322.0,
            s: 0.5,
            v: 0.5,
        };
        // Top right is the hue itself; bottom left black; top left white.
        let at = |x, y| from_hsv(at_place(Part::Shade, was, x, y));
        let pure = Hsv {
            s: 1.0,
            v: 1.0,
            ..was
        };
        assert_eq!(at(1.0, 0.0), from_hsv(pure));
        assert_eq!(at(0.0, 1.0), [0, 0, 0]);
        assert_eq!(at(0.0, 0.0), [255, 255, 255]);
        // Past its edges, the edge.
        assert_eq!(at(-0.4, -3.0), [255, 255, 255]);
        let hue = at_place(Part::Hue, was, 0.5, 9.0);
        assert_eq!((hue.h, hue.s, hue.v), (180.0, 0.5, 0.5));
        assert_eq!(at_place(Part::Hue, was, 2.0, 0.0).h, 360.0);
    }

    #[test]
    fn loom_has_twelve_colours_in_each_theme_as_its_tokens_say() {
        assert_eq!(loom_colours(true)[3], [0xe8, 0x93, 0xc9]);
        assert_eq!(loom_colours(false)[3], [0xcf, 0x4f, 0x9d]);
        assert_eq!(LOOM[3], "pink");
    }

    #[test]
    fn the_popover_is_as_tall_as_its_rows_and_gaps() {
        // 12 + 150 + 12 + 14 + 12 + 20 + 12 + 30 + 12, and its line.
        assert_eq!(pop_height(1.0), 276.0);
    }
}
