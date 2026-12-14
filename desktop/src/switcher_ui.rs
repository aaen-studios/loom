//! The keyboard shortcuts on screen (docs/chat.md, "Keyboard shortcuts"): the quick switcher,
//! Ctrl+K, a wide palette in the middle of the window over a scrim, and the list of
//! shortcuts, Ctrl+/, a narrow popup. What they find and where a row goes is the model's
//! (`model/switcher.rs`, `model/shortcuts.rs`); this draws them and does what's picked.

use super::*;
use crate::model::shortcuts;
use crate::model::switcher::{Act, Jump, Row as SwitchRow};

/// How wide the switcher is at the most, and the shortcut list.
const SWITCHER_W: f32 = 600.0;
const KEYS_W: f32 = 360.0;

gpui_kit::actions!(
    loom_keys,
    [
        QuickSwitch,
        ShowShortcuts,
        NextAgent,
        PreviousAgent,
        NewAgent,
        WriteMessage,
        StopReply,
        OpenSettings
    ]
);

/// The app's shortcuts, as keys: everywhere in the window, and in the composer and every
/// field too, where they're bound again for the fields' key context so they win over a
/// field's own (⌥⌘↑ adds a caret above on a Mac, Ctrl+. is a code editor's).
pub fn app_key_bindings() -> Vec<KeyBinding> {
    fn both<A: Action + Clone>(out: &mut Vec<KeyBinding>, keys: &'static str, a: A) {
        out.push(KeyBinding::new(keys, a.clone(), None));
        out.push(KeyBinding::new(keys, a, Some(INPUT_KEYS)));
    }
    let mac = cfg!(target_os = "macos");
    let pick = |on_mac: &'static str, elsewhere: &'static str| if mac { on_mac } else { elsewhere };
    let mut out = Vec::new();
    both(&mut out, pick("cmd-k", "ctrl-k"), QuickSwitch);
    both(&mut out, pick("cmd-/", "ctrl-/"), ShowShortcuts);
    both(&mut out, pick("alt-cmd-down", "alt-down"), NextAgent);
    both(&mut out, pick("alt-cmd-up", "alt-up"), PreviousAgent);
    both(&mut out, pick("cmd-n", "ctrl-n"), NewAgent);
    both(&mut out, pick("cmd-l", "ctrl-l"), WriteMessage);
    both(&mut out, pick("cmd-.", "ctrl-."), StopReply);
    both(&mut out, pick("cmd-,", "ctrl-,"), OpenSettings);
    out
}

/// Binds the app's shortcuts (`app_key_bindings`).
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys(app_key_bindings());
}

/// The key context of the composer and every field (GPUI Kit's `Input`).
pub(super) const INPUT_KEYS: &str = "Input";

/// The quick switcher while it's open: the row that's lit, by where it goes, so the
/// light stays on it as rows come and go around it. None is the first row.
#[derive(Clone, Debug, Default)]
pub(super) struct Switcher {
    pub lit: Option<Jump>,
}

/// The place in the switcher's list of the row at `at` among its rows: each group's
/// title is a child of the list before its rows, and "Nothing found" before the search
/// over every chat when there are no groups.
fn switch_child(sections: &[crate::model::switcher::Section], at: usize) -> usize {
    let mut rows = 0;
    for (g, sec) in sections.iter().enumerate() {
        if at < rows + sec.rows.len() {
            return at + g + 1;
        }
        rows += sec.rows.len();
    }
    at + sections.len().max(1)
}

/// A key in the switcher's search.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum SwitchKey {
    Up,
    Down,
    Take,
    Shut,
}

