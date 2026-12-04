//! Loom's card at the end of a reply whose turn failed (docs/agents-that-do-things.md, "When a turn fails"), as
//! `model/run_failed.rs` works it out: the why in one line beside the bad colour's icon,
//! its buttons under it, Try again first, and Details folded under them, which opens to
//! what the program said. Once it's tried again, the line alone, quiet.

use super::*;
use crate::model::run_failed::{Action, Failed};

/// The card, in the card frame's place in the reply.
pub(super) fn card(p: Palette, title: &str, f: &Failed, scale: f32, this: WeakEntity<Loom>) -> Div {
    if !f.live() {
        return div().child(card_done(
            p,
            done_lead(p, None, Ico::RotateCcw),
            "Tried again",
            title,
            scale,
        ));
    }
    let mut buttons = div().flex().flex_wrap().gap(px(space::S));
    for (k, a) in f.actions.iter().enumerate() {
        let label = if *a == Action::Retry && f.going {
            "Trying again…"
        } else {
            a.label()
        };
        let (action, message, agent, program) =
            (*a, f.message.clone(), f.agent.clone(), f.program.clone());
        let this = this.clone();
        buttons = buttons.child(
            card_button(p, format!("failed-{}-{k}", f.message), label, k == 0).on_click(
                move |_, _, cx| {
                    let _ = this.update(cx, |loom, cx| {
                        loom.failed_action(action, &message, &agent, &program, cx)
                    });
                },
            ),
        );
    }
    let toggle = {
        let this = this.clone();
        let message = f.message.clone();
        div()
            .id(SharedString::from(format!("failed-details-{}", f.message)))
            .role(Role::Button)
            .aria_label(if f.open { "Hide details" } else { "Details" })
            .flex()
            .items_center()
            .gap(px(space::XS))
            .text_size(px(size::CAPTION * scale))
            .text_color(p.ink_3)
            .cursor_pointer()
            .hover(|d| d.text_color(p.ink_2))
            .child(
                Icon::new(if f.open {
                    Ico::ChevronDown
                } else {
                    Ico::ChevronRight
                })
                .xsmall(),
            )
            .child("Details")
            .on_click(move |_, _, cx| {
                let _ = this.update(cx, |loom, cx| {
                    loom.model.toggle_failed_details(&message);
                    loom.rows_dirty = true;
                    cx.notify();
                });
            })
    };
    let details = f.open.then(|| {
        div()
            .px(px(space::S + 2.0))
            .py(px(space::S))
            .rounded(px(radius::INPUT))
            .border_1()
            .border_color(p.line)
            .bg(p.bg)
            .font_family(crate::prefs::mono_font())
            .text_size(px(size::CAPTION * scale))
            .text_color(p.ink_3)
            .child(f.details.clone())
    });
    let error = (!f.error.is_empty()).then(|| {
        div()
            .text_size(px(size::SMALL * scale))
            .text_color(p.bad)
            .child(f.error.clone())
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
                .gap(px(space::S))
                .text_size(px(size::BODY * scale))
                .child(Icon::new(Ico::CircleAlert).small().text_color(p.bad))
                .child(
                    div()
                        .min_w_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(title.to_string()),
                ),
        )
        .when(!f.actions.is_empty(), |d| d.child(buttons))
        .children(error)
        .child(toggle)
        .children(details)
}

impl Loom {
    /// A button on a failed reply's card.
    pub(super) fn failed_action(
        &mut self,
        action: Action,
        message: &str,
        agent: &str,
        program: &str,
        cx: &mut Context<Self>,
    ) {
        match action {
            Action::Retry => {
                let frame = self.model.retry_failed(message);
                self.send(frame);
            }
            // The brain under Brains, open, to sign in to it again.
            Action::SignIn => {
                self.open(Screen::Programs, cx);
                if !program.is_empty() {
                    self.program_open = Some(Some(program.to_string()));
                }
            }
            // The chat's brain picker, as the header's chip opens it.
            Action::Switch => self.menu = Some(Menu::Model),
            Action::New => {
                let frame = self.model.new_session_with(agent);
                self.send(frame);
            }
        }
        self.rows_dirty = true;
        cx.notify();
    }
}
