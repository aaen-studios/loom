import Foundation

// Weft's tree, as the instance sends it for a view (docs/weft-ir.md), read once when the
// message comes, and drawn by `WeftDraw.swift` (docs/weft.md, "Weft"). Nothing here decides
// anything: the instance built, checked and resolved the view, and this only holds it in
// types the renderer reads fast, as desktop/src/weft/mod.rs does for the desktop.

enum Weft {
    /// The newest Weft version this app draws, which `hello` says (the core's `weft`).
    static let version = 2
    /// The most nodes, depth, ops in a drawing, series and points in a chart, and
    /// pictures an app draws (docs/weft-ir.md, "Limits").
    static let mostNodes = 5000
    static let mostDepth = 64
    static let mostOps = 20000
    static let mostSeries = 12
    static let mostPoints = 2000
    static let mostPictures = 30
}

/// A view, as its block in a message keeps it.
struct WeftView: Equatable, Sendable {
    var id: String
    var title: String
    var width: Width
    var tree: WNode
    /// The tree as it came, for a change sent as ops (`view.changed`'s `ops`).
    var raw: JSON
    /// Its own keyframes, by name, for `anim`.
    var keyframes: [String: [WKey]]
    /// How many times it has changed.
    var rev: Int
    /// Whether it has a script on the instance, which wants to know it's on screen.
    var logic: Bool
    /// Whether it shows data from outside loom, which the instance reads again only while
    /// it's on screen, so it wants to know that too.
    var outside: Bool
    /// What its data from outside waits on: the person's yes to reading a host.
    var asks: [WAsk]
    /// Why its script stopped, when it has: it shows its last tree with this under it.
    var stopped: String?
    /// The actions it declared.
    var actions: [String]
    /// The person's app it's open from (docs/weft-spec.md, "Apps"), whose one state it
    /// shows: `app.changed` changes it wherever it's open.
    var app: WeftAppMark?
    /// The theme it's drawn in whatever the app's (`scheme`): dark, light, or nil to
    /// follow the app.
    var dark: Bool?
    /// Its sounds and sequencers (docs/weft-ir.md, "Sound"), which `WeftAudio` plays.
    var sounds: [String: WSound] = [:]
    var seqs: [WSeq] = []
    /// Its live badge, for a live view (protocol.md, "Live views"): how it updates, until
    /// when, and how it stands. The model keeps the newest (`Model.liveBadge`).
    var live: LiveBadge?
    /// Its reminders, soonest first, which its menu lists (docs/weft-spec.md, "Reminders").
    var reminders: [WReminder] = []

    enum Width: Equatable, Sendable {
        case fill, fit
        case px(Double)
    }

    /// A chat reply adds a surface only to unstyled, interactive views, never to a
    /// chart with tooltips or a view that has its own frame at any breakpoint.
    var replyCard: Bool {
        guard width == .fill, dark == nil else { return false }
        func framed(_ style: WStyle) -> Bool {
            style.bg != nil || style.bw?.contains(where: { $0 > 0 }) == true ||
                style.ring != nil || style.shadow?.isEmpty == false
        }
        var root = tree
        while true {
            if framed(root.s) || root.v.contains(where: { framed($0.s) }) { return false }
            guard root.c.count == 1 else { break }
            root = root.c[0]
        }
        func controls(_ node: WNode) -> Bool {
            if node.press != nil || node.drop != nil || node.sort != nil { return true }
            switch node.kind {
            case .input, .select, .toggle, .tabs, .box(_, _, .some): return true
            case .chart(let chart): return chart.pick != nil || chart.brush != nil
            case .table(_, let rows, _, _, let edit):
                return edit != nil || rows.contains { row in row.cells.contains { $0.c.contains(where: controls) } }
            default: return node.c.contains(where: controls)
            }
        }
        return live != nil || controls(tree)
    }

    /// The view a block's `view` holds, or none when it isn't one an app can draw.
    init?(_ v: JSON) {
        guard case .object = v["tree"], let tree = WNode.read(v["tree"]) else { return nil }
        id = v["id"].text
        title = v["title"].text
        switch v["width"] {
        case .string("fit"): width = .fit
        case .number(let n): width = .px(n)
        default: width = .fill
        }
        self.tree = tree
        raw = v["tree"]
        keyframes = WKey.all(v["keyframes"])
        rev = v["rev"].int ?? 0
        logic = v["logic"].bool == true
        outside = v["outside"].bool == true
        asks = WAsk.all(v["asks"])
        stopped = Self.stopped(v)
        actions = v["actions"].array.map(\.text)
        app = WeftAppMark(v["app"])
        switch v["scheme"].string {
        case "dark": dark = true
        case "light": dark = false
        default: dark = nil
        }
        sounds = WSound.all(v["sounds"])
        seqs = WSeq.all(v["seqs"])
        live = LiveBadge(v["live"])
        reminders = WReminder.all(v["reminders"])
    }

    private static func stopped(_ v: JSON) -> String? {
        guard let s = v["stopped"].string, !s.trimmingCharacters(in: .whitespaces).isEmpty else { return nil }
        return s
    }

    /// The view after `view.changed` or `view.frame` (protocol.md, "Views"), or
    /// `app.changed` for the app it's open from: its new tree where one came, whole or as
    /// ops to the tree at `base`, at its new `rev`, or the whole of it as `app.changed`'s
    /// `view` has it, keeping its own id. None for a change older than what it shows, ops
    /// to a tree it doesn't have, or a tree that can't be drawn. Its `state` and `data`
    /// are the instance's: the tree has them.
    func changed(_ f: JSON) -> WeftView? {
        let rev = f["rev"].int ?? self.rev
        if rev < self.rev { return nil }
        // view.changed's `view` is the view's id; app.changed's, when it has one, all of it.
        if case .object = f["view"] {
            guard var whole = WeftView(f["view"]) else { return nil }
            whole.id = id
            return whole
        }
        var out = self
        out.rev = rev
        if case .object = f["tree"] {
            guard let t = WNode.read(f["tree"]) else { return nil }
            out.tree = t
            out.raw = f["tree"]
        } else if case .array(let ops) = f["ops"] {
            if let base = f["base"].int, base != self.rev { return nil }
            let raw = WNode.apply(ops, to: self.raw)
            guard let t = WNode.read(raw) else { return nil }
            out.tree = t
            out.raw = raw
        }
        if case .object = f["keyframes"] { out.keyframes = WKey.all(f["keyframes"]) }
        if !f["stopped"].isNull { out.stopped = Self.stopped(f) }
        // Each change of a view with data from outside says what it waits on.
        if !f["asks"].isNull { out.asks = WAsk.all(f["asks"]) }
        // Its sounds and sequencers as its logic draws them now, where they came.
        if !f["sounds"].isNull || !f["seqs"].isNull {
            out.sounds = WSound.all(f["sounds"])
            out.seqs = WSeq.all(f["seqs"])
        }
        if case .object = f["live"] { out.live = LiveBadge(f["live"]) }
        // A change of its reminders says all of them.
        if !f["reminders"].isNull { out.reminders = WReminder.all(f["reminders"]) }
        return out
    }

    /// This view with the tree the instance gave for the person's filters and sorts
    /// (`view.filter`), or none when it can't be drawn.
    func with(tree: JSON) -> WeftView? {
        guard let t = WNode.read(tree) else { return nil }
        var out = self
        out.tree = t
        out.raw = tree
        return out
    }

    /// The files its pictures show, by SHA-256.
    var pictures: [String] {
        var out: [String] = []
        tree.walk { n in
            if case .img(let i) = n.kind, !i.file.isEmpty { out.append(i.file) }
            if case .draw(let d) = n.kind {
                for op in d.ops {
                    if case .image(let i) = op { out.append(i.file) }
                    if case .tiles(let t) = op { out.append(t.file) }
                }
            }
            // A file field's pictures, drawn small in it.
            if case .input(let i) = n.kind {
                for f in i.files where f["mime"].text.hasPrefix("image/") { out.append(f["file"].text) }
            }
            // A sound's or a video's file, and a video's poster.
            if case .media(let m) = n.kind {
                out += [m.file, m.poster].filter { !$0.isEmpty }
            }
        }
        for s in sounds.values { if case .file(let sha) = s.src { out.append(sha) } }
        return out
    }

    /// The names of the files its sounds and videos play, by SHA-256: the app keeps
    /// each by its name, so the player knows its kind.
    var mediaNames: [String: String] {
        var out: [String: String] = [:]
        tree.walk { n in
            if case .media(let m) = n.kind, !m.file.isEmpty, !m.name.isEmpty { out[m.file] = m.name }
        }
        return out
    }

    /// Whether it has a sound's or a video's player in it.
    var hasMedia: Bool {
        var any = false
        tree.walk { n in if case .media = n.kind { any = true } }
        return any
    }
}

/// A host a view's data from outside waits on the person's yes to read (protocol.md,
/// "Views"): its data's name, the host, and how often it's read, as the instance words
/// it ("every 5 min").
struct WAsk: Equatable, Sendable {
    var data: String
    var host: String
    var often: String

    static func all(_ v: JSON) -> [WAsk] {
        v.array.map { WAsk(data: $0["data"].text, host: $0["host"].text, often: $0["often"].text) }.filter { !$0.host.isEmpty }
    }
}

/// A live view's badge, as its view's `live` keeps it (protocol.md, "Live views"): its
/// routine's id for the commands, how it stands, how it updates and until when, in the
/// instance's words, and when it last updated, failed or ended. Times are Unix ms, 0 for
/// none.
struct LiveBadge: Equatable, Sendable {
    /// Its routine's id, which `live.*` take.
    var id: String
    /// `live`, `paused` or `ended`.
    var state: String
    /// `script`, `agent` or `events`.
    var kind: String
    var every: Int
    var until: Int
    var reply: Bool
    /// The updates it has made, and the agent's turns it has spent.
    var count: Int
    var turns: Int
    /// `inline`, `follow` or `header`.
    var placement: String
    /// How it updates, in words: "A script, every 5 min".
    var runs: String
    /// When it ends, in words: "until 22:00", "until your next message", "for 12 more
    /// updates", or "ended".
    var ends: String
    var updated: Int
    var failed: Int
    /// The failures in a row, and the last one's why.
    var failures: Int
    var error: String
    var ended: Int
    /// Why it paused or ended, in the instance's words: "It failed 3 updates in a row."
    var why: String
    /// A line for the list, from its script.
    var summary: String

    /// The badge `v` is, or none when it isn't one.
    init?(_ v: JSON) {
        guard case .object = v, let id = v["id"].string, !id.isEmpty else { return nil }
        self.id = id
        state = v["state"].string ?? "live"
        kind = v["kind"].string ?? "script"
        every = v["every"].int ?? 0
        until = v["until"].int ?? 0
        reply = v["reply"].bool ?? false
        count = v["count"].int ?? 0
        turns = v["turns"].int ?? 0
        placement = v["placement"].string ?? "inline"
        runs = v["runs"].text
        ends = v["ends"].text
        updated = v["updated"].int ?? 0
        failed = v["failed"].int ?? 0
        failures = v["failures"].int ?? 0
        error = v["error"].text
        ended = v["ended"].int ?? 0
        why = v["why"].text
        summary = v["summary"].text
    }

    var isLive: Bool { state == "live" }
    var isPaused: Bool { state == "paused" }
    var isEnded: Bool { state == "ended" }
}

/// One of a view's reminders (docs/weft-ir.md, "The view"): its id, when it comes next
/// (Unix ms), how often it comes again ("day", "weekday", "week", or "" for once), and
/// its words.
struct WReminder: Equatable, Sendable, Identifiable {
    var id: String
    var at: Int
    var every: String
    var text: String

