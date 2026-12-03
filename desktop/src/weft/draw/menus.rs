//! A node's menu (docs/weft-spec.md, "Menus and sheets"), drawn as loom's own menus
//! are (app.rs, `ctx_menu`): one in a button opens under it from its press; one with
//! `context` opens from a right click, its items first in the message's menu where the
//! view has one, or at the pointer where it hasn't. A submenu opens beside its item, and
//! an item with `confirm` asks first in the menu itself.

use super::super::{Entry, Menu, MenuItem};
use super::*;
use crate::tokens::{layout, radius, size, space};

/// What closes the menu a menu's rows are in.
pub type Done = Rc<dyn Fn(&mut Window, &mut App)>;

/// Where each node with a menu was drawn last, by its id.
type Spots = Rc<RefCell<HashMap<String, Rc<Cell<Bounds<Pixels>>>>>>;

/// What's open of a view's menus, kept in its `Ui` and copied into each drawing.
#[derive(Clone, Default)]
pub(super) struct State {
    pub open: Option<Open>,
    /// Where each node with a menu was drawn last, which its menu opens against.
    pub at: Spots,
    /// Whether a right click on the view opens the message's menu (`on_right`).
    pub has_right: bool,
}

/// The menu open: its node, where a right click opened it (none for under the node),
/// the item whose submenu shows, and the item asking first, as its place and its place
/// in its submenu.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Open {
    pub node: String,
    pub at: Option<Point<Pixels>>,
    pub sub: Option<usize>,
    pub asking: Option<(usize, Option<usize>)>,
}

/// A node's context menu as the message's menu shows it first (app.rs, `ctx_menu`).
#[derive(Clone)]
pub struct Context {
    /// The view it's in, by its id.
    pub view: String,
    ui: Entity<Ui>,
    on_act: OnAct,
    node: String,
    menu: Arc<Menu>,
}

thread_local! {
    /// The context menu a right click on a node just asked for, and when, until the
    /// message's menu takes it.
    static ASKED: RefCell<Option<(Instant, Context)>> = const { RefCell::new(None) };
    /// Where the submenu open was drawn last, which a press outside the menu leaves be.
    static SUB_AT: Cell<Option<Bounds<Pixels>>> = const { Cell::new(None) };
}

/// How long a right click's context menu waits for the message's menu to take it.
const ASKED_FOR: Duration = Duration::from_millis(500);

/// The context menu of the node a right click was just on, for the message's menu that
/// click opens: its items go first.
pub fn take_context() -> Option<Context> {
    ASKED
        .with(|a| a.borrow_mut().take())
        .filter(|(at, _)| at.elapsed() < ASKED_FOR)
        .map(|(_, c)| c)
}

/// Whether `at` is on the submenu open, so a press there doesn't close its menu.
pub fn in_submenu(at: Point<Pixels>) -> bool {
    SUB_AT.with(|s| s.get().is_some_and(|b| b.contains(&at)))
}

impl Context {
    /// Its rows, for the message's menu: `done` closes that menu.
    pub fn rows(&self, p: Palette, done: Done, cx: &App) -> Vec<AnyElement> {
        let open = self
            .ui
            .read(cx)
            .menus
            .open
            .clone()
            .filter(|o| o.node == self.node);
        let m = Rows {
            ui: self.ui.clone(),
            on_act: self.on_act.clone(),
            node: self.node.clone(),
            p,
            key: format!("ctx-weft-{}-{}", self.view, self.node),
            done,
            open,
        };
        m.rows(&self.menu.items)
    }
}

/// What a menu's rows need: where they send what's pressed, the node it's the menu of,
/// the palette, and what closes it.
struct Rows {
    ui: Entity<Ui>,
    on_act: OnAct,
    node: String,
    p: Palette,
    key: String,
    done: Done,
    open: Option<Open>,
}

/// A menu's panel, as loom's menus have it.
fn panel(p: Palette) -> Div {
    div()
        .occlude()
        .w(px(layout::MENU))
        .p(px(space::XS))
        .flex()
        .flex_col()
        .bg(p.raised)
        .border_1()
        .border_color(p.line_strong)
        .rounded(px(radius::CARD))
        .shadow_lg()
        .text_size(px(size::SMALL))
        .text_color(p.ink)
}

