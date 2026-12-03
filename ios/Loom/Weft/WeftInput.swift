import SwiftUI
import UIKit

// What a view's pointer and key handlers hear (docs/weft-ir.md, "Input"), named as the
// web names it, as desktop/src/weft/input.rs has it: where on the node, in its own points
// or its drawing's viewBox space, which finger, and which keys. A node with pointer
// handlers takes the touches on it, each finger its own, and the chat doesn't scroll
// under a drag that started there.

/// A node's pointer handlers (`ptr`).
struct WPtr: Equatable, Sendable {
    var down: String?
    var move: String?
    var up: String?
    var hover: String?
    var wheel: String?

    init?(_ v: JSON) {
        func h(_ k: String) -> String? { v[k].string.flatMap { $0.isEmpty ? nil : $0 } }
        down = h("down")
        move = h("move")
        up = h("up")
        hover = h("hover")
        wheel = h("wheel")
        if down == nil && move == nil && up == nil && hover == nil && wheel == nil { return nil }
    }

    /// Whether a touch on it is its own: pressed, moved or let go.
    var holds: Bool { down != nil || move != nil || up != nil }
}

/// A node's key handlers (`keys`).
struct WKeys: Equatable, Sendable {
    var down: String?
    var up: String?

    init?(_ v: JSON) {
        down = v["down"].string.flatMap { $0.isEmpty ? nil : $0 }
        up = v["up"].string.flatMap { $0.isEmpty ? nil : $0 }
        if down == nil && up == nil { return nil }
    }
}

enum WeftInput {
    /// Moves and hovers go at most this often: a frame, at 60 a second.
    static let frame: TimeInterval = 0.016

    private static func round2(_ v: Double) -> Double { (v * 100).rounded() / 100 }

    /// Where `p`, in a node `size` big, is for its handlers: in its own points from its top
    /// left, or, for a drawing, in its viewBox space.
    static func local(_ p: CGPoint, _ size: CGSize, drawing: WDraw?) -> (Double, Double) {
        var (x, y) = (Double(p.x), Double(p.y))
        if let d = drawing, !d.icon, d.vb.count == 4 {
            let (vx, vy, vw, vh) = (d.vb[0], d.vb[1], d.vb[2], d.vb[3])
            let w = max(Double(size.width), 1e-6), h = max(Double(size.height), 1e-6)
            if d.fill {
                x = vx + x / w * vw
                y = vy + y / h * vh
            } else {
                let k = max(min(w / max(vw, 1e-6), h / max(vh, 1e-6)), 1e-6)
                x = vx + (x - (w - vw * k) / 2) / k
                y = vy + (y - (h - vh * k) / 2) / k
            }
        }
        return (round2(x), round2(y))
    }

    /// A pointer's value: `{x, y, id, kind, buttons, shift, alt, ctrl, meta}`.
    static func pointer(_ at: (Double, Double), id: Int, kind: String, pressed: Bool, mods: UIKeyModifierFlags) -> JSON {
        .object([
            "x": .number(at.0), "y": .number(at.1), "id": JSON(id), "kind": JSON(kind), "buttons": JSON(pressed ? 1 : 0),
            "shift": JSON(mods.contains(.shift)), "alt": JSON(mods.contains(.alternate)),
            "ctrl": JSON(mods.contains(.control)), "meta": JSON(mods.contains(.command)),
        ])
    }

    /// A touch's kind, as the web names it.
    static func kind(_ t: UITouch) -> String {
        switch t.type {
        case .pencil: return "pen"
        case .indirectPointer: return "mouse"
        default: return "touch"
        }
    }

    /// A key's value: `{key, code, shift, alt, ctrl, meta, repeat}`, as the web names them.
    static func key(_ k: KeyPress) -> JSON {
        let (name, code) = names(k.key, k.characters)
        let m = k.modifiers
        return .object([
            "key": JSON(name), "code": JSON(code),
            "shift": JSON(m.contains(.shift)), "alt": JSON(m.contains(.option)), "ctrl": JSON(m.contains(.control)),
            "meta": JSON(m.contains(.command)), "repeat": JSON(k.phase == .repeat),
        ])
    }

    /// The web's `key` and `code` for a key pressed and what it types.
    static func names(_ key: KeyEquivalent, _ typed: String) -> (String, String) {
        let named: [(KeyEquivalent, String, String)] = [
            (.return, "Enter", "Enter"), (.escape, "Escape", "Escape"), (.delete, "Backspace", "Backspace"),
            (.deleteForward, "Delete", "Delete"), (.tab, "Tab", "Tab"), (.space, " ", "Space"),
            (.home, "Home", "Home"), (.end, "End", "End"), (.pageUp, "PageUp", "PageUp"), (.pageDown, "PageDown", "PageDown"),
            (.leftArrow, "ArrowLeft", "ArrowLeft"), (.rightArrow, "ArrowRight", "ArrowRight"),
            (.upArrow, "ArrowUp", "ArrowUp"), (.downArrow, "ArrowDown", "ArrowDown"),
        ]
        if let n = named.first(where: { $0.0 == key }) { return (n.1, n.2) }
        let c = key.character
        let code: String
        if c.isASCII, c.isLetter {
            code = "Key\(c.uppercased())"
        } else if c.isASCII, c.isNumber {
            code = "Digit\(c)"
        } else {
            let marks: [Character: String] = ["-": "Minus", "=": "Equal", "[": "BracketLeft", "]": "BracketRight", "\\": "Backslash",
                                              ";": "Semicolon", "'": "Quote", ",": "Comma", ".": "Period", "/": "Slash", "`": "Backquote"]
            code = marks[c] ?? ""
        }
        return (typed.isEmpty ? String(c) : typed, code)
    }
}

