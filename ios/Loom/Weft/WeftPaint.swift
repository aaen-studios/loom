import SwiftUI
import UIKit

// What a view paints itself, inside its boxes: loom's colours for its tokens, backgrounds,
// borders and shadows, drawings (SVG, canvas and icons), rings and charts. Everything
// here was worked out by the instance; this only scales it to the box and paints it, as
// desktop/src/weft/paint.rs does (docs/weft-ir.md, "Drawings" and "Charts").

/// loom's colours and the agent's, for a view's tokens. Each of loom's follows the light
/// or dark the app shows by itself.
struct WTheme {
    var dark: Bool
    /// The agent's colour, `accent`.
    var tint: Color

    /// The chart colours, in order: `chart-1` is periwinkle.
    static let chart = ["periwinkle", "mint", "apricot", "pink", "sky", "gold", "lavender", "coral"]

    func token(_ name: String) -> Color {
        switch name {
        case "bg": return P.bg
        case "side": return P.side
        case "raised": return P.raised
        case "raised-2": return P.raised2
        case "hover": return P.hover
        case "active": return P.active
        case "line": return P.line
        case "line-strong": return P.lineStrong
        case "ink": return P.ink
        case "ink-2": return P.ink2
        case "ink-3": return P.ink3
        case "button": return P.button
        case "button-ink": return P.buttonInk
        case "bubble": return P.bubble
        case "ok": return P.ok
        case "bad": return P.bad
        case "warn": return P.warn
        case "accent": return tint
        case "white": return .white
        case "black": return .black
        default:
            if name.hasPrefix("chart-"), let k = Int(name.dropFirst(6)) {
                return P.thread(Self.chart[min(max(k, 1), 8) - 1])
            }
            return P.thread(name)
        }
    }

    /// A colour as it shows, with `current` for the text's.
    func color(_ c: WColor, _ current: Color) -> Color {
        switch c {
        case .token(let name, let a): return a >= 1 ? token(name) : token(name).opacity(a)
        case .rgba(let n):
            return Color(.sRGB, red: Double((n >> 24) & 0xff) / 255, green: Double((n >> 16) & 0xff) / 255, blue: Double((n >> 8) & 0xff) / 255, opacity: Double(n & 0xff) / 255)
        case .transparent: return .clear
        case .current: return current
        }
    }

    /// Series `i`'s colour in a chart.
    func series(_ ch: WChart, _ i: Int) -> Color {
        if i < ch.series.count, let c = ch.series[i].color { return color(c, P.ink) }
        return token("chart-\(i % 8 + 1)")
    }
}

// MARK: Boxes

/// A box's outline, each corner rounded as its radii say, as CSS draws them: radii that
/// don't fit the box are scaled down together.
struct WShape: InsettableShape {
    var r: [Double]
    var inset: CGFloat = 0

    func path(in rect: CGRect) -> Path {
        let b = rect.insetBy(dx: inset, dy: inset)
        guard b.width > 0, b.height > 0 else { return Path() }
        var rr = r.map { max(CGFloat($0) - inset, 0) }
        // CSS: when two radii on a side add to more than the side, all shrink alike.
        let f = min(1,
                    b.width / max(rr[0] + rr[1], 0.0001), b.width / max(rr[3] + rr[2], 0.0001),
                    b.height / max(rr[0] + rr[3], 0.0001), b.height / max(rr[1] + rr[2], 0.0001))
        rr = rr.map { $0 * f }
        if rr.allSatisfy({ $0 == 0 }) { return Path(b) }
        return UnevenRoundedRectangle(topLeadingRadius: rr[0], bottomLeadingRadius: rr[3], bottomTrailingRadius: rr[2], topTrailingRadius: rr[1], style: .circular).path(in: b)
    }

    func inset(by amount: CGFloat) -> WShape {
        var s = self
        s.inset += amount
        return s
    }
}

/// What's behind a box: its shadows, its paint and its border.
struct WBackdrop: View {
    var s: WStyle
    var theme: WTheme
    var fg: Color

    var body: some View {
        let shape = WShape(r: s.r ?? [0, 0, 0, 0])
        ZStack {
            ForEach(Array((s.shadow ?? []).enumerated()), id: \.offset) { _, sh in
                shape.inset(by: -CGFloat(sh.spread))
                    .fill(theme.color(sh.color, fg))
                    .offset(x: sh.x, y: sh.y)
                    .blur(radius: sh.blur / 2)
            }
            Canvas { g, size in
                let rect = CGRect(origin: .zero, size: size)
                if let bg = s.bg {
                    g.fill(shape.path(in: rect), with: shading(bg, size))
                }
                if let bw = s.bw, bw.contains(where: { $0 > 0 }) {
                    let c = theme.color(s.bc ?? .current, fg)
                    let uniform = bw.allSatisfy { $0 == bw[0] }
                    if uniform && s.bs != nil && s.bs != "solid" {
                        let w = CGFloat(bw[0])
                        let dash: [CGFloat] = s.bs == "dotted" ? [w, w * 2] : [w * 3, w * 2]
                        g.stroke(shape.inset(by: w / 2).path(in: rect), with: .color(c), style: StrokeStyle(lineWidth: w, lineCap: s.bs == "dotted" ? .round : .butt, dash: dash))
                    } else {
                        // The border is the box less what's inside it, each side as wide as
                        // it says, its inner corners rounded less.
                        var p = shape.path(in: rect)
                        let inner = rect.inset(by: UIEdgeInsets(top: bw[0], left: bw[3], bottom: bw[2], right: bw[1]))
                        let r = s.r ?? [0, 0, 0, 0]
                        let ir = [max(r[0] - max(bw[0], bw[3]), 0), max(r[1] - max(bw[0], bw[1]), 0), max(r[2] - max(bw[2], bw[1]), 0), max(r[3] - max(bw[2], bw[3]), 0)]
                        p.addPath(WShape(r: ir).path(in: inner))
                        g.fill(p, with: .color(c), style: FillStyle(eoFill: true))
                    }
                }
            }
        }
    }

