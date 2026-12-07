import Foundation

// What the person wrote in a chat and didn't send, kept as that chat's draft (docs/chat.md,
// "What isn't sent yet"), as desktop/src/app.rs keeps its `drafts`: put back in its composer when
// the chat opens again. Its words and pieces and what it replies to are kept in the loom's
// folder too (`Session.keepDrafts`), so a draft is there after the app was closed. The files
// attached go with their chat while the app runs.

/// A chat's draft: its words and pieces as the composer has them, what it replies to, and
/// the files attached to it.
struct Unsent: Equatable, Sendable {
    var parts: [Either] = []
    var replying: ReplyTo?
    var files: [Attachment] = []

    /// Whether its words are only spaces and it has no piece.
    static func blank(_ parts: [Either]) -> Bool {
        parts.allSatisfy { part in
            if case .words(let w) = part { return w.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
            return false
        }
    }

    /// Whether there's nothing in it to keep.
    var isEmpty: Bool { Unsent.blank(parts) && replying == nil && files.isEmpty }

    /// Which chat a composer writes in, as its draft's key: a group chat as `room:` and its
    /// conversation, a thread beside an agent's chat as `agent/thread`, and the agent's own
    /// chat by the agent's id.
    static func key(agent: String, thread: String?, room: String?) -> String {
        if let room { return "room:" + room }
        if let thread { return agent + "/" + thread }
        return agent
    }

    // MARK: In the loom's folder

    private struct Saved: Codable {
        var drafts: [String: Kept]
    }

    private struct Kept: Codable {
        var parts: [Either]
        var reply: Reply?
    }

    /// What a draft replies to, without the original's files.
    private struct Reply: Codable {
        var message: String
        var role: String
        var agent: String
        var from: String
        var text: String
        var part: Bool
        var ask: Bool
    }

    /// The drafts as the loom's folder keeps them: each one's words and pieces, but for its
    /// files, and what it replies to. A draft left with only files isn't kept.
    static func saved(_ all: [String: Unsent]) -> Data {
        var kept: [String: Kept] = [:]
        for (key, d) in all {
            let parts = d.parts.filter { part in
                if case .piece(let p) = part { return !p.id.hasPrefix(PieceKind.attach) }
                return true
            }
            let reply = d.replying.map { Reply(message: $0.message, role: $0.role, agent: $0.agent, from: $0.from, text: $0.text, part: $0.part, ask: $0.ask) }
            if Unsent.blank(parts) && reply == nil { continue }
            kept[key] = Kept(parts: parts, reply: reply)
        }
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        return (try? encoder.encode(Saved(drafts: kept))) ?? Data()
    }

    /// The drafts the loom's folder kept, or none when it kept none it can read.
    static func read(_ data: Data) -> [String: Unsent] {
        guard let saved = try? JSONDecoder().decode(Saved.self, from: data) else { return [:] }
        return saved.drafts.mapValues { k in
            Unsent(parts: k.parts, replying: k.reply.map { ReplyTo(message: $0.message, role: $0.role, agent: $0.agent, from: $0.from, text: $0.text, part: $0.part, ask: $0.ask) })
        }
    }
}

extension Model {
    /// The chat the composer writes in now, as its draft's key, while one is open.
    var unsentKey: String? {
        if let room { return Unsent.key(agent: "", thread: nil, room: room) }
        guard let selected else { return nil }
        return Unsent.key(agent: selected, thread: thread, room: nil)
    }

    /// Once another chat is open, keeps the files and the reply of the one left with its
    /// draft, and gives the composer the ones kept with this one's, as desktop/src/app.rs's
    /// `swap_draft`. Its words come back as its composer opens (`unsentParts`).
    func swapUnsent() {
        let now = unsentKey
        guard now != unsentFor else { return }
        if let left = unsentFor {
            var d = unsent[left] ?? Unsent()
            d.files = attachments
            d.replying = replying
            unsent[left] = d.isEmpty ? nil : d
        }
        let d = now.flatMap { unsent[$0] }
        attachments = d?.files ?? []
        dropped = []
        replying = d?.replying
        if let now, var kept = unsent[now] {
            kept.files = []
            kept.replying = nil
            unsent[now] = kept.isEmpty ? nil : kept
        }
        unsentFor = now
        unsentChanged = true
    }

    /// The words and pieces of chat `key`'s draft, for its composer as it opens: a file's
    /// piece only while the file is still attached.
    func unsentParts(_ key: String) -> [Either] {
        let parts = unsent[key]?.parts ?? []
        return parts.filter { part in
            guard case .piece(let p) = part, p.id.hasPrefix(PieceKind.attach) else { return true }
            let id = String(p.id.dropFirst(PieceKind.attach.count))
            return key == unsentFor && attachments.contains { $0.id == id }
        }
    }

    /// The words and pieces in chat `key`'s composer now, kept as its draft.
    func keepUnsent(_ key: String, parts: [Either]) {
        let blank = Unsent.blank(parts)
        if var d = unsent[key] {
            guard d.parts != parts else { return }
            d.parts = blank ? [] : parts
            unsent[key] = d.isEmpty ? nil : d
        } else {
            guard !blank else { return }
            unsent[key] = Unsent(parts: parts)
        }
        unsentChanged = true
    }

    /// Every draft as it is now, with the open chat's reply, which the composer has.
    var unsentNow: [String: Unsent] {
        var all = unsent
        if let open = unsentFor, replying != nil || !attachments.isEmpty {
            var d = all[open] ?? Unsent()
            d.replying = replying
            d.files = attachments
            all[open] = d
        }
        return all
    }

    /// A file that went up, or didn't, while it waits in a chat that was left: kept with it.
    /// Whether it was one.
    func parkedFileCame(_ id: String, file: FileRef?, error: String?) -> Bool {
        for (key, d) in unsent {
            guard let i = d.files.firstIndex(where: { $0.id == id }) else { continue }
            var d = d
            if let file { d.files[i].file = file } else { d.files[i].error = error ?? "It didn't go up." }
            unsent[key] = d
            return true
        }
        return false
    }
}
