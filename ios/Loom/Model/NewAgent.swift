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
