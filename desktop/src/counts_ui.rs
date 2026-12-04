//! Usage counts (docs/updates.md, "Usage counts"; render A of #600): the owner is asked once,
//! with Yes and No as equal buttons and neither picked, as the last step of making their
//! first agent, or, on a server set up before loom asked, in a small card at the foot of
//! the sidebar until they answer. This server's page has the switch and See exactly
//! what's sent, which opens What's sent over the window: the last report byte for byte,
//! when it went, and the next one as it would go now. The instance keeps the choice and
//! sends the reports; the model keeps what it said (`model/counts.rs`); this draws it.

use super::*;

/// What's sent's width at the most.
const COUNTS_W: f32 = 560.0;
/// The docs page that says what each count is.
const COUNTS_DOCS: &str = "https://github.com/aaen-studios/loom/blob/main/site/docs/counts.md";
/// The question, word for word, wherever it's asked.
pub(super) const COUNTS_QUESTION: &str = "Help improve loom by sending anonymous daily counts?";

impl Loom {
    /// The owner's yes or no, from the step, the card or the switch.
    pub(super) fn answer_counts(&mut self, on: bool, cx: &mut Context<Self>) {
        let f = self.model.set_counts(on);
        self.send(f);
        cx.notify();
    }

    /// Opens What's sent, asking the instance for the newest.
    pub(super) fn show_counts(&mut self, cx: &mut Context<Self>) {
        let f = self.model.open_counts();
        self.send(f);
        cx.notify();
    }

    /// See what's sent, as a link under the question.
    fn counts_link(&self, id: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.p;
        div()
            .id(id)
            .role(Role::Link)
            .aria_label("See what's sent")
            .text_size(px(size::SMALL))
            .text_color(p.ink_2)
            .underline()
            .cursor_pointer()
            .hover(|d| d.text_color(p.ink))
            .child("See what's sent")
            .on_click(cx.listener(|this, _, _, cx| this.show_counts(cx)))
    }

