import LocalAuthentication
import SwiftUI
import UIKit

// Settings › Secrets (PLAN.md, "Secrets"), as desktop/src/vault_ui.rs draws it, on the
// phone: the kinds as pills over the list, each secret opening on its own page with the
// same rows; Show asks Face ID or Touch ID first. And the two cards secrets put in the
// chat: an agent asking for a new one, and a secret's first use in a place.

/// The person's secrets, sealed on the instance, of which only the names and what's kept
/// beside them come here: the kinds as pills, then each secret with its kind's icon, its
/// name and its line, and New secret.
struct SecretsView: View {
    @Environment(Session.self) private var session
    @State private var pill = 0
    @State private var adding = false
    /// A secret's page, open at launch with `-secret NAME`, for its screenshot.
    @State private var open: String?

    var body: some View {
        let model = session.model
        let shown = secretsOfPill(model.secrets, pill)
        List {
            Section {
                ForEach(shown) { s in
                    NavigationLink(value: s.name) {
                        HStack(spacing: Tokens.Space.m) {
                            SecretKindIcon(kind: s.kind)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(s.name).font(Fonts.body).foregroundStyle(P.ink).lineLimit(1)
                                Text(s.line(now: nowMs())).font(Fonts.caption).foregroundStyle(P.ink3).lineLimit(1)
                            }
                        }
                    }
                }
            } header: {
                pills.textCase(nil).padding(.bottom, Tokens.Space.xs)
            }
        }
        .scrollContentBackground(.hidden)
        .background(P.side)
        .navigationTitle("Secrets")
        .navigationBarTitleDisplayMode(.inline)
        .navigationDestination(for: String.self) { name in SecretPage(name: name) }
        .navigationDestination(isPresented: Binding(get: { open != nil }, set: { if !$0 { open = nil } })) {
            if let open { SecretPage(name: open) }
        }
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    adding = true
                } label: {
                    Image(systemName: "plus")
                }
                .accessibilityLabel("New secret")
            }
        }
        .sheet(isPresented: $adding) { NewSecretView() }
        .onAppear {
            model.loadSecrets()
            session.flush()
            let args = ProcessInfo.processInfo.arguments
            if let i = args.firstIndex(of: "-secret"), i + 1 < args.count, open == nil {
                let name = args[i + 1]
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { open = name }
            }
        }
        .onDisappear { model.hideSecrets() }
    }

    /// All, Passwords, Keys, Cards and Notes, the one picked filled.
    private var pills: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: Tokens.Space.xs + 2) {
                ForEach(Array(secretPills.enumerated()), id: \.offset) { k, p in
                    Button {
                        pill = k
                    } label: {
                        Text(p.words)
                            .font(Fonts.small)
                            .foregroundStyle(pill == k ? P.buttonInk : P.ink2)
                            .padding(.horizontal, Tokens.Space.m)
                            .frame(height: Tokens.Control.chip)
                            .background(Capsule().fill(pill == k ? P.button : Color.clear))
                            .overlay(Capsule().strokeBorder(pill == k ? Color.clear : P.line, lineWidth: 1))
                            .contentShape(Capsule())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(pill == k ? .isSelected : [])
                }
            }
        }
        .scrollClipDisabled()
    }
}

/// A kind's icon in a small square, as the desktop's list has it.
struct SecretKindIcon: View {
    var kind: String

    var body: some View {
        RoundedRectangle(cornerRadius: Tokens.Radius.row, style: .continuous)
            .fill(P.bg)
            .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.row, style: .continuous).strokeBorder(P.line, lineWidth: 1))
            .frame(width: 30, height: 30)
            .overlay(Image(systemName: secretKindSymbol(kind)).font(.system(size: 13, weight: .medium)).foregroundStyle(P.ink))
            .accessibilityHidden(true)
    }
}

/// The system's symbol for a kind: a globe for a password, a card, a note, or a key.
func secretKindSymbol(_ kind: String) -> String {
    switch kind {
    case "password": return "globe"
    case "card": return "creditcard"
    case "note": return "doc.text"
    default: return "key"
    }
}

