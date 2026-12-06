import SwiftUI
import UserNotifications

/// The account, the instance, the secrets, how the chat looks, notifications, and
/// signing out.
struct SettingsView: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    /// The phone's looms, for Add a loom and signing out of this one (none in previews).
    @Environment(Looms.self) private var looms: Looms?
    @AppStorage("loom.server") private var server = ""
    @AppStorage("loom.username") private var username = ""
    @AppStorage(Prefs.replies) private var replies = Prefs.bubbles
    @AppStorage(Prefs.vibrant) private var vibrant = false
    @AppStorage(Prefs.thoughts) private var thoughts = Prefs.thoughtsHidden
    @AppStorage(Prefs.showContext) private var showContext = false
    @State private var notifications: UNAuthorizationStatus = .notDetermined
    @State private var confirmSignOut = false
    /// Add a device, open at launch with `-addDevice`, for its screenshot.
    @State private var addingDevice = ProcessInfo.processInfo.arguments.contains("-addDevice")
    /// Settings → Emoji, open at launch with `-emojiSettings`, for its screenshot.
    @State private var emojiSettings = ProcessInfo.processInfo.arguments.contains("-emojiSettings")
    /// Settings → Spools, open at launch with `-spools`, for its screenshots.
    @State private var spoolsOpen = ProcessInfo.processInfo.arguments.contains("-spools")
    /// Settings → Routines, open at launch with `-routines`, for its screenshots.
    @State private var routinesOpen = ProcessInfo.processInfo.arguments.contains("-routines")
    /// Settings → Secrets, open at launch with `-secrets`, for its screenshots.
    @State private var secretsOpen = ProcessInfo.processInfo.arguments.contains("-secrets")
    /// Settings → Apps, open at launch with `-appsSettings`, for its screenshots.
    @State private var appsOpen = ProcessInfo.processInfo.arguments.contains("-appsSettings")
    /// Settings → Sounds, open at launch with `-sounds`, for its screenshots.
    @State private var soundsOpen = ProcessInfo.processInfo.arguments.contains("-sounds")
    /// Settings → Voice, open at launch with `-voice`, or from the mic with no engine set up.
    @State private var voiceOpen = ProcessInfo.processInfo.arguments.contains("-voice")
    /// Free up space's sheet.
    @State private var spaceOpen = false

    var body: some View {
        let model = session.model
        NavigationStack {
            ScrollViewReader { scroll in
                List {
                    Section("Account") {
                        Row(label: "Username", value: model.username ?? (session.dir.isEmpty && !username.isEmpty ? username : "—"))
                        Row(label: "This phone", value: model.thisDevice?.name ?? UIDevice.current.name)
                    }
                    Section("Instance") {
                        Row(label: "Address", value: model.server ?? (session.dir.isEmpty && !server.isEmpty ? server : "—"))
                        Row(label: "Connection", value: connection(model.conn))
                        if let looms {
                            Button {
                                dismiss()
                                looms.startAdding()
                            } label: {
                                Text("Add a loom").font(Fonts.body).foregroundStyle(P.ink)
                            }
                        }
                    }
                    if model.space.shown {
                        Section("Storage") {
                            if let free = model.space.diskFree, let total = model.space.diskTotal, total > 0 {
                                VStack(alignment: .leading, spacing: 6) {
                                    Text("\(sizeText(free)) free of \(sizeText(total))").font(Fonts.body).foregroundStyle(P.ink)
                                    ProgressView(value: Double(total - free), total: Double(total)).tint(P.ink)
                                }
                            }
                            Button {
                                session.send(model.loadSpace())
                                spaceOpen = true
                            } label: {
                                HStack {
                                    Text("Free up space").font(Fonts.body).foregroundStyle(P.ink)
                                    Spacer()
                                    if model.space.total > 0 {
                                        Text(sizeText(model.space.total)).font(Fonts.body).foregroundStyle(P.ink3)
                                    }
                                    Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(P.ink3)
                                }
                            }
                        }
                    }
                    if model.showsCounts {
                        CountsSection()
                    }
                    Section {
                        NavigationLink {
                            AddDeviceView()
                        } label: {
                            Text("Add a device").font(Fonts.body).foregroundStyle(P.ink)
                        }
                    }
                    if !model.devices.isEmpty {
                        Section("Your devices") {
                            ForEach(model.devices) { d in
                                HStack {
                                    Image(systemName: icon(d.kind)).foregroundStyle(P.ink3).frame(width: 22)
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(d.name).font(Fonts.body).foregroundStyle(P.ink)
                                        if d.id != model.me?.device, let line = seen(d) {
                                            Text(line).font(Fonts.caption).foregroundStyle(P.ink3)
                                        }
                                    }
                                    Spacer()
                                    if d.id == model.me?.device {
                                        Text("This phone").font(Fonts.caption).foregroundStyle(P.ink3)
                                    }
                                }
                                .swipeActions {
                                    if d.id != model.me?.device {
                                        Button("Remove", role: .destructive) { session.send(model.removeDevice(d.id)) }
                                    }
                                }
                            }
                        }
                    }
                    if model.hasPassword == false {
                        Section {
                            SetPassword()
                        }
                    }
                    Section {
                        NavigationLink {
                            SpoolsView()
                        } label: {
                            Text("Spools").font(Fonts.body).foregroundStyle(P.ink)
                        }
                        NavigationLink {
                            SecretsView()
                        } label: {
                            Text("Secrets").font(Fonts.body).foregroundStyle(P.ink)
                        }
                        NavigationLink {
                            RoutinesView()
                        } label: {
                            Text("Routines").font(Fonts.body).foregroundStyle(P.ink)
                        }
                        NavigationLink {
                            AppsSettingsView()
                        } label: {
                            HStack {
                                Text("Apps").font(Fonts.body).foregroundStyle(P.ink)
                                Spacer()
                                if let n = model.apps.list?.count, n > 0 {
                                    Text("\(n)").font(Fonts.body).foregroundStyle(P.ink3)
                                }
                            }
                        }
                    }
                    Section("App icon") {
                        AppIconPicker()
                    }
                    .id("app-icon")
                    Section("Chat") {
                        Picker(selection: $replies) {
                            Text("Bubbles").tag(Prefs.bubbles)
                            Text("Plain").tag(Prefs.plain)
                        } label: {
                            Text("Agent replies").font(Fonts.body).foregroundStyle(P.ink)
                        }
                        .tint(P.ink3)
                        Toggle(isOn: $vibrant) {
                            Text("Vibrant bubbles").font(Fonts.body).foregroundStyle(P.ink)
                        }
                        Picker(selection: $thoughts) {
                            Text("Hidden").tag(Prefs.thoughtsHidden)
                            Text("Folded").tag(Prefs.thoughtsFolded)
                            Text("Open").tag(Prefs.thoughtsOpen)
                        } label: {
                            Text("Thoughts").font(Fonts.body).foregroundStyle(P.ink)
                        }
                        .tint(P.ink3)
                        Toggle(isOn: $showContext) {
                            Text("Show context").font(Fonts.body).foregroundStyle(P.ink)
                        }
                        Picker(selection: Binding(get: { model.newTopic }, set: { session.send(model.putNewTopic($0)) })) {
                            Text("Ask").tag("ask")
                            Text("Fresh session").tag("fresh")
                            Text("Keep").tag("keep")
                        } label: {
                            Text("New topic in a long chat").font(Fonts.body).foregroundStyle(P.ink)
                        }
                        .tint(P.ink3)
                        // Kept for the person on the instance (docs/chat.md, "A suggested next
                        // message").
                        Toggle(isOn: Binding(get: { model.suggestDefault }, set: { session.send(model.setSuggestDefault($0)) })) {
                            Text("Suggest my next message").font(Fonts.body).foregroundStyle(P.ink)
                        }
                        if model.reportBugsHere {
                            Toggle(isOn: Binding(get: { model.reportBugsDefault }, set: { session.send(model.setReportBugsDefault($0)) })) {
                                Text("Offer to report loom bugs").font(Fonts.body).foregroundStyle(P.ink)
                            }
                        }
                        NavigationLink {
                            EmojiSettingsView()
                        } label: {
                            Text("Emoji").font(Fonts.body).foregroundStyle(P.ink)
                        }
                    }
                    Section {
                        HStack {
                            Text("Notifications").font(Fonts.body).foregroundStyle(P.ink)
                            Spacer()
                            switch notifications {
                            case .authorized, .provisional, .ephemeral:
                                Text("On").font(Fonts.body).foregroundStyle(P.ink3)
                            case .denied:
                                Button("Open Settings") {
                                    if let url = URL(string: UIApplication.openSettingsURLString) {
                                        UIApplication.shared.open(url)
                                    }
                                }
                                .font(Fonts.body)
                            default:
                                Button("Turn on") {
                                    Task {
                                        _ = await Notifications.ask()
                                        notifications = await Notifications.status()
                                    }
                                }
                                .font(Fonts.body)
                            }
                        }
                        NavigationLink {
                            SoundsView()
                        } label: {
                            Text("Sounds").font(Fonts.body).foregroundStyle(P.ink)
                        }
                    } footer: {
                        Text("The lock screen needs push on your instance")
                            .font(Fonts.caption)
                    }
                    Section {
                        NavigationLink {
                            VoiceView()
                        } label: {
                            Text("Voice").font(Fonts.body).foregroundStyle(P.ink)
                        }
                    }
                    Section {
                        NavigationLink {
                            WhatsNewView()
                        } label: {
                            Text("What's new").font(Fonts.body).foregroundStyle(P.ink)
                        }
                    }
                    Section("Credits") {
                        EmojiCredits()
                    }
                    Section {
                        Button(role: .destructive) {
                            confirmSignOut = true
                        } label: {
                            Text(signOutWords).font(Fonts.body).foregroundStyle(P.bad)
                        }
                    } footer: {
                        Text("loom \(Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "")\(session.sample ? ", on sample data" : "")")
                            .font(Fonts.caption)
                    }
                }
                // `-appIcon` at launch scrolls to App icon, for its screenshots.
                .task {
                    if ProcessInfo.processInfo.arguments.contains("-appIcon") { scroll.scrollTo("app-icon", anchor: .center) }
                }
                .scrollContentBackground(.hidden)
                .background(P.side)
                .navigationTitle("Settings")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Done") { dismiss() }.font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                    }
                }
                .confirmationDialog(looms?.several == true ? "\(signOutWords)?" : "Sign out of this instance?", isPresented: $confirmSignOut, titleVisibility: .visible) {
                    Button("Sign out", role: .destructive) {
                        if let looms { looms.signOut() } else { session.signOut() }
                        dismiss()
                    }
                } message: {
                    Text(looms?.several == true ? "Your agents and chats stay on the instance, and your other looms stay signed in" : "Your agents and chats stay on the instance")
                }
                .sheet(isPresented: $spaceOpen) {
                    FreeUpSpaceSheet().presentationDetents([.medium])
                }
                .navigationDestination(isPresented: $addingDevice) { AddDeviceView() }
                .navigationDestination(isPresented: $emojiSettings) { EmojiSettingsView() }
                .navigationDestination(isPresented: $spoolsOpen) { SpoolsView() }
                .navigationDestination(isPresented: $routinesOpen) { RoutinesView() }
                .navigationDestination(isPresented: $secretsOpen) { SecretsView() }
                .navigationDestination(isPresented: $appsOpen) { AppsSettingsView() }
                .navigationDestination(isPresented: $soundsOpen) { SoundsView() }
                .navigationDestination(isPresented: $voiceOpen) { VoiceView() }
            }
        }
        .task { notifications = await Notifications.status() }
        // A `loom://shop/AUTHOR/NAME` link goes on to Spools, which opens Shop with its sheet.
        .onChange(of: model.shop.link, initial: true) { _, name in
            if name != nil, !model.shop.spoolsShowing { spoolsOpen = true }
        }
        .onAppear {
            model.loadDevices()
            model.loadDefaults()
            session.send(model.loadApps())
            session.send(model.loadSpace())
            session.flush()
        }
    }

    /// Sign out, naming the loom while the phone has several, since only this one signs out.
    private var signOutWords: String {
        guard let looms, looms.several else { return "Sign out" }
        return "Sign out of \(looms.name(session))"
    }

    private func connection(_ c: Conn) -> String {
        switch c {
        case .live: return "Connected"
        case .starting, .connecting: return "Connecting"
        case .offline: return "Offline"
        case .signedOut: return "Signed out"
        case .updateNeeded: return "Needs an update"
        }
    }

    private func icon(_ kind: String) -> String {
        switch kind {
        case "ios": return "iphone"
        case "macos": return "laptopcomputer"
        case "cli": return "terminal"
        default: return "desktopcomputer"
        }
    }

    /// Whether a device is connected, or when it last was.
    private func seen(_ d: Device) -> String? {
        if d.online { return "Connected" }
        guard d.seen > 0 else { return nil }
        let when = When.time(d.seen)
        return "Last seen " + (when.hasPrefix("Yesterday") ? "yesterday" + when.dropFirst("Yesterday".count) : when)
    }
}

