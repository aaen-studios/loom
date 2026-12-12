import Foundation
import UIKit

/// A stand-in for the core that answers with sample frames, for SwiftUI previews and for
/// working on the screens without an instance (`-sample` at launch, or a build without
/// LoomCore.xcframework). It says what the real core says, in the same shapes
/// (core/README.md), and holds nothing the app relies on.
final class SampleCore: CoreLink, @unchecked Sendable {
    private let queue = DispatchQueue(label: "loom.sample-core")
    private let inbox: Inbox
    private var seq = 100
    private var next = 0
    private var signedIn: Bool
    private var linkWaiting = false
    private var agents: [JSON]
    private var conversations: [JSON]
    private var chatBrains: [String:JSON] = [:]
    var messages: [String: [JSON]]
    /// What Acta, T3 and Spools keep as the person uses them (SampleIntegrations.swift).
    var kept = SampleKept()
    /// Settings › Voice and the mic's dictation (SampleVoice.swift).
    var voice = SampleVoice()
    /// Settings › Secrets, and the values `secret.reveal` gives (SampleVault.swift).
    var vault = SampleVault()
    /// Each agent's computer, and what the person typed on it (SampleComputer.swift).
    var computer = SampleComputer()
    /// The packages installed from the component shop (SampleShop.swift).
    var shop = SampleShop()
    /// The live views, with `-liveViews` at launch (SampleLive.swift).
    var liveViews = SampleLive()
    /// The person's apps, as `app.save` and `app.remove` change them (SampleWeft.swift).
    var apps: [JSON] = Sample.apps
    /// `-weftThen`'s view, until it's on screen and starts changing (SampleWeft.swift).
    var weftThen: String?
    private var runs: [JSON] = []
    private var tools: [JSON] = []
    private var approvals: [JSON] = []
    /// The agent list's folders.
    private var groups: [JSON] = Sample.groups
    /// The person's routines, as Settings → Routines changes them.
    private var routines: [JSON] = Sample.routines
    /// The Builder's workers in Background mode, with `-workers` at launch (Workers.swift).
    private var workers: [JSON] = ProcessInfo.processInfo.arguments.contains("-workers") ? Sample.workers() : []
    /// The person's own emoji, the ones deleted, and Recently used.
    private var own: [JSON] = Sample.own
    private var gone: [JSON] = []
    private var recent: [String] = ["🎉", "👍", "😭"]
    private var stopped = false
    /// `-uncached` has each chat's messages come as they do for a chat the core hasn't
    /// fetched yet, the first time it's opened on a phone: none at first, then all of them
    /// 6 s later, long enough for a slow simulator to have drawn the chat waiting for them
    /// (LOO-751). `filled` says which are being fetched (false) and which came (true).
    private let uncached = ProcessInfo.processInfo.arguments.contains("-uncached")
    private var filled: [String: Bool] = [:]

    /// Which loom it stands in for, by its folder: "" for the first, at loom.example.com,
    /// and any other at work.example.com, with two of the agents, for the screens of a
    /// phone signed in to several (`-looms` at launch, `Looms`).
    private let loom: String

    init(inbox: Inbox, signedIn: Bool = true, loom: String = "") {
        self.inbox = inbox
        self.signedIn = signedIn
        self.loom = loom
        let s = Sample.self
        agents = loom.isEmpty ? s.agents : s.agents.filter { ["a_2", "a_4"].contains($0["id"].text) }
        conversations = s.conversations
        messages = s.messages
        messages["c_2", default: []] += s.integrationMessages
        messages["c_2", default: []] += s.voiceMessages
        messages["c_1", default: []] += s.vaultMessages
        // A few of the Gardener's messages are pinned, as they would be on an instance.
        for (n, id) in ["msg_42", "msg_43", "msg_40", "msg_44"].enumerated() {
            guard let i = messages["c_4"]?.firstIndex(where: { $0["id"].text == id }), case .object(var m) = messages["c_4"]![i] else { continue }
            m["pinned"] = ["at": JSON(1795187400000 + n * 60_000), "by": "d_4"]
            messages["c_4"]![i] = .object(m)
        }
        // The Builder put ✅ on the person's question, the person 👍 and 😂 on its answer,
        // and both 🎉 on its last (docs/chat.md, "Reactions").
        for (id, list) in [("msg_3", [("✅", "a_1")]), ("msg_4", [("👍", "u_1"), ("😂", "u_1")]), ("msg_9", [("🎉", "u_1"), ("🎉", "a_1")])] {
            guard let i = messages["c_1"]?.firstIndex(where: { $0["id"].text == id }), case .object(var m) = messages["c_1"]![i] else { continue }
            m["reactions"] = .array(list.enumerated().map { n, r in ["emoji": JSON(r.0), "by": JSON(r.1), "at": JSON(1795187200000 + n * 1000)] })
            messages["c_1"]![i] = .object(m)
        }
        runs = s.runs
        tools = s.tools
        approvals = s.approvals + [s.vaultApproval]
        // `-steps` adds a turn of the Builder's with a step of each kind, done, and `-steps
        // working` holds it on its last step, `-steps thinking` just after it, and `-steps
        // thought` there with a thought streaming, for screenshots of steps.
        let args = ProcessInfo.processInfo.arguments
        if let i = args.firstIndex(of: "-steps") {
            let mode = i + 1 < args.count ? args[i + 1] : ""
            let live = ["working", "thinking", "thought"].contains(mode)
            messages["c_1", default: []] += s.stepsTurn(working: live)
            tools += s.stepsTools(working: mode == "working")
            if live { runs.append(["run": "run_70", "conversation": "c_1", "agent": "a_1", "message": "msg_71", "kind": "run.started"]) }
            if mode == "thought" {
                later(1) { [self] in
                    tell(["t": "delta", "run": "run_70", "message": "msg_71", "block": 4, "kind": "thought", "pos": 0, "text": JSON(Sample.stepsThought)])
                }
            }
        }
        // `-failed` adds a turn of the Builder's that failed, for screenshots of its card.
        if args.contains("-failed") { messages["c_1", default: []] += Sample.failedTurn }
        // `-handed` adds two turns of the Builder's handed on to workers, one done and one at
        // work (with `-workers`), for screenshots of their lines (LOO-825).
        if args.contains("-handed") { messages["c_1", default: []] += Sample.handedTurns }
        // `-joined` adds two messages of the person's in a row and a reply of the Builder's in
        // three blocks of words after its steps, for screenshots of joined bubbles (LOO-172).
        if args.contains("-joined") { messages["c_1", default: []] += Sample.joinedTurn }
        // `-chatApps` adds asks from Discord to the Builder's chat: the person's own, with where it
        // came from and where its reply went, and two of someone else's, each a line, whose
        // thread has their message (LOO-709).
        if args.contains("-chatApps") {
            messages["c_1", default: []] += Sample.chatAppTurns
            messages["c_dc"] = Sample.chatAppThread
            conversations.append(["id": "c_dc", "agent": "a_1", "title": "#mc-admins · Ola", "asked_by": "discord:t_1", "at": 1795187500000, "last": 1795187500000, "replied": 1795187500000])
        }
        // `-access` adds a turn of the Builder's whose tool on the Desk PC is off, with loom's
        // access card, as the phone sees it; `-access here` one for this iPhone's own tool,
        // which answers it here; and `-access allowed`, `ask`, `declined` or `closed` the
        // Desk PC's card answered, for screenshots of the card (Access.swift).
        if let i = args.firstIndex(of: "-access") {
            messages["c_1", default: []] += Sample.accessTurn(i + 1 < args.count && !args[i + 1].hasPrefix("-") ? args[i + 1] : "")
        }
        // `-tables` adds turns of the Builder's with tables, a task list, strikethrough and a
        // footnote, the first long enough to be cut, for screenshots of them (LOO-583).
        // `-tables live` has the wide one come a moment after the chat opens, as a reply
        // does, so it shows whole.
        if let i = args.firstIndex(of: "-tables") {
            if i + 1 < args.count, args[i + 1] == "live" {
                messages["c_1", default: []] += Sample.tableTurns.dropLast()
                later(1.5) { [self] in
                    event("message.created", ["conversation": "c_1", "message": Sample.tableTurns[Sample.tableTurns.count - 1]])
                }
            } else {
                messages["c_1", default: []] += Sample.tableTurns
            }
        }
        // `-weft name` adds a turn of the Builder's that shows the gallery's view `name`, and
        // `-weft` alone a turn for each of its views, for screenshots of views.
        if let i = args.firstIndex(of: "-weft") {
            let name = i + 1 < args.count && !args[i + 1].hasPrefix("-") ? args[i + 1] : nil
            messages["c_1", default: []] += Sample.weftTurns(name)
            // `-weftThen` has it change as its script drew it once pressed, once it's on
            // screen, for recordings of its motion.
            if args.contains("-weftThen") { weftThen = name }
        }
        // `-shopCards` adds a turn of the Builder's with a package to install and one to
        // publish, each on its card, and `-shopCards installed` has the first installed,
        // for screenshots of the shop's cards (SampleShop.swift).
        if let i = args.firstIndex(of: "-shopCards") {
            messages["c_1", default: []] += Sample.shopTurn(installed: i + 1 < args.count && args[i + 1] == "installed")
        }
        // `-apps` adds the Builder's turns that made a drum machine and saved it as one of
        // the person's apps, for screenshots of its chip, the search and its sheet.
        if args.contains("-apps") { messages["c_1", default: []] += Sample.appTurns() }
        // `-liveViews` adds the Builder's Phase 6 dashboard, live, and two more live views
        // in the list beside the routines (SampleLive.swift).
        startLiveViews(args)
        // `-many` lists seven agents, as a person with that many has them (SampleList.swift).
        if args.contains("-many") { Sample.many(agents: &agents, conversations: &conversations, messages: &messages, groups: &groups) }
        // `-empty` has no agents yet, for the list's empty state.
        if args.contains("-empty") {
            agents = []
            conversations = []
            groups = []
            runs = []
            approvals = []
        }
        // `-longChats` puts 150 older messages before each chat's own, as a page the core
        // gives of a long chat.
        if args.contains("-longChats") {
            for c in conversations {
                let id = c["id"].text, agent = c["agent"].text
                guard !agent.isEmpty, let first = messages[id]?.first?["at"].int else { continue }
                messages[id] = (0..<150).map { n -> JSON in
                    let at = JSON(first - (150 - n) * 60_000)
                    let text = JSON(n % 2 == 0 ? "Older question \(n / 2 + 1) about the plan for this week, and what's left of it?" : "An older answer, number \(n / 2 + 1). It runs over a few lines on a phone, as most replies do, so the chat is tall before its newest messages.")
                    return n % 2 == 0
                        ? ["id": JSON("msg_old_\(id)_\(n)"), "conversation": JSON(id), "role": "person", "from": "d_4", "at": at, "blocks": [["kind": "text", "text": text]]]
                        : ["id": JSON("msg_old_\(id)_\(n)"), "conversation": JSON(id), "role": "agent", "agent": JSON(agent), "at": at, "blocks": [["kind": "text", "text": text]]]
                } + (messages[id] ?? [])
            }
        }
        stream(args, conversations: conversations)
        queue.async { [self] in
            if self.signedIn {
                connect()
            } else {
                tell(conn("signed_out", why: "not logged in"))
            }
        }
    }

    /// A picture of a computer's screen, as the core hands on a binary message.
    func tell(_ p: Picture) {
        if !stopped { inbox.push(p) }
    }

    func tell(_ f: JSON) {
        if !stopped { inbox.push(f) }
    }

    func later(_ seconds: Double, _ work: @escaping @Sendable () -> Void) {
        queue.asyncAfter(deadline: .now() + seconds, execute: work)
    }

    /// What `messages.search` finds, as the instance finds it (protocol.md): messages with
    /// every word of `query`, the last as a prefix, in their text, newest first, each
    /// with the words around the match on one line and each matched word between U+0002
    /// and U+0003.
    private func searched(_ query: String) -> [JSON] {
        let words = query.lowercased().split(separator: " ").map(String.init)
        guard !words.isEmpty else { return [] }
        var out: [(at: Int, json: JSON)] = []
        for (_, list) in messages {
            for m in list {
                let text = m["blocks"].array.filter { $0["kind"].text == "text" }.map(\.["text"].text).joined(separator: " ")
                let flat = text.split(whereSeparator: \.isWhitespace).joined(separator: " ").replacingOccurrences(of: "**", with: "")
                let tokens = flat.split(separator: " ").map(String.init)
                let found = words.enumerated().allSatisfy { n, w in
                    tokens.contains { t in
                        let bare = t.lowercased().trimmingCharacters(in: .punctuationCharacters)
                        return n == words.count - 1 ? bare.hasPrefix(w) : bare == w
                    }
                }
                guard found else { continue }
                let first = tokens.firstIndex { t in words.contains { t.lowercased().trimmingCharacters(in: .punctuationCharacters).hasPrefix($0) } } ?? 0
                let shown = tokens[max(0, first - 4)..<min(tokens.count, first + 10)].map { t -> String in
                    let bare = t.lowercased().trimmingCharacters(in: .punctuationCharacters)
                    return words.contains { bare.hasPrefix($0) } ? "\u{2}\(t)\u{3}" : t
                }
                out.append((m["at"].int ?? 0, ["message": m, "snippet": JSON(shown.joined(separator: " "))]))
            }
        }
        return out.sorted { $0.at > $1.at }.prefix(30).map(\.json)
    }

    /// `core.conn` as the core says it, with the loom's address and which instance it is
    /// once it knows them.
    private func conn(_ state: String, why: String? = nil) -> JSON {
        var f: [String: JSON] = ["t": "core.conn", "state": JSON(state)]
        if let why { f["why"] = JSON(why) }
        if signedIn || state != "signed_out" {
            f["server"] = JSON(loom.isEmpty ? "https://loom.example.com" : "https://work.example.com")
            f["instance"] = JSON(loom.isEmpty ? "66687aadf862bd77" : "8f2c41d09a7be310")
        }
        return .object(f)
    }

    private func connect() {
        tell(conn("connecting"))
        tell(conn("live"))
        // What's new, at launch with `-whatsNew`, for its screenshots.
        var welcome: [String: JSON] = ["t": "welcome", "version": 1, "user": "u_1", "username": "sam", "device": "d_4", "seq": JSON(seq), "reset": false, "has_password": false]
        if ProcessInfo.processInfo.arguments.contains("-whatsNew") { welcome["whatsnew"] = .array(Sample.releases) }
        tell(.object(welcome))
        tell(["t": "synced", "seq": JSON(seq)])
        // `-weftInvalid`: the shown view's form sent empty and refused, for its pictures.
        if let refused = Sample.refused() {
            later(1.5) { [self] in tell(refused) }
        }
        if ProcessInfo.processInfo.arguments.contains("-remindNow") { remindSoon() }
        // `-storeBar update` or `-storeBar server`: the update bar, for its screenshots.
        let args = ProcessInfo.processInfo.arguments
        if let i = args.firstIndex(of: "-storeBar"), i + 1 < args.count {
            tell(args[i + 1] == "server" ? ["t": "core.store", "server": "0.7.3"] : ["t": "core.store", "version": "0.7.2", "url": "https://apps.apple.com/app/testflight/id899247664"])
        }
    }

    func event(_ kind: String, _ fields: [String: JSON]) {
        seq += 1
        var f = fields
        f["t"] = "event"
        f["kind"] = JSON(kind)
        f["seq"] = JSON(seq)
        f["at"] = JSON(Sample.now())
        tell(.object(f))
        apply(kind, .object(f))
    }