/// What the phone's own check said: it's the person, it isn't, or why it couldn't ask.
enum ItsYou: Equatable {
    case yes
    case no
    case cannot(String)
}

/// Asks Face ID or Touch ID, or the phone's passcode, that it's the person, saying `why`.
@MainActor
func confirmItsYou(_ why: String) async -> ItsYou {
    let context = LAContext()
    var error: NSError?
    guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &error) else {
        return .cannot("Set up Face ID, Touch ID or a passcode on this phone first")
    }
    do {
        return try await context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: why) ? .yes : .no
    } catch {
        return .no
    }
}

/// One secret's page: its Name, Kind, Username, Value (hidden, with Show), Sites, Note,
/// the agents that may use it, each where with Take off, and Delete. Each field is
/// changed where it is.
struct SecretPage: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    var name: String
    @State private var newName = ""
    @State private var username = ""
    @State private var note = ""
    @State private var value = ""
    @State private var site = ""
    @State private var confirmDelete = false
    /// The name the page is on now, once it's renamed here.
    @State private var current: String?

    var body: some View {
        let model = session.model
        let at = current ?? name
        if let s = model.secrets.first(where: { $0.name == at }) {
            List {
                Section {
                    field("Name") {
                        TextField("Name", text: $newName)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .onSubmit {
                                if let f = model.renameSecret(s.name, newName) {
                                    current = newName.trimmingCharacters(in: .whitespaces)
                                    session.send(f)
                                } else {
                                    newName = s.name
                                }
                            }
                    }
                    field("Kind") {
                        Menu {
                            ForEach(secretKinds, id: \.kind) { k in
                                Button(k.words) {
                                    if let f = model.changeSecret(s.name, "kind", k.kind) { session.send(f) }
                                }
                            }
                        } label: {
                            HStack(spacing: Tokens.Space.xs) {
                                Text(secretKindWords(s.kind)).foregroundStyle(P.ink)
                                Image(systemName: "chevron.up.chevron.down").font(.system(size: 11, weight: .medium)).foregroundStyle(P.ink3)
                            }
                        }
                        .buttonStyle(.borderless)
                        Spacer(minLength: 0)
                    }
                    if s.kind == "password" || !s.username.isEmpty {
                        field("Username") {
                            TextField("Username", text: $username)
                                .textContentType(.username)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .onSubmit { send(model.changeSecret(s.name, "username", username)) }
                        }
                    }
                    valueRow(s)
                    field("Note") {
                        TextField("Add a note", text: $note, axis: .vertical)
                            .onSubmit { send(model.changeSecret(s.name, "note", note)) }
                    }
                }
                .font(Fonts.body)
                if s.kind == "password" || !s.sites.isEmpty {
                    Section("Sites") {
                        ForEach(s.sites, id: \.self) { site in
                            Text(secretSiteWords(site)).font(Fonts.body).foregroundStyle(P.ink).lineLimit(1)
                                .swipeActions {
                                    Button("Take off", role: .destructive) { send(model.removeSecretSite(s.name, site)) }
                                }
                        }
                        TextField("example.com", text: $site)
                            .font(Fonts.body)
                            .keyboardType(.URL)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .onSubmit {
                                send(model.addSecretSite(s.name, site))
                                site = ""
                            }
                    }
                }
                Section("Agents may use it") {
                    if s.uses.isEmpty {
                        Text("Nowhere yet. An agent asks you the first time.").font(Fonts.small).foregroundStyle(P.ink3)
                    }
                    ForEach(Array(s.uses.enumerated()), id: \.offset) { k, u in
                        SecretUseRow(use: u, agent: model.agent(u.agent)) {
                            send(model.takeSecretUseOff(s.name, k))
                        }
                    }
                }
                Section {
                    Button("Delete", role: .destructive) { confirmDelete = true }
                        .font(Fonts.body)
                }
            }
            .scrollContentBackground(.hidden)
            .background(P.side)
            .navigationTitle(s.name)
            .navigationBarTitleDisplayMode(.inline)
            .onAppear {
                newName = s.name
                username = s.username
                note = s.note
            }
            .confirmationDialog("Delete \(s.name)?", isPresented: $confirmDelete, titleVisibility: .visible) {
                Button("Delete", role: .destructive) {
                    session.send(model.deleteSecret(s.name))
                    dismiss()
                }
            } message: {
                Text("Agents that use it can't any more.")
            }
        } else {
            Color.clear.background(P.side)
        }
    }

    /// A field's label, and the field beside it.
    private func field<Content: View>(_ label: String, @ViewBuilder content: () -> Content) -> some View {
        HStack(spacing: Tokens.Space.m) {
            Text(label).foregroundStyle(P.ink2).frame(width: 84, alignment: .leading)
            content()
        }
        // The line under the row starts at the label, whatever comes after it.
        .alignmentGuide(.listRowSeparatorLeading) { d in d[.leading] }
    }

    /// The value: dots, with Show, which asks Face ID first; shown, in mono, changed
    /// where it is, with Copy and Hide.
    @ViewBuilder private func valueRow(_ s: SecretItem) -> some View {
        let model = session.model
        let shown = model.vault.shown[s.name]
        field("Value") {
            if shown != nil {
                TextField("Value", text: $value)
                    .font(Fonts.mono(Tokens.PhoneSize.body))
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .onSubmit { send(model.changeSecret(s.name, "value", value)) }
                Button {
                    UIPasteboard.general.string = shown
                } label: {
                    Image(systemName: "doc.on.doc")
                }
                .buttonStyle(.borderless)
                .accessibilityLabel("Copy")
                Button("Hide") { model.vault.shown[s.name] = nil }
                    .buttonStyle(.borderless)
                    .font(Fonts.small)
            } else {
                Text(s.set ? "••••••••••••" : "No value yet").foregroundStyle(s.set ? P.ink2 : P.ink3)
                Spacer(minLength: 0)
                Button {
                    show(s.name)
                } label: {
                    HStack(spacing: 5) {
                        Image(systemName: "lock").font(.system(size: 11, weight: .medium)).foregroundStyle(P.ink2)
                        Text(model.vault.checking == s.name ? "Checking…" : "Show")
                    }
                }
                .buttonStyle(CardButtonStyle())
                .disabled(!s.set || model.vault.checking == s.name)
            }
        }
        .onChange(of: shown) { _, v in value = v ?? "" }
    }

    /// Show: Face ID first, and only then the instance gives the value.
    private func show(_ name: String) {
        let model = session.model
        model.vault.checking = name
        Task { @MainActor in
            switch await confirmItsYou("Show \(name)") {
            case .yes:
                session.send(model.revealSecret(name))
            case .no:
                model.vault.checking = nil
            case .cannot(let why):
                model.vault.checking = nil
                model.notice = why
            }
        }
    }

    private func send(_ f: JSON?) {
        if let f { session.send(f) }
    }
}

