import Foundation

// Motion inside drawings (docs/weft-ir.md, "Drawings"): a drawing's moving groups worked
// out for one frame, from their animations, entrances and transitions, and its ops as
// they are then, as desktop/src/weft/motion.rs does. Groups that only move in the plane
// keep their push, its matrix and alpha changed. A drawing with a group that turns in 3D
// is projected into its plane, each point through the 4 × 4 matrices of the groups it's
// in, so it's painted as any other.

/// How far along a moving group's motions are: since its animation started and since it
/// first showed, in ms, and what its transform eases from and how far it has got, from 0
/// to 1 before its easing.
struct WGroupClock {
    var anim: Double = 0
    var enter: Double = 0
    var from: (WTf, Double)?
}

/// A 4 × 4 matrix, row by row.
typealias WM4 = [[Double]]

private let one: WM4 = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]]

/// `a` after `b`.
private func mul(_ a: WM4, _ b: WM4) -> WM4 {
    var out = one
    for r in 0..<4 {
        for c in 0..<4 {
            var sum = 0.0
            for k in 0..<4 { sum += a[r][k] * b[k][c] }
            out[r][c] = sum
        }
    }
    return out
}

private func moved(_ x: Double, _ y: Double, _ z: Double) -> WM4 {
    var m = one
    m[0][3] = x
    m[1][3] = y
    m[2][3] = z
    return m
}

/// A turn about x, y or z (0, 1, 2), as CSS's `rotateX`, `rotateY` and `rotate`.
private func turned(_ axis: Int, _ degrees: Double) -> WM4 {
    let r = degrees * .pi / 180
    let (a, b) = axis == 0 ? (1, 2) : axis == 1 ? (2, 0) : (0, 1)
    var m = one
    m[a][a] = cos(r)
    m[a][b] = -sin(r)
    m[b][a] = sin(r)
    m[b][b] = cos(r)
    return m
}

/// A group's own transform about `o`, in the space its ops are in: moved, turned about x,
/// then y, then in the plane, scaled and skewed, as a box's is.
private func local(_ tf: WTf, _ o: [Double]) -> WM4 {
    var skew = one
    skew[0][1] = tan(tf.skew[0] * .pi / 180)
    skew[1][0] = tan(tf.skew[1] * .pi / 180)
    var scaled = one
    scaled[0][0] = tf.scale[0]
    scaled[1][1] = tf.scale[1]
    return [moved(o[0] + tf.tx[0], o[1] + tf.ty[0], tf.tz), turned(0, tf.rx), turned(1, tf.ry), turned(2, tf.rotate), scaled, skew, moved(-o[0], -o[1], 0)].reduce(one, mul)
}

private func deepen(_ m: [Double]) -> WM4 {
    var out = one
    out[0][0] = m[0]
    out[0][1] = m[2]
    out[0][3] = m[4]
    out[1][0] = m[1]
    out[1][1] = m[3]
    out[1][3] = m[5]
    return out
}

private func flatten(_ m: WM4) -> [Double] {
    [m[0][0], m[1][0], m[0][1], m[1][1], m[0][3], m[1][3]]
}

/// `a` after `b`, both affine (`[a, b, c, d, e, f]`).
private func times(_ a: [Double], _ b: [Double]) -> [Double] {
    let p: Double = a[0] * b[0] + a[2] * b[1]
    let q: Double = a[1] * b[0] + a[3] * b[1]
    let r: Double = a[0] * b[2] + a[2] * b[3]
    let s: Double = a[1] * b[2] + a[3] * b[3]
    let e: Double = a[0] * b[4] + a[2] * b[5] + a[4]
    let f: Double = a[1] * b[4] + a[3] * b[5] + a[5]
    return [p, q, r, s, e, f]
}

/// Seen from `d` units in front of `eye`, as CSS's `perspective`.
private func seen(_ d: Double, _ eye: [Double]) -> WM4 {
    var p = one
    p[3][2] = -1 / d
    return mul(mul(moved(eye[0], eye[1], 0), p), moved(-eye[0], -eye[1], 0))
}

/// A point of a group's plane, through `m`, as it shows in the drawing's.
private func project(_ m: WM4, _ x: Double, _ y: Double) -> (Double, Double) {
    let depth: Double = m[3][0] * x + m[3][1] * y + m[3][3]
    let w: Double = max(depth, 0.01)
    let px: Double = m[0][0] * x + m[0][1] * y + m[0][3]
    let py: Double = m[1][0] * x + m[1][1] * y + m[1][3]
    return (px / w, py / w)
}

