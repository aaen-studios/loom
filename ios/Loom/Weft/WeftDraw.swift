import SwiftUI
import UIKit
import UniformTypeIdentifiers

// A view drawn natively, in SwiftUI: each node of its tree as the view it is, its style as
// SwiftUI's, its boxes laid out by `WeftBoxLayout`, its drawings and charts painted
// (`WeftPaint.swift`). What a person does in it, a press, a form sent, a field its logic
// hears, goes to the chat as a `WAct`; which tab shows, what's open and what's typed stay
// in the view's own `WeftUi`, as desktop/src/weft/draw.rs has it.

/// One view in the chat.
struct WeftBlock: View {
    var view: WeftView
    /// The agent's colour, `accent`.
    var tint: Color
    /// The pictures it shows, by SHA-256, as the app keeps them.
    var files: [String: String] = [:]
    /// What the person filtered and sorted in it here, which the drawn tree is for.
    var picked: WeftPicked?
    /// What its sounds go by here (`WeftAudio.key`): "" where it can't sound.
    var key = ""
    /// What the instance said was wrong with a form sent from here.
    var invalid: WeftInvalid?
    var act: (WAct) -> Void

    @State private var ui: WeftUi

    /// `own`, its loom, message and view, keeps what the person put in it and didn't send
    /// while they're away from it; "" where nothing is kept.
    init(view: WeftView, tint: Color, files: [String: String] = [:], picked: WeftPicked? = nil, key: String = "", own: String = "", invalid: WeftInvalid? = nil, act: @escaping (WAct) -> Void) {
        self.view = view
        self.tint = tint
        self.files = files
        self.picked = picked
        self.key = key
        self.invalid = invalid
        self.act = act
        _ui = State(initialValue: WeftUi.state(own))
    }

    @State private var width: Double = 0
    @FocusState private var keysOn: Bool
    @Environment(\.colorScheme) private var scheme
    @Environment(\.accessibilityReduceMotion) private var still

    var body: some View {
        let audio = WeftAudio.shared
        let _ = audio.changes
        // While its sequencers play, it's drawn each frame, the step heard now lit.
        let going = !key.isEmpty && view.seqs.contains(where: \.playing) && audio.going(key)
        TimelineView(.animation(paused: !going)) { _ in
            drawn(heads: going ? audio.heads(key) : [:])
        }
        .simultaneousGesture(TapGesture().onEnded { if !key.isEmpty { audio.press(key) } })
        .onChange(of: view, initial: true) { if !key.isEmpty { audio.sync(key, view, files: files) } }
        // A sound's file that came after it was drawn, and a view let go off screen.
        .onChange(of: soundFiles) { if !key.isEmpty { audio.sync(key, view, files: files) } }
        .onAppear {
            if !key.isEmpty { audio.sync(key, view, files: files) }
            // Outside a message, its players are on screen while it is.
            if key.isEmpty && view.hasMedia { audio.onScreen(mediaKey, true) }
        }
        .onDisappear { if key.isEmpty && view.hasMedia { audio.onScreen(mediaKey, false) } }
    }

    /// What its players go by: its sounds' key, or the view's own outside a message.
    private var mediaKey: String { key.isEmpty ? WeftAudio.key("here", view.id) : key }

    /// The files its sounds play that the app has.
    private var soundFiles: [String] {
        view.sounds.values.compactMap { s -> String? in
            if case .file(let sha) = s.src, files[sha] != nil { return sha }
            return nil
        }.sorted()
    }

    private func drawn(heads: [String: Int]) -> some View {
        // A view whose logic stopped keeps its last tree, and its handlers do nothing.
        let stopped = view.stopped != nil
        let act = self.act
        ui.act = { a in
            if stopped && a.action == "event" { return }
            act(a)
        }
        // A view with its own theme is drawn in it whatever the app's.
        let dark = view.dark ?? (scheme == .dark)
        let keyed = Self.keyed(view.tree)
        let focus = $keysOn
        ui.wantKeys = { focus.wrappedValue = true }
        var ctx = WCtx(theme: WTheme(dark: dark, tint: tint), width: width, text: WText(fg: P.ink), ui: ui, keyframes: view.keyframes, files: files, picked: picked, still: still)
        ctx.key = key
        ctx.heads = heads
        // A change of the tree: what left with an exit starts to leave.
        ctx.turn = ui.changed(view.tree, rev: view.rev)
        ctx.media = mediaKey
        var root = WItem(ctx.style(view.tree))
        if case .px(let w) = view.width, root.w == nil { root.maxw = .px(w) }
        return VStack(alignment: .leading, spacing: Tokens.Space.xs + 2) {
            WeftFitLayout(fit: view.width != .fill) {
                WNodeView(node: view.tree, ctx: ctx)
                    .coordinateSpace(.named(WCtx.root))
                    // What's leaving is drawn over the rest, where it was.
                    .overlay(alignment: .topLeading) { WGhosts(ctx: ctx) }
                    // What's lifted, over the rest, where the finger has it.
                    .overlay(alignment: .topLeading) { WLifted(ui: ui, dark: dark) }
                    .layoutValue(key: WItemKey.self, value: root)
            }
            .onGeometryChange(for: Double.self) { Double($0.size.width) } action: { width = $0 }
            if let why = view.stopped {
                Text(stoppedWords(why)).font(Fonts.caption).foregroundStyle(P.ink3)
            }
        }
        .foregroundStyle(P.ink)
        .environment(\.colorScheme, dark ? .dark : .light)
        .focusable(!keyed.isEmpty)
        .focusEffectDisabled()
        .focused($keysOn)
        .onKeyPress(phases: [.down, .repeat, .up]) { k in keyPressed(k, keyed) }
        .onAppear { ui.refusal(invalid) }
        .onChange(of: invalid) { _, r in ui.refusal(r) }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(view.title)
        // Its sheets, and a menu item asking first (WeftMenus.swift).
        .weftSheets(view: view, ctx: ctx)
    }

    /// A key from a keyboard, while the view has its keys: to the node touched last with
    /// key handlers. Escape lets them go; ⌘ or Ctrl with a key is the app's.
    private func keyPressed(_ k: KeyPress, _ keyed: [String: WKeys]) -> KeyPress.Result {
        guard let to = ui.keyTo?.id, let keys = keyed[to] else { return .ignored }
        if k.modifiers.contains(.command) || k.modifiers.contains(.control) { return .ignored }
        if k.key == .escape {
            if k.phase == .down {
                ui.keyTo = nil
                keysOn = false
            }
            return .handled
        }
        guard let h = k.phase == .up ? keys.up : keys.down else { return .ignored }
        ui.now(to, h, WeftInput.key(k))
        return .handled
    }

    /// The nodes with key handlers in a tree, by id.
    private static func keyed(_ tree: WNode) -> [String: WKeys] {
        var out: [String: WKeys] = [:]
        tree.walk { n in if let k = n.keys { out[n.id] = k } }
        return out
    }
}

/// The view's root in the width it's given: all of it for a view that fills, or as wide
/// as what's in it, up to that, for one that fits or has a width of its own.
struct WeftFitLayout: Layout {
    var fit: Bool

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let root = subviews.first else { return .zero }
        let item = root[WItemKey.self]
        guard let given = proposal.width, given.isFinite else { return root.sizeThatFits(proposal) }
        var w = Double(given)
        if fit { w = min(w, Double(root.sizeThatFits(ProposedViewSize(width: nil, height: nil)).width)) }
        w = WeftFlow.clamp(w, item.minw?.resolve(Double(given)), item.maxw?.resolve(Double(given)))
        let h = item.h?.resolve(nil) ?? Double(root.sizeThatFits(ProposedViewSize(width: w, height: nil)).height)
        return CGSize(width: w, height: h)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(bounds.size))
    }
}

/// What a node's words take from the boxes around it, as CSS inherits it.
struct WText {
    var fg: Color
    var size: Double = 14
    var weight: Double = 400
    var mono = false
    var italic = false
    var lh: Double?
    var lhpx: Double?
    var track: Double?
    var talign: String?
    var textCase: String?
    var deco: String?
    var tabular = false
    var ws: String?

    func with(_ s: WStyle, _ theme: WTheme) -> WText {
        var t = self
        if let c = s.fg { t.fg = theme.color(c, fg) }
        if let v = s.size { t.size = v }
        if let v = s.weight { t.weight = v }
        if let v = s.mono { t.mono = v }
        if let v = s.italic { t.italic = v }
        if let v = s.lh { t.lh = v; t.lhpx = nil }
        if let v = s.lhpx { t.lhpx = v; t.lh = nil }
        if let v = s.track { t.track = v }
        if let v = s.talign { t.talign = v }
        if let v = s.textCase { t.textCase = v }
        if let v = s.deco { t.deco = v }
        if let v = s.tabular { t.tabular = v }
        if let v = s.ws { t.ws = v }
        return t
    }

    var alignment: TextAlignment {
        switch talign {
        case "center": return .center
        case "right": return .trailing
        default: return .leading
        }
    }

    var horizontal: HorizontalAlignment {
        switch talign {
        case "center": return .center
        case "right": return .trailing
        default: return .leading
        }
    }

    /// The space CSS's line height puts between lines, over the type's own.
    var leading: Double {
        let natural = Double(weftUIFont(size, weight, mono: mono).lineHeight)
        let want = lhpx ?? lh.map { $0 * size } ?? natural
        return max(want - natural, 0)
    }

    /// One line of words as WWords draws it, its font's and its leading: a mark beside
    /// words that wrap goes in the middle of their first line.
    var line: Double { Double(weftUIFont(size, weight, mono: mono).lineHeight) + leading }
}

/// What drawing a node needs from the view and the boxes around it.
@MainActor
struct WCtx {
    var theme: WTheme
    /// The view's width, for `sm`, `md` and `lg`.
    var width: Double
    var text: WText
    /// Whether the box it's in lays it out in a column, where a press asking first takes
    /// the node's place.
    var column = true
    var form: WForm?
    var ui: WeftUi
    var keyframes: [String: [WKey]]
    var files: [String: String]
    var picked: WeftPicked?
    var still: Bool
    /// The perspective the box it's in gives what turns in 3D in it, in pixels, 0 for none.
    var persp: Double = 0
    /// How deep in the tree the nodes it draws are.
    var depth = 0
    /// What the view's sounds go by, and the step each of its sequencers plays as it's
    /// heard now, which `current` lights.
    var key = ""
    var heads: [String: Int] = [:]
    /// How many times the view's tree has changed, and the space a node that moves with
    /// `layout` measures its place in: the nearest box around it with `layout`, or the
    /// view's (`root`).
    var turn = 0
    var space = WCtx.root
    /// What the table it's in does with a change to a cell, for a cell's field.
    var edits: WTableEdit?
    /// Whether a press on it is something's around it, a button's or a row's that drags
    /// (`WNode.presses`): its words don't copy with a long press then.
    var pressed = false

    static let root = "weft-root"
    static func space(_ id: String) -> String { "weft-layout-\(id)" }
    /// What its players go by: its sounds' key, or one of its own outside a message.
    var media = ""

    /// A node's style as it holds now: its own, with what loom draws a kind with where it
    /// says nothing, and the variants that hold (the theme's, the view's width, and
    /// `pressed`, `checked` and `open` as the node is).
    func style(_ n: WNode, pressed: Bool = false, checked: Bool = false, open: Bool = false) -> WStyle {
        var s = Self.kindStyle(n).with(n.s)
        for v in n.v {
            var holds = true
            for part in v.name.split(separator: "+") {
                switch part {
                case "dark": holds = holds && theme.dark
                case "light": holds = holds && !theme.dark
                case "sm": holds = holds && width >= 420
                case "md": holds = holds && width >= 600
                case "lg": holds = holds && width >= 800
                case "pressed": holds = holds && pressed
                case "checked": holds = holds && checked
                case "open": holds = holds && open
                case "current": holds = holds && n.step.map { heads[$0.seq] == $0.at } == true
                case "invalid": holds = holds && ui.errors[n.id] != nil
                default: holds = false
                }
            }
            if holds { s = s.with(v.s) }
        }
        return s
    }

