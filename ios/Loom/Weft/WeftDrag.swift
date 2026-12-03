import SwiftUI
import UIKit

// Dragging in a view (docs/weft-ir.md, "Dragging"), as desktop/src/weft/draw/drag.rs has
// it: a long press lifts a sortable box's child, or a node with `drag`, with a tap of
// haptics; its copy follows the finger, a little bigger, with a shadow. A sortable box's
// other children ease aside to leave a gap where it would go, and a box taking its group
// lights under it. Let go, it eases into the gap or onto the box, and the instance or
// the view's logic hears of it; the new order shows until a tree comes.

/// How long a let-go's new order, or a dropped node's fade, shows while no tree comes.
private let holdSeconds = 3.0

/// What's lifted now: the node, drawn as a copy where the finger has it, the context it
/// was drawn in, and where it was in the view; for a sortable box's child, the box, its
/// children and where each was, and the place it would go now; for a node with `drag`,
/// its group and the box taking it lit under the finger.
struct WLift {
    var id: String
    var copy: WNode
    var ctx: WCtx
    var frame: CGRect
    var box: String?
    var sort: WSortTo?
    var kids: [String] = []
    /// All the box's children, the hidden too, whose places the instance counts.
    var all: [String] = []
    var rects: [CGRect] = []
    var across = false
    var grid = false
    /// How far the gap moves a child stepping aside: the lifted one and the gap after it.
    var step: CGFloat = 0
    var from = 0
    var to = 0
    var group: String?
    var lit: String?
    /// Let go, and easing to where it goes.
    var settling = false

    /// `n` as its copy is drawn: nothing in it dragged, sorted or dropped on.
    static func still(_ n: WNode) -> WNode {
        var c = n
        c.sort = nil
        c.drag = nil
        c.takes = nil
        c.menu = nil
        c.c = c.c.map(still)
        return c
    }

    /// The place its copy, moved by `move`, would go among the box's children.
    func place(_ move: CGSize) -> Int {
        let c = CGPoint(x: frame.midX + move.width, y: frame.midY + move.height)
        if grid {
            let near = rects.indices.min { a, b in
                hypot(rects[a].midX - c.x, rects[a].midY - c.y) < hypot(rects[b].midX - c.x, rects[b].midY - c.y)
            }
            return near ?? from
        }
        return rects.indices.filter { i in i != from && (across ? rects[i].midX < c.x : rects[i].midY < c.y) }.count
    }

    /// How far child `i` steps aside for the gap.
    func shift(_ i: Int) -> CGSize {
        guard i != from, rects.indices.contains(i) else { return .zero }
        let up = from < to && i > from && i <= to
        let down = to < from && i >= to && i < from
        guard up || down else { return .zero }
        if grid {
            let r = rects[up ? i - 1 : i + 1]
            return CGSize(width: r.minX - rects[i].minX, height: r.minY - rects[i].minY)
        }
        let d = up ? -step : step
        return across ? CGSize(width: d, height: 0) : CGSize(width: 0, height: d)
    }

    /// How far its copy moves to sit in the gap.
    var slot: CGSize {
        guard rects.indices.contains(from), rects.indices.contains(to) else { return .zero }
        if grid || to == from {
            return CGSize(width: rects[to].minX - frame.minX, height: rects[to].minY - frame.minY)
        }
        let (q, r) = (rects[from], rects[to])
        let off = from < to ? (across ? r.maxX - q.maxX : r.maxY - q.maxY) : (across ? r.minX - q.minX : r.minY - q.minY)
        return across ? CGSize(width: off, height: 0) : CGSize(width: 0, height: off)
    }
}

extension WeftUi {
    /// Lifts `kid`, drawn with `ctx` in `box` (styled `s`, its children shown as `shown`),
    /// where it is now.
    func grab(_ kid: WNode, box: WNode, s: WStyle, shown: [WNode], ctx: WCtx) {
        guard lift == nil, let frame = spots[kid.id] else { return }
        var l = WLift(id: kid.id, copy: WLift.still(ghostly(kid)), ctx: ctx, frame: frame)
        if let sort = box.sort {
            // A new order that shows before its tree comes waits for it: its places now
            // aren't the instance's.
            if let h = held, h.box == box.id, h.turn == turn, Date.now.timeIntervalSince(h.at) < holdSeconds { return }
            l.box = box.id
            l.sort = sort
            l.kids = shown.map(\.id)
            l.all = box.c.map(\.id)
            l.rects = l.kids.map { spots[$0] ?? .zero }
            l.grid = s.display == "grid"
            l.across = !l.grid && (s.dir == "row" || s.dir == "row-rev" || (s.display == "flex" && s.dir == nil))
            l.from = l.kids.firstIndex(of: kid.id) ?? 0
            l.to = l.from
            var gap: CGFloat = 0
            if l.rects.count > 1 {
                gap = max(l.across ? l.rects[1].minX - l.rects[0].maxX : l.rects[1].minY - l.rects[0].maxY, 0)
            }
            l.step = (l.across ? frame.width : frame.height) + gap
        } else if let g = kid.drag {
            l.group = g
        } else {
            return
        }
        liftMove = .zero
        lift = l
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
    }