    static func all(_ v: JSON) -> [WReminder] {
        v.array.map { WReminder(id: $0["id"].text, at: $0["at"].int ?? 0, every: $0["every"].text, text: $0["text"].text) }
            .filter { !$0.id.isEmpty }
    }

    /// When it comes, on this phone's clock, under its words in the menu: "Every day
    /// 20:00", "Every weekday 09:00", "Every Monday 09:00" for one that comes again, and
    /// "Today 14:35", "Tomorrow 09:00", "Fri 09:00" within the week or "3 Dec 09:00"
    /// after for one that comes once, and "Now" for one whose time has come.
    func when(now: Date = .now, calendar: Calendar = .current) -> String {
        let t = Date(timeIntervalSince1970: Double(at) / 1000)
        if every.isEmpty, t <= now { return "Now" }
        let f = DateFormatter()
        f.calendar = calendar
        f.timeZone = calendar.timeZone
        f.locale = Locale(identifier: "en_GB")
        f.dateFormat = "HH:mm"
        let clock = f.string(from: t)
        switch every {
        case "day": return "Every day \(clock)"
        case "weekday": return "Every weekday \(clock)"
        case "week":
            f.dateFormat = "EEEE"
            return "Every \(f.string(from: t)) \(clock)"
        default:
            let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: t)).day ?? 0
            switch days {
            case 0: return "Today \(clock)"
            case 1: return "Tomorrow \(clock)"
            case 2...6: f.dateFormat = "EEE HH:mm"
            default: f.dateFormat = "d MMM HH:mm"
            }
            return f.string(from: t)
        }
    }
}

// MARK: Values

/// A length: pixels, a fraction of the box it's in, as big as what's in it, `auto`, or
/// all of it.
enum WLen: Equatable, Sendable {
    case px(Double)
    case pct(Double)
    case fit, auto, full

    init?(_ v: JSON) {
        switch v {
        case .number(let n): self = .px(n)
        case .string(let s):
            switch s {
            case "fit": self = .fit
            case "auto": self = .auto
            case "full": self = .full
            default:
                guard s.hasSuffix("%"), let p = Double(s.dropLast()) else { return nil }
                self = .pct(p / 100)
            }
        default: return nil
        }
    }

    /// Its pixels in a box `of` wide (or tall), when it says a size there.
    func resolve(_ of: Double?) -> Double? {
        switch self {
        case .px(let p): return p
        case .pct(let f): return of.map { $0 * f }
        case .full: return of
        case .fit, .auto: return nil
        }
    }
}

/// A colour: one of loom's tokens with how opaque, a fixed one, none, or the text's.
enum WColor: Hashable, Sendable {
    case token(String, Double)
    case rgba(UInt32)
    case transparent
    case current

    init?(_ v: JSON) {
        guard let s = v.string else { return nil }
        if s == "transparent" { self = .transparent; return }
        if s == "current" || s == "currentColor" { self = .current; return }
        if s.hasPrefix("@") {
            let t = s.dropFirst()
            if let slash = t.firstIndex(of: "/") {
                self = .token(String(t[..<slash]), Double(t[t.index(after: slash)...]) ?? 1)
            } else {
                self = .token(String(t), 1)
            }
            return
        }
        guard s.hasPrefix("#"), let n = UInt32(s.dropFirst(), radix: 16) else { return nil }
        switch s.count - 1 {
        case 6: self = .rgba((n << 8) | 0xff)
        case 8: self = .rgba(n)
        default: return nil
        }
    }
}

struct WStop: Equatable, Sendable {
    var at: Double
    var color: WColor

    static func all(_ v: JSON) -> [WStop] {
        v.array.compactMap { s in
            let a = s.array
            guard a.count > 1, let at = a[0].double, let c = WColor(a[1]) else { return nil }
            return WStop(at: at, color: c)
        }
    }
}

/// A box's paint: a colour or a gradient across it.
enum WPaint: Equatable, Sendable {
    case color(WColor)
    /// A gradient at an angle in degrees, as CSS's (90 is to the right).
    case linear(Double, [WStop])
    /// A gradient from a middle, as fractions of the box.
    case radial(Double, Double, [WStop])
    /// A gradient around a middle (fractions of the box), from an angle in degrees, as
    /// CSS's (0 is up, turning clockwise).
    case conic(Double, Double, Double, [WStop])

    init?(_ v: JSON) {
        if v.string != nil {
            guard let c = WColor(v) else { return nil }
            self = .color(c)
            return
        }
        let stops = WStop.all(v["stops"])
        if let a = v["linear"].double {
            self = .linear(a, stops)
            return
        }
        let r = v["radial"].array.compactMap(\.double)
        if r.count >= 2 {
            self = .radial(r[0], r[1], stops)
            return
        }
        let c = v["conic"].array.compactMap(\.double)
        if c.count == 3 {
            self = .conic(c[0], c[1], c[2], stops)
            return
        }
        return nil
    }
}

/// A paint in a drawing, in the drawing's own space: from `[x1, y1, x2, y2]`, about
/// `[cx, cy, r]`, or about `[cx, cy]` from an angle.
enum WInk: Equatable, Sendable {
    case color(WColor)
    case linear([Double], [WStop])
    case radial([Double], [WStop])
    case conic([Double], [WStop])

    init?(_ v: JSON) {
        if v.string != nil {
            guard let c = WColor(v) else { return nil }
            self = .color(c)
            return
        }
        let stops = WStop.all(v["stops"])
        let l = v["linear"].array.compactMap(\.double)
        if l.count == 4 { self = .linear(l, stops); return }
        let r = v["radial"].array.compactMap(\.double)
        if r.count == 3 { self = .radial(r, stops); return }
        let c = v["conic"].array.compactMap(\.double)
        if c.count == 3 { self = .conic(c, stops); return }
        return nil
    }
}

/// How an op or a group mixes with what's under it in its drawing.
enum WBlend: String, Equatable, Sendable {
    case normal, multiply, screen, overlay, darken, lighten, plus, difference
}

/// An op's or a group's effects (docs/weft-ir.md, "Drawings"): a blur (its standard
/// deviation, in the drawing's units), a shadow (moved by `x`, `y`, blurred by a radius
/// `blur`), and how it mixes.
struct WFx: Equatable, Sendable {
    var blur: Double = 0
    var shadow: (x: Double, y: Double, blur: Double, color: WColor)?
    var blend: WBlend = .normal

    init() {}

    init(_ o: JSON) {
        blur = max(o["blur"].double ?? 0, 0)
        let s = o["shadow"]
        if case .object = s, let c = WColor(s["color"]) {
            shadow = (s["x"].double ?? 0, s["y"].double ?? 0, max(s["blur"].double ?? 0, 0), c)
        }
        blend = o["blend"].string.flatMap(WBlend.init(rawValue:)) ?? .normal
    }

    /// Whether it has any effect at all.
    var any: Bool { blur > 0 || shadow != nil || blend != .normal }

    static func == (a: WFx, b: WFx) -> Bool {
        a.blur == b.blur && a.blend == b.blend && a.shadow?.x == b.shadow?.x && a.shadow?.y == b.shadow?.y
            && a.shadow?.blur == b.shadow?.blur && a.shadow?.color == b.shadow?.color
    }
}

/// A pixels op's cells: each a colour of its palette by place (`nil` is clear), or
/// RGBA bytes, four to a cell.
enum WCells: Equatable, Sendable {
    case palette([WColor], [UInt8?])
    case rgba(Data)

    /// What `cells` say: the palette's colours by `0`–`9`, `a`–`z`, `A`–`Z`, `-` and
    /// `_`, and `.` for clear.
    static func cell(_ b: UInt8) -> UInt8? {
        switch b {
        case 48...57: return b - 48
        case 97...122: return b - 97 + 10
        case 65...90: return b - 65 + 36
        case 45: return 62
        case 95: return 63
        default: return nil
        }
    }
}

struct WShadow: Equatable, Sendable {
    var x: Double
    var y: Double
    var blur: Double
    var spread: Double
    var color: WColor
}

/// A grid's track.
indirect enum WTrack: Equatable, Sendable {
    case px(Double)
    case fr(Double)
    case auto
    /// `min`, as small as what's in it.
    case min
    /// `max`, as big as what's in it.
    case max
    /// `minmax(a, b)`: at least `a` pixels (nil for what's in it), at most `b`.
    case minmax(Double?, WTrack)

    init(_ v: JSON) {
        switch v {
        case .number(let n): self = .px(n)
        case .string(let s):
            if s.hasSuffix("fr"), let f = Double(s.dropLast(2)) { self = .fr(f); return }
            if s == "min" || s == "min-content" { self = .min; return }
            if s == "max" || s == "max-content" { self = .max; return }
            if s.hasSuffix("px"), let p = Double(s.dropLast(2)) { self = .px(p); return }
            self = .auto
        case .object:
            let m = v["minmax"].array
            guard m.count == 2 else { self = .auto; return }
            self = .minmax(m[0].double, WTrack(m[1]))
        default: self = .auto
        }
    }
}

/// An easing, as CSS's `cubic-bezier(x1, y1, x2, y2)`; or a spring, `[k, c, ms]`: its
/// stiffness and damping (mass 1) and how long it takes to settle.
struct WEase: Equatable, Sendable {
    var x1, y1, x2, y2: Double
    var spring: [Double]? = nil

    static let linear = WEase(x1: 0, y1: 0, x2: 1, y2: 1)
    /// CSS's `ease`, what a transition or an animation without one has.
    static let ease = WEase(x1: 0.25, y1: 0.1, x2: 0.25, y2: 1)
    static let easeOut = WEase(x1: 0, y1: 0, x2: 0.58, y2: 1)
    static let easeIn = WEase(x1: 0.42, y1: 0, x2: 1, y2: 1)
    static let easeInOut = WEase(x1: 0.42, y1: 0, x2: 0.58, y2: 1)

    /// A node's easing (docs/weft-ir.md, "Style"), or `or`.
    static func of(_ v: JSON, or: WEase) -> WEase { named(v["ease"], or: or) }

    /// An easing in the tree: a name, `{"bezier": [x1, y1, x2, y2]}` or `{"spring": [k,
    /// c]}`; or `or`.
    static func named(_ e: JSON, or: WEase) -> WEase {
        if case .object = e {
            let b = e["bezier"].array.compactMap(\.double)
            let s = e["spring"].array.compactMap(\.double)
            if b.count == 4 && (0...1).contains(b[0]) && (0...1).contains(b[2]) {
                return WEase(x1: b[0], y1: b[1], x2: b[2], y2: b[3])
            }
            return s.count == 2 ? .spring(s[0], s[1]) : or
        }
        switch e.string {
        case "linear": return .linear
        case "in", "ease-in": return .easeIn
        case "out", "ease-out": return .easeOut
        case "in-out", "ease-in-out": return .easeInOut
        case "spring": return WEase(x1: 0.34, y1: 1.56, x2: 0.64, y2: 1)
        case "ease": return .ease
        default: return or
        }
    }

    /// A spring of stiffness `k` and damping `c`, mass 1.
    static func spring(_ k: Double, _ c: Double) -> WEase {
        let (k, c) = (min(max(k, 0.001), 2000), min(max(c, 0), 200))
        return WEase(x1: 0, y1: 0, x2: 1, y2: 1, spring: [k, c, settles(k, c)])
    }

