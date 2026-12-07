import UserNotifications

#if LOOM_CORE
import LoomCore
#endif

/// Opens a push that came through the push relay (docs/notifications.md, "The push relay"):
/// APNs carries only "Something new", with the notification the instance made sealed for
/// this phone's box key in `sealed`. The core opens it with the key it keeps in the
/// keychain group the app shares with this extension, and it shows in place of the outer
/// one. One that doesn't open shows as it came.
final class NotificationService: UNNotificationServiceExtension {
    nonisolated(unsafe) private var handler: ((UNNotificationContent) -> Void)?
    nonisolated(unsafe) private var outer: UNNotificationContent?

    override func didReceive(_ request: UNNotificationRequest, withContentHandler contentHandler: @escaping (UNNotificationContent) -> Void) {
        handler = contentHandler
        outer = request.content
        let content = Opened.content(request.content) ?? request.content
        handler = nil
        contentHandler(content)
    }

    /// Out of time: the outer notification, as it came.
    override func serviceExtensionTimeWillExpire() {
        if let handler, let outer { handler(outer) }
        handler = nil
    }
}

enum Opened {
    /// The notification the instance made, from `outer`'s `sealed`, or nil.
    static func content(_ outer: UNNotificationContent) -> UNNotificationContent? {
        guard let sealed = outer.userInfo["sealed"] as? String, let made = open(sealed),
              let aps = made["aps"] as? [String: Any] else { return nil }
        let content = UNMutableNotificationContent()
        if let alert = aps["alert"] as? [String: Any] {
            content.title = alert["title"] as? String ?? ""
            content.subtitle = alert["subtitle"] as? String ?? ""
            content.body = alert["body"] as? String ?? ""
        } else if let alert = aps["alert"] as? String {
            content.body = alert
        }
        content.sound = outer.sound
        content.threadIdentifier = aps["thread-id"] as? String ?? outer.threadIdentifier
        content.categoryIdentifier = aps["category"] as? String ?? outer.categoryIdentifier
        // What the app reads when it's tapped (Said), as a push straight from APNs has it.
        var info = made
        info.removeValue(forKey: "aps")
        content.userInfo = info
        return content
    }

    /// The JSON `loom_push_open` gives for `sealed`, or nil when it doesn't open.
    static func open(_ sealed: String) -> [String: Any]? {
        #if LOOM_CORE
        _ = runtime
        final class Got { var data = Data() }
        let got = Got()
        let ctx = Unmanaged.passRetained(got)
        defer { ctx.release() }
        let text = Array(sealed.utf8)
        // The credential store's service the app's core keeps the box key under (core/lib.calx, KEYRING).
        let service = Array("loom".utf8)
        let opened = service.withUnsafeBufferPointer { svc in
            text.withUnsafeBufferPointer { buf in
                loom_push_open(svc.baseAddress, svc.count, buf.baseAddress, buf.count, { json, len, ctx in
                    guard let json, let ctx else { return }
                    Unmanaged<Got>.fromOpaque(UnsafeRawPointer(ctx)).takeUnretainedValue().data = Data(bytes: json, count: len)
                }, ctx.toOpaque().assumingMemoryBound(to: UInt8.self))
            }
        }
        guard opened else { return nil }
        return (try? JSONSerialization.jsonObject(with: got.data)) as? [String: Any]
        #else
        return nil
        #endif
    }

    #if LOOM_CORE
    /// The Calx runtime starts once a process (docs/architecture.md, "The core's C boundary").
    private static let runtime: Void = calx_init()
    #endif
}