    /// The finger moved the lifted copy by `move`, and is at `at`.
    func liftMoved(_ move: CGSize, at: CGPoint) {
        guard var l = lift, !l.settling else { return }
        liftMove = move
        if l.sort != nil {
            let to = l.place(move)
            if to != l.to {
                l.to = to
                lift = l
            }
        } else if let g = l.group {
            // The smallest box of its group under the finger.
            let under = drops.filter { $0.value.group == g && $0.key != l.id }
                .compactMap { id, _ in spots[id].map { (id, $0) } }
                .filter { $0.1.contains(at) }
                .min { $0.1.width * $0.1.height < $1.1.width * $1.1.height }?.0
            if under != l.lit {
                l.lit = under
                lift = l
            }
        }
    }

    /// The lifted one let go: it eases into its gap, onto the box lit under it, or back.
    func letGo(still: Bool) {
        guard var l = lift, !l.settling else { return }
        l.settling = true
        lift = l
        let ease: Animation? = still ? nil : .easeOut(duration: 0.15)
        if let sort = l.sort, let box = l.box {
            settleLift(to: l.slot, ease) { [self] in
                // Its places among all the box's children, the hidden too, as the instance
                // counts them: from its own, to the one it was let go at.
                if l.to != l.from, let from = l.all.firstIndex(of: l.kids[l.from]), let to = l.all.firstIndex(of: l.kids[l.to]) {
                    var order = l.all
                    let moved = order.remove(at: from)
                    order.insert(moved, at: min(to, order.count))
                    held = (box, order, turn, .now)
                    act(sort.act(box, from: from, to: to))
                    redrawAfterHold()
                }
            }
        } else if let onto = l.lit, let a = drops[onto]?.act(onto, dragged: l.id) {
            faded = (l.id, turn, .now)
            act(a)
            redrawAfterHold()
            withAnimation(ease) { lift = nil }
        } else {
            settleLift(to: .zero, still ? nil : .easeOut(duration: 0.2)) {}
        }
    }

    /// The lift put back, as the system taking the touch away does.
    func dropLift(still: Bool) {
        guard let l = lift, !l.settling else { return }
        var put = l
        put.settling = true
        put.to = put.from
        put.lit = nil
        lift = put
        settleLift(to: .zero, still ? nil : .easeOut(duration: 0.2)) {}
    }

    /// Eases the copy to `move`, then lets it go, with `then` first.
    private func settleLift(to move: CGSize, _ ease: Animation?, then: @escaping () -> Void) {
        let done = { [self] in
            then()
            var t = Transaction()
            t.disablesAnimations = true
            withTransaction(t) {
                lift = nil
                liftMove = .zero
            }
        }
        guard let ease else {
            liftMove = move
            done()
            return
        }
        withAnimation(ease) { liftMove = move } completion: { done() }
    }

    private func redrawAfterHold() {
        DispatchQueue.main.asyncAfter(deadline: .now() + holdSeconds) { [weak self] in self?.settled &+= 1 }
    }

    /// `shown`, the children of `box`, in the order a let-go left them while that shows.
    func order(_ box: WNode, _ shown: [WNode]) -> [WNode] {
        guard box.sort != nil, let h = held, h.box == box.id else { return shown }
        let _ = settled
        guard h.turn == turn, Date.now.timeIntervalSince(h.at) < holdSeconds else { return shown }
        let byId = Dictionary(shown.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
        let out = h.order.compactMap { byId[$0] }
        return out.count == shown.count ? out : shown
    }

    /// How opaque node `id` is while dragged: gone from its place while its copy sorts,
    /// faint while it's dragged to a box and once it's dropped, until a tree comes.
    func dragOpacity(_ id: String) -> Double {
        if let l = lift, l.id == id { return l.sort != nil ? 0 : 0.35 }
        if let f = faded, f.id == id, f.turn == turn, Date.now.timeIntervalSince(f.at) < holdSeconds { return 0.35 }
        return 1
    }
}

/// A box's child that can be lifted, or a box that takes what's dragged: noted where it
/// is, stepping aside for a gap, faint while it's dragged, and lifted by a long press.
struct WDragKid: ViewModifier {
    let kid: WNode
    let box: WNode
    let s: WStyle
    let shown: [WNode]
    let index: Int
    let ctx: WCtx
    @GestureState private var holding = false

