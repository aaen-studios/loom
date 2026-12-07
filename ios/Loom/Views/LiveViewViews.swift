import SwiftUI

// Live views on the phone (Model/LiveViews.swift says what each shows and sends): the line
// under one, with its thread mark and its ⋯ menu; the line left in its message when the
// chat draws it at its end or under its header; the header's bar and its sheet; and the
// list beside the routines in Settings, with each one's page.

/// A live view's thread mark: a short wave in its agent's colour that waves gently while
/// it's live, faster while it updates, and lies flat in quiet ink while it's paused or
/// ended. Still with Reduce Motion.
struct LiveMark: View {
    var motion: LiveMotion
    var color: Color
    @Environment(\.accessibilityReduceMotion) private var reduce

    var body: some View {
        let moving = motion != .still && !reduce
        TimelineView(.animation(minimumInterval: 1 / 30, paused: !moving)) { context in
            Canvas { ctx, size in
                let t = moving ? context.date.timeIntervalSinceReferenceDate : 0
                ctx.stroke(Self.path(size, motion: motion, t: t), with: .color(motion == .still ? P.ink3 : color), style: StrokeStyle(lineWidth: 1.6, lineCap: .round, lineJoin: .round))
            }
        }
        .frame(width: 16, height: 10)
        .accessibilityHidden(true)
    }

    /// One wave along the mark, `t` seconds on: a slow drift while live, a quicker and
    /// taller one while updating, and a straight line while still.
    static func path(_ size: CGSize, motion: LiveMotion, t: Double) -> Path {
        let stroke = 1.6
        let mid = size.height / 2
        let lift: Double
        let speed: Double
        switch motion {
        case .still: lift = 0; speed = 0
        case .live: lift = 0.55; speed = 0.45
        case .updating: lift = 0.8; speed = 1.6
        }
        let steps = 24
        var p = Path()
        for i in 0...steps {
            let u = Double(i) / Double(steps)
            let y = mid - sin(2 * .pi * (u - t * speed)) * lift * (mid - stroke)
            let pt = CGPoint(x: stroke / 2 + u * (size.width - stroke), y: y)
            if i == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
        }
        return p
    }
}

/// The line under a live view: its mark, or a warning while its updates fail, and its
/// words, "Live · updated 2 min ago · until 22:00", kept up to date by the clock; then its
/// ⋯ menu. A tap on a failing one says why it failed.
struct LiveLineView: View {
    var badge: LiveBadge
    var updating: Bool
    var tint: Color
    var menu = true
    var act: (LiveItem) -> Void
    @State private var why = false

    var body: some View {
        TimelineView(.periodic(from: .now, by: 15)) { context in
            let w = liveWords(badge, updating: updating, now: context.date)
            HStack(alignment: .center, spacing: Tokens.Space.s) {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Group {
                        if w.failed {
                            Image(systemName: "exclamationmark.triangle")
                                .font(.system(size: 11, weight: .medium))
                                .foregroundStyle(P.warn)
                        } else {
                            LiveMark(motion: w.motion, color: tint)
                        }
                    }
                    .alignmentGuide(.firstTextBaseline) { d in d[VerticalAlignment.center] + 4 }
                    words(w)
                        .font(Fonts.caption)
                        .foregroundStyle(P.ink3)
                        .lineLimit(2)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .contentShape(Rectangle())
                .onTapGesture { if w.failed && !badge.error.isEmpty { why = true } }
                .popover(isPresented: $why) {
                    Text(badge.error)
                        .font(Fonts.small)
                        .foregroundStyle(P.ink)
                        .lineLimit(nil)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(width: 280, alignment: .leading)
                        .padding(Tokens.Space.l)
                        .presentationCompactAdaptation(.popover)
                }
                .accessibilityElement(children: .combine)
                .accessibilityLabel(w.text)
                .accessibilityHint(w.failed ? "Says why it couldn't update" : "")
                Spacer(minLength: 0)
                if menu {
                    Menu {
                        LiveMenuItems(badge: badge, now: context.date, act: act)
                    } label: {
                        Image(systemName: "ellipsis.circle")
                            .font(.system(size: 15))
                            .foregroundStyle(P.ink3)
                            .frame(width: 32, height: 26)
                            .contentShape(Rectangle())
                    }
                    .accessibilityLabel("Live view")
                }
            }
        }
    }