/// One place an agent may use a secret, as Spools' Agents list draws an agent: its
/// thread and name, where under the name, and Take off.
struct SecretUseRow: View {
    var use: SecretUse
    var agent: Agent?
    var takeOff: () -> Void

    var body: some View {
        HStack(spacing: Tokens.Space.m) {
            ThreadView(mood: .idle, color: agent.map { P.thread($0.color) } ?? P.ink3)
                .frame(width: 22, height: 10)
            VStack(alignment: .leading, spacing: 1) {
                Text(use.agent.isEmpty ? "Every agent" : agent?.name ?? use.agentName)
                    .font(Fonts.body).foregroundStyle(P.ink).lineLimit(1)
                Text(use.words).font(Fonts.caption).foregroundStyle(P.ink3).lineLimit(2)
            }
            Spacer(minLength: 0)
            Button("Take off", action: takeOff)
                .buttonStyle(CardButtonStyle())
        }
    }
}

/// New secret: its name, kind, value, and for a password its username and site.
struct NewSecretView: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var kind = "key"
    @State private var value = ""
    @State private var username = ""
    @State private var site = ""
    @State private var note = ""

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("FIKEN_TOKEN", text: $name)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    Picker("Kind", selection: $kind) {
                        ForEach(secretKinds, id: \.kind) { Text($0.words).tag($0.kind) }
                    }
                    .tint(P.ink)
                    SecureField("Value", text: $value)
                    if kind == "password" {
                        TextField("Username", text: $username)
                            .textContentType(.username)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                        TextField("example.com", text: $site)
                            .keyboardType(.URL)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                    }
                    TextField("Note", text: $note, axis: .vertical)
                }
                .font(Fonts.body)
            }
            .scrollContentBackground(.hidden)
            .background(P.side)
            .navigationTitle("New secret")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") {
                        let sites = site.trimmingCharacters(in: .whitespaces).isEmpty ? [] : [site.trimmingCharacters(in: .whitespaces).lowercased()]
                        if let f = session.model.newSecret(name: name, kind: kind, value: value, username: username, sites: sites, note: note) {
                            session.send(f)
                            dismiss()
                        }
                    }
                    .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty || value.isEmpty)
                }
            }
        }
    }
}

