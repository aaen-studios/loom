import SwiftUI
import UIKit
import UniformTypeIdentifiers

// A view's menus and sheets (docs/weft-spec.md, "Menus and sheets"), drawn with the
// system's own pieces: a node's menu is a `Menu` from its press, or a `.contextMenu` from
// a long press with the view's own items after it; a sheet is the system's sheet, sized
// to it, with loom's bar on top (the agent's thread, the view's title, and Close), which
// the view can't draw over, as an app opens. A sheet opens only from a press: a press of
// a node naming it, or `open` from logic, which the instance lets open only on a press.

/// The view's own items and its message's, which a node's context menu ends with.
struct WeftViewMenu {
    let items: @MainActor () -> AnyView
}

extension EnvironmentValues {
    @Entry var weftViewMenu: WeftViewMenu? = nil
    /// What loom asks the person now, as words that change with each new ask: a new one
    /// closes the view's sheets.
    @Entry var weftAsks: String = ""
}

extension WNode {
    /// Whether it's a sheet, which isn't drawn where it is.
    var isSheet: Bool {
        if case .sheet = kind { return true }
        return false
    }
}

/// Words in a view the person can copy, as they copy a message's (docs/weft-spec.md,
/// "Selecting and copying"): a long press lifts them with Copy, then the view's own items,
/// as a node's context menu ends with them. Nothing when `words` is empty, as for a
/// control's words.
struct WCopyable: ViewModifier {
    let words: String
    @Environment(\.weftViewMenu) private var viewMenu

    @ViewBuilder func body(content: Content) -> some View {
        if words.isEmpty {
            content
        } else {
            content.contextMenu {
                Button("Copy", systemImage: "doc.on.doc") { weftCopy(words) }
                if let viewMenu {
                    Divider()
                    viewMenu.items()
                }
            }
        }
    }
}

/// Puts `words` on the clipboard as plain text and nothing else: no rich text, no styling,
/// whatever the words looked like. Every copy of a view's words goes through here: a long
/// press's Copy, a `copy` action and a script's `copy`.
@MainActor func weftCopy(_ words: String) {
    UIPasteboard.general.setItems([[UTType.utf8PlainText.identifier: words]])
}

/// A node with a menu.
struct WMenuNode: View {
    let node: WNode
    let menu: WMenu
    let ctx: WCtx
    @Environment(\.weftViewMenu) private var viewMenu

    var body: some View {
        // A locked node's menu doesn't open, as its press doesn't go.
        if node.disabled {
            plain
        } else if menu.context {
            plain
                .contextMenu {
                    WMenuItems(items: menu.items, node: node.id, ctx: ctx)
                    if let viewMenu {
                        Divider()
                        viewMenu.items()
                    }
                }
        } else {
            Menu {
                WMenuItems(items: menu.items, node: node.id, ctx: ctx)
            } label: {
                WFace(node: node, ctx: ctx, pressed: false)
                    .contentShape(Rectangle())
            }
            .menuStyle(.button)
            .buttonStyle(.plain)
            .accessibilityLabel(node.label ?? node.words)
        }
    }

    /// The node as it is without its menu: pressable where it has a press.
    @ViewBuilder private var plain: some View {
        if node.press != nil || node.burst != nil || node.fx != nil {
            Button {
                if let fx = node.fx, !ctx.key.isEmpty { WeftAudio.shared.fx(ctx.key, fx) }
                ctx.pressed(node)
            } label: { Color.clear }
                .buttonStyle(WPressStyle(node: node, ctx: ctx))
                .accessibilityLabel(node.label ?? node.words)
        } else {
            WFace(node: node, ctx: ctx, pressed: false)
                .contentShape(Rectangle())
        }
    }
}

/// A menu's items as the system's menu has them: a tick for one checked, red for one
/// that deletes, a submenu one level deep, and its icon.
struct WMenuItems: View {
    let items: [WMenuItem]
    /// The node it's the menu of, which what's pressed comes from.
    let node: String
    let ctx: WCtx

    var body: some View {
        ForEach(Array(items.enumerated()), id: \.offset) { _, it in
            switch it {
            case .divider:
                Divider()
            case .item(let e):
                if !e.items.isEmpty {
                    Menu {
                        WMenuItems(items: e.items, node: node, ctx: ctx)
                    } label: {
                        label(e)
                    }
                    .disabled(e.disabled)
                } else if let checked = e.checked {
                    Toggle(isOn: Binding(get: { checked }, set: { _ in WeftMenus.press(e, node, ctx.ui) })) {
                        label(e)
                    }
                    .disabled(e.disabled)
                } else {
                    Button(role: e.danger ? .destructive : nil) {
                        WeftMenus.press(e, node, ctx.ui)
                    } label: {
                        label(e)
                    }
                    .disabled(e.disabled)
                }
            }
        }
    }

    @ViewBuilder private func label(_ e: WEntry) -> some View {
        if let icon = WeftMenus.icon(e, dark: ctx.theme.dark) {
            Label { Text(e.label) } icon: { icon }
        } else {
            Text(e.label)
        }
    }
}

@MainActor
enum WeftMenus {
    /// What pressing `e` in node `node`'s menu does: it asks first with `confirm`, or does
    /// its action or its handler as the node's own press would, or opens its sheet.
    static func press(_ e: WEntry, _ node: String, _ ui: WeftUi) {
        if e.confirm != nil {
            ui.confirming = (node, e)
            return
        }
        go(e, node, ui)
    }

    static func go(_ e: WEntry, _ node: String, _ ui: WeftUi) {
        switch e.press {
        case .action(let a, let v, _)?:
            ui.act(WAct(action: a, value: v, node: node))
        case .handler(let h)?:
            ui.now(node, h, .null)
        case .sheet(let name)?:
            ui.sheets.insert(name)
        default:
            break
        }
    }