    /// Where a spring of stiffness `k` and damping `c`, let go from 0 towards 1, is `t`
    /// seconds on.
    static func springAt(_ k: Double, _ c: Double, _ t: Double) -> Double {
        let w = max(k, 1e-6).squareRoot()
        let z = max(c, 0) / (2 * w)
        if z < 1 {
            let wd = w * (1 - z * z).squareRoot()
            return 1 - exp(-z * w * t) * (cos(wd * t) + (z * w / wd) * sin(wd * t))
        }
        if z == 1 { return 1 - exp(-w * t) * (1 + w * t) }
        let s = (z * z - 1).squareRoot()
        let (r1, r2) = (-w * (z - s), -w * (z + s))
        return 1 - (r2 * exp(r1 * t) - r1 * exp(r2 * t)) / (r2 - r1)
    }

    /// How long a spring takes to settle within a thousandth of where it ends, in ms, 2 s
    /// at most, as design/weft.js and the desktop work it out.
    static func settles(_ k: Double, _ c: Double) -> Double {
        var ms = 1
        for t in 1...2000 where abs(1 - springAt(k, c, Double(t) / 1000)) >= 0.001 { ms = t + 1 }
        return Double(min(ms, 2000))
    }

    /// How long something easing by it takes, given `ms`: a spring takes its own time.
    func lasting(_ ms: Double) -> Double { spring?[2] ?? ms }

    /// How far it has got at `t`, from 0 to 1 (more or less, for a spring), as
    /// desktop/src/weft/mod.rs's `eased`.
    func at(_ t: Double) -> Double {
        if t <= 0 { return 0 }
        if t >= 1 { return 1 }
        if let s = spring { return WEase.springAt(s[0], s[1], t * s[2] / 1000) }
        if self == .linear { return t }
        func curve(_ a: Double, _ b: Double, _ s: Double) -> Double {
            let r = 1 - s
            return 3 * r * r * s * a + 3 * r * s * s * b + s * s * s
        }
        // The point along the curve whose x is t: Newton's steps, then halving.
        var s = t
        for _ in 0..<8 {
            let x = curve(x1, x2, s) - t
            if abs(x) < 1e-5 { return curve(y1, y2, s) }
            let r = 1 - s
            let dx = 3 * r * r * x1 + 6 * r * s * (x2 - x1) + 3 * s * s * (1 - x2)
            if abs(dx) < 1e-6 { break }
            s -= x / dx
        }
        var lo = 0.0, hi = 1.0
        s = t
        for _ in 0..<30 {
            let x = curve(x1, x2, s)
            if abs(x - t) < 1e-5 { break }
            if x < t { lo = s } else { hi = s }
            s = (lo + hi) / 2
        }
        return curve(y1, y2, s)
    }
}

func lerp(_ a: Double, _ b: Double, _ k: Double) -> Double { a + (b - a) * k }

func lerpPair(_ a: [Double], _ b: [Double], _ k: Double) -> [Double] {
    [lerp(a[0], b[0], k), lerp(a[1], b[1], k)]
}

/// A move along one axis: pixels, and a fraction of the node's own size.
private func shift(_ v: JSON) -> [Double]? {
    switch WLen(v) {
    case .px(let p)?: return [p, 0]
    case .pct(let f)?: return [0, f]
    case .full?: return [0, 1]
    case .fit?, .auto?: return [0, 0]
    case nil: return nil
    }
}

private func pairOrOne(_ v: JSON) -> [Double]? {
    if let n = v.double { return [n, n] }
    let a = v.array.compactMap(\.double)
    return a.count == 2 ? a : nil
}

/// A transform: moved by `tx` and `ty`, turned `rotate` degrees, scaled and skewed
/// (degrees), about `origin`, fractions of its box.
struct WTf: Equatable, Sendable {
    var tx: [Double] = [0, 0]
    var ty: [Double] = [0, 0]
    var rotate: Double = 0
    var scale: [Double] = [1, 1]
    var skew: [Double] = [0, 0]
    var origin: [Double] = [0.5, 0.5]
    /// In 3D: turned about x and y (degrees), moved toward the eye (pixels), the
    /// perspective its box gives its children (pixels, 0 for none), and whether its back
    /// shows.
    var rx: Double = 0
    var ry: Double = 0
    var tz: Double = 0
    var persp: Double = 0
    var backface = true
    /// Which of its parts the tree gave it, so a state's transform changes only those,
    /// as Tailwind keeps a box's rotate, scale and translate apart: `rotate-12
    /// hover:scale-110` keeps the turn on hover.
    var says: Set<String> = []

    init() {}

    init?(_ v: JSON) {
        guard case .object = v else { return nil }
        read(v)
        if let o = pairOrOne(v["origin"]) {
            origin = o
            says.insert("origin")
        }
        if let p = v["persp"].double {
            persp = max(p, 0)
            says.insert("persp")
        }
        if case .bool(let b) = v["backface"] {
            backface = b
            says.insert("backface")
        }
    }

    /// What `v` says of a transform over this one: a style's `tf`, or a keyframe.
    mutating func read(_ v: JSON) {
        if let x = shift(v["tx"]) { tx = x; says.insert("tx") }
        if let y = shift(v["ty"]) { ty = y; says.insert("ty") }
        if let r = v["rotate"].double { rotate = r; says.insert("rotate") }
        if let s = pairOrOne(v["scale"]) { scale = s; says.insert("scale") }
        if let s = pairOrOne(v["skew"]) { skew = s; says.insert("skew") }
        if let r = v["rx"].double { rx = r; says.insert("rx") }
        if let r = v["ry"].double { ry = r; says.insert("ry") }
        if let z = v["tz"].double { tz = z; says.insert("tz") }
    }

    /// This transform with the parts `b` was given over it, the rest kept.
    func over(_ b: WTf) -> WTf {
        var t = self
        if b.says.contains("tx") { t.tx = b.tx }
        if b.says.contains("ty") { t.ty = b.ty }
        if b.says.contains("rotate") { t.rotate = b.rotate }
        if b.says.contains("scale") { t.scale = b.scale }
        if b.says.contains("skew") { t.skew = b.skew }
        if b.says.contains("origin") { t.origin = b.origin }
        if b.says.contains("rx") { t.rx = b.rx }
        if b.says.contains("ry") { t.ry = b.ry }
        if b.says.contains("tz") { t.tz = b.tz }
        if b.says.contains("persp") { t.persp = b.persp }
        if b.says.contains("backface") { t.backface = b.backface }
        t.says.formUnion(b.says)
        return t
    }

    /// Whether it turns in 3D.
    var turns3D: Bool { rx != 0 || ry != 0 || tz != 0 }

    var movesOnly: Bool { rotate == 0 && scale == [1, 1] && skew == [0, 0] }
    var isIdentity: Bool { movesOnly && tx == [0, 0] && ty == [0, 0] }

    /// How far it moves a node `w` by `h`.
    func offset(_ w: Double, _ h: Double) -> (Double, Double) {
        (tx[0] + tx[1] * w, ty[0] + ty[1] * h)
    }

    /// Its turn, scale and skew about its origin in a box `w` by `h` at the origin, as
    /// a matrix as SVG's `[a, b, c, d, e, f]`, or none when it has none.
    func matrix(_ w: Double, _ h: Double) -> [Double]? {
        if movesOnly { return nil }
        let (ox, oy) = (origin[0] * w, origin[1] * h)
        let r = rotate * .pi / 180
        let (sn, cs) = (sin(r), cos(r))
        let (sx, sy) = (scale[0], scale[1])
        let (kx, ky) = (tan(skew[0] * .pi / 180), tan(skew[1] * .pi / 180))
        // rotate · scale · skew, as CSS's transform list says them.
        let rs = [cs * sx, sn * sx, -sn * sy, cs * sy]
        let a = rs[0] + rs[2] * ky
        let b = rs[1] + rs[3] * ky
        let c = rs[0] * kx + rs[2]
        let d = rs[1] * kx + rs[3]
        return [a, b, c, d, ox - (a * ox + c * oy), oy - (b * ox + d * oy)]
    }

    /// This one `k` of the way to `b`.
    func mix(_ b: WTf, _ k: Double) -> WTf {
        var o = WTf()
        o.tx = lerpPair(tx, b.tx, k)
        o.ty = lerpPair(ty, b.ty, k)
        o.rotate = lerp(rotate, b.rotate, k)
        o.scale = lerpPair(scale, b.scale, k)
        o.skew = lerpPair(skew, b.skew, k)
        o.origin = b.origin
        o.rx = lerp(rx, b.rx, k)
        o.ry = lerp(ry, b.ry, k)
        o.tz = lerp(tz, b.tz, k)
        o.persp = b.persp
        o.backface = b.backface
        o.says = says.union(b.says)
        return o
    }
}

/// A transition: what eases between a node's styles, how long it takes and after what.
struct WTr: Equatable, Sendable {
    var colors: Bool
    var opacity: Bool
    var transform: Bool
    /// Its width and height, where both are pixels, or both fractions.
    var size = false
    /// Its place, when what's around it moves it (`layout`).
    var layout = false
    var ms: Double
    var ease: WEase
    var delay: Double

    init?(_ v: JSON) {
        guard case .object = v else { return nil }
        let props = v["props"].isNull ? ["colors"] : v["props"].array.map(\.text)
        colors = props.contains("colors")
        opacity = props.contains("opacity")
        transform = props.contains("transform")
        size = props.contains("size")
        layout = props.contains("layout")
        ease = WEase.of(v, or: .ease)
        ms = ease.lasting(max(v["ms"].double ?? 150, 0))
        delay = max(v["delay"].double ?? 0, 0)
    }

    /// Whether it eases anything a change to the style moves.
    var changes: Bool { colors || opacity || transform || size }

    /// How far through it is `ms` after it started, eased, and whether it's still going.
    func k(_ ms: Double) -> (Double, Bool) {
        let raw = self.ms > 0 ? (ms - delay) / self.ms : 1
        return raw >= 1 ? (1, false) : (ease.at(max(raw, 0)), true)
    }
}

/// An animation: one of the view's keyframes, or loom's own, played `iter` times (as
/// often as it likes when infinite), each `ms` long, after `delay`.
struct WAnim: Equatable, Sendable {
    var name: String
    var ms: Double
    var ease: WEase
    var delay: Double
    var iter: Double
    var dir: String

    init?(_ v: JSON) {
        guard let n = v["name"].string else { return nil }
        name = n
        ease = WEase.of(v, or: .ease)
        ms = ease.lasting(max(v["ms"].double ?? 1000, 0))
        delay = v["delay"].double ?? 0
        switch v["iter"] {
        case .string("inf"): iter = .infinity
        case .number(let n): iter = max(n, 0)
        default: iter = 1
        }
        dir = v["dir"].text
    }

    /// Where it is `at` ms after it started, as a fraction of its keyframes: at its first
    /// frame while it waits out its delay, as CSS's `backwards` holds it, and none once
    /// it's done, when the node is as its style says.
    func phase(_ at: Double) -> Double? {
        let t = at - delay
        if ms <= 0 { return nil }
        if t < 0 { return dir == "reverse" || dir == "alternate-reverse" ? 1 : 0 }
        let n = t / ms
        if n >= iter { return nil }
        let k = n.rounded(.down), f = n - k
        let odd = Int(k) % 2 == 1
        switch dir {
        case "reverse": return 1 - f
        case "alternate" where odd: return 1 - f
        case "alternate-reverse" where !odd: return 1 - f
        default: return f
        }
    }

    /// Whether it's still to play, or playing, `at` ms after it started.
    func going(_ at: Double) -> Bool {
        iter.isInfinite || at - delay < ms * iter
    }
}