fn line(p: Palette) -> Div {
    div().my(px(space::XS)).h(px(1.0)).bg(p.line)
}

/// What pressing `e` in the menu of node `node` does: its action or its handler, as the
/// node's own press would, or its sheet opens.
fn run(ui: &Entity<Ui>, on_act: &OnAct, node: &str, e: &Entry, cx: &mut App) {
    match &e.press {
        Some(Press::Action { action, value, .. }) => {
            on_act(Act::action(action, value.clone(), node), cx)
        }
        Some(Press::Handler(h)) => on_act(Act::event(node, h, Value::Null), cx),
        Some(Press::Sheet(name)) => super::sheet::open(ui, name, cx),
        _ => {}
    }
}

/// Sets what's open of node `node`'s menu.
fn set(ui: &Entity<Ui>, f: impl FnOnce(&mut Option<Open>), cx: &mut App) {
    ui.update(cx, |u, cx| {
        let was = u.menus.open.clone();
        f(&mut u.menus.open);
        if u.menus.open != was {
            cx.notify();
        }
    });
}

impl Rows {
    /// The rows of `items`, or, while one asks first, its question.
    fn rows(&self, items: &[MenuItem]) -> Vec<AnyElement> {
        // The submenu, if one shows, measures itself again as it's drawn.
        SUB_AT.with(|s| s.set(None));
        if let Some((top, sub)) = self.open.as_ref().and_then(|o| o.asking) {
            let e = match (items.get(top), sub) {
                (Some(MenuItem::Item(e)), None) => Some(e.clone()),
                (Some(MenuItem::Item(e)), Some(s)) => match e.items.get(s) {
                    Some(MenuItem::Item(x)) => Some(x.clone()),
                    _ => None,
                },
                _ => None,
            };
            if let Some(e) = e {
                return vec![self.asking(&e)];
            }
        }
        items
            .iter()
            .enumerate()
            .map(|(i, it)| match it {
                MenuItem::Line => line(self.p).into_any_element(),
                MenuItem::Item(e) => self.row(e, i, None),
            })
            .collect()
    }

