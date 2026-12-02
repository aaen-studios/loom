import SwiftUI

// Shop, Spools' middle tab (docs/weft-spec.md, "In the apps"): a search like Find's, a
// filter in the navigation bar, and the shop's packages two across, each tile its first
// example drawn small and live, its name and its author. A tile opens the package in a
// system sheet: its examples to page through, Install or Remove, what it can do, its
// details, its page on loom.rip and Report…. The model (Shop.swift) says what each shows
// and what to send.

/// Shop's tab: the search, the grid, and the states before and around it.
struct ShopGrid: View {
    @Environment(Session.self) private var session
    @State private var query = ""

    var body: some View {
        let model = session.model
        let shop = model.shop
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.l) {
                SpoolsSearch(prompt: "Search the shop", text: $query)
                if !shop.came {
                    ProgressView().frame(maxWidth: .infinity).padding(.top, Tokens.Space.xl)
                } else if shop.packages.isEmpty {
                    Text(shop.error ?? "Nothing found")
                        .font(Fonts.small)
                        .foregroundStyle(P.ink3)
                        .fixedSize(horizontal: false, vertical: true)
                } else {
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: Tokens.Space.m), count: 2), spacing: Tokens.Space.m) {
                        ForEach(shop.packages) { p in
                            ShopTile(package: p)
                                .onAppear {
                                    // More come as the grid scrolls to its end.
                                    if p.id == model.shop.packages.last?.id { session.send(model.shopMore()) }
                                }
                        }
                    }
                    if shop.paging {
                        ProgressView().frame(maxWidth: .infinity)
                    } else if let e = shop.error {
                        Text(e).font(Fonts.small).foregroundStyle(P.ink3).fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            .padding(.horizontal, Tokens.PhoneSpace.gutter)
            .padding(.top, Tokens.Space.xs)
            .padding(.bottom, Tokens.Space.xxl)
        }
        .scrollDismissesKeyboard(.interactively)
        .refreshable { session.send(model.shopSearch()) }
        .task(id: query) {
            let q = query.trimmingCharacters(in: .whitespaces)
            if model.shop.came && q == model.shop.query { return }
            // Once typing pauses; the first page at once.
            if model.shop.came {
                try? await Task.sleep(for: .milliseconds(350))
                guard !Task.isCancelled else { return }
            }
            session.send(model.shopSearch(q))
        }
        .onAppear {
            model.shop.showing = true
            query = model.shop.query
        }
        .onDisappear { model.shop.showing = false }
        .sheet(item: Binding(get: { model.shop.open }, set: { if $0 == nil { model.shopClose() } })) { _ in
            ShopPackageSheet()
        }
    }
}

/// Shop's filter, in the navigation bar: Popular or New, and the shop's categories.
struct ShopFilter: View {
    @Environment(Session.self) private var session

    var body: some View {
        let model = session.model
        Menu {
            Picker("Order", selection: Binding(get: { model.shop.newest }, set: { session.send(model.shopSort(newest: $0)) })) {
                Text("Popular").tag(false)
                Text("New").tag(true)
            }
            .pickerStyle(.inline)
            Picker("Category", selection: Binding(get: { model.shop.category }, set: { session.send(model.shopPick(category: $0)) })) {
                Text("All").tag(String?.none)
                ForEach(model.shop.categories, id: \.self) { c in
                    Text(c.capitalized).tag(String?.some(c))
                }
            }
            .pickerStyle(.inline)
        } label: {
            Label("Filter", systemImage: model.shop.category == nil && !model.shop.newest ? "line.3.horizontal.decrease" : "line.3.horizontal.decrease.circle.fill")
        }
    }
}

/// A package's verified author's mark.
struct ShopVerified: View {
    var size: CGFloat = 11

    var body: some View {
        Image(systemName: "checkmark.seal.fill")
            .font(.system(size: size, weight: .medium))
            .foregroundStyle(P.ink2)
            .accessibilityLabel("Verified")
    }
}

