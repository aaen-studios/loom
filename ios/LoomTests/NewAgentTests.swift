import Foundation
import Testing
@testable import Loom

/// A loom's first agent made on the phone (LOO-71): the die, what Make sends, the sample
/// making it, and a thread easing between moods rather than jumping.
@MainActor
@Suite struct NewAgentTests {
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
