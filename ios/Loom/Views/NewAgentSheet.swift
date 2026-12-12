import SwiftUI

/// A loom's first agent, made on the phone (LOO-71, design B): one system sheet with its
/// brain (the loom's agent programs), its name with the die, and its colour, with its
/// Loop in the chosen colour. Make sends `agent.create` and closes it.
struct NewAgentSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    @State private var program = ""
    @State private var name = NewAgent.roll("")
    @State private var color = NewAgent.colors[0]

    var body: some View {
        let model = session.model
        NavigationStack {
            Form {
                Section("Brain") {
                    Picker("Brain", selection: $program) {
                        ForEach(model.programNames, id: \.self) { p in
                            Text(model.programTitle(p)).tag(p)
                        }
                    }
                    .labelsHidden()
                    .pickerStyle(.inline)
                }
                Section("Name") {
                    HStack {
                        LoopFace(name: name.trimmingCharacters(in: .whitespacesAndNewlines), color: color, side: 44)
                            .animation(.easeOut(duration: 0.2), value: color)
                        TextField("Name", text: $name)
                            .font(Fonts.body)
                            .textInputAutocapitalization(.words)
                        Button {
                            name = NewAgent.roll(name)
                        } label: {
                            Image(systemName: "die.face.5")
                        }
                        .buttonStyle(.borderless)
                        .accessibilityLabel("Another name")
                    }
                }
                Section("Colour") {
                    AgentColours(color: $color)
                }
            }
            .navigationTitle("New agent")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Make") {
                        session.send(model.makeAgent(name: name, program: program, color: color))
                        dismiss()
                    }
                    .disabled(name.trimmingCharacters(in: .whitespaces).isEmpty || program.isEmpty)
                }
            }
            .onAppear {
                if program.isEmpty { program = model.programNames.first ?? "" }
            }
        }
    }
}

struct AgentColours: View {
    @Binding var color: String

    var body: some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 6), count: 6), spacing: 6) {
            ForEach(NewAgent.colors, id: \.self) { c in
                Button { color = c } label: {
                    Circle()
                        .fill(P.thread(c))
                        .frame(width: 30, height: 30)
                        .padding(3)
                        .overlay(Circle().strokeBorder(c == color ? P.ink : .clear, lineWidth: 2))
                        .frame(height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(c.capitalized)
                .accessibilityAddTraits(c == color ? .isSelected : [])
            }
        }
    }
}
