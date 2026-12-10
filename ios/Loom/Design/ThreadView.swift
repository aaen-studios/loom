import SwiftUI

/// An agent's thread: the only colour in the app, a line whose movement says what the
/// agent is doing (design/tokens.toml, [thread.motion.*]). The same drawing as the
/// desktop's desktop/src/thread.rs, its phase taken from the time.
struct ThreadView: View {
    var mood: Mood
    var color: Color
    /// When the agent last finished, for the one-time snap back to idle.
    var snapped: Date?
    var large = false
    /// The snap that's over, so the timeline stops once it is.
    @State private var settled: Date?
    /// The mood it was in before this one, and when it changed, so it eases from one
    /// movement into the next over `ThreadView.ease` rather than jumping (LOO-71).
    @State private var from: Mood?
    @State private var changed = Date.distantPast
    /// Turned once the easing is over, so a still thread's timeline stops then.
    @State private var eased = false

    /// How long a thread takes to ease from one mood's movement into the next.
    static let ease = 0.45

    /// A thread that moves is its line redrawn each frame by a timeline that runs; a
    /// still one is the line as a plain shape, with no timeline, so it draws once laid
    /// out wherever it is, as in a pinned card's row that scrolls sideways (#585).
    var body: some View {
        let style = StrokeStyle(lineWidth: large ? Tokens.ThreadStroke.large : Tokens.ThreadStroke.small, lineCap: .round, lineJoin: .round)
        // Read, so the view is drawn again once the easing is over.
        let _ = eased
        Group {
            if moves(mood, snapped, settled: settled) || Date.now.timeIntervalSince(changed) < ThreadView.ease {
                TimelineView(.animation(minimumInterval: 1 / 60)) { context in
                    ThreadLine(mood: mood, stroke: style.lineWidth, t: context.date.timeIntervalSinceReferenceDate,
                               sinceSnap: snapped.map { context.date.timeIntervalSince($0) } ?? .infinity,
                               from: from, blend: context.date.timeIntervalSince(changed) / ThreadView.ease)
                        .stroke(color, style: style)
                }
            } else {
                ThreadLine(mood: mood, stroke: style.lineWidth, t: 0, sinceSnap: .infinity)
                    .stroke(color, style: style)
            }
        }
        .settles(snapped, into: $settled)
        .onChange(of: mood) { old, _ in
            from = old
            changed = .now
        }
        .task(id: changed) {
            guard changed != .distantPast else { return }
            try? await Task.sleep(for: .seconds(ThreadView.ease))
            eased.toggle()
        }
        .accessibilityHidden(true)
    }

    /// A lift eased from `from`'s into `to`'s, `blend` of the way (0 to 1), smoothly
    /// at both ends; `to`'s alone once it's there.
    nonisolated static func eased(from: Mood?, to: Mood, blend: Double, _ lift: (Mood) -> Double) -> Double {
        guard let from, from != to, blend < 1 else { return lift(to) }
        let k = max(0, blend)
        let s = k * k * (3 - 2 * k)
        return lift(from) * (1 - s) + lift(to) * s
    }

    /// How far up the thread is at `u` (0 to 1 along it), as a fraction of the room it
    /// has, for a thread `width` points long.
    nonisolated static func lift(_ mood: Mood, u: Double, width: Double, t: Double, sinceSnap: Double) -> Double {
        let x = u * width
        let tau = Double.pi * 2
        switch mood {
        case .idle:
            typealias M = Tokens.ThreadMotionIdle
            let base = sin(tau * (u * 1.3 + t * M.speed)) * M.amplitude * 2
            var snap = 0.0
            if sinceSnap < 1.2 {
                typealias S = Tokens.ThreadMotionSnap
                let a = S.amplitude * 2 * exp(-S.damping * sinceSnap)
                snap = a * sin(tau * (S.frequency / 10) * sinceSnap) * sin(.pi * u)
            }
            return base + snap
        case .thinking:
            // A slow loose wave, with a loop travelling along it.
            typealias M = Tokens.ThreadMotionThinking
            let head = (t * M.loopSpeed).truncatingRemainder(dividingBy: 1)
            let d = min(abs(u - head), 1 - abs(u - head))
            let bump = pow(1 - min(d / M.loopWidth, 1), 2)
            return sin(tau * (u * 2 - t * 0.35)) * M.amplitude * 4 + bump * 0.55
        case .writing:
            typealias M = Tokens.ThreadMotionWriting
            return sin(tau * (x / M.wavelength - t * M.speed)) * M.amplitude * 2.4
        case .tool:
            // Short stitches sliding along.
            typealias M = Tokens.ThreadMotionTool
            var phase = (x / 8 - t * M.slideSpeed * 2).truncatingRemainder(dividingBy: 1)
            if phase < 0 { phase += 1 }
            return (phase < 0.5 ? 1 : -1) * M.amplitude * 1.4
        case .waiting:
            // Straight, with a knot in the middle that bobs, and a tug now and then.
            typealias M = Tokens.ThreadMotionWaiting
            let tug = t.truncatingRemainder(dividingBy: M.tugEvery) < 0.25
            let bob = sin(tau * t * M.bobSpeed / 4) * 0.25
            let d = abs(u - 0.5)
            let knot = d < M.knotWidth * 2 ? 1 - d / (M.knotWidth * 2) : 0
            return knot * (0.8 + bob) * (tug ? 1.3 : 1)
        case .failed:
            return 0
        }
    }
}

