import SwiftUI

/// What a lead in Background mode is working on, over the composer while any of its
/// workers is (docs/agents.md, "Background mode"): "Working on N things", which opens a system
/// sheet with a row per worker.
struct WorkersLine: View {
    @Environment(Session.self) private var session
    let agent: Agent
    @State private var open = false

    var body: some View {
        let n = session.model.workersHere.count
        Button {
            open = true
        } label: {
            HStack(spacing: Tokens.Space.s) {
                ThreadView(mood: .idle, color: P.thread(agent.color))
                    .frame(width: 18, height: 10)
                Text(n == 1 ? "Working on 1 thing" : "Working on \(n) things")
                    .font(Fonts.ui(Tokens.PhoneSize.small, .regular))
                    .foregroundStyle(P.ink2)
                Spacer(minLength: 0)
                Image(systemName: "chevron.up")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(P.ink3)
            }
            .padding(.horizontal, Tokens.Space.l)
            .padding(.vertical, Tokens.Space.xs)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("workers-line")
        .sheet(isPresented: $open) {
            WorkersSheet(agent: agent)
        }
        .onAppear {
            // `-workers open` or `-workers peek` at launch opens the sheet, for screenshots.
            let args = ProcessInfo.processInfo.arguments
            if let i = args.firstIndex(of: "-workers"), i + 1 < args.count, ["open", "peek"].contains(args[i + 1]) {
                DispatchQueue.main.asyncAfter(deadline: .now() + 1) { open = true }
            }
        }
    }
}

/// The line of a lead's turn handed on to a worker (docs/agents.md, "The lead and its
/// workers"): loom's words, not the agent's, across the chat as the desktop draws it,
/// with Peek while the worker is at work, which opens the sheet on its steps, and how
/// it ended once it has.
struct HandedLine: View {
    @Environment(Session.self) private var session
    let worker: String
    let agent: Agent
    @State private var open = false

    var body: some View {
        let w = session.model.workers.all.first { $0.id == worker }
        HStack(spacing: Tokens.Space.m) {
            Rectangle().fill(P.line).frame(height: 1)
            HStack(spacing: Tokens.Space.xs + 2) {
                Image(systemName: "arrow.right").font(.system(size: 10, weight: .semibold))
                Text("Carried on in the background")
                if let w, w.open {
                    Text("·")
                    Button("Peek") { open = true }
                        .buttonStyle(.plain)
                        .fontWeight(.medium)
                        .foregroundStyle(P.thread(agent.color))
                        .accessibilityIdentifier("handed-peek")
                } else if let w {
                    Text("·")
                    Text(Self.ended(w))
                }
            }
            .font(Fonts.caption)
            .foregroundStyle(P.ink3)
            .lineLimit(1)
            .fixedSize()
            Rectangle().fill(P.line).frame(height: 1)
        }
        .frame(minHeight: 22)
        .sheet(isPresented: $open) {
            WorkersSheet(agent: agent, peek: worker)
        }
    }

    /// How a worker that's no longer at work ended, and how long it ran.
    static func ended(_ w: Worker) -> String {
        let ran = w.when()
        switch w.state {
        case "done": return "done, took \(ran)"
        case "failed": return "failed after \(ran)"
        default: return "stopped after \(ran)"
        }
    }
}

/// A lead's workers: one row each, its job and how long it's run. A tap peeks at its
/// steps, or shows its computer for one on the computer; a swipe stops it, and Stop
/// Everything stops them all. Opened from a handed-on turn's line, it starts on that
/// worker (`peek`).
struct WorkersSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    let agent: Agent
    var peek: String? = nil
    @State private var path: [String] = []
    @State private var computer = false