    /// An item's icon: the system's symbol for it where there is one, or its drawing.
    static func icon(_ e: WEntry, dark: Bool) -> Image? {
        if let name = e.icon, let symbol = weftSymbol(name) { return Image(systemName: symbol) }
        guard !e.ops.isEmpty else { return nil }
        let drawing = WDrawing(d: WDraw(vb: [0, 0, 24, 24], fill: false, ops: e.ops, icon: true, size: nil, name: e.icon ?? ""), theme: WTheme(dark: dark, tint: .black), fg: .black, files: [:])
            .frame(width: 20, height: 20)
        let r = ImageRenderer(content: drawing)
        r.scale = 3
        return r.uiImage.map { Image(uiImage: $0.withRenderingMode(.alwaysTemplate)) }
    }

    /// The sheet of `tree` open now: by its name, or by `open` from logic while the person
    /// hasn't closed it.
    static func shown(_ tree: WNode, _ ui: WeftUi) -> WNode? {
        var found: WNode?
        tree.walk { n in
            guard found == nil, case .sheet(let name, _, let open, _) = n.kind else { return }
            switch open {
            case true?: if !ui.shutSheets.contains(n.id) { found = n }
            case false?: break
            case nil: if let name, ui.sheets.contains(name) { found = n }
            }
        }
        return found
    }

    /// Closes sheet `n`, here, and its handler hears it.
    static func close(_ n: WNode, _ ui: WeftUi) {
        guard case .sheet(let name, _, let open, let close) = n.kind else { return }
        if open != nil {
            ui.shutSheets.insert(n.id)
        } else if let name {
            ui.sheets.remove(name)
        }
        if let close { ui.now(n.id, close, .null) }
    }

    /// The ids of the sheets from logic whose `open` is false now: shut by their logic,
    /// they open again when it turns true.
    static func shutByLogic(_ tree: WNode) -> Set<String> {
        var out: Set<String> = []
        tree.walk { n in
            if case .sheet(_, _, false?, _) = n.kind { out.insert(n.id) }
        }
        return out
    }
}

extension View {
    /// The view's sheets, and a menu item asking first, on the view drawn from `view`.
    func weftSheets(view: WeftView, ctx: WCtx) -> some View {
        modifier(WeftSheets(view: view, ctx: ctx))
    }
}

struct WeftSheets: ViewModifier {
    let view: WeftView
    let ctx: WCtx
    @Environment(\.weftAsks) private var asks
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        let ui = ctx.ui
        let shown = WeftMenus.shown(view.tree, ui)
        content
            .sheet(isPresented: Binding(get: { shown != nil }, set: { if !$0, let shown { WeftMenus.close(shown, ui) } })) {
                if let shown {
                    WeftSheet(view: view, sheet: shown, ctx: ctx)
                        .environment(\.colorScheme, scheme)
                }
            }
            .confirmationDialog(ui.confirming?.entry.confirm ?? "", isPresented: Binding(get: { ui.confirming != nil }, set: { if !$0 { ui.confirming = nil } }), titleVisibility: .visible) {
                if let c = ui.confirming {
                    Button(c.entry.label, role: c.entry.danger ? .destructive : nil) {
                        ui.confirming = nil
                        WeftMenus.go(c.entry, c.node, ui)
                    }
                }
            }
            .onChange(of: view.tree) {
                ui.shutSheets.subtract(WeftMenus.shutByLogic(view.tree))
            }
            // A new one of loom's own asks closes the sheet open; one that goes doesn't.
            .onChange(of: asks) { was, now in
                let before = Set(was.split(separator: " "))
                guard now.split(separator: " ").contains(where: { !before.contains($0) }) else { return }
                if let shown = WeftMenus.shown(view.tree, ui) { WeftMenus.close(shown, ui) }
            }
    }
}

/// A sheet: loom's bar, the agent's thread and the view's title with Close, then the
/// sheet's title and what's in it, the view's own, live. As tall as it is, up to the
/// whole screen.
struct WeftSheet: View {
    let view: WeftView
    let sheet: WNode
    let ctx: WCtx
    @State private var tall: CGFloat = 0
    @Environment(\.dismiss) private var dismiss

    /// The bar's height and the sheet's top edge, over what's in it.
    private static let chrome: CGFloat = 72

    var body: some View {
        let title: String = { if case .sheet(_, let t, _, _) = sheet.kind { return t } else { return "" } }()
        let s = ctx.style(sheet)
        let inner = ctx.inner(sheet, s)
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.m) {
                    Text(title)
                        .font(Fonts.ui(22, .semibold))
                        .foregroundStyle(P.ink)
                    WBoxView(node: sheet, s: s, ctx: inner)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, Tokens.PhoneSpace.gutter)
                .padding(.top, Tokens.Space.xs)
                .padding(.bottom, Tokens.Space.xl)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { tall = $0 }
            }
            .scrollBounceBehavior(.basedOnSize)
            .background(P.bg)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    HStack(spacing: 8) {
                        ThreadView(mood: .idle, color: ctx.theme.tint)
                            .frame(width: 22, height: 10)
                        Text(view.title)
                            .font(Fonts.ui(17, .semibold))
                            .foregroundStyle(P.ink)
                            .lineLimit(1)
                    }
                    .accessibilityElement(children: .combine)
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        dismiss()
                    } label: {
                        Image(systemName: "xmark")
                    }
                    .accessibilityLabel("Close")
                }
            }
            .toolbarBackground(P.bg, for: .navigationBar)
        }
        .presentationDetents([.height(max(tall, 120) + Self.chrome), .large])
        .presentationDragIndicator(.visible)
        .presentationBackground(P.bg)
    }
}
