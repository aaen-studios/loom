import Foundation
import Testing
@testable import Loom

// Live views (protocol.md, "Live views"; Model/LiveViews.swift): a view's badge as its
// `live` keeps it, the line's words in each state, the `live` frame that says an update
// is running, `live.changed`, where the chat draws one placed `follow` or `header` (once
// each), the menu's items in each state, what they send, and the list beside the routines.

private func words(_ text: String) -> JSON {
    ["t": "text", "id": "n0", "runs": [["text": JSON(text)]]]
}

/// The person's clock in the tests: UTC.
private let utc: Calendar = {
    var c = Calendar(identifier: .gregorian)
    c.timeZone = TimeZone(identifier: "UTC")!
    return c
}()

/// 3 December 2026 at `h`:`m` UTC, in Unix ms.
private func at(_ h: Int, _ m: Int, _ s: Int = 0) -> Int {
    Int(utc.date(from: DateComponents(year: 2026, month: 12, day: 3, hour: h, minute: m, second: s))!.timeIntervalSince1970 * 1000)
}

private func date(_ h: Int, _ m: Int, _ s: Int = 0) -> Date {
    Date(timeIntervalSince1970: Double(at(h, m, s)) / 1000)
}

/// A badge as the instance keeps it, with `more` over a live one's fields.
private func badge(_ more: [String: JSON] = [:]) -> JSON {
    var b: [String: JSON] = ["id": "rt_1", "state": "live", "kind": "script", "every": 1, "until": JSON(at(22, 0)), "reply": false,
                             "count": 47, "turns": 0, "placement": "inline", "runs": "A script, every minute", "ends": "until 22:00"]
    for (k, v) in more { b[k] = v }
    return .object(b)
}

private func liveBadge(_ more: [String: JSON] = [:]) throws -> LiveBadge {
    try #require(LiveBadge(badge(more)))
}

/// A view in a message with `badge` as its `live`.
private func view(_ id: String = "phase6", rev: Int = 1, said: String = "1 of 5 done", live: JSON? = nil) -> JSON {
    var v: [String: JSON] = ["id": JSON(id), "v": 1, "title": "Calcite · Phase 6", "width": "fill", "rev": JSON(rev), "tree": words(said)]
    if let live { v["live"] = live }
    return .object(v)
}

private func reply(_ id: String, _ blocks: [JSON], at: Int = 1_795_187_000_000) -> JSON {
    ["id": JSON(id), "conversation": "c_1", "role": "agent", "agent": "a_1", "at": JSON(at), "blocks": .array(blocks)]
}

private func viewBlock(_ v: JSON) -> JSON {
    ["kind": "view", "view": v]
}

/// The live view as `live.list` and `live.changed` give it.
private func entry(_ more: [String: JSON] = [:], message: String = "m_1", view: String = "phase6", title: String = "Calcite · Phase 6") -> JSON {
    guard case .object(var o) = badge(more) else { return .null }
    o["view"] = JSON(view)
    o["message"] = JSON(message)
    o["conversation"] = "c_1"
    o["title"] = JSON(title)
    o["agent"] = "a_1"
    o["agent_name"] = "Builder"
    o["does"] = "return { stats: [] }"
    o["next"] = JSON(at(14, 5))
    return .object(o)
}

@MainActor
@Suite struct LiveViewTests {
    private func opened(_ messages: [JSON]) -> Model {
        let m = caughtUp()
        m.select("a_1")
        came(m, messages)
        return m
    }

    private func shownView(_ m: Model, _ message: String = "m_1") throws -> WeftView {
        try #require(m.shown.first { $0.id == message }?.blocks.lazy.compactMap(\.view).first)
    }

    // MARK: The badge

