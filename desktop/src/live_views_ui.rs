//! Live views on screen (docs/weft.md, "Live views"): the line under a live view, with its
//! thread mark, what it says and its controls; the line a view that follows the chat or
//! sits at its top leaves in its message; the strip under the chat's header with the
//! view pinned there; and the live views on the Routines page. What each says and does
//! is the model's (`model::live_views`).

use super::*;
use crate::model::live_views::{self as lv, Act, Listed, Live, Mark, Placement};

/// The thread mark's size, and how far it swings, in pixels.
const MARK_W: f32 = 16.0;
const MARK_H: f32 = 10.0;
const SWING: f32 = 2.6;
/// How fast it waves while an update runs, in turns a second.
const FAST: f32 = 1.4;

/// The thread mark at the start of a live view's line: a short thread in the agent's
/// colour with one wave in it, travelling while an update runs, lying flat in the quiet
/// ink once it's paused or ended, or the warning once an update failed. Still with the
/// system's reduced motion.
pub(super) fn live_mark(mark: Mark, tint: Hsla, p: Palette) -> AnyElement {
    if mark == Mark::Warn {
        return div()
            .w(px(MARK_W))
            .flex_none()
            .flex()
            .justify_center()
            .text_color(p.warn)
            .child(Icon::new(Ico::TriangleAlert).xsmall())
            .into_any_element();
    }
    let ink = if mark == Mark::Flat { p.ink_3 } else { tint };
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let still = cx.reduce_motion();
            let x0 = bounds.origin.x.as_f32();
            let mid = bounds.origin.y.as_f32() + bounds.size.height.as_f32() / 2.0;
            let w = bounds.size.width.as_f32();
            let phase = if mark == Mark::Fast && !still {
                window.request_animation_frame();
                crate::thread::now() * FAST * std::f32::consts::TAU
            } else {
                0.0
            };
            let swing = if mark == Mark::Flat { 0.0 } else { SWING };
            let stroke = thread_stroke::SMALL;
            let mut pb = PathBuilder::stroke(px(stroke));
            let steps = 32;
            for i in 0..=steps {
                let u = i as f32 / steps as f32;
                // Held at both ends, so it eases to nothing there.
                let hold = (std::f32::consts::PI * u).sin().max(0.0).powf(0.6);
                let y = (std::f32::consts::TAU * u - phase).sin() * swing * hold;
                let at = point(px(x0 + stroke / 2.0 + u * (w - stroke)), px(mid - y));
                if i == 0 {
                    pb.move_to(at)
                } else {
                    pb.line_to(at)
                }
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, ink);
            }
        },
    )
    .w(px(MARK_W))
    .h(px(MARK_H))
    .flex_none()
    .into_any_element()
}

/// A time as the person's clock has it: "14:05", or with its day when it isn't today
/// ("yesterday 14:05", which goes mid-line).
pub(super) fn live_clock(ms: i64) -> String {
    let when = model::when_sent(ms, chrono::Local::now());
    match when.strip_prefix("Yesterday") {
        Some(rest) => format!("yesterday{rest}"),
        None => when,
    }
}

/// The words of a live view's line, the parts that warn in the warning's ink.
fn line_words(p: Palette, parts: &[(String, bool)]) -> Div {
    let mut words = div().flex().items_center().min_w_0().overflow_hidden();
    for (i, (w, warn)) in parts.iter().enumerate() {
        if i > 0 {
            words = words.child(div().flex_none().px(px(5.0)).child("·"));
        }
        words = words.child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .when(*warn, |d| d.text_color(p.warn))
                .child(w.clone()),
        );
    }
    words
}

/// The line under live view `live`, `key` naming it: its mark and words, why its last
/// update failed when pointed at, and its controls as quiet words on the right, which
/// go to the instance by `this`.
pub(super) fn live_line(
    p: Palette,
    tint: Hsla,
    live: &Live,
    key: &str,
    this: WeakEntity<Loom>,
) -> AnyElement {
    let line = live.line(model::now_ms(), &live_clock);
    let tip = line.tip.clone();
    let words = div()
        .id(SharedString::from(format!("live-words-{key}")))
        .flex()
        .items_center()
        .gap(px(6.0))
        .min_w_0()
        .child(live_mark(line.mark, tint, p))
        .child(line_words(p, &line.parts))
        .when_some(tip, |d, tip| {
            d.tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
            })
        });
    let mut acts = div().flex().flex_none().items_center().gap(px(2.0));
    for act in line.acts {
        let (this, id) = (this.clone(), live.id.clone());
        acts = acts.child(
            live_button(p, format!("live-{key}-{}", act.key()), act.title()).on_click(
                move |_, _, cx| {
                    let _ = this.update(cx, |loom, cx| loom.live_act(&id, act, cx));
                },
            ),
        );
    }
    div()
        .w_full()
        .min_h(px(22.0))
        .pt(px(space::S))
        .flex()
        .items_center()
        .gap(px(space::M))
        .text_size(px(size::CAPTION))
        .text_color(p.ink_3)
        .child(div().flex_1().min_w_0().child(words))
        .child(acts)
        .into_any_element()
}

