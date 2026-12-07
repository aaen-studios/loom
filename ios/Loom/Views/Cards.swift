import SwiftUI

// The cards in a chat, all in one frame, as the desktop's `CardFrame`: the services it
// reaches as badges, its title with the agent's thread beside it, where it goes in small
// mono, what loom knows it does in a pill, then its rows and its buttons. An agent's
// `show_card`, loom's own cards, and the questions an agent waits on all use it.

/// The frame every card in the chat shares. While it waits for the person, the agent's
/// thread beside the title tugs and the edge takes the agent's colour.
struct CardFrame<Content: View>: View {
    var title: String
    var sub = ""
    var lead: AnyView?
    var side: AnyView?
    /// The agent's colour, for the thread beside the title, or none for no thread.
    var tint: Color?
    var waits = false
    /// Its edge's colour, for a card that tints it by how it stands (a T3 thread's).
    var edge: Color?
    /// The line under the title in words, not mono, for one that says who and why (the
    /// desktop's `sub_words`).
    var subWords = false
    var content: Content

    init(_ title: String, sub: String = "", lead: AnyView? = nil, side: AnyView? = nil, tint: Color? = nil, waits: Bool = false, edge: Color? = nil, subWords: Bool = false, @ViewBuilder content: () -> Content) {
        self.title = title
        self.sub = sub
        self.lead = lead
        self.side = side
        self.tint = tint
        self.waits = waits
        self.edge = edge
        self.subWords = subWords
        self.content = content()
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.bubble, style: .continuous)
        VStack(alignment: .leading, spacing: Tokens.Space.m) {
            if !title.isEmpty || lead != nil || side != nil {
                // On a phone the title takes the head's width: with a line under it, what
                // goes beside it goes on that line.
                HStack(alignment: sub.isEmpty ? .center : .top, spacing: Tokens.Space.m) {
                    if let lead { lead }
                    VStack(alignment: .leading, spacing: 3) {
                        HStack(alignment: .top, spacing: Tokens.Space.s) {
                            Text(title)
                                .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                                .foregroundStyle(P.ink)
                                .fixedSize(horizontal: false, vertical: true)
                            if let tint { CardMark(tint: tint, waits: waits).padding(.top, 4) }
                        }
                        if !sub.isEmpty {
                            HStack(spacing: Tokens.Space.s) {
                                Text(sub)
                                    .font(subWords ? Fonts.caption : Fonts.mono(Tokens.PhoneSize.caption - 0.5, relativeTo: .caption))
                                    .foregroundStyle(P.ink3)
                                    .lineLimit(1)
                                    .frame(maxWidth: .infinity, alignment: .leading)
                                if let side { side }
                            }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    if sub.isEmpty, let side { side }
                }
            }
            content
        }
        .padding(Tokens.Space.l)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(P.cardFill, in: shape)
        .overlay(shape.strokeBorder(edge ?? (waits ? (tint ?? P.cardEdge).opacity(0.4) : P.cardEdge), lineWidth: 1))
        .shadow(color: .black.opacity(0.07), radius: 14, y: 8)
    }
}

extension CardFrame where Content == EmptyView {
    init(_ title: String, sub: String = "", lead: AnyView? = nil, side: AnyView? = nil, tint: Color? = nil, waits: Bool = false) {
        self.init(title, sub: sub, lead: lead, side: side, tint: tint, waits: waits) { EmptyView() }
    }
}

/// The agent's thread beside a card's title: tugging while the card waits for the
/// person, settled once it's answered.
struct CardMark: View {
    var tint: Color
    var waits: Bool

    var body: some View {
        ThreadView(mood: waits ? .waiting : .idle, color: tint)
            .frame(width: 26, height: 14)
    }
}

/// A service's badge (`shared/badge.calx`): its initial on its colour. Something with a
/// name and no badge of its own gets its initial on a quiet square. A server's own icon,
/// once fetched and when it's a picture UIKit reads, takes the initial's place, and so
/// does a Spools entry's mark (`mark`, bundled by scripts/ios.calx), in the initial's ink.
struct BadgeView: View {
    @Environment(Session.self) private var session
    @Environment(\.colorScheme) private var scheme
    var badge: Badge?
    var name = ""
    var size: CGFloat = Tokens.Control.iconLarge
    /// A Spools entry's id, whose mark it draws when there's no icon of its own.
    var mark: String?
    /// An MCP server's own icon, read and decoded off the main thread.
    @State private var picture: UIImage?

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: size >= Tokens.Control.iconLarge ? Tokens.Radius.card : Tokens.Radius.row, style: .continuous)
        // Its own icon, once it's fetched, in the initial's place.
        let path = badge.map { $0.icon(dark: scheme == .dark) }.flatMap { $0.isEmpty ? nil : session.model.files["\($0).thumb"] }
        if let image = path.flatMap({ picture ?? Pictures.kept($0) }) {
            Image(uiImage: image)
                .resizable()
                .scaledToFit()
                .padding((size * 0.14).rounded())
                .frame(width: size, height: size)
                .background(shape.fill(P.cardInset).overlay(shape.strokeBorder(P.line, lineWidth: 1)))
                .accessibilityHidden(true)
        } else {
            Group {
                if let glyph = mark.flatMap({ UIImage(named: "mark-\($0)") }) {
                    face(shape) {
                        Image(uiImage: glyph)
                            .renderingMode(.template)
                            .resizable()
                            .scaledToFit()
                            .frame(width: (size * 0.56).rounded(), height: (size * 0.56).rounded())
                    }
                } else {
                    let initial = badge?.initial ?? name.first(where: { $0.isLetter || $0.isNumber }).map { String($0).uppercased() } ?? "?"
                    face(shape) {
                        Text(initial.isEmpty ? "?" : initial)
                            .font(Fonts.ui((size * 0.44).rounded(), .semibold))
                    }
                }
            }
            .task(id: path) {
                guard let path, Pictures.kept(path) == nil else { return }
                picture = await Pictures.load(path)
            }
        }
    }

    /// The initial or the mark on the badge's colour, in the ink that reads on it, or on a
    /// quiet square for something with no badge.
    private func face(_ shape: RoundedRectangle, @ViewBuilder _ content: () -> some View) -> some View {
        content()
            .foregroundStyle(badge == nil ? P.ink2 : P.buttonInk)
            .frame(width: size, height: size)
            .background {
                if let badge {
                    shape.fill(P.thread(badge.color))
                } else {
                    shape.fill(P.cardInset).overlay(shape.strokeBorder(P.line, lineWidth: 1))
                }
            }
            .accessibilityHidden(true)
    }
}

/// A card's badges at its start: one, or two overlapped for a call that reaches two
/// services, each ringed in the card's colour where they cross.
struct Badges: View {
    var badges: [Badge]

    var body: some View {
        if badges.count >= 2 {
            // Far enough apart that the first's initial shows.
            let small = (Tokens.Control.iconLarge * 0.7).rounded()
            let box = Tokens.Control.iconLarge + 6
            let ring = RoundedRectangle(cornerRadius: Tokens.Radius.row, style: .continuous)
            ZStack(alignment: .topLeading) {
                ForEach(0..<2, id: \.self) { i in
                    BadgeView(badge: badges[i], size: small)
                        .overlay(ring.stroke(P.cardFill, lineWidth: 2))
                        .offset(x: i == 0 ? 0 : box - small, y: i == 0 ? 0 : box - small)
                }
            }
            .frame(width: box, height: box, alignment: .topLeading)
        } else if let one = badges.first {
            BadgeView(badge: one)
        }
    }
}

/// A card's icon, for a call that reaches no service: its kind, in the agent's colour.
struct CardIcon: View {
    var icon: String
    var tint: Color

    var body: some View {
        RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
            .fill(P.cardInset)
            .frame(width: Tokens.Control.iconLarge, height: Tokens.Control.iconLarge)
            .overlay(Image(systemName: icon).font(.system(size: 14, weight: .medium)).foregroundStyle(tint))
            .accessibilityHidden(true)
    }
}

/// What a call does, as loom knows it, in a pill: green when it only reads, amber when
/// it can change or run something, red when it deletes.
struct EffectPill: View {
    var kind: String
    var words: String

    var body: some View {
        let ink = kind == "reads" ? P.ok : kind == "deletes" ? P.bad : P.warn
        Text(words)
            .font(Fonts.ui(Tokens.PhoneSize.caption - 1, .medium, relativeTo: .caption))
            .foregroundStyle(ink)
            .lineLimit(1)
            .padding(.horizontal, 9)
            .padding(.vertical, 3)
            .overlay(Capsule().strokeBorder(ink.opacity(0.7), lineWidth: 1))
    }
}

