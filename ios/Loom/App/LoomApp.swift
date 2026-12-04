import SwiftUI
import UniformTypeIdentifiers
import UserNotifications

@main
struct LoomApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @State private var session = Session()
    @Environment(\.scenePhase) private var phase
    @State private var wasAway = false

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(session)
                .onAppear {
                    delegate.session = session
                    #if DEBUG
                    FrameMeter.shared.start()
                    #endif
                }
                .onOpenURL { session.opened($0) }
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
        }
        .onChange(of: phase) { _, phase in
            switch phase {
            case .active:
                session.active(true, returning: wasAway)
                wasAway = false
            case .background:
                session.active(false, returning: false)
                wasAway = true
            default:
                break
            }
        }
    }
}

/// What the system hands the app outside SwiftUI: the APNs token, and the answer to a
/// notification's Allow or Deny.
final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    @MainActor var session: Session?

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
        MainActor.assumeIsolated { session?.registered(pushToken: deviceToken) }
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        // Without the push entitlement (a build not signed with Elliot's team), there's no
        // token. Notifications still show while the app runs.
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        [.banner, .sound, .list]
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        // One the core showed has `call` itself; a push has it under `loom`.
        let info = response.notification.request.content.userInfo
        let said = { (k: String) in info[k] as? String ?? (info["loom"] as? [String: Any])?[k] as? String ?? "" }
        let call = said("call").isEmpty ? nil : said("call")
        let (agent, message, view, app) = (said("agent"), said("message"), said("view"), said("app"))
        let conversation = said("conversation")
        let action = response.actionIdentifier
        await MainActor.run {
            guard let session else { return }
            // A view's reminder tapped: its app open on its own, or its chat at its reply.
            if action == UNNotificationDefaultActionIdentifier, !view.isEmpty {
                if !app.isEmpty {
                    session.showApp(app)
                } else if !message.isEmpty {
                    session.model.openReminded(conversation: conversation, agent: agent, message: message)
                }
            }
            guard let call else { return }
            if action == Notifications.allowAction {
                session.send(session.model.approve(call, allow: true))
            } else if action == Notifications.denyAction {
                session.send(session.model.approve(call, allow: false))
            }
        }
    }
}
