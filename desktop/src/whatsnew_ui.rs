//! What's new (docs/updates.md, "What's new"; render A of LOO-558): a popup over the window, as the
//! shortcut list is, 660 px wide, its head and foot staying put while the notes scroll
//! between them. The head has a thread over its title, the version and date in mono and
//! the release's one line; the notes have each area's name in small capitals in the
//! thread's colour over its Markdown, drawn as the chat draws a reply's, its bold headlines
//! in ink over quieter words; the releases before the newest are collapsed under it; the
//! foot has Full changelog and Got it. What's unseen and what's open is the model's
//! (`model/whatsnew.rs`); this draws it.

use super::*;
use crate::model::whatsnew::{Release, Thanks};

/// How wide the popup is at the most.
const WHATS_NEW_W: f32 = 660.0;
/// How big its title is.
const WHATS_NEW_TITLE: f32 = 24.0;
/// The room above an area's name.
const AREA_GAP: f32 = 18.0;
/// The changelog on loom.rip, every release's notes.
const CHANGELOG: &str = "https://loom.rip/changelog/";
/// A person's picture in Thanks: its side, its corners, and the initial in its place
/// when they have none.
const THANKS_PICTURE: f32 = 20.0;
const THANKS_CORNER: f32 = 5.0;
const THANKS_INITIAL: f32 = 11.0;

