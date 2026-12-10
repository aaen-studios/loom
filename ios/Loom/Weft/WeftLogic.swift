import Foundation
import Observation

// The app's side of what a person does in a view (docs/weft-spec.md, "Logic" and
// "Interaction without logic"), as desktop/src/weft/logic.rs and picks.rs have it: when a
// field's events go, whether a change from the instance shows in a field, the filters and
// sorts picked here, and which views are on screen. The script, the filtering and the
// sorting run on the instance; this only paces what goes to it and keeps what's the
// device's own.

enum WeftPace {
    /// A field's typing goes to its logic at most this often.
    static let every: TimeInterval = 0.05
    /// A search field's typing filters at most this often.
    static let search: TimeInterval = 0.15
    /// How long a value a field sent holds against older ones coming back.
    static let echo: TimeInterval = 1
    /// How long which views are on screen stays the same before the instance is told.
    static let settle: TimeInterval = 0.25
    /// How long a view's last filtered tree stays drawn after the view itself changed,
    /// while the tree for its new self is on its way.
    static let keep: TimeInterval = 0.3
}

/// What a press in a view asks the app to do: one of the view's actions with its value,
/// such as `reply` with the words to send; `event` for its logic; `filter` or `sort`,
/// kept here.
struct WAct: Equatable, Sendable {
    var action: String
    var value: JSON
    /// The node pressed, or the form sent, and a form's values by field name, for the
    /// view to keep as its answer (docs/agents-that-do-things.md, "An answer stays on its card").
    var node = ""
    var values: JSON = .null

    /// What a view's logic hears: its `handler` heard `value` from `node`.
    static func event(_ node: String, _ handler: String, _ value: JSON) -> WAct {
        WAct(action: "event", value: ["node": JSON(node), "handler": JSON(handler), "value": value])
    }

    /// A filter control's pick: the data `filter` (`name.field`) by `value`, null when
    /// it's cleared.
    static func filter(_ filter: String, _ value: JSON) -> WAct {
        WAct(action: "filter", value: ["filter": JSON(filter), "value": value])
    }

    /// A kept field of a view with `keep` set: its `name` is now `value`, which the
    /// instance keeps for every device.
    static func keep(_ name: String, _ value: JSON) -> WAct {
        WAct(action: "keep", value: ["name": JSON(name), "value": value])
    }

    /// A sortable column pressed: table `table` by `field`.
    static func sort(_ table: String, _ field: String) -> WAct {
        WAct(action: "sort", value: ["table": JSON(table), "field": JSON(field)])
    }
}

/// A field's typing, sent at most every `every`, the last value always.
struct WThrottle: Equatable {
    var every: TimeInterval = WeftPace.every
    var last: Date?
    var waiting: JSON?
    var armed = false

    enum Push: Equatable {
        /// Goes now.
        case send(JSON)
        /// Waits: `due` sends it after this long.
        case wait(TimeInterval)
        /// Waits for a `due` already coming.
        case held
    }

    mutating func push(_ v: JSON, _ now: Date) -> Push {
        let since = last.map { now.timeIntervalSince($0) }
        if !armed && (since == nil || since! >= every) {
            last = now
            return .send(v)
        }
        waiting = v
        if armed { return .held }
        armed = true
        return .wait(every - min(since ?? 0, every))
    }

    /// The value that waited, once its time came.
    mutating func due(_ now: Date) -> JSON? {
        armed = false
        guard let v = waiting else { return nil }
        waiting = nil
        last = now
        return v
    }
}

/// What a field does with the value its tree has now.
enum WFollow: Equatable {
    /// The tree says what it said.
    case same
    /// The tree changed it: the field shows it.
    case take
    /// Not now: the person is in the field, or it's an older value than the one the
    /// field just sent.
    case hold

