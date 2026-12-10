import Foundation

// The person's secrets as a vault (docs/agents-that-do-things.md, "Secrets"), as desktop/src/model/vault.rs has
// them. The Secrets page: the kinds as pills over the list, as `secret.list` gives them,
// each secret's page with what it sends to change one; a value shows only after Face ID
// or Touch ID (`secret.reveal`). Export (`secret.export`), with the values only once the
// person turns Include values on and Face ID passes, for the page to save in Files, and
// Import (`secret.import`), with what it added and skipped. The card an agent asks for a
// new one on (`ask_secret`'s `secret_new`), and a secret's first use in a place, which
// the chat asks as a question with the call it would make, the secret named in it.

/// What an agent sees in place of a value.
let secretHidden = "•••••"

/// The kinds a secret is, as kept and as said.
let secretKinds: [(kind: String, words: String)] = [("password", "Password"), ("key", "Key or token"), ("card", "Card"), ("note", "Note")]

/// The pills over the list, each with the kind it shows ("" for every kind).
let secretPills: [(words: String, kind: String)] = [("All", ""), ("Passwords", "password"), ("Keys", "key"), ("Cards", "card"), ("Notes", "note")]

/// A kind as it's said: "Key or token" for `key`.
func secretKindWords(_ kind: String) -> String {
    secretKinds.first { $0.kind == kind }?.words ?? "Key or token"
}

/// A site as the page says it: "" is a file on the instance's computer.
func secretSiteWords(_ site: String) -> String {
    site.isEmpty ? "Files on this computer" : site
}

/// The id a value's `secret.reveal` goes as, before the secret's name, and an ask card's
/// `secret.answer`, before its call.
let secretRevealAnswer = "app.secret_reveal:"
let secretNewAnswer = "app.secret_new:"

/// A place an agent may use a secret without asking: the agent ("" for every agent) and
/// its name, the place in words ("in commands, as FIKEN_TOKEN"), and the use as the
/// instance gave it, for Take off.
struct SecretUse: Equatable, Sendable {
    var agent: String
    var agentName: String
    var words: String
    var raw: JSON
}

/// One of the person's secrets, as `secret.list` gives it: never its value.
struct SecretItem: Equatable, Sendable, Identifiable {
    var name: String
    var at = 0
    var kind = "key"
    var username = ""
    var note = ""
    /// Where an agent's browser may fill it in ("" for a file on the instance's computer).
    var sites: [String] = []
    /// Where agents may use it without asking.
    var uses: [SecretUse] = []
    /// Where it's set up: "MCP server acta", "claude's settings".
    var places: [String] = []
    /// When an agent last used it, or 0.
    var used = 0
    /// Whether it has a value: one imported without its value hasn't.
    var set = true
    var id: String { name }

    init(name: String, kind: String = "key", username: String = "", sites: [String] = []) {
        self.name = name
        self.kind = kind
        self.username = username
        self.sites = sites
    }

    init(_ v: JSON) {
        name = v["name"].text
        at = v["at"].int ?? 0
        kind = v["kind"].text.isEmpty ? "key" : v["kind"].text
        username = v["username"].text
        note = v["note"].text
        sites = v["sites"].array.map(\.text)
        uses = v["uses"].array.map { u in
            SecretUse(agent: u["agent"].text, agentName: u["agent_name"].text, words: u["words"].text,
                      raw: ["agent": u["agent"], "how": u["how"], "place": u["place"], "as": u["as"]])
        }
        places = v["in"].array.map(\.text)
        used = v["used"].int ?? 0
        // A list from before kinds says nothing, and every secret in it had a value.
        set = v["set"].bool ?? true
    }

    /// Its line in the list: its username and first site, for a password or one with a
    /// username; else its kind, and that it has no value yet, when it was last used, or
    /// where it's set up.
    func line(now: Int) -> String {
        let site = sites.first.map(secretSiteWords)
        if !username.isEmpty || (kind == "password" && site != nil) {
            return ([username].filter { !$0.isEmpty } + [site].compactMap { $0 }).joined(separator: " · ")
        }
        var parts = [secretKindWords(kind)]
        if !set {
            parts.append("No value yet")
        } else if used > 0 {
            parts.append("used \(ago(now - used))")
        } else if let place = places.first {
            parts.append(place)
        }
        return parts.joined(separator: " · ")
    }
}