    private func shading(_ p: WPaint, _ size: CGSize) -> GraphicsContext.Shading {
        switch p {
        case .color(let c): return .color(theme.color(c, fg))
        case .linear(let angle, let stops):
            // CSS's angle: 0 is up, and it turns clockwise; its line is as long as the
            // box is across that way.
            let a = angle * .pi / 180
            let (dx, dy) = (sin(a), -cos(a))
            let len = abs(size.width * dx) + abs(size.height * dy)
            let mid = CGPoint(x: size.width / 2, y: size.height / 2)
            let from = CGPoint(x: mid.x - dx * len / 2, y: mid.y - dy * len / 2)
            let to = CGPoint(x: mid.x + dx * len / 2, y: mid.y + dy * len / 2)
            return .linearGradient(gradient(stops), startPoint: from, endPoint: to)
        case .radial(let cx, let cy, let stops):
            let c = CGPoint(x: size.width * cx, y: size.height * cy)
            // CSS's `farthest-corner`.
            let r = [CGPoint.zero, CGPoint(x: size.width, y: 0), CGPoint(x: 0, y: size.height), CGPoint(x: size.width, y: size.height)].map { hypot($0.x - c.x, $0.y - c.y) }.max() ?? 1
            return .radialGradient(gradient(stops), center: c, startRadius: 0, endRadius: r)
        case .conic(let cx, let cy, let from, let stops):
            // CSS's angle starts at the top; SwiftUI's at the right.
            return .conicGradient(gradient(stops), center: CGPoint(x: size.width * cx, y: size.height * cy), angle: .degrees(from - 90))
        }
    }

    private func gradient(_ stops: [WStop]) -> Gradient {
        Gradient(stops: stops.map { Gradient.Stop(color: theme.color($0.color, fg), location: $0.at) })
    }
}

// MARK: Drawings

private extension WOp {
    /// Whether it mixes with what's under it.
    var blends: Bool {
        switch self {
        case .path(_, let l): return l.fx.blend != .normal
        case .text(_, let t): return t.fx.blend != .normal
        case .dots(let b), .rects(let b): return b.fx.blend != .normal
        case .pixels(let p): return p.fx.blend != .normal
        case .push(_, _, _, let fx, _): return fx.blend != .normal
        case .image, .tiles, .pop: return false
        }
    }
}

extension WSeg {
    static func path(_ d: [WSeg]) -> Path {
        var p = Path()
        for s in d {
            switch s {
            case .m(let x, let y): p.move(to: CGPoint(x: x, y: y))
            case .l(let x, let y): p.addLine(to: CGPoint(x: x, y: y))
            case .c(let x1, let y1, let x2, let y2, let x, let y): p.addCurve(to: CGPoint(x: x, y: y), control1: CGPoint(x: x1, y: y1), control2: CGPoint(x: x2, y: y2))
            case .q(let x1, let y1, let x, let y): p.addQuadCurve(to: CGPoint(x: x, y: y), control: CGPoint(x: x1, y: y1))
            case .z: p.closeSubpath()
            }
        }
        return p
    }
}

private func affine(_ m: [Double]) -> CGAffineTransform {
    CGAffineTransform(a: m[0], b: m[1], c: m[2], d: m[3], tx: m[4], ty: m[5])
}

/// loom's type at a size and weight, for words painted in a drawing or a chart.
func weftFont(_ size: Double, _ weight: Double = 400, mono: Bool = false) -> Font {
    .custom(mono ? Tokens.Font.mono : Tokens.Font.ui, fixedSize: size).weight(fontWeight(weight))
}

func fontWeight(_ w: Double) -> Font.Weight {
    switch w {
    case ..<350: return .light
    case ..<450: return .regular
    case ..<550: return .medium
    case ..<650: return .semibold
    case ..<750: return .bold
    default: return .heavy
    }
}

/// The same type as UIKit has it, to measure words with.
func weftUIFont(_ size: Double, _ weight: Double = 400, mono: Bool = false) -> UIFont {
    let name: String
    if mono {
        name = weight >= 450 ? "GeistMono-Medium" : "GeistMono-Regular"
    } else {
        name = weight >= 550 ? "Geist-SemiBold" : weight >= 450 ? "Geist-Medium" : "Geist-Regular"
    }
    return UIFont(name: name, size: size) ?? .systemFont(ofSize: size, weight: weight >= 550 ? .semibold : weight >= 450 ? .medium : .regular)
}

/// loom's type slanted, as a browser draws italic in a face with no italic of its own.
func weftItalic(_ size: Double, _ weight: Double = 400, mono: Bool = false) -> Font {
    let base = weftUIFont(size, weight, mono: mono)
    let slanted = base.fontDescriptor.withMatrix(CGAffineTransform(a: 1, b: 0, c: 0.2, d: 1, tx: 0, ty: 0))
    return Font(UIFont(descriptor: slanted, size: size) as CTFont)
}

/// How wide `text` is, in loom's type at `size`.
func weftWidth(_ text: String, _ size: Double, _ weight: Double = 400, mono: Bool = false) -> Double {
    if text.isEmpty { return 0 }
    return Double((text as NSString).size(withAttributes: [.font: weftUIFont(size, weight, mono: mono)]).width)
}

/// What a drawing whose groups move plays them with: the view's keyframes, the clocks
/// its nodes keep, whether the system asks for less motion, the node it is (for its
/// groups' clocks) and its own perspective.
struct WDrawMotion {
    var keyframes: [String: [WKey]]
    var ui: WeftUi
    var still: Bool
    var node: String
    var persp: Double
}

/// A drawing's ops, its `vb` scaled into the box, keeping its shape unless `fill`. A
/// group or an op with effects is drawn as one layer: blurred, over its shadow, mixed
/// by its blend (docs/weft-ir.md, "Drawings"). One whose groups move is drawn as it is
/// each frame (WeftMotion.swift).
struct WDrawing: View {
    var d: WDraw
    var theme: WTheme
    var fg: Color
    var files: [String: String]
    var motion: WDrawMotion?
    /// Whether nothing in it moves any more, so its frames stop until it changes.
    @State private var done = false

    /// Where the drawing has got to in its ops.
    private final class Cursor {
        var i = 0
    }

    var body: some View {
        // A blend mixes with what's in the drawing only.
        Group {
            if let mo = motion, d.moves {
                TimelineView(.animation(paused: mo.still || done)) { tl in
                    canvas(frame(mo, tl.date))
                }
                .onChange(of: d) { done = false }
            } else {
                let _ = forgetGone()
                canvas(d.ops)
            }
        }
        .modifier(Isolated(on: d.ops.contains { $0.blends }))
    }

    private func canvas(_ ops: [WOp]) -> some View {
        Canvas { g, size in
            let (vw, vh) = (max(d.vb[2], 0.001), max(d.vb[3], 0.001))
            var (sx, sy) = (size.width / vw, size.height / vh)
            if !d.fill { sx = min(sx, sy); sy = sx }
            let ox = (size.width - vw * sx) / 2 - d.vb[0] * sx
            let oy = (size.height - vh * sy) / 2 - d.vb[1] * sy
            var base = g
            base.concatenate(CGAffineTransform(a: sx, b: 0, c: 0, d: sy, tx: ox, ty: oy))
            let at = Cursor()
            while at.i < ops.count { run(ops, at, &base) }
        }
    }

    /// Forgets its groups' clocks once none of them moves, so each starts again if it
    /// comes back.
    private func forgetGone() -> Bool {
        guard let mo = motion, mo.ui.clocked.contains(mo.node) else { return false }
        mo.ui.forgetGroups(mo.node, keeping: [])
        return true
    }