    /// Whether a field takes `tree`, its value in the tree now, given what the tree said
    /// last (`seen`), whether the person is in it, and what it sent last and when.
    static func of(seen: String?, tree: String, focused: Bool, sent: (String, Date)?, now: Date) -> WFollow {
        guard let seen else { return .take }
        if seen == tree { return .same }
        if focused { return .hold }
        if let (v, at) = sent, v != tree, now.timeIntervalSince(at) < WeftPace.echo { return .hold }
        return .take
    }
}

/// What the person picked in a view's filters and sorts, kept on this device only.
struct WeftPicked: Equatable, Sendable {
    /// Each filter set now, by `name.field`.
    var filters: [String: JSON] = [:]
    /// Each sorted table, by its node's id: `field`, or `-field` reversed.
    var sorts: [String: String] = [:]

    var isEmpty: Bool { filters.isEmpty && sorts.isEmpty }

    /// What a filter control shows: its pick, as words, when it has one.
    func filter(_ key: String) -> String? { filters[key].map(plain) }

    func sort(_ table: String) -> String? { sorts[table] }

    /// A pick from the view (`filter` with `{filter, value}`, `sort` with `{table,
    /// field}`), kept. Says whether it changed anything.
    mutating func pick(_ action: String, _ value: JSON) -> Bool {
        switch action {
        case "filter":
            let key = value["filter"].text
            if key.isEmpty { return false }
            let v = value["value"]
            if v.isNull || v.string == "" { return filters.removeValue(forKey: key) != nil }
            if filters[key] == v { return false }
            filters[key] = v
            return true
        case "sort":
            let (table, field) = (value["table"].text, value["field"].text)
            if table.isEmpty || field.isEmpty { return false }
            sorts[table] = WeftPicked.nextSort(sorts[table], field)
            return true
        default:
            return false
        }
    }

    /// `view.filter`'s arguments for the view `view` in `message`, or, with no message,
    /// for the app `view` open on its own.
    func args(_ message: String, _ view: String) -> JSON {
        let picks: [String: JSON] = ["filters": .object(filters), "sort": .object(sorts.mapValues(JSON.string))]
        if message.isEmpty { return .object(picks.merging(["app": JSON(view)]) { a, _ in a }) }
        return .object(picks.merging(["message": JSON(message), "view": JSON(view)]) { a, _ in a })
    }

    /// A sortable column pressed: sorted by it, then reversed, then not sorted. A table
    /// sorted by another column starts again at this one.
    static func nextSort(_ now: String?, _ field: String) -> String? {
        if now == field { return "-\(field)" }
        if now == "-\(field)" { return nil }
        return field
    }
}

/// A view's picks, and what's been asked for them, as desktop/src/model/weft_picks.rs's
/// `Kept`.
struct WeftKept: Equatable, Sendable {
    var picked = WeftPicked()
    /// The newest tree the instance gave, the rev of the view it's for, and which ask it
    /// answered.
    var answer: (tree: JSON, rev: Int, seq: Int)?
    /// The rev the last ask was for, and when it went.
    var asked: (rev: Int, at: Date)?

    static func == (a: WeftKept, b: WeftKept) -> Bool {
        a.picked == b.picked && a.answer?.tree == b.answer?.tree && a.answer?.rev == b.answer?.rev && a.answer?.seq == b.answer?.seq
            && a.asked?.rev == b.asked?.rev && a.asked?.at == b.asked?.at
    }

    /// The tree a view at `rev` draws for its picks: the answer while it's for this rev,
    /// or for a while after the view changed, until the new answer comes, so it doesn't
    /// flicker. With the time the answer stops showing, when it's an older one's.
    func shown(rev: Int, now: Date) -> (tree: JSON?, until: Date?) {
        guard let a = answer else { return (nil, nil) }
        if a.rev == rev { return (a.tree, nil) }
        if let asked, now.timeIntervalSince(asked.at) < WeftPace.keep {
            return (a.tree, asked.at.addingTimeInterval(WeftPace.keep))
        }
        return (nil, nil)
    }
}