/// Labelled lines in a card: what each is, quiet, then its value, each kept to one line
/// so a long one never runs past the card.
struct CardLines: View {
    var lines: [Shown.Line]

    var body: some View {
        Grid(alignment: .leading, horizontalSpacing: Tokens.Space.m, verticalSpacing: Tokens.Space.xs) {
            ForEach(Array(lines.enumerated()), id: \.offset) { _, l in
                GridRow {
                    Text(l.label).foregroundStyle(P.ink3)
                    if l.id.isEmpty {
                        Text(l.value).foregroundStyle(P.ink).frame(maxWidth: .infinity, alignment: .leading)
                    } else {
                        NamedValue(line: l).frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .font(Fonts.small)
                .lineLimit(1)
                .accessibilityElement(children: .combine)
            }
        }
    }
}

/// A name the core put in an id's place on an ask's card (LOO-514): a mark before it,
/// the agent's thread, a routine's clock or a chat's bubble, and a long press shows the
/// id, to copy.
struct NamedValue: View {
    var line: Shown.Line

    var body: some View {
        HStack(spacing: 5) {
            switch line.kind {
            case "agent": Wisp().stroke(P.thread(line.color), style: StrokeStyle(lineWidth: 1.6, lineCap: .round)).frame(width: 14, height: 8)
            case "routine": Image(systemName: "clock").font(.system(size: 11, weight: .medium)).foregroundStyle(P.ink3)
            case "conversation": Image(systemName: "message").font(.system(size: 11, weight: .medium)).foregroundStyle(P.ink3)
            default: EmptyView()
            }
            Text(line.value).foregroundStyle(P.ink)
        }
        .contentShape(Rectangle())
        .contextMenu {
            Section(line.id) {
                Button("Copy id", systemImage: "doc.on.doc") { UIPasteboard.general.string = line.id }
            }
        }
        .accessibilityHint(line.id)
    }
}

/// One wave of an agent's thread, across its frame: what a card draws before its name.
struct Wisp: Shape {
    func path(in r: CGRect) -> Path {
        var p = Path()
        let room = r.height / 2 - 0.8
        for i in 0...24 {
            let u = CGFloat(i) / 24
            let pt = CGPoint(x: r.minX + u * r.width, y: r.midY - sin(u * 2 * .pi) * room)
            if i == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
        }
        return p
    }
}

/// A command or a script in a card, as it's written.
struct CardCode: View {
    var text: String

    var body: some View {
        Text(text)
            .font(Fonts.code)
            .foregroundStyle(P.ink2)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Tokens.Space.m)
            .padding(.vertical, Tokens.Space.s)
            .background(P.cardInset, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
    }
}

/// A short value in a card, in mono on a chip: a step's argument, a tool's name.
struct CardChip: View {
    var label = ""
    var value: String
    var tint: Color?

    var body: some View {
        HStack(spacing: 4) {
            if !label.isEmpty { Text(label).foregroundStyle(P.ink3) }
            Text(value).foregroundStyle(tint == nil ? P.ink2 : P.ink)
        }
        .font(Fonts.mono(Tokens.PhoneSize.caption - 1, relativeTo: .caption))
        .lineLimit(1)
        .padding(.horizontal, 7)
        .padding(.vertical, 2)
        .background {
            let shape = RoundedRectangle(cornerRadius: Tokens.Radius.chip, style: .continuous)
            if let tint {
                shape.fill(tint.opacity(0.08)).overlay(shape.strokeBorder(tint.opacity(0.35), lineWidth: 1))
            } else {
                shape.fill(P.bubble)
            }
        }
    }
}

/// The tools a call runs, one row each in a box of their own: the service's badge, what
/// the step does, and a few of its arguments as chips.
struct CardSteps: View {
    var steps: [Shown.Step]
    var more: Int

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(steps.enumerated()), id: \.offset) { i, step in
                if i > 0 { Rectangle().fill(P.line).frame(height: 1) }
                HStack(alignment: .top, spacing: Tokens.Space.m - 2) {
                    BadgeView(badge: step.badge, name: step.title, size: 22)
                    VStack(alignment: .leading, spacing: 6) {
                        Text(step.title).font(Fonts.small).foregroundStyle(P.ink)
                        if !step.chips.isEmpty || step.more > 0 {
                            Flow(spacing: 5) {
                                ForEach(Array(step.chips.enumerated()), id: \.offset) { _, c in
                                    CardChip(label: c.label, value: c.value)
                                }
                                if step.more > 0 { CardChip(value: "+\(step.more)") }
                            }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, Tokens.Space.m)
                .padding(.vertical, Tokens.Space.m - 2)
                .accessibilityElement(children: .combine)
            }
            if more > 0 {
                Rectangle().fill(P.line).frame(height: 1)
                Text(more == 1 ? "1 more step" : "\(more) more steps")
                    .font(Fonts.caption)
                    .foregroundStyle(P.ink3)
                    .padding(.horizontal, Tokens.Space.m)
                    .padding(.vertical, Tokens.Space.s)
            }
        }
        .background(P.cardInset)
        .clipShape(shape)
        .overlay(shape.strokeBorder(P.line, lineWidth: 1))
    }
}

/// Why the agent makes the call, in its own words: a quote line in its colour.
struct CardReason: View {
    var text: String
    var tint: Color

    var body: some View {
        Text(text)
            .font(Fonts.small)
            .foregroundStyle(P.ink2)
            .lineSpacing(2)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.leading, Tokens.Space.m)
            .overlay(alignment: .leading) { Rectangle().fill(tint.opacity(0.45)).frame(width: 2) }
    }
}

/// All of what a card shows only some of, in a box that scrolls past a few lines.
struct CardRaw: View {
    var raw: String

    var body: some View {
        let text = Text(raw)
            .font(Fonts.code)
            .foregroundStyle(P.ink2)
            .textSelection(.enabled)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Tokens.Space.m)
            .padding(.vertical, Tokens.Space.s)
        ViewThatFits(in: .vertical) {
            text
            ScrollView { text }
        }
        .frame(maxHeight: 240)
        .background(P.cardInset, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
    }
}

/// Details' toggle, quiet at the far end of a card's buttons.
struct DetailsToggle: View {
    @Binding var open: Bool

