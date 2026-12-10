import Foundation

// What the person's plan and an agent use (docs/agents-that-do-things.md, "Usage limits";
// docs/agents.md, "An agent's settings"), as desktop/src/model.rs has them: the limits of
// the plan an agent program runs on, from `acp.list` and `limits.updated`, and an agent's
// tokens from `agent.summary`, today, this month and this month by model.

/// The limits of the person's plan with an agent program, as it last reported them: the
/// plan's name, and the session's and the week's.
struct PlanLimits: Equatable, Sendable {
    var plan: String
    var session: LimitWindow?
    var week: LimitWindow?

    /// The `limits` the instance keeps, or none when they say nothing of the session or the
    /// week, as for a login that isn't a plan's.
    static func of(_ v: JSON) -> PlanLimits? {
        func window(_ k: String) -> LimitWindow? {
            guard let used = v[k]["used"].int else { return nil }
            return LimitWindow(used: used, resets: v[k]["resets"].int ?? 0)
        }
        let l = PlanLimits(plan: v["plan"].text, session: window("session"), week: window("week"))
        return l.session == nil && l.week == nil ? nil : l
    }
}

/// One window of a plan's limits: how much of it is used, in percent, and when it resets
/// (Unix ms).
struct LimitWindow: Equatable, Sendable {
    var used: Int
    var resets: Int

    /// As it is at `now` (Unix ms): once it has reset, none of it is used, until the program
    /// says more.
    func at(_ now: Int) -> LimitWindow {
        resets > 0 && now >= resets ? LimitWindow(used: 0, resets: 0) : self
    }

    /// How much of its ring or bar is filled, from 0 to 1.
    var fraction: Double { Double(min(max(used, 0), 100)) / 100 }

    /// Quiet, warm from 75% and red from 90%, as the desktop's.
    var level: ContextFill.Level {
        used >= 90 ? .bad : used >= 75 ? .warn : .quiet
    }

    /// How much is used and when it resets, a time within a day and a weekday after:
    /// "42% · 15:30", "78% · Mon".
    func words(now: Int, calendar: Calendar = .current) -> String {
        let used = "\(max(self.used, 0))%"
        guard resets > 0 else { return used }
        let at = Date(timeIntervalSince1970: Double(resets) / 1000)
        let f = DateFormatter()
        f.calendar = calendar
        f.timeZone = calendar.timeZone
        f.locale = Locale(identifier: "en_GB")
        f.dateFormat = resets - now < 24 * 60 * 60 * 1000 ? "HH:mm" : "EEE"
        return "\(used) · \(f.string(from: at))"
    }
}

/// What an agent used, as `agent.summary` gives it: its tokens today and this month, and
/// this month's by model, most first.
struct AgentUsage: Equatable, Sendable {
    var agent: String
    var today: Int
    var month: Int
    var models: [ModelTokens]

    struct ModelTokens: Equatable, Sendable, Identifiable {
        var id: String { model }
        var model: String
        var name: String
        var tokens: Int
        /// One of the agent's chats was moved onto it (docs/agents-that-do-things.md,
        /// "A model fallback").
        var fallback: Bool
    }

    static func of(agent: String, _ v: JSON) -> AgentUsage {
        AgentUsage(agent: agent, today: v["tokens_today"].int ?? 0, month: v["tokens_month"].int ?? 0, models: v["models_month"].array.map {
            ModelTokens(model: $0["model"].text, name: $0["name"].text.isEmpty ? "Earlier" : $0["name"].text, tokens: $0["tokens"].int ?? 0, fallback: $0["fallback"].bool ?? false)
        }.filter { $0.tokens > 0 })
    }

    /// One model's part of the month's bar: its name, tokens, share (0 to 1) and colour, a
    /// thread colour's name, `warn` for a model its chats were moved onto, or `grey` for
    /// Earlier.
    struct Share: Equatable, Sendable, Identifiable {
        var id: String { name }
        var name: String
        var tokens: Int
        var share: Double
        var color: String
    }

    /// The thread colours the bar gives models in turn, most used first.
    static let colors = ["periwinkle", "mint", "pink", "sky", "lavender", "teal", "gold", "plum"]

    /// The month's bar, most used first, as desktop/src/model.rs's `model_split`: none
    /// while its tokens are on one model or none.
    var split: [Share] {
        let used = models.filter { $0.tokens > 0 }.sorted { $0.tokens > $1.tokens }
        guard used.count >= 2 else { return [] }
        let total = Double(used.reduce(0) { $0 + $1.tokens })
        var next = 0
        return used.map { m in
            let color: String
            if m.fallback {
                color = "warn"
            } else if m.model.isEmpty {
                color = "grey"
            } else {
                color = AgentUsage.colors[next % AgentUsage.colors.count]
                next += 1
            }
            return Share(name: m.name, tokens: m.tokens, share: Double(m.tokens) / total, color: color)
        }
    }
}

extension Model {
    /// The limits of the plan the open chat runs on: its agent's program's, or in a group
    /// chat the program of the member the ring is for.
    var shownLimits: PlanLimits? {
        let who = context?.agent ?? selected
        guard let program = who.flatMap({ agent($0) })?.program else { return nil }
        return limits[program]
    }

    /// Asks for what an agent used (`agent.summary`).
    func askAgentUsage(_ agent: String) -> JSON {
        ["t": "cmd", "id": JSON(id("app.agent_summary:\(agent)")), "name": "agent.summary", "args": ["agent": JSON(agent)]]
    }

    /// `agent.summary`'s answer, whose id is app.agent_summary:AGENT_N. Whether it was one.
    func agentUsageCame(_ f: JSON) -> Bool {
        let id = f["id"].text
        guard id.hasPrefix("app.agent_summary:") else { return false }
        var agent = String(id.dropFirst("app.agent_summary:".count))
        if let cut = agent.lastIndex(of: "_") { agent = String(agent[..<cut]) }
        if f["error"].isNull {
            agentUsage = AgentUsage.of(agent: agent, f["value"])
            agentSecrets = AgentSecrets.of(agent: agent, f["value"])
        }
        return true
    }

    /// The programs' limits from `acp.list`, and one program's from `limits.updated`.
    func limitsCame(programs: [JSON]) {
        var all: [String: PlanLimits] = [:]
        for p in programs {
            if let l = PlanLimits.of(p["limits"]) { all[p["name"].text] = l }
        }
        limits = all
    }

    func limitsUpdated(_ f: JSON) {
        limits[f["program"].text] = PlanLimits.of(f["limits"])
    }
}