/// An entrance, played each time the node comes into the tree, from these to its own
/// style, after `delay`; or an exit, played as it leaves, from its own to these.
struct WEnter: Equatable, Sendable {
    var fade: Double
    var x: Double
    var y: Double
    var scale: Double
    /// A turn, in degrees, and a blur, in pixels.
    var rotate: Double
    var blur: Double
    var ms: Double
    var ease: WEase
    var delay: Double
    /// How long after each sibling that enters with it it starts, in ms (`stagger`).
    var stagger: Double = 0

    init?(_ v: JSON) { self.init(v, ms: 200, or: .easeOut) }

    static func exit(_ v: JSON) -> WEnter? { WEnter(v, ms: 150, or: .easeIn) }

    init?(_ v: JSON, ms: Double, or: WEase) {
        guard case .object = v else { return nil }
        fade = min(max(v["fade"].double ?? 1, 0), 1)
        x = v["x"].double ?? 0
        y = v["y"].double ?? 0
        scale = v["scale"].double ?? 1
        rotate = v["rotate"].double ?? 0
        blur = max(v["blur"].double ?? 0, 0)
        ease = WEase.of(v, or: or)
        self.ms = ease.lasting(max(v["ms"].double ?? ms, 0))
        delay = max(v["delay"].double ?? 0, 0)
        stagger = max(v["stagger"].double ?? 0, 0)
    }

    /// How far through it is `ms` after it started, before its easing: below 0 while it
    /// waits out its delay.
    func raw(_ ms: Double) -> Double {
        if self.ms <= 0 { return ms < delay ? -1 : 1 }
        return (ms - delay) / self.ms
    }
}

/// A keyframe: at what fraction of the animation, what it says, and how the stretch after
/// it eases, when not as the animation does.
struct WKey: Equatable, Sendable {
    var at: Double
    var opacity: Double?
    var tx: [Double]?
    var ty: [Double]?
    var rotate: Double?
    var scale: [Double]?
    var skew: [Double]?
    var rx: Double?
    var ry: Double?
    var tz: Double?
    /// A paint: a colour, or a gradient that eases to the next frame's stop by stop.
    var bg: WPaint?
    var fg: WColor?
    var bc: WColor?
    var ease: WEase?
    /// Every colour the node paints turned round the colour wheel, in degrees; a blur, in
    /// pixels; and in a drawing, how much of a stroke is drawn, 0 to 1, a path's shape,
    /// made of the same commands as the animation's others by the instance, and its fill
    /// and stroke.
    var hue: Double?
    var blur: Double?
    var draw: Double?
    var d: [WSeg]?
    var fill: WColor?
    var stroke: WColor?

    init(at: Double, opacity: Double? = nil, tx: [Double]? = nil, ty: [Double]? = nil, rotate: Double? = nil, scale: [Double]? = nil, draw: Double? = nil, ease: WEase? = nil) {
        self.at = at
        self.opacity = opacity
        self.tx = tx
        self.ty = ty
        self.rotate = rotate
        self.scale = scale
        self.draw = draw
        self.ease = ease
    }

    init?(_ v: JSON) {
        let a = v.array
        guard a.count == 2, let at = a[0].double else { return nil }
        let s = a[1]
        var tf = WTf()
        tf.read(s)
        let inner = s["tf"]
        if case .object = inner { tf.read(inner) }
        func has(_ k: String) -> Bool { !s[k].isNull || !inner[k].isNull }
        self.at = min(max(at, 0), 1)
        opacity = s["opacity"].double
        tx = has("tx") ? tf.tx : nil
        ty = has("ty") ? tf.ty : nil
        rotate = has("rotate") ? tf.rotate : nil
        scale = has("scale") ? tf.scale : nil
        skew = has("skew") ? tf.skew : nil
        rx = has("rx") ? tf.rx : nil
        ry = has("ry") ? tf.ry : nil
        tz = has("tz") ? tf.tz : nil
        bg = WPaint(s["bg"])
        fg = WColor(s["fg"])
        bc = WColor(s["bc"])
        ease = s["ease"].isNull ? nil : WEase.named(s["ease"], or: .ease)
        hue = s["hue"].double
        blur = s["blur"].double
        draw = s["draw"].double.map { min(max($0, 0), 1) }
        if case .array = s["d"] { d = WSeg.all(s["d"]) }
        fill = WColor(s["fill"])
        stroke = WColor(s["stroke"])
    }

    /// The view's own keyframes, by name, each in order.
    static func all(_ v: JSON) -> [String: [WKey]] {
        guard case .object(let o) = v else { return [:] }
        var out: [String: [WKey]] = [:]
        for (name, frames) in o {
            out[name] = frames.array.compactMap(WKey.init).sorted { $0.at < $1.at }
        }
        return out
    }

    /// loom's own animations, as Weft's web renderer has them (design/weft.js).
    static func own(_ name: String) -> [WKey]? {
        switch name {
        case "spin", "spin-slow": return [WKey(at: 1, rotate: 360)]
        case "pulse": return [WKey(at: 0.5, opacity: 0.5)]
        case "pop": return [WKey(at: 0, opacity: 0, scale: [0.5, 0.5]), WKey(at: 1, opacity: 1, scale: [1, 1])]
        case "float": return [WKey(at: 0, ty: [0, 0]), WKey(at: 0.5, ty: [-6, 0]), WKey(at: 1, ty: [0, 0])]
        case "wiggle": return [WKey(at: 0, rotate: -3), WKey(at: 0.5, rotate: 3), WKey(at: 1, rotate: -3)]
        case "shake": return [0, -4, 4, -4, 4, 0].enumerated().map { WKey(at: Double($0.offset) / 5, tx: [$0.element, 0]) }
        case "twinkle":
            return [WKey(at: 0, opacity: 1, scale: [1, 1]), WKey(at: 0.5, opacity: 0.35, scale: [0.85, 0.85]), WKey(at: 1, opacity: 1, scale: [1, 1])]
        case "draw": return [WKey(at: 0, draw: 0), WKey(at: 1, draw: 1)]
        case "bounce":
            return [WKey(at: 0, ty: [0, -0.25], ease: WEase(x1: 0.8, y1: 0, x2: 1, y2: 1)),
                    WKey(at: 0.5, ty: [0, 0], ease: WEase(x1: 0, y1: 0, x2: 0.2, y2: 1)),
                    WKey(at: 1, ty: [0, -0.25], ease: WEase(x1: 0.8, y1: 0, x2: 1, y2: 1))]
        case "ping": return [WKey(at: 0.75, opacity: 0, scale: [2, 2]), WKey(at: 1, opacity: 0, scale: [2, 2])]
        case "shimmer": return [WKey(at: 0, opacity: 1), WKey(at: 0.5, opacity: 0.55), WKey(at: 1, opacity: 1)]
        default: return nil
        }
    }
}

/// A property through an animation's keyframes at `p`, from 0 to 1: from frame to frame,
/// each stretch eased as its first frame says or as the animation does, with the node's
/// own value (`own`) at the start and end where no frame says it. None when no frame says
/// it. As desktop/src/weft/mod.rs's `track`.
func keyTrack<T>(_ keys: [WKey], _ get: (WKey) -> T?, own: T?, _ p: Double, _ ease: WEase, _ mix: (T, T, Double) -> T) -> T? {
    var pts: [(Double, T, WEase)] = keys.compactMap { k in get(k).map { (k.at, $0, k.ease ?? ease) } }
    guard let first = pts.first?.0, let last = pts.last?.0 else { return nil }
    if let o = own {
        if first > 0 { pts.insert((0, o, ease), at: 0) }
        if last < 1 { pts.append((1, o, ease)) }
    }
    if p <= pts[0].0 { return pts[0].1 }
    for i in 0..<(pts.count - 1) {
        let (aAt, a, e) = pts[i]
        let (bAt, b, _) = pts[i + 1]
        if p <= bAt {
            let span = bAt - aAt
            let t = span > 0 ? (p - aAt) / span : 1
            return mix(a, b, e.at(t))
        }
    }
    return pts.last?.1
}

// MARK: Style

/// A node's style: only what it sets (docs/weft-ir.md, "Style").
struct WStyle: Equatable, Sendable {
    var display: String?
    var dir: String?
    var wrap: Bool?
    var gap: [Double]?
    var align: String?
    var justify: String?
    var alignSelf: String?
    var content: String?
    var grow: Double?
    var shrink: Double?
    var basis: WLen?
    var cols: [WTrack]?
    var rows: [WTrack]?
    var flow: String?
    var col: [Int]?
    var row: [Int]?
    var abs: Bool?
    var inset: [WLen?]?
    var z: Double?
    var w: WLen?
    var h: WLen?
    var minw: WLen?
    var minh: WLen?
    var maxw: WLen?
    var maxh: WLen?
    var aspect: Double?
    var p: [Double]?
    /// Margins, nil for `auto`.
    var m: [Double?]?
    var overflow: String?
    var bg: WPaint?
    var fg: WColor?
    var bw: [Double]?
    var bc: WColor?
    var bs: String?
    var r: [Double]?
    var ring: WRing?
    var shadow: [WShadow]?
    var opacity: Double?
    var blur: Double?
    var bblur: Double?
    var filter: WFilter?
    var tf: WTf?
    var tr: WTr?
    var anim: WAnim?
    var enter: WEnter?
    /// What it eases to as it leaves the tree.
    var exit: WEnter?
    /// Every colour it and what's in it paint turned round the colour wheel, in degrees.
    var hue: Double?
    var size: Double?
    var weight: Double?
    var mono: Bool?
    var italic: Bool?
    var lh: Double?
    var lhpx: Double?
    var track: Double?
    var talign: String?
    var textCase: String?
    var deco: String?
    var tabular: Bool?
    var clamp: Int?
    var ws: String?
    var wbreak: String?
    var select: Bool?
    var group: Bool?

    init() {}

    init(_ v: JSON) {
        guard case .object = v else { return }
        func s(_ k: String) -> String? { v[k].string }
        func len(_ k: String) -> WLen? { WLen(v[k]) }
        func nums(_ k: String, _ n: Int) -> [Double]? {
            let a = v[k].array.compactMap(\.double)
            return a.count == n ? a : nil
        }
        func tracks(_ k: String) -> [WTrack]? {
            guard case .array(let a) = v[k] else { return nil }
            return a.map(WTrack.init)
        }
        display = s("display")
        dir = s("dir")
        wrap = v["wrap"].bool
        gap = nums("gap", 2) ?? v["gap"].double.map { [$0, $0] }
        align = s("align")
        justify = s("justify")
        alignSelf = s("self")
        content = s("content")
        grow = v["grow"].double
        shrink = v["shrink"].double
        basis = len("basis")
        cols = tracks("cols")
        rows = tracks("rows")
        flow = s("flow")
        col = nums("col", 2)?.map { Int($0) }
        row = nums("row", 2)?.map { Int($0) }
        abs = s("pos").map { $0 == "abs" }
        if case .array(let a) = v["inset"], a.count == 4 { inset = a.map { WLen($0) } }
        z = v["z"].double
        w = len("w")
        h = len("h")
        minw = len("minw")
        minh = len("minh")
        maxw = len("maxw")
        maxh = len("maxh")
        aspect = v["aspect"].double
        p = nums("p", 4)
        if case .array(let a) = v["m"], a.count == 4 { m = a.map(\.double) }
        overflow = s("overflow")
        bg = WPaint(v["bg"])
        fg = WColor(v["fg"])
        bw = nums("bw", 4)
        bc = WColor(v["bc"])
        bs = s("bs")
        r = nums("r", 4)
        if let c = WColor(v["ring"]["color"]) {
            ring = WRing(w: v["ring"]["w"].double ?? 1, color: c, offset: v["ring"]["offset"].double ?? 0)
        }
        if case .array(let a) = v["shadow"] {
            shadow = a.compactMap { x in
                WColor(x["color"]).map { WShadow(x: x["x"].double ?? 0, y: x["y"].double ?? 0, blur: x["blur"].double ?? 0, spread: x["spread"].double ?? 0, color: $0) }
            }
        }
        opacity = v["opacity"].double
        blur = v["blur"].double
        bblur = v["bblur"].double
        if case .object = v["filter"] {
            filter = WFilter(grayscale: v["filter"]["grayscale"].double, brightness: v["filter"]["brightness"].double, invert: v["filter"]["invert"].double)
        }
        tf = WTf(v["tf"])
        tr = WTr(v["tr"])
        anim = WAnim(v["anim"])
        enter = WEnter(v["enter"])
        exit = WEnter.exit(v["exit"])
        hue = v["hue"].double
        size = v["size"].double
        weight = v["weight"].double
        mono = s("font").map { $0 == "mono" }
        italic = v["italic"].bool
        lh = v["lh"].double
        lhpx = v["lhpx"].double
        track = v["track"].double
        talign = s("talign")
        textCase = s("case")
        deco = s("deco")
        tabular = s("num").map { $0 == "tabular" }
        clamp = v["clamp"].int
        ws = s("ws")
        wbreak = s("wbreak")
        select = v["select"].bool
        group = v["group"].bool
    }