    var body: some View {
        Button {
            open.toggle()
        } label: {
            HStack(spacing: 4) {
                Text("Details")
                Image(systemName: "chevron.right")
                    .font(.system(size: 9, weight: .semibold))
                    .rotationEffect(.degrees(open ? 90 : 0))
            }
            .font(Fonts.caption)
            .foregroundStyle(P.ink3)
            .frame(minHeight: Tokens.Control.button)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

/// A card once it's answered, or once the chat has gone on: one quiet line, with the
/// service's badge, how it went, and what it was.
struct CardDone<Trailing: View>: View {
    var badge: Badge?
    var name = ""
    var icon: String
    var how: String
    var what = ""
    var trailing: Trailing

    init(badge: Badge? = nil, name: String = "", icon: String, how: String, what: String = "", @ViewBuilder trailing: () -> Trailing = { EmptyView() }) {
        self.badge = badge
        self.name = name
        self.icon = icon
        self.how = how
        self.what = what
        self.trailing = trailing()
    }

    var body: some View {
        HStack(spacing: Tokens.Space.s + 2) {
            Group {
                if badge != nil || !name.isEmpty {
                    BadgeView(badge: badge, name: name, size: 20)
                } else {
                    Image(systemName: icon)
                        .font(.system(size: 10, weight: .semibold))
                        .frame(width: 20, height: 20)
                }
            }
            (Text(how).foregroundStyle(P.ink2).fontWeight(.medium) + Text(what.isEmpty ? "" : " · \(what)").foregroundStyle(P.ink3))
                .lineLimit(1)
                .truncationMode(.tail)
            Spacer(minLength: 0)
            trailing
        }
        .font(Fonts.small)
        .foregroundStyle(P.ink3)
        .padding(.horizontal, 4)
        .accessibilityElement(children: .combine)
    }
}

/// A card's button: the main one filled, the rest outlined, smaller than a page's. Half
/// of a split button rounds only its own end.
struct CardButtonStyle: ButtonStyle {
    enum Half { case whole, leading, trailing }
    var primary = false
    var half = Half.whole

    func makeBody(configuration: Configuration) -> some View {
        let r = Tokens.Radius.button
        let shape = UnevenRoundedRectangle(
            topLeadingRadius: half == .trailing ? 0 : r, bottomLeadingRadius: half == .trailing ? 0 : r,
            bottomTrailingRadius: half == .leading ? 0 : r, topTrailingRadius: half == .leading ? 0 : r, style: .continuous)
        configuration.label
            .font(Fonts.ui(Tokens.PhoneSize.small, .medium))
            .lineLimit(1)
            .padding(.horizontal, half == .trailing ? Tokens.Space.s + 1 : Tokens.Space.m + 2)
            .frame(minHeight: Tokens.Control.button)
            .foregroundStyle(primary ? P.buttonInk : P.ink)
            .background {
                shape
                    .fill(primary ? P.button : Color.clear)
                    .strokeBorder(primary ? Color.clear : P.lineStrong, lineWidth: 1)
            }
            .opacity(configuration.isPressed ? 0.7 : 1)
            .contentShape(Rectangle())
    }
}

/// Views in a row that goes on to the next line where it runs out: a card's buttons, and
/// chips.
struct Flow: Layout {
    var spacing = Tokens.Space.s

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        lay(proposal.width ?? .infinity, subviews).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        // Laid at the width it was sized for, not the width that came of it, where the
        // last of a row can come out a hair too wide and go on to a line it has no room for.
        let laid = lay(proposal.width ?? bounds.width, subviews)
        for (v, f) in zip(subviews, laid.frames) {
            v.place(at: CGPoint(x: bounds.minX + f.minX, y: bounds.minY + f.minY), proposal: ProposedViewSize(f.size))
        }
    }

    private func lay(_ width: CGFloat, _ subviews: Subviews) -> (size: CGSize, frames: [CGRect]) {
        var frames: [CGRect] = []
        var x: CGFloat = 0, y: CGFloat = 0, line: CGFloat = 0, widest: CGFloat = 0
        for v in subviews {
            var s = v.sizeThatFits(.unspecified)
            if s.width > width { s = v.sizeThatFits(ProposedViewSize(width: width, height: nil)) }
            if x > 0 && x + s.width > width + 0.5 {
                x = 0
                y += line + spacing
                line = 0
            }
            frames.append(CGRect(x: x, y: y, width: s.width, height: s.height))
            x += s.width + spacing
            line = max(line, s.height)
            widest = max(widest, x - spacing)
        }
        return (CGSize(width: widest, height: y + line), frames)
    }
}

// MARK: - Agents' cards

/// A card an agent put in its reply (docs/agents-that-do-things.md, "Cards in the chat"), or loom's own: choices
/// as tiles that answer, loom's sign-in and the MCP server an agent proposed, and the rest
/// in the card frame.
struct CardView: View {
    @Environment(Session.self) private var session
    var card: Card
    /// The agent's colour, its one hint on a card.
    var tint: Color
    /// The agent's name, for what a card says about it.
    var agent = ""

    var body: some View {
        switch card.type {
        case "choices": choices
        case "sign_in": signIn
        case "mcp_add": McpAddCard(card: card, tint: tint, agent: agent)
        case "secret_ask": SecretAskCard(card: card, tint: tint)
        case "secret_new": SecretNewCard(card: card, tint: tint, agent: agent)
        case "spool_connect": SpoolConnectCard(card: card)
        case "voice_setup": VoiceSetupCard(card: card)
        case "routine": RoutineCardView(card: card, tint: tint)
        case "shop_install": ShopInstallCardView(card: card)
        case "shop_publish": ShopPublishCardView(card: card)
        case "form": FormCard(card: card, tint: tint)
        case "draft": DraftCard(card: card)
        case "run_failed": RunFailedCard(card: card)
        case "access": AccessCard(card: card, tint: tint)
        case "loom_bug": LoomBugCard(card: card)
        case "checklist": checklist
        case "progress": progress
        case "facts":
            CardFrame(card.title) {
                CardLines(lines: card.items.map { Shown.Line(label: $0.text, value: $0.value) })
            }
        case "table": table
        default: EmptyView()
        }
    }

    /// Whether the choices answer now: the reply is the chat's newest and finished
    /// (`takesAnswers`), and the card has no answer yet.
    private var choicesLive: Bool { card.takesAnswers && !card.choiceAnswered }

    /// The question with the agent's thread beside it, tugging while it waits, then the
    /// answers as tiles, two to a row, which answer while `choicesLive`. Once answered
    /// (docs/agents-that-do-things.md, "An answer stays on its card"), the one the person picked stays marked
    /// and the rest go quiet, or their own words show under the tiles, and the head says
    /// when.
    private var choices: some View {
        let rows = stride(from: 0, to: card.options.count, by: 2).map { Array(card.options.indices)[$0..<min($0 + 2, card.options.count)] }
        let when: String? = card.sending ? "Sending" : card.answered.map { "Answered \(answerClock($0))" }
        let side = when.map { words in
            AnyView(HStack(spacing: 4) {
                if !card.sending { Image(systemName: "checkmark").font(.system(size: 10, weight: .semibold)) }
                Text(words)
            }
            .font(Fonts.caption)
            .foregroundStyle(P.ink3))
        }
        return CardFrame(card.title, side: side, tint: tint, waits: choicesLive) {
            Grid(horizontalSpacing: Tokens.Space.s, verticalSpacing: Tokens.Space.s) {
                ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                    GridRow {
                        ForEach(Array(row), id: \.self) { i in
                            tile(i).gridCellColumns(row.count == 1 ? 2 : 1)
                        }
                    }
                }
            }
            if let own = card.ownAnswer {
                let shape = RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
                HStack(alignment: .top, spacing: Tokens.Space.s + 2) {
                    Image(systemName: "pencil").font(.system(size: 12, weight: .medium)).foregroundStyle(tint).padding(.top, 2)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Your answer").font(Fonts.caption).foregroundStyle(P.ink3)
                        Text(own).font(Fonts.small).foregroundStyle(P.ink)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, Tokens.Space.m)
                .padding(.vertical, Tokens.Space.s + 2)
                .background(shape.fill(tint.opacity(0.08)).overlay(shape.strokeBorder(tint.opacity(0.6), lineWidth: 1)))
            }
        }
    }

    @ViewBuilder
    private func tile(_ i: Int) -> some View {
        let option = card.options[i]
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
        let words = Text(option)
            .font(Fonts.ui(Tokens.PhoneSize.small, !choicesLive && card.chosen != i ? .regular : .medium))
            .multilineTextAlignment(.leading)
            .lineLimit(3)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        if choicesLive {
            Button {
                UIImpactFeedbackGenerator(style: .light).impactOccurred()
                session.send(session.model.choose(option, about: ["message": JSON(card.message), "card": JSON(card.id)]))
            } label: {
                words
                    .foregroundStyle(P.ink)
                    .padding(.horizontal, Tokens.Space.m)
                    .padding(.vertical, Tokens.Space.m - 1)
                    .frame(minHeight: 44)
                    .background(shape.fill(P.cardFill).overlay(shape.strokeBorder(P.lineStrong, lineWidth: 1)))
                    .contentShape(shape)
            }
            .buttonStyle(.plain)
        } else if card.chosen == i {
            HStack(alignment: .top, spacing: Tokens.Space.s) {
                words.foregroundStyle(P.ink)
                Image(systemName: "checkmark").font(.system(size: 11, weight: .semibold)).foregroundStyle(tint).padding(.top, 2)
            }
            .padding(.horizontal, Tokens.Space.m)
            .padding(.vertical, Tokens.Space.m - 1)
            .frame(minHeight: 44)
            .background(shape.fill(tint.opacity(0.08)).overlay(shape.strokeBorder(tint.opacity(0.6), lineWidth: 1)))
            .accessibilityAddTraits(.isSelected)
        } else {
            words
                .foregroundStyle(P.ink3)
                .padding(.horizontal, Tokens.Space.m)
                .padding(.vertical, Tokens.Space.m - 1)
                .frame(minHeight: 44)
                .background(shape.strokeBorder(P.line, lineWidth: 1))
        }
    }

    /// Loom's own card for an MCP server that needs the person to sign in, as every server
    /// card is drawn: Sign in opens its sign-in page over the app, and once they have, the
    /// thread runs taut and it says whom they signed in as. A sign-in that didn't finish
    /// says why.
    private var signIn: some View {
        ServerCard(mark: card.server, name: card.server, address: card.address, taut: card.signedAs != nil) {
            if card.signedAs == nil, let why = card.signInError {
                Text(why).font(Fonts.caption).foregroundStyle(P.bad)
            }
        } words: {
            if let who = card.signedAs {
                ServerConnected(line: who.isEmpty ? "Signed in" : "Signed in as \(who)")
            } else {
                Text(card.signing ? "Waiting for you to sign in…" : "Needs you to sign in").foregroundStyle(P.ink3)
            }
        } buttons: {
            if card.signedAs == nil {
                Button(card.signing ? "Signing in…" : "Sign in") { startSignIn() }
                    .buttonStyle(CardButtonStyle(primary: true))
                    .disabled(card.signing)
            }
        } under: {
            EmptyView()
        }
    }

    private func startSignIn() {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        session.signIn(card.server)
    }

    private var checklist: some View {
        let done = card.items.filter(\.done).count
        return CardFrame(card.title, side: AnyView(Text("\(done) of \(card.items.count)").font(Fonts.caption).foregroundStyle(P.ink3))) {
            VStack(alignment: .leading, spacing: Tokens.Space.xs + 2) {
                ForEach(Array(card.items.enumerated()), id: \.offset) { _, item in
                    HStack(alignment: .top, spacing: Tokens.Space.s) {
                        Circle()
                            .strokeBorder(item.done ? tint : P.lineStrong, lineWidth: 1)
                            .background(Circle().fill(item.done ? tint : Color.clear))
                            .frame(width: 16, height: 16)
                            .overlay {
                                if item.done {
                                    Image(systemName: "checkmark").font(.system(size: 8, weight: .bold)).foregroundStyle(P.buttonInk)
                                }
                            }
                            .padding(.top, 2)
                        Text(item.text).font(Fonts.small).foregroundStyle(item.done ? P.ink3 : P.ink)
                    }
                    .accessibilityElement(children: .combine)
                    .accessibilityValue(item.done ? "Done" : "")
                }
            }
        }
    }

    /// With no title, what's going on is the title.
    private var progress: some View {
        let pct = Int((card.value * 100).rounded())
        let titled = !card.title.isEmpty && !card.label.isEmpty
        return CardFrame(titled ? card.title : card.title + card.label, side: AnyView(Text("\(pct)%").font(Fonts.caption).foregroundStyle(P.ink3))) {
            if titled {
                Text(card.label).font(Fonts.small).foregroundStyle(P.ink2).lineLimit(1)
            }
            Capsule()
                .fill(P.cardInset)
                .frame(height: 6)
                .overlay(alignment: .leading) {
                    GeometryReader { g in
                        Capsule().fill(tint).frame(width: g.size.width * card.value)
                    }
                }
        }
    }

    private var table: some View {
        CardFrame(card.title) {
            Grid(alignment: .leading, horizontalSpacing: Tokens.Space.m, verticalSpacing: Tokens.Space.xs + 2) {
                GridRow {
                    ForEach(Array(card.columns.enumerated()), id: \.offset) { _, c in
                        Text(c).font(Fonts.ui(Tokens.PhoneSize.caption, .medium)).foregroundStyle(P.ink3)
                    }
                }
                Rectangle().fill(P.lineStrong).frame(height: 1).gridCellUnsizedAxes(.horizontal)
                ForEach(Array(card.rows.enumerated()), id: \.offset) { i, row in
                    GridRow {
                        ForEach(card.columns.indices, id: \.self) { k in
                            Text(k < row.count ? row[k] : "").font(Fonts.small).foregroundStyle(P.ink)
                        }
                    }
                    if i < card.rows.count - 1 {
                        Rectangle().fill(P.line).frame(height: 1).gridCellUnsizedAxes(.horizontal)
                    }
                }
            }
            .lineLimit(1)
        }
    }
}

/// loom's mark, the knot (design/logo/knot.svg): one thread with a loop that crosses
/// itself, the falling stroke passing over the rising one.
struct Knot: View {
    var body: some View {
        Canvas { ctx, size in
            let k = min(size.width, size.height) / 32
            ctx.scaleBy(x: k, y: k)
            let style = StrokeStyle(lineWidth: 3.12, lineCap: .round, lineJoin: .round)
            var rising = Path()
            rising.move(to: CGPoint(x: 5.8, y: 26.25))
            rising.addLine(to: CGPoint(x: 11.2, y: 26.25))
            rising.addCurve(to: CGPoint(x: 23.2, y: 13.65), control1: CGPoint(x: 19.6, y: 26.25), control2: CGPoint(x: 23.2, y: 19.05))
            rising.addCurve(to: CGPoint(x: 16, y: 5.25), control1: CGPoint(x: 23.2, y: 8.25), control2: CGPoint(x: 19.6, y: 5.25))
            rising.addCurve(to: CGPoint(x: 8.8, y: 13.65), control1: CGPoint(x: 12.4, y: 5.25), control2: CGPoint(x: 8.8, y: 8.25))
            var gap = Path()
            gap.move(to: CGPoint(x: 11.3, y: 21.46))
            gap.addCurve(to: CGPoint(x: 20.8, y: 26.25), control1: CGPoint(x: 13.31, y: 24.25), control2: CGPoint(x: 16.51, y: 26.25))
            gap.addLine(to: CGPoint(x: 23.6, y: 26.25))
            var falling = Path()
            falling.move(to: CGPoint(x: 8.8, y: 13.65))
            falling.addCurve(to: CGPoint(x: 20.8, y: 26.25), control1: CGPoint(x: 8.8, y: 19.65), control2: CGPoint(x: 13, y: 26.25))
            falling.addLine(to: CGPoint(x: 26.2, y: 26.25))
            ctx.drawLayer { layer in
                layer.stroke(rising, with: .color(P.ink), style: style)
                layer.blendMode = .destinationOut
                layer.stroke(gap, with: .color(.black), style: StrokeStyle(lineWidth: 6.72, lineCap: .round))
            }
            ctx.stroke(falling, with: .color(P.ink), style: style)
        }
        .accessibilityHidden(true)
    }
}

/// The agent's thread from loom's knot to a server's badge, as the desktop's `span` and
/// `tie` draw it (desktop/src/thread.rs): slack, hanging and drifting while the server
/// waits to be added, pulled straight, with a twang, once it's connected. Spools' tie is
/// `dashed` while it's slack, its dashes closing as it's pulled straight.
struct SpanView: View {
    var taut: Bool
    var tint: Color
    var dashed = false
    @State private var sag: Double = 1

    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: taut)) { context in
            Span(sag: sag, phase: context.date.timeIntervalSinceReferenceDate, dashed: dashed)
                .fill(tint)
        }
        .frame(height: 24)
        .onAppear { sag = taut ? 0 : 1 }
        .onChange(of: taut) { _, now in
            withAnimation(.spring(response: 0.55, dampingFraction: 0.3)) { sag = now ? 0 : 1 }
        }
        .accessibilityHidden(true)
    }

    /// The thread's outline, `sag` of the way from straight to slack.
    private struct Span: Shape {
        var sag: Double
        var phase: Double
        var dashed: Bool
        var animatableData: Double {
            get { sag }
            set { sag = newValue }
        }

        /// How long a dash of a slack tie is, and its gap, in points.
        static let dash = 4.0

        func path(in r: CGRect) -> Path {
            var p = Path()
            let stroke = Tokens.ThreadStroke.small
            let room = max(r.height / 2 - stroke, 1)
            let steps = max(Int(r.width / 1.5), 32)
            for i in 0...steps {
                let u = Double(i) / Double(steps)
                // It hangs in the middle and drifts, as a thread held loosely at both ends.
                let hang = sin(.pi * u) * 0.75
                let drift = sin(2 * .pi * (u * 1.2 - phase * 0.22)) * sin(.pi * u) * 0.3
                let pt = CGPoint(x: r.minX + u * r.width, y: r.midY + (hang + drift) * sag * room)
                if i == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
            }
            let gap = Self.dash * max(sag, 0)
            let dashes: [CGFloat] = dashed && gap > 0.25 ? [Self.dash, gap] : []
            return p.strokedPath(StrokeStyle(lineWidth: stroke, lineCap: dashes.isEmpty ? .round : .butt, dash: dashes))
        }
    }
}

