import Foundation
import Testing
@testable import Loom

/// A bug report for loom itself (LoomBug.swift): the card an agent's report_loom_bug
/// leaves, how it stands, and its answers.
@MainActor
@Suite struct LoomBugTests {
    /// An agent's reply with a loom_bug card in `state`.
    func reply(_ state: String, extra: [String: JSON] = [:]) -> JSON {
        var c: [String: JSON] = ["id": "bug_7", "type": "loom_bug", "title": "Steps template: a long meta squeezes the title",
                                 "body": "## What happens\nA Steps item with a long meta crushes its title.\n\n## Where\nloom 0.7.0",
                                 "repo": "aaen-studios/loom", "version": "0.7.0", "where": "desktop on Linux", "state": JSON(state)]
        for (k, v) in extra { c[k] = v }
        return ["id": "msg_9", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1_795_187_000_000,
                "blocks": [["kind": "card", "card": .object(c)]]]
    }

    let similar: JSON = ["number": 588, "title": "Steps template: a long meta squeezes the title", "url": "https://github.com/aaen-studios/loom/issues/588"]

    func card(_ m: Model) throws -> Card {
        let msg = try #require(m.shown.first { $0.id == "msg_9" })
        return try #require(msg.blocks.compactMap(\.card).first)
    }

    @Test func readsTheReport() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply("draft")])
        let c = try card(m)
        let bug = try #require(c.bug)
        #expect(c.type == "loom_bug" && c.message == "msg_9")
        #expect(bug.repo == "aaen-studios/loom" && bug.version == "0.7.0" && bug.place == "desktop on Linux")
        #expect(bug.sub == "Bug report for aaen-studios/loom · loom 0.7.0 · desktop on Linux")
        #expect(bug.prose == "A Steps item with a long meta crushes its title. loom 0.7.0")
        #expect(bug.similar == nil)
        #expect(bug.status == nil)
    }

    @Test func readsASimilarIssue() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply("draft", extra: ["similar": similar])])
        let s = try #require(try card(m).bug?.similar)
        #expect(s.number == 588)
        #expect(s.url == "https://github.com/aaen-studios/loom/issues/588")
    }

    func bug(_ state: String) -> LoomBug {
        LoomBug(reply(state, extra: ["similar": similar])["blocks"].array[0]["card"])
    }

    @Test func saysHowItWent() {
        #expect(bug("reported").status == "Opened on GitHub")
        #expect(bug("added").status == "Opened #588 on GitHub")
        #expect(bug("closed").status == "Not reported")
        #expect(bug("never").status == "Not reported · Won't ask again")
    }

    @Test func filesWithGitHubOrOffersItsForm() {
        func with(_ state: String, _ extra: [String: JSON]) -> LoomBug {
            LoomBug(reply(state, extra: extra)["blocks"].array[0]["card"])
        }
        let ready = with("draft", ["github": true])
        #expect(ready.isOpen && ready.primary(sending: false).label == "Report on GitHub" && ready.primary(sending: false).answer == "file")
        #expect(ready.primary(sending: true).label == "Reporting…")
        #expect(with("draft", [:]).primary(sending: false).answer == "report" && with("draft", [:]).primary(sending: false).label == "Open GitHub's form")
        let filing = with("filing", ["github": true])
        #expect(filing.isOpen && filing.primary(sending: false).label == "Reporting…")
        let refused = with("draft", ["github": true, "error": "GitHub refused it: your token can't open issues on aaen-studios/loom. Your edits are kept."])
        #expect(refused.refused.hasPrefix("GitHub refused it") && refused.primary(sending: false).label == "Try again" && refused.primary(sending: false).answer == "file")
        let filed = with("filed", ["github": true, "issue": ["number": 742, "url": "https://github.com/aaen-studios/loom/issues/742"]])
        #expect(!filed.isOpen && filed.status == nil)
        #expect(filed.filed?.before == "Filed as" && filed.filed?.link == "#742 on GitHub" && filed.filed?.url == "https://github.com/aaen-studios/loom/issues/742")
        #expect(ready.filed == nil)
        #expect(m(file: true)["args"] == ["message": "msg_9", "card": "bug_7", "answer": "file", "title": "T", "body": "B"])
    }

    func m(file: Bool) -> JSON {
        caughtUp().answerBug(message: "msg_9", card: "bug_7", answer: "file", title: "T", body: "B")
    }

    @Test func answersGoAsBugAnswer() {
        let m = caughtUp()
        let keep = m.answerBug(message: "msg_9", card: "bug_7", answer: "keep", title: "New title", body: "New body")
        #expect(keep["name"] == "bug.answer")
        #expect(keep["args"] == ["message": "msg_9", "card": "bug_7", "answer": "keep", "title": "New title", "body": "New body"])
        let report = m.answerBug(message: "msg_9", card: "bug_7", answer: "report")
        #expect(report["args"] == ["message": "msg_9", "card": "bug_7", "answer": "report"])
        #expect(m.answerBug(message: "msg_9", card: "bug_7", answer: "never")["args"]["answer"] == "never")
    }

    @Test func aReportOpensItsIssueAndARefusalShows() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply("draft", extra: ["similar": similar])])
        let add = m.answerBug(message: "msg_9", card: "bug_7", answer: "similar")
        #expect(try card(m).sending)
        m.take(["t": "result", "id": add["id"], "ok": true, "value": ["card": "bug_7", "link": "https://github.com/aaen-studios/loom/issues/588"]])
        #expect(m.toBrowse == URL(string: "https://github.com/aaen-studios/loom/issues/588"))
        #expect(try !card(m).sending)
        let report = m.answerBug(message: "msg_9", card: "bug_7", answer: "report")
        m.take(["t": "result", "id": report["id"], "ok": false, "error": ["code": "not_now", "message": "Answered already."]])
        #expect(try card(m).error == "Answered already.")
        #expect(try !card(m).sending)
    }

    @Test func offeringIsOnUntilTurnedOff() {
        let m = caughtUp()
        #expect(m.reportBugsDefault)
        let f = m.setReportBugsDefault(false)
        #expect(f["name"] == "defaults.put")
        #expect(f["args"] == ["report_bugs": false])
        #expect(!m.reportBugsDefault)
        m.take(["t": "event", "kind": "defaults.updated", "defaults": ["config": [:]]])
        #expect(m.reportBugsDefault)
    }
}