    var body: some View {
        let model = session.model
        let workers = model.workersHere
        NavigationStack(path: $path) {
            TimelineView(.periodic(from: .now, by: 1)) { time in
                List {
                    Section {
                        ForEach(workers) { w in
                            Button {
                                if w.place == "computer" {
                                    computer = true
                                } else {
                                    model.peekWorker(w.id)
                                    session.flush()
                                    path.append(w.id)
                                }
                            } label: {
                                WorkerRow(worker: w, tint: P.thread(agent.color), now: time.date)
                            }
                            .swipeActions {
                                Button("Stop", role: .destructive) { session.send(model.stopWorker(w.id)) }
                            }
                        }
                    } footer: {
                        Text("Swipe a row to stop it.")
                    }
                    Section {
                        Button("Stop Everything", role: .destructive) {
                            session.send(model.stopWorkers(agent.id))
                        }
                        .frame(maxWidth: .infinity)
                    }
                }
                .listStyle(.insetGrouped)
                .scrollContentBackground(.hidden)
            }
            .navigationTitle(workers.count == 1 ? "Working on 1 thing" : "Working on \(workers.count) things")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Close", systemImage: "xmark") { dismiss() }
                }
            }
            .navigationDestination(for: String.self) { id in
                WorkerPeekView(id: id)
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .sheet(isPresented: $computer) {
            ComputerSheet(agentId: agent.id)
                .presentationDetents([.medium, .large])
        }
        // Once none is at work, there's nothing to show.
        .onChange(of: workers.isEmpty) { _, empty in
            if empty { dismiss() }
        }
        .onAppear {
            if let peek, let w = workers.first(where: { $0.id == peek }) {
                if w.place == "computer" {
                    computer = true
                } else {
                    model.peekWorker(w.id)
                    session.flush()
                    path = [w.id]
                }
                return
            }
            let args = ProcessInfo.processInfo.arguments
            if let i = args.firstIndex(of: "-workers"), i + 1 < args.count, args[i + 1] == "peek", let first = workers.first {
                model.peekWorker(first.id)
                session.flush()
                path = [first.id]
            }
        }
    }
}

private struct WorkerRow: View {
    let worker: Worker
    let tint: Color
    let now: Date

    var body: some View {
        HStack(spacing: Tokens.Space.m) {
            Image(systemName: worker.symbol)
                .foregroundStyle(tint)
                .frame(width: 24)
            VStack(alignment: .leading, spacing: 2) {
                Text(worker.job)
                    .font(Fonts.body)
                    .foregroundStyle(P.ink)
                    .lineLimit(1)
                Text(worker.asked.isEmpty ? worker.when(now) : worker.asked)
                    .font(Fonts.ui(Tokens.PhoneSize.small, .regular))
                    .foregroundStyle(P.ink3)
                    .lineLimit(2)
            }
            Spacer(minLength: 0)
            if worker.place != "computer" {
                Image(systemName: "chevron.right")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(.tertiary)
            }
        }
        .contentShape(Rectangle())
    }
}

/// A worker's newest steps, the newest last, and where it works, with Stop.
struct WorkerPeekView: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    let id: String

    var body: some View {
        let model = session.model
        let worker = model.workers.all.first { $0.id == id }
        let peek = model.workers.peek?.worker == id ? model.workers.peek : nil
        let tint = P.thread(model.agents.first { $0.id == worker?.agent }?.color ?? "")
        TimelineView(.periodic(from: .now, by: 1)) { time in
            List {
                Section {
                    let steps = peek?.steps ?? []
                    ForEach(Array(steps.enumerated()), id: \.offset) { k, step in
                        HStack(spacing: Tokens.Space.m) {
                            Circle()
                                .fill(k == steps.count - 1 ? tint : P.ink3)
                                .frame(width: 6, height: 6)
                            Text(step).font(Fonts.body).foregroundStyle(P.ink)
                        }
                    }
                    if steps.isEmpty, let words = peek?.words, !words.isEmpty {
                        Text(String(words.suffix(300))).font(Fonts.body).foregroundStyle(P.ink2)
                    }
                    if let asked = worker?.asked, !asked.isEmpty {
                        Text(asked).font(Fonts.body).foregroundStyle(P.ink)
                    }
                } footer: {
                    if let worker {
                        Text(worker.path.isEmpty ? worker.when(time.date) : "\(worker.when(time.date)) · in \(worker.path)")
                    }
                }
            }
            .listStyle(.insetGrouped)
            .scrollContentBackground(.hidden)
        }
        .navigationTitle(worker?.job ?? "")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button("Stop", role: .destructive) {
                    session.send(model.stopWorker(id))
                    dismiss()
                }
                .tint(P.bad)
            }
        }
        // A worker that ended goes back to the list.
        .onChange(of: worker?.open ?? false) { _, open in
            if !open { dismiss() }
        }
    }
}
