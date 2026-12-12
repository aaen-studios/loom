import SwiftUI

// The agents list's rows and pins (ios/README.md, "Agents"), as a messages app lists its
// chats: each agent's thread, moving as it works, its name with the time of its newest
// message at the end, and under it on one line what it waits on, what it's doing in its
// colour, or what was said last (ListLine.swift). The pinned agents are cards over them.

/// Saved drawings and strands stay intact, otherwise use the agent's Loop.
struct AgentThread: View {
    @Environment(Session.self) private var session
    var agent: Agent
    var width: CGFloat

    var body: some View {
        let model = session.model
        let mood = model.mood(agent.id)
        if let outline = agent.outline {
            ShapeView(points: outline, mood: mood, color: P.thread(agent.color), snapped: model.finished[agent.id])
                .frame(width: width, height: width * 0.8)
        } else {
            LoopFace(name: agent.face, color: agent.color, side: width, mood: mood, snapped: model.finished[agent.id])
        }
    }
}

/// When a row's newest message is from, kept up to the minute.
struct ListTime: View {
    var at: Int
    var color: Color

    var body: some View {
        TimelineView(.everyMinute) { context in
            Text(Model.listTime(at, now: context.date))
                .font(Fonts.ui(Tokens.PhoneSize.caption + 0.5))
                .monospacedDigit()
                .foregroundStyle(color)
                .lineLimit(1)
        }
    }
}

/// The line under a name: what it asks by a warm dot, what it's doing in its colour,
/// "Couldn't finish" in red, or the newest message with who said it.
struct LineText: View {
    var line: ListLine
    var tint: Color
    var unread: Bool

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            if line.kind == .waiting {
                Circle().fill(P.warn).frame(width: 7, height: 7)
                    .alignmentGuide(.firstTextBaseline) { $0[.bottom] - 0.5 }
            }
            words
                .font(Fonts.ui(Tokens.PhoneSize.small + 0.5))
                .lineLimit(1)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var words: Text {
        switch line.kind {
        case .waiting: return Text(line.text).foregroundStyle(P.ink)
        case .working: return Text(line.text).foregroundStyle(tint)
        case .failed: return Text(line.text).foregroundStyle(P.bad)
        case .draft: return Text("\(Image(systemName: "pencil")) \(Text(line.text))").foregroundStyle(P.ink2)
        case .said, .about:
            let ink = unread ? P.ink2 : P.ink3
            if let by = line.by {
                return Text("\(Text(by + ": ").foregroundStyle(unread ? P.ink : P.ink2))\(Text(line.text).foregroundStyle(ink))")
            }
            return Text(line.text).foregroundStyle(ink)
        }
    }
}

/// A secluded agent's lock, small and quiet after its name (docs/agents.md, "Secluded agents").
struct LockMark: View {
    var body: some View {
        Image(systemName: "lock.fill")
            .font(.system(size: 10, weight: .semibold))
            .foregroundStyle(P.ink3)
            .accessibilityLabel("Secluded")
    }
}

/// A row: its mark, the name with the time at its end, and the line under it. Unread is
/// the name in semibold, and the time and a dot at the line's end in the agent's colour;
/// another agent's thread with it unread, a smaller dot in the asker's colour.
struct ListRowBody<Mark: View>: View {
    var name: String
    var secluded = false
    var line: ListLine
    var tint: Color
    var unread: Bool
    var askDot: Color?
    @ViewBuilder var mark: () -> Mark

    /// The room a row's mark has.
    static var markWidth: CGFloat { 46 }

    var body: some View {
        HStack(spacing: Tokens.Space.m) {
            mark()
                .frame(width: Self.markWidth, height: Self.markWidth)
                .background(tint.opacity(0.085), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
            VStack(alignment: .leading, spacing: 4) {
                HStack(alignment: .firstTextBaseline, spacing: 5) {
                    Text(name)
                        .font(Fonts.ui(Tokens.PhoneSize.body, unread ? .semibold : .medium))
                        .foregroundStyle(P.ink)
                        .lineLimit(1)
                    if secluded { LockMark() }
                    Spacer(minLength: Tokens.Space.s)
                    if let at = line.at, line.kind != .about {
                        ListTime(at: at, color: unread ? tint : P.ink3)
                    }
                }
                HStack(spacing: Tokens.Space.s) {
                    LineText(line: line, tint: tint, unread: unread)
                    if unread {
                        Circle().fill(tint).frame(width: 9, height: 9)
                    } else if let askDot {
                        Circle().fill(askDot).frame(width: 7, height: 7)
                    }
                }
            }
            .alignmentGuide(.listRowSeparatorLeading) { $0[.leading] }
        }
        .padding(.vertical, 11)
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(secluded ? name + ", secluded" : name)
        .accessibilityValue([line.by.map { "\($0): \(line.text)" } ?? line.text, line.at.map { Model.listTime($0) } ?? ""]
            .filter { !$0.isEmpty }.joined(separator: ", "))
        .accessibilityHint(unread || askDot != nil ? "Unread" : "")
        .accessibilityAddTraits(.isButton)
    }
}

struct AgentRow: View {
    @Environment(Session.self) private var session
    var agent: Agent