    /// What loom draws each kind with where its style says nothing, as the desktop and
    /// the web renderer do.
    static func kindStyle(_ n: WNode) -> WStyle {
        var s = WStyle()
        switch n.kind {
        case .code:
            s.bg = .color(.token("raised", 1))
            s.p = [12, 12, 12, 12]
            s.r = [8, 8, 8, 8]
        case .input(let i):
            // A table's cell field shows as the cell's words.
            if n.s == WStyle() && n.edit == nil && !["checkbox", "range", "color"].contains(i.kind) {
                s.h = i.kind == "area" ? nil : .px(34)
                s.p = i.kind == "area" ? [8, 12, 8, 12] : [0, 12, 0, 12]
                s.bw = [1, 1, 1, 1]
                s.bc = .token("line-strong", 1)
                s.r = [8, 8, 8, 8]
                s.bg = .color(.token("bg", 1))
                s.size = 13
            }
            // A slider no width or grow is given fills its line, as the desktop's does,
            // sharing a row with what's beside it.
            if i.kind == "range" && n.s.w == nil && n.s.grow == nil && n.s.basis == nil {
                s.w = .full
            }
        case .progress:
            s.h = .px(6)
            s.w = .full
            s.r = [9999, 9999, 9999, 9999]
            s.bg = .color(.token("raised-2", 1))
            s.overflow = "hidden"
        case .ring(_, let size, _, _):
            s.w = .px(size)
            s.h = .px(size)
            s.shrink = 0
        case .draw(let d):
            if d.icon {
                s.shrink = 0
            } else {
                s.w = .full
                if n.s.h == nil && n.s.aspect == nil { s.aspect = max(d.vb[2], 0.001) / max(d.vb[3], 0.001) }
                // Its rounded corners clip it, as the web renderer's do.
                if n.s.r != nil { s.overflow = "hidden" }
            }
        case .chart(let ch):
            s.w = .full
            s.h = .px(ch.kind == "sparkline" && n.s.h == nil ? 32 : 200)
        case .select(let sel) where sel.segmented || sel.options.count <= 1:
            s.w = .full
        case .select(let sel):
            // Its style is the field's box, as an input's is; with none, a field's. A
            // table's cell shows its words, and a radio or check list is a column.
            if n.s == WStyle(), n.edit == nil, !sel.radio, !sel.checks {
                s.h = .px(34)
                s.p = [0, 12, 0, 12]
                s.bw = [1, 1, 1, 1]
                s.bc = .token("line-strong", 1)
                s.r = [8, 8, 8, 8]
                s.bg = .color(.token("bg", 1))
                s.size = 13
            }
        case .web:
            s.w = .full
            s.h = .px(320)
            s.r = [10, 10, 10, 10]
            s.bg = .color(.token("raised-2", 1))
        case .map:
            // Its rounded corners clip it.
            s.overflow = "hidden"
        case .media:
            s.w = .full
        case .img(let i):
            s.overflow = "hidden"
            if i.file.isEmpty {
                if n.s.w == nil { s.w = .full }
                if n.s.h == nil { s.h = .px(120) }
                s.bg = .color(.token("raised-2", 1))
            } else if let iw = i.iw, let ih = i.ih, iw > 0, ih > 0, n.s.w == nil && n.s.h == nil {
                s.w = .px(iw)
                s.maxw = .full
                s.aspect = iw / ih
            }
        default: break
        }
        return s
    }

    /// What the nodes inside one styled `s` take from it.
    func inner(_ n: WNode, _ s: WStyle) -> WCtx {
        var c = self
        c.text = text.with(s, theme)
        c.persp = s.tf?.persp ?? 0
        c.depth = depth + 1
        if s.tr?.layout == true { c.space = WCtx.space(n.id) }
        let grid = s.display == "grid"
        let row = s.dir == "row" || s.dir == "row-rev" || (s.display == "flex" && s.dir == nil)
        c.column = !(grid || row)
        if case .box(_, _, let form?) = n.kind { c.form = form }
        // What's in a control, or in a sortable whose children lift, is the control's; a
        // long press in a node with a menu of its own opens that menu.
        c.pressed = pressed || n.presses || n.sort != nil || n.menu != nil
        return c
    }

    /// The item a node is in the box it's in.
    func item(_ n: WNode) -> WItem {
        if column, let a = ui.asking, a.id == n.id { return WItem() }
        var it = WItem(style(n))
        if case .draw(let d) = n.kind, d.icon {
            let side = d.size ?? text.size * 1.15
            if it.w == nil { it.w = .px(side) }
            if it.h == nil { it.h = .px(side) }
        }
        return it
    }

    /// The item a node is in the box it's in at `now`, its width and height as its `tr`
    /// eases them, and whether they're still easing.
    func item(_ n: WNode, at now: Date) -> (WItem, Bool) {
        var it = item(n)
        guard let tr = style(n).tr, tr.size else { return (it, false) }
        let (wh, going) = ui.sizing(n.id, [it.w, it.h], tr, still: still).at(now, still: still)
        it.w = wh[0]
        it.h = wh[1]
        return (it, going)
    }

    /// A press of `n`: the particles it bursts throw theirs at once, here, and then its
    /// press.
    func pressed(_ n: WNode) {
        if let b = n.burst { ui.burst(b) }
        if let p = n.press { press(n, p) }
    }

    /// What a press of `n` does: one of the view's actions, asked first where it says; a
    /// handler; or its form sent.
    func press(_ n: WNode, _ p: WPress) {
        switch p {
        case .action(let a, let v, let confirm):
            if let confirm {
                withAnimation(.easeOut(duration: 0.12)) { ui.asking = (n.id, confirm) }
            } else {
                ui.act(WAct(action: a, value: v, node: n.id))
            }
        case .handler(let h):
            ui.now(n.id, h, .null)
        case .sheet(let name):
            ui.sheets.insert(name)
        case .submit:
            guard let form else { return }
            // A form sent from a sheet opened by its name closes it.
            defer { ui.sheets.removeAll() }
            defer { WeftUi.letGoUnsent(ui) }
            let values = form.fields.map { ($0.name, ui.values[$0.node] ?? $0.start) }
            let byName: JSON = .object(Dictionary(values, uniquingKeysWith: { _, b in b }))
            switch form.press {
            case .action(let a, _, _) where a == "reply":
                ui.act(WAct(action: a, value: .string(replyLines(values)), node: form.node, values: byName))
            case .action(let a, _, _):
                ui.act(WAct(action: a, value: byName, node: form.node, values: byName))
            case .handler(let h):
                ui.act(.event(form.node, h, .object(Dictionary(values, uniquingKeysWith: { _, b in b }))))
            case .submit, .sheet:
                break
            }
        }
    }
}

// MARK: Nodes

/// A node as the view it is.
struct WNodeView: View {
    let node: WNode
    let ctx: WCtx

    var body: some View {
        if ctx.column, let a = ctx.ui.asking, a.id == node.id {
            WAsking(node: node, words: a.words, ctx: ctx)
        } else if let m = node.menu {
            // Its menu: the system's, from its press, or from a long press with the view's
            // own items after it (WeftMenus.swift).
            WMenuNode(node: node, menu: m, ctx: ctx)
        } else if node.press != nil || node.burst != nil || node.fx != nil {
            Button {
                if let fx = node.fx, !ctx.key.isEmpty { WeftAudio.shared.fx(ctx.key, fx) }
                ctx.pressed(node)
            } label: { Color.clear }
                .buttonStyle(WPressStyle(node: node, ctx: ctx))
                .accessibilityLabel(node.label ?? node.words)
        } else if let d = node.drop, !node.disabled {
            // A box that takes files: a tap opens the menu a file field has.
            WPickMenu(spec: WeftFiles.spec(ctx.ui, node: node.id, accept: d.accept, multiple: d.multiple, to: d.to), accept: d.accept, multiple: d.multiple, ui: ctx.ui) {
                WFace(node: node, ctx: ctx, pressed: false).contentShape(Rectangle())
            }
            .accessibilityLabel(node.label ?? node.words)
        } else {
            WFace(node: node, ctx: ctx, pressed: false)
        }
    }
}

/// A pressable node, drawn with its `pressed` style while it's held.
struct WPressStyle: ButtonStyle {
    let node: WNode
    let ctx: WCtx

    func makeBody(configuration: Configuration) -> some View {
        WFace(node: node, ctx: ctx, pressed: configuration.isPressed)
            .contentShape(Rectangle())
    }
}

/// A press asking first, in place of its node or of the row it's in: its words, then
/// Cancel and the action, named as the node pressed is (LOO-520, option C).
struct WAsking: View {
    let node: WNode
    let words: String
    let ctx: WCtx

    var body: some View {
        let label = node.words.isEmpty ? "Yes" : node.words
        HStack(spacing: Tokens.Space.s) {
            Text(words)
                .font(weftFont(13))
                .foregroundStyle(P.ink2)
                .frame(maxWidth: .infinity, alignment: .leading)
            Button("Cancel") {
                withAnimation(.easeOut(duration: 0.12)) { ctx.ui.asking = nil }
            }
            .buttonStyle(CardButtonStyle())
            Button(label) {
                ctx.ui.asking = nil
                if case .action(let a, let v, _)? = node.press { ctx.ui.act(WAct(action: a, value: v, node: node.id)) }
            }
            .buttonStyle(CardButtonStyle(primary: true))
        }
    }
}

/// A node drawn as it looks now: its content in its chrome, moved as its animation and
/// entrance say.
struct WFace: View {
    let node: WNode
    let ctx: WCtx
    let pressed: Bool

    var body: some View {
        let s = ctx.style(node, pressed: pressed, checked: checked, open: open)
        let keys = s.anim.flatMap { ctx.keyframes[$0.name] ?? WKey.own($0.name) } ?? []
        let plays = s.anim != nil && !ctx.still && !keys.isEmpty
        // A change to its style, from logic, update_view, its data or a press, eases
        // first, under its animation.
        let tween = s.tr.flatMap { $0.changes ? ctx.ui.tween(node.id, WSnap(s, ctx), $0, still: ctx.still) : nil }
        Group {
            if plays || tween != nil {
                let _ = ctx.ui.settled
                let start = s.anim.map { ctx.ui.firstSeen("\(node.id)/\($0.name)", entrance: false) } ?? .now
                let moving = going(s, tween, start, .now)
                TimelineView(.animation(paused: !moving)) { tl in
                    face(shown(s, tween, keys, start, tl.date, wasGoing: moving))
                }
            } else {
                face(s)
            }
        }
        .modifier(WEnterEffect(enter: s.enter, still: ctx.still, played: ctx.ui.entered[node.id] != nil, after: ctx.ui.ranks[node.id] ?? 0) {
            _ = ctx.ui.firstSeen(node.id, entrance: true)
        })
        .modifier(WMoved(node: node, s: s, ctx: ctx))
    }

    /// Whether its change or its animation moves it at `now`.
    private func going(_ s: WStyle, _ tween: WTween?, _ start: Date, _ now: Date) -> Bool {
        if tween?.at(now, still: ctx.still).1 == true { return true }
        guard let a = s.anim, !ctx.still else { return false }
        return a.going(now.timeIntervalSince(start) * 1000)
    }

