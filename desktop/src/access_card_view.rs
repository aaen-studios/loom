//! Loom's access card in an agent's reply (docs/agents-that-do-things.md, "Access on a
//! card"), as `model/access_card.rs` works it out: the title beside a key in the agent's
//! colour, the note under it where there is one, and Allow, Ask each time and Not now,
//! Allow first. On a device that can't say yes, the title, the device that can, and Not
//! now. Once it's answered, or its turn ended first, one quiet line.

use super::*;
use crate::model::access_card::{Access, Answer};

/// The key's width, as a small icon is drawn.
const KEY_W: f32 = 14.0;

/// The card, in the card frame's place in the reply.
pub(super) fn card(
    p: Palette,
    title: &str,
    a: &Access,
    tint: Hsla,
    scale: f32,
    this: WeakEntity<Loom>,
) -> Div {
    if !a.live() {
        let icon = match a.state.as_str() {
            "allowed" | "ask" | "once" => Ico::Check,
            "declined" => Ico::X,
            _ => Ico::Minus,
        };
        return div().child(card_done(
            p,
            done_lead(p, None, icon),
            a.done(),
            title,
            scale,
        ));
    }
    let mut buttons = div().flex().flex_wrap().gap(px(space::S));
    for (k, answer) in a.buttons().into_iter().enumerate() {
        let pressed = a.going == Some(answer);
        let button = card_button(
            p,
            format!("access-{}-{k}", a.call),
            answer.label(pressed),
            a.main(answer),
        );
        buttons = buttons.child(if a.going.is_some() {
            // One answer at a time: the rest wait for it.
            button.when(!pressed, |d| d.opacity(0.6))
        } else {
            let (this, card) = (this.clone(), a.clone());
            button.on_click(move |_, _, cx| {
                let _ = this.update(cx, |loom, cx| loom.answer_access(&card, answer, cx));
            })
        });
    }
    // Under the title's words, past the key.
    let quiet = |text: String| {
        div()
            .pl(px(KEY_W + space::S))
            .text_size(px(size::CAPTION * scale))
            .text_color(p.ink_3)
            .child(text)
    };
    let note = if !a.here {
        Some(quiet(a.elsewhere()))
    } else if !a.folder.is_empty() {
        // A folder's card: the folder, as the person reads it (LOO-804).
        Some(quiet(a.folder.clone()).font_family(crate::prefs::mono_font()))
    } else {
        (!a.note.is_empty()).then(|| quiet(a.note.clone()))
    };
    let error = (!a.error.is_empty()).then(|| {
        div()
            .text_size(px(size::SMALL * scale))
            .text_color(p.bad)
            .child(a.error.clone())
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
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::S))
                        .text_size(px(size::BODY * scale))
                        .child(
                            Icon::new(if a.kind == "folder" {
                                Ico::Folder
                            } else {
                                Ico::KeyRound
                            })
                            .small()
                            .text_color(tint),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child(title.to_string()),
                        ),
                )
                .children(note),
        )
        .when(!a.buttons().is_empty(), |d| d.child(buttons))
        .children(error)
}

impl Loom {
    /// A button on an access card.
    pub(super) fn answer_access(&mut self, a: &Access, answer: Answer, cx: &mut Context<Self>) {
        let frame = self.model.answer_access(a, answer);
        self.send(frame);
        self.rows_dirty = true;
        cx.notify();
    }
}