    /// Item `e`, at `top` in the menu, or at `sub` in that item's submenu.
    fn row(&self, e: &Arc<Entry>, top: usize, sub: Option<usize>) -> AnyElement {
        let p = self.p;
        let ink = if e.danger { p.bad } else { p.ink };
        let lit = sub.is_none() && self.open.as_ref().and_then(|o| o.sub) == Some(top);
        let has_sub = !e.items.is_empty() && sub.is_none();
        let icon = match &e.icon {
            Some(ops) => icon_mark(ops.clone(), 14.0, if e.danger { p.bad } else { p.ink_2 }, p),
            None => div().size(px(14.0)).flex_none(),
        };
        let id = format!("{}-{}-{}", self.key, top, sub.map_or(-1, |s| s as i64));
        let mut row = div()
            .id(SharedString::from(id))
            .relative()
            .flex()
            .items_center()
            .gap(px(space::M))
            .px(px(space::M))
            .py(px(space::S))
            .rounded(px(radius::ROW))
            .text_size(px(size::SMALL))
            .text_color(ink)
            .when(lit, |d| d.bg(p.hover))
            .child(icon)
            .child(div().flex_1().min_w_0().truncate().child(e.label.clone()))
            .when_some(e.keys.clone(), |d, k| {
                d.child(
                    div()
                        .text_size(px(size::CAPTION))
                        .text_color(p.ink_3)
                        .child(k),
                )
            })
            .when(e.checked == Some(true), |d| {
                d.child(
                    div()
                        .text_color(p.ink_2)
                        .child(Icon::new(gpui_kit::assets::IconName::Check).small()),
                )
            })
            .when(has_sub, |d| {
                d.child(
                    div()
                        .text_color(p.ink_3)
                        .child(Icon::new(gpui_kit::assets::IconName::ChevronRight).small()),
                )
            });
        if e.disabled {
            return row.opacity(0.45).into_any_element();
        }
        row = row.cursor_pointer().hover(move |s| s.bg(p.hover));
        // Over a top item, its submenu shows, or another's goes.
        if sub.is_none() {
            let ui = self.ui.clone();
            let opens = has_sub.then_some(top);
            row = row.on_mouse_move(move |_, _, cx| {
                set(
                    &ui,
                    |o| {
                        if let Some(o) = o.as_mut() {
                            o.sub = opens;
                        }
                    },
                    cx,
                )
            });
        }
        let (ui, on_act, node, done, entry) = (
            self.ui.clone(),
            self.on_act.clone(),
            self.node.clone(),
            self.done.clone(),
            e.clone(),
        );
        row = row.on_click(move |_, window, cx| {
            if !entry.items.is_empty() {
                return;
            }
            if entry.confirm.is_some() {
                set(
                    &ui,
                    |o| {
                        if let Some(o) = o.as_mut() {
                            o.asking = Some((top, sub));
                        }
                    },
                    cx,
                );
                return;
            }
            done(window, cx);
            run(&ui, &on_act, &node, &entry, cx);
        });
        if lit {
            // Beside its item, at the menu's edge, kept in the window.
            let mut list = panel(p).relative().child(
                canvas(
                    move |b, _, _| SUB_AT.with(|s| s.set(Some(b))),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
            for (i, it) in e.items.iter().enumerate() {
                list = list.child(match it {
                    MenuItem::Line => line(p).into_any_element(),
                    MenuItem::Item(x) => self.row(x, top, Some(i)),
                });
            }
            let inner = layout::MENU - 2.0 * space::XS - 2.0;
            row = row.child(
                deferred(
                    anchored()
                        .position_mode(AnchoredPositionMode::Local)
                        .position(point(px(inner + space::XS + 1.0), px(-(space::XS + 1.0))))
                        .snap_to_window_with_margin(px(space::S))
                        .child(list),
                )
                .with_priority(3),
            );
        }
        row.into_any_element()
    }

    /// Item `e` asking first, in the menu's place: its words, then Cancel and a button
    /// named as the item is, which does what it does.
    fn asking(&self, e: &Arc<Entry>) -> AnyElement {
        let p = self.p;
        let words = e.confirm.clone().unwrap_or_default();
        let (ui, on_act, node, done, entry) = (
            self.ui.clone(),
            self.on_act.clone(),
            self.node.clone(),
            self.done.clone(),
            e.clone(),
        );
        let cancel_ui = self.ui.clone();
        let button = |id: String, label: String, fill: Hsla, ink: Hsla, line: Option<Hsla>| {
            div()
                .id(SharedString::from(id))
                .h(px(28.0))
                .px(px(space::M))
                .flex()
                .items_center()
                .rounded(px(radius::BUTTON))
                .bg(fill)
                .text_color(ink)
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .when_some(line, |d, c| d.border_1().border_color(c))
                .child(label)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(space::S))
            .p(px(space::S))
            .text_size(px(size::SMALL))
            .child(div().text_color(p.ink).child(words))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(space::S))
                    .child(
                        button(
                            format!("{}-no", self.key),
                            "Cancel".into(),
                            p.bg,
                            p.ink,
                            Some(p.line_strong),
                        )
                        .on_click(move |_, _, cx| {
                            set(
                                &cancel_ui,
                                |o| {
                                    if let Some(o) = o.as_mut() {
                                        o.asking = None;
                                    }
                                },
                                cx,
                            )
                        }),
                    )
                    .child(
                        button(
                            format!("{}-yes", self.key),
                            e.label.clone(),
                            if e.danger { p.bad } else { p.button },
                            if e.danger { white() } else { p.button_ink },
                            None,
                        )
                        .on_click(move |_, window, cx| {
                            done(window, cx);
                            run(&ui, &on_act, &node, &entry, cx);
                        }),
                    ),
            )
            .into_any_element()
    }
}

