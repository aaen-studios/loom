//! Loom's card under a reply where a group chat member went on on its backup program
//! (docs/agents-that-do-things.md, "A backup brain"), as `model/member_backup.rs` works it out: in the reply
//! column, where a reply's words start. While the member is there, its thread and name
//! and the rest of the title, and Move back under it; once it's moved, leaves the group
//! chat or is deleted, one quiet line saying so.

use super::*;
use crate::model::member_backup::{self, Shown};

/// The width of a reply's thread, so the card starts where a reply's words do.
const MARK_W: f32 = 14.0;

/// The card's row in the chat.
pub(super) fn row(
    p: Palette,
    m: &Message,
    card: &model::Card,
    column: f32,
    time_line: Option<Div>,
    scale: f32,
    this: WeakEntity<Loom>,
) -> Stateful<Div> {
    let agents = MENTION_AGENTS.with(|a| a.borrow().clone());
    let thread_of = |agent: &str, size: f32| {
        agents.iter().find(|a| a.id == agent).and_then(|a| {
            let hex = mention_color(p, &a.color);
            mention_thread(a, &hex).map(|path| {
                (
                    img(std::path::PathBuf::from(path))
                        .size(px(size))
                        .flex_none(),
                    hex_color(&hex).unwrap_or(p.ink),
                )
            })
        })
    };
    let (inner, said) = match member_backup::shown(card) {
        Some(Shown::On {
            agent,
            name,
            rest,
            from,
            going,
            error,
        }) => {
            let label = member_backup::back_label(&name, &from, going);
            let mut button = card_button_icon(
                p,
                format!("member-back-{}", m.id),
                &label,
                true,
                Some(Ico::Undo2),
            );
            if !going {
                let card = card.clone();
                button = button.on_click(move |_, _, cx| {
                    let _ = this.update(cx, |loom, cx| loom.move_member_back(&card, cx));
                });
            }
            let (thread, tint) = match thread_of(&agent, 14.0) {
                Some((t, tint)) => (Some(t), tint),
                None => (None, p.ink),
            };
            let title = format!("{name} {rest}");
            (
                on(p, thread, &name, tint, &rest, button, &error, scale),
                title,
            )
        }
        Some(Shown::Done { agent, said }) => {
            let lead = match thread_of(&agent, BADGE_MINI) {
                Some((t, _)) => t.into_any_element(),
                None => done_lead(p, None, Ico::ArrowRightLeft),
            };
            (card_done(p, lead, &said, "", scale), said)
        }
        None => (div(), String::new()),
    };
    div()
        .id(SharedString::from(format!("msg-{}", m.id)))
        .role(Role::ListItem)
        .aria_label(said)
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .px(px(space::XL))
        .children(time_line)
        .child(
            div()
                .w_full()
                .max_w(px(column + 2.0 * HOVER_REACH))
                .mx(px(-HOVER_REACH))
                .px(px(HOVER_REACH))
                .flex()
                .gap(px(space::M))
                .py(px(space::S))
                .child(div().w(px(MARK_W)).flex_none())
                .child(div().flex_1().min_w_0().max_w(px(CARD_MOST)).child(inner)),
        )
}

/// On its backup: the member's thread and name in its colour, the rest of the title,
/// Move back under it, and what the instance said to one it refused.
#[allow(clippy::too_many_arguments)]
fn on(
    p: Palette,
    thread: Option<Img>,
    name: &str,
    tint: Hsla,
    rest: &str,
    button: Stateful<Div>,
    error: &str,
    scale: f32,
) -> Div {
    let error = (!error.is_empty()).then(|| {
        div()
            .text_size(px(size::SMALL * scale))
            .text_color(p.bad)
            .child(error.to_string())
    });
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(space::M))
        .px(px(space::L))
        .py(px(space::M))
        .rounded(px(radius::BUBBLE))
        .border_1()
        .border_color(if p.dark { p.line } else { p.line_strong })
        .bg(card_fill(p))
        .shadow(card_shadow(p))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(space::XS + 2.0))
                .text_size(px(size::BODY * scale))
                .font_weight(FontWeight::SEMIBOLD)
                .children(thread)
                .child(div().flex_none().text_color(tint).child(name.to_string()))
                .child(div().min_w_0().text_color(p.ink).child(rest.to_string())),
        )
        .child(div().flex().flex_wrap().gap(px(space::S)).child(button))
        .children(error)
}

impl Loom {
    /// Move back, on a group chat member's backup card.
    pub(super) fn move_member_back(&mut self, card: &model::Card, cx: &mut Context<Self>) {
        let Some(frame) = self.model.move_member_back(card) else {
            return;
        };
        self.send(frame);
        self.rows_dirty = true;
        cx.notify();
    }
}