/// The touches on a node with pointer handlers: each finger's press, its moves while it's
/// down and its letting go, in the node's own points.
struct WTouchPad: UIViewRepresentable {
    var ptr: WPtr
    /// Where a touch is, in what its handlers hear.
    var place: (CGPoint, CGSize) -> (Double, Double)
    var send: (_ handler: String, _ value: JSON, _ soon: Bool) -> Void
    /// A tap on a node that has a press of its own too.
    var tapped: (() -> Void)?
    /// A touch on it, which sends the view's keys to its node.
    var touched: () -> Void
    /// A finger down on it (true) or lifted, so the view's hovers stay quiet meanwhile.
    var held: (Bool) -> Void = { _ in }

    func makeUIView(context: Context) -> WTouchView { WTouchView() }

    func updateUIView(_ v: WTouchView, context: Context) {
        v.ptr = ptr
        v.place = place
        v.send = send
        v.tapped = tapped
        v.touched = touched
        v.held = held
    }

    /// Gone with a finger still down: it lets go.
    static func dismantleUIView(_ v: WTouchView, coordinator: ()) {
        v.letGo()
    }
}

final class WTouchView: UIView {
    var ptr: WPtr?
    var place: (CGPoint, CGSize) -> (Double, Double) = { p, _ in (Double(p.x), Double(p.y)) }
    var send: (String, JSON, Bool) -> Void = { _, _, _ in }
    var tapped: (() -> Void)?
    var touched: () -> Void = {}
    var held: (Bool) -> Void = { _ in }
    /// Each finger down, by the touch, with its id and where it started.
    private var fingers: [ObjectIdentifier: (id: Int, from: CGPoint)] = [:]
    private var nextFinger = 1
    /// The scroll views it stopped while a finger is down, to start again after.
    private var stopped: [UIScrollView] = []

    init() {
        super.init(frame: .zero)
        isMultipleTouchEnabled = true
        backgroundColor = .clear
    }

    required init?(coder: NSCoder) { fatalError() }

    private func value(_ t: UITouch, _ e: UIEvent?, pressed: Bool) -> JSON {
        let at = place(t.location(in: self), bounds.size)
        return WeftInput.pointer(at, id: fingers[ObjectIdentifier(t)]?.id ?? 1, kind: WeftInput.kind(t), pressed: pressed, mods: e?.modifierFlags ?? [])
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent?) {
        touched()
        // A drag's moves are its own: the chat doesn't scroll under it.
        if ptr?.move != nil && stopped.isEmpty {
            var v = superview
            while let s = v {
                if let sv = s as? UIScrollView, sv.panGestureRecognizer.isEnabled {
                    sv.panGestureRecognizer.isEnabled = false
                    stopped.append(sv)
                }
                v = s.superview
            }
        }
        for t in touches {
            fingers[ObjectIdentifier(t)] = (nextFinger, t.location(in: self))
            nextFinger += 1
            held(true)
            if let h = ptr?.down { send(h, value(t, event, pressed: true), false) }
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent?) {
        guard let h = ptr?.move else { return }
        for t in touches { send(h, value(t, event, pressed: true), true) }
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent?) {
        lift(touches, event, tap: true)
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent?) {
        lift(touches, event, tap: false)
    }

    private func lift(_ touches: Set<UITouch>, _ event: UIEvent?, tap: Bool) {
        for t in touches {
            let from = fingers[ObjectIdentifier(t)]?.from
            if from != nil { held(false) }
            if let h = ptr?.up { send(h, value(t, event, pressed: false), false) }
            fingers[ObjectIdentifier(t)] = nil
            if tap, let from, let tapped, hypot(t.location(in: self).x - from.x, t.location(in: self).y - from.y) < 10 { tapped() }
        }
        if fingers.isEmpty {
            for s in stopped { s.panGestureRecognizer.isEnabled = true }
            stopped = []
        }
    }

    /// Each finger still down let go without a word to the view, and the chat's
    /// scrolling back.
    func letGo() {
        for _ in fingers { held(false) }
        fingers = [:]
        for s in stopped { s.panGestureRecognizer.isEnabled = true }
        stopped = []
    }
}
