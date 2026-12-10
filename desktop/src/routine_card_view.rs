//! The card loom puts in an agent's reply when it makes or changes a routine, as
//! `model/routine_card.rs` works it out, in the cards' frame: a tile with its mark, its
//! name with the agent's thread beside it and where it posts under it, and On, Off, or
//! in the warn colour what it costs, at the head's end. Under a line: when it runs, what
//! its gate wakes its agent for and checks, and the day in a line. Open goes to its page,
//! Test the gate runs its gate once, or Add a gate asks the agent for one; Details shows
//! its prompt and its own script. One its agent just made asks Keep, which the card
//! then says on every device, or Change, which starts the person's message about it.

use super::*;
use crate::model::gates::gate_parts;
use crate::model::routine_card::{self, Card};

/// A row's lead: a small icon as wide as a badge, so the rows' words line up.
fn lead(icon: Ico, ink: Hsla) -> Div {
    div()
        .size(px(BADGE_MINI))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .text_color(ink)
        .child(Icon::new(icon).xsmall())
}

/// A row: its lead, then its words.
fn row(lead: impl IntoElement, words: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(space::S))
        .child(lead)
        .child(div().flex_1().min_w_0().child(words))
}

/// The pill at the head's end: On, Off, or what it costs when it runs often and wakes its
/// agent each time.
fn state_pill(p: Palette, c: &Card) -> Div {
    let (ink, words) = if c.estimate.warn && !c.estimate.said.is_empty() {
        (p.warn, c.estimate.said.clone())
    } else if c.on {
        (p.ok, "On".to_string())
    } else {
        (p.ink_3, "Off".to_string())
    };
    div()
        .flex_none()
        .px(px(space::S + 1.0))
        .py(px(2.0))
        .rounded_full()
        .border_1()
        .border_color(ink.opacity(0.7))
        .text_size(px(size::CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .child(words)
}

/// How Test the gate went: its pill, as the Routines page's test shows it, and its line.
fn test_line(p: Palette, t: &model::RoutineTest, scale: f32) -> Div {
    let tint = match t.status.as_str() {
        "failed" => p.bad,
        "running" => p.ink_3,
        _ => p.ink,
    };
    div()
        .flex()
        .items_center()
        .gap(px(space::S))
        .child(
            div()
                .flex_none()
                .px(px(6.0))
                .py(px(1.0))
                .rounded(px(radius::ROW))
                .bg(motion::mix(card_fill(p), tint, 0.18))
                .text_size(px(size::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(tint)
                .child(t.pill()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(size::SMALL * scale))
                .text_color(p.ink_2)
                .child(t.said.clone()),
        )
}

/// The card.
pub(super) fn card(
    p: Palette,
    card: &model::Card,
    c: &Card,
    key: &str,
    tint: Hsla,
    scale: f32,
    this: WeakEntity<Loom>,
) -> Div {
    let e = &c.estimate;
    let warn = e.warn;
    let mut rows = div()
        .pt(px(space::M))
        .border_t_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .gap(px(space::S))
        .text_size(px(size::SMALL * scale))
        .text_color(p.ink_2);
    if !e.when.is_empty() {
        let hours = (!e.hours.is_empty()).then(|| format!(", {}", e.hours));
        rows = rows.child(row(
            lead(Ico::Clock, p.ink_3),
            div()
                .flex()
                .min_w_0()
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(e.when.clone()),
                )
                .children(hours.map(|h| div().min_w_0().truncate().child(h))),
        ));
    }
    if !e.gate.is_empty() {
        let ink = if warn { p.warn } else { p.ink_2 };
        let head: AnyElement = if warn {
            lead(Ico::CircleAlert, p.warn).into_any_element()
        } else {
            match &card.badge {
                Some(b) => badge_view(p, b, BADGE_MINI).into_any_element(),
                None => lead(Ico::Funnel, p.ink_3).into_any_element(),
            }
        };
        let (plain, strong) = gate_parts(&e.gate);
        rows = rows.child(
            row(
                head,
                div()
                    .text_color(ink)
                    .child(plain)
                    .when(!strong.is_empty(), |d| {
                        d.child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .when(!warn, |d| d.text_color(p.ink))
                                .child(strong),
                        )
                    })
                    .flex()
                    .flex_wrap(),
            )
            .items_start(),
        );
        if !e.detail.is_empty() {
            rows = rows.child(
                div()
                    .pl(px(BADGE_MINI + space::S))
                    .mt(px(-space::XS))
                    .truncate()
                    .font_family(crate::prefs::mono_font())
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_3)
                    .child(e.detail.clone()),
            );
        }
    }
    if e.gated && !e.said.is_empty() {
        rows = rows.child(row(lead(Ico::Zap, p.ink_3), e.said.clone()));
    }
    let mut frame = CardFrame::new()
        .lead(card_icon(p, Ico::Repeat, tint))
        .title(card.title.clone())
        .mark(card_mark(key, false, tint))
        .sub_words(c.posts.clone())
        .side(state_pill(p, c))
        .row(rows);
    if let Some(t) = &c.test {
        frame = frame.row(test_line(p, t, scale));
    }
    if c.details && !c.prompt.is_empty() {
        frame = frame.row(
            div()
                .text_size(px(size::SMALL * scale))
                .line_height(relative(1.5))
                .text_color(p.ink_3)
                .child(c.prompt.clone()),
        );
    }
    // Its own script, as it runs (LOO-455).
    if c.details && !c.script.is_empty() {
        frame = frame.row(
            div()
                .p(px(space::S))
                .rounded(px(radius::ROW))
                .bg(p.hover)
                .font_family(crate::prefs::mono_font())
                .text_size(px(size::CAPTION * scale))
                .line_height(relative(1.5))
                .text_color(p.ink_2)
                .child(c.script.clone()),
        );
    }
    // One an agent just made asks Keep or Change: Keep says so on every device, and
    // Change starts the person's message to its agent about it.
    if c.asks {
        let (keeper, message, card_id) = (this.clone(), c.message.clone(), card.id.clone());
        frame = frame.action(
            card_button(p, format!("routine-card-keep-{key}"), "Keep", true).on_click(
                move |_, _, cx| {
                    let _ = keeper.update(cx, |loom, cx| {
                        let f = loom.model.keep_routine_card(&message, &card_id);
                        loom.send(f);
                        cx.notify();
                    });
                },
            ),
        );
        let (this, words) = (this.clone(), routine_card::change_words(&card.title));
        frame = frame.action(
            card_button(p, format!("routine-card-change-{key}"), "Change", false).on_click(
                move |_, window, cx| {
                    let _ = this.update(cx, |loom, cx| loom.start_writing(&words, window, cx));
                },
            ),
        );
    }
    let open = {
        let (this, id) = (this.clone(), c.routine.clone());
        card_button(p, format!("routine-card-open-{key}"), "Open", !c.asks).on_click(
            move |_, window, cx| {
                let _ = this.update(cx, |loom, cx| loom.open_routine_card(&id, window, cx));
            },
        )
    };
    frame = frame.action(open);
    if e.gated {
        let testing = c.test.as_ref().is_some_and(|t| t.status == "running");
        let (this, id) = (this.clone(), c.routine.clone());
        frame = frame.action(
            card_button(
                p,
                format!("routine-card-test-{key}"),
                "Test the gate",
                false,
            )
            .when(testing, |b| b.opacity(0.5))
            .on_click(move |_, _, cx| {
                if testing {
                    return;
                }
                let _ = this.update(cx, |loom, cx| loom.test_routine_card(&id, cx));
            }),
        );
    } else if warn {
        let (this, text) = (this.clone(), routine_card::add_gate_message(&card.title));
        frame = frame.action(
            card_button(p, format!("routine-card-gate-{key}"), "Add a gate", false).on_click(
                move |_, _, cx| {
                    let _ = this.update(cx, |loom, cx| loom.choose(&text, Value::Null, cx));
                },
            ),
        );
    }
    let details = {
        let id = c.routine.clone();
        div()
            .id(SharedString::from(format!("routine-card-details-{key}")))
            .role(Role::Button)
            .aria_label("Details")
            .flex()
            .items_center()
            .gap(px(space::XS))
            .text_size(px(size::CAPTION))
            .text_color(p.ink_3)
            .cursor_pointer()
            .soft_ink(p.ink_3, p.ink)
            .child("Details")
            .child(if c.details { "⌄" } else { "›" })
            .on_click(move |_, _, cx| {
                let _ = this.update(cx, |loom, cx| loom.toggle_routine_card(&id, cx));
            })
    };
    div()
        .max_w(px(CARD_MOST))
        .child(frame.foot(details).draw(p, scale))
}

impl Loom {
    /// Open, on a routine's card: the Routines page, at the routine.
    pub(super) fn open_routine_card(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open(Screen::Routines, cx);
        if let Some(r) = self.model.routines.iter().find(|r| r.id == id).cloned() {
            self.open_routine(&r, window, cx);
        }
        cx.notify();
    }

    /// Test the gate, on a routine's card.
    fn test_routine_card(&mut self, id: &str, cx: &mut Context<Self>) {
        let frame = self.model.test_routine_card(id);
        self.send(frame);
        self.rows_dirty = true;
        cx.notify();
    }

    /// Details, on a routine's card.
    fn toggle_routine_card(&mut self, id: &str, cx: &mut Context<Self>) {
        self.model.toggle_routine_card(id);
        self.refresh_rows(cx);
        self.scroller.update(cx, |s, cx| s.remeasure(cx));
        cx.notify();
    }
}

impl Loom {
    /// Puts `words` in the composer where its cursor is, and the cursor after them, for
    /// the person to go on writing.
    pub(super) fn start_writing(
        &mut self,
        words: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composer.update(cx, |c, cx| {
            c.insert(words, window, cx);
            c.focus(window, cx);
        });
        cx.notify();
    }
}
