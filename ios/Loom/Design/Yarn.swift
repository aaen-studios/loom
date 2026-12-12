import SwiftUI
import UIKit

/// A loom as its ball of yarn, as the desktop draws a server (desktop/src/thread.rs,
/// `yarn`): a soft ball in a thread colour picked from its address, with four strands
/// wound round it, each tilted its own way, so each loom looks like itself on every
/// device. Grey while it can't be reached, and a dashed ring where the ball would be
/// while it's signed out.
struct Yarn: View {
    /// The loom's address, which its colour and strands come from (`Yarn.seed`), so a name
    /// the person gives it doesn't change them.
    var address: String
    var state: Yarn.State = .wound
    var size: CGFloat = 26

    enum State { case wound, loose, empty }

    var body: some View {
        Canvas { ctx, box in
            Yarn.draw(in: &ctx, box: CGRect(origin: .zero, size: box), address: address, state: state)
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    /// The thread colours the desktop picks a server's yarn from, in its order
    /// (desktop/src/app.rs, `COLORS`).
    static let colors = ["periwinkle", "apricot", "mint", "pink", "sky", "gold", "lavender"]

    /// What the yarn is drawn from: the address without its scheme or a closing slash, as
    /// the desktop's `server_name` has it.
    static func name(_ address: String) -> String {
        var s = address
        for p in ["https://", "http://"] where s.hasPrefix(p) { s.removeFirst(p.count) }
        while s.hasSuffix("/") { s.removeLast() }
        return s
    }

    /// FNV-1a of the name's bytes, as `thread::seed_of`.
    nonisolated static func seed(_ name: String) -> UInt64 {
        name.utf8.reduce(0xcbf2_9ce4_8422_2325) { h, b in (h ^ UInt64(b)) &* 0x0100_0000_01b3 }
    }

    /// The next of a little sequence of numbers from 0 to 1, as `thread::next`.
    static func next(_ s: inout UInt64) -> CGFloat {
        s ^= s << 13
        s ^= s >> 7
        s ^= s << 17
        return CGFloat(s >> 40) / CGFloat(UInt64(1) << 24)
    }

    static func tint(_ address: String) -> Color {
        P.thread(colors[Int(seed(name(address)) % UInt64(colors.count))])
    }

    static func draw(in ctx: inout GraphicsContext, box: CGRect, address: String, state: State) {
        let s = min(box.width, box.height)
        let c = CGPoint(x: box.midX, y: box.midY)
        let r = s * 0.39
        let line = max(s * 0.06, 1.2)
        let color = state == .wound ? tint(address) : P.ink3
        if state == .empty {
            var dashes = Path()
            for k in 0..<12 {
                let a0 = CGFloat.pi * 2 * CGFloat(k) / 12
                dashes.addArc(center: c, radius: r, startAngle: .radians(a0), endAngle: .radians(a0 + .pi / 12), clockwise: false)
            }
            ctx.stroke(dashes, with: .color(color.opacity(0.7)), lineWidth: line * 0.8)
            return
        }
        ctx.fill(Path(ellipseIn: CGRect(x: c.x - r * 1.04, y: c.y - r * 1.04, width: r * 2.08, height: r * 2.08)), with: .color(color.opacity(0.22)))
        var rng = seed(name(address)) | 1
        var strands = Path()
        for _ in 0..<4 {
            let tilt = next(&rng) * .pi * 2
            let squash = 0.2 + next(&rng) * 0.6
            let (co, sn) = (cos(tilt), sin(tilt))
            for i in 0...24 {
                let u = CGFloat.pi * CGFloat(i) / 24
                let (lx, ly) = (r * 0.92 * cos(u), r * 0.92 * squash * sin(u))
                let p = CGPoint(x: c.x + lx * co - ly * sn, y: c.y + lx * sn + ly * co)
                if i == 0 { strands.move(to: p) } else { strands.addLine(to: p) }
            }
        }
        ctx.stroke(strands, with: .color(color), style: StrokeStyle(lineWidth: line, lineCap: .round))
    }

    /// The yarn as a picture for a menu's item, which can't hold a view: in its colours,
    /// with a dot at its corner while something new waits there.
    @MainActor
    static func image(_ address: String, state: State, dot: Bool, size: CGFloat = 26, dark: Bool) -> UIImage {
        let view = ZStack(alignment: .topTrailing) {
            Yarn(address: address, state: state, size: size)
            if dot {
                Circle().fill(P.ink).frame(width: size * 0.3, height: size * 0.3)
            }
        }
        .environment(\.colorScheme, dark ? .dark : .light)
        let renderer = ImageRenderer(content: view)
        renderer.scale = UITraitCollection.current.displayScale
        return (renderer.uiImage ?? UIImage()).withRenderingMode(.alwaysOriginal)
    }
}