    func body(content: Content) -> some View {
        let ui = ctx.ui
        let sorts = box.sort != nil
        let grabs = (sorts || kid.drag != nil) && !kid.disabled
        if !grabs && kid.takes == nil {
            content
        } else {
            let (id, still) = (kid.id, ctx.still)
            let shift = sorts ? (ui.lift.map { $0.box == box.id ? $0.shift(index) : .zero } ?? .zero) : .zero
            content
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(WCtx.root)) } action: { r in ui.spots[id] = r }
                .onAppear { if let t = kid.takes { ui.drops[id] = t } }
                .onDisappear {
                    ui.drops[id] = nil
                    ui.spots[id] = nil
                }
                .opacity(grabs ? ui.dragOpacity(id) : 1)
                .offset(shift)
                .animation(still ? nil : .easeOut(duration: 0.2), value: shift)
                .gesture(lifting(ui, still), including: grabs ? .all : .subviews)
                .accessibilityActions {
                    if sorts && grabs, let to = box.sort {
                        // Places among all the box's children, as the instance counts them.
                        let at = { (i: Int) in box.c.firstIndex { $0.id == shown[i].id } ?? i }
                        if index > 0 {
                            Button("Move up") { ui.act(to.act(box.id, from: at(index), to: at(index - 1))) }
                        }
                        if index < shown.count - 1 {
                            Button("Move down") { ui.act(to.act(box.id, from: at(index), to: at(index + 1))) }
                        }
                    }
                }
                .onChange(of: holding) { _, on in
                    // The system took the touch away before it was let go.
                    if !on, ui.lift?.id == id, ui.lift?.settling == false { ui.dropLift(still: still) }
                }
        }
    }

    private func lifting(_ ui: WeftUi, _ still: Bool) -> some Gesture {
        LongPressGesture(minimumDuration: 0.3)
            .sequenced(before: DragGesture(minimumDistance: 0, coordinateSpace: .named(WCtx.root)))
            .updating($holding) { v, state, _ in
                if case .second(true, _) = v { state = true }
            }
            .onChanged { v in
                guard case .second(true, let d) = v else { return }
                if ui.lift == nil { ui.grab(kid, box: box, s: s, shown: shown, ctx: ctx) }
                if let d, ui.lift?.id == kid.id { ui.liftMoved(d.translation, at: d.location) }
            }
            .onEnded { v in
                guard case .second(true, let d) = v, ui.lift?.id == kid.id else { return }
                // Where the finger was let go, which a last change may not have said.
                if let d { ui.liftMoved(d.translation, at: d.location) }
                ui.letGo(still: still)
            }
    }
}

/// The lifted copy, over the view where the finger has it: a little bigger, with a
/// shadow.
struct WLifted: View {
    let ui: WeftUi
    let dark: Bool

    var body: some View {
        ZStack(alignment: .topLeading) {
            if let l = ui.lift {
                let m = ui.liftMove
                WNodeView(node: l.copy, ctx: l.ctx)
                    .frame(width: l.frame.width, height: l.frame.height)
                    .scaleEffect(l.settling && l.sort != nil ? 1 : 1.02)
                    .shadow(color: .black.opacity(dark ? 0.55 : 0.14), radius: 12, y: 10)
                    .shadow(color: .black.opacity(dark ? 0.4 : 0.08), radius: 3, y: 2)
                    .offset(x: l.frame.minX + m.width, y: l.frame.minY + m.height)
                    .transition(.opacity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

extension WStyle {
    /// As a box taking what's dragged lights under it: a ring of the agent's colour inside
    /// it, its paint a little of that colour, and what's in it where it was.
    func lit(_ theme: WTheme, fg: Color) -> WStyle {
        var s = self
        let accent = WColor.token("accent", 1)
        let ink = { (c: WColor?) -> [Double]? in c.map { rgba(theme.color($0, fg), dark: theme.dark) } }
        s.bg = mixPaint(s.bg ?? .color(.transparent), .color(accent), 0.09, ink)
        let was = s.bw ?? [0, 0, 0, 0]
        let p = s.p ?? [0, 0, 0, 0]
        s.p = (0..<4).map { max(p[$0] + was[$0] - 2, 0) }
        s.bw = [2, 2, 2, 2]
        s.bc = accent
        return s
    }
}