/// One card for every MCP server in a chat (docs/acp.md, "One card for every server"), as the
/// desktop's `server_card` draws it: loom's knot tied to the server's mark by a thread that
/// hangs slack and dashed until it's connected and runs taut in ink once it is; its name
/// and address; what it asks for or shows; a foot with how it stands and its buttons; then
/// anything under it.
struct ServerCard<Rows: View, Words: View, Buttons: View, Under: View>: View {
    /// The name its mark is bundled by (`mark-<name>`), and the server's name and address.
    var mark: String
    var name: String
    var address: String
    var taut: Bool
    @ViewBuilder var rows: Rows
    @ViewBuilder var words: Words
    @ViewBuilder var buttons: Buttons
    @ViewBuilder var under: Under

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
        VStack(alignment: .leading, spacing: Tokens.Space.m) {
            HStack(spacing: Tokens.Space.xs) {
                shape
                    .fill(P.bg)
                    .overlay(shape.strokeBorder(P.lineStrong, lineWidth: 1))
                    .overlay(Knot().frame(width: 20, height: 20))
                    .frame(width: Tokens.Control.iconLarge, height: Tokens.Control.iconLarge)
                SpanView(taut: taut, tint: taut ? P.ink : P.ink3, dashed: true)
                ServerMarkTile(mark: mark, name: name)
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(name).font(Fonts.ui(Tokens.PhoneSize.body, .semibold)).foregroundStyle(P.ink).lineLimit(1)
                if !address.isEmpty {
                    Text(spoolShortAddress(address)).font(Fonts.code).foregroundStyle(P.ink2).lineLimit(1)
                }
            }
            rows
            HStack(spacing: Tokens.Space.s) {
                words.font(Fonts.small).lineLimit(1)
                Spacer(minLength: 0)
                buttons
            }
            .frame(minHeight: Tokens.Control.buttonSmall)
            under
        }
        .padding(Tokens.Space.l)
        .frame(maxWidth: 420, alignment: .leading)
        .background(shape.fill(P.cardFill))
        .overlay(shape.strokeBorder(P.line, lineWidth: 1))
    }
}