/// Which way a group's plane shows about `o`: more than 0 as it is, less than 0 mirrored.
private func facing(_ m: WM4, _ o: [Double]) -> Double {
    let a = project(m, o[0], o[1]), b = project(m, o[0] + 1, o[1]), c = project(m, o[0], o[1] + 1)
    return (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

/// How much `m` scales lengths near (x, y), as much as it does either way, so a plane
/// seen edge-on keeps its lines' weight.
private func spread(_ m: WM4, _ x: Double, _ y: Double) -> Double {
    let a = project(m, x, y), b = project(m, x + 1, y), c = project(m, x, y + 1)
    return max(hypot(b.0 - a.0, b.1 - a.1), hypot(c.0 - a.0, c.1 - a.1))
}

private func projected(_ d: [WSeg], _ m: WM4) -> [WSeg] {
    d.map { (s: WSeg) -> WSeg in
        switch s {
        case .m(let x, let y):
            let p = project(m, x, y)
            return .m(p.0, p.1)
        case .l(let x, let y):
            let p = project(m, x, y)
            return .l(p.0, p.1)
        case .c(let x1, let y1, let x2, let y2, let x, let y):
            let (a, b, p) = (project(m, x1, y1), project(m, x2, y2), project(m, x, y))
            return .c(a.0, a.1, b.0, b.1, p.0, p.1)
        case .q(let x1, let y1, let x, let y):
            let (a, p) = (project(m, x1, y1), project(m, x, y))
            return .q(a.0, a.1, p.0, p.1)
        case .z: return .z
        }
    }
}

/// Two paths of the same commands `k` of the way from `a` to `b`; `b` when they aren't.
func blendSegs(_ a: [WSeg], _ b: [WSeg], _ k: Double) -> [WSeg] {
    guard a.count == b.count else { return k < 0.5 ? a : b }
    var out: [WSeg] = []
    out.reserveCapacity(a.count)
    let l = { (x: Double, y: Double) in lerp(x, y, k) }
    for (s, t) in zip(a, b) {
        switch (s, t) {
        case (.m(let x, let y), .m(let u, let v)): out.append(.m(l(x, u), l(y, v)))
        case (.l(let x, let y), .l(let u, let v)): out.append(.l(l(x, u), l(y, v)))
        case (.c(let a1, let a2, let a3, let a4, let a5, let a6), .c(let b1, let b2, let b3, let b4, let b5, let b6)):
            out.append(.c(l(a1, b1), l(a2, b2), l(a3, b3), l(a4, b4), l(a5, b5), l(a6, b6)))
        case (.q(let a1, let a2, let a3, let a4), .q(let b1, let b2, let b3, let b4)):
            out.append(.q(l(a1, b1), l(a2, b2), l(a3, b3), l(a4, b4)))
        case (.z, .z): out.append(.z)
        default: return k < 0.5 ? a : b
        }
    }
    return out
}

/// A group as it is at this frame: its transform, how opaque, and where its animation is
/// through its keyframes, for the paths in it.
private struct Now {
    var tf: WTf
    var alpha: Double
    var keys: ([WKey], Double, WEase)?
}

private func now(_ m: WMotion, _ keyframes: [String: [WKey]], _ c: WGroupClock, _ still: Bool, _ moving: inout Bool) -> Now {
    var n = Now(tf: m.tf, alpha: 1, keys: nil)
    if still { return n }
    if let tr = m.tr, let from = c.from, from.1 < 1 {
        moving = true
        n.tf = from.0.mix(m.tf, tr.ease.at(from.1))
    }
    if let a = m.anim {
        let list = keyframes[a.name] ?? WKey.own(a.name) ?? []
        if !list.isEmpty {
            if a.going(c.anim) { moving = true }
            if let p = a.phase(c.anim) {
                let e = a.ease
                let own = n.tf
                n.alpha = keyTrack(list, { $0.opacity }, own: 1, p, e, lerp) ?? 1
                n.tf.tx = keyTrack(list, { $0.tx }, own: own.tx, p, e, lerpPair) ?? own.tx
                n.tf.ty = keyTrack(list, { $0.ty }, own: own.ty, p, e, lerpPair) ?? own.ty
                n.tf.scale = keyTrack(list, { $0.scale }, own: own.scale, p, e, lerpPair) ?? own.scale
                n.tf.skew = keyTrack(list, { $0.skew }, own: own.skew, p, e, lerpPair) ?? own.skew
                n.tf.rotate = keyTrack(list, { $0.rotate }, own: own.rotate, p, e, lerp) ?? own.rotate
                n.tf.rx = keyTrack(list, { $0.rx }, own: own.rx, p, e, lerp) ?? own.rx
                n.tf.ry = keyTrack(list, { $0.ry }, own: own.ry, p, e, lerp) ?? own.ry
                n.tf.tz = keyTrack(list, { $0.tz }, own: own.tz, p, e, lerp) ?? own.tz
                n.keys = (list, p, e)
            }
        }
    }
    if let en = m.enter {
        // From its entrance's look, held there through its delay.
        let raw = en.raw(c.enter)
        if raw < 1 {
            moving = true
            let k = en.ease.at(max(raw, 0))
            n.alpha *= lerp(en.fade, 1, k)
            n.tf.tx[0] += (1 - k) * en.x
            n.tf.ty[0] += (1 - k) * en.y
            n.tf.rotate += (1 - k) * en.rotate
            let s = lerp(en.scale, 1, k)
            n.tf.scale = [n.tf.scale[0] * s, n.tf.scale[1] * s]
        }
    }
    return n
}

/// A group the ops are in, at this frame.
private struct Level {
    var keys: ([WKey], Double, WEase)?
    /// From its space to the drawing's, in 3D, with the perspective it's seen in.
    var m: WM4
    /// The same without what turns in 3D, which tells a mirror from a back.
    var flat: [Double]
    /// The perspective it gives what turns inside it, and where the eye is over.
    var gives: (Double, [Double])?
    /// Whether it faces away with its back hidden, so nothing in it is drawn.
    var hidden: Bool
}

/// A path's look through the animations of the groups it's in, the nearest first: its
/// shape, how much of its stroke is drawn, its fill and its stroke.
private func keyed(_ d: [WSeg], _ look: WPathLook, _ levels: [Level], _ shade: @escaping (WColor) -> [Double]) -> ([WSeg], WPathLook) {
    var (d2, draw, fill, stroke): ([WSeg]?, Double?, WColor?, WColor?) = (nil, nil, nil, nil)
    /// A paint through the keyframes, from the path's own colour where they don't say it.
    func paint(_ keys: [WKey], _ p: Double, _ e: WEase, _ get: (WKey) -> WColor?, _ own: WInk?) -> WColor? {
        guard keys.contains(where: { get($0) != nil }) else { return nil }
        let mine: [Double]
        if case .color(let c)? = own { mine = shade(c) } else { mine = [0, 0, 0, 0] }
        return keyTrack(keys, { get($0).map(shade) }, own: mine, p, e, mixRGBA).map { .rgba(packed($0)) }
    }
    for l in levels.reversed() {
        guard let k = l.keys else { continue }
        let (keys, p, e) = k
        if d2 == nil && keys.contains(where: { $0.d != nil }) {
            d2 = keyTrack(keys, { $0.d }, own: d, p, e, blendSegs)
        }
        if draw == nil { draw = keyTrack(keys, { $0.draw }, own: look.draw, p, e, lerp) }
        if fill == nil { fill = paint(keys, p, e, { $0.fill }, look.fill) }
        if stroke == nil { stroke = paint(keys, p, e, { $0.stroke }, look.stroke) }
    }
    var out = look
    if let draw { out.draw = draw }
    if let fill { out.fill = .color(fill) }
    if let stroke { out.stroke = .color(stroke) }
    return (d2 ?? d, out)
}

private func ellipse(_ cx: Double, _ cy: Double, _ r: Double) -> [WSeg] {
    let k: Double = 0.5522848 * r
    let (l, rt, t, b): (Double, Double, Double, Double) = (cx - r, cx + r, cy - r, cy + r)
    let (kl, kr, kt, kb): (Double, Double, Double, Double) = (cx - k, cx + k, cy - k, cy + k)
    var out: [WSeg] = [.m(rt, cy)]
    out.append(.c(rt, kb, kr, b, cx, b))
    out.append(.c(kl, b, l, kb, l, cy))
    out.append(.c(l, kt, kl, t, cx, t))
    out.append(.c(kr, t, rt, kt, rt, cy))
    out.append(.z)
    return out
}

/// The upright box round `r` (x, y, w, h) through `m`.
private func bounds(_ m: WM4, _ r: [Double]) -> [Double] {
    let pts = [project(m, r[0], r[1]), project(m, r[0] + r[2], r[1]), project(m, r[0], r[1] + r[3]), project(m, r[0] + r[2], r[1] + r[3])]
    let xs = pts.map(\.0), ys = pts.map(\.1)
    let (x0, y0) = (xs.min() ?? 0, ys.min() ?? 0)
    return [x0, y0, (xs.max() ?? 0) - x0, (ys.max() ?? 0) - y0]
}

/// An op in a group's plane as it shows in the drawing's, through `m`.
private func projected(_ op: WOp, _ m: WM4) -> [WOp] {
    switch op {
    case .path(let d, var look):
        var k = 1.0
        if case .m(let x, let y)? = d.first { k = spread(m, x, y) }
        look.sw *= k
        look.dash = look.dash.map { $0 * k }
        return [.path(projected(d, m), look)]
    case .text(let words, var t):
        let k = spread(m, t.x, t.y)
        (t.x, t.y) = project(m, t.x, t.y)
        t.size *= k
        return [.text(words, t)]
    case .dots(let b), .rects(let b):
        var dots = false
        if case .dots = op { dots = true }
        let per = dots ? 3 : 4
        var out: [WOp] = []
        for i in 0..<(b.list.count / per) {
            let v = Array(b.list[i * per..<(i + 1) * per])
            let ink: WInk = b.fills.isEmpty ? (b.fill ?? .color(.current)) : .color(b.fills[min(i, b.fills.count - 1)])
            var d: [WSeg]
            if dots {
                d = ellipse(v[0], v[1], v[2])
            } else {
                let (x0, y0): (Double, Double) = (v[0], v[1])
                let (x1, y1): (Double, Double) = (v[0] + v[2], v[1] + v[3])
                d = [.m(x0, y0), .l(x1, y0), .l(x1, y1), .l(x0, y1), .z]
            }
            out.append(.path(projected(d, m), WPathLook(fill: ink, stroke: nil, sw: 1, dash: [], cap: "", join: "", evenOdd: false, alpha: b.alpha, fx: b.fx)))
        }
        return out
    case .image(var i):
        i.r = bounds(m, i.r)
        return [.image(i)]
    case .tiles(var t):
        t.at = bounds(m, t.at)
        return [.tiles(t)]
    case .pixels(var px):
        px.at = bounds(m, px.at)
        return [.pixels(px)]
    default:
        return [op]
    }
}

/// A drawing's `ops` as they are at this frame. `keyframes` are the view's; `persp` is
/// the drawing's own perspective (its node's), in its units, the eye over `eye`; `still`
/// holds everything as it is when the system asks for less motion; `shade` shows a colour,
/// for keyframes that change one; and `clock` says how far along each moving group is.
func weftFrame(_ ops: [WOp], keyframes: [String: [WKey]], persp: Double, eye: [Double], still: Bool, shade: @escaping (WColor) -> [Double], clock: (WMotion) -> WGroupClock) -> (ops: [WOp], moving: Bool) {
    var moving = false
    var deep = false
    var nows: [Now?] = []
    for op in ops {
        guard case .push(_, _, _, _, let motion) = op else { continue }
        var n: Now?
        if let motion { n = now(motion, keyframes, clock(motion), still, &moving) }
        if let n, n.tf.turns3D || n.tf.persp > 0 { deep = true }
        nows.append(n)
    }
    var out: [WOp] = []
    out.reserveCapacity(ops.count)
    var levels = [Level(keys: nil, m: one, flat: [1, 0, 0, 1, 0, 0], gives: persp > 0 ? (persp, eye) : nil, hidden: false)]
    var pushes = 0
    for op in ops {
        let top = levels[levels.count - 1]
        switch op {
        case .push(let m, let clip, let alpha, let fx, let motion):
            let n = pushes < nows.count ? nows[pushes] : nil
            pushes += 1
            var tf = WTf()
            var (a, o): (Double, [Double]) = (1, [0, 0])
            if let n, let motion { (tf, a, o) = (n.tf, n.alpha, motion.origin) }
            let own = mul(deepen(m), local(tf, o))
            let seenIn = top.gives.map { mul(top.m, seen($0.0, $0.1)) } ?? top.m
            var plane = tf
            (plane.rx, plane.ry, plane.tz) = (0, 0, 0)
            let flat = times(top.flat, times(m, flatten(local(plane, o))))
            let whole = mul(seenIn, own)
            // Facing away: its plane shows mirrored where, flat, it wouldn't be.
            let det: Double = flat[0] * flat[3] - flat[1] * flat[2]
            let away = !tf.backface && facing(whole, o) * det < 0
            levels.append(Level(keys: n?.keys, m: whole, flat: flat, gives: tf.persp > 0 ? (tf.persp, o) : nil, hidden: top.hidden || away))
            if top.hidden || away { continue }
            // In 3D its clip, in the group's plane, is projected as what's in it is.
            let shownClip: [WSeg]? = deep ? clip.map { projected($0, whole) } : clip
            out.append(.push(m: deep ? [1, 0, 0, 1, 0, 0] : flatten(own), clip: shownClip, alpha: alpha * a, fx: fx))
        case .pop:
            if levels.count > 1, !levels.removeLast().hidden { out.append(.pop) }
        default:
            if top.hidden { continue }
            var o = op
            if case .path(let d, let look) = op {
                let (d2, look2) = keyed(d, look, levels, shade)
                o = .path(d2, look2)
            }
            if deep { out.append(contentsOf: projected(o, top.m)) } else { out.append(o) }
        }
    }
    return (out, moving)
}