impl Draw {
    /// `d`, the node `n` with menu `m`: a press on it opens the menu under it, or a right
    /// click opens it with `context`; and the menu, while it's open.
    pub(super) fn menu_on(&self, d: Div, n: &Node, m: &Arc<Menu>) -> Div {
        // A locked node's menu doesn't open, as its press doesn't go.
        if n.disabled {
            return d;
        }
        let spot = self
            .menus
            .at
            .borrow_mut()
            .entry(n.id.clone())
            .or_default()
            .clone();
        let measured = spot.clone();
        let d = d.child(
            canvas(move |b, _, _| measured.set(b), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        );
        let (ui, id) = (self.ui.clone(), n.id.clone());
        let d = if m.context {
            let (on_act, menu, view, has_right) = (
                self.on_act.clone(),
                m.clone(),
                self.view.id.clone(),
                self.menus.has_right,
            );
            d.on_mouse_down(MouseButton::Right, move |e: &MouseDownEvent, _, cx| {
                if has_right {
                    // The view's own right click opens the message's menu, these first:
                    // the innermost node's, which hears the click before those around it.
                    let fresh = ASKED.with(|a| {
                        a.borrow()
                            .as_ref()
                            .is_some_and(|(at, _)| at.elapsed() < Duration::from_millis(100))
                    });
                    if fresh {
                        return;
                    }
                    let asked = Context {
                        view: view.clone(),
                        ui: ui.clone(),
                        on_act: on_act.clone(),
                        node: id.clone(),
                        menu: menu.clone(),
                    };
                    ASKED.with(|a| *a.borrow_mut() = Some((Instant::now(), asked)));
                    let id = id.clone();
                    // Open, for its submenus and its asking first, though drawn there.
                    set(
                        &ui,
                        move |o| {
                            *o = Some(Open {
                                node: id,
                                at: None,
                                sub: None,
                                asking: None,
                            })
                        },
                        cx,
                    );
                } else {
                    cx.stop_propagation();
                    let at = e.position;
                    let id = id.clone();
                    set(
                        &ui,
                        move |o| {
                            *o = Some(Open {
                                node: id,
                                at: Some(at),
                                sub: None,
                                asking: None,
                            })
                        },
                        cx,
                    );
                }
            })
        } else {
            d.cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    let id = id.clone();
                    set(
                        &ui,
                        move |o| {
                            *o = match o.take() {
                                Some(was) if was.node == id && was.at.is_none() => None,
                                _ => Some(Open {
                                    node: id,
                                    at: None,
                                    sub: None,
                                    asking: None,
                                }),
                            }
                        },
                        cx,
                    );
                })
        };
        let Some(open) = self.menus.open.clone().filter(|o| o.node == n.id) else {
            return d;
        };
        // A context menu opened here, from a view with no message's menu, waits for it.
        if m.context && self.menus.has_right {
            return d;
        }
        let close_ui = self.ui.clone();
        let rows = Rows {
            ui: self.ui.clone(),
            on_act: self.on_act.clone(),
            node: n.id.clone(),
            p: self.t.p,
            key: format!("weft-menu-{}-{}", self.key, n.id),
            done: Rc::new(move |_, cx| set(&close_ui, |o| *o = None, cx)),
            open: Some(open.clone()),
        };
        let field = spot.get();
        let (out_ui, out_id) = (self.ui.clone(), n.id.clone());
        let mut list = panel(self.t.p)
            .id(SharedString::from(format!(
                "weft-menu-{}-{}",
                self.key, n.id
            )))
            .on_mouse_down_out(move |e: &MouseDownEvent, _, cx| {
                // On its own node, the node's press closes it.
                if field.contains(&e.position) || in_submenu(e.position) {
                    return;
                }
                let id = out_id.clone();
                set(
                    &out_ui,
                    move |o| {
                        if o.as_ref().is_some_and(|o| o.node == id) {
                            *o = None;
                        }
                    },
                    cx,
                );
            });
        for r in rows.rows(&m.items) {
            list = list.child(r);
        }
        let menu = match open.at {
            Some(at) => anchored()
                .position_mode(AnchoredPositionMode::Window)
                .position(at)
                .snap_to_window_with_margin(px(space::S))
                .child(list),
            // Under the node, its right edges lined up with the node's, as a button at a
            // row's end has it; over it where it doesn't fit under.
            None => anchored()
                .position_mode(AnchoredPositionMode::Window)
                .position(point(field.right(), field.bottom() + px(space::XS)))
                .anchor(Anchor::TopRight)
                .snap_to_window_with_margin(px(space::S))
                .child(list),
        };
        d.child(deferred(menu).with_priority(2))
    }
}
