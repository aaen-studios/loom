import Foundation

// The card an agent's spool_connect puts in its reply (docs/acp.md, "An agent connects a
// spool"), as desktop/src/model/spool_card.rs works it out: Spools' card for the entry,
// loom's knot tied to its logo, its name, address and the agents it's for, with Sign in.
// Sign in is `spool.connect`; the instance moves the card along in place, and once it
// waits for the sign-in, the phone that sent Sign in opens the sign-in page. T3 refuses
// the phone's `loom:` return address, so its card says to finish on a computer.

/// The id a Sign in's command goes as, before the card's id.
let spoolAnswer = "app.spool_connect:"

/// The ids Connect on an app and Remove go as, before what they're for.
let spoolAppAnswer = "app.spool_app:"
let spoolTidyAnswer = "app.spool_tidy:"

/// How many of a card's apps show before More apps.
let spoolAppsShown = 4

/// One of Composio's apps on its card or Spools' pane (docs/acp.md, "Composio's apps"): its
/// toolkit and name, whether the agent asked for it, how it stands (`linking`, `linked`,
/// `failed` or "" before it's asked about), why it failed, and whether its Connect is on
/// its way from here.
struct SpoolApp: Equatable, Sendable {
    var toolkit: String
    var name: String
    var asked = false
    var status = ""
    var why = ""
    var sending = false
}

/// Composio's apps as a card, `catalog.list` or an `apps` frame gives them.
func spoolApps(_ v: JSON) -> [SpoolApp] {
    v.array.map {
        let name = $0["name"].text
        return SpoolApp(toolkit: $0["toolkit"].text, name: name.isEmpty ? $0["toolkit"].text : name,
                        asked: $0["asked"].bool ?? false, status: $0["status"].text, why: $0["why"].text)
    }
}

/// What Spools' pane keeps its apps' Connect under, as a card keeps them by its id.
func spoolPaneKey(_ server: String) -> String { "pane:\(server)" }

/// What a sign-in replaced: the person's old servers and their keys nothing else uses.
struct SpoolLeftovers: Equatable, Sendable {
    var servers: [String]
    var secrets: [String]

    init?(_ v: JSON) {
        servers = v["servers"].array.map(\.text)
        secrets = v["secrets"].array.map(\.text)
        if servers.isEmpty && secrets.isEmpty { return nil }
    }

    /// "2 old servers and 2 keys it replaced", as the card says it.
    var line: String {
        func count(_ n: Int, _ one: String, _ many: String) -> String { n == 1 ? "1 \(one)" : "\(n) \(many)" }
        let old = count(servers.count, "old server", "old servers")
        return secrets.isEmpty ? "\(old) it replaced" : "\(old) and \(count(secrets.count, "key", "keys")) it replaced"
    }

    /// Their names, for the line's long press.
    var names: String { (servers + secrets).joined(separator: ", ") }
}

/// A key the entry takes, which the person types on the card.
struct SpoolKey: Equatable, Sendable {
    var name: String
    var label: String
    var placeholder: String
}

/// What the foot of a spool card says, beside its button.
enum SpoolFoot: Equatable {
    case forAgents(String)
    case connecting
    case signingIn
    case connected(Int)
    case failed(String)
    /// T3 on the phone: finished from loom on a computer.
    case computer
}

/// The foot of spool card `c`, as the desktop works it out.
func spoolFoot(_ c: Card) -> SpoolFoot {
    switch c.state {
    case "connecting": return .connecting
    case "sign_in" where c.said.isEmpty: return .signingIn
    case "sign_in", "failed": return .failed(c.said)
    case "connected": return .connected(c.tools.count)
    default:
        if connectedFromAComputer.contains(c.entry) { return .computer }
        if !c.error.isEmpty { return .failed(c.error) }
        return .forAgents("For \(c.agentNames.joined(separator: ", "))")
    }
}

/// "Connected · 12 tools", as the card says it.
func spoolConnectedLine(_ tools: Int) -> String {
    switch tools {
    case 0: return "Connected"
    case 1: return "Connected · 1 tool"
    default: return "Connected · \(tools) tools"
    }
}

/// The address as the card shows it: without `https://` and the path loom adds.
func spoolShortAddress(_ address: String) -> String {
    var bare = address
    for scheme in ["https://", "http://"] where bare.hasPrefix(scheme) { bare = String(bare.dropFirst(scheme.count)) }
    if bare.hasSuffix("/mcp") { bare = String(bare.dropLast(4)) }
    return bare
}