    /// A routine made or changed from its page: what changed goes on it, as the instance
    /// keeps it, and `routine.updated` says so.
    private func putRoutine(_ f: JSON) {
        let a = f["args"]
        guard case .object(let args) = a else { return }
        var id = a["id"].text
        var r: [String: JSON] = [:]
        if let old = routines.first(where: { $0["id"].text == id }), case .object(let o) = old {
            r = o
        } else {
            next += 1
            id = "rt_n\(next)"
            r = ["id": JSON(id), "on": true, "last": .null, "cost": ["runs": 0]]
        }
        for (k, v) in args where !["id", "webhook"].contains(k) {
            r[k] = k == "gate" && v.isNull ? .null : v
        }
        if a["webhook"].bool == true, r["hook"]?.text.isEmpty ?? true { r["hook"] = JSON("h_\(id)") }
        if a["webhook"].bool == false { r["hook"] = .null }
        if let s = args["schedule"] {
            let times = s["times"].array.map(\.text).joined(separator: ", ")
            r["when"] = s.isNull ? JSON("") : JSON(s["every"].int.map { "every \($0) minutes" } ?? "at \(times)")
        }
        let on = r["on"]?.bool ?? true
        r["next"] = on && !(r["schedule"]?.isNull ?? true) ? JSON(Sample.now() + 2 * 3600 * 1000) : 0
        if a["on"].bool == true { r["failures"] = 0 }
        routines.removeAll { $0["id"].text == id }
        routines.append(.object(r))
        tell(["t": "result", "id": f["id"], "ok": true, "value": ["routine": .object(r)]])
        event("routine.updated", ["routine": .object(r)])
        if a["on"].bool == true { turnOn(id) }
    }

    private func apply(_ kind: String, _ e: JSON) {
        switch kind {
        case "message.created":
            let c = e["conversation"].text
            messages[c, default: []].removeAll { $0["id"] == e["message"]["id"] }
            messages[c, default: []].append(e["message"])
        case "message.updated":
            let c = e["conversation"].text
            if let i = messages[c]?.firstIndex(where: { $0["id"] == e["message"]["id"] }) {
                messages[c]![i] = e["message"]
            }
        case "run.started": runs.append(e)
        case "run.finished":
            runs.removeAll { $0["run"] == e["run"] }
            approvals.removeAll { $0["run"] == e["run"] }
        case "tool.started": tools.append(e)
        case "tool.finished":
            if let i = tools.firstIndex(where: { $0["call"] == e["call"] }), case .object(var t) = tools[i] {
                t["status"] = e["status"]
                tools[i] = .object(t)
            }
        case "approval.needed": approvals.append(e)
        case "approval.answered": approvals.removeAll { $0["call"] == e["call"] }
        default: break
        }
    }

    func send(_ frame: JSON) {
        queue.async { [self] in take(frame) }
    }

    func stop() {
        queue.sync { stopped = true }
    }

