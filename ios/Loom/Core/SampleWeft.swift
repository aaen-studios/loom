import CryptoKit
import Foundation

// The sample core's views: the gallery's (design/weft/gallery), as an instance draws
// them, from SampleViews.json, which tests/weft/gallery_trees.calx makes; and what the
// instance answers a press, a watch, a filter, a kept field or an ask's Allow with. Views with logic show the tree their
// script drew first; the sample has no script to run, so their handlers change nothing.

extension Sample {
    /// The gallery's views, by name, in the gallery's order.
    static let views: [(name: String, view: JSON)] = {
        guard let url = Bundle.main.url(forResource: "SampleViews", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let all = try? JSON(parsing: data)
        else { return [] }
        return all.array.map { ($0["name"].text, $0["view"]) }
    }()

    /// The pictures the gallery's views give as `data:` pictures in their scripts, as the
    /// instance kept each, by its SHA-256, written out where `picture` finds them.
    static let galleryFiles: [String: String] = {
        guard let url = Bundle.main.url(forResource: "SampleViews", withExtension: "json"),
              let text = try? String(contentsOf: url, encoding: .utf8),
              let found = try? NSRegularExpression(pattern: "data:image/(?:png|jpeg|gif|webp);base64,([A-Za-z0-9+/=]+)")
        else { return [:] }
        var out: [String: String] = [:]
        for m in found.matches(in: text, range: NSRange(text.startIndex..., in: text)) {
            guard let r = Range(m.range(at: 1), in: text), let data = Data(base64Encoded: String(text[r])) else { continue }
            let sha = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
            let path = FileManager.default.temporaryDirectory.appendingPathComponent("loom-\(sha)").path
            if out[sha] == nil, FileManager.default.createFile(atPath: path, contents: data) { out[sha] = path }
        }
        return out
    }()

    /// What the gallery's moving views change to once pressed, by name: each the tree and
    /// state their script drew, and how long after the one before, in ms.
    static let thens: [String: [(after: Double, tree: JSON, state: JSON)]] = {
        guard let url = Bundle.main.url(forResource: "SampleViews", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let all = try? JSON(parsing: data)
        else { return [:] }
        var out: [String: [(after: Double, tree: JSON, state: JSON)]] = [:]
        for v in all.array where !v["then"].array.isEmpty {
            out[v["name"].text] = v["then"].array.map { ($0["after"].double ?? 1000, $0["tree"], $0["state"]) }
        }
        return out
    }()

    /// `-weft name`'s turn in the Builder's chat: the person asking for a view of the
    /// gallery's, and the reply that shows it; or every view, a reply each, for `-weft`
    /// alone. A path to a `.json` file shows the view in it, as tests/weft/build.calx
    /// prints one. With `-weftPlaying`, their sequencers play, and with `-weftReminders`,
    /// each has two reminders.
    static func weftTurns(_ name: String?) -> [JSON] {
        let file = name.flatMap { $0.hasSuffix(".json") ? FileManager.default.contents(atPath: $0) : nil }.flatMap { try? JSON(parsing: $0) }
        let shown = file.map { [(name: "file", view: $0)] } ?? views.filter { name == nil || $0.name == name }
        let args = ProcessInfo.processInfo.arguments
        let play = args.contains("-weftPlaying")
        let remind = args.contains("-weftReminders")
        var out: [JSON] = []
        for (n, v) in shown.enumerated() {
            let at = 1795187300000 + n * 60_000
            var view = play ? playing(v.view) : v.view
            if remind { view = reminded(view) }
            out.append(["id": JSON("msg_weft_ask_\(n)"), "conversation": "c_1", "role": "person", "from": "d_4", "at": JSON(at),
                        "blocks": [["kind": "text", "text": v.view["title"]]]])
            out.append(["id": JSON("msg_weft_\(n)"), "conversation": "c_1", "role": "agent", "agent": "a_1", "run": JSON("run_weft_\(n)"), "at": JSON(at + 5_000),
                        "blocks": [["kind": "view", "view": view]]])
        }
        return out
    }

    /// The view with two reminders, for screenshots of its menu's Reminders: a round's
    /// break in 25 minutes, and a plan for the day each weekday at 09:00.
    static func reminded(_ view: JSON) -> JSON {
        guard case .object(var v) = view else { return view }
        let now = Date()
        var nine = Calendar.current.date(bySettingHour: 9, minute: 0, second: 0, of: now) ?? now
        if nine <= now { nine = Calendar.current.date(byAdding: .day, value: 1, to: nine) ?? nine }
        let ms = { (d: Date) in JSON(Int(d.timeIntervalSince1970 * 1000)) }
        v["reminders"] = .array([
            ["id": "round", "at": ms(now.addingTimeInterval(25 * 60)), "every": "", "text": "Time for a break"],
            ["id": "plan", "at": ms(nine), "every": "weekday", "text": "Plan the day"],
        ])
        return .object(v)
    }

    /// The pomodoro's reminder as the core hands one on to notify (`core.notify`), which
    /// a tap opens the Builder's chat at, for `-remindNow`.
    static var reminderNotice: JSON {
        let view = views.first { $0.name == "pomodoro" }?.view ?? .null
        let name = agents.first { $0["id"].text == "a_1" }?["name"].text ?? "Builder"
        return ["t": "core.notify", "kind": "notify", "agent": "a_1", "title": JSON("\(name): \(view["title"].text)"),
                "body": "Time for a break", "conversation": "c_1", "message": "msg_weft_0", "view": view["id"], "tag": "n_remind"]
    }

    /// The person's one app, a drum machine, as `app.list` and `app.open` give it, from
    /// SampleApp.json: a view a scratch instance saved, with the tree its script drew.
    static let app: JSON = {
        guard let url = Bundle.main.url(forResource: "SampleApp", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let app = try? JSON(parsing: data)
        else { return .null }
        return app
    }()

    /// The person's apps as `app.list` gives them: the drum machine, and with `-apps` three
    /// more, listed only, for screenshots of Settings › Apps.
    static let apps: [JSON] = {
        guard !app.isNull else { return [] }
        guard ProcessInfo.processInfo.arguments.contains("-apps") else { return [app["app"]] }
        let more: [JSON] = [
            ["id": "app_2", "name": "packing list", "icon": "package", "title": "Packing list", "agent": "a_2", "at": 1795188000000],
            ["id": "app_3", "name": "pixel art", "icon": "image", "title": "Pixel art", "agent": "a_1", "at": 1795188100000],
            ["id": "app_4", "name": "northern lights", "icon": "moon", "title": "Northern lights", "agent": "a_4", "at": 1795188200000, "logic": true],
        ]
        return [app["app"]] + more
    }()

    /// `-apps`'s turns in the Builder's chat: the person asking for a drum machine, the
    /// reply that shows it, and the one that saved it as an app, with its chip.
    static func appTurns() -> [JSON] {
        let at = 1795187900000
        let a = app["app"]
        let chip: JSON = ["id": a["id"], "name": a["name"], "icon": a["icon"], "icon_ops": a["icon_ops"], "agent": "a_1"]
        return [
            ["id": "msg_app_ask", "conversation": "c_1", "role": "person", "from": "d_4", "at": JSON(at),
             "blocks": [["kind": "text", "text": "make me a drum machine"]]],
            ["id": "msg_app_drums", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_app_1", "at": JSON(at + 5_000),
             "blocks": [["kind": "text", "text": "Here's one: four rows of sixteen steps at 102 bpm."], ["kind": "view", "view": app["view"]]]],
            ["id": "msg_app_save", "conversation": "c_1", "role": "person", "from": "d_4", "at": JSON(at + 60_000),
             "blocks": [["kind": "text", "text": "save it"]]],
            ["id": "msg_app_saved", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_app_2", "at": JSON(at + 65_000),
             "blocks": [["kind": "text", "text": "Saved. It's one of your apps now."], ["kind": "app", "app": chip]]],
        ]
    }

    /// With `-weftInvalid`, what the instance says when `-weft name`'s form is sent with
    /// nothing in it (protocol.md, "Views", `view.invalid`): each required field's words,
    /// for screenshots of a refused form.
    static func refused() -> JSON? {
        let args = ProcessInfo.processInfo.arguments
        guard args.contains("-weftInvalid"), let i = args.firstIndex(of: "-weft"), i + 1 < args.count,
              let v = views.first(where: { $0.name == args[i + 1] })?.view else { return nil }
        var errors: [String: JSON] = [:]
        func walk(_ n: JSON) {
            if n["check"]["required"].bool == true {
                let style = n["style"].text
                let said = n["t"].text == "select" ? (style == "checks" ? "Pick at least one" : "Pick one") : "Fill this in"
                errors[n["id"].text] = JSON(n["check"]["error"].string ?? said)
            }
            for k in n["c"].array { walk(k) }
        }
        walk(v["tree"])
        return ["t": "view.invalid", "message": "msg_weft_0", "view": v["id"], "node": "", "errors": .object(errors)]
    }

    /// The view with its sequencers playing, for screenshots of a view that plays. Only
    /// they change: the sample has no script to draw the tree again, so a button that
    /// says Play still does.
    static func playing(_ view: JSON) -> JSON {
        guard case .object(var v) = view, case .object(var seqs)? = v["seqs"] else { return view }
        for (name, s) in seqs {
            if case .object(var q) = s {
                q["playing"] = .bool(true)
                seqs[name] = .object(q)
            }
        }
        v["seqs"] = .object(seqs)
        return .object(v)
    }
}

extension SampleCore {
    /// `-weftThen`: once on screen, the view `-weft name` shows changes as its script drew
    /// it once pressed, each change after the last, as `view.changed`, for recordings of its
    /// motion.
    func playThen(_ name: String) {
        guard let view = Sample.views.first(where: { $0.name == name })?.view["id"].string else { return }
        var at = 0.0
        for step in Sample.thens[name] ?? [] {
            at += step.after / 1000
            later(at) { [self] in
                changeView("msg_weft_0", view) { v in
                    v["tree"] = step.tree
                    v["state"] = step.state
                }
            }
        }
    }

    /// What the instance answers a view's commands with, if it's one of them.
    func weftCmd(_ f: JSON) -> Bool {
        func ok(_ value: JSON) { tell(["t": "result", "id": f["id"], "ok": true, "value": value]) }
        let a = f["args"]
        switch f["name"].text {
        case "app.list":
            ok(["apps": .array(apps)])
        case "app.save":
            appSave(f)
        case "app.open":
            guard a["app"] == Sample.app["app"]["id"] || a["app"] == Sample.app["app"]["name"] else {
                tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_found", "message": JSON("There's no app \(a["app"].text).")]])
                return true
            }
            ok(["app": Sample.app["app"], "view": Sample.app["view"]])
        case "app.close":
            ok(["closed": true])
        case "app.remove":
            apps.removeAll { $0["id"] == a["app"] || $0["name"] == a["app"] }
            ok(["removed": true])
            event("app.removed", ["app": a["app"]])
        case "view.action":
            // A reply in an app open on its own goes to the chat it was saved in.
            if a["action"].text == "reply", !a["app"].isNull {
                ok(["conversation": "c_1"])
                return true
            }
            ok(a["action"].text == "rows" ? ["changed": 1] : [:])
        case "view.event":
            ok(["ok": true])
        case "view.watch":
            ok(["watching": JSON(a["views"].array.count)])
            if let name = weftThen, a["views"].array.contains(where: { $0["message"].text == "msg_weft_0" }) {
                weftThen = nil
                playThen(name)
            }
        case "view.filter":
            // The instance filters a view's kept data; the sample has none, so its tree
            // comes back as it is: a view in a message, or an app open on its own.
            let view = a["app"].isNull
                ? messages.values.joined().first { $0["id"] == a["message"] }?["blocks"].array.first { $0["view"]["id"] == a["view"] }?["view"]
                : (a["app"] == Sample.app["app"]["id"] ? Sample.app["view"] : nil)
            guard let view else {
                tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_found", "message": "No such view."]])
                return true
            }
            if view["logic"].bool == true {
                tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "bad_request", "message": "A view with logic filters in its script."]])
                return true
            }
            ok(["tree": view["tree"]])
        case "view.keep":
            // The field kept, each node that keeps it showing the value, one rev on.
            ok(["ok": true])
            changeView(a["message"].text, a["view"].text) { view in
                view["tree"] = Self.kept(view["tree"] ?? .null, a["name"].text, a["value"])
                var state: [String: JSON] = [:]
                if case .object(let o) = view["state"] ?? .null { state = o }
                state[a["name"].text] = a["value"]
                view["state"] = .object(state)
            }
        case "view.allow":
            // The sample reads nothing from outside: Allow and Not now both drop the ask.
            ok(["allowed": JSON(a["allow"].bool == true)])
            changeView(a["message"].text, a["view"].text) { view in
                view["asks"] = .array([])
            }
        case "view.unremind":
            // Stopped from the view's menu: it has the rest.
            ok(.bool(true))
            changeView(a["message"].text, a["view"].text) { view in
                view["reminders"] = .array((view["reminders"] ?? .null).array.filter { $0["id"] != a["id"] })
            }
        default:
            return false
        }
        return true
    }