/// A server's mark on a tile in ink, as Spools draws it: its bundled mark, or its initial.
struct ServerMarkTile: View {
    var mark: String
    var name: String

    var body: some View {
        RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
            .fill(P.button)
            .frame(width: Tokens.Control.iconLarge, height: Tokens.Control.iconLarge)
            .overlay {
                if let glyph = UIImage(named: "mark-\(mark)") {
                    Image(uiImage: glyph.withRenderingMode(.alwaysTemplate))
                        .resizable()
                        .scaledToFit()
                        .foregroundStyle(P.buttonInk)
                        .padding(Tokens.Control.iconLarge * 0.22)
                } else {
                    Text(String(name.prefix(1)).uppercased())
                        .font(Fonts.ui(Tokens.Control.iconLarge * 0.42, .semibold))
                        .foregroundStyle(P.buttonInk)
                }
            }
            .accessibilityHidden(true)
    }
}

/// A server card's foot once it's connected: a dot in ink and `line`.
struct ServerConnected: View {
    var line: String

    var body: some View {
        HStack(spacing: Tokens.Space.xs + 2) {
            Circle().fill(P.ink).frame(width: 6, height: 6)
            Text(line)
        }
        .font(Fonts.ui(Tokens.PhoneSize.small, .medium))
        .foregroundStyle(P.ink)
    }
}

/// Composio's apps as rows, each with Connect, or Linked (docs/acp.md, "Composio's apps"):
/// on its card and on Spools' pane. `connect` is what a row's Connect does.
struct AppRows: View {
    var apps: [SpoolApp]
    var connect: (String) -> Void

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous)
        VStack(spacing: 0) {
            ForEach(Array(apps.enumerated()), id: \.element.toolkit) { n, a in
                VStack(alignment: .leading, spacing: 2) {
                    HStack(spacing: Tokens.Space.s) {
                        Text(String(a.name.prefix(1)))
                            .font(Fonts.ui(10, .semibold))
                            .foregroundStyle(P.ink)
                            .frame(width: 18, height: 18)
                            .background(P.cardInset, in: RoundedRectangle(cornerRadius: 4, style: .continuous))
                        Text(a.name).font(Fonts.small).foregroundStyle(P.ink).lineLimit(1)
                        Spacer(minLength: 0)
                        if a.status == "linked" {
                            Label("Linked", systemImage: "checkmark").font(Fonts.small).foregroundStyle(P.ink2)
                        } else {
                            Button(a.sending ? "Connecting…" : "Connect") { connect(a.toolkit) }
                                .buttonStyle(CardButtonStyle(primary: a.asked))
                                .disabled(a.sending)
                        }
                    }
                    if !a.why.isEmpty && a.status != "linked" {
                        Text(a.why).font(Fonts.caption).foregroundStyle(P.bad)
                    }
                }
                .padding(.horizontal, Tokens.Space.m)
                .padding(.vertical, Tokens.Space.s)
                .overlay(alignment: .top) {
                    if n > 0 { Rectangle().fill(P.line).frame(height: 1) }
                }
            }
        }
        .overlay(shape.strokeBorder(P.line, lineWidth: 1))
    }
}

/// Loom's own card for an MCP server an agent proposed (add_mcp_server), as every server
/// card is drawn: what would be added, with a masked field for each key the person doesn't
/// have yet, and Add or Cancel; then Connecting…, Sign in and Later for one that needs it,
/// and once it works the thread runs taut, "Connected · N tools", and Change…, which opens
/// Spools.
struct McpAddCard: View {
    @Environment(Session.self) private var session
    var card: Card
    var tint: Color
    var agent: String
    /// What the person typed for each secret it needs, by the secret's name.
    @State private var typed: [String: String] = [:]
    /// Change…: Spools.
    @State private var spools = false

    var body: some View {
        ServerCard(mark: card.server, name: card.server, address: where_, taut: connected) {
            if card.state == "asking" && !card.settings.isEmpty {
                fields
                if typing {
                    Text("The key goes to your secrets. \(agent.isEmpty ? "The agent" : agent) never sees it.")
                        .font(Fonts.caption)
                        .foregroundStyle(P.ink3)
                }
            }
            if card.signsIn, !connected, let why = card.signInError {
                Text(why).font(Fonts.caption).foregroundStyle(P.bad)
            }
        } words: {
            words
        } buttons: {
            buttons
        } under: {
            EmptyView()
        }
        .sheet(isPresented: $spools) {
            NavigationStack { SpoolsView(installed: true) }
        }
    }

    /// Where it's reached: its address, or its program and arguments.
    private var where_: String {
        if !card.address.isEmpty { return card.address }
        return card.url.isEmpty ? ([card.command] + card.args).joined(separator: " ") : card.url
    }

    /// Whether it works: the thread runs taut.
    private var connected: Bool {
        ["ready", "added"].contains(card.state) || (card.state == "later" && card.signedAs != nil)
    }

    @ViewBuilder
    private var words: some View {
        switch card.state {
        case "asking": Text("For \(agent.isEmpty ? "the agent" : agent)").foregroundStyle(P.ink3)
        case "adding": Text("Connecting…").foregroundStyle(P.ink3)
        case "sign_in" where card.said.isEmpty: Text("Waiting for you to sign in…").foregroundStyle(P.ink3)
        case "sign_in": Text(card.said).foregroundStyle(P.bad)
        case "later" where card.signedAs == nil: Text("Added. Sign in to use it.").foregroundStyle(P.ink3)
        case "ready", "later": ServerConnected(line: spoolConnectedLine(card.tools.count))
        case "added": ServerConnected(line: "Added")
        case "failed": Text("It didn't start: \(card.said)").foregroundStyle(P.bad)
        case "cancelled": Text("Not added").foregroundStyle(P.ink3)
        default: EmptyView()
        }
    }

    @ViewBuilder
    private var buttons: some View {
        switch card.state {
        case "asking":
            HStack(spacing: Tokens.Space.s) {
                Button("Cancel") { answer("cancel") }.buttonStyle(CardButtonStyle())
                Button("Add") { answer("add") }.buttonStyle(CardButtonStyle(primary: true))
            }
        case "sign_in":
            HStack(spacing: Tokens.Space.s) {
                Button("Later") { answer("later") }.buttonStyle(CardButtonStyle())
                signInButton
            }
        case "later" where card.signedAs == nil:
            signInButton
        case "ready", "later", "added", "failed":
            Button("Change…") { spools = true }
            .buttonStyle(CardButtonStyle())
        default:
            EmptyView()
        }
    }

    /// Whether a key is being typed in here.
    private var typing: Bool {
        card.state == "asking" && card.settings.contains { !$0.secret.isEmpty && $0.wanted }
    }

