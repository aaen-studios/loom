//! Dragging in a view (docs/weft-ir.md, "Dragging"): a sortable box's children dragged
//! into a new order, and a node with `drag` onto a box that takes its group. The app does
//! the drag at the display's rate: a press that moves a few pixels lifts the node, drawn
//! over the view at the pointer with a shadow; in a sortable the others ease aside to open
//! its gap, and dragged elsewhere it stays where it was, faded, lighting the box of its
//! group it's over. Only the let-go goes to the instance, which decides what comes of it.

use super::super::{DropTo, SortTo, EASE_OUT};
use super::*;

/// How far a press moves before it lifts what it pressed.
const LIFT_PX: f32 = 4.0;
/// How long the new order, or a dropped node's fade, shows when no tree comes.
const HOLD: Duration = Duration::from_secs(3);
/// How long the others take to ease aside, the lifted one to ease into its gap, and to
/// ease back where it was.
const GAP_MS: f32 = 200.0;
const SETTLE_MS: f32 = 150.0;
const BACK_MS: f32 = 200.0;

/// What a press on a node that drags would lift.
#[derive(Clone, Debug)]
pub(super) enum Grab {
    /// A sortable box's child: the box, where its order goes, the ids of its children it
    /// shows and of all of them, in order, and whether it lays them out across or both
    /// ways.
    Sort {
        boxed: String,
        to: SortTo,
        kids: Vec<String>,
        all: Vec<String>,
        across: bool,
        grid: bool,
    },
    /// A node with `drag`, of its group.
    Drag { group: String },
}

/// The drag going on.
pub(super) struct Lifted {
    node: String,
    grab: Grab,
    from: usize,
    to: usize,
    /// Where each of the sortable's children was when it lifted.
    rects: Vec<Bounds<Pixels>>,
    bounds: Bounds<Pixels>,
    /// Where on it the pointer took it, and where the pointer is now.
    offset: Point<Pixels>,
    at: Point<Pixels>,
    /// The box of its group it's over.
    lit: Option<String>,
}

/// The lifted one after it's let go: easing into its gap, back where it was, or fading
/// where it was dropped.
struct Settle {
    node: String,
    from: Point<Pixels>,
    to: Point<Pixels>,
    size: Size<Pixels>,
    fade: bool,
    start: Instant,
    ms: f32,
}

/// A sortable's child easing aside, or back.
struct Shift {
    from: Point<Pixels>,
    to: Point<Pixels>,
    start: Instant,
}

impl Shift {
    fn at(&self, now: Instant, still: bool) -> (Point<Pixels>, bool) {
        let raw = if still {
            1.0
        } else {
            since_ms(self.start, now) / GAP_MS
        };
        if raw >= 1.0 {
            return (self.to, false);
        }
        let k = eased(EASE_OUT, raw.max(0.0));
        let p = point(
            px(lerp(self.from.x.f(), self.to.x.f(), k)),
            px(lerp(self.from.y.f(), self.to.y.f(), k)),
        );
        (p, true)
    }
}

/// Where each node a drag needs is on the screen, by node, which its nodes note as
/// they're drawn.
pub(super) type Spots = HashMap<String, Rc<Cell<Bounds<Pixels>>>>;

/// A view's drags, in its `Ui`.
#[derive(Default)]
pub(super) struct State {
    /// A press on something that drags, before it's moved far enough to lift it.
    press: Option<(Grab, String, Point<Pixels>)>,
    lifted: Option<Lifted>,
    settle: Option<Settle>,
    /// Where each node that drags, each sortable's child and each box that takes a group
    /// is on the screen, as drawn last.
    spots: Spots,
    /// The boxes that take a group, by id, as drawn last: the group, and where what's
    /// dropped on it goes.
    takes: HashMap<String, String>,
    drop_to: HashMap<String, DropTo>,
    shifts: HashMap<String, Shift>,
    /// A sortable's new order, shown until a tree comes or HOLD passes: its id, its
    /// children's ids, since when, and the tree's turn then.
    order: Option<(String, Vec<String>, Instant, u64)>,
    /// A node dropped, faded where it was until a tree comes or HOLD passes.
    faded: Option<(String, Instant, u64)>,
    /// What each node that drags takes from the boxes around it, as drawn last.
    looks: HashMap<String, (Hsla, f32)>,
    /// Where the view's top left is, as drawn last.
    origin: Rc<Cell<Option<Point<Pixels>>>>,
}

