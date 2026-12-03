import SwiftUI

// A view's particles (docs/weft-ir.md, "Particles"): what an `emit` says, and the particles
// it throws, moved each frame at the display's rate, with the same numbers as the desktop's
// (desktop/src/weft/particles.rs) and the web's, so a view's confetti flies alike in each
// app. Nothing here is the view's: its logic says when to burst, and this only moves what
// it threw.

/// What an `emit` says, with what it leaves out as the instance starts it. Each pair is
/// `[from, to]`, picked from for each particle.
struct WEmit: Equatable, Sendable {
    /// The most particles alive in one view.
    static let most = 2000
    /// The most points particles fly past their box.
    static let spillMost = 240.0
    /// The longest step one frame moves them, so a slow frame doesn't throw them far.
    static let stepMost = 0.05

    enum Shape: String, Sendable { case rect, circle, triangle, line, star }

    var count: Int
    var rate: Double
    var x, y, angle, speed, gravity, wind, drag, wobble, spin, life, size, fade: [Double]
    var shape: [Shape]
    var colors: [WColor]
    var shrink: Bool

    init(_ v: JSON) {
        func span(_ k: String, _ or: [Double]) -> [Double] {
            let a = v[k].array
            if a.count == 2, let p = a[0].double, let q = a[1].double, p.isFinite, q.isFinite { return [p, q] }
            if let n = v[k].double, n.isFinite { return [n, n] }
            return or
        }
        func most(_ k: String, _ or: Double) -> Double { min(max(v[k].double.flatMap { $0.isFinite ? $0 : nil } ?? or, 0), Double(Self.most)) }
        func listed(_ k: String) -> [JSON] { v[k].string != nil ? [v[k]] : v[k].array }
        count = Int(most("count", 80))
        rate = most("rate", 0)
        x = span("x", [0.5, 0.5])
        y = span("y", [0.5, 0.5])
        angle = span("angle", [0, 360])
        speed = span("speed", [100, 300])
        gravity = span("gravity", [0, 0])
        wind = span("wind", [0, 0])
        drag = span("drag", [0, 0])
        wobble = span("wobble", [0, 0])
        spin = span("spin", [0, 0])
        life = span("life", [1, 2])
        size = span("size", [4, 8])
        fade = span("fade", [0.3, 0.3])
        shape = listed("shape").compactMap { $0.string.flatMap(Shape.init(rawValue:)) }
        if shape.isEmpty { shape = [.circle] }
        colors = listed("colors").compactMap(WColor.init)
        if colors.isEmpty { colors = [.token("accent", 1)] }
        shrink = v["shrink"].bool == true
    }
}

/// One particle, in its box's points from its top left.
struct WParticle {
    var x, y, vx, vy, g, wind, drag, wob, sway, phase, rot, spin, age, life, size, fade: Double
    var shape: WEmit.Shape
    var ink: Int
}

/// A particles node's particles, kept by its id while the view is on screen.
@MainActor
final class WParticles {
    var parts: [WParticle] = []
    private var seed: UInt32
    private var carry = 0.0
    /// Its `burst` as it was last drawn, once it has been.
    private var last: String??
    /// Whether a burst waits to be thrown.
    var due = false
    private var warmed = false
    private var at: Date?
    /// Whether it stopped moving and the view was told.
    var idle = false

    init(_ id: String) {
        var h: UInt32 = 2_166_136_261
        for c in id.utf16 { h = (h ^ UInt32(c)) &* 16_777_619 }
        seed = h
    }

    /// Its `burst` as the tree has it now: a change bursts it, not the first sight of it.
    func saw(_ burst: String?) {
        if let had = last, had != burst { due = true }
        last = .some(burst)
    }

    private func rand() -> Double {
        seed = seed &+ 0x6d2b_79f5
        var t = seed
        t = (t ^ (t >> 15)) &* (t | 1)
        t ^= t &+ ((t ^ (t >> 7)) &* (t | 61))
        return Double(t ^ (t >> 14)) / 4_294_967_296
    }

    private func pick(_ v: [Double]) -> Double { v[0] + (v[1] - v[0]) * rand() }

    private func spawn(_ e: WEmit, _ w: Double, _ h: Double) -> WParticle {
        let a = pick(e.angle) * .pi / 180, v = pick(e.speed)
        let x = pick(e.x) * w, y = pick(e.y) * h
        let g = pick(e.gravity), wind = pick(e.wind), drag = min(max(pick(e.drag), 0), 1), wob = pick(e.wobble)
        let sway = 0.6 + 0.8 * rand(), phase = rand() * .pi * 2, rot = rand() * 360, spin = pick(e.spin)
        let life = max(pick(e.life), 0.05), size = pick(e.size), fade = min(max(pick(e.fade), 0), 1)
        let shape = e.shape[min(Int(rand() * Double(e.shape.count)), e.shape.count - 1)]
        let ink = min(Int(rand() * Double(e.colors.count)), e.colors.count - 1)
        return WParticle(x: x, y: y, vx: cos(a) * v, vy: sin(a) * v, g: g, wind: wind, drag: drag, wob: wob, sway: sway, phase: phase,
                         rot: rot, spin: spin, age: 0, life: life, size: size, fade: fade, shape: shape, ink: ink)
    }

    private func burst(_ e: WEmit, _ w: Double, _ h: Double, others: Int) {
        let room = max(WEmit.most - others - parts.count, 0)
        for _ in 0..<min(e.count, room) { parts.append(spawn(e, w, h)) }
    }

