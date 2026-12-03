import Foundation
import Testing
@testable import Loom

// The person's saved apps (Weft/WeftApps.swift), as desktop/src/model/weft_apps.rs has
// them: the `app` block, views open from an app changed by `app.changed` wherever they
// are, the app opened on its own and closed, what's pressed in it, and the search.

private func words(_ text: String) -> JSON {
    ["t": "text", "id": "n0", "runs": [["text": JSON(text)]]]
}

/// A view open from the drum machine app, with `said` as its tree.
private func appView(_ id: String, rev: Int, _ said: String) -> JSON {
    ["id": JSON(id), "v": 1, "title": "Drum machine", "width": "fill", "rev": JSON(rev), "logic": true, "tree": words(said),
     "app": ["id": "app_1", "name": "drum machine", "icon": "drum"]]
}

private func said(_ v: WeftView?) -> String { v?.tree.words ?? "" }

@MainActor
struct AppTests {
    private func opened() -> Model {
        let m = caughtUp()
        m.select("a_1")
        return m
    }

    @Test func aViewOpenFromAnAppChangesWithItEverywhere() throws {
        let m = opened()
        came(m, [
            ["id": "m_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1_795_187_000_000, "blocks": [
                ["kind": "view", "view": appView("drums", rev: 2, "102 bpm")],
                ["kind": "app", "app": ["id": "app_1", "name": "drum machine", "icon": "drum", "agent": "a_1"]]]],
            ["id": "m_2", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1_795_187_001_000, "blocks": [
                ["kind": "view", "view": appView("drums-2", rev: 2, "102 bpm")],
                ["kind": "view", "view": ["id": "other", "v": 1, "rev": 0, "tree": words("other")]]]],
        ])
        let chip = try #require(m.shown[0].blocks[1].app)
        #expect(chip.mark.id == "app_1" && chip.mark.name == "drum machine" && chip.agent == "a_1" && !chip.gone)
        #expect(m.shown[1].blocks[0].view?.app?.icon == "drum")
        // Its tree, in both replies; the other view stays.
        m.take(["t": "event", "kind": "app.changed", "seq": 2, "app": "app_1", "rev": 3, "tree": words("103 bpm"), "state": ["bpm": 103]])
        #expect(said(m.shown[0].blocks[0].view) == "103 bpm" && m.shown[0].blocks[0].view?.rev == 3)
        #expect(said(m.shown[1].blocks[0].view) == "103 bpm" && m.shown[1].blocks[0].view?.id == "drums-2")
        #expect(said(m.shown[1].blocks[1].view) == "other")
        // An older change doesn't undo a newer one.
        m.take(["t": "event", "kind": "app.changed", "seq": 3, "app": "app_1", "rev": 1, "tree": words("1 bpm")])
        #expect(said(m.shown[0].blocks[0].view) == "103 bpm")
        // All of it, as update_view changes it, keeping each one's own id.
        m.take(["t": "event", "kind": "app.changed", "seq": 4, "app": "app_1", "rev": 4, "view": appView("drums", rev: 4, "90 bpm")])
        let whole = try #require(m.shown[1].blocks[0].view)
        #expect(said(whole) == "90 bpm" && whole.id == "drums-2" && whole.rev == 4)
    }

    @Test func anAppOpensOnItsOwnAndCloses() throws {
        let m = opened()
        let list = m.loadApps()
        #expect(list["name"] == "app.list")
        m.take(["t": "result", "id": list["id"], "value": ["apps": [
            ["id": "app_1", "name": "drum machine", "icon": "drum", "title": "Drum machine", "agent": "a_1", "at": 5, "logic": true],
            ["id": "app_2", "name": "cabin list", "icon": "list", "title": "Packing for the drums gig", "agent": "a_1", "at": 6]]]])
        #expect(m.apps.list?.map(\.id) == ["app_1", "app_2"])
        // Found by its name first, then by its view's title.
        #expect(m.appsFound("DRUM").map(\.id) == ["app_1", "app_2"])
        #expect(m.appsFound("cabin").map(\.id) == ["app_2"])
        #expect(m.appsFound("  ").isEmpty)
        let open = m.openApp("app_1")
        #expect(open["name"] == "app.open" && open["args"]["app"] == "app_1")
        #expect(m.apps.shown && m.apps.view == nil)
        m.take(["t": "result", "id": open["id"], "value": [
            "app": ["id": "app_1", "name": "drum machine", "icon": "drum", "agent": "a_1"],
            "view": appView("drums", rev: 3, "102 bpm")]])
        #expect(m.apps.open?.id == "app_1" && said(m.apps.view) == "102 bpm")
        // Its changes come as app.changed, and a press goes by the app.
        m.take(["t": "event", "kind": "app.changed", "seq": 2, "app": "app_1", "rev": 4, "tree": words("103 bpm")])
        #expect(said(m.apps.view) == "103 bpm")
        let press = try #require(m.appAction(WAct(action: "event", value: ["handler": "h1", "node": "n3", "value": .null])))
        #expect(press["name"] == "view.event" && press["args"]["app"] == "app_1" && press["args"]["handler"] == "h1")
        let action = try #require(m.appAction(WAct(action: "agent", value: "more", node: "n2")))
        #expect(action["name"] == "view.action" && action["args"]["app"] == "app_1" && action["args"]["node"] == "n2")
        // A kept field goes by the app too.
        let kept = try #require(m.appAction(WAct(action: "keep", value: ["name": "boots", "value": true])))
        #expect(kept["name"] == "view.keep" && kept["args"]["app"] == "app_1" && kept["args"]["name"] == "boots" && kept["args"]["value"] == true)
        // A reply, a filter and a sort are a chat's.
        #expect(m.appAction(WAct(action: "reply", value: "yes")) == nil)
        #expect(m.appAction(WAct(action: "filter", value: .null)) == nil)
        // Gone, it's opened again once caught up; then closed.
        #expect(m.reopenApp() == nil)
        m.take(["t": "core.conn", "state": "offline", "retry_ms": 1000])
        m.take(["t": "core.conn", "state": "live"])
        m.take(["t": "synced", "seq": 9])
        let again = try #require(m.pending.last { $0["name"] == "app.open" })
        #expect(again["args"]["app"] == "app_1")
        m.take(["t": "result", "id": again["id"], "value": [
            "app": ["id": "app_1", "name": "drum machine", "icon": "drum", "agent": "a_1"],
            "view": appView("drums", rev: 4, "103 bpm")]])
        let closed = try #require(m.closeApp())
        #expect(closed["name"] == "app.close" && closed["args"]["app"] == "app_1")
        #expect(m.apps.open == nil && !m.apps.shown && m.closeApp() == nil)
        // Removed, it leaves the list.
        m.take(["t": "event", "kind": "app.removed", "seq": 10, "app": "app_1"])
        #expect(m.apps.list?.map(\.id) == ["app_2"])
    }

    @Test func anAppThatIsntThereSaysSo() {
        let m = opened()
        let open = m.openApp("nothing")
        m.take(["t": "result", "id": open["id"], "error": ["code": "not_found", "message": "There's no app nothing."]])
        #expect(m.apps.open == nil && m.apps.shown)
        #expect(m.apps.refused == "There's no app nothing.")
        // Removed while it's open, its sheet says so.
        let drums = m.openApp("app_1")
        m.take(["t": "result", "id": drums["id"], "value": [
            "app": ["id": "app_1", "name": "drum machine", "icon": "drum", "agent": "a_1"],
            "view": appView("drums", rev: 3, "102 bpm")]])
        m.take(["t": "event", "kind": "app.removed", "seq": 2, "app": "app_1"])
        #expect(m.apps.view == nil && m.apps.refused == "This app was removed.")
    }

    @Test func onlyTheAppAskedForLastOpens() {
        let m = opened()
        func answer(_ id: JSON, _ app: String) -> JSON {
            ["t": "result", "id": id, "value": ["app": ["id": JSON(app), "name": JSON(app), "icon": "drum"], "view": appView("drums", rev: 1, app)]]
        }
        let first = m.openApp("app_1")
        let second = m.openApp("app_2")
        // The first's answer, come late, is left.
        m.take(answer(first["id"], "app_1"))
        #expect(m.apps.id == "app_2" && m.apps.open == nil)
        m.take(answer(second["id"], "app_2"))
        #expect(m.apps.open?.id == "app_2")
        // Refused when it's opened again after a reconnect, it isn't asked for again.
        m.take(["t": "core.conn", "state": "offline", "retry_ms": 1000])
        m.take(["t": "core.conn", "state": "live"])
        m.take(["t": "synced", "seq": 9])
        guard let again = m.pending.last(where: { $0["name"] == "app.open" }) else {
            Issue.record("not opened again")
            return
        }
        m.take(["t": "result", "id": again["id"], "error": ["code": "bad_request", "message": "Views aren't on."]])
        #expect(m.apps.open == nil && m.reopenApp() == nil && m.apps.refused == "Views aren't on.")
    }
}