impl State {
    /// Whether a press or a drag is held, so the window's moves come here.
    fn holding(&self) -> bool {
        self.press.is_some() || self.lifted.is_some()
    }
}

/// What lifts in `tree`, by node: each sortable's children, and each node with `drag`.
pub(super) fn grabs(tree: &Node) -> HashMap<String, Grab> {
    let mut out = HashMap::new();
    each(tree, &mut |n| {
        if let Some(group) = &n.drag {
            out.entry(n.id.clone()).or_insert(Grab::Drag {
                group: group.clone(),
            });
        }
        if let Some(to) = &n.sort {
            let grid = n.s.display.as_deref() == Some("grid") || n.s.wrap == Some(true);
            let across = !grid && matches!(n.s.dir.as_deref(), Some("row") | Some("row-rev"));
            let all: Vec<String> = n.c.iter().map(|k| k.id.clone()).collect();
            let shown: Vec<&Node> =
                n.c.iter()
                    .filter(|k| k.s.display.as_deref() != Some("none"))
                    .collect();
            let kids: Vec<String> = shown.iter().map(|k| k.id.clone()).collect();
            for k in shown {
                out.insert(
                    k.id.clone(),
                    Grab::Sort {
                        boxed: n.id.clone(),
                        to: to.clone(),
                        kids: kids.clone(),
                        all: all.clone(),
                        across,
                        grid,
                    },
                );
            }
        }
    });
    out
}

/// What a view's drags need of the tree drawn now: what lifts in it, the boxes that
/// take a group, and a place noted for each, by node, which its nodes measure.
pub(super) fn ready(
    ui: &Entity<Ui>,
    tree: &Node,
    cx: &mut App,
) -> (HashMap<String, Grab>, Rc<Spots>) {
    let found = grabs(tree);
    let mut takes = Vec::new();
    each(tree, &mut |n| {
        if let Some(t) = &n.takes {
            takes.push((n.id.clone(), t.clone()));
        }
    });
    if found.is_empty() && takes.is_empty() {
        return (found, Rc::default());
    }
    let spots = ui.update(cx, |u, _| {
        let s = &mut u.drags;
        s.takes.clear();
        s.drop_to.clear();
        for (id, t) in &takes {
            s.takes.insert(id.clone(), t.group.clone());
            s.drop_to.insert(id.clone(), t.to.clone());
        }
        s.spots
            .retain(|id, _| found.contains_key(id) || takes.iter().any(|(t, _)| t == id));
        for id in found.keys().chain(takes.iter().map(|(id, _)| id)) {
            s.spots.entry(id.clone()).or_default();
        }
        s.spots.clone()
    });
    (found, Rc::new(spots))
}

/// `node`'s place on the screen, as drawn last.
fn spot(s: &State, node: &str) -> Option<Bounds<Pixels>> {
    s.spots
        .get(node)
        .map(|c| c.get())
        .filter(|b| b.size.width.f() > 0.0)
}

