//! A bug in loom an agent offers to report, at the end of its reply, as
//! `model/bug_card.rs` works it out. While it's a draft: the bug icon, the report's title
//! and where it's from; the body's first lines with Show all; the issue that looks like
//! it, with Add to it instead; then Don't ask again on its own at the start, and Not now,
//! Edit and Report on GitHub. Edit makes the title a box and the body a box in mono, and
//! Done keeps them. Once answered, the head and how it went, quiet.

use super::*;
use crate::model::bug_card::{self, Bug, Toggle};

/// The title's box and the body's, by the card's key (`message/card`), while it's edited.
#[derive(Clone)]
pub(super) struct BugInputs {
    title: Entity<InputState>,
    body: Entity<TextareaState>,
}

thread_local! {
    /// The bug cards' boxes, made when Edit opens them.
    static INPUTS: RefCell<HashMap<String, BugInputs>> = RefCell::new(HashMap::new());
}

fn inputs_of(key: &str) -> Option<BugInputs> {
    INPUTS.with(|i| i.borrow().get(key).cloned())
}

/// The bug icon in its box at the head's start.
#[inline(never)]
fn lead(p: Palette) -> Div {
    div()
        .size(px(control::ICON))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius::INPUT))
        .bg(card_inset(p))
        .text_color(p.ink_2)
        .child(Icon::new(Ico::Bug).small())
}

/// A button that's only its words: Don't ask again, Show all, Add to it instead.
#[inline(never)]
fn quiet(p: Palette, id: String, label: &str, ink: Hsla, scale: f32) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .role(Role::Button)
        .aria_label(label.to_string())
        .flex_none()
        .text_size(px(size::SMALL * scale))
        .text_color(ink)
        .cursor_pointer()
        .soft_ink(ink, p.ink)
        .child(label.to_string())
}

/// The card, in the card frame's place in the reply.
pub(super) fn card(
    p: Palette,
    card: &model::Card,
    key: &str,
    scale: f32,
    this: WeakEntity<Loom>,
) -> Div {
    let model::CardBody::LoomBug(b) = &card.body else {
        return div();
    };
    let wrap = |frame: CardFrame| {
        div()
            .w_full()
            .max_w(px(CARD_MOST))
            .child(frame.draw(p, scale))
    };
    if !b.open_draft() {
        return wrap(
            CardFrame::new()
                .lead(lead(p))
                .title(b.title.clone())
                .sub_words(b.sub())
                .row(
                    div()
                        .text_size(px(size::SMALL * scale))
                        .text_color(p.ink_3)
                        .child(b.status()),
                ),
        );
    }
    let inputs = b
        .editing
        .then(|| inputs_of(&bug_card::key(&b.message, &card.id)))
        .flatten();
    let x = Parts {
        p,
        b,
        card_id: &card.id,
        key,
        scale,
        this,
    };
    let frame = CardFrame::new().lead(lead(p));
    let mut frame = match &inputs {
        Some(i) => frame
            .title("Report a bug in loom")
            .sub_words(b.repo.clone())
            .row(Input::new(&i.title).small())
            .row(
                div()
                    .font_family(crate::prefs::mono_font())
                    .text_size(px(size::SMALL * scale))
                    .child(Textarea::new(&i.body)),
            ),
        None => frame
            .title(b.title.clone())
            .sub_words(b.sub())
            .row(body(&x)),
    };
    if let Some(row) = similar(&x) {
        frame = frame.row(row);
    }
    frame = frame.row(buttons(&x, inputs.is_some()));
    if !b.error.is_empty() {
        frame = frame.row(
            div()
                .text_size(px(size::SMALL * scale))
                .text_color(p.bad)
                .child(b.error.clone()),
        );
    }
    wrap(frame)
}

/// What the card's parts are drawn from.
struct Parts<'a> {
    p: Palette,
    b: &'a Bug,
    card_id: &'a str,
    key: &'a str,
    scale: f32,
    this: WeakEntity<Loom>,
}

impl Parts<'_> {
    /// A click that answers the card with `answer`.
    fn answers(&self, answer: &'static str) -> impl Fn(&ClickEvent, &mut Window, &mut App) {
        let this = self.this.clone();
        let (message, card) = (self.b.message.clone(), self.card_id.to_string());
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |loom, cx| loom.answer_bug(&message, &card, answer, cx));
        }
    }

    /// A click that turns Edit or the whole body on or off.
    fn toggle(&self, what: Toggle, on: bool) -> impl Fn(&ClickEvent, &mut Window, &mut App) {
        let this = self.this.clone();
        let (message, card) = (self.b.message.clone(), self.card_id.to_string());
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |loom, cx| {
                loom.toggle_bug(&message, &card, what, on, window, cx)
            });
        }
    }
}

