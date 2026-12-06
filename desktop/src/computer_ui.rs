//! An agent's computer on screen (docs/computers.md, "Agent computers", "Watching and taking
//! over"): the panel beside the chat, its screen first, with the Browser and Computer
//! tabs over it; the small window over the chat's bottom right while the agent uses it;
//! full screen; taking control and giving it back, and the person's mouse and keys on
//! it; the Computer switch in the agent's settings; and the line over the composer that
//! says, once, that the agents have computers now. What's watched and sent is
//! `model/computer.rs`'s.

use super::*;
use crate::model::computer::{SCREEN_H, SCREEN_W};

/// The small window's width, and how tall it is with its head.
pub(super) const MINI_W: f32 = 230.0;
const MINI_SCREEN_H: f32 = MINI_W * SCREEN_H / SCREEN_W;
pub(super) const MINI_TOTAL_H: f32 = control::CHIP + MINI_SCREEN_H;
/// How far the pointer moves with a button held before it's a drag, not a click.
const DRAG_FROM: f32 = 4.0;
/// A wheel's notch, in pixels as a browser gives them, which the instance turns into
/// one of the computer's.
const NOTCH: f32 = 100.0;

#[derive(Default)]
pub(super) struct ComputerView {
    /// Whether the panel beside the chat has it, whether it's in front of the browser
    /// there when both are open, and whether it's full screen.
    pub docked: bool,
    pub front: bool,
    pub big: bool,
    /// Whether the head's ⋯ menu is open.
    pub menu: bool,
    /// The screen's newest picture, decoded, and the frame it's from; pictures drawn
    /// before, let go of at the next render.
    image: Option<(u64, Arc<RenderImage>)>,
    old: Vec<Arc<RenderImage>>,
    decoding: bool,
    tried: u64,
    /// As video (LOO-805): its decoder, and the access units waiting for it.
    video: crate::screen_video::ScreenVideo,
    units: Vec<Vec<u8>>,
    /// Where the screen is drawn, and how tall the panel is, as last drawn.
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    panel_h: Rc<Cell<f32>>,
    /// A button held on the screen.
    press: Option<Press>,
    /// The pointer's newest place to send, and whether a send waits on its timer.
    moving: (Option<(i32, i32)>, bool),
    /// The wheel's pixels, across and down, not yet a notch.
    wheel: (f32, f32),
    /// The tip under ⋯ after Copy from computer, and when it came.
    copied: Option<(&'static str, Instant)>,
}

/// How long the tip under ⋯ shows after Copy from computer.
const COPIED_SHOWN: Duration = Duration::from_millis(1500);

/// How long after Ctrl+C (⌘C) on the screen its clipboard is read, for the program
/// there to have put what it copied on it.
const COPY_AFTER: Duration = Duration::from_millis(250);

/// The tip under ⋯ once Copy from computer is done: a tick and `words`.
fn copied_tip(p: Palette, words: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(space::XS))
        .px(px(space::S))
        .py(px(3.0))
        .bg(p.raised)
        .border_1()
        .border_color(p.line_strong)
        .rounded(px(radius::ROW))
        .shadow_sm()
        .text_size(px(size::SMALL))
        .text_color(p.ink)
        .child(Icon::new(Ico::Check).xsmall())
        .child(words)
}

struct Press {
    button: &'static str,
    from: Point<Pixels>,
    at: (i32, i32),
    modifiers: Vec<&'static str>,
    dragging: bool,
}

impl Loom {
    /// Whether the panel beside the chat shows the computer: it's open there, and in
    /// front of the browser when that's open there too.
    pub(super) fn computer_shows(&self) -> bool {
        self.cv.docked
            && self.model.computers.watching.is_some()
            && (self.cv.front || !(self.browser_docked && self.model.watching.is_some()))
    }

    /// Whether `agent` has a computer here, so its browser's head has the tabs.
    pub(super) fn has_computer(&self, agent: &model::Agent) -> bool {
        self.model.computers.here
            && agent.computer
            && self
                .model
                .computers
                .of
                .get(&agent.id)
                .is_none_or(|c| c.available)
    }

    /// Opens `agent`'s computer beside the chat, which wakes it.
    pub(super) fn open_computer(&mut self, agent: String, cx: &mut Context<Self>) {
        if self.side.is_some() {
            self.close_side(cx);
        }
        self.cv.docked = true;
        self.cv.front = true;
        self.cv.big |= std::mem::take(&mut self.browser_big);
        if let Some(f) = self.model.watch_computer(Some(agent), false) {
            self.send(f);
        }
        cx.notify();
    }

    /// Closes the computer's panel: it goes back to its small window while the agent
    /// uses it (`follow_computer`), and is let go of otherwise.
    pub(super) fn close_computer(&mut self, cx: &mut Context<Self>) {
        self.cv.docked = false;
        self.cv.big = false;
        self.cv.menu = false;
        self.cv.press = None;
        let elsewhere = self.model.computers.watching.is_some()
            && self.model.computers.watching != self.model.selected;
        if elsewhere {
            if let Some(f) = self.model.watch_computer(None, true) {
                self.send(f);
            }
        }
        cx.notify();
    }

    /// Keeps the small window right for the agent on screen: following its computer
    /// while it runs and the agent has a turn going, and not otherwise. The panel's
    /// watch is the person's, and stays.
    pub(super) fn follow_computer(&mut self, agent: Option<&model::Agent>) {
        let Some(a) = agent else { return };
        let mine = self.model.computers.watching.as_deref() == Some(a.id.as_str());
        if self.cv.docked && mine {
            return;
        }
        let want = self.model.computers.here
            && a.computer
            && self.model.computer(&a.id).running()
            && self.model.agent_working(&a.id);
        let frame = if want && (!mine || !self.model.computers.follows) {
            self.model.watch_computer(Some(a.id.clone()), true)
        } else if !want && mine {
            self.model.watch_computer(None, true)
        } else {
            None
        };
        if let Some(f) = frame {
            self.send(f);
        }
    }

    /// Whether the small window shows `agent`'s computer.
    pub(super) fn computer_follows(&self, agent: &model::Agent) -> bool {
        !self.cv.docked
            && self.model.computers.follows
            && self.model.computers.watching.as_deref() == Some(agent.id.as_str())
            && self.model.computer(&agent.id).running()
    }

