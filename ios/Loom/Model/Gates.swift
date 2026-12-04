import Foundation

// A routine's ready-made gate as the routine's page edits it (docs/routines.md, "Routines";
// protocol.md, `routine.put`): new mail, new items from a tool, a page that changes, or
// GitHub issues and pull requests; and what a routine will cost, as the instance works it
// out (`estimate`, on `routine.list` and `routine.next`). As desktop/src/model/gates.rs
// has them: the instance checks a gate and says what's wrong with one, and this only keeps
// what's picked and typed.

/// The kinds of ready-made gate, as `kind` names them, and their words in Wake when.
let readyGateKinds: [(String, String)] = [
    ("mail", "New mail"),
    ("items", "New items from a tool"),
    ("url", "A page changes"),
    ("github", "GitHub issues or PRs"),
]

/// A ready-made gate: its kind ("" while none is picked) and each kind's fields, as picked
/// and typed. `args` is the items tool's arguments as JSON text. `account` and `id` aren't
/// on the page, and stay as the gate had them.
struct ReadyGate: Equatable, Sendable {
    var kind = ""
    var server = ""
    var mailbox = "gmail"
    var query = ""
    var account = ""
    var wake = "new"
    var tool = ""
    var args = ""
    var path = ""
    var id = ""
    var url = ""
    var find = ""
    var repo = ""
    var what = "both"
    /// The gate as the instance kept it, so a field the page doesn't know goes back as it
    /// came; and its arguments as they came, while `args` is still their text.
    var kept: [String: JSON] = [:]
    private var keptArgs: JSON = .null

    init() {}

    /// A routine's gate as `routine.list` gives it, when it's a ready-made one.
    init?(_ g: JSON) {
        guard case .object(let o) = g, !g["kind"].text.isEmpty else { return nil }
        kind = g["kind"].text
        server = g["server"].text
        mailbox = g["mailbox"].text.isEmpty ? "gmail" : g["mailbox"].text
        query = g["query"].text
        account = g["account"].text
        wake = g["wake"].text.isEmpty ? "new" : g["wake"].text
        tool = g["tool"].text
        if case .object(let a) = g["args"], !a.isEmpty {
            args = String(decoding: g["args"].encoded, as: UTF8.self)
            keptArgs = g["args"]
        }
        path = g["path"].text
        id = g["id"].text
        url = g["url"].text
        find = g["find"].text
        repo = g["repo"].text
        what = g["what"].text.isEmpty ? "both" : g["what"].text
        kept = o
        kept.removeValue(forKey: "timeout")
    }

    /// The choices its Wakes for has, for its kind: each value and its words.
    var wakes: [(String, String)] {
        switch kind {
        case "mail": [("new", "Mail it hasn't seen"), ("any", "Any that match")]
        case "items": [("new", "New items"), ("any", "Any there are"), ("changed", "Any change")]
        default: []
        }
    }

    /// Picks Wake when's `kind`: Wakes for goes back to new where the kind has no such
    /// choice.
    mutating func pick(kind k: String) {
        kind = k
        if !wakes.isEmpty && !wakes.contains(where: { $0.0 == wake }) { wake = "new" }
    }

    /// Why it can't be sent as typed: arguments that aren't a JSON object.
    var missing: String? {
        kind == "items" && argsJSON == nil ? "Write the tool's arguments as a JSON object." : nil
    }

    /// The items tool's arguments as typed: `{}` for none, nil for what isn't an object.
    /// Text the person hasn't changed goes back as it came.
    private var argsJSON: JSON? {
        let typed = args.trimmingCharacters(in: .whitespacesAndNewlines)
        if typed.isEmpty { return [:] }
        if !keptArgs.isNull && args == String(decoding: keptArgs.encoded, as: UTF8.self) { return keptArgs }
        guard let v = try? JSON(parsing: Data(typed.utf8)), case .object = v else { return nil }
        return v
    }

    /// It as `routine.put`, `routine.test` and `routine.next` take it, with the seconds it
    /// may take (0 for the instance's default), its optional fields left out while empty;
    /// null while no kind is picked. Arguments that aren't an object go as `{}` (`missing`
    /// says so before a save). Fields the instance kept that the page doesn't show stay.
    func json(seconds: Int) -> JSON {
        // Another kind starts afresh; the same keeps what the page doesn't show.
        var g: [String: JSON] = kept["kind"]?.text == kind ? kept : [:]
        func put(_ key: String, _ value: String) { g[key] = JSON(value.trimmingCharacters(in: .whitespaces)) }
        func maybe(_ key: String, _ value: String) {
            let v = value.trimmingCharacters(in: .whitespaces)
            if !v.isEmpty {
                g[key] = JSON(v)
            } else if !(g[key]?.text.isEmpty ?? true) {
                g.removeValue(forKey: key)
            }
        }
        switch kind {
        case "mail":
            put("server", server)
            put("mailbox", mailbox)
            put("wake", wake)
            maybe("query", query)
            maybe("account", account)
        case "items":
            put("server", server)
            put("tool", tool)
            put("wake", wake)
            maybe("path", path)
            maybe("id", id)
            g["args"] = argsJSON ?? [:]
        case "url":
            put("url", url)
            maybe("find", find)
        case "github":
            put("repo", repo)
            put("what", what)
        default:
            return .null
        }
        g["kind"] = JSON(kind)
        if seconds > 0 { g["timeout"] = JSON(seconds) } else { g.removeValue(forKey: "timeout") }
        return .object(g)
    }
}

/// What a routine will cost, before it has run (protocol.md, `routine.list`'s `estimate`):
/// its checks on a day it runs, whether a gate decides when its agent wakes, and in words
/// when it runs and its hours, what its gate wakes its agent for and what it checks, and
/// the day in a line; and whether it runs often and wakes its agent each time.
struct RoutineEstimate: Equatable, Sendable {
    var checks = 0
    var gated = false
    var when = ""
    var hours = ""
    var gate = ""
    var detail = ""
    var said = ""
    var warn = false

    init() {}

    init(_ v: JSON) {
        checks = v["checks"].int ?? 0
        gated = v["gated"].bool ?? false
        when = v["when"].text
        hours = v["hours"].text
        gate = v["gate"].text
        detail = v["detail"].text
        said = v["said"].text
        warn = v["warn"].bool ?? false
    }

    /// Whether the instance gave one.
    var isEmpty: Bool { when.isEmpty && gate.isEmpty && said.isEmpty }
}
