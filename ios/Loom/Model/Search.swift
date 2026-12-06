import Foundation

/// A message the agents list's search found (LOO-643), as the desktop's Ctrl+K has it
/// (desktop/src/model.rs, `Hit`): its agent, a person's message being its chat's agent's,
/// its chat, the words around the match with where the typed words are, whether the
/// person wrote it, and when.
struct MessageHit: Equatable, Sendable, Identifiable {
    var agent: String
    var conversation: String
    var message: String
    var snippet: String
    /// Where the matched words are in `snippet`, as character offsets and lengths.
    var marks: [Range<Int>]
    var person: Bool
    var at: Int

    var id: String { message }
}

extension Model {
    /// Searches every chat for `query` as it's typed (`messages.search`, protocol.md),
    /// 30 at most, best first. None while it's too short to search, which clears what was
    /// found.
    func searchMessages(_ query: String) -> JSON? {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard q.count >= 2 else {
            hits = []
            hitsFor = ""
            searchID = ""
            return nil
        }
        guard q != hitsFor || searchID.isEmpty else { return nil }
        let id = id("app.search")
        searchID = id
        hitsFor = q
        return ["t": "cmd", "id": JSON(id), "name": "messages.search", "args": ["query": JSON(q), "limit": 30]]
    }

    /// What `messages.search` found, for the newest search only; an older one's answer,
    /// come late, is passed over. Says whether `f` was one.
    func searchResult(_ f: JSON) -> Bool {
        let id = f["id"].text
        guard id.hasPrefix("app.search") else { return false }
        guard id == searchID else { return true }
        hits = f["error"].isNull ? hitsOf(f["value"]["results"].array) : []
        return true
    }

    /// The results as hits: each with its agent, a person's message being its chat's
    /// agent's, and only those of agents the person has.
    func hitsOf(_ results: [JSON]) -> [MessageHit] {
        results.compactMap { r in
            let m = r["message"]
            let conversation = m["conversation"].text
            let person = m["role"].text == "person"
            let agent = person ? conversations.first { $0.id == conversation }?.agent ?? "" : m["agent"].text
            guard self.agent(agent) != nil else { return nil }
            let (snippet, marks) = MessageHit.unmark(r["snippet"].text)
            return MessageHit(agent: agent, conversation: conversation, message: m["id"].text, snippet: snippet, marks: marks, person: person, at: m["at"].int ?? 0)
        }
    }

    /// A hit tapped: its agent's chat, at the message, as a reminder's tap opens it.
    func openHit(_ hit: MessageHit) {
        openReminded(conversation: hit.conversation, agent: hit.agent, message: hit.message)
    }
}

extension MessageHit {
    /// A snippet as the instance gives it, each matched word between U+0002 and U+0003:
    /// its words without the marks, and where the matched ones are.
    static func unmark(_ s: String) -> (String, [Range<Int>]) {
        var out = ""
        var marks: [Range<Int>] = []
        var start: Int?
        var n = 0
        for c in s {
            if c == "\u{2}" {
                start = n
            } else if c == "\u{3}" {
                if let a = start, n > a { marks.append(a..<n) }
                start = nil
            } else {
                out.append(c)
                n += 1
            }
        }
        return (out, marks)
    }
}