    /// Each setting: its value, or a masked field for a key the person doesn't have yet.
    private var fields: some View {
        Grid(alignment: .leading, horizontalSpacing: Tokens.Space.m, verticalSpacing: Tokens.Space.s) {
            ForEach(Array(card.settings.enumerated()), id: \.offset) { i, s in
                GridRow {
                    Text(s.name).foregroundStyle(P.ink3).lineLimit(1)
                    Group {
                        if s.secret.isEmpty {
                            Text(s.value).font(Fonts.code).foregroundStyle(P.ink2).lineLimit(1)
                        } else if s.wanted && first(i) {
                            HStack(spacing: Tokens.Space.s) {
                                Image(systemName: "lock").font(.system(size: 11, weight: .medium)).foregroundStyle(P.ink3)
                                SecureField(s.secret, text: typing(s.secret))
                                    .font(Fonts.code)
                                    .textInputAutocapitalization(.never)
                                    .autocorrectionDisabled()
                            }
                            .padding(.horizontal, Tokens.Space.m)
                            .frame(minHeight: Tokens.Control.buttonSmall)
                            .background(P.bg, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous).strokeBorder(P.lineStrong, lineWidth: 1))
                        } else {
                            Text(s.have ? "Your secret \(s.secret)" : "Secret \(s.secret)").foregroundStyle(P.ink3).lineLimit(1)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
        }
        .font(Fonts.small)
    }

    /// A secret two settings name is typed in once, at the first.
    private func first(_ i: Int) -> Bool {
        !card.settings[..<i].contains { $0.secret == card.settings[i].secret }
    }

    private func typing(_ secret: String) -> Binding<String> {
        Binding(get: { typed[secret, default: ""] }, set: { typed[secret] = $0 })
    }

    /// Sign in, which opens the server's sign-in page over the app, as on a sign-in card.
    private var signInButton: some View {
        Button(card.signing ? "Signing in…" : "Sign in") {
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
            session.signIn(card.server)
        }
        .buttonStyle(CardButtonStyle(primary: true))
        .disabled(card.signing)
    }

    private func answer(_ answer: String) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        let secrets = answer == "add" ? typed.filter { name, _ in card.settings.contains { $0.secret == name && $0.wanted } } : [:]
        session.send(session.model.answerMcpAdd(card.call, answer, secrets: secrets))
    }
}

/// Loom's own card for one of Spools' entries an agent asked its person to connect
/// (spool_connect; SpoolCard.swift): Spools' featured card itself, loom's knot tied to
/// the entry's logo on a tile in ink by a thread that hangs slack and dashed until it's
/// connected and runs taut in ink once it is; its name and address; then whom it's for
/// with Sign in (T3's says to finish on a computer), Connecting…, Connected · N tools with
/// Change…, or why it failed with Try again.
struct SpoolConnectCard: View {
    @Environment(Session.self) private var session
    var card: Card
    /// What the person typed for each key it takes, by the key's name.
    @State private var typed: [String: String] = [:]
    /// Change…: Spools, open on the entry.
    @State private var spools = false

    var body: some View {
        let foot = spoolFoot(card)
        let taut = card.state == "connected"
        ServerCard(mark: card.entry, name: card.name, address: card.address, taut: taut) {
            if ["asking", "failed"].contains(card.state) && foot != .computer {
                ForEach(card.keys, id: \.name) { k in
                    VStack(alignment: .leading, spacing: Tokens.Space.xs) {
                        Text(k.label).font(Fonts.caption).foregroundStyle(P.ink3)
                        SecureField(k.placeholder, text: Binding(get: { typed[k.name, default: ""] }, set: { typed[k.name] = $0 }))
                            .font(Fonts.code)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .padding(.horizontal, Tokens.Space.m)
                            .frame(minHeight: Tokens.Control.buttonSmall)
                            .background(P.bg, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
                            .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous).strokeBorder(P.lineStrong, lineWidth: 1))
                    }
                }
            }
            // Composio's apps, once it's connected: a row each, the asked-for first, with
            // Connect, or Linked (docs/acp.md, "Composio's apps").
            if taut && !card.apps.isEmpty {
                VStack(alignment: .leading, spacing: Tokens.Space.s) {
                    AppRows(apps: card.moreApps ? card.apps : Array(card.apps.prefix(spoolAppsShown))) { toolkit in
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        session.send(session.model.spoolApp(message: card.message, card: card.id, toolkit: toolkit))
                    }
                    if card.apps.count > spoolAppsShown {
                        Button(card.moreApps ? "Fewer apps" : "More apps") { session.model.spoolToggleMoreApps(card.id) }
                            .font(Fonts.small)
                            .foregroundStyle(P.ink2)
                            .buttonStyle(.plain)
                    }
                }
            }
        } words: {
            words(foot)
        } buttons: {
            button(foot)
        } under: {
            // What its sign-in replaced, in one line, with Remove; the names on a long press.
            if taut, let left = card.leftovers {
                HStack(spacing: Tokens.Space.s) {
                    Text(left.line)
                        .font(Fonts.small)
                        .foregroundStyle(P.ink2)
                        .lineLimit(1)
                        .contextMenu { Text(left.names) }
                    Spacer(minLength: 0)
                    Button(card.tidying ? "Removing…" : "Remove") {
                        session.send(session.model.spoolTidy(message: card.message, card: card.id))
                    }
                    .buttonStyle(CardButtonStyle())
                    .disabled(card.tidying)
                }
            }
        }
        .sheet(isPresented: $spools) {
            NavigationStack { SpoolsView() }
        }
    }

    @ViewBuilder
    private func words(_ foot: SpoolFoot) -> some View {
        switch foot {
        case .forAgents(let who): Text(who).foregroundStyle(P.ink3)
        case .connecting: Text("Connecting…").foregroundStyle(P.ink3)
        case .signingIn: Text("Waiting for you to sign in…").foregroundStyle(P.ink3)
        case .computer: Text("Finish on a computer").foregroundStyle(P.ink3)
        case .failed(let why): Text(why).foregroundStyle(P.bad)
        case .connected(let n): ServerConnected(line: spoolConnectedLine(n))
        }
    }

    @ViewBuilder
    private func button(_ foot: SpoolFoot) -> some View {
        switch foot {
        case .connecting, .computer:
            EmptyView()
        case .connected:
            Button("Change…") {
                session.model.spoolOpen(card.entry)
                spools = true
            }
            .buttonStyle(CardButtonStyle())
        // A key the server turned away: a new one, typed in above, or Sign in instead for
        // a server of the person's own (docs/acp.md, "A key never goes where a sign-in does").
        case .failed where card.state != "sign_in" && card.rekey:
            HStack(spacing: Tokens.Space.s) {
                Button("Save key") { signIn() }.buttonStyle(CardButtonStyle())
                if card.own {
                    Button("Sign in instead") {
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        session.send(session.model.spoolSignInInstead(message: card.message, card: card.id, server: card.server))
                    }
                    .buttonStyle(CardButtonStyle(primary: true))
                }
            }
        case .failed where card.state != "sign_in":
            Button("Try again") { signIn() }.buttonStyle(CardButtonStyle())
        default:
            Button(card.sending || card.signing ? "Signing in…" : "Sign in") { signIn() }
                .buttonStyle(CardButtonStyle(primary: true))
                .disabled(card.sending)
        }
    }

    private func signIn() {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        if card.state == "sign_in" {
            session.signIn(card.server)
            return
        }
        let secrets = typed.filter { name, _ in card.keys.contains { $0.name == name } }
        session.send(session.model.spoolSignIn(message: card.message, card: card.id, server: card.server, secrets: secrets))
    }
}

/// Loom's own card for something an agent's page wants that only the person knows: the
/// site's badge, or a key for a file, what's asked, with the site under it, and a field
/// for each thing asked, its label over its box so the box has the card's width, masked
/// as the card says, with Save as and the name it's kept as where it can be kept; then
/// Fill and Not now. Once it's answered, one quiet line says how.
struct SecretAskCard: View {
    @Environment(Session.self) private var session
    var card: Card
    var tint: Color
    /// What the person typed in each field, the name each is kept as, and whether Save as
    /// is on for each, by the field's place.
    @State private var typed: [Int: String] = [:]
    @State private var names: [Int: String] = [:]
    @State private var off: Set<Int> = []
    /// The masked fields the person chose to see.
    @State private var shown: Set<Int> = []

