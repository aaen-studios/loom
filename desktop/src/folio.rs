//! The settings overview and profile studio share a floating or docked window.

use super::*;
use crate::loops;

pub(super) const HOME: (f32, f32) = (744., 558.);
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

pub(super) fn bobbin(color: Hsla, width: f32) -> impl IntoElement {
    const MARK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 74 52" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round">
        <path d="M36 37Q46 47 66 33"/>
        <g transform="rotate(-9 23 25)">
        <path d="M10 13Q7 8 13 7Q26 5 37 7Q43 8 39 13L35 15Q34 26 36 36Q44 38 40 43Q28 46 10 44Q4 43 9 38L13 36L12 15Z" fill="currentColor" fill-opacity=".09"/>
        <path d="M12 15L35 15M13 36Q24 37 36 36M20 23v4M28 23v4"/></g>
        <path d="M45 13L51 6M49 19L58 17M49 25L54 28"/></svg>"#;
    svg()
        .path(crate::runtime_svg("loom/bobbin.svg", MARK))
        .w(px(width))
        .h(px(width * 52. / 74.))
        .text_color(color)
}

// The System thumbnail cuts the same miniature chat diagonally, light over dark.
fn miniature(theme: Theme) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let sx = bounds.size.width.as_f32() / 100.;
            let sy = bounds.size.height.as_f32() / 65.;
            let at = |x: f32, y: f32| point(bounds.left() + px(x * sx), bounds.top() + px(y * sy));
            let rect = |x, y, w: f32, h: f32| Bounds::new(at(x, y), size(px(w * sx), px(h * sy)));
            let shade = |dark, light| if theme == Theme::Dark { dark } else { light };
            let dark = 0x17171a;
            window.paint_quad(fill(bounds, rgb(shade(dark, 0xffffff))));
            if theme == Theme::System {
                let mut path = PathBuilder::fill();
                path.move_to(at(65., 0.));
                path.line_to(at(100., 0.));
                path.line_to(at(100., 65.));
                path.line_to(at(35., 65.));
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(dark));
                }
            }
            for (x, y, w, h) in [
                (7., 12., 11., 41.),
                (45., 8., 24., 6.),
                (24., 47., 67., 10.),
                (55., 20., 35., 9.),
                (26., 34., 39., 2.5),
                (26., 39., 24., 2.5),
            ] {
                let (dark, light) = if y == 34. || y == 39. {
                    (0xa3a4b0, 0x91929e)
                } else {
                    (0x36373e, 0xe8e9ed)
                };
                let quad = rect(x, y, w, h);
                let r = px(h.min(w) * sx * 0.5);
                window.paint_quad(fill(quad, rgb(shade(dark, light))).corner_radii(r));
                if theme == Theme::System {
                    let mask = ContentMask {
                        bounds: rect(65. - (y + h / 2.) * 30. / 65., 0., 90., 65.),
                    };
                    window.with_content_mask(Some(mask), |window| {
                        window.paint_quad(fill(quad, rgb(dark)).corner_radii(r));
                    });
                }
            }
            for (i, c) in [0xcc6327, 0x1483bf, 0x8058dd].into_iter().enumerate() {
                window.paint_quad(
                    fill(rect(10., 20.5 + 9. * i as f32, 5., 5.), rgb(c)).corner_radii(px(4.)),
                );
            }
            window.paint_quad(
                fill(
                    rect(81.5, 48.5, 7., 7.),
                    rgb(if theme == Theme::Light {
                        0x24242a
                    } else {
                        0xffffff
                    }),
                )
                .corner_radii(px(4.)),
            );
        },
    )
    .size_full()
}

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

    pub(super) fn theme_samples(&self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let mut row = div().flex().gap(px(8.)).w_full();
        for (theme, label) in [
            (Theme::Light, "Light"),
            (Theme::Dark, "Dark"),
            (Theme::System, "System"),
        ] {
            let on = theme == self.prefs.theme;
            row = row.child(
                div()
                    .id(SharedString::from(format!("theme-preview-{label}")))
                    .role(Role::Button)
                    .aria_label(label)
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.5))
                    .text_color(if on { p.ink } else { p.ink_2 })
                    .child(
                        div()
                            .w_full()
                            .h(px(66.))
                            .p(px(3.))
                            .rounded(px(12.))
                            .border_2()
                            .border_color(if on {
                                self.accent()
                            } else {
                                transparent_black()
                            })
                            .child(
                                div()
                                    .size_full()
                                    .overflow_hidden()
                                    .rounded(px(9.))
                                    .child(miniature(theme)),
                            ),
                    )
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_prefs(|p| p.theme = theme, window, cx);
                    })),
            );
        }
        row
    }

    pub(super) fn chat_preview(&self) -> Div {
        let p = self.p;
        let accent = self.accent();
        let agent = self
            .model
            .selected
            .as_ref()
            .and_then(|id| self.model.agent(id));
        let mine = person_bubble(p, accent, self.prefs.vibrant());
        div()
            .w_full()
            .flex()
            .justify_center()
            .py(px(24.))
            .px(px(20.))
            .bg(motion::mix(p.bg, accent, 0.11))
            .rounded(px(18.))
            .child(
                div()
                    .w_full()
                    .max_w(px(380.))
                    .rounded(px(16.))
                    .shadow_md()
                    .bg(p.bg)
                    .p(px(17.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .text_size(px(14. * self.prefs.text_scale()))
                    .child(
                        div().flex().justify_end().child(
                            div()
                                .bg(mine)
                                .rounded(px(14.))
                                .rounded_br(px(3.))
                                .px(px(12.))
                                .py(px(8.))
                                .child("When's my next meeting?"),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(9.))
                            .when_some(agent, |d, a| {
                                d.child(loops::agent(a, Mood::Idle, accent, (24., 24.), None))
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(
                                                agent.map_or("Juniper", |a| &a.name).to_string(),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .when(self.prefs.bubbles, |d| {
                                                d.rounded(px(14.))
                                                    .rounded_tl(px(3.))
                                                    .bg(p.side)
                                                    .px(px(11.))
                                                    .py(px(7.))
                                            })
                                            .child("Design review at 13:30."),
                                    ),
                            ),
                    ),
            )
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
