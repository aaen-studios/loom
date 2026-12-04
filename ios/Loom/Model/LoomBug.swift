import Foundation

// The card an agent's report_loom_bug puts at the end of its reply: a bug report for
// loom's own repository, drafted for the person to report on GitHub, edit, add to a
// similar issue, or let go. The instance decides each answer (`bug.answer`) and moves
// the card along in place (`message.updated`); Report on GitHub and Add to it instead
// answer with the issue's page, which opens in the person's browser.

/// The id a bug report's answer goes as, before its answer and `message/card`.
let bugAnswer = "app.bug:"

/// An issue already open on the repository that looks like the same bug.
struct LoomBugSimilar: Equatable, Sendable {
    var number: Int
    var title: String
    var url: String

    init?(_ v: JSON) {
        guard let number = v["number"].int else { return nil }
        self.number = number
        title = v["title"].text
        url = v["url"].text
    }
}

/// A bug report as the instance keeps it on its card. `state` is `draft`, `reported`,
/// `added`, `closed` or `never`.
struct LoomBug: Equatable, Sendable {
    var title: String
    var body: String
    var repo: String
    var version: String
    var place: String
    var similar: LoomBugSimilar?
    var state: String

    init(_ c: JSON) {
        title = c["title"].text
        body = c["body"].text
        repo = c["repo"].text
        version = c["version"].text
        place = c["where"].text
        similar = LoomBugSimilar(c["similar"])
        state = c["state"].text
    }

    /// The line under its title: "Bug report for aaen-studios/loom · loom 0.7.0 · desktop
    /// on Linux", without the parts it doesn't have.
    var sub: String {
        var parts = ["Bug report for \(repo)"]
        if !version.isEmpty { parts.append("loom \(version)") }
        if !place.isEmpty { parts.append(place) }
        return parts.joined(separator: " · ")
    }

    /// The body as it reads folded: its words without the Markdown headings, on one run.
    var prose: String {
        body.split(separator: "\n")
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty && !$0.hasPrefix("#") }
            .joined(separator: " ")
    }

    /// Whether the folded body has more to show.
    var folds: Bool { prose.count > 160 || body.split(separator: "\n").count > 3 }

    /// What the card says once it's answered, or none while it's a draft.
    var status: String? {
        switch state {
        case "reported": return "Opened on GitHub"
        case "added": return similar.map { "Opened #\($0.number) on GitHub" } ?? "Opened on GitHub"
        case "closed": return "Not reported"
        case "never": return "Not reported · Won't ask again"
        default: return nil
        }
    }
}

extension Model {
    /// The person's answer on a bug report: `keep` (Done, with `title` and `body`),
    /// `report` (with `title` and `body` when it was edited), `similar`, `not_now` or
    /// `never`.
    func answerBug(message: String, card: String, answer: String, title: String? = nil, body: String? = nil) -> JSON {
        let key = "\(message)/\(card)"
        bugErrors[key] = nil
        bugSending.insert(key)
        var args: [String: JSON] = ["message": JSON(message), "card": JSON(card), "answer": JSON(answer)]
        if let title { args["title"] = JSON(title) }
        if let body { args["body"] = JSON(body) }
        return ["t": "cmd", "id": JSON("\(bugAnswer)\(answer):\(key)"), "name": "bug.answer", "args": .object(args)]
    }

    /// A bug report's answer came back: an issue's page opens in the person's browser,
    /// and a refusal shows on the card, which stays as it was; once it's taken, the card's
    /// own message.updated says how it stands.
    func takeBugAnswer(_ id: String, link: String, error: String?) {
        let rest = id.dropFirst(bugAnswer.count)
        let key = rest.split(separator: ":", maxSplits: 1).last.map(String.init) ?? String(rest)
        bugSending.remove(key)
        bugErrors[key] = error
        if error == nil, link.hasPrefix("https://") || link.hasPrefix("http://"), let url = URL(string: link) {
            toBrowse = url
        }
    }

    /// Turns agents' offers to report loom bugs on or off.
    func setReportBugsDefault(_ on: Bool) -> JSON {
        reportBugsDefault = on
        return ["t": "cmd", "id": JSON(id("app.defaults_put")), "name": "defaults.put", "args": ["report_bugs": JSON(on)]]
    }
}
