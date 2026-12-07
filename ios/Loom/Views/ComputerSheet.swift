import SwiftUI
import UIKit

/// An agent's computer, from the monitor in its chat's header (docs/computers.md, "Agent computers",
/// "Watching and taking over"), as the desktop's panel draws it (pick B): a system sheet titled with
/// the agent's thread and name, with Close (LOO-554), and the screen first, as big as the sheet
/// lets it be, with the controls in a pill on it. Take control at the
/// bottom; once the person has it, a pill at the top says so, with the keyboard and Give
/// back. With control, a tap clicks, a long press right-clicks, a drag drags and two
/// fingers scroll. A pinch zooms, and two fingers move what's zoomed.
struct ComputerSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    let agentId: String
    @State private var typing = false

    var body: some View {
        let model = session.model
        let c = model.computer(agentId)
        let agent = model.agent(agentId)
        NavigationStack {
            VStack(spacing: 0) {
                GeometryReader { g in
                    let fit = fitted(CGSize(width: g.size.width - 2 * Tokens.Space.m, height: g.size.height - Tokens.Space.s), model.computers.screen)
                    ZStack {
                        ScreenSurface(
                            picture: model.computers.picture,
                            decoded: model.computers.decoded,
                            screen: model.computers.screen,
                            control: c.running && c.person,
                            typing: $typing,
                            send: { input in session.send(model.computerInput(input)) },
                            shown: { w, h in session.send(model.showScreen(width: w, height: h)) }
                        )
                        .frame(width: fit.width, height: fit.height)
                        .background(Color.black, ignoresSafeAreaEdges: [])
                        .clipShape(RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous))
                        .overlay {
                            if model.computers.picture == nil && model.computers.decoded == nil {
                                Text(c.running ? "Waiting for its screen…" : c.status)
                                    .font(Fonts.ui(Tokens.PhoneSize.small))
                                    .foregroundStyle(.white.opacity(0.8))
                                    .multilineTextAlignment(.center)
                                    .padding(Tokens.Space.l)
                                    .allowsHitTesting(false)
                            }
                        }
                        .overlay(alignment: c.person ? .top : .bottom) {
                            if c.running {
                                pill(c).padding(Tokens.Space.s)
                            }
                        }
                    }
                    .padding(.top, Tokens.Space.s)
                    .frame(width: g.size.width, height: g.size.height, alignment: .top)
                }
                if !c.asked.isEmpty {
                    // What the agent asked the person to do on it, while it waits.
                    Text(c.asked)
                        .font(Fonts.ui(Tokens.PhoneSize.small))
                        .foregroundStyle(P.ink)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(Tokens.Space.l)
                }
            }
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    HStack(spacing: 6) {
                        if let agent {
                            ThreadView(mood: model.mood(agent.id), color: P.thread(agent.color))
                                .frame(width: 18, height: 10)
                        }
                        Text(agent?.name ?? "")
                            .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                            .foregroundStyle(P.ink)
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Close", systemImage: "xmark") { dismiss() }
                }
            }
        }
        .presentationDragIndicator(.visible)
        // A drag on the screen is the computer's while the person has it, not the sheet's.
        .interactiveDismissDisabled(c.person)
        .onAppear {
            session.send(model.watchComputer(agentId))
            if ProcessInfo.processInfo.arguments.contains("-control") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) { session.send(session.model.takeComputer(true)) }
            }
        }
        .onDisappear {
            if c.person { session.send(model.takeComputer(false)) }
            session.send(model.watchComputer(nil))
        }
        .onChange(of: c.person) { _, has in
            if !has { typing = false }
        }
    }

    /// Take control, or, while the person has it, that they do, the keyboard and Give back.
    @ViewBuilder
    private func pill(_ c: AgentComputer) -> some View {
        HStack(spacing: Tokens.Space.m) {
            if c.person {
                Text("You have control")
                Button {
                    typing.toggle()
                } label: {
                    Image(systemName: typing ? "keyboard.chevron.compact.down" : "keyboard")
                }
                .accessibilityLabel(typing ? "Hide the keyboard" : "Keyboard")
                Button("Give back") {
                    typing = false
                    session.send(session.model.takeComputer(false))
                }
                .fontWeight(.semibold)
            } else {
                Button {
                    session.send(session.model.takeComputer(true))
                } label: {
                    Label("Take control", systemImage: "cursorarrow")
                }
            }
        }
        .font(Fonts.ui(Tokens.PhoneSize.small, .medium))
        .foregroundStyle(.white)
        .padding(.horizontal, Tokens.Space.m)
        .padding(.vertical, Tokens.Space.s)
        .background(.black.opacity(0.72), in: Capsule())
        .buttonStyle(.plain)
    }

    /// The screen's size in `room`, its own shape kept.
    private func fitted(_ room: CGSize, _ screen: (width: Double, height: Double)) -> CGSize {
        let aspect = screen.width / max(screen.height, 1)
        let w = min(room.width, room.height * aspect)
        return CGSize(width: w, height: w / aspect)
    }
}

