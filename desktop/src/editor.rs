//! The agent editor shares one draft and one open picker across its pages.
use super::*;
use folio::TABS;

pub(super) fn heading(label: &'static str) -> Div {
    div()
        .text_size(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
}

fn arrow() -> Icon {
    Icon::new(Ico::ChevronDown).size(px(16.))
}

pub(super) fn line(label: &str, value: String) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(9.))
        .text_size(px(14.))
        .child(div().flex_1().min_w_0().child(label.to_string()))
        .child(
            div()
                .max_w(relative(0.6))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(value),
        )
        .child(arrow())
}

impl Loom {
    pub(super) fn editor_picker(
        &self,
        id: &str,
        label: &str,
        button: Div,
        menu: Div,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let open = self.edit_pop.as_deref() == Some(id);
        let key = id.to_owned();
        button
            .id(SharedString::from(key.clone()))
            .role(Role::Button)
            .aria_label(label.to_owned())
            .cursor_pointer()
            .relative()
            .min_w_0()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit_pop = (!open).then(|| key.clone());
                cx.notify();
            }))
            .when(open, |d| {
                let k = motion::enter("editor-menu", cx);
                let list = menu
                    .opacity(k)
                    .relative()
                    .top(px(5. * (1. - k)))
                    .id("editor-options")
                    .max_h(px((self.window_h - 36.).clamp(100., 360.)))
                    .overflow_y_scroll()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.edit_pop = None;
                        cx.notify();
                    }))
                    .on_click(|_, _, cx| cx.stop_propagation());
                d.child(
                    div()
                        .absolute()
                        .right_0()
                        .top(relative(1.))
                        .mt(px(4.))
                        .child(
                            deferred(
                                anchored()
                                    .anchor(Anchor::TopRight)
                                    .snap_to_window_with_margin(px(8.))
                                    .child(list),
                            )
                            .with_priority(2),
                        ),
                )
            })
    }

    fn edit_section(&mut self, i: usize, cx: &mut Context<Self>) {
        self.edit_pop = None;
        self.edit_tab = i;
        self.shape_open = false;
        self.custom_color = false;
        self.computer_remove_armed = false;
        self.manage_computer = false;
        self.private_armed = false;
        self.fresh_armed = false;
        cx.notify();
    }

    pub(super) fn edit_nav(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let n = if width >= 740. {
            4
        } else if width >= 630. {
            3
        } else {
            0
        };
        let mut nav = div()
            .h(px(70.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .mx(px(if width < 450. { 12. } else { 24. }))
            .pr(px(74.))
            .border_b_1()
            .border_color(p.line);
        if let Some(a) = self
            .model
            .editing
            .as_ref()
            .and_then(|id| self.model.agent(id))
        {
            nav = nav.child(
                div()
                    .id("all-agents")
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .cursor_pointer()
                    .tooltip(tip("All agents"))
                    .child(crate::loops::agent(
                        a,
                        Mood::Idle,
                        thread::color(&a.color, p.dark),
                        (28., 28.),
                        None,
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(16.))
                            .child(a.name.clone()),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open(Screen::Agents, cx))),
            );
        }
        let mut menu = menu_card(p, 216.);
        for (i, name) in TABS.into_iter().enumerate() {
            let selected = self.edit_tab == i;
            let button = div()
                .id(("profile-page", i))
                .role(Role::Button)
                .aria_label(name)
                .h(px(34.))
                .px(px(10.))
                .rounded(px(10.))
                .cursor_pointer()
                .flex()
                .items_center()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if selected { p.ink } else { p.ink_2 })
                .soft_hover(
                    if selected {
                        p.hover
                    } else {
                        transparent_black()
                    },
                    p.hover,
                    None,
                )
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| this.edit_section(i, cx)));
            if i < n {
                nav = nav.child(button.flex_none());
            } else {
                menu = menu.child(button.flex_none());
            }
        }
        let more = if self.edit_tab < n {
            "More"
        } else {
            TABS[self.edit_tab]
        };
        nav.child(
            self.editor_picker(
                "edit-more",
                more,
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(9.))
                    .h(px(34.))
                    .rounded(px(10.))
                    .text_size(px(14.))
                    .when(self.edit_tab >= n, |d| d.bg(p.hover))
                    .child(div().truncate().child(more))
                    .child(arrow()),
                menu,
                cx,
            ),
        )
    }

    fn edit_choice(
        &self,
        id: &str,
        values: Vec<(String, String)>,
        own: Option<String>,
        default: String,
        pick: Pick,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p;
        let mut menu = menu_card(p, 258.);
        for (value, title) in values {
            let follows = value == default;
            let selected = own.as_ref().unwrap_or(&default) == &value;
            let action = pick.clone();
            let label = if follows && !title.to_lowercase().contains("default") {
                format!("{title} (default)")
            } else {
                title
            };
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("{id}-{value}")))
                    .role(Role::MenuItem)
                    .aria_label(label.clone())
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(9.))
                    .flex_none()
                    .rounded(px(9.))
                    .text_size(px(14.))
                    .soft_hover(transparent_black(), p.hover, None)
                    .child(div().flex_1().min_w_0().child(label))
                    .when(selected, |d| d.child(Icon::new(Ico::Check).small()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_pop = None;
                        if let Some(f) = action(this, (!follows).then_some(value.as_str())) {
                            this.send(f);
                        }
                        cx.notify();
                    })),
            );
        }
        menu
    }

    /// An explicit pick remains distinct from following a changing default.
    fn inherit(&self, id: &'static str, own: bool, pick: Pick, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        div().when(own, |d| {
            d.child(
                div()
                    .id(id)
                    .text_size(px(12.))
                    .text_color(p.ink_2)
                    .cursor_pointer()
                    .hover(|s| s.text_color(p.ink).underline())
                    .child("Use default")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(f) = pick(this, None) {
                            this.send(f);
                        }
                        cx.notify();
                    })),
            )
        })
    }

    pub(super) fn approval_modes(&self, compact: bool, cx: &mut Context<Self>) -> Div {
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
        let agent = a.id.clone();
        let reset = self.inherit(
            "mode-default",
            !a.permission.is_empty(),
            Rc::new(move |this, v| this.model.set_permission(&agent, v)),
            cx,
        );
        let mut modes = div().flex().gap(px(12.)).when(compact, |d| d.flex_col());
        for (value, label) in [
            ("ask", "Always"),
            ("auto", "When risky"),
            ("allow", "Never"),
        ] {
            let on = a.mode() == value;
            let id = a.id.clone();
            modes = modes.child(
                div()
                    .id(SharedString::from(format!("edit-mode-{value}")))
                    .role(Role::Button)
                    .aria_label(format!("Ask before acting: {label}"))
                    .when(!compact, |d| d.flex_1())
                    .h(px(if compact { 44. } else { 58. }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(18.))
                    .rounded(px(14.))
                    .cursor_pointer()
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .border_1()
                    .border_color(if on {
                        motion::mix(p.bg, tint, 0.52)
                    } else {
                        p.line_strong
                    })
                    .when(on, |d| d.bg(motion::mix(p.bg, tint, 0.11)))
                    .when(!on, |d| d.hover(|s| s.bg(p.hover)))
                    .child(label)
                    .child(
                        div()
                            .size(px(17.))
                            .rounded_full()
                            .border_1()
                            .border_color(p.line_strong)
                            .when(on, |d| {
                                d.border_color(motion::mix(p.ink, tint, 0.48))
                                    .border(px(5.))
                            }),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(f) = this.model.set_permission(&id, Some(value)) {
                            this.send(f);
                        }
                        cx.notify();
                    })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(15.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(heading("Ask before acting"))
                    .child(reset),
            )
            .child(modes)
    }

    pub(super) fn brain_controls(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let Some(a) = self
            .model
            .editing
            .as_ref()
            .and_then(|id| self.model.agent(id))
        else {
            return div();
        };
        let p = self.p;
        let defaults = &self.model.defaults;
        let mut body = div().flex().flex_col().gap(px(22.)).text_size(px(15.));
        let mut tiles = div().flex().gap(px(14.)).when(compact, |d| d.flex_col());
        let options = a.picks();
        let stack = compact || options.len() > 2;
        for o in &options {
            let model = o.category == "model";
            let key = format!("edit-pick-{}", o.id);
            let default = a.followed(&o.id);
            let (agent, option) = (a.id.clone(), o.id.clone());
            let mut choices = o.values.clone();
            if !choices.iter().any(|(v, _)| v == &default) {
                choices.insert(0, (default.clone(), value_name(o, &default)));
            }
            let menu = self.edit_choice(
                &key,
                choices,
                (!a.follows(&o.id)).then(|| a.chosen(&o.id)),
                default,
                Rc::new(move |this, v| match v {
                    None => this.model.follow_config(&agent, &option),
                    Some(v) => this.model.set_config(&agent, &option, v),
                }),
                cx,
            );
            let value = value_name(o, &a.chosen(&o.id));
            let label = value
                .strip_prefix(&format!("{} ", o.name))
                .unwrap_or(&value);
            let tile = div()
                .when(!stack, |d| {
                    d.flex_1().flex_grow(if model { 1.65 } else { 1. })
                })
                .rounded(px(18.))
                .bg(if model {
                    motion::mix(p.bg, thread::color(&a.color, p.dark), 0.11)
                } else {
                    p.side
                })
                .h(px(if stack { 90. } else { 124. }))
                .px(px(20.))
                .flex()
                .gap(px(12.))
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(if stack { 7. } else { 17. }))
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(p.ink_2)
                                .child(o.name.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(if model && !stack { 28. } else { 21. }))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(label.to_owned()),
                        ),
                )
                .child(arrow());
            tiles = tiles.child(self.editor_picker(
                &key,
                &format!("{}: {label}", o.name),
                tile,
                menu,
                cx,
            ));
        }
        if !options.is_empty() {
            body = body.child(tiles.when(stack, |d| d.flex_col()));
        }

        let backup = if defaults.backup.is_empty() {
            "none"
        } else {
            &defaults.backup
        };
        let own = (!a.backup.is_empty()).then(|| a.backup.clone());
        let value = own.as_deref().unwrap_or(backup);
        let mut title = if value == "none" {
            "None".to_owned()
        } else {
            self.model.program_title(value)
        };
        if own.is_none() {
            title.push_str(" (default)");
        }
        let mut programs = vec![("none".into(), "None".into())];
        for name in &self.model.programs {
            if *name != a.program {
                programs.push((name.clone(), self.model.program_title(name)));
            }
        }
        if !programs.iter().any(|(name, _)| name == backup) {
            programs.push((backup.to_owned(), self.model.program_title(backup)));
        }
        let id = a.id.clone();
        let menu = self.edit_choice(
            "edit-backup",
            programs,
            own,
            backup.into(),
            Rc::new(move |this, v| this.model.set_backup(&id, v)),
            cx,
        );
        body = body
            .child(self.editor_picker(
                "backup-program",
                "Backup program",
                line("Backup program", title).py(px(9.)),
                menu,
                cx,
            ))
            .child(div().h(px(1.)).bg(p.line));

        let default = match defaults.busy.as_str() {
            "queue" => "queue",
            "background" => "background",
            _ => "steer",
        };
        let busy = if a.busy.is_empty() {
            default
        } else {
            a.busy.as_str()
        };
        let mut track = div()
            .flex()
            .rounded(px(12.))
            .p(px(3.))
            .bg(p.hover)
            .when(compact, |d| d.flex_col());
        for (v, name) in [
            ("queue", "Queue messages"),
            ("steer", "Steer now"),
            ("background", "Work in background"),
        ] {
            let id = a.id.clone();
            track = track.child(
                div()
                    .id(SharedString::from(format!("edit-busy-{v}")))
                    .cursor_pointer()
                    .rounded(px(10.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .h(px(34.))
                    .text_size(px(13.))
                    .px(px(15.))
                    .when(v == busy, |d| d.bg(p.bg).shadow_sm())
                    .child(name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(f) = this.model.set_busy(&id, Some(v)) {
                            this.send(f);
                        }
                        cx.notify();
                    })),
            );
        }
        let id = a.id.clone();
        body = body.child(
            div()
                .flex()
                .gap(px(10.))
                .justify_between()
                .when(compact, |d| d.flex_col())
                .when(!compact, |d| d.items_center())
                .child(div().child(heading("While answering")).child(self.inherit(
                    "busy-default",
                    !a.busy.is_empty(),
                    Rc::new(move |this, v| this.model.set_busy(&id, v)),
                    cx,
                )))
                .child(track),
        );
        if busy == "background" {
            let id = a.id.clone();
            let workers = self.edit_choice(
                "edit-workers",
                (1..=5).map(|i| (i.to_string(), i.to_string())).collect(),
                a.workers.map(|n| n.to_string()),
                defaults.workers.to_string(),
                Rc::new(move |this, v| this.model.set_workers(&id, v)),
                cx,
            );
            let budget = tokens_short(a.worker_budget.unwrap_or(defaults.worker_budget));
            let used = self
                .model
                .worker_rooms
                .get(&a.id)
                .map_or(0, |r| r.tokens_today);
            let box_for = |name: &str, value: String| {
                line(name, value)
                    .rounded(px(14.))
                    .border_1()
                    .border_color(p.line_strong)
                    .h(px(62.))
                    .px(px(15.))
                    .when(!compact, |d| d.flex_1())
            };
            body = body.child(
                div()
                    .flex()
                    .gap(px(14.))
                    .when(compact, |d| d.flex_col())
                    .child(self.editor_picker(
                        "workers",
                        "Workers at once",
                        box_for(
                            "Workers at once",
                            a.workers.unwrap_or(defaults.workers).to_string(),
                        ),
                        workers,
                        cx,
                    ))
                    .child(self.editor_picker(
                        "tokens",
                        "Daily tokens",
                        box_for(
                            "Daily tokens",
                            format!("{} of {budget}", tokens_short(used)),
                        ),
                        menu_card(p, 256.).child(self.budget_field("edit-budget", Some(a), cx)),
                        cx,
                    )),
            );
        }
        let id = a.id.clone();
        let on = a.suggest.unwrap_or(defaults.suggest);
        let suggest =
            self.switch("edit-suggest", on)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(f) = this
                        .model
                        .set_suggest(&id, Some(if on { "off" } else { "on" }))
                    {
                        this.send(f);
                    }
                    cx.notify();
                }));
        let id = a.id.clone();
        body.child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .py(px(8.))
                .child(div().flex_1().child("Suggest next message"))
                .child(self.inherit(
                    "suggest-default",
                    a.suggest.is_some(),
                    Rc::new(move |this, v| this.model.set_suggest(&id, v)),
                    cx,
                ))
                .child(suggest),
        )
    }
}