/// What the views in the chat keep for the model: each view's picks, the asks on their
/// way, the views with logic on screen and what the instance was told of them, and each
/// view as its last `view.changed` left it, which a message read again from the cache
/// keeps until the cache has caught up.
struct WeftState: Sendable {
    /// Picks by view, as "message view".
    var kept: [String: WeftKept] = [:]
    /// Each `view.filter` on its way, by its command's id: its view's key, its ask, and
    /// the rev of the view it asked for.
    var asks: [String: (key: String, seq: Int, rev: Int)] = [:]
    var seq = 0
    /// The views with logic on screen now, as "message view".
    var screen: Set<String> = []
    /// What the instance was told last, or nil when it's been told nothing since it
    /// connected.
    var told: Set<String>?
    /// How many times `screen` has changed, so a look after `settle` knows it held.
    var screenChanges = 0
    /// The view as its newest change left it, by "message view".
    var changed: [String: WeftView] = [:]
    /// Files going up for a view (docs/weft-spec.md, "Files"), by their batch, and those
    /// whose files are all up, for the session to give the view and send on.
    var uploads: [String: WeftUpload] = [:]
    var given: [WeftUpload] = []
    /// What the instance said was wrong with a form sent from here, by "message view",
    /// or "app ID" for an app open on its own.
    var invalid: [String: WeftInvalid] = [:]
    var refusals = 0

    static func key(_ message: String, _ view: String) -> String { "\(message) \(view)" }
}

/// A view's state on screen: which tab shows, what's open, what's picked and typed, which
/// press is asking first, which tip shows, and how its fields' typing is paced. Kept by
/// the view while it's on screen, as the desktop's `Ui`.
@MainActor
@Observable
final class WeftUi {
    /// Which tab each set of tabs shows.
    var picked: [String: Int] = [:]
    /// Whether each details is open.
    var open: [String: Bool] = [:]
    /// What the person set each field to.
    var values: [String: JSON] = [:]
    /// Each picture picked into a file field here, by its SHA-256, and its file here,
    /// drawn small in it until the view's own pictures have it.
    var local: [String: String] = [:]
    /// Its own id, which the files picked in it come back to once they're up.
    @ObservationIgnored let id = UUID().uuidString
    /// A press that asks first: the node pressed and the words it asks, drawn in place of
    /// its row until it's answered.
    var asking: (id: String, words: String)?
    /// Which of each chart's tips shows, by the chart's node.
    var tips: [String: Int] = [:]
    /// A pinch across a chart being made, by the chart's node: the band it holds, as
    /// fractions across its plot.
    var band: (id: String, from: Double, to: Double)?
    /// Each drawing's and picture's zoom, by node (WeftZoom.swift).
    var zooms: [String: WZoom] = [:]
    /// Which node's words show over it, after a long press.
    var tip: String?
    /// What's wrong with each field the instance refused a form for (`view.invalid`), by
    /// its node, until it changes; and which refusal that was, so it's taken once.
    var errors: [String: String] = [:]
    @ObservationIgnored var refused = 0
    /// The table cell's field open for typing, by its node.
    var cell: String?
    /// The sheets open by their names, and those from logic the person closed while
    /// their `open` stays true (docs/weft-spec.md, "Menus and sheets").
    var sheets: Set<String> = []
    var shutSheets: Set<String> = []
    /// A menu item asking first: the node its menu is on, and the item.
    var confirming: (node: String, entry: WEntry)?
    /// What's lifted now and how far the finger moved it (WeftDrag.swift); a let-go's new
    /// order of a sortable box's children and a node dropped on a box, each with the turn
    /// of the tree and when, until a tree comes.
    var lift: WLift?
    var liftMove: CGSize = .zero
    var held: (box: String, order: [String], turn: Int, at: Date)?
    var faded: (id: String, turn: Int, at: Date)?
    /// Where each node that can be lifted, and each box that takes what's dragged, is in
    /// the view; and what each such box takes, by its id.
    @ObservationIgnored var spots: [String: CGRect] = [:]
    @ObservationIgnored var drops: [String: WTakes] = [:]