    /// Its style as it shows at `now`: its change eased, then its animation; once neither
    /// moves it, the view is drawn again to stop drawing it each frame.
    private func shown(_ s: WStyle, _ tween: WTween?, _ keys: [WKey], _ start: Date, _ now: Date, wasGoing: Bool) -> WStyle {
        var out = s
        if let t = tween {
            let (snap, easing) = t.at(now, still: ctx.still)
            if easing { snap.apply(&out, t.tr) }
        }
        if let a = s.anim, !ctx.still, !keys.isEmpty, let p = a.phase(now.timeIntervalSince(start) * 1000) {
            out = keyed(out, keys, p, a.ease)
        }
        if wasGoing && !going(s, tween, start, now) { ctx.ui.rest() }
        return out
    }

    private var checked: Bool {
        if case .toggle(_, let v, _) = node.kind { return ctx.ui.values[node.id]?.bool ?? v }
        return false
    }

    private var open: Bool {
        if case .details(let o, _) = node.kind { return ctx.ui.open[node.id] ?? o }
        return false
    }

    private func face(_ drawn: WStyle) -> some View {
        // A box taking what's dragged, lit while it's under the finger.
        let s = node.takes != nil && ctx.ui.lift?.lit == node.id ? drawn.lit(ctx.theme, fg: ctx.text.fg) : drawn
        let inner = ctx.inner(node, s)
        let leaf: Bool
        if case .box = node.kind { leaf = false } else { leaf = true }
        return WContent(node: node, s: s, ctx: inner)
            .modifier(WChrome(s: s, theme: ctx.theme, fg: inner.text.fg, padded: leaf, id: node.id, tip: node.tip, ui: ctx.ui, persp: ctx.persp))
            .modifier(WPointer(node: node, ctx: ctx))
    }

    /// A node's style at `p` through an animation's keyframes, eased by `e`.
    private func keyed(_ base: WStyle, _ keys: [WKey], _ p: Double, _ e: WEase) -> WStyle {
        var s = base
        if let o = keyTrack(keys, { $0.opacity }, own: s.opacity ?? 1, p, e, lerp) { s.opacity = o }
        let own = s.tf ?? WTf()
        var tf = own
        var moved = false
        if let v = keyTrack(keys, { $0.tx }, own: own.tx, p, e, lerpPair) { tf.tx = v; moved = true }
        if let v = keyTrack(keys, { $0.ty }, own: own.ty, p, e, lerpPair) { tf.ty = v; moved = true }
        if let v = keyTrack(keys, { $0.scale }, own: own.scale, p, e, lerpPair) { tf.scale = v; moved = true }
        if let v = keyTrack(keys, { $0.skew }, own: own.skew, p, e, lerpPair) { tf.skew = v; moved = true }
        if let v = keyTrack(keys, { $0.rotate }, own: own.rotate, p, e, lerp) { tf.rotate = v; moved = true }
        if let v = keyTrack(keys, { $0.rx }, own: own.rx, p, e, lerp) { tf.rx = v; moved = true }
        if let v = keyTrack(keys, { $0.ry }, own: own.ry, p, e, lerp) { tf.ry = v; moved = true }
        if let v = keyTrack(keys, { $0.tz }, own: own.tz, p, e, lerp) { tf.tz = v; moved = true }
        if moved { s.tf = tf }
        if let h = keyTrack(keys, { $0.hue }, own: s.hue ?? 0, p, e, lerp) { s.hue = h }
        if let b = keyTrack(keys, { $0.blur }, own: s.blur ?? 0, p, e, lerp) { s.blur = b }
        let ink = { (c: WColor?) -> [Double]? in c.map { rgba(ctx.theme.color($0, ctx.text.fg), dark: ctx.theme.dark) } }
        if let paint = keyTrack(keys, { $0.bg }, own: s.bg ?? .color(.transparent), p, e, { a, b, k in mixPaint(a, b, k, ink) }) { s.bg = paint }
        if let c = keyTrack(keys, { ink($0.fg) }, own: ink(s.fg) ?? rgba(ctx.text.fg, dark: ctx.theme.dark), p, e, mixRGBA) { s.fg = .rgba(packed(c)) }
        if let c = keyTrack(keys, { ink($0.bc) }, own: ink(s.bc) ?? [0, 0, 0, 0], p, e, mixRGBA) { s.bc = .rgba(packed(c)) }
        return s
    }
}

/// Paint `a` `k` of the way to `b`, its colours as `ink` has them: colour to colour, and
/// gradient to gradient of the same kind and stops, stop by stop; anything else changes
/// halfway.
func mixPaint(_ a: WPaint, _ b: WPaint, _ k: Double, _ ink: (WColor?) -> [Double]?) -> WPaint {
    let clear = [0.0, 0, 0, 0]
    func color(_ x: WColor, _ y: WColor) -> WColor { .rgba(packed(mixRGBA(ink(x) ?? clear, ink(y) ?? clear, k))) }
    func stops(_ x: [WStop], _ y: [WStop]) -> [WStop] {
        zip(x, y).map { WStop(at: lerp($0.at, $1.at, k), color: color($0.color, $1.color)) }
    }
    switch (a, b) {
    case (.color(let x), .color(let y)): return .color(color(x, y))
    case (.linear(let x, let xs), .linear(let y, let ys)) where xs.count == ys.count:
        return .linear(lerp(x, y, k), stops(xs, ys))
    case (.radial(let x0, let x1, let xs), .radial(let y0, let y1, let ys)) where xs.count == ys.count:
        return .radial(lerp(x0, y0, k), lerp(x1, y1, k), stops(xs, ys))
    case (.conic(let x0, let x1, let x2, let xs), .conic(let y0, let y1, let y2, let ys)) where xs.count == ys.count:
        return .conic(lerp(x0, y0, k), lerp(x1, y1, k), lerp(x2, y2, k), stops(xs, ys))
    default: return k < 0.5 ? a : b
    }
}

/// A colour's channels in sRGB, from 0 to 1, in the light or the dark.
func rgba(_ c: Color, dark: Bool) -> [Double] {
    let ui = UIColor(c).resolvedColor(with: UITraitCollection(userInterfaceStyle: dark ? .dark : .light))
    var (r, g, b, a): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
    ui.getRed(&r, green: &g, blue: &b, alpha: &a)
    return [r, g, b, a].map(Double.init)
}

/// `a` `k` of the way to `b`, as CSS mixes colours: by how opaque each is, so a fade from
/// nothing doesn't pass through black.
func mixRGBA(_ a: [Double], _ b: [Double], _ k: Double) -> [Double] {
    let alpha = a[3] + (b[3] - a[3]) * k
    if alpha <= 0 { return [0, 0, 0, 0] }
    let ch = { (i: Int) in (a[i] * a[3] + (b[i] * b[3] - a[i] * a[3]) * k) / alpha }
    return [ch(0), ch(1), ch(2), alpha]
}

func packed(_ c: [Double]) -> UInt32 {
    let byte = { (v: Double) in UInt32((min(max(v, 0), 1) * 255).rounded()) }
    return byte(c[0]) << 24 | byte(c[1]) << 16 | byte(c[2]) << 8 | byte(c[3])
}

/// A node played in when it comes into the tree, from its entrance's look to its own,
/// after its delay: with less motion, only its fade.
struct WEnterEffect: ViewModifier {
    var enter: WEnter?
    var still: Bool
    var played: Bool
    /// How long it waits after its siblings that came with it, in ms (`stagger`).
    var after: Double = 0
    var seen: () -> Void
    @State private var shown: Bool?

    func body(content: Content) -> some View {
        if let e = enter {
            let on = shown ?? played
            let moves = !still && !on
            content
                .opacity(on ? 1 : e.fade)
                .blur(radius: moves ? e.blur : 0)
                .rotationEffect(.degrees(moves ? e.rotate : 0))
                .scaleEffect(moves ? e.scale : 1)
                .offset(x: moves ? e.x : 0, y: moves ? e.y : 0)
                .onAppear {
                    guard !on else { return }
                    seen()
                    shown = false
                    withAnimation(e.ease.animation(e.ms).delay((e.delay + after) / 1000)) { shown = true }
                }
        } else {
            content
        }
    }
}

/// A node's chrome: its padding (a box has its own inside its layout), clip, paint,
/// border, shadows, ring, opacity, filters and transform, and its words shown on a long
/// press.
struct WChrome: ViewModifier {
    var s: WStyle
    var theme: WTheme
    var fg: Color
    var padded: Bool
    var id: String
    var tip: String?
    var ui: WeftUi
    /// The perspective the box it's in gives it, in pixels, 0 for none.
    var persp: Double = 0

    func body(content: Content) -> some View {
        let shape = WShape(r: s.r ?? [0, 0, 0, 0])
        let p = padded ? s.p ?? [0, 0, 0, 0] : [0, 0, 0, 0]
        let b = padded ? s.bw ?? [0, 0, 0, 0] : [0, 0, 0, 0]
        let clips = s.overflow == "hidden"
        let painted = s.bg != nil || s.bw != nil || s.shadow != nil
        content
            .padding(EdgeInsets(top: p[0] + b[0], leading: p[3] + b[3], bottom: p[2] + b[2], trailing: p[1] + b[1]))
            .clipShape(clips ? AnyShape(shape) : AnyShape(Rectangle().inset(by: -100_000)))
            .background {
                if painted { WBackdrop(s: s, theme: theme, fg: fg) }
            }
            .background {
                if (s.bblur ?? 0) > 0 { shape.fill(.ultraThinMaterial) }
            }
            .overlay {
                if let r = s.ring {
                    shape.inset(by: -CGFloat(r.offset + r.w / 2)).stroke(theme.color(r.color, fg), lineWidth: r.w)
                }
            }
            .opacity(s.opacity ?? 1)
            .blur(radius: s.blur ?? 0)
            .grayscale(s.filter?.grayscale ?? 0)
            .brightness((s.filter?.brightness ?? 1) - 1)
            .modifier(WInvert(on: (s.filter?.invert ?? 0) >= 0.5))
            .modifier(WHue(degrees: s.hue ?? 0))
            .modifier(WTransformEffect(tf: s.tf ?? WTf(), persp: persp))
            .modifier(WTipModifier(id: id, tip: tip, ui: ui))
    }
}

struct WInvert: ViewModifier {
    var on: Bool

    func body(content: Content) -> some View {
        if on { content.colorInvert() } else { content }
    }
}

/// Every colour a node and what's in it paint turned round the colour wheel.
struct WHue: ViewModifier {
    var degrees: Double

    func body(content: Content) -> some View {
        if degrees != 0 { content.hueRotation(.degrees(degrees)) } else { content }
    }
}

/// A node's pointer and key handlers: its touches, each finger its own, its hover under
/// an iPad's pointer, and a touch in it sending the view's keys to it.
struct WPointer: ViewModifier {
    let node: WNode
    let ctx: WCtx

    func body(content: Content) -> some View {
        if node.ptr == nil && node.keys == nil {
            content
        } else {
            let (node, ctx) = (node, ctx)
            // Zoomed, its pointer values are in the part of its drawing on show.
            let drawing: WDraw? = {
                guard case .draw(var d) = node.kind else { return nil }
                if let z = node.zoom { d.vb = ctx.ui.zoom(node.id, z).shown(d.vb) }
                return d
            }()
            let place = { (p: CGPoint, s: CGSize) in WeftInput.local(p, s, drawing: drawing) }
            let keys = { if node.keys != nil { ctx.ui.keysTo(node.id, depth: ctx.depth) } }
            let send = { (h: String, v: JSON, soon: Bool) in
                if soon { ctx.ui.soon(node.id, h, v) } else { ctx.ui.now(node.id, h, v) }
            }
            let held = { (down: Bool) in ctx.ui.press(down) }
            // A node holding presses or fields of its own leaves its touches to them,
            // and hears one finger beside them.
            let shared = node.c.contains(where: WPointer.takesTouches)
            content
                .overlay {
                    if let ptr = node.ptr, ptr.holds, !shared {
                        WTouchPad(ptr: ptr, place: place, send: send, tapped: node.press != nil || node.burst != nil ? { ctx.pressed(node) } : nil, touched: keys, held: held)
                    }
                }
                .modifier(WDragPointer(ptr: shared ? node.ptr : nil, place: place, send: send, touched: keys, held: held))
                .modifier(WHover(node: node, ctx: ctx, place: place))
                .simultaneousGesture(TapGesture().onEnded { keys() }, including: node.keys != nil && node.ptr?.holds != true ? .all : .subviews)
        }
    }

