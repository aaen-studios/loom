import SwiftUI
import UniformTypeIdentifiers
import UserNotifications

@main
struct LoomApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @State private var looms = Looms()
    @AppStorage(Prefs.appearance) private var appearance = AppIcon.current
    @Environment(\.scenePhase) private var phase
    @State private var wasAway = false

    var body: some Scene {
        WindowGroup {
            let session = looms.current
            RootView()
                // Each loom's screens start afresh as it comes on screen.
                .id(looms.here)
                .environment(session)
                .environment(looms)
                .onAppear {
                    delegate.looms = looms
                    // Once the delegate can hand the token on.
                    Task { await Notifications.registerIfAllowed() }
                    #if DEBUG
                    FrameMeter.shared.start()
                    // `-still`, for the UI tests: nothing animates, so XCUITest finds the app
                    // idle after each tap rather than waiting a minute for it (LOO-751).
                    if ProcessInfo.processInfo.arguments.contains("-still") { UIView.setAnimationsEnabled(false) }
                    #endif
                }
                .onOpenURL { looms.opened($0) }
                // A page for the person's browser, such as an app's link from Composio.
                .onChange(of: session.model.toBrowse) { _, url in
                    guard let url else { return }
                    session.model.toBrowse = nil
                    UIApplication.shared.open(url)
                }
                // Words or a picture a view's script copied from a press here.
                .onChange(of: session.model.toCopy) { _, copied in
                    if !copied.isEmpty { session.copyOut() }
                }
                // A picture of a view saved from its menu: where it goes, in Files.
                .background {
                    Color.clear.fileExporter(
                        isPresented: Binding(get: { session.model.toSave != nil }, set: { if !$0 { session.model.toSave = nil } }),
                        document: PictureFile(path: session.model.toSave?.path ?? ""), contentType: .png,
                        defaultFilename: session.model.toSave?.name ?? "View.png"
                    ) { result in
                        if case .failure(let error) = result {
                            session.model.notice = "The picture couldn't be saved: \(error.localizedDescription)"
                        }
                        session.model.toSave = nil
                    }
                }
                // Add a loom: the sign-in in a sheet, with a core of its own (LOO-811).
                .sheet(isPresented: Binding(get: { looms.adding != nil }, set: { if !$0 { looms.cancelAdding() } })) {
                    if let adding = looms.adding {
                        AddLoomSheet().environment(adding).environment(looms)
                    }
                }
                .preferredColorScheme(appearance == .automatic ? nil : appearance == .dark ? .dark : .light)
        }
        .onChange(of: phase) { _, phase in
            switch phase {
            case .active:
                looms.active(true, returning: wasAway)
                wasAway = false
            case .background:
                looms.active(false, returning: false)
                wasAway = true
            default:
                break
            }
        }
    }
}

/// Add a loom: the sign-in screen in a sheet, signing in to a loom beside the ones the
/// phone has. It closes once the new loom is in, which comes on screen.
private struct AddLoomSheet: View {
    @Environment(Session.self) private var session
    @Environment(Looms.self) private var looms

    var body: some View {
        NavigationStack {
            SignInView(dir: session.dir, adding: true)
                .navigationTitle("Add a loom")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button("Cancel") { looms.cancelAdding() }
                    }
                }
        }
    }
}

/// What the system hands the app outside SwiftUI: the APNs token, and the answer to a
/// notification's Allow or Deny.
final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    @MainActor var looms: Looms? {
        didSet {
            guard looms != nil, let tap = waiting else { return }
            waiting = nil
            answer(tap.said, action: tap.action)
        }
    }

    func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        UNUserNotificationCenter.current().delegate = self
        Notifications.setUp()
        // Navigation titles in Geist, as the rest.
        let bar = UINavigationBar.appearance()
        if let title = UIFont(name: "Geist-SemiBold", size: 17), let large = UIFont(name: "Geist-SemiBold", size: Tokens.PhoneSize.hero) {
            bar.titleTextAttributes = [.font: UIFontMetrics(forTextStyle: .headline).scaledFont(for: title)]
            bar.largeTitleTextAttributes = [.font: UIFontMetrics(forTextStyle: .largeTitle).scaledFont(for: large)]
        }
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        MainActor.assumeIsolated { looms?.registered(pushToken: deviceToken) }
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        // Without the push entitlement (a build not signed with Elliot's team), there's no
        // token. Notifications still show while the app runs.
    }

    // Each completion handler is called on the main thread: called from another, as the async
    // forms of these did, UIKit stops the app, which crashed it on a tapped push.
    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                            withCompletionHandler completionHandler: @escaping @Sendable (UNNotificationPresentationOptions) -> Void) {
        DispatchQueue.main.async { completionHandler([.banner, .sound, .list]) }
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                            withCompletionHandler completionHandler: @escaping @Sendable () -> Void) {
        // One a core showed says its loom by folder; a push says its instance.
        let said = Said(response.notification.request.content.userInfo)
        let action = response.actionIdentifier
        DispatchQueue.main.async {
            MainActor.assumeIsolated { self.answer(said, action: action) }
            completionHandler()
        }
    }

    /// A notification tapped, or answered with Allow or Deny, before the app's screens are up,
    /// as when a push opens it: handled once they are.
    @MainActor private var waiting: (said: Said, action: String)?

    @MainActor private func answer(_ said: Said, action: String) {
        guard let looms else {
            waiting = (said, action)
            return
        }
        // Its loom, on screen for a tap; Allow and Deny answer it where it is.
        guard let session = action == UNNotificationDefaultActionIdentifier ? looms.opening(said) : looms.session(for: said) else { return }
        // A view's reminder tapped: its app open on its own, or its chat at its reply.
        if action == UNNotificationDefaultActionIdentifier, !said.view.isEmpty {
            if !said.app.isEmpty {
                session.showApp(said.app)
            } else if !said.message.isEmpty {
                session.model.openReminded(conversation: said.conversation, agent: said.agent, message: said.message)
            }
        }
        guard let call = said.call else { return }
        if action == Notifications.allowAction {
            session.send(session.model.approve(call, allow: true))
        } else if action == Notifications.denyAction {
            session.send(session.model.approve(call, allow: false))
        }
    }
}