    /// The drawing's ops as they are at `date`, its groups' clocks kept in `mo.ui`. Once
    /// nothing in it moves, its timeline stops.
    private func frame(_ mo: WDrawMotion, _ date: Date) -> [WOp] {
        let ui = mo.ui
        // The clocks this frame asks for: the rest of this drawing's are its groups' that
        // have gone, forgotten after it.
        var seen = Set<String>()
        let f = weftFrame(d.ops, keyframes: mo.keyframes, persp: mo.persp, eye: [d.vb[0] + d.vb[2] / 2, d.vb[1] + d.vb[3] / 2], still: mo.still, shade: { c in rgba(theme.color(c, fg), dark: theme.dark) }) { m in
            let key = "\(mo.node)#\(m.id)"
            var c = WGroupClock()
            if let a = m.anim {
                let at = "\(key)/\(a.name)"
                seen.insert(at)
                c.anim = date.timeIntervalSince(ui.firstSeen(at, entrance: false)) * 1000
            }
            if m.enter != nil {
                seen.insert(key)
                c.enter = date.timeIntervalSince(ui.firstSeen(key, entrance: true)) * 1000
            }
            if let tr = m.tr {
                seen.insert(key)
                var e = ui.eased[key] ?? (m.tf, m.tf, nil)
                let k = { (since: Date?) -> Double in
                    guard let at = since, tr.ms > 0 else { return 1 }
                    return min(max((date.timeIntervalSince(at) * 1000 - tr.delay) / tr.ms, 0), 1)
                }
                if e.0 != m.tf {
                    // From where it shows now, partway through the last one.
                    e = (m.tf, e.1.mix(e.0, tr.ease.at(k(e.2))), date)
                }
                ui.eased[key] = e
                c.from = (e.1, k(e.2))
            }
            return c
        }
        ui.forgetGroups(mo.node, keeping: seen)
        if !f.moving && !done { Task { @MainActor in done = true } }
        return f.ops
    }

    /// A drawing that blends, drawn on its own before it's laid over the view.
    private struct Isolated: ViewModifier {
        var on: Bool

        @ViewBuilder func body(content: Content) -> some View {
            if on { content.compositingGroup() } else { content }
        }
    }

    /// The ops from `at` into `g` until the group they're in ends.
    private func run(_ ops: [WOp], _ at: Cursor, _ g: inout GraphicsContext) {
        while at.i < ops.count {
            let op = ops[at.i]
            at.i += 1
            switch op {
            case .pop:
                return
            case .push(let m, let clip, let alpha, let fx, _):
                var c = g
                c.concatenate(affine(m))
                if let clip { c.clip(to: WSeg.path(clip)) }
                c.opacity *= alpha
                if fx.any {
                    effects(fx, &c)
                    c.drawLayer { layer in
                        var l = layer
                        run(ops, at, &l)
                    }
                } else {
                    run(ops, at, &c)
                }
            case .path(let segs, let look):
                var c = g
                c.opacity *= look.alpha
                effects(look.fx, &c)
                let p = WSeg.path(segs)
                if let fill = look.fill {
                    c.fill(p, with: shading(fill), style: FillStyle(eoFill: look.evenOdd))
                }
                // Only `draw` of the stroke, from its start, as it draws itself in.
                if let stroke = look.stroke, look.draw > 0 {
                    let cap: CGLineCap = look.cap == "round" ? .round : look.cap == "square" ? .square : .butt
                    let join: CGLineJoin = look.join == "round" ? .round : look.join == "bevel" ? .bevel : .miter
                    let drawn = look.draw < 1 ? p.trimmedPath(from: 0, to: look.draw) : p
                    c.stroke(drawn, with: shading(stroke), style: StrokeStyle(lineWidth: look.sw, lineCap: cap, lineJoin: join, dash: look.dash.map { CGFloat($0) }))
                }
            case .text(let words, let t):
                var c = g
                c.opacity *= t.alpha
                effects(t.fx, &c)
                let color: Color
                if case .color(let col)? = t.fill { color = theme.color(col, fg) } else { color = fg }
                let text = c.resolve(Text(words.replacingOccurrences(of: "\n", with: " ")).font(weftFont(t.size, t.weight, mono: t.mono)).foregroundStyle(color))
                let m = text.measure(in: CGSize(width: CGFloat.infinity, height: .infinity))
                let ax: CGFloat = t.anchor == "middle" ? 0.5 : t.anchor == "end" ? 1 : 0
                let baseline = text.firstBaseline(in: m)
                let y: CGFloat
                switch t.base {
                case "middle": y = t.y - m.height / 2
                case "hanging": y = t.y
                default: y = t.y - baseline
                }
                c.draw(text, in: CGRect(x: t.x - m.width * ax, y: y, width: m.width, height: m.height))
            case .image(let i):
                guard let path = files[i.file], let pic = WSheets.picture(path) else { continue }
                var c = g
                c.opacity *= i.alpha
                let box = CGRect(x: i.r[0], y: i.r[1], width: i.r[2], height: i.r[3])
                guard box.width > 0, box.height > 0 else { continue }
                // Its part stretched over its box, or the whole covering it, cut to it.
                var part = pic
                var into = box
                if let s = i.src {
                    // What of the part is on the picture, where it falls in the box.
                    let want = CGRect(x: s[0], y: s[1], width: s[2], height: s[3])
                    let have = want.intersection(CGRect(x: 0, y: 0, width: pic.width, height: pic.height)).integral
                    guard !have.isNull, have.width > 0, have.height > 0, let cut = WSheets.part(pic, path, have) else { continue }
                    part = cut
                    let (kx, ky) = (box.width / want.width, box.height / want.height)
                    into = CGRect(x: box.minX + (have.minX - want.minX) * kx, y: box.minY + (have.minY - want.minY) * ky, width: have.width * kx, height: have.height * ky)
                    c.clip(to: Path(box))
                } else {
                    let (iw, ih) = (CGFloat(pic.width), CGFloat(pic.height))
                    let k = max(box.width / iw, box.height / ih)
                    into = CGRect(x: box.midX - iw * k / 2, y: box.midY - ih * k / 2, width: iw * k, height: ih * k)
                    c.clip(to: Path(box))
                }
                if i.flipX || i.flipY {
                    c.translateBy(x: box.midX, y: box.midY)
                    c.scaleBy(x: i.flipX ? -1 : 1, y: i.flipY ? -1 : 1)
                    c.translateBy(x: -box.midX, y: -box.midY)
                }
                c.draw(Image(decorative: part, scale: 1).interpolation(i.smooth ? .high : .none), in: into)
            case .tiles(let t):
                guard let path = files[t.file], let pic = WSheets.picture(path) else { continue }
                let across = Int(Double(pic.width) / t.tw), down = Int(Double(pic.height) / t.th)
                guard across > 0, down > 0 else { continue }
                var c = g
                c.opacity *= t.alpha
                let (cw, ch) = (t.at[2] / Double(t.cols), t.at[3] / Double(t.rows))
                // Each tile's edges on the screen's pixels, so tiles side by side leave no
                // seam, where nothing turns the drawing.
                let m = c.transform
                let upright = m.b == 0 && m.c == 0 && m.a != 0 && m.d != 0
                let scale = c.environment.displayScale
                for (n, tile) in t.cells.enumerated() where tile >= 0 && tile / across < down {
                    guard let part = WSheets.part(pic, path, CGRect(x: Double(tile % across) * t.tw, y: Double(tile / across) * t.th, width: t.tw, height: t.th)) else { continue }
                    let (col, row) = (Double(n % t.cols), Double(n / t.cols))
                    var r = CGRect(x: t.at[0] + col * cw, y: t.at[1] + row * ch, width: cw, height: ch)
                    if upright {
                        let snap = { (v: CGFloat) in (v * scale).rounded() / scale }
                        let (x0, x1) = (snap(r.minX * m.a + m.tx), snap(r.maxX * m.a + m.tx))
                        let (y0, y1) = (snap(r.minY * m.d + m.ty), snap(r.maxY * m.d + m.ty))
                        r = CGRect(x: (x0 - m.tx) / m.a, y: (y0 - m.ty) / m.d, width: (x1 - x0) / m.a, height: (y1 - y0) / m.d)
                    }
                    c.draw(Image(decorative: part, scale: 1).interpolation(t.smooth ? .high : .none), in: r)
                }
            case .dots(let b):
                batch(b, 3, &g) { p, v in
                    p.addEllipse(in: CGRect(x: v[v.startIndex] - v[v.startIndex + 2], y: v[v.startIndex + 1] - v[v.startIndex + 2], width: 2 * v[v.startIndex + 2], height: 2 * v[v.startIndex + 2]))
                }
            case .rects(let b):
                batch(b, 4, &g) { p, v in
                    let (x, y, w, h) = (v[v.startIndex], v[v.startIndex + 1], v[v.startIndex + 2], v[v.startIndex + 3])
                    guard w > 0, h > 0 else { return }
                    let r = CGRect(x: x, y: y, width: w, height: h)
                    if b.r > 0 { p.addRoundedRect(in: r, cornerSize: CGSize(width: min(b.r, w / 2), height: min(b.r, h / 2))) } else { p.addRect(r) }
                }
            case .pixels(let px):
                var c = g
                c.opacity *= px.alpha
                effects(px.fx, &c)
                guard let image = cells(px, c.environment) else { continue }
                c.draw(Image(decorative: image, scale: 1).interpolation(px.smooth ? .medium : .none), in: CGRect(x: px.at[0], y: px.at[1], width: px.at[2], height: px.at[3]))
            }
        }
    }

