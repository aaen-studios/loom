import Foundation
import Testing
@testable import Loom

/// Asks from chat apps in the chat (LOO-709): where the person's ask came from and its
/// reply went, someone else's ask as one line and its words, their message in its
/// thread, and `loom://chat` links (LOO-708).
@MainActor
@Suite struct ChatAppTests {
    @Test func whereItCameFromAndWent() {
        let via = Via(["app": "discord", "place": "#mc-admins", "url": "https://discord.com/channels/1/2/3"])
        #expect(via?.place == "#mc-admins" && via?.mark == "mark-discord")
        #expect(Via(.null) == nil && Via(["url": "x"]) == nil)
        #expect(Via(["app": "slack", "place": "#ops", "url": ""])?.mark == nil)
    }

    @Test func someoneElsesAskIsOneLineSayingHowItStands() {
        func line(_ status: String) -> ChatLine? {
            ChatLine(["kind": "chat", "text": "Ola asked in #mc-admins: restart it",
                      "chat": ["app": "discord", "place": "#mc-admins", "from": ["id": "discord:11", "name": "Ola"], "text": "restart it", "conversation": "c_dc", "status": JSON(status), "url": ""]])
        }
        #expect(line("answered")!.words == ("Ola asked in #mc-admins", "Answered"))
        #expect(line("waiting")?.words.status == "Waiting on you")
        #expect(line("working")?.words.status == "Working")
        #expect(line("failed")?.words.status == "Couldn't answer")
        #expect(line("refused")?.words.status == "Over its budget")
        #expect(line("answered")?.conversation == "c_dc")
        // An instance that sends only its words: those.
        let bare = ChatLine(["kind": "chat", "text": "Ola asked in #mc-admins: restart it"])
        #expect(bare!.words == ("Ola asked in #mc-admins: restart it", ""))
        #expect(ChatLine(["kind": "chat", "text": ""]) == nil)
    }

    @Test func theirMessageIsTheirs() {
        var m = Message(id: "m_1", role: "person", at: 0, blocks: [.text("text", "restart it")], live: false, status: "")
        #expect(m.theirs == nil)
        m.outside = "Ola"
        #expect(m.theirs == "Ola")
        // Another agent's message isn't someone else's from a chat app.
        m.from = "Casper"
        #expect(m.theirs == nil)
        #expect(isChatLine(["role": "loom", "blocks": [["kind": "chat", "text": "x"]]]))
        #expect(!isChatLine(["role": "loom", "blocks": [["kind": "update"]]]) && !isChatLine(["role": "person", "blocks": [["kind": "chat"]]]))
    }

    @Test func aChatLinkNamesItsChatAndItsInstance() {
        #expect(chatLink("loom://chat/c_9?i=66687aadf862bd77")! == ("c_9", "66687aadf862bd77"))
        #expect(chatLink("loom://chat/c_9") == nil)
        #expect(chatLink("loom://chat/c_9?i=66687AADF862BD77") == nil)
        #expect(chatLink("loom://chat/../x?i=66687aadf862bd77") == nil)
        #expect(chatLink("loom://add?c=1") == nil)
    }

    @Test func aChatNotInThisLoomSaysSo() {
        let m = Model()
        m.openChat("c_nowhere")
        #expect(m.notice == "That chat isn't in this loom.")
    }
}
