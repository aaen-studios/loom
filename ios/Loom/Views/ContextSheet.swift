import SwiftUI

/// How full the agent's session context is, as a ring in the chat's header: the line all
/// round, filled clockwise from the top, warm from 70% and red from 90% (docs/acp.md, "One
/// endless chat"). A tap opens its card as a sheet.
struct ContextRing: View {
    let fill: ContextFill

    var body: some View {
        ZStack {
            Circle().stroke(P.lineStrong, lineWidth: ContextRing.line)
            Circle()
                .trim(from: 0, to: fill.fraction)
                .stroke(ContextRing.ink(fill), style: StrokeStyle(lineWidth: ContextRing.line, lineCap: .butt))
                .rotationEffect(.degrees(-90))
        }
        .padding(ContextRing.line / 2)
        .frame(width: Tokens.Control.contextRing, height: Tokens.Control.contextRing)
        .frame(width: Tokens.Control.contextButton, height: Tokens.Control.contextButton)
        .contentShape(Rectangle())
        .animation(.easeOut(duration: 0.6), value: fill.fraction)
    }

    /// As the desktop draws it: an eighth of its size, and never under 1.5.
    static let line = max(Tokens.Control.contextRing / 8, 1.5)

    static func ink(_ fill: ContextFill) -> Color {
        switch fill.level {
        case .quiet: P.ink3
        case .warn: P.warn
        case .bad: P.bad
        }
    }
}