    /// An op's or a group's effects on the context it's drawn in.
    private func effects(_ fx: WFx, _ c: inout GraphicsContext) {
        switch fx.blend {
        case .normal: break
        case .multiply: c.blendMode = .multiply
        case .screen: c.blendMode = .screen
        case .overlay: c.blendMode = .overlay
        case .darken: c.blendMode = .darken
        case .lighten: c.blendMode = .lighten
        case .plus: c.blendMode = .plusLighter
        case .difference: c.blendMode = .difference
        }
        // Blurred first, then over its shadow, as on the desktop and the web.
        if fx.blur > 0 { c.addFilter(.blur(radius: fx.blur)) }
        if let s = fx.shadow {
            c.addFilter(.shadow(color: theme.color(s.color, fg), radius: s.blur / 2, x: s.x, y: s.y))
        }
    }

    /// Many shapes, `per` numbers each: in one paint, one path; each in its own colour,
    /// a path a colour.
    private func batch(_ b: WBatch, _ per: Int, _ g: inout GraphicsContext, _ add: (inout Path, ArraySlice<Double>) -> Void) {
        var c = g
        c.opacity *= b.alpha
        effects(b.fx, &c)
        let n = b.list.count / per
        if b.fills.isEmpty {
            var p = Path()
            for k in 0..<n { add(&p, b.list[k * per..<(k + 1) * per]) }
            c.fill(p, with: shading(b.fill ?? .color(.current)))
            return
        }
        var by: [WColor: Path] = [:]
        var order: [WColor] = []
        for k in 0..<n {
            let col = k < b.fills.count ? b.fills[k] : b.fills[b.fills.count - 1]
            if by[col] == nil { order.append(col) }
            add(&by[col, default: Path()], b.list[k * per..<(k + 1) * per])
        }
        for col in order { c.fill(by[col] ?? Path(), with: .color(theme.color(col, fg))) }
    }

    /// What paints with an ink. A conic gradient's angle is CSS's, from the top, where
    /// SwiftUI's starts from the right.
    private func shading(_ ink: WInk) -> GraphicsContext.Shading {
        let gradient = { (stops: [WStop]) in Gradient(stops: stops.map { .init(color: theme.color($0.color, fg), location: $0.at) }) }
        switch ink {
        case .color(let c): return .color(theme.color(c, fg))
        case .linear(let l, let stops):
            return .linearGradient(gradient(stops), startPoint: CGPoint(x: l[0], y: l[1]), endPoint: CGPoint(x: l[2], y: l[3]))
        case .radial(let r, let stops):
            return .radialGradient(gradient(stops), center: CGPoint(x: r[0], y: r[1]), startRadius: 0, endRadius: r[2])
        case .conic(let c, let stops):
            return .conicGradient(gradient(stops), center: CGPoint(x: c[0], y: c[1]), angle: .degrees(c[2] - 90))
        }
    }

    /// A pixels op's cells as a picture, a pixel a cell.
    private func cells(_ px: WPixels, _ env: EnvironmentValues) -> CGImage? {
        var bytes = [UInt8](repeating: 0, count: px.cols * px.rows * 4)
        switch px.cells {
        case .rgba(let data):
            for (i, b) in data.enumerated() { bytes[i] = b }
            // Premultiplied, as the picture is drawn.
            for i in stride(from: 0, to: bytes.count, by: 4) {
                let a = Int(bytes[i + 3])
                for k in 0..<3 { bytes[i + k] = UInt8((Int(bytes[i + k]) * a + 127) / 255) }
            }
        case .palette(let palette, let idx):
            let shown: [[UInt8]] = palette.map { col in
                let r = theme.color(col, fg).resolve(in: env)
                let a = Double(r.opacity)
                return [Double(r.red) * a, Double(r.green) * a, Double(r.blue) * a, a].map { UInt8(max(0, min(255, ($0 * 255).rounded()))) }
            }
            for (i, k) in idx.enumerated() {
                guard let k, Int(k) < shown.count else { continue }
                bytes.replaceSubrange(i * 4..<i * 4 + 4, with: shown[Int(k)])
            }
        }
        guard let provider = CGDataProvider(data: Data(bytes) as CFData) else { return nil }
        let space = CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB()
        return CGImage(width: px.cols, height: px.rows, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: px.cols * 4, space: space, bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: provider, decode: nil, shouldInterpolate: px.smooth, intent: .defaultIntent)
    }
}

