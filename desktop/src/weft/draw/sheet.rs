//! A view's sheet (docs/weft-spec.md, "Menus and sheets"): part of the view, live,
//! drawn over the window as Settings' popup is while it's open. Its header is loom's,
//! the agent's thread and the view's title, which the view can't draw over. A press of
//! a node naming it opens it, or `open` from logic; the person closes it (its X, Escape,
//! a press outside it), or `open` turning false does, and so does one of loom's own asks.

use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::tokens::{radius, size, space};

/// How many times loom has asked the person something of its own (a device to add, an
/// approval, a popup), which closes any sheet open when it asked.
static ASKS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// What loom asks now, by what `asks` was last told, so only a new ask counts.
    static ASKING: RefCell<String> = const { RefCell::new(String::new()) };
}

/// What loom asks the person now, as the asks' ids with spaces between: a new one
/// closes the sheets open.
pub fn asks(now: &str) {
    ASKING.with(|a| {
        let mut a = a.borrow_mut();
        if *a != now {
            if now
                .split(' ')
                .any(|id| !id.is_empty() && !a.split(' ').any(|was| was == id))
            {
                ASKS.fetch_add(1, Ordering::Relaxed);
            }
            *a = now.to_string();
        }
    });
}

/// loom asks the person something at once, such as its popup opening: the sheets open
/// close.
pub fn asked() {
    ASKS.fetch_add(1, Ordering::Relaxed);
}

/// A view's sheets: those open by their names, those from logic the person closed while
/// their `open` stays true, its focus, which takes Escape, and loom's asks when the one
/// open opened.
#[derive(Default)]
pub(super) struct Sheets {
    pub open: HashSet<String>,
    pub shut: HashSet<String>,
    pub focus: Option<FocusHandle>,
    /// The sheet showing, by its id, since it first showed.
    pub showing: Option<String>,
    pub asks: u64,
}

/// Opens the sheet named `name`, here.
pub(super) fn open(ui: &Entity<Ui>, name: &str, cx: &mut App) {
    ui.update(cx, |u, cx| {
        u.sheets.open.insert(name.to_string());
        u.sheets.showing = None;
        u.sheets.asks = ASKS.load(Ordering::Relaxed);
        u.menus.open = None;
        cx.notify();
    });
}

/// Closes the sheets open by their names, as a form sent from one does.
pub(super) fn shut_named(ui: &Entity<Ui>, cx: &mut App) {
    ui.update(cx, |u, cx| {
        if !u.sheets.open.is_empty() {
            u.sheets.open.clear();
            cx.notify();
        }
    });
}

/// What closing sheet `id` does: it closes here, and its handler hears it.
#[derive(Clone)]
struct Shut {
    ui: Entity<Ui>,
    on_act: OnAct,
    id: String,
    name: Option<String>,
    logic: bool,
    close: Option<String>,
}

impl Shut {
    fn now(&self, cx: &mut App) {
        let (id, name, logic) = (self.id.clone(), self.name.clone(), self.logic);
        self.ui.update(cx, |u, cx| {
            if logic {
                u.sheets.shut.insert(id);
            } else if let Some(n) = &name {
                u.sheets.open.remove(n);
            }
            u.sheets.showing = None;
            cx.notify();
        });
        if let Some(h) = &self.close {
            (self.on_act)(Act::event(&self.id, h, Value::Null), cx);
        }
    }
}