/// A package in the grid: its first example drawn small, its name, with the verified mark
/// for a verified author, and its author under it.
private struct ShopTile: View {
    @Environment(Session.self) private var session
    var package: ShopPackage

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
        Button {
            session.send(session.model.shopOpen(package.name))
        } label: {
            VStack(alignment: .leading, spacing: Tokens.Space.s) {
                Group {
                    if let v = package.preview?.view {
                        WeftMiniature(view: v, drawn: 340, height: 92)
                    } else {
                        Color.clear.frame(height: 92)
                    }
                }
                VStack(alignment: .leading, spacing: 1) {
                    HStack(spacing: 4) {
                        Text(package.short)
                            .font(Fonts.ui(Tokens.PhoneSize.small, .medium))
                            .foregroundStyle(P.ink)
                            .lineLimit(1)
                        if package.verified { ShopVerified() }
                    }
                    Text(package.author)
                        .font(Fonts.caption)
                        .foregroundStyle(P.ink3)
                        .lineLimit(1)
                }
            }
            .padding(Tokens.Space.m)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(P.bg, in: shape)
            .overlay(shape.strokeBorder(P.line, lineWidth: 1))
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(package.verified ? "\(package.short), by \(package.author), verified" : "\(package.short), by \(package.author)")
        .accessibilityAddTraits(.isButton)
    }
}

/// A view drawn small: laid out `drawn` points wide, as a chat would draw it, and scaled
/// down to the width it's given, `height` tall (or as tall as it comes out). One taller
/// than `height` is made a little smaller still, centred, before the rest is cut. It's
/// live, but its presses do nothing.
struct WeftMiniature: View {
    @Environment(Session.self) private var session
    var view: WeftView
    var drawn: CGFloat = 340
    var height: CGFloat?
    @State private var natural: CGFloat = 0
    @State private var width: CGFloat = 0

    /// Its scale: the width it's given over the width it's drawn at, and for one too tall,
    /// down to 70% of that to fit.
    private var k: CGFloat {
        guard width > 0 else { return 0 }
        let across = width / drawn
        guard let height, natural > 0, natural * across > height else { return across }
        return max(height / natural, across * 0.7)
    }

    var body: some View {
        let k = self.k
        Color.clear
            .frame(maxWidth: .infinity)
            .frame(height: height ?? natural * k)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
            .overlay(alignment: .topLeading) {
                WeftBlock(view: view, tint: P.ink2, files: session.model.files) { _ in }
                    .frame(width: drawn, alignment: .topLeading)
                    .fixedSize(horizontal: false, vertical: true)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { natural = $0 }
                    .scaleEffect(k, anchor: .topLeading)
                    .offset(x: max(width - drawn * k, 0) / 2)
            }
            .clipped()
            .allowsHitTesting(false)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(view.title)
    }
}

