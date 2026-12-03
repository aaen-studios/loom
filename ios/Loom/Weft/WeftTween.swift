import SwiftUI

// What moves a view's nodes when its tree changes (docs/weft-spec.md, "Transforms and
// motion"), as desktop/src/weft/draw.rs has it: a change eased as the node's `tr` says,
// a node with `layout` easing to its new place, and what left with an exit drawn where it
// was until its exit has played. Worked out here frame by frame, the same in every app.

/// What a node's change eases: its colours as they show, opacity and transform.
struct WSnap: Equatable {
    var fg: [Double]?
    /// Its paint when that's a colour, or none, which is clear.
    var bg: [Double]?
    /// Whether its paint is a gradient, which doesn't ease.
    var rich = false
    var bc: [Double]?
    var opacity: Double
    var tf: WTf

    @MainActor
    init(_ s: WStyle, _ ctx: WCtx) {
        let ink = { (c: WColor) in rgba(ctx.theme.color(c, ctx.text.fg), dark: ctx.theme.dark) }
        fg = s.fg.map(ink)
        switch s.bg {
        case .color(let c)?: bg = ink(c)
        case nil: bg = nil
        default: rich = true
        }
        bc = s.bc.map(ink)
        opacity = s.opacity ?? 1
        tf = s.tf ?? WTf()
    }

    /// This one `k` of the way to `b`; with less motion, its transform is `b`'s at once.
    func mix(_ b: WSnap, _ k: Double, still: Bool) -> WSnap {
        let clear = [0.0, 0, 0, 0]
        func ink(_ x: [Double]?, _ y: [Double]?) -> [Double]? {
            if x == nil && y == nil { return nil }
            return mixRGBA(x ?? clear, y ?? clear, k)
        }
        var o = b
        if let x = fg, let y = b.fg { o.fg = mixRGBA(x, y, k) }
        o.bg = rich || b.rich ? b.bg : ink(bg, b.bg)
        o.bc = ink(bc, b.bc)
        o.opacity = lerp(opacity, b.opacity, k)
        o.tf = still ? b.tf : tf.mix(b.tf, k)
        return o
    }

    /// `s` as this has it, in what `tr` eases.
    func apply(_ s: inout WStyle, _ tr: WTr) {
        if tr.colors {
            if let c = fg { s.fg = .rgba(packed(c)) }
            if !rich { s.bg = bg.map { .color(.rgba(packed($0))) } }
            s.bc = bc.map { .rgba(packed($0)) }
        }
        if tr.opacity { s.opacity = opacity }
        if tr.transform { s.tf = tf }
    }
}

/// A node's change easing: from how it showed to how its style has it now, since `start`,
/// none for one that hasn't changed.
struct WTween {
    var from: WSnap
    var to: WSnap
    var start: Date?
    var tr: WTr

    /// How it shows at `now`, and whether it's still easing.
    func at(_ now: Date, still: Bool) -> (WSnap, Bool) {
        guard let start else { return (to, false) }
        let (k, going) = tr.k(now.timeIntervalSince(start) * 1000)
        return going ? (from.mix(to, k, still: still), true) : (to, false)
    }
}

/// A node's width and height easing, as the box it's in lays it out: pixels to pixels,
/// or a fraction to a fraction.
struct WResize {
    var from: [WLen?]
    var to: [WLen?]
    var start: Date?
    var tr: WTr

    func at(_ now: Date, still: Bool) -> ([WLen?], Bool) {
        guard let start, !still else { return (to, false) }
        let (k, going) = tr.k(now.timeIntervalSince(start) * 1000)
        if !going { return (to, false) }
        let mixed = zip(from, to).map { a, b -> WLen? in
            switch (a, b) {
            case (.px(let x)?, .px(let y)?): return .px(lerp(x, y, k))
            case (.pct(let x)?, .pct(let y)?): return .pct(lerp(x, y, k))
            default: return b
            }
        }
        return (mixed, true)
    }
}