impl Loom {
    /// The perf build's look at them without the keys, which can't be sent to a window
    /// that isn't focused (`LOOM_OPEN=switcher` or `shortcuts`): opened once, as soon as
    /// a chat shows. `shop` opens Spools' Shop tab, `shop:AUTHOR/NAME` that package in it
    /// and `publish` Publish… over it, as their clicks would, `chat-apps` Settings ›
    /// Chat apps, `server` This server, and `counts` What's sent over it.
    pub(super) fn sample_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !cfg!(feature = "perf") || self.keys_sampled || !self.keys_work() {
            return;
        }
        let Ok(open) = std::env::var("LOOM_OPEN") else {
            return;
        };
        if self.model.conversation().is_none() || !self.model.chat_known() {
            return;
        }
        self.keys_sampled = true;
        match open.as_str() {
            "switcher" => self.toggle_switcher(window, cx),
            "shortcuts" => self.toggle_keys(window, cx),
            "shop" => self.open(Screen::Shop, cx),
            "chat-apps" => self.open(Screen::ChatApps, cx),
            "chat-apps:discord" | "chat-apps:telegram" => {
                self.open(Screen::ChatApps, cx);
                self.model.chat.open_app(Some(crate::model::chat::App::of(
                    &open["chat-apps:".len()..],
                )));
            }
            "server" => self.open(Screen::Server, cx),
            "settings" => self.open(Screen::QuickSettings, cx),
            "edit-agent" => self.open_edit_agent(window, cx),
            "counts" => {
                self.open(Screen::Server, cx);
                self.show_counts(cx);
            }
            "publish" => {
                self.open(Screen::Shop, cx);
                self.open_publish(cx);
            }
            other => {
                if let Some(name) = other.strip_prefix("shop:") {
                    self.open_shop_package(name, cx);
                }
            }
        }
    }

    /// Whether the app's shortcuts work now: in the app, not while signing in or
    /// before there's one. Search at the open sidebar's top asks it too, as it opens
    /// what Ctrl+K does.
    pub(super) fn keys_work(&self) -> bool {
        self.scene.0 == "app" && self.model.conn != Some(Conn::SignedOut)
    }

    /// The root's handlers for the shortcuts.
    pub(super) fn on_app_keys(&self, d: Div, cx: &mut Context<Self>) -> Div {
        d.capture_action(cx.listener(|this, _: &Escape, _, cx| {
            if this.model.whatsnew.open {
                cx.stop_propagation();
                this.close_whatsnew(cx);
            }
        }))
        .on_action(cx.listener(|this, _: &QuickSwitch, window, cx| {
            if this.keys_work() {
                this.toggle_switcher(window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &ShowShortcuts, window, cx| {
            if this.keys_work() {
                this.toggle_keys(window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &NextAgent, _, cx| {
            if this.keys_work() {
                this.step_side(1, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &PreviousAgent, _, cx| {
            if this.keys_work() {
                this.step_side(-1, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &NewAgent, window, cx| {
            if this.keys_work() {
                this.shut_keys_popups(window, cx);
                this.open(Screen::NewAgent, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &WriteMessage, window, cx| {
            if this.keys_work() {
                this.write_message(window, cx);
            }
        }))
        .on_action(cx.listener(|this, _: &StopReply, _, _| {
            // As the composer's stop button does.
            if this.keys_work() {
                for f in this.model.cancel() {
                    this.send(f);
                }
            }
        }))
        .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
            if !this.keys_work() {
                return;
            }
            this.shut_keys_popups(window, cx);
            if this.popup.is_some_and(|s| !is_server(s)) {
                this.dismiss_settings(cx);
            } else {
                let last = this.settings_last;
                this.open(last, cx);
            }
        }))
    }

    /// Shuts the switcher and the shortcut list, if either is open.
    fn shut_keys_popups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.switcher.is_some() || self.keys_open {
            self.switcher = None;
            self.keys_open = false;
            window.focus(&self.keys, cx);
            cx.notify();
        }
    }

    /// Alt+↓ and Alt+↑: the next or the previous agent or group chat, as the sidebar
    /// lists them.
    fn step_side(&mut self, by: i32, cx: &mut Context<Self>) {
        match self.model.side_step(by) {
            Some(model::SideItem::Agent(a)) => self.select(a, cx),
            Some(model::SideItem::Room(r)) => self.open_room(r, cx),
            None => {}
        }
    }

    /// Ctrl+L: the composer, ready to type in, the chat's place shown if it wasn't.
    fn write_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shut_keys_popups(window, cx);
        self.popup = None;
        if self.screen != Screen::Chat {
            self.model.editing = None;
            self.screen = Screen::Chat;
        }
        self.focus_composer = true;
        self.composer.update(cx, |c, cx| c.focus(window, cx));
        cx.notify();
    }

    /// Ctrl+K opens the switcher, empty, and shuts it again.
    pub(super) fn toggle_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.switcher.is_some() {
            self.close_switcher(window, cx);
            return;
        }
        self.keys_open = false;
        self.menu = None;
        self.ctx = None;
        self.switcher = Some(Switcher::default());
        self.model.switch_search("");
        self.model.switch.pages = self.switch_pages();
        for f in self.model.load_switch_items() {
            self.send(f);
        }
        self.model.switch.recent = self
            .prefs
            .switch_recent
            .iter()
            .filter_map(|k| Jump::from_key(k))
            .collect();
        self.switch_in.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        self.switch_scroll.scroll_to_item(0);
        cx.notify();
    }

    pub(super) fn close_switcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.switcher = None;
        self.focus_composer = true;
        self.keep_composer_focused(window, cx);
        cx.notify();
    }

    /// What's typed in the switcher changed: the first row is lit, and the messages
    /// are asked for once typing pauses.
    pub(super) fn switch_typed(&mut self, cx: &mut Context<Self>) {
        if let Some(s) = self.switcher.as_mut() {
            s.lit = None;
        }
        self.switch_scroll.scroll_to_item(0);
        let query = self.switch_in.read(cx).value().to_string();
        if query.trim().chars().count() < 2 {
            self.model.switch_search("");
            cx.notify();
            return;
        }
        self.switch_gen += 1;
        let gen = self.switch_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(150))
                .await;
            let _ = this.update(cx, |loom, cx| {
                if loom.switch_gen != gen || loom.switcher.is_none() {
                    return;
                }
                if let Some(f) = loom.model.switch_search(&query) {
                    loom.send(f);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn switch_key(
        &mut self,
        key: SwitchKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(lit) = self.switcher.as_ref().map(|s| s.lit.clone()) else {
            return;
        };
        cx.stop_propagation();
        let query = self.switch_in.read(cx).value().to_string();
        let jumps = self.model.switcher_jumps(&query);
        let n = jumps.len();
        let at = Model::lit_place(&jumps, lit.as_ref());
        match key {
            SwitchKey::Shut => self.close_switcher(window, cx),
            SwitchKey::Up | SwitchKey::Down if n > 0 => {
                let to = if key == SwitchKey::Down {
                    (at + 1) % n
                } else {
                    (at + n - 1) % n
                };
                let sections = self.model.switcher(&query);
                self.switch_scroll
                    .scroll_to_item(switch_child(&sections, to));
                self.switcher = Some(Switcher {
                    lit: jumps.get(to).cloned(),
                });
                cx.notify();
            }
            SwitchKey::Take => {
                if let Some(j) = jumps.get(at).cloned() {
                    self.take_jump(j, window, cx);
                }
            }
            _ => {}
        }
    }

    /// The pages the switcher opens, as the settings popup lists them under its
    /// headings, then the server's, each with what's on it.
    fn switch_pages(&self) -> Vec<model::switcher::Page> {
        let page = |(id, _, name, screen): settings::Page, place: String| model::switcher::Page {
            id: id.into(),
            name: name.into(),
            place,
            words: settings::page_words(screen).into(),
        };
        let mut out: Vec<model::switcher::Page> = settings::settings_groups()
            .into_iter()
            .flat_map(|(head, pages)| {
                let place = match head {
                    Some(h) => format!("Settings · {h}"),
                    None => "Settings".into(),
                };
                pages.into_iter().map(move |p| (p, place.clone()))
            })
            .map(|(p, place)| page(p, place))
            .collect();
        out.extend(
            self.popup_pages(true)
                .into_iter()
                .map(|p| page(p, "Server".into())),
        );
        out
    }

    /// A page's icon and where it opens, by its id.
    fn switch_page(&self, id: &str) -> Option<(Ico, Screen)> {
        settings::settings_groups()
            .into_iter()
            .flat_map(|(_, pages)| pages)
            .chain(self.popup_pages(true))
            .find(|p| p.0 == id)
            .map(|(_, ico, _, screen)| (ico, screen))
    }

    /// Goes where a row of the switcher goes, and shuts it.
    fn take_jump(&mut self, jump: Jump, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.switch_in.read(cx).value().trim().to_string();
        self.close_switcher(window, cx);
        if jump.key().is_some() {
            self.model.switch_seen(&jump);
            self.prefs.switch_recent = self
                .model
                .switch
                .recent
                .iter()
                .filter_map(Jump::key)
                .collect();
            self.prefs.save(&data_dir());
        }
        match jump {
            Jump::Page(id) => {
                if let Some((_, screen)) = self.switch_page(&id) {
                    self.open(screen, cx);
                }
            }
            Jump::AgentPage {
                agent,
                page: model::switcher::AgentPage::Edit,
            } => {
                self.edit_profile(agent, window, cx);
            }
            Jump::AgentPage {
                agent,
                page: model::switcher::AgentPage::Memory,
            } => {
                self.select(agent, cx);
                self.open_memory(cx);
            }
            Jump::AgentPage {
                agent,
                page: model::switcher::AgentPage::Activity,
            } => {
                self.select(agent, cx);
                self.open_activity(cx);
            }
            // Each on its page, picked, as a click in the page's list picks it.
            Jump::Skill(name) => {
                self.open(Screen::Skills, cx);
                if let Some(k) = self.model.skills.iter().find(|k| k.name == name).cloned() {
                    self.proposal_open = None;
                    self.skill_open = Some(Some(k.name.clone()));
                    self.fill_skill(&k, window, cx);
                }
            }
            Jump::Routine(id) => {
                self.open(Screen::Routines, cx);
                if let Some(r) = self.model.routines.iter().find(|r| r.id == id).cloned() {
                    self.open_routine(&r, window, cx);
                }
            }
            Jump::Secret(name) => {
                self.open(Screen::Secrets, cx);
                // Every kind's pill, so the list shows it.
                self.model.vault.pill = 0;
                self.model.vault.open = Some(Some(name));
            }
            Jump::Act(act) => self.take_act(act, window, cx),
            Jump::App(id) => self.show_app(&id, cx),
            Jump::Agent(a) => self.select(a, cx),
            Jump::Room(r) => self.open_room(r, cx),
            Jump::Task(t) => self.open_task(Some(t), cx),
            Jump::Thread {
                agent,
                conversation,
            } => {
                self.model.show_task(None);
                self.open_thread(&agent, &conversation, cx)
            }
            Jump::Message {
                conversation,
                message,
            } => self.open_search_hit(&conversation, &message, window, cx),
            Jump::SearchAll => {
                self.search_in
                    .update(cx, |s, cx| s.set_value(query.clone(), window, cx));
                if let Some(f) = self.model.search(&query) {
                    self.send(f);
                }
                self.search_all(window, cx);
            }
        }
    }

    pub(super) fn open_search_hit(
        &mut self,
        conversation: &str,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(to) = self.model.jump_for(conversation) else {
            return;
        };
        self.bar.opened_narrow = false;
        if self.model.conversation().as_deref() != Some(conversation) {
            self.take_jump(to, window, cx);
        }
        self.jumping = Some(message.to_owned());
        self.jump_on(cx);
    }

    /// Does one of the switcher's actions, as its shortcut or its button does it.
    fn take_act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let theme = |t: crate::prefs::Theme| move |p: &mut Prefs| p.theme = t;
        match act {
            Act::NewAgent => self.open(Screen::NewAgent, cx),
            Act::NewRoom => self.new_room(None, window, cx),
            Act::WriteMessage => self.write_message(window, cx),
            Act::StopReply => {
                for f in self.model.cancel() {
                    self.send(f);
                }
            }
            Act::Settings => {
                let last = self.settings_last;
                self.open(last, cx);
            }
            Act::Shortcuts => self.toggle_keys(window, cx),
            Act::Search => self.search_all(window, cx),
            Act::FindInChat => self.open_find(window, cx),
            Act::Sidebar => self.toggle_bar(window, cx),
            Act::Pinned => self.toggle_pins(window, cx),
            Act::Dark => self.set_prefs(theme(crate::prefs::Theme::Dark), window, cx),
            Act::Light => self.set_prefs(theme(crate::prefs::Theme::Light), window, cx),
            Act::SystemTheme => self.set_prefs(theme(crate::prefs::Theme::System), window, cx),
            Act::WhatsNew => self.show_whatsnew(cx),
        }
    }

    /// Ctrl+/ opens the shortcut list, and shuts it again.
    pub(super) fn toggle_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.keys_open {
            self.close_keys(window, cx);
            return;
        }
        self.switcher = None;
        self.menu = None;
        self.ctx = None;
        self.keys_open = true;
        self.keys_in.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn close_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.keys_open = false;
        self.focus_composer = true;
        self.keep_composer_focused(window, cx);
        cx.notify();
    }

    /// The scrim over the window that a popup of the shortcuts sits on: it takes the
    /// pointer, and a click on it shuts what's open.
    fn keys_scrim(&self, top: f32, card: impl IntoElement) -> Div {
        let mut scrim = self.p.bg;
        scrim.a = 0.7;
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(top))
            .px(px(space::L))
            .bg(scrim)
            .child(card)
    }

    /// A search field at a popup's top, its arrows, Enter and Esc going to `key`.
    fn keys_field(
        &self,
        state: &Entity<InputState>,
        key: fn(&mut Loom, SwitchKey, &mut Window, &mut Context<Loom>),
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(space::S))
            .px(px(space::L))
            .py(px(space::M))
            .border_b_1()
            .border_color(p.line)
            .child(Icon::new(IconName::Search).small().text_color(p.ink_3))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .capture_action(cx.listener(move |this, _: &MoveUp, window, cx| {
                        key(this, SwitchKey::Up, window, cx)
                    }))
                    .capture_action(cx.listener(move |this, _: &MoveDown, window, cx| {
                        key(this, SwitchKey::Down, window, cx)
                    }))
                    .capture_action(cx.listener(move |this, _: &Enter, window, cx| {
                        key(this, SwitchKey::Take, window, cx)
                    }))
                    .capture_action(cx.listener(move |this, _: &Escape, window, cx| {
                        key(this, SwitchKey::Shut, window, cx)
                    }))
                    .child(Input::new(state).appearance(false)),
            )
    }

    /// Keys as the list and the switcher show them, on the right of a row.
    fn keys_label(&self, keys: String) -> Div {
        div()
            .flex_none()
            .text_size(px(size::CAPTION))
            .text_color(self.p.ink_3)
            .child(keys)
    }

    /// The quick switcher (render A): the search at its top, then with nothing typed
    /// Recent and Actions, and typed Agents, Chats, Settings, Actions and Messages, each
    /// with how many it found, and "Search every chat for “…”" last; its foot says the
    /// keys.
    pub(super) fn switcher_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let s = self.switcher.clone()?;
        let p = self.p;
        let query = self.switch_in.read(cx).value().to_string();
        let q = query.trim().to_string();
        let sections = self.model.switcher(&query);
        // Worked out from the rows drawn now, every frame, so the light is never on a
        // row from what was typed before.
        let lit = Model::lit_place(&self.model.switcher_jumps(&query), s.lit.as_ref());
        let wh = window.viewport_size().height.as_f32();
        let mut list = div()
            .id("switcher-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.switch_scroll)
            .flex()
            .flex_col()
            .p(px(space::S));
        let now = chrono::Utc::now().timestamp_millis();
        let mut at = 0;
        for sec in &sections {
            let count = if q.is_empty() || matches!(q.as_str(), ">" | "@") {
                String::new()
            } else if sec.found > sec.rows.len() {
                format!("{} of {}", sec.rows.len(), sec.found)
            } else {
                sec.found.to_string()
            };
            list = list.child(
                div()
                    .flex()
                    .justify_between()
                    .px(px(space::M))
                    .pt(px(if at == 0 { space::XS } else { space::M }))
                    .pb(px(space::XS))
                    .text_size(px(size::CAPTION))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink_3)
                    .child(sec.group.title())
                    .child(count),
            );
            for row in &sec.rows {
                list = list.child(self.switcher_row(row, at, at == lit, now, cx));
                at += 1;
            }
        }
        if sections.is_empty() && !q.is_empty() {
            list = list.child(
                div()
                    .px(px(space::M))
                    .py(px(space::S))
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_3)
                    .child("Nothing found"),
            );
        }
        if Model::searches_all(&query) {
            let search = if cfg!(target_os = "macos") {
                "⌘⇧F"
            } else {
                "Ctrl+Shift+F"
            };
            let i = at;
            list = list.child(
                self.switch_frame(
                    SharedString::from("switch-all"),
                    Jump::SearchAll,
                    i == lit,
                    cx,
                )
                .mt(px(space::XS))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.take_jump(Jump::SearchAll, window, cx)
                }))
                .child(
                    self.switch_glyph(
                        Icon::new(IconName::Search)
                            .small()
                            .text_color(p.ink_3)
                            .into_any_element(),
                    ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(p.ink_2)
                        .child(format!("Search every chat for “{q}”")),
                )
                .child(self.keycaps(search)),
            );
        }
        let foot = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(space::L))
            .px(px(space::L))
            .py(px(space::S))
            .border_t_1()
            .border_color(p.line)
            .overflow_hidden()
            .text_size(px(size::CAPTION))
            .text_color(p.ink_3)
            .child("↑↓ choose")
            .child("Enter open")
            .when(q.is_empty(), |d| d.child("> actions").child("@ agents"))
            .child("Esc close");
        let card = div()
            .id("switcher")
            .occlude()
            .w_full()
            .max_w(px(SWITCHER_W))
            .max_h(px((wh * 0.7).max(240.0)))
            .flex()
            .flex_col()
            .bg(p.raised)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD))
            .overflow_hidden()
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close_switcher(window, cx)))
            .child(self.keys_field(&self.switch_in.clone(), Loom::switch_key, cx))
            .child(list)
            .child(foot);
        Some(self.keys_scrim((wh * 0.14).max(space::L), card))
    }

    /// A row's frame in the switcher, lit or not. There's one light, which the arrows
    /// and the pointer both move, at once and without a fade: moving the pointer onto a
    /// row lights it, and a pointer resting where the rows change under it lights none.
    fn switch_frame(
        &self,
        id: SharedString,
        jump: Jump,
        lit: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.p;
        div()
            .id(id)
            .role(Role::MenuItem)
            .flex()
            .items_center()
            .gap(px(space::M))
            .px(px(space::M))
            .py(px(space::S))
            .rounded(px(radius::ROW))
            .text_size(px(size::BODY))
            .cursor_pointer()
            .when(lit, |d| d.bg(p.active))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if let Some(s) = this.switcher.as_mut() {
                    if s.lit.as_ref() != Some(&jump) {
                        s.lit = Some(jump.clone());
                        cx.notify();
                    }
                }
            }))
    }

    /// The glyph at a row's left, in its column.
    fn switch_glyph(&self, glyph: AnyElement) -> Div {
        div()
            .w(px(20.0))
            .flex_none()
            .flex()
            .justify_center()
            .child(glyph)
    }

    /// Keys as small caps on the right of a row: Ctrl, Shift, F, or ⌘, ⇧, F on a Mac.
    fn keycaps(&self, keys: &str) -> Div {
        let p = self.p;
        let caps: Vec<String> = if keys.contains('+') {
            keys.split('+').map(String::from).collect()
        } else {
            // A Mac's: each held key's sign, then the key.
            let held = keys
                .chars()
                .take_while(|c| "⌘⌥⇧⌃".contains(*c))
                .collect::<Vec<_>>();
            let rest: String = keys.chars().skip(held.len()).collect();
            held.into_iter()
                .map(String::from)
                .chain((!rest.is_empty()).then_some(rest))
                .collect()
        };
        let mut row = div().flex_none().flex().gap(px(3.0));
        for c in caps {
            row = row.child(
                div()
                    .px(px(4.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(p.line_strong)
                    .text_size(px(size::CAPTION - 1.0))
                    .line_height(px(16.0))
                    .text_color(p.ink_3)
                    .child(c),
            );
        }
        row
    }

    /// A row's title with the letters that were found in it marked.
    fn marked_title(&self, row: &SwitchRow) -> StyledText {
        let marked = HighlightStyle {
            color: Some(self.p.ink),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        };
        StyledText::new(row.title.clone())
            .with_highlights(row.marks.iter().map(|r| (r.clone(), marked)))
    }

    fn switcher_row(
        &self,
        row: &SwitchRow,
        i: usize,
        lit: bool,
        now: i64,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.p;
        let agent = row.agent.as_deref().and_then(|a| self.model.agent(a));
        let tint = agent
            .map(|a| thread::color(&a.color, p.dark))
            .unwrap_or(p.ink_3);
        let icon = |ico: Ico| {
            Icon::new(ico)
                .small()
                .text_color(p.ink_3)
                .into_any_element()
        };
        let glyph = match (&row.jump, agent) {
            (Jump::Page(id), _) => icon(self.switch_page(id).map_or(Ico::Settings, |(i, _)| i)),
            // A skill, a routine or a secret with its page's icon.
            (Jump::Skill(_), _) => icon(
                self.switch_page("pop-skills")
                    .map_or(Ico::BookOpen, |(i, _)| i),
            ),
            (Jump::Routine(_), _) => icon(
                self.switch_page("pop-routines")
                    .map_or(Ico::Clock, |(i, _)| i),
            ),
            (Jump::Secret(_), _) => icon(
                self.switch_page("pop-secrets")
                    .map_or(Ico::KeyRound, |(i, _)| i),
            ),
            (Jump::Act(act), _) => icon(match act {
                Act::NewAgent => Ico::Plus,
                Act::NewRoom => Ico::Users,
                Act::WriteMessage => Ico::Pencil,
                Act::StopReply => Ico::Square,
                Act::Settings => Ico::Settings,
                Act::Shortcuts => Ico::Keyboard,
                Act::Search => Ico::Search,
                Act::FindInChat => Ico::Search,
                Act::Sidebar => Ico::PanelLeft,
                Act::Pinned => Ico::Pin,
                Act::Dark => Ico::Moon,
                Act::Light => Ico::Sun,
                Act::SystemTheme => Ico::Monitor,
                Act::WhatsNew => Ico::Sparkles,
            }),
            // An app's icon on its tile, in its agent's colour.
            (Jump::App(id), _) => super::apps_ui::app_tile(
                self.model
                    .apps
                    .list
                    .iter()
                    .flatten()
                    .find(|a| a.id == *id)
                    .map(|a| a.icon_ops.clone())
                    .unwrap_or_default(),
                tint,
                p,
                20.0,
                5.0,
                12.0,
            )
            .into_any_element(),
            (Jump::Room(_), _) | (_, None) => icon(Ico::Users),
            (_, Some(a)) => crate::loops::agent(a, Mood::Idle, tint, (20., 20.), None),
        };
        let when = (row.at > 0).then(|| model::ago(now - row.at));
        let jump = row.jump.clone();
        let base = self
            .switch_frame(
                SharedString::from(format!("switch-{i}")),
                row.jump.clone(),
                lit,
                cx,
            )
            .aria_label(row.title.clone())
            .on_click(
                cx.listener(move |this, _, window, cx| this.take_jump(jump.clone(), window, cx)),
            )
            .child(self.switch_glyph(glyph));
        let line = |text: String| {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(size::SMALL))
                .text_color(p.ink_3)
                .child(text)
        };
        match &row.jump {
            Jump::Agent(_) | Jump::App(_) => base
                .child(
                    div()
                        .flex_none()
                        .max_w(relative(0.5))
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(self.marked_title(row)),
                )
                .child(line(row.line.clone())),
            Jump::Room(_) | Jump::Task(_) | Jump::Thread { .. } => base
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(space::XS))
                        .child(
                            div()
                                .flex_none()
                                .max_w(relative(0.7))
                                .truncate()
                                .text_color(p.ink)
                                .child(self.marked_title(row)),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(size::SMALL))
                                .text_color(p.ink_3)
                                .child(format!("· {}", row.line)),
                        ),
                )
                .when_some(when, |d, w| d.child(self.keys_label(w))),
            Jump::Page(_)
            | Jump::AgentPage { .. }
            | Jump::Skill(_)
            | Jump::Routine(_)
            | Jump::Secret(_) => base
                .child(
                    div()
                        .flex_none()
                        .max_w(relative(0.6))
                        .truncate()
                        .text_color(p.ink)
                        .child(self.marked_title(row)),
                )
                .child(line(row.line.clone())),
            Jump::Act(_) => base
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(p.ink)
                        .child(self.marked_title(row)),
                )
                .when(!row.keys.is_empty(), |d| d.child(self.keycaps(&row.keys))),
            Jump::Message { .. } | Jump::SearchAll => base.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(size::SMALL))
                            .text_color(p.ink_2)
                            .child(self.marked_title(row)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(size::CAPTION))
                            .text_color(p.ink_3)
                            .child(match &when {
                                Some(w) => format!("{} · {w}", row.line),
                                None => row.line.clone(),
                            }),
                    ),
            ),
        }
    }

    /// The shortcut list's keys: Esc shuts it; the rest is the field's.
    fn keys_key(&mut self, key: SwitchKey, window: &mut Window, cx: &mut Context<Self>) {
        if key == SwitchKey::Shut {
            cx.stop_propagation();
            self.close_keys(window, cx);
        }
    }

    /// The shortcut list (render B): "Find a shortcut" at its top, then every shortcut
    /// in one list with its keys on the right. It scrolls.
    pub(super) fn keys_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        if !self.keys_open {
            return None;
        }
        let p = self.p;
        let query = self.keys_in.read(cx).value().to_string();
        let found = shortcuts::found(&query, cfg!(target_os = "macos"));
        let wh = window.viewport_size().height.as_f32();
        let mut list = div()
            .id("keys-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .p(px(space::S));
        if found.is_empty() {
            list = list.child(
                div()
                    .px(px(space::M))
                    .py(px(space::S))
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_3)
                    .child("Nothing found"),
            );
        }
        for (i, s) in found.into_iter().enumerate() {
            list = list.child(
                div()
                    .id(SharedString::from(format!("key-{i}")))
                    .flex()
                    .items_center()
                    .gap(px(space::M))
                    .px(px(space::M))
                    .py(px(space::S))
                    .rounded(px(radius::ROW))
                    .text_size(px(size::BODY))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(p.ink)
                            .child(s.what),
                    )
                    .child(self.keys_label(s.keys)),
            );
        }
        let card = div()
            .id("shortcuts")
            .occlude()
            .w_full()
            .max_w(px(KEYS_W))
            .max_h(px((wh * 0.7).max(240.0)))
            .flex()
            .flex_col()
            .bg(p.raised)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD))
            .overflow_hidden()
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close_keys(window, cx)))
            .child(self.keys_field(&self.keys_in.clone(), Loom::keys_key, cx))
            .child(list);
        Some(self.keys_scrim((wh * 0.12).max(space::XXL), card))
    }
}