// MARK: - In the chat

/// An agent asking for a new secret (`ask_secret`'s `secret_new`), as the desktop's
/// `ask_card`: a key, what it asks for, the agent and why; Name and Kind, the Value
/// masked with an eye, and where the agent may use it, each place it offered and Ask
/// each time; Save and Not now. Answered, it's one quiet line.
struct SecretNewCard: View {
    @Environment(Session.self) private var session
    var card: Card
    var tint: Color
    var agent: String
    @State private var name: String?
    @State private var kind: String?
    @State private var value = ""
    @State private var seen = false
    /// The place picked: the first the card offers, until the person picks; -1 for Ask
    /// each time.
    @State private var place: Int?

    var body: some View {
        let ask = card.ask ?? SecretAsk(.null)
        let who = agent.isEmpty ? "The agent" : agent
        switch card.state {
        case "saved":
            CardDone(icon: "checkmark", how: "Saved", what: ask.saved.isEmpty ? card.title : ask.saved)
        case "declined":
            CardDone(icon: "xmark", how: "Not now", what: card.title)
        case "closed":
            CardDone(icon: "xmark", how: "Not answered", what: card.title)
        default:
            CardFrame(card.title, sub: ask.why.isEmpty ? who : "\(who) · \(ask.why)", lead: AnyView(CardIcon(icon: "key", tint: tint)), tint: tint, waits: true, subWords: true) {
                VStack(alignment: .leading, spacing: Tokens.Space.s) {
                    HStack(alignment: .top, spacing: Tokens.Space.s) {
                        labelled("Name") {
                            TextField("Name", text: Binding(get: { name ?? ask.name }, set: { name = $0 }))
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .boxed()
                        }
                        labelled("Kind") {
                            Menu {
                                ForEach(secretKinds, id: \.kind) { k in
                                    Button(k.words) { kind = k.kind }
                                }
                            } label: {
                                HStack {
                                    Text(secretKindWords(kind ?? ask.kind)).foregroundStyle(P.ink).lineLimit(1)
                                    Spacer(minLength: 0)
                                    Image(systemName: "chevron.down").font(.system(size: 10, weight: .semibold)).foregroundStyle(P.ink3)
                                }
                                .boxed()
                            }
                        }
                    }
                    labelled("Value") {
                        HStack(spacing: Tokens.Space.xs) {
                            Group {
                                if seen {
                                    TextField("Paste it here", text: $value)
                                } else {
                                    SecureField("Paste it here", text: $value)
                                }
                            }
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            Button {
                                seen.toggle()
                            } label: {
                                Image(systemName: seen ? "eye.slash" : "eye").foregroundStyle(P.ink3)
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel(seen ? "Hide" : "Show")
                        }
                        .boxed()
                    }
                    if !ask.offers.isEmpty {
                        labelled("\(who) may use it") {
                            VStack(alignment: .leading, spacing: 0) {
                                ForEach(Array((ask.offers + ["Ask each time"]).enumerated()), id: \.offset) { k, words in
                                    let at = k < ask.offers.count ? k : -1
                                    Button {
                                        place = at
                                    } label: {
                                        HStack(spacing: Tokens.Space.s) {
                                            Image(systemName: (place ?? 0) == at ? "largecircle.fill.circle" : "circle")
                                                .foregroundStyle((place ?? 0) == at ? P.ink : P.ink3)
                                            Text(words).foregroundStyle(P.ink)
                                            Spacer(minLength: 0)
                                        }
                                        .padding(.vertical, 5)
                                        .contentShape(Rectangle())
                                    }
                                    .buttonStyle(.plain)
                                    .accessibilityAddTraits((place ?? 0) == at ? .isSelected : [])
                                }
                            }
                        }
                    }
                }
                .font(Fonts.small)
                if !card.error.isEmpty {
                    Text(card.error).font(Fonts.small).foregroundStyle(P.bad)
                }
                Flow {
                    Button(card.sending ? "Saving…" : "Save") { save(ask) }.buttonStyle(CardButtonStyle(primary: true))
                    Button("Not now") {
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        session.send(session.model.notNowAskedSecret(card.call))
                    }
                    .buttonStyle(CardButtonStyle())
                }
                .padding(.top, Tokens.Space.xs)
            }
        }
    }

    private func labelled<Content: View>(_ label: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.xs) {
            Text(label).foregroundStyle(P.ink3).lineLimit(1)
            content()
        }
    }

