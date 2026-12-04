import SwiftUI

/// The update bar (PLAN.md, "Updates and versions"): a capsule over the agents list near
/// the bottom edge, as the core says it (`core.store`, core/store.calx). "loom 0.7.2 is
/// available · Update" opens the App Store's page; with no newer version there, it says
/// the server runs a newer loom than the app. Update and × both hide it until a newer
/// version.
struct StoreBarView: View {
    @Environment(Session.self) private var session
    @Environment(\.openURL) private var openURL
    var bar: StoreBar

    var body: some View {
        HStack(spacing: Tokens.Space.xs) {
            if let version = bar.version {
                Text("loom \(version) is available")
                    .foregroundStyle(P.ink)
                Text("·").foregroundStyle(P.ink3)
                Button {
                    if let url = bar.url { openURL(url) }
                    hide()
                } label: {
                    Text("Update").fontWeight(.semibold).foregroundStyle(P.ink)
                }
                .buttonStyle(.plain)
            } else if let server = bar.server {
                Text("The server runs loom \(server), newer than this app")
                    .foregroundStyle(P.ink)
                    .lineLimit(2)
            }
            Button(action: hide) {
                Image(systemName: "xmark")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(P.ink3)
                    .frame(width: 28, height: 28)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Close")
        }
        .font(Fonts.ui(Tokens.PhoneSize.small + 1))
        .padding(.leading, Tokens.Space.l + 2)
        .padding(.trailing, Tokens.Space.s)
        .padding(.vertical, Tokens.Space.xs)
        .frame(minHeight: 44)
        .modifier(GlassCapsule())
        .padding(.horizontal, Tokens.PhoneSpace.gutter)
        .padding(.bottom, Tokens.Space.s)
    }

    private func hide() {
        session.send(session.model.hideStoreBar())
    }
}

/// The system's glass in a capsule where there is one, its bar material with a hairline
/// and a soft shadow before it.
private struct GlassCapsule: ViewModifier {
    func body(content: Content) -> some View {
        if #available(iOS 26, *) {
            content.glassEffect(.regular, in: .capsule)
        } else {
            content
                .background(.bar, in: Capsule())
                .overlay(Capsule().strokeBorder(P.lineStrong, lineWidth: 0.5))
                .shadow(color: .black.opacity(0.12), radius: 14, y: 6)
        }
    }
}

#Preview("An update") {
    StoreBarView(bar: StoreBar(version: "0.7.2", url: URL(string: "https://apps.apple.com/app/id1")))
        .environment(Session(sample: true))
}

#Preview("A newer server") {
    StoreBarView(bar: StoreBar(server: "0.7.3"))
        .environment(Session(sample: true))
}