    /// Whether `n`, or anything in it, takes a touch itself: a press, a field, a burst or
    /// pointer handlers of its own.
    static func takesTouches(_ n: WNode) -> Bool {
        if n.press != nil || n.burst != nil || n.on != nil || n.ptr != nil { return true }
        switch n.kind {
        case .input, .select, .toggle, .tabs, .details, .map: return true
        default: return n.c.contains(where: takesTouches)
        }
    }
}

/// A node's pointer handlers when what's in it takes touches too: one finger, heard
/// beside its presses and fields rather than over them.
struct WDragPointer: ViewModifier {
    let ptr: WPtr?
    let place: (CGPoint, CGSize) -> (Double, Double)
    let send: (String, JSON, Bool) -> Void
    let touched: () -> Void
    /// A press held (true) or let go.
    let held: (Bool) -> Void
    @State private var size = CGSize.zero
    @State private var down = false
    /// Whether the gesture goes on, which SwiftUI resets when it's cancelled too.
    @GestureState private var active = false

    func body(content: Content) -> some View {
        if let ptr, ptr.holds {
            content
                .onGeometryChange(for: CGSize.self) { $0.size } action: { size = $0 }
                // A drag the system cancels, or a node gone mid-press, lets go too.
                .onChange(of: active) { _, now in
                    if !now && down { down = false; held(false) }
                }
                .onDisappear { if down { down = false; held(false) } }
                .simultaneousGesture(
                    DragGesture(minimumDistance: 0, coordinateSpace: .local)
                        .updating($active) { _, a, _ in a = true }
                        .onChanged { g in
                            let v = WeftInput.pointer(place(g.location, size), id: 1, kind: "touch", pressed: true, mods: [])
                            if !down {
                                down = true
                                held(true)
                                touched()
                                if let h = ptr.down { send(h, v, false) }
                            } else if let h = ptr.move {
                                send(h, v, true)
                            }
                        }
                        .onEnded { g in
                            if down { down = false; held(false) }
                            if let h = ptr.up { send(h, WeftInput.pointer(place(g.location, size), id: 1, kind: "touch", pressed: false, mods: []), false) }
                        }
                )
        } else {
            content
        }
    }
}

/// A node's hover handler, under an iPad's pointer: where it is over the node, and null
/// once it leaves.
struct WHover: ViewModifier {
    let node: WNode
    let ctx: WCtx
    let place: (CGPoint, CGSize) -> (Double, Double)
    @State private var size = CGSize.zero

    func body(content: Content) -> some View {
        if let h = node.ptr?.hover {
            content
                .onGeometryChange(for: CGSize.self) { $0.size } action: { size = $0 }
                .onContinuousHover(coordinateSpace: .local) { phase in
                    switch phase {
                    case .active(let p):
                        ctx.ui.hover(node.id, h, WeftInput.pointer(place(p, size), id: 1, kind: "mouse", pressed: false, mods: []))
                    case .ended:
                        ctx.ui.hover(node.id, h, nil)
                    }
                }
        } else {
            content
        }
    }
}

/// A node's transform, as CSS draws it: moved, turned, scaled and skewed about its
/// origin, laid out where it was. In 3D as the desktop draws it: moved (toward the eye
/// too), turned about x, then y, then in the plane, scaled and skewed, seen with the
/// perspective of the box it's in (`persp`) from in front of its middle, and none of it
/// shown when its back is toward the eye and it hides its back.
struct WTransformEffect: GeometryEffect {
    var tf: WTf
    var persp: Double = 0

    var animatableData: EmptyAnimatableData {
        get { EmptyAnimatableData() }
        set {}
    }

    func effectValue(size: CGSize) -> ProjectionTransform {
        if tf.isIdentity && !tf.turns3D { return ProjectionTransform() }
        let (dx, dy) = tf.offset(size.width, size.height)
        var t = CGAffineTransform.identity
        if let m = tf.matrix(size.width, size.height) {
            t = CGAffineTransform(a: m[0], b: m[1], c: m[2], d: m[3], tx: m[4], ty: m[5])
        }
        if !tf.turns3D { return ProjectionTransform(t.concatenating(CGAffineTransform(translationX: dx, y: dy))) }
        if !tf.backface && cos(tf.rx * .pi / 180) * cos(tf.ry * .pi / 180) < 0 {
            return ProjectionTransform(CGAffineTransform(scaleX: 0.0001, y: 0.0001))
        }
        // Each step after the one before: the turn, scale and skew in the plane, then
        // about y and x, then the move.
        let (ox, oy) = (tf.origin[0] * size.width, tf.origin[1] * size.height)
        var m = CATransform3DMakeAffineTransform(t)
        m = CATransform3DConcat(m, CATransform3DMakeTranslation(-ox, -oy, 0))
        m = CATransform3DConcat(m, CATransform3DMakeRotation(tf.ry * .pi / 180, 0, 1, 0))
        m = CATransform3DConcat(m, CATransform3DMakeRotation(tf.rx * .pi / 180, 1, 0, 0))
        m = CATransform3DConcat(m, CATransform3DMakeTranslation(ox, oy, 0))
        m = CATransform3DConcat(m, CATransform3DMakeTranslation(dx, dy, tf.tz))
        if persp > 0 {
            let (cx, cy) = (size.width / 2, size.height / 2)
            var p = CATransform3DIdentity
            p.m34 = -1 / persp
            m = CATransform3DConcat(m, CATransform3DMakeTranslation(-cx, -cy, 0))
            m = CATransform3DConcat(m, p)
            m = CATransform3DConcat(m, CATransform3DMakeTranslation(cx, cy, 0))
        }
        return ProjectionTransform(m)
    }
}

/// A node's `tip`, shown over it after a long press, as the phone has no pointer to hover
/// with.
struct WTipModifier: ViewModifier {
    var id: String
    var tip: String?
    var ui: WeftUi

    func body(content: Content) -> some View {
        if let tip, !tip.isEmpty {
            content
                .simultaneousGesture(LongPressGesture(minimumDuration: 0.4).onEnded { _ in ui.tip = id })
                .popover(isPresented: Binding(get: { ui.tip == id }, set: { if !$0, ui.tip == id { ui.tip = nil } })) {
                    Text(tip)
                        .font(weftFont(12))
                        .foregroundStyle(P.ink)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .presentationCompactAdaptation(.popover)
                }
                .accessibilityHint(tip)
        } else {
            content
        }
    }
}

// MARK: Content

/// What's inside a node's chrome, by its kind.
struct WContent: View {
    let node: WNode
    let s: WStyle
    let ctx: WCtx

    /// Whether its words copy with a long press: not a control's, nor in one.
    private var copies: Bool { !ctx.pressed }

    var body: some View {
        switch node.kind {
        case .box:
            WBoxView(node: node, s: s, ctx: ctx)
        case .text(let runs, let heading):
            WWords(runs: runs, s: s, t: ctx.text, theme: ctx.theme)
                .accessibilityAddTraits(heading > 0 ? .isHeader : [])
                // A long press copies its words, unless a press on them is a control's.
                .modifier(WCopyable(words: copies ? WWords.plain(runs, t: ctx.text) : ""))
        case .img(let i) where node.zoom != nil:
            // Zoomed, drawn bigger and moved in its box, the part on show in it. The box
            // is the size the picture takes unzoomed.
            let z = ctx.ui.zoom(node.id, node.zoom!)
            WPicture(img: i, path: ctx.files[i.file], t: ctx.text)
                .hidden()
                .overlay {
                    GeometryReader { g in
                        WPicture(img: i, path: ctx.files[i.file], t: ctx.text)
                            .frame(width: g.size.width * z.s, height: g.size.height * z.s)
                            .offset(x: -z.x * z.s * g.size.width, y: -z.y * z.s * g.size.height)
                    }
                    .modifier(WZoomable(node: node, zooms: node.zoom!, vb: nil, fill: true, ui: ctx.ui))
                }
        case .img(let i):
            WPicture(img: i, path: ctx.files[i.file], t: ctx.text)
        case .draw(let d) where node.zoom != nil && !d.icon:
            // Zoomed, drawn with its viewBox narrowed to the part on show.
            let shown: WDraw = { var s = d; s.vb = ctx.ui.zoom(node.id, node.zoom!).shown(d.vb); return s }()
            WeftLeafLayout(least: 0, flexible: true) {
                WDrawing(d: shown, theme: ctx.theme, fg: ctx.text.fg, files: ctx.files, motion: WDrawMotion(keyframes: ctx.keyframes, ui: ctx.ui, still: ctx.still, node: node.id, persp: s.tf?.persp ?? 0))
                    .modifier(WZoomable(node: node, zooms: node.zoom!, vb: d.vb, fill: d.fill, ui: ctx.ui))
            }
        case .draw(let d):
            WeftLeafLayout(least: 0, flexible: true) {
                if d.icon, let symbol = weftSymbol(d.name) {
                    // The system's symbol for it, as the iPhone draws its icons.
                    Image(systemName: symbol)
                        .resizable()
                        .scaledToFit()
                        .fontWeight(.medium)
                        .foregroundStyle(ctx.text.fg)
                        .padding(1.5)
                } else {
                    WDrawing(d: d, theme: ctx.theme, fg: ctx.text.fg, files: ctx.files, motion: WDrawMotion(keyframes: ctx.keyframes, ui: ctx.ui, still: ctx.still, node: node.id, persp: s.tf?.persp ?? 0))
                }
            }
            .accessibilityHidden(d.icon && node.label == nil)
        case .chart(let ch):
            WChartView(id: node.id, ch: ch, theme: ctx.theme, ui: ctx.ui)
        case .table(let cols, let rows, let sticky, let mins, let edit):
            WTableView(node: node, cols: cols, rows: rows, sticky: sticky, mins: mins, edit: edit, s: s, ctx: ctx)
        case .input where node.edit != nil, .select where node.edit != nil:
            WCellField(node: node, ctx: ctx)
        case .input(let i) where WeftDates.kinds.contains(i.kind):
            WDateView(node: node, input: i, ctx: ctx)
        case .input(let i):
            WInputView(node: node, input: i, ctx: ctx)
        case .select(let sel) where sel.radio || sel.checks:
            WChoicesView(node: node, sel: sel, ctx: ctx)
        case .select(let sel):
            WSelectView(node: node, sel: sel, ctx: ctx)
        case .toggle(_, let value, let runs):
            WToggleView(node: node, value: value, runs: runs, ctx: ctx)
        case .tabs(let titles, let picked):
            WTabsView(node: node, titles: titles, picked: picked, ctx: ctx)
        case .details(let open, let summary):
            WDetailsView(node: node, open: open, summary: summary, ctx: ctx)
        case .progress(let v, let c):
            WeftLeafLayout(least: 0, flexible: true) {
                GeometryReader { g in
                    Capsule().fill(c.map { ctx.theme.color($0, ctx.text.fg) } ?? ctx.theme.tint)
                        .frame(width: g.size.width * v)
                }
            }
        case .ring(let v, _, let width, let c):
            WeftLeafLayout(least: 0, flexible: true) {
                ZStack {
                    WRingDrawing(value: v, width: width, color: c.map { ctx.theme.color($0, ctx.text.fg) } ?? ctx.theme.tint)
                    WeftBoxLayout(box: { var b = WBox(); b.align = "center"; b.justify = "center"; return b }()) {
                        ForEach(node.c) { k in
                            WNodeView(node: k, ctx: ctx).layoutValue(key: WItemKey.self, value: ctx.item(k))
                        }
                    }
                }
            }
        case .md(let text):
            WeftLeafLayout(least: 0) {
                MarkdownView(text: text, font: weftFont(ctx.text.size, ctx.text.weight), ink: ctx.text.fg)
            }
        case .code(let text, _):
            WeftLeafLayout(least: 0) {
                ScrollView(.horizontal, showsIndicators: false) {
                    Text(text).font(weftFont(12.5, mono: true)).foregroundStyle(ctx.text.fg).fixedSize()
                }
                .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
            }
            // A command or a key to copy, as a text's words.
            .modifier(WCopyable(words: copies ? text : ""))
        case .particles(let emit, let burst, let spill):
            WeftLeafLayout(least: 0, flexible: true) {
                WParticlesView(node: node, emit: emit, burst: burst, spill: spill, ctx: ctx)
            }
        case .media(let m):
            WeftLeafLayout(least: 0, flexible: true) {
                WMediaView(node: node, media: m, s: s, ctx: ctx)
            }
        case .map(let m):
            WeftLeafLayout(least: 0, flexible: true) {
                WMapView(node: node, map: m, ctx: ctx)
            }
        case .web, .other, .sheet:
            WBoxView(node: node, s: s, ctx: ctx)
        }
    }
}

