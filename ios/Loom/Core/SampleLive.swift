import Foundation

// The sample core's live views (protocol.md, "Live views"), with `-liveViews` at launch:
// the Builder showing Calcite's Phase 6 as a live dashboard, which updates every few
// seconds, as an instance's script would, from SampleLive.json (the views
// tests/weft/live_trees.calx makes on an instance, a moment of the phase each); and two
// more in the list beside the routines, one paused after its failures and one ended. It
// answers `live.list` and the `live.*` commands as the instance does, changing the badge
// and saying so with `live.changed`.
//
// `-liveViews follow` or `-liveViews header` places the dashboard so, and `-liveState
// failed`, `paused` or `ended` starts it so; `-liveStill` holds it on its first moment,
// for screenshots of "updated 2 min ago".

/// One sample live view, as the instance keeps it.
struct SampleLiveView: Sendable {
    var id: String
    var view: String
    var message: String
    var conversation: String
    var title: String
    var agent: String
    var agentName: String
    var does: String
    var state = "live"
    var placement = "inline"
    var every = 1
    var until = 0
    var count = 0
    var updated = 0
    var failed = 0
    var failures = 0
    var error = ""
    var ended = 0
    var why = ""
    var summary = ""
    var started = 0
    /// Which moment of the phase its view shows.
    var moment = 0

    /// Its badge, as its view's `live` keeps it.
    func badge() -> JSON {
        var b: [String: JSON] = [
            "id": JSON(id), "state": JSON(state), "kind": "script", "every": JSON(every), "until": JSON(until), "reply": false,
            "count": JSON(count), "turns": 0, "placement": JSON(placement), "runs": JSON(every == 1 ? "A script, every minute" : "A script, every \(every) min"),
            "ends": JSON(state == "ended" ? "ended" : "until \(clock(until))"),
        ]
        if updated > 0 { b["updated"] = JSON(updated) }
        if failed > 0 { b["failed"] = JSON(failed) }
        if failures > 0 { b["failures"] = JSON(failures) }
        if !error.isEmpty { b["error"] = JSON(error) }
        if ended > 0 { b["ended"] = JSON(ended) }
        if !why.isEmpty { b["why"] = JSON(why) }
        if !summary.isEmpty { b["summary"] = JSON(summary) }
        return .object(b)
    }

    /// As `live.list` and `live.changed` give it.
    func entry() -> JSON {
        guard case .object(var o) = badge() else { return .null }
        o["view"] = JSON(view)
        o["message"] = JSON(message)
        o["conversation"] = JSON(conversation)
        o["title"] = JSON(title)
        o["agent"] = JSON(agent)
        o["agent_name"] = JSON(agentName)
        o["does"] = JSON(does)
        o["on"] = ""
        // Its next update: a minute after its last, or in a moment once that's passed.
        let next = max((updated > 0 ? updated : Sample.now()) + every * 60_000, Sample.now() + 40_000)
        o["next"] = JSON(state == "live" ? next : 0)
        o["started"] = JSON(started)
        o["tokens"] = 0
        o["turns_most"] = 24
        o["updates"] = 0
        return .object(o)
    }
}

/// What the sample keeps of its live views.
struct SampleLive: Sendable {
    var views: [SampleLiveView] = []
    /// Whether the dashboard updates by itself.
    var ticking = false
}

