import SwiftUI
import VisionKit

/// Signing in: scanning or pasting the code another device shows under Add a device
/// (`link`), then a yes on that device; or the instance's address, a username and a
/// password (the core's `login`), for the first device or when every one is lost.
struct SignInView: View {
    @Environment(Session.self) private var session
    /// Whether it's Add a loom's, in its sheet, whose title says so in place of loom's own.
    var adding = false
    /// The address and username typed last, kept for each loom by its folder.
    @AppStorage private var server: String
    @AppStorage private var username: String
    @State private var password = ""
    @State private var pasted = ""
    @State private var scanning = false
    @State private var withPassword = false
    @FocusState private var field: Field?

    private enum Field { case code, server, username, password }

    init(dir: String = "", adding: Bool = false) {
        self.adding = adding
        let kept = dir.isEmpty ? "" : ".\(dir)"
        _server = AppStorage(wrappedValue: "", "loom.server\(kept)")
        _username = AppStorage(wrappedValue: "", "loom.username\(kept)")
    }

    var body: some View {
        let model = session.model
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.xl) {
                if !adding {
                    VStack(alignment: .leading, spacing: Tokens.Space.m) {
                        // The welcome: loom's thread colours woven across the screen (LOO-71).
                        WelcomeWeave()
                            .frame(height: 96)
                            .padding(.horizontal, -(Tokens.PhoneSpace.gutter + 4))
                        Text("loom").font(Fonts.hero).foregroundStyle(P.ink)
                    }
                    .padding(.top, 40)
                }

                if let check = model.adding {
                    Waiting(check: check, words: model.askOnWords, since: model.addingSince, until: model.addingUntil) {
                        session.send(session.model.cancelLink())
                    } password: {
                        session.send(session.model.cancelLink())
                        withPassword = true
                    }
                } else if withPassword {
                    passwordForm(model)
                } else {
                    codeForm(model)
                }
            }
            .padding(.horizontal, Tokens.PhoneSpace.gutter + 4)
            .padding(.bottom, Tokens.Space.xxl)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(P.bg)
        // No app can say yes to the code: the password, at the address the code gave.
        .onChange(of: model.loginFailed) { _, failed in
            guard failed == "no_device" else { return }
            model.loginFailed = nil
            if let at = pasted.split(separator: "@", maxSplits: 1).dropFirst().first {
                let address = at.trimmingCharacters(in: .whitespaces)
                server = address.contains("://") ? address : "https://\(address)"
            }
            withPassword = true
        }
        .sheet(isPresented: $scanning) {
            ScanSheet { text in
                scanning = false
                session.send(session.model.link(qr: text, device: Session.device))
            }
        }
    }

    /// Scan the QR code, or paste the code, that a device signed in shows.
    @ViewBuilder private func codeForm(_ model: Model) -> some View {
        Button {
            scanning = true
        } label: {
            Label("Scan a code", systemImage: "qrcode.viewfinder")
        }
        .buttonStyle(.loomWide)
        .disabled(model.loggingIn)

        HStack(spacing: Tokens.Space.m) {
            Rectangle().fill(P.line).frame(height: 1)
            Text("or").font(Fonts.caption).foregroundStyle(P.ink3)
            Rectangle().fill(P.line).frame(height: 1)
        }

        Field_(label: "Code") {
            TextField("K7QF-M2XD@loom.example.com", text: $pasted)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .focused($field, equals: .code)
                .submitLabel(.go)
                .onSubmit(useCode)
        }

        if let error = model.loginError {
            Text(error).font(Fonts.small).foregroundStyle(P.bad)
        }

        Button(action: useCode) {
            if model.loggingIn {
                ProgressView().tint(P.buttonInk)
            } else {
                Text("Add")
            }
        }
        .buttonStyle(LoomButtonStyle(primary: false, wide: true))
        .disabled(model.loggingIn || pasted.trimmingCharacters(in: .whitespaces).isEmpty)

        Button("Sign in with a password") {
            model.loginError = nil
            withPassword = true
        }
        .font(Fonts.small)
        .foregroundStyle(P.ink3)
        .frame(maxWidth: .infinity)
    }

    private func useCode() {
        let text = pasted.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !session.model.loggingIn, !text.isEmpty else { return }
        field = nil
        session.send(session.model.link(qr: text, device: Session.device))
    }

    @ViewBuilder private func passwordForm(_ model: Model) -> some View {
                VStack(spacing: Tokens.Space.m) {
                    Field_(label: "Instance") {
                        TextField("https://loom.example.com", text: $server)
                            .keyboardType(.URL)
                            .textContentType(.URL)
                            .focused($field, equals: .server)
                            .submitLabel(.next)
                            .onSubmit { field = .username }
                    }
                    Field_(label: "Username") {
                        TextField("Username", text: $username)
                            .textContentType(.username)
                            .focused($field, equals: .username)
                            .submitLabel(.next)
                            .onSubmit { field = .password }
                    }
                    Field_(label: "Password") {
                        SecureField("Password", text: $password)
                            .textContentType(.password)
                            .focused($field, equals: .password)
                            .submitLabel(.go)
                            .onSubmit(signIn)
                    }
                }
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()

                if let error = model.loginError {
                    Text(error).font(Fonts.small).foregroundStyle(P.bad)
                }

                Button(action: signIn) {
                    if model.loggingIn {
                        ProgressView().tint(P.buttonInk)
                    } else {
                        Text("Sign in")
                    }
                }
                .buttonStyle(LoomButtonStyle(primary: false, wide: true))
                .disabled(model.loggingIn || username.isEmpty || password.isEmpty)

                Button("Use a code instead") {
                    model.loginError = nil
                    withPassword = false
                }
                .font(Fonts.small)
                .foregroundStyle(P.ink3)
                .frame(maxWidth: .infinity)
    }

    private func signIn() {
        guard !session.model.loggingIn, !username.isEmpty, !password.isEmpty else { return }
        field = nil
        session.send(session.model.login(server: server, username: username, password: password, device: Session.device))
        password = ""
    }
}