/// Add a device: the QR code another phone scans, and the code a computer pastes, for a
/// device that joins this account once the person says yes here.
/// Free up space (docs/updates.md, "Room on the disk"): what goes from the server, each with the
/// room it frees, and Remove; after, what that freed.
private struct FreeUpSpaceSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let s = session.model.space
        NavigationStack {
            List {
                if let freed = s.freed {
                    Section {
                        Text("Freed \(sizeText(freed))").font(Fonts.body).foregroundStyle(P.ink)
                    }
                } else if s.busy && s.images.isEmpty {
                    Section { ProgressView() }
                } else if s.total == 0 {
                    Section {
                        Text("Nothing to remove").font(Fonts.body).foregroundStyle(P.ink3)
                    }
                } else {
                    Section("On the server") {
                        ForEach(s.lines, id: \.0) { line in
                            HStack {
                                Text(line.0).font(Fonts.body).foregroundStyle(P.ink)
                                Spacer()
                                Text(sizeText(line.1)).font(Fonts.body).foregroundStyle(P.ink3)
                            }
                        }
                    }
                    Section {
                        Button(role: .destructive) {
                            session.send(session.model.loadSpace(free: true))
                        } label: {
                            Text(s.busy ? "Removing…" : "Remove \(sizeText(s.total))")
                                .font(Fonts.body).foregroundStyle(P.bad).frame(maxWidth: .infinity)
                        }
                        .disabled(s.busy)
                    }
                }
                if !s.error.isEmpty {
                    Section { Text(s.error).font(Fonts.caption).foregroundStyle(P.ink3) }
                }
            }
            .navigationTitle("Free up space")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }.font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                }
            }
        }
    }
}