    /// This style with `b`'s over it, where `b` says something.
    func with(_ b: WStyle) -> WStyle {
        var a = self
        func over<T>(_ k: WritableKeyPath<WStyle, T?>) {
            if let x = b[keyPath: k] { a[keyPath: k] = x }
        }
        over(\.display); over(\.dir); over(\.wrap); over(\.gap); over(\.align); over(\.justify)
        over(\.alignSelf); over(\.content); over(\.grow); over(\.shrink); over(\.basis); over(\.cols)
        over(\.rows); over(\.flow); over(\.col); over(\.row); over(\.abs); over(\.inset); over(\.z)
        over(\.w); over(\.h); over(\.minw); over(\.minh); over(\.maxw); over(\.maxh); over(\.aspect)
        over(\.p); over(\.m); over(\.overflow); over(\.bg); over(\.fg); over(\.bw); over(\.bc)
        over(\.bs); over(\.r); over(\.ring); over(\.shadow); over(\.opacity); over(\.blur)
        over(\.bblur); over(\.filter); over(\.tf); over(\.tr); over(\.anim); over(\.enter)
        over(\.exit); over(\.hue)
        over(\.size); over(\.weight); over(\.mono); over(\.italic); over(\.lh); over(\.lhpx)
        over(\.track); over(\.talign); over(\.textCase); over(\.deco); over(\.tabular)
        over(\.clamp); over(\.ws); over(\.wbreak); over(\.select); over(\.group)
        // A state's transform changes only the parts it gives, as Tailwind's rotate,
        // scale and translate are apart, and CSS's perspective and back are.
        if let t = b.tf, let base = tf { a.tf = base.over(t) }
        return a
    }
}

struct WRing: Equatable, Sendable {
    var w: Double
    var color: WColor
    var offset: Double
}

struct WFilter: Equatable, Sendable {
    var grayscale: Double?
    var brightness: Double?
    var invert: Double?
}

// MARK: Text, presses and forms

/// A piece of a text, and what's different about it.
struct WRun: Equatable, Sendable {
    var text: String
    var bold: Double?
    var italic = false
    var underline = false
    var strike = false
    var code = false
    var mark = false
    var sub = false
    var sup = false
    var mono = false
    var fg: WColor?
    var bg: WColor?
    var size: Double?
    var href: URL?

    static func all(_ v: JSON) -> [WRun] {
        v.array.map { r in
            func flag(_ k: String) -> Bool { r[k].bool == true }
            var run = WRun(text: r["text"].text)
            switch r["b"] {
            case .bool(true): run.bold = 700
            case .number(let n): run.bold = n
            default: break
            }
            run.italic = flag("i")
            run.underline = flag("u")
            run.strike = flag("strike") || flag("s")
            run.code = flag("code") || flag("kbd")
            run.mark = flag("mark")
            run.sub = flag("sub")
            run.sup = flag("sup")
            run.mono = r["font"].string == "mono"
            run.fg = WColor(r["fg"])
            run.bg = WColor(r["bg"])
            run.size = r["size"].double
            if let h = r["href"].string, h.hasPrefix("https://") || h.hasPrefix("http://") { run.href = URL(string: h) }
            return run
        }
    }
}

/// What pressing a node does.
enum WPress: Equatable, Sendable {
    /// One of the view's actions, with its value, asked first when `confirm` says so.
    case action(String, JSON, confirm: String?)
    /// A handler of the view's logic.
    case handler(String)
    /// Sends the form it's in.
    case submit
    /// Opens the view's sheet of that name, here (docs/weft-ir.md, "Menus and sheets").
    case sheet(String)

    init?(_ v: JSON) {
        guard case .object = v else { return nil }
        if v["submit"].bool == true { self = .submit; return }
        if let s = v["sheet"].string { self = .sheet(s); return }
        if let h = v["handler"].string { self = .handler(h); return }
        guard let a = v["action"].string else { return nil }
        self = .action(a, v["value"], confirm: v["confirm"].string)
    }
}

/// A node's menu (docs/weft-ir.md, "Menus and sheets"): opened by a press of the node,
/// or with `context` by a long press on it, its items before the view's own.
struct WMenu: Equatable, Sendable {
    var context: Bool
    var items: [WMenuItem]

    init?(_ v: JSON) {
        let items = WMenuItem.all(v["items"], depth: 0)
        guard !items.isEmpty else { return nil }
        context = v["on"].string == "context"
        self.items = items
    }
}

/// One of a menu's items, or a line between two groups of them.
enum WMenuItem: Equatable, Sendable {
    case divider
    case item(WEntry)

    static func all(_ v: JSON, depth: Int) -> [WMenuItem] {
        v.array.compactMap { i in
            if i["divider"].bool == true { return .divider }
            guard let label = i["label"].string, !label.isEmpty else { return nil }
            return .item(WEntry(
                label: label,
                icon: i["icon"].string,
                ops: WOp.all(i["ops"]) ?? [],
                checked: i["checked"].bool,
                disabled: i["disabled"].bool == true,
                danger: i["danger"].bool == true,
                press: WPress(i["press"]),
                confirm: i["press"]["confirm"].string.flatMap { $0.isEmpty ? nil : $0 },
                // One level deep, as the instance has them.
                items: depth == 0 ? all(i["items"], depth: 1) : []))
        }
    }
}

/// A menu item: its words and icon, whether it's ticked, locked or in red, what pressing
/// it does (asked first with `confirm`), and its submenu. Its keys show on the desktop
/// and the web only.
struct WEntry: Equatable, Sendable {
    var label: String
    var icon: String?
    var ops: [WOp]
    var checked: Bool?
    var disabled: Bool
    var danger: Bool
    var press: WPress?
    var confirm: String?
    var items: [WMenuItem]
}

/// A field of a form: its node, the name its value goes back by, and what it starts as.
struct WField: Equatable, Sendable {
    var node: String
    var name: String
    var start: JSON
}

/// A form: what sending it does, and its fields, in order.
struct WForm: Equatable, Sendable {
    /// Its box, the node a handler hears it from.
    var node: String
    var press: WPress
    var fields: [WField]
}

// MARK: Drawings

/// A path's command, in absolute coordinates.
enum WSeg: Equatable, Sendable {
    case m(Double, Double)
    case l(Double, Double)
    case c(Double, Double, Double, Double, Double, Double)
    case q(Double, Double, Double, Double)
    case z

    static func all(_ v: JSON) -> [WSeg] {
        v.array.compactMap { c in
            let a = c.array
            func n(_ i: Int) -> Double { i < a.count ? a[i].double ?? 0 : 0 }
            switch a.first?.string {
            case "M": return .m(n(1), n(2))
            case "L": return .l(n(1), n(2))
            case "C": return .c(n(1), n(2), n(3), n(4), n(5), n(6))
            case "Q": return .q(n(1), n(2), n(3), n(4))
            case "Z": return .z
            default: return nil
            }
        }
    }
}

/// A path op's look.
struct WPathLook: Equatable, Sendable {
    var fill: WInk?
    var stroke: WInk?
    var sw: Double
    var dash: [Double]
    var cap: String
    var join: String
    var evenOdd: Bool
    var alpha: Double
    var fx = WFx()
    /// How much of its stroke is drawn, from its start, 0 to 1.
    var draw: Double = 1
}

/// A text op's look.
struct WTextLook: Equatable, Sendable {
    var x: Double
    var y: Double
    var size: Double
    var weight: Double
    var mono: Bool
    var fill: WInk?
    var anchor: String
    var base: String
    var alpha: Double
    var fx = WFx()
}

/// Many shapes of one op (`dots`, three numbers each: x, y, r; `rects`, four: x, y, w,
/// h, with corners `r`), in one paint or each in its own colour.
struct WBatch: Equatable, Sendable {
    var list: [Double]
    var r: Double
    var fill: WInk?
    var fills: [WColor]
    var alpha: Double
    var fx: WFx
}

/// A grid of cells over `at` (x, y, w, h), sharp unless `smooth`.
struct WPixels: Equatable, Sendable {
    var at: [Double]
    var cols: Int
    var rows: Int
    var cells: WCells
    var smooth: Bool
    var alpha: Double
    var fx: WFx

    init?(_ o: JSON) {
        guard let c = o["cols"].int, let r = o["rows"].int, (1...256).contains(c), (1...256).contains(r) else { return nil }
        cols = c
        rows = r
        if let b = o["rgba"].string {
            guard let data = Data(base64Encoded: b), data.count == c * r * 4 else { return nil }
            cells = .rgba(data)
        } else {
            let text = Array(o["cells"].text.utf8)
            guard text.count == c * r else { return nil }
            cells = .palette(o["palette"].array.compactMap(WColor.init), text.map(WCells.cell))
        }
        at = [o["x"].double ?? 0, o["y"].double ?? 0, o["w"].double ?? 0, o["h"].double ?? 0]
        smooth = o["smooth"].bool == true
        alpha = o["alpha"].double ?? 1
        fx = WFx(o)
    }
}

/// A canvas's picture: one of the person's files in `r` (x, y, w, h), the part `src`
/// (x, y, w, h in its pixels) stretched over it, or with none the whole covering it.
/// Mirrored by `flipX` and `flipY`, sharp unless `smooth`.
struct WImage: Equatable, Sendable {
    var file: String
    var r: [Double]
    var src: [Double]? = nil
    var flipX = false
    var flipY = false
    var smooth = true
    var alpha: Double = 1

    init?(_ o: JSON) {
        guard let f = o["file"].string, !f.isEmpty else { return nil }
        file = f
        r = [o["x"].double ?? 0, o["y"].double ?? 0, o["w"].double ?? 0, o["h"].double ?? 0]
        let s = o["src"].array.compactMap(\.double)
        src = s.count == 4 && s[2] > 0 && s[3] > 0 ? s : nil
        let flip = o["flip"].text
        flipX = flip.contains("x")
        flipY = flip.contains("y")
        smooth = o["smooth"].bool != false
        alpha = o["alpha"].double ?? 1
    }
}