/// A node's move to its new place with `layout`, as CSS's FLIP: where it was in the box it
/// moves in, and how far from where it's laid out it showed when the move began.
@MainActor
final class WFlip {
    var at: CGPoint?
    var turn = 0
    var from = CGSize.zero
    var start: Date?
    /// Whether the move it drew last had ended, so the view is drawn again once to stop.
    var idle = true

    /// How far from where it's laid out it shows at `now`, and whether it's still moving.
    func offset(_ now: Date, _ tr: WTr) -> (CGSize, Bool) {
        guard let start else { return (.zero, false) }
        let (k, going) = tr.k(now.timeIntervalSince(start) * 1000)
        if !going { return (.zero, false) }
        return (CGSize(width: from.width * (1 - k), height: from.height * (1 - k)), true)
    }

    /// Laid out at `p` in the box it moves in, the tree having changed `turn` times:
    /// whether a change of the tree moved it, which starts a move from where it showed.
    func place(_ p: CGPoint, turn: Int, now: Date, tr: WTr, still: Bool) -> Bool {
        var moved = false
        if let was = at, turn != self.turn, !still, abs(was.x - p.x) > 0.5 || abs(was.y - p.y) > 0.5 {
            let (shown, _) = offset(now, tr)
            from = CGSize(width: shown.width + was.x - p.x, height: shown.height + was.y - p.y)
            start = now
            moved = true
        }
        at = p
        self.turn = turn
        return moved
    }
}

/// Where a node that leaves with an exit was, in the view, and what it took from the boxes
/// around it, as it was drawn last.
struct WWas {
    var at: CGRect?
    var text: WText
    var persp: Double
}

/// A node that left the tree, drawn where it was until its exit has played.
struct WGhost: Identifiable {
    var node: WNode
    var exit: WEnter
    var at: CGRect
    var text: WText
    var persp: Double
    var start: Date
    var id: String { node.id }

    /// How far through its exit it is at `now`, eased, or none once it has played.
    func k(_ now: Date) -> Double? {
        let raw = exit.raw(now.timeIntervalSince(start) * 1000)
        return raw >= 1 ? nil : exit.ease.at(min(max(raw, 0), 1))
    }
}

/// The nodes that left `old` for a tree whose ids are `ids` with an exit, outermost first:
/// one inside a node that leaves with an exit goes with it.
func goneWithExits(_ old: WNode, _ ids: Set<String>) -> [WNode] {
    if !ids.contains(old.id) && old.s.exit != nil { return [old] }
    var kids = old.c
    if case .table(_, let rows, _, _, _) = old.kind { kids += rows.flatMap(\.cells).flatMap(\.c) }
    return kids.flatMap { goneWithExits($0, ids) }
}

/// How long each child of `n` and below that hasn't entered yet waits after its siblings
/// that enter with it, `stagger` ms each, by id, into `out`.
func staggered(_ n: WNode, _ entered: [String: Date], _ out: inout [String: Double]) {
    var rank = 0.0
    for k in n.c {
        if let e = k.s.enter, e.stagger > 0, entered[k.id] == nil {
            out[k.id] = rank * e.stagger
            rank += 1
        }
        staggered(k, entered, &out)
    }
    if case .table(_, let rows, _, _, _) = n.kind {
        for k in rows.flatMap(\.cells).flatMap(\.c) { staggered(k, entered, &out) }
    }
}

/// A node as it's drawn while it leaves: its own style without what moves it in, its
/// motion or anything else that would play again.
func ghostly(_ n: WNode) -> WNode {
    var g = n
    g.s.enter = nil
    g.s.exit = nil
    g.s.tr = nil
    g.s.anim = nil
    for i in g.v.indices {
        g.v[i].s.enter = nil
        g.v[i].s.exit = nil
        g.v[i].s.tr = nil
        g.v[i].s.anim = nil
    }
    g.press = nil
    g.ptr = nil
    g.keys = nil
    g.tip = nil
    g.burst = nil
    g.on = nil
    g.fx = nil
    g.c = g.c.map(ghostly)
    return g
}