extension Model {
    /// Sign in, or Try again, on spool card `card` in reply `message`, for its server
    /// `server`, with the keys typed on it.
    func spoolSignIn(message: String, card: String, server: String, secrets: [String: String]) -> JSON {
        spoolErrors[card] = nil
        spoolSending.insert(card)
        spoolWaiting[card] = server
        var keys: [String: JSON] = [:]
        for (name, value) in secrets { keys[name] = JSON(value) }
        return ["t": "cmd", "id": JSON("\(spoolAnswer)\(card)"), "name": "spool.connect",
                "args": ["message": JSON(message), "card": JSON(card), "secrets": JSON.object(keys)]]
    }

    /// A spool card as the instance sent it: once one this phone signed in from waits for
    /// the sign-in, its sign-in page opens, once.
    func spoolSeen(_ c: JSON) {
        guard c["type"].text == "spool_connect" else { return }
        let id = c["id"].text
        switch c["state"].text {
        case "sign_in":
            if let server = spoolWaiting.removeValue(forKey: id), let f = signIn(server, redirect: SignInPage.redirect) {
                pending.append(f)
            }
        case "connected", "failed":
            spoolWaiting[id] = nil
            mcpStale = true
        default:
            break
        }
    }

    /// Sign in instead, on a card for a Composio server of the person's own whose key was
    /// turned away: the entry's own sign-in, which opens here once it waits for it.
    func spoolSignInInstead(message: String, card: String, server: String) -> JSON {
        _ = spoolSignIn(message: message, card: card, server: server, secrets: [:])
        return ["t": "cmd", "id": JSON("\(spoolAnswer)\(card)"), "name": "spool.connect",
                "args": ["message": JSON(message), "card": JSON(card), "secrets": JSON.object([:]), "own": false]]
    }

    /// Connect on the app `toolkit` of the Composio card `card` in reply `message`: the
    /// instance answers with the app's link, which opens in the person's browser.
    func spoolApp(message: String, card: String, toolkit: String) -> JSON {
        let key = "\(card)\t\(toolkit)"
        spoolAppsWhy[key] = nil
        spoolAppsSending.insert(key)
        return ["t": "cmd", "id": JSON("\(spoolAppAnswer)\(key)"), "name": "spool.app",
                "args": ["message": JSON(message), "card": JSON(card), "toolkit": JSON(toolkit)]]
    }

    /// Connect on one of Composio's apps in Spools' pane, for the person's server `server`.
    func spoolPaneApp(server: String, toolkit: String) -> JSON {
        let key = "\(spoolPaneKey(server))\t\(toolkit)"
        spoolAppsWhy[key] = nil
        spoolAppsSending.insert(key)
        return ["t": "cmd", "id": JSON("\(spoolAppAnswer)\(key)"), "name": "catalog.app",
                "args": ["server": JSON(server), "toolkit": JSON(toolkit)]]
    }

    /// Remove, on what a card's sign-in replaced.
    func spoolTidy(message: String, card: String) -> JSON {
        spoolErrors[card] = nil
        spoolTidying.insert(card)
        return ["t": "cmd", "id": JSON("\(spoolTidyAnswer)\(card)"), "name": "spool.tidy",
                "args": ["message": JSON(message), "card": JSON(card)]]
    }

    /// More apps, or fewer, on a card.
    func spoolToggleMoreApps(_ card: String) {
        if spoolMoreApps.remove(card) == nil { spoolMoreApps.insert(card) }
    }

    /// A card's or pane's apps as this phone has them: Connect on its way, and why one
    /// was refused.
    func spoolAppsSeen(_ key: String, _ apps: [SpoolApp]) -> [SpoolApp] {
        apps.map {
            var a = $0
            let k = "\(key)\t\(a.toolkit)"
            a.sending = spoolAppsSending.contains(k)
            if let why = spoolAppsWhy[k] { a.why = why }
            return a
        }
    }

    /// Connect's answer, or Remove's: an app's link opens in the person's browser, and a
    /// refusal shows where it was pressed.
    func spoolAppAnswered(_ id: String, link: String, error: String?) {
        if id.hasPrefix(spoolTidyAnswer) {
            let card = String(id.dropFirst(spoolTidyAnswer.count))
            spoolTidying.remove(card)
            if let error { spoolErrors[card] = error } else { mcpStale = true }
            return
        }
        let key = String(id.dropFirst(spoolAppAnswer.count))
        spoolAppsSending.remove(key)
        if let error {
            spoolAppsWhy[key] = error
        } else if let url = URL(string: link), !link.isEmpty {
            toBrowse = url
        }
    }

    /// Sign in's answer: the card's own changes say how it goes, and a refusal shows on
    /// the card.
    func spoolAnswered(_ id: String, error: String?) {
        let card = String(id.dropFirst(spoolAnswer.count))
        spoolSending.remove(card)
        if let error {
            spoolWaiting[card] = nil
            spoolErrors[card] = error
        }
    }
}
