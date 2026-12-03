import SwiftUI

// The person's saved apps on the iPhone (docs/weft-spec.md, "Apps"): the chip under the
// reply that saved one, the app in a sheet sized to it, over the chat or the list, and
// its row in the agents list's search. Weft/WeftApps.swift keeps them.

/// An app's icon in `tint`: the system's symbol for it where it has one, as the iPhone
/// draws Weft's icons, or else its own Lucide ops.
struct AppGlyph: View {
    var mark: WeftAppMark
    var tint: Color
    var size: CGFloat
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        Group {
            if let symbol = weftSymbol(mark.icon) {
                Image(systemName: symbol)
                    .resizable()
                    .scaledToFit()
                    .fontWeight(.medium)
                    .foregroundStyle(tint)
            } else {
                WDrawing(d: WDraw(vb: [0, 0, 24, 24], fill: false, ops: mark.iconOps, icon: true, size: nil, name: mark.icon), theme: WTheme(dark: scheme == .dark, tint: tint), fg: tint, files: [:])
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// An app's icon on a tile in its agent's colour, as the sheet's title and the search
/// have it.
struct AppTile: View {
    var mark: WeftAppMark
    var tint: Color
    var size: CGFloat
    var radius: CGFloat
    var glyph: CGFloat

    var body: some View {
        AppGlyph(mark: mark, tint: tint, size: glyph)
            .frame(width: size, height: size)
            .background(tint.opacity(0.16), in: RoundedRectangle(cornerRadius: radius, style: .continuous))
    }
}

/// The chip under the reply that saved an app: its icon in the agent's colour and its
/// name, which opens it. One removed since is quiet, and opens nothing.
struct AppChipView: View {
    @Environment(Session.self) private var session
    var chip: AppChip
    var tint: Color

    var body: some View {
        Button {
            session.showApp(chip.mark.id)
        } label: {
            HStack(spacing: 7) {
                AppGlyph(mark: chip.mark, tint: chip.gone ? P.ink3 : tint, size: 16)
                Text(chip.mark.name)
                    .font(Fonts.ui(15, .medium))
                    .foregroundStyle(chip.gone ? P.ink3 : P.ink)
                    .lineLimit(1)
            }
            .padding(.leading, 8)
            .padding(.trailing, 12)
            .frame(height: 32)
            .background(P.raised, in: RoundedRectangle(cornerRadius: Tokens.Radius.button, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.button, style: .continuous).stroke(P.line, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .disabled(chip.gone)
        .accessibilityLabel(chip.mark.name)
        .accessibilityHint(chip.gone ? "Removed" : "Opens the app")
    }
}

/// The app open on its own, in a sheet sized to it: its icon and name over it, the agent
/// that made it in the menu, and what's pressed in it sent by the app.
struct AppSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    /// How tall what's in it is, for the sheet to fit it.
    @State private var tall: CGFloat = 0
    @State private var full = false
    /// Counts the moments a filtered tree of the view's older self stopped showing.
    @State private var lapsed = 0

    /// The room the sheet's title bar and its edges take, over what's in it.
    private static let chrome: CGFloat = 76

    var body: some View {
        let model = session.model
        let apps = model.apps
        let agent = apps.open.flatMap { model.agent($0.agent) }
        let tint = P.thread(agent?.color ?? "")
        NavigationStack {
            ScrollView {
                Group {
                    if let view = apps.view {
                        // Its own tree, or the instance's for what was picked in it here.
                        let (drawn, picked, until) = model.appShown(view)
                        let _ = lapsed
                        WeftBlock(view: drawn, tint: tint, files: model.files, picked: picked, invalid: apps.open.flatMap { model.weft.invalid["app \($0.id)"] }) { session.appAct($0) }
                            .task(id: until) {
                                guard let until else { return }
                                try? await Task.sleep(for: .seconds(max(until.timeIntervalSinceNow, 0) + 0.02))
                                if !Task.isCancelled { lapsed += 1 }
                            }
                    } else if let why = apps.refused {
                        Text(why)
                            .font(Fonts.small)
                            .foregroundStyle(P.ink3)
                            .frame(maxWidth: .infinity, minHeight: 120)
                    } else {
                        ProgressView().frame(maxWidth: .infinity, minHeight: 120)
                    }
                }
                .padding(.horizontal, Tokens.PhoneSpace.gutter)
                .padding(.top, Tokens.Space.xs)
                .padding(.bottom, Tokens.Space.xl)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { tall = $0 }
            }
            .scrollBounceBehavior(.basedOnSize)
            .background(P.bg)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Menu {
                        Section(agent.map { "By \($0.name)" } ?? "") {
                            Button(full ? "Fit to the app" : "Full height", systemImage: full ? "arrow.down.right.and.arrow.up.left" : "arrow.up.left.and.arrow.down.right") {
                                full.toggle()
                            }
                        }
                    } label: {
                        Image(systemName: "ellipsis")
                    }
                    .accessibilityLabel("More")
                }
                ToolbarItem(placement: .principal) {
                    if let app = apps.open {
                        HStack(spacing: 8) {
                            AppTile(mark: app.mark, tint: tint, size: 24, radius: 6, glyph: 14)
                            Text(app.mark.name)
                                .font(Fonts.ui(17, .semibold))
                                .foregroundStyle(P.ink)
                                .lineLimit(1)
                        }
                        .accessibilityElement(children: .combine)
                    }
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
        .presentationDetents([fit, .large], selection: Binding(get: { full ? .large : fit }, set: { full = $0 == .large }))
        .presentationDragIndicator(.visible)
        .presentationBackground(P.bg)
    }

    /// The sheet as tall as the app, with its title bar.
    private var fit: PresentationDetent {
        .height(max(tall, 160) + Self.chrome)
    }
}

/// Settings › Apps: the person's apps, each with its tile, its name and the agent that
/// made it. A tap opens it in its sheet over Settings, and a swipe removes it once the
/// person says so.
struct AppsSettingsView: View {
    @Environment(Session.self) private var session
    /// The app a swipe asked to remove, while the confirmation asks.
    @State private var removing: SavedApp?

    var body: some View {
        let model = session.model
        let list = model.apps.list ?? []
        List {
            ForEach(list) { app in
                let agent = model.agent(app.agent)
                Button {
                    session.showApp(app.id, fromSettings: true)
                } label: {
                    HStack(spacing: Tokens.Space.m + 2) {
                        AppTile(mark: app.mark, tint: P.thread(agent?.color ?? ""), size: 32, radius: 8, glyph: 17)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(app.mark.name).font(Fonts.body).foregroundStyle(P.ink).lineLimit(1)
                            if let agent {
                                Text(agent.name).font(Fonts.caption).foregroundStyle(P.ink3).lineLimit(1)
                            }
                        }
                        Spacer(minLength: 0)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .swipeActions {
                    Button("Remove", role: .destructive) { removing = app }
                }
                .accessibilityLabel(agent.map { "\(app.mark.name), by \($0.name)" } ?? app.mark.name)
            }
        }
        .overlay {
            if model.apps.list?.isEmpty == true {
                Text("No apps yet").font(Fonts.body).foregroundStyle(P.ink3)
            }
        }
        .scrollContentBackground(.hidden)
        .background(P.side)
        .navigationTitle("Apps")
        .navigationBarTitleDisplayMode(.inline)
        .confirmationDialog(removing.map { "Remove \($0.mark.name)?" } ?? "", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), titleVisibility: .visible, presenting: removing) { app in
            Button("Remove \(app.mark.name)", role: .destructive) { session.send(model.removeApp(app.id)) }
        } message: { _ in
            Text("Where it's open, the view stays as it is.")
        }
        .sheet(isPresented: Binding(get: { model.apps.shown && model.apps.fromSettings }, set: { if !$0 { session.closeApp() } })) {
            AppSheet()
        }
        .onAppear { session.send(model.loadApps()) }
        // Settings closed or this page left with an app's sheet up: the app closes too,
        // as its sheet went with it.
        .onDisappear { if model.apps.fromSettings { session.closeApp() } }
        #if DEBUG
        // `-removeApp <id>` at launch asks to remove that app, as its swipe does, for its
        // screenshots (ios/README.md).
        .task {
            let args = ProcessInfo.processInfo.arguments
            guard let i = args.firstIndex(of: "-removeApp"), i + 1 < args.count else { return }
            try? await Task.sleep(for: .seconds(1))
            removing = model.apps.list?.first { $0.id == args[i + 1] }
        }
        #endif
    }
}

/// An app in the agents list's search: its tile, its name with what was typed in bold,
/// and the agent that made it. A tap opens it.
struct AppRow: View {
    @Environment(Session.self) private var session
    var app: SavedApp
    var query: String

    var body: some View {
        let agent = session.model.agent(app.agent)
        let tint = P.thread(agent?.color ?? "")
        Button {
            session.showApp(app.id)
        } label: {
            HStack(spacing: Tokens.Space.m + 2) {
                AppTile(mark: app.mark, tint: tint, size: 36, radius: 9, glyph: 19)
                VStack(alignment: .leading, spacing: 2) {
                    Text(bolded(app.mark.name, query))
                        .font(Fonts.ui(Tokens.PhoneSize.body, .medium))
                        .foregroundStyle(P.ink)
                        .lineLimit(1)
                    if let agent {
                        Text(agent.name)
                            .font(Fonts.small)
                            .foregroundStyle(P.ink3)
                            .lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(.vertical, 11)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(agent.map { "\(app.mark.name), by \($0.name)" } ?? app.mark.name)
    }

    /// `s` with the first place `q` is in it in bold.
    private func bolded(_ s: String, _ q: String) -> AttributedString {
        var out = AttributedString(s)
        let q = q.trimmingCharacters(in: .whitespaces)
        if !q.isEmpty, let r = out.range(of: q, options: [.caseInsensitive, .diacriticInsensitive]) {
            out[r].font = Fonts.ui(Tokens.PhoneSize.body, .bold)
        }
        return out
    }
}