#[cfg(test)]
mod tests {
    // Not the app's glob: GPUI Kit's own `test` would stand in for `#[test]`.
    use super::{app_key_bindings, INPUT_KEYS};
    use gpui_kit::{actions, KeyBinding, KeyContext, Keymap, Keystroke};

    actions!(switcher_tests, [FieldsOwn]);

    /// A key in the composer, where a field's own binding (bound first, as GPUI Kit
    /// binds them) would take it: the shortcut wins, so it moves no caret and inserts
    /// nothing.
    #[test]
    fn the_shortcuts_win_over_a_fields_own_keys() {
        let mut bindings = vec![
            KeyBinding::new("ctrl-.", FieldsOwn, Some(INPUT_KEYS)),
            KeyBinding::new("cmd-.", FieldsOwn, Some(INPUT_KEYS)),
            KeyBinding::new("alt-cmd-up", FieldsOwn, Some(INPUT_KEYS)),
            KeyBinding::new("alt-cmd-down", FieldsOwn, Some(INPUT_KEYS)),
            KeyBinding::new("up", FieldsOwn, Some(INPUT_KEYS)),
        ];
        bindings.extend(app_key_bindings());
        let keymap = Keymap::new(bindings);
        let root = KeyContext::parse("Root").unwrap();
        let field = KeyContext::parse(INPUT_KEYS).unwrap();
        let keys: &[&str] = if cfg!(target_os = "macos") {
            &[
                "cmd-k",
                "cmd-/",
                "alt-cmd-down",
                "alt-cmd-up",
                "cmd-n",
                "cmd-l",
                "cmd-.",
                "cmd-,",
            ]
        } else {
            &[
                "ctrl-k", "ctrl-/", "alt-down", "alt-up", "ctrl-n", "ctrl-l", "ctrl-.", "ctrl-,",
            ]
        };
        for k in keys {
            let input = [Keystroke::parse(k).unwrap()];
            for stack in [vec![root.clone()], vec![root.clone(), field.clone()]] {
                let (found, _) = keymap.bindings_for_input(&input, &stack);
                let first = found.first().unwrap_or_else(|| panic!("{k} is bound"));
                assert!(
                    !first.action().partial_eq(&FieldsOwn),
                    "{k} is the app's, in a field too"
                );
            }
        }
        // A plain arrow is still the field's.
        let (found, _) =
            keymap.bindings_for_input(&[Keystroke::parse("up").unwrap()], &[root, field]);
        assert!(found[0].action().partial_eq(&FieldsOwn));
    }
}
