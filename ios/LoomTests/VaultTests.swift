import Foundation
import Testing
@testable import Loom

/// The person's secrets as a vault (docs/agents-that-do-things.md, "Secrets"), as desktop/src/model/vault.rs has
/// them: the list and its pills, what the page sends, a value shown only after the check,
/// the card an agent asks for a new one on, and a secret's first use in a place.
@MainActor
@Suite struct VaultTests {
    /// What `secret.list` gives, as the instance does: never a value.
    func listed(_ m: Model, used: Int) {
        m.take(["t": "result", "id": "app.secrets_1", "ok": true, "value": ["secrets": [
            ["name": "FIKEN_TOKEN", "at": 1, "kind": "key", "username": "", "note": "", "sites": [],
             "uses": [["agent": "a_1", "how": "env", "place": "", "as": "FIKEN_TOKEN", "agent_name": "Builder", "words": "in commands, as FIKEN_TOKEN"]],
             "in": [], "used": JSON(used), "set": true],
            ["name": "GitHub", "at": 2, "kind": "password", "username": "you@example.com", "note": "", "sites": ["github.com"], "uses": [], "in": [], "used": 0, "set": true],
            ["name": "OPENAI_API_KEY", "at": 3, "kind": "key", "username": "", "note": "", "sites": [], "uses": [], "in": ["MCP server openai-tools"], "used": 0, "set": true],
            ["name": "Recovery", "at": 4, "kind": "note", "username": "", "note": "", "sites": [], "uses": [], "in": [], "used": 0, "set": false],
        ]]])
    }

    @Test func listsSecretsByKindWithALineEach() {
        let m = caughtUp()
        let now = 1_000 + 2 * 3_600_000
        listed(m, used: 1_000)
        #expect(m.secrets.map(\.name) == ["FIKEN_TOKEN", "GitHub", "OPENAI_API_KEY", "Recovery"])
        #expect(m.secrets.map { $0.line(now: now) } == ["Key or token · used 2 h ago", "you@example.com · github.com", "Key or token · MCP server openai-tools", "Note · No value yet"])
        #expect(m.secrets[0].uses.map(\.words) == ["in commands, as FIKEN_TOKEN"])
        #expect(secretsOfPill(m.secrets, 0).count == 4)
        #expect(secretsOfPill(m.secrets, 1).map(\.name) == ["GitHub"])
        #expect(secretsOfPill(m.secrets, 2).map(\.name) == ["FIKEN_TOKEN", "OPENAI_API_KEY"])
        #expect(secretsOfPill(m.secrets, 4).map(\.name) == ["Recovery"])
    }

    @Test func anAgentsSecretsComeWithItsSummaryAndAddGivesAnother() {
        let m = caughtUp()
        let ask = m.askAgentUsage("a_1")
        m.take(["t": "result", "id": ask["id"], "ok": true, "value": [
            "tokens_today": 0, "tokens_month": 0, "models_month": [],
            "secrets": [["name": "FIKEN_TOKEN", "kind": "key", "line": "Anywhere", "own": true]],
            "others": [["name": "GitHub", "kind": "password"]],
        ]])
        #expect(m.agentSecrets?.agent == "a_1")
        #expect(m.agentSecrets?.secrets.map(\.line) == ["Anywhere"])
        #expect(m.agentSecrets?.secrets.first?.own == true)
        #expect(m.agentSecrets?.others.map(\.name) == ["GitHub"])
        let give = m.giveSecret("GitHub", to: "a_1", give: true)
        #expect(give["name"] == "secret.give" && give["args"]["agent"] == "a_1" && give["args"]["name"] == "GitHub")
        #expect(m.giveSecret("FIKEN_TOKEN", to: "a_1", give: false)["name"] == "secret.take")
        // Answered, its list is asked for again.
        _ = m.fetches()
        m.take(["t": "result", "id": give["id"], "ok": true, "value": [:]])
        #expect(m.fetches().contains { $0["name"] == "agent.summary" && $0["args"]["agent"] == "a_1" })
    }

    @Test func aValueShowsOnlyFromRevealAndHidesAgain() {
        let m = caughtUp()
        listed(m, used: 0)
        m.vault.checking = "FIKEN_TOKEN"
        let f = m.revealSecret("FIKEN_TOKEN")
        #expect(f["name"] == "secret.reveal")
        #expect(f["args"] == ["name": "FIKEN_TOKEN"])
        #expect(m.vault.checking == nil)
        #expect(m.vault.shown.isEmpty)
        m.take(["t": "result", "id": f["id"], "ok": true, "value": ["name": "FIKEN_TOKEN", "value": "fk-1"]])
        #expect(m.vault.shown == ["FIKEN_TOKEN": "fk-1"])
        // A value shown goes with its secret, and every one as the page closes.
        listed(m, used: 0)
        #expect(m.vault.shown == ["FIKEN_TOKEN": "fk-1"])
        m.hideSecrets()
        #expect(m.vault.shown.isEmpty)
    }

