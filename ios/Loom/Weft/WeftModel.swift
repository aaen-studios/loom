import UIKit
import UniformTypeIdentifiers

// The model's side of views (protocol.md, "Views"), as desktop/src/model.rs and
// desktop/src/model/weft_picks.rs have it: a view shown or changed while a reply is
// written, `view.changed` applied wherever the view is, the commands for what's pressed in
// one, the filters and sorts picked here and the trees the instance gives for them, and
// which views with logic are on screen.

extension Model {
    /// A view the agent showed or changed while its reply is written: in its place among
    /// the reply's blocks, the whole of it each time.
    func viewFrame(_ f: JSON) {
        guard let view = WeftView(f["view"]) else { return }
        let message = f["message"].text
        let block = f["block"].int ?? 0
        guard block >= 0 else { return }
        var blocks = live.removeValue(forKey: message) ?? []
        while blocks.count <= block { blocks.append(.text("", "")) }
        var b = Block.text("view", "")
        b.view = view
        b.fit = Fit(rawValue: f["view"]["fit"].text) ?? Fit(rawValue: f["fit"].text) ?? .across
        blocks[block] = b
        live[message] = blocks
    }

    /// A view changed by its logic or its data (`view.changed`): its new tree in the
    /// message it's in, open, pinned or still being written, kept so until the cache has
    /// it too.
    func viewChanged(_ f: JSON) {
        let message = f["message"].text
        let id = f["view"].text
        var newest: WeftView?
        func change(_ blocks: inout [Block]) {
            for i in blocks.indices {
                guard let v = blocks[i].view, v.id == id, let new = v.changed(f) else { continue }
                blocks[i].view = new
                newest = new
            }
        }
        for i in messages.indices where messages[i].id == message { change(&messages[i].blocks) }
        for i in pins.indices where pins[i].message.id == message { change(&pins[i].message.blocks) }
        if var blocks = live[message] {
            change(&blocks)
            live[message] = blocks
        }
        if let newest { weft.changed[WeftState.key(message, id)] = newest }
        // A form refused before it changed isn't shown refused again when its view is
        // drawn afresh: the view on screen keeps what it took.
        weft.invalid[WeftState.key(message, id)] = nil
    }

    /// A form sent from here that the instance refused (`view.invalid`): each wrong field's
    /// words, which its view shows under them until they change.
    func viewInvalid(_ f: JSON) {
        weft.refusals += 1
        let app = f["app"].text
        let key = app.isEmpty ? WeftState.key(f["message"].text, f["view"].text) : "app \(app)"
        weft.invalid[key] = WeftInvalid(seq: weft.refusals, f)
    }

    /// A message as read from the cache, with each view as its newest change left it, which
    /// the cache may not have yet.
    func weftNewest(_ m: Message) -> Message {
        if weft.changed.isEmpty { return m }
        var m = m
        for i in m.blocks.indices {
            guard let v = m.blocks[i].view else { continue }
            let key = WeftState.key(m.id, v.id)
            guard let newer = weft.changed[key] else { continue }
            if newer.rev > v.rev {
                m.blocks[i].view = newer
            } else {
                // The cache has caught up.
                weft.changed[key] = nil
            }
        }
        return m
    }

    /// A press in the view `view` of reply `message` that goes to the instance: one of
    /// its actions, which wakes its agent, runs a routine or changes rows, or what its
    /// logic heard. A reply goes as the person's answer, which the view keeps, locked
    /// (docs/agents-that-do-things.md, "An answer stays on its card"). Open and copy are the app's. What its
    /// logic heard goes with the theme it's drawn in, `scheme`, which an export from the
    /// press is made in.
    func viewAct(message: String, view: String, _ a: WAct, scheme: String? = nil) -> JSON? {
        switch a.action {
        case "reply":
            var about: [String: JSON] = ["message": JSON(message), "view": JSON(view), "node": JSON(a.node)]
            if !a.values.isNull { about["values"] = a.values }
            return choose(plain(a.value), about: .object(about))
        case "open", "copy":
            return nil
        case "filter", "sort":
            return viewPick(message: message, view: view, a.action, a.value)
        case "event":
            var args: [String: JSON] = ["message": JSON(message), "view": JSON(view), "node": a.value["node"], "handler": a.value["handler"], "value": a.value["value"]]
            if let scheme { args["scheme"] = JSON(scheme) }
            return ["t": "cmd", "id": JSON(id("app.view_action")), "name": "view.event", "args": .object(args)]
        case "keep":
            let args: JSON = ["message": JSON(message), "view": JSON(view), "name": a.value["name"], "value": a.value["value"]]
            return ["t": "cmd", "id": JSON(id("app.view_action")), "name": "view.keep", "args": args]
        default:
            // The node pressed: a form sent to the agent is the view's answer, which it
            // keeps, locked.
            var args: [String: JSON] = ["message": JSON(message), "view": JSON(view), "action": JSON(a.action), "value": a.value]
            if !a.node.isEmpty { args["node"] = JSON(a.node) }
            return ["t": "cmd", "id": JSON(id("app.view_action")), "name": "view.action", "args": .object(args)]
        }
    }

