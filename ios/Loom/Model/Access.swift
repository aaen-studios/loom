import Foundation

// Access a tool of loom's lacks, on a card (docs/agents-that-do-things.md, "Access on a
// card"; protocol.md, "Access on a card"): loom's `access` card in the agent's reply, for a
// device's tool that's off or the commands on a host it reaches. Its call waits for the
// person's answer, `access.answer`: Allow, Ask each time or Not now. Only the device the
// tool is on can say yes, so another device has Not now alone. The card is updated in
// place once it's answered or its turn ends, and keeps one quiet line.

/// The id an access card's answer goes as, before its call.
let accessAnswer = "app.access_answer:"

/// One of an access card's buttons.
enum AccessAction: String, CaseIterable {
    case allow
    case ask
    /// Just this file, on a folder's card (LOO-804).
    case once
    case notNow = "not_now"

    var label: String {
        switch self {
        case .allow: "Allow"
        case .ask: "Ask each time"
        case .once: "Just this file"
        case .notNow: "Not now"
        }
    }
}

/// What an access card asks for: the device that answers it, the tool or host, and the
/// line where Allow means more than it says.
struct AccessAsk: Equatable, Sendable {
    var kind: String
    var device: String
    var deviceName: String
    var host: String
    var tool: String
    var note: String
    /// A folder's card's folder, as the person reads it (`~/Documents/Invoices`).
    var folder: String
    /// Whether this device is the one that answers it with a yes, as the model works out.
    var here = false

    init(_ c: JSON) {
        kind = c["kind"].text
        device = c["device"].text
        deviceName = c["device_name"].text
        host = c["host"].text
        tool = c["tool"].text
        note = c["note"].text
        folder = c["folder"].text
    }
}

extension Card {
    /// An access card's buttons, the main one first: each it offers on the device that
    /// answers it, and on any other Not now alone.
    var accessActions: [AccessAction] {
        let all = actions.compactMap(AccessAction.init(rawValue:))
        return access?.here == true ? all : all.filter { $0 == .notNow }
    }

    /// An answered access card's line: how it was answered, and its icon.
    var accessDone: (icon: String, how: String) {
        switch state {
        case "allowed": ("checkmark", "Allowed")
        case "ask": ("checkmark", "Asks each time")
        case "once": ("checkmark", "Just this file")
        case "declined": ("xmark", "Not now")
        default: ("xmark", "Closed")
        }
    }
}

extension Model {
    /// An answer on access card `card`, with the card's device, tool and host, which this
    /// device's core reads when the card is for one of its own tools.
    func answerAccess(_ card: Card, _ answer: AccessAction) -> JSON {
        let a = card.access ?? AccessAsk(.null)
        accessErrors[card.call] = nil
        accessSending.insert(card.call)
        return ["t": "cmd", "id": JSON("\(accessAnswer)\(card.call)"), "name": "access.answer",
                "args": ["call": JSON(card.call), "answer": JSON(answer.rawValue), "device": JSON(a.device), "tool": JSON(a.tool), "host": JSON(a.host)]]
    }

    /// The answer's result: the card's own frame says how it stands, and a refusal shows
    /// on the card, which keeps its buttons.
    func takeAccessAnswer(_ id: String, error: String?) {
        let call = String(id.dropFirst(accessAnswer.count))
        accessSending.remove(call)
        if let error { accessErrors[call] = error }
    }
}
