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
                    case "Brain": brain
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
                    .disabled(busy || draft?.changes.isEmpty != false || model.conn != .live ||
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

    @ViewBuilder private var brain: some View {
        Section {
            LabeledContent("Provider", value: session.model.programTitle(agent.program))
            ForEach(agent.options.filter { !$0.values.isEmpty }, id: \.id) { option in
                let selected = Binding<String>(
                    get: { profile.wrappedValue.config[option.id] ?? "" },
                    set: { profile.wrappedValue.config[option.id] = $0.isEmpty ? nil : $0 })
                Picker(option.name, selection: selected) {
                    Text("Use default").tag("")
                    ForEach(option.values.filter { !$0.value.isEmpty }, id: \.value) { Text($0.name).tag($0.value) }
                }
            }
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