    /// Its words, the failure's in the warning's colour.
    private func words(_ w: LiveWords) -> Text {
        var out = Text("")
        for (i, part) in w.parts.enumerated() {
            if i > 0 { out = out + Text(" · ") }
            out = out + (i == w.failedAt ? Text(part).foregroundColor(P.warn) : Text(part))
        }
        return out
    }
}

/// A live view's own items, as its ⋯ and its long press have them: why it failed, which
/// does nothing; Update now, Renew, Pause or Resume; and Stop, after a line.
struct LiveMenuItems: View {
    var badge: LiveBadge
    var now: Date
    var act: (LiveItem) -> Void

    var body: some View {
        ForEach(Array(LiveItem.items(badge, now: now).enumerated()), id: \.offset) { _, item in
            if let item {
                Button(role: item.destructive ? .destructive : nil) {
                    act(item)
                } label: {
                    Label(item.title, systemImage: item.icon)
                }
                .disabled(item.command == nil)
            } else {
                Divider()
            }
        }
    }
}

/// The line left in a live view's message while the chat draws it elsewhere: "Phase 6 is
/// at the bottom of the chat", which goes there, or "Phase 6 is pinned at the top", which
/// opens it.
struct LiveMovedLine: View {
    var title: String
    var placement: LivePlacement
    var go: () -> Void

    var body: some View {
        let name = title.isEmpty ? "This view" : title
        Button(action: go) {
            Label {
                Text(placement == .follow ? "\(name) is at the bottom of the chat" : "\(name) is pinned at the top")
            } icon: {
                Image(systemName: placement == .follow ? "arrow.down" : "pin")
                    .font(.system(size: 11, weight: .medium))
            }
            .font(Fonts.caption)
            .foregroundStyle(P.ink3)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint(placement == .follow ? "Goes to it" : "Opens it")
    }
}

/// The bar under the chat's navigation bar for the live view pinned at its top: its mark,
/// its title, its summary, and a chevron, on the system's glass. A tap opens it in a sheet.
struct LiveHeaderBar: View {
    var title: String
    var badge: LiveBadge
    var updating: Bool
    var tint: Color
    var open: () -> Void

    var body: some View {
        let motion = liveWords(badge, updating: updating).motion
        Button(action: open) {
            HStack(spacing: Tokens.Space.s) {
                LiveMark(motion: motion, color: tint)
                Text(title.isEmpty ? "Live view" : title)
                    .font(Fonts.ui(Tokens.PhoneSize.small, .semibold, relativeTo: .subheadline))
                    .foregroundStyle(P.ink)
                    .lineLimit(1)
                if !badge.summary.isEmpty {
                    Text(badge.summary)
                        .font(Fonts.small)
                        .foregroundStyle(P.ink3)
                        .lineLimit(1)
                }
                Spacer(minLength: Tokens.Space.s)
                Image(systemName: "chevron.down")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(P.ink3)
            }
            .padding(.horizontal, Tokens.Space.l)
            .frame(height: 40)
            .modifier(Glass())
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .padding(.horizontal, Tokens.PhoneSpace.gutter)
        .padding(.top, Tokens.Space.xs)
        .padding(.bottom, Tokens.Space.s)
        .accessibilityLabel([title, badge.summary].filter { !$0.isEmpty }.joined(separator: ", "))
        .accessibilityHint("Opens the live view")
    }

    /// The system's glass where there is one, its bar material before it.
    private struct Glass: ViewModifier {
        func body(content: Content) -> some View {
            if #available(iOS 26, *) {
                content.glassEffect(.regular, in: .capsule)
            } else {
                content.background(.bar, in: Capsule())
            }
        }
    }
}

extension View {
    /// A bar under the navigation bar, as the system places one there: in its scroll edge,
    /// where the navigation bar's taps don't reach over it, or before iOS 26 in the safe
    /// area's inset.
    @ViewBuilder
    func liveBar<C: View>(@ViewBuilder _ content: () -> C) -> some View {
        if #available(iOS 26, *) {
            safeAreaBar(edge: .top, spacing: 0, content: content)
        } else {
            safeAreaInset(edge: .top, spacing: 0, content: content)
        }
    }
}