    /// The step after naming the first agent: the question, Yes and No the same, and
    /// See what's sent. Either answer goes on to weave the agent.
    pub(super) fn counts_step(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let tint = thread::color(self.make.color(), p.dark);
        let answer = |id: &'static str, label: &'static str, on: bool, this: &Self| {
            this.button(id, label, false)
                .w(px(120.0))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.answer_counts(on, cx);
                    this.weave_agent(cx);
                }))
        };
        div()
            .w(px(620.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(space::XL))
            .child(div().h(px(36.0)).flex().items_center().child(thread(
                "counts-thread",
                Mood::Thinking,
                tint,
                280.0,
                36.0,
                None,
            )))
            .child(appear(
                div()
                    .text_size(px(size::HERO))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .text_center()
                    .line_height(px(size::HERO * 1.25))
                    .child(COUNTS_QUESTION),
                self.enter(0.15, 0.4),
            ))
            .child(appear(
                div()
                    .flex()
                    .gap(px(space::M))
                    .child(answer("counts-yes", "Yes", true, self))
                    .child(answer("counts-no", "No", false, self)),
                self.enter(0.3, 0.4),
            ))
            .child(appear(
                self.counts_link("counts-see", cx),
                self.enter(0.4, 0.4),
            ))
    }

    /// For the owner of a server set up before loom asked: the question in a small card
    /// at the foot of the sidebar, until they answer on any device.
    pub(super) fn counts_card(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.model.counts.ask || self.model.agents.is_empty() {
            return None;
        }
        let p = self.p;
        let answer = |id: &'static str, label: &'static str, on: bool, this: &Self| {
            this.small_button(id, label, false)
                .flex_1()
                .on_click(cx.listener(move |this, _, _, cx| this.answer_counts(on, cx)))
        };
        Some(
            div()
                .id("counts-card")
                .mx(px(space::S))
                .mb(px(space::XS))
                .p(px(space::M))
                .flex()
                .flex_col()
                .gap(px(space::M - 2.0))
                .rounded(px(radius::CARD))
                .border_1()
                .border_color(p.line_strong)
                .bg(p.bg)
                .child(
                    div()
                        .text_size(px(size::SMALL))
                        .line_height(rems(1.4))
                        .text_color(p.ink)
                        .child(COUNTS_QUESTION),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(space::S))
                        .child(answer("counts-card-yes", "Yes", true, self))
                        .child(answer("counts-card-no", "No", false, self)),
                )
                .child(self.counts_link("counts-card-see", cx))
                .into_any_element(),
        )
    }

    /// This server's Usage counts: the switch, for the owner, and See exactly what's sent,
    /// for anyone, since everyone's messages are counted.
    pub(super) fn counts_group(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let c = self.model.counts.clone();
        let on = c.on == Some(true);
        let switch = if c.may {
            self.switch("counts-switch", on)
                .on_click(cx.listener(move |this, _, _, cx| this.answer_counts(!on, cx)))
                .into_any_element()
        } else {
            self.switch("counts-switch", on)
                .opacity(0.5)
                .into_any_element()
        };
        let sub = (!c.may).then(|| "Your server's owner decides".to_string());
        let send = self.row(
            Some(self.tile(Ico::ChartPie)),
            "Send anonymous daily counts",
            sub,
            Some(switch),
        );
        let see = self
            .link_row(
                SharedString::from("counts-see-row"),
                self.row(
                    None,
                    "See exactly what's sent",
                    c.last_line(chrono::Local::now()),
                    Some(
                        Icon::new(IconName::ChevronRight)
                            .small()
                            .text_color(self.p.ink_3)
                            .into_any_element(),
                    ),
                ),
            )
            .on_click(cx.listener(|this, _, _, cx| this.show_counts(cx)));
        self.group(
            Some("Usage counts"),
            vec![send.into_any_element(), see.into_any_element()],
        )
    }

    /// One report in What's sent: its name and when, then its bytes, as they are.
    fn counts_report(&self, title: &str, said: String, body: Option<String>) -> Div {
        let p = self.p;
        div()
            .flex()
            .flex_col()
            .gap(px(space::S - 2.0))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .gap(px(space::M))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(size::BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child(title.to_string()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(size::CAPTION))
                            .text_color(p.ink_3)
                            .text_right()
                            .child(said),
                    ),
            )
            .when_some(body, |d, body| {
                d.child(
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
                        .child(body),
                )
            })
    }

    /// What's sent, over the window: the last report and the next, byte for byte.
    pub(super) fn counts_view(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.model.counts.open {
            return None;
        }
        let p = self.p;
        let c = self.model.counts.clone();
        let now = chrono::Local::now();
        let k = motion::arrive(&SharedString::from("counts"), 0.25);
        let docs = div()
            .id("counts-docs")
            .role(Role::Link)
            .aria_label("What these mean")
            .text_size(px(size::SMALL))
            .text_color(p.ink_2)
            .underline()
            .cursor_pointer()
            .hover(|d| d.text_color(p.ink))
            .child("What these mean")
            .on_click(|_, _, cx| cx.open_url(COUNTS_DOCS));
        let card = div()
            .id("counts-view")
            .occlude()
            .w_full()
            .max_w(px(COUNTS_W))
            .mt(px((1.0 - k) * 10.0))
            .opacity(k)
            .p(px(space::XL - 4.0))
            .flex()
            .flex_col()
            .gap(px(space::L - 2.0))
            .bg(p.bg)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD + 2.0))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.model.counts.open = false;
                cx.notify();
            }))
            .child(
                div()
                    .text_size(px(size::HEADING - 5.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("What's sent"),
            )
            .child(self.counts_report(
                "Last report",
                c.last_said(now),
                c.last.as_ref().map(|r| r.body.clone()),
            ))
            .child(self.counts_report(
                "Next report",
                c.next_said(now),
                c.next.as_ref().map(|r| r.body.clone()),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(docs)
                    .child(self.small_button("counts-close", "Close", false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.model.counts.open = false;
                            cx.notify();
                        }),
                    )),
            );
        let mut scrim = p.bg;
        scrim.a = 0.6 * k;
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
