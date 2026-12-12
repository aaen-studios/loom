//! The chat popover and the Brain tab use the same searchable catalog.
use super::*;
use model::picker::Brain;

impl Loom {
    fn model_controls(&self, b: &Brain, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let mut body = div().flex().flex_col().gap(px(8.)).text_size(px(14.));
        for o in b
            .options
            .iter()
            .filter(|o| o.category != "model" && !o.options.is_empty())
        {
            let mut track = div()
                .flex()
                .flex_wrap()
                .gap(px(3.))
                .p(px(3.))
                .rounded(px(11.))
                .bg(p.side);
            for choice in &o.options {
                let (name, key, value) = (b.name.clone(), o.id.clone(), choice.value.clone());
                let active = b.selected(o) == value;
                let follows = b.default_for(o) == value;
                let label = choice.name.clone();
                track = track.child(
                    div()
                        .id(SharedString::from(format!("option-{key}-{value}")))
                        .role(Role::Button)
                        .aria_label(format!("{}: {label}", o.name))
                        .cursor_pointer()
                        .rounded(px(8.))
                        .px(px(9.))
                        .py(px(6.))
                        .text_size(px(13.))
                        .text_color(if active { p.ink } else { p.ink_2 })
                        .when(active, |d| d.bg(p.bg).shadow_sm())
                        .when(follows, |d| {
                            d.tooltip(tip_text(format!("Default: {label}")))
                        })
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model
                                .choose(&name, &key, (!follows).then_some(value.as_str()));
                            cx.notify();
                        })),
                );
            }
            body = body.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .child(if o.category == "thought_level" {
                        "Effort".to_string()
                    } else {
                        o.name.clone()
                    })
                    .child(track),
            );
        }
        body
    }

    fn save_picks(&self, editor: bool, cx: &mut Context<Self>) -> Div {
        let p = &self.model.picker;
        let ready = p.changed() && !p.busy() && (editor || p.chat.is_some());
        let label = if p.saving {
            "Saving..."
        } else if editor {
            "Save default"
        } else {
            "Apply to chat"
        };
        let text = p
            .selected()
            .map(|b| format!("{} · {}", b.title, b.words(false)))
            .unwrap_or_default();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .justify_between()
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_color(self.p.ink_2)
                    .text_size(px(13.))
                    .child(text),
            )
            .child(
                self.small_button("apply-picks", label, true)
                    .when(!ready, |d| d.opacity(0.45))
                    .when(ready, |d| {
                        d.on_click(cx.listener(|this, _, _, cx| {
                            if let Some(f) = this.model.apply_picker() {
                                this.send(f);
                            }
                            cx.notify();
                        }))
                    }),
            )
    }

    fn pick_model(&mut self, name: &str, key: &str, value: Option<&str>, cx: &mut Context<Self>) {
        if let Some(f) = self.model.choose(name, key, value) {
            self.send(f);
        }
        self.edit_pop = None;
        cx.notify();
    }

    pub(super) fn model_panel(&self, editor: bool, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let draft = &self.model.picker;
        let scope = if editor {
            Some(&draft.selected)
        } else {
            draft.all.as_ref()
        };
        let query = self.model_search.read(cx).value().to_string();
        let mut panel = menu_card(p, self.picker_width)
            .p(px(15.))
            .gap(px(11.))
            .text_color(p.ink)
            .text_size(px(15.))
            .max_h(px((self.window_h - 32.).max(180.)))
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                if editor {
                    this.edit_pop = None;
                } else {
                    this.menu = None;
                }
                cx.notify();
            }));
        if !editor {
            let mut head = div().flex().items_center().justify_between();
            if let Some(name) = scope {
                head = head
                    .child(
                        self.small_button("back-models", "All brains", false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.picker.all = None;
                                cx.notify();
                            })),
                    )
                    .child(self.model.program_title(name));
            } else {
                head = head.child(editor::heading("This chat"));
            }
            panel = panel.child(
                head.child(self.small_button("close-models", "Close", false).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        cx.notify();
                    }),
                )),
            );
        }
        panel = panel.child(div().flex_none().child(Input::new(&self.model_search)));
        let mut list = div()
            .id(SharedString::from(format!("models-{scope:?}-{query}")))
            .flex()
            .flex_col()
            .min_h_0()
            .max_h(px((self.window_h - 392.).clamp(100., 380.)))
            .overflow_y_scroll()
            .gap(px(3.));
        let mut count = 0;
        for brain in &draft.programs {
            if scope.is_some_and(|s| s != &brain.name) {
                continue;
            }
            let rows = brain.rows(&query, scope.is_some());
            if !query.is_empty()
                && rows.is_empty()
                && !brain.title.to_lowercase().contains(&query.to_lowercase())
            {
                continue;
            }
            let active = brain.name == draft.selected;
            let name = brain.name.clone();
            let mut head = div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(9.))
                .py(px(6.))
                .child(self.brain_icon(self.model.program_listed(&name), 18.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(brain.title.clone()),
                );
            if scope.is_none() || brain.model().is_none() {
                head = head.child(
                    self.small_button(format!("all-{name}"), "All models", false)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.model.picker.all = Some(name.clone());
                            this.model_search.update(cx, |s, cx| {
                                s.set_value("", window, cx);
                                s.focus(window, cx);
                            });
                            if let Some(f) = this.model.refresh_models(&name) {
                                this.send(f);
                            }
                            cx.notify();
                        })),
                );
            }
            list = list.child(head);
            let Some(m) = brain.model() else { continue };
            if query.is_empty() {
                let (program, key) = (brain.name.clone(), m.id.clone());
                let default = brain.words(true);
                list = list.child(
                    div()
                        .id(SharedString::from(format!("default-{program}")))
                        .flex_none()
                        .flex()
                        .items_center()
                        .rounded(px(10.))
                        .cursor_pointer()
                        .px(px(10.))
                        .py(px(9.))
                        .soft_hover(transparent_black(), p.hover, None)
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .child(format!("Use default · {default}")),
                        )
                        .when(active && !brain.config.contains_key(&m.id), |d| {
                            d.child(Icon::new(Ico::Check).small())
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.pick_model(&program, &key, None, cx)
                        })),
                );
            }
            for choice in rows {
                count += 1;
                let (program, key, value) =
                    (brain.name.clone(), m.id.clone(), choice.value.clone());
                let selected = active && brain.config.get(&m.id) == Some(&value);
                let tint = self
                    .model
                    .agent(&draft.agent)
                    .map(|a| thread::color(&a.color, p.dark))
                    .unwrap_or(p.ink);
                let bg = if selected {
                    motion::mix(p.bg, tint, 0.13)
                } else {
                    transparent_black()
                };
                list = list.child(
                    div()
                        .id(SharedString::from(format!("model-{program}-{value}")))
                        .role(Role::MenuItem)
                        .aria_label(choice.name.clone())
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(8.))
                        .cursor_pointer()
                        .rounded(px(12.))
                        .px(px(10.))
                        .py(px(9.))
                        .bg(bg)
                        .soft_hover(bg, p.hover, None)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().whitespace_normal().child(choice.name.clone()))
                                .when(!choice.description.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .text_size(px(13.))
                                            .text_color(p.ink_2)
                                            .truncate()
                                            .child(choice.description.clone()),
                                    )
                                }),
                        )
                        .when(selected, |d| d.child(Icon::new(Ico::Check).small()))
                        .tooltip(tip_text(format!("{} {}", choice.name, choice.description)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.pick_model(&program, &key, Some(&value), cx)
                        })),
                );
            }
        }
        if count == 0 && !draft.busy() && draft.error.is_none() {
            list = list.child(
                div()
                    .text_color(p.ink_2)
                    .py(px(8.))
                    .child("No matching models"),
            );
        }
        panel = panel.child(list);
        if draft.busy() && !draft.saving {
            panel = panel.child("Loading models...");
        }
        if let Some(e) = &draft.error {
            panel = panel.child(div().text_color(p.warn).child(e.clone()));
        }
        if !editor {
            if let Some(b) = draft.selected() {
                panel = panel.child(
                    div()
                        .id("model-controls")
                        .max_h(px(216.))
                        .overflow_y_scroll()
                        .border_t_1()
                        .border_color(p.line)
                        .pt(px(10.))
                        .child(self.model_controls(b, cx)),
                );
            }
            panel = panel.child(self.save_picks(false, cx));
        }
        panel
    }

    pub(super) fn default_picker(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let draft = &self.model.picker;
        let p = self.p;
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(editor::heading("Agent default"));
        let mut providers = div().flex().flex_wrap().gap(px(8.));
        for brain in &draft.programs {
            let name = brain.name.clone();
            let active = name == draft.selected;
            providers = providers.child(
                div()
                    .id(SharedString::from(format!("provider-{name}")))
                    .role(Role::Button)
                    .aria_label(brain.title.clone())
                    .flex()
                    .flex_grow(1.)
                    .items_center()
                    .gap(px(9.))
                    .cursor_pointer()
                    .rounded(px(13.))
                    .border_1()
                    .border_color(p.line)
                    .p(px(if compact { 10. } else { 14. }))
                    .when(active, |d| d.bg(p.side))
                    .child(self.brain_icon(self.model.program_listed(&name), 19.))
                    .child(div().flex_1().child(brain.title.clone()))
                    .when(active, |d| d.child(Icon::new(Ico::Check).small()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.model_search
                            .update(cx, |s, cx| s.set_value("", window, cx));
                        this.model.picker.selected = name.clone();
                        this.model.picker.include = false;
                        this.model.picker.error = None;
                        if let Some(f) = this.model.refresh_models(&name) {
                            this.send(f);
                        }
                        cx.notify();
                    })),
            );
        }
        body = body.child(providers);
        if let Some(b) = draft.selected() {
            let title = b
                .model()
                .map(|m| m.label(b.selected(m)))
                .unwrap_or_else(|| "All models".into());
            body = body
                .child(self.editor_picker(
                    "edit-model",
                    "All models",
                    editor::line("Model", title).py(px(9.)),
                    if self.edit_pop.as_deref() == Some("edit-model") {
                        self.model_panel(true, cx)
                    } else {
                        div()
                    },
                    cx,
                ))
                .child(self.model_controls(b, cx));
            if draft.chat.is_some() && self.model.editor_program().as_ref() != Some(&b.name) {
                body =
                    body.child(
                        div()
                            .id("include-chat")
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(div().flex_1().child(format!(
                                "Also move this chat to {} with a summary",
                                b.title
                            )))
                            .child(self.switch("move-with-default", draft.include))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.picker.include = !this.model.picker.include;
                                cx.notify();
                            })),
                    );
            }
        }
        if let Some(e) = &draft.error {
            body = body.child(div().text_color(p.warn).child(e.clone()));
        }
        if draft.busy() && !draft.saving {
            body = body.child("Loading models...");
        }
        body.child(self.save_picks(true, cx))
    }
}
