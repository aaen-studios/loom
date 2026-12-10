import SwiftUI

/// The secrets an agent may use without asking (LOO-702), from its chat's ⋯ menu, as the
/// desktop's settings have them under Knows: each its kind's icon, its name and where,
/// with Take off on one a place of its own lets it, and Add, a menu of the person's
/// others, the one picked its to use anywhere.
struct AgentSecretsSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    let agentId: String

    var body: some View {
        let model = session.model
        let list = model.agentSecrets?.agent == agentId ? model.agentSecrets : nil
        NavigationStack {
            Group {
                if let list {
                    List {
                        if list.secrets.isEmpty {
                            Text("None yet")
                                .font(Fonts.body)
                                .foregroundStyle(P.ink3)
                                .listRowBackground(P.raised)
                        }
                        ForEach(list.secrets) { s in
                            HStack(spacing: Tokens.Space.m) {
                                SecretKindIcon(kind: s.kind)
                                VStack(alignment: .leading, spacing: 1) {
                                    Text(s.name).font(Fonts.body).foregroundStyle(P.ink).lineLimit(1)
                                    Text(s.line).font(Fonts.caption).foregroundStyle(P.ink3).lineLimit(2)
                                }
                                Spacer(minLength: 0)
                                if s.own {
                                    Button("Take off") { session.send(model.giveSecret(s.name, to: agentId, give: false)) }
                                        .buttonStyle(.borderless)
                                }
                            }
                            .listRowBackground(P.raised)
                        }
                    }
                    .scrollContentBackground(.hidden)
                } else {
                    ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .background(P.bg)
            .navigationTitle("Secrets")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    if let others = list?.others, !others.isEmpty {
                        Menu {
                            ForEach(others) { o in
                                Button {
                                    session.send(model.giveSecret(o.name, to: agentId, give: true))
                                } label: {
                                    Label(o.name, systemImage: secretKindSymbol(o.kind))
                                }
                            }
                        } label: {
                            Text("Add")
                        }
                    }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
        .onAppear { session.send(model.askAgentUsage(agentId)) }
    }
}