    /// What each field's tree said last, as words, so a change from the instance shows.
    @ObservationIgnored var seen: [String: String] = [:]
    /// What each field sent last, and when, so an older value coming back doesn't undo it.
    @ObservationIgnored var sent: [String: (String, Date)] = [:]
    @ObservationIgnored var throttles: [String: WThrottle] = [:]
    /// When each node with an entrance first showed, and when each animation started.
    @ObservationIgnored var entered: [String: Date] = [:]
    @ObservationIgnored var started: [String: Date] = [:]
    /// Each drawing group's transform with a transition: where it's going, where it eased
    /// from, and since when.
    @ObservationIgnored var eased: [String: (WTf, WTf, Date?)] = [:]
    /// The drawings whose groups have clocks here, by node.
    @ObservationIgnored var clocked: Set<String> = []
    /// Where what's pressed goes, as the view drawn last says.
    @ObservationIgnored var act: (WAct) -> Void = { _ in }
    /// The pointer's moves and hovers, paced by handler and finger, with the node each
    /// came from.
    @ObservationIgnored var pacers: [String: (node: String, handler: String, t: WThrottle)] = [:]
    /// The presses held now on the view's nodes with pointer handlers: its hovers stay
    /// quiet while one is, as the desktop's and the web's do.
    @ObservationIgnored var pressing = 0
    /// The node with key handlers the keys go to, once it was touched, and how deep in
    /// the tree it is, so a touch goes to the deepest.
    @ObservationIgnored var keyTo: (id: String, depth: Int, at: Date)?
    /// Asks for the keyboard's keys, for a node with key handlers touched.
    @ObservationIgnored var wantKeys: () -> Void = {}
    /// Each particles node's particles, by its id.
    @ObservationIgnored var fx: [String: WParticles] = [:]
    /// Goes on when a press bursts particles or they stop, so they're drawn again.
    var fxTurn = 0
    /// What moves its nodes when its tree changes (WeftTween.swift): each node's change
    /// easing, each width and height easing, where each node with `layout` was, where
    /// each that leaves with an exit was drawn last, what's leaving, the tree drawn last
    /// and how many times it has changed, and how long each node that came with that
    /// change waits after its siblings that came with it, in ms (`stagger`).
    @ObservationIgnored var tweens: [String: WTween] = [:]
    @ObservationIgnored var sizings: [String: WResize] = [:]
    @ObservationIgnored var flips: [String: WFlip] = [:]
    @ObservationIgnored var exits: [String: WWas] = [:]
    @ObservationIgnored var leaving: [WGhost] = []
    @ObservationIgnored var last: (rev: Int, tree: WNode)?
    @ObservationIgnored var turn = 0
    @ObservationIgnored var ranks: [String: Double] = [:]
    /// Goes on when something that moved stops, so it's drawn again and stops being drawn
    /// each frame.
    var settled = 0

    func firstSeen(_ key: String, entrance: Bool) -> Date {
        if entrance {
            if let t = entered[key] { return t }
            entered[key] = .now
            return entered[key]!
        }
        if let t = started[key] { return t }
        started[key] = .now
        return started[key]!
    }

    /// Forgets the clocks of drawing `node`'s groups (`{node}#{group}`, and
    /// `{node}#{group}/{animation}`) but those in `seen`, so one that went and comes back
    /// starts again.
    func forgetGroups(_ node: String, keeping seen: Set<String>) {
        let at = "\(node)#"
        let gone = { (k: String) -> Bool in k.hasPrefix(at) && !seen.contains(k) }
        for k in Array(started.keys) where gone(k) { started[k] = nil }
        for k in Array(entered.keys) where gone(k) { entered[k] = nil }
        for k in Array(eased.keys) where gone(k) { eased[k] = nil }
        if seen.isEmpty { clocked.remove(node) } else { clocked.insert(node) }
    }

    /// A field's value as the person set it, or as its tree says.
    func value(_ id: String, _ tree: JSON) -> JSON { values[id] ?? tree }

