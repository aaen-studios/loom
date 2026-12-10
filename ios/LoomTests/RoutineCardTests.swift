import Foundation
import Testing
@testable import Loom

/// The routine card an agent's reply carries when it makes or changes a routine, and a
/// routine's ready-made gate and what it will cost (docs/routines.md, "Routines"), as
/// desktop/src/model/routine_card.rs and desktop/src/model/gates.rs read them.
@MainActor
@Suite struct RoutineCardTests {
    /// The card, as the instance puts it in a reply.
    let card: JSON = ["id": "routine_rt_1", "type": "routine", "title": "Sort the inbox", "routine": "rt_1", "agent": "a_1", "on": true,
                      "posts": "Routine · posts in this chat", "when": "Every 15 min", "hours": "06:00–00:00, every day",
                      "gate": "Wakes Builder only for new mail", "detail": "Gmail · is:unread in:inbox",
                      "said": "72 checks a day, no tokens · Builder runs only for new mail", "gated": true, "warn": false,
                      "prompt": "Sort what came in.", "badge": ["name": "composio", "initial": "C", "color": "plum"]]

    func reply(_ c: JSON) -> JSON {
        ["id": "msg_9", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1_795_187_000_000,
         "blocks": [["kind": "text", "text": "Made it."], ["kind": "card", "card": c]]]
    }

    func shown(_ m: Model) throws -> Card {
        let msg = try #require(m.shown.first { $0.id == "msg_9" })
        return try #require(msg.blocks.compactMap(\.card).first { $0.type == "routine" })
    }

    /// Answers `cmd` as the core does.
    func answer(_ m: Model, _ cmd: JSON, value: JSON = .null, error: String? = nil) {
        var f: [String: JSON] = ["t": "result", "id": cmd["id"], "ok": JSON(error == nil)]
        if let error { f["error"] = ["code": "bad_request", "message": JSON(error)] } else { f["value"] = value }
        m.take(.object(f))
    }