    private func take(_ f: JSON) {
        switch f["t"].text {
        case "link.cancel":
            linkWaiting = false
        case "login", "link":
            // A code waits for a yes on the device that showed it, as an instance's does,
            // which the sample gives after a few seconds.
            if f["t"].text == "link" {
                linkWaiting = true
                later(0.4) { [self] in
                    tell(["t": "core.login", "id": f["id"], "waiting": true, "check": "4821", "expires": JSON(Sample.now() + 300_000), "ask_on": [["name": "Elliot's PC", "kind": "windows", "online": true]]])
                }
            }
            later(f["t"].text == "link" ? 4 : 0.6) { [self] in
                if f["t"].text == "link" && !linkWaiting { return }
                if f["t"].text == "login" && f["password"].text.isEmpty {
                    tell(["t": "core.login", "id": f["id"], "error": ["code": "bad_password", "message": "That username and password don't match."]])
                    return
                }
                signedIn = true
                tell(["t": "core.login", "id": f["id"], "ok": true, "user": "u_1", "device": "d_4", "kept": true])
                connect()
            }
        case "logout":
            signedIn = false
            tell(conn("signed_out", why: "logged out"))
        case "store.hide":
            tell(["t": "core.store"])
        case "core.get":
            tell(data(f))
        case "send":
            reply(to: f)
        case "approve":
            let call = f["call"].text
            guard let a = approvals.first(where: { $0["call"].text == call }) else {
                tell(["t": "error", "code": "already_answered", "message": "Someone already answered that."])
                return
            }
            let allow = f["allow"].bool ?? false
            event("approval.answered", ["call": JSON(call), "allow": JSON(allow), "always": false, "by": "d_4"])
            finish(run: a["run"].text, call: call, allowed: allow)
        case "cancel":
            let run = f["run"].text
            if let r = runs.first(where: { $0["run"].text == run }) {
                event("message.created", ["conversation": r["conversation"], "message": ["id": r["message"], "conversation": r["conversation"], "role": "agent", "agent": r["agent"], "run": JSON(run), "at": JSON(Sample.now()), "blocks": [["kind": "text", "text": "Stopped."]]]])
                event("run.finished", ["run": JSON(run), "status": "cancelled"])
            }
        case "file.upload":
            let path = f["path"].text
            let size = (try? FileManager.default.attributesOfItem(atPath: path)[.size] as? Int) ?? 0
            later(0.4) { [self] in
                let name = (path as NSString).lastPathComponent
                let mime = name.hasSuffix(".jpg") ? "image/jpeg" : "application/octet-stream"
                tell(["t": "core.file", "id": f["id"], "file": ["file": JSON("sample-\(name)"), "name": JSON(name), "mime": JSON(mime), "size": JSON(size)]])
            }
        case "cmd":
            // The person's MCP servers, as the sample's sign-in card needs them, and a
            // sign-in, which sample servers can't do. The files the composer's @ picker
            // finds, and a file a message mentions, kept as the person's.
            switch f["name"].text {
            case "messages.search":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["results": .array(searched(f["args"]["query"].text))]])
            case "link.create":
                // A code to add a device, and a Mac asking to be added with it soon after.
                let code = "K7QF-M2XD"
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["code": JSON(code), "expires": JSON(Sample.now() + 600_000), "qr": JSON("loom://add?a=https%3A%2F%2Floom.example.com&c=\(code)&i=i_1&k=sample"), "text": JSON("\(code)@loom.example.com")]])
                later(3) { [self] in
                    event("link.asked", ["ask": ["id": "la_1", "name": "Elliot's MacBook", "kind": "macos", "check": "4821", "expires": JSON(Sample.now() + 300_000)]])
                }
            case "link.answer":
                tell(["t": "result", "id": f["id"], "ok": true, "value": [:]])
                event("link.answered", ["ask": f["args"]["ask"], "allow": f["args"]["allow"], "by": "d_4"])
            case "device.list":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["devices": [
                    ["id": "d_1", "name": "Desk PC", "kind": "windows", "at": 1, "seen": JSON(Sample.now() - 3_600_000), "online": false],
                    ["id": "d_2", "name": "Elliot's MacBook", "kind": "macos", "at": 2, "seen": JSON(Sample.now()), "online": true],
                    ["id": "d_4", "name": "iPhone", "kind": "ios", "at": 3, "seen": JSON(Sample.now()), "online": true],
                ]]])
            case "whatsnew.list":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["releases": .array(Sample.releases), "unseen": []]])
            case "whatsnew.hide":
                tell(["t": "result", "id": f["id"], "ok": true, "value": [:]])
                event("whatsnew.hidden", ["version": f["args"]["version"]])
            case "device.revoke", "password.set":
                tell(["t": "result", "id": f["id"], "ok": true, "value": [:]])
            case "mcp.sign_in", "mcp.signed_in":
                later(0.4) { [self] in
                    tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "sign_in_failed", "message": "Sample servers can't be signed in to."]])
                }
            case "agent.group", "agent.hide", "group.create", "group.update", "group.delete":
                folders(f)
            case "sidebar.order":
                order(f)
            case "room.update" where !f["args"]["group"].isNull:
                order(f)
            case "room.create":
                makeRoom(f)
            case "agent.files":
                let query = f["args"]["query"].text.lowercased()
                let found = Sample.folder.filter { query.isEmpty || $0["path"].text.lowercased().contains(query) }
                later(0.1) { [self] in
                    tell(["t": "result", "id": f["id"], "ok": true, "value": ["files": .array(found)]])
                }
            // What the composer's + menu lists.
            case "skill.list":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["skills": .array(Sample.skills)]])
            case "routine.list":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["routines": .array(routines)]])
            case "draft.answer":
                answerDraft(f)
            case "routine.put":
                putRoutine(f)
            case "routine.delete":
                let id = f["args"]["id"]
                routines.removeAll { $0["id"] == id }
                tell(["t": "result", "id": f["id"], "ok": true, "value": [:]])
                event("routine.deleted", ["routine": id])
            case "routine.runs":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["runs": .array(Sample.runs(of: f["args"]["id"].text))]])
            case "routine.revisions":
                // Sort the inbox's script, taught a sender by its agent (LOO-455).
                let now = Sample.now()
                let versions: [JSON] = f["args"]["id"] == "rt_7" ? [
                    ["revision": 2, "by": "a_3", "by_name": "Postmaster", "at": JSON(now - 3_600_000), "what": "changed its script", "line": "Postmaster changed its script"],
                    ["revision": 1, "by": "d_1", "by_name": "You", "at": JSON(now - 5 * 86_400_000), "what": "made it", "line": "You made it"],
                ] : []
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["revisions": .array(versions)]])
            case "routine.rollback":
                tell(["t": "result", "id": f["id"], "ok": true, "value": [:]])
            case "routine.state":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["state": f["args"]["id"] == "rt_7" ? Sample.labelState : [:]]])
            case "routine.test":
                if f["args"]["gate"].isNull && routines.contains(where: { $0["id"] == f["args"]["id"] && $0["gate"]["kind"] == "mail" }) {
                    // A routine card's Test the gate, on its gate as it's kept.
                    later(0.4) { [self] in
                        tell(["t": "result", "id": f["id"], "ok": true, "value": ["status": "wake", "printed": "", "errors": "", "posted": [], "wrote": [],
                                                                                  "said": "2 new since the last check"]])
                    }
                    return
                }
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["status": "quiet", "printed": "{\"labelled\": 3}", "errors": "", "posted": [],
                                                                          "wrote": ["set since"], "steered": false, "said": "Its script ran."]])
            case "routine.next":
                // Every two hours from now, as the instance would work it out, and what it
                // would cost with the gate as it is.
                let hour = 3_600_000
                let start = (Sample.now() / hour + 1) * hour
                let gate = f["args"]["gate"]
                let estimate: JSON = gate["kind"] == "mail" ? Sample.mailEstimate
                    : gate.isNull && f["args"]["script_only"].bool != true
                    ? ["checks": 12, "gated": false, "when": "Every 2 hours", "hours": "08:00–20:00, every day", "gate": "Wakes its agent every time", "said": "12 turns a day", "warn": true]
                    : ["checks": 12, "gated": true, "when": "Every 2 hours", "hours": "08:00–20:00, every day", "gate": "Wakes its agent when its script says so", "said": "12 checks a day · its agent runs only when its script says so", "warn": false]
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["next": [JSON(start), JSON(start + 2 * hour), JSON(start + 4 * hour)], "when": "", "tz": "Europe/Oslo", "estimate": estimate]])
            case "conversation.read":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["read": f["args"]["at"]]])
            case "defaults.get":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["defaults": ["config": ["claude": ["thought_level": "medium"]], "permission": "ask"]]])
            case "files.recent":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["files": .array(Sample.recent)]])
            case "link.preview":
                // A link pasted in the composer, looked up as the instance does, with its
                // preview picture.
                let url = f["args"]["url"].text
                later(0.3) { [self] in
                    tell(["t": "result", "id": f["id"], "ok": true, "value": ["link": ["title": "Watering schedule for balcony tomatoes", "site": JSON(siteOf(url)), "image": "sample-dusk"]]])
                }
            case "access.answer":
                answerAccess(f)
            case "message.pin":
                pin(f)
            case "message.react":
                react(f)
            case "messages.pinned":
                // The newest pin first, a page at a time after `before`, as the instance gives them.
                let all = (messages[f["args"]["conversation"].text] ?? [])
                    .filter { !$0["pinned"].isNull }
                    .sorted { ($0["pinned"]["at"].int ?? 0) > ($1["pinned"]["at"].int ?? 0) }
                let limit = f["args"]["limit"].int ?? 50
                var from = 0
                if let before = f["args"]["before"].string, let i = all.firstIndex(where: { $0["id"].text == before }) { from = i + 1 }
                let page = Array(all.dropFirst(from).prefix(limit))
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["messages": .array(page), "count": JSON(all.count), "more": JSON(from + page.count < all.count)]])
            case "routine.run":
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["run": ["id": "rr_1"]]])
            case "voice.get", "voice.put", "voice.key", "voice.card":
                voiceCmd(f)
            case "emoji.add", "emoji.rename", "emoji.delete", "emoji.restore":
                ownEmoji(f)
            case "worker.list":
                let mine = workers.filter { $0["agent"] == f["args"]["agent"] }
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["workers": .array(mine), "most": 3, "tokens_today": 41_000, "budget": 1_000_000]])
            case "worker.peek":
                let w = workers.first { $0["id"] == f["args"]["worker"] } ?? .null
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["worker": w, "steps": .array(Sample.workerSteps[w["id"].text] ?? []), "words": ""]])
            case "worker.stop", "worker.stop_all":
                for (i, w) in workers.enumerated() where w["id"] == f["args"]["worker"] || w["agent"] == f["args"]["agent"] {
                    guard case .object(var o) = w else { continue }
                    o["state"] = "stopped"
                    workers[i] = .object(o)
                    event("worker.updated", ["worker": .object(o)])
                }
                tell(["t": "result", "id": f["id"], "ok": true, "value": [:]])
            case "acp.picker":
                let args = f["args"]
                let agent = agents.first { $0["id"] == args["agent"] } ?? .null
                let moved = chatBrains[args["conversation"].text] ?? .null
                let chat = moved["program"].string ?? agent["acp_agent"].text
                let editing = args["editor"].bool == true
                let current = editing ? agent["acp_agent"].text : chat
                let samples = [("claude", "Claude", ["Opus 5.5", "Sonnet"]), ("codex", "Codex", ["GPT-6.3"]),
                               ("devin", "Devin", ["Adaptive", "SWE", "GPT-6.3 Astra"])]
                let programs: [JSON] = samples.sorted { $0.0 == current && $1.0 != current }.map { name, title, models in
                    let choices: [JSON] = models.map { ["value": JSON($0), "name": JSON($0)] }
                    let effort: JSON = ["category":"thought_level", "name":"Effort", "id":"effort", "value":"High",
                                          "options":[["value":"Low","name":"Low"],["value":"High","name":"High"]]]
                    let model: JSON = ["category":"model", "name":"Model", "id":"model", "value":JSON(models[0]), "options":.array(choices)]
                    let own = agent["acp_agent"].text == name ? agent["config"] : .null
                    return ["name":JSON(name), "title":JSON(title), "options":[model, effort], "defaults":editing ? .null : own,
                            "config":editing ? own : (name == current ? moved["config"] : .null)]
                }
                tell(["t":"result","id":f["id"],"ok":true,"value":["current":JSON(current),"chat":JSON(chat),"programs":.array(programs)]])
            case "conversation.move":
                chatBrains[f["args"]["conversation"].text] = f["args"]
                tell(["t":"result","id":f["id"],"ok":true,"value":[:]])
            case "acp.list":
                // Two brains, for a new agent's (LOO-71), Claude Code's with its plan's
                // limits (LOO-335): the session's resetting in a few hours, the week's on a
                // weekday.
                let now = Sample.now()
                let limits: JSON = ["plan": "Claude Max", "session": ["used": 42, "resets": JSON(now + 3 * 3_600_000)], "week": ["used": 78, "resets": JSON(now + 4 * 86_400_000)]]
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["programs": [["name": "claude", "title": "Claude Code", "limits": limits], ["name": "codex", "title": "Codex"]], "computers": true]])
            case "agent.summary":
                // What an agent used (LOO-490): this month on two models, and one its chat
                // fell back to; and the secrets it may use, and the others (LOO-702).
                let knows = vault.knows(f["args"]["agent"].text)
                tell(["t": "result", "id": f["id"], "ok": true, "value": [
                    "secrets": .array(knows.secrets), "others": .array(knows.others),
                    "memories": 12, "skills": 4, "tables": 1, "files": 38, "bytes": 1_204_000, "routines": 2,
                    "tokens_today": 412_000, "tokens_month": 18_600_000,
                    "models_month": [
                        ["model": "opus", "name": "Opus 5.5", "tokens": 12_100_000, "fallback": false],
                        ["model": "sonnet", "name": "Sonnet 5.5", "tokens": 5_300_000, "fallback": true],
                        ["model": "", "name": "Earlier", "tokens": 1_200_000, "fallback": false],
                    ],
                ]])
            case "agent.update":
                let args = f["args"]
                guard let i = agents.firstIndex(where: { $0["id"] == args["agent"] }),
                      case .object(var next) = agents[i] else { return }
                if !args["acp_agent"].isNull {
                    let chat = args["conversation"].text
                    if args["move_chat"].bool == true {
                        chatBrains[chat] = ["program": args["acp_agent"]]
                    } else if chatBrains[chat] == nil {
                        chatBrains[chat] = ["program": agents[i]["acp_agent"], "config": agents[i]["config"]]
                    }
                    next["config"] = .null
                }
                for key in ["name", "for", "instructions", "color", "shape", "permission", "private", "acp_agent"] where !args[key].isNull {
                    next[key] = args[key]
                }
                if case .object(let changes) = args["config"] {
                    var config = stringsOf(next["config"] ?? .null)
                    for (key, value) in changes { config[key] = value.string }
                    next["config"] = .object(config.mapValues { JSON($0) })
                }
                agents[i] = .object(next)
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["agent": agents[i]]])
                event("agent.updated", ["agent": agents[i]])
            case "agent.create":
                // Made as the instance makes it, its thread idle at first.
                let a = f["args"]
                let id = "a_new_\(agents.count + 1)"
                let agent: JSON = ["id": JSON(id), "name": a["name"], "color": JSON(a["color"].string ?? "periwinkle"), "acp_agent": a["acp_agent"], "permission": "ask", "revision": 1]
                agents.append(agent)
                conversations.append(["id": JSON("c_\(id)"), "agent": JSON(id), "title": "", "at": JSON(Sample.now()), "last": JSON(Sample.now())])
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["agent": agent]])
                event("agent.created", ["agent": agent])
            case "computer.watch", "computer.take", "computer.give", "computer.input":
                computerCmd(f)
            case "agent.file":
                let path = f["args"]["path"].text
                let name = (path as NSString).lastPathComponent
                let picture = isPicture(name)
                tell(["t": "result", "id": f["id"], "ok": true, "value": ["file": ["file": JSON(picture ? "sample-leaf" : "sample-\(name)"), "name": JSON(name), "mime": JSON(picture ? "image/png" : "text/markdown"), "size": 2_400]]])
            default:
                // Acta, T3 and Spools, and the person's MCP servers.
                if !vaultCmd(f) && !weftCmd(f) && !shopCmd(f) && !liveViewCmd(f) { _ = integrations(f) }
            }
        case "voice.listen", "voice.stop", "voice.cancel", "voice.voices", "voice.speak":
            voiceFrame(f)
        case "live.start", "live.mute", "live.end":
            liveFrame(f, name: agents.first { $0["id"] == f["agent"] }?["name"].text ?? "")
        case "emoji.typed", "emoji.find", "emoji.picker":
            tell(emoji(f))
        case "emoji.used":
            recent.removeAll { $0 == f["emoji"].text }
            recent.insert(f["emoji"].text, at: 0)
        case "emoji.file":
            if let path = Sample.picture("sample-leaf") {
                tell(["t": "core.file", "id": f["id"], "path": JSON(path)])
            }
        case "file.get":
            if let path = Sample.picture(f["file"].text) ?? Sample.pushedFile(f["file"].text) {
                tell(["t": "core.file", "id": f["id"], "path": JSON(path)])
            } else {
                tell(["t": "core.file", "id": f["id"], "error": ["code": "not_found", "message": "Sample files aren't kept."]])
            }
        default:
            break
        }
    }

    /// What the core says to the composer's emoji (core/README.md), from the sample's few:
    /// the suggestion row or a replacement for what's typed, the picker's search, and its
    /// groups.
    private func emoji(_ f: JSON) -> JSON {
        let tone = f["tone"].int ?? 0
        func item(_ e: Sample.EmojiEntry) -> JSON {
            let shown = e.tones && tone > 0 ? e.emoji + String(UnicodeScalar(0x1F3FA + tone)!) : e.emoji
            return ["emoji": JSON(shown), "names": JSON(e.names), "tones": JSON(e.tones)]
        }
        func custom(_ c: JSON) -> JSON {
            let token = "<\(c["animated"].bool == true ? "a" : ""):\(c["name"].text):\(c["id"].text)>"
            return ["emoji": JSON(token), "custom": c["id"], "names": JSON([c["name"].text]), "animated": c["animated"]]
        }
        switch f["t"].text {
        case "emoji.picker":
            var out: [JSON] = [
                ["id": "recent", "name": "Recently used", "emoji": .array(recent.compactMap { r in Sample.emoji.first { $0.emoji == r }.map(item) })],
                ["id": "custom", "name": "Your emoji", "emoji": .array(own.map(custom))],
            ]
            for (id, name) in Sample.emojiGroups {
                out.append(["id": JSON(id), "name": JSON(name), "emoji": .array(Sample.emoji.filter { $0.group == id }.map(item))])
            }
            return ["t": "core.emoji", "id": f["id"], "groups": .array(out)]
        case "emoji.find":
            let q = f["query"].text.lowercased()
            let items = own.filter { $0["name"].text.contains(q) }.map(custom) + Sample.emoji.filter { $0.names.contains { $0.contains(q) } }.map(item)
            return ["t": "core.emoji", "id": f["id"], "query": JSON(q), "items": .array(items)]
        default:
            let text = f["text"].text
            if f["emoticons"].bool == true && text.hasSuffix(":) ") {
                return ["t": "core.emoji", "id": f["id"], "replace": ["suffix": ":) ", "with": "🙂 "]]
            }
            guard let colon = text.lastIndex(of: ":") else { return ["t": "core.emoji", "id": f["id"]] }
            let typed = String(text[text.index(after: colon)...])
            // `:sob:`, closed with its colon.
            if typed.isEmpty, let open = text[..<colon].lastIndex(of: ":") {
                let name = String(text[text.index(after: open)..<colon])
                if let c = own.first(where: { $0["name"].text == name }) {
                    return ["t": "core.emoji", "id": f["id"], "replace": ["suffix": JSON(":\(name):"), "with": custom(c)["emoji"]]]
                }
                if let e = Sample.emoji.first(where: { $0.names.contains(name) }) {
                    return ["t": "core.emoji", "id": f["id"], "replace": ["suffix": JSON(":\(name):"), "with": item(e)["emoji"]]]
                }
            }
            guard typed.count >= 2, typed.allSatisfy({ $0.isLetter || $0.isNumber || $0 == "_" }) else { return ["t": "core.emoji", "id": f["id"]] }
            let mine = own.filter { $0["name"].text.hasPrefix(typed) }.map { c -> JSON in
                guard case .object(var o) = custom(c) else { return c }
                o["name"] = c["name"]
                return .object(o)
            }
            let builtIn = Sample.emoji.compactMap { e -> JSON? in
                guard let n = e.names.first(where: { $0.hasPrefix(typed) }), case .object(var o) = item(e) else { return nil }
                o["name"] = JSON(n)
                return .object(o)
            }
            return ["t": "core.emoji", "id": f["id"], "suffix": JSON(":\(typed)"), "query": JSON(typed), "items": .array(Array((mine + builtIn).prefix(8)))]
        }
    }

    /// The emoji commands, as the instance answers them.
    private func ownEmoji(_ f: JSON) {
        let args = f["args"]
        func set(_ j: JSON, _ key: String, _ value: JSON) -> JSON {
            guard case .object(var o) = j else { return j }
            o[key] = value
            return .object(o)
        }
        var value: JSON = [:]
        switch f["name"].text {
        case "emoji.add":
            next += 1
            let e: JSON = ["id": JSON("e_s\(next)"), "name": args["name"], "file": args["file"], "animated": false, "at": JSON(Sample.now())]
            own.append(e)
            value = ["emoji": e]
        case "emoji.rename":
            guard let i = own.firstIndex(where: { $0["id"] == args["emoji"] }) else { return }
            own[i] = set(own[i], "name", args["name"])
            value = ["emoji": own[i]]
        case "emoji.delete":
            gone += own.filter { $0["id"] == args["emoji"] }
            own.removeAll { $0["id"] == args["emoji"] }
        default:
            guard let e = gone.first(where: { $0["id"] == args["emoji"] }) else { return }
            gone.removeAll { $0["id"] == args["emoji"] }
            own.append(e)
            value = ["emoji": e]
        }
        tell(["t": "result", "id": f["id"], "ok": true, "value": value])
        event("emoji.changed", ["emoji": .array(own), "by": "d_4"])
    }

    /// The agent list's sections as the core gives them (core/sidebar.calx), for the
    /// sample's agents and group chats: pinned agents first, then group chats never
    /// placed, as they were made, then the rest by `order`, then agents never placed.
    private func sidebar() -> [JSON] {
        let waiting = Set(approvals.compactMap { a in runs.first { $0["run"] == a["run"] }?["agent"].string })
        // Oldest first, as they were made: the sample puts a new one at the top.
        let rooms = Array(conversations.filter { !$0["room"].isNull }.reversed())
        var keyed: [(key: [Int], item: JSON, of: JSON, room: Bool)] = []
        for (n, c) in rooms.enumerated() {
            let r = c["room"]
            let key = r["order"].int.map { [2, $0, 0, n] } ?? [1, 0, 0, n]
            keyed.append((key, ["kind": "room", "id": c["id"], "name": r["name"], "color": r["color"]], r, true))
        }
        for (n, a) in agents.enumerated() {
            let m = rooms.count + n
            let key = a["pinned"].int.map { [0, a["order"].int ?? Int.max, $0, m] } ?? a["order"].int.map { [2, $0, 0, m] } ?? [3, 0, 0, m]
            keyed.append((key, ["kind": "agent", "id": a["id"]], a, false))
        }
        keyed.sort { $0.key.lexicographicallyPrecedes($1.key) }
        var asking: [String] = [], pinned: [String] = [], loose: [JSON] = [], hidden: [String] = [], order: [String] = []
        var inFolder: [String: [JSON]] = [:]
        let known = Set(groups.map { $0["id"].text })
        for k in keyed {
            let id = k.item["id"].text
            order.append(id)
            let folder = k.of["group"].string.flatMap { known.contains($0) ? $0 : nil }
            if k.room {
                if let g = folder { inFolder[g, default: []].append(k.item) } else { loose.append(k.item) }
            } else if !k.of["pinned"].isNull && k.of["hidden"].isNull { pinned.append(id) }
            else if waiting.contains(id) { asking.append(id) }
            else if !k.of["hidden"].isNull { hidden.append(id) }
            else if let g = folder { inFolder[g, default: []].append(k.item) }
            else { loose.append(k.item) }
        }
        let part = { (kind: String, ids: [String]) -> JSON in ["kind": JSON(kind), "agents": JSON(ids)] }
        var out: [JSON] = [part("pinned", pinned), part("waiting", asking), ["kind": "list", "items": .array(loose)]]
        for g in groups {
            out.append(["kind": "group", "id": g["id"], "name": g["name"], "collapsed": JSON(g["collapsed"].bool ?? false), "items": .array(inFolder[g["id"].text] ?? [])])
        }
        out.append(part("hidden", hidden))
        out.append(["kind": "order", "items": JSON(order)])
        return out
    }

    /// sidebar.order, and a group chat put in a folder, as the instance answers them.
    private func order(_ f: JSON) {
        func set(_ j: JSON, _ key: String, _ value: JSON) -> JSON {
            guard case .object(var o) = j else { return j }
            o[key] = value
            return .object(o)
        }
        let args = f["args"]
        if f["name"].text == "room.update" {
            guard let i = conversations.firstIndex(where: { $0["id"] == args["conversation"] }) else { return }
            let room = set(conversations[i]["room"], "group", args["group"].text.isEmpty ? .null : args["group"])
            conversations[i] = set(conversations[i], "room", room)
            event("conversation.updated", ["conversation": ["id": args["conversation"], "room": room]])
            tell(["t": "result", "id": f["id"], "ok": true, "value": ["conversation": conversations[i]]])
            return
        }
        let ids = args["items"].array.map(\.text)
        for (k, id) in ids.enumerated() {
            if let i = agents.firstIndex(where: { $0["id"].text == id }), agents[i]["order"].int != k {
                agents[i] = set(agents[i], "order", JSON(k))
                event("agent.updated", ["agent": agents[i]])
            } else if let i = conversations.firstIndex(where: { $0["id"].text == id }), conversations[i]["room"]["order"].int != k {
                let room = set(conversations[i]["room"], "order", JSON(k))
                conversations[i] = set(conversations[i], "room", room)
                event("conversation.updated", ["conversation": ["id": JSON(id), "room": room]])
            }
        }
        tell(["t": "result", "id": f["id"], "ok": true, "value": ["items": JSON(ids)]])
    }

    /// The person's reaction put on a message or taken off, as the instance does it: kept
    /// on the message once, with who and when, and told as message.updated.
    private func react(_ f: JSON) {
        let id = f["args"]["message"]
        let emoji = f["args"]["emoji"].text
        for (c, list) in messages {
            guard let i = list.firstIndex(where: { $0["id"] == id }), case .object(var m) = list[i] else { continue }
            var kept = (m["reactions"]?.array ?? []).filter { !($0["emoji"].text == emoji && $0["by"].text == "u_1") }
            if f["args"]["on"].bool ?? true { kept.append(["emoji": JSON(emoji), "by": "u_1", "at": JSON(Sample.now())]) }
            m["reactions"] = kept.isEmpty ? nil : .array(kept)
            messages[c]![i] = .object(m)
            tell(["t": "result", "id": f["id"], "ok": true, "value": ["message": .object(m)]])
            seq += 1
            tell(["t": "event", "kind": "message.updated", "seq": JSON(seq), "at": JSON(Sample.now()), "conversation": JSON(c), "message": .object(m)])
            return
        }
        tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_found", "message": JSON("There's no message \(id.text).")]])
    }

    /// A message pinned or its pin taken off, as the instance does it: kept on the message,
    /// with when and who, and told as message.updated.
    private func pin(_ f: JSON) {
        let id = f["args"]["message"]
        for (c, list) in messages {
            guard let i = list.firstIndex(where: { $0["id"] == id }), case .object(var m) = list[i] else { continue }
            if f["args"]["pinned"].bool ?? true {
                m["pinned"] = ["at": JSON(f["args"]["at"].int ?? Sample.now()), "by": "d_4"]
            } else {
                m["pinned"] = nil
            }
            messages[c]![i] = .object(m)
            tell(["t": "result", "id": f["id"], "ok": true, "value": ["message": .object(m)]])
            seq += 1
            tell(["t": "event", "kind": "message.updated", "seq": JSON(seq), "at": JSON(Sample.now()), "conversation": JSON(c), "message": .object(m)])
            return
        }
        tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_found", "message": JSON("There's no message \(id.text).")]])
    }

    /// The person's answer on a draft card (`draft.answer`), as the instance gives it:
    /// Send waits Undo's five seconds and then says Sent, Send later says when, Reject
    /// and Undo change it at once, each with message.updated.
    private func answerDraft(_ f: JSON) {
        let args = f["args"]
        let answer = args["answer"].text
        let now = Sample.now()
        let changed = setDraft(args["message"].text, args["card"].text) { card in
            switch answer {
            case "send", "retry":
                card["state"] = "sending"; card["at"] = JSON(now); card["until"] = JSON(now + 5000)
                if case .object(let edits) = args["edits"], let body = edits["body"] { card["body"] = body; card["edited"] = true }
            case "later": card["state"] = "later"; card["at"] = args["at"]
            case "undo": card["state"] = "draft"; card["at"] = nil; card["until"] = nil
            default: card["state"] = "rejected"
            }
        }
        guard let card = changed else {
            tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_found", "message": "There's no such draft."]])
            return
        }
        tell(["t": "result", "id": f["id"], "ok": true, "value": ["card": card]])
        if answer == "send" || answer == "retry" {
            later(5.2) { [self] in
                _ = setDraft(args["message"].text, args["card"].text) { card in
                    guard card["state"]?.text == "sending" else { return }
                    card["state"] = "sent"; card["until"] = nil
                }
            }
        }
    }

    /// Changes the draft card `card` of message `message` with `change`, and tells every
    /// device: the card as it is now, or none when there's no such draft.
    private func setDraft(_ message: String, _ cardId: String, _ change: (inout [String: JSON]) -> Void) -> JSON? {
        for (c, list) in messages {
            for (i, m) in list.enumerated() where m["id"].text == message {
                guard case .object(var o) = m, case .array(var blocks) = m["blocks"],
                      let k = blocks.firstIndex(where: { $0["card"]["type"].text == "draft" && $0["card"]["id"].text == cardId }),
                      case .object(var b) = blocks[k], case .object(var card) = b["card"] else { continue }
                change(&card)
                b["card"] = .object(card)
                blocks[k] = .object(b)
                o["blocks"] = .array(blocks)
                messages[c]![i] = .object(o)
                seq += 1
                tell(["t": "event", "kind": "message.updated", "seq": JSON(seq), "at": JSON(Sample.now()), "conversation": JSON(c), "message": .object(o)])
                return .object(card)
            }
        }
        return nil
    }

    /// An answer on an access card (`access.answer`), as the instance gives it: Not now
    /// declines it, and a yes from the device the tool is on allows it, each told as
    /// message.updated; a yes from any other device is refused.
    private func answerAccess(_ f: JSON) {
        let call = f["args"]["call"].text
        let answer = f["args"]["answer"].text
        func refuse(_ code: String, _ message: String) {
            tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": JSON(code), "message": JSON(message)]])
        }
        for (c, list) in messages {
            for (i, m) in list.enumerated() {
                guard case .object(var o) = m, case .array(var blocks) = m["blocks"],
                      let k = blocks.firstIndex(where: { $0["card"]["type"].text == "access" && $0["card"]["call"].text == call }),
                      case .object(var b) = blocks[k], case .object(var card) = b["card"] else { continue }
                guard card["state"]?.text == "asking" else { return refuse("not_found", "That card isn't asking any more.") }
                if answer != "not_now" && card["device"]?.text != "d_4" {
                    return refuse("forbidden", "Only \(card["device_name"]?.text ?? "") can turn this on: answer it there.")
                }
                card["state"] = answer == "not_now" ? "declined" : answer == "ask" ? "ask" : "allowed"
                card["actions"] = []
                b["card"] = .object(card)
                blocks[k] = .object(b)
                o["blocks"] = .array(blocks)
                messages[c]![i] = .object(o)
                seq += 1
                tell(["t": "event", "kind": "message.updated", "seq": JSON(seq), "at": JSON(Sample.now()), "conversation": JSON(c), "message": .object(o)])
                tell(["t": "result", "id": f["id"], "ok": true, "value": [:]])
                return
            }
        }
        refuse("not_found", "That card isn't asking any more.")
    }

    /// A routine turned on (`routine.put` with `on`), as the instance does: the card it
    /// left when it turned off says it's on, with message.updated.
    private func turnOn(_ routine: String) {
        for (c, list) in messages {
            for (i, m) in list.enumerated() {
                guard m["role"].text == "loom", case .object(var o) = m, case .array(var blocks) = m["blocks"],
                      let k = blocks.firstIndex(where: { $0["card"]["type"].text == "routine_off" && $0["card"]["routine"].text == routine }),
                      case .object(var b) = blocks[k], case .object(var card) = b["card"] else { continue }
                card["state"] = "on"
                b["card"] = .object(card)
                blocks[k] = .object(b)
                o["blocks"] = .array(blocks)
                messages[c]![i] = .object(o)
                seq += 1
                tell(["t": "event", "kind": "message.updated", "seq": JSON(seq), "at": JSON(Sample.now()), "conversation": JSON(c), "message": .object(o)])
            }
        }
    }

    /// A group chat made, as the instance makes one (server/rooms.calx, `room_made`): its
    /// name and members checked, kept as a conversation with no messages yet, told as
    /// conversation.created, and given back.
    private func makeRoom(_ f: JSON) {
        let args = f["args"]
        let name = args["name"].text.trimmingCharacters(in: .whitespacesAndNewlines)
        let members = args["members"].array.map(\.text)
        let known = Set(agents.map { $0["id"].text })
        func refuse(_ code: String, _ message: String) {
            tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": JSON(code), "message": JSON(message)]])
        }
        if name.isEmpty { return refuse("bad_request", "A group chat needs a name.") }
        if let stranger = members.first(where: { !known.contains($0) }) { return refuse("not_found", "There's no agent \(stranger).") }
        if members.count < 2 { return refuse("bad_request", "A group chat has two members or more.") }
        // Made from a folder's menu, it's made in that folder (#428).
        let group = args["group"].text
        if !group.isEmpty && !groups.contains(where: { $0["id"].text == group }) { return refuse("not_found", "There's no folder \(group).") }
        next += 1
        let id = "c_s\(next)"
        var room: [String: JSON] = ["name": JSON(name), "members": JSON(members), "color": JSON(args["color"].text.trimmingCharacters(in: .whitespaces)), "default": "", "corrections": []]
        if !group.isEmpty { room["group"] = JSON(group) }
        let c: JSON = ["id": JSON(id), "agent": "", "title": JSON(name), "at": JSON(Sample.now()), "room": .object(room)]
        conversations.insert(c, at: 0)
        messages[id] = []
        event("conversation.created", ["conversation": c])
        tell(["t": "result", "id": f["id"], "ok": true, "value": ["conversation": c]])
    }

    /// The folder commands, as the instance answers them.
    private func folders(_ f: JSON) {
        let args = f["args"]
        func set(_ j: JSON, _ key: String, _ value: JSON) -> JSON {
            guard case .object(var o) = j else { return j }
            o[key] = value
            return .object(o)
        }
        var value: JSON = [:]
        switch f["name"].text {
        case "agent.group", "agent.hide":
            guard let i = agents.firstIndex(where: { $0["id"] == args["agent"] }) else { return }
            var a = set(set(agents[i], "pinned", .null), "hidden", .null)
            if f["name"].text == "agent.group" {
                a = set(a, "group", args["group"].text.isEmpty ? .null : args["group"])
            } else if args["hidden"].bool ?? true {
                a = set(a, "hidden", JSON(Sample.now()))
            }
            agents[i] = a
            event("agent.updated", ["agent": a])
            value = ["agent": a]
        case "group.create":
            next += 1
            let g: JSON = ["id": JSON("g_s\(next)"), "name": args["name"], "collapsed": false]
            groups.append(g)
            event("group.updated", ["group": g])
            value = ["group": g]
        case "group.update":
            guard let i = groups.firstIndex(where: { $0["id"] == args["group"] }) else { return }
            if !args["name"].isNull { groups[i] = set(groups[i], "name", args["name"]) }
            if !args["collapsed"].isNull { groups[i] = set(groups[i], "collapsed", args["collapsed"]) }
            event("group.updated", ["group": groups[i]])
            value = ["group": groups[i]]
        default:
            let id = args["group"]
            groups.removeAll { $0["id"] == id }
            for i in agents.indices where agents[i]["group"] == id {
                agents[i] = set(agents[i], "group", .null)
                event("agent.updated", ["agent": agents[i]])
            }
            for i in conversations.indices where conversations[i]["room"]["group"] == id {
                let room = set(conversations[i]["room"], "group", .null)
                conversations[i] = set(conversations[i], "room", room)
                event("conversation.updated", ["conversation": ["id": conversations[i]["id"], "room": room]])
            }
            event("group.deleted", ["group": id])
        }
        tell(["t": "result", "id": f["id"], "ok": true, "value": value])
    }

    private func data(_ f: JSON) -> JSON {
        let what = f["what"].text
        var items: [JSON] = []
        switch what {
        case "agents": items = agents
        case "conversations": items = conversations.map { Sample.withNewest($0, messages[$0["id"].text] ?? []) }
        case "runs": items = runs
        case "tools": items = tools
        case "approvals": items = approvals
        case "devices": items = Sample.devices
        case "sidebar": items = sidebar()
        case "messages":
            let c = f["conversation"].text
            if uncached && filled[c] != true {
                // As the core answers for a chat it hasn't fetched yet: what it has, none,
                // with more to come, and `core.filled` once they've come.
                if filled[c] == nil {
                    filled[c] = false
                    later(6) { [self] in
                        filled[c] = true
                        tell(["t": "core.filled", "conversation": JSON(c)])
                    }
                }
                return ["t": "core.data", "id": f["id"], "what": "messages", "items": [], "more": true]
            }
            items = messages[c] ?? []
        case "emoji": items = own
        default: break
        }
        return ["t": "core.data", "id": f["id"], "what": JSON(what), "items": .array(items), "more": false]
    }

    /// A send that answers a choices card (`answer`): the card keeps the option picked or
    /// the person's own words, and when, as `message.updated`. Gives how it answered, or
    /// nil for a send that answers nothing.
    private func answered(_ f: JSON, in conversation: String) -> String? {
        guard case .object = f["answer"] else { return nil }
        let reply = f["answer"]["message"], cardId = f["answer"]["card"]
        guard !cardId.text.isEmpty else { return "view" }
        guard let i = messages[conversation]?.firstIndex(where: { $0["id"] == reply }), case .object(var m) = messages[conversation]![i] else { return nil }
        let text = f["text"].text.trimmingCharacters(in: .whitespacesAndNewlines)
        var how = "picked"
        m["blocks"] = .array((m["blocks"]?.array ?? []).map { b in
            guard b["card"]["id"] == cardId, case .object(var block) = b, case .object(var card) = b["card"] else { return b }
            let own = !b["card"]["options"].array.contains { $0.text == text }
            how = own ? "own" : "picked"
            card["chosen"] = JSON(text)
            if own { card["own"] = true }
            card["answered"] = JSON(Sample.now())
            block["card"] = .object(card)
            return .object(block)
        })
        event("message.updated", ["conversation": JSON(conversation), "message": .object(m)])
        return how
    }

    /// A send with a form's answers (`form`): the card keeps them, and when, as
    /// `message.updated`, as the instance keeps them (server/instance.calx's
    /// `answer_form`). Whether it found the form.
    private func formAnswered(_ f: JSON, in conversation: String) -> Bool {
        guard case .object = f["form"] else { return false }
        let reply = f["form"]["message"], cardId = f["form"]["card"]
        guard let i = messages[conversation]?.firstIndex(where: { $0["id"] == reply }), case .object(var m) = messages[conversation]![i] else { return false }
        var found = false
        m["blocks"] = .array((m["blocks"]?.array ?? []).map { b in
            guard !found, b["card"]["id"] == cardId, b["card"]["type"].text == "form", case .object(var block) = b, case .object(var card) = b["card"] else { return b }
            found = true
            card["answers"] = f["form"]["answers"]
            card["answered"] = JSON(Sample.now())
            block["card"] = .object(card)
            return .object(block)
        })
        guard found else { return false }
        event("message.updated", ["conversation": JSON(conversation), "message": .object(m)])
        return true
    }

    /// The whole trip of a reply: stored, a run, deltas, a tool, and the finished message.
    private func reply(to f: JSON) {
        next += 1
        let cid = f["cid"].string ?? "m_s\(next)"
        let conversation = f["conversation"].string ?? conversations.first { $0["agent"] == f["agent"] }?["id"].text ?? "c_1"
        // In a group chat, its first member answers.
        let agent = conversations.first { $0["id"].text == conversation }.map { c in c["agent"].text.isEmpty ? (c["room"]["members"].array.first?.text ?? "a_1") : c["agent"].text } ?? "a_1"
        var queued: [String: JSON] = ["t": "core.queued", "cid": JSON(cid), "conversation": JSON(conversation), "text": f["text"], "at": JSON(Sample.now())]
        if case .object = f["answer"] { queued["answer"] = f["answer"] }
        tell(.object(queued))
        let mine = "msg_p\(next)", theirs = "msg_r\(next)", run = "run_s\(next)", call = "tc_s\(next)"
        later(0.3) { [self] in
            // An answer to a choices card or a form stays on the card, as the instance
            // keeps it (docs/agents-that-do-things.md, "An answer stays on its card").
            let how = answered(f, in: conversation)
            let form = formAnswered(f, in: conversation)
            tell(["t": "ack", "cid": JSON(cid), "message": JSON(mine), "run": JSON(run)])
            var blocks: [JSON] = []
            if !f["text"].text.isEmpty { blocks.append(["kind": "text", "text": f["text"]]) }
            for file in f["files"].array {
                blocks.append(["kind": "file", "file": file, "name": "photo.jpg", "mime": "image/jpeg", "size": 1_200_000])
            }
            var message: [String: JSON] = ["id": JSON(mine), "conversation": JSON(conversation), "role": "person", "from": "d_4", "at": JSON(Sample.now()), "blocks": .array(blocks)]
            // A reply keeps what it replies to, as the instance would: here, always the agent's.
            if !f["reply"].isNull {
                let quote = f["reply"]["quote"].text
                message["reply"] = ["message": f["reply"]["message"], "role": "agent", "agent": JSON(agent), "text": JSON(quote.isEmpty ? "Here they are, from the 12 PRs merged since v0.2." : quote), "part": JSON(!quote.isEmpty)]
            }
            if let how {
                message["answer"] = ["message": f["answer"]["message"], "card": f["answer"]["card"], "view": f["answer"]["view"], "how": JSON(how)]
            }
            if form { message["form"] = f["form"] }
            event("message.created", ["conversation": JSON(conversation), "message": .object(message)])
            event("run.started", ["run": JSON(run), "conversation": JSON(conversation), "agent": JSON(agent), "revision": 1, "message": JSON(theirs), "answering": JSON(mine)])
        }
        var pos = 0
        var t = 1.2
        let opening = Sample.streamed
        for piece in opening {
            let at = pos
            later(t) { [self] in
                tell(["t": "delta", "run": JSON(run), "message": JSON(theirs), "block": 0, "kind": "text", "pos": JSON(at), "text": JSON(piece)])
            }
            pos += piece.utf8.count
            t += 0.12
        }
        later(t + 0.3) { [self] in
            event("tool.started", ["run": JSON(run), "call": JSON(call), "block": 1, "tool": "execute", "title": "Check the last run on main", "name": "Bash", "doing": "Checking the last run on main", "did": "Checked the last run on main", "input": ["command": "gh run list --branch main --limit 1"]])
            event("approval.needed", ["run": JSON(run), "call": JSON(call), "tool": "execute", "title": "Run a command", "detail": "gh run list --branch main --limit 1", "can_always": true])
        }
    }

    private func finish(run: String, call: String, allowed: Bool) {
        guard let r = runs.first(where: { $0["run"].text == run }) else { return }
        event("tool.finished", ["call": JSON(call), "status": JSON(allowed ? "done" : "denied"), "output": [["kind": "text", "text": "completed  success  CI  main  push  2m3s  14:02"]]])
        let text = allowed ? Sample.finished : "All right, I won't run it. Ask again when you want me to check."
        var pos = 0
        var t = 0.4
        for piece in text.split(separator: " ", omittingEmptySubsequences: false).map({ $0 + " " }) {
            let at = pos
            later(t) { [self] in
                tell(["t": "delta", "run": JSON(run), "message": r["message"], "block": 2, "kind": "text", "pos": JSON(at), "text": JSON(String(piece))])
            }
            pos += piece.utf8.count
            t += 0.05
        }
        later(t + 0.3) { [self] in
            let opening = Sample.streamed.joined()
            event("message.created", ["conversation": r["conversation"], "message": ["id": r["message"], "conversation": r["conversation"], "role": "agent", "agent": r["agent"], "run": JSON(run), "at": JSON(Sample.now()), "blocks": [["kind": "text", "text": JSON(opening)], ["kind": "tool", "call": JSON(call)], ["kind": "text", "text": JSON(text)]]]])
            event("run.finished", ["run": JSON(run), "status": "done", "usage": ["input": 5210, "output": 118]])
        }
    }
}