    private func save(_ ask: SecretAsk) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        let at = ask.offers.isEmpty ? -1 : (place ?? 0)
        if let f = session.model.saveAskedSecret(call: card.call, name: name ?? ask.name, kind: kind ?? ask.kind, value: value, place: at >= 0 ? at : nil) {
            session.send(f)
        }
    }
}

/// A secret's first use in a place, as the desktop's `first_use_card`: a terminal for a
/// command or a globe for a site or a call, what it asks, the agent and "first time
/// here", the call with the secret's name marked in the agent's colour, how the value
/// goes in, and Allow, its menu holding Allow once and Allow every agent, then Deny.
/// Answered here, it's one quiet line.
struct FirstUseCard: View {
    @Environment(Session.self) private var session
    var approval: Approval
    var use: FirstUse
    var agent: String
    var tint: Color

    var body: some View {
        if let a = approval.answered {
            CardDone(icon: a.allow ? "checkmark" : "xmark", how: !a.allow ? "Denied" : a.always ? "Allowed" : "Allowed once", what: approval.title)
        } else {
            CardFrame(approval.title, sub: "\(agent.isEmpty ? "The agent" : agent) · first time here",
                      lead: AnyView(CardIcon(icon: use.how == "env" ? "terminal" : "globe", tint: tint)), tint: tint, waits: true, subWords: true) {
                if !use.call.isEmpty {
                    Text(marked)
                        .font(Fonts.code)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, Tokens.Space.m)
                        .padding(.vertical, Tokens.Space.s)
                        .background(P.cardInset, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
                }
                Text(use.note(agent)).font(Fonts.small).foregroundStyle(P.ink3)
                HStack(spacing: Tokens.Space.s) {
                    HStack(spacing: 1) {
                        Button("Allow") { allow(once: false, every: false) }
                            .buttonStyle(CardButtonStyle(primary: true, half: .leading))
                        Menu {
                            Button("Allow once") { allow(once: true, every: false) }
                            Button("Allow every agent") { allow(once: false, every: true) }
                        } label: {
                            Image(systemName: "chevron.down").font(.system(size: 11, weight: .semibold))
                        }
                        .buttonStyle(CardButtonStyle(primary: true, half: .trailing))
                        .accessibilityLabel("More ways to allow")
                    }
                    Button("Deny") {
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        session.send(session.model.approve(approval.call, allow: false))
                    }
                    .buttonStyle(CardButtonStyle())
                    Spacer(minLength: 0)
                }
            }
        }
    }

    /// The call, with each secret's name in the agent's colour.
    private var marked: AttributedString {
        var out = AttributedString()
        for run in use.runs() {
            var piece = AttributedString(run.text)
            piece.foregroundColor = run.marked ? tint : P.ink2
            if run.marked { piece.font = Fonts.mono(Tokens.PhoneSize.small - 0.5, relativeTo: .subheadline).weight(.medium) }
            out += piece
        }
        return out
    }

    private func allow(once: Bool, every: Bool) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        session.send(session.model.allowSecretUse(approval.call, once: once, every: every))
    }
}
