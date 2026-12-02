import Foundation

// The sample core's views: the gallery's (design/weft/gallery), as an instance draws
// them, from SampleViews.json, which tests/weft/gallery_trees.calx makes; and what the
// instance answers a press, a watch or a filter with. Views with logic show the tree their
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
    /// alone.
    static func weftTurns(_ name: String?) -> [JSON] {
        let shown = views.filter { name == nil || $0.name == name }
        var out: [JSON] = []
        for (n, v) in shown.enumerated() {
            let at = 1795187300000 + n * 60_000
            out.append(["id": JSON("msg_weft_ask_\(n)"), "conversation": "c_1", "role": "person", "from": "d_4", "at": JSON(at),
                        "blocks": [["kind": "text", "text": v.view["title"]]]])
            out.append(["id": JSON("msg_weft_\(n)"), "conversation": "c_1", "role": "agent", "agent": "a_1", "run": JSON("run_weft_\(n)"), "at": JSON(at + 5_000),
                        "blocks": [["kind": "view", "view": v.view]]])
        }
        return out
    }
}

extension SampleCore {
    /// What the instance answers a view's commands with, if it's one of them.
    func weftCmd(_ f: JSON) -> Bool {
        func ok(_ value: JSON) { tell(["t": "result", "id": f["id"], "ok": true, "value": value]) }
        let a = f["args"]
        switch f["name"].text {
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
        default:
            return false
        }
        return true
    }
}