    /// The person's Allow, or Not now, on a view's ask to read `host` (protocol.md,
    /// "Views"): `view.allow`.
    func viewAllow(message: String, view: String, host: String, allow: Bool) -> JSON {
        let args: JSON = ["message": JSON(message), "view": JSON(view), "host": JSON(host), "allow": .bool(allow)]
        return ["t": "cmd", "id": JSON(id("app.view_allow")), "name": "view.allow", "args": args]
    }

    /// The person stops one of a view's reminders from its menu (protocol.md, "Views"):
    /// `view.unremind`. The view says its reminders again once it has.
    func unremind(message: String, view: String, reminder: String) -> JSON {
        let args: JSON = ["message": JSON(message), "view": JSON(view), "id": JSON(reminder)]
        return ["t": "cmd", "id": JSON(id("app.unremind")), "name": "view.unremind", "args": args]
    }

    // MARK: Filters and sorts

    /// A filter or a sort picked in a view: kept, and the `view.filter` to send for it, or
    /// none when nothing's picked any more, as then the view's own tree shows.
    func viewPick(message: String, view: String, _ action: String, _ value: JSON) -> JSON? {
        let key = WeftState.key(message, view)
        var kept = weft.kept[key] ?? WeftKept()
        guard kept.picked.pick(action, value) else { return nil }
        if kept.picked.isEmpty {
            weft.kept[key] = nil
            return nil
        }
        weft.kept[key] = kept
        return askFilter(message, view)
    }

    private func askFilter(_ message: String, _ view: String) -> JSON? {
        guard synced, let own = ownView(message, view) else { return nil }
        let key = WeftState.key(message, view)
        guard var kept = weft.kept[key] else { return nil }
        let cmd = id("app.view_filter")
        kept.asked = (own.rev, .now)
        weft.kept[key] = kept
        weft.seq += 1
        weft.asks[cmd] = (key, weft.seq, own.rev)
        return ["t": "cmd", "id": JSON(cmd), "name": "view.filter", "args": kept.picked.args(message, view)]
    }

    /// The view as the chat has it now: being written, in a message, or in a pin; or,
    /// with no message, the app `view` open on its own.
    private func ownView(_ message: String, _ view: String) -> WeftView? {
        if message.isEmpty { return apps.open?.id == view ? apps.view : nil }
        let find = { (blocks: [Block]) in blocks.lazy.compactMap(\.view).first { $0.id == view } }
        if let blocks = live[message], let v = find(blocks) { return v }
        if let m = messages.first(where: { $0.id == message }), let v = find(m.blocks) { return v }
        if let p = pins.first(where: { $0.message.id == message }), let v = find(p.message.blocks) { return v }
        return nil
    }

