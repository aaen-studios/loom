import AVFoundation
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
    @State private var manual = false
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
                if !adding && !manual && !withPassword {
                    HStack(spacing: 4) {
                        Knot().frame(width: 32, height: 32)
                        Text("loom").font(Fonts.ui(28, .semibold)).foregroundStyle(P.ink)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.top, 48)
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
                } else if manual {
                    codeForm(model)
                } else {
                    VStack(spacing: Tokens.Space.l) {
                        HStack(spacing: 0) {
                            WelcomeLoop(name: "Biscuit", color: "apricot")
                            WelcomeLoop(name: "Casper", color: "teal")
                            WelcomeLoop(name: "Bun", color: "periwinkle")
                        }
                        .accessibilityHidden(true)
                        Text("Connect this iPhone").font(Fonts.heading).foregroundStyle(P.ink)
                        Text("On your computer, open Loom and choose **Settings > Add your phone**.")
                            .font(Fonts.body).foregroundStyle(P.ink2)
                        if let error = model.loginError {
                            Text(error).font(Fonts.small).foregroundStyle(P.bad)
                        }
                        Button { scanning = true } label: {
                            Label("Scan a code", systemImage: "qrcode.viewfinder")
                        }
                        .buttonStyle(.loomWide)
                        Button("Enter a code") { manual = true }
                            .buttonStyle(LoomButtonStyle(primary: false, wide: true))
                        passwordButton
                    }
                    .multilineTextAlignment(.center)
                    .disabled(model.loggingIn)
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
        .fullScreenCover(isPresented: $scanning) {
            ScanSheet(manual: {
                scanning = false
                manual = true
            }) { text in
                scanning = false
                pasted = text
                useCode()
            }
        }
        .onChange(of: model.adding) { _, check in
            if check != nil { scanning = false }
        }
    }

    @ViewBuilder private func codeForm(_ model: Model) -> some View {
        Button {
            manual = false
            field = nil
        } label: {
            Label("Back", systemImage: "chevron.left")
        }
        .disabled(model.loggingIn)
        Field_(label: "Code") {
            TextField("K7QF-M2XD@loom.example.com", text: $pasted)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .focused($field, equals: .code)
                .onAppear { field = .code }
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

        passwordButton
    }

    private var passwordButton: some View {
        Button("Sign in with a password") {
            model.loginError = nil
            withPassword = true
        }
        .font(Fonts.small)
        .foregroundStyle(P.ink3)
        .frame(maxWidth: .infinity)
        .disabled(session.model.loggingIn)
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

/// Use the same contours as desktop and the demo, with the compact tucked tail.
private struct WelcomeLoop: View {
    let name: String
    let color: String
    private static let contours: [String: [[CGFloat]]] = {
        guard let url = Bundle.main.url(forResource: "loops", withExtension: "json"),
              let data = try? Data(contentsOf: url) else { return [:] }
        return (try? JSONDecoder().decode([String: [[CGFloat]]].self, from: data)) ?? [:]
    }()

    var body: some View {
        let side: CGFloat = name == "Casper" ? 78 : 64
        Canvas { ctx, size in
            ctx.translateBy(x: size.width / 2, y: size.height / 2)
            ctx.scaleBy(x: side / 100, y: side / 100)
            var path = Path()
            for segment in Self.contours[name] ?? [] {
                func point(_ index: Int) -> CGPoint { CGPoint(x: segment[index], y: segment[index + 1]) }
                switch segment.count {
                case 3 where segment[0] == 0: path.move(to: point(1))
                case 3: path.addLine(to: point(1))
                case 5: path.addQuadCurve(to: point(3), control: point(1))
                case 7: path.addCurve(to: point(5), control1: point(1), control2: point(3))
                default: break
                }
            }
            path.addCurve(to: CGPoint(x: -9, y: 39), control1: CGPoint(x: -31, y: 26), control2: CGPoint(x: -33, y: 39))
            path.addQuadCurve(to: CGPoint(x: 17, y: 37), control: CGPoint(x: 7, y: 40))
            for x: CGFloat in [-10.5, 10.5] {
                path.move(to: CGPoint(x: x, y: -5))
                path.addLine(to: CGPoint(x: x, y: 4))
            }
            ctx.stroke(path, with: .color(P.thread(color)), style: StrokeStyle(lineWidth: 5.6, lineCap: .round, lineJoin: .round))
        }
        .frame(width: side, height: side)
    }
}

private struct ScanSheet: View {
    let manual: () -> Void
    var found: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var camera = false
    @State private var torch = false
    @State private var unavailable = false

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            if camera && !unavailable {
                Scanner(found: found, unavailable: { unavailable = true })
                    .ignoresSafeArea()
                LinearGradient(colors: [.black.opacity(0.75), .clear, .black.opacity(0.8)], startPoint: .top, endPoint: .bottom)
                    .ignoresSafeArea().allowsHitTesting(false)
            }
            VStack(spacing: 16) {
                HStack {
                    Button { dismiss() } label: { Image(systemName: "xmark").frame(width: 44, height: 44) }
                        .accessibilityLabel("Cancel")
                    Text("Scan a code").font(Fonts.heading).frame(maxWidth: .infinity)
                    Button { light(!torch) } label: {
                        Image(systemName: torch ? "bolt.fill" : "bolt").frame(width: 44, height: 44)
                    }
                    .accessibilityLabel(torch ? "Turn off flashlight" : "Turn on flashlight")
                    .disabled(!camera || unavailable || AVCaptureDevice.default(for: .video)?.hasTorch != true)
                }
                Spacer(minLength: 0)
                if unavailable {
                    Text("Camera unavailable. Enter the code from your computer.").font(Fonts.body)
                } else {
                    RoundedRectangle(cornerRadius: 24, style: .continuous)
                        .stroke(Color.mint, style: StrokeStyle(lineWidth: 4, lineCap: .round))
                        .mask(Rectangle().fill(.white).overlay {
                            Group {
                                Rectangle().scaleEffect(x: 0.58, y: 1)
                                Rectangle().scaleEffect(x: 1, y: 0.58)
                            }
                                .blendMode(.destinationOut)
                        }.compositingGroup())
                        .aspectRatio(1, contentMode: .fit)
                        .frame(maxWidth: 276)
                        .accessibilityHidden(true)
                        .allowsHitTesting(false)
                }
                Spacer(minLength: 0)
                Text("Loom > Settings > Add your phone").font(Fonts.body)
                Button(action: manual) {
                    Label("Enter a code instead", systemImage: "keyboard")
                        .padding().background(.ultraThinMaterial, in: Capsule())
                }
            }
            .padding()
            .multilineTextAlignment(.center)
            .foregroundStyle(.white)
        }
        .preferredColorScheme(.dark)
        .task {
            guard DataScannerViewController.isSupported, await AVCaptureDevice.requestAccess(for: .video),
                  DataScannerViewController.isAvailable else {
                unavailable = true
                return
            }
            camera = true
        }
        .onDisappear { if torch { light(false) } }
    }

    private func light(_ on: Bool) {
        guard let device = AVCaptureDevice.default(for: .video), device.hasTorch else { return }
        do {
            try device.lockForConfiguration()
            defer { device.unlockForConfiguration() }
            if on { try device.setTorchModeOn(level: 0.5) } else { device.torchMode = .off }
            torch = on
        } catch {
            torch = device.isTorchActive
        }
    }
}

