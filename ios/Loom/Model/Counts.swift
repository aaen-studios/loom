import Foundation

// Usage counts (docs/updates.md, "Usage counts"), as desktop/src/model/counts.rs keeps them:
// whether the instance sends loom.rip its daily counts, which its owner decides once,
// and what it sends. The instance keeps the choice and sends the reports, and says how
// they stand (`instance.counts`, and the `counts` frame when the choice changes or a
// report goes). `welcome`'s `counts_ask` says the owner hasn't answered, so the phone
// asks with a card at the top of the agent list.

/// One report: the bytes it is, the UTC day it counts, and when it went (or goes).
struct CountsReport: Equatable {
    var body = ""
    var day = ""
    /// Unix ms: when it went, for the last; when it goes at the earliest, for the next.
    var at = 0
    /// Whether loom.rip took it (the last only).
    var sent = false
    /// Why it didn't go, or "".
    var why = ""

    init?(_ j: JSON) {
        guard case .object = j else { return nil }
        body = j["body"].text
        day = j["day"].text
        at = j["at"].int ?? 0
        sent = j["sent"].bool == true
        why = j["why"].text
    }
}

struct CountsState: Equatable {
    /// What the owner said: yes, no, or nothing yet.
    var on: Bool?
    /// Whether this person may change it: the owner.
    var may = false
    var last: CountsReport?
    var next: CountsReport?
    /// The owner hasn't answered, so the phone asks.
    var ask = false

    /// The line under See exactly what's sent: when the last report went.
    var lastLine: String? {
        guard let last else { return nil }
        let when = lowerYesterday(When.time(last.at))
        return last.sent ? "Last sent \(when)" : "Last one didn't go \(when)"
    }

    /// What's sent's line under the last report: when it went, or why it didn't.
    var lastSaid: String {
        guard let last else { return "Nothing sent yet" }
        let when = lowerYesterday(When.time(last.at))
        if last.sent { return "Sent \(when) to loom.rip" }
        return last.why.isEmpty ? "Didn't go \(when)" : "Didn't go \(when): \(last.why)"
    }

    /// What's sent's line under the next report.
    func nextSaid(now: Date = .now) -> String {
        guard let next else { return "" }
        if on != true { return "Only sent if this is on" }
        if Double(next.at) <= now.timeIntervalSince1970 * 1000 { return "Going now" }
        return "Today's so far, sent after \(lowerYesterday(When.time(next.at)))"
    }
}

/// "Yesterday 14:05" in the middle of a line.
private func lowerYesterday(_ when: String) -> String {
    when.hasPrefix("Yesterday") ? "yesterday" + when.dropFirst("Yesterday".count) : when
}

/// The question, word for word, wherever it's asked.
let countsQuestion = "Help improve loom by sending anonymous daily counts?"
private let countsGet = "app.counts"
/// The command, which a server older than 0.7.1 doesn't have.
let countsCommand = "instance.counts"

extension Model {
    /// What `welcome` says: whether the owner still has to be asked.
    func countsWelcome(_ f: JSON) {
        counts.ask = f["counts_ask"].bool == true
    }

    /// How they stand, from `instance.counts`' answer or a `counts` frame.
    func countsCame(_ v: JSON) {
        var c = counts
        c.on = v["on"].bool
        c.may = v["may"].bool == true
        c.last = CountsReport(v["last"])
        c.next = CountsReport(v["next"])
        if c.on != nil { c.ask = false }
        counts = c
    }

    /// Asks how usage counts stand.
    func loadCounts() -> JSON {
        ["t": "cmd", "id": JSON(id(countsGet)), "name": JSON(countsCommand), "args": [:]]
    }

    /// The owner's yes or no. It shows at once, and the question goes.
    func setCounts(_ on: Bool) -> JSON {
        counts.on = on
        counts.ask = false
        return ["t": "cmd", "id": JSON(id(countsGet)), "name": JSON(countsCommand), "args": ["on": JSON(on)]]
    }

    func countsFrame(_ f: JSON) -> Bool {
        guard f["t"].text == "counts" else { return false }
        countsCame(f)
        return true
    }

    func countsResult(_ f: JSON) -> Bool {
        guard f["id"].text.hasPrefix(countsGet) else { return false }
        if lacksCommand(countsCommand, f) {
            // An older server: Settings leaves Usage counts out, quietly.
        } else if f["error"].isNull {
            countsCame(f["value"])
        } else {
            notice = f["error"]["message"].text
        }
        return true
    }

    /// Whether Settings shows Usage counts: not on a server without them.
    var showsCounts: Bool { hasCommand(countsCommand) }
}