    /// Decodes the screen's newest frame off the UI thread, one at a time.
    pub(super) fn decode_screen(&mut self, cx: &mut Context<Self>) {
        let Some(f) = &self.model.computers.frame else {
            // Nothing watched: a cast after this starts its own decoder, at a key frame.
            self.cv.units.clear();
            self.cv.video = Default::default();
            return;
        };
        if self.model.computers.video {
            self.cv.units.append(&mut self.model.computers.units);
            self.decode_video(cx);
            return;
        }
        if self.cv.decoding || self.cv.tried == f.seq {
            return;
        }
        let (seq, jpeg) = (f.seq, f.jpeg.clone());
        self.cv.decoding = true;
        self.cv.tried = seq;
        let task = cx.background_executor().spawn(async move {
            let bgra = jpeg_pixels(&jpeg)?;
            Some(Arc::new(RenderImage::new(vec![image::Frame::new(bgra)])))
        });
        cx.spawn(async move |this, cx| {
            let render = task.await;
            let _ = this.update(cx, |loom, cx| {
                loom.cv.decoding = false;
                if let Some(render) = render {
                    if let Some((_, old)) = loom.cv.image.replace((seq, render)) {
                        loom.cv.old.push(old);
                    }
                    cx.notify();
                }
                loom.decode_screen(cx);
            });
        })
        .detach();
    }

    /// The screen as video (LOO-805): the access units that came, decoded off the UI
    /// thread in order, a batch at a time, and the newest picture they make drawn. One
    /// that can't be decoded has the window watch again, which starts the cast again at
    /// a key frame.
    fn decode_video(&mut self, cx: &mut Context<Self>) {
        if self.cv.decoding || self.cv.units.is_empty() {
            return;
        }
        let units = std::mem::take(&mut self.cv.units);
        let video = self.cv.video.clone();
        let seq = self.model.computers.frame.as_ref().map_or(0, |f| f.seq);
        self.cv.decoding = true;
        let task = cx.background_executor().spawn(async move {
            video
                .decode(&units)
                .map(|p| p.map(|bgra| Arc::new(RenderImage::new(vec![image::Frame::new(bgra)]))))
        });
        cx.spawn(async move |this, cx| {
            let render = task.await;
            let _ = this.update(cx, |loom, cx| {
                loom.cv.decoding = false;
                match render {
                    Ok(Some(render)) => {
                        if let Some((_, old)) = loom.cv.image.replace((seq, render)) {
                            loom.cv.old.push(old);
                        }
                        cx.notify();
                    }
                    Ok(None) => {}
                    Err(()) => {
                        loom.cv.units.clear();
                        loom.model.computers.watch_again();
                    }
                }
                loom.decode_screen(cx);
            });
        })
        .detach();
    }

    /// Lets go of the pictures drawn before, and of the screen once nothing's watched.
    fn drop_screens(&mut self, window: &mut Window) {
        for old in self.cv.old.drain(..) {
            let _ = window.drop_image(old);
        }
        if self.model.computers.frame.is_none() {
            if let Some((_, old)) = self.cv.image.take() {
                let _ = window.drop_image(old);
            }
        }
    }

    /// The screen is drawn `width` wide: the instance hears it in the display's pixels.
    fn screen_shown(&mut self, width: f32, window: &Window) {
        let w = width * window.scale_factor();
        if let Some(f) = self.model.show_screen_at(w, w * SCREEN_H / SCREEN_W) {
            self.send(f);
        }
    }

    fn send_computer(&mut self, input: Value) {
        for f in self.model.computer_input(input) {
            self.send(f);
        }
    }

    /// Takes control, or gives it back.
    fn hand_computer(&mut self, take: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(f) = self.model.take_computer(take) {
            self.send(f);
        }
        if take {
            if let Some(c) = self
                .model
                .computers
                .watching
                .clone()
                .and_then(|a| self.model.computers.of.get_mut(&a))
            {
                c.person = true;
            }
            window.focus(&self.computer_keys, cx);
        }
        self.cv.press = None;
        cx.notify();
    }

    /// A point on the screen as drawn, in the screen's own pixels: None off it, or
    /// held to its edge with `clamp`.
    fn screen_point(&self, at: Point<Pixels>, clamp: bool) -> Option<(i32, i32)> {
        let b = self.cv.bounds.get()?;
        screen_at(
            (at.x - b.origin.x).as_f32(),
            (at.y - b.origin.y).as_f32(),
            (b.size.width.as_f32(), b.size.height.as_f32()),
            self.model.screen_size(),
            clamp,
        )
    }

    /// Whether the wheel at `at` is on a computer's screen the person has control of,
    /// which takes it as the notches it is, not played out smoothly.
    pub(super) fn wheel_on_computer(&self, at: Point<Pixels>) -> bool {
        let shown = self.computer_shows() || self.cv.big;
        let watched = self.model.computers.watching.as_deref().unwrap_or_default();
        shown && self.model.computer(watched).person && self.screen_point(at, false).is_some()
    }