extension Sample {
    /// The dashboard at each moment of the phase, as the instance drew it.
    static let liveMoments: [JSON] = {
        guard let url = Bundle.main.url(forResource: "SampleLive", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let all = try? JSON(parsing: data)
        else { return [] }
        return all.array
    }()

    /// Its script, as its page shows it.
    static let liveScript = """
    const { tasks } = await mcp.acta.list_tasks({ board: "aaen-studios/calcite", query: "Phase 6" })
    const t = await mcp.t3_vps.t3_thread_read({ threadId: "th_p6" })
    const n = (s) => tasks.filter((c) => c.status === s).length
    return {
      stats: [{ done: n("done"), going: n("in_progress") + n("review"), waiting: n("todo"), runs: t.recentRuns.length }],
      cards: tasks.map((c) => ({ title: c.title.replace("Phase 6: ", ""), state: c.status, meta: c.id })),
      summary: `${n("done")} of ${tasks.length} done`,
    }
    """

    /// 22:00 today on the phone's clock, or two hours on once that's near.
    static func tonight() -> Int {
        let cal = Calendar.current
        let ten = cal.date(bySettingHour: 22, minute: 0, second: 0, of: .now) ?? .now
        let ms = Int(ten.timeIntervalSince1970 * 1000)
        return ms - now() > 30 * 60_000 ? ms : now() + 2 * 3_600_000
    }

    /// The live views `-liveViews` starts with: the Builder's Phase 6, placed and in the
    /// state the launch asks, Scribe's release queue paused after its failures, and the
    /// Builder's build steps, ended this morning.
    static func liveViews(placement: String, state: String) -> [SampleLiveView] {
        let now = now()
        var phase = SampleLiveView(id: "rt_live_1", view: "phase6", message: "msg_live_view", conversation: "c_1", title: "Calcite · Phase 6", agent: "a_1", agentName: "Builder", does: liveScript)
        phase.placement = placement
        phase.until = tonight()
        phase.count = 47
        phase.started = now - 3 * 3_600_000
        phase.updated = now - 2 * 60_000 - 5_000
        phase.summary = "1 of 5 done"
        switch state {
        case "failed":
            phase.failed = now - 60_000
            phase.failures = 1
            phase.error = "The script threw: board aaen-studios/calcite didn't answer (502)"
            phase.updated = now - 4 * 60_000
        case "paused":
            phase.state = "paused"
            phase.why = "It failed 3 updates in a row."
            phase.failures = 3
            phase.failed = now - 60_000
            phase.error = "The script threw: board aaen-studios/calcite didn't answer (502)"
        case "ended":
            phase.state = "ended"
            phase.ended = now - 60_000
            phase.why = "Its time was up."
            phase.count = 48
        default:
            break
        }
        var queue = SampleLiveView(id: "rt_live_2", view: "queue", message: "msg_live_queue", conversation: "c_2", title: "Release queue", agent: "a_2", agentName: "Scribe", does: "const q = await mcp.github.list_pull_requests({ repo: \"aaen-studios/loom\", state: \"open\" })\nreturn { prs: q.map((p) => ({ title: p.title, state: p.checks })) }")
        queue.state = "paused"
        queue.every = 5
        queue.until = tonight()
        queue.count = 12
        queue.started = now - 2 * 3_600_000
        queue.updated = now - 40 * 60_000
        queue.failed = now - 25 * 60_000
        queue.failures = 3
        queue.error = "The script threw: github didn't answer in 30 seconds"
        queue.why = "It failed 3 updates in a row."
        var steps = SampleLiveView(id: "rt_live_3", view: "steps", message: "msg_live_steps", conversation: "c_1", title: "Build steps", agent: "a_1", agentName: "Builder", does: "return { steps: await mcp.t3_vps.t3_thread_read({ threadId: \"th_build\" }).steps }")
        steps.state = "ended"
        steps.every = 1
        let cal = Calendar.current
        let morning = cal.date(bySettingHour: 11, minute: 40, second: 0, of: .now).map { Int($0.timeIntervalSince1970 * 1000) } ?? now
        steps.ended = min(morning, now - 60_000)
        steps.until = steps.ended
        steps.count = 31
        steps.why = "Its time was up."
        steps.started = steps.ended - 3_600_000
        return [phase, queue, steps]
    }

    /// The Builder's turn that shows the dashboard, and with it placed `follow` or
    /// `header`, the chat going on after it.
    static func liveTurns(_ phase: SampleLiveView) -> [JSON] {
        let at = now() - 3 * 3_600_000
        var out: [JSON] = [
            ["id": "msg_live_ask", "conversation": "c_1", "role": "person", "from": "d_4", "at": JSON(at),
             "blocks": [["kind": "text", "text": "How's Phase 6 going? Keep an eye on it until tonight."]]],
            ["id": "msg_live_view", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_live_1", "at": JSON(at + 5_000),
             "blocks": [["kind": "text", "text": JSON("Here's Phase 6. It keeps itself up to date every minute until \(clock(phase.until)).")], ["kind": "view", "view": liveView(phase)]]],
        ]
        if phase.placement != "inline" {
            out += [
                ["id": "msg_live_more_ask", "conversation": "c_1", "role": "person", "from": "d_4", "at": JSON(at + 3_600_000),
                 "blocks": [["kind": "text", "text": "Can you also pull last night's bench numbers?"]]],
                ["id": "msg_live_more", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_live_2", "at": JSON(at + 3_605_000),
                 "blocks": [["kind": "text", "text": "Last night's bench on the Deck: 58 fps median, 41 at the 1% low, both up from Tuesday."]]],
            ]
        }
        return out
    }

    /// The dashboard's view as its message keeps it: the moment it shows, with its badge.
    static func liveView(_ v: SampleLiveView) -> JSON {
        guard !liveMoments.isEmpty, case .object(var o) = liveMoments[v.moment % liveMoments.count] else { return .null }
        o["rev"] = JSON(v.count + 1)
        o["live"] = v.badge()
        return .object(o)
    }
}

extension SampleCore {
    /// What `-liveViews` adds at launch: the views, the dashboard's turn, and its updates.
    func startLiveViews(_ args: [String]) {
        guard let i = args.firstIndex(of: "-liveViews") else { return }
        let placement = i + 1 < args.count && ["follow", "header", "inline"].contains(args[i + 1]) ? args[i + 1] : "inline"
        let state = args.firstIndex(of: "-liveState").flatMap { $0 + 1 < args.count ? args[$0 + 1] : nil } ?? "live"
        liveViews.views = Sample.liveViews(placement: placement, state: state)
        messages["c_1", default: []] += Sample.liveTurns(liveViews.views[0])
        liveViews.ticking = state == "live" && !args.contains("-liveStill")
        if liveViews.ticking { liveTick(after: 6) }
    }