/// The sample data: three agents, their chats, and one waiting on a question.
enum Sample {
    static func now() -> Int { Int(Date.now.timeIntervalSince1970 * 1000) }

    /// The Builder's two workers for its chat, started a while ago: one in a folder, one on
    /// its computer.
    static func workers() -> [JSON] {
        let now = Self.now()
        return [
            ["id": "w_1", "agent": "a_1", "job": "Compare the three supplier quotes in a sheet", "state": "running", "ms": 128_000, "at": JSON(now - 128_000),
             "place": ["kind": "folder", "path": "workers/w_1"], "conversation": "c_w1", "lead": "c_1"],
            ["id": "w_2", "agent": "a_1", "job": "Check the Hetzner invoice against last month", "state": "running", "ms": 48_000, "at": JSON(now - 48_000),
             "place": ["kind": "computer"], "conversation": "c_w2", "lead": "c_1"],
            ["id": "w_0", "agent": "a_1", "job": "Count the lines in every file in the repo", "state": "done", "ms": 252_000, "at": JSON(now - 900_000),
             "place": ["kind": "folder", "path": "workers/w_0"], "conversation": "c_w0", "lead": "c_1"],
        ]
    }

    /// What each sample worker has done, the newest last.
    static let workerSteps: [String: [JSON]] = [
        "w_1": ["Reading quote-acme.pdf", "Reading quote-borg.pdf", "Reading quote-cirrus.pdf", "Writing comparison.ods"],
        "w_2": ["Opening the Hetzner console", "Downloading November's invoice"],
    ]

