import UIKit

// The person's saved apps (docs/weft-spec.md, "Apps"; protocol.md, "Apps"), as
// desktop/src/model/weft_apps.rs has them: views kept by name, with one state wherever
// they're open. The instance keeps them and runs each one's logic; this keeps the list
// (`app.list`, for the search and Settings › Apps), the app open on its own in its
// sheet (`app.open`) with the filters and sorts picked in it here, and every view open
// from an app as `app.changed` says, wherever this app has it. A view's menu saves one
// (`app.save`), and Settings › Apps removes one (`app.remove`).

/// An app's id, name and Lucide icon, with the icon's ops, as a view open from it, its
/// chip and the list have them.
struct WeftAppMark: Equatable, Sendable {
    var id: String
    var name: String
    var icon: String
    var iconOps: [WOp]

    /// The app `a` names, or none without an id.
    init?(_ a: JSON) {
        id = a["id"].text
        guard !id.isEmpty else { return nil }
        name = a["name"].text
        icon = a["icon"].text
        iconOps = WOp.all(a["icon_ops"]) ?? []
    }
}

/// An `app` block: the app a reply saved, which opens it, and whether it's been removed
/// since.
struct AppChip: Equatable, Sendable {
    var mark: WeftAppMark
    /// The agent that saved it.
    var agent: String
    var gone: Bool

    init?(_ a: JSON) {
        guard let mark = WeftAppMark(a) else { return nil }
        self.mark = mark
        agent = a["agent"].text
        gone = a["gone"].bool == true
    }
}

/// One of the person's apps, as `app.list` gives it.
struct SavedApp: Equatable, Sendable, Identifiable {
    var mark: WeftAppMark
    /// The view's title.
    var title: String
    /// The agent that saved it.
    var agent: String
    var at: Int
    var logic: Bool

    var id: String { mark.id }

    init?(_ a: JSON) {
        guard let mark = WeftAppMark(a) else { return nil }
        self.mark = mark
        title = a["title"].text
        agent = a["agent"].text
        at = a["at"].int ?? 0
        logic = a["logic"].bool == true
    }
}

struct WeftApps: Sendable {
    /// The person's apps, oldest first, once `app.list` answered.
    var list: [SavedApp]?
    /// The app open on its own, and its view as it is now, once `app.open` answered.
    var open: SavedApp?
    var view: WeftView?
    /// The app asked for, by its id or name, until it's answered.
    var asked: String?
    /// The `app.open` sent last, whose answer is the one taken.
    var openCmd: String?
    /// Whether the instance was told of the app open here since it connected.
    var told = false
    /// Why the last `app.open` was refused, for the sheet to say.
    var refused: String?
    /// Whether the app's sheet shows: from its open until it's closed.
    var shown = false
    /// Whether it was opened from Settings › Apps, whose page shows its sheet, over
    /// Settings, in place of the chat's.
    var fromSettings = false

    /// The id of the app open here, or asked for.
    var id: String? { asked ?? open?.id }
}

extension Model {
    /// Asks for the person's apps (`app.list`), for the search to find.
    func loadApps() -> JSON {
        ["t": "cmd", "id": JSON(id("app.apps_list")), "name": "app.list"]
    }

    /// Keeps the view `view` in `message` as one of the person's apps, by `name`
    /// (`app.save`): it becomes the app, with its chip after it.
    func saveApp(message: String, view: String, name: String) -> JSON {
        ["t": "cmd", "id": JSON(id("app.app_save")), "name": "app.save",
         "args": ["message": JSON(message), "view": JSON(view), "name": JSON(name)]]
    }

    /// Removes the app `app` (`app.remove`), which the person said yes to. Where it was
    /// open, the view stays as it is; `app.removed` takes it off the list.
    func removeApp(_ app: String) -> JSON {
        ["t": "cmd", "id": JSON(id("app.app_remove")), "name": "app.remove", "args": ["app": JSON(app)]]
    }