    var body: some View {
        let model = session.model
        ListRowBody(name: agent.name, secluded: agent.isPrivate, line: model.listLine(agent), tint: P.thread(agent.color),
                    unread: model.unread(agent: agent.id),
                    askDot: model.askUnread(agent.id).map { a in model.agent(a).map { P.thread($0.color) } ?? P.ink }) {
            AgentThread(agent: agent, width: 34)
        }
    }
}

struct RoomRow: View {
    @Environment(Session.self) private var session
    var room: Room

    var body: some View {
        let model = session.model
        let colors = model.roomColors(room)
        ListRowBody(name: room.name, line: model.listLine(room: room), tint: colors.first ?? P.ink,
                    unread: model.unread(room: room.id), askDot: nil) {
            RoomMark(colors: colors).frame(width: 30, height: 12)
        }
    }
}

/// A pinned agent's card over the list: its thread large in the top left, its name, and
/// its line, with a dot in its colour for a reply not read. The thread has its room
/// whatever the card's given, and the card grows with the text size, so the words never
/// push it out.
struct PinCard: View {
    @Environment(Session.self) private var session
    var agent: Agent
    @ScaledMetric(relativeTo: .body) private var height: CGFloat = 124

    /// How wide the thread is, and the room it has.
    static let threadWidth: CGFloat = 40

    var body: some View {
        let model = session.model
        let unread = model.unread(agent: agent.id)
        let tint = P.thread(agent.color)
        VStack(alignment: .leading, spacing: 2) {
            HStack(alignment: .top) {
                AgentThread(agent: agent, width: Self.threadWidth)
                    .frame(width: Self.threadWidth, height: Self.threadWidth, alignment: .topLeading)
                Spacer(minLength: 0)
                if unread { Circle().fill(tint).frame(width: 9, height: 9).padding(.top, 2) }
            }
            .layoutPriority(1)
            Spacer(minLength: Tokens.Space.s)
            HStack(spacing: 5) {
                Text(agent.name)
                    .font(Fonts.ui(Tokens.PhoneSize.body, unread ? .semibold : .medium))
                    .foregroundStyle(P.ink)
                    .lineLimit(1)
                if agent.isPrivate { LockMark() }
            }
            LineText(line: model.listLine(agent), tint: tint, unread: unread)
        }
        .padding(Tokens.Space.m + 2)
        .frame(height: height)
        .background(tint.opacity(0.09), in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        .contentShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(agent.isPrivate ? agent.name + ", secluded" : agent.name)
        .accessibilityValue(model.preview(agent))
        .accessibilityHint(unread ? "Unread" : "")
    }
}

/// The dot on a thread with a reply the person hasn't read, in the chat's menu: ink, or
/// the asker's colour for another agent's thread.
struct UnreadDot: View {
    var color: Color = P.ink

    var body: some View {
        Circle().fill(color).frame(width: 6, height: 6)
            .accessibilityLabel("Unread")
    }
}

/// A message the agents list's search found (LOO-643): its agent's thread and name, when
/// it was written, and the words around the
/// match with the typed words in bold. A tap opens the chat at the message.
struct MessageHitRow: View {
    @Environment(Session.self) private var session
    var hit: MessageHit

    var body: some View {
        let model = session.model
        let agent = model.agent(hit.agent)
        Button {
            model.openHit(hit)
        } label: {
            HStack(alignment: .top, spacing: Tokens.Space.m + 2) {
                if let agent {
                    AgentThread(agent: agent, width: 30)
                        .frame(width: 36, height: 36)
                }
                VStack(alignment: .leading, spacing: 2) {
                    HStack(alignment: .firstTextBaseline) {
                        Text(agent?.name ?? "")
                            .font(Fonts.ui(Tokens.PhoneSize.body, .medium))
                            .foregroundStyle(P.ink)
                            .lineLimit(1)
                        Spacer(minLength: Tokens.Space.s)
                        ListTime(at: hit.at, color: P.ink3)
                    }
                    // The person's own as the list says them, after "You: ".
                    Text((hit.person ? AttributedString("You: ") : AttributedString()) + MessageHitRow.bolded(hit))
                        .font(Fonts.small)
                        .foregroundStyle(P.ink3)
                        .lineLimit(2)
                }
            }
            .padding(.vertical, 10)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(hit.person ? "You" : agent?.name ?? ""): \(hit.snippet)")
    }

    /// The snippet with the words that matched in bold, in the list's ink.
    static func bolded(_ hit: MessageHit) -> AttributedString {
        var out = AttributedString(hit.snippet)
        let chars = Array(hit.snippet)
        for r in hit.marks where r.upperBound <= chars.count {
            let lower = out.index(out.startIndex, offsetByCharacters: r.lowerBound)
            let upper = out.index(out.startIndex, offsetByCharacters: r.upperBound)
            out[lower..<upper].font = Fonts.ui(Tokens.PhoneSize.small, .semibold)
            out[lower..<upper].foregroundColor = P.ink
        }
        return out
    }
}
