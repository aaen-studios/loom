//! Updating a server that runs in a container (docs/updates.md, "In a container"; #620):
//! Update, or Steps while it runs, opens a sheet over the window with the release's notes
//! and each step as the instance says it, and closing it leaves the update going. Where
//! loom's updater isn't beside it yet, Add the updater… opens the compose service to add.
//! The instance runs the update and lists its steps (`instance.update`'s `steps`); the
//! model keeps what it said (`model::ServerUpdate`); this draws it.

use super::*;
use crate::model::{ServerUpdate, UpdateStep};

/// The sheets' width at the most.
const SHEET_W: f32 = 520.0;
/// The steps in order, before the instance has listed them.
const STEPS: [&str; 5] = ["backup", "pull", "wait", "switch", "check"];

impl Loom {
    /// The model of the server whose folder is `dir`.
    fn server_at(&self, dir: &str) -> Option<&Model> {
        if self.here == dir {
            return Some(&self.model);
        }
        self.away.iter().find(|a| a.dir == dir).map(|a| &a.model)
    }

    /// Asks the server whose folder is `dir` to update, `now` stopping what runs.
    fn update_server_at(&mut self, dir: &str, now: bool) {
        if self.here == dir {
            let f = self.model.update_server(now);
            self.send(f);
        } else if let Some(a) = self.away.iter_mut().find(|a| a.dir == dir) {
            let f = a.model.update_server(now);
            a.core.send(&f.to_string());
        }
    }

    /// Opens the update's steps for the server whose folder is `dir`, and with `start`,
    /// starts it.
    pub(super) fn open_update_steps(&mut self, dir: &str, start: bool, cx: &mut Context<Self>) {
        self.update_sheet = Some(dir.to_string());
        if start {
            self.update_server_at(dir, false);
        }
        cx.notify();
    }

    /// Opens Add loom's updater for the server whose folder is `dir`.
    pub(super) fn open_add_updater(&mut self, dir: &str, cx: &mut Context<Self>) {
        self.updater_sheet = Some(dir.to_string());
        cx.notify();
    }