    /// The dashboard's next update in `seconds`: "updating" for a moment, then the phase's
    /// next moment in its view and its badge, as a script's run would leave them.
    private func liveTick(after seconds: Double) {
        later(seconds) { [self] in
            guard liveViews.ticking else { return }
            guard let v = liveViews.views.first, v.state == "live" else {
                // Paused or ended: it goes on once it's resumed or renewed.
                liveViews.ticking = false
                return
            }
            liveUpdate(0)
            liveTick(after: 8)
        }
    }

    /// An update of live view `n`: its `live` frame, then its view and badge changed.
    private func liveUpdate(_ n: Int) {
        let v = liveViews.views[n]
        tell(["t": "live", "id": JSON(v.id), "conversation": JSON(v.conversation), "message": JSON(v.message), "view": JSON(v.view), "updating": true])
        later(1.6) { [self] in
            guard liveViews.views[n].state == "live" else { return }
            liveViews.views[n].moment += 1
            liveViews.views[n].count += 1
            liveViews.views[n].updated = Sample.now()
            liveViews.views[n].failures = 0
            liveViews.views[n].failed = 0
            liveViews.views[n].error = ""
            let done = [1, 2, 2, 3, 3, 4][liveViews.views[n].moment % 6]
            liveViews.views[n].summary = "\(done) of 5 done"
            liveSaved(n)
        }
    }

    /// Live view `n` as it is now: its message changed, and `live.changed`.
    private func liveSaved(_ n: Int) {
        let v = liveViews.views[n]
        if let i = messages[v.conversation]?.firstIndex(where: { $0["id"].text == v.message }), case .object(var m) = messages[v.conversation]![i] {
            m["blocks"] = .array(m["blocks"]?.array.map { b in
                guard b["kind"] == "view", b["view"]["id"].text == v.view else { return b }
                return ["kind": "view", "view": Sample.liveView(v)]
            } ?? [])
            event("message.updated", ["conversation": JSON(v.conversation), "message": .object(m)])
        }
        event("live.changed", ["live": v.entry()])
    }

    /// `live.list` and the `live.*` commands, as the instance answers them.
    func liveViewCmd(_ f: JSON) -> Bool {
        let name = f["name"].text
        guard name.hasPrefix("live.") else { return false }
        func ok(_ value: JSON) { tell(["t": "result", "id": f["id"], "ok": true, "value": value]) }
        func refuse(_ code: String, _ why: String) {
            tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": JSON(code), "message": JSON(why)]])
        }
        if name == "live.list" {
            ok(["lives": .array(liveViews.views.map { $0.entry() })])
            return true
        }
        guard let n = liveViews.views.firstIndex(where: { $0.id == f["args"]["id"].text || $0.view == f["args"]["id"].text }) else {
            refuse("not_found", "There's no live view \(f["args"]["id"].text).")
            return true
        }
        let now = Sample.now()
        var v = liveViews.views[n]
        switch name {
        case "live.stop":
            if v.state == "ended" { refuse("not_live", "It has ended already."); return true }
            v.state = "ended"
            v.ended = now
            v.why = "Your person stopped it."
        case "live.pause":
            if v.state != "live" { refuse("not_live", "It isn't live."); return true }
            v.state = "paused"
            v.why = "Paused."
        case "live.resume":
            if v.state == "ended" { refuse("not_live", "It has ended: renew starts it again."); return true }
            if v.state == "live" { refuse("live", "It's live already."); return true }
            if v.until <= now { refuse("not_live", "Its time is up: renew it."); return true }
            v.state = "live"
            v.failures = 0
            v.why = ""
        case "live.renew":
            v.until = max(v.state == "ended" ? now : v.until, now) + 2 * 3_600_000
            v.state = "live"
            v.failures = 0
            v.ended = 0
            v.why = ""
        case "live.run":
            if v.state != "live" { refuse("not_live", "It isn't live: resume or renew it first."); return true }
            liveUpdate(n)
            ok(["live": v.entry()])
            return true
        default:
            refuse("unknown_command", "There's no command \(name).")
            return true
        }
        liveViews.views[n] = v
        liveSaved(n)
        ok(["live": v.entry()])
        // The dashboard goes on updating once it's live again.
        if n == 0 && v.state == "live" && !liveViews.ticking {
            liveViews.ticking = true
            liveTick(after: 4)
        }
        return true
    }
}
