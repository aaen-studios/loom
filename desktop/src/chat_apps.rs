//! Settings › Chat apps (docs/integrations.md, "Chat apps"), as `model::chat` works it out: a
//! tile per app, as Spools' Find draws them, each opening that app's page (design C,
//! LOO-205). On an app's page, with no place linked and the steps not done, the connect
//! card alone, loom's knot tied to the app's mark by a thread that pulls taut once the bot
//! is connected, then its steps; after that, a list page of the places the bot answers
//! in, the connection first, and the one picked beside them: its agents and what reaches
//! each, where `@loom` goes, who can ask, and what others' asks may spend a day. Add,
//! beside the find field, links another channel or group. The arrow by the app's name
//! goes back to the tiles.

use super::*;
use crate::model::chat::{self, App, Everyone, Menu as ChatMenu, PageShows, Pick, Place, StepEnd};
use crate::model::popup::{self, Pane};

/// Discord's and Telegram's marks, one colour (`server/catalog/`, Simple Icons, CC0),
/// drawn in the ink as Spools' marks are.
const DISCORD_MARK: &str = include_str!("../../server/catalog/discord.svg");
const TELEGRAM_MARK: &str = include_str!("../../server/catalog/telegram.svg");

/// An app's mark, its runtime path and its SVG.
fn mark_of(app: App) -> (&'static str, &'static str) {
    match app {
        App::Discord => ("chat/discord.svg", DISCORD_MARK),
        App::Telegram => ("chat/telegram.svg", TELEGRAM_MARK),
    }
}

/// What "Copy prompt" on a Telegram connect card gives.
const TELEGRAM_PROMPT: &str = "Help me connect my own Telegram bot to loom. Walk me through making it with @BotFather, and have me paste its token into Settings › Chat apps › Telegram myself. Then help me add it to my group, turn off its privacy mode if I want it to read the group, link my Telegram account, and pick the groups it answers in and the agents that answer there.";

/// The card's numbers and ticks.
const STEP_DOT: f32 = 18.0;
/// The widest a picker's button gets.
const PICKER_MOST: f32 = 200.0;
/// A picker's menu at its tallest, before it scrolls.
const MENU_MOST: f32 = 280.0;

/// What "Copy prompt" on the connect card gives, for an agent in loom to walk the person
/// through it.
const CHAT_PROMPT: &str = "Help me connect my own Discord bot to loom. Walk me through making it in Discord's developer portal (discord.com/developers/applications) with the Message Content intent on, and have me paste its token into Settings › Chat apps myself. Then help me add it to my server, link my Discord account, and pick the channels it answers in and the agents that answer there.";

/// An app's mark alone, `size` square, in `ink`: Discord's for an app it doesn't know.
pub(super) fn app_mark(app: &str, size: f32, ink: Hsla) -> Svg {
    let (path, mark) = mark_of(App::of(app));
    svg()
        .path(crate::runtime_svg(path, mark))
        .flex_none()
        .size(px(size))
        .text_color(ink)
}

/// Someone on Discord as a round avatar `size` across: their initial on a colour of
/// their own.
pub(super) fn avatar(p: Palette, who: &chat::Who, size: f32) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(thread::color(chat::avatar_color(who), p.dark))
        .text_color(white())
        .text_size(px((size * 0.56).round()))
        .font_weight(FontWeight::SEMIBOLD)
        .child(chat::initial(who.shown()))
}

/// Chat apps' fields: the bot's token, masked, and the field that adds someone to the
/// place shown, with the place whose draft it holds.
pub(super) struct ChatUi {
    pub token_in: Entity<InputState>,
    pub person_in: Entity<InputState>,
    pub person_for: Option<String>,
    /// The perf build took its made-up connection (`LOOM_CHAT`), and what it is.
    sampled: bool,
    sample: Option<Value>,
    /// The app the list's find field was last worded for.
    pub find_app: Option<App>,
}

impl ChatUi {
    pub fn new(window: &mut Window, cx: &mut Context<Loom>) -> ChatUi {
        let token_in = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Bot token")
                .masked(true)
        });
        let person_in =
            cx.new(|cx| InputState::new(window, cx).placeholder(chat::App::Discord.person_hint()));
        cx.subscribe_in(
            &token_in,
            window,
            |this: &mut Loom, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.chat_connect(window, cx);
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &person_in,
            window,
            |this: &mut Loom, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let typed = state.read(cx).value().to_string();
                    if let Some(place) = this.chat_ui.person_for.clone() {
                        if this.model.chat.keep_draft(&place, &typed) {
                            cx.notify();
                        }
                    }
                }
                InputEvent::PressEnter { .. } => this.chat_add_person(window, cx),
                _ => {}
            },
        )
        .detach();
        ChatUi {
            token_in,
            person_in,
            person_for: None,
            sampled: false,
            sample: None,
            find_app: None,
        }
    }
}

