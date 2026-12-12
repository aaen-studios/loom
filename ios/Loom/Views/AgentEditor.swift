import SwiftUI

/// Editing from the list must not open the agent's conversation or mark it read.
struct AgentEditor: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    let agent: Agent
    @State private var page = "Profile"
    @State private var submitted = false

    private var profile: Binding<Agent> {
        let model = session.model
        return Binding {
            model.profileDrafts[agent.id]?.value ?? agent
        } set: { value in
            var draft = model.profileDrafts[agent.id] ?? AgentProfileDraft(agent)
            guard draft.saving == nil else { return }
            draft.value = value
            draft.error = nil
            model.profileDrafts[agent.id] = draft
        }
    }

    var body: some View {
        let model = session.model
        let draft = model.profileDrafts[agent.id]
        let busy = draft?.saving != nil
        NavigationStack {
            VStack(spacing: 0) {
                Picker("Agent settings", selection: $page) {
                    ForEach(["Profile", "Brain", "Permissions"], id: \.self) { Text($0) }
                }
                .pickerStyle(.segmented)
                .padding(.horizontal, 20)
                .padding(.vertical, 10)
                Form {
                    if let error = draft?.error { Text(error).font(Fonts.small).foregroundStyle(P.ink2) }
                    switch page {
                    case "Brain": BrainChoices(agent: agent, profile: profile)
                    case "Permissions": permissions
                    default: identity
                    }
                }
                .disabled(busy)
            }
            .font(Fonts.body)
            .background(P.grouped)
            .navigationTitle(agent.name)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") {
                        model.profileDrafts[agent.id] = nil
                        dismiss()
                    }
                    .disabled(busy)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save") {
                        if let frame = model.saveProfile(agent) {
                            submitted = true
                            session.send(frame)
                        }
                    }
                    .disabled(busy || (page == "Brain" && !model.brainPicker.pending.isEmpty) || draft?.changes.isEmpty != false || model.conn != .live ||
                              profile.wrappedValue.name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
            .onChange(of: submitted && draft == nil) { _, saved in
                if saved { dismiss() }
            }
            .onChange(of: model.agents) { _, agents in
                if !agents.contains(where: { $0.id == agent.id }) { dismiss() }
            }
            .interactiveDismissDisabled(busy)
        }
    }

    @ViewBuilder private var identity: some View {
        let value = profile.wrappedValue
        Section {
            HStack(spacing: 16) {
                AgentThread(agent: value, width: 58)
                    .padding(6)
                    .background(P.thread(value.color).opacity(0.08), in: RoundedRectangle(cornerRadius: 22))
                VStack(alignment: .leading, spacing: 6) {
                    TextField("Name", text: profile.name).font(Fonts.heading)
                    TextField("Role", text: profile.forLine, axis: .vertical).font(Fonts.small)
                }
            }
            .padding(.vertical, 4)
        }
        Section("Character") {
            LazyVGrid(columns: Array(repeating: GridItem(.flexible()), count: 5), spacing: 8) {
                ForEach(LoopFace.names, id: \.self) { face in
                    let selected = value.shape == face
                    Button { profile.shape.wrappedValue = face } label: {
                        LoopFace(name: face, color: value.color, side: 38)
                            .frame(maxWidth: .infinity, minHeight: 48)
                            .background(selected ? P.thread(value.color).opacity(0.12) : .clear, in: RoundedRectangle(cornerRadius: 14))
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("\(face) character")
                    .accessibilityAddTraits(selected ? .isSelected : [])
                }
            }
            .padding(.vertical, 4)
            Button("Automatic") { profile.shape.wrappedValue = "" }.disabled(value.shape.isEmpty)
            if agent.outline != nil {
                Button("Saved shape") { profile.shape.wrappedValue = agent.shape }.disabled(value.shape == agent.shape)
            }
        }
        Section("Colour") {
            AgentColours(color: profile.color)
        }
        Section("Instructions") {
            TextField("Instructions", text: profile.instructions, axis: .vertical)
                .lineLimit(4...).font(Fonts.body)
        }
    }

    private var permissions: some View {
        Section("Ask before acting") {
            Picker("Ask before acting", selection: profile.permission) {
                Text("Use default").tag("")
                Text("Always").tag("ask")
                Text("When risky").tag("auto")
                Text("Never").tag("allow")
                if !["", "ask", "auto", "allow"].contains(agent.permission) {
                    Text("Custom").tag(agent.permission)
                }
            }
            .labelsHidden()
            .pickerStyle(.inline)
        }
    }
}