impl Draw {
    /// Sheet `n`: nothing in its place, and over the window while it's open.
    pub(super) fn sheet(
        &self,
        n: &Node,
        l: Box<Look>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let Kind::Sheet {
            name,
            title,
            open,
            close,
        } = &n.kind
        else {
            return div().into_any_element();
        };
        let none = || div().absolute().size_0().into_any_element();
        let asks = ASKS.load(Ordering::Relaxed);
        let (shown, stale) = self.ui.update(cx, |u, _| {
            let shown = match open {
                Some(true) => !u.sheets.shut.contains(&n.id),
                Some(false) => {
                    // Shut by its logic, it opens again when `open` does.
                    u.sheets.shut.remove(&n.id);
                    false
                }
                None => name.as_ref().is_some_and(|nm| u.sheets.open.contains(nm)),
            };
            let was = u.sheets.showing.as_deref() == Some(n.id.as_str());
            // As it first shows, loom's asks so far are those before it; once it goes,
            // it shows afresh next time.
            if shown && !was {
                u.sheets.asks = asks;
            }
            if !shown && was {
                u.sheets.showing = None;
            }
            (shown, shown && u.sheets.asks != asks)
        });
        let shut = Shut {
            ui: self.ui.clone(),
            on_act: self.on_act.clone(),
            id: n.id.clone(),
            name: name.clone(),
            logic: open.is_some(),
            close: close.clone(),
        };
        if !shown {
            return none();
        }
        // One of loom's own asks came since it opened: it closes.
        if stale {
            let shut = shut.clone();
            cx.defer(move |cx| shut.now(cx));
            return none();
        }
        let p = self.t.p;
        let focus = self.ui.update(cx, |u, cx| {
            u.sheets
                .focus
                .get_or_insert_with(|| cx.focus_handle())
                .clone()
        });
        let first = self.ui.update(cx, |u, _| {
            u.sheets.showing.replace(n.id.clone()).as_deref() != Some(n.id.as_str())
        });
        if first {
            window.focus(&focus, cx);
        }
        let key = SharedString::from(format!("weft-sheet-{}-{}", self.key, n.id));
        // It comes in, as the app's own popups do; with less motion, it fades.
        let k = crate::motion::arrive(&key, 0.18);
        if k < 1.0 {
            window.request_animation_frame();
        }
        let rise = if cx.reduce_motion() {
            0.0
        } else {
            8.0 * (1.0 - eased(super::super::EASE_OUT, k))
        };
        let vp = window.viewport_size();
        let card_w = (vp.width.as_f32() - 2.0 * space::XL).clamp(280.0, 480.0);
        let tallest = (vp.height.as_f32() - 4.0 * space::XL).max(200.0);
        let kids = self.children(&n.c, &l.inner, window, cx);
        let body = self.lay_out(self.start(&l), kids, &l.base);
        let x_shut = shut.clone();
        let close_button = div()
            .id(SharedString::from(format!("{key}-x")))
            .size(px(28.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius::ROW))
            .text_color(p.ink_3)
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover).text_color(p.ink))
            .child(Icon::new(gpui_kit::assets::IconName::X).small())
            .on_click(move |_, _, cx| x_shut.now(cx));
        let head = div()
            .h(px(48.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(space::S))
            .pl(px(14.0))
            .pr(px(space::S))
            .text_size(px(13.0))
            .child(crate::thread::thread(
                format!("{key}-by"),
                crate::model::Mood::Idle,
                self.t.tint,
                14.0,
                8.0,
                None,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(self.view.title.clone()),
            )
            .child(close_button);
        let keys_shut = shut.clone();
        let card = div()
            .id(SharedString::from(format!("{key}-card")))
            .debug_selector(|| "weft-sheet".to_string())
            .occlude()
            .track_focus(&focus)
            .relative()
            .top(px(rise))
            .w(px(card_w))
            .max_h(px(tallest))
            .flex()
            .flex_col()
            .bg(p.bg)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD))
            .shadow_lg()
            .overflow_hidden()
            .text_color(p.ink)
            .text_size(px(14.0 * self.scale))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_key_down(move |e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    keys_shut.now(cx);
                }
            })
            .child(head)
            .child(
                div()
                    .id(SharedString::from(format!("{key}-body")))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(space::XL))
                    .pt(px(space::XS))
                    .pb(px(space::XL))
                    .flex()
                    .flex_col()
                    .gap(px(space::M))
                    .child(
                        div()
                            .text_size(px(20.0 * self.scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.clone()),
                    )
                    .child(body),
            );
        let mut scrim = p.bg;
        scrim.a = 0.7;
        let out_shut = shut;
        let overlay = div()
            .id(SharedString::from(format!("{key}-scrim")))
            .w(vp.width)
            .h(vp.height)
            .occlude()
            .opacity(k)
            .flex()
            .items_center()
            .justify_center()
            .bg(scrim)
            .text_size(px(size::BODY))
            .on_mouse_down(MouseButton::Left, move |_, _, cx| out_shut.now(cx))
            .child(card);
        let at_window = anchored()
            .position_mode(AnchoredPositionMode::Window)
            .position(point(px(0.0), px(0.0)))
            .child(overlay);
        div()
            .absolute()
            .size_0()
            .child(deferred(at_window).with_priority(2))
            .into_any_element()
    }
}