/// The live view pinned at the chat's top, open in a sheet: its title, the view, its line,
/// and Renew, Pause or Resume, and Stop.
struct LiveSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    var message: String
    var viewId: String
    var tint: Color
    var menu: MessageMenu?

    var body: some View {
        let model = session.model
        let view = model.shown.first { $0.id == message }?.blocks.lazy.compactMap(\.view).first { $0.id == viewId }
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.l) {
                    WeftInChat(message: message, view: view, tint: tint, moved: true, liveMenu: false)
                        .environment(\.messageMenu, menu)
                    if let badge = view.flatMap(model.liveBadge) {
                        LiveButtons(badge: badge) { session.send(model.liveCommand($0, badge.id)) }
                    }
                }
                .padding(.horizontal, Tokens.PhoneSpace.gutter)
                .padding(.vertical, Tokens.Space.m)
            }
            .navigationTitle(view?.title ?? "Live view")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        dismiss()
                    } label: {
                        Image(systemName: "xmark")
                    }
                    .accessibilityLabel("Close")
                }
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }
}

/// A live view's buttons, bordered, as its sheet and its page have them: Renew, Pause or
/// Resume, and Stop, with `lead` before them.
struct LiveButtons<Lead: View>: View {
    var badge: LiveBadge
    var act: (LiveItem) -> Void
    @ViewBuilder var lead: () -> Lead

    var body: some View {
        TimelineView(.periodic(from: .now, by: 30)) { context in
            let buttons = LiveItem.buttons(badge, now: context.date)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: Tokens.Space.s) {
                    lead()
                    row(buttons)
                }
                VStack(alignment: .leading, spacing: Tokens.Space.s) {
                    lead()
                    HStack(spacing: Tokens.Space.s) { row(buttons) }
                }
            }
            .buttonStyle(.bordered)
            .buttonBorderShape(.capsule)
            .controlSize(.small)
            .font(Fonts.ui(Tokens.PhoneSize.small, .medium, relativeTo: .subheadline))
        }
    }

    private func row(_ buttons: [LiveItem]) -> some View {
        ForEach(buttons, id: \.title) { item in
            Button(role: item.destructive ? .destructive : nil) {
                act(item)
            } label: {
                Text(item.title).lineLimit(1).fixedSize()
            }
            .tint(item.destructive ? nil : P.ink)
        }
    }
}

extension LiveButtons where Lead == EmptyView {
    init(badge: LiveBadge, act: @escaping (LiveItem) -> Void) {
        self.init(badge: badge, act: act) { EmptyView() }
    }
}

// MARK: Beside the routines

/// The person's live views, in Settings › Routines above the routines: each its mark, its
/// title and its line, swiped to renew or stop it, and tapped for its page. Hidden while
/// there are none.
struct LiveViewsSection: View {
    @Environment(Session.self) private var session
    @Binding var open: String?

    var body: some View {
        let model = session.model
        if let lives = model.liveViews.list, !lives.isEmpty {
            Section("Live views") {
                ForEach(lives) { e in
                    Button {
                        open = e.id
                    } label: {
                        LiveViewRow(entry: e)
                    }
                    .buttonStyle(.plain)
                    .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                        if !e.badge.isEnded {
                            Button(role: .destructive) {
                                session.send(model.liveCommand(.stop, e.id))
                            } label: {
                                Label("Stop", systemImage: "stop")
                            }
                            .tint(.red)
                        }
                        Button {
                            session.send(model.liveCommand(.renew, e.id))
                        } label: {
                            Label("Renew", systemImage: "arrow.triangle.2.circlepath")
                        }
                        .tint(.blue)
                    }
                }
            }
        }
    }
}

