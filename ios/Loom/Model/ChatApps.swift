import Foundation

// Asks from chat apps, Discord now (protocol.md, "Chat apps"; docs/integrations.md), as
// desktop/src/model.rs and chat_app_view.rs have them (LOO-709): where the person's own
// ask came from (`via`) and where its reply went (`sent_to`), someone else's ask as one
// line in the agent's chat (a `loom` message with a `chat` block), and their messages in
// the thread of the agent's it went in, `from` `discord:ID` with `outside`.

/// Where a message came from or went on a chat app: the app, the place's name
/// (`#mc-admins`, or `direct message`) and the message's link there.
struct Via: Equatable, Sendable {
    var app: String
    var place: String
    var url: String

    init?(_ v: JSON) {
        guard case .object = v else { return nil }
        app = v["app"].text
        place = v["place"].text
        url = v["url"].text
        if app.isEmpty && place.isEmpty { return nil }
    }

    /// The app's mark in Marks.xcassets (`mark-discord`), where the app has one.
    var mark: String? { app == "discord" ? "mark-discord" : nil }
}

/// Someone else's ask from a chat app, as its line in the agent's chat: who asked, where,
/// what, the thread of the agent's it went in, how it stands, and its link.
struct ChatLine: Equatable, Sendable {
    var app: String
    var place: String
    var from: String
    var name: String
    var text: String
    var conversation: String
    /// `working`, `waiting` (on the person's approval), `answered`, `failed` or `refused`
    /// (over the place's budget).
    var status: String
    var url: String
    /// The line's words from an instance that says no more.
    var fallback: String

    init?(_ b: JSON) {
        let c = b["chat"]
        guard case .object = c else {
            // Only its words, from an instance that sent nothing else.
            if b["text"].text.isEmpty { return nil }
            (app, place, from, name, text, conversation, status, url) = ("", "", "", "", "", "", "", "")
            fallback = b["text"].text
            return
        }
        app = c["app"].text
        place = c["place"].text
        from = c["from"]["id"].text
        name = c["from"]["name"].text
        text = c["text"].text
        conversation = c["conversation"].text
        status = c["status"].text
        url = c["url"].text
        fallback = b["text"].text
    }

    var via: Via? { Via(["app": JSON(app), "place": JSON(place), "url": JSON(url)]) }

    /// The line as the chat says it, thin and quiet: "Ola asked in #mc-admins", and how
    /// it stands, or the instance's own words for it.
    var words: (asked: String, status: String) {
        guard !name.isEmpty || !place.isEmpty else { return (fallback, "") }
        let who = name.isEmpty ? "Someone" : name
        let asked = place.isEmpty ? "\(who) asked" : "\(who) asked in \(place)"
        return (asked, ChatLine.said(status))
    }

    /// How an ask stands, in words.
    static func said(_ status: String) -> String {
        switch status {
        case "working": "Working"
        case "waiting": "Waiting on you"
        case "answered": "Answered"
        case "failed": "Couldn't answer"
        case "refused": "Over its budget"
        default: ""
        }
    }
}

/// Whether a message the core gives is a chat app's ask line, which the chat shows.
func isChatLine(_ m: JSON) -> Bool {
    m["role"].text == "loom" && m["blocks"].array.contains { $0["kind"].text == "chat" }
}

extension Message {
    /// Someone else's ask line, in the agent's chat.
    var chatLine: ChatLine? {
        role == "loom" ? blocks.lazy.compactMap(\.chat).first : nil
    }

    /// Someone else's message from a chat app, in a thread of the agent's: their name.
    var theirs: String? {
        isPerson && from == nil && outside != nil ? outside : nil
    }
}

extension Model {
    /// A chat app's ask line tapped: the thread of the agent's it went in, in the chat's
    /// place, with the way back, as a thread from its menu opens.
    func openAsk(_ line: ChatLine) {
        guard !line.conversation.isEmpty else { return }
        open(thread: line.conversation)
    }
}

/// The conversation and the instance a `loom://chat/CONVERSATION?i=INSTANCE` link names
/// (shared/open.calx, LOO-708), as the desktop's `single::chat_link` reads it: an id of
/// letters, digits and `_`, and 16 lowercase hex characters.
func chatLink(_ text: String) -> (conversation: String, instance: String)? {
    guard text.hasPrefix("loom://chat/") else { return nil }
    let rest = text.dropFirst("loom://chat/".count)
    let parts = rest.split(separator: "?", maxSplits: 1)
    guard parts.count == 2, parts[1].hasPrefix("i=") else { return nil }
    let conversation = String(parts[0])
    let instance = String(parts[1].dropFirst(2))
    let idOK = !conversation.isEmpty && conversation.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber || $0 == "_") }
    let printOK = instance.count == 16 && instance.allSatisfy { ("0"..."9").contains($0) || ("a"..."f").contains($0) }
    return idOK && printOK ? (conversation, instance) : nil
}

extension Model {
    /// A chat a link names, opened as a reminder opens it: its agent's chat, or the thread
    /// of the agent's beside it, or a group chat. Says so when it isn't in this loom.
    func openChat(_ conversation: String) {
        guard let c = conversations.first(where: { $0.id == conversation }) else {
            notice = "That chat isn't in this loom."
            return
        }
        if c.room != nil {
            openAgent = "room:" + conversation
            return
        }
        guard !c.agent.isEmpty else { return }
        // As a reminder's tap opens it (`openReminded`).
        open(thread: c.main || c.isChat ? nil : conversation)
        openAgent = c.agent
    }
}
