import SwiftUI

/// A loom's first agent, made on the phone (LOO-71, design B): one system sheet with its
/// brain (the loom's agent programs), its name with the die, and its colour, with its
/// thread there in that colour as it's picked. Make sends `agent.create` and closes it.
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
                    LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: 6), spacing: 12) {
                        ForEach(NewAgent.colors, id: \.self) { c in
                            Button {
                                color = c
                            } label: {
                                Circle()
                                    .fill(P.thread(c))
                                    .frame(width: 30, height: 30)
                                    .padding(3)
                                    .overlay(Circle().strokeBorder(c == color ? P.ink : .clear, lineWidth: 2))
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel(c.capitalized)
                            .accessibilityAddTraits(c == color ? .isSelected : [])
                        }
                    }
                    .padding(.vertical, 6)
                    ThreadView(mood: .idle, color: P.thread(color), large: true)
                        .frame(height: 18)
                        .accessibilityHidden(true)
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

/// The welcome's threads (LOO-71): loom's thread colours woven across the screen, each
/// its own slow wave, crossing over and under, as the desktop's first start has them.
struct WelcomeWeave: View {
    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30)) { context in
            Canvas { ctx, size in
                let t = context.date.timeIntervalSinceReferenceDate
                let colors = NewAgent.colors.prefix(7)
                let mid = size.height / 2
                for (k, name) in colors.enumerated() {
                    var path = Path()
                    let steps = max(Int(size.width / 2), 24)
                    let phase = Double(k) * 0.9
                    for i in 0...steps {
                        let u = Double(i) / Double(steps)
                        let y = mid + sin(u * .pi * 3 + phase + t * 0.6) * size.height * 0.32
                        let p = CGPoint(x: u * size.width, y: y)
                        if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
                    }
                    ctx.stroke(path, with: .color(P.thread(name)), style: StrokeStyle(lineWidth: Tokens.ThreadStroke.large, lineCap: .round))
                }
            }
        }
        .accessibilityHidden(true)
    }
}
