import SwiftUI

/// The card loom puts in an agent's reply when it makes or changes a routine
/// (RoutineCard.swift), as the desktop's routine card draws it, in the cards' frame: the
/// repeat tile, its name with the agent's thread, where it posts, and On or Off; then when
/// it runs, what its gate wakes its agent for and checks, and the day in a line; and Open,
/// Test the gate or Add a gate, and Details, its prompt and its own script. One its agent
/// just made asks Keep, which the card then says on every device, or Change, which starts
/// the person's message about it.
struct RoutineCardView: View {
    @Environment(Session.self) private var session
    var card: Card
    var tint: Color
    @State private var open = false

    var body: some View {
        if let r = card.routineCard {
            let e = r.estimate
            CardFrame(card.title, sub: r.posts, lead: AnyView(CardIcon(icon: "repeat", tint: P.ink2)), side: AnyView(pill(r)), tint: tint, subWords: true) {
                VStack(alignment: .leading, spacing: Tokens.Space.s) {
                    if !e.when.isEmpty {
                        row("clock", P.ink3) {
                            Text(e.when).fontWeight(.semibold).foregroundStyle(P.ink) + Text(e.hours.isEmpty ? "" : ", \(e.hours)").foregroundStyle(P.ink2)
                        }
                    }
                    if !e.gate.isEmpty {
                        HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
                            Group {
                                if e.warn {
                                    Image(systemName: "exclamationmark.circle").font(.system(size: 13, weight: .semibold)).foregroundStyle(P.warn)
                                } else if card.badge != nil {
                                    BadgeView(badge: card.badge, size: 16)
                                } else {
                                    Image(systemName: "line.3.horizontal.decrease.circle").font(.system(size: 13)).foregroundStyle(P.ink3)
                                }
                            }
                            .frame(width: 18)
                            .alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + 4 }
                            VStack(alignment: .leading, spacing: 2) {
                                Text(e.gate).foregroundStyle(e.warn ? P.warn : P.ink2)
                                if !e.detail.isEmpty {
                                    Text(e.detail)
                                        .font(Fonts.mono(Tokens.PhoneSize.caption - 0.5, relativeTo: .caption))
                                        .foregroundStyle(P.ink3)
                                        .lineLimit(2)
                                }
                            }
                        }
                    }
                    if e.gated && !e.said.isEmpty {
                        row("bolt", P.ink3) { Text(e.said).foregroundStyle(P.ink2) }
                    }
                    if let t = r.test {
                        HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
                            let ink = t.status == "failed" ? P.bad : t.status == "wake" ? P.ok : P.ink3
                            Text(t.pill)
                                .font(Fonts.ui(Tokens.PhoneSize.caption, .medium))
                                .foregroundStyle(ink)
                                .padding(.horizontal, 6).padding(.vertical, 1)
                                .background(ink.opacity(0.16), in: RoundedRectangle(cornerRadius: Tokens.Radius.row))
                            Text(t.said).foregroundStyle(P.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                    }
                    if r.details && !r.prompt.isEmpty {
                        Text(r.prompt)
                            .foregroundStyle(P.ink2)
                            .padding(Tokens.Space.m)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(P.cardInset, in: RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous))
                            .textSelection(.enabled)
                    }
                    if r.details && !r.script.isEmpty {
                        Text(r.script)
                            .font(Fonts.mono(Tokens.PhoneSize.caption, relativeTo: .caption))
                            .foregroundStyle(P.ink2)
                            .padding(Tokens.Space.m)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(P.cardInset, in: RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous))
                            .textSelection(.enabled)
                    }
                }
                .font(Fonts.small)
                Flow {
                    // One its agent just made asks Keep or Change (LOO-455).
                    if r.asks {
                        Button("Keep") {
                            session.send(session.model.keepRoutineCard(message: card.message, card: card.id))
                        }
                        .buttonStyle(CardButtonStyle(primary: true))
                        Button("Change") {
                            session.model.startWords = changeRoutineWords(card.title)
                        }
                        .buttonStyle(CardButtonStyle())
                    }
                    Button("Open") {
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        open = true
                    }
                    .buttonStyle(CardButtonStyle(primary: !r.asks))
                    if e.warn {
                        Button("Add a gate") {
                            session.send(session.model.addGate(card.title))
                        }
                        .buttonStyle(CardButtonStyle())
                    } else if e.gated {
                        let testing = r.test?.status == "running"
                        Button(testing ? "Testing…" : "Test the gate") {
                            session.send(session.model.testRoutineCard(card.routine))
                        }
                        .buttonStyle(CardButtonStyle())
                        .disabled(testing)
                    }
                    if !r.prompt.isEmpty || !r.script.isEmpty {
                        Button("Details") {
                            session.model.toggleRoutineCard(card.routine)
                        }
                        .buttonStyle(CardButtonStyle())
                    }
                }
            }
            .frame(maxWidth: 420, alignment: .leading)
            .sheet(isPresented: $open) {
                NavigationStack { RoutinePage(routine: card.routine) }
                    .onAppear {
                        session.model.loadRoutines()
                        session.flush()
                    }
            }
            .onAppear {
                // The routine as it is now, once the person's routines are here.
                if session.model.routineList.isEmpty {
                    session.model.routinesStale = true
                    session.flush()
                }
            }
        }
    }

    /// On or Off, or what it costs a day in the warning's colour for one that runs often
    /// and wakes its agent each time.
    private func pill(_ r: RoutineCard) -> some View {
        let warn = r.estimate.warn && r.on
        let ink = warn ? P.warn : r.on ? P.ok : P.ink3
        return Text(warn && !r.estimate.said.isEmpty ? r.estimate.said : r.on ? "On" : "Off")
            .font(Fonts.ui(Tokens.PhoneSize.caption, .medium))
            .foregroundStyle(ink)
            .lineLimit(1)
            .padding(.horizontal, 7).padding(.vertical, 2)
            .background(ink.opacity(0.14), in: Capsule())
    }

    /// A line of the card: its symbol, then its words.
    private func row(_ symbol: String, _ ink: Color, _ words: () -> Text) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
            Image(systemName: symbol).font(.system(size: 12, weight: .medium)).foregroundStyle(ink).frame(width: 18)
            words().fixedSize(horizontal: false, vertical: true)
        }
    }
}