/// `s` moved `k` of the way to how an entrance or exit `e` has it: shifted, turned, scaled
/// and blurred.
func enteredBy(_ s: inout WStyle, _ e: WEnter, _ k: Double) {
    if k == 0 { return }
    if e.x != 0 || e.y != 0 || e.rotate != 0 || e.scale != 1 {
        var tf = s.tf ?? WTf()
        tf.tx[0] += e.x * k
        tf.ty[0] += e.y * k
        tf.rotate += e.rotate * k
        let sc = lerp(1, e.scale, k)
        tf.scale = [tf.scale[0] * sc, tf.scale[1] * sc]
        s.tf = tf
    }
    if e.blur > 0 { s.blur = (s.blur ?? 0) + e.blur * k }
}

extension WEase {
    /// As SwiftUI animates it, `ms` long: a spring as SwiftUI's of the same stiffness and
    /// damping, which settles in its own time.
    func animation(_ ms: Double) -> Animation {
        if let s = spring { return .interpolatingSpring(mass: 1, stiffness: s[0], damping: s[1]) }
        return .timingCurve(x1, y1, x2, y2, duration: ms / 1000)
    }
}

extension WeftUi {
    /// How many times the view's tree has changed, `tree` being the one drawn now, at
    /// `rev`: on a change, what left with an exit starts to leave, and what's kept for
    /// nodes no longer in it goes, so one that comes back enters again.
    func changed(_ tree: WNode, rev: Int) -> Int {
        if let l = last, l.rev == rev { return turn }
        let now = Date.now
        var ids = Set<String>()
        tree.walk { ids.insert($0.id) }
        if let old = last?.tree {
            for n in goneWithExits(old, ids) {
                guard let e = n.s.exit, let was = exits[n.id], let at = was.at else { continue }
                leaving.append(WGhost(node: ghostly(n), exit: e, at: at, text: was.text, persp: was.persp, start: now))
            }
        }
        // One back while it was leaving comes back as it is, and one whose exit has
        // played is done with.
        leaving.removeAll { ids.contains($0.node.id) || $0.k(now) == nil }
        ranks = [:]
        staggered(tree, entered, &ranks)
        entered = entered.filter { ids.contains($0.key) }
        started = started.filter { ids.contains(String($0.key.split(separator: "/", maxSplits: 1).first ?? "")) }
        tweens = tweens.filter { ids.contains($0.key) }
        sizings = sizings.filter { ids.contains($0.key) }
        flips = flips.filter { ids.contains($0.key) }
        exits = exits.filter { ids.contains($0.key) }
        last = (rev, tree)
        turn += 1
        return turn
    }

    /// Node `id`'s change easing, `to` being how its style has it now: one that changed
    /// starts from how it shows.
    func tween(_ id: String, _ to: WSnap, _ tr: WTr, still: Bool) -> WTween {
        guard var t = tweens[id] else {
            let t = WTween(from: to, to: to, start: nil, tr: tr)
            tweens[id] = t
            return t
        }
        if t.to != to {
            t = WTween(from: t.at(.now, still: still).0, to: to, start: .now, tr: tr)
            tweens[id] = t
        }
        return t
    }

    /// Node `id`'s width and height easing, `to` being as its style has them now.
    func sizing(_ id: String, _ to: [WLen?], _ tr: WTr, still: Bool) -> WResize {
        guard var t = sizings[id] else {
            let t = WResize(from: to, to: to, start: nil, tr: tr)
            sizings[id] = t
            return t
        }
        if t.to != to {
            t = WResize(from: t.at(.now, still: still).0, to: to, start: .now, tr: tr)
            sizings[id] = t
        }
        return t
    }

    /// Where node `id`, which moves with `layout`, was.
    func flip(_ id: String) -> WFlip {
        if let f = flips[id] { return f }
        let f = WFlip()
        flips[id] = f
        return f
    }

    /// Node `id`, which leaves with an exit, as it's drawn now, in what it took from the
    /// boxes around it.
    func drawn(_ id: String, text: WText, persp: Double) {
        exits[id, default: WWas(at: nil, text: text, persp: persp)].text = text
        exits[id]?.persp = persp
    }

    /// Draws again what moves once something that moved has stopped, so it stops being
    /// drawn each frame.
    func rest() {
        DispatchQueue.main.async { self.settled &+= 1 }
    }
}

