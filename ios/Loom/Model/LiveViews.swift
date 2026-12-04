import Foundation

// Live views on the phone (protocol.md, "Live views"; docs/weft.md, "Live views"): a view kept
// up to date for a while by a script, its agent or events, which the instance runs. The
// app draws its badge, the line under it, where it shows (in its message, following the
// chat at its end, or pinned under the chat's header), and the list beside the routines,
// and sends what Update now, Renew, Pause, Resume and Stop ask for. Not to be confused
// with live mode (Live.swift), voice's, whose frames are the core's own.

/// One of the person's live views, as `live.list` and `live.changed` give it: its badge,
/// where it is, whose it is and what it runs.
struct LiveEntry: Identifiable, Equatable, Sendable {
    var badge: LiveBadge
    var view: String
    var message: String
    var conversation: String
    var title: String
    var agent: String
    var agentName: String
    /// Its script, or its prompt, cut at 4,000 bytes.
    var does: String
    /// What it updates on, in words.
    var on: String
    /// When it next updates, 0 for none.
    var next: Int
    var started: Int
    var tokens: Int
    var turnsMost: Int
    /// The updates it ends after, 0 for none.
    var updates: Int

    var id: String { badge.id }

    init?(_ v: JSON) {
        guard let badge = LiveBadge(v) else { return nil }
        self.badge = badge
        view = v["view"].text
        message = v["message"].text
        conversation = v["conversation"].text
        title = v["title"].text
        agent = v["agent"].text
        agentName = v["agent_name"].text
        does = v["does"].text
        on = v["on"].text
        next = v["next"].int ?? 0
        started = v["started"].int ?? 0
        tokens = v["tokens"].int ?? 0
        turnsMost = v["turns_most"].int ?? 0
        updates = v["updates"].int ?? 0
    }

    /// Its view, as `WeftState.key` names it.
    var key: String { WeftState.key(message, view) }
}

/// What's in a live view's menu, its ⋯ and the view's long press, and the commands they
/// send.
enum LiveItem: Equatable, Sendable {
    /// Why its last update failed, as the menu's first row, which does nothing.
    case error(String)
    case update, renew, pause, resume, stop

    var title: String {
        switch self {
        case .error(let why): why
        case .update: "Update now"
        case .renew: "Renew"
        case .pause: "Pause"
        case .resume: "Resume"
        case .stop: "Stop"
        }
    }

    var icon: String {
        switch self {
        case .error: "exclamationmark.triangle"
        case .update: "arrow.clockwise"
        case .renew: "arrow.triangle.2.circlepath"
        case .pause: "pause"
        case .resume: "play"
        case .stop: "stop"
        }
    }

    var destructive: Bool { self == .stop }

    /// The command it sends (protocol.md, `live.*`), none for the error's row.
    var command: String? {
        switch self {
        case .error: nil
        case .update: "live.run"
        case .renew: "live.renew"
        case .pause: "live.pause"
        case .resume: "live.resume"
        case .stop: "live.stop"
        }
    }

    /// What a live view with `badge` offers at `now`, in order, nil being a line between
    /// two groups: the last failure's why first while it fails; live, Update now, Renew,
    /// Pause and Stop; paused, Renew, Resume while its time isn't up (the instance refuses
    /// it then), and Stop; ended, Renew alone.
    static func items(_ b: LiveBadge, now: Date = .now) -> [LiveItem?] {
        var out: [LiveItem?] = []
        if !b.isEnded, b.failures > 0, !b.error.isEmpty { out += [.error(b.error), nil] }
        if b.isEnded { return out + [.renew] }
        if b.isPaused {
            out.append(.renew)
            if !timeUp(b, now) { out.append(.resume) }
            return out + [nil, .stop]
        }
        return out + [.update, .renew, .pause, nil, .stop]
    }

    /// The buttons the header's sheet and the list's page have: Renew, Pause or Resume,
    /// and Stop, as the menu has them.
    static func buttons(_ b: LiveBadge, now: Date = .now) -> [LiveItem] {
        items(b, now: now).compactMap { $0 }.filter { $0 != .update && $0.command != nil }
    }
}

/// Whether a live view's time is up: past its `until`.
func timeUp(_ b: LiveBadge, _ now: Date) -> Bool {
    b.until > 0 && Double(b.until) <= now.timeIntervalSince1970 * 1000
}

/// How a live view's thread mark moves: waving gently while live, faster while updating,
/// and lying flat while paused or ended.
enum LiveMotion: Equatable, Sendable {
    case live, updating, still
}

