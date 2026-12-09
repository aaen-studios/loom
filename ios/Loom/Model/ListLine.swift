import Foundation

// What the agents list says under each agent's and group chat's name, and the time at
// its end (ios/README.md, "Agents"): what it waits on or is doing, as the desktop's
// sidebar says it, or else its chat's newest message, as the core keeps it beside each
// conversation (`newest`, core/cache.calx), or else what it's for.

/// A conversation's newest message, the person's or an agent's, as the core lists it.
struct Newest: Equatable, Sendable {
    var role: String
    var at: Int
    /// For a message another agent sent (`message_agent`), its id.
    var from: String?
    /// For a reply in a group chat, its member.
    var agent: String?
    var text: String

    init(role: String, at: Int, from: String? = nil, agent: String? = nil, text: String) {
        self.role = role
        self.at = at
        self.from = from
        self.agent = agent
        self.text = text
    }

    init?(_ j: JSON) {
        guard !j.isNull, !j["role"].text.isEmpty else { return nil }
        role = j["role"].text
        at = j["at"].int ?? 0
        from = j["from"].string.flatMap { $0.hasPrefix("a_") ? $0 : nil }
        agent = j["agent"].string.flatMap { $0.isEmpty ? nil : $0 }
        text = j["text"].text
    }
}

/// The line under a name in the agents list.
struct ListLine: Equatable, Sendable {
    enum Kind: Equatable, Sendable {
        /// What it asks the person, by a warm dot.
        case waiting
        /// What it's doing now, in its colour.
        case working
        /// Its turn failed while its chat was shut.
        case failed
        /// Its chat's newest message.
        case said
        /// Nothing said yet: what it's for, or its program.
        case about
        /// What the person wrote in its chat and didn't send (Unsent.swift), after a pencil.
        case draft
    }

    var kind: Kind
    var text: String
    /// Who said it, before the words: "You", or a group chat's member or another agent.
    var by: String?
    /// When the newest message is from (Unix ms), for the time at the row's end.
    var at: Int?
}

extension Model {
    /// What the agents list says under `agent`'s name.
    func listLine(_ agent: Agent) -> ListLine {
        let newest = conversation(of: agent.id).flatMap { conversationRecord($0)?.newest }
        let at = newest?.at
        if let a = approvals.first(where: { a in runs.contains { $0.agent == agent.id && $0.id == a.run } }) {
            return ListLine(kind: .waiting, text: "Wants to \(a.title.prefix(1).lowercased())\(a.title.dropFirst())", at: at)
        }
        if let r = runs.first(where: { $0.agent == agent.id && !$0.quiet }) {
            let t = tools.last { $0.run == r.id && $0.status == nil }
            return ListLine(kind: .working, text: t.map { $0.doing.isEmpty ? $0.title : $0.doing } ?? "Thinking", at: at)
        }
        if mood(agent.id) == .failed { return ListLine(kind: .failed, text: "Couldn't finish", at: at) }
        if let d = draftLine(agent.id, at: at) { return d }
        if let n = newest, let said = said(n) {
            let by: String? = n.role == "person" ? (n.from.flatMap { self.agent($0)?.name } ?? "You") : nil
            return ListLine(kind: .said, text: said, by: by, at: n.at)
        }
        let about = Self.oneLine(agent.forLine)
        if !about.isEmpty { return ListLine(kind: .about, text: about) }
        let told = Self.oneLine(agent.instructions)
        if !told.isEmpty { return ListLine(kind: .about, text: told) }
        return ListLine(kind: .about, text: programTitle(agent.program))
    }

    /// What the agents list says under a group chat's name: its newest message, with who
    /// said it, or its members' names.
    func listLine(room: Room) -> ListLine {
        let newest = conversationRecord(room.id)?.newest
        if room.members.contains(where: { m in runs.contains { $0.conversation == room.id && $0.agent == m && !$0.quiet } }) {
            return ListLine(kind: .working, text: "Answering", at: newest?.at)
        }
        if let d = draftLine(Unsent.key(agent: "", thread: nil, room: room.id), at: newest?.at) { return d }
        if let n = newest, let said = said(n) {
            let by = n.role == "person" ? "You" : n.agent.flatMap { self.agent($0)?.name }
            return ListLine(kind: .said, text: said, by: by, at: n.at)
        }
        return ListLine(kind: .about, text: room.members.compactMap { self.agent($0)?.name }.joined(separator: ", "))
    }

    /// A chat's draft as its line (GitHub #676), its words and pieces as copying gives
    /// them, on one line; nil while it has none.
    private func draftLine(_ key: String, at: Int?) -> ListLine? {
        guard let d = unsent[key], !Unsent.blank(d.parts) else { return nil }
        let text = Self.oneLine(copiedText(d.parts))
        return text.isEmpty ? nil : ListLine(kind: .draft, text: text, by: "Draft", at: at)
    }

    /// A newest message's words on one line, or a file's name, or nil for neither.
    private func said(_ n: Newest) -> String? {
        let t = Self.oneLine(n.text)
        return t.isEmpty ? nil : t
    }

    nonisolated(unsafe) private static let linkRegex = try! NSRegularExpression(pattern: #"\[([^\]]*)\]\([^)]*\)"#)

    /// Words as one quiet line: the first lines that have words, joined, without
    /// Markdown's marks (headings, emphasis, code, quotes, list bullets, links' targets).
    static func oneLine(_ s: String) -> String {
        var lines: [String] = []
        var fenced = false
        for raw in s.split(separator: "\n", omittingEmptySubsequences: false) {
            var l = raw.trimmingCharacters(in: .whitespaces)
            if l.hasPrefix("```") { fenced.toggle(); continue }
            if fenced { continue }
            for mark in ["#", ">", "- ", "* ", "+ "] {
                while l.hasPrefix(mark) { l = String(l.dropFirst(mark.count)).trimmingCharacters(in: .whitespaces) }
            }
            if l.isEmpty { continue }
            lines.append(l)
            if lines.count == 3 { break }
        }
        var out = lines.joined(separator: " ")
        // [words](target) to words, then the emphasis and code marks.
        if out.contains("](") {
            let range = NSRange(out.startIndex..<out.endIndex, in: out)
            out = linkRegex.stringByReplacingMatches(in: out, range: range, withTemplate: "$1")
        }
        for mark in ["**", "__", "`", "~~"] { out = out.replacingOccurrences(of: mark, with: "") }
        return out.trimmingCharacters(in: .whitespaces)
    }

    /// When a row's newest message is from, as a chat list says it: the time today,
    /// Yesterday, the weekday within a week, else the date.
    static func listTime(_ ms: Int, now: Date = .now, calendar: Calendar = .current, locale: Locale = .current) -> String {
        let at = Date(timeIntervalSince1970: Double(ms) / 1000)
        if calendar.isDate(at, inSameDayAs: now) {
            return at.formatted(Date.FormatStyle(date: .omitted, time: .shortened, locale: locale, calendar: calendar, timeZone: calendar.timeZone))
        }
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: at), to: calendar.startOfDay(for: now)).day ?? 0
        if days == 1 { return "Yesterday" }
        if days > 1 && days < 7 {
            return at.formatted(Date.FormatStyle(locale: locale, calendar: calendar, timeZone: calendar.timeZone).weekday(.wide))
        }
        let sameYear = calendar.component(.year, from: at) == calendar.component(.year, from: now)
        var style = Date.FormatStyle(locale: locale, calendar: calendar, timeZone: calendar.timeZone).day().month(.abbreviated)
        if !sameYear { style = style.year() }
        return at.formatted(style)
    }
}