/// The pointer moved, held, to `at`: past LIFT_PX it lifts what was pressed, and once
/// it's lifted, it follows, opening its gap or lighting the box it's over. True when
/// what's drawn changed.
fn moved(s: &mut State, at: Point<Pixels>, now: Instant, still: bool) -> bool {
    if s.lifted.is_none() {
        let Some((grab, node, from)) = s.press.clone() else {
            return false;
        };
        let d = at - from;
        if (d.x.f() * d.x.f() + d.y.f() * d.y.f()).sqrt() < LIFT_PX {
            return false;
        }
        s.press = None;
        let Some(bounds) = spot(s, &node) else {
            return false;
        };
        let (from_i, rects) = match &grab {
            Grab::Sort { kids, .. } => {
                let rects: Vec<Bounds<Pixels>> = kids
                    .iter()
                    .map(|k| spot(s, k).unwrap_or_default())
                    .collect();
                (kids.iter().position(|k| *k == node).unwrap_or(0), rects)
            }
            Grab::Drag { .. } => (0, Vec::new()),
        };
        s.settle = None;
        s.lifted = Some(Lifted {
            node,
            grab,
            from: from_i,
            to: from_i,
            rects,
            bounds,
            offset: from - bounds.origin,
            at,
            lit: None,
        });
    }
    // The innermost box of its group under the pointer, not inside what's dragged.
    let lit = match s.lifted.as_ref().map(|l| (&l.grab, l.bounds)) {
        Some((Grab::Drag { group }, inside)) => s
            .takes
            .iter()
            .filter(|(_, g)| *g == group)
            .filter_map(|(id, _)| Some((id, spot(s, id)?)))
            .filter(|(_, b)| {
                b.contains(&at)
                    && !(inside.contains(&b.origin) && inside.contains(&b.bottom_right()))
            })
            .min_by(|a, b| {
                let area = |b: &Bounds<Pixels>| b.size.width.f() * b.size.height.f();
                area(&a.1).total_cmp(&area(&b.1))
            })
            .map(|(id, _)| id.clone()),
        _ => None,
    };
    let Some(l) = s.lifted.as_mut() else {
        return false;
    };
    l.at = at;
    l.lit = lit;
    match &l.grab {
        Grab::Sort {
            kids, across, grid, ..
        } => {
            let to = place(&l.rects, l.from, at, *across, *grid);
            if to != l.to {
                l.to = to;
                let targets = shifted(&l.rects, l.from, to, *across, *grid);
                for (k, id) in kids.iter().enumerate() {
                    if k == l.from {
                        continue;
                    }
                    let shown = s
                        .shifts
                        .get(id)
                        .map(|sh| sh.at(now, still).0)
                        .unwrap_or_default();
                    s.shifts.insert(
                        id.clone(),
                        Shift {
                            from: shown,
                            to: targets[k],
                            start: now,
                        },
                    );
                }
            }
        }
        Grab::Drag { .. } => {}
    }
    true
}

/// The place among `rects` the pointer at `at` would land the one from `from`: the
/// count of the others whose middle it has passed, along the box's direction, or the
/// nearest middle in a box that lays them out both ways.
fn place(
    rects: &[Bounds<Pixels>],
    from: usize,
    at: Point<Pixels>,
    across: bool,
    grid: bool,
) -> usize {
    if grid {
        return rects
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let d = |r: &Bounds<Pixels>| {
                    let c = r.center();
                    (c.x - at.x).f().powi(2) + (c.y - at.y).f().powi(2)
                };
                d(a).total_cmp(&d(b))
            })
            .map_or(from, |(k, _)| k);
    }
    let p = if across { at.x } else { at.y };
    rects
        .iter()
        .enumerate()
        .filter(|(k, r)| {
            let c = r.center();
            *k != from && (if across { c.x } else { c.y }) < p
        })
        .count()
}

/// How far each of `rects` is moved with the one from `from` held at `to`: those between
/// by its size and the gap after it, or in a box laid out both ways, to the place of the
/// one next to it.
fn shifted(
    rects: &[Bounds<Pixels>],
    from: usize,
    to: usize,
    across: bool,
    grid: bool,
) -> Vec<Point<Pixels>> {
    let n = rects.len();
    let mut out = vec![Point::default(); n];
    if n == 0 || from >= n {
        return out;
    }
    let along = |b: &Bounds<Pixels>| if across { b.origin.x } else { b.origin.y };
    let end = |b: &Bounds<Pixels>| if across { b.right() } else { b.bottom() };
    let gap = if from + 1 < n {
        along(&rects[from + 1]) - end(&rects[from])
    } else if from > 0 {
        along(&rects[from]) - end(&rects[from - 1])
    } else {
        px(0.0)
    };
    let size = if across {
        rects[from].size.width
    } else {
        rects[from].size.height
    } + gap.max(px(0.0));
    for (k, o) in out.iter_mut().enumerate() {
        if k == from {
            continue;
        }
        let by = if from < to && k > from && k <= to {
            -1.0
        } else if from > to && k >= to && k < from {
            1.0
        } else {
            continue;
        };
        if grid {
            let next = (k as isize + by as isize).clamp(0, n as isize - 1) as usize;
            *o = rects[next].origin - rects[k].origin;
        } else if across {
            *o = point(size * by, px(0.0));
        } else {
            *o = point(px(0.0), size * by);
        }
    }
    out
}

