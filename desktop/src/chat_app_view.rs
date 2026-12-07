//! Chat apps in an agent's chat (docs/integrations.md, "Chat apps"), as `model::chat` reads them: the
//! person's own ask from Discord, with where under its bubble; the reply sent back there,
//! with a quiet line under it; the line someone else's ask leaves, drawn as a watch's
//! line is, which opens the thread of the agent's it went in; and in that thread, their
//! messages on the left with their avatar and name.

use super::*;
use crate::model::chat::{self, ChatLine, Status, Via};

/// The width of the line's mark, a reply's thread's, as a watch's line has it.
const MARK_W: f32 = 14.0;
/// The asker's avatar on the line.
const AVATAR: f32 = 16.0;

/// Where a message came from or went: its app's mark and the words, quiet, opening the
/// app's message where there's its link.
fn where_line(p: Palette, id: String, via: &Via, words: String, mark: f32) -> Stateful<Div> {
    let url = via.url.clone();
    let open = !url.is_empty();
    div()
        .id(SharedString::from(id))
        .flex()
        .items_center()
        .gap(px(space::XS + 1.0))
        .text_size(px(size::CAPTION - 0.5))
        .text_color(p.ink_3)
        .child(chat_apps::app_mark(&via.app, mark, p.ink_3))
        .child(words)
        .when(open, |d| {
            d.role(Role::Link)
                .cursor_pointer()
                .soft_ink(p.ink_3, p.ink_2)
                .on_click(move |_, _, cx| cx.open_url(&url))
        })
}

/// Under the person's message asked from Discord, at its right: "in #mc-admins".
pub(super) fn asked_in(p: Palette, m: &Message) -> Option<Div> {
    // Someone else's says where by their name (`theirs`).
    let via = m
        .via
        .as_ref()
        .filter(|_| m.role == "person" && m.theirs().is_none() && !m.deleted)?;
    Some(
        div()
            .w_full()
            .flex()
            .justify_end()
            .pt(px(3.0))
            .pr(px(space::XS))
            .child(where_line(
                p,
                format!("via-{}", m.id),
                via,
                via.asked_words(),
                11.0,
            )),
    )
}

/// Under a reply sent back to Discord, level with its words: "Sent to #mc-admins".
pub(super) fn sent_to(p: Palette, m: &Message) -> Option<Div> {
    let via = m
        .sent_to
        .as_ref()
        .filter(|_| m.role != "person" && !m.deleted)?;
    Some(
        div()
            .w_full()
            .flex()
            .pt(px(space::XS))
            // Just in from its bubble's edge, which is the column's: its thread hangs out
            // left of it (`reply`).
            .pl(px(2.0))
            .child(where_line(
                p,
                format!("sent-{}", m.id),
                via,
                via.sent_words(),
                13.0,
            )),
    )
}

/// How the line's status is drawn: its words, its colour and whether a check is before
/// them.
fn status_look(p: Palette, s: Status) -> (Hsla, bool) {
    match s {
        Status::Answered => (p.ink_3, true),
        Status::Working => (p.ink_2, false),
        Status::Waiting => (p.warn, false),
        Status::Failed => (p.bad, false),
        Status::Refused => (p.warn, false),
    }
}