/// A box: what's in it, laid out as its style says, scrolling where it does.
struct WBoxView: View {
    let node: WNode
    let s: WStyle
    let ctx: WCtx

    var body: some View {
        let shown = ctx.ui.order(node, node.c.filter { $0.s.display != "none" && !$0.isSheet })
        // What's in it whose width and height ease as they change is laid out again each
        // frame while they do.
        if shown.contains(where: { ctx.style($0).tr?.size == true }) {
            let _ = ctx.ui.settled
            let moving = shown.contains { ctx.item($0, at: .now).1 }
            TimelineView(.animation(paused: !moving)) { tl in
                laid(shown, at: tl.date, wasMoving: moving)
            }
        } else {
            laid(shown, at: nil, wasMoving: false)
        }
    }

    /// What's in it, laid out as it is at `now`.
    @ViewBuilder
    private func laid(_ shown: [WNode], at now: Date?, wasMoving: Bool) -> some View {
        // A press asking first in this row: the row is the question, Cancel and the
        // action, until it's answered.
        let asking = ctx.column ? nil : shown.first { k in ctx.ui.asking?.id == k.id }
        let items = shown.map { k in now.map { ctx.item(k, at: $0) } ?? (ctx.item(k), false) }
        let _ = wasMoving && !items.contains(where: \.1) ? ctx.ui.rest() : ()
        let layout = WeftBoxLayout(box: WBox(s)) {
            if let k = asking {
                WAsking(node: k, words: ctx.ui.asking?.words ?? "", ctx: ctx)
                    .layoutValue(key: WItemKey.self, value: { var it = WItem(); it.w = .full; return it }())
            } else {
                ForEach(Array(shown.enumerated()), id: \.element.id) { i, k in
                    WNodeView(node: k, ctx: ctx)
                        .modifier(WDragKid(kid: k, box: node, s: s, shown: shown, index: i, ctx: ctx))
                        .zIndex(k.s.z ?? 0)
                        .layoutValue(key: WItemKey.self, value: items[i].0)
                    // What's wrong with a field a form was refused for, under it.
                    if let words = ctx.ui.errors[k.id] {
                        WErrorLine(words: words)
                            .layoutValue(key: WItemKey.self, value: { var it = WItem(); it.w = .full; return it }())
                    }
                }
            }
        }
        if let o = s.overflow, o.hasPrefix("scroll") {
            let axes: Axis.Set = o == "scroll-x" ? .horizontal : o == "scroll-y" ? .vertical : [.horizontal, .vertical]
            WeftScrollLayout {
                layout.hidden().accessibilityHidden(true)
                ScrollView(axes, showsIndicators: false) { layout }
                    .scrollBounceBehavior(.basedOnSize)
            }
        } else {
            layout
        }
    }
}

/// A text node's runs, as one paragraph, its links opening.
struct WWords: View {
    let runs: [WRun]
    let s: WStyle
    let t: WText
    let theme: WTheme

    var body: some View {
        let nowrap = t.ws == "nowrap" || t.ws == "pre"
        let lead = t.leading
        // A text node laid out as a flex box (a button) puts its words where its box says.
        let flex = s.display == "flex"
        let column = s.dir == "col" || s.dir == "col-rev"
        let across = flex ? (column ? s.align : s.justify) : nil
        let down = flex ? (column ? s.justify : s.align) : nil
        let align: HorizontalAlignment = across == "center" ? .center : across == "end" ? .trailing : t.horizontal
        WeftLeafLayout(least: nowrap ? nil : least, align: align, middle: down == "center") {
            Text(attributed)
                .foregroundStyle(t.fg)
                .multilineTextAlignment(t.alignment)
                .lineSpacing(lead)
                .padding(.vertical, lead / 2)
                .lineLimit(s.clamp ?? (t.ws == "nowrap" ? 1 : nil))
                .truncationMode(.tail)
                .fixedSize(horizontal: nowrap && s.clamp == nil, vertical: false)
        }
    }

    private func cased(_ text: String) -> String { Self.cased(text, t) }

    private static func cased(_ text: String, _ t: WText) -> String {
        switch t.textCase {
        case "upper": return text.uppercased()
        case "lower": return text.lowercased()
        case "cap": return text.split(separator: " ", omittingEmptySubsequences: false).map { $0.prefix(1).uppercased() + $0.dropFirst() }.joined(separator: " ")
        default: return text
        }
    }

    /// The words of `runs` as they show in text styled `t`, plain, with nothing at either
    /// end: what a long press copies.
    static func plain(_ runs: [WRun], t: WText) -> String {
        runs.map { cased($0.text, t) }.joined().trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var attributed: AttributedString {
        var out = AttributedString()
        for r in runs {
            var a = AttributedString(cased(r.text))
            let size = r.size ?? t.size
            let small = r.sub || r.sup
            let (shown, weight, mono) = (small ? size * 0.75 : size, r.bold ?? t.weight, r.code || r.mono || t.mono)
            var font = r.italic || t.italic ? weftItalic(shown, weight, mono: mono) : weftFont(shown, weight, mono: mono)
            if t.tabular { font = font.monospacedDigit() }
            a.font = font
            if let fg = r.fg {
                a.foregroundColor = theme.color(fg, t.fg)
            } else if r.href != nil {
                a.foregroundColor = theme.tint
            }
            if let bg = r.bg {
                a.backgroundColor = theme.color(bg, t.fg)
            } else if r.code {
                a.backgroundColor = P.raised2
            } else if r.mark {
                a.backgroundColor = P.warn.opacity(0.35)
            }
            if r.underline || r.href != nil || t.deco == "underline" { a.underlineStyle = .single }
            if r.strike || t.deco == "strike" { a.strikethroughStyle = .single }
            if r.sup { a.baselineOffset = size * 0.35 }
            if r.sub { a.baselineOffset = -size * 0.15 }
            if let tr = t.track { a.tracking = tr * size }
            if let h = r.href { a.link = h }
            out += a
        }
        return out
    }

    /// Its min-content width: its widest word, which SwiftUI's text would break to fit.
    private var least: Double {
        var most = 0.0
        for r in runs {
            let size = r.size ?? t.size
            for w in cased(r.text).split(whereSeparator: { $0 == " " || $0 == "\n" || $0 == "\t" }) {
                var width = weftWidth(String(w), size, r.bold ?? t.weight, mono: r.code || r.mono || t.mono)
                if let tr = t.track { width += tr * size * Double(w.count) }
                most = max(most, width)
            }
        }
        return most.rounded(.up) + 1
    }
}

/// A picture: the person's file, or, while it isn't here or couldn't be had, a quiet
/// picture icon on the grey with its alt under it where there's room.
struct WPicture: View {
    let img: WImg
    let path: String?
    let t: WText

    /// The icon's side for a box whose shorter side is `side`: two fifths of it, 12 to
    /// 24, as the desktop and the web renderer size it. A 40pt avatar gets 16.
    static func icon(_ side: Double) -> Double { min(24, max(12, side * 0.4)) }

    var body: some View {
        if let path, let ui = UIImage(contentsOfFile: path) {
            WeftLeafLayout(least: 0, flexible: true) {
                Image(uiImage: ui)
                    .resizable()
                    .aspectRatio(contentMode: img.fit == "contain" ? .fit : .fill)
                    .frame(minWidth: 0, maxWidth: .infinity, minHeight: 0, maxHeight: .infinity)
                    .clipped()
            }
            .accessibilityLabel(img.alt)
        } else {
            WeftLeafLayout(least: 0, flexible: true) {
                GeometryReader { g in
                    let side = min(g.size.width, g.size.height)
                    VStack(spacing: 6) {
                        if side >= 20 {
                            Image(systemName: "photo")
                                .resizable()
                                .scaledToFit()
                                .frame(width: WPicture.icon(side), height: WPicture.icon(side))
                        }
                        if !img.alt.isEmpty, g.size.width >= 64, g.size.height >= 64 {
                            Text(img.alt)
                                .font(weftFont(12))
                                .lineLimit(2)
                                .multilineTextAlignment(.center)
                        }
                    }
                    .foregroundStyle(P.ink3)
                    .frame(width: g.size.width, height: g.size.height)
                }
                .background(P.raised2)
            }
            .accessibilityLabel(img.alt)
        }
    }
}

// MARK: Charts

/// A chart: its legend, and its plot, whose tip shows where it's touched.
struct WChartView: View {
    let id: String
    let ch: WChart
    let theme: WTheme
    let ui: WeftUi

    var body: some View {
        WeftLeafLayout(least: 0, flexible: true) {
            switch ch.legend {
            case "right" where !ch.legendItems.isEmpty:
                HStack(spacing: 16) {
                    plot.aspectRatio(ch.round ? 1 : nil, contentMode: .fit).layoutPriority(1)
                    legend(vertical: true)
                    Spacer(minLength: 0)
                }
            case "bottom" where !ch.legendItems.isEmpty:
                VStack(alignment: .leading, spacing: 8) {
                    plot
                    legend(vertical: false).fixedSize(horizontal: false, vertical: true)
                }
            case "top" where !ch.legendItems.isEmpty:
                VStack(alignment: .leading, spacing: 8) {
                    legend(vertical: false).fixedSize(horizontal: false, vertical: true)
                    plot
                }
            default:
                plot
            }
        }
    }

