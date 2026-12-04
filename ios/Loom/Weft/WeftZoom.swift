import SwiftUI

// What the person does to a chart, a drawing or a picture beyond a press (docs/weft-spec.md,
// "Charts" and "Zoom"), as desktop/src/weft/zoom.rs and draw.rs have it: a tap on a chart's
// bar picks it, a pinch across it brushes a range, and a drawing or a picture zooms and pans
// here alone, at the display's rate. The instance filters, picks and works out the ticks.

/// A drawing's or a picture's zoom: how much bigger it's drawn (`s`), between the least
/// and the most its node allows, and where the part on show starts, as fractions of the
/// whole from its top left.
struct WZoom: Equatable, Sendable {
    var s = 1.0
    var x = 0.0
    var y = 0.0
    var min = 1.0
    var max = 4.0

    /// Not zoomed, at `[min, max]`: the whole of it.
    init(min: Double, max: Double) {
        self.min = Swift.min(Swift.max(min, 0.1), 1)
        self.max = Swift.max(max, self.min)
        self = kept()
    }

    /// Whether it's drawn bigger than it is, so a drag pans it.
    var zoomed: Bool { s > 1.001 }

    /// The part of `vb` on show, in its own space.
    func shown(_ vb: [Double]) -> [Double] {
        guard vb.count == 4 else { return vb }
        return [vb[0] + x * vb[2], vb[1] + y * vb[3], vb[2] / s, vb[3] / s]
    }

    /// Kept in the whole: zoomed in, the part on show stays inside it; zoomed out, the
    /// whole sits in the middle.
    func kept() -> WZoom {
        var z = self
        z.s = Swift.min(Swift.max(z.s, z.min), z.max)
        let side = 1 / z.s
        func keep(_ v: Double) -> Double { side <= 1 ? Swift.min(Swift.max(v, 0), 1 - side) : (1 - side) / 2 }
        z.x = keep(z.x)
        z.y = keep(z.y)
        return z
    }

    /// Zoomed by `by` (more than 1 is in) about `at`, as fractions of its box, which
    /// stays where it is.
    func about(_ at: (Double, Double), _ by: Double) -> WZoom {
        guard by.isFinite, by > 0 else { return self }
        var z = self
        z.s = Swift.min(Swift.max(s * by, min), max)
        let (px, py) = (x + at.0 / s, y + at.1 / s)
        z.x = px - at.0 / z.s
        z.y = py - at.1 / z.s
        return z.kept()
    }

    /// Moved by `d`, as fractions of its box: what was under the finger follows it.
    func pan(_ d: (Double, Double)) -> WZoom {
        var z = self
        z.x -= d.0 / s
        z.y -= d.1 / s
        return z.kept()
    }

    /// A double tap: back to the whole from zoomed in, else twice as big about `at`.
    func double(_ at: (Double, Double)) -> WZoom {
        if zoomed {
            var z = self
            z.s = 1
            return z.kept()
        }
        return about(at, 2)
    }

    /// The part of `vb` on show, `{x, y, w, h}`, rounded to hundredths, which `onZoom` hears.
    static func heard(_ shown: [Double]) -> JSON {
        func r(_ v: Double) -> JSON { .number((v * 100).rounded() / 100) }
        guard shown.count == 4 else { return .null }
        return ["x": r(shown[0]), "y": r(shown[1]), "w": r(shown[2]), "h": r(shown[3])]
    }

    /// Where `p` is in a box `size`, as fractions of it, for a drawing fitted in it
    /// (`vb`) or a picture filling it.
    static func fraction(_ p: CGPoint, _ size: CGSize, fitted vb: [Double]?) -> (Double, Double) {
        let (w, h) = (Swift.max(size.width, 1e-6), Swift.max(size.height, 1e-6))
        if let vb, vb.count == 4 {
            let k = Swift.max(Swift.min(w / Swift.max(vb[2], 1e-6), h / Swift.max(vb[3], 1e-6)), 1e-6)
            let (dw, dh) = (vb[2] * k, vb[3] * k)
            return ((p.x - (w - dw) / 2) / dw, (p.y - (h - dh) / 2) / dh)
        }
        return (p.x / w, p.y / h)
    }
}

extension WAct {
    /// A tap on chart `node`'s tip `k`, from series `series` where it's known: its filter
    /// by that tip's x, or let go when it's the one picked; or its logic's `onPick`.
    static func chartPick(_ node: String, _ ch: WChart, _ k: Int, _ series: Int?) -> WAct? {
        guard k >= 0, k < ch.keys.count, !ch.keys[k].isNull, let to = ch.pick else { return nil }
        let x = ch.keys[k]
        switch to {
        case .filter(let key): return .filter(key, ch.picked == k ? .null : x)
        case .on(let h):
            let name: JSON = series.flatMap { $0 < ch.series.count ? JSON(ch.series[$0].name) : nil } ?? .null
            return .event(node, h, ["x": x, "series": name])
        case .own: return nil
        }
    }

    /// A brush across chart `node` from tip `k0` to tip `k1`: the range of their x.
    static func chartBrush(_ node: String, _ ch: WChart, _ k0: Int, _ k1: Int) -> WAct? {
        guard let to = ch.brush, k0 >= 0, k1 < ch.keys.count, k0 <= k1 else { return nil }
        let range: JSON = ["from": ch.keys[k0], "to": ch.keys[k1]]
        switch to {
        case .filter(let key): return .filter(key, range)
        case .own: return .filter(node, range)
        case .on(let h): return .event(node, h, range)
        }
    }

    /// A chart's Reset: its range let go.
    static func chartReset(_ node: String, _ ch: WChart) -> WAct? {
        switch ch.brush {
        case .filter(let key): return .filter(key, .null)
        case .own: return .filter(node, .null)
        case .on(let h): return .event(node, h, .null)
        case nil: return nil
        }
    }
}