/// The line under a live view: its words, a part each, joined by " · ", whether they say
/// an update failed (a warning in place of its mark, and that part in the warning's
/// colour), and how its mark moves.
struct LiveWords: Equatable, Sendable {
    var parts: [String]
    /// The part that says an update failed, by its index.
    var failedAt: Int?
    var motion: LiveMotion

    var text: String { parts.joined(separator: " · ") }
    var failed: Bool { failedAt != nil }
}

/// What a live view's line says at `now`, as the desktop's does: "Live · updated 2 min
/// ago · until 22:00", "Live · updating… · until 22:00", "Live · couldn't update at 14:05
/// · showing 14:02 · until 22:00", "Paused · it failed 3 updates in a row · showing
/// 14:02", "Ended at 22:00 · 48 updates" or "Ended · you stopped it". Times on the
/// person's clock (`calendar`).
func liveWords(_ b: LiveBadge, updating: Bool, now: Date = .now, calendar: Calendar = .current) -> LiveWords {
    var parts: [String] = []
    if b.isEnded {
        if let why = whyWords(b.why), !endsOnItsOwn(b.why) {
            return LiveWords(parts: ["Ended", why], motion: .still)
        }
        parts.append(b.ended > 0 ? "Ended at \(clock(b.ended, calendar))" : "Ended")
        if b.count > 0 { parts.append(updatesWords(b.count)) }
        return LiveWords(parts: parts, motion: .still)
    }
    if b.isPaused {
        parts.append("Paused")
        if let why = whyWords(b.why) {
            parts.append(why)
            if b.updated > 0 { parts.append("showing \(clock(b.updated, calendar))") }
        } else {
            if b.updated > 0 { parts.append("updated \(clock(b.updated, calendar))") }
            if !timeUp(b, now) && !b.ends.isEmpty { parts.append(b.ends) }
        }
        return LiveWords(parts: parts, motion: .still)
    }
    parts.append("Live")
    var failedAt: Int?
    if updating {
        parts.append("updating…")
    } else if b.failures > 0 && b.failed > 0 {
        failedAt = parts.count
        parts.append("couldn't update at \(clock(b.failed, calendar))")
        if b.updated > 0 { parts.append("showing \(clock(b.updated, calendar))") }
    } else if b.updated > 0 {
        parts.append("updated \(ago(b.updated, now: now, calendar: calendar))")
    }
    if !b.ends.isEmpty { parts.append(b.ends) }
    return LiveWords(parts: parts, failedAt: failedAt, motion: updating ? .updating : .live)
}

/// The instance's why, as the line says it after a "·": a small letter first, no full
/// stop, "you" for "Your person", and what to do left off ("Renew it to go on."). None
/// for none, or for a pause the person asked for, which "Paused" says already.
func whyWords(_ why: String) -> String? {
    var w = why.trimmingCharacters(in: .whitespacesAndNewlines)
    if w.isEmpty || w == "Paused." { return nil }
    if let cut = w.range(of: ". Renew it") { w = String(w[..<cut.lowerBound]) }
    if w.hasPrefix("Your person ") { w = "You " + w.dropFirst("Your person ".count) }
    if w.hasSuffix(".") { w.removeLast() }
    guard let first = w.first else { return nil }
    return first.lowercased() + w.dropFirst()
}

/// Whether a live view ended as it was meant to, at its time or after its updates,
/// which its line says by when and how many rather than why.
private func endsOnItsOwn(_ why: String) -> Bool {
    why.hasPrefix("Its time was up") || why.hasPrefix("It made all its updates")
}

/// "1 update", "48 updates".
func updatesWords(_ n: Int) -> String {
    n == 1 ? "1 update" : "\(n) updates"
}

/// A time on the person's clock, "14:02".
func clock(_ ms: Int, _ calendar: Calendar = .current) -> String {
    let f = DateFormatter()
    f.locale = Locale(identifier: "en_US_POSIX")
    f.calendar = calendar
    f.timeZone = calendar.timeZone
    f.dateFormat = "HH:mm"
    return f.string(from: Date(timeIntervalSince1970: Double(ms) / 1000))
}

/// How long ago an update was: "just now" under a minute, "2 min ago" under an hour, and
/// its time after that.
func ago(_ ms: Int, now: Date, calendar: Calendar = .current) -> String {
    let s = now.timeIntervalSince1970 - Double(ms) / 1000
    if s < 60 { return "just now" }
    if s < 3600 { return "\(Int(s / 60)) min ago" }
    return clock(ms, calendar)
}

