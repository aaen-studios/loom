//! The settings overview and profile studio share a floating or docked window.

use super::*;
use crate::loops;

pub(super) const POPUP_RADIUS: f32 = 25.;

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
        // The big picture: its Loop, or its own picture when it shows it. A click opens
        // Upload image… and Remove image (docs/agents.md, "Its picture").
        let high = if stacked { 104. } else { 176. };
        let open = self.picture_menu;
        let hero = div()
            .id("profile-hero")
            .group("profile-hero")
            .role(Role::Button)
            .aria_label("Change picture")
            .relative()
            .w_full()
            .h(px(high))
            .flex()
            .items_center()
            .justify_center()
            .bg(wash)
            .rounded(px(18.))
            .cursor_pointer()
            .when(self.model.picture.going_up(&a.id), |d| d.opacity(0.45))
            .child(loops::agent(
                a,
                mood,
                tint,
                if stacked { (106., 94.) } else { (146., 136.) },
                snapped.or(self.model.finished_at(&a.id)),
            ))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(18.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .bg(gpui_kit::black().opacity(0.45))
                    .text_color(gpui_kit::white())
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .opacity(if open { 1. } else { 0. })
                    .group_hover("profile-hero", |s| s.opacity(1.))
                    .child(Icon::new(Ico::Camera).small())
                    .child("Change picture"),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                // The click that closed it, outside it, doesn't open it again.
                if this
                    .picture_menu_closed_at
                    .is_some_and(|at| at.elapsed().as_millis() < 300)
                {
                    return;
                }
                this.picture_menu = !this.picture_menu;
                cx.notify()
            }));
        let hero = div()
            .relative()
            .flex_none()
            .when(!stacked, |d| d.w(relative(0.36)))
            .child(hero)
            .when(open, |d| {
                d.child(
                    div().absolute().top(px(high - 34.)).left(px(14.)).child(
                        deferred(
                            anchored()
                                .snap_to_window_with_margin(px(space::S))
                                .child(self.picture_menu_view(a, cx)),
                        )
                        .with_priority(1),
                    ),
                )
            });
        let mut grid = div().flex().flex_col().gap(px(4.));
        for names in loops::NAMES.chunks(5) {
            let mut row = div().flex().gap(px(4.));
            for &name in names {
                // Showing its picture, no Loop is the one picked.
                let selected = a.shape != loops::PICTURE && loops::character(a) == Some(name);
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

    /// The big picture's menu: Upload image…, and Remove image when it has one.
    fn picture_menu_view(&self, a: &crate::model::Agent, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.p;
        let menu = div()
            .id("profile-picture-menu")
            .occlude()
            .min_w(px(190.))
            .p(px(6.))
            .flex()
            .flex_col()
            .menu_look(p)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.picture_menu = false;
                this.picture_menu_closed_at = Some(Instant::now());
                cx.notify()
            }))
            .child(
                self.menu_item(
                    "profile-picture-upload",
                    Ico::Upload,
                    "Upload image…",
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.picture_menu = false;
                    this.pick_agent_picture(cx);
                    cx.notify()
                })),
            );
        menu.when(!a.picture.is_empty(), |d| {
            d.child(
                self.menu_item("profile-picture-remove", Ico::Trash, "Remove image", true)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.picture_menu = false;
                        if let Some(f) = this.model.remove_picture() {
                            this.send(f);
                        }
                        cx.notify()
                    })),
            )
        })
    }

    /// Asks the system for a picture for the agent being edited: it goes up, and the
    /// crop opens on it.
    pub(super) fn pick_agent_picture(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose a picture".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await {
                let _ = this.update(cx, |loom, cx| {
                    if let Some(f) = paths
                        .first()
                        .and_then(|path| loom.model.pick_picture(&path.to_string_lossy()))
                    {
                        loom.send(f);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Crop picture, a dialog over the window while a picked picture is under its
    /// circle: drag to move, the zoom, Choose another…, Cancel and Save.
    pub(super) fn picture_crop_view(&self, cx: &mut Context<Self>) -> Option<Div> {
        const WIDE: f32 = 338.;
        const HIGH: f32 = 250.;
        const HOLE: f32 = 210.;
        let c = self.model.picture.cropping.as_ref()?;
        if self.model.editing.as_deref() != Some(c.agent.as_str()) {
            return None;
        }
        let p = self.p;
        let card = div()
            .id("crop-picture")
            .occlude()
            .w(px(WIDE + 42.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .bg(p.bg)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(20.))
            .shadow_lg()
            .child(
                div()
                    .text_size(px(size::HEADING - 5.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("Crop picture"),
            )
            .child(self.picture_crop(c, (WIDE, HIGH), HOLE, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_color(p.ink_3)
                    .child(Icon::new(Ico::Image).xsmall())
                    .child(self.zoom_track(c.zoom, cx))
                    .child(Icon::new(Ico::Image).small()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("crop-another")
                            .role(Role::Button)
                            .mr_auto()
                            .text_size(px(12.5))
                            .text_color(p.ink_2)
                            .cursor_pointer()
                            .hover(|s| s.text_color(p.ink))
                            .when(self.model.picture.going_up(&c.agent), |d| d.opacity(0.45))
                            .child("Choose another…")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick_agent_picture(cx);
                                cx.notify()
                            })),
                    )
                    .child(
                        self.button("crop-cancel", "Cancel", false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.cancel_picture();
                                cx.notify()
                            })),
                    )
                    .child(self.button("crop-save", "Save", true).on_click(cx.listener(
                        |this, _, _, cx| {
                            if let Some(f) = this.model.save_picture() {
                                this.send(f);
                            }
                            cx.notify()
                        },
                    ))),
            );
        let mut scrim = p.bg;
        scrim.a = 0.6;
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .p(px(space::XL))
                .bg(scrim)
                .child(card),
        )
    }

    /// The picture under the crop's circle, `hole` across, the rest of it dimmed, to
    /// drag; the wheel zooms.
    fn picture_crop(
        &self,
        c: &crate::model::picture::Cropping,
        (wide, high): (f32, f32),
        hole: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let k = c.scale(hole);
        let (w, h) = (c.width * k, c.height * k);
        let (left, top) = (wide / 2. - c.x * k, high / 2. - c.y * k);
        let shade = canvas(
            |_, _, _| {},
            move |b, _, window, _| {
                let (x0, y0) = (b.origin.x.as_f32(), b.origin.y.as_f32());
                let (bw, bh) = (b.size.width.as_f32(), b.size.height.as_f32());
                let (cx0, cy0, r) = (x0 + bw / 2., y0 + bh / 2., hole / 2.);
                let at = |x: f32, y: f32| point(px(x), px(y));
                // The box, and the circle cut out of it: an even-odd fill.
                let mut path = PathBuilder::fill().with_style(PathStyle::Fill(
                    lyon::tessellation::FillOptions::default()
                        .with_fill_rule(lyon::tessellation::FillRule::EvenOdd),
                ));
                path.move_to(at(x0, y0));
                path.line_to(at(x0 + bw, y0));
                path.line_to(at(x0 + bw, y0 + bh));
                path.line_to(at(x0, y0 + bh));
                path.close();
                let q = r * 0.552_284_8;
                path.move_to(at(cx0 + r, cy0));
                path.cubic_bezier_to(at(cx0, cy0 + r), at(cx0 + r, cy0 + q), at(cx0 + q, cy0 + r));
                path.cubic_bezier_to(at(cx0 - r, cy0), at(cx0 - q, cy0 + r), at(cx0 - r, cy0 + q));
                path.cubic_bezier_to(at(cx0, cy0 - r), at(cx0 - r, cy0 - q), at(cx0 - q, cy0 - r));
                path.cubic_bezier_to(at(cx0 + r, cy0), at(cx0 + q, cy0 - r), at(cx0 + r, cy0 - q));
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, gpui_kit::black().opacity(0.6));
                }
            },
        )
        .absolute()
        .inset_0();
        div()
            .id("profile-crop")
            .aria_label("Drag to move")
            .relative()
            .w(px(wide))
            .h(px(high))
            .flex_none()
            .overflow_hidden()
            .rounded(px(12.))
            .bg(gpui_kit::black())
            .cursor_grab()
            .child(
                img(std::path::PathBuf::from(&c.path))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(w))
                    .h(px(h)),
            )
            .child(shade)
            .child(
                div()
                    .absolute()
                    .left(px(wide / 2. - hole / 2.))
                    .top(px(high / 2. - hole / 2.))
                    .size(px(hole))
                    .rounded_full()
                    .border_1()
                    .border_color(gpui_kit::white().opacity(0.85)),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(8.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.5))
                    .text_color(gpui_kit::white().opacity(0.8))
                    .child(Icon::new(Ico::Hand).xsmall())
                    .child("Drag to move"),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, _| this.crop_drag = Some(e.position)),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                let Some(from) = this.crop_drag else {
                    return;
                };
                if e.pressed_button != Some(MouseButton::Left) {
                    this.crop_drag = None;
                    return;
                }
                let (dx, dy) = (
                    (e.position.x - from.x).as_f32(),
                    (e.position.y - from.y).as_f32(),
                );
                this.crop_drag = Some(e.position);
                if let Some(c) = this.model.picture.cropping.as_mut() {
                    c.drag(dx, dy, hole);
                }
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.crop_drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.crop_drag = None),
            )
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                let dy = e.delta.pixel_delta(px(16.)).y.as_f32();
                if let Some(c) = this.model.picture.cropping.as_mut() {
                    c.set_zoom(c.zoom * (1. + dy / 400.));
                }
                cx.notify();
            }))
    }

    /// The crop's zoom: a track with a knob, from the whole picture to ZOOM_MOST.
    fn zoom_track(&self, zoom: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        const STEPS: usize = 24;
        let p = self.p;
        let most = crate::model::picture::ZOOM_MOST;
        let v = ((zoom - 1.) / (most - 1.)).clamp(0., 1.);
        let mut hits = div().absolute().inset_0().flex();
        for step in 0..=STEPS {
            let to = 1. + (most - 1.) * step as f32 / STEPS as f32;
            let set = move |this: &mut Loom, cx: &mut Context<Loom>| {
                if let Some(c) = this.model.picture.cropping.as_mut() {
                    if c.zoom != to {
                        c.set_zoom(to);
                        cx.notify();
                    }
                }
            };
            hits = hits.child(
                div()
                    .id(SharedString::from(format!("crop-zoom-{step}")))
                    .flex_1()
                    .h_full()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| set(this, cx)),
                    )
                    .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                        if e.pressed_button == Some(MouseButton::Left) {
                            set(this, cx)
                        }
                    })),
            );
        }
        div()
            .id("crop-zoom")
            .role(Role::Slider)
            .aria_label("Zoom")
            .relative()
            .flex_1()
            .min_w(px(48.))
            .h(px(18.))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(7.))
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(p.line_strong),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(7.))
                    .w(relative(v))
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(p.ink_2),
            )
            .child(
                div()
                    .absolute()
                    .top(px(2.))
                    .left(relative(v))
                    .ml(px(-7. * v * 2.))
                    .size(px(14.))
                    .rounded_full()
                    .border_1()
                    .border_color(p.line_strong)
                    .bg(if p.dark { p.ink } else { p.bg })
                    .shadow_sm(),
            )
            .child(hits)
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
                        this.edit_profile(id.clone(), window, cx);
                    })),
            );
        }
        self.settings_page("roster", "Agents", None, vec![grid.into_any_element()])
    }
}