    /// The pointer moved on the screen: sent at most every 40 ms, the newest place.
    fn queue_move(&mut self, at: (i32, i32), cx: &mut Context<Self>) {
        self.cv.moving.0 = Some(at);
        if self.cv.moving.1 {
            return;
        }
        self.cv.moving.1 = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(40))
                .await;
            let _ = this.update(cx, |loom, _| {
                loom.cv.moving.1 = false;
                loom.flush_move();
            });
        })
        .detach();
    }

    fn flush_move(&mut self) {
        if let Some((x, y)) = self.cv.moving.0.take() {
            self.send_computer(serde_json::json!({"kind": "move", "x": x, "y": y}));
        }
    }

    /// A button let go: a click where it was pressed, or the end of a drag where the
    /// pointer is.
    fn release(&mut self, at: Point<Pixels>) {
        let Some(press) = self.cv.press.take() else {
            return;
        };
        if press.dragging {
            self.flush_move();
            let (x, y) = self.screen_point(at, true).unwrap_or(press.at);
            let mut up = serde_json::json!({"kind": "up", "x": x, "y": y, "button": press.button});
            if !press.modifiers.is_empty() {
                up["modifiers"] = press.modifiers.into();
            }
            self.send_computer(up);
        } else {
            let (x, y) = press.at;
            let mut click = serde_json::json!({"kind": "click", "x": x, "y": y, "button": press.button, "count": 1});
            if !press.modifiers.is_empty() {
                click["modifiers"] = press.modifiers.into();
            }
            self.send_computer(click);
        }
    }

    /// The person's key, on the screen they have control of: a named key with what's
    /// held, the text it types, or what's on the app's clipboard for Ctrl+V (⌘V).
    /// Whether it was the screen's.
    fn screen_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let k = &e.keystroke;
        let paste = k.key == "v"
            && k.modifiers.secondary(cx)
            && !k.modifiers.alt
            && !k.modifiers.shift
            && !e.prefer_character_input;
        let input = if paste {
            let text = cx
                .read_from_clipboard()
                .and_then(|c| c.text())
                .unwrap_or_default();
            if text.is_empty() {
                return true;
            }
            serde_json::json!({"kind": "text", "text": text})
        } else {
            match screen_input(k, e.prefer_character_input) {
                Some(input) => input,
                None => return false,
            }
        };
        self.send_computer(input);
        // Ctrl+C or Ctrl+X (⌘C, ⌘X), with Shift as a terminal takes it: once the
        // program there has copied, its clipboard comes to the app's (LOO-530).
        if copies(&k.key, k.modifiers.secondary(cx), k.modifiers.alt) && !e.prefer_character_input {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(COPY_AFTER).await;
                let _ = this.update(cx, |loom, _| {
                    if let Some(f) = loom.model.copy_from_computer(false) {
                        loom.send(f);
                    }
                });
            })
            .detach();
        }
        true
    }

    /// `button` pressed on the screen: where, and what's held.
    fn press_on_screen(
        &mut self,
        button: &'static str,
        e: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.computer_keys, cx);
        self.cv.menu = false;
        let Some(at) = self.screen_point(e.position, false) else {
            return;
        };
        self.cv.press = Some(Press {
            button,
            from: e.position,
            at,
            modifiers: held(&e.modifiers),
            dragging: false,
        });
        cx.notify();
    }

    /// The screen, `w` × `h` at its own shape, as it changes: in the person's control
    /// with a ring in the agent's colour and Give back at its top; watched, with Take
    /// control at its bottom under the pointer, and all the while the agent asks.
    fn computer_screen(
        &mut self,
        agent: &model::Agent,
        w: f32,
        h: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.p;
        // The pills over the screen are dark in either theme, as over a desktop.
        let d = Palette::new(true);
        let tint = thread::color(&agent.color, p.dark);
        let c = self.model.computer(&agent.id);
        self.drop_screens(window);
        self.screen_shown(w, window);
        let person = c.person;
        let asked = !c.asked.is_empty();
        let shown = self.cv.image.is_some();
        let screen = match self.cv.image.clone() {
            Some((_, image)) => img(ImageSource::Render(image))
                .size_full()
                .object_fit(ObjectFit::Fill)
                .into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .px(px(space::L))
                .text_size(px(size::SMALL))
                .text_color(p.ink_3)
                .child(if !c.available && !c.why.is_empty() {
                    c.why.clone()
                } else if c.running() {
                    "Loading the screen…".to_string()
                } else {
                    "Waking the computer…".to_string()
                })
                .into_any_element(),
        };
        let pill = || {
            div()
                .h(px(control::CHIP))
                .px(px(space::M))
                .flex()
                .items_center()
                .gap(px(space::S))
                .rounded_full()
                .bg(d.raised_2)
                .border_1()
                .border_color(d.line_strong)
                .text_color(d.ink)
                .text_size(px(size::SMALL))
                .font_weight(FontWeight::MEDIUM)
                .shadow_md()
        };
        let take = (c.running() && !person && shown).then(|| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(space::M))
                .flex()
                .justify_center()
                .when(!asked, |d| {
                    d.opacity(0.0)
                        .group_hover("computer-screen", |s| s.opacity(1.0))
                })
                .child(
                    pill()
                        .id("computer-take")
                        .cursor_pointer()
                        .child(Icon::new(Ico::Mouse).small())
                        .child("Take control")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.hand_computer(true, window, cx);
                            }),
                        ),
                )
        });
        let give = person.then(|| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(space::M))
                .flex()
                .justify_center()
                .child(
                    pill()
                        .pr(px(space::XS))
                        .child("You have control")
                        .child(div().w(px(1.0)).h(px(14.0)).bg(d.line_strong))
                        .child(
                            div()
                                .id("computer-give")
                                .px(px(space::S))
                                .h(px(control::CHIP - 8.0))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .cursor_pointer()
                                .soft_hover(transparent_black(), d.hover, None)
                                .child("Give back")
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.hand_computer(false, window, cx);
                                    }),
                                ),
                        ),
                )
        });
        let bounds = self.cv.bounds.clone();
        div()
            .id("computer-screen")
            .key_context(PAGE_KEYS)
            .track_focus(&self.computer_keys)
            .group("computer-screen")
            .relative()
            .flex_none()
            .w(px(w + 4.0))
            .h(px(h + 4.0))
            .rounded(px(radius::BUTTON))
            .overflow_hidden()
            .border_2()
            .border_color(if person { tint } else { p.line })
            .bg(p.raised_2)
            .when(c.running() && !person, |d| d.cursor_pointer())
            .child(screen)
            .child(
                canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .children(take)
            .children(give)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    this.press_on_screen("left", e, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    this.press_on_screen("right", e, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    this.press_on_screen("middle", e, window, cx)
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                let Some(at) = this.screen_point(e.position, true) else {
                    return;
                };
                if let Some(press) = this.cv.press.as_mut() {
                    if !press.dragging {
                        let dx = (e.position.x - press.from.x).as_f32();
                        let dy = (e.position.y - press.from.y).as_f32();
                        if dx.hypot(dy) < DRAG_FROM {
                            return;
                        }
                        press.dragging = true;
                        let (x, y, button) = (press.at.0, press.at.1, press.button);
                        let mut down =
                            serde_json::json!({"kind": "down", "x": x, "y": y, "button": button});
                        if !press.modifiers.is_empty() {
                            down["modifiers"] = press.modifiers.clone().into();
                        }
                        this.send_computer(down);
                    }
                    this.queue_move(at, cx);
                    return;
                }
                // Hovering, for a menu or a tip that opens under the pointer.
                let watched = this.model.computers.watching.clone().unwrap_or_default();
                if this.model.computer(&watched).person
                    && this.screen_point(e.position, false).is_some()
                {
                    this.queue_move(at, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, e: &MouseUpEvent, _, cx| {
                    this.release(e.position);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, e: &MouseUpEvent, _, cx| {
                    this.release(e.position);
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, e: &MouseUpEvent, _, cx| {
                    this.release(e.position);
                    cx.notify();
                }),
            )
            // A drag let go of off the screen ends at its edge.
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, e: &MouseUpEvent, _, cx| {
                    if this.cv.press.as_ref().is_some_and(|p| p.dragging) {
                        this.release(e.position);
                        cx.notify();
                    } else {
                        this.cv.press = None;
                    }
                }),
            )
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                let Some((x, y)) = this.screen_point(e.position, false) else {
                    return;
                };
                let watched = this.model.computers.watching.clone().unwrap_or_default();
                if !this.model.computer(&watched).person {
                    return;
                }
                cx.stop_propagation();
                let (dx, dy) = match e.delta {
                    ScrollDelta::Pixels(d) => (-d.x.as_f32(), -d.y.as_f32()),
                    ScrollDelta::Lines(d) => (-d.x * NOTCH / 3.0, -d.y * NOTCH / 3.0),
                };
                this.cv.wheel.0 += dx;
                this.cv.wheel.1 += dy;
                let mods = held(&e.modifiers);
                for (across, n) in [
                    (false, notches(&mut this.cv.wheel.1)),
                    (true, notches(&mut this.cv.wheel.0)),
                ] {
                    if n == 0 {
                        continue;
                    }
                    let mut wheel = serde_json::json!({"kind": "wheel", "x": x, "y": y});
                    wheel[if across { "dx" } else { "dy" }] = (n * NOTCH as i32).into();
                    if !mods.is_empty() {
                        wheel["modifiers"] = mods.clone().into();
                    }
                    this.send_computer(wheel);
                }
            }))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                let watched = this.model.computers.watching.clone().unwrap_or_default();
                if !this.model.computer(&watched).person {
                    return;
                }
                // Esc held gives it back; Esc pressed is the computer's.
                if e.keystroke.key == "escape" && e.is_held {
                    this.hand_computer(false, window, cx);
                    cx.stop_propagation();
                    return;
                }
                if this.screen_key(e, cx) {
                    cx.stop_propagation();
                }
            }))
    }

    /// The Browser and Computer tabs, at the start of the panel's head.
    pub(super) fn panel_tabs(
        &self,
        agent: &model::Agent,
        computer: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p;
        let tint = thread::color(&agent.color, p.dark);
        let tab = |id: &'static str, icon: Ico, words: &'static str, on: bool, ink: Hsla| {
            div()
                .id(id)
                .role(Role::Tab)
                .aria_label(words)
                .tooltip(tip(words))
                .size(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::ROW - 2.0))
                .cursor_pointer()
                .when(on, |d| d.bg(p.bg).shadow_sm().text_color(ink))
                .when(!on, |d| {
                    d.text_color(p.ink_3).soft_hover(
                        transparent_black(),
                        p.hover,
                        Some((p.ink_3, p.ink)),
                    )
                })
                .child(Icon::new(icon).small())
        };
        let id = agent.id.clone();
        let browser = tab("panel-browser", Ico::Globe, "Browser", !computer, p.ink).on_click(
            cx.listener(move |this, _, _, cx| {
                this.watch(Some(id.clone()), cx);
            }),
        );
        let id = agent.id.clone();
        let screen = tab("panel-computer", Ico::Monitor, "Computer", computer, tint).on_click(
            cx.listener(move |this, _, _, cx| {
                this.open_computer(id.clone(), cx);
            }),
        );
        div()
            .flex()
            .flex_none()
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(radius::ROW))
            .bg(p.raised_2)
            .child(browser)
            .child(screen)
    }

    /// Over the screen: the tabs and "NAME's computer"; ⋯, full screen and close.
    fn computer_head(&mut self, agent: &model::Agent, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let big = self.cv.big;
        let person = self.model.computer(&agent.id).person;
        let copied = self.computer_copied(cx);
        let corner = |id: &'static str, icon: Ico, tooltip: &'static str| {
            div()
                .id(id)
                .tooltip(tip(tooltip))
                .p(px(space::XS))
                .rounded(px(radius::ROW))
                .cursor_pointer()
                .text_color(p.ink_3)
                .soft_hover(transparent_black(), p.hover, Some((p.ink_3, p.ink)))
                .child(Icon::new(icon).small())
        };
        let menu = self.cv.menu.then(|| {
            div()
                .w(px(layout::MENU))
                .p(px(space::XS))
                .flex()
                .flex_col()
                .bg(p.raised)
                .border_1()
                .border_color(p.line_strong)
                .rounded(px(radius::CARD))
                .shadow_lg()
                .occlude()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.cv.menu = false;
                    cx.notify();
                }))
                .child(
                    self.menu_item(
                        "computer-hand",
                        Ico::Mouse,
                        if person { "Give back" } else { "Take control" },
                        false,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.cv.menu = false;
                        this.hand_computer(!person, window, cx);
                    })),
                )
                .child(
                    self.menu_item(
                        "computer-copy",
                        Ico::ClipboardCopy,
                        "Copy from computer",
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.cv.menu = false;
                        if let Some(f) = this.model.copy_from_computer(true) {
                            this.send(f);
                        }
                        cx.notify();
                    })),
                )
                .child(
                    self.menu_item("computer-settings", Ico::Settings, "Settings", false)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.cv.menu = false;
                            this.open_edit_agent(window, cx);
                        })),
                )
        });
        div()
            .h(px(BROWSER_HEAD))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(space::S))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(space::S))
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_2)
                    .child(self.panel_tabs(agent, true, cx))
                    .child(div().truncate().child(format!("{}'s computer", agent.name))),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(space::XS))
                    .child(
                        corner("computer-more", Ico::Ellipsis, "More")
                            .when(self.cv.menu, |d| d.bg(p.hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cv.menu = !this.cv.menu;
                                cx.notify();
                            })),
                    )
                    .child(
                        if big {
                            corner("computer-big", Ico::Minimize, "Back beside the chat")
                        } else {
                            corner("computer-big", Ico::Maximize, "Full screen")
                        }
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.cv.big = !this.cv.big;
                            window.focus(&this.computer_keys, cx);
                            cx.notify();
                        })),
                    )
                    .child(
                        corner("computer-close", Ico::X, "Close")
                            .on_click(cx.listener(|this, _, _, cx| this.close_computer(cx))),
                    )
                    // Over the screen, which is drawn after the head.
                    .children(menu.map(|menu| {
                        div().absolute().bottom_0().right_0().child(deferred(
                            anchored()
                                .anchor(Anchor::TopRight)
                                .snap_to_window_with_margin(px(space::S))
                                .child(div().pt(px(space::XS)).child(menu)),
                        ))
                    }))
                    .children(copied.map(|words| {
                        div().absolute().bottom_0().right_0().child(deferred(
                            anchored()
                                .anchor(Anchor::TopRight)
                                .snap_to_window_with_margin(px(space::S))
                                .child(div().pt(px(space::XS)).child(copied_tip(p, words))),
                        ))
                    })),
            )
    }

    /// Copy from computer's answer came: the tip under ⋯ says so, for a moment.
    fn computer_copied(&mut self, cx: &mut Context<Self>) -> Option<&'static str> {
        if let Some(words) = self.model.computers.copied.take() {
            let at = Instant::now();
            self.cv.copied = Some((words, at));
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(COPIED_SHOWN).await;
                let _ = this.update(cx, |loom, cx| {
                    if loom.cv.copied.is_some_and(|(_, shown)| shown == at) {
                        loom.cv.copied = None;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        self.cv.copied.map(|(words, _)| words)
    }

    /// The agent's computer beside its chat: the head, and the screen as big as the
    /// panel lets it be at the screen's shape.
    pub(super) fn computer_panel(
        &mut self,
        agent: &model::Agent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p;
        let size = window.viewport_size();
        let width = {
            let ww = size.width.as_f32();
            side_width(true, ww, self.bar_width(ww), self.side_w)
        };
        // As tall as it was drawn, or the window's height under the title bar before.
        let tall = match self.cv.panel_h.get() {
            h if h > 0.0 => h,
            _ => size.height.as_f32() - layout::TITLEBAR,
        };
        let (w, h) = page_fit(
            SCREEN_W,
            SCREEN_H,
            width - 2.0 * space::L - 4.0,
            Some(tall - 2.0 * space::L - space::M - BROWSER_HEAD - 4.0),
        );
        let head = self.computer_head(agent, cx);
        let screen = self.computer_screen(agent, w, h, window, cx);
        let panel_h = self.cv.panel_h.clone();
        div()
            .w(px(width))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(space::M))
            .p(px(space::L))
            .relative()
            .border_l_1()
            .border_color(p.line)
            .child(
                canvas(
                    move |b, _, _| panel_h.set(b.size.height.as_f32()),
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(self.side_edge(width, cx))
            .child(head)
            .child(screen)
    }

    /// The agent's computer big over the window, from the panel's full screen control.
    /// Esc, the same control or a click beside it puts it back beside the chat.
    pub(super) fn computer_full(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        if !self.cv.big {
            return None;
        }
        let agent = self
            .model
            .selected
            .as_ref()
            .and_then(|id| self.model.agent(id))
            .filter(|a| {
                self.screen == Screen::Chat
                    && self.computer_shows()
                    && self.model.computers.watching.as_deref() == Some(a.id.as_str())
            })
            .cloned();
        let Some(agent) = agent else {
            self.cv.big = false;
            return None;
        };
        let p = self.p;
        let k = motion::arrive(&SharedString::from("computer-full"), 0.15);
        if k < 1.0 {
            window.request_animation_frame();
        }
        let size = window.viewport_size();
        let (w, h) = (size.width.as_f32(), size.height.as_f32() - layout::TITLEBAR);
        let card_w = (w - 2.0 * space::XL).max(320.0);
        let card_h = (h - 2.0 * space::XL).max(240.0);
        let (sw, sh) = page_fit(
            SCREEN_W,
            SCREEN_H,
            card_w - 2.0 * space::L - 4.0,
            Some(card_h - 2.0 * space::L - space::M - BROWSER_HEAD - 4.0),
        );
        let head = self.computer_head(&agent, cx);
        let screen = self.computer_screen(&agent, sw, sh, window, cx);
        Some(
            div()
                .id("computer-full")
                .absolute()
                .top(px(layout::TITLEBAR))
                .left_0()
                .right_0()
                .bottom_0()
                .occlude()
                .opacity(k)
                .bg(black().opacity(0.45))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.cv.big = false;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(space::M))
                        .p(px(space::L))
                        .bg(p.bg)
                        .rounded(px(radius::WINDOW))
                        .border_1()
                        .border_color(p.line_strong)
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(head.w(px(sw + 4.0)))
                        .child(screen),
                ),
        )
    }

    /// The agent's computer as a small window at the chat's bottom right, while it uses
    /// it and nothing's beside the chat; over the browser's small window, `above` tall,
    /// when that shows too. A click opens it in the panel.
    pub(super) fn computer_mini(
        &mut self,
        agent: &model::Agent,
        above: Option<f32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.drop_screens(window);
        self.screen_shown(MINI_W, window);
        let p = self.p;
        let tint = thread::color(&agent.color, p.dark);
        let screen = match self.cv.image.clone() {
            Some((_, image)) => img(ImageSource::Render(image))
                .size_full()
                .into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(size::CAPTION))
                .text_color(p.ink_3)
                .child("Loading the screen…")
                .into_any_element(),
        };
        let shown = motion::arrive(&SharedString::from("computer-mini"), 0.22);
        let bottom = space::S + above.map_or(0.0, |h| h + space::S);
        let id = agent.id.clone();
        let big = agent.id.clone();
        div()
            .id("computer-mini")
            .absolute()
            .right(px(space::L))
            .bottom(px(bottom - 8.0 * (1.0 - shown)))
            .opacity(shown)
            .w(px(MINI_W))
            .flex()
            .flex_col()
            .rounded(px(radius::CARD))
            .overflow_hidden()
            .border_1()
            .border_color(p.line)
            .bg(p.raised)
            .shadow_lg()
            .cursor_pointer()
            .occlude()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_computer(id.clone(), cx);
            }))
            .child(
                div()
                    .h(px(control::CHIP))
                    .px(px(space::S))
                    .flex()
                    .items_center()
                    .gap(px(space::XS))
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_2)
                    .child(
                        div()
                            .text_color(tint)
                            .child(Icon::new(Ico::Monitor).xsmall()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .child(format!("{}'s computer", agent.name)),
                    )
                    .child(
                        div()
                            .id("computer-mini-big")
                            .tooltip(tip("Full screen"))
                            .size(px(20.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(radius::ROW))
                            .text_color(p.ink_3)
                            .soft_hover(transparent_black(), p.hover, Some((p.ink_3, p.ink)))
                            .child(Icon::new(Ico::Maximize).xsmall())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_computer(big.clone(), cx);
                                this.cv.big = true;
                            })),
                    ),
            )
            .child(
                div()
                    .w(px(MINI_W))
                    .h(px(MINI_SCREEN_H))
                    .bg(p.hover)
                    .child(screen),
            )
    }

    /// The agent asking for the person on its computer, above the composer while its
    /// screen isn't showing. Take control opens it beside the chat, theirs.
    pub(super) fn computer_ask(&self, agent: &model::Agent, cx: &mut Context<Self>) -> Option<Div> {
        let c = self.model.computer(&agent.id);
        let showing = self.computer_shows()
            && self.model.computers.watching.as_deref() == Some(agent.id.as_str());
        if c.asked.is_empty() || showing {
            return None;
        }
        let p = self.p;
        let tint = thread::color(&agent.color, p.dark);
        let id = agent.id.clone();
        let card = CardFrame::new()
            .lead(card_icon(p, Ico::Monitor, tint))
            .title(c.asked.clone())
            .side(
                card_button(p, "computer-open", "Take control", true).on_click(cx.listener(
                    move |this, _, window, cx| {
                        this.open_computer(id.clone(), cx);
                        this.hand_computer(true, window, cx);
                    },
                )),
            );
        Some(self.above_composer(card.draw(p, 1.0)))
    }

    /// Once, after the update: a line over the composer saying the agents have
    /// computers now, with a link that opens this one's, and a close. Never again once
    /// either is used.
    pub(super) fn computers_hint(
        &self,
        agent: &model::Agent,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if self.prefs.computers_told || !self.has_computer(agent) || self.computer_shows() {
            return None;
        }
        let p = self.p;
        let id = agent.id.clone();
        let line = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(space::S))
            .px(px(space::M))
            .py(px(space::XS))
            .text_size(px(size::SMALL))
            .text_color(p.ink_2)
            .child(Icon::new(Ico::Monitor).small().text_color(p.ink_3))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child("Your agents now have their own computers."),
            )
            .child(
                div()
                    .id("computers-open")
                    .role(Role::Link)
                    .flex_none()
                    .cursor_pointer()
                    .text_color(p.ink)
                    .font_weight(FontWeight::MEDIUM)
                    .hover(|s| s.underline())
                    .child(format!("Open {}'s", agent.name))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.computers_told();
                        this.open_computer(id.clone(), cx);
                    })),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("computers-told")
                    .role(Role::Button)
                    .aria_label("Close")
                    .flex_none()
                    .p(px(space::XS))
                    .rounded(px(radius::ROW))
                    .cursor_pointer()
                    .text_color(p.ink_3)
                    .soft_hover(transparent_black(), p.hover, Some((p.ink_3, p.ink)))
                    .child(Icon::new(Ico::X).small())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.computers_told();
                        cx.notify();
                    })),
            );
        Some(self.above_composer(line))
    }

    fn computers_told(&mut self) {
        self.prefs.computers_told = true;
        self.prefs.save(&data_dir());
    }

    /// Computer, under Runs in the agent's settings: a switch, on unless the person
    /// turned it off. Where the instance runs none, it's off and greyed, with why.
    /// The systems a computer can have as a row of tiles, each its logo and name, the
    /// picked one filled, with what's on it on a line under them (docs/computers.md, "Its
    /// system"). None where the instance names no systems. A click on another calls
    /// `pick` with its id. Its place sets the space around it.
    pub(super) fn system_tiles(
        &self,
        prefix: &'static str,
        picked: Option<String>,
        pick: impl Fn(&mut Self, String) + 'static,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let systems = self.model.computers.systems.clone();
        if systems.is_empty() {
            return None;
        }
        let p = self.p;
        let pick = Rc::new(pick);
        let about = systems
            .iter()
            .find(|s| Some(&s.id) == picked.as_ref())
            .map(|s| s.about.clone())
            .unwrap_or_default();
        let mut row = div()
            .grid()
            .grid_cols(systems.len().clamp(1, 4) as u16)
            .gap(px(space::S));
        for s in systems {
            let on = Some(&s.id) == picked.as_ref();
            let ink = if on { p.button_ink } else { p.ink };
            let id = s.id.clone();
            let pick = pick.clone();
            row = row.child(
                div()
                    .id(SharedString::from(format!("{prefix}-{}", s.id)))
                    .role(Role::Button)
                    .aria_label(s.name.clone())
                    .min_w_0()
                    .p(px(space::M))
                    .flex()
                    .flex_col()
                    .gap(px(space::S))
                    .rounded(px(radius::CARD))
                    .border_1()
                    .cursor_pointer()
                    .when(on, |d| d.bg(p.button).border_color(p.button))
                    .when(!on, |d| {
                        d.border_color(p.line).soft_hover(p.bg, p.hover, None)
                    })
                    .child(super::spools::mark_glyph(
                        (!s.icon_svg.is_empty()).then_some(s.icon_svg.as_str()),
                        &s.name,
                        20.0,
                        ink,
                    ))
                    .child(
                        div()
                            .text_size(px(size::SMALL))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink)
                            .truncate()
                            .child(s.name.clone()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !on {
                            pick(this, id.clone());
                            cx.notify();
                        }
                    })),
            );
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(space::S))
                .child(row)
                .when(!about.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(size::CAPTION))
                            .text_color(p.ink_3)
                            .child(about),
                    )
                })
                .into_any_element(),
        )
    }

    /// Screen, under Computer in Agent defaults: the sizes the agents' computers'
    /// screens and their browsers' pages can have, as segments, the picked one on
    /// (docs/computers.md, "Its screen"). None where the instance names no sizes.
    pub(super) fn screen_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let screens = self.model.computers.screens.clone();
        if screens.is_empty() {
            return None;
        }
        let picked = self.model.default_screen().map(|s| s.id.clone());
        let items = screens
            .into_iter()
            .map(|s| {
                let on = Some(&s.id) == picked.as_ref();
                let id = s.id.clone();
                self.segment(format!("default-screen-{}", s.id), &s.name, on)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !on {
                            let f = this.model.set_default_screen(&id);
                            this.send(f);
                            cx.notify();
                        }
                    }))
            })
            .collect();
        Some(
            self.row(
                None,
                "Screen",
                None,
                Some(self.segments(items).into_any_element()),
            )
            .into_any_element(),
        )
    }

    pub(super) fn computer_row(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(a) = self
            .model
            .editing
            .as_ref()
            .and_then(|id| self.model.agent(id))
            .cloned()
        else {
            return div().into_any_element();
        };
        let here = &self.model.computers;
        if !here.here {
            // An instance from before computers says nothing of them.
            if here.why.is_empty() {
                return div().into_any_element();
            }
            // The line says what would make it work, whole, however long, and Set up
            // does it, where the instance can (the owner's, on a desktop instance).
            let why = here.why.clone();
            let setup = here.setup.clone();
            let setting_up = here.setting_up;
            let greyed = div()
                .flex()
                .flex_col()
                .opacity(0.5)
                .child(self.row(
                    None,
                    "Computer",
                    None,
                    Some(self.switch("edit-computer", false).into_any_element()),
                ))
                .child(
                    div()
                        .px(px(space::L))
                        .mt(px(-space::S))
                        .pb(px(space::S))
                        .text_size(px(size::CAPTION))
                        .text_color(self.p.ink_3)
                        .child(why),
                );
            if setup.is_empty() && !setting_up {
                return greyed.into_any_element();
            }
            let link = if setting_up {
                div()
                    .id("computer-setting-up")
                    .text_color(self.p.ink_3)
                    .child("Setting up…")
            } else {
                div()
                    .id("computer-set-up")
                    .text_color(self.p.ink_2)
                    .underline()
                    .cursor_pointer()
                    .child("Set up")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let f = this.model.set_up_computers();
                        this.send(f);
                        cx.notify();
                    }))
            };
            return div()
                .flex()
                .flex_col()
                .child(greyed)
                .child(
                    div()
                        .px(px(space::L))
                        .mt(px(-space::XS))
                        .pb(px(space::S))
                        .text_size(px(size::CAPTION))
                        .child(link),
                )
                .into_any_element();
        }
        // On, but none for this agent here, as one held to a list of hosts: why.
        let c = self.model.computer(&a.id);
        let why = if a.computer && self.model.computers.of.contains_key(&a.id) && !c.available {
            c.why
        } else {
            String::new()
        };
        let switch = self.switch_row("edit-computer", "Computer", &why, a.computer, cx, |this| {
            let Some(agent) = this.model.editing.clone() else {
                return;
            };
            let on = this.model.agent(&agent).is_some_and(|a| a.computer);
            let f = this.model.set_computer(&agent, !on);
            this.send(f);
        });
        if !a.computer {
            return switch;
        }
        // Reset makes it again, keeping its home; Remove deletes its disk too, so the
        // first click asks for a second.
        let reset = self
            .small_button("edit-computer-reset", "Reset", false)
            .on_click(cx.listener(|this, _, _, cx| {
                let Some(agent) = this.model.editing.clone() else {
                    return;
                };
                let f = this.model.reset_computer(&agent, false);
                this.send(f);
                cx.notify();
            }));
        let armed = self.computer_remove_armed;
        let remove = self
            .small_button(
                "edit-computer-remove",
                if armed {
                    "Click again to remove"
                } else {
                    "Remove"
                },
                false,
            )
            .when(armed, |d| d.border_color(self.p.bad).text_color(self.p.bad))
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.computer_remove_armed {
                    this.computer_remove_armed = true;
                    cx.notify();
                    return;
                }
                this.computer_remove_armed = false;
                let Some(agent) = this.model.editing.clone() else {
                    return;
                };
                let f = this.model.reset_computer(&agent, true);
                this.send(f);
                cx.notify();
            }));
        let picked = self.model.system_of(&a.id).map(|s| s.id.clone());
        let tiles = self.system_tiles(
            "edit-system",
            picked,
            |this, id| {
                let Some(agent) = this.model.editing.clone() else {
                    return;
                };
                let f = this.model.set_computer_system(&agent, &id);
                this.send(f);
            },
            cx,
        );
        div()
            .flex()
            .flex_col()
            .child(switch)
            // Under the switch's row, in line with its words.
            .children(tiles.map(|t| div().px(px(space::L)).pb(px(space::M)).child(t)))
            .child(self.row(None, "Reset computer", None, Some(reset.into_any_element())))
            .child(self.row(
                None,
                "Remove computer",
                None,
                Some(remove.into_any_element()),
            ))
            .into_any_element()
    }
}

