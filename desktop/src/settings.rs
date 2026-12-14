//! The settings that belong to this device (`crate::prefs`): their pages in the popup,
//! and putting a change into effect at once.

use super::*;
use crate::prefs::{SoundMode, CHAT_PX, CUES, UI_PERCENT};

/// One of the person's pages in the popup: its id, icon, name and screen.
pub(super) type Page = (&'static str, Ico, &'static str, Screen);

/// The person's pages in the popup, under their headings.
pub(super) fn settings_groups() -> Vec<(Option<&'static str>, Vec<Page>)> {
    vec![
        (
            None,
            vec![
                (
                    "pop-quick",
                    Ico::SlidersHorizontal,
                    "Quick settings",
                    Screen::QuickSettings,
                ),
                (
                    "pop-main",
                    Ico::Settings,
                    "Main settings",
                    Screen::MainSettings,
                ),
            ],
        ),
        (
            Some("You"),
            vec![
                (
                    "pop-profile",
                    Ico::CircleUserRound,
                    "About you",
                    Screen::Profile,
                ),
                (
                    "pop-appearance",
                    Ico::Palette,
                    "Appearance",
                    Screen::Appearance,
                ),
                ("pop-chat", Ico::MessageSquare, "Chat", Screen::ChatPrefs),
                (
                    "pop-app",
                    Ico::Bell,
                    "Notifications and sounds",
                    Screen::AppPrefs,
                ),
                ("pop-voice", Ico::Mic, "Voice", Screen::Voice),
            ],
        ),
        (
            Some("Agents"),
            vec![
                ("pop-agents", Ico::Users, "Agents", Screen::Agents),
                (
                    "pop-defaults",
                    Ico::SlidersHorizontal,
                    "Defaults",
                    Screen::Defaults,
                ),
                ("pop-programs", Ico::Brain, "Brains", Screen::Programs),
                ("pop-skills", Ico::BookOpen, "Skills", Screen::Skills),
                ("pop-spools", Ico::Spool, "Spools", Screen::Spools),
                (
                    "pop-chat-apps",
                    Ico::MessagesSquare,
                    "Chat apps",
                    Screen::ChatApps,
                ),
                ("pop-secrets", Ico::KeyRound, "Secrets", Screen::Secrets),
                ("pop-plugins", Ico::Puzzle, "Plugins", Screen::Plugins),
            ],
        ),
        (
            Some("Work"),
            vec![
                ("pop-routines", Ico::Clock, "Routines", Screen::Routines),
                ("pop-tasks", Ico::ListTodo, "Tasks", Screen::Tasks),
            ],
        ),
    ]
}

/// How a page lays out in the popup (docs/design.md, "The settings popup"): the pages of things
/// to pick from as a list beside the one picked, Spools' Find and Shop across the whole width,
/// and every other page as a column of rows.
pub(super) fn page_kind(screen: Screen) -> crate::model::popup::Kind {
    use crate::model::popup::Kind;
    match screen {
        Screen::Skills
        | Screen::Secrets
        | Screen::Routines
        | Screen::Installed
        | Screen::ChatApps => Kind::List,
        Screen::Spools | Screen::Shop => Kind::Grid,
        _ => Kind::Column,
    }
}

/// What each of the person's pages has on it, for search to find besides its name,
/// with the names of the pages that went into it (Rules, Emoji, Proposals, MCP servers,
/// Import), so they're found by those too.
pub(super) fn page_words(screen: Screen) -> &'static str {
    match screen {
        Screen::Profile => {
            "profile you name instructions what agents know proposals proposed notes memory remember keep drop import openbot grok bring over"
        }
        Screen::Appearance => {
            "theme app icon dark light mode system colours colors interface size zoom chat text font fonts geist code monospace emoji emojis custom upload skin tone animated gif emoticons smiley twemoji"
        }
        Screen::ChatPrefs => {
            "tool calls tools hidden folded thoughts thinking context ring compacted compaction fresh session send enter ctrl composer replies messages bubbles plain style vibrant colour color search sidebar find width wide narrow comfortable full column suggest suggestion next message tab"
        }
        Screen::MainSettings => "general system interface size scale zoom chat text font display bigger smaller theme start login startup tray close background awake sleep updates version restart whats new release notes changelog about",
        Screen::AppPrefs => "app notifications sounds volume cues quiet hours dictation preview",
        Screen::Programs => "brains models agent programs claude code codex gemini opencode acp registry install tokens limits share",
        Screen::Defaults => {
            "defaults every agent brain backup model effort permission mode ask allow instructions busy queue steer group chats router haiku report bugs bug reports rules deny what if permissions site path file folder command shell tool webhook routine"
        }
        Screen::Skills => {
            "skills how to proposals proposed suggestions suggested keep drop fixes learn teach recorded"
        }
        Screen::Spools => {
            "spools integrations catalog connect installed mcp servers tools connectors add by hand command url address headers env client acta t3 github notion linear vercel cloudflare playwright home assistant shop components weft packages publish install"
        }
        Screen::ChatApps => {
            "discord telegram botfather bot token server guild group groups channel channels direct messages dm invite link account people ask asks everyone tokens a day budget commands"
        }
        Screen::Secrets => "secrets keys passwords sites bank sealed",
        Screen::Plugins => "plugins panels",
        Screen::Voice => {
            "voice dictation dictate mic microphone speech speak read aloud talk transcribe elevenlabs deepgram openai groq fish whisper scribe language shortcut hold voices speed key"
        }
        Screen::Routines => "routines schedule every day hours times weekdays cron webhook history runs calendar week",
        Screen::Tasks => "tasks jobs long work",
        Screen::AddDevice => "add devices pair phone iphone link qr code scanner",
        _ => "",
    }
}

/// The person's pages that `query` finds, by their name or what's on them.
pub(super) fn settings_found(query: &str) -> Vec<Page> {
    let q = query.trim().to_lowercase();
    settings_groups()
        .into_iter()
        .flat_map(|(_, pages)| pages)
        .chain([
            ("find-phone", Ico::Monitor, "Devices", Screen::AddDevice),
            ("find-server", Ico::Server, "This server", Screen::Server),
        ])
        .filter(|(_, _, label, screen)| {
            q.split_whitespace().all(|word| {
                label.to_lowercase().contains(word) || page_words(*screen).contains(word)
            })
        })
        .collect()
}

/// Whether the system is dark.
pub(super) fn system_dark(window: &Window) -> bool {
    !matches!(
        window.appearance(),
        WindowAppearance::Light | WindowAppearance::VibrantLight
    )
}