/// The pictures drawings draw from, read once, and the parts of them they draw: a game
/// draws from the same sprite sheets and tile sets every frame.
enum WSheets {
    nonisolated(unsafe) private static let pictures: NSCache<NSString, CGImage> = {
        let c = NSCache<NSString, CGImage>()
        c.countLimit = 16
        return c
    }()
    nonisolated(unsafe) private static let parts: NSCache<NSString, CGImage> = {
        let c = NSCache<NSString, CGImage>()
        c.countLimit = 1024
        return c
    }()

    /// The picture at `path`, upright as its photo's orientation says.
    static func picture(_ path: String) -> CGImage? {
        if let had = pictures.object(forKey: path as NSString) { return had }
        guard let ui = UIImage(contentsOfFile: path) else { return nil }
        var pic = ui.cgImage
        if ui.imageOrientation != .up {
            let f = UIGraphicsImageRendererFormat()
            f.scale = 1
            pic = UIGraphicsImageRenderer(size: ui.size, format: f).image { _ in ui.draw(at: .zero) }.cgImage
        }
        guard let pic else { return nil }
        pictures.setObject(pic, forKey: path as NSString)
        return pic
    }

    /// The part `r` of `pic`, the picture at `path`, in its pixels.
    static func part(_ pic: CGImage, _ path: String, _ r: CGRect) -> CGImage? {
        let key = "\(path) \(r.minX) \(r.minY) \(r.width) \(r.height)" as NSString
        if let had = parts.object(forKey: key) { return had }
        guard let cut = pic.cropping(to: r.integral) else { return nil }
        parts.setObject(cut, forKey: key)
        return cut
    }
}

/// A ring's track and how far along it is, as the web renderer draws it.
struct WRingDrawing: View {
    var value: Double
    var width: Double
    var color: Color

    var body: some View {
        Canvas { g, size in
            let r = (min(size.width, size.height) - width) / 2
            let c = CGPoint(x: size.width / 2, y: size.height / 2)
            var track = Path()
            track.addArc(center: c, radius: r, startAngle: .zero, endAngle: .degrees(360), clockwise: false)
            g.stroke(track, with: .color(P.raised2), lineWidth: width)
            if value > 0 {
                var arc = Path()
                arc.addArc(center: c, radius: r, startAngle: .degrees(-90), endAngle: .degrees(-90 + 360 * value), clockwise: false)
                g.stroke(arc, with: .color(color), lineWidth: width)
            }
        }
    }
}

// MARK: Charts

enum WPlot {
    /// Where a chart's plot goes in a box `size`, with room for its ticks' words.
    static func rect(_ ch: WChart, _ size: CGSize) -> CGRect {
        if ch.round { return CGRect(origin: .zero, size: size) }
        if ch.kind == "sparkline" { return CGRect(origin: .zero, size: size).insetBy(dx: 2, dy: 2) }
        let left = ch.yLabels && !ch.y.isEmpty ? (ch.y.map { weftWidth($0.label, 11) }.max() ?? 0) + 8 : 4
        let bottom: Double = ch.xLabels && !ch.x.isEmpty ? 20 : 4
        // More room over bars across with a goal, whose words go at the top of its line.
        let top: Double = ch.kind == "hbar" && ch.goal != nil ? 20 : 6
        return CGRect(x: left, y: top, width: max(size.width - left - 6, 1), height: max(size.height - top - bottom, 1))
    }

    /// The x ticks whose words a chart shows, by where each tick's words would sit (their
    /// left and right ends): every one where they clear each other, and where they'd run
    /// together, every second, third and so on, the fewest skipped that clear each other,
    /// always with the first and the last, as design/weft.js does on the web.
    static func xWordsShown(_ spans: [(from: Double, to: Double)]) -> [Int] {
        let gap = 6.0
        guard let last = spans.indices.last else { return [] }
        for k in 1...spans.count {
            var kept = spans.indices.filter { $0 % k == 0 && ($0 == last || spans[$0].to + gap <= spans[last].from) }
            if kept.last != last { kept.append(last) }
            if zip(kept, kept.dropFirst()).allSatisfy({ spans[$1].from >= spans[$0].to + gap }) { return kept }
        }
        return [0]
    }

    /// Which tip is nearest `fx`, a fraction across the plot (for bars across, `fy`, a
    /// fraction up it: their rows), or for a pie the slice at the point `(fx, fy)` from
    /// its middle, in its radius.
    static func tip(_ ch: WChart, _ fx: Double, _ fy: Double) -> Int? {
        if ch.tips.isEmpty { return nil }
        if ch.round {
            let r = (fx * fx + fy * fy).squareRoot()
            if r > 1 || r < ch.hole { return nil }
            var turn = atan2(fx, -fy) / (2 * .pi)
            if turn < 0 { turn += 1 }
            return ch.series.first?.slices.firstIndex { turn >= $0[0] && turn < $0[1] }
        }
        let along = ch.kind == "hbar" ? fy : fx
        if !(0...1).contains(along) { return nil }
        return ch.tips.enumerated().compactMap { i, t in t.at.map { (i, abs($0 - along)) } }.min { $0.1 < $1.1 }?.0
    }

    /// Where on the chart a touch at `p` in a box `size` is, for `tip`.
    static func fractions(_ ch: WChart, _ p: CGPoint, _ size: CGSize) -> (Double, Double) {
        let plot = rect(ch, size)
        if ch.round {
            let r = max(min(plot.width, plot.height) / 2 - 2, 1)
            return ((p.x - plot.midX) / r, (p.y - plot.midY) / r)
        }
        return ((p.x - plot.minX) / max(plot.width, 1), 1 - (p.y - plot.minY) / max(plot.height, 1))
    }

    /// A row of bars across, in points: its top and bottom, and where its bars start and end.
    struct Row: Equatable {
        var top: Double
        var bottom: Double
        var start: Double
        var end: Double
    }