/// A tile map: `cols` × `rows` tiles over `at` (x, y, w, h), each cell a tile of the
/// picture `file`, `tw` by `th` of its pixels, numbered row by row from its top left;
/// below 0 is none. Sharp unless `smooth`.
struct WTiles: Equatable, Sendable {
    var file: String
    var tw: Double
    var th: Double
    var at: [Double]
    var cols: Int
    var rows: Int
    var cells: [Int]
    var smooth: Bool
    var alpha: Double

    init?(_ o: JSON) {
        guard let f = o["file"].string, !f.isEmpty, let c = o["cols"].int, let r = o["rows"].int, (1...256).contains(c), (1...256).contains(r),
              let w = o["tw"].double, let h = o["th"].double, w > 0, h > 0 else { return nil }
        let list = o["cells"].array.map { $0.int ?? -1 }
        guard list.count == c * r else { return nil }
        file = f
        tw = w
        th = h
        cols = c
        rows = r
        cells = list
        at = [o["x"].double ?? 0, o["y"].double ?? 0, o["w"].double ?? w * Double(c), o["h"].double ?? h * Double(r)]
        smooth = o["smooth"].bool == true
        alpha = o["alpha"].double ?? 1
    }
}

/// A drawing's op, in the drawing's space.
enum WOp: Equatable, Sendable {
    case path([WSeg], WPathLook)
    case text(String, WTextLook)
    case image(WImage)
    case tiles(WTiles)
    case dots(WBatch)
    case rects(WBatch)
    case pixels(WPixels)
    /// A group: what's in it moved by `m`, cut by `clip`; with effects, drawn as one layer.
    /// One that moves has its `motion`, played each frame (WeftMotion.swift).
    case push(m: [Double], clip: [WSeg]?, alpha: Double, fx: WFx, motion: WMotion? = nil)
    case pop

    /// A drawing's ops, or none past the limit.
    static func all(_ v: JSON) -> [WOp]? {
        let a = v.array
        if a.count > Weft.mostOps { return nil }
        return a.compactMap { o in
            let alpha = o["alpha"].double ?? 1
            switch o["op"].string {
            case "path":
                return .path(WSeg.all(o["d"]), WPathLook(fill: WInk(o["fill"]), stroke: WInk(o["stroke"]), sw: o["sw"].double ?? 1, dash: o["dash"].array.compactMap(\.double), cap: o["cap"].text, join: o["join"].text, evenOdd: o["even"].bool == true, alpha: alpha, fx: WFx(o), draw: min(max(o["draw"].double ?? 1, 0), 1)))
            case "text":
                return .text(o["text"].text, WTextLook(x: o["x"].double ?? 0, y: o["y"].double ?? 0, size: o["size"].double ?? 12, weight: o["weight"].double ?? 400, mono: o["font"].string == "mono", fill: WInk(o["fill"]), anchor: o["anchor"].text, base: o["base"].text, alpha: alpha, fx: WFx(o)))
            case "image":
                return WImage(o).map(WOp.image)
            case "tiles":
                return WTiles(o).map(WOp.tiles)
            case "dots", "rects":
                let dots = o["op"].string == "dots"
                var list = o[dots ? "xyr" : "xywh"].array.compactMap(\.double)
                list.removeLast(list.count % (dots ? 3 : 4))
                let b = WBatch(list: list, r: o["r"].double ?? 0, fill: WInk(o["fill"]), fills: o["fills"].array.compactMap(WColor.init), alpha: alpha, fx: WFx(o))
                return dots ? .dots(b) : .rects(b)
            case "pixels":
                return WPixels(o).map(WOp.pixels)
            case "push":
                let m = o["m"].array.compactMap(\.double)
                return .push(m: m.count == 6 ? m : [1, 0, 0, 1, 0, 0], clip: o["clip"].isNull ? nil : WSeg.all(o["clip"]), alpha: alpha, fx: WFx(o), motion: WMotion(o))
            case "pop": return .pop
            default: return nil
            }
        }
    }
}

/// What moves a drawing's group (docs/weft-ir.md, "Drawings"): `id`, which names it for
/// when it first showed and what it eased from; its animation, entrance and transition;
/// and its transform, about `origin`, in the space its ops are in, its moves in that
/// space's units.
struct WMotion: Equatable, Sendable {
    var id: String
    var anim: WAnim?
    var enter: WEnter?
    var tr: WTr?
    var tf: WTf
    var origin: [Double]

    init?(_ o: JSON) {
        anim = WAnim(o["anim"])
        enter = WEnter(o["enter"])
        tr = WTr(o["tr"])
        let t = WTf(o["tf"])
        if anim == nil && enter == nil && tr == nil && t == nil { return nil }
        tf = t ?? WTf()
        // A drawing's moves are numbers in its own units.
        tf.tx = [o["tf"]["tx"].double ?? 0, 0]
        tf.ty = [o["tf"]["ty"].double ?? 0, 0]
        id = o["id"].text
        origin = pairOrOne(o["origin"]) ?? [0, 0]
    }
}

struct WDraw: Equatable, Sendable {
    var vb: [Double]
    var fill: Bool
    var ops: [WOp]
    var icon: Bool
    var size: Double?
    /// An icon's Lucide name, which the iPhone draws as the system's symbol for it where
    /// it has one.
    var name = ""

    /// Whether a group in it moves, so it's drawn as it is each frame.
    var moves: Bool {
        ops.contains { if case .push(_, _, _, _, let m) = $0 { return m != nil } else { return false } }
    }
}

// MARK: Charts

struct WTick: Equatable, Sendable {
    var at: Double
    var label: String
}

/// A chart, worked out by the instance to fractions of its plot.
struct WChart: Equatable, Sendable {
    var kind: String
    var series: [WSeries]
    var x: [WTick]
    var y: [WTick]
    var xLabels: Bool
    var yLabels: Bool
    var grid: String
    var legend: String
    var legendItems: [WLegend]
    var goal: WTick?
    var tips: [WTip]
    var hole: Double
    /// Each tip's own x, as the data has it, which a tap or a pinch sends.
    var keys: [JSON] = []
    /// What a tap on a bar, a slice or a point does, and the tip picked now.
    var pick: WChartTo?
    var picked: Int?
    /// What a pinch across it does, and whether it's zoomed to a range (a Reset).
    var brush: WChartTo?
    var ranged = false

    private static func ticks(_ v: JSON) -> ([WTick], Bool) {
        guard case .object = v else { return ([], false) }
        return (v["ticks"].array.map { WTick(at: $0["at"].double ?? 0, label: $0["label"].text) }, v["labels"].bool != false)
    }

    /// The chart, or none past its limits.
    init?(_ v: JSON) {
        kind = v["kind"].text
        let s = v["series"].array
        if s.count > Weft.mostSeries { return nil }
        series = s.map(WSeries.init)
        if series.contains(where: { $0.count > Weft.mostPoints }) { return nil }
        (x, xLabels) = Self.ticks(v["x"])
        (y, yLabels) = Self.ticks(v["y"])
        grid = v["grid"].text
        legend = v["legend"].text
        legendItems = v["legend_items"].array.compactMap { l in WColor(l["color"]).map { WLegend(name: l["name"].text, color: $0) } }
        if let at = v["goal"]["at"].double { goal = WTick(at: at, label: v["goal"]["label"].text) }
        tips = v["tips"].array.map { WTip(at: $0["at"].double, title: $0["title"].text, values: $0["values"].array.map(\.text)) }
        hole = v["hole"].double ?? 0
        keys = Array(v["keys"].array.prefix(Weft.mostPoints))
        pick = WChartTo(v["pick"])
        picked = v["picked"].double.map { Int($0) }
        brush = WChartTo(v["brush"])
        if case .object = v["range"] { ranged = true }
    }

    var round: Bool { kind == "pie" || kind == "donut" }
}

/// Where a chart's tap or pinch goes (docs/weft-ir.md, "Charts"): a filter on the view's
/// data by `name.field`, its own range by its id, or its logic's handler.
enum WChartTo: Equatable, Sendable {
    case filter(String)
    case own
    case on(String)

    init?(_ v: JSON) {
        guard case .object = v else { return nil }
        if let h = v["on"].string, !h.isEmpty {
            self = .on(h)
        } else if let f = v["filter"].string, !f.isEmpty {
            self = .filter(f)
        } else {
            self = .own
        }
    }
}

/// A drawing or a picture the person zooms (docs/weft-ir.md, "Zoom"): its least and most
/// scale, and the handler that hears the part on show, for its logic.
struct WZooms: Equatable, Sendable {
    var min: Double
    var max: Double
    var on: String?

    init?(_ v: JSON) {
        let z = v["zoom"].array.compactMap(\.double)
        guard z.count >= 2 else { return nil }
        (min, max) = (z[0], z[1])
        on = v["on_zoom"].string.flatMap { $0.isEmpty ? nil : $0 }
    }
}

struct WLegend: Equatable, Sendable {
    var name: String
    var color: WColor
}

struct WSeries: Equatable, Sendable {
    var name: String
    var color: WColor?
    var mark: String
    var smooth: Bool
    var step: Bool
    var points: [[Double]]
    var bars: [[Double]]
    var slices: [[Double]]
    var cells: [[Double]]
    var colors: [WColor]
    var labels: [String]

    init(_ s: JSON) {
        func rows(_ k: String, _ n: Int) -> [[Double]] {
            s[k].array.map { p in
                let a = p.array.map { $0.double ?? 0 }
                return (0..<n).map { $0 < a.count ? a[$0] : 0 }
            }
        }
        name = s["name"].text
        color = WColor(s["color"])
        mark = s["mark"].text
        smooth = s["curve"].string == "smooth"
        step = s["curve"].string == "step"
        points = rows("points", 3)
        bars = rows("bars", 4)
        slices = rows("slices", 2)
        cells = rows("cells", 5)
        colors = s["colors"].array.compactMap(WColor.init)
        labels = s["labels"].array.map(\.text)
    }

    var count: Int { points.count + bars.count + slices.count + cells.count }
}

struct WTip: Equatable, Sendable {
    var at: Double?
    var title: String
    var values: [String]
}

// MARK: Nodes

/// A table's cell, with what's in it.
struct WCell: Equatable, Sendable {
    var c: [WNode]
    var s: WStyle
    var span: Int
    var rowspan: Int
    var head: Bool
    var align: String?
    /// A head cell's column, which a press sorts its table by.
    var sort: String?
}

struct WRow: Equatable, Sendable {
    var cells: [WCell]
    var head: Bool
}

struct WImg: Equatable, Sendable {
    var file: String
    var url: String
    var iw: Double?
    var ih: Double?
    var alt: String
    var fit: String
}

/// A sound or a video, the person's file, played with loom's own player (docs/weft-ir.md,
/// "Audio and video"): `file` and a video's `poster` by SHA-256, empty where the instance
/// couldn't keep it, and the file's own name, which the app keeps it by.
struct WMedia: Equatable, Sendable {
    var video: Bool
    var file: String
    var name: String
    var poster: String
    var looped: Bool
    /// A video's bar under its picture.
    var controls: Bool
    /// A video that plays muted by itself while it's on screen.
    var autoplay: Bool
    /// How the picture fills its box: `contain`, `cover` or `fill`.
    var fit: String
    /// A video's picture's width over its height.
    var aspect: Double

    init(_ v: JSON) {
        video = v["kind"].string == "video"
        file = v["file"].text
        name = v["name"].text
        poster = v["poster"].text
        looped = v["loop"].bool == true
        controls = v["controls"].bool != false
        autoplay = v["autoplay"].bool == true
        fit = ["cover", "fill"].contains(v["fit"].text) ? v["fit"].text : "contain"
        let a = v["aspect"].double ?? 16.0 / 9.0
        aspect = a.isFinite && a > 0.05 && a < 20 ? a : 16.0 / 9.0
    }
}

