#if DEBUG
import QuartzCore
import UIKit

/// With `LOOM_METER` naming a folder at launch, each frame the screen shows is written to
/// `frames.csv` there: when it came, how long since the one before, how far the chat is
/// from its end, whether it follows the end, and how many message rows were drawn again so
/// far. ChatScrollUITests reads it for the hitches while a reply streams and how closely
/// the chat follows it (ios/README.md, "Driving it").
@MainActor
final class FrameMeter: NSObject {
    static let shared = FrameMeter()

    /// Whether it's measuring: only with `LOOM_METER` set, in a debug build.
    static let on = ProcessInfo.processInfo.environment["LOOM_METER"].map { !$0.isEmpty } ?? false

    /// How far the chat's end is under its visible part, in points, as the chat last
    /// said; 0 at its end.
    var fromEnd: CGFloat = 0
    /// Whether the chat follows its end as it grows.
    var following = true
    /// How many times a message's row was drawn again.
    var rows = 0

    private var link: CADisplayLink?
    private var last: CFTimeInterval = 0
    private var lines: [String] = []
    private var file: FileHandle?

    /// Counts a message's row drawn again, while measuring.
    static func row() {
        if on { shared.rows += 1 }
    }

    func start() {
        guard FrameMeter.on, link == nil, let dir = ProcessInfo.processInfo.environment["LOOM_METER"] else { return }
        let path = (dir as NSString).appendingPathComponent("frames.csv")
        FileManager.default.createFile(atPath: path, contents: Data("at,dt,fromEnd,following,rows\n".utf8))
        file = FileHandle(forWritingAtPath: path)
        let link = CADisplayLink(target: self, selector: #selector(tick(_:)))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    @objc private func tick(_ link: CADisplayLink) {
        let now = link.timestamp
        let dt = last > 0 ? now - last : 0
        last = now
        // The wall clock, which the UI tests' process shares.
        let at = Date().timeIntervalSince1970
        lines.append(String(format: "%.4f,%.2f,%.1f,%d,%d", at, dt * 1000, fromEnd, following ? 1 : 0, rows))
        if lines.count >= 30 { flush() }
    }

    private func flush() {
        guard let file, !lines.isEmpty else { return }
        file.write(Data((lines.joined(separator: "\n") + "\n").utf8))
        lines.removeAll(keepingCapacity: true)
    }
}
#endif