impl Loom {
    /// Changes the prefs with `change`, keeps them, and puts them into effect.
    pub(super) fn set_prefs(
        &mut self,
        change: impl FnOnce(&mut Prefs),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        change(&mut self.prefs);
        window.set_ui_zoom(self.prefs.ui_percent as f32 / 100.);
        self.prefs.save(&data_dir());
        crate::prefs::use_fonts(&self.prefs);
        crate::theme(cx, self.p.dark);
        self.apply_theme(window, cx);
        let ctrl_enter = self.prefs.ctrl_enter;
        self.composer
            .update(cx, |s, cx| s.set_submit_on_enter(!ctrl_enter, cx));
        shell::keep_in_tray(self.prefs.tray);
        self.tell_sounds();
        self.refresh_rows(cx);
        self.scroller.update(cx, |s, cx| s.remeasure(cx));
        cx.notify();
    }

    /// Keeps where the window is now, when that changed, so it opens there next time.
    pub(super) fn keep_place(&mut self) {
        if let Some(p) = shell::window_place(self.hwnd) {
            if self.place != Some(p) {
                p.save(&data_dir());
                self.place = Some(p);
            }
        }
    }

    /// The colours, as the prefs and the system have them.
    pub(super) fn apply_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = self.prefs.dark(system_dark(window));
        if dark != self.p.dark {
            self.p = Palette::new(dark);
            crate::theme(cx, dark);
            cx.notify();
        }
        shell::follow_theme(self.hwnd, dark, self.prefs.icon_by_system());
    }

    /// What the prefs ask of the system while loom runs: keeping the computer awake
    /// while an agent works, and updating on its own while the person is away.
    pub(super) fn tick_prefs(&mut self, cx: &mut Context<Self>) {
        let working =
            !self.model.runs.is_empty() || self.away.iter().any(|a| !a.model.runs.is_empty());
        let awake = self.prefs.awake && working;
        if awake != self.awake {
            self.awake = awake;
            shell::keep_awake(awake);
        }
        // Not a release that didn't start the last time it went in: the update icon
        // still offers it, saying why.
        if self.prefs.auto_update
            && !working
            && self.hub().update_auto
            && !shell::window_shown(self.hwnd)
        {
            if let Some((_, path)) = self.hub().update.clone() {
                // Once: if the swap fails, the sidebar still offers it.
                self.prefs.auto_update = false;
                match shell::apply_update(std::path::Path::new(&path), true) {
                    Ok(()) => cx.quit(),
                    Err(e) => self
                        .model
                        .notices
                        .push(format!("loom couldn't update itself: {e}")),
                }
            }
        }
    }

    /// A choice of a few for the prefs, side by side.
    pub(super) fn pref_choice<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        now: T,
        choices: &[(T, &'static str)],
        set: fn(&mut Prefs, T),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut items = Vec::new();
        for &(value, label) in choices {
            items.push(
                self.segment(format!("{id}-{label}"), label, now == value)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_prefs(|p| set(p, value), window, cx);
                    })),
            );
        }
        self.segments(items).into_any_element()
    }

    /// What a message that starts something new in a long chat does (docs/acp.md, "One
    /// endless chat"): the person's default on the instance, for every device.
    fn new_topic_choice(&self, cx: &mut Context<Self>) -> AnyElement {
        let now = self.model.defaults.new_topic.clone();
        let mut items = Vec::new();
        for (value, label) in [("ask", "Ask"), ("fresh", "Fresh session"), ("keep", "Keep")] {
            items.push(
                self.segment(format!("new-topic-{value}"), label, now == value)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let f = this
                            .model
                            .put_defaults(serde_json::json!({"new_topic": value}));
                        this.send(f);
                        cx.notify();
                    })),
            );
        }
        self.segments(items).into_any_element()
    }

    /// A row with a switch for one of the prefs.
    pub(super) fn pref_switch(
        &self,
        id: &'static str,
        title: &str,
        sub: &str,
        on: bool,
        set: fn(&mut Prefs, bool),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let toggle = self
            .switch(id, on)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.set_prefs(|p| set(p, !on), window, cx);
            }));
        self.row(
            None,
            title.to_string(),
            (!sub.is_empty()).then(|| sub.to_string()),
            Some(toggle.into_any_element()),
        )
        .into_any_element()
    }

    fn setting_link(
        &self,
        label: &'static str,
        screen: Screen,
        icon: Option<Ico>,
        value: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.p;
        div()
            .id(SharedString::from(format!("go-{label}")))
            .role(Role::Button)
            .aria_label(label)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(11.))
            .h(px(43.))
            .px(px(9.))
            .rounded(px(10.))
            .text_size(px(14.))
            .text_color(p.ink_2)
            .soft_hover(transparent_black(), p.hover, None)
            .when_some(icon, |d, i| d.child(Icon::new(i).size(px(18.))))
            .when(screen == Screen::Server, |d| {
                d.child(self.server_yarn(
                    self.spool_state(),
                    &server_name(&self.model, &self.here),
                    21.,
                ))
            })
            .child(div().flex_1().min_w_0().text_color(p.ink).child(label))
            .when(!value.is_empty(), |d| {
                d.child(div().text_size(px(13.)).child(value))
            })
            .child(Icon::new(Ico::ChevronRight).size(px(15.)))
            .on_click(cx.listener(move |this, _, _, cx| this.open(screen, cx)))
    }

    fn size_control(&self, chat: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let (label, value, unit, range, step) = if chat {
            ("Chat text", self.prefs.chat_px, " px", CHAT_PX, 1)
        } else {
            ("Interface size", self.prefs.ui_percent, "%", UI_PERCENT, 5)
        };
        let button = |increase: bool| {
            let next = if increase { value + step } else { value - step };
            let enabled = range.contains(&next);
            let action = if increase { "Increase" } else { "Decrease" };
            div()
                .id(SharedString::from(format!("{label}-{action}")))
                .role(Role::Button)
                .aria_label(format!("{action} {label}"))
                .size(px(30.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(if increase { Ico::Plus } else { Ico::Minus }).size(px(15.)))
                .when(!enabled, |d| d.opacity(0.3))
                .when(enabled, |d| {
                    d.cursor_pointer()
                        .soft_hover(transparent_black(), p.hover, None)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_prefs(
                                |v| {
                                    if chat {
                                        v.chat_px = next
                                    } else {
                                        v.ui_percent = next
                                    }
                                },
                                window,
                                cx,
                            )
                        }))
                })
        };
        div()
            .w(px(136.))
            .flex()
            .items_center()
            .justify_between()
            .border_1()
            .border_color(p.line)
            .bg(p.bg)
            .rounded(px(10.))
            .text_size(px(13.))
            .child(button(false))
            .child(format!("{value}{unit}"))
            .child(button(true))
            .into_any_element()
    }

    fn theme_choice(&self, cx: &mut Context<Self>) -> AnyElement {
        self.segments(
            THEMES
                .iter()
                .map(|&(value, label, ref icon)| {
                    self.segment(format!("theme-{label}"), "", self.prefs.theme == value)
                        .role(Role::Button)
                        .aria_label(label)
                        .h(px(32.))
                        .px(px(8.))
                        .gap(px(5.))
                        .child(img(icon.clone()).size(px(20.)).rounded(px(5.)))
                        .child(label)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_prefs(|p| p.theme = value, window, cx);
                        }))
                })
                .collect(),
        )
        .into_any_element()
    }

    fn display_controls(&self, cx: &mut Context<Self>) -> Div {
        let line = |label: &'static str, control: AnyElement| {
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .min_h(px(46.))
                .justify_between()
                .gap(px(6.))
                .text_size(px(14.))
                .child(label)
                .child(control)
        };
        div()
            .flex()
            .flex_col()
            .child(line("Interface size", self.size_control(false, cx)))
            .child(line("Chat text", self.size_control(true, cx)))
            .child(line("Theme", self.theme_choice(cx)))
    }

    fn chat_preview(&self) -> Div {
        let p = self.p;
        div()
            .flex()
            .flex_col()
            .gap(px(11.))
            .bg(p.side)
            .p(px(16.))
            .rounded(px(16.))
            .text_size(px(self.prefs.chat_px as f32))
            .child(
                div().flex().justify_end().child(
                    div()
                        .rounded(px(15.))
                        .bg(person_bubble(p, self.accent(), self.prefs.vibrant()))
                        .py(px(8.))
                        .px(px(14.))
                        .child("How about Thursday?"),
                ),
            )
            .child(
                div().flex().child(
                    div()
                        .when(self.prefs.bubbles, |d| {
                            d.bg(p.bg).rounded(px(15.)).px(px(14.)).py(px(8.))
                        })
                        .child("You're free after 11."),
                ),
            )
    }

    fn settings_back(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        self.menu_item("home-back", Ico::ArrowLeft, "Settings", false)
            .on_click(cx.listener(|this, _, window, cx| {
                this.settings_in
                    .update(cx, |s, cx| s.set_value("", window, cx));
                this.open(Screen::QuickSettings, cx);
            }))
    }

    /// Common actions stay in the popup, without a trip through the page list.
    pub(super) fn quick_settings(&self, width: f32, compact: bool, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let stacked = width < 710.;
        let all = self.popup == Some(Screen::AllSettings);
        let header = div()
            .h(px(80.))
            .px(px(29.))
            .pr(px(102.))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .when(all && compact, |d| d.child(self.settings_back(cx)))
            .when(!all || !compact, |d| {
                d.child(
                    div()
                        .text_size(px(23.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if all {
                            "All settings"
                        } else if compact {
                            "Settings"
                        } else {
                            "Quick settings"
                        }),
                )
            })
            .when(compact, |d| {
                d.child(
                    div().w(px(187.)).min_w_0().text_size(px(13.)).child(
                        Input::new(&self.settings_in)
                            .prefix(Icon::new(IconName::Search).small().text_color(p.ink_3))
                            .cleanable(true),
                    ),
                )
            });
        let frame = div().flex_1().min_h_0().flex().flex_col().child(header);
        let body = div()
            .id("quick-settings")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(24.))
            .pb(px(18.));
        let query = self.settings_in.read(cx).value().trim().to_owned();
        if all || (compact && !query.is_empty()) {
            let mut list = div().flex().flex_col().gap(px(4.));
            let found = settings_found(if compact { &query } else { "" });
            if found.is_empty() {
                list = list.child("Nothing found");
            }
            for (id, icon, name, screen) in found {
                list = list.child(self.menu_item(id, icon, name, false).h(px(37.)).on_click(
                    cx.listener(move |this, _, window, cx| {
                        this.settings_in
                            .update(cx, |v, cx| v.set_value("", window, cx));
                        this.open(screen, cx);
                    }),
                ));
            }
            return frame.child(body.child(list));
        }
        let quiet = self.prefs.sounds.quiet;
        let sleep = if cx.reduce_motion() {
            f32::from(quiet)
        } else {
            motion::level(&"quiet-loop".into(), quiet, 1.15)
        };
        let toggle =
            self.switch("quick-quiet", quiet)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_prefs(|p| p.sounds.quiet = !quiet, window, cx);
                }));
        let violet = thread::color("lavender", p.dark);
        let notify = self.prefs.notify;
        let hours = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .child(
                        div()
                            .id("hours")
                            .cursor_pointer()
                            .text_size(px(23.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "{} - {}",
                                self.prefs.sounds.from, self.prefs.sounds.to
                            ))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.open(Screen::AppPrefs, cx)),
                            ),
                    )
                    .child(
                        div()
                            .id("quick-notify")
                            .flex()
                            .gap(px(5.))
                            .items_center()
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .text_color(p.ink_2)
                            .child(Icon::new(if notify { Ico::Bell } else { Ico::BellOff }).small())
                            .child(if notify {
                                "Notifications on"
                            } else {
                                "Notifications off"
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_prefs(|v| v.notify = !notify, window, cx)
                            })),
                    ),
            )
            .child(crate::loops::bedtime(violet, sleep));
        let heading = |title: &'static str| {
            div()
                .text_size(px(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title)
        };
        let panel = || {
            div()
                .rounded(px(18.))
                .px(px(19.))
                .py(px(15.))
                .flex()
                .flex_col()
                .gap(px(8.))
        };
        let main = panel()
            .bg(p.side)
            .child(
                div()
                    .id("main-settings")
                    .role(Role::Button)
                    .aria_label("Main settings")
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(30.))
                    .cursor_pointer()
                    .soft_ink(p.ink, p.ink_2)
                    .child(folio::Mark::Settings.draw(19.))
                    .child(heading("Main settings").flex_1())
                    .child(
                        Icon::new(Ico::ChevronRight)
                            .size(px(16.))
                            .text_color(p.ink_2),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open(Screen::MainSettings, cx))),
            )
            .child(self.display_controls(cx));
        let night = panel()
            .bg(motion::mix(p.side, violet, 0.09))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .id("quiet-page")
                            .cursor_pointer()
                            .flex()
                            .flex_1()
                            .items_center()
                            .gap(px(10.))
                            .child(Icon::new(Ico::Moon).size(px(19.)))
                            .child(heading("Quiet hours"))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.open(Screen::AppPrefs, cx)),
                            ),
                    )
                    .child(toggle),
            )
            .child(hours);
        let devices = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .border_1()
            .border_color(p.line)
            .rounded(px(18.))
            .px(px(17.))
            .py(px(13.))
            .child(
                div()
                    .id("quick-devices")
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(heading("Devices"))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(p.ink_2)
                            .child("This computer"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open(Screen::AddDevice, cx))),
            )
            .child(
                div()
                    .id("quick-phone")
                    .role(Role::Button)
                    .aria_label("Add your phone")
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(11.))
                    .h(px(35.))
                    .rounded(px(11.))
                    .soft_hover(
                        motion::mix(p.bg, p.ok, 0.12),
                        motion::mix(p.bg, p.ok, 0.2),
                        None,
                    )
                    .text_color(p.ok)
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(Icon::new(Ico::Smartphone).size(px(16.)))
                    .child("Add your phone")
                    .on_click(cx.listener(|this, _, _, cx| this.open(Screen::AddDevice, cx))),
            );
        let columns = |a: Div, b: Div| {
            div()
                .flex()
                .gap(px(if stacked { 10. } else { 16. }))
                .when(stacked, |d| d.flex_col())
                .child(a.when(!stacked, |d| d.flex_1().min_w_0()))
                .child(b.when(!stacked, |d| d.flex_1().min_w_0()))
        };
        let mut link =
            |label, screen, icon, value| self.setting_link(label, screen, icon, value, cx);
        let you = div()
            .flex()
            .flex_col()
            .child(link(
                "About you",
                Screen::Profile,
                Some(Ico::CircleUserRound),
                String::new(),
            ))
            .child(link(
                "Chat",
                Screen::ChatPrefs,
                Some(Ico::MessageSquare),
                if self.prefs.bubbles {
                    "Bubbles".into()
                } else {
                    "Plain replies".into()
                },
            ))
            .child(link(
                "Notifications and sounds",
                Screen::AppPrefs,
                Some(Ico::Bell),
                String::new(),
            ))
            .child(link("Voice", Screen::Voice, Some(Ico::Mic), String::new()));
        let work = div()
            .flex()
            .flex_col()
            .child(link(
                "Agents",
                Screen::Agents,
                Some(Ico::Users),
                self.model
                    .agents
                    .iter()
                    .filter(|a| !a.hidden)
                    .count()
                    .to_string(),
            ))
            .child(link(
                "Spools",
                Screen::Spools,
                Some(Ico::Spool),
                self.model.installed_rows().len().to_string(),
            ))
            .child(link(
                "Routines",
                Screen::Routines,
                Some(Ico::Clock),
                String::new(),
            ))
            .child(link("This server", Screen::Server, None, String::new()));
        let footer = div()
            .flex()
            .justify_between()
            .items_center()
            .border_t_1()
            .border_color(p.line)
            .pt(px(6.))
            .px(px(6.))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(p.ink_2)
                    .child(format!("loom {}", crate::VERSION)),
            )
            .child(link("All settings", Screen::AllSettings, None, String::new()).w(px(136.)));
        frame.child(
            body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(columns(
                        main,
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(night)
                            .child(devices),
                    ))
                    .child(
                        columns(you, work)
                            .border_t_1()
                            .border_color(p.line)
                            .pt(px(8.)),
                    )
                    .child(footer),
            ),
        )
    }

    pub(super) fn appearance_page(&self, cx: &mut Context<Self>) -> Div {
        let sidebar = self.pref_choice(
            "sidebar",
            self.prefs.docked_sidebar,
            &[(false, "Floating"), (true, "Docked")],
            |p, v| p.docked_sidebar = v,
            cx,
        );
        let font = self.pref_choice(
            "font",
            self.prefs.system_font,
            &[(false, "Geist"), (true, "System")],
            |p, v| p.system_font = v,
            cx,
        );
        let mono = self.pref_choice(
            "mono",
            self.prefs.system_mono,
            &[(false, "Geist Mono"), (true, "System")],
            |p, v| p.system_mono = v,
            cx,
        );
        let emoji = div()
            .id("appearance-emoji")
            .role(Role::Button)
            .aria_label("Emoji")
            .cursor_pointer()
            .rounded(px(10.))
            .hover(|d| d.bg(self.p.hover))
            .child(
                self.row(
                    None,
                    "Emoji",
                    None,
                    Some(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .children(["👋", "🌱", "🍉"].map(|e| emoji_ui::picture(e, None, 20.)))
                            .child(
                                Icon::new(Ico::ChevronRight)
                                    .small()
                                    .text_color(self.p.ink_3),
                            )
                            .into_any_element(),
                    ),
                ),
            )
            .on_click(cx.listener(|this, _, _, cx| this.open(Screen::Emoji, cx)));
        let groups = vec![
            self.chat_preview().into_any_element(),
            self.group(
                None,
                vec![
                    self.wrapping_row("Theme", self.theme_choice(cx))
                        .into_any_element(),
                    self.wrapping_row("Sidebar", sidebar).into_any_element(),
                    self.row(
                        None,
                        "Interface size",
                        None,
                        Some(self.size_control(false, cx)),
                    )
                    .into_any_element(),
                    self.row(None, "Chat text", None, Some(self.size_control(true, cx)))
                        .into_any_element(),
                    self.wrapping_row("Text font", font).into_any_element(),
                    self.wrapping_row("Code font", mono).into_any_element(),
                    emoji.into_any_element(),
                    self.pref_switch(
                        "pref-emoji-button",
                        "Emoji button in composer",
                        "",
                        self.prefs.emoji_button,
                        |p, v| p.emoji_button = v,
                        cx,
                    ),
                ],
            ),
        ];
        self.settings_page("appearance-page", "Appearance", None, groups)
    }

    /// Chat: how much of an agent's work its replies show, and how the composer sends.
    fn sections(
        &self,
        labels: &[&str],
        selected: usize,
        change: fn(&mut Self, usize),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let items = labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                self.segment(format!("section-{label}"), label, i == selected)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        change(this, i);
                        cx.notify();
                    }))
            })
            .collect();
        self.segments(items).into_any_element()
    }

    pub(super) fn chat_prefs_page(&mut self, cx: &mut Context<Self>) -> Div {
        let sections = self.sections(
            &["Messages", "Composer", "Shortcuts"],
            self.chat_section,
            |s, i| s.chat_section = i,
            cx,
        );
        if self.chat_section == 2 {
            let keys = model::shortcuts::all(cfg!(target_os = "macos"))
                .into_iter()
                .map(|k| {
                    self.row(
                        None,
                        k.what,
                        None,
                        Some(
                            div()
                                .text_size(px(13.))
                                .text_color(self.p.ink_2)
                                .child(k.keys)
                                .into_any_element(),
                        ),
                    )
                    .into_any_element()
                })
                .collect();
            return self.settings_page(
                "chat-shortcuts",
                "Chat",
                None,
                vec![sections, self.group(None, keys)],
            );
        }
        let tools = self.pref_choice(
            "tools",
            self.prefs.tools,
            &[
                (Tools::Hidden, "Hidden"),
                (Tools::Folded, "Folded"),
                (Tools::All, "Every call"),
            ],
            |p, v| p.tools = v,
            cx,
        );
        let tools_sub = match self.prefs.tools {
            Tools::Hidden => "Failed ones too",
            Tools::Folded => "",
            Tools::All => "",
        };
        let thoughts = self.pref_choice(
            "thoughts",
            self.prefs.thoughts,
            &[
                (Thoughts::Hidden, "Hidden"),
                (Thoughts::Folded, "Folded"),
                (Thoughts::Open, "Open"),
            ],
            |p, v| p.thoughts = v,
            cx,
        );
        let width = self.pref_choice(
            "width",
            self.prefs.width,
            &[
                (Width::Normal, "Normal"),
                (Width::Comfortable, "Comfortable"),
                (Width::Full, "Full width"),
            ],
            |p, v| p.width = v,
            cx,
        );
        let style = self.pref_choice(
            "style",
            self.prefs.bubbles,
            &[(false, "Plain"), (true, "Bubbles")],
            |p, v| p.bubbles = v,
            cx,
        );
        let mut messages = vec![
            self.row(None, "Chat width", None, Some(width))
                .into_any_element(),
            self.row(None, "Agent replies", None, Some(style))
                .into_any_element(),
            self.pref_switch(
                "pref-vibrant",
                "Vibrant bubbles",
                "",
                self.prefs.vibrant(),
                |p, v| p.vibrant = Some(v),
                cx,
            ),
            self.row(None, "Tool calls", Some(tools_sub.into()), Some(tools))
                .into_any_element(),
            self.row(None, "Thoughts", None, Some(thoughts))
                .into_any_element(),
            self.pref_switch(
                "pref-context",
                "Show context",
                "",
                self.prefs.show_context,
                |p, v| p.show_context = v,
                cx,
            ),
            self.row(
                None,
                "New topic in a long chat",
                None,
                Some(self.new_topic_choice(cx)),
            )
            .into_any_element(),
        ];
        // Kept for the person on the instance, as their agents' defaults are, not on
        // this device (docs/chat.md, "A suggested next message").
        let suggest_on = self.model.defaults.suggest;
        let suggest = self
            .switch("pref-suggest", suggest_on)
            .on_click(cx.listener(move |this, _, _, cx| {
                let f = this.model.set_suggest_default(!suggest_on);
                this.send(f);
                cx.notify();
            }));
        let composer = vec![
            self.pref_switch(
                "pref-ctrl-enter",
                "Send with Ctrl+Enter",
                "",
                self.prefs.ctrl_enter,
                |p, v| p.ctrl_enter = v,
                cx,
            ),
            self.row(
                None,
                "Suggest my next message",
                None,
                Some(suggest.into_any_element()),
            )
            .into_any_element(),
        ];
        messages.push(self.pref_switch(
            "pref-search",
            "Search in the sidebar",
            "",
            self.prefs.search,
            |p, v| p.search = v,
            cx,
        ));
        let groups = vec![
            sections,
            self.group(
                None,
                if self.chat_section == 0 {
                    messages
                } else {
                    composer
                },
            ),
        ];
        self.settings_page("chat-prefs-page", "Chat", None, groups)
    }

    pub(super) fn main_settings(&self, width: f32, compact: bool, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let login = self.starts_at_login;
        let login_toggle =
            self.switch("pref-login", login)
                .on_click(cx.listener(move |this, _, _, cx| {
                    shell::set_start_at_login(!login);
                    this.starts_at_login = shell::starts_at_login();
                    if let Some(t) = &this.tray {
                        t.set_login(this.starts_at_login);
                    }
                    cx.notify();
                }));
        let heading = |title: &'static str| {
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(17.))
                .pb(px(9.))
                .child(title)
        };
        let section = || {
            div()
                .flex()
                .flex_col()
                .border_t_1()
                .border_color(p.line)
                .mt(px(12.))
                .pt(px(12.))
        };
        let line = |title: &'static str, control: Stateful<Div>| {
            div()
                .flex()
                .gap(px(8.))
                .items_center()
                .min_h(px(44.))
                .text_size(px(14.))
                .child(div().flex_1().child(title))
                .child(control)
        };
        let toggle = |id: &'static str, on: bool, set: fn(&mut Prefs, bool)| {
            self.switch(id, on).on_click(
                cx.listener(move |this, _, window, cx| this.set_prefs(|v| set(v, !on), window, cx)),
            )
        };
        let computer = div()
            .flex()
            .flex_col()
            .child(heading("This computer"))
            .child(line("Start at login", login_toggle))
            .child(line(
                "Keep running when closed",
                toggle("pref-tray", self.prefs.tray, |p, v| p.tray = v),
            ))
            .child(line(
                "Stay awake while agents work",
                toggle("pref-awake", self.prefs.awake, |p, v| p.awake = v),
            ));
        let auto = toggle("pref-auto-update", self.prefs.auto_update, |p, v| {
            p.auto_update = v
        });
        let check = self
            .small_button("pref-check-update", "Check for updates", false)
            .on_click(cx.listener(|this, _, _, cx| {
                this.update_said = Some("Looking…".into());
                this.send_to(
                    "",
                    &serde_json::json!({"t":"update.check","id":"app.update"}),
                );
                cx.notify();
            }));
        let status = self.update_said.clone().or_else(|| {
            self.hub()
                .update
                .as_ref()
                .map(|(v, _)| format!("loom {v} is ready to restart into"))
        });
        let updates = section()
            .child(heading("Updates"))
            .child(line("Automatic updates", auto))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap(px(6.))
                    .min_h(px(44.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(p.ink_2)
                            .child(format!("loom {}", crate::VERSION)),
                    )
                    .child(check),
            )
            .when_some(status, |d, s| d.child(div().text_size(px(13.)).child(s)));
        let stacked = width < 710.;
        let column = || {
            div()
                .flex()
                .flex_col()
                .when(!stacked, |d| d.flex_1().min_w_0())
        };
        let left = column()
            .child(heading("Display"))
            .child(self.chat_preview())
            .child(self.display_controls(cx))
            .child(
                section()
                    .child(self.setting_link(
                        "Appearance",
                        Screen::Appearance,
                        Some(Ico::Sun),
                        "Fonts and emoji".into(),
                        cx,
                    ))
                    .child(self.setting_link(
                        "Chat",
                        Screen::ChatPrefs,
                        Some(Ico::MessageSquare),
                        if self.prefs.bubbles {
                            "Bubbles".into()
                        } else {
                            "Plain replies".into()
                        },
                        cx,
                    )),
            );
        let right = column()
            .when(!stacked, |d| {
                d.border_l_1().border_color(p.line).pl(px(22.))
            })
            .child(computer)
            .child(updates)
            .child(
                section()
                    .child(self.setting_link(
                        "Notifications and sounds",
                        Screen::AppPrefs,
                        Some(Ico::Bell),
                        String::new(),
                        cx,
                    ))
                    .child(self.setting_link(
                        "Devices",
                        Screen::AddDevice,
                        Some(Ico::Monitor),
                        String::new(),
                        cx,
                    )),
            );
        let more = div()
            .flex()
            .justify_between()
            .flex_wrap()
            .gap(px(12.))
            .child(
                self.small_button("pref-whatsnew", "What's new", false)
                    .on_click(cx.listener(|this, _, _, cx| this.show_whatsnew(cx))),
            )
            .child(
                self.small_button("pref-about", "About loom", false)
                    .on_click(cx.listener(|this, _, _, cx| this.open(Screen::AboutLoom, cx))),
            );
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .flex_none()
                    .h(px(78.))
                    .pl(px(26.))
                    .pr(px(88.))
                    .when(compact, |d| {
                        d.child(self.settings_back(cx))
                            .child(Icon::new(Ico::ChevronRight).small().text_color(p.ink_3))
                    })
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Main settings"),
                    ),
            )
            .child(
                div()
                    .id("main-page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(26.))
                    .pb(px(18.))
                    .child(
                        div()
                            .flex()
                            .gap(px(23.))
                            .when(stacked, |d| d.flex_col())
                            .child(left)
                            .child(right),
                    )
                    .child(section().child(more)),
            )
    }

    pub(super) fn app_prefs_page(&mut self, cx: &mut Context<Self>) -> Div {
        let mut notify = vec![self.pref_switch(
            "pref-notify",
            "Notifications",
            "",
            self.prefs.notify,
            |p, v| p.notify = v,
            cx,
        )];
        if self.prefs.notify {
            notify.push(self.pref_switch(
                "pref-preview",
                "Show what was said",
                "",
                self.prefs.preview,
                |p, v| p.preview = v,
                cx,
            ));
        }
        let sounds = self.sound_rows(cx);
        self.settings_page(
            "app-prefs-page",
            "Notifications and sounds",
            None,
            vec![self.group(None, notify), self.group(Some("Sounds"), sounds)],
        )
    }

    pub(super) fn about_loom(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        // Twemoji's licence asks for its name, the licence and a link (design/twemoji).
        let twemoji = self
            .button("credit-twemoji", "Licence", false)
            .on_click(cx.listener(|_, _, _, cx| {
                cx.open_url("https://creativecommons.org/licenses/by/4.0/");
            }));
        // loom on GitHub, a plain link (docs/updates.md, "Asking for a star").
        let star = div()
            .min_h(px(control::ROW))
            .flex()
            .items_center()
            .px(px(space::L))
            .child(
                div()
                    .id("about-star")
                    .role(Role::Link)
                    .aria_label("Star loom on GitHub")
                    .flex()
                    .items_center()
                    .gap(px(space::XS))
                    .text_size(px(size::BODY))
                    .text_color(p.ink)
                    .cursor_pointer()
                    .child(
                        div()
                            .border_b_1()
                            .border_color(p.line_strong)
                            .child("Star loom on GitHub"),
                    )
                    .child(Icon::new(Ico::ArrowUpRight).small().text_color(p.ink_3))
                    .on_click(|_, _, cx| cx.open_url(crate::model::star::REPO)),
            );
        let about = vec![
            star.into_any_element(),
            self.row(
                None,
                "Emoji by Twemoji",
                Some("© Twitter, Jason Sofonia and Justine De Caires, CC-BY 4.0, github.com/jdecked/twemoji".into()),
                Some(twemoji.into_any_element()),
            )
            .into_any_element(),
        ];
        self.settings_page(
            "about-loom",
            "About loom",
            None,
            vec![self.group(None, about)],
        )
    }

    /// The Sounds group (docs/notifications.md, "Sounds"): loom's, the system's or none, the volume,
    /// each cue with its play button and switch, silent while the chat is in front, and
    /// quiet hours.
    fn sound_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.p;
        let s = self.prefs.sounds.clone();
        let mode = self.pref_choice(
            "sounds",
            s.mode,
            &[
                (SoundMode::Loom, "loom"),
                (SoundMode::System, "System"),
                (SoundMode::Off, "Off"),
            ],
            |p, v| p.sounds.mode = v,
            cx,
        );
        let mut rows = vec![
            self.row(None, "Sounds", None, Some(mode))
                .into_any_element(),
            self.row(None, "Volume", None, Some(self.volume_slider(s.volume, cx)))
                .into_any_element(),
            self.pref_switch(
                "sound-views",
                "Views can play sound",
                "",
                s.views,
                |p, v| p.sounds.views = v,
                cx,
            ),
        ];
        for (i, (cue, label)) in CUES.iter().enumerate() {
            let on = s.cues[i];
            let play = div()
                .id(SharedString::from(format!("sound-try-{cue}")))
                .role(Role::Button)
                .aria_label(format!("Play {label}"))
                .size(px(control::BUTTON_SMALL))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::BUTTON))
                .border_1()
                .border_color(p.line)
                .text_color(p.ink_2)
                .cursor_pointer()
                .soft_hover(transparent_black(), p.hover, Some((p.ink_2, p.ink)))
                .child(Icon::new(Ico::Play).xsmall())
                .on_click(cx.listener(move |this, _, _, _| {
                    this.send(serde_json::json!({"t": "sound.try", "cue": cue}));
                }));
            let toggle = self
                .switch(format!("sound-cue-{cue}"), on)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_prefs(|p| p.sounds.cues[i] = !on, window, cx);
                }));
            rows.push(
                self.row(
                    None,
                    *label,
                    None,
                    Some(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::M))
                            .child(play)
                            .child(toggle)
                            .into_any_element(),
                    ),
                )
                .into_any_element(),
            );
        }
        rows.push(self.pref_switch(
            "sound-in-front",
            "Silent while the chat is in front",
            "",
            s.in_front,
            |p, v| p.sounds.in_front = v,
            cx,
        ));
        let quiet = s.quiet;
        let quiet_toggle =
            self.switch("sound-quiet", quiet)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_prefs(|p| p.sounds.quiet = !quiet, window, cx);
                }));
        let time = |input: &Entity<InputState>| div().w(px(64.0)).child(Input::new(input).small());
        rows.push(
            self.row(
                None,
                "Quiet hours",
                None,
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::S))
                        .child(time(&self.sound_ui.from_in))
                        .child(
                            div()
                                .text_size(px(size::SMALL))
                                .text_color(p.ink_3)
                                .child("to"),
                        )
                        .child(time(&self.sound_ui.to_in))
                        .child(div().w(px(space::S)))
                        .child(quiet_toggle)
                        .into_any_element(),
                ),
            )
            .into_any_element(),
        );
        rows
    }

    /// The volume, as a track with a knob: a click or a drag along it sets it, in
    /// twentieths.
    fn volume_slider(&self, volume: f32, cx: &mut Context<Self>) -> AnyElement {
        const WIDE: f32 = 160.0;
        const STEPS: usize = 20;
        let p = self.p;
        let v = volume.clamp(0.0, 1.0);
        let mut hits = div().absolute().inset_0().flex();
        for step in 0..=STEPS {
            let to = step as f32 / STEPS as f32;
            hits = hits.child(
                div()
                    .id(SharedString::from(format!("sound-volume-{step}")))
                    .flex_1()
                    .h_full()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.set_prefs(|p| p.sounds.volume = to, window, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, window, cx| {
                        if e.pressed_button == Some(MouseButton::Left)
                            && this.prefs.sounds.volume != to
                        {
                            this.set_prefs(|p| p.sounds.volume = to, window, cx);
                        }
                    })),
            );
        }
        div()
            .id("sound-volume")
            .role(Role::Slider)
            .aria_label("Volume")
            .relative()
            .w(px(WIDE))
            .h(px(18.0))
            .flex_none()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(7.0))
                    .w(px(WIDE))
                    .h(px(4.0))
                    .rounded(px(2.0))
                    .bg(p.line_strong),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(7.0))
                    .w(px(WIDE * v))
                    .h(px(4.0))
                    .rounded(px(2.0))
                    .bg(p.ink),
            )
            .child(
                div()
                    .absolute()
                    .top(px(2.0))
                    .left(px((WIDE * v - 7.0).clamp(0.0, WIDE - 14.0)))
                    .size(px(14.0))
                    .rounded_full()
                    .border_1()
                    .border_color(p.line_strong)
                    .bg(if p.dark { p.ink } else { p.bg })
                    .shadow_sm(),
            )
            .child(hits)
            .into_any_element()
    }

    /// Hands the sound prefs to every core: each decides its sounds by them.
    pub(super) fn tell_sounds(&self) {
        let frame = sounds_frame(&self.prefs);
        crate::core::set_first_frame(&frame);
        self.core.send(&frame);
        for a in &self.away {
            a.core.send(&frame);
        }
    }

    /// The prefs as the core said them back whole (`core.sounds`): a quiet hour typed as
    /// the core can't read comes back as its default, into its field as the window is next
    /// drawn (`tell_front`).
    pub(super) fn took_sounds(&mut self, said: &serde_json::Value) {
        let s = crate::prefs::Sounds::from_json(said.get("sounds"), None);
        if s.from != self.prefs.sounds.from || s.to != self.prefs.sounds.to {
            self.prefs.sounds.from = s.from.clone();
            self.prefs.sounds.to = s.to.clone();
            self.prefs.save(&data_dir());
            self.sound_ui.said = Some((s.from, s.to));
        }
    }

    /// Tells the core on screen which conversation the window shows, when that changed:
    /// it's silent while the person looks at it. And puts quiet hours the core read
    /// otherwise than typed into their fields.
    pub(super) fn tell_front(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((from, to)) = self.sound_ui.said.take() {
            self.sound_ui
                .from_in
                .update(cx, |i, cx| i.set_value(from, window, cx));
            self.sound_ui
                .to_in
                .update(cx, |i, cx| i.set_value(to, window, cx));
        }
        let front = if self.screen == Screen::Chat {
            self.model.conversation().unwrap_or_default()
        } else {
            String::new()
        };
        if front != self.sound_ui.front {
            self.send(serde_json::json!({"t": "app.front", "conversation": front}));
            self.sound_ui.front = front;
        }
    }

    /// A notification from the core, as the prefs let it show.
    pub(super) fn notify(&self, frame: &serde_json::Value, about: shell::About) {
        notify_as(&self.prefs, frame, about);
    }
}