/// One of a live view's controls: a word, quiet until pointed at.
fn live_button(p: Palette, id: String, title: &'static str) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .px(px(space::S))
        .py(px(2.0))
        .rounded(px(radius::ROW))
        .text_size(px(size::CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.ink_2)
        .cursor_pointer()
        .soft_hover(transparent_black(), p.hover, Some((p.ink_2, p.ink)))
        .child(title)
}

/// What a view that follows the chat or sits at its top leaves in its message: one quiet
/// line, which goes to it.
pub(super) fn live_fold(
    p: Palette,
    view: &crate::weft::View,
    key: &str,
    this: WeakEntity<Loom>,
) -> AnyElement {
    let at = view.live.as_ref().map_or(Placement::Inline, |l| l.at());
    let title = if view.title.trim().is_empty() {
        "This view".to_string()
    } else {
        view.title.clone()
    };
    let (icon, words) = match at {
        Placement::Header => (Ico::Pin, format!("{title} is pinned at the top")),
        _ => (
            Ico::ArrowDown,
            format!("{title} is at the bottom of the chat"),
        ),
    };
    div()
        .flex()
        .child(
            div()
                .id(SharedString::from(format!("live-fold-{key}")))
                .flex()
                .items_center()
                .gap(px(space::S))
                .h(px(control::PILL + 4.0))
                .px(px(space::M))
                .rounded(px(radius::BUTTON))
                .border_1()
                .border_color(p.line)
                .text_size(px(size::CAPTION))
                .text_color(p.ink_3)
                .cursor_pointer()
                .soft_hover(transparent_black(), p.hover, Some((p.ink_3, p.ink)))
                .child(Icon::new(icon).xsmall())
                .child(words)
                .on_click(move |_, _, cx| {
                    let _ = this.update(cx, |loom, cx| loom.live_go(at, cx));
                }),
        )
        .into_any_element()
}

impl Loom {
    /// `act` on live view `id`, sent to the instance; its line changes as it answers.
    pub(super) fn live_act(&mut self, id: &str, act: Act, cx: &mut Context<Self>) {
        let f = self.model.live_do(id, act);
        self.send(f);
        cx.notify();
    }

    /// To where a view that left a line in its message shows: the chat's bottom, or its
    /// top, opened.
    fn live_go(&mut self, at: Placement, cx: &mut Context<Self>) {
        match at {
            Placement::Header => self.model.lives.header_open = true,
            _ => self.scroller.update(cx, |s, cx| s.scroll_to_end(cx)),
        }
        cx.notify();
    }

    /// Whether the open chat shows a live view that's on, so its line's times are kept
    /// true (`live_tick`).
    fn lives_shown(&self) -> bool {
        self.live_header.is_some()
            || self.rows.iter().any(|r| match r.as_ref() {
                Row::Message(m) => m.blocks.iter().any(|b| {
                    b.kind == "view"
                        && b.view
                            .as_ref()
                            .and_then(|v| v.live.as_ref())
                            .is_some_and(|l| l.on())
                }),
                Row::Approval(_) => false,
            })
    }

    /// While a live view that's on shows, the chat is drawn again every half minute, so
    /// "updated 2 min ago" stays true.
    pub(super) fn live_tick(&mut self, cx: &mut Context<Self>) {
        if self.live_ticking || !self.lives_shown() {
            return;
        }
        self.live_ticking = true;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(30))
                .await;
            let _ = this.update(cx, |loom, cx| {
                loom.live_ticking = false;
                cx.notify();
                loom.live_tick(cx);
            });
        })
        .detach();
    }

    /// The strip under the chat's header with its pinned live view: the mark, its
    /// title, its summary and how it stands, and a chevron; open, the view under it
    /// with its line.
    pub(super) fn live_header_strip(
        &self,
        h: &lv::Header,
        tint: Hsla,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let p = self.p;
        let live = h.view.live.clone()?;
        let open = self.model.lives.header_open;
        let line = live.line(model::now_ms(), &live_clock);
        // How it stands, without "Live" and when it ends, which the line under it says.
        let how: Vec<(String, bool)> = line
            .parts
            .iter()
            .filter(|(w, _)| w != "Live" && *w != live.ends)
            .cloned()
            .collect();
        let title = if h.view.title.trim().is_empty() {
            "Live view".to_string()
        } else {
            h.view.title.clone()
        };
        let head = div()
            .id("live-header")
            .flex()
            .items_center()
            .gap(px(space::M))
            .px(px(space::M))
            .py(px(space::S))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.lives.header_open = !this.model.lives.header_open;
                cx.notify();
            }))
            .child(live_mark(line.mark, tint, p))
            .child(
                div()
                    .flex_none()
                    .max_w(px(layout::PILL_TITLE))
                    .truncate()
                    .text_size(px(size::SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(title),
            )
            .when(!live.summary.is_empty(), |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_size(px(size::SMALL))
                        .text_color(p.ink_2)
                        .child(live.summary.clone()),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_3)
                    .child(line_words(p, &how)),
            )
            .child(
                div().flex_none().text_color(p.ink_3).child(
                    Icon::new(if open {
                        Ico::ChevronUp
                    } else {
                        Ico::ChevronDown
                    })
                    .small(),
                ),
            );
        let column = self.prefs.column();
        let mut boxed = div()
            .w_full()
            .max_w(px(column))
            .flex()
            .flex_col()
            .rounded(px(radius::BUTTON))
            .border_1()
            .border_color(p.line)
            .bg(p.bg)
            .child(head);
        if open {
            let room = column - 2.0 * space::L - 2.0;
            let (message, view) = (h.message.clone(), h.view.id.clone());
            let this = cx.entity().downgrade();
            let acts = this.clone();
            let on_act: crate::weft::draw::OnAct = Rc::new(move |act, cx| {
                let _ = acts.update(cx, |loom, cx| loom.weft_act(&message, &view, act, cx));
            });
            let right = self.live_view_right(&h.message, &h.view.id, this.clone());
            let drawn = crate::weft::draw::WeftView::new(
                h.view.clone(),
                None,
                format!("live-head/{}", h.message),
                p,
                tint,
                room,
                self.prefs.text_scale(),
                &self.model.files,
                on_act,
            )
            .on_right(right);
            let most = (window.viewport_size().height.as_f32() * 0.55).max(200.0);
            boxed = boxed.child(
                div()
                    .id("live-header-view")
                    .max_h(px(most))
                    .overflow_y_scroll()
                    .border_t_1()
                    .border_color(p.line)
                    .px(px(space::L))
                    .pt(px(space::M))
                    .pb(px(space::S))
                    .child(drawn)
                    .child(live_line(
                        p,
                        tint,
                        &live,
                        &format!("head-{}", live.id),
                        this,
                    )),
            );
        }
        Some(
            div()
                .w_full()
                .flex()
                .justify_center()
                .px(px(space::XL))
                .pt(px(space::S))
                .child(boxed),
        )
    }

    /// A right click on the view in the chat's header: its menu, as a right click on it
    /// in its message opens it.
    fn live_view_right(
        &self,
        message: &str,
        view: &str,
        this: WeakEntity<Loom>,
    ) -> crate::weft::draw::OnRight {
        let (message, view) = (message.to_string(), view.to_string());
        Rc::new(move |e, _, cx| {
            let on = Ctx::Message(message.clone(), None, Some(view.clone()));
            let _ = this.update(cx, |loom, cx| {
                loom.picked = None;
                loom.open_ctx(e.position, on, cx)
            });
        })
    }

    // --- The Routines page's live views ---

    /// Asks for the person's live views once the Routines page shows, and again after a
    /// reconnect.
    pub(super) fn want_lives(&mut self) {
        if let Some(f) = self.model.lives_wanted() {
            self.send(f);
        }
    }

    /// The Routines page's live views: a group under the calendar, each a row that opens
    /// its page beside the list.
    pub(super) fn live_view_rows(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let lives = self.model.lives.list.clone().filter(|l| !l.is_empty())?;
        let p = self.p;
        let picked = self.model.lives.picked.clone();
        let mut group = div().flex().flex_col().child(list_label(p, "Live views"));
        for l in lives {
            let tint = self.agent_tint(&l.agent);
            let mark = if l.live.on() && l.live.state == lv::State::Live {
                Mark::Wave
            } else {
                Mark::Flat
            };
            let lead = div()
                .size(px(control::LEAD))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::ROW))
                .border_1()
                .border_color(p.line)
                .bg(p.bg)
                .child(live_mark(mark, tint, p))
                .into_any_element();
            let dot = match l.live.state {
                lv::State::Live if l.live.failures > 0 => Some(popup::Dot::Warn),
                lv::State::Live => Some(popup::Dot::Ok),
                lv::State::Paused if l.live.failures > 0 => Some(popup::Dot::Warn),
                _ => None,
            };
            let id = l.live.id.clone();
            let lit = picked.as_deref() == Some(id.as_str());
            let title = if l.title.is_empty() {
                "Live view".to_string()
            } else {
                l.title.clone()
            };
            group = group.child(
                self.list_row(
                    format!("live-row-{id}"),
                    lead,
                    title,
                    l.sub(&live_clock),
                    dot,
                    lit,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.leave_form(cx);
                    this.routine_open = None;
                    this.model.lives.picked = Some(id.clone());
                    cx.notify();
                })),
            );
        }
        Some(group.into_any_element())
    }

    /// The agent `agent`'s colour, or the quiet ink for one that's gone.
    fn agent_tint(&self, agent: &str) -> Hsla {
        self.model
            .agent(agent)
            .map_or(self.p.ink_3, |a| thread::color(&a.color, self.p.dark))
    }

    /// A live view's page beside the Routines list: its title and line, Show in chat and
    /// its controls, then how it updates, when it ends, what it has done, and what it runs.
    pub(super) fn live_page(&mut self, l: &Listed, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = self.p;
        let tint = self.agent_tint(&l.agent);
        let line = l.live.line(model::now_ms(), &live_clock);
        let mut controls = div().flex().flex_wrap().gap(px(space::S));
        if !l.conversation.is_empty() {
            let (agent, conversation, message) =
                (l.agent.clone(), l.conversation.clone(), l.message.clone());
            controls = controls.child(
                self.small_button(format!("live-show-{}", l.live.id), "Show in chat", false)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.popup = None;
                        this.menu = None;
                        this.screen = Screen::Chat;
                        this.model.open_about(&agent, &conversation);
                        this.fetch();
                        this.refresh_rows(cx);
                        this.jump_to(&message, cx);
                        cx.notify();
                    })),
            );
        }
        for act in l.live.menu(model::now_ms()) {
            if act == Act::UpdateNow {
                continue;
            }
            let id = l.live.id.clone();
            controls = controls.child(
                self.small_button(
                    format!("live-page-{}-{}", l.live.id, act.key()),
                    act.title(),
                    false,
                )
                .when(act == Act::Stop, |b| b.text_color(p.bad))
                .on_click(cx.listener(move |this, _, _, cx| this.live_act(&id, act, cx))),
            );
        }
        let title = if l.title.is_empty() {
            "Live view".to_string()
        } else {
            l.title.clone()
        };
        let head = div()
            .flex()
            .flex_col()
            .gap(px(space::S))
            .child(
                div()
                    .text_size(px(size::HEADING - 4.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(title),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_3)
                    .child(live_mark(line.mark, tint, p))
                    .child(line_words(p, &line.parts)),
            )
            .child(div().pt(px(space::XS)).child(controls))
            .when_some(self.model.lives.refused.clone(), |d, why| {
                d.child(
                    div()
                        .text_size(px(size::CAPTION))
                        .text_color(p.bad)
                        .child(why),
                )
            });
        let mut facts: Vec<(&str, String)> = vec![("Agent", l.agent_name.clone())];
        facts.push(("Updates", l.live.runs.clone()));
        if !l.on.is_empty() {
            facts.push(("Updates on", l.on.clone()));
        }
        facts.push(("Ends", l.live.ends.clone()));
        let mut so_far = if l.live.count == 1 {
            "1 update".to_string()
        } else {
            format!("{} updates", l.live.count)
        };
        if l.next > 0 && l.live.state == lv::State::Live {
            so_far = format!("{so_far} · next at {}", live_clock(l.next));
        }
        facts.push(("So far", so_far));
        if l.tokens > 0 {
            facts.push(("Its turns", format!("{} tokens", l.tokens)));
        }
        if !l.live.summary.is_empty() {
            facts.push(("Summary", l.live.summary.clone()));
        }
        if let Some(e) = l.live.failure() {
            facts.push(("Last failure", e));
        }
        let rows: Vec<AnyElement> = facts
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| {
                self.field_row(
                    k,
                    div().text_size(px(size::BODY)).text_color(p.ink_2).child(v),
                )
            })
            .collect();
        let mut out = vec![head.into_any_element(), self.group(None, rows)];
        if !l.does.is_empty() {
            let runs = if l.live.runs.starts_with("A script") || l.does.contains("return") {
                "Its script"
            } else {
                "What it asks its agent"
            };
            out.push(self.group(
                Some(runs),
                vec![div()
                    .p(px(space::M))
                    .font_family(font::MONO)
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_2)
                    .child(l.does.clone())
                    .into_any_element()],
            ));
        }
        out
    }
}

/// The small label over a group of a list's rows.
fn list_label(p: Palette, words: &'static str) -> Div {
    div()
        .px(px(space::M))
        .pt(px(space::M))
        .pb(px(space::XS))
        .text_size(px(size::CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.ink_3)
        .child(words)
}

/// The label over the routines, once live views are over them.
pub(super) fn routines_label(p: Palette) -> AnyElement {
    list_label(p, "Routines").into_any_element()
}