/// A live view's row: its mark, flat unless it's live, its title, and its line.
struct LiveViewRow: View {
    @Environment(Session.self) private var session
    var entry: LiveEntry

    var body: some View {
        let model = session.model
        let tint = model.agent(entry.agent).map { P.thread($0.color) } ?? P.ink3
        let updating = model.liveViews.updating.contains(entry.key)
        HStack(spacing: Tokens.Space.m) {
            LiveMark(motion: entry.badge.isLive ? (updating ? .updating : .live) : .still, color: tint)
                .frame(width: 22)
            VStack(alignment: .leading, spacing: 2) {
                Text(entry.title.isEmpty ? "Live view" : entry.title).font(Fonts.body).foregroundStyle(P.ink)
                TimelineView(.periodic(from: .now, by: 60)) { context in
                    Text(liveRowLine(entry, now: context.date)).font(Fonts.caption).foregroundStyle(P.ink3)
                }
            }
            .lineLimit(1)
            Spacer(minLength: 0)
            Image(systemName: "chevron.right").font(.system(size: 12, weight: .semibold)).foregroundStyle(P.ink3)
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

/// A live view's page: its line, Show in chat, Renew, Pause or Resume, and Stop; then its
/// agent, how it updates, when it ends, what it has done so far, its summary, and what it
/// runs.
struct LiveViewPage: View {
    @Environment(Session.self) private var session
    var id: String

    var body: some View {
        let model = session.model
        let entry = model.liveViews.list?.first { $0.id == id }
        Group {
            if let e = entry {
                page(e)
            } else {
                P.grouped
            }
        }
        .background(P.grouped)
        .navigationTitle(entry?.title ?? "Live view")
        .navigationBarTitleDisplayMode(.inline)
    }

    private func page(_ e: LiveEntry) -> some View {
        let model = session.model
        let agent = model.agent(e.agent)
        let tint = agent.map { P.thread($0.color) } ?? P.ink3
        return List {
            Section {
                VStack(alignment: .leading, spacing: Tokens.Space.m) {
                    LiveLineView(badge: e.badge, updating: model.liveViews.updating.contains(e.key), tint: tint, menu: false) { _ in }
                    LiveButtons(badge: e.badge) { session.send(model.liveCommand($0, e.id)) } lead: {
                        Button {
                            model.showLiveInChat(e)
                        } label: {
                            Label("Show in chat", systemImage: "arrow.up.forward.square")
                                .labelStyle(.titleAndIcon)
                                .lineLimit(1)
                                .fixedSize()
                        }
                        .tint(P.ink)
                    }
                }
                .listRowBackground(Color.clear)
                .listRowInsets(EdgeInsets(top: 0, leading: Tokens.PhoneSpace.gutter, bottom: 0, trailing: Tokens.PhoneSpace.gutter))
            }
            Section {
                LabeledContent("Agent") {
                    HStack(spacing: 6) {
                        StillThread().stroke(tint, style: StrokeStyle(lineWidth: Tokens.ThreadStroke.small, lineCap: .round))
                            .frame(width: 16, height: 8)
                        Text(e.agentName.isEmpty ? agent?.name ?? e.agent : e.agentName)
                    }
                }
                row("Updates", e.badge.runs)
                row("Ends", e.badge.ends)
                TimelineView(.periodic(from: .now, by: 30)) { context in
                    row("So far", liveSoFar(e, now: context.date))
                }
                row("Summary", e.badge.summary)
            }
            .font(Fonts.body)
            if !e.does.isEmpty {
                Section(e.badge.kind == "agent" ? "What it asks" : "Its script") {
                    Text(e.does)
                        .font(Fonts.code)
                        .foregroundStyle(P.ink2)
                        .lineLimit(8)
                        .textSelection(.enabled)
                }
            }
        }
        .scrollContentBackground(.hidden)
    }

    @ViewBuilder
    private func row(_ label: String, _ value: String) -> some View {
        if !value.isEmpty {
            LabeledContent(label) {
                Text(value).foregroundStyle(P.ink2).multilineTextAlignment(.trailing)
            }
        }
    }
}
