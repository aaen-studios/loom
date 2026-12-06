import SwiftUI

// Asks from chat apps in the chat (LOO-709, design C as Elliot picked it): someone else's
// ask as one thin, quiet note across the chat, and where the person's own ask came from and
// where a reply went, under them. Their messages in the thread it went in sit on the left.

/// Someone else's ask from a chat app, centred across the chat, thin and dim: the app's
/// mark, "Ola asked in #mc-admins", how it stands and a chevron. A tap opens the thread
/// of the agent's it went in.
struct ChatAskLine: View {
    @Environment(Session.self) private var session
    var line: ChatLine

    var body: some View {
        let (asked, status) = line.words
        Button {
            session.model.openAsk(line)
        } label: {
            HStack(spacing: 5) {
                if let mark = line.via?.mark {
                    Image(mark).renderingMode(.template).resizable().scaledToFit().frame(width: 12, height: 12)
                }
                Text(status.isEmpty ? asked : "\(asked) · \(status)")
                    .lineLimit(1)
                if !line.conversation.isEmpty {
                    Image(systemName: "chevron.right").font(.system(size: 9, weight: .regular))
                }
            }
            .font(Fonts.ui(Tokens.PhoneSize.caption))
            .foregroundStyle(P.ink3.opacity(line.status == "waiting" ? 1 : 0.8))
            .frame(maxWidth: .infinity)
            .padding(.vertical, 2)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(line.conversation.isEmpty)
        .accessibilityLabel(status.isEmpty ? asked : "\(asked), \(status)")
    }
}

/// Where a message came from or went on a chat app, quiet, under it on its side: "in
/// #mc-admins" under the person's own ask, "Sent to #mc-admins" under a reply that went
/// back. A tap opens the message there.
struct ViaLine: View {
    var words: String
    var via: Via

    var body: some View {
        Button {
            if let url = URL(string: via.url), !via.url.isEmpty { UIApplication.shared.open(url) }
        } label: {
            HStack(spacing: 4) {
                if let mark = via.mark {
                    Image(mark).renderingMode(.template).resizable().scaledToFit().frame(width: 11, height: 11)
                }
                Text(words).lineLimit(1)
            }
            .font(Fonts.caption)
            .foregroundStyle(P.ink3)
        }
        .buttonStyle(.plain)
        .disabled(via.url.isEmpty)
    }
}

/// Someone else's message from a chat app, in the thread of the agent's their ask went in,
/// as LOO-710's design A has it: on the left in an outlined bubble, their initial in a small
/// round avatar beside it, and their name with the app's mark and "on Discord" over it.
struct TheirMessage: View {
    var message: Message

    var body: some View {
        let name = message.theirs ?? ""
        let words = message.blocks.filter { $0.kind == "text" }.map(\.text).joined(separator: "\n")
        VStack(alignment: .leading, spacing: Tokens.Space.xs) {
            HStack(spacing: 4) {
                Text(name).font(Fonts.ui(Tokens.PhoneSize.caption, .medium)).foregroundStyle(P.ink)
                if let mark = message.via?.mark {
                    Image(mark).renderingMode(.template).resizable().scaledToFit().frame(width: 11, height: 11).foregroundStyle(P.ink3)
                }
                if message.via?.app == "discord" {
                    Text("on Discord").font(Fonts.caption).foregroundStyle(P.ink3)
                }
            }
            .padding(.leading, 30)
            MarkdownView(words, keepBreaks: true, font: Fonts.body, fill: false)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, Tokens.Space.l)
                .padding(.vertical, Tokens.Space.s + 3)
                .overlay(UnevenRoundedRectangle(topLeadingRadius: Tokens.Radius.bubbleJoined, bottomLeadingRadius: Tokens.Radius.bubble, bottomTrailingRadius: Tokens.Radius.bubble, topTrailingRadius: Tokens.Radius.bubble, style: .continuous).strokeBorder(P.lineStrong, lineWidth: 1))
                // Their avatar where an agent's thread hangs, left of the bubble.
                .overlay(alignment: .topLeading) {
                    Text(String(name.prefix(1)).uppercased())
                        .font(Fonts.ui(11, .semibold))
                        .foregroundStyle(P.ink2)
                        .frame(width: 22, height: 22)
                        .background(P.raised2, in: Circle())
                        .offset(x: -30)
                }
                .padding(.leading, 30)
        }
        .padding(.trailing, 48)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}
