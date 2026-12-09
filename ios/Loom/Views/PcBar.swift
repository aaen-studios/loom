import SwiftUI

/// The bar at the top of an agent's chat while it has the mouse and keys on one of the
/// person's PCs (LOO-858): the mouse in its colour, "Using Desk PC", and Stop, which
/// takes them back from here.
struct PcBar: View {
    var held: PcHeld
    var tint: Color
    var stop: () -> Void

    var body: some View {
        HStack(spacing: Tokens.Space.s) {
            Image(systemName: "computermouse")
                .font(.system(size: 14, weight: .semibold))
                .foregroundStyle(tint)
            Text(held.words)
                .font(Fonts.ui(Tokens.PhoneSize.small, .medium))
                .foregroundStyle(P.ink)
                .lineLimit(1)
            Spacer(minLength: 0)
            Button("Stop") {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                stop()
            }
            .buttonStyle(CardButtonStyle(primary: false))
        }
        .padding(.leading, Tokens.Space.m)
        .padding(.trailing, Tokens.Space.xs)
        .padding(.vertical, Tokens.Space.xs)
        .background(P.raised, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(P.line, lineWidth: 1))
        .padding(.horizontal, Tokens.Space.m)
        .padding(.top, Tokens.Space.xs)
        .background(P.bg)
        .accessibilityElement(children: .contain)
    }
}
