import SwiftUI

/// Loom's card under a reply where a group chat member went on on its backup
/// (MemberBackup.swift), as the desktop's `member_backup_view.rs` draws it: the member's
/// thread and name, the rest of the title, and Move back under it. Once the member is
/// moved, leaves the group chat or is deleted, one quiet line saying so.
struct MemberBackupRow: View {
    @Environment(Session.self) private var session
    var card: Card

    var body: some View {
        let agent = session.model.agent(card.agent)
        switch session.model.memberBackupShown(card) {
        case let .done(said):
            HStack(spacing: Tokens.Space.s + 2) {
                Group {
                    if let agent {
                        ThreadView(mood: .idle, color: P.thread(agent.color))
                            .frame(width: 18, height: 10)
                    } else {
                        Image(systemName: "arrow.left.arrow.right")
                            .font(.system(size: 10, weight: .semibold))
                    }
                }
                .frame(width: 20, height: 20)
                Text(said)
                    .foregroundStyle(P.ink2)
                    .fontWeight(.medium)
                    .lineLimit(1)
                    .truncationMode(.tail)
            }
            .font(Fonts.small)
            .foregroundStyle(P.ink3)
            .padding(.horizontal, Tokens.Space.xs)
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
        case let .on(name, rest, from, going, error):
            let shape = RoundedRectangle(cornerRadius: Tokens.Radius.bubble, style: .continuous)
            VStack(alignment: .leading, spacing: Tokens.Space.m) {
                HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.xs + 2) {
                    if let agent {
                        ThreadView(mood: .idle, color: P.thread(agent.color))
                            .frame(width: 18, height: 10)
                    }
                    (Text(name).foregroundStyle(agent.map { P.thread($0.color) } ?? P.ink) + Text(" \(rest)").foregroundStyle(P.ink))
                        .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                        .fixedSize(horizontal: false, vertical: true)
                }
                Button {
                    UIImpactFeedbackGenerator(style: .light).impactOccurred()
                    session.send(session.model.moveMemberBack(card))
                } label: {
                    Label(memberBackLabel(name, from: from, going: going), systemImage: "arrow.uturn.backward")
                }
                .buttonStyle(CardButtonStyle(primary: true))
                .disabled(going)
                if !error.isEmpty {
                    Text(error).font(Fonts.small).foregroundStyle(P.bad)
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