/// A package's sheet: its examples to page through, Install (or Installed with Remove),
/// who made it and its version, what it can do, its components, licence and installs,
/// its page on loom.rip, and Report….
struct ShopPackageSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.openURL) private var openURL
    @State private var page = 0
    @State private var reporting = false
    @State private var reason = ""

    var body: some View {
        let model = session.model
        let open = model.shop.open
        NavigationStack {
            Group {
                if let p = open, !p.bare {
                    list(p)
                } else if let e = model.shop.openError {
                    Text(e).font(Fonts.small).foregroundStyle(P.ink3).padding(Tokens.PhoneSpace.gutter)
                } else {
                    ProgressView()
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(P.side)
            .navigationTitle(open?.short ?? "")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Close", systemImage: "xmark") { model.shopClose() }
                        .labelStyle(.iconOnly)
                }
            }
        }
        .presentationDragIndicator(.visible)
        .alert("Report \(open?.short ?? "")", isPresented: $reporting) {
            TextField("What's wrong with it", text: $reason)
            Button("Cancel", role: .cancel) { reason = "" }
            Button("Report") {
                if let p = open { session.send(model.shopReport(p.name, version: p.version, reason: reason)) }
                reason = ""
            }
        }
    }

    private func list(_ p: ShopPackage) -> some View {
        let model = session.model
        let pages = p.pages
        return List {
            Section {
                ShopPager(examples: pages, page: $page)
                    .listRowInsets(EdgeInsets(top: Tokens.Space.m, leading: Tokens.Space.m, bottom: Tokens.Space.m, trailing: Tokens.Space.m))
            } footer: {
                if !pages.isEmpty {
                    VStack(spacing: Tokens.Space.xs) {
                        if pages.count > 1 { ShopDots(count: pages.count, page: page) }
                        Text(pages[min(page, pages.count - 1)].name)
                            .font(Fonts.caption)
                            .foregroundStyle(P.ink3)
                    }
                    .frame(maxWidth: .infinity)
                }
            }
            Section {
                install(p)
                    .listRowInsets(EdgeInsets())
                    .listRowBackground(Color.clear)
            } footer: {
                VStack(spacing: Tokens.Space.xs) {
                    byLine(p)
                    if let said = model.shop.said[p.name] {
                        Text(said).foregroundStyle(P.bad)
                    }
                }
                .font(Fonts.caption)
                .foregroundStyle(P.ink3)
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity)
            }
            if !p.canDo.isEmpty {
                Section("Can do") {
                    ForEach(p.canDo, id: \.self) { line in
                        Label(line, systemImage: shopCanDoIcon(line))
                            .font(Fonts.body)
                            .foregroundStyle(P.ink)
                    }
                }
            }
            Section {
                LabeledContent("Components", value: "\(p.components.count)")
                LabeledContent("Licence", value: p.license.isEmpty ? "—" : p.license)
                LabeledContent("Installs", value: shopCount(p.installs))
            }
            .font(Fonts.body)
            Section {
                if let url = p.page {
                    Button {
                        openURL(url)
                    } label: {
                        Label("On loom.rip", systemImage: "arrow.up.right.square")
                    }
                }
                Button {
                    reporting = true
                } label: {
                    Label(model.shop.reported.contains(p.name) ? "Reported" : "Report…", systemImage: "flag")
                }
                .disabled(model.shop.reported.contains(p.name))
            }
            .font(Fonts.body)
        }
        .scrollContentBackground(.hidden)
        .onChange(of: p.name) { page = 0 }
    }

    /// "acme · 1.2.0 · For every agent of yours", with the mark of a verified author.
    private func byLine(_ p: ShopPackage) -> Text {
        var t = Text(p.author)
        if p.verified { t = t + Text(" \(Image(systemName: "checkmark.seal.fill"))") }
        let rest = [p.version, "For every agent of yours"].filter { !$0.isEmpty }.joined(separator: " · ")
        return t + Text(" · \(rest)")
    }

    /// Install across the sheet, or once it's installed, Installed with Remove.
    @ViewBuilder
    private func install(_ p: ShopPackage) -> some View {
        let model = session.model
        let going = model.shop.going.contains(p.name)
        if p.installed.isEmpty {
            Button {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                session.send(model.shopInstall(p.name))
            } label: {
                Text(going ? "Installing…" : "Install")
                    .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                    .foregroundStyle(P.buttonInk)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .buttonBorderShape(.capsule)
            .controlSize(.large)
            .tint(P.button)
            .disabled(going)
        } else {
            HStack(spacing: Tokens.Space.s) {
                Label("Installed", systemImage: "checkmark")
                    .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                    .foregroundStyle(P.ink2)
                    .frame(maxWidth: .infinity, minHeight: 50)
                    .overlay(Capsule().strokeBorder(P.lineStrong, lineWidth: 1))
                Button(role: .destructive) {
                    session.send(model.shopRemove(p.name))
                } label: {
                    Text(going ? "Removing…" : "Remove")
                        .font(Fonts.ui(Tokens.PhoneSize.body, .medium))
                        .padding(.horizontal, Tokens.Space.s)
                }
                .buttonStyle(.bordered)
                .buttonBorderShape(.capsule)
                .controlSize(.large)
                .disabled(going)
            }
        }
    }
}

/// A package's examples, a page each, each drawn as a chat would draw it.
private struct ShopPager: View {
    var examples: [ShopExample]
    @Binding var page: Int
    @State private var heights: [Int: CGFloat] = [:]

    var body: some View {
        if examples.isEmpty {
            Text("No examples").font(Fonts.small).foregroundStyle(P.ink3)
        } else {
            TabView(selection: $page) {
                ForEach(Array(examples.enumerated()), id: \.offset) { i, e in
                    Group {
                        if let v = e.view {
                            ShopExampleView(view: v)
                        } else {
                            Text("This example couldn't be drawn").font(Fonts.small).foregroundStyle(P.ink3)
                        }
                    }
                    .fixedSize(horizontal: false, vertical: true)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { heights[i] = $0 }
                    .frame(maxHeight: .infinity, alignment: .top)
                    .tag(i)
                }
            }
            .tabViewStyle(.page(indexDisplayMode: .never))
            .frame(height: max(heights.values.max() ?? 0, 120))
        }
    }
}

/// One example on a package's sheet: the view, drawn whole.
private struct ShopExampleView: View {
    @Environment(Session.self) private var session
    var view: WeftView

    var body: some View {
        WeftBlock(view: view, tint: P.ink2, files: session.model.files) { _ in }
    }
}

/// Which example shows, as dots.
private struct ShopDots: View {
    var count: Int
    var page: Int

    var body: some View {
        HStack(spacing: 6) {
            ForEach(0..<count, id: \.self) { i in
                Circle()
                    .fill(i == page ? P.ink2 : P.ink3.opacity(0.4))
                    .frame(width: 6, height: 6)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Example \(page + 1) of \(count)")
    }
}