    /// A sheet's card over the window, as What's sent is: its scrim, and closing it with a
    /// click outside.
    fn update_card(
        &self,
        id: &'static str,
        close: fn(&mut Self),
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.p;
        div()
            .id(id)
            .occlude()
            .w_full()
            .max_w(px(SHEET_W))
            .p(px(space::XL - 4.0))
            .flex()
            .flex_col()
            .gap(px(space::L - 2.0))
            .bg(p.bg)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD + 2.0))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                close(this);
                cx.notify();
            }))
    }

    fn update_scrim(&self, key: &'static str, card: Stateful<Div>) -> Div {
        let p = self.p;
        let k = motion::arrive(&SharedString::from(key), 0.25);
        let mut scrim = p.bg;
        scrim.a = 0.6 * k;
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
            .child(card.mt(px((1.0 - k) * 10.0)).opacity(k))
    }

    fn sheet_title(&self, words: String) -> Div {
        div()
            .text_size(px(size::HEADING - 5.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(self.p.ink)
            .child(words)
    }

    /// One step's mark: done, now (turning), failed, or later.
    fn step_mark(&self, key: String, state: &str) -> AnyElement {
        let p = self.p;
        let ring = div()
            .size(px(18.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full();
        match state {
            "done" => ring
                .bg(p.ok)
                .text_color(p.bg)
                .child(Icon::new(Ico::Check).xsmall())
                .into_any_element(),
            "failed" => ring
                .bg(p.bad)
                .text_color(p.bg)
                .child(Icon::new(Ico::X).xsmall())
                .into_any_element(),
            "now" => ring
                .text_color(p.ink_2)
                .child(Icon::new(Ico::RotateCw).xsmall().with_animation(
                    SharedString::from(key),
                    Animation::new(Duration::from_millis(1200)).repeat(),
                    |icon, k| icon.transform(Transformation::rotate(percentage(k))),
                ))
                .into_any_element(),
            _ => ring
                .border_1()
                .border_color(p.line_strong)
                .into_any_element(),
        }
    }

    /// What a step does, in the words the sheet lists it with.
    fn step_words(step: &str, to: &str, from: &str) -> String {
        match step {
            "backup" => "Back up the data folder".into(),
            "pull" => format!("Get {to}'s image"),
            "wait" => "Wait until nothing runs".into(),
            "switch" => format!("Switch to {to}"),
            "check" => format!("Check it answers, or go back to {from}"),
            other => other.to_string(),
        }
    }

    /// The update's steps, over the window: the release's notes, each step, Switch now
    /// while it waits, and Close, which leaves it going.
    pub(super) fn update_steps_view(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let dir = self.update_sheet.clone()?;
        let Some(m) = self.server_at(&dir) else {
            self.update_sheet = None;
            return None;
        };
        let p = self.p;
        let name = self.label(m, &dir);
        let version = m.version.clone().unwrap_or_default();
        let u: ServerUpdate = m.server_update.clone().unwrap_or_default();
        let to = if u.version.is_empty() {
            version.latest.clone()
        } else {
            u.version.clone()
        };
        let from = if u.from.is_empty() {
            version.loom.clone()
        } else {
            u.from.clone()
        };
        // Before the instance lists them: each still to come, or each done once it's newest.
        let steps: Vec<UpdateStep> = if u.steps.is_empty() {
            let state = if version.behind { "later" } else { "done" };
            STEPS
                .iter()
                .map(|s| UpdateStep {
                    step: s.to_string(),
                    state: state.into(),
                    detail: String::new(),
                })
                .collect()
        } else {
            u.steps.clone()
        };
        let mut card = self
            .update_card("update-steps", |this| this.update_sheet = None, cx)
            .child(self.sheet_title(format!("Update {name} to {to}")));
        if let Some(r) = u.release.clone() {
            let shown = r.clone();
            let all = div()
                .id("update-steps-whatsnew")
                .role(Role::Link)
                .flex_none()
                .text_color(p.ink)
                .cursor_pointer()
                .hover(|d| d.underline())
                .child("All of what's new ›")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.show_release(shown.clone());
                    cx.notify();
                }));
            let intro = r.intro.lines().next().unwrap_or("").trim().to_string();
            card = card.child(
                div()
                    .px(px(space::M))
                    .py(px(space::S + 2.0))
                    .rounded(px(radius::INPUT))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.raised)
                    .text_size(px(size::SMALL))
                    .line_height(rems(1.6))
                    .text_color(p.ink_2)
                    .flex()
                    .flex_wrap()
                    .gap_x(px(space::S))
                    .when(!intro.is_empty(), |d| d.child(intro))
                    .child(all),
            );
        }
        let mut list = div().flex().flex_col().gap(px(space::S + 2.0));
        for (k, s) in steps.iter().enumerate() {
            let words = Self::step_words(&s.step, &to, &from);
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::M))
                    .text_size(px(size::BODY))
                    .child(self.step_mark(format!("update-step-{k}"), &s.state))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(if s.state == "later" { p.ink_3 } else { p.ink })
                            .child(words),
                    )
                    .when(!s.detail.is_empty(), |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(px(size::CAPTION))
                                .text_color(p.ink_3)
                                .child(s.detail.clone()),
                        )
                    }),
            );
        }
        card = card.child(list);
        if u.state == "failed" && !u.why.is_empty() {
            card = card.child(
                div()
                    .text_size(px(size::SMALL))
                    .text_color(p.bad)
                    .child(u.why.clone()),
            );
        }
        let waiting = u.step == "wait" && u.state == "waiting";
        let may = m.updates.as_ref().is_some_and(|x| x.may);
        let mut foot = div().flex().justify_end().gap(px(space::S));
        if waiting && may {
            let d = dir.clone();
            foot = foot.child(
                self.small_button("update-steps-now", "Switch now", false)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.update_server_at(&d, true);
                        cx.notify();
                    })),
            );
        }
        foot = foot.child(
            self.small_button("update-steps-close", "Close", true)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.update_sheet = None;
                    cx.notify();
                })),
        );
        Some(self.update_scrim("update-steps", card.child(foot)))
    }

    /// Add loom's updater, over the window: the compose service to add beside loom's, as
    /// the instance gives it, with Copy and Done.
    pub(super) fn add_updater_view(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let dir = self.updater_sheet.clone()?;
        let Some(m) = self.server_at(&dir) else {
            self.updater_sheet = None;
            return None;
        };
        let p = self.p;
        let snippet = m
            .updates
            .as_ref()
            .map(|u| u.add_updater.clone())
            .unwrap_or_default();
        let copied = snippet.clone();
        let card = self
            .update_card("add-updater", |this| this.updater_sheet = None, cx)
            .child(self.sheet_title("Add loom's updater".into()))
            .child(
                div()
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_2)
                    .child("It has the Docker socket, which loom doesn't. It only ever swaps the loom container."),
            )
            .child(
                div()
                    .px(px(space::M))
                    .py(px(space::S + 2.0))
                    .rounded(px(radius::INPUT))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.raised)
                    .font_family(crate::prefs::mono_font())
                    .text_size(px(size::SMALL))
                    .line_height(rems(1.6))
                    .text_color(p.ink)
                    .whitespace_nowrap()
                    .overflow_x_hidden()
                    .flex()
                    .flex_col()
                    .children(snippet.lines().map(|l| div().child(l.to_string()))),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(space::S))
                    .child(
                        self.small_button("add-updater-copy", "Copy", false)
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                            }),
                    )
                    .child(self.small_button("add-updater-done", "Done", true).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.updater_sheet = None;
                            cx.notify();
                        }),
                    )),
            );
        Some(self.update_scrim("add-updater", card))
    }
}
