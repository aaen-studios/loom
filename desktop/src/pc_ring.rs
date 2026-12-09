//! The ring on this PC's screen while an agent has its mouse and keys (LOO-858,
//! docs/accounts.md, "The mouse and keys"): a ring in the agent's colour round the one
//! app's window it may use, or round the whole screen when it has all of the PC, and a
//! label hanging inside the ring's top edge with the agent's name and Stop, grey with
//! Resume while the person is using it themselves. The core says what it shows
//! (`core.control`); this only draws it, where the system says the window is.
//!
//! On Wayland it's one layer over every window, as big as the screen, that takes the
//! pointer only on its label. Elsewhere it's four thin windows for the ring's edges,
//! which a click a few pixels wide can't miss much of, and one for the label, each
//! always on top, made again when the window the ring is round moves.

use super::*;
use crate::model::pc_control::{PcControl, Ring};

/// How thick the ring is, and how tall its label, in the app's pixels.
const EDGE: f32 = 3.0;
const LABEL_H: f32 = 28.0;

#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// The whole screen, on Wayland: the ring and the label in one layer.
    Whole,
    Edge,
    Label,
}

struct RingView {
    ring: Ring,
    name: String,
    tint: Hsla,
    /// The ring, in the window's pixels (`Whole`); the label's size is its own.
    rect: Bounds<Pixels>,
    part: Part,
    to: std::sync::mpsc::Sender<Value>,
    input_set: bool,
}

/// The label's width for a name: room for it, and for Resume while paused, and Stop.
fn label_w(name: &str, paused: bool) -> f32 {
    let words = PcControl::label_words(
        name,
        &Ring {
            paused,
            ..Ring::default()
        },
    );
    40.0 + words.chars().count() as f32 * 7.6 + if paused { 74.0 } else { 0.0 } + 52.0
}

impl RingView {
    fn send(&self, f: Value) {
        let _ = self.to.send(f);
        crate::wake::wake();
    }

    fn label(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let ink = rgb(0x0b0b0c);
        let fill = if self.ring.paused {
            rgb(0x86868f).into()
        } else {
            self.tint
        };
        let pill = |id: &'static str, words: &'static str, hot: bool| {
            div()
                .id(id)
                .h(px(20.0))
                .px(px(9.0))
                .flex()
                .items_center()
                .rounded_full()
                .cursor_pointer()
                .font_weight(FontWeight::MEDIUM)
                .when(hot, |d| d.bg(ink).text_color(rgb(0xededee)))
                .when(!hot, |d| {
                    d.border_1().border_color(hsla(0.0, 0.0, 0.0, 0.35))
                })
                .child(words)
        };
        div()
            .id("ring-label")
            .h(px(LABEL_H))
            .w(px(label_w(&self.name, self.ring.paused)))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .pb(px(2.0))
            .rounded_b(px(10.0))
            .bg(fill)
            .text_color(ink)
            .text_size(px(12.5))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().w(px(16.0)).h(px(2.0)).rounded_full().bg(ink))
            .child(PcControl::label_words(&self.name, &self.ring))
            .when(self.ring.paused, |d| {
                d.child(pill("ring-resume", "Resume", true).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, _| this.send(PcControl::resume())),
                ))
            })
            .child(pill("ring-stop", "Stop", false).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.send(PcControl::stop_here())),
            ))
    }
}

impl Render for RingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tint = if self.ring.paused {
            rgb(0x86868f).into()
        } else {
            self.tint
        };
        match self.part {
            Part::Edge => div().size_full().bg(tint).into_any_element(),
            Part::Label => self.label(cx).into_any_element(),
            Part::Whole => {
                let r = self.rect;
                let w = label_w(&self.name, self.ring.paused);
                let left = r.origin.x + r.size.width / 2.0 - px(w / 2.0);
                // Only the label takes the pointer; everything else goes to what's under it.
                #[cfg(target_os = "linux")]
                if !self.input_set {
                    window.set_input_region(Some(&[Bounds::new(
                        point(left, r.origin.y),
                        size(px(w), px(LABEL_H)),
                    )]));
                    self.input_set = true;
                }
                #[cfg(not(target_os = "linux"))]
                let _ = (&window, &mut self.input_set);
                div()
                    .size_full()
                    .relative()
                    .child(
                        div()
                            .absolute()
                            .left(r.origin.x)
                            .top(r.origin.y)
                            .w(r.size.width)
                            .h(r.size.height)
                            .border(px(EDGE))
                            .border_color(tint)
                            .rounded(px(8.0)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(left)
                            .top(r.origin.y)
                            .child(self.label(cx)),
                    )
                    .into_any_element()
            }
        }
    }
}

/// What the ring was last drawn as, and its windows.
#[derive(Default)]
pub(crate) struct RingWindows {
    shown: Option<(Ring, (i32, i32, i32, i32))>,
    windows: Vec<AnyWindowHandle>,
    following: bool,
}