    /// The `view.filter` to send for each view that changed under its picks since they
    /// were last asked for, or that hasn't been asked since the app connected.
    func weftSettle() -> [JSON] {
        guard synced, !weft.kept.isEmpty else { return [] }
        var out: [JSON] = []
        for (key, kept) in weft.kept {
            // An app open on its own has no message: its key starts with the space.
            let parts = key.split(separator: " ", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
            guard parts.count == 2, let own = ownView(parts[0], parts[1]) else { continue }
            if kept.asked?.rev == own.rev { continue }
            if let f = askFilter(parts[0], parts[1]) { out.append(f) }
        }
        return out
    }

    /// What view `v` in `message` draws: its own, or the instance's tree for what the
    /// person picked in it, with the picks, and when that tree stops showing when it's
    /// the view's older self's.
    func weftShown(_ message: String, _ v: WeftView) -> (view: WeftView, picked: WeftPicked?, until: Date?) {
        guard let kept = weft.kept[WeftState.key(message, v.id)] else { return (v, nil, nil) }
        let (tree, until) = kept.shown(rev: v.rev, now: .now)
        return (tree.flatMap { v.with(tree: $0) } ?? v, kept.picked, until)
    }

    /// Asks the instance for a PNG of a view in `scheme`, from its menu, for `out`
    /// (protocol.md, "Views", `view.export`).
    func exportView(message: String, view: String, scheme: String, _ out: ViewOut) -> JSON {
        let ask = id("app.view_export")
        viewOuts[ask] = out
        return ["t": "cmd", "id": JSON(ask), "name": "view.export", "args": [
            "message": JSON(message), "view": JSON(view), "format": "png", "scheme": JSON(scheme),
        ]]
    }

    /// The answer to a command about views, if it's one: the tree for a view's picks (a
    /// refusal, as for a view with logic, shows nothing new and says nothing), or why an
    /// action didn't go.
    func weftResult(_ f: JSON) -> Bool {
        let id = f["id"].text
        if id.hasPrefix("app.view_watch") { return true }
        if id.hasPrefix("app.view_export") {
            viewExported(id, f)
            return true
        }
        if id.hasPrefix("app.view_action") {
            // `dropped` past 30 events a second, a view whose logic stopped, which says
            // so under it, and a form whose fields aren't right, which says so under
            // them, are quiet.
            let code = f["error"]["code"].text
            if !f["error"].isNull && code != "stopped" && code != "invalid" {
                notice = f["error"]["message"].string ?? code
            }
            // A reply in the app open on its own went to the chat it was saved in, which
            // opens under the sheet.
            if let c = f["value"]["conversation"].string, let conv = conversations.first(where: { $0.id == c }) {
                if conv.room != nil { room = c } else { openAgent = conv.agent }
            }
            return true
        }
        guard id.hasPrefix("app.view_filter") else { return false }
        guard let ask = weft.asks.removeValue(forKey: id) else { return true }
        guard f["error"].isNull, case .object = f["value"]["tree"], var kept = weft.kept[ask.key] else { return true }
        // An answer to an older ask, come after a newer one's, is left.
        if let a = kept.answer, a.seq > ask.seq { return true }
        kept.answer = (f["value"]["tree"], ask.rev, ask.seq)
        weft.kept[ask.key] = kept
        return true
    }

    // MARK: On screen

    /// A view with logic came on screen or went: kept, and the change counted, so a look
    /// after `WeftPace.settle` knows whether it held.
    func weftOnScreen(_ message: String, _ view: String, _ on: Bool) -> Int {
        let key = WeftState.key(message, view)
        let changed = on ? weft.screen.insert(key).inserted : weft.screen.remove(key) != nil
        if changed { weft.screenChanges += 1 }
        return weft.screenChanges
    }

    /// `view.watch`, when which views are on screen isn't what the instance was told
    /// last. Only while connected; it's told again after each reconnect.
    func watchFrame() -> JSON? {
        guard synced else { return nil }
        if let told = weft.told, told == weft.screen { return nil }
        if weft.told == nil && weft.screen.isEmpty { return nil }
        weft.told = weft.screen
        let views: [JSON] = weft.screen.sorted().map { key in
            let parts = key.split(separator: " ", maxSplits: 1).map(String.init)
            return ["message": JSON(parts.first ?? ""), "view": JSON(parts.count > 1 ? parts[1] : "")]
        }
        return ["t": "cmd", "id": JSON(id("app.view_watch")), "name": "view.watch", "args": ["views": .array(views)]]
    }

    /// The connection went: what was on its way is lost, and the instance knows nothing of
    /// what's on screen or picked here until it's told again.
    func weftLost() {
        weft.told = nil
        weft.asks = [:]
        for key in weft.kept.keys { weft.kept[key]?.asked = nil }
        apps.told = false
    }

    /// Caught up: the instance is told what's on screen, asked again for each view's
    /// picks, and the app open on its own is opened again.
    func weftSynced() -> [JSON] {
        (watchFrame().map { [$0] } ?? []) + weftSettle() + (reopenApp().map { [$0] } ?? [])
    }

    /// The pictures views in `blocks` show, to fetch whole.
    func weftPictures(_ blocks: [Block]) -> Set<String> {
        Set(blocks.compactMap(\.view).flatMap(\.pictures))
    }

    /// The names of the files views' sounds and videos play, by SHA-256.
    func weftMediaNames(_ views: [WeftView]) -> [String: String] {
        views.reduce(into: [:]) { out, v in out.merge(v.mediaNames) { a, _ in a } }
    }

    // MARK: Files

    /// Files the person picked into view `view` of `message`, or the app open on its own,
    /// `app`, for what `spec` says takes them: each goes up as the composer's do, and once
    /// they're all up, they're in `weft.given`. The frames that send them.
    func viewUpload(message: String, view: String, app: String = "", spec: JSON, paths: [String]) -> [JSON] {
        guard !paths.isEmpty else { return [] }
        let batch = id("app.view.up")
        weft.uploads[batch] = WeftUpload(message: message, view: view, app: app, spec: spec, paths: paths, got: Array(repeating: nil, count: paths.count))
        return paths.enumerated().map { i, p in ["t": "file.upload", "id": JSON("\(batch):\(i)"), "path": JSON(p)] }
    }

    /// One of a view's files, up, if it's one: once all of its batch are, the view has
    /// them. One that didn't go up says so, and the rest still go.
    func viewFileCame(_ f: JSON) -> Bool {
        let id = f["id"].text
        guard let colon = id.lastIndex(of: ":") else { return false }
        let batch = String(id[..<colon])
        guard var u = weft.uploads[batch] else { return false }
        let at = Int(id[id.index(after: colon)...]) ?? -1
        let error = f["error"].isNull ? nil : f["error"]["message"].text
        if error == nil, case .object = f["file"], at >= 0, at < u.got.count {
            u.got[at] = f["file"]
        } else {
            u.failed += 1
        }
        guard u.got.compactMap({ $0 }).count + u.failed >= u.paths.count else {
            weft.uploads[batch] = u
            return true
        }
        weft.uploads[batch] = nil
        if u.failed > 0 {
            notice = u.failed == u.paths.count ? error ?? "The files didn't go up." : "\(u.failed) of the files didn't go up."
        }
        if u.got.contains(where: { $0 != nil }) { weft.given.append(u) }
        return true
    }

    /// What a view's files that are up are sent as (docs/weft-spec.md, "Files"), as what
    /// takes them says: its logic's handler hears them (`view.event`), a field the view
    /// keeps keeps them (`view.keep`), a box without a script sends its action with them,
    /// to the agent (`view.action`) or as the person's answer (`send`). A form's field
    /// holds them until the form is sent: nothing yet.
    func viewGiven(_ u: WeftUpload) -> JSON? {
        guard let to = WFilesTo(u.spec["to"]) else { return nil }
        let files = JSON.array(u.files)
        let node = u.spec["node"]
        var args: [String: JSON] = u.app.isEmpty ? ["message": JSON(u.message), "view": JSON(u.view)] : ["app": JSON(u.app)]
        let name: String
        switch to {
        case .handler(let h):
            name = "view.event"
            args["node"] = node
            args["handler"] = JSON(h)
            args["value"] = files
        case .keep(let k):
            name = "view.keep"
            args["name"] = JSON(k)
            args["value"] = files
        case .form:
            return nil
        case .action(let a, let value) where a == "agent":
            name = "view.action"
            args["action"] = JSON(a)
            args["value"] = value
            args["node"] = node
            args["files"] = files
        case .action(let a, let value) where a == "reply" && u.app.isEmpty:
            // Its words, or the files' names.
            let words = value.string?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            let said = words.isEmpty ? u.files.map { $0["name"].text }.joined(separator: ", ") : words
            return choose(said, about: ["message": JSON(u.message), "view": JSON(u.view), "node": node, "files": files])
        case .action:
            return nil
        }
        return ["t": "cmd", "id": JSON(id("app.view_action")), "name": JSON(name), "args": .object(args)]
    }
}

/// Files a person picked into a view, going up as the composer's do (`file.upload`):
/// where the view is (a message's, or the app open on its own), what takes them (a
/// `files` act's spec: the view state's `key`, the `node`, and where they go, `to`),
/// each file's path here, and each once it's up, as the core gives it.
struct WeftUpload: Equatable, Sendable {
    var message: String
    var view: String
    var app: String
    var spec: JSON
    var paths: [String]
    var got: [JSON?]
    var failed = 0