extension WPlot {
    /// The tip a bar is at: the one nearest its middle along x (for bars across, up).
    static func tipOfBar(_ ch: WChart, _ q: [Double]) -> Int? {
        let mid = ch.kind == "hbar" ? (q[2] + q[3]) / 2 : (q[0] + q[1]) / 2
        return ch.tips.enumerated().compactMap { i, t in t.at.map { (i, abs($0 - mid)) } }.min { $0.1 < $1.1 }?.0
    }

    /// What a tap at `(fx, fy)` picks, as `tip` takes them: the tip, and the series of the
    /// bar under it or the point nearest it.
    static func pickAt(_ ch: WChart, _ fx: Double, _ fy: Double) -> (Int, Int?)? {
        if ch.round { return tip(ch, fx, fy).map { ($0, nil) } }
        let across = ch.kind == "hbar"
        for (si, s) in ch.series.enumerated() {
            for q in s.bars {
                let (along, up) = across ? (fy, fx) : (fx, fy)
                let (a0, a1, v0, v1) = across ? (q[2], q[3], q[0], q[1]) : (q[0], q[1], q[2], q[3])
                if along >= a0 && along <= a1 && up >= Swift.min(v0, v1) - 0.02 && up <= Swift.max(v0, v1) + 0.02 {
                    return tipOfBar(ch, q).map { ($0, si) }
                }
            }
        }
        guard let k = tip(ch, fx, fy), let at = ch.tips[k].at else { return nil }
        let series = ch.series.enumerated().compactMap { i, s -> (Int, Double)? in
            guard let q = s.points.first(where: { abs($0[0] - at) < 0.0001 }) else { return nil }
            return (i, abs(q[1] - fy))
        }.min { $0.1 < $1.1 }?.0
        return (k, series)
    }

    /// The first and last tips inside a brush from `a` to `b`, fractions across the plot.
    static func bandTips(_ ch: WChart, _ a: Double, _ b: Double) -> (Int, Int)? {
        let (lo, hi) = (Swift.min(a, b), Swift.max(a, b))
        let inside = ch.tips.indices.filter { i in ch.tips[i].at.map { $0 >= lo - 0.0001 && $0 <= hi + 0.0001 } ?? false }
        guard let first = inside.first, let last = inside.last else { return nil }
        return (first, last)
    }
}

/// A drawing or a picture zoomed and panned by the person, here alone: a pinch zooms about
/// the fingers, a double tap zooms in and back, and a drag pans while it's zoomed in,
/// unless its logic hears the finger's drags. Its logic's `onZoom` hears the part on
/// show, at most once a frame. `vb` is a drawing's space, fitted in its box unless `fill`;
/// a picture has none, and is drawn bigger and moved in its box by `picture`.
struct WZoomable: ViewModifier {
    let node: WNode
    let zooms: WZooms
    let vb: [Double]?
    let fill: Bool
    let ui: WeftUi
    @State private var size = CGSize.zero
    @State private var pinchFrom: WZoom?
    @State private var dragFrom: CGSize?

    private var whole: [Double] { vb ?? [0, 0, 1, 1] }
    private var fitted: [Double]? { fill ? nil : vb }
    private var drags: Bool { node.ptr?.holds == true }

    private func set(_ z: WZoom) {
        if ui.zooms[node.id] == z { return }
        ui.zooms[node.id] = z
        if let h = zooms.on { ui.soon(node.id, h, WZoom.heard(z.shown(whole))) }
    }

    func body(content: Content) -> some View {
        let z = ui.zoom(node.id, zooms)
        content
            .onGeometryChange(for: CGSize.self) { $0.size } action: { size = $0 }
            .clipped()
            .contentShape(Rectangle())
            .gesture(
                MagnifyGesture()
                    .onChanged { g in
                        let from = pinchFrom ?? z
                        if pinchFrom == nil { pinchFrom = z }
                        set(from.about(WZoom.fraction(g.startLocation, size, fitted: fitted), g.magnification))
                    }
                    .onEnded { _ in pinchFrom = nil }
            )
            .simultaneousGesture(
                SpatialTapGesture(count: 2).onEnded { g in
                    set(ui.zoom(node.id, zooms).double(WZoom.fraction(g.location, size, fitted: fitted)))
                }
            )
            .simultaneousGesture(
                DragGesture(minimumDistance: 4)
                    .onChanged { g in
                        let was = dragFrom ?? .zero
                        dragFrom = g.translation
                        let (w, h) = span()
                        set(ui.zoom(node.id, zooms).pan(((g.translation.width - was.width) / w, (g.translation.height - was.height) / h)))
                    }
                    .onEnded { _ in dragFrom = nil },
                including: z.zoomed && !drags ? .all : .subviews
            )
    }

    /// The box's size the whole takes, for a drag's points.
    private func span() -> (Double, Double) {
        let (w, h) = (Swift.max(size.width, 1), Swift.max(size.height, 1))
        guard let v = fitted, v.count == 4 else { return (w, h) }
        let k = Swift.max(Swift.min(w / Swift.max(v[2], 1e-6), h / Swift.max(v[3], 1e-6)), 1e-6)
        return (v[2] * k, v[3] * k)
    }
}

extension WeftUi {
    /// Node `id`'s zoom, started at the whole, and again when its least or most changes.
    func zoom(_ id: String, _ z: WZooms) -> WZoom {
        if let had = zooms[id], had.min == Swift.min(Swift.max(z.min, 0.1), 1), had.max == Swift.max(z.max, had.min) { return had }
        return WZoom(min: z.min, max: z.max)
    }
}