    @Test func aViewKeepsItsBadge() throws {
        let b = try #require(WeftView(view(live: badge(["updated": JSON(at(14, 2)), "failures": 2, "failed": JSON(at(14, 3)), "error": "502", "summary": "1 of 5 done"])))?.live)
        #expect(b.id == "rt_1" && b.isLive && b.kind == "script" && b.every == 1 && b.until == at(22, 0) && b.count == 47)
        #expect(b.placement == "inline" && b.runs == "A script, every minute" && b.ends == "until 22:00")
        #expect(b.updated == at(14, 2) && b.failures == 2 && b.failed == at(14, 3) && b.error == "502" && b.summary == "1 of 5 done")
        #expect(b.ended == 0 && b.why.isEmpty)
        // A view that isn't live has none, and a badge without its routine's id isn't one.
        #expect(WeftView(view())?.live == nil)
        #expect(LiveBadge(["state": "live"]) == nil)
        // A change that brings its `live` changes it; one without keeps it.
        let v = try #require(WeftView(view(live: badge())))
        #expect(v.changed(["view": "phase6", "rev": 2, "tree": words("2 of 5")])?.live?.count == 47)
        #expect(v.changed(["view": "phase6", "rev": 2, "tree": words("2 of 5"), "live": badge(["state": "paused"])])?.live?.isPaused == true)
    }

    // MARK: Its words

    @Test func theLineSaysHowItStands() throws {
        let now = date(14, 4)
        func said(_ more: [String: JSON], updating: Bool = false, at now: Date = now) throws -> LiveWords {
            liveWords(try liveBadge(more), updating: updating, now: now, calendar: utc)
        }
        // Live, before its first update, then after one.
        #expect(try said([:]).text == "Live · until 22:00")
        #expect(try said(["updated": JSON(at(14, 2))]).text == "Live · updated 2 min ago · until 22:00")
        #expect(try said(["updated": JSON(at(14, 3, 30))]).text == "Live · updated just now · until 22:00")
        #expect(try said(["updated": JSON(at(12, 30))]).text == "Live · updated 12:30 · until 22:00")
        #expect(try said(["updated": JSON(at(14, 2)), "ends": "until your next message"]).text == "Live · updated 2 min ago · until your next message")
        #expect(try said(["updated": JSON(at(14, 2))]).motion == .live)
        // Updating.
        let updating = try said(["updated": JSON(at(14, 2))], updating: true)
        #expect(updating.text == "Live · updating… · until 22:00" && updating.motion == .updating && !updating.failed)
        // An update failed: when, and what it still shows, the failure's part marked.
        let failed = try said(["updated": JSON(at(14, 2)), "failed": JSON(at(14, 5)), "failures": 1, "error": "502"])
        #expect(failed.text == "Live · couldn't update at 14:05 · showing 14:02 · until 22:00")
        #expect(failed.failed && failed.failedAt == 1 && failed.parts[1] == "couldn't update at 14:05")
        // Paused, by its failures, by the person, and past its time.
        let paused = try said(["state": "paused", "why": "It failed 3 updates in a row.", "updated": JSON(at(14, 2)), "failures": 3, "failed": JSON(at(14, 3))])
        #expect(paused.text == "Paused · it failed 3 updates in a row · showing 14:02" && paused.motion == .still && !paused.failed)
        #expect(try said(["state": "paused", "why": "Paused.", "updated": JSON(at(14, 2))]).text == "Paused · updated 14:02 · until 22:00")
        #expect(try said(["state": "paused", "why": "Paused.", "updated": JSON(at(14, 2))], at: date(22, 30)).text == "Paused · updated 14:02")
        #expect(try said(["state": "paused", "why": "It has had its 24 turns. Renew it to go on."]).text == "Paused · it has had its 24 turns")
        // Ended at its time, or for a reason.
        let ended = try said(["state": "ended", "ends": "ended", "ended": JSON(at(22, 0)), "why": "Its time was up.", "count": 48])
        #expect(ended.text == "Ended at 22:00 · 48 updates" && ended.motion == .still)
        #expect(try said(["state": "ended", "ends": "ended", "ended": JSON(at(16, 0)), "why": "It made all its updates.", "count": 1]).text == "Ended at 16:00 · 1 update")
        #expect(try said(["state": "ended", "ends": "ended", "ended": JSON(at(15, 0)), "why": "Your person stopped it."]).text == "Ended · you stopped it")
        #expect(try said(["state": "ended", "ends": "ended", "ended": JSON(at(15, 0)), "why": "Your person wrote in the chat."]).text == "Ended · you wrote in the chat")
    }

