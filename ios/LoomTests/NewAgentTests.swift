import Foundation
import Testing
@testable import Loom

/// A loom's first agent made on the phone (LOO-71): the die, what Make sends, the sample
/// making it, and a thread easing between moods rather than jumping.
@MainActor
@Suite struct NewAgentTests {
    @Test func searchAllModelsAndMoveOnlyThisChat() async throws {
        let session = try await sampleSession()
        let model = session.model
        #expect(await eventually { model.conversation(of: "a_1") != nil })
        let chat = try #require(model.conversation(of: "a_1"))
        let args: JSON = ["agent":"a_1", "conversation":JSON(chat)]
        session.send(model.brainRequest("acp.picker", args))
        #expect(await eventually { model.brainPicker.current == "claude" })
        let devin = try #require(model.brainPicker.programs.first { $0.id == "devin" })
        #expect(devin.rows(query: "", all: false).count == 2)
        #expect(devin.rows(query: "6.3", all: true).first?.name == "GPT-6.3 Astra")
        #expect(devin.rows(query: "devin astra", all: false).count == 1)
        session.send(model.brainRequest("conversation.move", ["conversation":JSON(chat),"program":"devin","config":["model":"GPT-6.3 Astra"]]))
        #expect(await eventually { model.brainPicker.applied })
        session.send(model.brainRequest("acp.picker", args))
        #expect(await eventually { model.brainPicker.programs.first?.id == "devin" })
        #expect(model.brainPicker.programs.first?.config["model"] == "GPT-6.3 Astra")
        #expect(model.agent("a_1")?.program == "claude")
    }

    @Test func editAnotherAgentWithoutOpeningItsChatOrResendingInstructions() async throws {
        let session = try await sampleSession()
        let model = session.model
        #expect(await eventually { model.agent("a_1") != nil })
        let agent = try #require(model.agent("a_1"))
        model.select("a_2")
        var draft = AgentProfileDraft(agent)
        draft.value.forLine = "Release notes"
        model.profileDrafts[agent.id] = draft
        let frame = try #require(model.saveProfile(agent))
        #expect(frame["args"] == ["agent": "a_1", "for": "Release notes"])
        #expect(model.saveProfile(agent) == nil)
        session.send(frame)
        #expect(await eventually { model.agent("a_1")?.forLine == "Release notes" })
        #expect(model.selected == "a_2")
        #expect(model.profileDrafts.isEmpty)
    }

    @Test func lostSaveKeepsDraftAndLateAnswerDoesNotClearRetry() throws {
        let model = Model()
        let agent = Agent(id: "a", name: "Pip", color: "pink", program: "claude")
        var draft = AgentProfileDraft(agent)
        draft.value.shape = "Bun"
        model.profileDrafts[agent.id] = draft
        let first = try #require(model.saveProfile(agent))
        model.take(["t": "core.conn", "state": "offline"])
        #expect(model.profileDrafts[agent.id]?.value.shape == "Bun")
        model.take(["t": "core.conn", "state": "live"])
        let next = try #require(model.saveProfile(agent))
        model.take(["t": "result", "id": first["id"], "ok": true])
        #expect(model.profileDrafts[agent.id]?.saving == next["id"].text)
        model.take(["t": "result", "id": next["id"], "ok": false, "error": ["message": "Not available"]])
        #expect(model.profileDrafts[agent.id]?.error == "Not available")
        #expect(model.profileDrafts[agent.id]?.value.shape == "Bun")
    }

    @Test func theDieNeverRollsTheNameItHas() {
        #expect(NewAgent.roll("Pip") { _ in 0 } == "Juniper")
        #expect(NewAgent.roll("") { _ in 0 } == "Pip")
        #expect(NewAgent.names.count == 32 && !NewAgent.colors.contains("grey"))
    }

    @Test func makeSendsItsNameBrainAndColour() {
        let m = Model()
        let f = m.makeAgent(name: " Juniper ", program: "claude", color: "mint")
        #expect(f?["name"] == "agent.create" && f?["args"]["name"] == "Juniper" && f?["args"]["acp_agent"] == "claude" && f?["args"]["color"] == "mint")
        #expect(m.makeAgent(name: "  ", program: "claude", color: "mint") == nil)
        #expect(m.makeAgent(name: "Pip", program: "", color: "mint") == nil)
        // A colour that isn't one is left to the instance.
        #expect(m.makeAgent(name: "Pip", program: "claude", color: "grey")?["args"]["color"] == .null)
    }

    @Test func theSampleMakesItAndListsIt() async throws {
        let session = try await sampleSession()
        #expect(await eventually { session.model.programNames == ["claude", "codex"] })
        #expect(session.model.programTitle("claude") == "Claude Code")
        session.send(session.model.makeAgent(name: "Juniper", program: "codex", color: "teal"))
        #expect(await eventually { session.model.agents.contains { $0.name == "Juniper" && $0.color == "teal" } })
    }

    @Test func aThreadEasesFromOneMoodIntoTheNext() {
        let lift = { (m: Mood) -> Double in m == .writing ? 1 : 0 }
        #expect(ThreadView.eased(from: nil, to: .writing, blend: 0, lift) == 1)
        #expect(ThreadView.eased(from: .idle, to: .writing, blend: 0, lift) == 0)
        #expect(ThreadView.eased(from: .idle, to: .writing, blend: 0.5, lift) == 0.5)
        #expect(ThreadView.eased(from: .idle, to: .writing, blend: 1, lift) == 1)
        let early = ThreadView.eased(from: .idle, to: .writing, blend: 0.1, lift)
        #expect(early > 0 && early < 0.1, "slow at first")
    }
}