    /// What the app open on its own draws: its view, or the instance's tree for what the
    /// person picked in it here, kept by its id, with the picks, and when that tree stops
    /// showing when it's the view's older self's.
    func appShown(_ v: WeftView) -> (view: WeftView, picked: WeftPicked?, until: Date?) {
        guard let app = apps.open?.id, let kept = weft.kept[WeftState.key("", app)] else { return (v, nil, nil) }
        let (tree, until) = kept.shown(rev: v.rev, now: .now)
        return (tree.flatMap { v.with(tree: $0) } ?? v, kept.picked, until)
    }

    /// Opens the app `app` (its id or name) on its own, in its sheet: the instance answers
    /// with it and its view, runs its logic while it's open, and sends its changes.
    func openApp(_ app: String) -> JSON {
        if apps.open?.id != app { apps.open = nil; apps.view = nil }
        apps.asked = app
        apps.refused = nil
        apps.told = true
        apps.shown = true
        let cmd = id("app.app_open")
        apps.openCmd = cmd
        return ["t": "cmd", "id": JSON(cmd), "name": "app.open", "args": ["app": JSON(app)]]
    }

    /// Closes the app open on its own, telling the instance, or none when none is.
    func closeApp() -> JSON? {
        apps.shown = false
        apps.fromSettings = false
        apps.refused = nil
        guard let app = apps.id else { return nil }
        apps.open = nil
        apps.view = nil
        apps.asked = nil
        apps.openCmd = nil
        let told = apps.told
        apps.told = false
        guard told, synced else { return nil }
        return ["t": "cmd", "id": JSON(id("app.app_close")), "name": "app.close", "args": ["app": JSON(app)]]
    }

    /// After a reconnect, the app open here is opened again, so its logic runs and its
    /// view is as it is now. None when nothing's open, or it's been said.
    func reopenApp() -> JSON? {
        guard !apps.told, synced, let app = apps.id else { return nil }
        return openApp(app)
    }

    /// A press or a field's change in the app open on its own: `view.event` with its
    /// handler, `view.keep` for a kept field, `view.action` for an action of a view without
    /// logic, or a filter or a sort kept by the app's id here, with the `view.filter` for
    /// it. A reply goes as `view.action` too: the person's message in the chat it was
    /// saved in, which the answer opens under the sheet.
    func appAction(_ a: WAct) -> JSON? {
        guard let app = apps.open?.id else { return nil }
        switch a.action {
        case "open", "copy":
            return nil
        case "filter", "sort":
            return viewPick(message: "", view: app, a.action, a.value)
        case "event":
            let args: JSON = ["app": JSON(app), "node": a.value["node"], "handler": a.value["handler"], "value": a.value["value"]]
            return ["t": "cmd", "id": JSON(id("app.view_action")), "name": "view.event", "args": args]
        case "keep":
            let args: JSON = ["app": JSON(app), "name": a.value["name"], "value": a.value["value"]]
            return ["t": "cmd", "id": JSON(id("app.view_action")), "name": "view.keep", "args": args]
        default:
            var args: [String: JSON] = ["app": JSON(app), "action": JSON(a.action), "value": a.value]
            if !a.node.isEmpty { args["node"] = JSON(a.node) }
            // A form's reply takes its values, which the instance checks first.
            if a.action == "reply", !a.values.isNull { args["values"] = a.values }
            return ["t": "cmd", "id": JSON(id("app.view_action")), "name": "view.action", "args": .object(args)]
        }
    }

    /// The answer to `app.list`, `app.open`, `app.close`, `app.save` or `app.remove`, when
    /// it's one of theirs.
    func appResult(_ f: JSON) -> Bool {
        let id = f["id"].text
        if id.hasPrefix("app.apps_list") {
            if case .array(let all) = f["value"]["apps"] { apps.list = all.compactMap(SavedApp.init) }
            return true
        }
        if id.hasPrefix("app.app_save") || id.hasPrefix("app.app_remove") {
            if !f["error"].isNull {
                notice = f["error"]["message"].string ?? f["error"]["code"].text
            } else if let app = SavedApp(f["value"]["app"]), apps.list?.contains(where: { $0.id == app.id }) == false {
                apps.list?.append(app)
            }
            return true
        }
        if id.hasPrefix("app.app_close") { return true }
        guard id.hasPrefix("app.app_open") else { return false }
        // An answer to an app asked for before the one asked for now, or closed since,
        // is left.
        guard apps.openCmd == id, let asked = apps.asked else { return true }
        apps.openCmd = nil
        apps.asked = nil
        if !f["error"].isNull {
            // It's closed here, so it isn't asked for again on its own.
            apps.refused = f["error"]["message"].string ?? f["error"]["code"].text
            apps.open = nil
            apps.view = nil
            apps.told = false
            return true
        }
        // Asked by its name, it's known by its id from now on.
        guard let app = SavedApp(f["value"]["app"]) else {
            apps.asked = asked
            return true
        }
        apps.open = app
        apps.view = WeftView(f["value"]["view"])
        return true
    }

