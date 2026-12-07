import SwiftUI
import UIKit

// Reactions on screen (docs/chat.md, "Reactions"): the emoji on a message's bubble, and
// what a long press offers to put one on.

/// A message's reactions, on its bubble's bottom-left edge as the desktop draws them: each
/// emoji once, in the order it first came, on a disc of the chat's own colour, with no count
/// or name. A tap puts the person's own of it on, or takes theirs off.
struct ReactionMarks: View {
    @Environment(Session.self) private var session
    var message: Message

    /// How far they hang below the bubble: half their height, so they sit on its edge.
    static let hang: CGFloat = 12

    var body: some View {
        let model = session.model
        HStack(spacing: 2) {
            ForEach(Reaction.shown(message.reactions), id: \.emoji) { r in
                Button {
                    session.send(model.toggleReaction(message, r.emoji))
                } label: {
                    EmojiPicture(emoji: r.emoji, side: 16, paths: model.emoji.paths)
                        .frame(width: 2 * Self.hang, height: 2 * Self.hang)
                        .background(P.bg, in: Circle())
                        .contentShape(Circle().inset(by: -6))
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Emoji.asNames(r.emoji))
                .accessibilityValue(who(r))
                .accessibilityHint(r.mine ? "Takes your reaction off" : "Puts your reaction on")
            }
        }
    }

    /// Who put it on, for VoiceOver: "You and Builder".
    private func who(_ r: Reaction.Shown) -> String {
        let names = (r.mine ? ["You"] : []) + r.agents.map { session.model.agent($0)?.name ?? "An agent" }
        return names.count < 2 ? names.joined() : names.dropLast().joined(separator: ", ") + " and " + names.last!
    }
}

/// The top row of a message's long-press menu, as the desktop's bar has it: 👍 ❤️ 😂, each
/// the person's own on or off, a smiley for the whole picker, and Reply.
struct ReactionRow: View {
    @Environment(Session.self) private var session
    var message: Message
    var picker: () -> Void
    var reply: (() -> Void)?

    var body: some View {
        let model = session.model
        ControlGroup {
            ForEach(Reaction.bar, id: \.self) { e in
                Toggle(isOn: Binding(get: { message.reactions.contains { $0.emoji == e && $0.mine } }, set: { on in
                    session.send(model.react(message.id, e, on: on))
                })) {
                    // The row shows its picture; its words are what VoiceOver says.
                    Label {
                        Text(e)
                    } icon: {
                        if let image = Emoji.picture(of: e, side: 26, paths: model.emoji.paths) {
                            Image(uiImage: image.withRenderingMode(.alwaysOriginal))
                        }
                    }
                }
                // Picked, the menu closes, as for its other items.
                .menuActionDismissBehavior(.enabled)
            }
            Button(action: picker) {
                Label("More emoji", systemImage: "face.smiling")
            }
            if let reply {
                Button(action: reply) {
                    Label("Reply", systemImage: "arrowshape.turn.up.left")
                }
            }
        }
        .controlGroupStyle(.palette)
    }
}

/// The whole emoji picker for a reaction, in a sheet: a tap puts that emoji on the message
/// and closes it.
struct ReactionPickerSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    var message: Message

    var body: some View {
        EmojiPicker(close: { dismiss() }) { item in
            session.send(session.model.react(message.id, item.emoji, on: true))
            session.send(session.model.emoji.used(item.emoji))
            dismiss()
        }
        .padding(.top, Tokens.Space.l)
        // Its groups, unless they're here in this skin tone, without the composer's
        // picker coming up under it.
        .onAppear { session.send(session.model.emoji.picker()) }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }
}
