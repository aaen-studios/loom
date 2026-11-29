import Foundation

/// The person's secrets in the sample, as Settings › Secrets shows them, with their values,
/// which come only with `secret.reveal`, as the instance's do (Vault.swift).
struct SampleVault {
    var secrets: [JSON]
    var values: [String: String]

    init() {
        let now = Sample.now()
        func secret(_ name: String, _ kind: String, username: String = "", sites: [String] = [], uses: [JSON] = [], places: [String] = [], used: Int = 0) -> JSON {
            ["name": JSON(name), "at": 1_795_187_000_000, "kind": JSON(kind), "username": JSON(username), "note": "", "sites": JSON(sites),
             "uses": .array(uses), "in": JSON(places), "used": JSON(used), "set": true]
        }
        secrets = [
            secret("FIKEN_TOKEN", "key", uses: [["agent": "a_1", "how": "env", "place": "", "as": "FIKEN_TOKEN", "agent_name": "Builder", "words": "in commands, as FIKEN_TOKEN"]], used: now - 180_000),
            secret("GitHub", "password", username: "you@example.com", sites: ["github.com"],
                   uses: [["agent": "a_3", "how": "site", "place": "github.com", "as": "", "agent_name": "Postmaster", "words": "fills it in on github.com"]]),
            secret("google-recovery-codes", "note"),
            secret("OPENAI_API_KEY", "key", places: ["MCP server openai-tools"]),
            secret("Router", "password", username: "admin", sites: ["192.168.1.1"]),
            secret("visa-4242", "card"),
        ]
        values = ["FIKEN_TOKEN": "fk-2b7e91c0", "GitHub": "horse-staple", "google-recovery-codes": "7310-4482", "OPENAI_API_KEY": "sk-5d0c2a9e",
                  "Router": "tern-quartz", "visa-4242": "4242 4242 4242 4242"]
    }
}

extension Sample {
    /// Builder's chat: an agent asking for a new secret, on its card.
    static let vaultMessages: [JSON] = [
        ["id": "msg_90", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1_795_187_135_000,
         "blocks": [["kind": "text", "text": "Which of this month's invoices are still unpaid?"]]],
        ["id": "msg_91", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_91", "at": 1_795_187_140_000,
         "blocks": [["kind": "text", "text": "I'll read them from Fiken. I need your Fiken token for its API first."],
                    ["kind": "card", "card": ["id": "secret_tc_91", "type": "secret_new", "title": "Add your Fiken token", "call": "tc_91", "agent": "a_1",
                                              "why": "to read this month's invoices", "name": "FIKEN_INVOICES", "kind": "key",
                                              "offers": [["agent": "a_1", "how": "env", "place": "", "as": "FIKEN_INVOICES", "words": "In commands"],
                                                         ["agent": "a_1", "how": "header", "place": "api.fiken.no", "as": "Authorization", "words": "In calls to api.fiken.no"]],
                                              "state": "asking", "saved": "", "use": ""]]]],
    ]

    /// Gardener's chat: a secret's first use in a command, waiting on the person.
    static let vaultRun: JSON = ["run": "run_92", "conversation": "c_4", "agent": "a_4", "message": "msg_92", "kind": "run.started"]

    static let vaultApproval: JSON = [
        "call": "tc_92", "run": "run_92", "tool": "execute", "title": "Use FIKEN_TOKEN in a command?", "can_always": true,
        "detail": ["secret": "FIKEN_TOKEN"],
        "shown": ["what": "", "lines": [], "more": 0, "code": "", "raw": "", "title": "Use FIKEN_TOKEN in a command?", "place": "", "badges": [],
                  "effect": ["kind": "", "words": ""], "steps": [], "steps_more": 0, "reason": ""],
        "secret": ["name": "FIKEN_TOKEN", "kind": "key", "how": "env", "place": "", "as": "FIKEN_TOKEN",
                   "call": "curl -H \"Authorization: Bearer $FIKEN_TOKEN\" https://api.fiken.no/api/v2/companies/acme/invoices"],
    ]
}