    /// The files that went up, as a view gets them: `{file, name, mime, size, w, h}`.
    var files: [JSON] {
        got.compactMap { $0 }.map { f in
            var g: [String: JSON] = ["file": JSON(f["file"].text), "name": JSON(f["name"].text), "mime": JSON(f["mime"].text), "size": JSON(f["size"].int ?? 0)]
            if let w = f["width"].int, let h = f["height"].int {
                g["w"] = JSON(w)
                g["h"] = JSON(h)
            }
            return .object(g)
        }
    }

    /// Each picture that went up, by its SHA-256, and its file here, which the field
    /// draws small.
    var local: [String: String] {
        var out: [String: String] = [:]
        for (f, path) in zip(got, paths) {
            guard let f, f["mime"].text.hasPrefix("image/") else { continue }
            out[f["file"].text] = path
        }
        return out
    }
}

extension Session {
    /// A press in a view: what the app does itself (a link opened, words copied), or what
    /// goes to the instance.
    func viewAct(message: String, view: String, _ a: WAct) {
        if ownAct(a) { return }
        if a.action == "files" {
            viewFiles(message: message, view: view, app: "", a)
            return
        }
        // The screen's theme, for an export the press asks for.
        let dark = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first?.traitCollection.userInterfaceStyle == .dark
        send(model.viewAct(message: message, view: view, a, scheme: dark ? "dark" : "light"))
    }

