import SwiftUI

/// Loom's card at the end of a reply whose turn failed (RunFailed.swift), as the desktop's
/// `run_failed_view.rs` draws it: the why in one line beside the bad colour's icon, its
/// buttons under it, Try again first, and Details folded under them. The phone has no
/// Brains page or brain picker, so Sign in and Switch brain are the computer's. Once it's
/// tried again, the line alone, quiet.
struct RunFailedCard: View {
    @Environment(Session.self) private var session
    var card: Card
    @State private var open = false

    /// The buttons the phone has.
    private var actions: [FailedAction] { card.failedActions.filter { $0 == .retry || $0 == .newSession } }

    var body: some View {
        if card.state != "failed" {
            CardDone(icon: "arrow.counterclockwise", how: "Tried again", what: card.title)
        } else {
            let shape = RoundedRectangle(cornerRadius: Tokens.Radius.bubble, style: .continuous)
            VStack(alignment: .leading, spacing: Tokens.Space.m) {
                HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
                    Image(systemName: "exclamationmark.circle")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(P.bad)
                    Text(card.title)
                        .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                        .foregroundStyle(P.ink)
                        .fixedSize(horizontal: false, vertical: true)
                }
                if !actions.isEmpty {
                    Flow {
                        ForEach(Array(actions.enumerated()), id: \.offset) { k, a in
                            Button(a == .retry && card.sending ? "Trying again…" : a.label) {
                                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                                switch a {
                                case .retry: session.send(session.model.retryFailed(card.message))
                                case .newSession:
                                    if let agent = session.model.selected { session.send(session.model.newSession(with: agent)) }
                                default: break
                                }
                            }
                            .buttonStyle(CardButtonStyle(primary: k == 0))
                            .disabled(card.sending)
                        }
                    }
                }
                if !card.error.isEmpty {
                    Text(card.error).font(Fonts.small).foregroundStyle(P.bad)
                }
                Button {
                    withAnimation(.easeOut(duration: 0.15)) { open.toggle() }
                } label: {
                    HStack(spacing: Tokens.Space.xs) {
                        Image(systemName: open ? "chevron.down" : "chevron.right").font(.system(size: 10, weight: .semibold))
                        Text("Details")
                    }
                    .font(Fonts.caption)
                    .foregroundStyle(P.ink3)
                }
                .buttonStyle(.plain)
                if open {
                    Text(card.details)
                        .font(.system(size: 11, design: .monospaced))
                        .foregroundStyle(P.ink3)
                        .textSelection(.enabled)
                        .padding(.horizontal, Tokens.Space.s + 2)
                        .padding(.vertical, Tokens.Space.s)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(P.bg, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous).strokeBorder(P.line, lineWidth: 1))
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