/// The secrets the pill `pill` shows.
func secretsOfPill(_ secrets: [SecretItem], _ pill: Int) -> [SecretItem] {
    let kind = pill < secretPills.count ? secretPills[pill].kind : ""
    return secrets.filter { kind.isEmpty || $0.kind == kind }
}

/// An agent asking for a new secret on a card (`ask_secret`'s `secret_new`): why, the
/// name and kind it offers, where it would use it (each in words), how it stands
/// (`asking`, `saved`, `declined` or `closed`), the name kept and where it was allowed.
struct SecretAsk: Equatable, Sendable {
    var why: String
    var name: String
    var kind: String
    var offers: [String]
    var saved: String
    var used: String

    init(_ c: JSON) {
        why = c["why"].text
        name = c["name"].text
        kind = c["kind"].text.isEmpty ? "key" : c["kind"].text
        offers = c["offers"].array.map { $0["words"].text }
        saved = c["saved"].text
        used = c["use"].text
    }
}

/// What a secret's first use in a place asks (`approval.needed`'s `secret`): the secret
/// named, its kind, how it'd be used (`site`, `env` or `header`), where (a host), as
/// what (a variable or a header), and the call as it would go.
struct FirstUse: Equatable, Sendable {
    var name: String
    var kind: String
    var how: String
    var place: String
    var asName: String
    var call: String

    init?(_ a: JSON) {
        let d = a["secret"]
        guard case .object = d else { return nil }
        name = d["name"].text
        kind = d["kind"].text
        how = d["how"].text
        place = d["place"].text
        asName = d["as"].text
        call = d["call"].text
    }

    /// The line under the call: how the value goes in, and what the agent sees of it.
    func note(_ agent: String) -> String {
        let agent = agent.isEmpty ? "The agent" : agent
        switch how {
        case "env": return "The value goes in as an environment variable. \(agent) sees \(secretHidden) in what the command prints."
        case "header": return "The value goes in the \(asName) header. \(agent) sees \(secretHidden) in what comes back."
        default: return "Loom types it into the page. \(agent) never sees it."
        }
    }

    /// The call in runs, each with whether it's a secret's name as the call has it
    /// (`$FIKEN_TOKEN`, `${FIKEN_TOKEN}` or `%FIKEN_TOKEN%`), for the card to mark.
    func runs() -> [(text: String, marked: Bool)] {
        var marks: [String] = []
        for n in [asName, name] where !n.isEmpty {
            for m in ["${\(n)}", "$\(n)", "%\(n)%"] where !marks.contains(m) { marks.append(m) }
        }
        var out: [(text: String, marked: Bool)] = []
        var rest = Substring(call)
        while !rest.isEmpty {
            // The nearest mark, the longest where two start at once.
            let next = marks.compactMap { m in rest.range(of: m).map { (at: $0, mark: m) } }
                .min { a, b in a.at.lowerBound != b.at.lowerBound ? a.at.lowerBound < b.at.lowerBound : a.mark.count > b.mark.count }
            guard let next else {
                out.append((String(rest), false))
                break
            }
            if next.at.lowerBound > rest.startIndex { out.append((String(rest[..<next.at.lowerBound]), false)) }
            out.append((next.mark, true))
            rest = rest[next.at.upperBound...]
        }
        return out
    }
}

/// The ids an export's `secret.export` and an import's `secret.import` go as.
let secretExportAnswer = "app.secret_export"
let secretImportAnswer = "app.secret_import"

/// How many secrets, in words: "1 secret", "6 secrets".
func secretsWords(_ n: Int) -> String { n == 1 ? "1 secret" : "\(n) secrets" }