struct WInput: Equatable, Sendable {
    var kind: String
    var name: String
    var value: String
    var placeholder: String
    var min: Double?
    var max: Double?
    var step: Double?
    var rows: Int
    /// A file field's (docs/weft-ir.md, "Files"): the kinds it takes (`image/*,.csv`),
    /// whether more than one, and the files it holds, `{file, name, mime, size, w, h}`.
    var accept = ""
    var multiple = false
    var files: [JSON] = []
    /// A date's `min` and `max` as ISO writes them, and whether it picks two days, the
    /// range's `from` and `to` (docs/weft-ir.md, "Pressing").
    var least = ""
    var most = ""
    var span = false
    var from = ""
    var to = ""
    /// A check box's words, beside it (`label`), which tick it too.
    var runs: [WRun] = []
}

/// What a table the person changes does with a change (docs/weft-ir.md, "Tables"): its
/// logic's handler hears it, or else the view's `rows` action writes it.
struct WTableEdit: Equatable, Sendable {
    var handler: String?
}

/// A cell's field: the row it changes, by its `id` (null in the row that adds one), and
/// the column; or the × that deletes the row.
struct WEdit: Equatable, Sendable {
    var row: JSON
    var field: String
    var delete: Bool

    init?(_ v: JSON) {
        guard case .object = v else { return nil }
        row = v["row"]
        field = v["field"].text
        delete = v["delete"].bool == true
        if field.isEmpty && !delete { return nil }
    }
}

/// What a box takes dropped on it, or picked with a tap of it (docs/weft-ir.md,
/// "Files"): the kinds, whether more than one, and where they go.
struct WDrop: Equatable, Sendable {
    var accept: String
    var multiple: Bool
    var to: WFilesTo

    init?(_ v: JSON) {
        // A drop of a group takes what's dragged in the view, not files.
        guard case .object = v, v["group"].isNull else { return nil }
        if let h = v["on"].string, !h.isEmpty {
            to = .handler(h)
        } else if let a = v["press"]["action"].string, !a.isEmpty {
            to = .action(a, v["press"]["value"])
        } else {
            return nil
        }
        accept = v["accept"].text
        multiple = v["multiple"].bool != false
    }
}

/// Where a sortable box's new order goes once it's let go (docs/weft-ir.md,
/// "Dragging"): its logic's handler, or the instance, which writes its table's rows.
enum WSortTo: Equatable, Sendable {
    case handler(String)
    case rows

    init?(_ v: JSON) {
        if let h = v["on"].string, !h.isEmpty {
            self = .handler(h)
        } else if case .object = v["write"] {
            self = .rows
        } else {
            return nil
        }
    }

    /// The act for its children's new order, from place `from` to place `to`.
    func act(_ box: String, from: Int, to: Int) -> WAct {
        let value: JSON = ["from": JSON(from), "to": JSON(to)]
        switch self {
        case .handler(let h): return .event(box, h, value)
        case .rows: return WAct(action: "rows", value: value, node: box)
        }
    }
}

/// A box that takes what's dragged of its group: its logic's handler hears it, or the
/// instance does the box's action with it.
struct WTakes: Equatable, Sendable {
    var group: String
    var handler: String?
    var action: String?

    init?(_ v: JSON) {
        guard let g = v["group"].string, !g.isEmpty else { return nil }
        group = g
        if let h = v["on"].string, !h.isEmpty {
            handler = h
        } else if let a = v["press"]["action"].string, !a.isEmpty {
            action = a
        } else {
            return nil
        }
    }

    /// The act for node `dragged` let go on box `box`.
    func act(_ box: String, dragged: String) -> WAct? {
        let value: JSON = ["drag": JSON(dragged)]
        if let handler { return .event(box, handler, value) }
        if let action { return WAct(action: action, value: value, node: box) }
        return nil
    }
}

/// Where a view's files go once they're up (docs/weft-spec.md, "Files"), as
/// desktop/src/weft/mod.rs's `FilesTo`: its logic's handler, a field the view keeps,
/// the form the field's in, which sends them with it, or, for a box without a script,
/// one of the view's actions with its value.
enum WFilesTo: Equatable, Sendable {
    case handler(String)
    case keep(String)
    case form
    case action(String, JSON)

    /// As the app is told it, with a pick: `{handler}`, `{keep}`, `{form}` or
    /// `{action, value}`.
    var json: JSON {
        switch self {
        case .handler(let h): return ["handler": JSON(h)]
        case .keep(let k): return ["keep": JSON(k)]
        case .form: return ["form": .bool(true)]
        case .action(let a, let v): return ["action": JSON(a), "value": v]
        }
    }

    init?(_ v: JSON) {
        if let h = v["handler"].string, !h.isEmpty {
            self = .handler(h)
        } else if let k = v["keep"].string, !k.isEmpty {
            self = .keep(k)
        } else if v["form"].bool == true {
            self = .form
        } else if let a = v["action"].string, !a.isEmpty {
            self = .action(a, v["value"])
        } else {
            return nil
        }
    }
}

struct WOption: Equatable, Sendable {
    /// Its value as words, to show and compare.
    var value: String
    var label: String
    /// Its value as it came, a number or words, which a handler is sent.
    var raw: JSON
}

struct WSelect: Equatable, Sendable {
    var name: String
    var value: String
    var options: [WOption]
    var segmented: Bool
    /// Round marks, one under the other; or check boxes, whose value is a list.
    var radio = false
    var checks = false
    /// The options ticked, for check boxes.
    var many: [String] = []
}

/// What a node is, with what's its own.
enum WKind: Equatable, Sendable {
    case box(heading: Int, role: String, form: WForm?)
    case text([WRun], heading: Int)
    case img(WImg)
    case draw(WDraw)
    case chart(WChart)
    case table(cols: Int, rows: [WRow], sticky: Bool, mins: [Double], edit: WTableEdit? = nil)
    case input(WInput)
    case select(WSelect)
    case toggle(name: String, value: Bool, runs: [WRun])
    case tabs(titles: [String], picked: Int)
    case details(open: Bool, summary: [WRun])
    case progress(Double, WColor?)
    case ring(value: Double, size: Double, width: Double, color: WColor?)
    case md(String)
    case code(String, lang: String)
    /// A box of particles the app moves itself: its `burst` as words, a burst coming
    /// when it changes, and how far past its box they may fly.
    case particles(WEmit, burst: String?, spill: Double)
    /// An `<audio>` or a `<video>`, with its player.
    case media(WMedia)
    /// A map, drawn with MapKit (WeftMap.swift).
    case map(WMap)
    /// A web page in a view, which isn't on yet: drawn as its box.
    case web
    /// Part of the view in the system's sheet while it's open: by a press naming it, or
    /// `open` from logic, with the handler its closing goes to.
    case sheet(name: String?, title: String, open: Bool?, close: String?)
    /// What this app doesn't know.
    case other
}

/// A style under a variant, by the variant's name (`pressed`, `dark+hover`).
struct WVariant: Equatable, Sendable {
    var name: String
    var s: WStyle
}

struct WNode: Equatable, Sendable, Identifiable {
    var id: String
    var kind: WKind
    var s: WStyle
    var v: [WVariant]
    var c: [WNode]
    var tip: String?
    var press: WPress?
    /// A field's handler, which hears its new value as it changes.
    var on: String?
    /// The data a `select`, `segmented` or search field filters, as `name.field`.
    var filter: String?
    /// The name a field of a view with `keep` is kept by (docs/weft-ir.md): its new value
    /// goes to the instance, which keeps it for every device.
    var keep: String?
    /// What a screen reader says.
    var label: String?
    /// A field locked, as an answered view has it (docs/weft-ir.md): it shows its value
    /// and takes no input.
    var disabled = false
    /// Its pointer handlers, for its logic.
    var ptr: WPtr?
    /// Its key handlers, for its logic.
    var keys: WKeys?
    /// The particles node a press of it bursts, at once (`fx.burst`).
    var burst: String?
    /// The sequencer and step it lights, with `current`, and a press's own sound and haptic.
    var step: WStep?
    var fx: WPressFx?
    /// What it takes dropped on it, or picked with a tap of it, a box's.
    var drop: WDrop?
    /// What it changes in a table's cell, or the row it deletes.
    var edit: WEdit?
    /// Its menu, by its press or a long press on it.
    var menu: WMenu?
    /// How far a drawing or a picture zooms, and what hears the part on show.
    var zoom: WZooms?
    /// What dragging does (docs/weft-ir.md, "Dragging"): a box's children dragged into a
    /// new order, the group it's dragged to a box of, and the group a box takes.
    var sort: WSortTo?
    var drag: String?
    var takes: WTakes?

    /// A tree as the instance sent it, or none past the limits (docs/weft-ir.md,
    /// "Limits"), when the app says "This view couldn't be drawn".
    static func read(_ v: JSON) -> WNode? {
        var count = 0
        var pictures = 0
        return of(v, depth: 0, count: &count, pictures: &pictures)
    }