    /// The view `view` in `message` changed by `change` and one rev on, kept and sent as
    /// `view.changed`.
    private func changeView(_ message: String, _ view: String, _ change: (inout [String: JSON]) -> Void) {
        for (conversation, list) in messages {
            for (i, m) in list.enumerated() where m["id"].text == message {
                guard case .object(var kept) = m, case .array(var blocks) = m["blocks"],
                      let b = blocks.firstIndex(where: { $0["view"]["id"].text == view }),
                      case .object(var block) = blocks[b], case .object(var v) = block["view"] ?? .null else { continue }
                change(&v)
                let rev = JSON(((v["rev"] ?? .null).int ?? 0) + 1)
                v["rev"] = rev
                block["view"] = .object(v)
                blocks[b] = .object(block)
                kept["blocks"] = .array(blocks)
                messages[conversation]?[i] = .object(kept)
                event("view.changed", ["conversation": JSON(conversation), "message": JSON(message), "view": JSON(view), "rev": rev,
                                       "tree": v["tree"] ?? .null, "state": v["state"] ?? .null, "asks": v["asks"] ?? .null,
                                       "reminders": v["reminders"] ?? .null])
                return
            }
        }
    }

    /// `-remindNow`: once the phone lets loom notify, the pomodoro's reminder comes, for
    /// screenshots of it and of the tap that opens its view.
    func remindSoon() {
        Task { @MainActor [self] in
            guard await Notifications.ask() else { return }
            later(2) { [self] in tell(Sample.reminderNotice) }
        }
    }