    @Test func theListSaysWhoseAndUntilWhen() throws {
        let now = date(14, 4)
        func line(_ more: [String: JSON]) throws -> String {
            liveRowLine(try #require(LiveEntry(entry(more))), now: now, calendar: utc)
        }
        #expect(try line([:]) == "Builder · until 22:00")
        #expect(try line(["state": "paused", "why": "It failed 3 updates in a row."]) == "Builder · paused · it failed 3 updates in a row")
        #expect(try line(["state": "paused", "why": "Paused."]) == "Builder · paused")
        #expect(try line(["state": "ended", "ended": JSON(at(11, 40)), "ends": "ended"]) == "Builder · ended at 11:40")
        #expect(try line(["failures": 1, "failed": JSON(at(14, 3))]) == "Builder · couldn't update at 14:03")
        let e = try #require(LiveEntry(entry(["count": 48])))
        #expect(liveSoFar(e, now: now, calendar: utc) == "48 updates · next at 14:05")
        #expect(e.title == "Calcite · Phase 6" && e.agentName == "Builder" && e.does == "return { stats: [] }" && e.key == "m_1 phase6")
    }

    // MARK: Updating, and live.changed

    @Test func anUpdateRunsUntilItsViewOrBadgeChanges() throws {
        let m = opened([reply("m_1", [viewBlock(view(live: badge()))])])
        #expect(!m.liveUpdating("m_1", "phase6"))
        let frame: JSON = ["t": "live", "id": "rt_1", "conversation": "c_1", "message": "m_1", "view": "phase6", "updating": true]
        m.take(frame)
        #expect(m.liveUpdating("m_1", "phase6") && !m.liveUpdating("m_1", "other"))
        // The view's message changed: it's over.
        m.take(["t": "event", "kind": "message.updated", "seq": 2, "conversation": "c_1", "message": reply("m_1", [viewBlock(view(rev: 2, live: badge(["count": 48])))])])
        #expect(!m.liveUpdating("m_1", "phase6"))
        // Or live.changed, or view.changed.
        m.take(frame)
        m.take(["t": "event", "kind": "live.changed", "seq": 3, "live": entry(["count": 49])])
        #expect(!m.liveUpdating("m_1", "phase6"))
        m.take(frame)
        m.take(["t": "event", "kind": "view.changed", "seq": 4, "message": "m_1", "view": "phase6", "rev": 3, "tree": words("2 of 5 done")])
        #expect(!m.liveUpdating("m_1", "phase6"))
        // The connection going ends what it knew.
        m.take(frame)
        m.take(["t": "core.conn", "state": "offline", "retry_ms": 500])
        #expect(!m.liveUpdating("m_1", "phase6"))
        // A frame that isn't about updating, or voice's live mode's, says nothing of it.
        m.take(["t": "core.conn", "state": "live"])
        m.take(["t": "live", "id": "rt_1", "message": "m_1", "view": "phase6"])
        #expect(!m.liveUpdating("m_1", "phase6"))
        m.take(["t": "core.live", "state": "listening", "agent": "a_1", "conversation": "c_1", "started": 5])
        #expect(!m.liveUpdating("m_1", "phase6") && m.liveMode.on)
    }

    @Test func theNewestBadgeShowsWhicheverBroughtIt() throws {
        let m = opened([reply("m_1", [viewBlock(view(live: badge(["count": 47])))])])
        #expect(m.liveBadge(try shownView(m))?.count == 47)
        // live.changed comes first: its badge shows over the message's, which the cache
        // has yet to change.
        m.take(["t": "event", "kind": "live.changed", "seq": 2, "live": entry(["state": "paused", "why": "Paused."])])
        #expect(m.liveBadge(try shownView(m))?.isPaused == true)
        // Then the message's event, newer still.
        m.take(["t": "event", "kind": "message.updated", "seq": 3, "conversation": "c_1", "message": reply("m_1", [viewBlock(view(rev: 2, live: badge(["count": 48])))])])
        let b = try #require(m.liveBadge(try shownView(m)))
        #expect(b.isLive && b.count == 48)
        // Caught up again, what came meanwhile came without its events: the messages say,
        // and the chat holds the message as its event brought it.
        m.take(["t": "event", "kind": "live.changed", "seq": 4, "live": entry(["state": "ended", "ends": "ended"])])
        #expect(m.liveBadge(try shownView(m))?.isEnded == true)
        m.take(["t": "synced", "seq": 9])
        let again = try #require(m.liveBadge(try shownView(m)))
        #expect(again.isLive && again.count == 48)
    }

    // MARK: Where it shows

    @Test func followAndHeaderEachDrawOneCopy() throws {
        let m = opened([
            reply("m_1", [["kind": "text", "text": "Here's Phase 6."], viewBlock(view(live: badge(["placement": "follow"])))]),
            reply("m_2", [viewBlock(view("queue", live: badge(["id": "rt_2", "placement": "header"])))], at: 1_795_187_001_000),
            reply("m_3", [viewBlock(view("steps", live: badge(["id": "rt_3", "placement": "header"])))], at: 1_795_187_002_000),
            reply("m_4", [viewBlock(view("plain", live: badge(["id": "rt_4"])))], at: 1_795_187_003_000),
            reply("m_5", [viewBlock(view("old", live: badge(["id": "rt_5", "placement": "follow", "state": "ended", "ends": "ended"])))], at: 1_795_187_004_000),
            reply("m_6", [viewBlock(view("still", live: badge(["id": "rt_6", "placement": "follow", "state": "paused"])))], at: 1_795_187_005_000),
            reply("m_7", [viewBlock(view("not"))], at: 1_795_187_006_000),
        ])
        let p = m.livePlaces(m.shown)
        // Following: the live one and the paused one, in their messages' order; the ended
        // one is back in its message.
        #expect(p.follow.map(\.key) == ["m_1 phase6", "m_6 still"])
        // Under the header: the newest; the older one stays in its message.
        #expect(p.header?.key == "m_3 steps")
        #expect(p.moved == ["m_1 phase6": .follow, "m_6 still": .follow, "m_3 steps": .header])
        // Ended, it goes back to its message.
        m.take(["t": "event", "kind": "live.changed", "seq": 2, "live": entry(["state": "ended", "ends": "ended", "placement": "follow"])])
        #expect(m.livePlaces(m.shown).follow.map(\.key) == ["m_6 still"])
        #expect(m.livePlaces(m.shown).moved["m_1 phase6"] == nil)
    }

    // MARK: Its menu

    @Test func theMenuHasWhatEachStateCanDo() throws {
        let now = date(14, 4)
        func items(_ more: [String: JSON], at now: Date = now) throws -> [LiveItem?] {
            LiveItem.items(try liveBadge(more), now: now)
        }
        #expect(try items([:]) == [.update, .renew, .pause, nil, .stop])
        // Failing: why first, then as live.
        #expect(try items(["failures": 1, "failed": JSON(at(14, 3)), "error": "The board didn't answer (502)"]) == [.error("The board didn't answer (502)"), nil, .update, .renew, .pause, nil, .stop])
        #expect(try items(["state": "paused", "why": "Paused."]) == [.renew, .resume, nil, .stop])
        #expect(try items(["state": "paused", "why": "It failed 3 updates in a row.", "failures": 3, "error": "502"]) == [.error("502"), nil, .renew, .resume, nil, .stop])
        // Paused past its time: Resume would be refused.
        #expect(try items(["state": "paused"], at: date(22, 30)) == [.renew, nil, .stop])
        #expect(try items(["state": "ended", "ends": "ended", "failures": 2, "error": "502"]) == [.renew])
        // The sheet's and the page's buttons.
        #expect(LiveItem.buttons(try liveBadge([:]), now: now) == [.renew, .pause, .stop])
        #expect(LiveItem.buttons(try liveBadge(["state": "ended"]), now: now) == [.renew])
        // The view's long press: its own items first, then its pictures and Save as app….
        let v = try #require(WeftView(view(live: badge())))
        #expect(ViewItem.items(v, live: v.live, now: now) == [.live(.update, id: "rt_1"), .live(.renew, id: "rt_1"), .live(.pause, id: "rt_1"), nil, .live(.stop, id: "rt_1"), nil, .copyPicture, .savePicture, .saveApp])
        #expect(ViewItem.items(v) == [.copyPicture, .savePicture, .saveApp])
        #expect(ViewItem.live(.stop, id: "rt_1").destructive && ViewItem.live(.error("x"), id: "rt_1").disabled && !ViewItem.live(.renew, id: "rt_1").disabled)
    }

    @Test func eachItemSendsItsCommand() throws {
        let m = opened([reply("m_1", [viewBlock(view(live: badge()))])])
        let names: [(LiveItem, String)] = [(.update, "live.run"), (.renew, "live.renew"), (.pause, "live.pause"), (.resume, "live.resume"), (.stop, "live.stop")]
        for (item, name) in names {
            let f = try #require(m.liveCommand(item, "rt_1"))
            #expect(f["t"] == "cmd" && f["name"] == JSON(name) && f["args"] == ["id": "rt_1"])
        }
        #expect(m.liveCommand(.error("502"), "rt_1") == nil)
        // Its answer says how it stands now.
        let pause = try #require(m.liveCommand(.pause, "rt_1"))
        m.take(["t": "result", "id": pause["id"], "ok": true, "value": ["live": entry(["state": "paused", "why": "Paused."])]])
        #expect(m.liveBadge(try shownView(m))?.isPaused == true)
        // A refusal is said.
        let resume = try #require(m.liveCommand(.resume, "rt_1"))
        m.take(["t": "result", "id": resume["id"], "ok": false, "error": ["code": "not_live", "message": "Its time is up: renew it."]])
        #expect(m.notice == "Its time is up: renew it.")
        // Update now's answer comes as its update starts: it's still updating.
        m.take(["t": "live", "id": "rt_1", "conversation": "c_1", "message": "m_1", "view": "phase6", "updating": true])
        let run = try #require(m.liveCommand(.update, "rt_1"))
        m.take(["t": "result", "id": run["id"], "ok": true, "value": ["live": entry()]])
        #expect(m.liveUpdating("m_1", "phase6"))
    }

    // MARK: Beside the routines

    @Test func theListComesAndKeepsUpToDate() throws {
        let m = caughtUp()
        let ask = m.loadLiveViews()
        #expect(ask["name"] == "live.list" && m.liveViews.list == nil)
        m.take(["t": "result", "id": ask["id"], "ok": true, "value": ["lives": [
            entry(),
            entry(["id": "rt_2", "state": "paused", "why": "It failed 3 updates in a row."], message: "m_2", view: "queue", title: "Release queue"),
        ]]])
        #expect(m.liveViews.list?.map(\.id) == ["rt_1", "rt_2"])
        // A change to one, and a new one, newest first.
        m.take(["t": "event", "kind": "live.changed", "seq": 2, "live": entry(["id": "rt_2", "state": "live"], message: "m_2", view: "queue", title: "Release queue")])
        m.take(["t": "event", "kind": "live.changed", "seq": 3, "live": entry(["id": "rt_3"], message: "m_3", view: "steps", title: "Build steps")])
        #expect(m.liveViews.list?.map(\.id) == ["rt_3", "rt_1", "rt_2"])
        #expect(m.liveViews.list?.first { $0.id == "rt_2" }?.badge.isLive == true)
        // An answer to an older ask is left.
        m.take(["t": "result", "id": "app.live_list_0", "ok": true, "value": ["lives": []]])
        #expect(m.liveViews.list?.count == 3)
        // Caught up again while it's wanted, it's asked again.
        _ = m.fetches()
        m.take(["t": "synced", "seq": 9])
        #expect(m.fetches().contains { $0["name"] == "live.list" })
    }

    @Test func showInChatOpensItsChatAtIt() throws {
        let m = caughtUp()
        let e = try #require(LiveEntry(entry(message: "m_1")))
        m.showLiveInChat(e)
        #expect(m.openAgent == "a_1" && m.selected == "a_1" && m.jumpTo == "m_1" && m.liveViews.reveal == "m_1 phase6")
    }
}