/// Where the gap is, in the window: where the lifted one eases to when it's let go.
fn slot(l: &Lifted) -> Point<Pixels> {
    let Grab::Sort { across, grid, .. } = &l.grab else {
        return l.bounds.origin;
    };
    if *grid || l.to == l.from || l.rects.is_empty() {
        return l.rects.get(l.to).map_or(l.bounds.origin, |r| r.origin);
    }
    let q = l.rects[l.from];
    let r = l.rects[l.to];
    let off = if l.from < l.to {
        if *across {
            r.right() - q.right()
        } else {
            r.bottom() - q.bottom()
        }
    } else if *across {
        r.origin.x - q.origin.x
    } else {
        r.origin.y - q.origin.y
    };
    if *across {
        point(q.origin.x + off, q.origin.y)
    } else {
        point(q.origin.x, q.origin.y + off)
    }
}

/// The drag let go: what it sends, if anything. The new order shows until a tree comes,
/// a dropped node stays faded, and the lifted one eases to where it goes.
fn let_go(s: &mut State, now: Instant, turn: u64) -> Option<Act> {
    s.press = None;
    let l = s.lifted.take()?;
    let ghost = l.at - l.offset;
    let size = l.bounds.size;
    match &l.grab {
        Grab::Sort {
            boxed,
            to,
            kids,
            all,
            ..
        } => {
            let target = slot(&l);
            s.shifts.clear();
            s.settle = Some(Settle {
                node: l.node.clone(),
                from: ghost,
                to: target,
                size,
                fade: false,
                start: now,
                ms: SETTLE_MS,
            });
            if l.to == l.from {
                return None;
            }
            // Its places among all the box's children, the hidden too, as the instance
            // counts them: from its own, to the one it was let go at.
            let at = |k: usize| kids.get(k).and_then(|id| all.iter().position(|a| a == id));
            let (Some(from), Some(to_at)) = (at(l.from), at(l.to)) else {
                return None;
            };
            let mut order = all.clone();
            let moved = order.remove(from);
            order.insert(to_at.min(order.len()), moved);
            s.order = Some((boxed.clone(), order, now, turn));
            let value = json!({"from": from, "to": to_at});
            Some(match to {
                SortTo::Handler(h) => Act::event(boxed, h, value),
                SortTo::Rows => Act::action("rows", value, boxed),
            })
        }
        Grab::Drag { .. } => {
            let Some(onto) = l.lit.clone() else {
                s.settle = Some(Settle {
                    node: l.node.clone(),
                    from: ghost,
                    to: l.bounds.origin,
                    size,
                    fade: false,
                    start: now,
                    ms: BACK_MS,
                });
                return None;
            };
            s.settle = Some(Settle {
                node: l.node.clone(),
                from: ghost,
                to: ghost,
                size,
                fade: true,
                start: now,
                ms: SETTLE_MS,
            });
            s.faded = Some((l.node.clone(), now, turn));
            let value = json!({"drag": l.node});
            // As the box says: its handler hears it, or its action goes.
            match s.drop_to.get(&onto) {
                Some(DropTo::Handler(h)) => Some(Act::event(&onto, h, value)),
                Some(DropTo::Action(a)) => Some(Act::action(a, value, &onto)),
                None => None,
            }
        }
    }
}

/// The drag put back, as Escape or a pointer the system took away does.
fn cancel(s: &mut State, now: Instant, still: bool) {
    s.press = None;
    let Some(l) = s.lifted.take() else {
        return;
    };
    for sh in s.shifts.values_mut() {
        let (shown, _) = sh.at(now, still);
        *sh = Shift {
            from: shown,
            to: Point::default(),
            start: now,
        };
    }
    s.settle = Some(Settle {
        node: l.node,
        from: l.at - l.offset,
        to: l.bounds.origin,
        size: l.bounds.size,
        fade: false,
        start: now,
        ms: BACK_MS,
    });
}

