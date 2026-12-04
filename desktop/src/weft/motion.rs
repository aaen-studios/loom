//! Motion inside drawings (docs/weft-ir.md, "Drawings"): a drawing's moving groups
//! worked out for one frame, from their animations, entrances and transitions, and its
//! ops as they are then. Groups that only move in the plane keep their push, its matrix
//! and alpha changed. A drawing with a group that turns in 3D is projected into its
//! plane, each point through the 4 × 4 matrices of the groups it's in, so either
//! painter draws it as it draws any other.

use std::collections::HashMap;
use std::sync::Arc;

use super::{
    eased, lerp, lerp2, m4_mul, m4_rotate, m4_translate, own_keys, track, track_num, Color, Ease,
    Ink, Key, Motion, Op, Seg, Tf, M4, M4_IDENTITY,
};

/// How far along a moving group's motions are, as `frame` asks for them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Clock {
    /// Since its animation started, in ms.
    pub anim: f32,
    /// Since it first showed, in ms.
    pub enter: f32,
    /// What its transform is easing from, and how far it has got, from 0 to 1 before
    /// its easing, while it eases to a new one.
    pub from: Option<(Tf, f32)>,
}

/// A drawing as it is at one frame.
pub struct Frame {
    pub ops: Vec<Op>,
    /// Whether something in it still moves, so the next frame is drawn too.
    pub moving: bool,
}

/// A colour as straight RGBA from 0 to 1, as the theme shows it.
pub type Shade<'a> = &'a dyn Fn(&Color) -> [f32; 4];

/// A group as it is at this frame: its transform, how opaque, and where its animation
/// is through its keyframes, for the paths in it.
struct Now<'a> {
    tf: Tf,
    alpha: f32,
    keys: Option<(&'a [Key], f32, Ease)>,
}

/// A moving group at this frame, `clock` saying how far along it is.
fn now<'a>(
    m: &Motion,
    keyframes: &'a HashMap<String, Vec<Key>>,
    clock: Clock,
    still: bool,
    moving: &mut bool,
) -> Now<'a> {
    let mut tf = m.tf;
    let mut alpha = 1.0;
    let mut keys = None;
    if still {
        return Now { tf, alpha, keys };
    }
    if let (Some(tr), Some((from, raw))) = (&m.tr, clock.from) {
        if raw < 1.0 {
            *moving = true;
            tf = from.mix(&m.tf, eased(tr.ease, raw));
        }
    }
    if let Some(a) = &m.anim {
        let list: &'a [Key] = match keyframes.get(&a.name) {
            Some(k) => k,
            None => own_keys(&a.name).unwrap_or(&[]),
        };
        if !list.is_empty() {
            if a.going(clock.anim) {
                *moving = true;
            }
            if let Some(p) = a.phase(clock.anim) {
                let e = a.ease;
                alpha = track_num(list, |k| k.opacity, Some(1.0), p, e).unwrap_or(1.0);
                let own = tf;
                let pair = |get: fn(&Key) -> Option<[f32; 2]>, own: [f32; 2]| {
                    track(list, get, Some(own), p, e, lerp2).unwrap_or(own)
                };
                tf.tx = pair(|k| k.tx, own.tx);
                tf.ty = pair(|k| k.ty, own.ty);
                tf.scale = pair(|k| k.scale, own.scale);
                tf.skew = pair(|k| k.skew, own.skew);
                let one = |get: fn(&Key) -> Option<f32>, own: f32| {
                    track_num(list, get, Some(own), p, e).unwrap_or(own)
                };
                tf.rotate = one(|k| k.rotate, own.rotate);
                tf.rx = one(|k| k.rx, own.rx);
                tf.ry = one(|k| k.ry, own.ry);
                tf.tz = one(|k| k.tz, own.tz);
                keys = Some((list, p, e));
            }
        }
    }
    if let Some(en) = &m.enter {
        // From its entrance's look, held there through its delay.
        let raw = en.raw(clock.enter);
        if raw < 1.0 {
            *moving = true;
            let k = eased(en.ease, raw.max(0.0));
            alpha *= lerp(en.fade, 1.0, k);
            tf.tx[0] += (1.0 - k) * en.x;
            tf.ty[0] += (1.0 - k) * en.y;
            tf.rotate += (1.0 - k) * en.rotate;
            let s = lerp(en.scale, 1.0, k);
            tf.scale = [tf.scale[0] * s, tf.scale[1] * s];
        }
    }
    Now { tf, alpha, keys }
}