/// A person's picture in Thanks, made once from its file, or None without one.
fn thanks_picture(t: &Thanks) -> Option<Arc<RenderImage>> {
    thread_local! {
        static MADE: std::cell::RefCell<HashMap<String, Option<Arc<RenderImage>>>> =
            Default::default();
    }
    if t.avatar.is_empty() {
        return None;
    }
    if let Some(done) = MADE.with(|m| m.borrow().get(&t.name).cloned()) {
        return done;
    }
    let made = picture_pixels(&t.avatar)
        .map(|bgra| Arc::new(RenderImage::new(vec![image::Frame::new(bgra)])));
    MADE.with(|m| m.borrow_mut().insert(t.name.clone(), made.clone()));
    made
}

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

    /// The notes' Markdown as the chat draws a reply's, in quieter ink with its bold words,
    /// each item's headline, in the chat's ink, and a heading inside an area no bigger
    /// than the words.
    fn notes_style(&self, cx: &App) -> gpui_kit::base::TextViewStyle {
        let p = self.p;
        crate::markdown_style(cx)
            .with_foreground(p.ink_2)
            .with_strong(p.ink)
            .with_muted_foreground(p.ink_3)
            .with_paragraph_gap(rems(0.5))
            .with_heading(move |_| {
                gpui::StyleRefinement::default()
                    .text_size(px(size::BODY))
                    .text_color(p.ink)
            })
    }

    /// Notes' Markdown, kept as `key`, links opening in the browser. GPUI Base's text view
    /// itself, as the chat's wrapper can't colour bold words.
    fn notes_text(&self, key: String, md: &str, cx: &App) -> Div {
        div()
            .text_size(px(size::BODY))
            .line_height(rems(line::BODY))
            .child(
                gpui_kit::base::TextView::markdown(SharedString::from(key), md.to_string())
                    .style(self.notes_style(cx))
                    .selectable(true),
            )
    }

    /// An area's name, in small capitals in the thread's colour.
    fn area_name(&self, title: &str, first: bool) -> Div {
        div()
            .pt(px(if first { space::XS } else { AREA_GAP }))
            .pb(px(space::S))
            .text_size(px(size::CAPTION))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(thread::color("periwinkle", self.p.dark))
            .child(title.to_uppercase())
    }

    /// Thanks (shared/credits.calx): a row for each person the release credits, their
    /// picture, or their initial on a tile without one, then their name in ink and what
    /// they did.
    fn thanks_rows(&self, r: &Release, first: bool, cx: &App) -> Div {
        let p = self.p;
        let mut col = div()
            .flex()
            .flex_col()
            .child(self.area_name("Thanks", first));
        for (k, t) in r.thanks.iter().enumerate() {
            let picture = match thanks_picture(t) {
                Some(image) => img(ImageSource::Render(image))
                    .size(px(THANKS_PICTURE))
                    .rounded(px(THANKS_CORNER))
                    .into_any_element(),
                None => div()
                    .size(px(THANKS_PICTURE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(THANKS_CORNER))
                    .bg(p.raised)
                    .border_1()
                    .border_color(p.line)
                    .text_size(px(THANKS_INITIAL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink_2)
                    .child(t.initial.clone())
                    .into_any_element(),
            };
            col = col.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(space::S + 2.0))
                    .pb(px(space::XS + 2.0))
                    .child(div().flex_none().mt(px(2.0)).child(picture))
                    .child(div().flex_1().min_w_0().child(self.notes_text(
                        format!("whatsnew-{}-thanks-{k}", r.version),
                        &t.markdown,
                        cx,
                    ))),
            );
        }
        col
    }

    /// One release's areas: each area's name in small capitals in the thread's colour,
    /// then what's under it as Markdown, and Thanks last. With `intro`, the release's one
    /// line first, as for a release under the newest, whose own line is in the head.
    fn release_notes(&self, r: &Release, intro: bool, cx: &App) -> Div {
        let mut body = div().flex().flex_col();
        let mut first = true;
        if intro && !r.intro.is_empty() {
            body =
                body.child(self.notes_text(format!("whatsnew-{}-intro", r.version), &r.intro, cx));
            first = false;
        }
        for (k, sec) in r.sections.iter().enumerate() {
            if !sec.title.is_empty() {
                body = body.child(self.area_name(&sec.title, first));
            } else if !first {
                body = body.child(div().h(px(space::M)));
            }
            if !sec.markdown.is_empty() {
                body = body.child(self.notes_text(
                    format!("whatsnew-{}-{k}", r.version),
                    &sec.markdown,
                    cx,
                ));
            }
            first = false;
        }
        if !r.thanks.is_empty() {
            body = body.child(self.thanks_rows(r, first, cx));
        }
        body
    }

    /// A release after the newest: its version and date on a row that opens it in place.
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
            .py(px(space::S + 2.0))
            .rounded(px(radius::ROW))
            .cursor_pointer()
            .soft_hover(transparent_black(), p.hover, None)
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
                    .text_size(px(size::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(format!("loom {}", r.version)),
            )
            .child(
                div()
                    .font_family(crate::prefs::mono_font())
                    .text_size(px(size::SMALL))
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
        let mut head = div()
            .flex_none()
            .flex()
            .flex_col()
            .px(px(space::XXL))
            .pt(px(space::XL + 2.0))
            .pb(px(space::M))
            // Slack, drifting a little, as a thread held loosely.
            .child(thread::span("whatsnew-thread", false, tint, 84.0, 14.0))
            .child(
                div()
                    .pt(px(space::M))
                    .text_size(px(WHATS_NEW_TITLE))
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
        if !newest.intro.is_empty() {
            head = head.child(div().pt(px(space::S + 2.0)).child(self.notes_text(
                format!("whatsnew-{}-intro", newest.version),
                &newest.intro,
                cx,
            )));
        }
        let mut list = div()
            .id("whatsnew-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .px(px(space::XXL))
            .pb(px(space::XL))
            .child(self.release_notes(newest, false, cx));
        for (i, r) in shown.iter().enumerate().skip(1) {
            let open = wn.is_open(i, &r.version);
            let row = self.release_row(r, open, cx);
            list = list.child(
                div()
                    .mt(px(if i == 1 { space::XL } else { 0.0 }))
                    .border_t_1()
                    .border_color(p.line)
                    .child(row),
            );
            if open {
                list = list.child(
                    div()
                        .pl(px(space::L + space::XS))
                        .pb(px(space::L))
                        .child(self.release_notes(r, true, cx)),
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
            .pl(px(space::XXL - space::M))
            .pr(px(space::XXL))
            .py(px(space::M))
            .border_t_1()
            .border_color(p.line)
            .child(changelog)
            .child(got_it);
        let card = div()
            .id("whatsnew")
            .occlude()
            .w_full()
            .max_w(px(WHATS_NEW_W))
            .max_h(px((wh * 0.88).max(280.0)))
            .mt(px((1.0 - k) * 10.0))
            .opacity(k)
            .flex()
            .flex_col()
            .bg(p.bg)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD + 6.0))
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