    /// Whether field `id` takes `tree`, its value in the tree now: when it does, what the
    /// person set goes.
    @discardableResult
    func follow(_ id: String, _ tree: String, focused: Bool) -> WFollow {
        let f = WFollow.of(seen: seen[id], tree: tree, focused: focused, sent: sent[id], now: .now)
        if f == .take {
            if sent[id]?.0 == tree { sent[id] = nil }
            if values[id] != nil { values[id] = nil }
            seen[id] = tree
        }
        return f
    }

    /// A field's new value, heard: kept, and sent to its logic's `handler`, or to the
    /// instance to keep as `keep`, at most every 50 ms, or as its filter's pick at most
    /// every 150 ms, the last always.
    func typed(_ id: String, text: String, kind: String, handler: String?, filter: String?, keep: String? = nil) {
        values[id] = .string(text)
        cleared(id)
        Self.keepUnsent(self)
        let every: TimeInterval
        let send: (JSON) -> Void
        let value: JSON
        if let handler {
            every = WeftPace.every
            guard let v = typedValue(kind, text) else { return }
            value = v
            send = { [weak self] v in self?.act(.event(id, handler, v)) }
        } else if let keep {
            every = WeftPace.every
            guard let v = typedValue(kind, text) else { return }
            value = v
            send = { [weak self] v in self?.act(.keep(keep, v)) }
        } else if let filter {
            every = WeftPace.search
            value = .string(text)
            send = { [weak self] v in self?.act(.filter(filter, v)) }
        } else {
            return
        }
        sent[id] = (text, .now)
        var t = throttles[id] ?? WThrottle(every: every)
        let push = t.push(value, .now)
        throttles[id] = t
        switch push {
        case .send(let v): send(v)
        case .wait(let after):
            Task { [weak self] in
                try? await Task.sleep(for: .seconds(after))
                guard let self, var t = self.throttles[id] else { return }
                let v = t.due(.now)
                self.throttles[id] = t
                if let v { send(v) }
            }
        case .held: break
        }
    }

    /// A move or a hover for `handler`: sent at most once a frame for each finger, the
    /// newest kept.
    func soon(_ node: String, _ handler: String, _ value: JSON) {
        let key = "\(handler) \(value["id"].int ?? 1)"
        var p = pacers[key] ?? (node, handler, WThrottle(every: WeftInput.frame))
        p.node = node
        let push = p.t.push(value, .now)
        pacers[key] = p
        switch push {
        case .send(let v): act(.event(node, handler, v))
        case .wait(let after):
            Task { [weak self] in
                try? await Task.sleep(for: .seconds(after))
                guard let self, var p = self.pacers[key] else { return }
                let v = p.t.due(.now)
                self.pacers[key] = p
                if let v { self.act(.event(p.node, p.handler, v)) }
            }
        case .held: break
        }
    }

    /// A press on a node with pointer handlers held (`down`) or let go.
    func press(_ down: Bool) {
        pressing = max(0, pressing + (down ? 1 : -1))
    }

    /// The pointer over a node with a hover handler, or leaving it (`value` nil), unless a
    /// press on the view is held, as an iPad's trackpad drag that leaves the node is.
    func hover(_ node: String, _ handler: String, _ value: JSON?) {
        if pressing > 0 { return }
        if let value { soon(node, handler, value) } else { now(node, handler, .null) }
    }

    /// What goes at once, a press, a letting go or a key, after the moves before it.
    func now(_ node: String, _ handler: String, _ value: JSON) {
        for (k, var p) in pacers where p.t.waiting != nil {
            let v = p.t.due(.now)
            pacers[k] = p
            if let v { act(.event(p.node, p.handler, v)) }
        }
        act(.event(node, handler, value))
    }