/// The body: its first lines, or all of it once Show all is clicked.
#[inline(never)]
fn body(x: &Parts) -> AnyElement {
    let (p, b) = (x.p, x.b);
    let text = div()
        .text_size(px(size::SMALL * x.scale))
        .line_height(relative(1.55))
        .text_color(p.ink_2);
    let text = if b.open {
        text.child(b.body.trim().to_string())
    } else {
        text.line_clamp(3).child(b.preview())
    };
    let more = b.folds().then(|| {
        quiet(
            p,
            format!("bug-more-{}", x.key),
            if b.open { "Show less" } else { "Show all" },
            p.ink_3,
            x.scale,
        )
        .on_click(x.toggle(Toggle::Open, !b.open))
    });
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(space::XS))
        .child(text)
        .children(more)
        .into_any_element()
}

/// The issue that looks like the bug, over a line, with Add to it instead.
#[inline(never)]
fn similar(x: &Parts) -> Option<AnyElement> {
    let (p, s) = (x.p, x.b.similar.as_ref()?);
    Some(
        div()
            .flex()
            .items_center()
            .gap(px(space::S))
            .pt(px(space::S + 2.0))
            .border_t_1()
            .border_color(p.line)
            .text_size(px(size::SMALL * x.scale))
            .child(div().flex_none().text_color(p.ink_3).child("Similar:"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(p.ink_2)
                    .child(format!("#{} {}", s.number, s.title)),
            )
            .child(
                quiet(
                    p,
                    format!("bug-similar-{}", x.key),
                    "Add to it instead",
                    p.ink,
                    x.scale,
                )
                .on_click(x.answers("similar")),
            )
            .into_any_element(),
    )
}

/// Don't ask again at the start, then Not now, Edit (Done while it's edited) and
/// Report on GitHub.
#[inline(never)]
fn buttons(x: &Parts, editing: bool) -> AnyElement {
    let (p, key) = (x.p, x.key);
    let edit = if editing {
        card_button(p, format!("bug-done-{key}"), "Done", false).on_click(x.answers("keep"))
    } else {
        card_button(p, format!("bug-edit-{key}"), "Edit", false)
            .on_click(x.toggle(Toggle::Edit, true))
    };
    let report = if x.b.sending == "report" {
        "Reporting…"
    } else {
        "Report on GitHub"
    };
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(space::S))
        .child(
            div().mr_auto().child(
                quiet(
                    p,
                    format!("bug-never-{key}"),
                    "Don't ask again",
                    p.ink_3,
                    x.scale,
                )
                .on_click(x.answers("never")),
            ),
        )
        .child(
            card_button(p, format!("bug-not-now-{key}"), "Not now", false)
                .on_click(x.answers("not_now")),
        )
        .child(edit)
        .child(
            card_button(p, format!("bug-report-{key}"), report, true).on_click(x.answers("report")),
        )
        .into_any_element()
}

impl Loom {
    /// Edit, or the whole body, on or off on a bug card. Edit makes the title's box and
    /// the body's, with what they say now.
    pub(super) fn toggle_bug(
        &mut self,
        message: &str,
        card: &str,
        what: Toggle,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = bug_card::key(message, card);
        if on && what == Toggle::Edit {
            let b = self
                .model
                .messages
                .iter()
                .find(|m| m.id == message)
                .and_then(|m| {
                    m.blocks.iter().find_map(|x| match x.card.as_ref() {
                        Some(c) if c.id == card => match &c.body {
                            model::CardBody::LoomBug(b) => Some((**b).clone()),
                            _ => None,
                        },
                        _ => None,
                    })
                })
                .unwrap_or_default();
            let title = cx.new(|cx| InputState::new(window, cx));
            title.update(cx, |s, cx| s.set_value(b.title.clone(), window, cx));
            let body = cx.new(|cx| TextareaState::new(window, cx).auto_grow(4, 10));
            body.update(cx, |s, cx| s.set_value(b.body.clone(), window, cx));
            INPUTS.with(|i| i.borrow_mut().insert(key, BugInputs { title, body }));
        }
        self.model.toggle_bug(message, card, what, on);
        self.rows_dirty = true;
        cx.notify();
    }

    /// The person's answer on a bug card, with what its boxes say while it's edited.
    pub(super) fn answer_bug(
        &mut self,
        message: &str,
        card: &str,
        answer: &str,
        cx: &mut Context<Self>,
    ) {
        let edits = self
            .model
            .bug_editing(message, card)
            .then(|| inputs_of(&bug_card::key(message, card)))
            .flatten()
            .map(|i| {
                (
                    i.title.read(cx).value().to_string(),
                    i.body.read(cx).value().to_string(),
                )
            });
        let f = self.model.answer_bug(message, card, answer, edits);
        self.send(f);
        self.rows_dirty = true;
        cx.notify();
    }
}
