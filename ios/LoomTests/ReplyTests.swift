import CoreGraphics
import Testing
@testable import Loom

/// How a reply reads (docs/design.md, "Words in order, steps folded"), its pictures' fan, and its cards,
/// as desktop/src/model.rs lays them out.
@MainActor
@Suite struct ReplyTests {
    func reply(_ blocks: [Block], live: Bool = false, status: String = "done") -> Message {
        Message(id: "m_1", role: "agent", at: 0, blocks: blocks, live: live, status: status)
    }

    func tool(_ call: String, parent: String? = nil) -> Block {
        var b = Block.text("tool", "")
        b.call = call
        b.parent = parent
        return b
    }

    func picture(_ name: String, mime: String = "image/png") -> Block {
        Block(kind: "file", text: "", call: nil, file: FileRef(file: name, name: name, mime: mime, size: 1))
    }

    @Test func itsWordsAreTheAnswerInOrderWithEachRunOfStepsFolded() {
        let m = reply([.text("thought", "Which run?"), tool("t_1"), .text("text", "Checking the run."), tool("t_2"), .text("text", "It passed.")])
        #expect(parts(m, tools: []) == [
            .fold(words: "Took 2 steps", working: false, parts: [.block(0), .tools([1])]),
            .words([2]),
            .fold(words: "Took 1 step", working: false, nth: 1, parts: [.tools([3])]),
            .words([4]),
        ])
    }

    /// The answer written before a call, and a line after it, are both the answer, with
    /// the call folded between them (#573).
    @Test func wordsBeforeAToolCallAreTheAnswerToo() {
        let m = reply([.text("text", "Back up nightly to the NAS.\n\nI'll add the restore test to your checklist."), tool("t_1"), .text("text", "I've added it to the checklist.")])
        #expect(parts(m, tools: []) == [
            .words([0]),
            .fold(words: "Took 1 step", working: false, parts: [.tools([1])]),
            .words([2]),
        ])
        // Ending on a call, its words are still the answer, before the call's line.
        let last = reply([.text("text", "I'll tidy up after."), tool("t_1")])
        #expect(parts(last, tools: []) == [.words([0]), .fold(words: "Took 1 step", working: false, parts: [.tools([1])])])
    }

    @Test func oneStepIsSaidSo() {
        let m = reply([tool("t_1"), .text("text", "Done.")])
        #expect(parts(m, tools: []) == [.fold(words: "Took 1 step", working: false, parts: [.tools([0])]), .words([1])])
    }

    @Test func wordsThatAskStayInView() {
        let m = reply([.text("text", "Shall I tag it?"), tool("t_1"), .text("text", "Tagged.")])
        #expect(parts(m, tools: []) == [.words([0]), .fold(words: "Took 1 step", working: false, parts: [.tools([1])]), .words([2])])
        // While it runs, a question shows once more has come after it.
        let running = reply([.text("text", "Shall I tag it?"), tool("t_1")], live: true)
        #expect(parts(running, tools: [])[0] == .words([0]))
    }

    @Test func whileItWorksTheLineIsTheStepItsOn() {
        #expect(parts(reply([], live: true), tools: []) == [.fold(words: "Thinking", icon: "think", working: true, parts: [])])
        let words = reply([.text("text", "Let me check the run.\nThen the notes.")], live: true)
        #expect(parts(words, tools: []) == [.fold(words: "Let me check the run.", working: true, parts: [.words([0])])])
        let calling = reply([.text("text", "Let me check."), tool("t_1")], live: true)
        let tools = [Tool(call: "t_1", run: "r_1", title: "Check the last run", status: nil)]
        #expect(parts(calling, tools: tools) == [.fold(words: "Check the last run…", working: true, parts: [.words([0]), .tools([1])])])
    }

    @Test func stepsSayWhatTheyDoInPlainWords() {
        let worded = Tool(call: "t_1", run: "r_1", title: "Run on example-vps: tailscale serve --https=8444", status: nil, name: "run_command", doing: "Turning on HTTPS for port 8444", did: "Turned on HTTPS for port 8444", said: true)
        // While it runs, the line is what the call is doing, and the words it was made of
        // aren't a step of their own.
        let running = reply([.text("text", "Let me turn on HTTPS for port 8444."), tool("t_1")], live: true)
        #expect(parts(running, tools: [worded]) == [.fold(words: "Turning on HTTPS for port 8444…", working: true, parts: [.tools([1])])])
        let done = reply([.text("text", "Let me turn on HTTPS for port 8444."), tool("t_1"), .text("text", "Done.")])
        #expect(parts(done, tools: [worded]) == [.fold(words: "Took 1 step", working: false, parts: [.tools([1])]), .words([2])])
        #expect(stepCount([.words([0]), .tools([1, 2])]) == 3)
        #expect(parts(running, tools: [worded], waiting: ["t_1"]) == [.fold(words: "Waiting for approval", working: true, parts: [.tools([1])])])
        var finished = worded
        finished.status = "done"
        #expect(finished.didWords == "Turned on HTTPS for port 8444")
        finished.status = "denied"
        #expect(finished.didWords == worded.title)
        #expect(Tool(call: "t_2", run: "r_1", title: "ls", status: nil).didWords == "ls")
    }

    @Test func aStepShowsTheAgentsOwnLineAfterItsKind() {
        let command = Tool(call: "t_1", run: "r_1", title: "Check train times from Oslo to Voss", status: "done", name: "Bash", doing: "Checking train times from Oslo to Voss", did: "Checked train times from Oslo to Voss", icon: "command")
        let script = Tool(call: "t_2", run: "r_1", title: "mcp__loom__run_code", status: nil, name: "run_code", doing: "Comparing the three cabins by price and distance", did: "Compared the three cabins by price and distance", icon: "script")
        // While it runs, the line is the call it's on, after its kind's icon.
        let running = reply([tool("t_1"), tool("t_2")], live: true)
        #expect(parts(running, tools: [command, script]) == [.fold(words: "Comparing the three cabins by price and distance…", icon: "script", working: true, parts: [.tools([0, 1])])])
        // Words, and thinking, have none.
        let words = reply([tool("t_1"), .text("text", "Two cabins are free.")], live: true)
        #expect(parts(words, tools: [command, script]) == [.fold(words: "Two cabins are free.", working: true, parts: [.tools([0]), .words([1])])])
        // Each kind has its symbol, and one loom doesn't know a wrench.
        #expect(stepSymbol("command") == "terminal" && stepSymbol("device") == "iphone" && stepSymbol("web") == "globe")
        #expect(stepSymbol("something new") == "wrench.adjustable")
        // Once its newest call has ended, with nothing after it yet, the agent is
        // thinking, and not still on that call, though no thoughts stream.
        let after = reply([tool("t_2"), tool("t_1")], live: true)
        #expect(parts(after, tools: [command, script]) == [.fold(words: "Thinking", icon: "think", working: true, parts: [.tools([0, 1])])])
        #expect(stepSymbol("think") == "brain")
    }

    @Test func aThoughtIsOneShortLineOfWhatItsAbout() {
        // The newest of the bold headings Claude's summarised thoughts have.
        #expect(thoughtLine("**Checking the CI run**\n\nThe last run on main failed in the e2e job.") == "Checking the CI run")
        #expect(thoughtLine("**Checking the CI run**\n\nIt failed.\n\n**Reading the e2e log**\n\nThe") == "Reading the e2e log")
        // One still streaming keeps the heading before it.
        #expect(thoughtLine("**Checking the CI run**\n\nIt failed.\n\n**Reading the e2") == "Checking the CI run")
        // Without one, the first sentence of its newest part, cut at about 60 characters.
        #expect(thoughtLine("The user wants the cabins compared. I should look at prices first.") == "The user wants the cabins compared")
        let long = thoughtLine("I need to figure out whether the upload failed because the token expired or because the file was too large")
        #expect(long.hasSuffix("…") && long.count <= 61 && !long.contains("too large"))
        #expect(thoughtLine("") == "Thinking" && thoughtLine("  \n\n ") == "Thinking")
        // While it thinks, the line is the thought's, after the brain.
        let thinking = reply([tool("t_1"), .text("thought", "**Weighing the two cabins**\n\nFjellro is closer.")], live: true)
        #expect(parts(thinking, tools: [])[0] == .fold(words: "Weighing the two cabins", icon: "think", working: true, parts: [.tools([0]), .block(1)]))
    }

    @Test func aTurnCutShortKeepsAllInView() {
        let m = reply([.text("thought", "Which run?"), .text("text", "Checking.")], status: "failed")
        #expect(parts(m, tools: []) == [.block(0), .words([1])])
    }

    @Test func aSubagentsStepsArentTheReplys() {
        var inside = Block.text("text", "Inside the subagent.")
        inside.parent = "t_1"
        let m = reply([tool("t_1"), inside, .text("text", "Done.")])
        #expect(insideACall(m) == [false, true, false])
        #expect(parts(m, tools: []) == [.fold(words: "Took 1 step", working: false, parts: [.tools([0])]), .words([2])])
    }

    @Test func picturesTogetherAreOneFan() {
        let m = reply([.text("text", "Here they are."), picture("a"), picture("b"), picture("c")])
        #expect(parts(m, tools: []) == [.words([0]), .pictures([1, 2, 3])])
    }

    /// A file block as a finished reply has it, placed with `fit`, and a piece of the
    /// answer cut around what's placed in it (docs/agents-that-do-things.md, "Where things go in a reply").
    func fitted(_ name: String, _ fit: Fit, mime: String = "image/png") -> Block {
        var b = picture(name, mime: mime)
        b.fit = fit
        return b
    }

    func piece(_ text: String) -> Block {
        var b = Block.text("text", text)
        b.answer = true
        return b
    }

    @Test func placedFilesSitInsideOrBesideTheWords() {
        var m = reply([piece("A weekend that works."), fitted("Voss weather.html", .inside, mime: "text/html"), piece("Saturday looks dry."), fitted("voss.png", .beside), piece("Sunday rains.")])
        #expect(parts(m, tools: []) == [.held([0, 1, 2]), .beside(item: 3, words: [4])])
        #expect(parts(m, tools: [])[0].words(m) == [0, 2])
        // With no words after it, beside those before it.
        m.blocks = [piece("One."), piece("Two."), fitted("a.png", .beside)]
        #expect(parts(m, tools: []) == [.beside(item: 2, words: [0, 1])])
        // Inside or beside no words at all, it's on its own, as one across is.
        m.blocks = [fitted("p.html", .inside, mime: "text/html"), fitted("a.png", .beside)]
        #expect(parts(m, tools: []) == [.block(0), .block(1)])
        // Pictures inside or beside words aren't in a fan with those across.
        m.blocks = [picture("a"), fitted("b", .inside), picture("c")]
        #expect(parts(m, tools: []) == [.block(0), .block(1), .block(2)])
        #expect(Block.of(["kind": "file", "file": "aa", "name": "a.png", "mime": "image/png", "fit": "beside"]).fit == .beside)
        #expect(Block.of(["kind": "text", "text": "One.", "answer": true]).answer)
    }

    @Test func aPersonsFilesGoAboveTheirWordsWithPicturesAsOneFan() {
        let m = Message(id: "m_2", role: "person", at: 0, blocks: [picture("notes.pdf", mime: "application/pdf"), picture("a"), .text("text", "These?"), picture("b")])
        #expect(fileParts(m) == [.pictures([1, 3]), .block(0)])
        #expect(parts(m, tools: []) == [.block(0), .block(1), .words([2]), .block(3)])
    }

    @Test func aCallGoesWhereToolStartedSaid() {
        var blocks: [Block] = [.text("text", "Let me look.")]
        placeTools(&blocks, [Tool(call: "t_1", run: "r_1", title: "", status: nil, block: 2)])
        #expect(blocks.map(\.kind) == ["text", "", "tool"])
        #expect(blocks[2].call == "t_1")
        // One with no block, or whose place has words, goes on the end; one there already stays.
        placeTools(&blocks, [Tool(call: "t_1", run: "r_1", title: "", status: nil, block: 2), Tool(call: "t_2", run: "r_1", title: "", status: nil), Tool(call: "t_3", run: "r_1", title: "", status: nil, block: 0)])
        #expect(blocks.compactMap(\.call) == ["t_1", "t_2", "t_3"])
        #expect(blocks.count == 5)
    }

    @Test func theFanLaysOutAsTheDesktopsAtRest() {
        #expect(fanCards(1).isEmpty)
        #expect(fanCards(2) == [FanCard(picture: 1, x: 0.1, tilt: 6, scale: 0.95)])
        #expect(fanCards(3).map(\.picture) == [1, 2])
        #expect(fanCards(3)[0].x == -fanCards(3)[1].x)
        // Four: the fourth furthest back, on the left.
        #expect(fanCards(4).map(\.picture) == [3, 1, 2])
        #expect(fanCards(4)[0].x < 0)
        // Five or more: only five are drawn, and the corner says how many there are.
        #expect(fanCards(5).count == 4)
        #expect(fanCards(9) == fanCards(5))
        #expect(fanCount(9) == "9")
    }

    @Test func theFanKeepsTheRoomItsCardsReachInto() {
        let three = fanReach(3, aspect: 0.75)
        #expect(abs(three.left - three.right) < 1e-9)
        #expect(three.up > 0)
        let two = fanReach(2, aspect: 0.75)
        #expect(two.right > two.left)
        let none = fanReach(1, aspect: 0.75)
        #expect(none.left == 0 && none.right == 0 && none.up == 0)
    }

    @Test func aFormsAnswersByLabel() {
        let fields = [
            FormField(label: "When", kind: "choice", required: true, options: ["Morning", "Evening"], placeholder: "", value: "Evening"),
            FormField(label: "Litres", kind: "number", required: true, options: [], placeholder: "2", value: 2),
            FormField(label: "Remind me", kind: "toggle", required: false, options: [], placeholder: "", value: true),
            FormField(label: "Note", kind: "text", required: false, options: [], placeholder: "", value: ""),
        ]
        #expect(fields[1].startText == "2")
        #expect(formAnswers(fields, typed: ["", " 3 ", "", "  "], picks: ["Evening", .null, false, .null]) == .success(["When": "Evening", "Litres": "3", "Remind me": false]))
        #expect(formAnswers(fields, typed: ["", "", "", ""], picks: ["Evening", .null, true, .null]) == .failure(FormMissing(label: "Litres")))
        #expect(formAnswers(fields, typed: ["", "3", "", ""], picks: ["", .null, true, .null]) == .failure(FormMissing(label: "When")))
    }

    @Test func aChoicesCardSaysTheAnswerSentAndGoesQuiet() throws {
        let m = caughtUp()
        m.select("a_1")
        let ask: JSON = ["id": "m_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1,
                         "blocks": [["kind": "card", "card": ["id": "card_1", "type": "choices", "title": "Shall I tell Ola yes?", "options": ["Yes", "Not yet"]]]]]
        came(m, [ask])
        let open = try #require(m.shown.first?.blocks.first?.card)
        #expect(open.takesAnswers)
        #expect(open.chosen == nil)
        came(m, [ask, message("m_2", in: "c_1", role: "person", text: "Not yet")])
        let answered = try #require(m.shown.first?.blocks.first?.card)
        #expect(answered.chosen == 1)
        #expect(answered.passed)
        #expect(!answered.takesAnswers)
    }

    /// Shall I tell Ola yes? as reply m_1 in a_1's chat, with what `more` adds to the card.
    func asking(_ more: [String: JSON] = [:]) -> JSON {
        var card: [String: JSON] = ["id": "card_1", "type": "choices", "title": "Shall I tell Ola yes?", "options": ["Yes", "Not yet"]]
        for (k, v) in more { card[k] = v }
        return ["id": "m_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1, "status": "done",
                "blocks": [["kind": "card", "card": .object(card)]]]
    }

    // LOO-510: an answer to a card shows on the card, not as a message of the person's
    // (docs/agents-that-do-things.md, "An answer stays on its card").
    @Test func anAnswerStaysOnItsCard() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [asking()])
        // Picked: the send names the card, which shows it while it's on its way.
        let about: JSON = ["message": "m_1", "card": "card_1"]
        let f = try #require(m.choose("Not yet", about: about))
        #expect(f["answer"] == about)
        #expect(f["conversation"] == "c_1")
        let cid = f["cid"].text
        m.take(["t": "core.queued", "cid": JSON(cid), "agent": "a_1", "text": "Not yet", "answer": about])
        #expect(!m.shown.contains { $0.queued })
        let going = try #require(m.shown.first?.blocks.first?.card)
        #expect(going.chosen == 1 && going.sending && going.choiceAnswered)
        // The instance keeps it on the card, then the message, which isn't shown.
        let kept = asking(["chosen": "Not yet", "answered": 1_796_216_520_000])
        var person = message("m_2", in: "c_1", role: "person", text: "Not yet")
        if case .object(var o) = person {
            o["answer"] = ["message": "m_1", "card": "card_1", "how": "picked"]
            person = .object(o)
        }
        came(m, [kept, person])
        m.take(["t": "ack", "cid": JSON(cid), "message": "m_2"])
        #expect(m.shown.count == 1)
        let card = try #require(m.shown.first?.blocks.first?.card)
        #expect(card.chosen == 1 && card.answered == 1_796_216_520_000 && !card.sending && card.ownAnswer == nil)
        // Answered, it takes no more: words typed go as a message of their own.
        #expect(m.send("And one more thing")?["answer"].isNull == true)
        // A view's reply names the view and the node pressed.
        let said = try #require(m.viewAct(message: "m_1", view: "pick", WAct(action: "reply", value: "Book Myrkdalen", node: "b2")))
        #expect(said["answer"] == ["message": "m_1", "view": "pick", "node": "b2"])
    }

    // LOO-510: words typed while a choices card waits are the person's own answer to it.
    @Test func wordsTypedWhileAQuestionWaitsAnswerIt() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [asking()])
        let f = try #require(m.send("Tell her Friday"))
        #expect(f["answer"] == ["message": "m_1", "card": "card_1"])
        let going = try #require(m.shown.first?.blocks.first?.card)
        #expect(going.ownAnswer == "Tell her Friday" && going.chosen == nil && going.sending)
        // Refused, as another device answered first: the words go back in the composer.
        m.take(["t": "error", "code": "bad_answer", "ref": f["cid"], "message": "That question was answered already."])
        #expect(m.answerBack == "Tell her Friday")
        #expect(m.notice == "That question was answered already.")
        #expect(m.shown.first?.blocks.first?.card?.choiceAnswered == false)
        // A typed answer the card keeps.
        came(m, [asking(["chosen": "Tell her Friday", "own": true, "answered": 5])])
        let kept = try #require(m.shown.first?.blocks.first?.card)
        #expect(kept.ownAnswer == "Tell her Friday" && kept.chosen == nil && kept.answered == 5)
    }

    // LOO-510: a form's answers go into the chat the form is in, where the instance takes
    // them, and the card keeps them, in place of the person's message.
    @Test func aFormSentGoesToItsChatAndStaysOnItsCard() throws {
        let m = caughtUp()
        m.select("a_1")
        func watering(_ more: [String: JSON] = [:]) -> JSON {
            var card: [String: JSON] = ["id": "card_1", "type": "form", "title": "Next watering",
                                        "fields": [["label": "Litres", "kind": "number", "required": true, "value": 2, "placeholder": "2"]]]
            for (k, v) in more { card[k] = v }
            return ["id": "m_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1, "status": "done",
                    "blocks": [["kind": "card", "card": .object(card)]]]
        }
        came(m, [watering()])
        let f = try #require(m.sendForm(message: "m_1", card: "card_1", typed: ["3"]))
        #expect(f["conversation"] == "c_1")
        #expect(f["form"] == ["message": "m_1", "card": "card_1", "answers": ["Litres": "3"]])
        // The instance keeps them on the card, then the message, which isn't shown.
        var person = message("m_2", in: "c_1", role: "person", text: "Litres: 3")
        if case .object(var o) = person {
            o["form"] = f["form"]
            person = .object(o)
        }
        came(m, [watering(["answers": ["Litres": "3"], "answered": 5]), person])
        #expect(m.shown.count == 1)
        let card = try #require(m.shown.first?.blocks.first?.card)
        #expect(card.answers == ["Litres": "3"] && card.answered == 5)
    }

    @Test func aCardInAReplyStillBeingWrittenAnswersLater() throws {
        let card = try #require(Card(["id": "card_1", "type": "form", "title": "Next watering", "fields": []]))
        var live = card
        live.live = true
        #expect(!live.takesAnswers && live.answersLater)
        #expect(Card(["id": "x", "type": "poster"]) == nil)
    }
}
