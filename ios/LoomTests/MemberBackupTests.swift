import Testing
@testable import Loom

/// Loom's card under a reply where a group chat member went on on its backup (docs/agents-that-do-things.md,
/// "A backup brain"), as desktop/src/model/member_backup.rs reads it: what it says, Move
/// back, and what it says once done.
@MainActor
@Suite struct MemberBackupTests {
    /// The card, as the instance stores it.
    func card(_ state: String, said: String = "") -> JSON {
        let c: JSON = ["id": "msg_9", "type": "member_backup", "title": "Builder is on Codex in this group chat now.",
                       "room": "c_9", "agent": "a_1", "name": "Builder", "from": "claude", "from_name": "Claude Code",
                       "to": "codex", "to_name": "Codex", "state": JSON(state), "said": JSON(said)]
        return ["id": "msg_9", "conversation": "c_9", "role": "loom", "at": 1_795_187_000_000,
                "blocks": [["kind": "card", "card": c]]]
    }

    func inRoom() -> Model {
        let m = caughtUp()
        m.take(data("conversations", [
            ["id": "c_1", "agent": "a_1", "title": ""],
            ["id": "c_2", "agent": "a_2", "title": ""],
            ["id": "c_9", "agent": "", "title": "Money", "room": ["name": "Money", "members": ["a_1", "a_2"]]],
        ]))
        m.open(room: "c_9")
        return m
    }

    func theCard(_ m: Model) throws -> Card {
        let msg = try #require(m.shown.first { $0.id == "msg_9" })
        return try #require(msg.memberBackup)
    }

    func answer(_ m: Model, _ cmd: JSON, error: String? = nil) {
        var f: [String: JSON] = ["t": "result", "id": cmd["id"], "ok": JSON(error == nil)]
        if let error { f["error"] = ["code": "busy", "message": JSON(error)] }
        m.take(.object(f))
    }

    @Test func itNamesTheMemberAndMovesItBack() throws {
        let m = inRoom()
        came(m, [message("m_1", in: "c_9"), card("backup")])
        #expect(m.shown.map(\.id) == ["m_1", "msg_9"])
        let c = try theCard(m)
        #expect(m.memberBackupShown(c) == .on(name: "Builder", rest: "is on Codex in this group chat now.", from: "Claude Code", going: false, error: ""))
        #expect(memberBackLabel("Builder", from: "Claude Code", going: false) == "Move Builder back to Claude Code")
        let back = m.moveMemberBack(c)
        #expect(back["name"] == "conversation.move")
        #expect(back["args"] == ["conversation": "c_9", "agent": "a_1", "program": "claude"])
        #expect(m.memberBackupShown(c) == .on(name: "Builder", rest: "is on Codex in this group chat now.", from: "Claude Code", going: true, error: ""))
        answer(m, back, error: "The agent is answering in it.")
        #expect(m.memberBackupShown(c) == .on(name: "Builder", rest: "is on Codex in this group chat now.", from: "Claude Code", going: false, error: "The agent is answering in it."))
    }

    @Test func onceDoneItSaysWhatHappened() throws {
        let m = inRoom()
        came(m, [card("back", said: "Builder is back on Claude Code.")])
        #expect(m.memberBackupShown(try theCard(m)) == .done("Builder is back on Claude Code."))
        came(m, [card("removed", said: "Builder isn't in this group chat any more.")])
        #expect(m.memberBackupShown(try theCard(m)) == .done("Builder isn't in this group chat any more."))
    }
}