/// The screen's picture, and the person's touches on it in the screen's own pixels.
struct ScreenSurface: UIViewRepresentable {
    var picture: Data?
    /// The screen as video (LOO-805), decoded: shown in place of `picture` when there is one.
    var decoded: CGImage?
    var screen: (width: Double, height: Double)
    var control: Bool
    @Binding var typing: Bool
    var send: ([String: JSON]) -> Void
    /// The size it's shown at, in the phone's pixels, zoom and all.
    var shown: (Double, Double) -> Void

    func makeUIView(context: Context) -> ScreenView {
        ScreenView()
    }

    func updateUIView(_ v: ScreenView, context: Context) {
        v.screen = screen
        v.control = control
        v.send = send
        v.shown = shown
        v.keysEnded = { typing = false }
        if let decoded {
            if v.decoded !== decoded {
                v.decoded = decoded
                v.picture = nil
                v.image.image = UIImage(cgImage: decoded)
            }
        } else if v.picture != picture || v.decoded != nil {
            v.decoded = nil
            v.picture = picture
            v.image.image = picture.flatMap(UIImage.init(data:))
        }
        v.keys.wanted(typing && control)
    }
}

final class ScreenView: UIView, UIGestureRecognizerDelegate {
    let image = UIImageView()
    let keys = KeyCatcher()
    var picture: Data?
    var decoded: CGImage?
    var screen = (width: 1920.0, height: 1080.0)
    var control = false {
        didSet { for g in controlling { g.isEnabled = control } }
    }
    var send: ([String: JSON]) -> Void = { _ in }
    var shown: (Double, Double) -> Void = { _, _ in }
    var keysEnded: () -> Void = {}
    private var zoom: CGFloat = 1
    private var offset = CGPoint.zero
    private var controlling: [UIGestureRecognizer] = []
    private var scrolled = CGPoint.zero
    private var lastShown = CGSize.zero