struct AddDeviceView: View {
    @Environment(Session.self) private var session

    var body: some View {
        let model = session.model
        List {
            Section {
                VStack(spacing: Tokens.Space.l) {
                    if let name = model.joined {
                        Text("\(name) joined").font(Fonts.body).foregroundStyle(P.ink)
                    } else if let code = model.addCode {
                        if let picture = QRPicture.of(code.qr) {
                            Image(uiImage: picture)
                                .interpolation(.none)
                                .resizable()
                                .frame(width: 220, height: 220)
                                .padding(Tokens.Space.s)
                                .background(Color.white, in: RoundedRectangle(cornerRadius: Tokens.Radius.input))
                        }
                        Text("Scan it with your phone, or paste the code on a computer")
                            .font(Fonts.body)
                            .foregroundStyle(P.ink)
                            .multilineTextAlignment(.center)
                        Text(code.text)
                            .font(Fonts.code)
                            .foregroundStyle(P.ink)
                            .textSelection(.enabled)
                            .multilineTextAlignment(.center)
                        HStack(spacing: Tokens.Space.m) {
                            Button("Copy code") { UIPasteboard.general.string = code.text }
                                .buttonStyle(.loom)
                            ShareLink(item: code.qr) { Text("Share link") }
                                .buttonStyle(.loomQuiet)
                        }
                        Text("Works once, until \(When.time(code.expires))")
                            .font(Fonts.caption)
                            .foregroundStyle(P.ink3)
                    } else {
                        ProgressView().tint(P.ink3)
                    }
                    Button("New code") { session.send(model.makeAddCode()) }
                        .font(Fonts.small)
                        .foregroundStyle(P.ink3)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, Tokens.Space.l)
            }
        }
        .scrollContentBackground(.hidden)
        .background(P.side)
        .navigationTitle("Add a device")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { session.send(model.makeAddCode()) }
    }
}