    /// Three releases' notes, newest first, as the instance gives them for What's new: 0.6.0's
    /// in areas, as release-notes/0.6.0.md has them, and the two before it as their tags were.
    static let releases: [JSON] = [
        ["version": "0.6.0", "date": JSON(now() - 600_000), "url": "https://github.com/aaen-studios/loom/releases/tag/v0.6.0",
         "intro": "Your agents now have their own computers, and can show you views in the chat.",
         "sections": [
            ["title": "Views", "markdown": "- **Charts, tables, forms and more.** Agents show charts, tables, forms, dashboards, checklists, drawings and small tools as views in the chat, drawn natively on the desktop, the iPhone and the web, in light and dark.\n- **Written in Weft.** Views are written in Weft, loom's own UI language, and an agent can see how a view looks before it shows it.\n- **Views with their own logic.** A view can run a calculator, a game or a countdown, walled off with no access to anything.\n- **Live tables.** A view bound to a table updates by itself when its rows change, such as when a routine adds to it. Its filters and sorting are your own on each device.\n- **Templates and components.** Stat, Dashboard, Report, Kanban, Calendar, Timeline, Compare, Form, Gallery, Receipt and more. Agents can save components of their own for all your agents to use."],
            ["title": "Agent computers", "markdown": "- **Every agent has a computer.** A container of its own, running Debian, Ubuntu or Fedora.\n  - It runs on a server, or on a desktop with Docker or Podman Desktop, loom's WSL distro on Windows, or the Mac's own engine.\n  - Watch it and take control from the desktop or the iPhone.\n  - Reset or remove it from the chat's header. The owner sets how many computers each person can have."],
            ["title": "iPhone", "markdown": "- **A new Agents list.** The Agents list is a chat list, and the + menu is a native sheet.\n- **Pasted pictures attach.** A picture pasted into the composer is attached, and opens big on a tap."],
            ["title": "Also", "markdown": "- **Safer defaults.** New agents and instances start on Asks when it's risky.\n- **The app icon follows the theme.** On macOS and the iPhone, with an App icon setting.\n- **Older apps show a picture.** An app too old to draw a view shows a picture of it instead."],
            ["title": "Fixes", "markdown": "- **Wide tables in views.** A table in a view keeps its words whole and scrolls sideways when it doesn't fit.\n- **Voice on the iPhone.** Dictation and live voice no longer crash the iPhone app."],
         ]],
        ["version": "0.5.9", "date": JSON(now() - 3_600_000), "url": "https://github.com/aaen-studios/loom/releases/tag/v0.5.9", "intro": "",
         "sections": [
            ["title": "New", "items": ["After an update, **What's new** shows the release's notes until you hide them. Hiding them on one device hides them on all of them.", "Open it again from Settings, or from `Ctrl+K` on a computer.", "Brains show each program's plan limits beside its usage."]],
            ["title": "Fixes", "items": ["The T3 connection comes back on its own after the computer sleeps.", "A link in a release's notes, like [the changelog](https://loom.rip/changelog/), opens in the browser."]],
         ]],
        ["version": "0.5.8", "date": JSON(now() - 90_000_000), "url": "https://github.com/aaen-studios/loom/releases/tag/v0.5.8", "intro": "",
         "sections": [
            ["title": "New", "items": ["Ctrl+K opens a quick switcher: type to jump to an agent or a chat, or find a message.", "An agent's settings show this month's tokens split by model."]],
            ["title": "Fixes", "items": ["An agent in a sandbox, and everything it started there, ends when loom stops it."]],
         ]],
    ]

    /// A few of Unicode's emoji, by group, with their names, as shared/emoji.calx has
    /// them.
    struct EmojiEntry: Sendable {
        var emoji: String
        var names: [String]
        var group: String
        var tones = false
    }

    static let emojiGroups: [(String, String)] = [
        ("smileys", "Smileys & Emotion"), ("people", "People & Body"), ("nature", "Animals & Nature"),
        ("food", "Food & Drink"), ("travel", "Travel & Places"), ("activities", "Activities"),
        ("objects", "Objects"), ("symbols", "Symbols"), ("flags", "Flags"),
    ]

    static let emoji: [EmojiEntry] = [
        EmojiEntry(emoji: "😀", names: ["grinning", "grinning_face"], group: "smileys"),
        EmojiEntry(emoji: "😄", names: ["smile", "grinning_face_with_smiling_eyes"], group: "smileys"),
        EmojiEntry(emoji: "😂", names: ["joy", "face_with_tears_of_joy"], group: "smileys"),
        EmojiEntry(emoji: "🙂", names: ["slight_smile", "slightly_smiling_face"], group: "smileys"),
        EmojiEntry(emoji: "😉", names: ["wink", "winking_face"], group: "smileys"),
        EmojiEntry(emoji: "😍", names: ["heart_eyes", "smiling_face_with_heart_eyes"], group: "smileys"),
        EmojiEntry(emoji: "🤔", names: ["thinking", "thinking_face"], group: "smileys"),
        EmojiEntry(emoji: "😭", names: ["sob", "loudly_crying_face"], group: "smileys"),
        EmojiEntry(emoji: "😅", names: ["sweat_smile", "grinning_face_with_sweat"], group: "smileys"),
        EmojiEntry(emoji: "💀", names: ["skull"], group: "smileys"),
        EmojiEntry(emoji: "👍", names: ["thumbsup", "+1", "thumbs_up"], group: "people", tones: true),
        EmojiEntry(emoji: "👋", names: ["wave", "waving_hand"], group: "people", tones: true),
        EmojiEntry(emoji: "🙏", names: ["pray", "folded_hands"], group: "people", tones: true),
        EmojiEntry(emoji: "👏", names: ["clap", "clapping_hands"], group: "people", tones: true),
        EmojiEntry(emoji: "💪", names: ["muscle", "flexed_biceps"], group: "people", tones: true),
        EmojiEntry(emoji: "🐶", names: ["dog", "dog_face"], group: "nature"),
        EmojiEntry(emoji: "🌱", names: ["seedling"], group: "nature"),
        EmojiEntry(emoji: "🍅", names: ["tomato"], group: "food"),
        EmojiEntry(emoji: "☕", names: ["coffee", "hot_beverage"], group: "food"),
        EmojiEntry(emoji: "🚀", names: ["rocket"], group: "travel"),
        EmojiEntry(emoji: "🎉", names: ["tada", "party_popper"], group: "activities"),
        EmojiEntry(emoji: "⚽", names: ["soccer", "soccer_ball"], group: "activities"),
        EmojiEntry(emoji: "💡", names: ["bulb", "light_bulb"], group: "objects"),
        EmojiEntry(emoji: "🔥", names: ["fire"], group: "travel"),
        EmojiEntry(emoji: "❤️", names: ["heart", "red_heart"], group: "symbols"),
        EmojiEntry(emoji: "✅", names: ["white_check_mark", "check_mark_button"], group: "symbols"),
        EmojiEntry(emoji: "🇳🇴", names: ["flag_no", "flag_norway"], group: "flags"),
    ]

    /// The person's own: one, its picture a sample's.
    static let own: [JSON] = [
        ["id": "e_1", "name": "knot", "file": "sample-leaf", "animated": false, "at": 1795100000000],
    ]

    static let streamed = ["Let me ", "check ", "the last ", "run on ", "main."]
    static let finished = """
    Yes. The last build on **main** passed at 14:02, in 2 minutes.

    ```sh
    gh run list --branch main --limit 1
    ```

    Nothing failed, so there's nothing to fix.
    """

    static let agents: [JSON] = [
        ["id": "a_1", "name": "Builder", "color": "periwinkle", "shape": "Bun", "acp_agent": "claude", "permission": "ask", "pinned": 1795187000000,
         "instructions": "Builds loom, runs its tests and writes the release notes.",
         // What its program offers to pick, as the instance gives it.
         "options": [
            ["id": "model", "name": "Model", "category": "model", "value": "default",
             "options": [["value": "default", "name": "Default"], ["value": "opus", "name": "Opus"], ["value": "sonnet", "name": "Sonnet"], ["value": "haiku", "name": "Haiku"]]],
            ["id": "thought_level", "name": "Effort", "category": "thought_level", "value": "high",
             "options": [["value": "low", "name": "Low"], ["value": "medium", "name": "Medium"], ["value": "high", "name": "High"]]],
         ],
         "config": ["model": "sonnet"]],
        ["id": "a_2", "name": "Scribe", "color": "mint", "shape": "Pip", "acp_agent": "claude", "permission": "auto",
         "instructions": "Keeps the notes: plans, meetings and the week's log."],
        ["id": "a_3", "name": "Postmaster", "color": "apricot", "acp_agent": "codex", "permission": "ask", "pinned": 1795187000001,
         "instructions": "Reads the mail in every inbox and says what needs me."],
        ["id": "a_4", "name": "Gardener", "color": "pink", "shape": "Sprout", "acp_agent": "gemini", "permission": "allow", "group": "g_1",
         "instructions": "Looks after the balcony garden."],
    ]

    /// The agent list's folders, as `synced` gives them.
    static let groups: [JSON] = [
        ["id": "g_1", "name": "Home", "collapsed": false],
    ]

    /// The files the composer's @ picker finds, as `agent.files` gives them: in the
    /// agent's folder, and the shared one.
    static let folder: [JSON] = [
        ["path": "notes/watering.md", "name": "watering.md", "where": "notes"],
        ["path": "notes/harvest 2026.md", "name": "harvest 2026.md", "where": "notes"],
        ["path": "/Users/sample/Shared/balcony plan.png", "name": "balcony plan.png", "where": "shared"],
    ]

    /// The person's skills, routines and the files sent lately, for the + menu.
    static let skills: [JSON] = [
        ["name": "release-notes", "description": "When a version ships and its notes need writing", "at": 1795187131000],
        ["name": "review", "description": "Before a pull request merges", "at": 1795187131000],
        ["name": "watering", "description": "When the balcony plants need a schedule", "at": 1795187131000],
    ]

    static let routines: [JSON] = [
        ["id": "rt_1", "name": "Morning news", "agent": "a_3", "prompt": "Read the news and tell me what matters today.", "schedule": ["times": ["08:00"]],
         "when": "every day at 08:00", "on": true, "notify": true, "catch_up": true, "next": JSON(now() + 14 * 3600 * 1000),
         "last": ["status": "done", "at": 1795165200000], "cost": ["run": 180_000, "day": 180_000, "runs": 7, "quiet": 1]],
        ["id": "rt_2", "name": "Water check", "agent": "a_4", "prompt": "Check the soil sensors and say which pots need water.", "schedule": ["times": ["18:00"]],
         "when": "every day at 18:00", "on": true, "next": JSON(now() + 4 * 3600 * 1000),
         "last": ["status": "failed", "at": 1795100000000, "error": "The sensor hub didn't answer."]],
        ["id": "rt_6", "name": "Shipped", "agent": "a_1", "prompt": "Write a short changelog line for the card that just shipped, and post it.", "schedule": .null, "hook": "h_6", "secret": "whsec_6f2c9a41d8e7",
         "when": "when a card on aaen-studios/loom moves to Done", "on": true, "notify": true, "catch_up": true, "next": 0,
         "event": ["integration": "acta", "server": "acta", "target": ["board": "aaen-studios/loom"], "kind": "moved", "to": "done"],
         "gate": ["command": "./new-cards.sh", "timeout": 60], "model": "opus",
         "last": ["status": "quiet", "at": 1795165200000], "cost": ["run": 1_400_000, "day": 5_400_000, "runs": 27, "quiet": 19]],
        // A script only: its Calx script labels new mail through the person's Gmail
        // (`loom tool`), keeping where it got to (`loom state`), and wakes no agent.
        ["id": "rt_7", "name": "Label new mail", "agent": "a_3", "prompt": "", "schedule": ["every": 15], "when": "every 15 minutes", "on": true,
         "next": JSON(now() + 10 * 60 * 1000), "script_only": true,
         "gate": ["calx": JSON(Sample.labelScript), "timeout": 60],
         "last": ["status": "quiet", "at": 1795165200000], "cost": ["run": 0, "day": 0, "runs": 96, "quiet": 96, "saves": ["said": "100% of runs used no tokens"]]],
        ["id": "rt_4", "name": "Inbox sweep", "agent": "a_3", "prompt": "Sort the inbox and flag what needs me.", "schedule": ["every": 30],
         "when": "every 30 minutes", "on": true, "next": JSON(now() + 20 * 60 * 1000), "upcoming": [JSON(now() + 20 * 60 * 1000), JSON(now() + 50 * 60 * 1000), JSON(now() + 80 * 60 * 1000)],
         "last": ["status": "quiet", "at": 1795165200000], "cost": ["run": 110_000, "day": 5_400_000, "runs": 336, "quiet": 320, "wasted": true]],
        ["id": "rt_5", "name": "Release notes", "agent": "a_1", "prompt": "Write the release notes from the thread's changes.", "schedule": .null,
         "when": "when the thread th_9 finishes", "on": false, "next": 0,
         "event": ["integration": "t3", "server": "t3", "target": ["thread": "th_9"], "kind": "finished"]],
        // A ready-made gate: Postmaster wakes only for new mail.
        ["id": "rt_8", "name": "Sort the inbox", "agent": "a_3", "prompt": "Sort the new mail: label it, archive newsletters, and tell me what needs me.",
         "schedule": ["every": 15, "from": "06:00", "to": "00:00"], "when": "every 15 minutes from 06:00 to 00:00", "on": true, "notify": true, "catch_up": false,
         "next": JSON(now() + 8 * 60 * 1000), "upcoming": [JSON(now() + 8 * 60 * 1000), JSON(now() + 23 * 60 * 1000), JSON(now() + 38 * 60 * 1000)],
         "gate": ["kind": "mail", "server": "composio", "mailbox": "gmail", "query": "is:unread in:inbox", "wake": "new", "timeout": 60],
         "estimate": Sample.mailEstimate,
         "last": ["status": "quiet", "at": 1795165200000],
         "cost": ["run": 13_000, "day": 38_000, "runs": 497, "quiet": 476,
                  "history": "Last 7 days, a day: 71 checks · 68 quiet · 3 woke Postmaster · 38k tokens"]],
        // Off after five failures in a row, with its card in Builder's chat.
        ["id": "rt_3", "name": "Running shoe prices", "agent": "a_1", "prompt": "", "schedule": ["times": ["09:00"]], "when": "every day at 09:00", "on": false, "next": 0,
         "failures": 5, "off_card": "msg_14", "last": ["status": "failed", "error": "XXL's product page didn't load (503)", "at": 1795187129000]],
    ]

    /// What Sort the inbox will cost, as the instance works it out.
    static let mailEstimate: JSON = ["checks": 72, "gated": true, "when": "Every 15 min", "hours": "06:00–00:00, every day",
                                     "gate": "Wakes Postmaster only for new mail", "detail": "Gmail · is:unread in:inbox",
                                     "said": "72 checks a day, no tokens · Postmaster runs only for new mail", "warn": false]

    /// Sort the inbox's card, in Postmaster's reply that made it.
    static let routineCard: JSON = [
        "id": "routine_rt_8", "type": "routine", "title": "Sort the inbox", "routine": "rt_8", "agent": "a_3", "on": true,
        "posts": "Routine · posts in this chat", "when": "Every 15 min", "hours": "06:00–00:00, every day",
        "gate": "Wakes Postmaster only for new mail", "detail": "Gmail · is:unread in:inbox",
        "said": "72 checks a day, no tokens · Postmaster runs only for new mail", "gated": true, "warn": false,
        "prompt": "Sort the new mail: label it, archive newsletters, and tell me what needs me.",
        "badge": ["name": "composio", "initial": "C", "color": "plum"],
    ]