/// The Export sheet's title: "Export 6 secrets".
func secretsExportTitle(_ n: Int) -> String { "Export \(secretsWords(n))" }

/// The name an export is offered to be saved as, on `day` (YYYY-MM-DD).
func secretsExportName(_ day: String) -> String { "loom secrets \(day)" }

/// An export the instance gave, for the app to save in Files: the file's words, and how
/// many secrets are in it.
struct SecretsExport: Equatable {
    var text: String
    var count: Int
}

/// What an import did, until Done: the file it came from, and the secrets it added and
/// those it skipped, by name.
struct SecretsImported: Equatable, Identifiable {
    var file: String
    var added: [String]
    var skipped: [String]
    var id: String { file }
}

/// The Secrets page's own state: the values shown after Face ID, the secret it's checking
/// for, an export to save, the file an import is on its way from and what it did, and the
/// answers on their way to ask cards, with what the instance said to ones it refused.
struct VaultState: Equatable {
    var shown: [String: String] = [:]
    var checking: String?
    var exported: SecretsExport?
    var importing: String?
    var imported: SecretsImported?
    var asksSending: Set<String> = []
    var asksErrors: [String: String] = [:]
}

extension Model {
    /// The secrets as `secret.list` gave them: a value shown stays only while its secret
    /// does.
    func takeSecrets(_ f: JSON) {
        secrets = f["value"]["secrets"].array.map(SecretItem.init)
        let names = Set(secrets.map(\.name))
        vault.shown = vault.shown.filter { names.contains($0.key) }
    }

    /// A new secret, kept as the form has it.
    func newSecret(name: String, kind: String, value: String, username: String = "", sites: [String] = [], note: String = "") -> JSON? {
        let name = name.trimmingCharacters(in: .whitespaces)
        if name.isEmpty || value.isEmpty {
            notice = "A secret needs a name and a value"
            return nil
        }
        return ["t": "cmd", "id": JSON(id("app.secret_put")), "name": "secret.put",
                "args": ["name": JSON(name), "kind": JSON(kind), "value": JSON(value), "username": JSON(username.trimmingCharacters(in: .whitespaces)),
                         "sites": JSON(sites), "note": JSON(note)]]
    }

    /// One field of secret `name` changed where it is: `kind`, `username`, `note` or
    /// `value`.
    func changeSecret(_ name: String, _ field: String, _ value: String) -> JSON? {
        guard let i = secrets.firstIndex(where: { $0.name == name }) else { return nil }
        switch field {
        case "kind": secrets[i].kind = value
        case "username": secrets[i].username = value.trimmingCharacters(in: .whitespaces)
        case "note": secrets[i].note = value
        case "value":
            if value.isEmpty { return nil }
            secrets[i].set = true
            vault.shown[name] = value
        default: return nil
        }
        let sent = field == "username" ? secrets[i].username : value
        return ["t": "cmd", "id": JSON(id("app.secret_put")), "name": "secret.put", "args": ["name": JSON(name), field: JSON(sent)]]
    }

    /// Secret `was` renamed `name`: it keeps its value, and the settings that name it
    /// follow.
    func renameSecret(_ was: String, _ name: String) -> JSON? {
        let name = name.trimmingCharacters(in: .whitespaces)
        if name.isEmpty || name == was { return nil }
        if secrets.contains(where: { $0.name == name }) {
            notice = "You keep a secret called \(name) already"
            return nil
        }
        if let v = vault.shown.removeValue(forKey: was) { vault.shown[name] = v }
        if let i = secrets.firstIndex(where: { $0.name == was }) { secrets[i].name = name }
        return ["t": "cmd", "id": JSON(id("app.secret_put")), "name": "secret.put", "args": ["was": JSON(was), "name": JSON(name)]]
    }

    /// Asks for secret `name`'s value, once Face ID or Touch ID has passed.
    func revealSecret(_ name: String) -> JSON {
        vault.checking = nil
        return ["t": "cmd", "id": JSON("\(secretRevealAnswer)\(name)"), "name": "secret.reveal", "args": ["name": JSON(name)]]
    }