    /// An app changed (`app.changed`): each view open from it, in every message this app
    /// has, the reply being written and the app open on its own.
    func appChanged(_ f: JSON) {
        let app = f["app"].text
        weft.invalid["app \(app)"] = nil
        func change(_ blocks: inout [Block]) {
            for i in blocks.indices {
                guard let v = blocks[i].view, v.app?.id == app, let new = v.changed(f) else { continue }
                blocks[i].view = new
            }
        }
        for i in messages.indices { change(&messages[i].blocks) }
        for i in pins.indices { change(&pins[i].message.blocks) }
        for key in Array(live.keys) {
            guard var blocks = live[key] else { continue }
            change(&blocks)
            live[key] = blocks
        }
        if apps.open?.id == app, let new = apps.view?.changed(f) {
            if let a = new.app { apps.open?.mark = a }
            apps.view = new
        }
        // Renamed, or given a new icon: the list has it so.
        if let a = WeftAppMark(f["view"]["app"]), let list = apps.list {
            apps.list = list.map { x in
                guard x.id == app else { return x }
                var y = x
                y.mark = a
                return y
            }
        }
    }

    /// An app was removed (`app.removed`): it leaves the list, and its sheet says so. The
    /// views it was open in come again as `message.updated`, no longer the app's.
    func appRemoved(_ f: JSON) {
        let app = f["app"].text
        apps.list?.removeAll { $0.id == app }
        // Its picks here go with it.
        weft.kept[WeftState.key("", app)] = nil
        if apps.id == app {
            apps.open = nil
            apps.view = nil
            apps.asked = nil
            apps.told = false
            if apps.shown { apps.refused = "This app was removed." }
        }
    }

    /// The person's apps whose name or view's title has `q`, those whose name starts with
    /// it first, then by name.
    func appsFound(_ q: String) -> [SavedApp] {
        let q = q.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty, let list = apps.list else { return [] }
        func has(_ s: String) -> Bool { s.range(of: q, options: [.caseInsensitive, .diacriticInsensitive]) != nil }
        func starts(_ s: String) -> Bool { s.range(of: q, options: [.caseInsensitive, .diacriticInsensitive, .anchored]) != nil }
        return list.filter { has($0.mark.name) || has($0.title) }
            .sorted { a, b in
                let (sa, sb) = (starts(a.mark.name), starts(b.mark.name))
                if sa != sb { return sa }
                return a.mark.name.localizedCaseInsensitiveCompare(b.mark.name) == .orderedAscending
            }
    }
}

extension Session {
    /// Opens the app `id` in its sheet, closing another open there first: over the chat or
    /// the list, or over Settings from Settings › Apps.
    func showApp(_ id: String, fromSettings: Bool = false) {
        if let other = model.apps.id, other != id { send(model.closeApp()) }
        send(model.openApp(id))
        model.apps.fromSettings = fromSettings
    }

    /// Closes the app's sheet.
    func closeApp() {
        send(model.closeApp())
    }

    /// A press in the app open on its own: what the app does itself (a link opened, words
    /// copied), or what goes to the instance.
    func appAct(_ a: WAct) {
        if ownAct(a) { return }
        if a.action == "files" {
            if let app = model.apps.open?.id { viewFiles(message: "", view: "", app: app, a) }
            return
        }
        send(model.appAction(a))
    }
}