    /// Label new mail's script, as an agent wrote it.
    static let labelScript = """
        import std.process

        fn main() ! Error {
            let since = try process.output("loom", ["state", "get", "since"]) ?? String()
            let found = try process.output("loom", ["tool", "gmail", "search_emails", "query=is:unread after:{since}"]) ?? String()
            println(found)
        }
        """

    /// What Label new mail's script keeps between runs.
    static let labelState: JSON = ["since": "1795165200", "labelled": "412"]

    /// A routine's runs, newest first, as `routine.runs` gives them: posted, quiet with a
    /// report it didn't post, quiet with its gate finding nothing, and one that failed with
    /// what to do.
    static func runs(of routine: String) -> [JSON] {
        let t = now()
        let min = 60_000
        return [
            ["run": "rr_5", "routine": JSON(routine), "at": JSON(t - 40 * min), "started": JSON(t - 40 * min), "ended": JSON(t - 40 * min + 12_000), "status": "done",
             "posted": ["Shipped LOO-383: a routine editor on the iPhone."], "said": "Posted the changelog line."],
            ["run": "rr_6", "routine": JSON(routine), "at": JSON(t - 100 * min), "started": JSON(t - 100 * min), "ended": JSON(t - 100 * min + 41_000), "status": "quiet",
             "said": "# Changelog\n- LOO-401: the iPhone chat UI tests pass again.\n- LOO-400: agents' pages show once, at their size.", "unposted": true],
            ["run": "rr_4", "routine": JSON(routine), "at": JSON(t - 160 * min), "ended": JSON(t - 160 * min + 3000), "status": "quiet", "woke": false, "printed": "{\"wake\": false}"],
            ["run": "rr_3", "routine": JSON(routine), "at": JSON(t - 290 * min), "started": JSON(t - 290 * min), "ended": JSON(t - 289 * min + 2000), "status": "failed",
             "error": "Acta didn't answer in 30 s.", "hint": "Check that Acta is up, then Run now."],
            ["run": "rr_2", "routine": JSON(routine), "at": JSON(t - 1300 * min), "started": JSON(t - 1300 * min), "ended": JSON(t - 1300 * min + 9000), "status": "done",
             "posted": ["Shipped LOO-398: turn a routine back on from its chat."]],
            ["run": "rr_1", "routine": JSON(routine), "at": JSON(t - 1400 * min), "ended": JSON(t - 1400 * min + 2000), "status": "quiet", "woke": false, "printed": "{\"wake\": false}"],
        ]
    }

    static let recent: [JSON] = [
        ["file": "sample-leaf", "name": "leaf.png", "mime": "image/png", "size": 48_213, "at": 1795180000000, "conversation": "c_4"],
        ["file": "sample-notes", "name": "release notes.md", "mime": "text/markdown", "size": 2_400, "at": 1795170000000, "conversation": "c_1"],
    ]

    static let conversations: [JSON] = [
        // Daily, a group chat the person made with all four agents (docs/chat.md, "Group chats").
        ["id": "c_6", "agent": "", "title": "Daily", "at": 1795187400000, "last": 1795187400000, "replied": 1795187400000, "read": 1795187000000,
         "room": ["name": "Daily", "members": ["a_1", "a_2", "a_3", "a_4"], "color": "", "default": "", "corrections": [["id": "k_1", "text": "Anything from the landlord?", "to": "a_3", "from": "a_2", "at": 1795187390000]]]],
        // Builder's thread with Gardener (`message_agent`), newer than the person's chat
        // with Gardener and never in its place.
        ["id": "c_5", "agent": "a_4", "title": "From Builder", "asked_by": "a_1", "at": 1795187300000, "last": 1795187300000, "replied": 1795187300000],
        // How full its session is, compacted two hours before its last message, and
        // what fills it, as loom counted its turns.
        ["id": "c_1", "agent": "a_1", "title": "", "at": 1795187131000, "last": 1795187131000, "replied": 1795187131000, "read": 1795187131000, "context": ["used": 82_000, "size": 200_000, "compacted": 1795179931000, "compacts": true, "fill": ["tools": 47_000, "turns": [["message": "msg_1", "text": "Can you make the release notes for 0.3 from the merged PRs?", "tools": 21_000, "words": 6_000], ["message": "msg_3", "text": "That's good. Did the build on main pass?", "tools": 9_000, "words": 2_000], ["message": "msg_5", "text": "🎉🎉", "tools": 0, "words": 1_000]]]]],
        ["id": "c_2", "agent": "a_2", "title": "", "at": 1795187131000, "last": 1795187131000, "replied": 1795187131000, "read": 1795187131000],
        ["id": "c_3", "agent": "a_3", "title": "", "at": 1795187131000, "last": 1795187131000, "replied": 1795187131000, "read": 1795180000000],
        ["id": "c_4", "agent": "a_4", "title": "", "at": 1795187131000, "last": 1795187131000, "replied": 1795187131000, "read": 1795187131000],
    ]

    static let devices: [JSON] = [
        ["id": "d_1", "name": "Desk PC", "kind": "windows", "at": 1795187131000],
        ["id": "d_4", "name": "iPhone", "kind": "ios", "at": 1795187131000],
    ]

    static let messages: [String: [JSON]] = [
        "c_6": [
            ["id": "msg_60", "conversation": "c_6", "role": "person", "from": "d_4", "at": 1795187350000,
             "blocks": [["kind": "text", "text": "Is the build on main green?"]]],
            ["id": "msg_61", "conversation": "c_6", "role": "agent", "agent": "a_1", "run": "run_60", "at": 1795187360000,
             "routed": ["by": "router", "why": "the build", "said": "the build", "answers": "msg_60"],
             "blocks": [["kind": "text", "text": "Yes: the last run passed at 09:12."]]],
            ["id": "msg_62", "conversation": "c_6", "role": "person", "from": "d_4", "at": 1795187380000,
             "blocks": [["kind": "text", "text": "Anything from the landlord?"]]],
            ["id": "msg_63", "conversation": "c_6", "role": "agent", "agent": "a_3", "run": "run_62", "at": 1795187400000,
             "routed": ["by": "person", "why": "", "said": "you picked", "answers": "msg_62"],
             "blocks": [["kind": "text", "text": "One mail, yesterday: the rent goes up in March."]]],
        ],
        "c_1": [
            ["id": "msg_1", "conversation": "c_1", "role": "person", "from": "d_1", "at": 1795180000000,
             "blocks": [["kind": "text", "text": "Can you make the release notes for 0.3 from the merged PRs?"]]],
            ["id": "msg_2", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 1795180042000,
             "blocks": [
                ["kind": "thought", "text": "The person wants notes for 0.3. I'll list the PRs merged since the v0.2 tag."],
                ["kind": "tool", "call": "tc_1"],
                ["kind": "card", "card": ["id": "card_1", "type": "checklist", "title": "Release 0.3", "items": [["text": "List the merged PRs", "done": true], ["text": "Write the notes", "done": true], ["text": "Tag v0.3", "done": false]]]],
                // Long enough to be cut, with Show more (docs/chat.md, "Long messages and tables").
                ["kind": "text", "text": "Here they are, from the **12 PRs** merged since `v0.2`:\n\n## loom 0.3\n\n- Routines run on webhooks, signed as GitHub signs.\n- Agents get your MCP servers, with secrets sealed.\n- Screenshots and the clipboard as device tools.\n- Group chats pick who answers, and say why.\n- Pinned messages, a page at a time.\n- Replies quote what they answer.\n- Emoji by name, and your own pictures.\n- Files an agent names open from the chat.\n- The iPhone joins with a QR code.\n- Questions wait on the lock screen.\n- A full session starts fresh with the newest of the chat.\n- The instance updates itself, if you let it.\n\nI kept them short. Want the full list too?"],
             ]],
            ["id": "msg_3", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187100000,
             "blocks": [["kind": "text", "text": "That's good. Did the build on main pass?"]],
             "reply": ["message": "msg_2", "role": "agent", "agent": "a_1", "text": "I kept them short. Want the full list too?", "part": true]],
            // Emoji, drawn with Twemoji (docs/chat.md, "Emoji"): two alone show big.
            ["id": "msg_4", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_2", "at": 1795187110000,
             "blocks": [["kind": "text", "text": "It did 👍 All green on main. <:knot:e_1> In code it stays as written: `:sob:`."]]],
            ["id": "msg_5", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187120000,
             "blocks": [["kind": "text", "text": "🎉🎉"]]],
            // A watch's lines (docs/routines.md, "Watching outside events"), and the reply of the
            // agent the last one woke.
            ["id": "msg_6", "conversation": "c_1", "role": "loom", "at": 1795187121000,
             "blocks": [["kind": "update", "integration": "acta", "watch": "w_1", "board": "aaen-studios/loom", "board_name": "loom", "card": "LOO-206", "title": "Show agents' usage limits in the sidebar",
                         "event": "moved", "to": "review", "said": "moved to In review", "by": "Ola", "url": "https://acta.aaenz.no/aaen-studios/loom#LOO-206", "text": "LOO-206 moved to In review · Ola"]]],
            ["id": "msg_7", "conversation": "c_1", "role": "loom", "at": 1795187122000,
             "blocks": [["kind": "update", "integration": "acta", "watch": "w_1", "board": "aaen-studios/loom", "board_name": "loom", "card": "LOO-206", "title": "Show agents' usage limits in the sidebar",
                         "event": "moved", "to": "done", "said": "moved to Done", "by": "Elliot", "url": "https://acta.aaenz.no/aaen-studios/loom#LOO-206", "text": "LOO-206 moved to Done · Elliot"]]],
            ["id": "msg_8", "conversation": "c_1", "role": "loom", "at": 1795187124000,
             "blocks": [["kind": "update", "integration": "t3", "watch": "w_2", "server": "t3", "thread": "th_9", "title": "Fix the build", "run": "run_1",
                         "event": "finished", "state": "completed", "said": "Thread finished", "text": "Thread finished · Fix the build"]]],
            ["id": "msg_9", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_3", "at": 1795187128000,
             "blocks": [["kind": "text", "text": "The build fix landed and LOO-206 shipped. Both are in the release notes."]]],
            // A routine that turned off on its own: its card, to turn it on.
            ["id": "msg_14", "conversation": "c_1", "role": "loom", "at": 1795187129000,
             "blocks": [["kind": "card", "card": ["id": "msg_14", "type": "routine_off", "title": "Running shoe prices", "routine": "rt_3",
                                                  "why": "XXL's product page didn't load (503)", "failures": 5, "state": "off"]]]],
            // A draft the agent made, for the person to send, edit or reject.
            ["id": "msg_15", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_4", "at": 1795187130000,
             "blocks": [["kind": "text", "text": "Here's the follow-up to Example Co."],
                        ["kind": "card", "card": ["id": "draft_1", "type": "draft", "title": "Draft email", "kind": "email", "service": "gmail",
                                                  "badge": ["name": "gmail", "initial": "G", "color": "sky"], "thread": "Partnership",
                                                  "answers": "Hi Sam, thanks for the call last week. Would Thursday or Friday suit you for a follow-up? Mira",
                                                  "rows": [["key": "from", "label": "From", "value": "sam@example.com", "edit": false],
                                                           ["key": "to", "label": "To", "value": "hello@example.com", "edit": true],
                                                           ["key": "subject", "label": "Subject", "value": "Re: Partnership", "edit": true]],
                                                  "body": "Hi Mira,\nThanks for getting back to me. Thursday works; I'll send an invite for 14:00.\nSam",
                                                  "state": "draft"]]]],
        ],
        "c_2": [
            ["id": "msg_10", "conversation": "c_2", "role": "person", "from": "d_1", "at": 1795100000000,
             "blocks": [["kind": "text", "text": "Write a function that turns bytes into a size people read."]]],
            ["id": "msg_11", "conversation": "c_2", "role": "agent", "agent": "a_2", "run": "run_10", "at": 1795100030000,
             "blocks": [["kind": "text", "text": "In Swift:\n\n```swift\nfunc size(_ bytes: Int) -> String {\n    switch bytes {\n    case ..<1000: return \"\\(bytes) B\"\n    case ..<1_000_000: return \"\\(bytes / 1000) KB\"\n    default: return String(format: \"%.1f MB\", Double(bytes) / 1e6)\n    }\n}\n```\n\nIt counts in thousands, as Finder does."]],
             "sources": [["url": "https://support.apple.com/en-us/102119", "title": "How iOS and macOS report storage capacity", "site": "support.apple.com"]]],
        ],
        "c_3": [
            // A routine Postmaster made, with a ready-made gate: its card.
            ["id": "msg_18", "conversation": "c_3", "role": "person", "from": "d_4", "at": 1795160000000,
             "blocks": [["kind": "text", "text": "Sort my inbox every 15 minutes, but only when there's new mail."]]],
            ["id": "msg_19", "conversation": "c_3", "role": "agent", "agent": "a_3", "run": "run_18", "at": 1795160030000,
             "blocks": [["kind": "text", "text": "Done. It checks Gmail through Composio and wakes me only for mail it hasn't seen."],
                        ["kind": "card", "card": Sample.routineCard]]],
            // A routine's prompt kept from before routines ran quietly: not shown.
            ["id": "msg_20", "conversation": "c_3", "role": "person", "from": "rt_1", "at": 1795170000000,
             "blocks": [["kind": "text", "text": "Read the new mail in every inbox and tell me what needs me."]]],
            // What the routine's agent posted, which shows as any reply does.
            ["id": "msg_21", "conversation": "c_3", "role": "agent", "agent": "a_3", "routine": "rt_1", "at": 1795170090000,
             "blocks": [["kind": "text", "text": "Two things need you:\n\n1. The VPS invoice is due Friday.\n2. Ola asked whether Saturday still works."],
                        ["kind": "card", "card": ["id": "card_1", "type": "facts", "title": "Inbox, today", "items": [["label": "Unread", "value": "14"], ["label": "Need you", "value": "2"], ["label": "Newsletters", "value": "9, all archived"]]]],
                        ["kind": "card", "card": ["id": "sign_in_vercel", "type": "sign_in", "title": "Sign in to vercel", "server": "vercel", "badge": ["name": "vercel", "initial": "V", "color": "sky"]]],
                        ["kind": "card", "card": ["id": "mcp_add_tc_29", "type": "mcp_add", "title": "Add the MCP server tracker", "call": "tc_29", "server": "tracker",
                                                  "badge": ["name": "tracker", "initial": "T", "color": "mint"], "url": "https://mcp.tracker.example/mcp",
                                                  "settings": [["name": "Authorization", "in": "header", "secret": "TRACKER_TOKEN", "have": false], ["name": "X-Team", "in": "header", "value": "design"]],
                                                  "state": "asking"]],
                        // A question goes at the end of its reply, after all of it.
                        ["kind": "card", "card": ["id": "card_2", "type": "choices", "title": "Shall I tell Ola yes?", "options": ["Yes", "Not yet"]]]]],
        ],
        "c_4": [
            ["id": "msg_41", "conversation": "c_4", "role": "person", "from": "d_4", "at": 1795187000000,
             "blocks": [["kind": "file", "file": "sample-tall", "name": "balcony.png", "mime": "image/png", "size": 412_000],
                        ["kind": "text", "text": "Is [balcony.png] ready to pick?"]]],
            ["id": "msg_42", "conversation": "c_4", "role": "agent", "agent": "a_4", "run": "run_41", "at": 1795187060000,
             "blocks": [
                ["kind": "tool", "call": "tc_40"],
                ["kind": "text", "text": "The photo is a little dark, so I'll check the colour near the stem."],
                ["kind": "tool", "call": "tc_41"],
                ["kind": "text", "text": "Not yet. It's still orange near the stem; give it two or three more days."],
             ]],
            ["id": "msg_43", "conversation": "c_4", "role": "person", "from": "d_4", "at": 1795187120000,
             "blocks": [["kind": "file", "file": "sample-dusk", "name": "balcony 2.png", "mime": "image/png", "size": 398_000],
                        ["kind": "file", "file": "sample-leaf", "name": "leaves.png", "mime": "image/png", "size": 351_000],
                        ["kind": "file", "file": "sample-tall", "name": "balcony.png", "mime": "image/png", "size": 412_000],
                        ["kind": "text", "text": "[balcony 2.png] [leaves.png] [balcony.png] And these, from this evening?"]]],
            // Another agent's message (`message_agent`), on the person's side in its colour.
            ["id": "msg_40", "conversation": "c_4", "role": "person", "from": "a_1", "at": 1795187150000,
             "blocks": [["kind": "text", "text": "Water the tomatoes on the balcony when the forecast says no rain."]]],
            // Mentions of an agent and of a file in the agent's folder.
            ["id": "msg_44", "conversation": "c_4", "role": "person", "from": "d_4", "at": 1795187180000,
             "blocks": [["kind": "text", "text": "Once they're watered, note it in [watering.md](loom:file/a_4/notes/watering.md) and tell [@Scribe](loom:agent/a_2)."]]],
            // A reply naming a picture in the agent's folder, shown by its thumbnail.
            ["id": "msg_46", "conversation": "c_4", "role": "agent", "agent": "a_4", "run": "run_46", "at": 1795187210000,
             "mentions": [["path": "photos/seedlings.png", "name": "seedlings.png", "size": 361_000, "mime": "image/png", "thumb": "sample-sprout"]],
             "blocks": [["kind": "text", "text": "Last week's seedlings are in `photos/seedlings.png`."]]],
            // A reply with what it made placed (docs/agents-that-do-things.md, "Where things go in a reply"): a
            // card at the start, a page inside its words, a picture beside them and a file
            // at the end, its answer cut around them.
            ["id": "msg_47", "conversation": "c_4", "role": "person", "from": "d_4", "at": 1795187215000,
             "blocks": [["kind": "text", "text": "Should I bring the tomatoes in this weekend?"]]],
            ["id": "msg_48", "conversation": "c_4", "role": "agent", "agent": "a_4", "run": "run_48", "at": 1795187225000,
             "blocks": [["kind": "card", "card": ["id": "card_3", "type": "facts", "title": "Balcony this weekend", "items": [["label": "Coldest", "value": "2°, Saturday night"], ["label": "Rain", "value": "8 mm, Friday"]]]],
                        ["kind": "text", "text": "Yes, on Saturday evening, not before.", "answer": true],
                        ["kind": "file", "file": "sample-forecast-page", "name": "Forecast.html", "mime": "text/html", "size": 5_200, "fit": "inside",
                         "picture": ["file": "sample-forecast", "width": 644, "height": 150], "picture_dark": ["file": "sample-forecast-dark", "width": 644, "height": 150]],
                        ["kind": "text", "text": "Saturday night drops to 2°, which they won't like. Friday's rain is fine for them.", "answer": true],
                        ["kind": "file", "file": "sample-dusk", "name": "balcony 2.png", "mime": "image/png", "size": 398_000, "fit": "beside"],
                        ["kind": "text", "text": "The two pots by the railing are the ones to move. The basil can stay under the eaves.", "answer": true],
                        ["kind": "file", "file": "sample-frost", "name": "frost plan.md", "mime": "text/markdown", "size": 1_100]]],
            // A reply naming an agent and a file, shown as the person's mentions are, and a
            // fan of more than five pictures, whose corner says how many there are. It's the
            // chat's last, so its form still takes answers.
            ["id": "msg_45", "conversation": "c_4", "role": "agent", "agent": "a_4", "run": "run_45", "at": 1795187240000,
             "mentions": [["path": "notes/watering.md", "name": "watering.md"]],
             "blocks": [["kind": "text", "text": "Noted in `notes/watering.md`, and @Scribe knows. Here's the balcony this week, a picture a day."],
                        ["kind": "file", "file": "sample-noon", "name": "monday.png", "mime": "image/png", "size": 380_000],
                        ["kind": "file", "file": "sample-rain", "name": "tuesday.png", "mime": "image/png", "size": 372_000],
                        ["kind": "file", "file": "sample-dusk", "name": "wednesday.png", "mime": "image/png", "size": 398_000],
                        ["kind": "file", "file": "sample-night", "name": "thursday.png", "mime": "image/png", "size": 344_000],
                        ["kind": "file", "file": "sample-sprout", "name": "friday.png", "mime": "image/png", "size": 361_000],
                        ["kind": "file", "file": "sample-leaf", "name": "saturday.png", "mime": "image/png", "size": 351_000],
                        ["kind": "file", "file": "sample-tall", "name": "sunday.png", "mime": "image/png", "size": 412_000],
                        // A form, at the end of the reply: several questions at once.
                        ["kind": "card", "card": ["id": "card_1", "type": "form", "title": "Next watering", "fields": [
                            ["label": "When", "kind": "choice", "required": true, "options": ["Morning", "Evening"], "value": "Evening", "placeholder": ""],
                            ["label": "Litres", "kind": "number", "required": true, "value": 2, "placeholder": "2"],
                            ["label": "Remind me", "kind": "toggle", "required": false, "value": true],
                            ["label": "Note", "kind": "text", "required": false, "value": "", "placeholder": "For the plants on the left"]]]]]],
        ],
        "c_5": [
            ["id": "msg_50", "conversation": "c_5", "role": "person", "from": "a_1", "at": 1795187300000,
             "blocks": [["kind": "text", "text": "Which pots need a bigger saucer before the rain?"]]],
            ["id": "msg_51", "conversation": "c_5", "role": "agent", "agent": "a_4", "run": "run_51", "at": 1795187330000,
             "blocks": [["kind": "text", "text": "The two tomato pots by the railing. The basil is fine as it is."]]],
        ],
    ]