impl Loom {
    /// The perf build's look at Chat apps before an instance has them (`LOOM_CHAT`, a
    /// file holding a `chat` object as `chat.get` gives it, or every app's as `chats`):
    /// taken once it's caught up, and again over what the instance says, so the page
    /// shows it.
    pub(super) fn sample_chat(&mut self) {
        if !cfg!(feature = "perf") || !self.model.synced {
            return;
        }
        if !self.chat_ui.sampled {
            self.chat_ui.sampled = true;
            let read = std::env::var_os("LOOM_CHAT")
                .and_then(|path| std::fs::read_to_string(path).ok())
                .and_then(|t| serde_json::from_str::<Value>(&t).ok());
            self.chat_ui.sample = read.map(|chat| {
                if chat.get("chats").is_some() {
                    chat
                } else {
                    json!({"chat": chat})
                }
            });
        }
        if let Some(sample) = self.chat_ui.sample.clone() {
            self.model.chat_event(&sample);
        }
    }

    /// Readies the page before it's drawn: the field that adds someone holds the draft of
    /// the place shown.
    pub(super) fn ready_chat_apps(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = self.model.chat.app();
        if self.chat_ui.find_app != Some(app) {
            self.chat_ui.find_app = Some(app);
            let words = if app == App::Telegram {
                "Find a group"
            } else {
                "Find a channel"
            };
            self.list_ui
                .find_in
                .update(cx, |s, cx| s.set_placeholder(words, window, cx));
        }
        let shows = self.model.chat.shows(self.list_split());
        let shown = self.model.chat.shown_place(shows).map(|p| p.id);
        if shown != self.chat_ui.person_for {
            self.chat_ui.person_for = shown.clone();
            let hint = self.model.chat.app().person_hint();
            self.chat_ui
                .person_in
                .update(cx, |s, cx| s.set_placeholder(hint, window, cx));
            let draft = shown
                .map(|id| self.model.chat.draft(&id))
                .unwrap_or_default();
            self.chat_ui
                .person_in
                .update(cx, |s, cx| s.set_value(draft, window, cx));
        }
    }