    /// A press the app does itself, in a view in a reply or an app open on its own: a link
    /// opened, or words copied.
    func ownAct(_ a: WAct) -> Bool {
        switch a.action {
        case "open":
            let words = plain(a.value)
            if words.hasPrefix("https://") || words.hasPrefix("http://"), let url = URL(string: words) {
                UIApplication.shared.open(url)
            }
            return true
        case "copy":
            UIPasteboard.general.string = plain(a.value)
            return true
        case "notice":
            // Why files picked in it didn't go.
            model.notice = plain(a.value)
            return true
        default:
            return false
        }
    }

    /// Files picked into a view, or the app open on its own, `app` (docs/weft-spec.md,
    /// "Files"): each goes up as the composer's attachments do.
    func viewFiles(message: String, view: String, app: String, _ a: WAct) {
        let paths = a.value["paths"].array.compactMap(\.string)
        for f in model.viewUpload(message: message, view: view, app: app, spec: a.value, paths: paths) { send(f) }
    }

    /// A view's files that are all up: its field shows them, and they're sent on as what
    /// takes them says (`Model.viewGiven`).
    func viewsGiven() {
        let given = model.weft.given
        guard !given.isEmpty else { return }
        model.weft.given = []
        for u in given {
            WeftUi.give(u.spec["key"].text, node: u.spec["node"].text, files: u.files, local: u.local)
            send(model.viewGiven(u))
        }
    }

    /// One of a view's own items in its menu (`ViewItem`): a picture of it, in the
    /// screen's theme, made by the instance, onto the clipboard or offered to Files; its
    /// sounds muted here or not; or for a live view, what its own items send. Save as
    /// app… asks for a name first, in the view's alert, which `saveApp` sends.
    func viewItem(_ item: ViewItem, message: String, view: String, dark: Bool) {
        let scheme = dark ? "dark" : "light"
        switch item {
        case .copyPicture:
            send(model.exportView(message: message, view: view, scheme: scheme, .copy))
        case .savePicture:
            send(model.exportView(message: message, view: view, scheme: scheme, .save))
        case .saveApp:
            break
        case .mute, .unmute:
            WeftAudio.shared.mute([WeftAudio.key(message, view)], item == .mute)
        case .live(let live, let id):
            send(model.liveCommand(live, id))
        case .reminders:
            // A submenu of its own, whose rows stop them (`unremind`).
            break
        }
    }

    /// The view `view` in `message` kept as one of the person's apps by the name given in
    /// Save as app…'s alert: at once, its chip under it.
    func saveApp(message: String, view: String, name: String) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else { return }
        send(model.saveApp(message: message, view: view, name: name))
    }

    /// One of a view's reminders stopped from its menu's Reminders.
    func unremind(message: String, view: String, reminder: String) {
        send(model.unremind(message: message, view: view, reminder: reminder))
    }

    /// What a view's script copied from a press here (`view.copy`): words, or a picture
    /// once its file is fetched, on the clipboard.
    func copyOut() {
        for c in model.toCopy {
            switch c {
            case .text(let words):
                UIPasteboard.general.string = words
            case .picture(let path):
                if let png = FileManager.default.contents(atPath: path) {
                    UIPasteboard.general.setData(png, forPasteboardType: UTType.png.identifier)
                } else {
                    model.notice = "The picture couldn't be copied."
                }
            }
        }
        model.toCopy = []
    }

    /// Allow, or Not now, pressed on the tab under a view whose data from outside waits
    /// on the person's yes to read `host`.
    func viewAllow(message: String, view: String, host: String, allow: Bool) {
        send(model.viewAllow(message: message, view: view, host: host, allow: allow))
    }

    /// A view with logic or data from outside came on screen or went: once that's held
    /// `WeftPace.settle`, the instance hears which are on screen.
    func viewOnScreen(message: String, view: String, _ on: Bool) {
        let n = model.weftOnScreen(message, view, on)
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(WeftPace.settle))
            guard let self, self.model.weft.screenChanges == n else { return }
            self.send(self.model.watchFrame())
        }
    }
}
