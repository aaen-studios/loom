//! The person's saved apps on screen (docs/weft-spec.md, "Apps"): the chip in the reply
//! that saved one, which opens it; the app open on its own, in the panel beside the chat,
//! in a small window at the chat's corner, or big over the window; and an app's icon on
//! a tile in its agent's colour, as Ctrl+K's Apps show it. What's open, and its view as
//! the instance sends it, are the model's (`model::weft_apps`).

use super::*;
use crate::weft::draw::icon_mark;

/// Where the app open on its own shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum AppAt {
    /// In the panel beside the chat, or in the small window while something else
    /// has the panel.
    #[default]
    Beside,
    /// In the small window at the chat's corner.
    Small,
    /// Big over the window.
    Big,
}

/// The small window's width.
const SMALL_W: f32 = 304.0;
/// The head over the app, beside the chat or big, and in the small window.
const HEAD: f32 = 44.0;
const SMALL_HEAD: f32 = 36.0;
/// The words of the chip and the head.
const WORDS: f32 = 13.0;

/// An app's icon on a tile of its agent's colour, `size` square and rounded `r`, the
/// icon `icon` big.
pub(super) fn app_tile(
    ops: Arc<Vec<crate::weft::Op>>,
    tint: Hsla,
    p: Palette,
    size: f32,
    r: f32,
    icon: f32,
) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(r))
        .bg(tint.opacity(0.16))
        .child(icon_mark(ops, icon, tint, p))
}

/// The chip under the words of the reply that saved an app: its icon in the agent's
/// colour and its name. A click opens it beside the chat. Once it's removed, the chip
/// stays, quiet, and opens nothing.
pub(super) fn app_chip(
    p: Palette,
    a: &crate::weft::AppChip,
    tint: Hsla,
    key: &str,
    this: WeakEntity<Loom>,
) -> AnyElement {
    let chip = div()
        .id(SharedString::from(format!("app-chip-{key}")))
        .h(px(control::CHIP))
        .max_w(px(layout::PILL_TITLE))
        .flex()
        .items_center()
        .gap(px(7.0))
        .pl(px(7.0))
        .pr(px(10.0))
        .rounded(px(radius::CHIP))
        .border_1()
        .border_color(p.line)
        .bg(p.raised)
        .text_size(px(WORDS))
        .font_weight(FontWeight::MEDIUM)
        .child(icon_mark(
            a.icon_ops.clone(),
            14.0,
            if a.gone { p.ink_3 } else { tint },
            p,
        ))
        .child(div().truncate().child(a.name.clone()));
    let chip = if a.gone {
        chip.text_color(p.ink_3)
    } else {
        let id = a.id.clone();
        chip.text_color(p.ink)
            .cursor_pointer()
            .soft_hover(p.raised, p.hover, None)
            .on_click(move |_, _, cx| {
                let _ = this.update(cx, |loom, cx| loom.show_app(&id, cx));
            })
    };
    div().flex().child(chip).into_any_element()
}

impl Loom {
    /// Opens the app `id` beside the chat, in the panel's place: what showed there goes,
    /// as for an agent's page, and the browser and computer to their small windows. The
    /// chat stays as it was. Another app open here closes.
    pub(super) fn show_app(&mut self, id: &str, cx: &mut Context<Self>) {
        let open = self.model.apps.id();
        if open.as_deref() != Some(id) {
            if open.is_some() {
                if let Some(f) = self.model.close_app() {
                    self.send(f);
                }
            }
            let f = self.model.open_app(id);
            self.send(f);
        }
        if self.side.is_some() {
            self.close_side(cx);
        }
        self.browser_docked = false;
        self.browser_big = false;
        self.cv.docked = false;
        self.cv.big = false;
        self.screen = Screen::Chat;
        self.popup = None;
        self.app_at = AppAt::Beside;
        cx.notify();
    }

    /// Closes the app open on its own, wherever it shows.
    fn close_app_here(&mut self, cx: &mut Context<Self>) {
        if let Some(f) = self.model.close_app() {
            self.send(f);
        }
        self.model.apps.refused = None;
        self.app_at = AppAt::Beside;
        cx.notify();
    }

    fn move_app(&mut self, to: AppAt, cx: &mut Context<Self>) {
        // Beside the chat, it takes the panel's place again.
        if to == AppAt::Beside {
            if let Some(id) = self.model.apps.id() {
                self.show_app(&id, cx);
                return;
            }
        }
        self.app_at = to;
        cx.notify();
    }

