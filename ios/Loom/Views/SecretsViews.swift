import LocalAuthentication
import SwiftUI
import UIKit
import UniformTypeIdentifiers

// Settings › Secrets (docs/agents-that-do-things.md, "Secrets"), as desktop/src/vault_ui.rs draws it, on the
// phone: the kinds as pills over the list, each secret opening on its own page with the
// same rows; Show asks Face ID or Touch ID first. Its menu has Export, a sheet whose
// Include values asks the same check before Files saves it, and Import, from Files, with
// what it added and skipped. And the two cards secrets put in the chat: an agent asking
// for a new one, and a secret's first use in a place.

/// The person's secrets, sealed on the instance, of which only the names and what's kept
/// beside them come here: the kinds as pills, then each secret with its kind's icon, its
/// name and its line, New secret, and a menu with Export and Import.
struct SecretsView: View {
    @Environment(Session.self) private var session
    @State private var pill = 0
    @State private var adding = false
    /// A secret's page, open at launch with `-secret NAME`, for its screenshot.
    @State private var open: String?
    /// The Export sheet, with Include values on at first (only at launch, with
    /// `-secretsExport`, for its screenshot), and what it asked for once it's gone.
    @State private var exporting = false
    @State private var exportValues = false
    @State private var asked: Bool?
    /// Files' picker, for Import.
    @State private var picking = false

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
                Menu {
                    Button {
                        exportValues = false
                        exporting = true
                    } label: {
                        Label("Export", systemImage: "square.and.arrow.up")
                    }
                    Button {
                        picking = true
                    } label: {
                        Label("Import", systemImage: "square.and.arrow.down")
                    }
                } label: {
                    Image(systemName: "ellipsis.circle")
                }
                .accessibilityLabel("More")
            }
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
        // Export asks the instance once its sheet has gone, so Files' sheet can come up.
        .sheet(isPresented: $exporting, onDismiss: {
            if let values = asked {
                asked = nil
                session.send(model.exportSecrets(values: values))
            }
        }) {
            ExportSecretsSheet(count: model.secrets.count, values: exportValues) { values in
                asked = values
                exporting = false
            }
        }
        .fileExporter(isPresented: Binding(get: { model.vault.exported != nil }, set: { if !$0 { model.vault.exported = nil } }),
                      document: SecretsFile(text: model.vault.exported?.text ?? ""), contentType: .json,
                      defaultFilename: secretsExportName(Date.now.formatted(Date.ISO8601FormatStyle(timeZone: .current).year().month().day()))) { result in
            if case .failure(let error) = result { model.notice = "The secrets couldn't be saved: \(error.localizedDescription)" }
            model.vault.exported = nil
        }
        .background {
            // Not beside the exporter: one view takes only one of Files' two sheets.
            Color.clear.fileImporter(isPresented: $picking, allowedContentTypes: [.json]) { result in
                guard case .success(let url) = result else { return }
                let scoped = url.startAccessingSecurityScopedResource()
                defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                guard let data = try? Data(contentsOf: url) else {
                    model.notice = "\(url.lastPathComponent) couldn't be read"
                    return
                }
                if let f = model.importSecrets(file: url.lastPathComponent, data: data) { session.send(f) }
            }
        }
        .sheet(item: Binding(get: { model.vault.imported }, set: { model.vault.imported = $0 })) { done in
            ImportedSecretsSheet(done: done)
        }
        .onAppear {
            model.loadSecrets()
            session.flush()
            let args = ProcessInfo.processInfo.arguments
            if let i = args.firstIndex(of: "-secret"), i + 1 < args.count, open == nil {
                let name = args[i + 1]
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { open = name }
            }
            #if DEBUG
            // For their screenshots: the Export sheet with Include values on, and what
            // importing the sample's file says.
            if args.contains("-secretsExport") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
                    exportValues = true
                    exporting = true
                }
            }
            if args.contains("-secretsImport") {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
                    if let f = model.importSecrets(file: "loom-secrets.json", data: Sample.secretsFile.encoded) { session.send(f) }
                }
            }
            #endif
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

/// Export, from the Secrets page's menu, as the desktop's Export popup: "Export 6
/// secrets", Include values (off at first), and Export across the sheet, which carries
/// Face ID or Touch ID while the values go too and asks it before the sheet goes.
struct ExportSecretsSheet: View {
    @Environment(Session.self) private var session
    var count: Int
    @State private var values: Bool
    /// Export, with or without the values, once the check has passed.
    var export: (Bool) -> Void
    @State private var checking = false
    /// The phone's own check, as its symbol: Face ID, or Touch ID.
    @State private var check = "faceid"

    init(count: Int, values: Bool, export: @escaping (Bool) -> Void) {
        self.count = count
        _values = State(initialValue: values)
        self.export = export
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.m) {
            Text(secretsExportTitle(count))
                .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                .foregroundStyle(P.ink)
            Toggle("Include values", isOn: $values)
                .font(Fonts.body)
                .foregroundStyle(P.ink)
                .tint(P.button)
                .disabled(checking)
                .padding(.horizontal, Tokens.Space.l)
                .padding(.vertical, Tokens.Space.s + 2)
                .background(Color(uiColor: .secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous))
            Button(action: go) {
                HStack(spacing: Tokens.Space.s) {
                    if values { Image(systemName: check) }
                    Text(checking ? "Checking…" : "Export")
                }
            }
            .buttonStyle(.loomWide)
            .disabled(checking)
            .padding(.top, Tokens.Space.xs)
        }
        .padding(.horizontal, Tokens.PhoneSpace.gutter)
        .padding(.top, Tokens.Space.xl)
        .frame(maxHeight: .infinity, alignment: .top)
        .background(P.side)
        .presentationDetents([.height(210)])
        .presentationDragIndicator(.visible)
        .onAppear {
            let context = LAContext()
            _ = context.canEvaluatePolicy(.deviceOwnerAuthentication, error: nil)
            check = context.biometryType == .touchID ? "touchid" : "faceid"
        }
    }

    /// Export: without the values at once; with them, Face ID first, as Show has it.
    private func go() {
        guard values else {
            export(false)
            return
        }
        checking = true
        Task { @MainActor in
            switch await confirmItsYou("Export your secrets with their values") {
            case .yes:
                export(true)
            case .no:
                checking = false
            case .cannot(let why):
                checking = false
                session.model.notice = why
            }
        }
    }
}

/// What an import did, as the desktop's popup has it: Added, and Skipped, kept already,
/// each by name, with Done in its bar.
struct ImportedSecretsSheet: View {
    @Environment(\.dismiss) private var dismiss
    var done: SecretsImported

    var body: some View {
        NavigationStack {
            List {
                if !done.added.isEmpty || done.skipped.isEmpty {
                    Section("Added \(done.added.count)") { names(done.added) }
                }
                if !done.skipped.isEmpty {
                    Section("Skipped, kept already") { names(done.skipped) }
                }
            }
            .scrollContentBackground(.hidden)
            .background(P.side)
            .navigationTitle("Imported")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }

    private func names(_ names: [String]) -> some View {
        ForEach(Array(names.enumerated()), id: \.offset) { _, name in
            Text(name).font(Fonts.body).foregroundStyle(P.ink).lineLimit(1)
        }
    }
}

/// An export, as Files saves it.
struct SecretsFile: FileDocument {
    static let readableContentTypes: [UTType] = [.json]
    var text: String

    init(text: String) {
        self.text = text
    }

    init(configuration: ReadConfiguration) throws {
        text = String(decoding: configuration.file.regularFileContents ?? Data(), as: UTF8.self)
    }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: Data(text.utf8))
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