/// The first password of an account a link code made, for signing in with it where
/// there's no device to show a code.
private struct SetPassword: View {
    @Environment(Session.self) private var session
    @State private var password = ""
    @State private var open = false

    var body: some View {
        let model = session.model
        if open {
            SecureField("At least 8 characters", text: $password)
                .textContentType(.newPassword)
                .font(Fonts.body)
            if let error = model.passwordError {
                Text(error).font(Fonts.small).foregroundStyle(P.bad)
            }
            Button("Save") {
                session.send(model.setPassword(password))
            }
            .font(Fonts.body)
            .disabled(password.isEmpty)
        } else {
            Button {
                open = true
            } label: {
                Text("Set a password").font(Fonts.body).foregroundStyle(P.ink)
            }
        }
    }
}

/// Settings › App icon: each icon as a picture with its name under it, the one in use
/// ringed in ink (AppIcon).
private struct AppIconPicker: View {
    @State private var now = AppIcon.current

    var body: some View {
        HStack {
            ForEach(AppIcon.allCases) { icon in
                Button {
                    now = icon
                    icon.use()
                } label: {
                    VStack(spacing: 6) {
                        Image("app-icon-\(icon.rawValue)")
                            .resizable()
                            .frame(width: 52, height: 52)
                            .padding(3)
                            .overlay(RoundedRectangle(cornerRadius: 16).stroke(now == icon ? P.ink : .clear, lineWidth: 2))
                        Text(icon.title)
                            .font(now == icon ? Fonts.ui(Tokens.PhoneSize.caption, .medium) : Fonts.caption)
                            .foregroundStyle(now == icon ? P.ink : P.ink2)
                    }
                    .frame(maxWidth: .infinity)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(now == icon ? .isSelected : [])
            }
        }
        .padding(.vertical, 8)
        // `-appIcon light` or `dark` at launch picks it, for screenshots of the home screen.
        .task {
            let args = ProcessInfo.processInfo.arguments
            if let at = args.firstIndex(of: "-appIcon"), at + 1 < args.count, let icon = AppIcon(rawValue: args[at + 1]) {
                now = icon
                icon.use()
            }
        }
    }
}

private struct Row: View {
    var label: String
    var value: String

    var body: some View {
        HStack {
            Text(label).font(Fonts.body).foregroundStyle(P.ink)
            Spacer()
            Text(value).font(Fonts.body).foregroundStyle(P.ink3).lineLimit(1).truncationMode(.middle)
        }
    }
}

#Preview("Settings") {
    SettingsView().environment(Session(sample: true))
}

#Preview("Settings, dark") {
    SettingsView().environment(Session(sample: true)).preferredColorScheme(.dark)
}
