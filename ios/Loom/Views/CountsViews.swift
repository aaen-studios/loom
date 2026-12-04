import SwiftUI

// Usage counts (docs/updates.md, "Usage counts"; render A of #600): the phone never sets a
// server up, so it asks the owner with a card at the top of the agent list, with Yes and
// No the same and neither picked, until they answer on any device. Settings has the
// switch and See exactly what's sent: the last report byte for byte, when it went, and
// the next one as it would go now. What the instance said is the model's
// (Model/Counts.swift); these draw it.

/// The question, at the top of the agent list, for the owner of a server that hasn't
/// answered yet.
struct CountsCard: View {
    let answer: (Bool) -> Void
    let see: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.m) {
            Text(countsQuestion)
                .font(Fonts.body)
                .foregroundStyle(P.ink)
                .fixedSize(horizontal: false, vertical: true)
            HStack(spacing: Tokens.Space.s + 2) {
                Button("Yes") { answer(true) }
                    .buttonStyle(LoomButtonStyle(primary: false, wide: true))
                Button("No") { answer(false) }
                    .buttonStyle(LoomButtonStyle(primary: false, wide: true))
            }
            Button(action: see) {
                Text("See what's sent")
                    .font(Fonts.small)
                    .foregroundStyle(P.ink2)
                    .underline()
            }
            .buttonStyle(.plain)
        }
        .padding(Tokens.Space.l - 2)
        .background(P.raised, in: RoundedRectangle(cornerRadius: Tokens.Radius.card + 4, style: .continuous))
        .padding(.vertical, Tokens.Space.s)
        .accessibilityIdentifier("counts-card")
    }
}

/// Settings' Usage counts: the switch, for the owner, and See exactly what's sent, for
/// anyone, since everyone's messages are counted.
struct CountsSection: View {
    @Environment(Session.self) private var session

    var body: some View {
        let model = session.model
        let c = model.counts
        Section("Usage counts") {
            Toggle(isOn: Binding(get: { c.on == true }, set: { session.send(model.setCounts($0)) })) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Send anonymous daily counts").font(Fonts.body).foregroundStyle(P.ink)
                    if !c.may {
                        Text("Your server's owner decides").font(Fonts.caption).foregroundStyle(P.ink3)
                    }
                }
            }
            .disabled(!c.may)
            NavigationLink {
                CountsView()
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text("See exactly what's sent").font(Fonts.body).foregroundStyle(P.ink)
                    if let line = c.lastLine {
                        Text(line).font(Fonts.caption).foregroundStyle(P.ink3)
                    }
                }
            }
        }
        .task { session.send(model.loadCounts()) }
    }
}

/// What's sent: the last report and the next, byte for byte.
struct CountsView: View {
    @Environment(Session.self) private var session

    var body: some View {
        let model = session.model
        let c = model.counts
        List {
            Section {
                if let last = c.last {
                    Report(body: last.body)
                }
            } header: {
                Text("Last report")
            } footer: {
                Text(c.lastSaid)
            }
            if let next = c.next {
                Section {
                    Report(body: next.body)
                } header: {
                    Text("Next report")
                } footer: {
                    Text(c.nextSaid())
                }
            }
            Section {
                Link("What these mean", destination: URL(string: "https://github.com/aaen-studios/loom/blob/main/site/docs/counts.md")!)
                    .font(Fonts.body)
            }
        }
        .navigationTitle("What's sent")
        .navigationBarTitleDisplayMode(.inline)
        .task { session.send(model.loadCounts()) }
    }

    private struct Report: View {
        let body_: String

        init(body: String) { body_ = body }

        var body: some View {
            Text(body_)
                .font(Fonts.code)
                .foregroundStyle(P.ink)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.vertical, Tokens.Space.xs)
        }
    }
}
