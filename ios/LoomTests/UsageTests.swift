import Foundation
import Testing
@testable import Loom

/// The plan's limits in the context card (LOO-335) and an agent's usage sheet (LOO-490), as
/// desktop/src/model.rs reads them: `acp.list`'s `limits`, `limits.updated`, and
/// `agent.summary`'s tokens and `models_month`.
@MainActor
@Suite struct UsageTests {
    let limits: JSON = ["plan": "Claude Max", "session": ["used": 42, "resets": 1_800_000_000_000], "week": ["used": 91, "resets": 1_800_300_000_000]]

    @Test func limitsSayThePlanAndItsWindows() throws {
        let l = try #require(PlanLimits.of(limits))
        #expect(l.plan == "Claude Max")
        #expect(l.session == LimitWindow(used: 42, resets: 1_800_000_000_000))
        #expect(l.week?.level == .bad)
        #expect(l.session?.level == .quiet)
        #expect(LimitWindow(used: 75, resets: 0).level == .warn)
        // A login with no plan says nothing of either window.
        #expect(PlanLimits.of(["plan": ""]) == nil)
        #expect(PlanLimits.of([:]) == nil)
    }

    @Test func aWindowPastItsResetIsEmpty() {
        let w = LimitWindow(used: 80, resets: 1000)
        #expect(w.at(999) == w)
        #expect(w.at(1000) == LimitWindow(used: 0, resets: 0))
        #expect(LimitWindow(used: 150, resets: 0).fraction == 1)
    }

    @Test func aWindowSaysWhenItResets() throws {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = try #require(TimeZone(identifier: "Europe/Oslo"))
        // Monday 7 December 2026, 12:00 in Oslo.
        let now = 1_796_641_200_000
        #expect(LimitWindow(used: 42, resets: now + 3 * 3_600_000 + 30 * 60_000).words(now: now, calendar: c) == "42% · 15:30")
        #expect(LimitWindow(used: 78, resets: now + 4 * 86_400_000).words(now: now, calendar: c) == "78% · Fri")
        #expect(LimitWindow(used: 5, resets: 0).words(now: now, calendar: c) == "5%")
    }

    @Test func theOpenChatShowsItsProgramsLimits() {
        let m = caughtUp()
        m.select("a_1")
        m.take(["t": "result", "id": "app.acp", "ok": true, "value": ["programs": [["name": "claude", "title": "Claude Code", "limits": limits], ["name": "codex"]]]])
        #expect(m.shownLimits?.plan == "Claude Max")
        // Another login, as an API key's, takes them away.
        m.take(["t": "event", "kind": "limits.updated", "program": "claude", "limits": [:]])
        #expect(m.shownLimits == nil)
        m.take(["t": "event", "kind": "limits.updated", "program": "claude", "limits": limits])
        #expect(m.shownLimits?.week?.used == 91)
    }

    @Test func anAgentsUsageSplitsByModel() throws {
        let m = caughtUp()
        let ask = m.askAgentUsage("a_1")
        #expect(ask["name"] == "agent.summary")
        #expect(ask["args"]["agent"] == "a_1")
        m.take(["t": "result", "id": ask["id"], "ok": true, "value": [
            "tokens_today": 412_000, "tokens_month": 18_600_000,
            "models_month": [
                ["model": "", "name": "Earlier", "tokens": 1_200_000, "fallback": false],
                ["model": "opus", "name": "Opus 5.5", "tokens": 12_100_000, "fallback": false],
                ["model": "sonnet", "name": "Sonnet 5.5", "tokens": 5_300_000, "fallback": true],
                ["model": "haiku", "name": "Haiku 5.5", "tokens": 0, "fallback": false],
            ],
        ]])
        let u = try #require(m.agentUsage)
        #expect(u.agent == "a_1")
        #expect(u.today == 412_000 && u.month == 18_600_000)
        // Most first, the thread colours in turn, a fallback warm and Earlier grey.
        #expect(u.split.map(\.name) == ["Opus 5.5", "Sonnet 5.5", "Earlier"])
        #expect(u.split.map(\.color) == ["periwinkle", "warn", "grey"])
        #expect(abs(u.split.reduce(0) { $0 + $1.share } - 1) < 0.0001)
    }

    @Test func oneModelHasNoBar() {
        let u = AgentUsage.of(agent: "a_1", ["models_month": [["model": "opus", "name": "Opus 5.5", "tokens": 900]]])
        #expect(u.split.isEmpty)
    }
}