    private static func of(_ v: JSON, depth: Int, count: inout Int, pictures: inout Int) -> WNode? {
        count += 1
        if count > Weft.mostNodes || depth > Weft.mostDepth { return nil }
        func kids(_ v: JSON, count: inout Int, pictures: inout Int) -> [WNode]? {
            var out: [WNode] = []
            for c in v.array {
                guard let n = of(c, depth: depth + 1, count: &count, pictures: &pictures) else { return nil }
                out.append(n)
            }
            return out
        }
        guard let c = kids(v["c"], count: &count, pictures: &pictures) else { return nil }
        let kind: WKind
        switch v["t"].string ?? "box" {
        case "box":
            var form: WForm?
            if let press = WPress(v["form"]) {
                var fields: [WField] = []
                for k in c { k.fields(&fields) }
                form = WForm(node: v["id"].text, press: press, fields: fields)
            }
            kind = .box(heading: v["heading"].int ?? 0, role: v["role"].text, form: form)
        case "text":
            kind = .text(WRun.all(v["runs"]), heading: v["heading"].int ?? 0)
        case "img":
            pictures += 1
            if pictures > Weft.mostPictures { return nil }
            kind = .img(WImg(file: v["file"].text, url: v["url"].text, iw: v["iw"].double, ih: v["ih"].double, alt: v["alt"].text, fit: v["fit"].string ?? "cover"))
        case "icon":
            guard let ops = WOp.all(v["ops"]) else { return nil }
            kind = .draw(WDraw(vb: [0, 0, 24, 24], fill: false, ops: ops, icon: true, size: v["size"].double, name: v["name"].text))
        case "draw":
            guard let ops = WOp.all(v["ops"]) else { return nil }
            let vb = v["vb"].array.compactMap(\.double)
            kind = .draw(WDraw(vb: vb.count == 4 ? vb : [0, 0, 100, 100], fill: v["fit"].string == "fill", ops: ops, icon: false, size: nil))
        case "chart":
            guard let ch = WChart(v) else { return nil }
            kind = .chart(ch)
        case "table":
            var rows: [WRow] = []
            for r in v["rows"].array {
                var cells: [WCell] = []
                for cell in r["cells"].array {
                    guard let ck = kids(cell["c"], count: &count, pictures: &pictures) else { return nil }
                    cells.append(WCell(c: ck, s: WStyle(cell["s"]), span: max(cell["span"].int ?? 1, 1), rowspan: max(cell["rowspan"].int ?? 1, 1), head: cell["head"].bool == true || r["head"].bool == true, align: cell["align"].string, sort: cell["sort"].string.flatMap { $0.isEmpty ? nil : $0 }))
                }
                rows.append(WRow(cells: cells, head: r["head"].bool == true))
            }
            // Each column's least width, when it scrolls sideways once they don't fit.
            let mins = v["scroll"].string == "x" ? v["mins"].array.map { max($0.double ?? 0, 0) } : []
            var edit: WTableEdit?
            if case .object = v["edit"] { edit = WTableEdit(handler: v["edit"]["handler"].string) }
            kind = .table(cols: max(v["cols"].int ?? 1, 1), rows: rows, sticky: v["sticky"].bool == true, mins: mins, edit: edit)
        case "input":
            let k = v["kind"].string ?? "text"
            let span = v["range"].bool == true
            // A file field's value is its files, not words, and a date range's its two ends.
            let files = k == "file" ? v["value"].array.filter { !$0["file"].text.isEmpty } : []
            kind = .input(WInput(kind: k, name: v["name"].text, value: k == "file" || span ? "" : plain(v["value"]), placeholder: v["placeholder"].text, min: v["min"].double, max: v["max"].double, step: v["step"].double, rows: max(v["rows"].int ?? 3, 1),
                                 accept: v["accept"].text, multiple: v["multiple"].bool == true, files: files,
                                 least: v["min"].string ?? "", most: v["max"].string ?? "", span: span, from: v["value"]["from"].text, to: v["value"]["to"].text, runs: WRun.all(v["runs"])))
        case "select":
            let options = v["options"].array.map { WOption(value: plain($0["value"]), label: $0["label"].string ?? plain($0["value"]), raw: $0["value"]) }
            let style = v["style"].string
            kind = .select(WSelect(name: v["name"].text, value: style == "checks" ? "" : plain(v["value"]), options: options, segmented: style == "segmented",
                                   radio: style == "radio", checks: style == "checks", many: v["value"].array.map(plain)))
        case "toggle":
            kind = .toggle(name: v["name"].text, value: v["value"].bool == true, runs: WRun.all(v["runs"]))
        case "tabs":
            kind = .tabs(titles: v["titles"].array.map(\.text), picked: max(v["picked"].int ?? 0, 0))
        case "details":
            kind = .details(open: v["open"].bool == true, summary: WRun.all(v["summary"]))
        case "progress":
            kind = .progress(min(max(v["value"].double ?? 0, 0), 1), WColor(v["color"]))
        case "ring":
            kind = .ring(value: min(max(v["value"].double ?? 0, 0), 1), size: v["size"].double ?? 64, width: v["width"].double ?? 6, color: WColor(v["color"]))
        case "md":
            kind = .md(v["text"].text)
        case "code":
            kind = .code(v["text"].text, lang: v["lang"].text)
        case "particles":
            kind = .particles(WEmit(v["emit"]), burst: v["burst"].isNull ? nil : plain(v["burst"]), spill: min(max(v["spill"].double ?? 0, 0), WEmit.spillMost))
        case "media":
            kind = .media(WMedia(v))
        case "map":
            kind = .map(WMap(v))
        case "web":
            kind = .web
        case "sheet":
            kind = .sheet(name: v["name"].string.flatMap { $0.isEmpty ? nil : $0 }, title: v["title"].text, open: v["open"].bool, close: v["close"].string.flatMap { $0.isEmpty ? nil : $0 })
        default:
            kind = .other
        }
        var variants: [WVariant] = []
        if case .object(let o) = v["v"] {
            for k in o.keys.sorted(by: variantOrder) { variants.append(WVariant(name: k, s: WStyle(o[k] ?? .null))) }
        }
        return WNode(id: v["id"].text, kind: kind, s: WStyle(v["s"]), v: variants, c: c, tip: v["tip"].string, press: WPress(v["press"]),
                     on: v["on"].string.flatMap { $0.isEmpty ? nil : $0 }, filter: v["filter"].string.flatMap { $0.isEmpty ? nil : $0 },
                     keep: v["keep"].string.flatMap { $0.isEmpty ? nil : $0 }, label: v["label"].string,
                     disabled: v["disabled"].bool == true, ptr: WPtr(v["ptr"]), keys: WKeys(v["keys"]),
                     burst: v["fx"]["burst"].string.flatMap { $0.isEmpty ? nil : $0 }, step: WStep(v["step"]), fx: WPressFx(v["fx"]), drop: WDrop(v["drop"]),
                     edit: WEdit(v["edit"]), menu: WMenu(v["menu"]), zoom: WZooms(v), sort: WSortTo(v["sort"]),
                     drag: v["drag"]["group"].string.flatMap { $0.isEmpty ? nil : $0 }, takes: WTakes(v["drop"]))
    }

    /// The fields in this node and inside it, in order, for the form it's in.
    func fields(_ out: inout [WField]) {
        switch kind {
        case .input(let i) where !i.name.isEmpty && i.kind == "checkbox": out.append(WField(node: id, name: i.name, start: .bool(i.value == "true")))
        case .input(let i) where !i.name.isEmpty && i.kind == "file": out.append(WField(node: id, name: i.name, start: .array(i.files)))
        case .input(let i) where !i.name.isEmpty && i.span:
            out.append(WField(node: id, name: i.name, start: i.from.isEmpty && i.to.isEmpty ? .null : ["from": JSON(i.from), "to": JSON(i.to)]))
        case .input(let i) where !i.name.isEmpty: out.append(WField(node: id, name: i.name, start: .string(i.value)))
        case .select(let s) where !s.name.isEmpty && s.checks:
            out.append(WField(node: id, name: s.name, start: .array(s.options.filter { s.many.contains($0.value) }.map(\.raw))))
        case .select(let s) where !s.name.isEmpty && s.radio:
            out.append(WField(node: id, name: s.name, start: s.options.first { $0.value == s.value }?.raw ?? .null))
        case .select(let s) where !s.name.isEmpty: out.append(WField(node: id, name: s.name, start: .string(s.value)))
        case .toggle(let name, let value, _) where !name.isEmpty: out.append(WField(node: id, name: name, start: .bool(value)))
        case .table(_, let rows, _, _, _):
            for k in rows.flatMap(\.cells).flatMap(\.c) { k.fields(&out) }
        default: break
        }
        for k in c { k.fields(&out) }
    }

    /// Calls `see` with this node and each inside it, cells' too.
    func walk(_ see: (WNode) -> Void) {
        see(self)
        if case .table(_, let rows, _, _, _) = kind {
            for k in rows.flatMap(\.cells).flatMap(\.c) { k.walk(see) }
        }
        for k in c { k.walk(see) }
    }

    /// The words in it and the nodes in it, as a button's label.
    var words: String {
        var out = ""
        walk { n in
            if case .text(let runs, _) = n.kind { out += runs.map(\.text).joined() }
        }
        return out.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Whether a press on it does something, or a drag from it lifts it: a button, a box
    /// with an action, a sound or particles, pointer handlers, a menu it opens, files it
    /// picks, a cell it changes, something that drags, or a field. The words in it are
    /// then the control's, not words to copy (docs/weft-spec.md, "Selecting and copying").
    var presses: Bool {
        if press != nil || burst != nil || fx != nil || ptr != nil || drop != nil || edit != nil || drag != nil { return true }
        if let m = menu, !m.context { return true }
        switch kind {
        case .input, .select, .toggle: return true
        default: return false
        }
    }

    /// A frame's `ops` (docs/weft-ir.md, "Changes"), applied in order to a tree as it came:
    /// `set` replaces the node with that id and all inside it, `style` its style and
    /// variants, `runs` a text's words, `draw` a drawing's ops.
    static func apply(_ ops: [JSON], to tree: JSON) -> JSON {
        var t = tree
        for op in ops {
            let id = op["id"].text
            t = change(t, id) { n in
                guard case .object(var o) = n else { return n }
                switch op["op"].text {
                case "set": return op["node"]
                case "style":
                    o["s"] = op["s"].isNull ? nil : op["s"]
                    o["v"] = op["v"].isNull ? nil : op["v"]
                case "runs": o["runs"] = op["runs"]
                case "draw": o["ops"] = op["ops"]
                default: break
                }
                return .object(o)
            }
        }
        return t
    }

    private static func change(_ n: JSON, _ id: String, _ f: (JSON) -> JSON) -> JSON {
        guard case .object(var o) = n else { return n }
        if o["id"]?.string == id { return f(n) }
        if case .array(let kids)? = o["c"] { o["c"] = .array(kids.map { change($0, id, f) }) }
        if case .array(let rows)? = o["rows"] {
            o["rows"] = .array(rows.map { r in
                guard case .object(var ro) = r, case .array(let cells)? = ro["cells"] else { return r }
                ro["cells"] = .array(cells.map { cell in
                    guard case .object(var co) = cell, case .array(let ck)? = co["c"] else { return cell }
                    co["c"] = .array(ck.map { change($0, id, f) })
                    return .object(co)
                })
                return .object(ro)
            })
        }
        return .object(o)
    }
}

/// The order variants apply in: `sm`, `md`, `lg`, `dark`, `light`, then the states, and
/// a joined one after its parts (docs/weft-ir.md, "Variants").
private func variantOrder(_ a: String, _ b: String) -> Bool {
    func rank(_ k: String) -> [Int] {
        let order = ["sm", "md", "lg", "dark", "light"]
        let parts = k.split(separator: "+").map(String.init)
        let at = parts.map { order.firstIndex(of: $0) ?? order.count }.max() ?? 0
        return [parts.count, at]
    }
    let (x, y) = (rank(a), rank(b))
    return x != y ? x.lexicographicallyPrecedes(y) : a < b
}

/// A value as words, to compare and to show: a number or a truth as JSON writes it.
func plain(_ v: JSON) -> String {
    switch v {
    case .string(let s): return s
    case .null: return ""
    case .number(let n): return Int(exactly: n).map(String.init) ?? String(n)
    case .bool(let b): return b ? "true" : "false"
    default: return String(decoding: v.encoded, as: UTF8.self)
    }
}

/// What a form that replies sends: its fields as lines, `Name: value`, in order.
func replyLines(_ fields: [(String, JSON)]) -> String {
    fields.map { name, v in
        let said: String
        switch v {
        case .string(let s): said = s
        case .bool(true): said = "yes"
        case .bool(false): said = "no"
        case .null: said = ""
        // A list's picks, "Vegetarian, Nut allergy", a file field's files by name, and a
        // range's two days.
        case .array(let list): said = list.map { item -> String in
            if case .object = item { return item["name"].string ?? "file" }
            return plain(item)
        }.joined(separator: ", ")
        case .object where !v["from"].isNull || !v["to"].isNull: said = "\(v["from"].text) – \(v["to"].text)"
        default: said = plain(v)
        }
        return "\(name): \(said)"
    }.joined(separator: "\n")
}

/// The line under a stopped view, from the words why (docs/weft-spec.md, "Logic").
func stoppedWords(_ why: String) -> String {
    let w = why.trimmingCharacters(in: .whitespacesAndNewlines)
    return w.hasPrefix("This view stopped") ? w : "This view stopped: \(w)"
}

/// What a field of `kind` sends for `text` typed in it: a number for a number or a
/// range, nil while what's typed isn't one yet; the words for the rest.
func typedValue(_ kind: String, _ text: String) -> JSON? {
    if kind != "number" && kind != "range" { return .string(text) }
    let t = text.trimmingCharacters(in: .whitespaces)
    if t.isEmpty { return .null }
    if let i = Int(t) { return JSON(i) }
    guard let d = Double(t), d.isFinite else { return nil }
    return .number(d)
}