    /// `tree` with each node that keeps `name` showing `value`.
    private static func kept(_ tree: JSON, _ name: String, _ value: JSON) -> JSON {
        guard case .object(var node) = tree else { return tree }
        if (node["keep"] ?? .null).text == name { node["value"] = value }
        if case .array(let kids) = node["c"] ?? .null {
            node["c"] = .array(kids.map { kept($0, name, value) })
        }
        return .object(node)
    }

    /// `app.save`, as the instance does it: the view in the message is the app's now, its
    /// chip goes right after it, and the message is told as message.updated.
    private func appSave(_ f: JSON) {
        let a = f["args"]
        func refuse(_ code: String, _ why: String) {
            tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": JSON(code), "message": JSON(why)]])
        }
        let name = a["name"].text.trimmingCharacters(in: .whitespaces)
        if apps.contains(where: { $0["name"].text.lowercased() == name.lowercased() }) {
            refuse("bad_request", "You have an app called \(name) already.")
            return
        }
        for (c, list) in messages {
            guard let i = list.firstIndex(where: { $0["id"] == a["message"] }), case .object(var m) = list[i],
                  let at = m["blocks"]?.array.firstIndex(where: { $0["view"]["id"] == a["view"] })
            else { continue }
            var blocks = m["blocks"]?.array ?? []
            if !blocks[at]["view"]["app"].isNull {
                refuse("bad_request", "It's one of your apps already.")
                return
            }
            let id = "app_\(apps.count + 10)"
            let agent = m["agent"] ?? ""
            let mark: JSON = ["id": JSON(id), "name": JSON(name), "icon": "app-window"]
            let app: JSON = ["id": JSON(id), "name": JSON(name), "icon": "app-window", "title": blocks[at]["view"]["title"], "agent": agent, "at": JSON(Sample.now())]
            if case .object(var b) = blocks[at], case .object(var v) = b["view"] ?? .null {
                v["app"] = mark
                b["view"] = .object(v)
                blocks[at] = .object(b)
            }
            blocks.insert(["kind": "app", "app": ["id": JSON(id), "name": JSON(name), "icon": "app-window", "agent": agent]], at: at + 1)
            m["blocks"] = .array(blocks)
            apps.append(app)
            tell(["t": "result", "id": f["id"], "ok": true, "value": ["app": app]])
            event("message.updated", ["conversation": JSON(c), "message": .object(m)])
            return
        }
        refuse("not_found", "There's no such view.")
    }
}