impl Loom {
    /// The core said what the ring shows, or that it's gone: drawn again where the
    /// window it's round is, and the person's own presses heard while it's there.
    pub(crate) fn ring_changed(&mut self, cx: &mut Context<Self>) {
        let ring = self.model.pc.ring.clone();
        crate::pc_control::hear_person(ring.is_some(), self.device_tx.clone());
        let Some(ring) = ring else {
            self.ring_close(cx);
            self.rings.shown = None;
            return;
        };
        let Some((sw, sh, scale)) = crate::pc_control::screen() else {
            return;
        };
        let whole = (0, 0, sw as i32, sh as i32);
        let rect = if ring.all || ring.window.is_empty() {
            whole
        } else {
            crate::pc_control::rect_of(&ring.window).unwrap_or(whole)
        };
        if self.rings.shown.as_ref() == Some(&(ring.clone(), rect)) {
            return;
        }
        self.ring_close(cx);
        self.rings.shown = Some((ring.clone(), rect));
        let name = self
            .model
            .agents
            .iter()
            .find(|a| a.id == ring.agent)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| "An agent".into());
        let color = self
            .model
            .agents
            .iter()
            .find(|a| a.id == ring.agent)
            .map(|a| a.color.clone())
            .unwrap_or_default();
        let tint = thread::color(&color, true);
        // The screen's pixels in the app's.
        let s = if scale > 0.0 { scale } else { 1.0 };
        let b = |x: i32, y: i32, w: i32, h: i32| {
            Bounds::new(
                point(px(x as f32 / s), px(y as f32 / s)),
                size(px((w as f32 / s).max(1.0)), px((h as f32 / s).max(1.0))),
            )
        };
        let (x, y, w, h) = rect;
        let ring_rect = b(x, y, w, h);
        let to = self.device_tx.clone();
        let view = |part: Part, rect: Bounds<Pixels>| RingView {
            ring: ring.clone(),
            name: name.clone(),
            tint,
            rect,
            part,
            to: to.clone(),
            input_set: false,
        };
        let mut parts: Vec<(Part, Bounds<Pixels>, WindowKind)> = Vec::new();
        #[cfg(target_os = "linux")]
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            use layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
            let layer = LayerShellOptions {
                namespace: "loom-ring".into(),
                layer: Layer::Overlay,
                anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
                exclusive_zone: Some(px(-1.0)),
                keyboard_interactivity: KeyboardInteractivity::None,
                ..Default::default()
            };
            parts.push((Part::Whole, ring_rect, WindowKind::LayerShell(layer)));
        }
        if parts.is_empty() {
            let e = (EDGE * s).ceil() as i32;
            let lw = (label_w(&name, ring.paused) * s) as i32;
            for (ex, ey, ew, eh) in [
                (x, y, w, e),
                (x, y + h - e, w, e),
                (x, y, e, h),
                (x + w - e, y, e, h),
            ] {
                parts.push((Part::Edge, b(ex, ey, ew, eh), WindowKind::PopUp));
            }
            parts.push((
                Part::Label,
                b(x + w / 2 - lw / 2, y, lw, (LABEL_H * s) as i32),
                WindowKind::PopUp,
            ));
        }
        for (part, bounds, kind) in parts {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(if part == Part::Whole {
                    Bounds::new(
                        point(px(0.0), px(0.0)),
                        size(px(sw as f32 / s), px(sh as f32 / s)),
                    )
                } else {
                    bounds
                })),
                titlebar: None,
                focus: false,
                show: true,
                kind,
                is_movable: false,
                window_background: WindowBackgroundAppearance::Transparent,
                app_id: Some("loom-ring".into()),
                ..Default::default()
            };
            let v = view(part, bounds);
            match cx.open_window(options, |_, cx| cx.new(|_| v)) {
                Ok(handle) => {
                    let _ = handle.update(cx, |_, window, _| {
                        crate::shell::keep_out_of_pictures(window)
                    });
                    self.rings.windows.push(handle.into());
                }
                Err(e) => eprintln!("loom: the ring for the mouse and keys didn't open: {e}"),
            }
        }
        // It follows the window as it moves, until it's gone.
        if !self.rings.following {
            self.rings.following = true;
            cx.spawn(async move |this, cx| loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(500))
                    .await;
                let going = this
                    .update(cx, |loom, cx| {
                        if loom.model.pc.ring.is_none() {
                            loom.rings.following = false;
                            return false;
                        }
                        loom.ring_changed(cx);
                        true
                    })
                    .unwrap_or(false);
                if !going {
                    break;
                }
            })
            .detach();
        }
    }

    fn ring_close(&mut self, cx: &mut Context<Self>) {
        for w in self.rings.windows.drain(..) {
            let _ = w.update(cx, |_, window, _| window.remove_window());
        }
    }
}