    static let runs: [JSON] = [
        ["run": "run_30", "conversation": "c_2", "agent": "a_2", "message": "msg_31", "kind": "run.started"],
        // A routine's quiet run: not drawn in the chat, and not shown as working.
        ["run": "run_21", "conversation": "c_3", "agent": "a_3", "message": "msg_22", "routine": "rt_1", "kind": "run.started"],
    ]

    /// The file of a sample picture, drawn the first time it's asked for.
    /// A file put in the app's Caches for the sample, as `sample-files/<sha>.<ext>`: the
    /// gallery's sound and video (design/weft/media), copied into a simulator to take
    /// pictures of them playing.
    static func pushedFile(_ sha: String) -> String? {
        guard !sha.isEmpty, let caches = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first else { return nil }
        let dir = caches.appendingPathComponent("sample-files")
        let names = (try? FileManager.default.contentsOfDirectory(atPath: dir.path)) ?? []
        return names.first { $0.hasPrefix(sha + ".") }.map { dir.appendingPathComponent($0).path }
    }

    static func picture(_ sha: String) -> String? {
        // The sky, the ground and the tomato of each: a tall one by day, a wide one at
        // dusk, leaves, and the rest of a week's.
        let looks: [String: (size: CGSize, sky: UIColor, ground: UIColor, fruit: UIColor)] = [
            "sample-tall": (CGSize(width: 300, height: 800), UIColor(red: 0.55, green: 0.75, blue: 0.95, alpha: 1),
                            UIColor(red: 0.3, green: 0.6, blue: 0.3, alpha: 1), UIColor(red: 0.95, green: 0.45, blue: 0.2, alpha: 1)),
            "sample-dusk": (CGSize(width: 800, height: 600), UIColor(red: 0.85, green: 0.55, blue: 0.45, alpha: 1),
                            UIColor(red: 0.25, green: 0.35, blue: 0.3, alpha: 1), UIColor(red: 0.85, green: 0.25, blue: 0.15, alpha: 1)),
            "sample-leaf": (CGSize(width: 600, height: 600), UIColor(red: 0.45, green: 0.65, blue: 0.4, alpha: 1),
                            UIColor(red: 0.2, green: 0.45, blue: 0.25, alpha: 1), UIColor(red: 0.9, green: 0.6, blue: 0.2, alpha: 1)),
            "sample-noon": (CGSize(width: 800, height: 600), UIColor(red: 0.4, green: 0.7, blue: 1, alpha: 1),
                            UIColor(red: 0.35, green: 0.65, blue: 0.3, alpha: 1), UIColor(red: 0.95, green: 0.35, blue: 0.2, alpha: 1)),
            "sample-rain": (CGSize(width: 600, height: 800), UIColor(red: 0.6, green: 0.65, blue: 0.7, alpha: 1),
                            UIColor(red: 0.3, green: 0.4, blue: 0.35, alpha: 1), UIColor(red: 0.8, green: 0.4, blue: 0.25, alpha: 1)),
            "sample-night": (CGSize(width: 800, height: 600), UIColor(red: 0.15, green: 0.18, blue: 0.35, alpha: 1),
                             UIColor(red: 0.1, green: 0.2, blue: 0.15, alpha: 1), UIColor(red: 0.6, green: 0.2, blue: 0.15, alpha: 1)),
            "sample-sprout": (CGSize(width: 600, height: 600), UIColor(red: 0.95, green: 0.85, blue: 0.6, alpha: 1),
                              UIColor(red: 0.5, green: 0.35, blue: 0.2, alpha: 1), UIColor(red: 0.5, green: 0.75, blue: 0.3, alpha: 1)),
        ]
        if sha == "sample-forecast-page" { return forecastPage() }
        if sha.hasPrefix("sample-forecast") { return forecast(sha, dark: sha.hasSuffix("-dark")) }
        if let kept = galleryFiles[sha] { return kept }
        guard let look = looks[sha] else { return nil }
        let path = FileManager.default.temporaryDirectory.appendingPathComponent("loom-\(sha).png").path
        if FileManager.default.fileExists(atPath: path) { return path }
        let (w, h) = (look.size.width, look.size.height)
        let image = UIGraphicsImageRenderer(size: look.size, format: {
            let f = UIGraphicsImageRendererFormat()
            f.scale = 1
            return f
        }()).image { c in
            look.sky.setFill()
            c.fill(CGRect(x: 0, y: 0, width: w, height: h))
            look.ground.setFill()
            c.fill(CGRect(x: 0, y: h * 0.65, width: w, height: h * 0.35))
            look.fruit.setFill()
            UIBezierPath(ovalIn: CGRect(x: w / 2 - 60, y: h * 0.45, width: 120, height: 120)).fill()
        }
        guard let data = image.pngData(), (try? data.write(to: URL(fileURLWithPath: path))) != nil else { return nil }
        return path
    }

    /// Gardener's forecast page itself, which the chat shows live over its picture: three
    /// days as its picture has them, and a tab between temperature and rain, which works.
    static func forecastPage() -> String? {
        let path = FileManager.default.temporaryDirectory.appendingPathComponent("loom-sample-forecast.html").path
        let html = """
        <!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=644">
        <style>
        :root { color-scheme: light dark; --bg: #fff; --ink: #111113; --muted: #707079; --line: #ebebed; }
        @media (prefers-color-scheme: dark) { :root { --bg: #0b0b0c; --ink: #ededee; --muted: #86868f; --line: #222226; } }
        html, body { margin: 0; background: var(--bg); color: var(--ink); font: 15px -apple-system, system-ui, sans-serif; }
        .tabs { display: flex; gap: 6px; padding: 10px 12px 0; }
        button { font: inherit; border: 1px solid var(--line); background: none; color: var(--muted); border-radius: 8px; padding: 3px 10px; }
        button.on { background: var(--ink); color: var(--bg); border-color: var(--ink); }
        .days { display: flex; gap: 10px; padding: 10px 12px; }
        .day { flex: 1; border: 1px solid var(--line); border-radius: 10px; padding: 8px 10px; }
        .day b { display: block; font-size: 13px; color: var(--muted); font-weight: 500; }
        .day span { font-size: 22px; font-weight: 600; }
        </style></head><body>
        <div class="tabs"><button class="on" data-k="t">Coldest</button><button data-k="r">Rain</button></div>
        <div class="days">
          <div class="day"><b>Friday</b><span data-t="4°" data-r="8 mm">4°</span></div>
          <div class="day"><b>Saturday</b><span data-t="2°" data-r="1 mm">2°</span></div>
          <div class="day"><b>Sunday</b><span data-t="5°" data-r="0 mm">5°</span></div>
        </div>
        <script>
        for (const b of document.querySelectorAll("button")) b.onclick = () => {
          for (const o of document.querySelectorAll("button")) o.classList.toggle("on", o === b);
          for (const s of document.querySelectorAll("span")) s.textContent = s.dataset[b.dataset.k];
        };
        </script></body></html>
        """
        return (try? html.write(toFile: path, atomically: true, encoding: .utf8)) != nil ? path : nil
    }

    /// The picture of Gardener's forecast page, in the light or the dark, as its browser
    /// would take it inside words: 644 CSS pixels wide, at a scale of 2.
    static func forecast(_ sha: String, dark: Bool) -> String? {
        let path = FileManager.default.temporaryDirectory.appendingPathComponent("loom-\(sha).png").path
        if FileManager.default.fileExists(atPath: path) { return path }
        func hex(_ v: Int) -> UIColor {
            UIColor(red: CGFloat(v >> 16 & 255) / 255, green: CGFloat(v >> 8 & 255) / 255, blue: CGFloat(v & 255) / 255, alpha: 1)
        }
        let bg = hex(dark ? 0x0B0B0C : 0xFFFFFF)
        let ink = hex(dark ? 0xEDEDEE : 0x111113)
        let muted = hex(dark ? 0x86868F : 0x707079)
        let line = hex(dark ? 0x222226 : 0xEBEBED)
        let size = CGSize(width: 644, height: 150)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 2
        let image = UIGraphicsImageRenderer(size: size, format: format).image { c in
            bg.setFill()
            c.fill(CGRect(origin: .zero, size: size))
            func say(_ s: String, _ x: CGFloat, _ y: CGFloat, _ pt: CGFloat, _ weight: UIFont.Weight, _ color: UIColor) {
                (s as NSString).draw(at: CGPoint(x: x, y: y), withAttributes: [.font: UIFont.systemFont(ofSize: pt, weight: weight), .foregroundColor: color])
            }
            let days: [(String, String, String, CGFloat)] = [("Friday", "6°", "Rain, 8 mm", 0.8), ("Saturday", "2°", "Frost at night", 0.05), ("Sunday", "7°", "Dry, light wind", 0.1)]
            let w = (size.width - 16) / 3
            for (k, d) in days.enumerated() {
                let box = CGRect(x: CGFloat(k) * (w + 8), y: 0, width: w, height: 118).insetBy(dx: 0.5, dy: 0.5)
                line.setStroke()
                let edge = UIBezierPath(roundedRect: box, cornerRadius: 6)
                edge.lineWidth = 1
                edge.stroke()
                say(d.0, box.minX + 12, 10, 13, .semibold, ink)
                say(d.1, box.minX + 12, 30, 22, .regular, ink)
                say(d.2, box.minX + 12, 64, 12, .regular, muted)
                line.setFill()
                UIBezierPath(roundedRect: CGRect(x: box.minX + 12, y: 94, width: w - 24, height: 6), cornerRadius: 3).fill()
                ink.setFill()
                UIBezierPath(roundedRect: CGRect(x: box.minX + 12, y: 94, width: (w - 24) * d.3, height: 6), cornerRadius: 3).fill()
            }
            say("Rain each day. yr.no, 29 Nov.", 0, 128, 12, .regular, muted)
        }
        guard let data = image.pngData(), (try? data.write(to: URL(fileURLWithPath: path))) != nil else { return nil }
        return path
    }

    static let tools: [JSON] = [
        ["call": "tc_1", "run": "run_1", "tool": "execute", "title": "List the PRs merged since v0.2", "status": "done", "name": "Bash", "doing": "Listing the PRs merged since v0.2", "did": "Listed the PRs merged since v0.2"],
        ["call": "tc_40", "run": "run_41", "tool": "read", "title": "Look at balcony.png", "status": "done", "name": "Read", "doing": "Looking at balcony.png", "did": "Looked at balcony.png"],
        ["call": "tc_41", "run": "run_41", "tool": "execute", "title": "Measure the colour near the stem", "status": "done", "name": "Bash", "doing": "Measuring the colour near the stem", "did": "Measured the colour near the stem"],
        ["call": "tc_30", "run": "run_30", "tool": "edit", "title": "Edit notes/2026-11.md", "name": "Edit", "doing": "Editing notes/2026-11.md", "did": "Edited notes/2026-11.md"],
    ]

