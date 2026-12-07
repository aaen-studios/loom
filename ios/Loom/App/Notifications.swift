import UIKit
import UserNotifications

/// Notifications: the ones the core asks for while the app runs (`core.notify`), and the
/// place push lands once the instance sends it (LOO-47). An approval comes with Allow and
/// Deny, answered without opening the app.
enum Notifications {
    static let approvalCategory = "approval"
    static let allowAction = "allow"
    static let denyAction = "deny"

    /// What the person chose, without asking.
    static func status() async -> UNAuthorizationStatus {
        await UNUserNotificationCenter.current().notificationSettings().authorizationStatus
    }

    /// Asks for permission, and on a yes, registers with APNs for a device token, which
    /// the app delegate hands the session.
    @MainActor
    static func ask() async -> Bool {
        let center = UNUserNotificationCenter.current()
        let yes = (try? await center.requestAuthorization(options: [.alert, .sound, .badge])) ?? false
        if yes {
            UIApplication.shared.registerForRemoteNotifications()
        }
        return yes
    }

    /// Registers with APNs on each launch while notifications are allowed, since the token
    /// can change and a phone that allowed them before never taps Turn on again.
    @MainActor
    static func registerIfAllowed() async {
        switch await status() {
        case .authorized, .provisional, .ephemeral:
            UIApplication.shared.registerForRemoteNotifications()
        default:
            break
        }
    }

    /// The categories, with Allow and Deny on an approval.
    static func setUp() {
        let allow = UNNotificationAction(identifier: allowAction, title: "Allow", options: [.authenticationRequired])
        let deny = UNNotificationAction(identifier: denyAction, title: "Deny", options: [.destructive])
        let approval = UNNotificationCategory(identifier: approvalCategory, actions: [allow, deny], intentIdentifiers: [])
        UNUserNotificationCenter.current().setNotificationCategories([approval])
    }

    /// Shows what the core of the loom in `loom` (its folder) said is worth a
    /// notification. While the phone has several looms, `label` names it first, and a tap
    /// opens that loom (`Looms`).
    static func show(_ f: JSON, loom: String = "", label: String? = nil) {
        let content = UNMutableNotificationContent()
        content.title = titled(f["title"].text, label: label)
        content.body = f["body"].text
        content.sound = Sounds.notification(f["sound"].text)
        content.threadIdentifier = loom.isEmpty ? f["agent"].text : "\(loom)/\(f["agent"].text)"
        var info: [String: String] = ["agent": f["agent"].text, "conversation": f["conversation"].text, "loom": loom]
        // A view's reminder: the reply it's in, or the app it's of, which a tap opens.
        for k in ["message", "view", "app"] where !f[k].text.isEmpty { info[k] = f[k].text }
        if f["kind"].text == "approval.needed", let call = f["call"].string {
            content.categoryIdentifier = approvalCategory
            info["call"] = call
        }
        content.userInfo = info
        // The core's tag, so `core.unnotify` takes it back once it's read or answered.
        let tag = f["tag"].text
        let request = UNNotificationRequest(identifier: tag.isEmpty ? UUID().uuidString : tag, content: content, trigger: nil)
        UNUserNotificationCenter.current().add(request)
    }

    /// A notification's title, with the loom it's from first while the phone has several:
    /// "work · Ops".
    static func titled(_ title: String, label: String?) -> String {
        guard let label, !label.isEmpty else { return title }
        return title.isEmpty ? label : "\(label) · \(title)"
    }

    /// Takes back what the core of the loom in `loom` says is read or answered
    /// (`core.unnotify`): the ones it showed by their tags, and with a `conversation` read
    /// through, every one about it from that loom, those that came by push too. A push
    /// names its loom by `instance`, which `instance` is for the loom, once known.
    static func withdraw(_ f: JSON, loom: String = "", instance: String? = nil) {
        let tags = f["tags"].array.map(\.text)
        let conversation = f["conversation"].text
        guard !conversation.isEmpty else {
            UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: tags)
            return
        }
        UNUserNotificationCenter.current().getDeliveredNotifications { delivered in
            let about = delivered.filter { n in
                let said = Said(n.request.content.userInfo)
                return said.conversation == conversation && said.from(loom: loom, instance: instance)
            }.map(\.request.identifier)
            UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: tags + about)
        }
    }
}

/// What a notification says of where it's from and what it opens: one the core showed
/// has it at the top of its `userInfo`, and a push under `loom`.
struct Said {
    var agent = ""
    var conversation = ""
    var message = ""
    var view = ""
    var app = ""
    var call: String?
    /// The folder of the loom whose core showed it, or "" for the first.
    var loom = ""
    /// Which instance a push came from, as `loom://chat` links name it (protocol.md,
    /// "Push"); empty from an instance before 0.7.4, or for one the core showed.
    var instance = ""
    /// Whether it came by push rather than from a core.
    var pushed = false

    init(_ info: [AnyHashable: Any]) {
        let pushed = info["loom"] as? [String: Any]
        self.pushed = pushed != nil
        let said = { (k: String) in info[k] as? String ?? pushed?[k] as? String ?? "" }
        agent = said("agent")
        conversation = said("conversation")
        message = said("message")
        view = said("view")
        app = said("app")
        call = said("call").isEmpty ? nil : said("call")
        loom = info["loom"] as? String ?? ""
        instance = pushed?["instance"] as? String ?? ""
    }

    /// Whether it's from the loom in folder `loom`, whose instance is `instance` once its
    /// core knows it. A push from an instance that doesn't say which is the first loom's.
    func from(loom: String, instance: String?) -> Bool {
        if !pushed { return self.loom == loom }
        if self.instance.isEmpty { return loom.isEmpty }
        return self.instance == instance
    }
}
