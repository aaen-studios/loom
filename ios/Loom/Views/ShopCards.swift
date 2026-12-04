import SwiftUI

// The shop's cards in a chat (protocol.md, "The component shop"; Shop.swift): the package
// an agent's install_component asks the person to install, tied to loom's knot as a
// spool's card is, and the package its publish_component made, as it will be in the shop,
// with Edit…, which opens it in a form, and Publish; and, while this loom isn't linked to
// the shop, the card that links it instead. The instance moves each along in place.

/// A package's mark: the letters of its name on a tile in ink.
struct ShopMark: View {
    var name: String
    var size: CGFloat = Tokens.Control.iconLarge

    var body: some View {
        RoundedRectangle(cornerRadius: size >= Tokens.Control.iconLarge ? Tokens.Radius.card : Tokens.Radius.row, style: .continuous)
            .fill(P.button)
            .frame(width: size, height: size)
            .overlay {
                Text(shopLetters(name))
                    .font(Fonts.ui((size * 0.36).rounded(), .semibold))
                    .foregroundStyle(P.buttonInk)
            }
            .accessibilityHidden(true)
    }
}

/// What a package can do, a line each with its icon.
struct ShopCanDo: View {
    var lines: [String]

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.xs + 2) {
            ForEach(lines, id: \.self) { line in
                HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
                    Image(systemName: shopCanDoIcon(line))
                        .font(.system(size: 11, weight: .medium))
                        .frame(width: 16)
                    Text(line).fixedSize(horizontal: false, vertical: true)
                }
                .font(Fonts.small)
                .foregroundStyle(P.ink2)
            }
        }
    }
}

/// A view in a box of its own on a card, drawn small.
private struct ShopCardPreview: View {
    var view: WeftView
    var drawn: CGFloat = 360

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous)
        WeftMiniature(view: view, drawn: drawn)
            .padding(Tokens.Space.m)
            .background(P.bg, in: shape)
            .overlay(shape.strokeBorder(P.line, lineWidth: 1))
    }
}

/// The card install_component leaves for a package that does more than draw: loom's knot
/// tied to the package's mark by a thread, slack and dashed until it's installed; its name,
/// author, version and components; its first example; what it can do; and Not now and
/// Install, then how the install went.
struct ShopInstallCardView: View {
    @Environment(Session.self) private var session
    var card: Card

    var body: some View {
        if let s = card.shopInstall {
            let shape = RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
            let installed = card.state == "installed"
            VStack(alignment: .leading, spacing: Tokens.Space.m) {
                HStack(spacing: Tokens.Space.xs) {
                    shape
                        .fill(P.bg)
                        .overlay(shape.strokeBorder(P.lineStrong, lineWidth: 1))
                        .overlay(Knot().frame(width: 20, height: 20))
                        .frame(width: Tokens.Control.iconLarge, height: Tokens.Control.iconLarge)
                    SpanView(taut: installed, tint: installed ? P.ink : P.ink3, dashed: true)
                    ShopMark(name: s.name)
                }
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: 4) {
                        Text(s.short).font(Fonts.ui(Tokens.PhoneSize.body, .semibold)).foregroundStyle(P.ink).lineLimit(1)
                        if s.verified { ShopVerified() }
                    }
                    Text(s.line).font(Fonts.caption).foregroundStyle(P.ink3).lineLimit(2)
                }
                if let v = s.preview { ShopCardPreview(view: v, drawn: 520) }
                if !s.canDo.isEmpty { ShopCanDo(lines: s.canDo) }
                foot(s)
                if !card.error.isEmpty {
                    Text(card.error).font(Fonts.caption).foregroundStyle(P.bad).fixedSize(horizontal: false, vertical: true)
                }
            }
            .padding(Tokens.Space.l)
            .frame(maxWidth: 420, alignment: .leading)
            .background(shape.fill(P.cardFill))
            .overlay(shape.strokeBorder(P.line, lineWidth: 1))
            .accessibilityElement(children: .contain)
        }
    }

    @ViewBuilder
    private func foot(_ s: ShopInstallCard) -> some View {
        switch card.state {
        case "asking":
            HStack(spacing: Tokens.Space.s) {
                Text("For every agent of yours").font(Fonts.small).foregroundStyle(P.ink3).lineLimit(2)
                Spacer(minLength: 0)
                Button("Not now") { answer(false) }.buttonStyle(CardButtonStyle())
                Button("Install") { answer(true) }.buttonStyle(CardButtonStyle(primary: true))
            }
            .disabled(card.sending)
            .frame(minHeight: Tokens.Control.buttonSmall)
        case "installing":
            words("Installing…")
        case "installed":
            ServerConnected(line: s.installedLine)
        case "failed":
            Text(card.said.isEmpty ? "It didn't install" : "It didn't install: \(card.said)")
                .font(Fonts.small)
                .foregroundStyle(P.bad)
                .fixedSize(horizontal: false, vertical: true)
        case "declined":
            words("Not installed")
        default:
            EmptyView()
        }
    }

    private func words(_ text: String) -> some View {
        Text(text).font(Fonts.small).foregroundStyle(P.ink3)
    }

    private func answer(_ install: Bool) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        session.send(session.model.shopInstallAnswer(message: card.message, card: card.id, install: install))
    }
}