    @Test func thePageChangesASecretWhereItIs() throws {
        let m = caughtUp()
        listed(m, used: 0)
        let kind = try #require(m.changeSecret("GitHub", "kind", "key"))
        #expect(kind["name"] == "secret.put")
        #expect(kind["args"] == ["name": "GitHub", "kind": "key"])
        #expect(m.changeSecret("GitHub", "value", "") == nil)
        let user = try #require(m.changeSecret("GitHub", "username", " ada@example.com "))
        #expect(user["args"] == ["name": "GitHub", "username": "ada@example.com"])
        // Renamed, it keeps its value; a name it keeps already is refused here.
        #expect(m.renameSecret("GitHub", "FIKEN_TOKEN") == nil)
        #expect(m.notice == "You keep a secret called FIKEN_TOKEN already")
        let renamed = try #require(m.renameSecret("GitHub", "GitHub-work"))
        #expect(renamed["args"] == ["was": "GitHub", "name": "GitHub-work"])
        let site = try #require(m.addSecretSite("GitHub-work", "https://GitLab.com/"))
        #expect(site["name"] == "secret.sites")
        #expect(site["args"] == ["name": "GitHub-work", "sites": ["github.com", "gitlab.com"]])
        // Take off sends the use as the instance gave it, and it's gone from the page.
        let off = try #require(m.takeSecretUseOff("FIKEN_TOKEN", 0))
        #expect(off["name"] == "secret.use_off")
        #expect(off["args"] == ["name": "FIKEN_TOKEN", "use": ["agent": "a_1", "how": "env", "place": "", "as": "FIKEN_TOKEN"]])
        #expect(m.secrets[0].uses.isEmpty)
        // A new one needs a name and a value.
        #expect(m.newSecret(name: " ", kind: "key", value: "x") == nil)
        let made = try #require(m.newSecret(name: "Bank", kind: "card", value: "1234"))
        #expect(made["args"]["kind"] == "card")
        #expect(made["args"]["value"] == "1234")
    }

    @Test func anExportHasValuesOnlyWhenAskedAndAnImportSaysWhatItDid() throws {
        let m = caughtUp()
        listed(m, used: 0)
        #expect(secretsExportTitle(1) == "Export 1 secret")
        #expect(secretsExportTitle(4) == "Export 4 secrets")
        #expect(secretsExportName("2026-11-29") == "loom secrets 2026-11-29")
        let plain = m.exportSecrets(values: false)
        #expect(plain["name"] == "secret.export")
        #expect(plain["args"] == ["values": false])
        m.take(["t": "result", "id": plain["id"], "ok": true, "value": ["secrets": [["name": "FIKEN_TOKEN", "kind": "key", "username": "", "sites": [], "note": ""]], "values": false]])
        let saved = try #require(m.vault.exported)
        #expect(saved.count == 1)
        #expect(try JSON(parsing: Data(saved.text.utf8))["secrets"].array.first?["name"] == "FIKEN_TOKEN")
        // Any other file is refused here.
        #expect(m.importSecrets(file: "notes.txt", data: Data("hello".utf8)) == nil)
        #expect(m.notice == "notes.txt isn't an export of loom's secrets")
        // An export without values brings none, and one with them brings them.
        let without = try #require(m.importSecrets(file: "loom secrets.json", data: Data(saved.text.utf8)))
        #expect(without["args"]["values"] == false)
        let with: JSON = ["secrets": [["name": "STRIPE_KEY", "kind": "key", "value": "sk-1"], ["name": "FIKEN_TOKEN", "kind": "key", "value": "fk-2"]], "values": true]
        let f = try #require(m.importSecrets(file: "loom secrets.json", data: with.encoded))
        #expect(f["name"] == "secret.import")
        #expect(f["args"]["values"] == true)
        #expect(f["args"]["secrets"] == with["secrets"])
        m.take(["t": "result", "id": f["id"], "ok": true, "value": ["added": ["STRIPE_KEY"], "skipped": ["FIKEN_TOKEN"]]])
        #expect(m.vault.imported == SecretsImported(file: "loom secrets.json", added: ["STRIPE_KEY"], skipped: ["FIKEN_TOKEN"]))
        // And the list is read again, with what came in.
        #expect(m.secretsStale)
    }

    /// An agent's ask card, as the instance stores it, with how it stands.
    func ask(_ state: String, saved: String = "") -> JSON {
        ["id": "msg_9", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1_795_187_000_000,
         "blocks": [["kind": "card", "card": ["id": "secret_tc_9", "type": "secret_new", "title": "Add your Fiken token", "call": "tc_9", "agent": "a_1",
                                              "why": "to read this month's invoices", "name": "FIKEN_TOKEN", "kind": "key",
                                              "offers": [["agent": "a_1", "how": "env", "place": "", "as": "FIKEN_TOKEN", "words": "In commands"],
                                                         ["agent": "a_1", "how": "header", "place": "api.fiken.no", "as": "Authorization", "words": "In calls to api.fiken.no"]],
                                              "state": JSON(state), "saved": JSON(saved), "use": ""]]]]
    }

