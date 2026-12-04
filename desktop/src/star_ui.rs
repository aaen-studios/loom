//! The star card (docs/updates.md, "Asking for a star"; render B of LOO-771): a small card at the
//! foot of the whole sidebar, over the server's row, that asks once for a star on GitHub.
//! GitHub's mark on a tile, "Enjoying loom? A star on GitHub helps others find it.", Star
//! on GitHub across its width, and Not now and Don't ask again under it. When it's due
//! and how it was answered is the instance's (`server/star.calx`), and whether the app is
//! quiet enough is the model's (`model/star.rs`) with what's open here; this draws it.

use super::apps_ui::AppAt;
use super::*;
use crate::model::star::{Answer, REPO};

/// How long the app has been quiet before the card comes up.
const SETTLE: Duration = Duration::from_secs(20);
/// The card's words.
const WORDS: &str = "Enjoying loom? A star on GitHub helps others find it.";

impl Loom {
    /// The app's own part of quiet: the chat in front with the whole sidebar beside it,
    /// no popup, menu, switcher or viewer open, nothing big over the chat, no device
    /// asking to join, and nothing typed in the composer.
    fn star_app_quiet(&self, cx: &App) -> bool {
        self.star_room
            && self.scene.0 == "app"
            && self.screen == Screen::Chat
            && !self.live_shown()
            && self.popup.is_none()
            && self.switcher.is_none()
            && !self.keys_open
            && self.menu.is_none()
            && self.plus.is_none()
            && self.ctx.is_none()
            && !self.browser_big
            && !self.cv.big
            && self.model.viewing.is_none()
            && self.app_where() != Some(AppAt::Big)
            && self
                .model
                .asks
                .iter()
                .all(|a| self.asks_hidden.contains(&a.id))
            && composer_text(self.composer.read(cx)).trim().is_empty()
    }

    /// Four times a second: once the card is due and the app has been quiet for SETTLE,
    /// it comes up, and the instance hears it was shown. A build from source started with
    /// LOOM_STAR takes it as due once it has caught up, as if the instance said so, and
    /// keeps that card to itself: the instance hears neither that it was shown nor how
    /// it was answered, so trying it changes nothing on the server.
    pub(super) fn tick_star(&mut self, cx: &mut Context<Self>) {
        if !self.star_forced
            && self.model.synced
            && crate::VERSION.contains("-dev")
            && std::env::var_os("LOOM_STAR").is_some()
        {
            self.star_forced = true;
            self.model.star.due = true;
        }
        if !self.model.star_ready(self.star_app_quiet(cx)) {
            self.star_quiet_since = None;
            return;
        }
        let since = *self.star_quiet_since.get_or_insert_with(Instant::now);
        if since.elapsed() < SETTLE {
            return;
        }
        self.star_quiet_since = None;
        let shown = self.model.show_star();
        if !self.star_forced {
            self.send(shown);
        }
        cx.notify();
    }

    /// The person's answer: the card goes, and every server this app is signed in to
    /// keeps it, so none of them asks again for what this one was answered. Star on
    /// GitHub opens loom's page there.
    fn answer_star(&mut self, answer: Answer, cx: &mut Context<Self>) {
        let frame = self.model.answer_star(answer);
        if !self.star_forced {
            self.send(frame);
            for a in &mut self.away {
                let theirs = a.model.answer_star(answer);
                a.core.send(&theirs.to_string());
            }
        }
        if answer == Answer::Star {
            cx.open_url(REPO);
        }
        cx.notify();
    }

    /// The card, at the foot of the whole sidebar, while it's up.
    pub(super) fn star_card(&self, railed: bool, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        if railed || !self.model.star.open {
            return None;
        }
        let p = self.p;
        let k = motion::arrive(&SharedString::from("star-card"), 0.2);
        let quiet = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .px(px(space::XS + 2.0))
                .h(px(control::BUTTON_SMALL))
                .flex()
                .items_center()
                .rounded(px(radius::BUTTON))
                .text_size(px(size::SMALL))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.ink_3)
                .cursor_pointer()
                .soft_hover(transparent_black(), p.hover, None)
                .child(label)
        };
        let tile = div()
            .size(px(control::ICON))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius::ROW))
            .bg(p.raised_2)
            .text_color(p.ink)
            .child(Icon::new(Ico::Github).small());
        let star = self
            .button("star-yes", "Star on GitHub", true)
            .w_full()
            .h(px(control::BUTTON_SMALL + 2.0))
            .mt(px(space::M))
            .on_click(cx.listener(|this, _, _, cx| this.answer_star(Answer::Star, cx)));
        let later = quiet("star-later", "Not now")
            .on_click(cx.listener(|this, _, _, cx| this.answer_star(Answer::Later, cx)));
        let never = quiet("star-never", "Don't ask again")
            .on_click(cx.listener(|this, _, _, cx| this.answer_star(Answer::Never, cx)));
        Some(
            div()
                .id("star-card")
                .absolute()
                .left(px(space::M))
                .right(px(space::M))
                .bottom(px(
                    control::SERVER + space::S * 2.0 + space::M - space::S * (1.0 - k)
                ))
                .opacity(k)
                .occlude()
                .p(px(space::M + 2.0))
                .flex()
                .flex_col()
                .rounded(px(radius::CARD))
                .border_1()
                .border_color(p.line_strong)
                .bg(card_fill(p))
                .shadow_lg()
                .child(tile)
                .child(
                    div()
                        .mt(px(space::S + 2.0))
                        .text_size(px(size::BODY - 1.0))
                        .line_height(px((size::BODY - 1.0) * 1.5))
                        .text_color(p.ink)
                        .child(WORDS),
                )
                .child(star)
                .child(
                    div()
                        .mt(px(space::XS))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(later)
                        .child(never),
                ),
        )
    }
}