impl Draw {
    /// How dragging changes how `n` looks now: the lifted one gone from its place in a
    /// sortable and faded in it otherwise, the others easing aside, a dropped one faded
    /// until the view comes back, and a box of its group lit while it's over it.
    pub(super) fn drag_look(&self, n: &Node, base: &mut Style, ctx: &Ctx, cx: &mut App) {
        if self.grabs.is_empty() && n.takes.is_none() {
            return;
        }
        let now = Instant::now();
        let still = cx.reduce_motion();
        let turn = self.turn;
        let tint = self.t.tint;
        let scale = self.scale;
        let (opacity, shift, lit, moving) = self.ui.update(cx, |u, _| {
            let s = &mut u.drags;
            if self.grabs.contains_key(&n.id) {
                s.looks.insert(n.id.clone(), (ctx.fg, ctx.size));
            }
            if s.faded
                .as_ref()
                .is_some_and(|(_, at, t)| *t != turn || now.saturating_duration_since(*at) >= HOLD)
            {
                s.faded = None;
            }
            let mut opacity = 1.0;
            let mut moving = false;
            let lifted = s.lifted.as_ref().filter(|l| l.node == n.id);
            if let Some(l) = lifted {
                opacity = if matches!(l.grab, Grab::Sort { .. }) {
                    0.0
                } else {
                    0.35
                };
            }
            if let Some(st) = s.settle.as_ref().filter(|st| st.node == n.id) {
                if since_ms(st.start, now) < st.ms && !still {
                    moving = true;
                    opacity = if st.fade || s.faded.is_some() {
                        0.35
                    } else {
                        0.0
                    };
                }
            }
            if s.faded.as_ref().is_some_and(|(id, _, _)| *id == n.id) {
                opacity = 0.35;
            }
            let mut shift = Point::default();
            if let Some(sh) = s.shifts.get(&n.id) {
                let (p, going) = sh.at(now, still);
                shift = p;
                moving |= going;
            }
            let lit = s.lifted.as_ref().and_then(|l| l.lit.as_ref()) == Some(&n.id);
            (opacity, shift, lit, moving)
        });
        if moving {
            self.moving.set(true);
        }
        if opacity < 1.0 {
            base.opacity = Some(base.opacity.unwrap_or(1.0) * opacity);
        }
        if shift != Point::default() {
            let mut tf = base.tf.unwrap_or_default();
            tf.tx[0] += shift.x.f() / scale;
            tf.ty[0] += shift.y.f() / scale;
            base.tf = Some(tf);
        }
        if lit {
            // Lit in the agent's colour, as a box under a file is.
            let under = match &base.bg {
                Some(Paint::Color(c)) => self.t.color(c, ctx.fg),
                _ => transparent_black(),
            };
            base.bg = Some(Paint::Color(solid(blend(under, tint, 0.09), 0.0)));
            // The ring goes inside: what's in the box stays where it was.
            let was = base.bw.unwrap_or_default();
            let mut p = base.p.unwrap_or_default();
            for (q, w) in p.iter_mut().zip(was) {
                *q = (*q + w - 2.0).max(0.0);
            }
            base.p = Some(p);
            base.bw = Some([2.0; 4]);
            base.bc = Some(solid(tint, 0.0));
        }
    }

    /// `n`'s children in the order a let-go left them, while that shows.
    pub(super) fn drag_order(&self, n: &Node, cx: &mut App) -> Option<Vec<Node>> {
        n.sort.as_ref()?;
        let turn = self.turn;
        let ids = self.ui.update(cx, |u, _| {
            let s = &mut u.drags;
            if s.order.as_ref().is_some_and(|(_, _, at, t)| {
                *t != turn || Instant::now().saturating_duration_since(*at) >= HOLD
            }) {
                s.order = None;
            }
            s.order
                .as_ref()
                .filter(|(id, ..)| *id == n.id)
                .map(|(_, ids, ..)| ids.clone())
        })?;
        if ids.len() != n.c.len() {
            return None;
        }
        ids.iter()
            .map(|id| n.c.iter().find(|k| k.id == *id).cloned())
            .collect()
    }

    /// What measures a node that drags, a sortable's child or a box that takes a group,
    /// for where the pointer is over them.
    pub(super) fn drag_spot(&self, n: &Node) -> Option<AnyElement> {
        let cell = self.spots.get(&n.id)?.clone();
        Some(
            canvas(move |b, _, _| cell.set(b), |_, _, _, _| {})
                .absolute()
                .inset_0()
                .into_any_element(),
        )
    }