    @Test func theCardReadsAsTheInstanceGivesIt() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(card)])
        let c = try shown(m)
        let r = try #require(c.routineCard)
        #expect(c.title == "Sort the inbox" && c.routine == "rt_1" && c.badge?.name == "composio")
        #expect(r.on && r.posts == "Routine · posts in this chat" && r.prompt == "Sort what came in.")
        #expect(r.estimate.when == "Every 15 min" && r.estimate.hours == "06:00–00:00, every day")
        #expect(r.estimate.gate == "Wakes Builder only for new mail" && r.estimate.detail == "Gmail · is:unread in:inbox")
        #expect(r.estimate.gated && !r.estimate.warn && !r.details && r.test == nil)
    }

    @Test func aNewCardAsksKeepOrChangeWithItsScriptAndTest() throws {
        let m = caughtUp()
        m.select("a_1")
        guard case .object(var c) = card else { return }
        c["state"] = "new"
        c["script"] = "echo new mail"
        c["tested"] = ["status": "wake", "said": "It would wake its agent."]
        came(m, [reply(.object(c))])
        let shownCard = try shown(m)
        let r = try #require(shownCard.routineCard)
        #expect(r.asks && r.script == "echo new mail" && r.test?.status == "wake")
        let keep = m.keepRoutineCard(message: shownCard.message, card: shownCard.id)
        #expect(keep["name"] == "routine.keep" && keep["args"] == ["message": "msg_9", "card": "routine_rt_1"])
        #expect(changeRoutineWords("Sort the inbox") == "Change the routine Sort the inbox: ")
    }

    @Test func itShowsTheRoutineAsItIsNow() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(card)])
        m.takeRoutines([["id": "rt_1", "name": "Sort mail", "agent": "a_1", "prompt": "Sort it.", "on": false, "schedule": ["every": 15],
                         "estimate": ["when": "Every 15 min", "gate": "Wakes Builder for any mail", "said": "72 checks a day", "gated": true]]])
        let c = try shown(m)
        #expect(c.title == "Sort mail" && c.routineCard?.on == false && c.routineCard?.prompt == "Sort it.")
        #expect(c.routineCard?.estimate.gate == "Wakes Builder for any mail")
    }

    @Test func testTheGateRunsItAndShowsHowItWent() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(card)])
        let cmd = m.testRoutineCard("rt_1")
        #expect(cmd["name"] == "routine.test" && cmd["args"] == ["id": "rt_1"])
        #expect(try shown(m).routineCard?.test?.pill == "Running")
        answer(m, cmd, value: ["status": "wake", "said": "2 new since the last check"])
        let t = try #require(try shown(m).routineCard?.test)
        #expect(t.pill == "Wakes" && t.said == "2 new since the last check")
        let again = m.testRoutineCard("rt_1")
        answer(m, again, error: "Composio didn't answer.")
        #expect(try shown(m).routineCard?.test?.pill == "Failed")
        #expect(try shown(m).routineCard?.test?.said == "Composio didn't answer.")
    }

    @Test func detailsOpenAndAddAGateAsksTheAgent() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(card)])
        m.toggleRoutineCard("rt_1")
        #expect(try shown(m).routineCard?.details == true)
        m.toggleRoutineCard("rt_1")
        #expect(try shown(m).routineCard?.details == false)
        let sent = try #require(m.addGate("Prices"))
        #expect(sent["t"] == "send" && sent["agent"] == "a_1")
        #expect(sent["text"] == "Add a gate to the routine Prices, so it wakes you only when there's something new, and keep it to the hours it's needed.")
    }

    // MARK: Ready-made gates

    @Test func aReadyMadeGateComesBackAsItWasKept() throws {
        let kept: JSON = ["kind": "mail", "server": "composio", "mailbox": "gmail", "query": "is:unread in:inbox", "account": "me@example.com", "wake": "new", "timeout": 60]
        let r = Routine(["id": "rt_1", "name": "Sort", "agent": "a_1", "prompt": "Sort it.", "schedule": ["every": 15], "on": true, "gate": kept])
        #expect(r.ready?.kind == "mail" && r.gate.isEmpty && r.calx.isEmpty && r.gateSeconds == 60)
        let d = RoutineDraft(r)
        #expect(d.scriptKind == "ready" && !d.useCalx && d.gateSeconds == "60")
        #expect(d.ready.server == "composio" && d.ready.query == "is:unread in:inbox" && d.ready.wake == "new")
        #expect(d.gateJSON == kept)
        let m = caughtUp(agents: [])
        let f = try #require(m.saveRoutine(d))
        #expect(f["args"]["gate"] == kept)
        // Items, with its arguments and a field the page doesn't show.
        let items: JSON = ["kind": "items", "server": "acta", "tool": "list_tasks", "args": ["board": "aaen-studios/loom", "limit": 20], "id": "key", "wake": "changed", "timeout": 30]
        let di = RoutineDraft(Routine(["id": "rt_2", "agent": "a_1", "schedule": ["every": 30], "gate": items]))
        #expect(di.ready.wake == "changed" && di.ready.id == "key")
        #expect(di.gateJSON == items)
        // Each of the others.
        for g: JSON in [["kind": "url", "url": "https://example.com/sale", "find": "Sold out", "timeout": 60],
                        ["kind": "github", "repo": "owner/name", "what": "prs", "timeout": 60]] {
            #expect(RoutineDraft(Routine(["id": "rt_3", "agent": "a_1", "gate": g])).gateJSON == g)
        }
    }

    @Test func aReadyMadeGateIsPickedAndChanged() throws {
        var d = RoutineDraft(agent: "a_1")
        d.pick(script: "ready", server: "composio")
        #expect(d.ready.kind == "mail" && d.ready.server == "composio")
        #expect(d.gateJSON == ["kind": "mail", "server": "composio", "mailbox": "gmail", "wake": "new"])
        d.ready.query = " is:unread "
        d.ready.mailbox = "outlook"
        d.gateSeconds = "30"
        #expect(d.gateJSON == ["kind": "mail", "server": "composio", "mailbox": "outlook", "wake": "new", "query": "is:unread", "timeout": 30])
        // Items: Wakes for stays where the kind has it, and arguments must be an object.
        d.ready.wake = "any"
        d.ready.pick(kind: "items")
        d.ready.tool = "list_tasks"
        #expect(d.ready.wake == "any")
        #expect(d.gateJSON?["args"] == [:])
        d.ready.args = "[1]"
        let m = caughtUp(agents: [])
        #expect(m.saveRoutine(d) == nil)
        #expect(m.notice == "Write the tool's arguments as a JSON object.")
        d.ready.args = "{\"board\": \"x\"}"
        #expect(d.gateJSON?["args"] == ["board": "x"])
        // Another kind leaves the last one's fields.
        d.ready.pick(kind: "github")
        d.ready.repo = "owner/name"
        #expect(d.gateJSON == ["kind": "github", "repo": "owner/name", "what": "both", "timeout": 30])
        // A command again: the command goes.
        d.pick(script: "command", server: "")
        d.gate = "./check.sh"
        #expect(d.gateJSON == ["command": "./check.sh", "timeout": 30])
    }

    @Test func routineNextSaysWhatItWillCost() throws {
        let m = caughtUp()
        let saved = Routine(["id": "rt_1", "agent": "a_1", "schedule": ["every": 15], "on": true,
                             "gate": ["kind": "mail", "server": "composio", "mailbox": "gmail", "wake": "new", "timeout": 60],
                             "estimate": ["checks": 96, "gated": true, "said": "96 checks a day, no tokens"],
                             "cost": ["runs": 10, "history": "Last 7 days, a day: 71 checks · 68 quiet"]])
        #expect(saved.cost.history == "Last 7 days, a day: 71 checks · 68 quiet")
        var d = RoutineDraft(saved)
        // As saved: its own.
        #expect(m.pageEstimate(saved, d) == "96 checks a day, no tokens")
        // Changed: the instance is asked, with the gate, the agent and script only.
        d.pick(script: "command", server: "")
        d.gate = ""
        let ask = try #require(m.askNext(d.nextArgs))
        #expect(ask["name"] == "routine.next" && ask["args"]["gate"].isNull && ask["args"]["agent"] == "a_1" && ask["args"]["script_only"] == false)
        #expect(m.pageEstimate(saved, d).isEmpty)
        answer(m, ask, value: ["next": [1, 2, 3], "estimate": ["checks": 96, "gated": false, "said": "96 turns a day", "warn": true]])
        #expect(m.pageEstimate(saved, d) == "96 turns a day")
        #expect(m.askNext(d.nextArgs) == nil)
    }
}