    /// The row of `ch`'s bars across at `at`, a fraction up its plot, placed by `fx` and `fy`.
    static func row(_ ch: WChart, _ at: Double, _ fx: (Double) -> Double, _ fy: (Double) -> Double) -> Row {
        var (lo, hi) = (at, at)
        var (start, end) = (Double.infinity, -Double.infinity)
        for s in ch.series where s.mark == "bar" {
            for q in s.bars where at >= q[2] - 1e-6 && at <= q[3] + 1e-6 {
                lo = min(lo, q[2])
                hi = max(hi, q[3])
                start = min(start, q[0])
                end = max(end, q[1])
            }
        }
        if !start.isFinite { (start, end) = (0, 0) }
        return Row(top: fy(hi), bottom: fy(lo), start: fx(start), end: fx(end))
    }

    /// Where a tip `bw` by `bh` goes in a chart `w` by `h` so it never covers the row of bars
    /// across it's for: under the row where it fits, else over it, beside `anchor`; else level
    /// with the row, beside its bars' end, or before their start. As design/weft.js's
    /// `tipAcross`.
    static func tipAcross(_ row: Row, _ bw: Double, _ bh: Double, _ w: Double, _ h: Double, _ anchor: Double) -> (Double, Double) {
        func beside(_ x: Double) -> Double { x + 10 + bw <= w ? x + 10 : max(0, x - 10 - bw) }
        if row.bottom + 6 + bh <= h { return (beside(anchor), row.bottom + 6) }
        if row.top - 6 - bh >= 0 { return (beside(anchor), row.top - 6 - bh) }
        let top = max(0, min(h - bh, (row.top + row.bottom - bh) / 2))
        if row.end + 10 + bw <= w { return (row.end + 10, top) }
        if row.start - 10 - bw >= 0 { return (row.start - 10 - bw, top) }
        return (w - row.end >= row.start ? max(0, w - bw) : 0, top)
    }
}

/// A chart's plot, with the tip `hover` shown.
struct WChartPlot: View {
    var ch: WChart
    var theme: WTheme
    var hover: Int?
    /// A pinch across it being made: its band, as fractions across the plot.
    var band: (Double, Double)? = nil