/// The quiet hours' fields, and the conversation the core on screen was last told is in
/// front.
pub(super) struct SoundUi {
    pub from_in: Entity<InputState>,
    pub to_in: Entity<InputState>,
    pub front: String,
    pub said: Option<(String, String)>,
}

impl SoundUi {
    pub fn new(prefs: &Prefs, window: &mut Window, cx: &mut Context<Loom>) -> SoundUi {
        let field = |value: &str, window: &mut Window, cx: &mut Context<Loom>| {
            let value = value.to_string();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("HH:MM")
                    .default_value(value)
            })
        };
        let from_in = field(&prefs.sounds.from, window, cx);
        let to_in = field(&prefs.sounds.to, window, cx);
        // Enter, or leaving the field, keeps the time typed; the core says it back as it
        // reads it (`took_sounds`).
        for (state, from) in [(&from_in, true), (&to_in, false)] {
            cx.subscribe_in(
                state,
                window,
                move |this: &mut Loom, state, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        let typed = state.read(cx).value().trim().to_string();
                        this.set_prefs(
                            |p| {
                                if from {
                                    p.sounds.from = typed;
                                } else {
                                    p.sounds.to = typed;
                                }
                            },
                            window,
                            cx,
                        );
                    }
                },
            )
            .detach();
        }
        SoundUi {
            from_in,
            to_in,
            front: String::new(),
            said: None,
        }
    }
}