    /// Export, on the Export sheet: the secrets as the instance keeps them, with their
    /// values only with `values`, once Face ID or Touch ID has passed. The page saves what
    /// comes in Files (`vault.exported`).
    func exportSecrets(values: Bool) -> JSON {
        ["t": "cmd", "id": JSON(id(secretExportAnswer)), "name": "secret.export", "args": ["values": JSON(values)]]
    }

    /// An export read from the file `file`, to import: its secrets as it has them, their
    /// values with them when it has them. Nil, with a notice, for a file that isn't one.
    func importSecrets(file: String, data: Data) -> JSON? {
        guard let read = try? JSON(parsing: data), case .array(let secrets) = read["secrets"] else {
            notice = "\(file) isn't an export of loom's secrets"
            return nil
        }
        let values = secrets.contains { !$0["value"].isNull }
        vault.importing = file
        return ["t": "cmd", "id": JSON(id(secretImportAnswer)), "name": "secret.import", "args": ["secrets": .array(secrets), "values": JSON(values)]]
    }

    /// Hides every value shown, as the page closes.
    func hideSecrets() {
        vault.shown = [:]
        vault.checking = nil
    }

    /// Secret `name` may be filled in on `site` too.
    func addSecretSite(_ name: String, _ site: String) -> JSON? {
        var s = site.trimmingCharacters(in: .whitespaces)
        while s.hasSuffix("/") { s.removeLast() }
        for scheme in ["https://", "http://"] where s.hasPrefix(scheme) { s = String(s.dropFirst(scheme.count)) }
        s = s.lowercased()
        guard !s.isEmpty, let i = secrets.firstIndex(where: { $0.name == name }) else { return nil }
        if !secrets[i].sites.contains(s) { secrets[i].sites.append(s) }
        return ["t": "cmd", "id": JSON(id("app.secret_sites")), "name": "secret.sites", "args": ["name": JSON(name), "sites": JSON(secrets[i].sites)]]
    }

    /// Take off, on secret `name`'s `k`th use: the agent asks again next time.
    func takeSecretUseOff(_ name: String, _ k: Int) -> JSON? {
        guard let i = secrets.firstIndex(where: { $0.name == name }), k < secrets[i].uses.count else { return nil }
        let u = secrets[i].uses.remove(at: k)
        return ["t": "cmd", "id": JSON(id("app.secret_use_off")), "name": "secret.use_off", "args": ["name": JSON(name), "use": u.raw]]
    }

    /// Save, on the ask card for `call`: what the person typed, kept as `name` of `kind`,
    /// and the place picked (the `place`th the card offers), or none, so each use asks.
    func saveAskedSecret(call: String, name: String, kind: String, value: String, place: Int?) -> JSON? {
        let name = name.trimmingCharacters(in: .whitespaces)
        if name.isEmpty || value.isEmpty {
            vault.asksErrors[call] = "Give it a name, and paste it in"
            return nil
        }
        vault.asksErrors[call] = nil
        vault.asksSending.insert(call)
        var args: [String: JSON] = ["call": JSON(call), "name": JSON(name), "kind": JSON(kind), "value": JSON(value)]
        if let place { args["use"] = JSON(place) }
        return ["t": "cmd", "id": JSON("\(secretNewAnswer)\(call)"), "name": "secret.answer", "args": .object(args)]
    }

    /// Not now, on the ask card for `call`.
    func notNowAskedSecret(_ call: String) -> JSON {
        vault.asksErrors[call] = nil
        vault.asksSending.insert(call)
        return ["t": "cmd", "id": JSON("\(secretNewAnswer)\(call)"), "name": "secret.answer", "args": ["call": JSON(call), "answer": "not_now"]]
    }

    /// Allow on a secret's first use in a place: kept for the agent, or with `every` for
    /// every agent, or with `once` not kept at all.
    func allowSecretUse(_ call: String, once: Bool, every: Bool) -> JSON {
        answering[call] = Approval.Answer(allow: true, always: !once)
        return ["t": "approve", "call": JSON(call), "allow": true, "always": JSON(!once), "once": JSON(once), "every": JSON(every)]
    }

