//! The person's saved apps on screen (docs/weft-spec.md, "Apps"): the chip in the reply
//! that saved one, which opens it; the app open on its own, in the panel beside the chat,
//! in a small window at the chat's corner, or big over the window; an app's icon on a
//! tile in its agent's colour, as Ctrl+K's Apps show it; and Settings › Skills' Apps tab,
//! a card each, drawn small, to open or remove. What's open, and its view as the
//! instance sends it, are the model's (`model::weft_apps`).

use super::*;
use crate::weft::draw::icon_mark;

/// How tall a card's drawing is on Skills' Apps tab: what doesn't fit is cut.
const SHOT: f32 = 88.0;
/// How far in from its edges a card's drawing starts.
const SHOT_PAD: f32 = 14.0;
/// The text scale a card draws its app at.
const SHOT_SCALE: f32 = 0.7;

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
        self.keep_panel(Some(ChatPanel::App(id.to_string())));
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

    /// A reply in the app open on its own went to the chat it was saved in: that chat
    /// opens, with the app still beside it.
    pub(super) fn open_app_chat(&mut self, cx: &mut Context<Self>) {
        let Some((agent, conversation)) = self.model.apps.chat_to_open.take() else {
            return;
        };
        self.popup = None;
        self.menu = None;
        self.screen = Screen::Chat;
        self.model.open_about(&agent, &conversation);
        self.keep_panel(self.model.apps.id().map(ChatPanel::App));
        self.fetch();
        self.refresh_rows(cx);
        cx.notify();
    }

    /// Whether the person has apps, so Skills has its Apps tab.
    pub(super) fn has_apps(&self) -> bool {
        self.model.apps.list.as_ref().is_some_and(|l| !l.is_empty())
    }

    /// Skills' title with its tabs beside it, as Spools has: Skills, and Apps with how
    /// many.
    pub(super) fn skills_head(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let on_apps = self.skills_apps;
        let count = self.model.apps.list.as_ref().map_or(0, Vec::len);
        let tab = |id: &'static str, label: String, on: bool| {
            div()
                .id(id)
                .role(Role::Tab)
                .aria_label(label.clone())
                .h(px(control::SEGMENT))
                .px(px(space::M))
                .flex()
                .items_center()
                .rounded(px(radius::ROW))
                .text_size(px(size::SMALL))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(p.active)
                        .text_color(p.ink)
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!on, |d| d.soft_ink(p.ink_2, p.ink))
                .child(label)
        };
        div()
            .min_h(px(control::BUTTON))
            .flex()
            .items_center()
            .gap(px(space::M))
            .child(
                div()
                    .text_size(px(size::HEADING - 2.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("Skills"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::XS))
                    .child(
                        tab("skills-tab", "Skills".into(), !on_apps)
                            .on_click(cx.listener(|this, _, _, cx| this.skills_tab(false, cx))),
                    )
                    .child(
                        tab("apps-tab", format!("Apps · {count}"), on_apps)
                            .on_click(cx.listener(|this, _, _, cx| this.skills_tab(true, cx))),
                    ),
            )
            .into_any_element()
    }

    fn skills_tab(&mut self, apps: bool, cx: &mut Context<Self>) {
        self.skills_apps = apps;
        self.app_removing = None;
        cx.notify();
    }

    /// Skills' Skills tab with no skills, under its tabs, laid out as the Apps tab is, so
    /// the title stays where it is from one tab to the other.
    pub(super) fn skills_tab_page(&mut self, body: Vec<AnyElement>, cx: &mut Context<Self>) -> Div {
        let head = self.skills_head(cx);
        div().flex_1().min_h_0().child(
            div()
                .id("skills-page")
                .size_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(space::M))
                .pt(px(space::XL))
                .px(px(space::XL))
                .pb(px(space::XXL))
                .child(head)
                .children(body),
        )
    }

    /// Skills' Apps tab: its head, and the person's apps as cards, two to a row.
    pub(super) fn skills_apps_page(&mut self, cx: &mut Context<Self>) -> Div {
        let head = self.skills_head(cx);
        let room = self.app_card_room();
        let mut grid = div().grid().grid_cols(2).gap(px(space::M));
        for a in self.model.apps.list.clone().unwrap_or_default() {
            grid = grid.child(self.app_card(&a, room, cx));
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .pt(px(space::XL))
                    .px(px(space::XL))
                    .pb(px(space::M))
                    .child(head),
            )
            .child(
                div()
                    .id("apps-grid")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(div().px(px(space::XL)).pb(px(space::XXL)).child(grid)),
            )
    }

    /// How wide a card's drawing is: half the page, less the gap, the card's edge and
    /// the drawing's padding.
    fn app_card_room(&self) -> f32 {
        let page = match self.list_ui.shape {
            Some(s) => match s.list {
                Some(l) => s.pane + 2.0 + l + 1.0 + 2.0 * space::XL,
                None => s.pane + 2.0 + 2.0 * space::XL,
            },
            None => 640.0,
        };
        ((page - space::M) / 2.0 - 2.0 - 2.0 * SHOT_PAD).max(120.0)
    }

    /// One of the person's apps: its view drawn small, cut to the card, over its icon,
    /// its name and who made it; under the pointer, Open and Remove. Remove asks in the
    /// card first.
    fn app_card(
        &self,
        a: &crate::model::weft_apps::App,
        room: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p;
        let hovered = self.app_hover.as_deref() == Some(a.id.as_str());
        let asking = self.app_removing.as_deref() == Some(a.id.as_str());
        let tint = self
            .model
            .agent(&a.agent)
            .map_or(p.ink_3, |ag| thread::color(&ag.color, p.dark));
        let drawing = match self.model.apps.views.get(&a.id) {
            Some(v) => crate::weft::draw::WeftView::new(
                v.clone(),
                None,
                format!("app-card-{}", a.id),
                p,
                tint,
                room,
                SHOT_SCALE,
                &self.model.files,
                Rc::new(|_, _| {}),
            )
            .into_any_element(),
            None => div().into_any_element(),
        };
        let shot = div()
            .h(px(SHOT))
            .p(px(SHOT_PAD))
            .overflow_hidden()
            .bg(p.side)
            .border_b_1()
            .border_color(p.line)
            .child(drawing);
        let icon = |id: String, ico: Ico, label: &'static str| {
            div()
                .id(SharedString::from(id))
                .role(Role::Button)
                .aria_label(label)
                .size(px(control::ICON_SMALL))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::ROW))
                .text_color(p.ink_2)
                .cursor_pointer()
                .tooltip(tip(label))
                .hover(move |s| s.bg(p.active).text_color(p.ink))
                .child(Icon::new(ico).small())
        };
        let foot = if asking {
            let (keep, gone) = (a.id.clone(), a.id.clone());
            div()
                .flex()
                .items_center()
                .gap(px(space::S))
                .px(px(space::M))
                .py(px(10.0))
                .min_h(px(50.0))
                .text_size(px(size::SMALL))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(p.ink)
                        .child(format!("Remove {}?", a.name)),
                )
                .child(
                    self.small_button(format!("app-keep-{keep}"), "Cancel", false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.app_removing = None;
                            cx.notify();
                        })),
                )
                .child(
                    self.small_button(format!("app-gone-{gone}"), "Remove", false)
                        .text_color(p.bad)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let f = this.model.remove_app(&gone);
                            this.send(f);
                            this.app_removing = None;
                            cx.notify();
                        })),
                )
        } else {
            let (open, remove) = (a.id.clone(), a.id.clone());
            let acts = hovered.then(|| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::XS))
                    .child(
                        icon(format!("app-open-{}", a.id), Ico::ArrowUpRight, "Open").on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.popup = None;
                                this.show_app(&open, cx);
                            }),
                        ),
                    )
                    .child(
                        icon(format!("app-remove-{}", a.id), Ico::Trash, "Remove").on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.app_removing = Some(remove.clone());
                                cx.notify();
                            }),
                        ),
                    )
            });
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .px(px(space::M))
                .py(px(10.0))
                .min_h(px(50.0))
                .child(app_tile(a.icon_ops.clone(), tint, p, 26.0, 7.0, 14.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(size::SMALL + 1.0))
                                .text_color(p.ink)
                                .truncate()
                                .child(a.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(size::CAPTION))
                                .text_color(p.ink_3)
                                .truncate()
                                .child(format!("Made by {}", self.who(&a.agent))),
                        ),
                )
                .children(acts)
        };
        let id = a.id.clone();
        div()
            .id(SharedString::from(format!("app-card-{}", a.id)))
            .min_w_0()
            .flex()
            .flex_col()
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.line)
            .overflow_hidden()
            .bg(if hovered || asking { p.hover } else { p.bg })
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                if *over {
                    this.app_hover = Some(id.clone());
                } else if this.app_hover.as_deref() == Some(id.as_str()) {
                    this.app_hover = None;
                }
                cx.notify();
            }))
            .child(shot)
            .child(foot)
            .into_any_element()
    }

    /// Closes the app open on its own, wherever it shows.
    fn close_app_here(&mut self, cx: &mut Context<Self>) {
        if self.app_where() == Some(AppAt::Beside) || self.app_at == AppAt::Big {
            self.keep_panel(None);
        }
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
        if to == AppAt::Small {
            self.keep_panel(None);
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

    /// A press in the app open on its own: `open` and `copy` happen here; a filter or a
    /// sort is kept here by the app's id and asks for its tree (`view.filter` with
    /// `app`); the rest go to the instance by the app. A reply there is the person's
    /// message in the chat it was saved in, which opens beside it (`open_app_chat`).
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
            "filter" | "sort" => {
                if let Some(f) = self.model.app_pick(&act.action, &act.value) {
                    self.send(f);
                }
                cx.notify();
            }
            _ => {
                if let Some(f) =
                    self.model
                        .app_action(&act.action, act.value, &act.node, act.values)
                {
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
                button("beside", Ico::PanelRight, "Split")
                    .on_click(cx.listener(|this, _, _, cx| this.move_app(AppAt::Beside, cx))),
            );
        } else {
            buttons = buttons
                .child(
                    button("small", Ico::PictureInPicture2, "Small window")
                        .on_click(cx.listener(|this, _, _, cx| this.move_app(AppAt::Small, cx))),
                )
                .child(if at == AppAt::Big {
                    button("big", Ico::Minimize2, "Split")
                        .on_click(cx.listener(|this, _, _, cx| this.move_app(AppAt::Beside, cx)))
                } else {
                    button("big", Ico::Maximize2, "Focus")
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
        let Some((app, view, invalid)) = self
            .model
            .apps
            .open
            .as_ref()
            .and_then(|o| Some((o.app.clone(), o.view.clone()?, o.invalid.clone())))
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
            self.model.apps.picked.clone(),
            format!("app-{}", app.id),
            p,
            tint,
            room,
            self.prefs.text_scale(),
            &self.model.files,
            on_act,
        )
        .invalid(invalid)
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
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.line)
            .bg(motion::mix(
                p.bg,
                self.app_shown()
                    .3
                    .map_or(p.ink_3, |a| thread::color(&a.color, p.dark)),
                0.07,
            ))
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