/// The `app.sounds` frame for `prefs`.
pub(super) fn sounds_frame(prefs: &Prefs) -> String {
    serde_json::json!({"t": "app.sounds", "sounds": prefs.sounds.to_json()}).to_string()
}

/// A notification from a core, as `prefs` let it show, with the sound the core gave it.
/// With notifications off, one of loom's own still plays.
pub(super) fn notify_as(prefs: &Prefs, frame: &serde_json::Value, about: shell::About) {
    let s = |k: &str| {
        frame
            .get(k)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let volume = frame
        .get("volume")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(1.0) as f32;
    let sound = shell::Sound::of(&s("sound"), volume);
    if !prefs.notify {
        if let shell::Sound::Loom(file, volume) = &sound {
            crate::sound::play(file, *volume);
        }
        return;
    }
    let body = s("body");
    let body = if prefs.preview {
        body.as_str()
    } else {
        "Sent you a message"
    };
    shell::notify(&s("title"), body, Some(about), sound, &s("tag"));
}

/// Plays what a `core.sound` says.
pub(super) fn play(frame: &serde_json::Value) {
    let file = frame
        .get("file")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let volume = frame
        .get("volume")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(1.0) as f32;
    crate::sound::play(file, volume);
}

/// Each theme has one hit target for its icon and its name.
static THEMES: std::sync::LazyLock<[(Theme, &str, Arc<gpui::Image>); 3]> =
    std::sync::LazyLock::new(|| {
        let png = |bytes: &[u8]| {
            Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Png,
                bytes.to_vec(),
            ))
        };
        [
            (
                Theme::System,
                "System",
                png(include_bytes!("../../design/logo/png/app-auto-128.png")),
            ),
            (
                Theme::Light,
                "Light",
                png(include_bytes!("../../design/logo/png/app-light-128.png")),
            ),
            (
                Theme::Dark,
                "Dark",
                png(include_bytes!("../../design/logo/png/app-128.png")),
            ),
        ]
    });