/// Waiting for a yes in loom on one of the person's apps: the check both show, large, the
/// apps that can say yes named under it, a bar that runs out with the wait, and Cancel
/// beside signing in with a password instead.
struct Waiting: View {
    var check: String
    var words: (before: String, names: [String], after: String)
    var since: Date?
    var until: Date?
    var cancel: () -> Void
    var password: () -> Void

    private var line: AttributedString {
        var a = AttributedString(words.before)
        for (n, name) in words.names.enumerated() {
            if n > 0 { a += AttributedString(" or ") }
            var named = AttributedString(name)
            named.foregroundColor = P.ink
            named.font = Fonts.small.weight(.medium)
            a += named
        }
        a += AttributedString(words.after)
        return a
    }

    var body: some View {
        VStack(spacing: Tokens.Space.l) {
            Text(check.map(String.init).joined(separator: "\u{2009}"))
                .font(.system(size: 44, weight: .semibold, design: .monospaced))
                .foregroundStyle(P.ink)
            Text(line)
                .font(Fonts.small)
                .foregroundStyle(P.ink2)
                .multilineTextAlignment(.center)
            TimelineView(.periodic(from: .now, by: 1)) { t in
                GeometryReader { g in
                    ZStack(alignment: .leading) {
                        Capsule().fill(P.line)
                        Capsule().fill(P.ink3).frame(width: g.size.width * left(at: t.date))
                    }
                }
                .frame(height: 2)
            }
            HStack(spacing: Tokens.Space.l + 2) {
                Button("Cancel", action: cancel)
                Button("Sign in with a password", action: password)
            }
            .font(Fonts.small)
            .foregroundStyle(P.ink3)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, Tokens.Space.xl)
    }

    private func left(at now: Date) -> CGFloat {
        guard let since, let until, until > since else { return 1 }
        return CGFloat(max(0, min(1, until.timeIntervalSince(now) / until.timeIntervalSince(since))))
    }
}

/// A labelled field in loom's style.
private struct Field_<Content: View>: View {
    var label: String
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label).font(Fonts.caption).foregroundStyle(P.ink3)
            content
                .font(Fonts.body)
                .foregroundStyle(P.ink)
                .padding(.horizontal, Tokens.Space.m)
                .frame(minHeight: Tokens.Control.buttonWide)
                .background(P.raised, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous).strokeBorder(P.line, lineWidth: 1))
        }
    }
}

/// The camera, reading the QR code. VisionKit's scanner where the phone has it; the
/// simulator has no camera, so there the code's text can be pasted.
struct ScanSheet: View {
    var found: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var pasted = ""

    var body: some View {
        NavigationStack {
            Group {
                if DataScannerViewController.isSupported && DataScannerViewController.isAvailable {
                    Scanner(found: found)
                        .ignoresSafeArea()
                } else {
                    VStack(alignment: .leading, spacing: Tokens.Space.l) {
                        Text("No camera here: paste the code's text")
                            .font(Fonts.body)
                            .foregroundStyle(P.ink2)
                        TextField("loom://add?…", text: $pasted, axis: .vertical)
                            .font(Fonts.code)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .padding(Tokens.Space.m)
                            .background(P.raised, in: RoundedRectangle(cornerRadius: Tokens.Radius.input))
                        Button("Join") { found(pasted.trimmingCharacters(in: .whitespacesAndNewlines)) }
                            .buttonStyle(.loomWide)
                            .disabled(!(pasted.hasPrefix("loom://add") || pasted.hasPrefix("loom://link")))
                        Spacer()
                    }
                    .padding(Tokens.PhoneSpace.gutter)
                    .background(P.bg)
                }
            }
            .navigationTitle("Scan a code")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
            }
        }
    }
}

/// VisionKit's DataScannerViewController, reading QR codes, handing back the first that's
/// loom's.
private struct Scanner: UIViewControllerRepresentable {
    var found: (String) -> Void

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let scanner = DataScannerViewController(
            recognizedDataTypes: [.barcode(symbologies: [.qr])],
            qualityLevel: .balanced,
            recognizesMultipleItems: false,
            isHighFrameRateTrackingEnabled: false,
            isHighlightingEnabled: true
        )
        scanner.delegate = context.coordinator
        try? scanner.startScanning()
        return scanner
    }

    func updateUIViewController(_ controller: DataScannerViewController, context: Context) {}

    static func dismantleUIViewController(_ controller: DataScannerViewController, coordinator: Coordinator) {
        controller.stopScanning()
    }

    func makeCoordinator() -> Coordinator { Coordinator(found: found) }

    @MainActor
    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        let found: (String) -> Void
        var done = false

        init(found: @escaping (String) -> Void) { self.found = found }

        func dataScanner(_ scanner: DataScannerViewController, didAdd items: [RecognizedItem], allItems: [RecognizedItem]) {
            for item in items {
                guard !done, case .barcode(let code) = item, let text = code.payloadStringValue, text.hasPrefix("loom://add") || text.hasPrefix("loom://link") else { continue }
                done = true
                UINotificationFeedbackGenerator().notificationOccurred(.success)
                found(text)
            }
        }
    }
}

#Preview("Sign in") {
    SignInView().environment(Session(sample: true, signedIn: false))
}

#Preview("Sign in, dark") {
    SignInView().environment(Session(sample: true, signedIn: false)).preferredColorScheme(.dark)
}