/// The line under a live view's title in the list beside the routines: "Casper · until
/// 22:00", "Juniper · paused · it failed 3 updates in a row", "Casper · ended at 11:40".
func liveRowLine(_ e: LiveEntry, now: Date = .now, calendar: Calendar = .current) -> String {
    let b = e.badge
    var parts = [e.agentName.isEmpty ? e.agent : e.agentName]
    if b.isEnded {
        parts.append(b.ended > 0 ? "ended at \(clock(b.ended, calendar))" : "ended")
    } else if b.isPaused {
        parts.append("paused")
        if let why = whyWords(b.why) { parts.append(why) }
    } else if b.failures > 0 && b.failed > 0 {
        parts.append("couldn't update at \(clock(b.failed, calendar))")
    } else if !b.ends.isEmpty {
        parts.append(b.ends)
    } else if !b.runs.isEmpty {
        parts.append(b.runs.prefix(1).lowercased() + b.runs.dropFirst())
    }
    return parts.filter { !$0.isEmpty }.joined(separator: " · ")
}

/// Its page's So far: "48 updates · next at 14:05".
func liveSoFar(_ e: LiveEntry, now: Date = .now, calendar: Calendar = .current) -> String {
    var parts = [updatesWords(e.badge.count)]
    if e.badge.isLive && e.next > 0 { parts.append(nextWords(e.next, now: now, calendar: calendar)) }
    return parts.joined(separator: " · ")
}

/// Where a live view is drawn in its chat.
enum LivePlacement: Equatable, Sendable {
    /// After the chat's newest message, as its last item.
    case follow
    /// In the bar under the chat's navigation bar, opening in a sheet.
    case header
}

/// Where the open chat's live views that leave their messages go (`Model.livePlaces`):
/// those following the chat at its end, in the order of their messages, the one pinned
/// under its header, and where each that left its message went, by "message view".
struct LivePlaces: Equatable, Sendable {
    struct Spot: Equatable, Sendable {
        var message: String
        var view: WeftView
        var key: String { WeftState.key(message, view.id) }
    }

    var follow: [Spot] = []
    var header: Spot?
    var moved: [String: LivePlacement] = [:]
}

/// The model's side of live views: the newest badge of each, which `live.changed`, the
/// messages' events and the commands' answers bring in the order they come; the views
/// updating now; and the list beside the routines.
struct LiveViewsState: Sendable {
    /// The newest badge of each live view, by its routine's id.
    var badges: [String: LiveBadge] = [:]
    /// The views an update is running for now, as "message view": from a `live` frame
    /// until the next `live.changed` or change of the view.
    var updating: Set<String> = []
    /// The person's live views, newest first, from `live.list`, kept up to date by
    /// `live.changed`; nil until it answers.
    var list: [LiveEntry]?
    /// Whether the list is wanted, as Settings › Routines is open: asked again after
    /// a reconnect.
    var wanted = false
    var listAsk = ""
    /// A view to show once its chat opens from the list's Show in chat, as "message view".
    var reveal: String?
}

extension Model {
    /// The newest badge of view `v`: what `live.changed` or an event last said of it, or
    /// what the view itself keeps. None for a view that isn't live.
    func liveBadge(_ v: WeftView) -> LiveBadge? {
        guard let own = v.live else { return nil }
        return liveViews.badges[own.id] ?? own
    }

    /// Whether an update is running for view `view` of message `message`.
    func liveUpdating(_ message: String, _ view: String) -> Bool {
        liveViews.updating.contains(WeftState.key(message, view))
    }

    /// Where the live views among `messages` (the open chat's, as `shown` gives them) are
    /// drawn: each placed `follow` that's live or paused at the chat's end, and the newest
    /// placed `header` that's live or paused in the bar under its header. The rest, and one
    /// that ended, stay in their messages, so each is drawn once. Only kept messages', so a
    /// reply still being written keeps its view in place until it's done.
    func livePlaces(_ messages: [Message]) -> LivePlaces {
        var out = LivePlaces()
        var headers: [LivePlaces.Spot] = []
        for m in messages where !m.live && !m.queued && !m.deleted {
            for b in m.blocks {
                guard let v = b.view, let badge = liveBadge(v), !badge.isEnded else { continue }
                let spot = LivePlaces.Spot(message: m.id, view: v)
                switch badge.placement {
                case "follow":
                    out.follow.append(spot)
                    out.moved[spot.key] = .follow
                case "header":
                    headers.append(spot)
                default:
                    break
                }
            }
        }
        if let newest = headers.last {
            out.header = newest
            out.moved[newest.key] = .header
        }
        return out
    }