#[cfg(test)]
mod tests {
    use super::{page_kind, settings_found, settings_groups, Screen};
    use crate::model::popup::Kind;
    use gpui::{div, point, px, size, Context, IntoElement, Render, TestAppContext, Window};

    #[gpui::test]
    fn interface_zoom_tracks_platform_input_and_survives_resize(cx: &mut TestAppContext) {
        struct Host;
        impl Render for Host {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
            }
        }
        let (host, cx) = cx.add_window_view(|window, cx| {
            cx.observe_window_bounds(window, |_: &mut Host, _, _| {})
                .detach();
            Host
        });
        // A preference change runs inside a view update. Notifying the native
        // resize observer synchronously here would reenter that same view.
        cx.update(|window, cx| host.update(cx, |_, _| window.set_ui_zoom(1.25)));
        cx.simulate_resize(size(px(1000.), px(750.)));
        cx.simulate_scale_factor_change(2.);
        cx.simulate_mouse_move(point(px(500.), px(250.)), None, Default::default());
        cx.update(|window, _| {
            assert_eq!(window.viewport_size(), size(px(800.), px(600.)));
            assert_eq!(window.mouse_position(), point(px(400.), px(200.)));
            assert_eq!(window.scale_factor(), 2.5);
        });
    }

    #[test]
    fn pages_of_things_to_pick_from_are_lists() {
        let kinds = |kind: Kind| -> Vec<&str> {
            settings_groups()
                .into_iter()
                .flat_map(|(_, pages)| pages)
                .filter(|(_, _, _, s)| page_kind(*s) == kind)
                .map(|(_, _, label, _)| label)
                .collect()
        };
        assert_eq!(
            kinds(Kind::List),
            ["Skills", "Chat apps", "Secrets", "Routines"]
        );
        assert_eq!(kinds(Kind::Grid), ["Spools"]);
        assert!(kinds(Kind::Column).contains(&"Appearance"));
        assert_eq!(page_kind(Screen::Server), Kind::Column);
        // Brains is one column, each brain opening in place.
        assert_eq!(page_kind(Screen::Programs), Kind::Column);
        // Spools' Installed tab is a list, and its Shop tab a grid as Find is.
        assert_eq!(page_kind(Screen::Installed), Kind::List);
        assert_eq!(page_kind(Screen::Shop), Kind::Grid);
    }

    #[test]
    fn search_finds_a_page_by_what_is_on_it() {
        let screens = |q: &str| -> Vec<Screen> {
            settings_found(q)
                .into_iter()
                .map(|(_, _, _, s)| s)
                .collect()
        };
        assert!(screens("dark") == vec![Screen::Appearance]);
        assert!(screens("interface size") == [Screen::MainSettings, Screen::Appearance]);
        assert!(screens("app icon") == [Screen::Appearance]);
        assert!(screens("devices") == [Screen::AddDevice]);
        assert!(screens("updates") == [Screen::MainSettings]);
        assert!(screens("quiet hours") == [Screen::AppPrefs]);
        assert!(screens("Tool calls") == vec![Screen::ChatPrefs]);
        assert!(screens("context compacted") == vec![Screen::ChatPrefs]);
        assert!(screens("brains") == vec![Screen::Programs]);
        assert!(screens("claude code") == vec![Screen::Programs]);
        assert!(screens("steer") == vec![Screen::Defaults]);
        assert!(screens("webhook deny") == vec![Screen::Defaults]);
        assert!(screens("Group chats") == vec![Screen::Defaults]);
        assert!(screens("bugs") == vec![Screen::Defaults]);
        assert!(screens("router model") == vec![Screen::Defaults]);
        assert!(screens("integrations") == vec![Screen::Spools]);
        assert!(screens("github") == vec![Screen::Spools]);
        assert!(screens("discord") == vec![Screen::ChatApps]);
        assert!(screens("bot token") == vec![Screen::ChatApps]);
        assert!(screens("zzz").is_empty());
    }

    #[test]
    fn the_nav_has_the_agreed_pages_and_finds_the_old_ones_by_name() {
        let names: Vec<Vec<&str>> = settings_groups()
            .into_iter()
            .map(|(_, pages)| pages.into_iter().map(|(_, _, label, _)| label).collect())
            .collect();
        assert_eq!(
            names,
            [
                vec!["Quick settings", "Main settings"],
                vec![
                    "About you",
                    "Appearance",
                    "Chat",
                    "Notifications and sounds",
                    "Voice"
                ],
                vec![
                    "Agents",
                    "Defaults",
                    "Brains",
                    "Skills",
                    "Spools",
                    "Chat apps",
                    "Secrets",
                    "Plugins"
                ],
                vec!["Routines", "Tasks"],
            ]
        );
        let screens = |q: &str| -> Vec<Screen> {
            settings_found(q)
                .into_iter()
                .map(|(_, _, _, s)| s)
                .collect()
        };
        // The pages that went, by their names, find where they went.
        assert!(screens("rules") == vec![Screen::Defaults]);
        assert!(screens("emoji") == vec![Screen::Appearance]);
        assert!(screens("skin tone") == vec![Screen::Appearance]);
        assert!(screens("import") == vec![Screen::Profile]);
        assert!(screens("openbot") == vec![Screen::Profile]);
        assert!(screens("proposals") == vec![Screen::Profile, Screen::Skills]);
        assert!(screens("mcp") == vec![Screen::Spools]);
        assert!(screens("MCP servers") == vec![Screen::Spools]);
        assert!(screens("add by hand") == vec![Screen::Spools]);
    }
}