    /// Where the app open on its own shows now, or none when none is: in the small window
    /// while something else has the panel beside the chat.
    pub(super) fn app_where(&self) -> Option<AppAt> {
        if self.model.apps.id().is_none() && self.model.apps.refused.is_none() {
            return None;
        }
        let taken = self.side.is_some()
            || (self.computer_shows() && !self.cv.big)
            || (self.browser_docked && self.model.watching.is_some());
        Some(match self.app_at {
            AppAt::Beside if taken => AppAt::Small,
            at => at,
        })
    }

    /// A press in the app open on its own: `open` and `copy` happen here, the rest go to
    /// the instance by the app.
    fn app_act(&mut self, act: crate::weft::draw::Act, cx: &mut Context<Self>) {
        let words = match &act.value {
            Value::String(s) => s.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        match act.action.as_str() {
            "open" => {
                if words.starts_with("https://") || words.starts_with("http://") {
                    cx.open_url(&words);
                }
            }
            "copy" => cx.write_to_clipboard(ClipboardItem::new_string(words)),
            // Kept for a view in a chat (`weft_act`); on its own there's no chat to
            // answer in, nor a filter kept by the app yet.
            "reply" | "filter" | "sort" => {}
            _ => {
                if let Some(f) = self.model.app_action(&act.action, act.value, &act.node) {
                    self.send(f);
                }
            }
        }
    }

    /// The app open on its own: its id, name, icon, and its agent with its colour.
    fn app_shown(
        &self,
    ) -> (
        String,
        String,
        Arc<Vec<crate::weft::Op>>,
        Option<model::Agent>,
    ) {
        let apps = &self.model.apps;
        let id = apps.id().unwrap_or_default();
        let app = apps.open.as_ref().map(|o| o.app.clone()).or_else(|| {
            apps.list
                .iter()
                .flatten()
                .find(|a| a.id == id || a.name.eq_ignore_ascii_case(&id))
                .cloned()
        });
        match app {
            Some(a) => {
                let agent = self.model.agent(&a.agent).cloned();
                (a.id, a.name, a.icon_ops, agent)
            }
            None => (id.clone(), id, Arc::new(Vec::new()), None),
        }
    }

    /// The head over the app: its icon, its name and the agent that made it, then the
    /// small window, full screen and close. In the small window, its icon and name,
    /// then back beside the chat and close.
    fn app_head(&self, at: AppAt, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let (id, name, ops, agent) = self.app_shown();
        let tint = agent
            .as_ref()
            .map_or(p.ink_3, |a| thread::color(&a.color, p.dark));
        let small = at == AppAt::Small;
        let button = |key: &str, icon: Ico, words: &'static str| {
            div()
                .id(SharedString::from(format!("app-{key}")))
                .size(px(if small {
                    control::ICON_SMALL
                } else {
                    control::ICON
                }))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::ROW))
                .text_color(p.ink_3)
                .cursor_pointer()
                .soft_hover(transparent_black(), p.hover, Some((p.ink_3, p.ink)))
                .tooltip(tip(words))
                .child(Icon::new(icon).small())
        };
        let mut buttons = div().flex().flex_none().items_center().gap(px(2.0));
        if small {
            buttons = buttons.child(
                button("beside", Ico::PanelRight, "Back beside the chat")
                    .on_click(cx.listener(|this, _, _, cx| this.move_app(AppAt::Beside, cx))),
            );
        } else {
            buttons = buttons
                .child(
                    button("small", Ico::PictureInPicture2, "Small window")
                        .on_click(cx.listener(|this, _, _, cx| this.move_app(AppAt::Small, cx))),
                )
                .child(if at == AppAt::Big {
                    button("big", Ico::Minimize2, "Back beside the chat")
                        .on_click(cx.listener(|this, _, _, cx| this.move_app(AppAt::Beside, cx)))
                } else {
                    button("big", Ico::Maximize2, "Full screen")
                        .on_click(cx.listener(|this, _, _, cx| this.move_app(AppAt::Big, cx)))
                });
        }
        buttons = buttons.child(
            button("close", Ico::X, "Close")
                .on_click(cx.listener(|this, _, _, cx| this.close_app_here(cx))),
        );
        let by = agent.filter(|_| !small).map(|a| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(5.0))
                .text_size(px(size::CAPTION))
                .text_color(p.ink_3)
                .child(thread(
                    format!("app-by-{id}"),
                    Mood::Idle,
                    tint,
                    14.0,
                    8.0,
                    None,
                ))
                .child(a.name.clone())
        });
        div()
            .h(px(if small { SMALL_HEAD } else { HEAD }))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(space::S))
            .pl(px(if small { 10.0 } else { 14.0 }))
            .pr(px(if small { space::XS } else { space::S }))
            .text_size(px(if small { size::SMALL } else { WORDS }))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(space::S))
                    .child(app_tile(ops, tint, p, 22.0, 6.0, 13.0))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child(name),
                    )
                    .when_some(by, |d, b| d.child(b)),
            )
            .child(buttons)
    }

    /// The app's view, `room` wide at most, with what's pressed in it going to the
    /// instance by the app; or why it didn't open.
    fn app_body(&self, room: f32, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        if let Some(why) = &self.model.apps.refused {
            return div()
                .text_size(px(size::SMALL))
                .text_color(p.ink_3)
                .child(why.clone())
                .into_any_element();
        }
        let Some((app, view)) = self
            .model
            .apps
            .open
            .as_ref()
            .and_then(|o| Some((o.app.clone(), o.view.clone()?)))
        else {
            return div().into_any_element();
        };
        let tint = self
            .model
            .agent(&app.agent)
            .map_or(p.ink_3, |a| thread::color(&a.color, p.dark));
        let this = cx.weak_entity();
        let on_act: crate::weft::draw::OnAct = Rc::new(move |act, cx| {
            let _ = this.update(cx, |loom, cx| loom.app_act(act, cx));
        });
        crate::weft::draw::WeftView::new(
            view,
            None,
            format!("app-{}", app.id),
            p,
            tint,
            room,
            self.prefs.text_scale(),
            &self.model.files,
            on_act,
        )
        .into_any_element()
    }

    /// The app in the panel beside the chat, as the browser is.
    pub(super) fn app_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let ww = window.viewport_size().width.as_f32();
        let width = side_width(false, ww, self.bar_width(ww), self.side_w);
        div()
            .w(px(width))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .relative()
            .border_l_1()
            .border_color(p.line)
            .bg(p.bg)
            .child(self.side_edge(width, cx))
            .child(self.app_head(AppAt::Beside, cx))
            .child(
                div()
                    .id("app-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(14.0))
                    .pt(px(space::XS))
                    .pb(px(14.0))
                    .child(self.app_body(width - 28.0, cx)),
            )
    }

    /// The app in its small window at the chat's corner, `over` above the bottom: over
    /// the browser's and the computer's small windows when they show.
    pub(super) fn app_small(&mut self, over: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.p;
        let shown = motion::arrive(&SharedString::from("app-small"), 0.22);
        div()
            .id("app-small")
            .absolute()
            .right(px(space::L))
            .bottom(px(over - 8.0 * (1.0 - shown)))
            .opacity(shown)
            .w(px(SMALL_W))
            .flex()
            .flex_col()
            .rounded(px(radius::CARD))
            .overflow_hidden()
            .border_1()
            .border_color(p.line_strong)
            .bg(p.bg)
            .shadow_lg()
            .occlude()
            .child(self.app_head(AppAt::Small, cx))
            .child(
                // A view wider than the window scrolls across in it.
                div()
                    .id("app-small-body")
                    .overflow_x_scroll()
                    .px(px(space::S))
                    .pb(px(space::S))
                    .child(self.app_body(SMALL_W - 2.0 * space::S, cx)),
            )
    }

    /// The app big over the window, from its full screen control. Esc, the same control
    /// or a click beside it puts it back beside the chat.
    pub(super) fn app_big(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        if self.screen != Screen::Chat || self.app_where() != Some(AppAt::Big) {
            return None;
        }
        let p = self.p;
        let k = motion::arrive(&SharedString::from("app-big"), 0.15);
        if k < 1.0 {
            window.request_animation_frame();
        }
        let size = window.viewport_size();
        let (w, h) = (size.width.as_f32(), size.height.as_f32() - layout::TITLEBAR);
        let card_w = (w - 2.0 * space::XL).clamp(320.0, space::COLUMN_WIDE);
        let card_h = (h - 2.0 * space::XL).max(240.0);
        Some(
            div()
                .id("app-big")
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
                    cx.listener(|this, _, _, cx| this.move_app(AppAt::Beside, cx)),
                )
                .child(
                    div()
                        .w(px(card_w))
                        .max_h(px(card_h))
                        .flex()
                        .flex_col()
                        .bg(p.bg)
                        .rounded(px(radius::WINDOW))
                        .border_1()
                        .border_color(p.line_strong)
                        .shadow_lg()
                        .overflow_hidden()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(self.app_head(AppAt::Big, cx))
                        .child(
                            div()
                                .id("app-big-body")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .px(px(space::XL))
                                .pt(px(2.0))
                                .pb(px(space::XL))
                                .child(self.app_body(card_w - 2.0 * space::XL, cx)),
                        ),
                ),
        )
    }
}
