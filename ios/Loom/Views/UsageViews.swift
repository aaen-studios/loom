import SwiftUI

/// The limits of the person's plan (docs/agents-that-do-things.md, "Usage limits"): the
/// plan's name and its program, then the session's and the week's, each a bar with how much
/// is used and when it resets, as the desktop's Brains page has them: quiet, warm from 75%
/// and red from 90%, the words after them warming with them.
struct LimitsView: View {
    var limits: PlanLimits
    var program: String

    var body: some View {
        TimelineView(.periodic(from: .now, by: 60)) { t in
            let now = Int(t.date.timeIntervalSince1970 * 1000)
            VStack(alignment: .leading, spacing: Tokens.Space.s) {
                HStack(alignment: .firstTextBaseline) {
                    Text(limits.plan.isEmpty ? program : limits.plan)
                        .font(Fonts.ui(Tokens.PhoneSize.small, .semibold))
                        .foregroundStyle(P.ink)
                    Spacer(minLength: Tokens.Space.s)
                    if !limits.plan.isEmpty {
                        Text(program).font(Fonts.caption).foregroundStyle(P.ink3)
                    }
                }
                if let s = limits.session { row("Session", s.at(now), now) }
                if let w = limits.week { row("This week", w.at(now), now) }
            }
        }
    }

    private func row(_ name: String, _ w: LimitWindow, _ now: Int) -> some View {
        let ink = LimitsView.ink(w)
        return VStack(alignment: .leading, spacing: 5) {
            HStack(alignment: .firstTextBaseline) {
                Text(name).font(Fonts.ui(Tokens.PhoneSize.small)).foregroundStyle(P.ink2)
                Spacer(minLength: Tokens.Space.s)
                Text(w.words(now: now)).font(Fonts.mono(Tokens.PhoneSize.small, relativeTo: .subheadline)).foregroundStyle(w.level == .quiet ? P.ink : ink)
            }
            GeometryReader { g in
                ZStack(alignment: .leading) {
                    Capsule().fill(P.lineStrong)
                    Capsule().fill(ink).frame(width: g.size.width * w.fraction)
                }
            }
            .frame(height: 6)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(name), \(w.words(now: now))")
    }

    static func ink(_ w: LimitWindow) -> Color {
        switch w.level {
        case .quiet: P.ink3
        case .warn: P.warn
        case .bad: P.bad
        }
    }
}

/// This month's tokens split by model, most first, one thin bar with a legend under it of
/// each model's colour, name and tokens, as the desktop's agent settings draw it (LOO-465).
struct ModelSplitView: View {
    var split: [AgentUsage.Share]

    static func color(_ name: String) -> Color {
        switch name {
        case "warn": P.warn
        case "grey": P.ink3
        default: P.thread(name)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s) {
            GeometryReader { g in
                HStack(spacing: 2) {
                    ForEach(split) { s in
                        Rectangle().fill(ModelSplitView.color(s.color))
                            .frame(width: max(2, (g.size.width - CGFloat(split.count - 1) * 2) * s.share))
                    }
                }
                .clipShape(Capsule())
            }
            .frame(height: 6)
            ForEach(split) { s in
                HStack(spacing: Tokens.Space.s) {
                    RoundedRectangle(cornerRadius: 2).fill(ModelSplitView.color(s.color)).frame(width: 8, height: 8)
                    Text(s.name).font(Fonts.ui(Tokens.PhoneSize.small)).foregroundStyle(P.ink2)
                    if s.color == "warn" {
                        Text("fallback").font(Fonts.caption).foregroundStyle(P.warn)
                    }
                    Spacer(minLength: Tokens.Space.s)
                    Text(ContextFill.short(s.tokens)).font(Fonts.mono(Tokens.PhoneSize.small, relativeTo: .subheadline)).foregroundStyle(P.ink)
                }
            }
        }
    }
}

/// What an agent used (LOO-490), from its chat's ⋯ menu, as the phone has no agent
/// settings: its tokens today and this month, this month by model, and its plan's limits
/// where its program reports them.
struct AgentUsageSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    let agentId: String

    var body: some View {
        let model = session.model
        let agent = model.agent(agentId)
        let usage = model.agentUsage?.agent == agentId ? model.agentUsage : nil
        let limits = agent.flatMap { model.limits[$0.program] }
        let program = agent.map { model.programTitle($0.program) } ?? ""
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.l) {
                    if let usage {
                        HStack(spacing: Tokens.Space.xl) {
                            figure("Today", usage.today)
                            figure("This month", usage.month)
                            Spacer(minLength: 0)
                        }
                        let split = usage.split
                        if !split.isEmpty { ModelSplitView(split: split) }
                    } else {
                        ProgressView().frame(maxWidth: .infinity)
                    }
                    if let limits {
                        Rectangle().fill(P.line).frame(height: 1)
                        LimitsView(limits: limits, program: program)
                    }
                }
                .padding(.horizontal, Tokens.PhoneSpace.gutter)
                .padding(.top, Tokens.Space.s)
            }
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .principal) {
                    HStack(spacing: 6) {
                        if let agent {
                            ThreadView(mood: model.mood(agent.id), color: P.thread(agent.color)).frame(width: 18, height: 10)
                        }
                        Text("Usage").font(Fonts.ui(Tokens.PhoneSize.body, .semibold)).foregroundStyle(P.ink)
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Close", systemImage: "xmark") { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .onAppear { session.send(model.askAgentUsage(agentId)) }
    }

    private func figure(_ name: String, _ tokens: Int) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(ContextFill.short(tokens))
                .font(Fonts.mono(24, relativeTo: .title2))
                .foregroundStyle(P.ink)
            Text(name).font(Fonts.caption).foregroundStyle(P.ink3)
        }
    }
}
