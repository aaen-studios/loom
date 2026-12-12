import Foundation

// Making a loom's first agent on the phone (LOO-71, design B): one sheet with its brain,
// its name (with the die, as the desktop's) and its colour, sent as `agent.create`.

/// What the die names a new agent, as the desktop's (desktop/src/app.rs, `NAMES`).
enum NewAgent {
    static let names = ["Pip", "Juniper", "Biscuit", "Moss", "Clementine", "Otto", "Wren", "Maple", "Pickle", "Nova", "Sprout", "Bramble", "Fig", "Comet", "Pebble", "Tansy", "Waffles", "Marmalade", "Basil", "Noodle", "Hazel", "Quill", "Bean", "Ziggy", "Clover", "Puddle", "Sorrel", "Button", "Thistle", "Mochi", "Ember", "Tuppence"]

    /// The thread colours a new agent can have (design/tokens.toml), grey left for agents
    /// that are off, as the desktop's.
    static let colors = ["periwinkle", "mint", "apricot", "pink", "sky", "gold", "lavender", "coral", "moss", "teal", "plum"]

    /// A name from the die, never the one it has now.
    static func roll(_ now: String, _ pick: (Int) -> Int = { Int.random(in: 0..<$0) }) -> String {
        var i = pick(names.count)
        if names[i] == now { i = (i + 1) % names.count }
        return names[i]
    }
}

extension Model {
    func saveProfile(_ agent: Agent) -> JSON? {
        guard var draft = profileDrafts[agent.id], draft.saving == nil, !draft.changes.isEmpty,
              !draft.value.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return nil }
        let request = id("app.profile")
        draft.saving = request
        draft.error = nil
        profileDrafts[agent.id] = draft
        var args = draft.changes
        args["agent"] = JSON(agent.id)
        return ["t": "cmd", "id": JSON(request), "name": "agent.update", "args": .object(args)]
    }

    func profileAnswered(_ frame: JSON) {
        guard let key = profileDrafts.first(where: { $0.value.saving == frame["id"].text })?.key else { return }
        if frame["ok"].bool == true {
            profileDrafts[key] = nil
            dirty.insert(.agents)
        } else {
            profileDrafts[key]?.saving = nil
            profileDrafts[key]?.error = frame["error"]["message"].string ?? "Couldn't save changes."
        }
    }

    /// Makes the agent the sheet says (`agent.create`, protocol.md): its name, its brain
    /// and its colour. None without a name or a brain.
    func makeAgent(name: String, program: String, color: String) -> JSON? {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, !program.isEmpty else { return nil }
        var args: [String: JSON] = ["name": JSON(name), "acp_agent": JSON(program), "instructions": ""]
        if NewAgent.colors.contains(color) { args["color"] = JSON(color) }
        return ["t": "cmd", "id": JSON(id("app.agent")), "name": "agent.create", "args": .object(args)]
    }
}

/// Compare to the profile at first edit, not to a later sync from another device.
struct AgentProfileDraft {
    let original: Agent
    var value: Agent
    var saving: String?
    var error: String?

    init(_ agent: Agent) {
        original = agent
        value = agent
    }

    var changes: [String: JSON] {
        var args: [String: JSON] = [:]
        let name = value.name.trimmingCharacters(in: .whitespacesAndNewlines)
        let role = value.forLine.trimmingCharacters(in: .whitespacesAndNewlines)
        if name != original.name { args["name"] = JSON(name) }
        if role != original.forLine { args["for"] = JSON(role) }
        if value.instructions != original.instructions { args["instructions"] = JSON(value.instructions) }
        if value.color != original.color { args["color"] = JSON(value.color) }
        if value.shape != original.shape { args["shape"] = JSON(value.shape) }
        if value.permission != original.permission { args["permission"] = JSON(value.permission) }
        var config: [String: JSON] = [:]
        for option in original.options where value.config[option.id] != original.config[option.id] {
            config[option.id] = value.config[option.id].map { JSON($0) } ?? .null
        }
        if !config.isEmpty { args["config"] = .object(config) }
        return args
    }
}