/// A group's own transform about `origin`, in the space its ops are in: moved, turned
/// about x, then y, then in the plane, scaled and skewed, as a box's is.
fn local(tf: &Tf, o: [f32; 2]) -> M4 {
    let mut skew = M4_IDENTITY;
    skew[0][1] = tf.skew[0].to_radians().tan();
    skew[1][0] = tf.skew[1].to_radians().tan();
    let mut scaled = M4_IDENTITY;
    scaled[0][0] = tf.scale[0];
    scaled[1][1] = tf.scale[1];
    [
        m4_translate(o[0] + tf.tx[0], o[1] + tf.ty[0], tf.tz),
        m4_rotate(0, tf.rx),
        m4_rotate(1, tf.ry),
        m4_rotate(2, tf.rotate),
        scaled,
        skew,
        m4_translate(-o[0], -o[1], 0.0),
    ]
    .iter()
    .fold(M4_IDENTITY, |done, part| m4_mul(&done, part))
}

/// An affine matrix (SVG's `[a, b, c, d, e, f]`) as a 4 × 4 one.
fn deepen(m: &[f32; 6]) -> M4 {
    [
        [m[0], m[2], 0.0, m[4]],
        [m[1], m[3], 0.0, m[5]],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// The plane's part of a 4 × 4 matrix that keeps to it, as an affine one.
fn flatten(m: &M4) -> [f32; 6] {
    [m[0][0], m[1][0], m[0][1], m[1][1], m[0][3], m[1][3]]
}

/// What seeing from `d` units in front of `eye` does, as CSS's `perspective`.
fn seen(d: f32, eye: [f32; 2]) -> M4 {
    let mut p = M4_IDENTITY;
    p[3][2] = -1.0 / d;
    m4_mul(
        &m4_mul(&m4_translate(eye[0], eye[1], 0.0), &p),
        &m4_translate(-eye[0], -eye[1], 0.0),
    )
}

/// A point of a group's plane, through `m`, as it shows in the drawing's.
fn project(m: &M4, x: f32, y: f32) -> (f32, f32) {
    let w = (m[3][0] * x + m[3][1] * y + m[3][3]).max(0.01);
    (
        (m[0][0] * x + m[0][1] * y + m[0][3]) / w,
        (m[1][0] * x + m[1][1] * y + m[1][3]) / w,
    )
}

/// Which way a group's plane shows about `o`, through `m`: more than 0 as it is, less
/// than 0 mirrored.
fn facing(m: &M4, o: [f32; 2]) -> f32 {
    let a = project(m, o[0], o[1]);
    let b = project(m, o[0] + 1.0, o[1]);
    let c = project(m, o[0], o[1] + 1.0);
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// How much `m` scales lengths near (x, y), for a stroke's width and words' size: as
/// much as it scales either way, so a plane seen edge-on keeps its lines' weight.
fn spread_at(m: &M4, x: f32, y: f32) -> f32 {
    let a = project(m, x, y);
    let b = project(m, x + 1.0, y);
    let c = project(m, x, y + 1.0);
    (b.0 - a.0)
        .hypot(b.1 - a.1)
        .max((c.0 - a.0).hypot(c.1 - a.1))
}

fn project_segs(d: &[Seg], m: &M4) -> Vec<Seg> {
    let p = |x: f32, y: f32| project(m, x, y);
    d.iter()
        .map(|s| match *s {
            Seg::M(x, y) => {
                let (x, y) = p(x, y);
                Seg::M(x, y)
            }
            Seg::L(x, y) => {
                let (x, y) = p(x, y);
                Seg::L(x, y)
            }
            Seg::C(x1, y1, x2, y2, x, y) => {
                let ((x1, y1), (x2, y2), (x, y)) = (p(x1, y1), p(x2, y2), p(x, y));
                Seg::C(x1, y1, x2, y2, x, y)
            }
            Seg::Q(x1, y1, x, y) => {
                let ((x1, y1), (x, y)) = (p(x1, y1), p(x, y));
                Seg::Q(x1, y1, x, y)
            }
            Seg::Z => Seg::Z,
        })
        .collect()
}

/// Two paths of the same commands, `k` of the way from `a` to `b`; `b` when they
/// aren't the same.
fn blend_segs(a: &Arc<Vec<Seg>>, b: &Arc<Vec<Seg>>, k: f32) -> Arc<Vec<Seg>> {
    if a.len() != b.len() {
        return if k < 0.5 { a.clone() } else { b.clone() };
    }
    let l = |x: f32, y: f32| lerp(x, y, k);
    let mut out = Vec::with_capacity(a.len());
    for (s, t) in a.iter().zip(b.iter()) {
        out.push(match (*s, *t) {
            (Seg::M(x, y), Seg::M(u, v)) => Seg::M(l(x, u), l(y, v)),
            (Seg::L(x, y), Seg::L(u, v)) => Seg::L(l(x, u), l(y, v)),
            (Seg::C(a1, a2, a3, a4, a5, a6), Seg::C(b1, b2, b3, b4, b5, b6)) => Seg::C(
                l(a1, b1),
                l(a2, b2),
                l(a3, b3),
                l(a4, b4),
                l(a5, b5),
                l(a6, b6),
            ),
            (Seg::Q(a1, a2, a3, a4), Seg::Q(b1, b2, b3, b4)) => {
                Seg::Q(l(a1, b1), l(a2, b2), l(a3, b3), l(a4, b4))
            }
            (Seg::Z, Seg::Z) => Seg::Z,
            _ => return if k < 0.5 { a.clone() } else { b.clone() },
        });
    }
    Arc::new(out)
}

/// `a` `k` of the way to `b`, as CSS mixes colours: by how opaque each is.
fn blend_rgba(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let alpha = lerp(a[3], b[3], k);
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    let ch = |i: usize| (a[i] * a[3] + (b[i] * b[3] - a[i] * a[3]) * k) / alpha;
    [ch(0), ch(1), ch(2), alpha]
}

fn packed(c: [f32; 4]) -> Color {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    Color::Rgba(byte(c[0]) << 24 | byte(c[1]) << 16 | byte(c[2]) << 8 | byte(c[3]))
}

/// A path's look through the animations of the groups it's in, the nearest first:
/// its shape, how much of its stroke is drawn, its fill and its stroke.
fn keyed_path(op: &Op, levels: &[Level], shade: Shade) -> Op {
    let Op::Path {
        d,
        fill,
        stroke,
        sw,
        dash,
        round_cap,
        round_join,
        even,
        alpha,
        fx,
        draw,
    } = op
    else {
        return op.clone();
    };
    let (mut d2, mut draw2, mut fill2, mut stroke2) = (None, None, None, None);
    for l in levels.iter().rev() {
        let Some((keys, p, e)) = l.keys else {
            continue;
        };
        if d2.is_none() && keys.iter().any(|k| k.d.is_some()) {
            let own = Arc::new(d.clone());
            d2 = track_ref(keys, |k| k.d.clone(), own, p, e, blend_segs);
        }
        if draw2.is_none() {
            draw2 = track_num(keys, |k| k.draw, Some(*draw), p, e);
        }
        let paint = |get: fn(&Key) -> Option<Color>, own: &Option<Ink>| -> Option<Ink> {
            if !keys.iter().any(|k| get(k).is_some()) {
                return None;
            }
            let own = match own {
                Some(Ink::Color(c)) => shade(c),
                _ => [0.0; 4],
            };
            track(
                keys,
                |k| get(k).map(|c| shade(&c)),
                Some(own),
                p,
                e,
                blend_rgba,
            )
            .map(|c| Ink::Color(packed(c)))
        };
        if fill2.is_none() {
            fill2 = paint(|k| k.fill.clone(), fill);
        }
        if stroke2.is_none() {
            stroke2 = paint(|k| k.stroke.clone(), stroke);
        }
    }
    Op::Path {
        d: d2.map(|a| a.as_ref().clone()).unwrap_or_else(|| d.clone()),
        fill: fill2.or_else(|| fill.clone()),
        stroke: stroke2.or_else(|| stroke.clone()),
        sw: *sw,
        dash: dash.clone(),
        round_cap: *round_cap,
        round_join: *round_join,
        even: *even,
        alpha: *alpha,
        fx: fx.clone(),
        draw: draw2.unwrap_or(*draw),
    }
}

/// `track` for what isn't `Copy`, as a path's shape.
fn track_ref<T: Clone>(
    keys: &[Key],
    get: impl Fn(&Key) -> Option<T>,
    own: T,
    p: f32,
    ease: Ease,
    mix: impl Fn(&T, &T, f32) -> T,
) -> Option<T> {
    let mut pts: Vec<(f32, T, Ease)> = keys
        .iter()
        .filter_map(|k| Some((k.at, get(k)?, k.ease.unwrap_or(ease))))
        .collect();
    let (first, last) = (pts.first()?.0, pts.last()?.0);
    if first > 0.0 {
        pts.insert(0, (0.0, own.clone(), ease));
    }
    if last < 1.0 {
        pts.push((1.0, own, ease));
    }
    if p <= pts[0].0 {
        return Some(pts[0].1.clone());
    }
    for w in pts.windows(2) {
        let ((a_at, a, e), (b_at, b, _)) = (&w[0], &w[1]);
        if p <= *b_at {
            let span = b_at - a_at;
            let t = if span > 0.0 { (p - a_at) / span } else { 1.0 };
            return Some(mix(a, b, eased(*e, t)));
        }
    }
    pts.last().map(|x| x.1.clone())
}

/// A group the ops are in, at this frame.
struct Level<'a> {
    /// Its animation, where it is now.
    keys: Option<(&'a [Key], f32, Ease)>,
    /// From its space to the drawing's, in 3D, with the perspective it's seen in.
    m: M4,
    /// The same without what turns in 3D, which tells a mirror from a back.
    flat: [f32; 6],
    /// The perspective it gives what turns inside it, and where the eye is over.
    gives: Option<(f32, [f32; 2])>,
    /// Whether it faces away with its back hidden, so nothing in it is drawn.
    hidden: bool,
}

fn times(a: &[f32; 6], b: &[f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

/// A drawing's `ops` as they are at this frame. `keyframes` are the view's; `persp`
/// is the drawing's own perspective (its node's), in its units, the eye over `eye`;
/// `still` holds everything as it is when the system asks for less motion; `shade`
/// shows a colour, for keyframes that change one; and `clock` says how far along
/// each moving group is.
pub fn frame(
    ops: &[Op],
    keyframes: &HashMap<String, Vec<Key>>,
    persp: f32,
    eye: [f32; 2],
    still: bool,
    shade: Shade,
    clock: &mut dyn FnMut(&Motion) -> Clock,
) -> Frame {
    let mut moving = false;
    // Each group's state at this frame, by its place among the pushes.
    let mut nows: Vec<Option<Now>> = Vec::new();
    let mut deep = false;
    for op in ops {
        if let Op::Push { motion, .. } = op {
            let n = motion
                .as_ref()
                .map(|m| now(m, keyframes, clock(m), still, &mut moving));
            if let Some(n) = &n {
                deep |= n.tf.rx != 0.0 || n.tf.ry != 0.0 || n.tf.tz != 0.0 || n.tf.persp > 0.0;
            }
            nows.push(n);
        }
    }
    let mut out = Vec::with_capacity(ops.len());
    let mut levels = vec![Level {
        keys: None,
        m: M4_IDENTITY,
        flat: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        gives: (persp > 0.0).then_some((persp, eye)),
        hidden: false,
    }];
    let mut pushes = 0;
    for op in ops {
        let top = levels.len() - 1;
        let hidden = levels[top].hidden;
        match op {
            Op::Push {
                m,
                alpha,
                fx,
                motion,
            } => {
                let n = nows.get(pushes).and_then(Option::as_ref);
                pushes += 1;
                let parent = &levels[top];
                let (tf, a, keys, o) = match (n, motion) {
                    (Some(n), Some(mo)) => (n.tf, n.alpha, n.keys, mo.origin),
                    _ => (Tf::default(), 1.0, None, [0.0, 0.0]),
                };
                let own = m4_mul(&deepen(m), &local(&tf, o));
                let seen_in = match parent.gives {
                    Some((d, e)) => m4_mul(&parent.m, &seen(d, e)),
                    None => parent.m,
                };
                let mut plane = tf;
                (plane.rx, plane.ry, plane.tz) = (0.0, 0.0, 0.0);
                let flat = times(&parent.flat, &times(m, &flatten(&local(&plane, o))));
                let whole = m4_mul(&seen_in, &own);
                let away = !tf.backface && {
                    let det = flat[0] * flat[3] - flat[1] * flat[2];
                    facing(&whole, o) * det < 0.0
                };
                levels.push(Level {
                    keys,
                    m: whole,
                    flat,
                    gives: (tf.persp > 0.0).then_some((tf.persp, o)),
                    hidden: hidden || away,
                });
                if hidden || away {
                    continue;
                }
                out.push(Op::Push {
                    m: if deep {
                        [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
                    } else {
                        flatten(&own)
                    },
                    alpha: alpha * a,
                    fx: fx.clone(),
                    motion: None,
                });
            }
            Op::Pop => {
                if levels.len() > 1 {
                    let gone = levels.pop();
                    if !gone.is_some_and(|l| l.hidden) {
                        out.push(Op::Pop);
                    }
                }
            }
            _ if hidden => {}
            _ => {
                let o = if matches!(op, Op::Path { .. }) {
                    keyed_path(op, &levels, shade)
                } else {
                    op.clone()
                };
                if deep {
                    let m = levels[top].m;
                    out.extend(projected(o, &m));
                } else {
                    out.push(o);
                }
            }
        }
    }
    Frame { ops: out, moving }
}

/// An op in a group's plane as it shows in the drawing's, through `m`.
fn projected(op: Op, m: &M4) -> Vec<Op> {
    match op {
        Op::Path {
            d,
            fill,
            stroke,
            sw,
            dash,
            round_cap,
            round_join,
            even,
            alpha,
            fx,
            draw,
        } => {
            let k = match d.first() {
                Some(Seg::M(x, y)) => spread_at(m, *x, *y),
                _ => 1.0,
            };
            vec![Op::Path {
                d: project_segs(&d, m),
                fill,
                stroke,
                sw: sw * k,
                dash: dash.iter().map(|x| x * k).collect(),
                round_cap,
                round_join,
                even,
                alpha,
                fx,
                draw,
            }]
        }
        Op::Text {
            x,
            y,
            text,
            size,
            weight,
            mono,
            fill,
            anchor,
            base,
            alpha,
            fx,
        } => {
            let (px, py) = project(m, x, y);
            vec![Op::Text {
                x: px,
                y: py,
                text,
                size: size * spread_at(m, x, y),
                weight,
                mono,
                fill,
                anchor,
                base,
                alpha,
                fx,
            }]
        }
        Op::Dots {
            xyr,
            fill,
            fills,
            alpha,
            fx,
        } => xyr
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .map(|(i, &[x, y, r])| {
                let ink = match fills.get(i).or(fills.last()) {
                    Some(col) => Some(Ink::Color(col.clone())),
                    None => fill.clone().or(Some(Ink::Color(Color::Current))),
                };
                shape_path(ellipse(x, y, r), ink, alpha, fx.clone(), m)
            })
            .collect(),
        Op::Rects {
            xywh,
            fill,
            fills,
            alpha,
            fx,
            ..
        } => xywh
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .map(|(i, &[x, y, w, h])| {
                let ink = match fills.get(i).or(fills.last()) {
                    Some(col) => Some(Ink::Color(col.clone())),
                    None => fill.clone().or(Some(Ink::Color(Color::Current))),
                };
                let d = vec![
                    Seg::M(x, y),
                    Seg::L(x + w, y),
                    Seg::L(x + w, y + h),
                    Seg::L(x, y + h),
                    Seg::Z,
                ];
                shape_path(d, ink, alpha, fx.clone(), m)
            })
            .collect(),
        Op::Image {
            file,
            r,
            src,
            flip,
            smooth,
            alpha,
        } => vec![Op::Image {
            file,
            r: bounds(m, r),
            src,
            flip,
            smooth,
            alpha,
        }],
        Op::Tiles {
            file,
            tile,
            at,
            cols,
            rows,
            cells,
            smooth,
            alpha,
        } => vec![Op::Tiles {
            file,
            tile,
            at: bounds(m, at),
            cols,
            rows,
            cells,
            smooth,
            alpha,
        }],
        Op::Pixels {
            at,
            cols,
            rows,
            cells,
            smooth,
            alpha,
            fx,
        } => vec![Op::Pixels {
            at: bounds(m, at),
            cols,
            rows,
            cells,
            smooth,
            alpha,
            fx,
        }],
        other => vec![other],
    }
}

fn shape_path(d: Vec<Seg>, fill: Option<Ink>, alpha: f32, fx: super::Fx, m: &M4) -> Op {
    Op::Path {
        d: project_segs(&d, m),
        fill,
        stroke: None,
        sw: 1.0,
        dash: Vec::new(),
        round_cap: false,
        round_join: false,
        even: false,
        alpha,
        fx,
        draw: 1.0,
    }
}

fn ellipse(cx: f32, cy: f32, r: f32) -> Vec<Seg> {
    let k = 0.552_284_8 * r;
    vec![
        Seg::M(cx + r, cy),
        Seg::C(cx + r, cy + k, cx + k, cy + r, cx, cy + r),
        Seg::C(cx - k, cy + r, cx - r, cy + k, cx - r, cy),
        Seg::C(cx - r, cy - k, cx - k, cy - r, cx, cy - r),
        Seg::C(cx + k, cy - r, cx + r, cy - k, cx + r, cy),
        Seg::Z,
    ]
}

/// The upright box round the rect `x, y, w, h` through `m`.
fn bounds(m: &M4, r: [f32; 4]) -> [f32; 4] {
    let pts = [
        project(m, r[0], r[1]),
        project(m, r[0] + r[2], r[1]),
        project(m, r[0], r[1] + r[3]),
        project(m, r[0] + r[2], r[1] + r[3]),
    ];
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in pts {
        (x0, x1) = (x0.min(x), x1.max(x));
        (y0, y1) = (y0.min(y), y1.max(y));
    }
    [x0, y0, x1 - x0, y1 - y0]
}

// --- Drawing a stroke in ---

/// Points along a piece, `n` steps, from its start `p0`.
fn along(p0: (f32, f32), s: &Seg, t: f32) -> (f32, f32) {
    let l = |a: f32, b: f32| a + (b - a) * t;
    match *s {
        Seg::L(x, y) => (l(p0.0, x), l(p0.1, y)),
        Seg::Q(x1, y1, x, y) => {
            let r = 1.0 - t;
            (
                r * r * p0.0 + 2.0 * r * t * x1 + t * t * x,
                r * r * p0.1 + 2.0 * r * t * y1 + t * t * y,
            )
        }
        Seg::C(x1, y1, x2, y2, x, y) => {
            let r = 1.0 - t;
            (
                r * r * r * p0.0 + 3.0 * r * r * t * x1 + 3.0 * r * t * t * x2 + t * t * t * x,
                r * r * r * p0.1 + 3.0 * r * r * t * y1 + 3.0 * r * t * t * y2 + t * t * t * y,
            )
        }
        _ => p0,
    }
}

const STEPS: usize = 24;

/// How long a piece is, from `p0`, and how far along it each of its steps ends.
fn measure(p0: (f32, f32), s: &Seg) -> (f32, [f32; STEPS]) {
    let mut lens = [0.0; STEPS];
    let mut prev = p0;
    let mut total = 0.0;
    for (i, len) in lens.iter_mut().enumerate() {
        let p = along(p0, s, (i + 1) as f32 / STEPS as f32);
        total += ((p.0 - prev.0).powi(2) + (p.1 - prev.1).powi(2)).sqrt();
        *len = total;
        prev = p;
    }
    (total, lens)
}

/// The first `t` of a piece from `p0`, as a piece of its own (de Casteljau's).
fn cut(p0: (f32, f32), s: &Seg, t: f32) -> Seg {
    let l = |a: f32, b: f32| a + (b - a) * t;
    match *s {
        Seg::L(x, y) => Seg::L(l(p0.0, x), l(p0.1, y)),
        Seg::Q(x1, y1, x, y) => {
            let (ax, ay) = (l(p0.0, x1), l(p0.1, y1));
            let (bx, by) = (l(x1, x), l(y1, y));
            Seg::Q(ax, ay, ax + (bx - ax) * t, ay + (by - ay) * t)
        }
        Seg::C(x1, y1, x2, y2, x, y) => {
            let (ax, ay) = (l(p0.0, x1), l(p0.1, y1));
            let (bx, by) = (l(x1, x2), l(y1, y2));
            let (cx, cy) = (l(x2, x), l(y2, y));
            let (dx, dy) = (ax + (bx - ax) * t, ay + (by - ay) * t);
            let (ex, ey) = (bx + (cx - bx) * t, by + (cy - by) * t);
            Seg::C(ax, ay, dx, dy, dx + (ex - dx) * t, dy + (ey - dy) * t)
        }
        other => other,
    }
}

/// The first `amount` of a path's length, 0 to 1, as its stroke draws in: whole pieces
/// up to the cut, and the one it falls in cut there.
pub fn trimmed(d: &[Seg], amount: f32) -> Vec<Seg> {
    if amount >= 1.0 {
        return d.to_vec();
    }
    if amount <= 0.0 {
        return Vec::new();
    }
    // Each piece as it's drawn, a closing Z as a line back to its start.
    let mut pieces: Vec<((f32, f32), Seg, bool)> = Vec::new();
    let (mut at, mut start) = ((0.0, 0.0), (0.0, 0.0));
    for s in d {
        match *s {
            Seg::M(x, y) => {
                at = (x, y);
                start = at;
                pieces.push((at, *s, false));
            }
            Seg::Z => {
                pieces.push((at, Seg::L(start.0, start.1), true));
                at = start;
            }
            Seg::L(x, y) | Seg::Q(_, _, x, y) | Seg::C(_, _, _, _, x, y) => {
                pieces.push((at, *s, false));
                at = (x, y);
            }
        }
    }
    let sizes: Vec<(f32, [f32; STEPS])> = pieces
        .iter()
        .map(|(p0, s, _)| match s {
            Seg::M(..) => (0.0, [0.0; STEPS]),
            _ => measure(*p0, s),
        })
        .collect();
    let total: f32 = sizes.iter().map(|s| s.0).sum();
    let mut left = total * amount;
    let mut out = Vec::new();
    for ((p0, s, closing), (len, steps)) in pieces.iter().zip(sizes.iter()) {
        if matches!(s, Seg::M(..)) {
            out.push(*s);
            continue;
        }
        if left >= *len {
            out.push(if *closing { Seg::Z } else { *s });
            left -= len;
            continue;
        }
        // Where along it the cut falls, between its steps.
        let i = steps.iter().position(|v| *v >= left).unwrap_or(STEPS - 1);
        let before = if i == 0 { 0.0 } else { steps[i - 1] };
        let part = if steps[i] > before {
            (left - before) / (steps[i] - before)
        } else {
            0.0
        };
        let t = (i as f32 + part) / STEPS as f32;
        out.push(cut(*p0, s, t));
        break;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weft::{Anim, Fx, Tf, Tr, LINEAR};

    fn path(d: Vec<Seg>) -> Op {
        Op::Path {
            d,
            fill: None,
            stroke: Some(Ink::Color(Color::Rgba(0xff0000ff))),
            sw: 2.0,
            dash: Vec::new(),
            round_cap: false,
            round_join: false,
            even: false,
            alpha: 1.0,
            fx: Fx::default(),
            draw: 1.0,
        }
    }

    fn push(motion: Motion) -> Op {
        Op::Push {
            m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            alpha: 1.0,
            fx: Fx::default(),
            motion: Some(Arc::new(motion)),
        }
    }

    fn motion(anim: Option<&str>, tf: Tf, origin: [f32; 2]) -> Motion {
        Motion {
            id: "g0".into(),
            anim: anim.map(|name| Anim {
                name: name.into(),
                ms: 1000.0,
                ease: LINEAR,
                delay: 0.0,
                iter: f32::INFINITY,
                dir: String::new(),
            }),
            enter: None,
            tr: None,
            tf,
            origin,
        }
    }

    fn shade(_: &Color) -> [f32; 4] {
        [1.0, 0.0, 0.0, 1.0]
    }

    fn at(ms: f32) -> impl FnMut(&Motion) -> Clock {
        move |_| Clock {
            anim: ms,
            enter: ms,
            from: None,
        }
    }

    #[test]
    fn a_stroke_draws_in_by_its_length() {
        let d = vec![Seg::M(0.0, 0.0), Seg::L(10.0, 0.0), Seg::L(10.0, 10.0)];
        assert_eq!(trimmed(&d, 1.0), d);
        assert!(trimmed(&d, 0.0).is_empty());
        // A quarter of 20 is halfway along the first line.
        assert_eq!(trimmed(&d, 0.25), vec![Seg::M(0.0, 0.0), Seg::L(5.0, 0.0)]);
        let three = trimmed(&d, 0.75);
        assert_eq!(three.len(), 3);
        let Seg::L(x, y) = three[2] else {
            panic!("{three:?}")
        };
        assert!(
            (x - 10.0).abs() < 1e-4 && (y - 5.0).abs() < 1e-3,
            "{three:?}"
        );
        // A closed square's last side is its closing one.
        let sq = vec![
            Seg::M(0.0, 0.0),
            Seg::L(4.0, 0.0),
            Seg::L(4.0, 4.0),
            Seg::L(0.0, 4.0),
            Seg::Z,
        ];
        let most = trimmed(&sq, 0.875);
        assert_eq!(most.len(), 5, "{most:?}");
        assert!(matches!(most[4], Seg::L(x, y) if x.abs() < 1e-4 && (y - 2.0).abs() < 1e-3));
        // A curve cut halfway ends at its middle.
        let c = vec![Seg::M(0.0, 0.0), Seg::C(0.0, 10.0, 10.0, 10.0, 10.0, 0.0)];
        let Seg::C(_, _, _, _, x, _) = trimmed(&c, 0.5)[1] else {
            panic!()
        };
        assert!((x - 5.0).abs() < 0.05, "{x}");
    }

    #[test]
    fn a_group_turns_about_its_origin_as_its_keyframes_say() {
        let spin = vec![Key {
            at: 1.0,
            rotate: Some(360.0),
            ..super::super::KEY
        }];
        let keyframes: HashMap<String, Vec<Key>> = [("turn".to_string(), spin)].into();
        let ops = vec![
            push(motion(Some("turn"), Tf::default(), [10.0, 10.0])),
            path(vec![Seg::M(20.0, 10.0), Seg::L(30.0, 10.0)]),
            Op::Pop,
        ];
        // A quarter of the way, it has turned 90°: (20, 10) is below its origin.
        let f = frame(
            &ops,
            &keyframes,
            0.0,
            [0.0, 0.0],
            false,
            &shade,
            &mut at(250.0),
        );
        assert!(f.moving);
        let Op::Push { m, .. } = &f.ops[0] else {
            panic!()
        };
        let (x, y) = (
            m[0] * 20.0 + m[2] * 10.0 + m[4],
            m[1] * 20.0 + m[3] * 10.0 + m[5],
        );
        assert!((x - 10.0).abs() < 1e-3 && (y - 20.0).abs() < 1e-3, "{m:?}");
        // Held still, it's as its own transform says.
        let held = frame(
            &ops,
            &keyframes,
            0.0,
            [0.0, 0.0],
            true,
            &shade,
            &mut at(250.0),
        );
        assert!(!held.moving);
        assert!(matches!(&held.ops[0], Op::Push { m, .. } if *m == [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
    }

    #[test]
    fn keyframes_draw_morph_and_colour_the_paths_in_a_group() {
        let a = Arc::new(vec![
            Seg::M(0.0, 0.0),
            Seg::C(0.0, 0.0, 0.0, 0.0, 10.0, 0.0),
        ]);
        let b = Arc::new(vec![
            Seg::M(0.0, 10.0),
            Seg::C(0.0, 0.0, 0.0, 0.0, 10.0, 10.0),
        ]);
        let keys = vec![
            Key {
                at: 0.0,
                d: Some(a),
                draw: Some(0.0),
                stroke: Some(Color::Rgba(0x000000ff)),
                ..super::super::KEY
            },
            Key {
                at: 1.0,
                d: Some(b),
                draw: Some(1.0),
                stroke: Some(Color::Rgba(0xffffffff)),
                ..super::super::KEY
            },
        ];
        let keyframes: HashMap<String, Vec<Key>> = [("sway".to_string(), keys)].into();
        let ops = vec![
            push(motion(Some("sway"), Tf::default(), [5.0, 5.0])),
            path(vec![Seg::M(0.0, 0.0), Seg::L(10.0, 0.0)]),
            Op::Pop,
        ];
        let white = |c: &Color| match c {
            Color::Rgba(0xffffffff) => [1.0, 1.0, 1.0, 1.0],
            _ => [0.0, 0.0, 0.0, 1.0],
        };
        let f = frame(
            &ops,
            &keyframes,
            0.0,
            [0.0, 0.0],
            false,
            &white,
            &mut at(500.0),
        );
        let Op::Path {
            d, draw, stroke, ..
        } = &f.ops[1]
        else {
            panic!()
        };
        assert_eq!(d[0], Seg::M(0.0, 5.0));
        assert!((draw - 0.5).abs() < 1e-4);
        assert_eq!(stroke, &Some(Ink::Color(Color::Rgba(0x808080ff))));
    }

    #[test]
    fn a_turned_group_is_projected_and_its_back_hidden() {
        let face = |ry: f32| {
            let tf = Tf {
                ry,
                backface: false,
                ..Tf::default()
            };
            vec![
                push(motion(None, tf, [5.0, 5.0])),
                path(vec![Seg::M(0.0, 0.0), Seg::L(10.0, 0.0)]),
                Op::Pop,
            ]
        };
        let none = HashMap::new();
        // Turned 60° about y, seen from 100 away: narrower, and nearer on its left.
        let f = frame(
            &face(60.0),
            &none,
            100.0,
            [5.0, 5.0],
            false,
            &shade,
            &mut at(0.0),
        );
        let Op::Path { d, .. } = &f.ops[1] else {
            panic!("{:?}", f.ops)
        };
        let (Seg::M(x0, _), Seg::L(x1, _)) = (d[0], d[1]) else {
            panic!()
        };
        assert!(x1 - x0 < 10.0 && x1 - x0 > 2.0, "{d:?}");
        assert!(matches!(&f.ops[0], Op::Push { m, .. } if *m == [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
        // Turned round, its back is hidden, and so is everything in it.
        let back = frame(
            &face(180.0),
            &none,
            100.0,
            [5.0, 5.0],
            false,
            &shade,
            &mut at(0.0),
        );
        assert!(back.ops.is_empty(), "{:?}", back.ops);
    }

    #[test]
    fn a_transition_eases_from_where_the_group_was() {
        let to = Tf {
            rotate: 90.0,
            ..Tf::default()
        };
        let mut m = motion(None, to, [0.0, 0.0]);
        m.tr = Some(Tr {
            colors: false,
            opacity: false,
            transform: true,
            size: false,
            layout: false,
            ms: 100.0,
            ease: LINEAR,
            delay: 0.0,
        });
        let ops = vec![push(m), Op::Pop];
        let mut halfway = |_: &Motion| Clock {
            anim: 0.0,
            enter: 0.0,
            from: Some((Tf::default(), 0.5)),
        };
        let f = frame(
            &ops,
            &HashMap::new(),
            0.0,
            [0.0, 0.0],
            false,
            &shade,
            &mut halfway,
        );
        assert!(f.moving);
        let Op::Push { m, .. } = &f.ops[0] else {
            panic!()
        };
        // 45°.
        assert!((m[0] - m[1]).abs() < 1e-4 && m[0] > 0.7, "{m:?}");
    }
}