    private func stream(_ e: WEmit, _ dt: Double, _ w: Double, _ h: Double, others: Int) {
        guard e.rate > 0 else { return }
        carry += e.rate * dt
        while carry >= 1 {
            carry -= 1
            if others + parts.count < WEmit.most { parts.append(spawn(e, w, h)) }
        }
    }

    private func step(_ dt: Double, _ w: Double, _ h: Double, spill: Double) {
        parts = parts.compactMap { p in
            var p = p
            p.vx += p.wind * dt
            p.vy += p.g * dt
            let k = pow(1 - p.drag, dt)
            p.vx *= k
            p.vy *= k
            p.x += p.vx * dt
            p.y += p.vy * dt
            p.rot += p.spin * dt
            p.age += dt
            let m = spill + p.size + p.wob
            let gone = p.age >= p.life || (p.y > h + m && p.vy >= 0) || (p.x < -m && p.vx <= 0) || (p.x > w + m && p.vx >= 0)
            return gone ? nil : p
        }
    }

    /// A stream's particles as they'd be had it been throwing them all along, so snow is
    /// already falling when it shows. Once.
    private func warm(_ e: WEmit, _ w: Double, _ h: Double, spill: Double, others: Int) {
        guard !warmed, e.rate > 0 else { return }
        warmed = true
        var t = 0.0
        while t < e.life[1] {
            stream(e, 1 / 30, w, h, others: others)
            step(1 / 30, w, h, spill: spill)
            t += 1 / 30
        }
    }

    func moving(_ e: WEmit) -> Bool { !parts.isEmpty || e.rate > 0 }

    /// Moves them on to `now`, in a box `w` by `h`; held still, nothing bursts and a stream
    /// shows as it would be. Says whether there's still something to move.
    func frame(_ now: Date, _ e: WEmit, _ w: Double, _ h: Double, spill: Double, others: Int, still: Bool) -> Bool {
        guard w > 0, h > 0 else { return due || e.rate > 0 }
        warm(e, w, h, spill: spill, others: others)
        if still {
            due = false
            at = nil
            return false
        }
        let dt = at.map { min(max(now.timeIntervalSince($0), 0), WEmit.stepMost) } ?? 0
        if due {
            due = false
            burst(e, w, h, others: others)
        }
        stream(e, dt, w, h, others: others)
        step(dt, w, h, spill: spill)
        let going = moving(e)
        at = going ? now : nil
        return going
    }
}

/// A particles node: its particles drawn up to `spill` past its box, taking no touch.
struct WParticlesView: View {
    let node: WNode
    let emit: WEmit
    let burst: String?
    let spill: Double
    let ctx: WCtx

    var body: some View {
        let ui = ctx.ui
        let sys = ui.particles(node.id)
        // A press's burst, or the view told they stopped, draws it again.
        let _ = ui.fxTurn
        let _ = sys.saw(burst)
        let inks = emit.colors.map { ctx.theme.color($0, ctx.text.fg) }
        let (e, spill, still, id) = (emit, spill, ctx.still, node.id)
        TimelineView(.animation(paused: still || !(sys.due || sys.moving(emit)))) { tl in
            Canvas { g, size in
                let w = size.width - 2 * spill, h = size.height - 2 * spill
                let going = sys.frame(tl.date, e, w, h, spill: spill, others: ui.alive(except: id), still: still)
                if !going, !sys.idle {
                    sys.idle = true
                    DispatchQueue.main.async { ui.fxTurn += 1 }
                } else if going {
                    sys.idle = false
                }
                for p in sys.parts { Self.paint(p, e, inks, spill, &g) }
            }
        }
        .padding(-spill)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    private static func paint(_ p: WParticle, _ e: WEmit, _ inks: [Color], _ spill: Double, _ g: inout GraphicsContext) {
        let left = p.life - p.age, fading = p.life * p.fade
        let a = fading > 0 && left < fading ? max(left / fading, 0) : 1
        let size = p.size * (e.shrink ? a : 1)
        guard size > 0, a > 0 else { return }
        let sway = p.wob != 0 ? sin(p.age * p.sway * .pi * 2 + p.phase) * p.wob : 0
        let r = size / 2
        var c = g
        c.opacity = a
        c.translateBy(x: spill + p.x + sway, y: spill + p.y)
        c.rotate(by: .degrees(p.rot))
        let ink = inks.indices.contains(p.ink) ? inks[p.ink] : .gray
        var path = Path()
        switch p.shape {
        case .rect: path.addRect(CGRect(x: -r, y: -r * 0.6, width: size, height: size * 0.6))
        case .circle: path.addEllipse(in: CGRect(x: -r, y: -r, width: size, height: size))
        case .triangle:
            path.move(to: CGPoint(x: 0, y: -r))
            path.addLine(to: CGPoint(x: r * 0.866, y: r * 0.5))
            path.addLine(to: CGPoint(x: -r * 0.866, y: r * 0.5))
            path.closeSubpath()
        case .star:
            for i in 0..<10 {
                let k = i % 2 == 1 ? r * 0.45 : r, ang = Double(i) * .pi / 5 - .pi / 2
                let q = CGPoint(x: cos(ang) * k, y: sin(ang) * k)
                if i == 0 { path.move(to: q) } else { path.addLine(to: q) }
            }
            path.closeSubpath()
        case .line:
            path.move(to: CGPoint(x: -r, y: 0))
            path.addLine(to: CGPoint(x: r, y: 0))
            c.stroke(path, with: .color(ink), style: StrokeStyle(lineWidth: max(1, size / 6), lineCap: .round))
            return
        }
        c.fill(path, with: .color(ink))
    }
}