/// The modifiers held, as `computer.input` names them. On a Mac, ⌘ is Ctrl, as the
/// computer's apps take it.
fn held(m: &Modifiers) -> Vec<&'static str> {
    let mac = cfg!(target_os = "macos");
    let mut out = Vec::new();
    if m.shift {
        out.push("shift");
    }
    if m.control || (mac && m.platform) {
        out.push("ctrl");
    }
    if m.alt {
        out.push("alt");
    }
    if m.platform && !mac {
        out.push("meta");
    }
    out
}

/// A point `x`, `y` on a screen drawn `drawn` (width, height), as the screen's own
/// pixels, `screen` (width, height): None off it, unless `clamp` holds it to its edge.
fn screen_at(
    x: f32,
    y: f32,
    drawn: (f32, f32),
    screen: (f32, f32),
    clamp: bool,
) -> Option<(i32, i32)> {
    let ((w, h), (sw, sh)) = (drawn, screen);
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (sx, sy) = (x / w * sw, y / h * sh);
    if !clamp && (sx < 0.0 || sy < 0.0 || sx >= sw || sy >= sh) {
        return None;
    }
    let most = |v: f32, n: f32| (v.floor() as i32).clamp(0, n as i32 - 1);
    Some((most(sx, sw), most(sy, sh)))
}

