import Foundation

// Loom's card under a reply where a group chat member went on on its backup program
// (docs/agents-that-do-things.md, "A backup brain"), as desktop/src/model/member_backup.rs works it out. While
// the member is there, its thread and name, that it's on its backup in this group chat
// now, and Move back (`conversation.move` with the group chat, the member as `agent` and
// the program it was on). Once the member is moved, from the card or any other way, or
// leaves the group chat or is deleted, the instance says so on the card
// (`message.updated`), and it's one quiet line with no button.

/// The id Move back's command goes as, before the card's id.
let memberBackAnswer = "app.member_back:"

/// What a member's backup card says now.
enum MemberBackupShown: Equatable {
    /// On its backup: the member's name, the rest of the title after it, the program it
    /// was on, whether Move back is on its way, and what the instance said to one it
    /// refused.
    case on(name: String, rest: String, from: String, going: Bool, error: String)
    /// Done with: what happened, in one line.
    case done(String)
}

/// Whether a stored message is a member's backup card: a `loom` message with a
/// `member_backup` card.
func isMemberBackupLine(_ m: JSON) -> Bool {
    m["role"].text == "loom" && m["blocks"].array.contains { $0["kind"].text == "card" && $0["card"]["type"].text == "member_backup" }
}

/// Move back's label: "Move Bob back to Claude Code", or while it's on its way, "Moving
/// Bob back…".
func memberBackLabel(_ name: String, from: String, going: Bool) -> String {
    going ? "Moving \(name) back…" : "Move \(name) back to \(from)"
}

extension Message {
    /// The member_backup card this message is, when it's one.
    var memberBackup: Card? {
        guard role == "loom" else { return nil }
        return blocks.lazy.compactMap(\.card).first { $0.type == "member_backup" }
    }
}

extension Model {
    /// What member backup card `c` says now.
    func memberBackupShown(_ c: Card) -> MemberBackupShown {
        guard c.state == "backup" else { return .done(c.said) }
        var rest = c.title
        if rest.hasPrefix(c.name) { rest = String(rest.dropFirst(c.name.count)).trimmingCharacters(in: .whitespaces) }
        return .on(name: c.name, rest: rest, from: c.fromName, going: memberBackSending.contains(c.id), error: memberBackErrors[c.id] ?? "")
    }

    /// Move back, on card `c`: its member goes back to the program it was on, in its group
    /// chat.
    func moveMemberBack(_ c: Card) -> JSON {
        memberBackErrors[c.id] = nil
        memberBackSending.insert(c.id)
        return ["t": "cmd", "id": JSON("\(memberBackAnswer)\(c.id)"), "name": "conversation.move",
                "args": ["conversation": JSON(c.room), "agent": JSON(c.agent), "program": JSON(c.from)]]
    }

    /// Move back's answer: the card's own message.updated says what happened, and a
    /// refusal shows on the card, which keeps its button.
    func takeMemberBackAnswer(_ id: String, error: String?) {
        let card = String(id.dropFirst(memberBackAnswer.count))
        memberBackSending.remove(card)
        if let error { memberBackErrors[card] = error }
    }
}