    // MARK: Frames

    /// `{"t": "live", …, "updating": true}`: an update started for a view.
    func liveUpdatingFrame(_ f: JSON) {
        guard f["updating"].bool == true else { return }
        liveViews.updating.insert(WeftState.key(f["message"].text, f["view"].text))
    }

    /// `live.changed`: a live view made, changed, updated, failed, paused, resumed,
    /// renewed or ended. Its badge is the newest, its update is over, and the list has it.
    /// A command's answer says how it stands too, but Update now's comes as its update
    /// starts, so an answer (`over` false) leaves it updating.
    func liveChanged(_ live: JSON, over: Bool = true) {
        guard let e = LiveEntry(live) else { return }
        liveViews.badges[e.id] = e.badge
        if over || !e.badge.isLive { liveViews.updating.remove(e.key) }
        if var list = liveViews.list {
            if let i = list.firstIndex(where: { $0.id == e.id }) {
                list[i] = e
            } else {
                list.insert(e, at: 0)
            }
            liveViews.list = list
        }
    }

    /// A message stored or changed, as its event brings it: the badges of its live views,
    /// in the order the events come, and their updates over.
    func liveMessage(_ m: JSON) {
        let message = m["id"].text
        for b in m["blocks"].array where b["kind"].text == "view" {
            let v = b["view"]
            liveViews.updating.remove(WeftState.key(message, v["id"].text))
            if let badge = LiveBadge(v["live"]) { liveViews.badges[badge.id] = badge }
        }
    }

    /// A view changed (`view.changed`): an update running for it is over.
    func liveViewChanged(_ f: JSON) {
        liveViews.updating.remove(WeftState.key(f["message"].text, f["view"].text))
    }

    /// The connection went or came back: updates said to be running may have ended
    /// meanwhile, and what catching up brought came without its events, so the messages
    /// say again how each stands, and the list is asked again while it's wanted.
    func liveSynced() {
        liveViews.badges = [:]
        liveViews.updating = []
        if liveViews.wanted { pending.append(askLiveList()) }
    }

    func liveLost() {
        liveViews.updating = []
    }

    // MARK: What the app sends

    /// Asks for the person's live views, for the list beside the routines, and keeps it
    /// up to date from here on.
    func loadLiveViews() -> JSON {
        liveViews.wanted = true
        return askLiveList()
    }

    private func askLiveList() -> JSON {
        liveViews.listAsk = id("app.live_list")
        return ["t": "cmd", "id": JSON(liveViews.listAsk), "name": "live.list", "args": [:]]
    }

    /// What `item` sends for the live view with routine `id`, none for the error's row.
    func liveCommand(_ item: LiveItem, _ id: String) -> JSON? {
        guard let name = item.command else { return nil }
        return ["t": "cmd", "id": JSON(self.id("app.live_cmd")), "name": JSON(name), "args": ["id": JSON(id)]]
    }

    /// The live view `e` opened in its chat from the list's Show in chat: its agent's
    /// chat, or its group chat, at its message, and the view shown there.
    func showLiveInChat(_ e: LiveEntry) {
        let room = conversations.first { $0.id == e.conversation && $0.room != nil }
        liveViews.reveal = e.key
        if room != nil {
            openAgent = "room:" + e.conversation
            jumpTo = e.message
        } else {
            openAsked(agent: e.agent, message: e.message)
            openAgent = e.agent
        }
    }

    /// The answers to `live.list` and the `live.*` commands. Gives whether it was one.
    func liveResult(_ f: JSON) -> Bool {
        let id = f["id"].text
        let error = f["error"].isNull ? nil : f["error"]["message"].string ?? f["error"]["code"].text
        if id.hasPrefix("app.live_list") {
            guard id == liveViews.listAsk, error == nil else { return true }
            liveViews.list = f["value"]["lives"].array.compactMap(LiveEntry.init)
            for e in liveViews.list ?? [] { liveViews.badges[e.id] = e.badge }
            return true
        }
        if id.hasPrefix("app.live_cmd") {
            if let error {
                notice = error
            } else if case .object = f["value"]["live"] {
                liveChanged(f["value"]["live"], over: false)
            }
            return true
        }
        return false
    }
}
