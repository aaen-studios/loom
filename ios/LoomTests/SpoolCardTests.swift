import Testing
@testable import Loom

/// The card an agent's spool_connect puts in its reply (docs/acp.md, "An agent connects a
/// spool"), as desktop/src/model/spool_card.rs reads it: what its foot says, Sign in, and
/// T3's, which is finished on a computer.
@MainActor
@Suite struct SpoolCardTests {
    /// A reply with a spool card for `entry`, as the instance stores it.
    func reply(_ state: String, entry: String = "home-assistant", said: String = "") -> JSON {
        let c: JSON = ["id": "spool_tc_9", "type": "spool_connect", "title": "Connect Home Assistant", "call": "tc_9",
                       "entry": JSON(entry), "name": "Home Assistant", "server": "ha", "address": "https://ha.example.com/mcp",
                       "agents": [["id": "a_1", "name": "Builder"]], "secrets": [["name": "HA_TOKEN", "label": "Token", "placeholder": ""]],
                       "state": JSON(state), "said": JSON(said), "tools": ["lights", "scenes"]]
        return ["id": "msg_9", "conversation": "c_1", "role": "agent", "at": 1_795_187_000_000,
                "blocks": [["kind": "card", "card": c]]]
    }

    func shown(_ m: Model) throws -> Card {
        let msg = try #require(m.shown.first { $0.id == "msg_9" })
        return try #require(msg.blocks.compactMap(\.card).first)
    }

    @Test func readsTheCardAndSaysHowItStands() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply("asking")])
        let c = try shown(m)
        #expect(c.name == "Home Assistant" && c.agentNames == ["Builder"] && c.keys.map(\.name) == ["HA_TOKEN"] && c.message == "msg_9")
        #expect(spoolFoot(c) == .forAgents("For Builder"))
        #expect(spoolShortAddress(c.address) == "ha.example.com")
        came(m, [reply("connected")])
        #expect(spoolFoot(try shown(m)) == .connected(2))
        #expect(spoolConnectedLine(2) == "Connected · 2 tools")
        came(m, [reply("failed", said: "The address didn't answer.")])
        #expect(spoolFoot(try shown(m)) == .failed("The address didn't answer."))
    }

    @Test func t3IsFinishedOnAComputer() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply("asking", entry: "t3")])
        #expect(spoolFoot(try shown(m)) == .computer)
    }

    @Test func signInSendsTheKeysAndARefusalShowsOnTheCard() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply("asking")])
        let cmd = m.spoolSignIn(message: "msg_9", card: "spool_tc_9", server: "ha", secrets: ["HA_TOKEN": "t0ken"])
        #expect(cmd["name"] == "spool.connect")
        #expect(cmd["args"] == ["message": "msg_9", "card": "spool_tc_9", "secrets": ["HA_TOKEN": "t0ken"]])
        #expect(try shown(m).sending)
        m.take(["t": "result", "id": cmd["id"], "ok": false, "error": ["code": "bad_request", "message": "Fill in Token first."]])
        let c = try shown(m)
        #expect(!c.sending && c.error == "Fill in Token first.")
        #expect(spoolFoot(c) == .failed("Fill in Token first."))
    }

    /// A connected Composio card, with its apps and what its sign-in replaced.
    func composio(_ extra: [String: JSON] = [:]) -> JSON {
        var c: [String: JSON] = ["id": "spool_tc_9", "type": "spool_connect", "title": "Connect Composio", "call": "tc_9",
                                 "entry": "composio", "name": "Composio", "server": "composio", "address": "https://connect.composio.dev/mcp",
                                 "agents": [["id": "a_1", "name": "Builder"]], "secrets": [], "state": "connected", "said": "", "tools": ["a"],
                                 "apps": [["toolkit": "gmail", "name": "Gmail", "asked": true], ["toolkit": "slack", "name": "Slack", "status": "linked"],
                                          ["toolkit": "notion", "name": "Notion"], ["toolkit": "github", "name": "GitHub"], ["toolkit": "linear"]],
                                 "leftovers": ["servers": ["rube", "composio-old"], "secrets": ["COMPOSIO_API_KEY"]]]
        for (k, v) in extra { c[k] = v }
        return ["id": "msg_9", "conversation": "c_1", "role": "agent", "at": 1_795_187_000_000, "blocks": [["kind": "card", "card": .object(c)]]]
    }

    @Test func composiosAppsConnectFromTheCardAndItsLeftoversGo() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [composio()])
        var c = try shown(m)
        #expect(c.apps.map(\.toolkit) == ["gmail", "slack", "notion", "github", "linear"] && c.apps[0].asked && c.apps[1].status == "linked")
        #expect(c.apps[4].name == "linear")
        #expect(c.leftovers?.line == "2 old servers and 1 key it replaced" && c.leftovers?.names == "rube, composio-old, COMPOSIO_API_KEY")
        // Connect on an app opens its link in the browser.
        let f = m.spoolApp(message: "msg_9", card: "spool_tc_9", toolkit: "gmail")
        #expect(f["name"] == "spool.app" && f["args"] == ["message": "msg_9", "card": "spool_tc_9", "toolkit": "gmail"])
        #expect(try shown(m).apps[0].sending)
        m.take(["t": "result", "id": f["id"], "ok": true, "value": ["toolkit": "gmail", "status": "linking", "link": "https://connect.composio.dev/link/ln_1"]])
        #expect(m.toBrowse?.absoluteString == "https://connect.composio.dev/link/ln_1")
        #expect(try !shown(m).apps[0].sending)
        // A refusal says why on the app's row.
        let g = m.spoolApp(message: "msg_9", card: "spool_tc_9", toolkit: "notion")
        m.take(["t": "result", "id": g["id"], "ok": false, "error": ["code": "app_failed", "message": "Composio couldn't link it."]])
        #expect(try shown(m).apps[2].why == "Composio couldn't link it.")
        // More apps, and Remove on the leftovers.
        m.spoolToggleMoreApps("spool_tc_9")
        #expect(try shown(m).moreApps)
        let t = m.spoolTidy(message: "msg_9", card: "spool_tc_9")
        #expect(t["name"] == "spool.tidy")
        c = try shown(m)
        #expect(c.tidying)
        m.take(["t": "result", "id": t["id"], "ok": true, "value": ["servers": ["rube"], "secrets": []]])
        #expect(try !shown(m).tidying)
    }

    @Test func aKeyTurnedAwayOffersSignInInstead() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [composio(["state": "failed", "said": "Composio turned the key away.", "rekey": true, "own": true])])
        let c = try shown(m)
        #expect(c.rekey && c.own && spoolFoot(c) == .failed("Composio turned the key away."))
        let f = m.spoolSignInInstead(message: "msg_9", card: "spool_tc_9", server: "composio")
        #expect(f["name"] == "spool.connect" && f["args"]["own"] == false)
    }
}