    /// Connect, with the token typed: it leaves the field once it's sent.
    fn chat_connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let token = self.chat_ui.token_in.read(cx).value().to_string();
        if let Some(f) = self.model.chat_connect(&token) {
            self.send(f);
            self.chat_ui
                .token_in
                .update(cx, |s, cx| s.set_value("", window, cx));
        }
        cx.notify();
    }

    /// Adds who's typed to the place shown, and empties the field.
    fn chat_add_person(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = self.chat_ui.person_for.clone() else {
            return;
        };
        let typed = self.chat_ui.person_in.read(cx).value().to_string();
        if typed.trim().is_empty() {
            return;
        }
        if let Some(f) = self.model.chat_add_person(&place, &typed) {
            self.send(f);
        }
        self.chat_ui
            .person_in
            .update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    /// Settings › Chat apps: a tile per app; or on an app's page, its connect card alone,
    /// or its places as a list page.
    pub(super) fn chat_apps_page(&mut self, cx: &mut Context<Self>) -> Div {
        match self.model.chat.page() {
            PageShows::Tiles => {
                let tiles = self.chat_tiles(cx);
                return self.settings_page("chat-apps-page", "Chat apps", None, vec![tiles]);
            }
            PageShows::Card => {
                let head = self.chat_app_head(cx);
                let card = self.chat_card(cx);
                return self.settings_page_head("chat-apps-page", head, None, vec![card]);
            }
            PageShows::List => {}
        }
        let split = self.list_split();
        let shows = self.model.chat.shows(split);
        let rows = self.model.chat_rows();
        let query = self.list_query(cx);
        let found = (0..rows.len())
            .filter(|&i| popup::finds(&query, &format!("{} {}", rows[i].title, rows[i].line)))
            .collect();
        let (pane_key, pane) = match shows.pane {
            Pane::Overview => ("connection".to_string(), vec![self.chat_card(cx)]),
            Pane::New => ("add".to_string(), self.chat_add_pane(cx)),
            Pane::Item(_) => match self.model.chat.shown_place(shows) {
                Some(place) => (place.id.clone(), self.chat_place_pane(&place, cx)),
                None => (String::new(), Vec::new()),
            },
            Pane::Nothing => (String::new(), Vec::new()),
        };
        let head = Some(self.chat_connection_row(shows.pane == Pane::Overview, cx));
        let action = Some(
            self.icon_button("chat-add", Ico::Plus, "Add")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.chat.pick = Pick::Add;
                    this.model.chat.menu = None;
                    cx.notify();
                }))
                .into_any_element(),
        );
        let title = self.chat_app_head(cx);
        self.list_layout(
            title,
            ListPage {
                id: "chat-apps-page",
                title: "Chat apps",
                action,
                shows,
                found,
                row: Loom::chat_place_row,
                head,
                foot: None,
                pane_key,
                pane,
            },
            cx,
        )
    }

    /// An app's page's head: the way back to the tiles, and the app's name.
    fn chat_app_head(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let back = div()
            .id("chat-apps-back")
            .role(Role::Button)
            .aria_label("Chat apps")
            .size(px(control::ICON))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius::ROW))
            .text_color(p.ink_2)
            .cursor_pointer()
            .soft_hover(transparent_black(), p.hover, Some((p.ink_2, p.ink)))
            .child(Icon::new(Ico::ArrowLeft).small())
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.chat.open_app(None);
                cx.notify();
            }));
        div()
            .min_h(px(control::BUTTON))
            .flex()
            .items_center()
            .gap(px(space::S))
            .child(back)
            .child(
                div()
                    .text_size(px(size::HEADING - 2.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(self.model.chat.app().name()),
            )
            .into_any_element()
    }

    /// The tiles: one per app the instance has, as Spools' Find draws an entry, its mark
    /// in ink on a tile, its name, one quiet line, and Open, or Connect, filled, before
    /// it's connected; outlined in ink once it is. Slack, faded, says it comes later.
    fn chat_tiles(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let mut grid = div().w_full().flex().gap(px(space::M));
        for app in self.model.chat.apps() {
            let (line, connected) = self.model.chat_tile(app);
            let button = self
                .small_button(
                    format!("chat-tile-open-{}", app.key()),
                    if connected { "Open" } else { "Connect" },
                    !connected,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.chat.open_app(Some(app));
                    cx.notify();
                }));
            grid = grid.child(self.chat_tile_box(
                app.key(),
                self.app_tile(app, control::TILE * 0.5),
                app.name(),
                line,
                Some(button.into_any_element()),
                connected,
                false,
            ));
        }
        let slack = div()
            .size(px(control::TILE * 0.5))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius::CARD - 1.0))
            .bg(p.ink)
            .text_color(p.bg)
            .text_size(px(size::BODY))
            .font_weight(FontWeight::SEMIBOLD)
            .child("#")
            .into_any_element();
        grid = grid.child(self.chat_tile_box(
            "slack",
            slack,
            "Slack",
            "Later".into(),
            None,
            false,
            true,
        ));
        grid.into_any_element()
    }

    /// One app's tile.
    #[allow(clippy::too_many_arguments)]
    fn chat_tile_box(
        &self,
        key: &str,
        mark: AnyElement,
        name: &str,
        line: String,
        button: Option<AnyElement>,
        lit: bool,
        faded: bool,
    ) -> AnyElement {
        let p = self.p;
        div()
            .id(SharedString::from(format!("chat-tile-{key}")))
            .flex_1()
            .min_w_0()
            .min_h(px(150.0))
            .p(px(space::L))
            .flex()
            .flex_col()
            .gap(px(space::S + 2.0))
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(if lit { p.ink } else { p.line })
            .bg(self.card_fill())
            .when(faded, |d| d.opacity(0.45))
            .child(mark)
            .child(
                div()
                    .text_size(px(size::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(name.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_3)
                    .line_clamp(2)
                    .child(line),
            )
            .children(button.map(|b| div().flex().child(b)))
            .into_any_element()
    }

    /// A small button with an icon before its words: Add, Open in Discord.
    fn icon_button(&self, id: &'static str, icon: Ico, label: &str) -> Stateful<Div> {
        let p = self.p;
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.to_string())
            .h(px(control::BUTTON_SMALL))
            .px(px(space::M))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(space::S))
            .rounded(px(radius::BUTTON))
            .border_1()
            .border_color(p.line_strong)
            .text_size(px(size::SMALL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.ink)
            .cursor_pointer()
            .soft_hover(transparent_black(), p.hover, None)
            .child(Icon::new(icon).xsmall())
            .child(label.to_string())
    }

    /// An app's mark on a tile in ink, as Spools draws one of its own: its tile, a place's
    /// lead in the list, and the connection's.
    fn app_tile(&self, app: App, size: f32) -> AnyElement {
        let (_, mark) = mark_of(app);
        spools::mark_ink(
            self.p,
            &format!("{}-chat", app.key()),
            Some(mark),
            app.name(),
            size,
        )
        .into_any_element()
    }

    /// The list's first row: the connection, the app with the bot's tag or how it stands.
    fn chat_connection_row(&self, lit: bool, cx: &mut Context<Self>) -> AnyElement {
        let (line, dot) = self.model.chat_connection_row();
        let app = self.model.chat.app();
        self.list_row(
            "chat-connection",
            self.app_tile(app, control::LEAD),
            app.name(),
            line,
            dot,
            lit,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.model.chat.pick = Pick::Connection;
            this.model.chat.menu = None;
            cx.notify();
        }))
        .into_any_element()
    }

    /// A place as a row of the list: the app's mark, its name, its server and agents, a
    /// dot while someone typed to add isn't added, and its state's dot.
    fn chat_place_row(&mut self, ix: usize, picked: bool, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.model.chat_rows().get(ix).cloned() else {
            return div().into_any_element();
        };
        let id = row.id.clone();
        self.list_row_unsaved(
            format!("chat-place-{}", row.id),
            self.app_tile(self.model.chat.app(), control::LEAD),
            row.title,
            row.line,
            row.dot,
            self.model.chat.unsaved(&row.id),
            picked,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.model.chat.pick = Pick::Place(id.clone());
            this.model.chat.menu = None;
            cx.notify();
        }))
        .into_any_element()
    }

    /// The connect card (docs/integrations.md, "Chat apps"): loom's knot tied to the app's mark,
    /// slack and dashed until the bot is connected, then taut; why it's failing; the four
    /// steps; and at its foot Copy prompt, quiet, with Unlink and Disconnect once there's
    /// something to undo.
    fn chat_card(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let app = self.model.chat.app();
        let conn = self.model.chat.conn.clone().unwrap_or_default();
        let taut = conn.state == chat::State::Connected;
        let (_, mark) = mark_of(app);
        let tie = spools::spool_link(
            p,
            &format!("chat-tie/{}", app.key()),
            &format!("{}-chat", app.key()),
            Some(mark),
            app.name(),
            taut,
        );
        let prompt = if app == App::Telegram {
            TELEGRAM_PROMPT
        } else {
            CHAT_PROMPT
        };
        let failing = (conn.state == chat::State::Failing && !conn.error.is_empty()).then(|| {
            div()
                .text_size(px(size::SMALL))
                .text_color(p.bad)
                .line_clamp(3)
                .child(conn.error.clone())
        });
        let mut steps = div().flex().flex_col();
        for (n, s) in self.model.chat_steps().iter().enumerate() {
            steps = steps.child(self.chat_step(n, s, cx));
        }
        let copy = div()
            .id("chat-copy-prompt")
            .role(Role::Button)
            .text_size(px(size::CAPTION))
            .cursor_pointer()
            .soft_ink(p.ink_3, p.ink)
            .child("Copy prompt")
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(prompt.to_string()));
                this.notice = Some((
                    "Copied. Paste it to one of your agents.".into(),
                    Instant::now(),
                    true,
                ));
                cx.notify();
            }));
        let mut ends = div().flex().items_center().gap(px(space::S));
        if conn.you.is_some() {
            ends = ends.child(self.small_button("chat-unlink", "Unlink", false).on_click(
                cx.listener(|this, _, _, cx| {
                    let f = this.model.chat_unlink();
                    this.send(f);
                    cx.notify();
                }),
            ));
        }
        if conn.state != chat::State::Off {
            ends = ends.child(
                self.small_button("chat-disconnect", "Disconnect", false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let f = this.model.chat_disconnect();
                        this.send(f);
                        cx.notify();
                    })),
            );
        }
        div()
            .id("chat-card")
            .w_full()
            .p(px(space::L))
            .flex()
            .flex_col()
            .gap(px(space::S))
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.line)
            .bg(self.card_fill())
            .child(tie)
            .child(
                div()
                    .pt(px(space::XS))
                    .text_size(px(size::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(app.name()),
            )
            .children(failing)
            .child(steps)
            .child(
                div()
                    .min_h(px(control::BUTTON_SMALL))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(space::M))
                    .child(copy)
                    .child(ends),
            )
            .into_any_element()
    }

    /// One step of the connect card: a check in ink once it's done, else its number;
    /// its name; and its end, as `model::chat::steps` says.
    fn chat_step(&mut self, n: usize, s: &chat::StepShown, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let mark = if s.done {
            div()
                .size(px(STEP_DOT))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(p.button)
                .text_color(p.button_ink)
                .child(Icon::new(Ico::Check).xsmall())
        } else {
            div()
                .size(px(STEP_DOT))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(p.line_strong)
                .text_size(px(10.5))
                .text_color(p.ink_2)
                .child((n + 1).to_string())
        };
        let quiet = |words: String, mono: bool| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(size::CAPTION))
                .text_color(p.ink_3)
                .when(mono, |d| d.font_family(crate::prefs::mono_font()))
                .child(words)
                .into_any_element()
        };
        let mut said = None;
        let end: Option<AnyElement> = match &s.end {
            StepEnd::Developers => Some(
                div()
                    .id("chat-developers")
                    .role(Role::Link)
                    .text_size(px(size::CAPTION))
                    .cursor_pointer()
                    .soft_ink(p.ink_3, p.ink)
                    .child(self.model.chat.app().make().1)
                    .on_click({
                        let to = self.model.chat.app().make().0;
                        move |_, _, cx| cx.open_url(to)
                    })
                    .into_any_element(),
            ),
            StepEnd::Token(why) => {
                said = why.clone();
                let going = self.model.chat_connecting();
                Some(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(space::S))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .max_w(px(240.0))
                                .text_size(px(size::SMALL))
                                .child(Input::new(&self.chat_ui.token_in).small().mask_toggle()),
                        )
                        .child(
                            self.small_button(
                                "chat-connect",
                                if going { "Connecting…" } else { "Connect" },
                                true,
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| {
                                    if !this.model.chat_connecting() {
                                        this.chat_connect(window, cx);
                                    }
                                },
                            )),
                        )
                        .into_any_element(),
                )
            }
            StepEnd::Done(words, mono) => Some(quiet(words.clone(), *mono)),
            StepEnd::Invite => {
                let invite = self
                    .model
                    .chat
                    .conn
                    .as_ref()
                    .map(|c| c.invite.clone())
                    .unwrap_or_default();
                Some(
                    self.small_button(
                        "chat-invite",
                        if self.model.chat.app() == App::Telegram {
                            "Add to group"
                        } else {
                            "Invite"
                        },
                        true,
                    )
                    .on_click(move |_, _, cx| cx.open_url(&invite))
                    .into_any_element(),
                )
            }
            StepEnd::Link => Some(
                self.small_button("chat-link", "Link", false)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let f = this.model.chat_link();
                        this.send(f);
                        cx.notify();
                    }))
                    .into_any_element(),
            ),
            StepEnd::Code(code) => Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::XS + 2.0))
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_3)
                    .child("DM it")
                    .child(
                        div()
                            .px(px(5.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(p.raised_2)
                            .font_family(crate::prefs::mono_font())
                            .text_color(p.ink_2)
                            .child(format!("link {code}")),
                    )
                    .into_any_element(),
            ),
            StepEnd::Later => None,
        };
        let wide = matches!(s.end, StepEnd::Token(_));
        div()
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .py(px(space::S + 1.0))
            .when(n > 0, |d| d.border_t_1().border_color(p.line))
            .child(
                div()
                    .min_h(px(control::BUTTON_SMALL - 4.0))
                    .flex()
                    .items_center()
                    .gap(px(space::M))
                    .child(mark)
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(size::BODY - 0.5))
                            .text_color(p.ink)
                            .child(s.step.title(self.model.chat.app())),
                    )
                    .when(!wide, |d| d.child(div().flex_1()))
                    .children(end),
            )
            .when_some(said, |d, why| {
                d.child(
                    div()
                        .pl(px(STEP_DOT + space::M))
                        .text_size(px(size::CAPTION))
                        .text_color(p.bad)
                        .child(why),
                )
            })
            .into_any_element()
    }

    /// Add's pane: each server's channels not linked yet, then the person's direct
    /// messages while they aren't, each with Add; or, with none left, Invite to add the bot
    /// to another server.
    fn chat_add_pane(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.p;
        let add = self.model.chat.addable();
        let invite = self
            .model
            .chat
            .conn
            .as_ref()
            .map(|c| c.invite.clone())
            .unwrap_or_default();
        let telegram = self.model.chat.app() == App::Telegram;
        let mut out = vec![self.pane_head(
            None,
            if telegram {
                "Add a group"
            } else {
                "Add a channel"
            },
            None,
            None,
        )];
        let add_button = |this: &Self, id: String, cx: &mut Context<Self>| {
            let place = id.clone();
            this.small_button(format!("chat-add-{id}"), "Add", false)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(f) = this.model.chat_add_place(&place) {
                        this.send(f);
                    }
                    cx.notify();
                }))
                .into_any_element()
        };
        // Telegram's groups are one list, each by its title; Discord's channels go under their server.
        let mut groups = Vec::new();
        for (guild, channels) in &add.guilds {
            let rows: Vec<AnyElement> = channels
                .iter()
                .map(|(id, name)| {
                    self.row(
                        None,
                        if telegram {
                            name.clone()
                        } else {
                            format!("#{}", name.trim_start_matches('#'))
                        },
                        None,
                        Some(add_button(self, id.clone(), cx)),
                    )
                    .into_any_element()
                })
                .collect();
            if telegram {
                groups.extend(rows);
            } else {
                out.push(self.group(Some(guild), rows));
            }
        }
        if !groups.is_empty() {
            out.push(self.group(None, groups));
        }
        if add.dm {
            let row = self
                .row(
                    Some(self.tile(Ico::MessageCircle)),
                    "Direct messages",
                    None,
                    Some(add_button(self, chat::DM.to_string(), cx)),
                )
                .into_any_element();
            out.push(self.group(None, vec![row]));
        }
        if add.guilds.is_empty() && !add.dm {
            let action = (!invite.is_empty()).then(|| {
                let to = invite.clone();
                self.small_button(
                    "chat-add-invite",
                    if telegram { "Add to group" } else { "Invite" },
                    true,
                )
                .on_click(move |_, _, cx| cx.open_url(&to))
                .into_any_element()
            });
            out.push(self.empty(
                Ico::MessagesSquare,
                if telegram {
                    "Every group is linked"
                } else {
                    "Every channel is linked"
                },
                None,
                action,
            ));
        } else if add.guilds.is_empty() && !invite.is_empty() {
            let to = invite.clone();
            out.push(
                div()
                    .flex()
                    .child(
                        self.small_button(
                            "chat-add-invite",
                            if telegram {
                                "Add the bot to a group"
                            } else {
                                "Add the bot to a server"
                            },
                            false,
                        )
                        .on_click(move |_, _, cx| cx.open_url(&to)),
                    )
                    .into_any_element(),
            );
        }
        let _ = p;
        out
    }

    /// A place's page: its name with Open in Discord; why loom can't work there; its
    /// agents, each its thread, name and `@Name` in its colour, and where `@loom` goes;
    /// who can ask; others' asks' tokens a day; and Remove.
    fn chat_place_pane(&mut self, place: &Place, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.p;
        let link = place.link();
        let words = format!("Open in {}", self.model.chat.app().name());
        let open = (!link.is_empty()).then(|| {
            self.icon_button("chat-open-app", Ico::ExternalLink, &words)
                .on_click(move |_, _, cx| cx.open_url(&link))
                .into_any_element()
        });
        let mut out = vec![self.pane_head(None, place.title(), None, open)];
        if !place.error.is_empty() {
            out.push(
                div()
                    .text_size(px(size::SMALL))
                    .text_color(p.bad)
                    .child(place.error.clone())
                    .into_any_element(),
            );
        }
        out.push(self.chat_agents_group(place, cx));
        out.push(self.chat_people_group(place, cx));
        // Others' asks: what they may spend there a day, and what they've spent today.
        let mut budgets: Vec<(String, String)> = chat::BUDGETS
            .iter()
            .map(|&n| (n.to_string(), chat::budget_words(n)))
            .collect();
        if !chat::BUDGETS.contains(&place.budget) {
            budgets.push((place.budget.to_string(), chat::budget_words(place.budget)));
        }
        let budget = self.chat_picker(
            ChatMenu::Budget,
            chat::budget_words(place.budget),
            budgets,
            &place.budget.to_string(),
            &place.id,
            cx,
        );
        let budget_row = self
            .row(
                None,
                "Tokens a day",
                Some(format!("{} today", crate::model::tokens_short(place.used))),
                Some(budget),
            )
            .into_any_element();
        out.push(self.group(Some("Others' asks"), vec![budget_row]));
        let id = place.id.clone();
        out.push(
            div()
                .flex()
                .child(
                    self.small_button("chat-remove", "Remove", false)
                        .text_color(p.bad)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let f = this.model.chat_remove_place(&id);
                            this.send(f);
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );
        out
    }

    /// A place's Agents: each agent's thread in its colour, its name and its `@Name` tag
    /// in its colour, with an × that takes it out; Add an agent; and where `@loom` goes.
    fn chat_agents_group(&mut self, place: &Place, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let mut rows = Vec::new();
        for (id, name, color) in self.model.chat_place_agents(place) {
            let tint = thread::color(&color, p.dark);
            let outline = self
                .model
                .agent(&id)
                .and_then(|a| a.outline().map(<[(f32, f32)]>::to_vec));
            let strand = thread::strand(
                format!("chat-agent-{}-{id}", place.id),
                Mood::Idle,
                tint,
                outline.as_deref(),
                22.0,
                10.0,
                None,
            );
            let tag = div()
                .h(px(20.0))
                .px(px(6.0))
                .flex()
                .items_center()
                .rounded(px(radius::CHIP))
                .bg(tint.opacity(if p.dark { 0.16 } else { 0.12 }))
                .text_size(px(size::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(tint)
                .child(place.tag(&id, &name));
            let (pl, agent) = (place.id.clone(), id.clone());
            let remove = div()
                .id(SharedString::from(format!("chat-agent-out-{id}")))
                .role(Role::Button)
                .aria_label(format!("Take {name} out"))
                .size(px(control::ICON_SMALL))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::ROW))
                .cursor_pointer()
                .soft_ink(p.ink_3, p.ink)
                .child(Icon::new(Ico::X).xsmall())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(f) = this.model.chat_remove_agent(&pl, &agent) {
                        this.send(f);
                    }
                    cx.notify();
                }));
            rows.push(
                self.row(
                    Some(strand),
                    name,
                    None,
                    Some(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::S))
                            .child(tag)
                            .child(remove)
                            .into_any_element(),
                    ),
                )
                .into_any_element(),
            );
        }
        let others = self.model.chat_other_agents(place);
        if !others.is_empty() {
            let open = self.model.chat.menu == Some(ChatMenu::AddAgent);
            let trigger = div()
                .id("chat-add-agent")
                .role(Role::Button)
                .cursor_pointer()
                .soft_hover(transparent_black(), p.hover, None)
                .child(self.row(Some(self.tile(Ico::Plus)), "Add an agent", None, None))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.chat.menu = if this.model.chat.menu == Some(ChatMenu::AddAgent) {
                        None
                    } else {
                        Some(ChatMenu::AddAgent)
                    };
                    cx.notify();
                }));
            let menu = open.then(|| self.chat_menu(ChatMenu::AddAgent, others, "", &place.id, cx));
            rows.push(self.with_menu(trigger.into_any_element(), menu, px(4.0)));
        }
        let loom = self.chat_picker(
            ChatMenu::Loom,
            self.model.chat_loom_words(place),
            self.model.chat_loom_choices(place),
            &place.loom,
            &place.id,
            cx,
        );
        rows.push(
            self.row(None, "@loom goes to", None, Some(loom))
                .into_any_element(),
        );
        self.group(Some("Agents"), rows)
    }

    /// A place's Who can ask: the person, linked or with the way to link; each of the
    /// others who may, with Remove; a field to add someone; and Everyone else.
    fn chat_people_group(&mut self, place: &Place, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let conn = self.model.chat.conn.clone().unwrap_or_default();
        let mut rows = Vec::new();
        let you = match &conn.you {
            Some(you) => self.row(
                Some(avatar(p, you, control::LEAD - 6.0).into_any_element()),
                "You",
                Some(you.shown().to_string()),
                Some(
                    div()
                        .text_size(px(size::SMALL))
                        .text_color(p.ok)
                        .child("Linked")
                        .into_any_element(),
                ),
            ),
            None => {
                let end = match conn.code_now(crate::model::now_ms()) {
                    Some(code) => div()
                        .flex()
                        .items_center()
                        .gap(px(space::XS + 2.0))
                        .text_size(px(size::CAPTION))
                        .text_color(p.ink_3)
                        .child("DM it")
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .bg(p.raised_2)
                                .font_family(crate::prefs::mono_font())
                                .text_color(p.ink_2)
                                .child(format!("link {code}")),
                        )
                        .into_any_element(),
                    None => self
                        .small_button("chat-you-link", "Link", false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let f = this.model.chat_link();
                            this.send(f);
                            cx.notify();
                        }))
                        .into_any_element(),
                };
                self.row(
                    Some(self.tile(Ico::CircleUserRound)),
                    "You",
                    None,
                    Some(end),
                )
            }
        };
        rows.push(you.into_any_element());
        for (n, who) in place.people.iter().enumerate() {
            let pl = place.id.clone();
            let remove = self
                .small_button(format!("chat-person-out-{n}"), "Remove", false)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(f) = this.model.chat_remove_person(&pl, n) {
                        this.send(f);
                    }
                    cx.notify();
                }));
            rows.push(
                self.row(
                    Some(avatar(p, who, control::LEAD - 6.0).into_any_element()),
                    who.shown().to_string(),
                    None,
                    Some(remove.into_any_element()),
                )
                .into_any_element(),
            );
        }
        let add = self
            .small_button("chat-person-add", "Add", false)
            .on_click(cx.listener(|this, _, window, cx| this.chat_add_person(window, cx)));
        rows.push(
            div()
                .flex()
                .items_center()
                .gap(px(space::M))
                .px(px(space::L))
                .py(px(space::S + 2.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(size::SMALL))
                        .child(Input::new(&self.chat_ui.person_in).small()),
                )
                .child(add)
                .into_any_element(),
        );
        let everyone = self.chat_picker(
            ChatMenu::Everyone,
            place.everyone.words().to_string(),
            [Everyone::Reads, Everyone::Ignored]
                .iter()
                .map(|e| (e.key().to_string(), e.words().to_string()))
                .collect(),
            place.everyone.key(),
            &place.id,
            cx,
        );
        rows.push(
            self.row(
                Some(self.tile(Ico::Users)),
                "Everyone else",
                None,
                Some(everyone),
            )
            .into_any_element(),
        );
        self.group(Some("Who can ask"), rows)
    }

    /// A choice from a menu, as a button with what's picked and a chevron, and its menu
    /// under it while it's open.
    fn chat_picker(
        &mut self,
        which: ChatMenu,
        now: String,
        choices: Vec<(String, String)>,
        picked: &str,
        place: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p;
        let id = match which {
            ChatMenu::Loom => "chat-loom",
            ChatMenu::AddAgent => "chat-agent",
            ChatMenu::Everyone => "chat-everyone",
            ChatMenu::Budget => "chat-budget",
        };
        let button = div()
            .id(id)
            .role(Role::Button)
            .aria_label(now.clone())
            .h(px(control::BUTTON_SMALL))
            .max_w(px(PICKER_MOST))
            .px(px(space::M))
            .flex()
            .items_center()
            .gap(px(space::S))
            .rounded(px(radius::BUTTON))
            .border_1()
            .border_color(p.line_strong)
            .cursor_pointer()
            .text_size(px(size::SMALL))
            .text_color(p.ink)
            .soft_hover(transparent_black(), p.hover, None)
            .child(div().min_w_0().truncate().child(now))
            .child(
                div()
                    .text_color(p.ink_3)
                    .child(Icon::new(Ico::ChevronDown).xsmall()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.chat.menu = if this.model.chat.menu == Some(which) {
                    None
                } else {
                    Some(which)
                };
                cx.notify();
            }));
        let menu = (self.model.chat.menu == Some(which))
            .then(|| self.chat_menu(which, choices, picked, place, cx));
        self.with_menu(
            button.into_any_element(),
            menu,
            px(control::BUTTON_SMALL + 4.0),
        )
    }

    /// `trigger` with `menu`, while it's open, under its right edge, `under` down.
    fn with_menu(
        &self,
        trigger: AnyElement,
        menu: Option<AnyElement>,
        under: Pixels,
    ) -> AnyElement {
        div()
            .relative()
            .child(trigger)
            .when_some(menu, |d, menu| {
                d.child(
                    div().absolute().top(under).right_0().child(deferred(
                        anchored()
                            .anchor(Anchor::TopRight)
                            .snap_to_window_with_margin(px(space::S))
                            .child(menu),
                    )),
                )
            })
            .into_any_element()
    }

    /// A menu's choices, the one picked with a check; a pick changes the place.
    fn chat_menu(
        &self,
        which: ChatMenu,
        choices: Vec<(String, String)>,
        picked: &str,
        place: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p;
        let mut list = div()
            .id("chat-menu")
            .occlude()
            .w(px(layout::MENU))
            .max_h(px(MENU_MOST))
            .overflow_y_scroll()
            .p(px(space::XS))
            .flex()
            .flex_col()
            .bg(p.raised)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.model.chat.menu = None;
                cx.notify();
            }));
        for (n, (value, name)) in choices.into_iter().enumerate() {
            let on = value == picked;
            let place = place.to_string();
            list = list.child(
                div()
                    .id(SharedString::from(format!("chat-menu-{n}")))
                    .role(Role::MenuItem)
                    .aria_label(name.clone())
                    .flex()
                    .items_center()
                    .gap(px(space::M))
                    .px(px(space::M))
                    .py(px(space::S))
                    .rounded(px(radius::ROW))
                    .cursor_pointer()
                    .text_size(px(size::SMALL))
                    .text_color(p.ink)
                    .soft_hover(transparent_black(), p.hover, None)
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .when(on, |d| {
                        d.child(
                            div()
                                .text_color(p.ink_2)
                                .child(Icon::new(Ico::Check).xsmall()),
                        )
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.chat.menu = None;
                        let f = match which {
                            ChatMenu::Loom => this.model.chat_set_loom(&place, &value),
                            ChatMenu::AddAgent => this.model.chat_add_agent(&place, &value),
                            ChatMenu::Everyone => {
                                let e = if value == Everyone::Ignored.key() {
                                    Everyone::Ignored
                                } else {
                                    Everyone::Reads
                                };
                                this.model.chat_set_everyone(&place, e)
                            }
                            ChatMenu::Budget => value
                                .parse()
                                .ok()
                                .and_then(|n| this.model.chat_set_budget(&place, n)),
                        };
                        if let Some(f) = f {
                            this.send(f);
                        }
                        cx.notify();
                    })),
            );
        }
        list.into_any_element()
    }
}
