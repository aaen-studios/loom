//! The settings overview and profile studio share a floating or docked window.

use super::*;
use crate::loops;

pub(super) const HOME: (f32, f32) = (774., 580.);

#[derive(Clone, Copy)]
pub(super) enum Mark {
    Smile,
    Pin,
    Monitor,
    Settings,
    Update,
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl Mark {
    pub(super) fn draw(self, size: f32) -> Icon {
        let (name, path) = match self {
            Self::Smile => (
                "smile",
                r#"<circle cx="12" cy="12" r="9.5"/><path d="M8.5 10v.5m7-.5v.5M8 15q4 4 8 0"/>"#,
            ),
            Self::Pin => (
                "pin",
                r#"<path transform="rotate(39 12 12)" d="M8 3h8m-7 0v7l-3.5 4v1.5h13V14L15 10V3M12 15.5V22"/>"#,
            ),
            Self::Monitor => (
                "monitor",
                r#"<rect x="2" y="4" width="20" height="13.5" rx="3"/><path d="M12 17.5V21M8 21h8"/>"#,
            ),
            Self::Settings => (
                "settings",
                r#"<path d="M3 7h4m5 0h9M3 17h10m5 0h3"/><circle cx="9.5" cy="7" r="2.5"/><circle cx="15.5" cy="17" r="2.5"/>"#,
            ),
            Self::Update => (
                "update",
                r#"<path d="M4 11a8 8 0 0 1 14-4l2 2m0-5v5h-5M20 13a8 8 0 0 1-14 4l-2-2m0 5v-5h5"/>"#,
            ),
            Self::Minimize => ("minimize", r#"<path d="M5 12h14"/>"#),
            Self::Maximize => (
                "maximize",
                r#"<rect x="5" y="5" width="14" height="14" rx="2"/>"#,
            ),
            Self::Restore => (
                "restore",
                r#"<rect x="4" y="8" width="12" height="12" rx="2"/><path d="M8 5q0-1 2-1h8q2 0 2 2v8q0 2-1 2"/>"#,
            ),
            Self::Close => ("close", r#"<path d="M6 6l12 12M6 18 18 6"/>"#),
        };
        let mark = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round">{path}</svg>"#
        );
        Icon::empty()
            .path(crate::runtime_svg(&format!("folio/{name}.svg"), &mark))
            .size(px(size))
    }
}
pub(super) const TABS: [&str; 9] = [
    "Profile",
    "Brain",
    "Permissions",
    "Memories",
    "Skills",
    "Files",
    "Connections",
    "Routines",
    "Activity",
];

impl Loom {
    pub(super) fn accent(&self) -> Hsla {
        thread::color(
            self.model
                .selected
                .as_ref()
                .and_then(|id| self.model.agent(id))
                .map_or("sky", |a| &a.color),
            self.p.dark,
        )
    }

    pub(super) fn dock_width(&self, window: f32) -> Option<f32> {
        if !self.settings_docked || self.popup.is_none() || self.live_shown() {
            return None;
        }
        let room = window - self.bar_width(window);
        (room >= CHAT_LEAST + 448.).then(|| (room * 0.42).clamp(448., 560.).min(room - CHAT_LEAST))
    }

    pub(super) fn dock_toggle(&self, docked: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let label = if docked {
            "Float over chat"
        } else {
            "Show beside chat"
        };
        div()
            .id("settings-dock")
            .role(Role::Button)
            .aria_label(label)
            .size(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.))
            .cursor_pointer()
            .text_color(self.p.ink_2)
            .soft_hover(transparent_black(), self.p.hover, None)
            .child(Icon::new(if docked {
                Ico::Square
            } else {
                Ico::PanelRight
            }))
            .tooltip(tip(label))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.settings_docked = !docked;
                cx.notify()
            }))
    }

    pub(super) fn profile_look(&self, room: f32, cx: &mut Context<Self>) -> Div {
        let Some(a) = self
            .model
            .editing
            .as_ref()
            .and_then(|id| self.model.agent(id))
        else {
            return div();
        };
        let p = self.p;
        let tint = thread::color(&a.color, p.dark);
        let wash = motion::mix(p.bg, tint, 0.11);
        let stacked = room < 500.;
        let (mood, snapped) = fidget(&a.id, self.model.mood(&a.id));
        let hero = div()
            .when(!stacked, |d| d.w(relative(0.36)))
            .h(px(if stacked { 104. } else { 176. }))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .bg(wash)
            .rounded(px(18.))
            .child(loops::agent(
                a,
                mood,
                tint,
                if stacked { (106., 94.) } else { (146., 136.) },
                snapped.or(self.model.finished_at(&a.id)),
            ));
        let mut grid = div().flex().flex_col().gap(px(4.));
        for names in loops::NAMES.chunks(5) {
            let mut row = div().flex().gap(px(4.));
            for &name in names {
                let selected = loops::character(a) == Some(name);
                row = row.child(
                    div()
                        .id(SharedString::from(format!("profile-loop-{name}")))
                        .role(Role::Button)
                        .aria_label(name)
                        .tooltip(tip(name))
                        .flex_1()
                        .h(px(40.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(11.))
                        .border_1()
                        .border_color(if selected {
                            motion::mix(p.bg, tint, 0.36)
                        } else {
                            transparent_black()
                        })
                        .soft_hover(
                            if selected { wash } else { transparent_black() },
                            wash,
                            None,
                        )
                        .cursor_pointer()
                        .child(loops::face(name, Mood::Idle, tint, (30., 30.), None))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(f) = this.model.set_shape(name) {
                                this.send(f);
                            }
                            cx.notify()
                        })),
                );
            }
            grid = grid.child(row);
        }
        let available = if stacked { room } else { room * 0.64 - 22. };
        div()
            .flex()
            .when(stacked, |d| d.flex_col())
            .gap(px(if stacked { 10. } else { 22. }))
            .child(hero)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(grid)
                    .child(self.look_picker(available, cx)),
            )
    }

    pub(super) fn profile_nav(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.p;
        let mut nav = div()
            .id("profile-nav")
            .w(px(layout::NAV))
            .h_full()
            .flex_none()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .bg(p.side)
            .border_r_1()
            .border_color(p.line)
            .p(px(14.))
            .gap(px(3.))
            .child(
                self.menu_item("all-agents", Ico::ArrowLeft, "All agents", false)
                    .on_click(cx.listener(|this, _, _, cx| this.open(Screen::Agents, cx))),
            );
        if let Some(a) = self
            .model
            .editing
            .as_ref()
            .and_then(|id| self.model.agent(id))
        {
            nav = nav.child(
                div()
                    .flex()
                    .items_center()
                    .p(px(9.))
                    .mb(px(8.))
                    .gap(px(10.))
                    .child(loops::agent(
                        a,
                        Mood::Idle,
                        thread::color(&a.color, p.dark),
                        (30., 30.),
                        None,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(a.name.clone()),
                    ),
            );
        }
        for (i, icon) in [
            Ico::CircleUserRound,
            Ico::Brain,
            Ico::ShieldCheck,
            Ico::BookOpen,
            Ico::Spool,
            Ico::Folder,
            Ico::Puzzle,
            Ico::Clock,
            Ico::Activity,
        ]
        .into_iter()
        .enumerate()
        {
            let name = TABS[i];
            if i == 3 || i == 6 {
                nav = nav.child(div().h(px(1.)).flex_none().bg(p.line).my(px(9.)));
            }
            nav = nav.child(
                div()
                    .id(("profile-page", i))
                    .flex()
                    .items_center()
                    .h(px(37.))
                    .flex_none()
                    .rounded(px(10.))
                    .cursor_pointer()
                    .gap(px(11.))
                    .px(px(11.))
                    .text_size(px(14.))
                    .text_color(p.ink_2)
                    .soft_hover(transparent_black(), p.hover, None)
                    .when(self.edit_tab == i, |d| {
                        d.bg(p.bg)
                            .shadow_sm()
                            .text_color(p.ink)
                            .font_weight(FontWeight::MEDIUM)
                    })
                    .child(
                        Icon::new(icon).when(self.edit_tab == i, |d| d.text_color(self.accent())),
                    )
                    .child(name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_tab = i;
                        cx.notify()
                    })),
            );
        }
        nav
    }

    pub(super) fn roster(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let mut grid = div().flex().flex_wrap().gap(px(12.));
        for a in self.model.agents.iter() {
            let id = a.id.clone();
            let tint = thread::color(&a.color, p.dark);
            grid = grid.child(
                div()
                    .id(SharedString::from(format!("roster-{id}")))
                    .w(relative(0.48))
                    .min_w(px(190.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .rounded(px(17.))
                    .border_1()
                    .border_color(p.line)
                    .p(px(14.))
                    .cursor_pointer()
                    .soft_hover(p.bg, p.hover, None)
                    .child(
                        div()
                            .rounded(px(16.))
                            .p(px(9.))
                            .bg(motion::mix(p.bg, tint, 0.12))
                            .child(loops::agent(
                                a,
                                self.model.mood(&id),
                                tint,
                                (36., 36.),
                                self.model.finished_at(&id),
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(a.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.5))
                                    .text_color(p.ink_3)
                                    .child(a.for_line.clone()),
                            ),
                    )
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .small()
                            .text_color(p.ink_3),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select(id.clone(), cx);
                        this.open_edit_agent(window, cx);
                    })),
            );
        }
        self.settings_page("roster", "Agents", None, vec![grid.into_any_element()])
    }
}