/// A thread's line at a moment `t`, `sinceSnap` seconds after its agent finished, in
/// the rect it's given, for a stroke `stroke` wide.
struct ThreadLine: Shape {
    var mood: Mood
    var stroke: CGFloat
    var t: Double
    var sinceSnap: Double
    /// The mood it's easing from, and how far it is from it into `mood`, 0 to 1.
    var from: Mood? = nil
    var blend: Double = 1

    func path(in rect: CGRect) -> Path {
        let width = rect.width
        let mid = rect.midY
        let half = rect.height / 2
        let steps = max(Int(width / 1.5), 8)

        var path = Path()
        let end = mood == .failed ? 0.62 : 1.0
        for i in 0...steps {
            let u = end * Double(i) / Double(steps)
            let up = ThreadView.eased(from: from, to: mood, blend: blend) { ThreadView.lift($0, u: u, width: width, t: t, sinceSnap: sinceSnap) }
            let p = CGPoint(x: rect.minX + u * width, y: mid - up * (half - stroke))
            if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
        }
        if mood == .failed {
            // Frayed at the end.
            let fx = rect.minX + end * width
            for (dx, dy) in [(0.22, -0.8), (0.26, -0.2), (0.24, 0.35), (0.18, 0.9)] {
                path.move(to: CGPoint(x: fx, y: mid))
                path.addLine(to: CGPoint(x: fx + dx * width, y: mid + dy * (half - stroke)))
            }
        }
        if mood == .waiting {
            let r = max(half * 0.55, 2.5)
            path.addEllipse(in: CGRect(x: rect.midX - r, y: mid - r, width: r * 2, height: r * 2))
        }
        return path
    }
}

/// `-still`, for the UI tests, draws every thread still: after each tap XCUITest waits
/// for the app to go idle, which a thread moving in a long press's menu never lets it
/// do, so each such wait took a minute (LOO-751).
private let stillThreads = ProcessInfo.processInfo.arguments.contains("-still")

/// Whether a thread in this state moves, so its view keeps drawing frames: while the
/// agent works, and for the snap after it finishes, until `settled` says it's over.
func moves(_ mood: Mood, _ snapped: Date?, settled: Date? = nil) -> Bool {
    if stillThreads { return false }
    if mood != .idle && mood != .failed { return true }
    guard let snapped, snapped != settled else { return false }
    return Date.now.timeIntervalSince(snapped) < 1.2
}

extension View {
    /// Sets `settled` to `snapped` once its snap is over, so the view is drawn again then
    /// and its timeline pauses, rather than drawing frames for as long as it's shown.
    func settles(_ snapped: Date?, into settled: Binding<Date?>) -> some View {
        task(id: snapped) {
            guard let snapped else { return }
            let left = 1.2 - Date.now.timeIntervalSince(snapped)
            if left > 0 {
                try? await Task.sleep(for: .seconds(left + 0.02))
                if Task.isCancelled { return }
            }
            settled.wrappedValue = snapped
        }
    }
}

/// A thread at rest, as a shape: what a finished reply shows beside its agent's name.
struct StillThread: Shape {
    func path(in rect: CGRect) -> Path {
        let stroke = Tokens.ThreadStroke.small
        let mid = rect.midY
        let half = rect.height / 2
        let steps = max(Int(rect.width / 1.5), 8)
        var path = Path()
        for i in 0...steps {
            let u = Double(i) / Double(steps)
            let up = ThreadView.lift(.idle, u: u, width: rect.width, t: 0, sinceSnap: .infinity)
            let p = CGPoint(x: rect.minX + u * rect.width, y: mid - up * (half - stroke))
            if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
        }
        return path
    }
}