/// How many whole notches the wheel's pixels make, taking them off what's left.
fn notches(acc: &mut f32) -> i32 {
    let n = (*acc / NOTCH).trunc();
    *acc -= n * NOTCH;
    n as i32
}

/// Whether a key on the screen copies there, so its clipboard comes to the app's
/// after: C or X with Ctrl (⌘ on a Mac, `secondary`), Shift or not, as a terminal
/// takes Ctrl+Shift+C; not with Alt, as AltGr types with it.
fn copies(key: &str, secondary: bool, alt: bool) -> bool {
    secondary && !alt && matches!(key, "c" | "x")
}

/// A keystroke on the screen, as `computer.input` takes it: a named key, or a letter,
/// digit or sign with what's held, or the text it types. A character typed with
/// modifiers is text, as AltGr+2 types `@`. Keys alone, like Shift, aren't sent.
fn screen_input(k: &Keystroke, prefer_character_input: bool) -> Option<Value> {
    let m = &k.modifiers;
    let key = |name: &str| {
        let mods = held(m);
        let mut input = serde_json::json!({"kind": "key", "key": name});
        if !mods.is_empty() {
            input["modifiers"] = mods.into();
        }
        input
    };
    let named = match k.key.as_str() {
        "enter" => Some("Enter".to_string()),
        "tab" => Some("Tab".into()),
        "escape" => Some("Escape".into()),
        "backspace" => Some("Backspace".into()),
        "delete" => Some("Delete".into()),
        "insert" => Some("Insert".into()),
        "up" => Some("ArrowUp".into()),
        "down" => Some("ArrowDown".into()),
        "left" => Some("ArrowLeft".into()),
        "right" => Some("ArrowRight".into()),
        "home" => Some("Home".into()),
        "end" => Some("End".into()),
        "pageup" => Some("PageUp".into()),
        "pagedown" => Some("PageDown".into()),
        f => f
            .strip_prefix('f')
            .and_then(|n| n.parse::<u8>().ok())
            .filter(|n| (1..=12).contains(n))
            .map(|n| format!("F{n}")),
    };
    if let Some(named) = named {
        return Some(key(&named));
    }
    let modified = m.control || m.platform || (m.alt && !cfg!(target_os = "macos"));
    if let Some(text) = k.key_char.as_deref().filter(|t| !t.is_empty()) {
        if prefer_character_input || !modified {
            return Some(serde_json::json!({"kind": "text", "text": text}));
        }
    }
    if !modified && !m.alt {
        return None;
    }
    xdo_name(&k.key).map(key)
}