/// The ring's card, as a sheet: how many tokens the session holds of its window, as a bar
/// split into its tools' output and the rest once loom counted a turn, the person's
/// messages that filled it most, each going to its message, what the chat costs (its last
/// turn's tokens and the last 24 hours'), when it was last compacted, with Compact now
/// (where its program compacts when asked) and Start a fresh session, and under a hairline
/// the plan the chat runs on with its limits as bars, where its program reports them (LOO-335).
struct ContextSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss

    /// The sheet's height: the card's, with a row more for each of what fills it, each of
    /// its messages and each of what the chat costs.
    static func height(_ fill: ContextFill?, limits: PlanLimits? = nil) -> CGFloat {
        let split: CGFloat = fill?.split == nil ? 0 : 2 * 30
        let turns = fill?.turnRows.count ?? 0
        let messages: CGFloat = turns == 0 ? 0 : 36 + CGFloat(turns) * 44
        // The plan's limits, under a hairline: its name, then a row for each window.
        let windows = [limits?.session, limits?.week].compactMap { $0 }.count
        let plan: CGFloat = limits == nil ? 0 : 44 + CGFloat(windows) * 40
        return 220 + split + messages + CGFloat((fill?.costs.count ?? 0) * 30) + plan
    }

    /// The split's two inks: its tools' output darker than the rest, both in the ring's
    /// warning colour once it's past 70%.
    static func inks(_ fill: ContextFill) -> (tools: Color, rest: Color) {
        switch fill.level {
        case .quiet: (P.ink, P.ink3)
        case .warn, .bad: (ContextRing.ink(fill), ContextRing.ink(fill).opacity(0.45))
        }
    }

    var body: some View {
        let model = session.model
        VStack(alignment: .leading, spacing: Tokens.Space.m) {
            if let fill = model.context {
                HStack(alignment: .firstTextBaseline) {
                    Text(model.contextTitle(fill))
                        .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                        .foregroundStyle(P.ink)
                        .lineLimit(1)
                    Spacer(minLength: Tokens.Space.s)
                    Text(fill.amount)
                        .font(Fonts.mono(Tokens.PhoneSize.small, relativeTo: .subheadline))
                        .foregroundStyle(P.ink2)
                }
                let inks = ContextSheet.inks(fill)
                GeometryReader { g in
                    ZStack(alignment: .leading) {
                        Capsule().fill(P.lineStrong)
                        if let f = fill.splitFractions {
                            // Split: its tools' output, darker, then the rest.
                            HStack(spacing: 0) {
                                Rectangle().fill(inks.tools).frame(width: g.size.width * f.tools)
                                Rectangle().fill(inks.rest).frame(width: g.size.width * f.rest)
                            }
                            .clipShape(Capsule())
                        } else {
                            Capsule().fill(ContextRing.ink(fill)).frame(width: g.size.width * fill.fraction)
                        }
                    }
                }
                .frame(height: 6)
                // What fills it (docs/acp.md, "One endless chat"): its tools' output and the
                // rest, then the person's messages that filled it most.
                if let s = fill.split {
                    keyRow(inks.tools, "Tool output", s.tools)
                    keyRow(inks.rest, model.contextRestLabel(fill), s.rest)
                }
                let turns = fill.turnRows
                if !turns.isEmpty {
                    Text("Your messages")
                        .font(Fonts.caption)
                        .foregroundStyle(P.ink3)
                    ForEach(turns) { row in
                        Button {
                            dismiss()
                            model.jumpTo = row.turn.message
                        } label: {
                            turnRow(row, inks)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("\(row.turn.text), \(ContextFill.short(row.turn.total))")
                    }
                    Rectangle().fill(P.line).frame(height: 1).padding(.horizontal, -Tokens.PhoneSpace.gutter)
                }
                ForEach(fill.costs, id: \.0) { name, tokens in
                    HStack(alignment: .firstTextBaseline) {
                        Text(name)
                            .font(Fonts.ui(Tokens.PhoneSize.small))
                            .foregroundStyle(P.ink2)
                        Spacer(minLength: Tokens.Space.s)
                        Text(tokens)
                            .font(Fonts.mono(Tokens.PhoneSize.small, relativeTo: .subheadline))
                            .foregroundStyle(P.ink)
                    }
                }
                if fill.compacted != nil {
                    TimelineView(.periodic(from: .now, by: 60)) { t in
                        Text(fill.line(now: Int(t.date.timeIntervalSince1970 * 1000)) ?? "")
                            .font(Fonts.caption)
                            .foregroundStyle(P.ink3)
                    }
                }
                HStack(spacing: Tokens.Space.s) {
                    if fill.compacts {
                        Button {
                            if let f = model.compactNow() { session.send(f) }
                            dismiss()
                        } label: {
                            Text("Compact now").lineLimit(1).minimumScaleFactor(0.85).frame(maxWidth: .infinity)
                        }
                        .buttonStyle(.loomQuiet)
                    }
                    Button {
                        if let f = model.freshSession() { session.send(f) }
                        dismiss()
                    } label: {
                        Text("Start a fresh session").lineLimit(1).minimumScaleFactor(0.85).frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.loomQuiet)
                }
                .padding(.top, Tokens.Space.xs)
                // The plan the chat runs on, where its program reports it (LOO-335).
                if let limits = model.shownLimits, let program = (fill.agent ?? model.selected).flatMap({ model.agent($0) })?.program {
                    Rectangle().fill(P.line).frame(height: 1).padding(.horizontal, -Tokens.PhoneSpace.gutter)
                    LimitsView(limits: limits, program: model.programTitle(program))
                }
            }
        }
        .padding(.horizontal, Tokens.PhoneSpace.gutter)
        .padding(.top, Tokens.Space.xl)
        .frame(maxHeight: .infinity, alignment: .top)
        .presentationDetents([.height(ContextSheet.height(model.context, limits: model.shownLimits))])
        .presentationDragIndicator(.visible)
        // Its chat's context went, as when another chat opened: so does its card.
        .onChange(of: model.context == nil) { _, gone in
            if gone { dismiss() }
        }
    }

    /// A row of the bar's key: its ink, its name and its tokens.
    private func keyRow(_ key: Color, _ name: String, _ tokens: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
            RoundedRectangle(cornerRadius: 2).fill(key).frame(width: 8, height: 8)
            Text(name)
                .font(Fonts.ui(Tokens.PhoneSize.small))
                .foregroundStyle(P.ink2)
                .lineLimit(1)
            Spacer(minLength: Tokens.Space.s)
            Text(ContextFill.short(tokens))
                .font(Fonts.mono(Tokens.PhoneSize.small, relativeTo: .subheadline))
                .foregroundStyle(P.ink)
        }
    }

    /// A message's row: its first words and its turn's tokens, over a bar whose darker
    /// part is its tools' output.
    private func turnRow(_ row: ContextFill.TurnRow, _ inks: (tools: Color, rest: Color)) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
                Text(row.turn.text)
                    .font(Fonts.ui(Tokens.PhoneSize.small))
                    .foregroundStyle(P.ink2)
                    .lineLimit(1)
                Spacer(minLength: Tokens.Space.s)
                Text(ContextFill.short(row.turn.total))
                    .font(Fonts.mono(Tokens.PhoneSize.small, relativeTo: .subheadline))
                    .foregroundStyle(P.ink)
            }
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Capsule().fill(P.lineStrong)
                    HStack(spacing: 0) {
                        Rectangle().fill(inks.tools).frame(width: g.size.width * row.tools)
                        Rectangle().fill(inks.rest).frame(width: g.size.width * row.words)
                    }
                    .clipShape(Capsule())
                }
            }
            .frame(height: 4)
        }
        .contentShape(Rectangle())
    }
}
