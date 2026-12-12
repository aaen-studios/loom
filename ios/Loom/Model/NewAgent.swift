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
        if let chat = draft.chat, draft.original.program != draft.value.program || draft.moveChat {
            args["conversation"] = JSON(chat)
            args["move_chat"] = .bool(draft.moveChat)
        }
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
    var chat: String?
    var moveChat = false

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
        if value.program != original.program { args["acp_agent"] = JSON(value.program) }
        if moveChat { args["move_chat"] = true }
        var config: [String: JSON] = [:]
        let previous = value.program == original.program ? original.config : [:]
        for key in Set(previous.keys).union(value.config.keys) where value.config[key] != previous[key] {
            config[key] = value.config[key].map { JSON($0) } ?? .null
        }
        if !config.isEmpty { args["config"] = .object(config) }
        return args
    }
}

struct BrainPickerState {
    var pending = ""
    var programs: [BrainProgram] = []
    var current = ""
    var chatProgram = ""
    var preview = false
    var previewing = ""
    var error: String?
    var applied = false

    mutating func receive(_ frame: JSON) -> Bool {
        let id = frame["id"].text
        guard id.hasPrefix("app.brain_") else { return false }
        guard pending == id else { return true }
        pending = ""
        error = frame["error"]["message"].string
        guard error == nil else { return true }
        let value = frame["value"]
        if !value["programs"].isNull {
            programs = value["programs"].array.map(BrainProgram.init)
            current = value["current"].text
            chatProgram = value["chat"].text
            preview = value["preview"].bool == true
        } else if !value["options"].isNull {
            if let index = programs.firstIndex(where: { $0.id == previewing }), !value["options"].array.isEmpty {
                let start = programs[index].model?.start
                programs[index].options = value["options"].array.map(ConfigOption.init)
                if let start, let i = programs[index].options.firstIndex(where: { $0.category == "model" }) {
                    programs[index].options[i].start = start
                }
            }
        } else {
            applied = true
        }
        return true
    }
}

struct BrainProgram: Identifiable, Equatable {
    let id: String
    let title: String
    let defaultLabel: String
    var options: [ConfigOption]
    let defaults: [String:String]
    let config: [String:String]
    var model: ConfigOption? { options.first { $0.category == "model" } }

    init(_ row: JSON) {
        id = row["name"].text
        title = row["title"].text
        defaultLabel = row["default_label"].text
        options = row["options"].array.map(ConfigOption.init)
        defaults = stringsOf(row["defaults"])
        config = stringsOf(row["config"])
    }

    func choice(_ option: ConfigOption, _ picks: [String:String]) -> String {
        for value in [picks[option.id], defaults[option.id]].compactMap({ $0 }) {
            if option.values.contains(where: { $0.value == value }) { return value }
        }
        return option.start
    }

    func label(_ option: ConfigOption, _ picks: [String:String]) -> String {
        let value = choice(option, picks)
        return option.values.first(where: { $0.value == value })?.name ?? value
    }

    func rows(query: String, all: Bool) -> [ConfigValue] {
        guard let model else { return [] }
        let terms = query.split(whereSeparator: \.isWhitespace)
        if terms.isEmpty {
            if all { return model.values }
            let selected = choice(model, config)
            let first = model.values.filter { $0.value == selected }
            return Array((first + model.values.filter { $0.value != selected }).prefix(2))
        }
        let matches = model.values.filter { row in
            terms.allSatisfy { "\(title) \(row.name) \(row.value)".localizedCaseInsensitiveContains(String($0)) }
        }
        func position(_ row: ConfigValue) -> Int {
            guard let match = row.name.range(of: query, options: .caseInsensitive) else { return Int.max }
            return match.lowerBound.utf16Offset(in: row.name)
        }
        return matches.sorted { position($0) < position($1) }
    }
}

extension Model {
    func brainRequest(_ command: String, _ args: JSON) -> JSON {
        let request = id("app.brain")
        if command == "acp.picker" { brainPicker = BrainPickerState() }
        brainPicker.pending = request
        brainPicker.previewing = args["program"].text
        brainPicker.error = nil
        return ["t":"cmd", "id":JSON(request), "name":JSON(command), "args":args]
    }
}