extension SampleCore {
    /// Settings › Secrets' commands and the ask card's answer, as the instance answers them.
    func vaultCmd(_ f: JSON) -> Bool {
        let a = f["args"]
        let name = a["name"].text
        func ok(_ value: JSON) { tell(["t": "result", "id": f["id"], "ok": true, "value": value]) }
        func change(_ n: String, _ edit: (inout [String: JSON]) -> Void) {
            guard let i = vault.secrets.firstIndex(where: { $0["name"].text == n }), case .object(var s) = vault.secrets[i] else { return }
            edit(&s)
            vault.secrets[i] = .object(s)
        }
        switch f["name"].text {
        case "secret.list":
            ok(["secrets": .array(vault.secrets)])
        case "secret.reveal":
            guard let value = vault.values[name] else {
                tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_found", "message": JSON("You have no secret called \(name).")]])
                return true
            }
            ok(["name": JSON(name), "value": JSON(value)])
        case "secret.put":
            let was = a["was"].text
            if !was.isEmpty {
                change(was) { $0["name"] = JSON(name) }
                vault.values[name] = vault.values.removeValue(forKey: was)
            } else if !vault.secrets.contains(where: { $0["name"].text == name }) {
                vault.secrets.append(["name": JSON(name), "at": JSON(Sample.now()), "kind": "key", "username": "", "note": "", "sites": [], "uses": [], "in": [], "used": 0, "set": true])
            }
            change(name) { s in
                for k in ["kind", "username", "note", "sites"] where !a[k].isNull { s[k] = a[k] }
            }
            if let v = a["value"].string { vault.values[name] = v }
            ok(["name": JSON(name)])
        case "secret.sites":
            change(name) { $0["sites"] = a["sites"] }
            ok(["name": JSON(name), "sites": a["sites"]])
        case "secret.use_off":
            change(name) { s in s["uses"] = .array((s["uses"] ?? .null).array.filter { $0["agent"] != a["use"]["agent"] || $0["how"] != a["use"]["how"] || $0["place"] != a["use"]["place"] }) }
            ok(["name": JSON(name)])
        case "secret.delete":
            vault.secrets.removeAll { $0["name"].text == name }
            vault.values[name] = nil
            ok([:])
        case "secret.answer":
            answerAsk(f)
        default:
            return false
        }
        return true
    }

    /// The ask card's Save or Not now: the secret kept, with the place picked allowed for
    /// the agent, and the card says so.
    private func answerAsk(_ f: JSON) {
        let a = f["args"]
        let call = a["call"].text
        guard let c = messages.first(where: { $0.value.contains { m in m["blocks"].array.contains { $0["card"]["call"].text == call } } })?.key,
              let i = messages[c]?.firstIndex(where: { m in m["blocks"].array.contains { $0["card"]["call"].text == call } }),
              case .object(var m) = messages[c]![i], case .array(var blocks) = m["blocks"],
              let k = blocks.firstIndex(where: { $0["card"]["call"].text == call }),
              case .object(var b) = blocks[k], case .object(var card) = b["card"] else {
            tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_found", "message": "That card isn't asking any more."]])
            return
        }
        let name = a["name"].text
        if a["answer"].text == "not_now" {
            card["state"] = "declined"
        } else {
            if vault.secrets.contains(where: { $0["name"].text == name }) {
                tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "exists", "message": JSON("You keep a secret called \(name) already.")]])
                return
            }
            let offers = (card["offers"] ?? .null).array
            let picked = a["use"].int.flatMap { $0 < offers.count ? offers[$0] : nil }
            var uses: [JSON] = []
            if let p = picked {
                let words = p["how"].text == "env" ? "in commands, as \(p["as"].text)" : "in calls to \(p["place"].text), as \(p["as"].text)"
                uses = [["agent": p["agent"], "how": p["how"], "place": p["place"], "as": p["as"], "agent_name": "Builder", "words": JSON(words)]]
            }
            vault.secrets.append(["name": JSON(name), "at": JSON(Sample.now()), "kind": a["kind"], "username": "", "note": "", "sites": [], "uses": .array(uses), "in": [], "used": 0, "set": true])
            vault.values[name] = a["value"].text
            card["state"] = "saved"
            card["saved"] = JSON(name)
            card["use"] = picked?["words"] ?? ""
        }
        b["card"] = .object(card)
        blocks[k] = .object(b)
        m["blocks"] = .array(blocks)
        messages[c]![i] = .object(m)
        tell(["t": "result", "id": f["id"], "ok": true, "value": ["name": JSON(name)]])
        event("message.updated", ["conversation": JSON(c), "message": .object(m)])
    }
}
