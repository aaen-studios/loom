import Foundation
import Testing
@testable import Loom

/// What's written and not sent, kept as each chat's draft (docs/chat.md, "What isn't sent yet"):
/// its words and pieces, its reply and its files go with their chat, and the loom's folder
/// keeps the words and the reply.
@MainActor
@Suite struct UnsentTests {
    let words: [Either] = [.words("Check the "), .piece(Piece(id: "loom:agent/a_2", text: "@Scribe")), .words(" draft")]

    @Test func eachChatKeepsItsOwnWords() {
        let m = caughtUp()
        m.select("a_1")
        m.keepUnsent("a_1", parts: words)
        m.select("a_2")
        #expect(m.unsentParts("a_2").isEmpty)
        m.keepUnsent("a_2", parts: [.words("Other")])
        m.select("a_1")
        #expect(m.unsentParts("a_1") == words)
        #expect(m.unsentParts("a_2") == [.words("Other")])
    }

    @Test func sentOrEmptiedItsGone() {
        let m = caughtUp()
        m.select("a_1")
        m.keepUnsent("a_1", parts: words)
        m.keepUnsent("a_1", parts: [.words("  \n")])
        #expect(m.unsent["a_1"] == nil)
        m.keepUnsent("a_1", parts: words)
        m.keepUnsent("a_1", parts: [])
        #expect(m.unsent.isEmpty)
    }

    @Test func itsReplyAndFilesGoWithIt() {
        let m = caughtUp()
        m.select("a_1")
        m.replying = ReplyTo(message: "msg_2", role: "agent", agent: "a_1", text: "The plan")
        _ = m.attach(path: "/tmp/plan.png", name: "plan.png")
        let file = m.attachments[0]
        m.keepUnsent("a_1", parts: [.piece(attachPiece(file)), .words(" this")])
        m.select("a_2")
        // Another chat's message never takes them.
        #expect(m.attachments.isEmpty)
        #expect(m.replying == nil)
        m.select("a_1")
        #expect(m.attachments == [file])
        #expect(m.replying?.message == "msg_2")
        #expect(m.unsentParts("a_1") == [.piece(attachPiece(file)), .words(" this")])
    }

    @Test func aFileThatGoesUpInAChatLeftIsKeptWithIt() throws {
        let m = caughtUp()
        m.select("a_1")
        _ = m.attach(path: "/tmp/plan.png", name: "plan.png")
        let id = m.attachments[0].id
        m.select("a_2")
        m.take(["t": "core.file", "id": JSON(id), "file": ["file": "f_9", "name": "plan.png", "mime": "image/png", "size": 10]])
        m.select("a_1")
        #expect(m.attachments.first?.file?.file == "f_9")
        #expect(!m.uploading)
    }

    @Test func aThreadAndAGroupChatHaveTheirOwn() {
        #expect(Unsent.key(agent: "a_1", thread: nil, room: nil) == "a_1")
        #expect(Unsent.key(agent: "a_1", thread: "c_7", room: nil) == "a_1/c_7")
        #expect(Unsent.key(agent: "", thread: nil, room: "c_6") == "room:c_6")
        let m = caughtUp()
        m.select("a_1")
        #expect(m.unsentKey == "a_1")
        m.open(thread: "c_7")
        #expect(m.unsentKey == "a_1/c_7")
        #expect(m.unsentFor == "a_1/c_7")
    }

    @Test func theFolderKeepsWordsAndReplyButNotFiles() {
        let file = Attachment(id: "app.up1", name: "plan.png", path: "/tmp/plan.png")
        let all: [String: Unsent] = [
            "a_1": Unsent(parts: words + [.piece(attachPiece(file))], replying: ReplyTo(message: "msg_2", role: "agent", agent: "a_1", text: "The plan", part: true), files: [file]),
            "a_2": Unsent(parts: [], files: [file]),
            "room:c_6": Unsent(parts: [.words(" ")]),
        ]
        let back = Unsent.read(Unsent.saved(all))
        #expect(back.keys.sorted() == ["a_1"])
        #expect(back["a_1"]?.parts == words)
        #expect(back["a_1"]?.replying?.message == "msg_2")
        #expect(back["a_1"]?.replying?.part == true)
        #expect(back["a_1"]?.files.isEmpty == true)
        #expect(Unsent.read(Data("not json".utf8)).isEmpty)
    }

    @Test func theOpenChatsReplyIsKeptToo() {
        let m = caughtUp()
        m.select("a_1")
        m.replying = ReplyTo(message: "msg_2", role: "agent", agent: "a_1", text: "The plan")
        #expect(Unsent.read(Unsent.saved(m.unsentNow))["a_1"]?.replying?.message == "msg_2")
    }

    @Test func signingOutForgetsThem() {
        let m = caughtUp()
        m.select("a_1")
        m.keepUnsent("a_1", parts: words)
        m.take(["t": "core.conn", "state": "signed_out"])
        #expect(m.unsent.isEmpty)
    }

    @Test func theListSaysAChatHasADraft() throws {
        let m = caughtUp()
        m.select("a_1")
        m.keepUnsent("a_1", parts: words)
        let agent = try #require(m.agent("a_1"))
        let line = m.listLine(agent)
        #expect(line.kind == .draft)
        #expect(line.text == "Check the @Scribe draft")
        // VoiceOver says it's a draft, as the pencil shows it.
        #expect(line.by == "Draft")
        m.keepUnsent("a_1", parts: [])
        #expect(m.listLine(agent).kind != .draft)
    }
}
