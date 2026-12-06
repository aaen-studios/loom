import SwiftUI

/// Loom's card for access a tool lacks (Access.swift), shaped as a failed turn's card
/// (RunFailedCard): a key in the agent's colour beside what it lets the agent do, the note
/// under it where there is one, and Allow, Ask each time and Not now, the main one first.
/// Only the device the tool is on says yes, so on another the card says where, with Not
/// now alone. Once it's answered or its turn ended, one quiet line.
struct AccessCard: View {
    @Environment(Session.self) private var session
    var card: Card
    /// The agent's colour, for the key.
    var tint: Color

    var body: some View {
        if card.state != "asking" {
            let done = card.accessDone
            CardDone(icon: done.icon, how: done.how, what: card.title)
        } else {
            let access = card.access ?? AccessAsk(.null)
            let shape = RoundedRectangle(cornerRadius: Tokens.Radius.bubble, style: .continuous)
            VStack(alignment: .leading, spacing: Tokens.Space.m) {
                VStack(alignment: .leading, spacing: Tokens.Space.xs) {
                    HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
                        Image(systemName: access.kind == "folder" ? "folder" : "key")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(tint)
                        Text(card.title)
                            .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                            .foregroundStyle(P.ink)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    let line = !access.here ? "Allow it on \(access.deviceName)." : access.folder.isEmpty ? access.note : access.folder
                    if !line.isEmpty {
                        Text(line)
                            .font(access.folder.isEmpty ? Fonts.small : Fonts.mono(Tokens.PhoneSize.small))
                            .foregroundStyle(P.ink3)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                let actions = card.accessActions
                if !actions.isEmpty {
                    Flow {
                        ForEach(actions, id: \.self) { a in
                            Button(a.label) {
                                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                                session.send(session.model.answerAccess(card, a))
                            }
                            .buttonStyle(CardButtonStyle(primary: a.rawValue == card.actions.first))
                            .disabled(card.sending)
                        }
                    }
                }
                if !card.error.isEmpty {
                    Text(card.error).font(Fonts.small).foregroundStyle(P.bad)
                }
            }
            .padding(.horizontal, Tokens.Space.l)
            .padding(.vertical, Tokens.Space.m)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(P.cardFill, in: shape)
            .overlay(shape.strokeBorder(P.cardEdge, lineWidth: 1))
            .shadow(color: .black.opacity(0.07), radius: 14, y: 8)
            .accessibilityElement(children: .contain)
        }
    }
}
