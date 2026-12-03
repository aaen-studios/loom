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

    /// `-weft name`'s turn in the Builder's chat: the person asking for a view of the
    /// gallery's, and the reply that shows it; or every view, a reply each, for `-weft`
    /// alone. With `-weftPlaying`, their sequencers play.
    static func weftTurns(_ name: String?) -> [JSON] {
        let shown = views.filter { name == nil || $0.name == name }
        let play = ProcessInfo.processInfo.arguments.contains("-weftPlaying")
        var out: [JSON] = []
        for (n, v) in shown.enumerated() {
            let at = 1795187300000 + n * 60_000
            out.append(["id": JSON("msg_weft_ask_\(n)"), "conversation": "c_1", "role": "person", "from": "d_4", "at": JSON(at),
                        "blocks": [["kind": "text", "text": v.view["title"]]]])
            out.append(["id": JSON("msg_weft_\(n)"), "conversation": "c_1", "role": "agent", "agent": "a_1", "run": JSON("run_weft_\(n)"), "at": JSON(at + 5_000),
                        "blocks": [["kind": "view", "view": play ? playing(v.view) : v.view]]])
        }
        return out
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
    /// What the instance answers a view's commands with, if it's one of them.
    func weftCmd(_ f: JSON) -> Bool {
        func ok(_ value: JSON) { tell(["t": "result", "id": f["id"], "ok": true, "value": value]) }
        let a = f["args"]
        switch f["name"].text {
        case "app.list":
            ok(["apps": .array(Sample.app.isNull ? [] : [Sample.app["app"]])])
        case "app.open":
            guard a["app"] == Sample.app["app"]["id"] || a["app"] == Sample.app["app"]["name"] else {
                tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_found", "message": JSON("There's no app \(a["app"].text).")]])
                return true
            }
            ok(["app": Sample.app["app"], "view": Sample.app["view"]])
        case "app.close":
            ok(["closed": true])
        case "app.remove":
            ok(["removed": true])
        case "view.action":
            ok(a["action"].text == "rows" ? ["changed": 1] : [:])
        case "view.event":
            ok(["ok": true])
        case "view.watch":
            ok(["watching": JSON(a["views"].array.count)])
        case "view.filter":
            // The instance filters a view's kept data; the sample has none, so its tree
            // comes back as it is.
            let view = messages.values.joined().first { $0["id"] == a["message"] }?["blocks"].array.first { $0["view"]["id"] == a["view"] }?["view"]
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
                                       "tree": v["tree"] ?? .null, "state": v["state"] ?? .null, "asks": v["asks"] ?? .null])
                return
            }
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
}