    /// `-steps`' turn in the Builder's chat: a step of each kind in the agent's own words,
    /// with its answer once it's done. While `working`, the reply isn't stored yet: the
    /// chat draws it from its run's calls, still on the last.
    /// `-joined`'s turn: the person's two messages, then the Builder's answer in three
    /// blocks of words after a thought and a step.
    static let joinedTurn: [JSON] = [
        ["id": "msg_joined_1", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187300000,
         "blocks": [["kind": "text", "text": "Deploy the new build"]]],
        ["id": "msg_joined_2", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187302000,
         "blocks": [["kind": "text", "text": "and run the migration"]]],
        ["id": "msg_joined_3", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_joined", "at": 1795187340000, "status": "done",
         "blocks": [["kind": "thought", "text": "**Checking the services** before the migration."],
                    ["kind": "tool", "call": "tc_joined", "title": "Run deploy.sh", "status": "done"],
                    ["kind": "text", "text": "The deploy is done: three services restarted, all healthy."],
                    ["kind": "text", "text": "The migration took 41 seconds. Nothing was locked longer than a second."],
                    ["kind": "text", "text": "Want me to post it in #ops?"]]],
    ]

    /// `-chatApps`' turns in the Builder's chat: the person's ask from #mc-admins and its
    /// reply posted back, then Ola's ask, answered, and Kari's, waiting on the person.
    static let chatAppTurns: [JSON] = [
        ["id": "msg_dc_1", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187400000,
         "via": ["app": "discord", "place": "#mc-admins", "url": "https://discord.com/channels/1/2/3"],
         "blocks": [["kind": "text", "text": "Is the backup still running?"]]],
        ["id": "msg_dc_2", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_dc", "at": 1795187420000, "status": "done",
         "sent_to": ["app": "discord", "place": "#mc-admins", "url": "https://discord.com/channels/1/2/4"],
         "blocks": [["kind": "text", "text": "Yes, 64% through. About ten more minutes."]]],
        ["id": "msg_dc_3", "conversation": "c_1", "role": "loom", "at": 1795187500000,
         "blocks": [["kind": "chat", "text": "Ola asked in #mc-admins: restart the minecraft server please",
                     "chat": ["app": "discord", "place": "#mc-admins", "from": ["id": "discord:11", "name": "Ola"], "text": "restart the minecraft server please", "conversation": "c_dc", "status": "answered", "url": "https://discord.com/channels/1/2/5"]]]],
        ["id": "msg_dc_4", "conversation": "c_1", "role": "loom", "at": 1795187600000,
         "blocks": [["kind": "chat", "text": "Kari asked in #mc-admins: whitelist KariBuilds",
                     "chat": ["app": "discord", "place": "#mc-admins", "from": ["id": "discord:12", "name": "Kari"], "text": "whitelist KariBuilds", "conversation": "c_dc", "status": "waiting", "url": "https://discord.com/channels/1/2/6"]]]],
    ]

    /// The thread of the Builder's that Ola's ask went in: their message, and its answer
    /// posted back.
    static let chatAppThread: [JSON] = [
        ["id": "msg_dc_5", "conversation": "c_dc", "role": "person", "from": "discord:11", "at": 1795187500000, "outside": ["name": "Ola"],
         "via": ["app": "discord", "place": "#mc-admins", "url": "https://discord.com/channels/1/2/5"],
         "blocks": [["kind": "text", "text": "restart the minecraft server please"]]],
        ["id": "msg_dc_6", "conversation": "c_dc", "role": "agent", "agent": "a_1", "run": "run_dc_2", "at": 1795187530000, "status": "done",
         "sent_to": ["app": "discord", "place": "#mc-admins", "url": "https://discord.com/channels/1/2/7"],
         "blocks": [["kind": "text", "text": "Restarted. It's back up with 3 players on."]]],
    ]

    /// A turn of the Builder's that failed, for `-failed`: loom's run_failed card where its
    /// reply would be (RunFailed.swift).
    static let failedTurn: [JSON] = [
        ["id": "msg_failed_ask", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187200000,
         "blocks": [["kind": "text", "text": "Open Composio on my PC"]]],
        ["id": "msg_failed", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_failed", "at": 1795187205000, "status": "failed",
         "blocks": [["kind": "card", "card": ["id": "run_failed", "type": "run_failed", "title": "Claude Code's sign-in ran out, so this reply stopped.",
                                              "kind": "auth", "details": "API Error: 401 authentication_error: OAuth token has expired. Please run /login.",
                                              "program": "claude", "program_name": "Claude Code", "actions": ["retry", "sign_in", "switch"],
                                              "answering": "msg_failed_ask", "state": "failed"]]]],
    ]

    /// `-handed`' turns: two of the Builder's handed on to workers, each only the line saying
    /// so, the first to `w_0`, done, and the second to `w_1`, still at work with `-workers`.
    static let handedTurns: [JSON] = [
        ["id": "msg_handed_ask_0", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187300000,
         "blocks": [["kind": "text", "text": "Count the lines in every file in the repo"]]],
        ["id": "msg_handed_0", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_handed_0", "at": 1795187301000, "status": "done",
         "blocks": [["kind": "notice", "text": "Carrying on with this in the background.", "worker": "w_0"]]],
        ["id": "msg_handed_ask_1", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187400000,
         "blocks": [["kind": "text", "text": "Compare the three supplier quotes in a sheet"]]],
        ["id": "msg_handed_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_handed_1", "at": 1795187401000, "status": "done",
         "blocks": [["kind": "notice", "text": "Carrying on with this in the background.", "worker": "w_1"]]],
    ]

    /// `-access`' turn: the Builder asked to open a file on the Desk PC, where `open` is off,
    /// and loom's access card in its reply. With `here`, it reads this iPhone's clipboard
    /// instead, which the phone answers itself; with a state (`allowed`, `ask`, `declined`
    /// or `closed`), the Desk PC's card answered so (Access.swift).
    static func accessTurn(_ mode: String) -> [JSON] {
        let here = mode == "here"
        let state = ["allowed", "ask", "declined", "closed"].contains(mode) ? mode : "asking"
        var card: [String: JSON] = ["id": "access_tc_80", "type": "access", "kind": "device", "call": "tc_80", "agent": "a_1", "host": "", "note": "", "state": JSON(state)]
        card["actions"] = state == "asking" ? JSON(["allow", "ask", "not_now"]) : JSON([String]())
        if here {
            card["title"] = "Let Builder read the clipboard on iPhone"
            card["device"] = "d_4"
            card["device_name"] = "iPhone"
            card["tool"] = "read_clipboard"
        } else {
            card["title"] = "Let Builder open things on Desk PC"
            card["device"] = "d_1"
            card["device_name"] = "Desk PC"
            card["tool"] = "open"
        }
        var blocks: [JSON] = [["kind": "text", "text": JSON(here ? "I'll read what you copied." : "I'll open them on your Desk PC.")], ["kind": "card", "card": .object(card)]]
        if state == "allowed" { blocks.append(["kind": "text", "text": "They're open on your Desk PC now.", "answer": true]) }
        return [
            ["id": "msg_access_ask", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187210000,
             "blocks": [["kind": "text", "text": here ? "What did I just copy?" : "Open the 0.3 release notes on my PC"]]],
            ["id": "msg_access", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_access", "at": 1795187215000, "blocks": .array(blocks)],
        ]
    }

    /// `-tables`' turns: a long reply with a table, task boxes, strikethrough and a
    /// footnote, cut with Show more, then a wide table that scrolls sideways.
    static let tableTurns: [JSON] = [
        ["id": "msg_tables_ask", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187300000,
         "blocks": [["kind": "text", "text": "Where are we with the trip?"]]],
        ["id": "msg_tables_plan", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1795187305000,
         "blocks": [["kind": "text", "text": """
         Here's the trip so far:

         | Day | Where | Train | Cost |
         |:---|:---|:---:|---:|
         | Fri | Oslo → Bergen | 08:25 | 1,249 kr |
         | Sat | Flåm | 10:40 | 690 kr |
         | Sun | Bergen | — | 0 kr |
         | Mon | Bergen → Oslo | 15:58 | 1,249 kr |

         The trains come to 3,188 kr each.
         """]]],
        ["id": "msg_tables_todo", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1795187306000,
         "blocks": [["kind": "text", "text": """
         Still to do before Friday[^1]:

         - [x] Book the trains
         - [x] ~~Hostel~~ Hotel by the harbour
         - [ ] Fjord cruise on Saturday
         - [ ] Pack the rain jacket

         [^1]: Prices are per person, with the `Minipris` fare.
         """]]],
        ["id": "msg_tables_food_ask", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187310000,
         "blocks": [["kind": "text", "text": "What have I eaten today?"]]],
        ["id": "msg_tables_food", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1795187315000,
         "blocks": [["kind": "text", "text": """
         Here's today so far:

         | Item | kcal | Protein | Carbs | Fat | Fibre |
         |---|--:|--:|--:|--:|--:|
         | 4 slices wholegrain toast | 355 | 13 g | 62 g | 5 g | 8 g |
         | 2 eggs, scrambled in butter | 210 | 13 g | 1 g | 17 g | 0 g |
         | Greek yoghurt with **honey** | 190 | 17 g | 22 g | 4 g | 0 g |
         | `protein bar` | 200 | 20 g | 18 g | 7 g | 5 g |
         | Chicken salad wrap | 285 | 24 g | 30 g | 9 g | 4 g |
         | **Total** | **1,240** | **87 g** | **133 g** | **42 g** | **17 g** |

         That's 1,240 kcal and 87 g protein, so you're on track for the day.
         """]]],
    ]

    static func stepsTurn(working: Bool) -> [JSON] {
        let ask: JSON = ["id": "msg_70", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187140000,
                         "blocks": [["kind": "text", "text": "The flashcards app breaks on the train. Can you make it work offline?"]]]
        if working { return [ask] }
        var blocks: [JSON] = (70...73).map { ["kind": "tool", "call": JSON("tc_\($0)")] }
        blocks.append(["kind": "text", "text": "It works offline now. The decks are cached on the phone, and each loads in under 40 ms."])
        return [ask, ["id": "msg_71", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_70", "at": 1795187150000, "blocks": .array(blocks)]]
    }

    /// What the agent thinks after `-steps thought`'s last step.
    static let stepsThought = "**Choosing where to keep the decks**\n\nThe phone has room for every deck, so I'll cache them all when the app opens."

    /// The calls of `-steps`' turn, as the core gives them: what kind of step each is,
    /// where it is in the reply, and the agent's own line for it.
    static func stepsTools(working: Bool) -> [JSON] {
        [
            ["call": "tc_70", "run": "run_70", "block": 0, "tool": "execute", "title": "rg -n \"fetch(\" src", "status": "done", "name": "Bash", "icon": "command",
             "doing": "Finding where the app loads its decks", "did": "Found where the app loads its decks", "input": ["command": "rg -n \"fetch(\" src", "description": "Find where the app loads its decks"]],
            ["call": "tc_71", "run": "run_70", "block": 1, "tool": "other", "title": "mcp__loom__browser_open", "status": "done", "name": "browser_open", "icon": "web",
             "doing": "Opening the app offline to see what breaks", "did": "Opened the app offline to see what breaks"],
            ["call": "tc_72", "run": "run_70", "block": 2, "tool": "other", "title": "mcp__loom__run_code", "status": "done", "name": "run_code", "icon": "script",
             "doing": "Timing how long each deck takes to load", "did": "Timed how long each deck takes to load"],
            ["call": "tc_73", "run": "run_70", "block": 3, "tool": "other", "title": "mcp__loom__use_device", "status": working ? "running" : "done", "name": "use_device", "icon": "device",
             "doing": "Trying the app on your phone with Wi-Fi off", "did": "Tried the app on your phone with Wi-Fi off"],
        ]
    }

    /// Questions as `core.get` gives them, each with what its card shows (core/asks.calx).
    static let approvals: [JSON] = [
        ["call": "tc_30", "run": "run_30", "tool": "edit", "title": "Edit notes/2026-11.md", "detail": "+ ## 21 November\n+ Shipped the iPhone app's first build.", "can_always": true,
         "shown": ["what": "", "lines": [], "more": 0, "code": "+ ## 21 November\n+ Shipped the iPhone app's first build.", "raw": "",
                   "title": "Edit notes/2026-11.md", "place": "", "badges": [], "effect": ["kind": "changes", "words": "Changes files"], "steps": [], "steps_more": 0, "reason": ""]],
        ["call": "tc_31", "run": "run_30", "tool": "other", "title": "Use GMAIL_SEND_EMAIL on the MCP server composio", "can_always": true,
         "detail": ["server": "composio", "tool": "GMAIL_SEND_EMAIL", "arguments": ["recipient_email": "ola@example.com", "subject": "Saturday", "body": "Saturday still works. I'll bring the cake.", "is_html": false]],
         "shown": ["what": "mcp", "more": 0, "code": "",
                   "lines": [["label": "Recipient email", "value": "ola@example.com"], ["label": "Subject", "value": "Saturday"], ["label": "Body", "value": "Saturday still works. I'll bring the cake."], ["label": "Is HTML", "value": "No"]],
                   "raw": "", "title": "Send email in Gmail", "place": "composio · GMAIL_SEND_EMAIL",
                   "badges": [["name": "gmail", "initial": "G", "color": "teal"]], "effect": ["kind": "changes", "words": "Can change"], "steps": [], "steps_more": 0, "reason": ""]],
        ["call": "tc_32", "run": "run_30", "tool": "other", "title": "Use COMPOSIO_MULTI_EXECUTE_TOOL on the MCP server composio", "can_always": true,
         "detail": ["server": "composio", "tool": "COMPOSIO_MULTI_EXECUTE_TOOL", "arguments": [
            "tools": [["tool_slug": "OUTLOOK_OUTLOOK_SEARCH_MESSAGES", "arguments": ["query": "invoice", "top": 10]],
                      ["tool_slug": "GMAIL_FETCH_EMAILS", "arguments": ["query": "from:billing", "max_results": 5]]],
            "thought": "Find last month's invoices in both inboxes so I can total them."]],
         "shown": ["what": "mcp", "lines": [], "more": 0, "code": "",
                   "raw": "{\n  \"tools\": [\n    {\n      \"tool_slug\": \"OUTLOOK_OUTLOOK_SEARCH_MESSAGES\",\n      \"arguments\": {\n        \"query\": \"invoice\",\n        \"top\": 10\n      }\n    },\n    {\n      \"tool_slug\": \"GMAIL_FETCH_EMAILS\",\n      \"arguments\": {\n        \"query\": \"from:billing\",\n        \"max_results\": 5\n      }\n    }\n  ],\n  \"thought\": \"Find last month's invoices in both inboxes so I can total them.\"\n}",
                   "title": "Search messages in Outlook and fetch emails in Gmail", "place": "composio · COMPOSIO_MULTI_EXECUTE_TOOL",
                   "badges": [["name": "outlook", "initial": "O", "color": "sky"], ["name": "gmail", "initial": "G", "color": "teal"]],
                   "effect": ["kind": "changes", "words": "Can change"],
                   "steps": [["title": "Search messages in Outlook", "badge": ["name": "outlook", "initial": "O", "color": "sky"], "chips": [["label": "query", "value": "invoice"], ["label": "top", "value": "10"]], "more": 0],
                             ["title": "Fetch emails in Gmail", "badge": ["name": "gmail", "initial": "G", "color": "teal"], "chips": [["label": "query", "value": "from:billing"], ["label": "max results", "value": "5"]], "more": 0]],
                   "steps_more": 0, "reason": "Find last month's invoices in both inboxes so I can total them."]],
        // A risky one, which Allow is held for.
        ["call": "tc_33", "run": "run_30", "tool": "execute", "title": "rm -rf build", "detail": ["command": "rm -rf build"], "can_always": false, "risky": true,
         "shown": ["what": "", "lines": [], "more": 0, "code": "rm -rf build", "raw": "",
                   "title": "Delete the build folder", "place": "", "badges": [], "effect": ["kind": "deletes", "words": "Risky"], "steps": [], "steps_more": 0, "reason": ""]],
    ]
}