    var body: some View {
        switch card.state {
        case "filled":
            CardDone(badge: card.badge, icon: "checkmark", how: "Filled in", what: card.saved.isEmpty ? card.site : "\(card.site), kept as \(card.saved.joined(separator: ", "))")
        case "declined":
            CardDone(badge: card.badge, icon: "xmark", how: "Not now", what: card.title)
        case "closed":
            CardDone(badge: card.badge, icon: "xmark", how: "Not answered", what: card.title)
        default:
            CardFrame(card.title, sub: card.site, lead: AnyView(lead), tint: tint, waits: true) {
                VStack(alignment: .leading, spacing: Tokens.Space.s) {
                    ForEach(Array(card.fields.enumerated()), id: \.offset) { k, f in
                        VStack(alignment: .leading, spacing: Tokens.Space.xs) {
                            Text(f.label).foregroundStyle(P.ink3).lineLimit(1)
                            // A masked box has an eye, to see what's typed.
                            HStack(spacing: Tokens.Space.xs) {
                                Group {
                                    if f.masked && !shown.contains(k) {
                                        SecureField(f.label, text: bound(k, in: $typed))
                                    } else {
                                        TextField(f.label, text: bound(k, in: $typed))
                                            .keyboardType(f.kind == "code" ? .numberPad : f.kind == "username" ? .emailAddress : .default)
                                    }
                                }
                                .textContentType(f.kind == "code" ? .oneTimeCode : f.kind == "username" ? .username : .password)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                if f.masked {
                                    Button {
                                        if shown.contains(k) { shown.remove(k) } else { shown.insert(k) }
                                    } label: {
                                        Image(systemName: shown.contains(k) ? "eye.slash" : "eye").foregroundStyle(P.ink3)
                                    }
                                    .buttonStyle(.plain)
                                    .accessibilityLabel(shown.contains(k) ? "Hide" : "Show")
                                }
                            }
                            .boxed()
                            if !f.save.isEmpty {
                                HStack(spacing: Tokens.Space.s) {
                                    Toggle(isOn: Binding(get: { !off.contains(k) }, set: { on in if on { off.remove(k) } else { off.insert(k) } })) {
                                        Text("Save as")
                                    }
                                    .toggleStyle(Tick())
                                    .foregroundStyle(P.ink2)
                                    .fixedSize()
                                    if !off.contains(k) {
                                        TextField("Name", text: Binding(get: { names[k] ?? f.save }, set: { names[k] = $0 }))
                                            .textInputAutocapitalization(.never)
                                            .autocorrectionDisabled()
                                            .boxed()
                                    }
                                }
                            }
                        }
                    }
                }
                .font(Fonts.small)
                if !card.error.isEmpty {
                    Text(card.error).font(Fonts.small).foregroundStyle(P.bad)
                }
                Flow {
                    Button(card.sending ? "Filling in…" : "Fill") { fill() }.buttonStyle(CardButtonStyle(primary: true))
                    Button("Not now") { notNow() }.buttonStyle(CardButtonStyle())
                }
                .padding(.top, Tokens.Space.xs)
            }
        }
    }

    /// The site's badge, or a key for a file on this computer.
    @ViewBuilder private var lead: some View {
        if let badge = card.badge {
            BadgeView(badge: badge)
        } else {
            CardIcon(icon: "key", tint: tint)
        }
    }

    private func bound(_ k: Int, in map: Binding<[Int: String]>) -> Binding<String> {
        Binding(get: { map.wrappedValue[k] ?? "" }, set: { map.wrappedValue[k] = $0 })
    }

    private func fill() {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        let values = card.fields.indices.map { typed[$0] ?? "" }
        let kept = card.fields.indices.map { names[$0] ?? card.fields[$0].save }
        let keep = card.fields.indices.map { !card.fields[$0].save.isEmpty && !off.contains($0) }
        if let f = session.model.answerSecret(agent: card.agent, call: card.call, values: values, names: kept, keep: keep) {
            session.send(f)
        }
    }

    private func notNow() {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        session.send(session.model.declineSecret(agent: card.agent, call: card.call))
    }
}

/// When a card was answered, "14:02", on this device's clock.
func answerClock(_ ms: Int) -> String {
    let f = DateFormatter()
    f.locale = Locale(identifier: "en_US_POSIX")
    f.dateFormat = "HH:mm"
    return f.string(from: Date(timeIntervalSince1970: Double(ms) / 1000))
}

/// Several questions an agent asks at once (show_card's `form`), as the desktop's
/// `form_card`: each field under its label, text and numbers in a box, a choice as its
/// options side by side, a toggle as a switch beside its label, then Send, which sends
/// them as one answer. Sent, it shows the answers in its fields, locked, and when
/// (docs/agents-that-do-things.md, "An answer stays on its card"); once the chat has gone on without it, and
/// while its reply is still being written, it's one quiet line.
struct FormCard: View {
    @Environment(Session.self) private var session
    var card: Card
    var tint: Color
    /// What the person typed in each text and number field, by the field's place.
    @State private var typed: [Int: String] = [:]

    var body: some View {
        if !card.answers.isNull {
            FormSentCard(card: card, tint: tint)
        } else if card.answersLater {
            CardDone(icon: "clock", how: "Opens once the reply is done", what: card.title)
        } else if !card.takesAnswers {
            CardDone(icon: "xmark", how: "Not sent", what: card.title)
        } else {
            CardFrame(card.title, lead: AnyView(CardIcon(icon: "list.clipboard", tint: tint)), tint: tint, waits: true) {
                VStack(alignment: .leading, spacing: Tokens.Space.m) {
                    ForEach(Array(card.formFields.enumerated()), id: \.offset) { k, f in
                        field(k, f)
                    }
                }
                .font(Fonts.small)
                if !card.error.isEmpty {
                    Text(card.error).font(Fonts.small).foregroundStyle(P.bad)
                }
                Flow {
                    Button(card.sending ? "Sending…" : "Send") { send() }.buttonStyle(CardButtonStyle(primary: true))
                }
                .padding(.top, Tokens.Space.xs)
            }
        }
    }

    private func label(_ f: FormField) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
            Text(f.label).fontWeight(.medium).foregroundStyle(P.ink).lineLimit(2)
            if !f.required && f.kind != "toggle" {
                Text("Optional").font(Fonts.caption).foregroundStyle(P.ink3)
            }
        }
    }

    @ViewBuilder
    private func field(_ k: Int, _ f: FormField) -> some View {
        let pick = k < card.picks.count ? card.picks[k] : .null
        switch f.kind {
        case "toggle":
            Toggle(isOn: Binding(get: { pick.bool ?? false }, set: { on in self.pick(k, .bool(on)) })) {
                label(f)
            }
            .tint(P.button)
        case "choice":
            VStack(alignment: .leading, spacing: Tokens.Space.s) {
                label(f)
                Flow {
                    ForEach(f.options, id: \.self) { o in
                        let chosen = pick.string == o
                        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.button, style: .continuous)
                        Button { self.pick(k, .string(o)) } label: {
                            Text(o)
                                .font(Fonts.ui(Tokens.PhoneSize.small, chosen ? .medium : .regular))
                                .foregroundStyle(chosen ? P.ink : P.ink2)
                                .padding(.horizontal, Tokens.Space.m)
                                .frame(minHeight: Tokens.Control.buttonSmall)
                                .background(shape.fill(chosen ? tint.opacity(0.14) : Color.clear).overlay(shape.strokeBorder(chosen ? tint : P.lineStrong, lineWidth: 1)))
                                .contentShape(shape)
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(chosen ? .isSelected : [])
                    }
                }
            }
        default:
            VStack(alignment: .leading, spacing: Tokens.Space.s) {
                label(f)
                TextField(f.placeholder, text: Binding(get: { typed[k] ?? f.startText }, set: { typed[k] = $0 }))
                    .keyboardType(f.kind == "number" ? .decimalPad : .default)
                    .boxed()
            }
        }
    }

    private func pick(_ k: Int, _ value: JSON) {
        UISelectionFeedbackGenerator().selectionChanged()
        session.model.pickForm(message: card.message, card: card.id, field: k, value: value)
    }

    private func send() {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        let values = card.formFields.indices.map { typed[$0] ?? card.formFields[$0].startText }
        if let f = session.model.sendForm(message: card.message, card: card.id, typed: values) {
            session.send(f)
        }
    }
}

/// A form once sent, as the desktop's `form_sent_card`: its fields as the person filled
/// them in, locked, the choice picked marked, and at its foot when it was sent.
struct FormSentCard: View {
    var card: Card
    var tint: Color

    var body: some View {
        CardFrame(card.title, lead: AnyView(CardIcon(icon: "list.clipboard", tint: tint)), tint: tint) {
            VStack(alignment: .leading, spacing: Tokens.Space.m) {
                ForEach(Array(card.formFields.enumerated()), id: \.offset) { _, f in
                    field(f, card.answers[f.label])
                }
            }
            .font(Fonts.small)
            HStack(spacing: 6) {
                Image(systemName: "checkmark").font(.system(size: 10, weight: .semibold))
                Text("Sent").fontWeight(.medium).foregroundStyle(P.ink2)
                if let at = card.answered { Text("· \(answerClock(at))") }
            }
            .font(Fonts.small)
            .foregroundStyle(P.ink3)
        }
    }