    /// A touch in node `id`, `depth` deep, which has key handlers: the keys go to it,
    /// or to a deeper one touched at the same time.
    func keysTo(_ id: String, depth: Int) {
        if let k = keyTo, k.depth > depth, Date.now.timeIntervalSince(k.at) < 0.2 { return }
        keyTo = (id, depth, .now)
        wantKeys()
    }

    /// The particles node `id`'s particles, kept while the view is on screen.
    func particles(_ id: String) -> WParticles {
        if let s = fx[id] { return s }
        let s = WParticles(id)
        fx[id] = s
        return s
    }

    /// How many particles are alive in the view's other particles nodes.
    func alive(except id: String) -> Int {
        fx.reduce(0) { $0 + ($1.key == id ? 0 : $1.value.parts.count) }
    }

    /// A press's burst: the particles node `id` throws its burst now.
    func burst(_ id: String) {
        particles(id).due = true
        fxTurn += 1
    }

    /// A pick that goes at once (a select's option, a switch): kept, and its logic hears
    /// `raw`, the option's own value, a number where it's one, or the instance keeps it.
    func picked(_ id: String, value: JSON, raw: JSON, handler: String?, filter: String?, keep: String? = nil) {
        values[id] = value
        cleared(id)
        Self.keepUnsent(self)
        if let handler {
            sent[id] = (plain(value), .now)
            act(.event(id, handler, raw))
        } else if let keep {
            sent[id] = (plain(value), .now)
            act(.keep(keep, raw))
        }
        if let filter { act(.filter(filter, raw)) }
    }

    /// A field changed: what was wrong with it goes.
    func cleared(_ id: String) {
        if errors[id] != nil { errors[id] = nil }
    }

    /// A refusal the instance sent (`view.invalid`), taken once: its fields' words. A
    /// view drawn afresh, as the chat scrolls back to it, doesn't take one again.
    func refusal(_ r: WeftInvalid?) {
        guard let r, r.seq != refused, !Self.taken.contains(r.seq) else { return }
        refused = r.seq
        Self.taken.insert(r.seq)
        errors = r.errors
    }

    /// The refusals a view has taken, while the app runs.
    static var taken: Set<Int> = []

    /// What `unsent` knows it by: its loom, message and view, or "" where it isn't kept.
    @ObservationIgnored var own = ""

    /// The most views whose unsent input `unsent` keeps.
    static let unsentMost = 32

    /// The state of each view the person typed, picked or put files in and hasn't sent, by
    /// `own`, oldest first. It's kept while the app runs, as the desktop keeps it, so
    /// leaving the chat or scrolling far from the view doesn't empty it (GH #725).
    private static var unsent: [(own: String, ui: WeftUi)] = []

    /// The state of the view `own`: the one kept since the person left it with something
    /// unsent, or a new one.
    static func state(_ own: String) -> WeftUi {
        if !own.isEmpty, let kept = unsent.first(where: { $0.own == own }) { return kept.ui }
        let ui = WeftUi()
        ui.own = own
        return ui
    }

    /// Keeps `ui`, newest last, since the person put something in it that isn't sent; the
    /// oldest kept goes past `unsentMost`.
    static func keepUnsent(_ ui: WeftUi) {
        guard !ui.own.isEmpty else { return }
        unsent.removeAll { $0.own == ui.own }
        unsent.append((ui.own, ui))
        if unsent.count > unsentMost { unsent.removeFirst(unsent.count - unsentMost) }
    }

    /// Lets go of `ui` once its form is sent: it's kept only while it's drawn.
    static func letGoUnsent(_ ui: WeftUi) {
        unsent.removeAll { $0.own == ui.own }
    }
}

/// What the instance said was wrong with a form sent from here (`view.invalid`): each
/// field's words by its node, and which refusal it was.
struct WeftInvalid: Equatable, Sendable {
    var seq: Int
    var errors: [String: String]

    init(seq: Int, _ f: JSON) {
        self.seq = seq
        var out: [String: String] = [:]
        if case .object(let o) = f["errors"] {
            for (k, v) in o { if let s = v.string { out[k] = s } }
        }
        errors = out
    }
}