/// A node that moves with `layout`, easing to its new place when what's around it moves
/// it, and one that leaves with an exit, noting where it is as it's drawn.
struct WMoved: ViewModifier {
    let node: WNode
    let s: WStyle
    let ctx: WCtx

    func body(content: Content) -> some View {
        let (ui, id) = (ctx.ui, node.id)
        if s.exit != nil { ui.drawn(id, text: ctx.text, persp: ctx.persp) }
        return Group {
            if let tr = s.tr, tr.layout {
                let flip = ui.flip(id)
                let _ = ui.settled
                let (turn, still, space) = (ctx.turn, ctx.still, ctx.space)
                TimelineView(.animation(paused: !flip.offset(.now, tr).1)) { tl in
                    let (off, going) = flip.offset(tl.date, tr)
                    let _ = WMoved.settle(flip, going, ui)
                    content
                        .coordinateSpace(.named(WCtx.space(id)))
                        .offset(off)
                }
                .onGeometryChange(for: CGPoint.self) { $0.frame(in: .named(space)).origin } action: { p in
                    if flip.place(p, turn: turn, now: .now, tr: tr, still: still) { ui.settled &+= 1 }
                }
            } else {
                content
            }
        }
        .modifier(WExitSpot(id: id, on: s.exit != nil, ui: ui))
    }

    /// Notes whether `flip` still moves, drawing the view again once it stops.
    @MainActor
    private static func settle(_ flip: WFlip, _ going: Bool, _ ui: WeftUi) -> Bool {
        if going {
            flip.idle = false
        } else if !flip.idle {
            flip.idle = true
            ui.rest()
        }
        return going
    }
}

/// Where a node that leaves with an exit is in the view, noted as it's laid out.
struct WExitSpot: ViewModifier {
    let id: String
    let on: Bool
    let ui: WeftUi

    func body(content: Content) -> some View {
        if on {
            let (ui, id) = (ui, id)
            content.onGeometryChange(for: CGRect.self) { $0.frame(in: .named(WCtx.root)) } action: { r in
                ui.exits[id]?.at = r
            }
        } else {
            content
        }
    }
}

/// What's leaving the view, each drawn where it was, over the rest, as far through its
/// exit as it is.
struct WGhosts: View {
    let ctx: WCtx

    var body: some View {
        let ui = ctx.ui
        let _ = ui.settled
        let going = ui.leaving.contains { $0.k(.now) != nil }
        TimelineView(.animation(paused: !going)) { tl in
            let shown = WGhosts.shown(ui, at: tl.date, going: going)
            ZStack(alignment: .topLeading) {
                ForEach(shown.indices, id: \.self) { i in
                    let (g, k) = shown[i]
                    WNodeView(node: ghost(g, k), ctx: ghostCtx(g))
                        .frame(width: g.at.width, height: g.at.height)
                        .offset(x: g.at.minX, y: g.at.minY)
                        .id(g.id)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    /// What's still leaving at `now`, each with how far through its exit it is; once
    /// nothing is, the view is drawn again to stop.
    @MainActor
    private static func shown(_ ui: WeftUi, at now: Date, going: Bool) -> [(WGhost, Double)] {
        let shown = ui.leaving.compactMap { g in g.k(now).map { (g, $0) } }
        if going && shown.isEmpty { ui.rest() }
        return shown
    }

    /// The node as it shows `k` of the way through its exit: with less motion, it only
    /// fades, all the way.
    private func ghost(_ g: WGhost, _ k: Double) -> WNode {
        var n = g.node
        n.s.w = .full
        n.s.h = .full
        n.s.abs = nil
        n.s.inset = nil
        n.s.m = nil
        let fade = ctx.still ? 0 : g.exit.fade
        n.s.opacity = (n.s.opacity ?? 1) * lerp(1, fade, k)
        if !ctx.still { enteredBy(&n.s, g.exit, k) }
        return n
    }

    private func ghostCtx(_ g: WGhost) -> WCtx {
        var c = ctx
        c.text = g.text
        c.persp = g.persp
        c.column = true
        return c
    }
}