    /// A press on a node that drags notes where, for a move to lift it.
    pub(super) fn grabbing(&self, s: Stateful<Div>, n: &Node) -> Stateful<Div> {
        let Some(grab) = self.grabs.get(&n.id).cloned() else {
            return s;
        };
        if n.disabled {
            return s;
        }
        let (ui, id) = (self.ui.clone(), n.id.clone());
        s.cursor(CursorStyle::OpenHand)
            .on_mouse_down(MouseButton::Left, move |e, _, cx| {
                // The innermost that drags takes it.
                cx.stop_propagation();
                ui.update(cx, |u, cx| {
                    // A sortable whose new order shows before its tree comes waits for it:
                    // its places now aren't the instance's.
                    let waits = matches!(&grab, Grab::Sort { boxed, .. }
                        if u.drags.order.as_ref().is_some_and(|(b, ..)| b == boxed));
                    if u.drags.lifted.is_none() && !waits {
                        u.drags.press = Some((grab.clone(), id.clone(), e.position));
                        cx.notify();
                    }
                });
            })
    }

    /// The lifted one, drawn over the view at the pointer, a little larger with a shadow;
    /// or after it's let go, easing to where it goes.
    pub(super) fn lifted(
        &self,
        ctx: &Ctx,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let now = Instant::now();
        let still = cx.reduce_motion();
        let (node, at, size, alpha, look, origin) = self.ui.update(cx, |u, _| {
            let s = &mut u.drags;
            if s.settle
                .as_ref()
                .is_some_and(|st| still || since_ms(st.start, now) >= st.ms)
            {
                s.settle = None;
            }
            let origin = s.origin.get()?;
            let (node, at, size, alpha) = if let Some(l) = &s.lifted {
                (l.node.clone(), l.at - l.offset, l.bounds.size, 1.0)
            } else {
                let st = s.settle.as_ref()?;
                let k = eased(EASE_OUT, (since_ms(st.start, now) / st.ms).clamp(0.0, 1.0));
                let at = point(
                    px(lerp(st.from.x.f(), st.to.x.f(), k)),
                    px(lerp(st.from.y.f(), st.to.y.f(), k)),
                );
                (
                    st.node.clone(),
                    at,
                    st.size,
                    if st.fade { 1.0 - k } else { 1.0 },
                )
            };
            let look = s.looks.get(&node).copied();
            Some((node, at, size, alpha, look, origin))
        })?;
        let mut found = None;
        each(&self.view.tree, &mut |n| {
            if n.id == node {
                found = Some(n);
            }
        });
        let mut g = ghostly(found?);
        // Ids of its own, so nothing kept for the node in its place is shared.
        relabel(&mut g);
        let s = &mut g.s;
        s.w = Some(Len::Full);
        s.h = Some(Len::Full);
        s.abs = None;
        s.inset = None;
        s.m = None;
        s.opacity = Some(s.opacity.unwrap_or(1.0) * alpha);
        let mut tf = s.tf.unwrap_or_default();
        if !still {
            tf.scale = [tf.scale[0] * 1.02, tf.scale[1] * 1.02];
        }
        s.tf = Some(tf);
        let dark = self.t.p.dark;
        let shade = |y: f32, blur: f32, a: f32| super::super::Shadow {
            x: 0.0,
            y,
            blur,
            spread: 0.0,
            color: solid(
                hsla(0.0, 0.0, if dark { 0.0 } else { 0.07 }, a * alpha),
                0.0,
            ),
        };
        let mut shadows = s.shadow.clone().unwrap_or_default();
        shadows.push(shade(10.0, 24.0, if dark { 0.55 } else { 0.14 }));
        shadows.push(shade(2.0, 6.0, if dark { 0.4 } else { 0.08 }));
        s.shadow = Some(shadows);
        self.moving.set(true);
        let (fg, size_px) = look.unwrap_or((ctx.fg, ctx.size));
        let inner = Ctx {
            fg,
            size: size_px,
            ..ctx.clone()
        };
        let el = self.node(&g, &inner, window, cx);
        Some(
            div()
                .absolute()
                .left(at.x - origin.x)
                .top(at.y - origin.y)
                .w(size.width)
                .h(size.height)
                .child(el)
                .into_any_element(),
        )
    }