/// Voice mode's icon on the composer's main button (LOO-443): one wave, as the thread live
/// mode draws, `M2 12c2.5 0 3-5 6-5s3.5 10 7 10 3.5-5 7-5` on a 24 grid, fitted into the
/// view. SF Symbols has nothing like it.
struct ThreadGlyph: Shape {
    func path(in rect: CGRect) -> Path {
        let k = min(rect.width, rect.height) / 24
        let x0 = rect.midX - 12 * k
        let y0 = rect.midY - 12 * k
        func p(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x0 + x * k, y: y0 + y * k) }
        var path = Path()
        path.move(to: p(2, 12))
        path.addCurve(to: p(8, 7), control1: p(4.5, 12), control2: p(5, 7))
        path.addCurve(to: p(15, 17), control1: p(11, 7), control2: p(11.5, 17))
        path.addCurve(to: p(22, 12), control1: p(18.5, 17), control2: p(18.5, 12))
        return path
    }
}

/// An agent's thread in its shape (docs/architecture.md, "Its shape"): `points`, in a box from -1 to
/// 1, fitted into the view. Each mood bends it along its own line, as ThreadView bends
/// a straight thread, by a little less, so the shape still reads.
struct ShapeView: View {
    var points: [CGPoint]
    var mood: Mood
    var color: Color
    var snapped: Date?

    @State private var settled: Date?

    /// As ThreadView's: redrawn each frame while it moves, a plain shape while it's still.
    var body: some View {
        let style = StrokeStyle(lineWidth: Tokens.ThreadStroke.small, lineCap: .round, lineJoin: .round)
        Group {
            if moves(mood, snapped, settled: settled) {
                TimelineView(.animation(minimumInterval: 1 / 60)) { context in
                    ShapeLine(points: points, mood: mood, stroke: style.lineWidth, t: context.date.timeIntervalSinceReferenceDate,
                              sinceSnap: snapped.map { context.date.timeIntervalSince($0) } ?? .infinity)
                        .stroke(color, style: style)
                }
            } else {
                ShapeLine(points: points, mood: mood, stroke: style.lineWidth, t: 0, sinceSnap: .infinity)
                    .stroke(color, style: style)
            }
        }
        .settles(snapped, into: $settled)
        .accessibilityHidden(true)
    }
}

/// An agent's shape at a moment `t`, `sinceSnap` seconds after its agent finished, fitted
/// into the rect it's given, for a stroke `stroke` wide.
struct ShapeLine: Shape {
    var points: [CGPoint]
    var mood: Mood
    var stroke: CGFloat
    var t: Double
    var sinceSnap: Double

    /// How far its moods bend it, in points.
    nonisolated private static let room = 1.0

    /// The points with one more between each two, on a curve through them, so loops
    /// stay round when small.
    nonisolated private static func finer(_ p: [CGPoint]) -> [CGPoint] {
        var out: [CGPoint] = []
        for i in p.indices {
            out.append(p[i])
            if i + 1 < p.count {
                let p0 = p[max(i - 1, 0)], p1 = p[i], p2 = p[i + 1], p3 = p[min(i + 2, p.count - 1)]
                out.append(CGPoint(x: (-p0.x + 9 * p1.x + 9 * p2.x - p3.x) / 16, y: (-p0.y + 9 * p1.y + 9 * p2.y - p3.y) / 16))
            }
        }
        return out
    }

    func path(in rect: CGRect) -> Path {
        let scale = (min(rect.width, rect.height) - 2 * stroke - Self.room) / 2
        let base = Self.finer(points).map { CGPoint(x: rect.midX + $0.x * scale, y: rect.midY + $0.y * scale) }
        guard base.count > 1, scale > 0 else { return Path() }
        var along = [0.0]
        for i in 1..<base.count {
            along.append(along[i - 1] + hypot(base[i].x - base[i - 1].x, base[i].y - base[i - 1].y))
        }
        let length = max(along[along.count - 1], 1)
        var path = Path()
        for i in base.indices {
            let u = along[i] / length
            let a = base[max(i - 1, 0)], b = base[min(i + 1, base.count - 1)]
            let d = max(hypot(b.x - a.x, b.y - a.y), 1e-6)
            let (tx, ty) = ((b.x - a.x) / d, (b.y - a.y) / d)
            let up = ThreadView.lift(mood, u: u, width: length, t: t, sinceSnap: sinceSnap) * Self.room
            // A failed thread hangs, its far end lowest.
            let sag = mood == .failed ? u * u * Self.room * 1.6 : 0
            let p = CGPoint(x: base[i].x + ty * up, y: base[i].y - tx * up + sag)
            if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
        }
        return path
    }
}

#Preview("Threads") {
    VStack(alignment: .leading, spacing: 16) {
        ForEach([Mood.idle, .thinking, .writing, .tool, .waiting, .failed], id: \.self) { m in
            HStack {
                ThreadView(mood: m, color: P.thread("periwinkle")).frame(width: 40, height: 14)
                ShapeView(points: Tokens.ThreadShape.yarn, mood: m, color: P.thread("periwinkle")).frame(width: 26, height: 22)
                Text("\(String(describing: m))").font(Fonts.small)
            }
        }
    }
    .padding()
}
