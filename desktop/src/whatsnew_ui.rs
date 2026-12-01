//! What's new (PLAN.md, "What's new"; render B): a popup over the window, as the shortcut
//! list is, with a thread over its title, the version and date in mono, each release's
//! sections with their items as Markdown, the releases before the newest collapsed under
//! it, and Full changelog and Got it at its foot. What's unseen and what's open is the
//! model's (`model/whatsnew.rs`); this draws it.

use super::*;
use crate::model::whatsnew::Release;

/// How wide the popup is at the most.
const WHATS_NEW_W: f32 = 460.0;
/// The changelog on loom.rip, every release's notes.
const CHANGELOG: &str = "https://loom.rip/changelog/";

/// A release's date as the popup says it: "1 December", with the year when it isn't this
/// one's.
pub(super) fn release_day(ms: i64) -> String {
    use chrono::{Datelike, Local, TimeZone};
    let Some(d) = Local.timestamp_millis_opt(ms).single() else {
        return String::new();
    };
    if d.year() == Local::now().year() {
        d.format("%-d %B").to_string()
    } else {
        d.format("%-d %B %Y").to_string()
    }
}

impl Loom {
    /// Got it, Esc or a click outside: it closes, hidden on every device of the person's.
    pub(super) fn close_whatsnew(&mut self, cx: &mut Context<Self>) {
        if let Some(f) = self.model.hide_whatsnew() {
            self.send(f);
        }
        cx.notify();
    }

    /// Opens What's new again, from Settings or the quick switcher.
    pub(super) fn show_whatsnew(&mut self, cx: &mut Context<Self>) {
        let f = self.model.open_whatsnew();
        self.send(f);
        cx.notify();
    }

    /// One release's sections: each title small and quiet, its items as Markdown with a
    /// dot before each, links opening in the browser.
    fn release_notes(&self, r: &Release) -> Div {
        let p = self.p;
        let mut body = div().flex().flex_col().gap(px(space::XS));
        if !r.intro.is_empty() {
            body = body.child(
                div()
                    .text_size(px(size::BODY))
                    .text_color(p.ink_2)
                    .pb(px(space::XS))
                    .child(KeptText::new(
                        SharedString::from(format!("whatsnew-{}-intro", r.version)),
                        r.intro.clone(),
                        |v| v.selectable(true),
                    )),
            );
        }
        for (k, (title, items)) in r.sections.iter().enumerate() {
            if !title.is_empty() {
                body = body.child(
                    div()
                        .pt(px(if k == 0 && r.intro.is_empty() {
                            space::XS
                        } else {
                            space::M
                        }))
                        .pb(px(space::XS))
                        .text_size(px(size::CAPTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink_3)
                        .child(title.clone()),
                );
            }
            for (j, item) in items.iter().enumerate() {
                body = body.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(space::S + 2.0))
                        .child(
                            div()
                                .flex_none()
                                .mt(px(size::BODY * 0.66))
                                .ml(px(2.0))
                                .size(px(4.0))
                                .rounded_full()
                                .bg(p.ink_3),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(size::BODY))
                                .line_height(rems(line::BODY))
                                .text_color(p.ink_2)
                                .child(KeptText::new(
                                    SharedString::from(format!("whatsnew-{}-{k}-{j}", r.version)),
                                    item.clone(),
                                    |v| v.selectable(true),
                                )),
                        ),
                );
            }
        }
        body
    }

    /// A release after the newest: its name and date on a row that opens it in place.
    fn release_row(&self, r: &Release, open: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.p;
        let version = r.version.clone();
        div()
            .id(SharedString::from(format!("whatsnew-row-{}", r.version)))
            .role(Role::Button)
            .aria_label(format!("loom {}", r.version))
            .flex()
            .items_center()
            .gap(px(space::S))
            .mx(px(-space::S))
            .px(px(space::S))
            .py(px(space::S))
            .rounded(px(radius::ROW))
            .cursor_pointer()
            .soft_hover(transparent_black(), p.hover, None)
            .text_size(px(size::BODY))
            .text_color(p.ink)
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .small()
                .text_color(p.ink_3),
            )
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!("loom {}", r.version)),
            )
            .child(
                div()
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_3)
                    .child(release_day(r.date)),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.toggle_whatsnew_release(&version);
                cx.notify();
            }))
    }

    /// The popup, while it's open.
    pub(super) fn whatsnew_view(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        if !self.model.whatsnew.open || self.model.whatsnew.shown().is_empty() {
            return None;
        }
        let p = self.p;
        let wn = self.model.whatsnew.clone();
        let shown = wn.shown();
        let newest = &shown[0];
        let wh = window.viewport_size().height.as_f32();
        // It comes in: up a little, and from clear.
        let k = motion::arrive(&SharedString::from("whatsnew"), 0.32);
        let tint = thread::color("periwinkle", p.dark);
        let head = div()
            .flex_none()
            .flex()
            .flex_col()
            .px(px(space::XL))
            .pt(px(space::XL))
            .pb(px(space::S))
            // Slack, drifting a little, as a thread held loosely.
            .child(thread::span("whatsnew-thread", false, tint, 84.0, 14.0))
            .child(
                div()
                    .pt(px(space::M))
                    .text_size(px(size::HEADING))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("What's new"),
            )
            .child(
                div()
                    .pt(px(space::XS))
                    .font_family(crate::prefs::mono_font())
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_3)
                    .child(format!(
                        "loom {} · {}",
                        newest.version,
                        release_day(newest.date)
                    )),
            );
        let mut list = div()
            .id("whatsnew-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(space::XL))
            .pb(px(space::L))
            .child(self.release_notes(newest));
        if shown.len() > 1 {
            list = list.child(
                div()
                    .mt(px(space::L))
                    .border_t_1()
                    .border_color(p.line)
                    .pt(px(space::S)),
            );
        }
        for (i, r) in shown.iter().enumerate().skip(1) {
            let open = wn.is_open(i, &r.version);
            list = list.child(self.release_row(r, open, cx));
            if open {
                list = list.child(
                    div()
                        .pl(px(space::L + space::XS))
                        .pb(px(space::M))
                        .child(self.release_notes(r)),
                );
            }
        }
        let changelog = div()
            .id("whatsnew-changelog")
            .role(Role::Link)
            .aria_label("Full changelog")
            .px(px(space::M))
            .h(px(control::BUTTON_SMALL))
            .flex()
            .items_center()
            .rounded(px(radius::BUTTON))
            .text_size(px(size::SMALL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.ink_2)
            .cursor_pointer()
            .soft_hover(transparent_black(), p.hover, None)
            .child("Full changelog")
            .on_click(|_, _, cx| cx.open_url(CHANGELOG));
        let got_it = self
            .button("whatsnew-got-it", "Got it", true)
            .h(px(control::BUTTON_SMALL))
            .on_click(cx.listener(|this, _, _, cx| this.close_whatsnew(cx)));
        let foot = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .px(px(space::XL - space::M))
            .py(px(space::M))
            .pr(px(space::XL))
            .border_t_1()
            .border_color(p.line)
            .child(changelog)
            .child(got_it);
        let card = div()
            .id("whatsnew")
            .occlude()
            .w_full()
            .max_w(px(WHATS_NEW_W))
            .max_h(px((wh * 0.76).max(280.0)))
            .mt(px((1.0 - k) * 10.0))
            .opacity(k)
            .flex()
            .flex_col()
            .bg(p.bg)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD + 4.0))
            .overflow_hidden()
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_whatsnew(cx)))
            .child(head)
            .child(list)
            .child(foot);
        let mut scrim = p.bg;
        scrim.a = 0.7 * k;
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
}