    private var plot: some View {
        let hover = ui.tips[id]
        let band = ui.band.flatMap { $0.id == id ? ($0.from, $0.to) : nil }
        return WChartPlot(ch: ch, theme: theme, hover: hover, band: band)
            .frame(minWidth: 40, maxWidth: .infinity, minHeight: 40, maxHeight: .infinity)
            .overlay {
                GeometryReader { g in
                    Color.clear
                        .contentShape(Rectangle())
                        .onTapGesture { p in
                            let (fx, fy) = WPlot.fractions(ch, p, g.size)
                            let k = WPlot.tip(ch, fx, fy)
                            ui.tips[id] = k == hover ? nil : k
                            // A chart that picks filters by what's tapped, or lets it go.
                            if let (k, s) = WPlot.pickAt(ch, fx, fy), let a = WAct.chartPick(id, ch, k, s) { ui.act(a) }
                        }
                        .gesture(LongPressGesture(minimumDuration: 0.25).sequenced(before: DragGesture(minimumDistance: 0)).onChanged { v in
                            if case .second(true, let drag?) = v {
                                let (fx, fy) = WPlot.fractions(ch, drag.location, g.size)
                                if let k = WPlot.tip(ch, fx, fy) { ui.tips[id] = k }
                            }
                        })
                        // A pinch across one that brushes narrows it to the part between
                        // the fingers, shown as a band until they let go.
                        .simultaneousGesture(
                            MagnifyGesture()
                                .onChanged { m in
                                    let (mid, _) = WPlot.fractions(ch, m.startLocation, g.size)
                                    let half = 0.5 / max(m.magnification, 1)
                                    ui.band = (id, max(0, mid - half), min(1, mid + half))
                                }
                                .onEnded { m in
                                    let held = ui.band
                                    ui.band = nil
                                    guard m.magnification > 1.15, let b = held, b.id == id,
                                          let (k0, k1) = WPlot.bandTips(ch, b.from, b.to),
                                          let a = WAct.chartBrush(id, ch, k0, k1) else { return }
                                    ui.act(a)
                                },
                            including: ch.brush != nil ? .all : .subviews
                        )
                }
            }
            .accessibilityElement()
            .accessibilityLabel(ch.tips.map { ([$0.title] + $0.values).joined(separator: ", ") }.joined(separator: "; "))
            // Zoomed to a range: a quiet Reset at its top right lets it go.
            .overlay(alignment: .topTrailing) {
                if ch.ranged, let reset = WAct.chartReset(id, ch) {
                    Button { ui.act(reset) } label: {
                        Text("Reset")
                            .font(weftFont(12, 500))
                            .foregroundStyle(P.ink2)
                            .padding(.horizontal, 9)
                            .frame(height: 24)
                            .background(P.raised, in: RoundedRectangle(cornerRadius: 6, style: .continuous))
                    }
                    .buttonStyle(.plain)
                }
            }
    }

    private func legend(vertical: Bool) -> some View {
        var b = WBox()
        b.row = !vertical
        b.wrap = !vertical
        b.gap = vertical ? [6, 6] : [6, 14]
        b.justify = vertical ? "center" : nil
        return WeftBoxLayout(box: b) {
            ForEach(Array(ch.legendItems.enumerated()), id: \.offset) { _, l in
                HStack(spacing: 6) {
                    RoundedRectangle(cornerRadius: 2).fill(theme.color(l.color, P.ink)).frame(width: 8, height: 8)
                    Text(l.name).font(weftFont(12)).foregroundStyle(P.ink2).fixedSize()
                }
                .layoutValue(key: WItemKey.self, value: { var it = WItem(); it.shrink = 0; it.alignSelf = "start"; return it }())
            }
        }
    }
}

// MARK: Tables

/// A table: its cells on a grid of even columns, as the web renderer has it. With its
/// columns' least widths (`mins`), each is `minmax(least, 1fr)` and the table scrolls
/// sideways once they add up to more than it has, so words wrap only between them;
/// without, each is `minmax(0, 1fr)`, a word wider than its column broken to fit. A
/// head cell that sorts shows a chevron while it does.
struct WTableView: View {
    let node: WNode
    let cols: Int
    let rows: [WRow]
    let sticky: Bool
    let mins: [Double]
    /// What a change to one of its cells does, for a table the person changes.
    let edit: WTableEdit?
    let s: WStyle
    let ctx: WCtx

    @ViewBuilder
    var body: some View {
        if mins.isEmpty {
            grid
        } else {
            let wide = (0..<cols).reduce(0.0) { $0 + least($1) } + box.gap[1] * Double(max(cols - 1, 0))
            WeftScrollLayout {
                grid.hidden().accessibilityHidden(true)
                ScrollView(.horizontal, showsIndicators: false) {
                    grid.containerRelativeFrame(.horizontal) { w, _ in max(w, wide) }
                }
                .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
            }
        }
    }

    private func least(_ c: Int) -> Double { c < mins.count ? mins[c] : 0 }

    private var box: WBox {
        var b = WBox()
        b.mode = .grid
        b.cols = (0..<cols).map { WTrack.minmax(least($0), .fr(1)) }
        b.gap = s.gap ?? [0, 0]
        return b
    }

    private var grid: some View {
        WeftBoxLayout(box: box) {
            ForEach(Array(rows.enumerated()), id: \.offset) { r, row in
                ForEach(Array(row.cells.enumerated()), id: \.offset) { c, cell in
                    cellView(cell, key: "\(node.id)-r\(r)c\(c)")
                        .zIndex(cell.head && sticky ? 1 : 0)
                        .layoutValue(key: WItemKey.self, value: {
                            var it = WItem(cell.s)
                            it.col = [0, cell.span]
                            it.row = [0, cell.rowspan]
                            it.clips = true
                            return it
                        }())
                }
            }
        }
    }

    private func cellStyle(_ cell: WCell) -> WStyle {
        var cs = cell.s
        if cs.display == nil { cs.display = "flex"; cs.dir = "col" }
        if let a = cell.align, cs.talign == nil { cs.talign = a }
        return cs
    }

    @ViewBuilder
    private func cellView(_ cell: WCell, key: String) -> some View {
        let cs = cellStyle(cell)
        let n = WNode(id: key, kind: .box(heading: 0, role: "", form: nil), s: cs, v: [], c: cell.c)
        let inner = {
            var i = ctx.inner(n, cs)
            i.edits = edit
            // A head cell that sorts takes the press.
            if cell.sort != nil { i.pressed = true }
            return i
        }()
        let face = WBoxView(node: n, s: cs, ctx: inner)
            .modifier(WChrome(s: cs, theme: ctx.theme, fg: inner.text.fg, padded: false, id: key, tip: nil, ui: ctx.ui))
        if let field = cell.sort {
            let now = ctx.picked?.sort(node.id)
            let up: Bool? = now == field ? true : now == "-\(field)" ? false : nil
            Button {
                ctx.ui.act(.sort(node.id, field))
            } label: {
                face.overlay(alignment: cs.talign == "right" ? .leading : .trailing) {
                    if let up {
                        Image(systemName: up ? "chevron.up" : "chevron.down")
                            .font(.system(size: 9, weight: .semibold))
                            .foregroundStyle(P.ink3)
                            .padding(.horizontal, (cs.p?[1] ?? 0) > 4 ? 4 : 0)
                    }
                }
            }
            .buttonStyle(.plain)
            .accessibilityLabel(cell.c.map(\.words).joined(separator: " "))
            .accessibilityValue(up.map { $0 ? "Sorted up" : "Sorted down" } ?? "")
        } else {
            face
        }
    }
}

// MARK: Controls

/// A field: words, a number, a date or a time typed, a search, a range or a check box,
/// its typing heard by its logic or its filter.
struct WInputView: View {
    let node: WNode
    let input: WInput
    let ctx: WCtx
    @State private var text = ""
    @State private var number = 0.0
    @FocusState private var focused: Bool

    var body: some View {
        let tree = pickOrTree
        // Locked, as an answered view has it: what was sent, taking no input.
        content
            .allowsHitTesting(!node.disabled)
            .onAppear { take(tree, force: true) }
            .onChange(of: tree) { _, v in take(v, force: false) }
    }

    /// What the field shows from its tree, or from its filter's pick here.
    private var pickOrTree: String {
        if let f = node.filter, let p = ctx.picked?.filter(f) { return p }
        return input.value
    }

    private func take(_ v: String, force: Bool) {
        if node.disabled {
            text = v
            number = Double(v) ?? input.min ?? 0
            return
        }
        if force && ctx.ui.values[node.id] != nil {
            text = plain(ctx.ui.values[node.id]!)
            number = Double(text) ?? number
            ctx.ui.seen[node.id] = v
            return
        }
        if ctx.ui.follow(node.id, v, focused: focused) == .take {
            text = v
            number = Double(v) ?? input.min ?? 0
        }
    }

    @ViewBuilder
    private var content: some View {
        let t = ctx.text
        switch input.kind {
        case "file":
            WFileField(node: node, input: input, ctx: ctx)
        case "range":
            WeftLeafLayout(least: 0, height: 28, flexible: true) {
                Slider(value: $number, in: (input.min ?? 0)...max(input.max ?? 100, (input.min ?? 0) + 0.0001), step: input.step ?? 1)
                    .tint(ctx.theme.tint)
                    .onChange(of: number) { _, v in
                        let s = v.rounded() == v ? String(Int(v)) : String(v)
                        guard s != plain(ctx.ui.values[node.id] ?? .string(input.value)) else { return }
                        ctx.ui.typed(node.id, text: s, kind: "range", handler: node.on, filter: nil, keep: node.keep)
                    }
            }
        case "checkbox":
            let on = node.disabled ? input.value == "true" : ctx.ui.values[node.id]?.bool ?? (input.value == "true")
            let tick = { ctx.ui.picked(node.id, value: .bool(!on), raw: .bool(!on), handler: node.on, filter: nil, keep: node.keep) }
            let box = Button(action: tick) {
                Image(systemName: on ? "checkmark.square.fill" : "square")
                    .font(.system(size: 16))
                    .foregroundStyle(on ? ctx.theme.tint : P.ink3)
            }
            .buttonStyle(.plain)
            .accessibilityValue(on ? "On" : "Off")
            if input.runs.isEmpty {
                box
            } else {
                // Its words beside it, as a switch has them: the box in the middle of their
                // first line, and a press on them ticks it.
                WeftLeafLayout(least: 0) {
                    HStack(alignment: .top, spacing: 10) {
                        box.frame(height: max(t.line, 16))
                        WWords(runs: input.runs, s: WStyle(), t: t, theme: ctx.theme)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .contentShape(Rectangle())
                            .onTapGesture(perform: tick)
                    }
                }
                .accessibilityElement(children: .combine)
            }
        case "color":
            // The system's colour picker; its logic hears `#rrggbb` as it's picked.
            let hex = node.disabled ? input.value : plain(ctx.ui.values[node.id] ?? .string(input.value))
            ColorPicker(selection: Binding(get: { Self.color(hex) }, set: { c in
                let h = Self.hex(c)
                guard h != hex else { return }
                ctx.ui.typed(node.id, text: h, kind: "color", handler: node.on, filter: nil)
            }), supportsOpacity: false) { EmptyView() }
                .labelsHidden()
                .accessibilityValue(hex)
        case "area":
            WeftLeafLayout(least: 0) {
                TextField(input.placeholder, text: $text, axis: .vertical)
                    .lineLimit(input.rows...max(input.rows, 12))
                    .font(weftFont(t.size, t.weight, mono: t.mono))
                    .foregroundStyle(t.fg)
                    .focused($focused)
                    .onChange(of: text) { _, v in heard(v) }
            }
        default:
            WeftLeafLayout(least: 0, flexible: true) {
                HStack(spacing: 6) {
                    if input.kind == "search" {
                        Image(systemName: "magnifyingglass").font(.system(size: 12)).foregroundStyle(P.ink3)
                    }
                    TextField(input.placeholder, text: $text)
                        .font(weftFont(t.size, t.weight, mono: t.mono))
                        .foregroundStyle(t.fg)
                        .keyboardType(Self.keyboard(input.kind))
                        .textContentType(Self.content(input.kind))
                        .textInputAutocapitalization(input.kind == "text" ? .sentences : .never)
                        .autocorrectionDisabled(input.kind != "text")
                        .submitLabel(input.kind == "search" ? .search : .done)
                        .focused($focused)
                        .onChange(of: text) { _, v in heard(v) }
                }
                .frame(maxHeight: .infinity)
            }
        }
    }

    /// The keyboard a field's kind types with: digits for a number, and the phone's own for
    /// an email, a phone number and a web address.
    static func keyboard(_ kind: String) -> UIKeyboardType {
        switch kind {
        case "number": return .decimalPad
        case "email": return .emailAddress
        case "tel": return .phonePad
        case "url": return .URL
        default: return .default
        }
    }