    /// What follows the pointer while a press on something that drags is held: its
    /// moves, its let-go anywhere in the window, and Escape; and what notes where the
    /// view is.
    pub(super) fn drag_watch(&self, cx: &mut App) -> Option<AnyElement> {
        if self.grabs.is_empty() {
            return None;
        }
        let ui = self.ui.clone();
        let origin = ui.read(cx).drags.origin.clone();
        let turn = self.turn;
        Some(
            canvas(
                move |b, _, _| origin.set(Some(b.origin)),
                move |_, _, window, cx| {
                    let (holding, lifted) = {
                        let s = &ui.read(cx).drags;
                        (s.holding(), s.lifted.is_some())
                    };
                    if !holding {
                        return;
                    }
                    if lifted {
                        window.set_window_cursor_style(CursorStyle::ClosedHand);
                    }
                    let (on_move, on_up, on_key) = (ui.clone(), ui.clone(), ui.clone());
                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let still = cx.reduce_motion();
                        if !e.dragging() {
                            // Let go outside the window.
                            let act = on_move.update(cx, |u, cx| {
                                cx.notify();
                                let_go(&mut u.drags, Instant::now(), turn)
                                    .map(|a| (a, u.act.clone()))
                            });
                            send(&on_move, act, cx);
                            return;
                        }
                        let lifted = on_move.update(cx, |u, cx| {
                            if moved(&mut u.drags, e.position, Instant::now(), still) {
                                cx.notify();
                            }
                            u.drags.lifted.is_some()
                        });
                        if lifted {
                            cx.stop_propagation();
                        }
                    });
                    window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                        if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                            return;
                        }
                        let still = cx.reduce_motion();
                        let (lifted, act) = on_up.update(cx, |u, cx| {
                            cx.notify();
                            let lifted = u.drags.lifted.is_some();
                            // Where it was let go, which the last move may not have been.
                            if lifted {
                                moved(&mut u.drags, e.position, Instant::now(), still);
                            }
                            (
                                lifted,
                                let_go(&mut u.drags, Instant::now(), turn)
                                    .map(|a| (a, u.act.clone())),
                            )
                        });
                        // A let-go isn't a click on what's under it.
                        if lifted {
                            cx.stop_propagation();
                        }
                        send(&on_up, act, cx);
                    });
                    window.on_key_event(move |e: &KeyDownEvent, phase, _, cx| {
                        if phase != DispatchPhase::Capture || e.keystroke.key != "escape" {
                            return;
                        }
                        let still = cx.reduce_motion();
                        let was = on_key.update(cx, |u, cx| {
                            let was = u.drags.lifted.is_some();
                            cancel(&mut u.drags, Instant::now(), still);
                            cx.notify();
                            was
                        });
                        if was {
                            cx.stop_propagation();
                        }
                    });
                },
            )
            .absolute()
            .inset_0()
            .into_any_element(),
        )
    }
}

/// `n` and what's in it with ids apart from the tree's.
fn relabel(n: &mut Node) {
    n.id = format!("lift-{}", n.id);
    for k in &mut n.c {
        relabel(k);
    }
}

