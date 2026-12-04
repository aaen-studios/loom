import Foundation
import Testing
@testable import Loom

/// A lead's workers on the phone (docs/agents.md, "Background mode"), as desktop/src/model.rs's
/// tests have them: those at work for the chat open, Peek, Stop, and a worker's question
/// in its lead's chat.
@MainActor
@Suite struct WorkersTests {
    func worker(_ id: String, state: String = "running", place: String = "folder", lead: String = "c_1", at: Int = 10) -> JSON {
        ["id": JSON(id), "agent": "a_1", "job": JSON("Job \(id)"), "state": JSON(state), "ms": 1000, "at": JSON(at),
         "place": ["kind": JSON(place), "path": JSON("workers/\(id)")], "conversation": JSON("c_\(id)"), "lead": JSON(lead)]
    }

    @Test func theOpenChatsWorkersShowWithPeekAndStop() {
        let m = caughtUp()
        m.select("a_1")
        let asked = m.fetches().filter { $0["name"] == "worker.list" }
        #expect(asked.count == 1)
        #expect(asked[0]["args"] == ["agent": "a_1"])
        m.take(["t": "result", "id": asked[0]["id"], "ok": true, "value": ["workers": [worker("w_1"), worker("w_0", state: "done", at: 5)], "most": 3, "tokens_today": 41_000, "budget": 1_000_000]])
        #expect(m.workersHere.map(\.id) == ["w_1"], "only those at work show")
        #expect(m.workers.rooms["a_1"]?.today == 41_000)
        // One more starts on the computer; another chat's isn't this one's.
        m.take(["t": "event", "kind": "worker.updated", "worker": worker("w_2", place: "computer", at: 20)])
        m.take(["t": "event", "kind": "worker.updated", "worker": worker("w_9", lead: "c_8", at: 30)])
        #expect(m.workersHere.map(\.id) == ["w_1", "w_2"])
        #expect(m.workersHere[1].symbol == "desktopcomputer")
        // Peek asks for its steps, and a step it starts asks again.
        m.peekWorker("w_1")
        let peek = m.fetches().filter { $0["name"] == "worker.peek" }
        #expect(peek.count == 1)
        m.take(["t": "result", "id": peek[0]["id"], "ok": true, "value": ["worker": ["id": "w_1"], "steps": ["Reading a.pdf", "Writing b.ods"], "words": ""]])
        #expect(m.workers.peek?.steps == ["Reading a.pdf", "Writing b.ods"])
        m.take(["t": "event", "kind": "tool.started", "run": "run_9", "call": "tc_1"])
        #expect(m.fetches().contains { $0["name"] == "worker.peek" })
        // Stop and Stop Everything.
        #expect(m.stopWorker("w_1")["args"] == ["worker": "w_1"])
        #expect(m.stopWorkers("a_1")["args"] == ["agent": "a_1"])
        // Once it's stopped it goes, with its Peek, and its agent's tokens are asked again.
        m.take(["t": "event", "kind": "worker.updated", "worker": worker("w_1", state: "stopped")])
        #expect(m.workersHere.map(\.id) == ["w_2"])
        #expect(m.workers.peek == nil)
        #expect(m.fetches().contains { $0["name"] == "worker.list" })
    }

    @Test func aWorkersTurnIsQuietAndItsQuestionShowsInItsLeadsChat() {
        let m = caughtUp()
        m.select("a_1")
        m.take(data("runs", [["run": "run_7", "conversation": "c_w7", "agent": "a_1", "message": "msg_7", "worker": "w_7"]]))
        #expect(m.runs.first?.quiet == true)
        m.take(data("approvals", [["call": "tc_7", "run": "run_7", "tool": "execute", "title": "Run rm", "worker": ["id": "w_7", "job": "Tidy the shed", "lead": "c_1"]]]))
        #expect(m.shownApprovals.map(\.call) == ["tc_7"])
        #expect(m.shownApprovals.first?.worker?.job == "Tidy the shed")
    }

    @Test func aViewsToolCallAsksInItsChatUnderItsTitle() {
        let m = caughtUp()
        m.select("a_1")
        m.take(data("approvals", [["call": "tc_8", "run": "", "tool": "other", "title": "Use add on the MCP server remote", "view": ["message": "msg_1", "view": "sums", "title": "Sums", "conversation": "c_1", "agent": "a_1"]]]))
        #expect(m.shownApprovals.map(\.call) == ["tc_8"])
        #expect(m.shownApprovals.first?.worker?.job == "Sums")
    }

    @Test func howLongAWorkerRanReadsShort() {
        var w = Worker(worker("w_1"), now: Date(timeIntervalSince1970: 0))
        w.ms = 48_000
        #expect(w.when(Date(timeIntervalSince1970: 0)) == "48 s")
        #expect(w.when(Date(timeIntervalSince1970: 90)) == "2 min")
        w.state = "waiting"
        #expect(w.when() == "Waiting")
    }
}