    init() {
        super.init(frame: .zero)
        clipsToBounds = true
        image.contentMode = .scaleToFill
        addSubview(image)
        addSubview(keys)
        keys.typed = { [weak self] input in self?.send(input) }
        keys.ended = { [weak self] in self?.keysEnded() }
        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped))
        let hold = UILongPressGestureRecognizer(target: self, action: #selector(held))
        let drag = UIPanGestureRecognizer(target: self, action: #selector(dragged))
        drag.maximumNumberOfTouches = 1
        let two = UIPanGestureRecognizer(target: self, action: #selector(twoFingers))
        two.minimumNumberOfTouches = 2
        let pinch = UIPinchGestureRecognizer(target: self, action: #selector(pinched))
        for g in [tap, hold, drag, two, pinch] as [UIGestureRecognizer] {
            g.delegate = self
            addGestureRecognizer(g)
        }
        controlling = [tap, hold, drag]
        for g in controlling { g.isEnabled = false }
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        image.transform = .identity
        image.frame = bounds
        place()
        tellShown()
    }

    private func place() {
        image.transform = CGAffineTransform(translationX: offset.x, y: offset.y).scaledBy(x: zoom, y: zoom)
    }

    /// The size it's shown at changed: the instance sends pictures that big.
    private func tellShown() {
        let scale = window?.screen.scale ?? 3
        let size = CGSize(width: bounds.width * zoom * scale, height: bounds.height * zoom * scale)
        guard size.width > 0, size != lastShown else { return }
        lastShown = size
        shown(size.width, size.height)
    }

    /// Where `g` is, in the screen's own pixels.
    private func at(_ g: UIGestureRecognizer) -> [String: JSON] {
        let p = g.location(in: image)
        let w = image.bounds.width, h = image.bounds.height
        let x = Int((min(max(p.x / max(w, 1), 0), 1) * screen.width).rounded())
        let y = Int((min(max(p.y / max(h, 1), 0), 1) * screen.height).rounded())
        return ["x": JSON(x), "y": JSON(y)]
    }

    private func input(_ kind: String, _ g: UIGestureRecognizer, _ more: [String: JSON] = [:]) {
        var args = at(g)
        args["kind"] = JSON(kind)
        args.merge(more) { _, new in new }
        send(args)
    }

    @objc private func tapped(_ g: UITapGestureRecognizer) {
        input("click", g, ["button": "left", "count": 1])
    }

    @objc private func held(_ g: UILongPressGestureRecognizer) {
        if g.state == .began { input("click", g, ["button": "right", "count": 1]) }
    }

    @objc private func dragged(_ g: UIPanGestureRecognizer) {
        switch g.state {
        case .began: input("down", g, ["button": "left"])
        case .changed: input("move", g)
        case .ended, .cancelled, .failed: input("up", g, ["button": "left"])
        default: break
        }
    }

    /// Two fingers: what's zoomed moves, and at its own size the computer scrolls, while
    /// the person has control.
    @objc private func twoFingers(_ g: UIPanGestureRecognizer) {
        let t = g.translation(in: self)
        g.setTranslation(.zero, in: self)
        if zoom > 1 {
            offset.x += t.x
            offset.y += t.y
            clampOffset()
            place()
            return
        }
        guard control else { return }
        // In the screen's pixels, as a browser's wheel gives them: fingers up scroll down.
        let per = screen.height / max(Double(bounds.height), 1)
        scrolled.x -= t.x * per
        scrolled.y -= t.y * per
        let dx = Int(scrolled.x), dy = Int(scrolled.y)
        guard dx != 0 || dy != 0 else { return }
        scrolled.x -= CGFloat(dx)
        scrolled.y -= CGFloat(dy)
        input("wheel", g, ["dx": JSON(dx), "dy": JSON(dy)])
    }

    @objc private func pinched(_ g: UIPinchGestureRecognizer) {
        zoom = min(max(zoom * g.scale, 1), 4)
        g.scale = 1
        if zoom == 1 { offset = .zero }
        clampOffset()
        place()
        if g.state == .ended { tellShown() }
    }

    /// What's zoomed stays over the view.
    private func clampOffset() {
        let mx = bounds.width * (zoom - 1) / 2, my = bounds.height * (zoom - 1) / 2
        offset.x = min(max(offset.x, -mx), mx)
        offset.y = min(max(offset.y, -my), my)
    }

    func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
        // A pinch and two fingers moving go together.
        (g is UIPinchGestureRecognizer && other is UIPanGestureRecognizer) || (g is UIPanGestureRecognizer && other is UIPinchGestureRecognizer)
    }
}

/// The keyboard, for the person's keys on the computer: each character typed goes as
/// text, and Return and Delete as their keys.
final class KeyCatcher: UIView, UIKeyInput {
    var typed: ([String: JSON]) -> Void = { _ in }
    var ended: () -> Void = {}
    var autocorrectionType: UITextAutocorrectionType = .no
    var autocapitalizationType: UITextAutocapitalizationType = .none
    var spellCheckingType: UITextSpellCheckingType = .no
    var smartQuotesType: UITextSmartQuotesType = .no
    var smartDashesType: UITextSmartDashesType = .no
    var smartInsertDeleteType: UITextSmartInsertDeleteType = .no

    override var canBecomeFirstResponder: Bool { true }
    var hasText: Bool { true }

    func insertText(_ text: String) {
        if text == "\n" {
            typed(["kind": "key", "key": "Enter"])
        } else {
            typed(["kind": "text", "text": JSON(text)])
        }
    }

    func deleteBackward() {
        typed(["kind": "key", "key": "Backspace"])
    }

    /// Shows the keyboard, or puts it away.
    func wanted(_ on: Bool) {
        if on, !isFirstResponder {
            becomeFirstResponder()
        } else if !on, isFirstResponder {
            _ = resignFirstResponder()
        }
    }

    override func resignFirstResponder() -> Bool {
        let done = super.resignFirstResponder()
        DispatchQueue.main.async { [weak self] in self?.ended() }
        return done
    }
}