/// The card publish_component leaves: the package as it will be in the shop, its mark,
/// "Publish NAME to the shop?", its name, version and licence, its description, its first
/// two examples side by side, its components as chips and what it can do; then Edit… and
/// Publish, and how publishing went.
struct ShopPublishCardView: View {
    @Environment(Session.self) private var session
    var card: Card
    #if DEBUG
    /// `-shopEdit` at launch opens Edit… on the first publish card shown, once.
    @MainActor static var launchEdit = ProcessInfo.processInfo.arguments.contains("-shopEdit")
    #endif

    var body: some View {
        if let s = card.shopPublish {
            let model = session.model
            CardFrame("Publish \(s.short) to the shop?", sub: s.line, lead: AnyView(ShopMark(name: s.name)), subWords: true) {
                if !s.description.isEmpty {
                    Text(s.description).font(Fonts.small).foregroundStyle(P.ink2).fixedSize(horizontal: false, vertical: true)
                }
                let shown = s.previews.compactMap(\.view)
                if !shown.isEmpty {
                    HStack(alignment: .top, spacing: Tokens.Space.s) {
                        ForEach(Array(shown.prefix(2).enumerated()), id: \.offset) { _, v in
                            ShopCardPreview(view: v, drawn: shown.count > 1 ? 380 : 520)
                        }
                    }
                }
                HStack(alignment: .top, spacing: Tokens.Space.s) {
                    Flow(spacing: 5) {
                        ForEach(s.components, id: \.self) { CardChip(value: $0) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    if s.onlyDraws {
                        Label("Only draws", systemImage: "paintbrush")
                            .font(Fonts.caption)
                            .foregroundStyle(P.ink2)
                            .labelStyle(ShopSmallLabel())
                    }
                }
                if !s.onlyDraws && !s.canDo.isEmpty { ShopCanDo(lines: s.canDo) }
                foot
                if !card.error.isEmpty {
                    Text(card.error).font(Fonts.caption).foregroundStyle(P.bad).fixedSize(horizontal: false, vertical: true)
                }
            }
            .frame(maxWidth: 420, alignment: .leading)
            .sheet(isPresented: Binding(get: { model.shop.edit?.card == card.id }, set: { if !$0 { model.shopEditClose() } })) {
                ShopEditForm(card: s)
            }
            #if DEBUG
            .onAppear {
                if Self.launchEdit && card.state == "asking" {
                    Self.launchEdit = false
                    edit()
                }
            }
            #endif
        }
    }

    @ViewBuilder
    private var foot: some View {
        switch card.state {
        case "asking":
            HStack(spacing: Tokens.Space.s) {
                Text("Public on loom.rip once it's checked").font(Fonts.small).foregroundStyle(P.ink3).lineLimit(2)
                Spacer(minLength: 0)
                Button("Edit…") { edit() }.buttonStyle(CardButtonStyle())
                Button("Publish") {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    session.send(session.model.shopPublishAnswer(message: card.message, card: card.id, publish: true))
                }
                .buttonStyle(CardButtonStyle(primary: true))
            }
            .disabled(card.sending)
            .frame(minHeight: Tokens.Control.buttonSmall)
        case "publishing":
            words("Publishing…")
        case "published":
            ServerConnected(line: "Published")
        case "review":
            words(card.said.isEmpty ? "Waiting for the shop's review" : card.said)
        case "failed":
            Text(card.said.isEmpty ? "It wasn't published" : "It wasn't published: \(card.said)")
                .font(Fonts.small)
                .foregroundStyle(P.bad)
                .fixedSize(horizontal: false, vertical: true)
        case "declined":
            words("Not published")
        default:
            EmptyView()
        }
    }

    private func words(_ text: String) -> some View {
        Text(text).font(Fonts.small).foregroundStyle(P.ink3).fixedSize(horizontal: false, vertical: true)
    }

    private func edit() {
        for f in session.model.shopEditOpen(message: card.message, card: card.id) { session.send(f) }
    }
}

/// A label's icon and words close together, for a card's quiet asides.
private struct ShopSmallLabel: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 4) {
            configuration.icon.font(.system(size: 10, weight: .medium))
            configuration.title
        }
    }
}