    /// What the phone may fill a field of `kind` in with.
    static func content(_ kind: String) -> UITextContentType? {
        switch kind {
        case "email": return .emailAddress
        case "tel": return .telephoneNumber
        case "url": return .URL
        default: return nil
        }
    }

    /// `#rrggbb` as a colour: black where it isn't one.
    static func color(_ hex: String) -> Color {
        guard hex.hasPrefix("#"), hex.count == 7, let n = UInt32(hex.dropFirst(), radix: 16) else { return .black }
        return Color(.sRGB, red: Double((n >> 16) & 0xff) / 255, green: Double((n >> 8) & 0xff) / 255, blue: Double(n & 0xff) / 255)
    }

    /// A colour as `#rrggbb`, in sRGB.
    static func hex(_ c: Color) -> String {
        var (r, g, b, a): (CGFloat, CGFloat, CGFloat, CGFloat) = (0, 0, 0, 0)
        UIColor(c).getRed(&r, green: &g, blue: &b, alpha: &a)
        let byte = { (v: CGFloat) in Int((min(max(v, 0), 1) * 255).rounded()) }
        return String(format: "#%02x%02x%02x", byte(r), byte(g), byte(b))
    }

    private func heard(_ v: String) {
        guard v != plain(ctx.ui.values[node.id] ?? .string(pickOrTree)) else { return }
        ctx.ui.typed(node.id, text: v, kind: input.kind, handler: node.on, filter: node.on == nil && input.kind == "search" ? node.filter : nil, keep: node.keep)
    }
}

/// A select: segments on a track, as the desktop's settings have them, or a box whose
/// menu picks an option.
struct WSelectView: View {
    let node: WNode
    let sel: WSelect
    let ctx: WCtx

    var body: some View {
        let tree = node.filter.flatMap { ctx.picked?.filter($0) } ?? sel.value
        // Locked, as an answered view has it: what was sent, taking no input.
        let now = node.disabled ? sel.value : ctx.ui.values[node.id].map(plain) ?? tree
        Group {
            if sel.segmented || sel.options.count <= 1 {
                segments(now)
            } else {
                menu(now)
            }
        }
        .allowsHitTesting(!node.disabled)
        .onAppear { _ = ctx.ui.follow(node.id, tree, focused: false) }
        .onChange(of: tree) { _, v in _ = ctx.ui.follow(node.id, v, focused: false) }
    }

    private func pick(_ o: WOption) {
        ctx.ui.picked(node.id, value: .string(o.value), raw: o.raw, handler: node.on, filter: node.filter, keep: node.keep)
    }