    private func label(_ f: FormField) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
            Text(f.label).fontWeight(.medium).foregroundStyle(P.ink).lineLimit(2)
            if !f.required && f.kind != "toggle" {
                Text("Optional").font(Fonts.caption).foregroundStyle(P.ink3)
            }
        }
    }

    @ViewBuilder
    private func field(_ f: FormField, _ said: JSON) -> some View {
        switch f.kind {
        case "toggle":
            Toggle(isOn: .constant(said.bool ?? false)) { label(f) }
                .tint(P.button)
                .allowsHitTesting(false)
                .opacity(0.55)
        case "choice":
            VStack(alignment: .leading, spacing: Tokens.Space.s) {
                label(f)
                Flow {
                    ForEach(f.options, id: \.self) { o in
                        let chosen = said.string == o
                        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.button, style: .continuous)
                        Text(o)
                            .font(Fonts.ui(Tokens.PhoneSize.small, chosen ? .medium : .regular))
                            .foregroundStyle(chosen ? P.ink : P.ink3)
                            .padding(.horizontal, Tokens.Space.m)
                            .frame(minHeight: Tokens.Control.buttonSmall)
                            .background(shape.fill(chosen ? tint.opacity(0.14) : Color.clear).overlay(shape.strokeBorder(chosen ? tint : P.line, lineWidth: 1)))
                            .accessibilityAddTraits(chosen ? .isSelected : [])
                    }
                }
            }
        default:
            let words = said.string ?? (said.isNull ? "" : plain(said))
            let empty = words.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            VStack(alignment: .leading, spacing: Tokens.Space.s) {
                label(f)
                Text(empty ? "Nothing" : words)
                    .foregroundStyle(empty ? P.ink3 : P.ink)
                    .frame(maxWidth: .infinity, minHeight: Tokens.Control.buttonSmall, alignment: .leading)
                    .padding(.horizontal, Tokens.Space.m)
                    .background(P.raised, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
            }
        }
    }
}

/// A tick before its words, as Save as has.
private struct Tick: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        Button {
            configuration.isOn.toggle()
        } label: {
            HStack(spacing: 6) {
                RoundedRectangle(cornerRadius: 4, style: .continuous)
                    .fill(configuration.isOn ? P.button : Color.clear)
                    .strokeBorder(configuration.isOn ? Color.clear : P.lineStrong, lineWidth: 1)
                    .frame(width: 16, height: 16)
                    .overlay {
                        if configuration.isOn {
                            Image(systemName: "checkmark").font(.system(size: 8, weight: .bold)).foregroundStyle(P.buttonInk)
                        }
                    }
                configuration.label.lineLimit(1)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(configuration.isOn ? .isSelected : [])
    }
}

extension View {
    /// A field on a card, in its box, as the MCP server card's key is.
    func boxed() -> some View {
        self
            .padding(.horizontal, Tokens.Space.m)
            .frame(minHeight: Tokens.Control.buttonSmall)
            .background(P.bg, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
            .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous).strokeBorder(P.lineStrong, lineWidth: 1))
    }
}

// MARK: - Questions

/// A question the agent waits on (docs/acp.md, "Permissions"), in the card frame, as the core
/// put the call in words (core/asks.calx): the services it reaches as badges, what it
/// does in plain words with the agent's thread tugging beside it, where it goes in small
/// mono, and what loom knows it does in a pill; then the tools it runs as steps, or its
/// arguments as lines, the command or script it runs, and why the agent makes it. Allow
/// is a split button, its menu holding Always allow where that's offered, then Deny, and
/// Details for all of it; on a risky one, Allow is held (`HoldButton`). Answered here,
/// it's one quiet line, until the instance takes the question away.
struct ApprovalCard: View {
    @Environment(Session.self) private var session
    var approval: Approval
    var tint: Color
    /// The agent's name, for a secret's first use.
    var agent = ""
    @State private var open = false

    var body: some View {
        let shown = approval.shown
        let title = !shown.title.isEmpty ? shown.title : approval.title.isEmpty ? "Can it go ahead?" : approval.title
        if let use = approval.secret {
            FirstUseCard(approval: approval, use: use, agent: agent, tint: tint)
        } else if let a = approval.answered {
            let how = !a.allow ? "Denied" : a.always ? "Always allowed" : "Allowed once"
            CardDone(badge: shown.badges.first, icon: a.allow ? "checkmark" : "xmark", how: how, what: title)
        } else {
            CardFrame(
                title, sub: shown.place,
                lead: AnyView(Group {
                    if shown.badges.isEmpty { CardIcon(icon: icon, tint: tint) } else { Badges(badges: shown.badges) }
                }),
                side: shown.effectWords.isEmpty ? nil : AnyView(EffectPill(kind: shown.effect, words: shown.effectWords)),
                tint: tint, waits: true
            ) {
                if !shown.steps.isEmpty {
                    CardSteps(steps: shown.steps, more: shown.stepsMore)
                }
                if !shown.lines.isEmpty {
                    CardLines(lines: shown.lines)
                }
                if !shown.code.isEmpty {
                    CardCode(text: shown.code)
                }
                if !shown.reason.isEmpty {
                    CardReason(text: shown.reason, tint: tint)
                }
                if open && !shown.raw.isEmpty {
                    CardRaw(raw: shown.raw)
                }
                HStack(spacing: Tokens.Space.s) {
                    HStack(spacing: 1) {
                        if approval.risky {
                            HoldButton { answer(true) }
                        } else {
                            Button(approval.yes ?? "Allow") { answer(true) }
                                .buttonStyle(CardButtonStyle(primary: true, half: approval.canAlways ? .leading : .whole))
                        }
                        if approval.canAlways && !approval.risky {
                            Menu {
                                Button { answer(true, always: true) } label: {
                                    Label("Always allow", systemImage: "checkmark.shield")
                                }
                            } label: {
                                Image(systemName: "chevron.down").font(.system(size: 11, weight: .semibold))
                            }
                            .buttonStyle(CardButtonStyle(primary: true, half: .trailing))
                            .accessibilityLabel("More ways to allow")
                        }
                    }
                    Button(approval.no ?? "Deny") { answer(false) }
                        .buttonStyle(CardButtonStyle())
                    Spacer(minLength: 0)
                    if !shown.raw.isEmpty {
                        DetailsToggle(open: $open)
                    }
                }
                .animation(.easeOut(duration: 0.15), value: open)
            }
        }
    }

    /// What kind of call it is, as the core says (Code Mode's script, a tool of an MCP
    /// server or a plugin, one of the person's devices or hosts), or else the kind of tool,
    /// as the desktop's `ask_icon`.
    private var icon: String {
        switch (approval.shown.what, approval.kind) {
        case ("script", _), (_, "execute"): return "terminal"
        case ("mcp", _): return "powerplug"
        case ("plugin", _): return "puzzlepiece.extension"
        case ("device", _): return "laptopcomputer"
        case ("install", _): return "server.rack"
        case (_, "delete"): return "trash"
        case (_, "edit"): return "pencil"
        case (_, "move"): return "box.truck"
        case (_, "fetch"): return "globe"
        case (_, "read"): return "doc.text"
        case (_, "search"): return "magnifyingglass"
        default: return "checkmark.shield"
        }
    }

    private func answer(_ allow: Bool, always: Bool = false) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        session.send(session.model.approve(approval.call, allow: allow, always: always))
    }
}

/// Allow on a risky question (docs/acp.md, "Permissions"), as the desktop's `hold_button`:
/// pressed and held, it fills from its leading edge, and once it's full (`holdTime`) the
/// question is allowed. Let go sooner, it says to hold.
struct HoldButton: View {
    var allow: () -> Void
    @State private var since: Date?
    @State private var hint = false
    @State private var done = false

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.button, style: .continuous)
        TimelineView(.animation(paused: since == nil)) { t in
            let k = since.map { min(t.date.timeIntervalSince($0) / holdTime, 1) } ?? 0
            // As wide as its longest words from the start, so its fill grows across one
            // width and Deny doesn't move as the words change.
            ZStack {
                Text("Keep holding").hidden()
                Text(since != nil ? "Keep holding" : hint ? "Hold to allow" : "Allow")
            }
                .font(Fonts.ui(Tokens.PhoneSize.small, .medium))
                .lineLimit(1)
                .padding(.horizontal, Tokens.Space.m + 2)
                .frame(minHeight: Tokens.Control.button)
                .foregroundStyle(P.buttonInk)
                .background {
                    GeometryReader { g in
                        ZStack(alignment: .leading) {
                            shape.fill(P.button)
                            Rectangle().fill(P.bad.opacity(0.75)).frame(width: g.size.width * k)
                        }
                        .clipShape(shape)
                    }
                }
                .contentShape(shape)
        }
        .gesture(
            DragGesture(minimumDistance: 0)
                .onChanged { _ in press() }
                .onEnded { _ in release() }
        )
        .accessibilityLabel("Allow")
        .accessibilityHint("Hold to allow")
        .accessibilityAddTraits(.isButton)
    }

    private func press() {
        guard since == nil, !done else { return }
        let start = Date.now
        since = start
        hint = false
        UIImpactFeedbackGenerator(style: .soft).impactOccurred()
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(holdTime))
            // Still held since then: it's allowed, without waiting to be let go.
            guard since == start else { return }
            since = nil
            done = true
            allow()
        }
    }

    private func release() {
        guard since != nil else { return }
        since = nil
        hint = true
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(2.4))
            hint = false
        }
    }
}