/// Edit… on a publish card: the package in a form, its name, version, licence and
/// description, the shop's categories and the person's saved components to tick, and
/// Publish, which answers the card with the changes. What the instance refuses shows
/// under them, and the card still asks.
struct ShopEditForm: View {
    @Environment(Session.self) private var session
    var card: ShopPublishCard
    @State private var name = ""
    @State private var version = ""
    @State private var license = ""
    @State private var description = ""
    @State private var categories: [String] = []
    @State private var components: [String] = []
    @State private var filled = false

    var body: some View {
        let model = session.model
        let edit = model.shop.edit
        NavigationStack {
            Form {
                Section {
                    LabeledContent("Name") {
                        HStack(spacing: 0) {
                            if !card.author.isEmpty { Text("\(card.author)/").foregroundStyle(P.ink3) }
                            TextField("name", text: $name)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .fixedSize()
                        }
                    }
                    LabeledContent("Version") {
                        TextField("1.0.0", text: $version)
                            .multilineTextAlignment(.trailing)
                            .keyboardType(.numbersAndPunctuation)
                            .autocorrectionDisabled()
                    }
                    LabeledContent("Licence") {
                        TextField("MIT", text: $license)
                            .multilineTextAlignment(.trailing)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                    }
                }
                Section("Description") {
                    TextField("What it is", text: $description, axis: .vertical)
                        .lineLimit(2...6)
                }
                Section("Categories") {
                    ForEach(categoryChoices(model), id: \.self) { c in
                        tick(c.capitalized, on: categories.contains(c)) { flip(&categories, c) }
                    }
                }
                Section("Components") {
                    ForEach(componentChoices(model), id: \.self) { c in
                        tick(c, on: components.contains(c), mono: true) { flip(&components, c) }
                    }
                }
                if let e = edit?.error {
                    Section {
                        Text(e).foregroundStyle(P.bad)
                    }
                }
            }
            .font(Fonts.body)
            .navigationTitle("Publish")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { model.shopEditClose() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    if edit?.sending == true {
                        ProgressView()
                    } else {
                        Button("Publish") { publish() }.fontWeight(.semibold)
                    }
                }
            }
            .onAppear(perform: fill)
        }
        .interactiveDismissDisabled(edit?.sending == true)
    }

    /// The shop's categories, as its search gives them, with any the card has that it
    /// doesn't list; the card's own until the search answers.
    private func categoryChoices(_ model: Model) -> [String] {
        let shop = model.shop.categories
        return shop + card.categories.filter { !shop.contains($0) }
    }

    /// The person's saved components once `shop.components` answers, with the card's;
    /// the card's own until then.
    private func componentChoices(_ model: Model) -> [String] {
        let saved = (model.shop.saved ?? []).map(\.name)
        return card.components + saved.filter { !card.components.contains($0) }
    }

    private func tick(_ label: String, on: Bool, mono: Bool = false, _ flip: @escaping () -> Void) -> some View {
        Button(action: flip) {
            HStack {
                Text(label)
                    .font(mono ? Fonts.mono(Tokens.PhoneSize.body - 1, relativeTo: .body) : Fonts.body)
                    .foregroundStyle(P.ink)
                Spacer()
                if on {
                    Image(systemName: "checkmark").font(.system(size: 14, weight: .semibold)).foregroundStyle(P.ink)
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func flip(_ list: inout [String], _ item: String) {
        if let i = list.firstIndex(of: item) { list.remove(at: i) } else { list.append(item) }
    }

    private func fill() {
        guard !filled else { return }
        filled = true
        name = card.short
        version = card.version
        license = card.license
        description = card.description
        categories = card.categories
        components = card.components
    }

    /// Publish: the card's answer with what's here. Its examples go as the card had them
    /// while its components are the card's; with others, the instance makes one for each.
    private func publish() {
        let same = Set(components) == Set(card.components)
        let package = shopEdited(name: name, version: version, license: license, description: description, categories: categories, components: components, examples: same ? card.examples : [])
        session.send(session.model.shopEditPublish(package))
    }
}

/// The card publish_component leaves while this loom isn't linked to the shop: the shop's
/// mark, "Link this loom to the shop", one line saying how the link stands (red when
/// something's in the way, with the code in mono while it waits), and its buttons: Check
/// again and Open loom.rip, Try again, or Get a new code. Open loom.rip opens the shop's
/// page for the code in the browser.
struct ShopLinkCardView: View {
    @Environment(Session.self) private var session
    var card: Card

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
        let failed = shopLinkFailed(card.state)
        let buttons = shopLinkButtons(card.state)
        VStack(alignment: .leading, spacing: Tokens.Space.m) {
            HStack(spacing: Tokens.Space.m) {
                RoundedRectangle(cornerRadius: Tokens.Radius.row, style: .continuous)
                    .fill(P.active)
                    .frame(width: 28, height: 28)
                    .overlay {
                        Image(systemName: "storefront")
                            .font(.system(size: 13, weight: .medium))
                            .foregroundStyle(P.ink2)
                    }
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(card.title)
                        .font(Fonts.ui(Tokens.PhoneSize.body, .medium))
                        .foregroundStyle(P.ink)
                        .lineLimit(1)
                    HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
                        Text(card.said)
                            .font(Fonts.small)
                            .foregroundStyle(failed ? P.bad : (card.state == "linked" ? P.ink2 : P.ink3))
                            .fixedSize(horizontal: false, vertical: true)
                        if !card.linkCode.isEmpty {
                            Text(card.linkCode)
                                .font(Fonts.mono(Tokens.PhoneSize.small - 1))
                                .foregroundStyle(P.ink)
                                .textSelection(.enabled)
                        }
                    }
                }
            }
            if !buttons.isEmpty {
                HStack(spacing: Tokens.Space.s) {
                    Spacer(minLength: 0)
                    ForEach(buttons, id: \.answer) { b in
                        Button(b.label) { answer(b.answer) }
                            .buttonStyle(CardButtonStyle(primary: b.primary))
                    }
                }
                .disabled(card.sending)
                .frame(minHeight: Tokens.Control.buttonSmall)
            }
            if !card.error.isEmpty {
                Text(card.error).font(Fonts.caption).foregroundStyle(P.bad).fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(Tokens.Space.l)
        .frame(maxWidth: 420, alignment: .leading)
        .background(shape.fill(P.cardFill))
        .overlay(shape.strokeBorder(P.line, lineWidth: 1))
        .accessibilityElement(children: .contain)
    }

    private func answer(_ what: String) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        session.send(session.model.shopLinkAnswer(message: card.message, card: card.id, answer: what))
    }
}