/// What a let-go sends, and a look again once HOLD has passed, when what it showed goes.
fn send(ui: &Entity<Ui>, act: Option<(Act, Option<OnAct>)>, cx: &mut App) {
    let Some((act, Some(on_act))) = act else {
        return;
    };
    on_act(act, cx);
    let weak = ui.downgrade();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(HOLD).await;
        cx.update(|cx| {
            if let Some(ui) = weak.upgrade() {
                ui.update(cx, |_, cx| cx.notify());
            }
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::{let_go, moved, place, shifted, Grab, State};
    use crate::weft::draw::Act;
    use crate::weft::{DropTo, SortTo};
    use gpui_kit::{point, px, size, Bounds, Pixels, Point};
    use serde_json::json;
    use std::time::Instant;

    fn rows(n: usize) -> Vec<Bounds<Pixels>> {
        (0..n)
            .map(|k| {
                Bounds::new(
                    point(px(0.0), px(k as f32 * 44.0)),
                    size(px(200.0), px(40.0)),
                )
            })
            .collect()
    }

    #[test]
    fn a_row_lands_where_the_pointer_has_passed_the_middles() {
        let r = rows(4);
        assert_eq!(place(&r, 0, point(px(10.0), px(10.0)), false, false), 0);
        assert_eq!(place(&r, 0, point(px(10.0), px(70.0)), false, false), 1);
        assert_eq!(place(&r, 0, point(px(10.0), px(170.0)), false, false), 3);
        assert_eq!(place(&r, 3, point(px(10.0), px(5.0)), false, false), 0);
    }

    #[test]
    fn the_rows_between_ease_aside_by_its_size_and_the_gap() {
        let r = rows(4);
        let down = shifted(&r, 0, 2, false, false);
        assert_eq!(down[1], point(px(0.0), px(-44.0)));
        assert_eq!(down[2], point(px(0.0), px(-44.0)));
        assert_eq!(down[3], Point::default());
        let up = shifted(&r, 3, 1, false, false);
        assert_eq!(up[1], point(px(0.0), px(44.0)));
        assert_eq!(up[2], point(px(0.0), px(44.0)));
        assert_eq!(up[0], Point::default());
        // In a grid, each between steps to the place of the one before it, or after.
        let grid: Vec<Bounds<Pixels>> = [(0.0, 0.0), (50.0, 0.0), (0.0, 50.0), (50.0, 50.0)]
            .iter()
            .map(|&(x, y)| Bounds::new(point(px(x), px(y)), size(px(40.0), px(40.0))))
            .collect();
        let on = shifted(&grid, 0, 2, false, true);
        assert_eq!(on[1], point(px(-50.0), px(0.0)));
        assert_eq!(on[2], point(px(50.0), px(-50.0)));
        assert_eq!(on[3], Point::default());
        let back = shifted(&grid, 3, 1, false, true);
        assert_eq!(back[1], point(px(-50.0), px(50.0)));
        assert_eq!(back[2], point(px(50.0), px(0.0)));
    }

    #[test]
    fn a_let_go_sends_the_new_order_once_and_shows_it() {
        let mut s = State::default();
        let kids: Vec<String> = ["ka", "kb", "kc"].iter().map(|k| k.to_string()).collect();
        for (k, b) in kids.iter().zip(rows(3)) {
            s.spots.entry(k.clone()).or_default().set(b);
        }
        let grab = Grab::Sort {
            boxed: "n1".into(),
            to: SortTo::Handler("h0".into()),
            kids: kids.clone(),
            all: kids.clone(),
            across: false,
            grid: false,
        };
        s.press = Some((grab, "ka".into(), point(px(10.0), px(20.0))));
        let now = Instant::now();
        assert!(
            !moved(&mut s, point(px(10.0), px(22.0)), now, true),
            "two pixels doesn't lift it"
        );
        assert!(moved(&mut s, point(px(10.0), px(120.0)), now, true));
        let act = let_go(&mut s, now, 1).expect("a new place is sent");
        assert_eq!(act, Act::event("n1", "h0", json!({"from": 0, "to": 2})));
        assert_eq!(
            s.order.as_ref().map(|o| o.1.clone()),
            Some(vec!["kb".to_string(), "kc".into(), "ka".into()])
        );
    }

    #[test]
    fn a_card_let_go_over_a_box_of_its_group_sends_its_id() {
        let mut s = State::default();
        s.spots.entry("n3".into()).or_default().set(Bounds::new(
            point(px(0.0), px(200.0)),
            size(px(100.0), px(30.0)),
        ));
        s.spots.entry("n2".into()).or_default().set(Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(200.0), px(100.0)),
        ));
        s.takes.insert("n2".into(), "card".into());
        s.drop_to.insert("n2".into(), DropTo::Action("rows".into()));
        s.press = Some((
            Grab::Drag {
                group: "card".into(),
            },
            "n3".into(),
            point(px(10.0), px(210.0)),
        ));
        let now = Instant::now();
        assert!(moved(&mut s, point(px(10.0), px(50.0)), now, true));
        assert_eq!(
            s.lifted.as_ref().and_then(|l| l.lit.clone()),
            Some("n2".into())
        );
        let act = let_go(&mut s, now, 1).expect("the drop is sent");
        assert_eq!(act, Act::action("rows", json!({"drag": "n3"}), "n2"));
        // Let go anywhere else, nothing goes.
        s.press = Some((
            Grab::Drag {
                group: "card".into(),
            },
            "n3".into(),
            point(px(10.0), px(210.0)),
        ));
        assert!(moved(&mut s, point(px(150.0), px(400.0)), now, true));
        assert_eq!(let_go(&mut s, now, 1), None);
    }
}