/// VisionKit's DataScannerViewController, reading QR codes, handing back the first that's
/// loom's.
private struct Scanner: UIViewControllerRepresentable {
    var found: (String) -> Void
    var unavailable: () -> Void

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let scanner = DataScannerViewController(
            recognizedDataTypes: [.barcode(symbologies: [.qr])],
            qualityLevel: .balanced,
            recognizesMultipleItems: false,
            isHighFrameRateTrackingEnabled: false,
            isGuidanceEnabled: false,
            isHighlightingEnabled: false
        )
        scanner.delegate = context.coordinator
        do { try scanner.startScanning() } catch {
            Task { @MainActor in unavailable() }
        }
        return scanner
    }

    func updateUIViewController(_ controller: DataScannerViewController, context: Context) {}

    static func dismantleUIViewController(_ controller: DataScannerViewController, coordinator: Coordinator) {
        controller.stopScanning()
    }

    func makeCoordinator() -> Coordinator { Coordinator(found: found, unavailable: unavailable) }

    @MainActor
    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        let found: (String) -> Void
        let unavailable: () -> Void
        var done = false

        init(found: @escaping (String) -> Void, unavailable: @escaping () -> Void) {
            self.found = found
            self.unavailable = unavailable
        }

        func dataScanner(_ scanner: DataScannerViewController, becameUnavailableWithError error: DataScannerViewController.ScanningUnavailable) {
            unavailable()
        }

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