    func card(_ m: Model) throws -> Card {
        let msg = try #require(m.shown.first { $0.id == "msg_9" })
        return try #require(msg.blocks.compactMap(\.card).first)
    }

    @Test func theAskCardSavesWithThePlacePicked() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [ask("asking")])
        let c = try card(m)
        #expect(c.type == "secret_new")
        #expect(c.ask?.name == "FIKEN_TOKEN")
        #expect(c.ask?.offers == ["In commands", "In calls to api.fiken.no"])
        // Nothing pasted: the card says so, and nothing goes.
        #expect(m.saveAskedSecret(call: "tc_9", name: "FIKEN_TOKEN", kind: "key", value: "", place: 0) == nil)
        #expect(try card(m).error == "Give it a name, and paste it in")
        let f = try #require(m.saveAskedSecret(call: "tc_9", name: " FIKEN_TOKEN ", kind: "key", value: "fk-1", place: 1))
        #expect(f["name"] == "secret.answer")
        #expect(f["args"] == ["call": "tc_9", "name": "FIKEN_TOKEN", "kind": "key", "value": "fk-1", "use": 1])
        #expect(try card(m).sending)
        #expect(try card(m).error == "")
        // A name kept already: the card still asks, saying why.
        m.take(["t": "result", "id": f["id"], "ok": false, "error": ["code": "exists", "message": "You keep a secret called FIKEN_TOKEN already."]])
        #expect(try !card(m).sending)
        #expect(try card(m).error == "You keep a secret called FIKEN_TOKEN already.")
        // Ask each time sends no place.
        let each = try #require(m.saveAskedSecret(call: "tc_9", name: "FIKEN", kind: "key", value: "fk-1", place: nil))
        #expect(each["args"]["use"].isNull)
        came(m, [ask("saved", saved: "FIKEN")])
        #expect(try card(m).state == "saved")
        #expect(try card(m).ask?.saved == "FIKEN")
    }

    @Test func notNowAnswersTheCard() {
        let m = caughtUp()
        let f = m.notNowAskedSecret("tc_9")
        #expect(f["name"] == "secret.answer")
        #expect(f["args"] == ["call": "tc_9", "answer": "not_now"])
    }

    /// A secret's first use in a command, as `approval.needed` gives it.
    func firstUse() -> JSON {
        ["call": "tc_5", "run": "r_1", "tool": "execute", "title": "Use FIKEN_TOKEN in a command?",
         "secret": ["name": "FIKEN_TOKEN", "kind": "key", "how": "env", "place": "", "as": "FIKEN_TOKEN",
                    "call": "curl -H \"Authorization: Bearer $FIKEN_TOKEN\" https://api.fiken.no"]]
    }

    @Test func aFirstUseShowsTheCallWithTheSecretMarked() throws {
        let m = caughtUp()
        m.take(data("approvals", [firstUse(), ["call": "tc_6", "run": "r_1", "tool": "execute", "title": "Run a command"]]))
        let u = try #require(m.approvals.first?.secret)
        #expect(m.approvals.last?.secret == nil)
        #expect(u.runs().map(\.text) == ["curl -H \"Authorization: Bearer ", "$FIKEN_TOKEN", "\" https://api.fiken.no"])
        #expect(u.runs().map(\.marked) == [false, true, false])
        #expect(u.note("Builder") == "The value goes in as an environment variable. Builder sees ••••• in what the command prints.")
        // Allow keeps it for the agent, Allow once keeps nothing, Allow every agent keeps it for each.
        let allow = m.allowSecretUse("tc_5", once: false, every: false)
        #expect(allow == ["t": "approve", "call": "tc_5", "allow": true, "always": true, "once": false, "every": false])
        #expect(m.answering["tc_5"] == Approval.Answer(allow: true, always: true))
        let once = m.allowSecretUse("tc_5", once: true, every: false)
        #expect(once["once"] == true)
        #expect(once["always"] == false)
        #expect(m.allowSecretUse("tc_5", once: false, every: true)["every"] == true)
    }

    @Test func aWindowsCallMarksItsVariableToo() throws {
        let m = caughtUp()
        var a = firstUse()
        if case .object(var o) = a, case .object(var s) = o["secret"] {
            s["call"] = "curl -H \"Authorization: Bearer %FIKEN_TOKEN%\" https://api.fiken.no"
            o["secret"] = .object(s)
            a = .object(o)
        }
        m.take(data("approvals", [a]))
        let u = try #require(m.approvals.first?.secret)
        #expect(u.runs().filter(\.marked).map(\.text) == ["%FIKEN_TOKEN%"])
    }
}