struct BrainChoices: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    let agent: Agent
    let profile: Binding<Agent>?
    @State private var query = ""
    @State private var scope: String?
    @State private var selected = ""
    @State private var picks: [String:String] = [:]
    @State private var chat: String?
    @State private var searching = false
    private var state: BrainPickerState { session.model.brainPicker }
    private var active: BrainProgram? { state.programs.first { $0.id == selected } }

    var body: some View {
        Group {
            if let error = state.error { Text(error).foregroundStyle(.secondary) }
            if !state.pending.isEmpty { ProgressView() }
            if profile != nil {
                Section("Agent default") {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack {
                            ForEach(state.programs) { brain in
                                Button {
                                    select(brain, config: brain.config)
                                    preview(brain, model: nil)
                                } label: {
                                    Text(brain.title).padding(12)
                                        .background(selected == brain.id ? P.thread(agent.color).opacity(0.16) : P.grouped, in: RoundedRectangle(cornerRadius: 12))
                                }.buttonStyle(.plain)
                            }
                        }
                    }
                    if let brain = active {
                        Button {
                            scope = brain.id
                            query = ""
                            searching = true
                            preview(brain, model: nil)
                        } label: {
                            LabeledContent("Model", value: brain.model.map { brain.label($0, picks) } ?? "All models")
                        }
                        .sheet(isPresented: $searching) {
                            NavigationStack {
                                List { catalog }
                                    .navigationTitle("All models")
                                    .navigationBarTitleDisplayMode(.inline)
                                    .toolbar { Button("Close") { searching = false } }
                            }
                        }
                    }
                }
            } else {
                catalog
            }
            if let brain = active {
                Section {
                    ForEach(brain.options.filter { $0.category != "model" && !$0.values.isEmpty }, id: \.id) { option in
                        let binding = Binding(get: { brain.choice(option, picks) }, set: { value in
                            var config = picks
                            config[option.id] = value == brain.choice(option, [:]) ? nil : value
                            select(brain, config: config)
                        })
                        if option.category == "thought_level" && option.values.count <= 5 {
                            VStack(alignment: .leading) {
                                Text("Effort")
                                Picker("Effort", selection: binding) {
                                    ForEach(option.values, id: \.value) { Text($0.name).tag($0.value) }
                                }.pickerStyle(.segmented)
                            }
                        } else {
                            Picker(option.name, selection: binding) {
                                ForEach(option.values, id: \.value) { Text($0.name).tag($0.value) }
                            }
                        }
                    }
                }
                if profile == nil, let chat {
                    Button("Apply to chat") {
                        session.send(session.model.brainRequest("conversation.move", [
                            "conversation": JSON(chat), "program": JSON(brain.id),
                            "config": .object(picks.mapValues { JSON($0) })]))
                    }.disabled(!state.pending.isEmpty || session.model.conversation != chat)
                } else if profile != nil, chat != nil {
                    Section("This chat") {
                        LabeledContent("Brain", value: session.model.programTitle(state.chatProgram))
                        if state.chatProgram != selected {
                            Toggle("Also move this chat to \(brain.title) with a summary", isOn: Binding(
                                get: { session.model.profileDrafts[agent.id]?.moveChat ?? false },
                                set: { session.model.profileDrafts[agent.id]?.moveChat = $0 }))
                        }
                    }
                }
            }
        }
        .task(id: session.model.catalogGeneration) {
            let model = session.model
            chat = model.selected == agent.id && model.room == nil ? model.conversation : model.conversation(of: agent.id)
            session.send(model.brainRequest("acp.picker", ["agent":JSON(agent.id), "editor":.bool(profile != nil),
                                                         "conversation":chat.map { JSON($0) } ?? .null]))
        }
        .onChange(of: state.current) { _, name in
            guard !name.isEmpty else { return }
            selected = profile?.wrappedValue.program ?? name
            picks = profile?.wrappedValue.config ?? active?.config ?? [:]
            if profile == nil, let devin = state.programs.first(where: { $0.id == "devin" && $0.model?.values.isEmpty != false }) {
                preview(devin, model: nil)
            } else if let brain = active, brain.options.isEmpty {
                preview(brain, model: nil)
            }
        }
        .onChange(of: state.pending) { _, pending in
            guard pending.isEmpty, state.error == nil, state.previewing == selected,
                  let brain = active, !brain.options.isEmpty, !state.applied else { return }
            let valid = picks.filter { key, value in
                brain.options.contains { $0.id == key && $0.values.contains { $0.value == value } }
            }
            if valid != picks { select(brain, config: valid) }
        }
        .onChange(of: state.applied) { _, applied in if applied && profile == nil { dismiss() } }
    }

    @ViewBuilder private var catalog: some View {
        Section {
            if scope != nil && profile == nil {
                Button("All brains", systemImage: "chevron.left") { scope = nil }
            }
            TextField("Search brains and models", text: $query)
                .accessibilityIdentifier("model-search")
                .autocorrectionDisabled().textInputAutocapitalization(.never)
        }
        ForEach(state.programs.filter { scope == nil || scope == $0.id }) { brain in
            let rows = brain.rows(query: query, all: scope != nil)
            if !rows.isEmpty || query.isEmpty || brain.title.localizedCaseInsensitiveContains(query) {
                Section {
                    if let model = brain.model, query.isEmpty {
                        Button("Use default · \(brain.defaultLabel.isEmpty ? brain.label(model, [:]) : brain.defaultLabel)") {
                            select(brain, config: [:])
                            preview(brain, model: brain.choice(model, [:]))
                            searching = false
                            scope = nil
                            query = ""
                        }
                    }
                    ForEach(rows, id: \.value) { row in
                        Button {
                            guard let option = brain.model else { return }
                            var config = selected == brain.id ? picks : brain.config
                            config[option.id] = row.value
                            select(brain, config: config)
                            preview(brain, model: row.value)
                            searching = false
                            scope = nil
                            query = ""
                        } label: {
                            HStack {
                                VStack(alignment: .leading) {
                                    Text(row.name)
                                    if !row.detail.isEmpty { Text(row.detail).font(Fonts.small).foregroundStyle(.secondary) }
                                }
                                Spacer()
                                if selected == brain.id, let option = brain.model, brain.choice(option, picks) == row.value {
                                    Image(systemName: "checkmark").foregroundStyle(P.thread(agent.color))
                                }
                            }.contentShape(Rectangle())
                        }.buttonStyle(.plain)
                    }
                } header: {
                    HStack {
                        Text(brain.title)
                        Spacer()
                        if scope == nil || brain.model == nil {
                            Button("All models") {
                                scope = brain.id
                                query = ""
                                preview(brain, model: nil)
                            }
                        }
                    }.textCase(nil)
                }
            }
        }
    }

    private func preview(_ brain: BrainProgram, model: String?) {
        guard state.preview else { return }
        let preferred = model ?? brain.model.flatMap { option in
            (selected == brain.id ? picks : brain.config)[option.id] ?? brain.defaults[option.id]
        }
        session.send(session.model.brainRequest("acp.models", ["program":JSON(brain.id), "model":preferred.map { JSON($0) } ?? .null]))
    }

    private func select(_ brain: BrainProgram, config: [String:String]) {
        let changed = selected != brain.id
        selected = brain.id
        picks = config
        guard let profile else { return }
        var value = profile.wrappedValue
        value.program = selected
        value.options = brain.options
        value.config = config
        profile.wrappedValue = value
        session.model.profileDrafts[agent.id]?.chat = chat
        if changed || selected == state.chatProgram { session.model.profileDrafts[agent.id]?.moveChat = false }
    }
}