    private func segments(_ now: String) -> some View {
        WeftLeafLayout(least: 0, height: 30, flexible: true) {
            HStack(spacing: 2) {
                ForEach(Array(sel.options.enumerated()), id: \.offset) { _, o in
                    let on = o.value == now
                    Button { pick(o) } label: {
                        Text(o.label)
                            .font(weftFont(12.5, on ? 500 : 400))
                            .lineLimit(1)
                            .foregroundStyle(on ? P.ink : P.ink2)
                            .padding(.horizontal, 8)
                            .frame(maxWidth: .infinity, minHeight: 26, maxHeight: 26)
                            .background {
                                if on {
                                    RoundedRectangle(cornerRadius: 6)
                                        .fill(ctx.theme.dark ? P.lineStrong : P.bg)
                                        .shadow(color: .black.opacity(0.06), radius: 1, y: 1)
                                }
                            }
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
            .padding(2)
            .background(P.raised2, in: RoundedRectangle(cornerRadius: Tokens.Radius.row + 2))
        }
    }

    /// The field's own style is its box, its one border and its padding, as an input's
    /// is, so the menu's label only fills it: the option picked and a chevron.
    private func menu(_ now: String) -> some View {
        let shown = sel.options.first { $0.value == now }?.label ?? now
        let t = ctx.text
        return WeftLeafLayout(least: 0, flexible: true) {
            Menu {
                ForEach(Array(sel.options.enumerated()), id: \.offset) { _, o in
                    Button { pick(o) } label: {
                        if o.value == now { Label(o.label, systemImage: "checkmark") } else { Text(o.label) }
                    }
                }
            } label: {
                HStack(spacing: 6) {
                    Text(shown).font(weftFont(t.size, t.weight, mono: t.mono)).foregroundStyle(t.fg).lineLimit(1)
                    Spacer(minLength: 4)
                    if !node.disabled {
                        Image(systemName: "chevron.down").font(.system(size: 11, weight: .medium)).foregroundStyle(P.ink3)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .contentShape(Rectangle())
            }
        }
    }
}

/// The system's switch in loom's button colours, as the desktop draws its own: ticked, its
/// track in the button colour, and its knob in the button's ink, so a ticked one shows
/// in the dark too, a dark knob on a light track.
struct WSwitch: UIViewRepresentable {
    var on: Bool
    var flip: (Bool) -> Void
    /// How tall the system draws it.
    @MainActor static let height = Double(UISwitch().intrinsicContentSize.height)

    func makeUIView(context: Context) -> UISwitch {
        let s = UISwitch()
        s.onTintColor = UIColor(P.button)
        s.thumbTintColor = UIColor(P.buttonInk)
        s.isOn = on
        s.addTarget(context.coordinator, action: #selector(Coordinator.changed(_:)), for: .valueChanged)
        return s
    }

    func updateUIView(_ s: UISwitch, context: Context) {
        context.coordinator.flip = flip
        if s.isOn != on { s.setOn(on, animated: true) }
    }

    func makeCoordinator() -> Coordinator { Coordinator(flip) }

    @MainActor final class Coordinator: NSObject {
        var flip: (Bool) -> Void
        init(_ flip: @escaping (Bool) -> Void) { self.flip = flip }
        @objc func changed(_ s: UISwitch) { flip(s.isOn) }
    }
}

/// A switch, the app's own as Settings has it, with its words.
struct WToggleView: View {
    let node: WNode
    let value: Bool
    let runs: [WRun]
    let ctx: WCtx

    var body: some View {
        // Locked, as an answered view has it: what was sent, taking no input.
        let on = node.disabled ? value : ctx.ui.values[node.id]?.bool ?? value
        let flip = Binding(get: { on }, set: { v in ctx.ui.picked(node.id, value: .bool(v), raw: .bool(v), handler: node.on, filter: nil, keep: node.keep) })
        let line = ctx.text.line
        WeftLeafLayout(least: 51) {
            // Its words beside it, wrapping under themselves, the switch in the middle of
            // their first line.
            HStack(alignment: .top, spacing: 10) {
                let trailing = ctx.style(node).dir == "row-rev"
                let control = WSwitch(on: on) { flip.wrappedValue = $0 }
                    .fixedSize()
                    .padding(.top, max(0, (line - WSwitch.height) / 2))
                if !trailing { control }
                if !runs.isEmpty {
                    WWords(runs: runs, s: WStyle(), t: ctx.text, theme: ctx.theme)
                        .padding(.top, max(0, (WSwitch.height - line) / 2))
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .contentShape(Rectangle())
                        .onTapGesture { flip.wrappedValue.toggle() }
                }
                if trailing { control }
            }
            .allowsHitTesting(!node.disabled)
        }
        .onAppear { _ = ctx.ui.follow(node.id, value ? "true" : "false", focused: false) }
        .onChange(of: value) { _, v in _ = ctx.ui.follow(node.id, v ? "true" : "false", focused: false) }
        .accessibilityElement(children: .combine)
    }
}

/// Tabs: their titles on a line, the one picked underlined, and its box under them.
struct WTabsView: View {
    let node: WNode
    let titles: [String]
    let picked: Int
    let ctx: WCtx

    var body: some View {
        let now = ctx.ui.picked[node.id] ?? picked
        var b = WBox()
        b.align = "stretch"
        return WeftBoxLayout(box: b) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 16) {
                    ForEach(Array(titles.enumerated()), id: \.offset) { i, t in
                        Button { ctx.ui.picked[node.id] = i } label: {
                            Text(t)
                                .font(weftFont(13, i == now ? 500 : 400))
                                .foregroundStyle(i == now ? P.ink : P.ink3)
                                .padding(.bottom, 6)
                                .overlay(alignment: .bottom) {
                                    Rectangle().fill(i == now ? P.ink : .clear).frame(height: 2)
                                }
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(i == now ? .isSelected : [])
                    }
                }
            }
            .overlay(alignment: .bottom) { Rectangle().fill(P.line).frame(height: 1) }
            .layoutValue(key: WItemKey.self, value: WItem())
            if now < node.c.count {
                let k = node.c[now]
                WNodeView(node: k, ctx: ctx).layoutValue(key: WItemKey.self, value: ctx.item(k))
            }
        }
    }
}

/// Details: its summary, which opens and shuts it, and what's in it while it's open.
struct WDetailsView: View {
    let node: WNode
    let open: Bool
    let summary: [WRun]
    let ctx: WCtx

    var body: some View {
        let now = ctx.ui.open[node.id] ?? open
        var b = WBox()
        b.gap = [8, 8]
        b.align = "stretch"
        var head = ctx.text
        head.weight = 500
        return WeftBoxLayout(box: b) {
            Button {
                withAnimation(.easeOut(duration: 0.15)) { ctx.ui.open[node.id] = !now }
            } label: {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Image(systemName: now ? "chevron.down" : "chevron.right")
                        .font(.system(size: 10, weight: .semibold))
                        .foregroundStyle(P.ink3)
                        .frame(width: 12)
                    WWords(runs: summary, s: WStyle(), t: head, theme: ctx.theme)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityValue(now ? "Open" : "Closed")
            .layoutValue(key: WItemKey.self, value: { var it = WItem(); it.alignSelf = "start"; return it }())
            if now {
                ForEach(node.c.filter { $0.s.display != "none" && !$0.isSheet }) { k in
                    WNodeView(node: k, ctx: ctx).layoutValue(key: WItemKey.self, value: ctx.item(k))
                }
            }
        }
    }
}

// MARK: In the chat

/// One of a view's own items in its menu, before its message's (docs/weft-spec.md,
/// "Export"). Each part of Weft that gives a view an item adds it to `items`.
enum ViewItem: Equatable, Sendable {
    /// A picture of it on the clipboard, in the screen's theme (`view.export`).
    case copyPicture
    /// A picture of it offered to Files (`view.export`).
    case savePicture
    /// It kept as one of the person's apps, by the name they give it in an alert
    /// (`app.save`; docs/weft-spec.md, "Apps"). Not for a view that's an app already.
    case saveApp
    /// For a view with sounds: it sounds no more here, or sounds again
    /// (docs/weft-spec.md, "Sound"), as the chat's chip does for every view playing.
    case mute
    case unmute
    /// For a live view, what its own menu has (LiveViews.swift), for its routine `id`.
    case live(LiveItem, id: String)
    /// For a view with reminders: a submenu of them, each with when it comes, which a
    /// tap stops (docs/weft-spec.md, "Reminders").
    case reminders

    var title: String {
        switch self {
        case .copyPicture: "Copy as picture"
        case .savePicture: "Save as picture…"
        case .saveApp: "Save as app…"
        case .mute: "Mute"
        case .unmute: "Unmute"
        case .live(let item, _): item.title
        case .reminders: "Reminders"
        }
    }

    var icon: String {
        switch self {
        case .copyPicture: "photo"
        case .savePicture: "photo.badge.arrow.down"
        case .saveApp: "plus.app"
        case .mute: "speaker.slash"
        case .unmute: "speaker.wave.2"
        case .live(let item, _): item.icon
        case .reminders: "bell"
        }
    }

    var destructive: Bool {
        if case .live(let item, _) = self { return item.destructive }
        return false
    }

    /// A row that only says something: a live view's last failure.
    var disabled: Bool {
        if case .live(.error, _) = self { return true }
        return false
    }

    /// What the menu of `view` has, in order, nil being a line between two groups: for a
    /// live view, its badge being `live`, its own items first; then Save as app… for a
    /// view that isn't one; and with sounds, Mute after a line, or Unmute where the person
    /// `muted` it here; with reminders, Reminders after them.
    static func items(_ view: WeftView, muted: Bool = false, live: LiveBadge? = nil, now: Date = .now) -> [ViewItem?] {
        var out: [ViewItem?] = []
        if let live {
            out += LiveItem.items(live, now: now).map { $0.map { ViewItem.live($0, id: live.id) } }
            out.append(nil)
        }
        out += [.copyPicture, .savePicture]
        if view.app == nil { out.append(.saveApp) }
        let sounds = !view.sounds.isEmpty || !view.seqs.isEmpty
        if sounds || !view.reminders.isEmpty { out.append(nil) }
        if sounds { out.append(muted ? .unmute : .mute) }
        if !view.reminders.isEmpty { out.append(.reminders) }
        return out
    }

    /// The name Save as app… offers: the view's title on one line, at most 60 bytes as
    /// the instance takes, or "App" for a view without one.
    static func appName(_ title: String) -> String {
        var name = title.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        while name.utf8.count > 60 { name.removeLast() }
        name = name.trimmingCharacters(in: .whitespaces)
        return name.isEmpty ? "App" : name
    }
}

/// The menu of the message a view is in, which a view's menu ends with. Only a kept
/// message has one, so only its views have a menu.
struct MessageMenu {
    let items: @MainActor () -> AnyView
}

extension EnvironmentValues {
    @Entry var messageMenu: MessageMenu? = nil
}

/// A picture of a view, by where it is here, for Files to save: read only once the
/// person picks where.
struct PictureFile: FileDocument {
    static let readableContentTypes: [UTType] = [.png]
    var path: String

    init(path: String) {
        self.path = path
    }

    init(configuration: ReadConfiguration) throws {
        path = ""
    }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: try Data(contentsOf: URL(fileURLWithPath: path)))
    }
}

/// A view in a reply: its own tree, or the instance's for what the person picked in it;
/// its presses sent; for one with logic or data from outside, the instance told it's on
/// screen; and what its data from outside waits on, on a tab under it. One that can't be
/// drawn says so in its place. A live view has its line under it, and its items first in
/// its menu; one the chat draws elsewhere (`liveHere`) leaves a line in its place that
/// goes to it.
struct WeftInChat: View {
    let message: String
    let view: WeftView?
    let tint: Color
    /// Drawn where the chat moved it, at its end or in the header's sheet, not in its
    /// message.
    var moved = false
    /// Whether its live line ends with its ⋯ menu; the header's sheet has buttons instead.
    var liveMenu = true
    @Environment(Session.self) private var session
    @Environment(\.messageMenu) private var messageMenu
    @Environment(\.liveHere) private var liveHere
    @Environment(\.colorScheme) private var scheme
    /// Counts the moments a filtered tree of the view's older self stopped showing.
    @State private var lapsed = 0
    /// Save as app…'s alert, while it asks, and the name in it.
    @State private var naming = false
    @State private var name = ""

    var body: some View {
        if let view {
            let key = WeftState.key(message, view.id)
            if !moved, let liveHere, let place = liveHere.moved[key] {
                LiveMovedLine(title: view.title, placement: place) { liveHere.go(key, place) }
            } else {
                drawn(view)
            }
        } else {
            Text("This view couldn't be drawn")
                .font(Fonts.small)
                .foregroundStyle(P.ink3)
        }
    }

    @ViewBuilder
    private func drawn(_ view: WeftView) -> some View {
        let model = session.model
        let (drawn, picked, until) = model.weftShown(message, view)
        let card = drawn.replyCard
        let badge = model.liveBadge(view)
        let _ = lapsed
        let key = WeftAudio.key(message, view.id)
        VStack(alignment: .leading, spacing: Tokens.Space.xs + 2) {
            VStack(alignment: .leading, spacing: 0) {
                WeftBlock(view: drawn, tint: tint, files: model.files, picked: picked, key: key, own: "\(session.dir)\u{1f}\(key)", invalid: model.weft.invalid[WeftState.key(message, view.id)]) { a in
                    session.viewAct(message: message, view: view.id, a)
                }
                // A node's context menu ends with the view's own items; a new ask of
                // loom's own closes its sheets.
                .environment(\.weftViewMenu, messageMenu == nil ? nil : WeftViewMenu { AnyView(viewItems(view, badge: badge, key: key)) })
                .environment(\.weftAsks, (model.approvals.map(\.call) + model.openAsks.map(\.id)).joined(separator: " "))
                .padding(card ? 14 : 0)
                .background(card ? tint.opacity(scheme == .dark ? 0.12 : 0.06) : .clear,
                            in: RoundedRectangle(cornerRadius: 22, style: .continuous))
                // What its data from outside waits on hangs from its bottom edge, one at a time.
                if let ask = view.asks.first {
                    WeftAskTab(ask: ask) { allow in
                        session.viewAllow(message: message, view: view.id, host: ask.host, allow: allow)
                    }
                }
            }
            // A long press lifts it, with its own items, then its message's.
            .contextMenu {
                if messageMenu != nil { viewItems(view, badge: badge, key: key) }
            }
            // The system's alert with the name, the view's title to start.
            .alert("Save as app", isPresented: $naming) {
                TextField("Name", text: $name)
                Button("Cancel", role: .cancel) {}
                Button("Save") { session.saveApp(message: message, view: view.id, name: name) }
                    .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
            }
            #if DEBUG
            // `-saveApp <message>` at launch asks for that message's view's name, as Save
            // as app… does, for its screenshots (ios/README.md).
            .task {
                let args = ProcessInfo.processInfo.arguments
                guard let i = args.firstIndex(of: "-saveApp"), i + 1 < args.count, args[i + 1] == message else { return }
                try? await Task.sleep(for: .seconds(1))
                name = ViewItem.appName(view.title)
                naming = true
            }
            #endif
            if let badge {
                LiveLineView(badge: badge, updating: model.liveUpdating(message, view.id), tint: tint, menu: liveMenu) { item in
                    session.send(model.liveCommand(item, badge.id))
                }
            }
        }
        .task(id: until) {
            guard let until else { return }
            try? await Task.sleep(for: .seconds(max(until.timeIntervalSinceNow, 0) + 0.02))
            if !Task.isCancelled { lapsed += 1 }
        }
        .onAppear {
            WeftAudio.shared.onScreen(key, true)
            #if DEBUG
            // With no one to tap, `-pressViews` is the press each view waits for
            // before it sounds.
            if ProcessInfo.processInfo.arguments.contains("-pressViews") { WeftAudio.shared.press(key) }
            #endif
            if view.logic || view.outside { session.viewOnScreen(message: message, view: view.id, true) }
        }
        .onDisappear {
            WeftAudio.shared.onScreen(key, false)
            if view.logic || view.outside { session.viewOnScreen(message: message, view: view.id, false) }
        }
    }

    /// The view's own items, then its message's: its menu, and the end of a node's
    /// context menu in it.
    @ViewBuilder
    private func viewItems(_ view: WeftView, badge: LiveBadge?, key: String) -> some View {
        if let messageMenu {
            ForEach(Array(ViewItem.items(view, muted: WeftAudio.shared.muted.contains(key), live: badge).enumerated()), id: \.offset) { _, item in
                if item == .reminders {
                    // Each with when it comes; a tap stops it.
                    Menu {
                        ForEach(view.reminders) { r in
                            Button(role: .destructive) {
                                session.unremind(message: message, view: view.id, reminder: r.id)
                            } label: {
                                Label {
                                    Text(r.text)
                                    Text(r.when())
                                } icon: {
                                    Image(systemName: "bell.slash")
                                }
                            }
                        }
                    } label: {
                        Label(ViewItem.reminders.title, systemImage: ViewItem.reminders.icon)
                    }
                } else if let item {
                    Button(role: item.destructive ? .destructive : nil) {
                        if case .saveApp = item {
                            name = ViewItem.appName(view.title)
                            naming = true
                        } else {
                            session.viewItem(item, message: message, view: view.id, dark: scheme == .dark)
                        }
                    } label: {
                        Label(item.title, systemImage: item.icon)
                    }
                    .disabled(item.disabled)
                } else {
                    Divider()
                }
            }
            Divider()
            messageMenu.items()
        }
    }
}

/// What a view's data from outside waits on (docs/weft-spec.md, "Data from outside"), as
/// a tab hung from the view's bottom edge, so it's plainly that view's: the host and how
/// often it's read, Allow, and Not now.
struct WeftAskTab: View {
    let ask: WAsk
    let answer: (Bool) -> Void

    var body: some View {
        let shape = UnevenRoundedRectangle(bottomLeadingRadius: 9, bottomTrailingRadius: 9, style: .continuous)
        // At the desktop's size, so it fits a phone's chat: what doesn't fit goes from
        // how often first, then the host, and never Allow or Not now.
        HStack(spacing: 0) {
            HStack(spacing: 5) {
                Image(systemName: "globe").font(.system(size: 11)).foregroundStyle(P.ink3)
                Text(ask.host).font(Fonts.ui(Tokens.PhoneSize.caption, .medium)).foregroundStyle(P.ink)
                    .truncationMode(.middle)
                    .layoutPriority(1)
                Text("· \(ask.often)")
            }
            .padding(.horizontal, 8)
            edge
            segment("Allow", P.ink, medium: true) { answer(true) }
            edge
            segment("Not now", P.ink3, medium: false) { answer(false) }
        }
        .font(Fonts.caption)
        .foregroundStyle(P.ink2)
        .lineLimit(1)
        .frame(height: 32)
        .background(P.raised2, in: shape)
        .overlay(WeftTabEdge(radius: 9).stroke(P.line, lineWidth: 1))
        .padding(.top, -1)
        .padding(.leading, 14)
    }

    private var edge: some View { Rectangle().fill(P.line).frame(width: 1) }

    private func segment(_ words: String, _ ink: Color, medium: Bool, _ press: @escaping () -> Void) -> some View {
        Button(action: press) {
            Text(words)
                .font(medium ? Fonts.ui(Tokens.PhoneSize.caption, .medium) : Fonts.caption)
                .foregroundStyle(ink)
                .fixedSize()
                .padding(.horizontal, 8)
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

/// A tab's edge: down its sides and round its bottom, with no top, as it hangs from what's
/// above it.
private struct WeftTabEdge: Shape {
    var radius: CGFloat

    func path(in r: CGRect) -> Path {
        // Inside the line's width, as a border is.
        let b = CGRect(x: r.minX + 0.5, y: r.minY, width: r.width - 1, height: r.height - 0.5)
        var p = Path()
        p.move(to: CGPoint(x: b.minX, y: b.minY))
        p.addArc(tangent1End: CGPoint(x: b.minX, y: b.maxY), tangent2End: CGPoint(x: b.maxX, y: b.maxY), radius: radius)
        p.addArc(tangent1End: CGPoint(x: b.maxX, y: b.maxY), tangent2End: CGPoint(x: b.maxX, y: b.minY), radius: radius)
        p.addLine(to: CGPoint(x: b.maxX, y: b.minY))
        return p
    }
}

/// Where the chat draws the live views that leave their messages (`Model.livePlaces`), and
/// what a tap on the line left in one's place does: goes to it at the chat's end, or opens
/// it from the header. Set by the chat's list alone, so a view drawn elsewhere, as in the
/// pins' sheet, stays in place.
struct LiveHere {
    var moved: [String: LivePlacement]
    let go: @MainActor (String, LivePlacement) -> Void
}

extension EnvironmentValues {
    @Entry var liveHere: LiveHere? = nil
}
