import Foundation

// The agents list's sample: each conversation's `newest`, as core/cache.calx's
// CONVERSATIONS gives it, and with `-many`, a list shaped as a person's with seven
// agents: one pinned, two secluded, one working, one waiting, two unread, and times
// from minutes ago to last week.

extension Sample {
    /// Conversation `c` with its newest message, the person's or an agent's, not one
    /// deleted, as the core lists it.
    static func withNewest(_ c: JSON, _ messages: [JSON]) -> JSON {
        guard case .object(var o) = c else { return c }
        let newest = messages.enumerated()
            .filter { ["agent", "person"].contains($0.element["role"].text) && $0.element["deleted"].isNull }
            .max { ($0.element["at"].int ?? 0, $0.offset) < ($1.element["at"].int ?? 0, $1.offset) }?.element
        guard let m = newest else {
            o["newest"] = nil
            return .object(o)
        }
        let blocks = m["blocks"].array
        let words = blocks.enumerated().filter { $0.element["kind"].text == "text" && $0.element["parent"].isNull && !$0.element["text"].text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
            .max { ($0.element["answer"].bool == true ? 1 : 0, $0.offset) < ($1.element["answer"].bool == true ? 1 : 0, $1.offset) }?.element["text"].text
        let file = blocks.first { $0["kind"].text == "file" }?["name"].string
        o["newest"] = ["role": m["role"], "at": m["at"], "from": m["from"], "agent": m["routed"]["agent"],
                       "text": JSON(String((words ?? file ?? "").utf8.prefix(300)) ?? "")]
        return .object(o)
    }

    /// `-many`: the sample's list as a person with seven agents has it.
    static func many(agents: inout [JSON], conversations: inout [JSON], messages: inout [String: [JSON]], groups: inout [JSON]) {
        func set(_ j: JSON, _ changes: [String: JSON]) -> JSON {
            guard case .object(var o) = j else { return j }
            for (k, v) in changes { o[k] = v }
            return .object(o)
        }
        agents = agents.map { a in
            switch a["id"].text {
            case "a_1": return set(a, ["pinned": nil, "for": "Builds loom and writes its release notes."])
            case "a_3": return set(a, ["pinned": nil, "private": true])
            case "a_4": return set(a, ["group": nil])
            default: return a
            }
        }
        agents.insert(["id": "a_9", "name": "Casper", "color": "coral", "acp_agent": "claude", "permission": "ask", "pinned": 1795187000000,
                       "for": "Plans the week, the calendar and the mail."], at: 0)
        agents += [
            ["id": "a_7", "name": "Ledger", "color": "gold", "shape": "Otto", "acp_agent": "claude", "permission": "ask", "private": true,
             "for": "Keeps the money: bills, the budget and receipts."],
            ["id": "a_8", "name": "Scout", "color": "teal", "acp_agent": "claude", "permission": "auto",
             "for": "Looks things up on the web and sums them up."],
        ]
        groups = []
        let now = Sample.now()
        let min = 60_000, hour = 3_600_000, day = 86_400_000
        messages["c_9"] = [
            ["id": "msg_90", "conversation": "c_9", "role": "person", "from": "d_4", "at": 0, "blocks": [["kind": "text", "text": "Can you move the dentist to Thursday?"]]],
            ["id": "msg_91", "conversation": "c_9", "role": "agent", "at": 1, "blocks": [["kind": "text", "text": "Done: Thursday at 10:30 with Dr Holm. I told Ola you'll be late to standup.", "answer": true]]],
        ]
        messages["c_7"] = [
            ["id": "msg_70", "conversation": "c_7", "role": "agent", "at": 0, "blocks": [["kind": "text", "text": "The electricity bill is 1 284 kr, due Friday. Pay it from the shared account?", "answer": true]]],
        ]
        messages["c_8"] = [
            ["id": "msg_80", "conversation": "c_8", "role": "person", "from": "d_4", "at": 0, "blocks": [["kind": "text", "text": "Find a quiet 27\" monitor under 4 000 kr"]]],
            ["id": "msg_81", "conversation": "c_8", "role": "agent", "at": 1, "blocks": [["kind": "text", "text": "Three fit. The **Dell U2724D** is the best of them, at 3 790 kr.", "answer": true]]],
        ]
        // When each chat's newest message is from, and whether it's read.
        let cal = Calendar.current
        let yesterdayDate = cal.date(byAdding: .day, value: -1, to: Date(timeIntervalSince1970: Double(now) / 1000)) ?? Date(timeIntervalSince1970: Double(now - day) / 1000)
        let yesterday = Int(yesterdayDate.timeIntervalSince1970 * 1000)
        let when: [String: (Int, Bool)] = [
            "c_9": (now - 4 * min, false), "c_1": (now - 52 * min, true), "c_2": (now - 3 * hour, true),
            "c_3": (yesterday, false), "c_4": (now - 2 * day - 5 * hour, true), "c_7": (now - 4 * day, true),
            "c_8": (now - 9 * day, true), "c_5": (now - 2 * day - 6 * hour, true),
        ]
        for (id, (at, read)) in when {
            let ms = messages[id] ?? []
            let newest = ms.compactMap { $0["at"].int }.max() ?? 0
            messages[id] = ms.map { m in set(m, ["at": JSON(at - (newest - (m["at"].int ?? 0)) * (newest > 10 ? 1 : min))]) }
        }
        conversations = conversations.filter { $0["room"].isNull }.map { c in
            guard let (at, read) = when[c["id"].text] else { return c }
            return set(c, ["at": JSON(at), "last": JSON(at), "replied": JSON(at), "read": JSON(read ? at : at - 1)])
        }
        for (id, agent) in [("c_9", "a_9"), ("c_7", "a_7"), ("c_8", "a_8")] {
            let (at, read) = when[id]!
            conversations.append(["id": JSON(id), "agent": JSON(agent), "title": "", "main": true, "at": JSON(at), "last": JSON(at), "replied": JSON(at), "read": JSON(read ? at : at - 1)])
        }
    }
}