    /// An ask card in a frame: answered, it waits on nothing, and the secrets are read
    /// again once one is kept.
    func vaultCard(_ card: Card) {
        guard card.type == "secret_new", card.state != "asking" else { return }
        vault.asksSending.remove(card.call)
        vault.asksErrors[card.call] = nil
        if !(card.ask?.saved.isEmpty ?? true) { secretsStale = true }
    }

    /// The answers to what the page and the ask cards sent: a value shown, an export to
    /// save, what an import did, and a refusal on a card, which still asks.
    func vaultResult(_ f: JSON) -> Bool {
        let id = f["id"].text
        let error = f["error"].isNull ? nil : (f["error"]["message"].string ?? f["error"]["code"].text)
        if id.hasPrefix(secretExportAnswer) {
            if let error {
                notice = error
            } else {
                vault.exported = SecretsExport(text: f["value"].pretty, count: f["value"]["secrets"].array.count)
            }
            return true
        }
        if id.hasPrefix(secretImportAnswer) {
            let file = vault.importing ?? ""
            vault.importing = nil
            if let error {
                notice = error
            } else {
                vault.imported = SecretsImported(file: file, added: f["value"]["added"].array.map(\.text), skipped: f["value"]["skipped"].array.map(\.text))
                secretsStale = true
            }
            return true
        }
        if id.hasPrefix(secretRevealAnswer) {
            let name = String(id.dropFirst(secretRevealAnswer.count))
            if let error { notice = error } else { vault.shown[name] = f["value"]["value"].text }
            return true
        }
        if id.hasPrefix(secretNewAnswer) {
            let call = String(id.dropFirst(secretNewAnswer.count))
            if let error {
                vault.asksSending.remove(call)
                vault.asksErrors[call] = error
            }
            return true
        }
        return false
    }
}

/// The person's secrets as an agent's ⋯ › Secrets shows them (LOO-702), from
/// `agent.summary`: those it may use without asking, each with where (`line`) and whether
/// a use of its own lets it, which Take off takes; and the others, for Add.
struct AgentSecrets: Equatable, Sendable {
    var agent: String
    var secrets: [Item]
    var others: [Item]

    struct Item: Equatable, Sendable, Identifiable {
        var id: String { name }
        var name: String
        var kind: String
        var line: String
        var own: Bool
    }

    static func of(agent: String, _ v: JSON) -> AgentSecrets {
        func items(_ j: JSON) -> [Item] {
            j.array.map { Item(name: $0["name"].text, kind: $0["kind"].text, line: $0["line"].text, own: $0["own"].bool ?? false) }
        }
        return AgentSecrets(agent: agent, secrets: items(v["secrets"]), others: items(v["others"]))
    }
}

extension Model {
    /// Gives `agent` the person's secret `name` to use anywhere without asking, or with
    /// `give` false takes every place of its own off (LOO-702). Its list is asked for
    /// again once the instance answers.
    func giveSecret(_ name: String, to agent: String, give: Bool) -> JSON {
        ["t": "cmd", "id": JSON(id("app.secret_give:\(agent)")), "name": JSON(give ? "secret.give" : "secret.take"),
         "args": ["name": JSON(name), "agent": JSON(agent)]]
    }

    /// `secret.give`'s or `secret.take`'s answer: the agent's list, asked for again. Whether
    /// it was one.
    func secretGiven(_ f: JSON) -> Bool {
        let id = f["id"].text
        guard id.hasPrefix("app.secret_give:") else { return false }
        if !f["error"].isNull { notice = f["error"]["message"].string ?? f["error"]["code"].text }
        var agent = String(id.dropFirst("app.secret_give:".count))
        if let cut = agent.lastIndex(of: "_") { agent = String(agent[..<cut]) }
        pending.append(askAgentUsage(agent))
        return true
    }
}
