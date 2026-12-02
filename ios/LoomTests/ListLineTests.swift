import Foundation
import Testing
@testable import Loom

/// What the agents list says under each name and the time at its row's end (ListLine.swift),
/// from each conversation's `newest` as the core lists it (core/cache.calx).
@MainActor
@Suite struct ListLineTests {
    /// Builder and Scribe, Builder's chat with `newest` as given.
    func withNewest(_ newest: JSON, agent: JSON = ["id": "a_1", "name": "Builder", "color": "mint", "acp_agent": "claude"]) -> Model {
        let m = caughtUp()
        m.take(data("agents", [agent, ["id": "a_2", "name": "Scribe", "color": "sky", "acp_agent": "claude"]]))
        m.take(data("conversations", [
            ["id": "c_1", "agent": "a_1", "title": "", "main": true, "newest": newest],
            ["id": "c_2", "agent": "a_2", "title": "", "main": true],
        ]))
        return m
    }

    @Test func theNewestMessageIsTheLine() {
        let m = withNewest(["role": "agent", "at": 1_795_187_000_000, "text": "Yes. The last build on **main** passed.\n\n```sh\ngh run list\n```"])
        let line = m.listLine(m.agent("a_1")!)
        #expect(line == ListLine(kind: .said, text: "Yes. The last build on main passed.", at: 1_795_187_000_000))
        #expect(m.preview(m.agent("a_1")!) == "Yes. The last build on main passed.")
    }

    @Test func thePersonsOwnSaysYou() {
        let m = withNewest(["role": "person", "at": 5, "from": "d_4", "text": "Is main green?"])
        #expect(m.listLine(m.agent("a_1")!) == ListLine(kind: .said, text: "Is main green?", by: "You", at: 5))
        #expect(m.preview(m.agent("a_1")!) == "You: Is main green?")
        // Another agent's message to it (message_agent) says that agent's name.
        let asked = withNewest(["role": "person", "at": 6, "from": "a_2", "text": "What's due?"])
        #expect(asked.listLine(asked.agent("a_1")!).by == "Scribe")
    }

    @Test func withNothingSaidItsWhatItsForThenItsProgram() {
        let m = withNewest(.null, agent: ["id": "a_1", "name": "Builder", "color": "mint", "acp_agent": "claude", "for": "Builds loom.", "instructions": "You build loom."])
        #expect(m.listLine(m.agent("a_1")!) == ListLine(kind: .about, text: "Builds loom."))
        let told = withNewest(.null, agent: ["id": "a_1", "name": "Builder", "color": "mint", "acp_agent": "claude", "instructions": "# Builder\nYou build loom."])
        #expect(told.listLine(told.agent("a_1")!).text == "Builder You build loom.")
        // Scribe has neither: its program.
        #expect(m.listLine(m.agent("a_2")!) == ListLine(kind: .about, text: "Claude"))
    }

    @Test func whatItWaitsOnOrDoesComesFirst() {
        let m = withNewest(["role": "agent", "at": 7, "text": "Done."])
        m.take(data("runs", [["run": "r_1", "conversation": "c_1", "agent": "a_1", "message": "m_9"]]))
        #expect(m.listLine(m.agent("a_1")!) == ListLine(kind: .working, text: "Thinking", at: 7))
        m.take(data("tools", [["call": "t_1", "run": "r_1", "title": "Run the tests", "doing": "Running the tests"]]))
        #expect(m.listLine(m.agent("a_1")!).text == "Running the tests")
        m.take(data("approvals", [["call": "t_1", "run": "r_1", "tool": "execute", "title": "Run a command"]]))
        #expect(m.listLine(m.agent("a_1")!) == ListLine(kind: .waiting, text: "Wants to run a command", at: 7))
    }

    @Test func aGroupChatSaysWhoSaidIt() {
        let m = caughtUp()
        m.take(data("conversations", [
            ["id": "c_6", "agent": "", "title": "Daily", "room": ["name": "Daily", "members": ["a_1", "a_2"]],
             "newest": ["role": "agent", "agent": "a_2", "at": 9, "text": "The rent goes up in March."]],
            ["id": "c_7", "agent": "", "title": "Quiet", "room": ["name": "Quiet", "members": ["a_1", "a_2"]]],
        ]))
        #expect(m.listLine(room: m.roomNamed("c_6")!) == ListLine(kind: .said, text: "The rent goes up in March.", by: "Scribe", at: 9))
        #expect(m.listLine(room: m.roomNamed("c_7")!) == ListLine(kind: .about, text: "Builder, Scribe"))
    }

    @Test func markdownComesOffTheLine() {
        #expect(Model.oneLine("## Plan\n\n- Read [the notes](loom:file/a_1/notes.md)\n- `ship` it") == "Plan Read the notes ship it")
        #expect(Model.oneLine("> quoted **bold**") == "quoted bold")
        #expect(Model.oneLine("```\ncode only\n```") == "")
        #expect(Model.oneLine("  \n") == "")
    }

    @Test func theTimeIsAsAChatListSaysIt() throws {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = try #require(TimeZone(identifier: "Europe/Oslo"))
        let locale = Locale(identifier: "en_GB")
        // Wednesday 2 December 2026, 14:00 in Oslo.
        let now = try #require(cal.date(from: DateComponents(year: 2026, month: 12, day: 2, hour: 14)))
        func ms(_ d: Date) -> Int { Int(d.timeIntervalSince1970 * 1000) }
        func at(_ day: Int, _ hour: Int, year: Int = 2026, month: Int = 12) -> Int {
            ms(cal.date(from: DateComponents(year: year, month: month, day: day, hour: hour, minute: 5))!)
        }
        // Today, the time alone, as the locale writes it.
        let today = Model.listTime(at(2, 9), now: now, calendar: cal, locale: locale)
        #expect(today.hasPrefix("9:05") || today.hasPrefix("09:05"))
        #expect(Model.listTime(at(1, 23), now: now, calendar: cal, locale: locale) == "Yesterday")
        #expect(Model.listTime(at(28, 9, month: 11), now: now, calendar: cal, locale: locale) == "Saturday")
        #expect(Model.listTime(at(20, 9, month: 11), now: now, calendar: cal, locale: locale) == "20 Nov")
        #expect(Model.listTime(at(20, 9, year: 2025, month: 11), now: now, calendar: cal, locale: locale) == "20 Nov 2025")
    }

    @Test func theSampleListsEachChatsNewestAsTheCoreDoes() {
        let reply: JSON = ["id": "m_1", "role": "agent", "at": 10, "blocks": [
            ["kind": "text", "text": "Looking"], ["kind": "text", "text": "Done, it builds.", "answer": true],
            ["kind": "text", "text": "inside", "parent": "call_1"],
        ]]
        let file: JSON = ["id": "m_2", "role": "person", "from": "d_4", "at": 20, "blocks": [["kind": "file", "name": "plan.pdf"]]]
        let loom: JSON = ["id": "m_3", "role": "loom", "at": 30, "blocks": [["kind": "text", "text": "A routine"]]]
        let gone: JSON = ["id": "m_4", "role": "agent", "at": 40, "deleted": 40]
        let c: JSON = ["id": "c_1", "agent": "a_1"]
        #expect(Newest(Sample.withNewest(c, [reply])["newest"])?.text == "Done, it builds.")
        let n = Newest(Sample.withNewest(c, [reply, file, loom, gone])["newest"])
        #expect(n == Newest(role: "person", at: 20, text: "plan.pdf"))
        #expect(Sample.withNewest(c, [])["newest"].isNull)
    }
}