/// A key's name as xdotool takes it with modifiers: a letter or digit as it is, and
/// the signs by their names.
fn xdo_name(key: &str) -> Option<&str> {
    let mut chars = key.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphanumeric() {
            return Some(key);
        }
    }
    Some(match key {
        "space" | " " => "space",
        "-" => "minus",
        "=" => "equal",
        "," => "comma",
        "." => "period",
        "/" => "slash",
        "\\" => "backslash",
        ";" => "semicolon",
        "'" => "apostrophe",
        "`" => "grave",
        "[" => "bracketleft",
        "]" => "bracketright",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::{copies, notches, screen_at, screen_input};
    use gpui_kit::Keystroke;
    use serde_json::{json, Value};

    fn key(s: &'static str, prefer: bool) -> Option<Value> {
        screen_input(&Keystroke::parse(s).unwrap(), prefer)
    }

    #[test]
    fn ctrl_c_on_the_screen_copies_to_the_app() {
        assert!(copies("c", true, false) && copies("x", true, false));
        assert!(!copies("v", true, false) && !copies("c", false, false));
        // AltGr+C types a character, and copies nothing.
        assert!(!copies("c", true, true));
    }

    #[test]
    fn keys_on_the_screen_go_to_the_computer() {
        assert_eq!(
            key("enter", false),
            Some(json!({"kind": "key", "key": "Enter"}))
        );
        assert_eq!(key("f5", false), Some(json!({"kind": "key", "key": "F5"})));
        assert_eq!(
            key("a->a", false),
            Some(json!({"kind": "text", "text": "a"}))
        );
        assert_eq!(
            key("shift-a->A", false),
            Some(json!({"kind": "text", "text": "A"}))
        );
        // AltGr+2 on a Norwegian keyboard, which Windows gives as Ctrl+Alt.
        assert_eq!(
            key("ctrl-alt-2->@", true),
            Some(json!({"kind": "text", "text": "@"}))
        );
        assert_eq!(
            key("shift-tab", false),
            Some(json!({"kind": "key", "key": "Tab", "modifiers": ["shift"]}))
        );
        // Shortcuts the computer's apps have, Ctrl+S and Ctrl+Alt+Delete among them.
        assert_eq!(
            key("ctrl-s->s", false),
            Some(json!({"kind": "key", "key": "s", "modifiers": ["ctrl"]}))
        );
        assert_eq!(
            key("ctrl-alt-delete", false),
            Some(json!({"kind": "key", "key": "Delete", "modifiers": ["ctrl", "alt"]}))
        );
        assert_eq!(
            key("ctrl-[", false),
            Some(json!({"kind": "key", "key": "bracketleft", "modifiers": ["ctrl"]}))
        );
        // Shift held alone isn't a key to send.
        assert_eq!(key("shift-shift", false), None);
    }

    #[test]
    fn a_point_on_the_screen_is_in_its_own_pixels() {
        let (shown, screen) = ((640.0, 360.0), (1920.0, 1080.0));
        assert_eq!(
            screen_at(320.0, 180.0, shown, screen, false),
            Some((960, 540))
        );
        assert_eq!(screen_at(0.0, 0.0, shown, screen, false), Some((0, 0)));
        // Off it: nothing, or held to its edge while a drag goes on.
        assert_eq!(screen_at(700.0, 10.0, shown, screen, false), None);
        assert_eq!(screen_at(700.0, -5.0, shown, screen, true), Some((1919, 0)));
        assert_eq!(
            screen_at(640.0, 360.0, shown, screen, true),
            Some((1919, 1079))
        );
        // A smaller screen, as its pictures say it is.
        assert_eq!(
            screen_at(320.0, 180.0, shown, (1280.0, 720.0), false),
            Some((640, 360))
        );
    }

    #[test]
    fn the_wheel_goes_in_whole_notches() {
        let mut acc = 40.0;
        assert_eq!(notches(&mut acc), 0);
        acc += 70.0;
        assert_eq!(notches(&mut acc), 1);
        assert!((acc - 10.0).abs() < 0.01);
        acc = -250.0;
        assert_eq!(notches(&mut acc), -2);
        assert!((acc + 50.0).abs() < 0.01);
    }
}
