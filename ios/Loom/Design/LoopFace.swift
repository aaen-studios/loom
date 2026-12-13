import SwiftUI

/// The same contours and automatic name mapping as desktop/src/loops.rs.
struct LoopFace: View {
    nonisolated static let names = ["Biscuit", "Pip", "Juniper", "Moss", "Otto", "Casper", "Sprout", "Bun",
                        "Finn", "Dot", "Scout", "Clover", "Rook", "Peach", "Tango"]
    nonisolated private static let contours: [String: [[CGFloat]]] = {
        guard let url = Bundle.main.url(forResource: "loops", withExtension: "json"),
              let data = try? Data(contentsOf: url) else { return [:] }
        return (try? JSONDecoder().decode([String: [[CGFloat]]].self, from: data)) ?? [:]
    }()

    let name: String
    let color: String
    var side: CGFloat
    var mood: Mood = .idle
    var snapped: Date?
    @Environment(\.accessibilityReduceMotion) private var reduce
    @State private var settled: Date?

    nonisolated static func character(_ name: String) -> String {
        names.first { $0.caseInsensitiveCompare(name) == .orderedSame } ?? names[Int(Yarn.seed(name) % UInt64(names.count))]
    }

    var body: some View {
        let face = Self.character(name)
        let moving = !reduce && moves(mood, snapped, settled: settled)
        Group {
            if moving {
                TimelineView(.animation(minimumInterval: 1 / 24)) { tick in
                    let t = tick.date.timeIntervalSinceReferenceDate + Double(Yarn.seed(face) % 100) / 10
                    let blink = t.truncatingRemainder(dividingBy: 5.1) < 0.13 || snapped.map { tick.date.timeIntervalSince($0) < 0.48 } == true
                    drawing(face, beat: Self.beat(mood, t), blink: blink)
                }
            } else {
                drawing(face, beat: 0, blink: false)
            }
        }
        .frame(width: side, height: side)
        .settles(snapped, into: $settled)
        .accessibilityHidden(true)
    }

    private static func beat(_ mood: Mood, _ t: Double) -> CGFloat {
        switch mood {
        case .thinking: sin(2.9 * t) * 0.9
        case .writing, .tool: sin(7 * t)
        case .waiting: max(0, sin(4 * t))
        default: 0
        }
    }

    private func drawing(_ face: String, beat: CGFloat, blink: Bool) -> some View {
        let path = Self.path(face, side: side, beat: beat, blink: blink, mood: mood)
        return path.stroke(P.thread(color), style: StrokeStyle(lineWidth: max(1.35, side * (side > 45 ? 0.053 : 0.068)),
                                                               lineCap: .round, lineJoin: .round))
    }

    nonisolated static func path(_ face: String, side: CGFloat, beat: CGFloat = 0, blink: Bool = false, mood: Mood = .idle) -> Path {
        func p(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            let dx = max(0, -y - 20) * beat * 0.15
            return CGPoint(x: (50 + x + dx) * side / 100, y: (50 + y) * side / 100)
        }
        var path = Path()
        for segment in contours[face] ?? [] {
            func point(_ index: Int) -> CGPoint { p(segment[index], segment[index + 1]) }
            switch segment.count {
            case 3 where segment[0] == 0: path.move(to: point(1))
            case 3: path.addLine(to: point(1))
            case 5: path.addQuadCurve(to: point(3), control: point(1))
            case 7: path.addCurve(to: point(5), control1: point(1), control2: point(3))
            default: break
            }
        }
        path.move(to: p(-30, 8))
        path.addCurve(to: p(-9, 39), control1: p(-31, 26), control2: p(-33, 39))
        path.addQuadCurve(to: p(17 + beat * 9, 37 + beat * 3), control: p(7, 40))
        for eye: CGFloat in [-10.5, 10.5] {
            let x = eye + 4 * beat
            let y: CGFloat = mood == .thinking ? -4 : (mood == .failed || mood == .writing ? 3 : 0)
            if blink || mood == .failed {
                path.move(to: p(x - 4.5, y))
                path.addQuadCurve(to: p(x + 4.5, y), control: p(x, y + (mood == .failed ? 5.5 : -6)))
            } else {
                path.move(to: p(x, y - 4.1))
                path.addLine(to: p(x, y + 4.1))
            }
        }
        return path
    }
}

extension Agent {
    /// The agent's Loop: its own, or the automatic one for its name, which stands in for
    /// its own picture (docs/agents.md, "Its picture") until the iPhone draws that.
    var face: String { shape.isEmpty || shape == "picture" ? name : shape }
}