    var body: some View {
        Canvas { g, size in
            let plot = WPlot.rect(ch, size)
            let (x0, y0, w, h) = (plot.minX, plot.minY, plot.width, plot.height)
            // Bars across: the instance placed them, value along x and rows along y.
            let across = ch.kind == "hbar"
            // The tip picked, its words in ink, and the rest faded beside it.
            let picked = ch.picked.flatMap { $0 >= 0 && $0 < ch.tips.count ? $0 : nil }
            let pickedAt = picked.flatMap { ch.tips[$0].at }
            func fade(_ c: Color, _ lit: Bool) -> Color { picked != nil && !lit ? c.opacity(0.28) : c }
            func lit(_ at: Double) -> Bool { pickedAt.map { abs($0 - at) < 0.0001 } ?? false }
            func fx(_ f: Double) -> Double { x0 + f * w }
            func fy(_ f: Double) -> Double { y0 + h - f * h }
            func words(_ s: String, _ x: Double, _ y: Double, _ size: Double, _ weight: Double, _ color: Color, _ anchor: Double) {
                let t = g.resolve(Text(s.replacingOccurrences(of: "\n", with: " ")).font(weftFont(size, weight)).foregroundStyle(color))
                let m = t.measure(in: CGSize(width: CGFloat.infinity, height: .infinity))
                g.draw(t, in: CGRect(x: x - m.width * anchor, y: y - m.height / 2, width: m.width, height: m.height))
            }
            if !ch.round && ch.kind != "sparkline" {
                // The grid, under everything.
                if ch.grid == "y" || ch.grid == "both" {
                    for t in ch.y { g.fill(Path(CGRect(x: x0, y: fy(t.at), width: w, height: 1)), with: .color(P.line.opacity(0.8))) }
                }
                if ch.grid == "x" || ch.grid == "both" {
                    for t in ch.x { g.fill(Path(CGRect(x: fx(t.at), y: y0, width: 1, height: h)), with: .color(P.line.opacity(0.8))) }
                }
                if ch.yLabels {
                    for t in ch.y { let on = across && lit(t.at); words(t.label, x0 - 8, fy(t.at), 11, on ? 600 : 400, on ? P.ink : P.ink3, 1) }
                }
                if ch.xLabels {
                    let n = ch.x.count
                    // The first and last keep inside the plot.
                    let anchors = ch.x.enumerated().map { i, t in n > 1 && i == 0 && t.at < 0.02 ? 0 : n > 1 && i == n - 1 && t.at > 0.98 ? 1 : 0.5 }
                    let spans = zip(ch.x, anchors).map { t, anchor in
                        let width = weftWidth(t.label, 11)
                        let from = fx(t.at) - width * anchor
                        return (from: from, to: from + width)
                    }
                    for i in WPlot.xWordsShown(spans) {
                        let t = ch.x[i]
                        let on = !across && lit(t.at)
                        words(t.label, fx(t.at), y0 + h + 12, 11, on ? 600 : 400, on ? P.ink : P.ink3, anchors[i])
                    }
                }
            }
            for (i, s) in ch.series.enumerated() {
                let color = theme.series(ch, i)
                switch s.mark {
                case "line", "area":
                    let pts = s.points.map { CGPoint(x: fx($0[0]), y: fy($0[1])) }
                    if pts.count < 2 { continue }
                    if s.mark == "area" {
                        var area = line(pts, s)
                        if s.points.contains(where: { $0[2] != 0 }) {
                            for q in s.points.reversed() { area.addLine(to: CGPoint(x: fx(q[0]), y: fy(q[2]))) }
                        } else {
                            area.addLine(to: CGPoint(x: pts[pts.count - 1].x, y: fy(0)))
                            area.addLine(to: CGPoint(x: pts[0].x, y: fy(0)))
                        }
                        area.closeSubpath()
                        g.fill(area, with: .color(color.opacity(0.18)))
                    }
                    g.stroke(line(pts, s), with: .color(color), style: StrokeStyle(lineWidth: ch.kind == "sparkline" ? 1.5 : 2, lineCap: .round, lineJoin: .round))
                case "bar":
                    for q in s.bars {
                        let (l, r) = (fx(q[0]), fx(q[1]))
                        let (top, bottom) = (fy(q[3]), fy(q[2]))
                        let rect = CGRect(x: l, y: top, width: max(r - l, 1), height: max(bottom - top, 0))
                        // Its end rounded: a column's top, or a bar across's right.
                        let shape = across
                            ? UnevenRoundedRectangle(topLeadingRadius: 0, bottomLeadingRadius: 0, bottomTrailingRadius: min((bottom - top) / 4, 3), topTrailingRadius: min((bottom - top) / 4, 3))
                            : UnevenRoundedRectangle(topLeadingRadius: min((r - l) / 4, 3), bottomLeadingRadius: 0, bottomTrailingRadius: 0, topTrailingRadius: min((r - l) / 4, 3))
                        g.fill(shape.path(in: rect), with: .color(fade(color, picked != nil && WPlot.tipOfBar(ch, q) == picked)))
                    }
                case "dot":
                    for q in s.points {
                        let r = q[2] > 0 ? q[2] : 3.5
                        g.fill(Path(ellipseIn: CGRect(x: fx(q[0]) - r, y: fy(q[1]) - r, width: 2 * r, height: 2 * r)), with: .color(fade(color.opacity(0.85), lit(q[0]))))
                    }
                case "slices":
                    let c = CGPoint(x: x0 + w / 2, y: y0 + h / 2)
                    let r = min(w, h) / 2 - 2
                    for (k, sl) in s.slices.enumerated() {
                        let col = k < s.colors.count ? theme.color(s.colors[k], P.ink) : theme.series(ch, k)
                        let lift: Double = hover == k || picked == k ? 3 : 0
                        var p = Path()
                        p.addArc(center: c, radius: r + lift, startAngle: .degrees(sl[0] * 360 - 90), endAngle: .degrees(sl[1] * 360 - 90), clockwise: false)
                        if ch.hole > 0 {
                            p.addArc(center: c, radius: r * ch.hole, startAngle: .degrees(sl[1] * 360 - 90), endAngle: .degrees(sl[0] * 360 - 90), clockwise: true)
                        } else {
                            p.addLine(to: c)
                        }
                        p.closeSubpath()
                        g.fill(p, with: .color(fade(col, picked == k)))
                        // A thin gap between slices, in the chat's own colour.
                        let a = (sl[0] * 360 - 90) * .pi / 180
                        var gap = Path()
                        gap.move(to: c)
                        gap.addLine(to: CGPoint(x: c.x + (r + lift) * cos(a), y: c.y + (r + lift) * sin(a)))
                        g.stroke(gap, with: .color(P.bg), lineWidth: 1.5)
                    }
                    if ch.hole > 0 {
                        let hole = r * ch.hole
                        g.fill(Path(ellipseIn: CGRect(x: c.x - hole, y: c.y - hole, width: 2 * hole, height: 2 * hole)), with: .color(P.bg))
                    }
                case "cells":
                    let from = s.colors.first.map { theme.color($0, P.ink) } ?? P.raised2
                    let to = s.colors.count > 1 ? theme.color(s.colors[1], P.ink) : color
                    let (rf, rt) = (from.resolve(in: g.environment), to.resolve(in: g.environment))
                    for q in s.cells {
                        let (l, r) = (fx(q[0]), fx(q[1]))
                        let (top, bottom) = (fy(q[3]), fy(q[2]))
                        let rect = CGRect(x: l + 1, y: top + 1, width: max(r - l - 2, 1), height: max(bottom - top - 2, 1))
                        let k = Float(q[4])
                        let mixed = Color.Resolved(red: rf.red + (rt.red - rf.red) * k, green: rf.green + (rt.green - rf.green) * k, blue: rf.blue + (rt.blue - rf.blue) * k, opacity: rf.opacity + (rt.opacity - rf.opacity) * k)
                        g.fill(RoundedRectangle(cornerRadius: 3).path(in: rect), with: .color(Color(mixed)))
                    }
                default: break
                }
            }
            // The point picked on a line: a line down at its x, and each line's point there.
            if let at = pickedAt, !ch.round, !across, ch.series.contains(where: { $0.mark == "line" || $0.mark == "area" }) {
                g.fill(Path(CGRect(x: fx(at), y: y0, width: 1, height: h)), with: .color(P.ink3.opacity(0.6)))
                for (i, s) in ch.series.enumerated() where s.mark == "line" || s.mark == "area" {
                    if let q = s.points.first(where: { abs($0[0] - at) < 0.0001 }) {
                        let dot = CGRect(x: fx(q[0]) - 4, y: fy(q[1]) - 4, width: 8, height: 8)
                        g.fill(Path(ellipseIn: dot.insetBy(dx: -2, dy: -2)), with: .color(P.bg))
                        g.fill(Path(ellipseIn: dot), with: .color(theme.series(ch, i)))
                    }
                }
            }
            // A pinch being made: a band across the plot, and the tips it holds, first and
            // last, in a box at its top.
            if let (a, z) = band, !ch.round {
                let (l, r) = (fx(min(max(min(a, z), 0), 1)), fx(min(max(max(a, z), 0), 1)))
                g.fill(Path(CGRect(x: l, y: y0, width: max(r - l, 1), height: h)), with: .color(P.ink.opacity(0.07)))
                for x in [l, r] { g.fill(Path(CGRect(x: x, y: y0, width: 1, height: h)), with: .color(P.ink3)) }
                if let (k0, k1) = WPlot.bandTips(ch, a, z) {
                    let label = k0 == k1 ? ch.tips[k0].title : "\(ch.tips[k0].title) – \(ch.tips[k1].title)"
                    let bw = weftWidth(label, 12, 600) + 20
                    let mid = min(max((l + r) / 2, bw / 2), size.width - bw / 2)
                    let box = CGRect(x: mid - bw / 2, y: y0 + 4, width: bw, height: 26)
                    g.fill(RoundedRectangle(cornerRadius: 8, style: .continuous).path(in: box), with: .color(P.raised))
                    g.stroke(RoundedRectangle(cornerRadius: 8, style: .continuous).path(in: box), with: .color(P.line), lineWidth: 1)
                    words(label, mid, y0 + 17, 12, 600, P.ink, 0.5)
                }
            }
            if let goal = ch.goal {
                var p = Path()
                if across {
                    // Down a chart of bars across, its words at the top, on the side with room.
                    let x = fx(goal.at)
                    p.move(to: CGPoint(x: x, y: y0 - 4))
                    p.addLine(to: CGPoint(x: x, y: y0 + h))
                    g.stroke(p, with: .color(P.ink3), style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
                    words(goal.label, goal.at > 0.7 ? x - 4 : x + 4, y0 - 8, 11, 500, P.ink2, goal.at > 0.7 ? 1 : 0)
                } else {
                    let y = fy(goal.at)
                    p.move(to: CGPoint(x: x0, y: y))
                    p.addLine(to: CGPoint(x: x0 + w, y: y))
                    g.stroke(p, with: .color(P.ink3), style: StrokeStyle(lineWidth: 1, dash: [4, 3]))
                    words(goal.label, x0 + w - 2, y - 8, 11, 500, P.ink2, 1)
                }
            }
            // What's under the finger.
            guard let k = hover, k < ch.tips.count else { return }
            let tip = ch.tips[k]
            var anchorX = x0 + w / 2
            let tipTop: Double = 2
            var row: WPlot.Row?
            if across, let at = tip.at {
                // A line along its row; the box goes off the row (WPlot.tipAcross), by
                // the bars' end, as there's no pointer to go by.
                let y = fy(at)
                g.fill(Path(CGRect(x: x0, y: y, width: w, height: 1)), with: .color(P.ink3.opacity(0.6)))
                let r = WPlot.row(ch, at, fx, fy)
                row = r
                anchorX = r.end
            } else if !ch.round, let at = tip.at {
                anchorX = fx(at)
                g.fill(Path(CGRect(x: anchorX, y: y0, width: 1, height: h)), with: .color(P.ink3.opacity(0.6)))
                for (i, s) in ch.series.enumerated() where s.mark == "line" || s.mark == "area" {
                    if let q = s.points.first(where: { abs($0[0] - at) < 0.0001 }) {
                        let dot = CGRect(x: fx(q[0]) - 4, y: fy(q[1]) - 4, width: 8, height: 8)
                        g.fill(Path(ellipseIn: dot.insetBy(dx: -2, dy: -2)), with: .color(P.bg))
                        g.fill(Path(ellipseIn: dot), with: .color(theme.series(ch, i)))
                    }
                }
            }
            // Its box: the title, then each value with its series' colour.
            var lines: [(String, Color?)] = [(tip.title, nil)]
            for (i, v) in tip.values.enumerated() {
                let c: Color? = ch.round ? (ch.series.first.flatMap { k < $0.colors.count ? theme.color($0.colors[k], P.ink) : nil }) : theme.series(ch, i)
                var name = v
                if !ch.round && ch.series.count >= 2, i < ch.series.count, !ch.series[i].name.isEmpty { name = "\(ch.series[i].name)  \(v)" }
                lines.append((name, c))
            }
            let widest = lines.map { weftWidth($0.0, 12, 600) + ($0.1 != nil ? 14 : 0) }.max() ?? 0
            let (bw, bh) = (widest + 20, Double(lines.count) * 18 + 12)
            var left = anchorX + 10
            if left + bw > size.width { left = anchorX - 10 - bw }
            left = max(left, 0)
            var top = max(2, min(tipTop, y0 + h - bh))
            if let row {
                let at = WPlot.tipAcross(row, bw, bh, size.width, size.height, anchorX)
                left = at.0
                top = at.1
            }
            let box = CGRect(x: left, y: top, width: bw, height: bh)
            g.fill(RoundedRectangle(cornerRadius: 8).path(in: box), with: .color(P.raised))
            g.stroke(RoundedRectangle(cornerRadius: 8).path(in: box.insetBy(dx: 0.5, dy: 0.5)), with: .color(P.line), lineWidth: 1)
            for (i, (line, c)) in lines.enumerated() {
                let y = top + 6 + 9 + Double(i) * 18
                var x = left + 10
                if let c {
                    g.fill(RoundedRectangle(cornerRadius: 2).path(in: CGRect(x: x, y: y - 4, width: 8, height: 8)), with: .color(c))
                    x += 14
                }
                words(line, x, y, 12, i == 0 ? 600 : 400, i == 0 ? P.ink : P.ink2, 0)
            }
        }
    }

    /// A line through `pts`, curved through them when smooth (Catmull-Rom), or in steps.
    private func line(_ pts: [CGPoint], _ s: WSeries) -> Path {
        var p = Path()
        guard let first = pts.first else { return p }
        p.move(to: first)
        if s.step {
            for i in 1..<pts.count {
                p.addLine(to: CGPoint(x: pts[i].x, y: pts[i - 1].y))
                p.addLine(to: pts[i])
            }
            return p
        }
        if !s.smooth || pts.count < 3 {
            for q in pts.dropFirst() { p.addLine(to: q) }
            return p
        }
        for i in 0..<(pts.count - 1) {
            let p0 = pts[max(i - 1, 0)], p1 = pts[i], p2 = pts[i + 1], p3 = pts[min(i + 2, pts.count - 1)]
            let c1 = CGPoint(x: p1.x + (p2.x - p0.x) / 6, y: p1.y + (p2.y - p0.y) / 6)
            let c2 = CGPoint(x: p2.x - (p3.x - p1.x) / 6, y: p2.y - (p3.y - p1.y) / 6)
            p.addCurve(to: p2, control1: c1, control2: c2)
        }
        return p
    }
}

/// The system's symbol for a Lucide icon, where it has one plainly the same, as the
/// iPhone draws its icons (docs/weft-spec.md, `icon`); nil draws the icon's own ops.
func weftSymbol(_ lucide: String) -> String? {
    guard let name = lucideSymbols[lucide], UIImage(systemName: name) != nil else { return nil }
    return name
}

private let lucideSymbols: [String: String] = [
    "check": "checkmark", "x": "xmark", "plus": "plus", "minus": "minus",
    "circle-check": "checkmark.circle", "circle-x": "xmark.circle", "info": "info.circle",
    "triangle-alert": "exclamationmark.triangle", "alert-triangle": "exclamationmark.triangle",
    "clock": "clock", "timer": "timer", "calendar": "calendar", "bell": "bell",
    "user": "person", "users": "person.2", "heart": "heart", "star": "star",
    "flame": "flame", "zap": "bolt", "sun": "sun.max", "moon": "moon", "cloud": "cloud",
    "cloud-rain": "cloud.rain", "cloud-snow": "cloud.snow", "cloud-sun": "cloud.sun",
    "trending-up": "chart.line.uptrend.xyaxis", "trending-down": "chart.line.downtrend.xyaxis",
    "chart-bar": "chart.bar", "bar-chart": "chart.bar", "activity": "waveform.path.ecg",
    "wallet": "wallet.bifold", "credit-card": "creditcard", "shopping-cart": "cart",
    "package": "shippingbox", "gift": "gift", "tag": "tag", "bookmark": "bookmark",
    "search": "magnifyingglass", "settings": "gearshape", "mail": "envelope", "phone": "phone",
    "house": "house", "home": "house", "map-pin": "mappin", "globe": "globe", "lock": "lock",
    "trash": "trash", "trash-2": "trash", "pencil": "pencil", "copy": "doc.on.doc",
    "link": "link", "external-link": "arrow.up.right.square", "eye": "eye",
    "file": "doc", "folder": "folder", "image": "photo", "camera": "camera", "music": "music.note",
    "download": "arrow.down.to.line", "upload": "arrow.up.to.line", "refresh-cw": "arrow.clockwise",
    "arrow-right": "arrow.right", "arrow-left": "arrow.left", "arrow-up": "arrow.up", "arrow-down": "arrow.down",
    "chevron-right": "chevron.right", "chevron-left": "chevron.left", "chevron-up": "chevron.up", "chevron-down": "chevron.down",
    "play": "play", "pause": "pause", "server": "server.rack", "database": "cylinder",
    "terminal": "terminal", "cpu": "cpu", "code": "chevron.left.forwardslash.chevron.right",
]