/// Someone else's ask in the agent's chat: one quiet line where a reply's thread would be,
/// its app's mark, the asker's initial in a small round avatar, their name, the ask cut to
/// one line, how it stands and a chevron. A click opens the thread of the agent's it went
/// in, in the chat's place, with the way back. Lines one after another sit tight
/// (`joined`).
pub(super) fn line_row(
    p: Palette,
    m: &Message,
    line: &ChatLine,
    joined: model::Joined,
    column: f32,
    time_line: Option<Div>,
    this: WeakEntity<Loom>,
) -> Stateful<Div> {
    let (ink, check) = status_look(p, line.status);
    let conversation = line.conversation.clone();
    let opens = !conversation.is_empty();
    let tight = 2.0;
    let status = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(3.0))
        .text_color(ink)
        .when(check, |d| d.child(Icon::new(Ico::Check).xsmall()))
        .child(line.status.words());
    let row = div()
        .id(SharedString::from(format!("chat-line-{}", m.id)))
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(space::S))
        .py(px(3.0))
        .px(px(space::XS))
        .mx(px(-space::XS))
        .rounded(px(radius::ROW))
        .text_size(px(size::CAPTION))
        .text_color(p.ink_3)
        .child(avatar_small(p, line))
        .child(
            div()
                .flex_none()
                .max_w(px(160.0))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.ink_2)
                .child(line.from.shown().to_string()),
        )
        .child(div().flex_1().min_w_0().truncate().child(line.ask()))
        .child(status)
        .child(
            div()
                .flex_none()
                .text_color(p.ink_3)
                .child(Icon::new(Ico::ChevronDown).xsmall()),
        )
        .when(opens, |d| {
            d.role(Role::Button)
                .cursor_pointer()
                .soft_hover(transparent_black(), p.hover, None)
                .on_click(move |_, _, cx| {
                    let _ = this.update(cx, |loom, cx| {
                        let agent = loom
                            .model
                            .conversations
                            .iter()
                            .find(|c| c.id == conversation)
                            .map(|c| c.agent.clone())
                            .filter(|a| !a.is_empty())
                            .or_else(|| loom.model.selected.clone());
                        if let Some(agent) = agent {
                            loom.open_thread(&agent, &conversation, cx);
                        }
                    });
                })
        });
    div()
        .id(SharedString::from(format!("msg-{}", m.id)))
        .role(Role::ListItem)
        .aria_label(line.spoken())
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .px(px(space::XL))
        .children(time_line)
        .child(
            // As wide as a message's row, its hover's reach either side, so the mark is
            // where a reply's thread is.
            div()
                .w_full()
                .max_w(px(column + 2.0 * HOVER_REACH))
                .mx(px(-HOVER_REACH))
                .px(px(HOVER_REACH))
                .flex()
                .items_center()
                .gap(px(space::M))
                .pt(px(if joined.above { tight } else { space::XS }))
                .pb(px(if joined.below { tight } else { space::S }))
                .child(
                    div()
                        .w(px(MARK_W))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .child(chat_apps::app_mark(&line.app, 13.0, p.ink_3)),
                )
                .child(row),
        )
}

/// The asker's initial in a small round avatar.
fn avatar_small(p: Palette, line: &ChatLine) -> Div {
    chat_apps::avatar(p, &line.from, AVATAR)
}

/// Someone else's avatar beside their message in a thread of the agent's.
const THEIR_AVATAR: f32 = 22.0;
/// Their name over the first of their stretch.
const THEIR_NAME: f32 = 13.0;
/// How far down their avatar sits beside a message with no name over it: its middle on
/// the middle of the bubble's first line, where an agent's thread hangs in a bubble.
const THEIR_AVATAR_DOWN: f32 = 10.0;

/// Someone else's message from a chat app, in a thread of the agent's, as a group chat's
/// member's would be: `message` (their outlined bubble, `person`) on the left, their
/// avatar where an agent's thread hangs, left of the column, on the first of bubbles
/// that join, and over the first of their stretch (`model::Flow::named`) their name,
/// with Discord's mark and "on Discord" after it.
pub(super) fn theirs(
    p: Palette,
    m: &Message,
    who: &chat::Who,
    named: bool,
    joined: model::Joined,
    message: Div,
) -> Div {
    // Its middle where the middle of an agent's thread is.
    let hang = REPLY_HANG + (THEIR_AVATAR - REPLY_THREAD_W) / 2.0;
    let name = named.then(|| {
        div()
            .flex()
            .items_center()
            .gap(px(space::S))
            .min_w_0()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(THEIR_NAME))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(who.shown().to_string()),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(space::XS))
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_3)
                    .child(chat_apps::app_mark(
                        m.via.as_ref().map_or("discord", |v| v.app.as_str()),
                        12.0,
                        p.ink_3,
                    ))
                    .child(chat::on_app(m.via.as_ref())),
            )
    });
    let avatar = (!joined.above).then(|| {
        div()
            .absolute()
            .left(px(-hang))
            .top(px(if named { 0.0 } else { THEIR_AVATAR_DOWN }))
            .child(chat_apps::avatar(p, who, THEIR_AVATAR))
    });
    div()
        .w_full()
        .relative()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(space::XS))
        .children(name)
        .child(message)
        .children(avatar)
}
