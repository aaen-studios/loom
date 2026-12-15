import Foundation
import Observation

// What the screens show, as the core tells it, the way desktop/src/model.rs does for the
// desktop app. The model keeps no state of its own beyond that: lists come from the
// core's cache (`core.get`), and are fetched again when an event says they changed. Only
// the text of a reply still being written lives here alone, from its deltas, until the
// finished message replaces it.

/// The lists the app asks the core for.
enum CoreList: String, CaseIterable, Sendable {
    case agents, conversations, runs, tools, approvals, outbox, messages, devices, sidebar
}

struct Agent: Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    var color: String
    var program: String
    /// A Loop, a saved strand, "drawn" for its drawing, or "" for an automatic Loop.
    var shape = ""
    /// The one the person drew, as the instance smoothed it, in a box from -1 to 1.
    var drawing: [CGPoint] = []
    /// When it was pinned to the top of the list, and its place where the person
    /// dragged it, if either.
    var pinned: Int?
    var order: Int?
    /// The sidebar folder it's in, if any, and whether it's hidden there.
    var group: String?
    var hidden = false
    /// What the person told it, which the composer's @ picker shows the first line of.
    var instructions = ""
    /// What it's for, in one line: what a group chat's router reads to pick it.
    var forLine = ""
    /// What its program offers to pick, such as its model and effort, and what the
    /// person picked for it, by option id; the rest follow the defaults.
    var options: [ConfigOption] = []
    var config: [String: String] = [:]
    var permission = ""
    /// Whether it's secluded: cut off from what the person's other agents share, and they
    /// from it (docs/agents.md, "Secluded agents"). A lock marks it in the list.
    var isPrivate = false
    /// Whether it runs in a sandbox, as every member's agent does.
    var isolated = false

    /// The points its thread follows, or nil for a Loop.
    var outline: [CGPoint]? {
        if shape == "drawn" { return drawing.count > 1 ? drawing : nil }
        return Tokens.ThreadShape.all[shape]
    }
}

/// Agents as the desktop lists them (model.rs, sort_agents): pinned ones first; within
/// each, where the person dragged them, then the ones not placed yet, as they were made.
func listed(_ agents: [Agent]) -> [Agent] {
    agents.enumerated().sorted { a, b in
        let ka = (a.element.pinned == nil ? 1 : 0, a.element.order ?? Int.max, a.element.pinned ?? 0, a.offset)
        let kb = (b.element.pinned == nil ? 1 : 0, b.element.order ?? Int.max, b.element.pinned ?? 0, b.offset)
        return ka < kb
    }.map(\.element)
}

/// A drawing as the instance keeps it: `[[x, y], ...]`.
func points(_ j: JSON) -> [CGPoint] {
    j.array.compactMap { p in
        let xy = p.array
        guard xy.count == 2, case .number(let x) = xy[0], case .number(let y) = xy[1] else { return nil }
        return CGPoint(x: x, y: y)
    }
}

struct Conversation: Equatable, Sendable {
    var id: String
    var agent: String
    /// Whether it may be the agent's chat: not a task's conversation, the side questions',
    /// a branch, a routine's own thread, another agent's thread with it or a thread an
    /// agent made. Of those, the chat is the one marked `main`.
    var isChat = true
    /// Whether it's its agent's chat with the person (`main`), however new any other is.
    var main = false
    /// For another agent's thread with it (`message_agent`), that agent's id, or
    /// `plugin:ID` for a plugin's panel.
    var askedBy: String?
    /// For a thread an agent made with conversation.create, that agent's id: beside the
    /// chat, never the chat.
    var madeBy: String?
    var title = ""
    /// For a group chat, its room (docs/chat.md, "Group chats"). Never an agent's chat.
    var room: Room?
    /// How full its session's context is, once its program has said.
    var context: ContextFill?
    /// The next message its program suggests, or "" for none (docs/chat.md, "A suggested next
    /// message").
    var suggestion = ""
    /// Where side questions about the agent's chat are asked.
    var side = false
    /// When its newest message is from, and when the newest the person has read there is
    /// from, as the instance keeps it (protocol.md, "Unread"), once they've read one.
    var last = 0
    var read: Int?
    /// When its newest agent's message is from, as the core keeps it: unread while it's
    /// newer than `read`.
    var replied = 0
    /// Its newest message the core has, for the agents list (ListLine.swift).
    var newest: Newest?

    /// Whether it's a thread beside its agent's chat: another agent's, or one an agent made.
    var besideChat: Bool { !main && (askedBy != nil || madeBy != nil) }

    init(id: String, agent: String, isChat: Bool = true, main: Bool = false, askedBy: String? = nil, madeBy: String? = nil, title: String = "") {
        self.id = id
        self.agent = agent
        self.isChat = isChat && askedBy == nil && madeBy == nil
        self.main = main
        self.askedBy = askedBy
        self.madeBy = madeBy
        self.title = title
    }

    init(_ c: JSON) {
        id = c["id"].text
        agent = c["agent"].text
        main = c["main"].bool ?? false
        askedBy = c["asked_by"].string
        madeBy = c["made_by"].string
        title = c["title"].text
        room = c["room"].isNull ? nil : Room(id: id, c["room"])
        isChat = c["task"].isNull && !(c["side"].bool ?? false) && c["branch_of"].isNull && c["routine"].isNull && askedBy == nil && madeBy == nil && room == nil
        context = ContextFill(c["context"])
        suggestion = c["suggestion"].text.trimmingCharacters(in: .whitespacesAndNewlines)
        side = c["side"].bool ?? false
        last = c["last"].int ?? 0
        read = c["read"].int
        replied = c["replied"].int ?? 0
        newest = Newest(c["newest"])
    }
}

/// How full a chat's session context is, as its agent program last said (docs/acp.md, "One
/// endless chat"), as desktop/src/model.rs has it. Its program says only how many tokens
/// are in it of its window, not what they are.
struct ContextFill: Equatable, Sendable {
    var used: Int
    var size: Int
    /// When its program last compacted the session, in Unix ms.
    var compacted: Int?
    /// Whether its program compacts a session when asked, for Compact now.
    var compacts = false
    /// In a group chat, the member whose session it is: the one that answered last.
    var agent: String?
    /// What the chat costs, in tokens: its person's last turn there, and every turn there in
    /// the last 24 hours. 0 for not known.
    var turn = 0
    var day = 0
    /// What fills it, as loom counted each turn (docs/acp.md, "One endless chat"): nil before
    /// a turn of its session was counted.
    var parts: Parts?

    /// What fills a session, in tokens: its tools' output, and its biggest turns, biggest
    /// first.
    struct Parts: Equatable, Sendable {
        var tools: Int
        var turns: [TurnFill]
    }

    /// A turn: the person's message it answered, by its id and first words, what its tools
    /// gave back and the rest it put in, in tokens.
    struct TurnFill: Equatable, Sendable, Identifiable {
        var message: String
        var text: String
        var tools: Int
        var words: Int
        var id: String { message }
        var total: Int { tools + words }
    }

    init(used: Int, size: Int, compacted: Int? = nil, compacts: Bool = false, agent: String? = nil, turn: Int = 0, day: Int = 0, parts: Parts? = nil) {
        self.used = used
        self.size = size
        self.compacted = compacted
        self.compacts = compacts
        self.agent = agent
        self.turn = turn
        self.day = day
        self.parts = parts
    }

    init?(_ x: JSON) {
        guard let size = x["size"].int, size > 0 else { return nil }
        let f = x["fill"]
        let parts = f.isNull ? nil : Parts(tools: f["tools"].int ?? 0, turns: f["turns"].array.map { t in
            TurnFill(message: t["message"].text, text: t["text"].text, tools: t["tools"].int ?? 0, words: t["words"].int ?? 0)
        })
        self.init(used: x["used"].int ?? 0, size: size, compacted: x["compacted"].int, compacts: x["compacts"].bool ?? false, agent: x["agent"].string.flatMap { $0.isEmpty ? nil : $0 }, turn: x["tokens"]["turn"].int ?? 0, day: x["tokens"]["day"].int ?? 0, parts: parts)
    }

    /// The card's split of what fills the session: its tools' output, and the rest, in
    /// tokens. nil before loom counted a turn of it.
    var split: (tools: Int, rest: Int)? {
        guard let parts else { return nil }
        let tools = min(max(parts.tools, 0), max(used, 0))
        return (tools, max(used, 0) - tools)
    }

    /// How much of the bar each of the split's parts fills, from 0 to 1.
    var splitFractions: (tools: Double, rest: Double)? {
        guard let s = split, size > 0 else { return nil }
        let t = min(Double(s.tools) / Double(size), 1)
        return (t, min(Double(s.rest) / Double(size), 1 - t))
    }

    /// A row of the card's turns: how much of its bar its tools' output and the rest fill.
    struct TurnRow: Equatable, Identifiable {
        var turn: TurnFill
        var tools: Double
        var words: Double
        var id: String { turn.message }
    }

    /// The card's turns, biggest first, the biggest filling its row.
    var turnRows: [TurnRow] {
        guard let parts, let most = parts.turns.map(\.total).max(), most > 0 else { return [] }
        return parts.turns.map { TurnRow(turn: $0, tools: Double(max($0.tools, 0)) / Double(most), words: Double(max($0.words, 0)) / Double(most)) }
    }

    var percent: Int { size > 0 ? min(max(used, 0) * 100 / size, 100) : 0 }

    /// How much of the ring is filled, from 0 to 1.
    var fraction: Double { size > 0 ? min(max(Double(used) / Double(size), 0), 1) : 0 }

    /// Quiet, warm from 70%, and red from 90%.
    enum Level { case quiet, warn, bad }
    var level: Level { percent >= 90 ? .bad : percent >= 70 ? .warn : .quiet }

    /// What a screen reader says of the ring.
    var tip: String { "Context \(percent)%, \(amount)" }

    /// Its tokens of its window, beside the card's title: "82k of 200k".
    var amount: String { "\(ContextFill.short(used)) of \(ContextFill.short(size))" }

    /// The card's rows of what the chat costs, a title and its tokens each: "Last turn"
    /// "410k", "Last 24 hours" "6.2M". None that isn't known.
    var costs: [(String, String)] {
        var rows: [(String, String)] = []
        if turn > 0 { rows.append(("Last turn", ContextFill.short(turn))) }
        if day > 0 { rows.append(("Last 24 hours", ContextFill.short(day))) }
        return rows
    }

    /// The card's line over its buttons, at `now` (Unix ms): when the session was last
    /// compacted, if it was.
    func line(now: Int) -> String? {
        guard let at = compacted else { return nil }
        return "Compacted \(ContextFill.ago(now - at))"
    }

    /// A count of tokens as the ring says it: 900, 16k, 182k, 1M, 1.5M.
    static func short(_ n: Int) -> String {
        if n >= 1_000_000 {
            let tenths = (n + 50_000) / 100_000
            return tenths % 10 == 0 ? "\(tenths / 10)M" : "\(tenths / 10).\(tenths % 10)M"
        }
        return n >= 1000 ? "\((n + 500) / 1000)k" : "\(max(n, 0))"
    }

    /// How long ago something was, `ms` before now: "just now", "5 min ago", "2 h ago",
    /// "yesterday", "3 days ago".
    static func ago(_ ms: Int) -> String {
        let minutes = max(ms, 0) / 60_000
        switch minutes {
        case 0: return "just now"
        case ..<60: return "\(minutes) min ago"
        case ..<(24 * 60): return "\(minutes / 60) h ago"
        case ..<(48 * 60): return "yesterday"
        default: return "\(minutes / (24 * 60)) days ago"
        }
    }
}

/// Another agent's thread with an agent, or a thread an agent made beside its chat, as
/// its chat lists it.
struct Ask: Hashable, Identifiable {
    func hash(into h: inout Hasher) { h.combine(id) }

    var id: String
    /// The agent that asks or made it, when it's one of the person's agents still.
    var by: Agent?
    /// "From Casper", by the asking agent's name now, or the thread's own title.
    var label: String
    /// One an agent made (`made_by`), which the person writes in too, rather than another
    /// agent's, which is only read.
    var made = false
}

/// What a view's script copied from a press here (protocol.md, "Views", `view.copy`):
/// words, or a picture, by where its file is once it's fetched.
enum Copied: Equatable, Sendable {
    case text(String)
    case picture(String)
}

/// Where a picture of a view from its menu goes once `view.export` makes it: the
/// clipboard, or Files, where the person picks.
enum ViewOut: Equatable, Sendable {
    case copy
    case save
}

/// A picture of a view to save: where it is here, and the name it's offered under.
struct SavedPicture: Equatable, Sendable {
    let path: String
    let name: String
}

/// Pictures shown big, to page through.
struct Viewing: Identifiable {
    let id = UUID()
    var stack: [FileRef]
    /// For pictures attached in the composer, each page's attachment, which the viewer's
    /// bin takes out of the message with `remove` (LOO-550).
    var attached: [String] = []
    var remove: ((String) -> Void)? = nil
}

/// A file in a message, or one sent: its SHA-256, name, type and size.
struct FileRef: Equatable, Sendable {
    var file: String
    var name: String
    var mime: String
    var size: Int
    /// A picture's width and height in pixels as it shows, as the instance read them from
    /// its header (protocol.md, "Files"); 0 where they aren't known.
    var width: Int
    var height: Int

    init(_ v: JSON) {
        file = v["file"].text
        name = v["name"].text
        mime = v["mime"].text
        size = v["size"].int ?? 0
        width = v["width"].int ?? 0
        height = v["height"].int ?? 0
        picture = PagePicture(v["picture"])
        pictureDark = PagePicture(v["picture_dark"])
    }

    init(file: String, name: String, mime: String, size: Int, width: Int = 0, height: Int = 0) {
        self.file = file
        self.name = name
        self.mime = mime
        self.size = size
        self.width = width
        self.height = height
    }

    /// A picture's size, where the instance said it.
    var shownSize: CGSize? {
        width > 0 && height > 0 ? CGSize(width: width, height: height) : nil
    }

    /// Whether the chat shows it as a picture.
    var isImage: Bool {
        ["image/png", "image/jpeg", "image/gif", "image/webp"].contains(mime)
    }

    /// Whether it's a video loom's player plays in the chat (docs/chat.md, "Videos"): an
    /// MP4, a MOV or an M4V, as a view's `<video>` takes. A WebM is a file.
    var isVideo: Bool {
        ["video/mp4", "video/quicktime", "video/x-m4v"].contains(mime)
    }

    /// The name a video is fetched by: its own, with the end its type says where it has
    /// none of the three, since AVFoundation goes by it.
    var videoName: String {
        let low = name.lowercased()
        if [".mp4", ".mov", ".m4v"].contains(where: { low.hasSuffix($0) }) { return name }
        let end = mime == "video/quicktime" ? "mov" : mime == "video/x-m4v" ? "m4v" : "mp4"
        return "\(name).\(end)"
    }

    /// The id of the view a video sent in a message is drawn as, by its file: what its
    /// player and its sound go by, with the message's id (`WeftAudio.key`).
    static func videoViewID(_ file: String) -> String { "video-\(file)" }

    /// The Weft view a video in the chat is drawn as: one `<video>` (`media` in
    /// docs/weft-ir.md), with loom's own player and its bar, its corners a picture's,
    /// its picture's shape the instance said, or 16:9. It plays once it's tapped, muted
    /// until its volume is (docs/weft-spec.md, "Audio and video"), as on the desktop.
    var videoView: WeftView? {
        let r = JSON.number(Double(Tokens.Radius.bubble))
        var node: [String: JSON] = [
            "t": "media", "id": "video", "kind": "video",
            "file": JSON(file), "name": JSON(videoName), "s": ["r": [r, r, r, r]],
        ]
        if let size = shownSize { node["aspect"] = .number(Double(size.width / size.height)) }
        return WeftView(["id": JSON(FileRef.videoViewID(file)), "v": 2, "tree": .object(node)])
    }

    /// Whether it's a page an agent made (html_render), which the chat shows by its
    /// picture (docs/agents-that-do-things.md, "Pages in the chat").
    var isPage: Bool {
        mime.split(separator: ";").first.map { $0.trimmingCharacters(in: .whitespaces) } == "text/html"
    }

    /// A page's pictures, as its agent's browser took them, in the light and the dark.
    var picture: PagePicture?
    var pictureDark: PagePicture?

    /// The page's picture for the light or the dark: the other one if it has only that.
    func pagePicture(dark: Bool) -> PagePicture? {
        dark ? (pictureDark ?? picture) : (picture ?? pictureDark)
    }
}

/// A picture of a page: its file's SHA-256, and its size in the page's CSS pixels.
struct PagePicture: Equatable, Sendable {
    var file: String
    var width: Int
    var height: Int

    init?(_ v: JSON) {
        file = v["file"].text
        width = v["width"].int ?? 0
        height = v["height"].int ?? 0
        if file.isEmpty || width <= 0 || height <= 0 { return nil }
    }
}

struct PlanEntry: Equatable, Sendable {
    var content: String
    var status: String
}

/// One line of a card: a checklist's item, done or not, or a fact's label and value.
struct CardItem: Equatable, Sendable {
    var text: String
    var value = ""
    var done = false
}

/// A card in a reply (docs/agents-that-do-things.md, "Cards in the chat"): an agent's `show_card` (`choices`,
/// `checklist`, `table`, `progress`, `facts`) or loom's own `sign_in` and `mcp_add`, with
/// the fields its type has.
struct Card: Equatable, Sendable {
    var id: String
    var type: String
    var title: String
    var options: [String] = []
    var items: [CardItem] = []
    var columns: [String] = []
    var rows: [[String]] = []
    var label = ""
    var value = 0.0
    var server = ""
    /// For `mcp_add`: the call `mcp.add_answer` names, the server's address, or the
    /// command and arguments that start it, its settings, how it stands, and a line in
    /// plain words.
    var call = ""
    var url = ""
    var command = ""
    var args: [String] = []
    var settings: [CardSetting] = []
    var state = ""
    var said = ""
    /// Once an added server is ready, the tools it offers.
    var tools: [String] = []
    /// Loom's own cards' server's badge (`shared/badge.calx`).
    var badge: Badge?
    /// For `secret_ask`: the agent that asked, the site, the fields, the names what was
    /// given is kept as, whether the answer is on its way, and what the instance said to
    /// one it refused.
    var agent = ""
    var site = ""
    var fields: [CardField] = []
    var saved: [String] = []
    var sending = false
    var error = ""
    /// For `routine_off` (RoutineOff.swift): the routine, why it's off, and how many
    /// failures turned it off, or none when its agent (`agent`) paused it. Its `state` is
    /// `off`, `on` or `deleted`, and `sending` and `error` are its Turn on's.
    var routine = ""
    var why = ""
    var failures = 0
    /// For `model_fallback` (ModelFallback.swift): the model the chat was on, by name. Its
    /// `state` is `fallback`, `back`, `moved` or `picked`, with `said` once it's done.
    var fromName = ""
    /// For `run_failed` (RunFailed.swift): what the failure was, what the program said
    /// (Details), its program, and its buttons by name. Its `state` is `failed`, or
    /// `retried` once Try again sent the message again; `message`, `sending` and `error`
    /// are its Try again's.
    var failKind = ""
    var details = ""
    var program = ""
    var actions: [String] = []
    /// For `member_backup` (MemberBackup.swift): the group chat, and the program its
    /// member (`agent`, `name`) was on, by value; `fromName` is its name. Its `state` is
    /// `backup`, `back`, `moved`, `removed` or `deleted`, with `said` once it's done.
    var room = ""
    var from = ""
    /// For `draft` (Drafts.swift): the email or message an agent drafted, for the person
    /// to send, edit or reject; `message`, `sending` and `error` are its answer's.
    var draft: Draft?
    /// For `loom_bug` (LoomBug.swift): the bug report an agent drafted for loom's own
    /// repository; `message`, `sending` and `error` are its answer's.
    var bug: LoomBug?
    /// For `spool_connect` (SpoolCard.swift): the Spools entry, its name, the address it's
    /// reached at, the agents it's for and the keys the person types. `server`, `state`,
    /// `said` and `tools` are its server's, and `message`, `sending` and `error` its Sign in's.
    var entry = ""
    var name = ""
    var address = ""
    var agentNames: [String] = []
    var keys: [SpoolKey] = []
    /// And on Composio's: its apps, whether it's a server of the person's own, whether
    /// the server turned its key away, and what its sign-in replaced; with More apps open,
    /// and Remove on its way, from here.
    var apps: [SpoolApp] = []
    var own = false
    var rekey = false
    var leftovers: SpoolLeftovers?
    var moreApps = false
    var tidying = false
    /// For `voice_setup` (Voice.swift): its kind, its engine's tile, its settings and whose
    /// key it needs; `message`, `sending` and `error` are its Add's.
    var voice: VoiceCard?
    /// For `routine` (RoutineCard.swift): the routine an agent made or changed, as the
    /// card shows it.
    var routineCard: RoutineCard?
    /// For `shop_install` and `shop_publish` (Shop.swift): the package to install, or to
    /// publish as it will be. `call`, `state` and `said` are the card's; `message`,
    /// `sending` and `error` its answer's.
    var shopInstall: ShopInstallCard?
    var shopPublish: ShopPublishCard?
    /// For choices, the answer the card keeps once the person has answered (docs/agents-that-do-things.md, "An
    /// answer stays on its card"): the option they picked, or their own words; `sending`
    /// while it's on its way. For choices and forms, when they answered, in ms.
    var chosen: Int?
    var ownAnswer: String?
    var answered: Int?
    /// For `secret_new` (Vault.swift): what an agent asks to be kept, and where it would
    /// use it; `call`, `agent`, `state`, `sending` and `error` are its Save's.
    var ask: SecretAsk?
    /// For `access` (Access.swift): what a tool of loom's lacks, and the device that
    /// answers it; `call`, `agent`, `actions`, `state`, `sending` and `error` are its answer's.
    var access: AccessAsk?
    /// For a form: its fields, the reply it's in (for Send), what's picked on each
    /// choice and toggle so far, and the answers, by label, once they're sent. `sending`
    /// and `error` say while they're on their way, and what the instance said to them.
    var formFields: [FormField] = []
    var message = ""
    var picks: [JSON] = []
    var answers: JSON = .null
    /// That its reply is still being written: its questions don't answer yet, so the
    /// person reads it all first.
    var live = false
    /// That the chat has gone on past its reply: choices no longer answer then, and a
    /// sign-in only waits quietly.
    var passed = false
    /// For a card that signs in, as `mcp.list` says: whom the person is signed in to its
    /// server as once they are (empty when the sign-in didn't say), whether its sign-in
    /// page is open now, and why the last one here didn't finish.
    var signedAs: String?
    var signing = false
    var signInError: String?

    /// Whether its questions (choices and forms) answer now: the chat hasn't gone on,
    /// and its reply is finished.
    var takesAnswers: Bool { !passed && !live }

    /// Whether they will once its reply is finished: the chat hasn't gone on, and it's
    /// still being written. A form placed `here` waits then, rather than reading as
    /// passed by.
    var answersLater: Bool { !passed && live }

    /// Whether it signs in to its server: a sign-in card, or a proposed server that
    /// waits on one.
    var signsIn: Bool {
        type == "sign_in" || (type == "mcp_add" && ["sign_in", "later"].contains(state))
    }

    init?(_ c: JSON) {
        type = c["type"].text
        guard ["choices", "form", "checklist", "table", "progress", "facts", "sign_in", "mcp_add", "secret_ask", "secret_new", "routine_off", "model_fallback", "member_backup", "draft", "spool_connect", "voice_setup", "run_failed", "routine", "shop_install", "shop_publish", "loom_bug", "access"].contains(type) else { return nil }
        access = type == "access" ? AccessAsk(c) : nil
        draft = type == "draft" ? Draft(c) : nil
        bug = type == "loom_bug" ? LoomBug(c) : nil
        routineCard = type == "routine" ? RoutineCard(c) : nil
        shopInstall = type == "shop_install" ? ShopInstallCard(c) : nil
        shopPublish = type == "shop_publish" ? ShopPublishCard(c) : nil
        ask = type == "secret_new" ? SecretAsk(c) : nil
        voice = type == "voice_setup" ? VoiceCard(c) : nil
        entry = c["entry"].text
        name = c["name"].text
        address = c["address"].text
        agentNames = c["agents"].array.map { $0["name"].text }
        keys = type == "spool_connect" ? c["secrets"].array.map { SpoolKey(name: $0["name"].text, label: $0["label"].text, placeholder: $0["placeholder"].text) } : []
        apps = spoolApps(c["apps"])
        own = c["own"].bool ?? false
        rekey = c["rekey"].bool ?? false
        leftovers = SpoolLeftovers(c["leftovers"])
        routine = c["routine"].text
        why = c["why"].text
        fromName = c["from_name"].text
        failKind = type == "run_failed" ? c["kind"].text : ""
        details = c["details"].text
        program = c["program"].text
        actions = c["actions"].array.map(\.text)
        room = c["room"].text
        from = c["from"].text
        failures = c["failures"].int ?? 0
        if type == "form" {
            formFields = c["fields"].array.map {
                FormField(label: $0["label"].text, kind: $0["kind"].text, required: $0["required"].bool ?? false, options: $0["options"].array.map(\.text), placeholder: $0["placeholder"].text, value: $0["value"])
            }
            picks = formFields.map(\.value)
            answers = c["answers"]
        }
        agent = c["agent"].text
        site = c["site"].text
        fields = type == "form" || type == "secret_new" ? [] : c["fields"].array.map {
            CardField(label: $0["label"].text, kind: $0["kind"].text, masked: $0["masked"].bool ?? false, save: $0["save"].text)
        }
        // A secret_new card's `saved` is one name, its `ask`'s.
        saved = type == "secret_new" ? [] : c["saved"].array.map(\.text)
        call = c["call"].text
        url = c["url"].text
        command = c["command"].text
        args = c["args"].array.map(\.text)
        settings = c["settings"].array.map {
            CardSetting(name: $0["name"].text, value: $0["value"].text, secret: $0["secret"].text, have: $0["have"].bool ?? false)
        }
        state = c["state"].text
        said = c["said"].text
        tools = c["tools"].array.map(\.text)
        badge = Badge(c["badge"])
        id = c["id"].text
        title = c["title"].text
        options = c["options"].array.map(\.text)
        items = c["items"].array.map { i in
            type == "facts" ? CardItem(text: i["label"].text, value: i["value"].text) : CardItem(text: i["text"].text, done: i["done"].bool ?? false)
        }
        columns = c["columns"].array.map(\.text)
        rows = c["rows"].array.map { $0.array.map(\.text) }
        label = c["label"].text
        value = min(max(c["value"].double ?? 0, 0), 1)
        server = c["server"].text
        answered = c["answered"].int
        if type == "choices", let said = c["chosen"].string {
            if c["own"].bool == true {
                ownAnswer = said
            } else {
                chosen = options.firstIndex { $0.trimmingCharacters(in: .whitespaces) == said.trimmingCharacters(in: .whitespaces) }
            }
        }
    }

    /// A choices card with its answer: picked, typed, or on its way.
    var choiceAnswered: Bool { type == "choices" && (chosen != nil || ownAnswer != nil) }
}

/// A person's answer on its way to a choices card or a view (`send`'s `answer`): the
/// reply it's in, the card or the view, the words, and whether they typed them.
struct Answering: Equatable, Sendable {
    var message: String
    var card: String
    var view: String
    var text: String
    var typed = false

    /// The answer a send or a `core.queued` frame carries.
    init?(_ f: JSON) {
        guard case .object = f["answer"] else { return nil }
        message = f["answer"]["message"].text
        card = f["answer"]["card"].text
        view = f["answer"]["view"].text
        text = f["text"].text
    }
}

struct Block: Equatable, Sendable {
    var kind: String
    var text: String
    var call: String?
    var file: FileRef?
    var plan: [PlanEntry] = []
    /// The subagent call a tool call, words or a thought sit inside (protocol.md,
    /// "Messages and streaming"): the phone leaves them out of the reply.
    var parent: String?
    var card: Card?
    /// A view the agent showed (docs/weft-ir.md), drawn natively (Weft/).
    var view: WeftView?
    /// The app a reply saved (`app` block, protocol.md "Apps"), whose chip opens it.
    var app: AppChip?
    /// A watch's line, a `loom` message's `update` block (Watches.swift).
    var update: WatchLine?
    /// How a page or a file the agent placed sits among its words (protocol.md, "Where
    /// things go in a reply").
    var fit: Fit = .across
    /// Words that are a piece of the answer, cut around what the agent placed in it.
    var answer = false
    /// Someone else's ask from a chat app, as its line in the agent's chat (ChatApps.swift).
    var chat: ChatLine?
    /// A notice's worker: the one a lead's turn was handed on to, which its line links to.
    var worker: String? = nil

    static func text(_ kind: String, _ text: String) -> Block {
        Block(kind: kind, text: text, call: nil, file: nil)
    }

    static func of(_ b: JSON) -> Block {
        let kind = b["kind"].text
        return Block(
            kind: kind,
            text: b["text"].text,
            call: b["call"].string,
            file: kind == "file" ? FileRef(b) : nil,
            plan: b["entries"].array.map { PlanEntry(content: $0["content"].text, status: $0["status"].text) },
            parent: b["parent"].string,
            card: kind == "card" ? Card(b["card"]) : nil,
            view: kind == "view" ? WeftView(b["view"]) : nil,
            app: kind == "app" ? AppChip(b["app"]) : nil,
            update: kind == "update" ? WatchLine(b) : nil,
            fit: Fit(rawValue: b["fit"].text) ?? .across,
            answer: b["answer"].bool == true,
            chat: kind == "chat" ? ChatLine(b) : nil,
            worker: b["worker"].string
        )
    }
}

/// How a page or a file the agent placed sits among its words (docs/agents-that-do-things.md, "Where things go
/// in a reply"): across the reply, outside them; inside their bubble; or beside them,
/// which on a phone is over them.
enum Fit: String, Equatable, Sendable {
    case across, inside, beside
}

/// A header or environment variable of an MCP server an agent proposed: its text, or the
/// name of one of the person's secrets, and whether they have that secret yet.
struct CardSetting: Equatable, Sendable {
    var name: String
    var value: String
    var secret: String
    var have: Bool

    /// A secret the person types on the card before Add.
    var wanted: Bool { !secret.isEmpty && !have }
}

/// A field the person fills in on a card: what it's for, whether it's hidden as it's
/// typed, and the name it's offered to be kept as among their secrets ("" for none).
struct CardField: Equatable, Sendable {
    var label: String
    var kind: String
    var masked: Bool
    var save: String
}

/// A field of an agent's form: what it asks, its kind (`text`, `choice`, `toggle` or
/// `number`), whether it must be answered, a choice's options, what a text or a number
/// says while it's empty, and what it starts as.
struct FormField: Equatable, Sendable {
    var label: String
    var kind: String
    var required: Bool
    var options: [String]
    var placeholder: String
    var value: JSON

    /// What it starts as, as text in its box: a number as it's written, nothing for null.
    var startText: String {
        switch value {
        case .string(let s): return s
        case .number(let n): return Int(exactly: n).map(String.init) ?? String(n)
        default: return ""
        }
    }
}

/// A form's answers, by label, as desktop/src/model.rs's `form_answers`: from what's
/// typed in its text and number fields (`typed`, one for each field) and what's picked on
/// its choices and toggles (`picks`); or the label of the first required field with
/// nothing in it. An optional field left empty is left out.
func formAnswers(_ fields: [FormField], typed: [String], picks: [JSON]) -> Result<JSON, FormMissing> {
    var out: [String: JSON] = [:]
    for (k, f) in fields.enumerated() {
        let pick = k < picks.count ? picks[k] : .null
        var answer = JSON.null
        switch f.kind {
        case "toggle": answer = .bool(pick.bool ?? false)
        case "choice": if let o = pick.string, !o.isEmpty { answer = .string(o) }
        default:
            let t = k < typed.count ? typed[k].trimmingCharacters(in: .whitespacesAndNewlines) : ""
            if !t.isEmpty { answer = .string(t) }
        }
        if answer.isNull {
            if f.required { return .failure(FormMissing(label: f.label)) }
            continue
        }
        out[f.label] = answer
    }
    return .success(.object(out))
}

/// The required field a form's Send waits on.
struct FormMissing: Error, Equatable {
    var label: String
}

/// How long Allow on a risky question is held before it allows (docs/acp.md, "Permissions"),
/// as the desktop's `HOLD`.
let holdTime: TimeInterval = 1.2

/// Which of a reply's blocks sit inside a subagent call of the same reply, as
/// desktop/src/model.rs's `inside_a_call`: their parent is the call of one of its tool
/// blocks.
func insideACall(_ m: Message) -> [Bool] {
    let calls = Set(m.blocks.filter { $0.kind == "tool" }.compactMap(\.call))
    return m.blocks.map { b in b.parent.map { calls.contains($0) } ?? false }
}

/// How a message in the open chat came to be there, which says whether a long one is cut
/// (`folds`), as desktop/src/model.rs's `Came`.
enum Came: Equatable, Sendable {
    /// There when the chat opened, and read.
    case before
    /// Came while the person was elsewhere, and not read yet.
    case unread
    /// Came, or was written, while the chat is open, or is still being written.
    case live
}

/// Whether a long message is cut after about ten lines, with Show more (docs/chat.md, "Long
/// messages and tables"), as desktop/src/model.rs's `folds`. One that was there and read
/// when its chat opened is; one that came while it's open, or that came while the person
/// was away and isn't read yet, shows whole. `flipped` is whether the person folded or
/// opened it by hand since, which holds while the chat stays open.
func folds(_ came: Came, flipped: Bool) -> Bool {
    (came == .before) != flipped
}

struct Message: Identifiable, Equatable, Sendable {
    var id: String
    var role: String
    var at: Int
    var blocks: [Block]
    /// Still being written, from deltas.
    var live = false
    /// Written here and waiting in the outbox.
    var queued = false
    /// For a message another agent sent (`message_agent`), its name, and its id.
    var from: String?
    var fromAgent: String?
    /// How a reply's turn ended: `done`, or `cancelled`, `failed` or `limit` for one cut
    /// short.
    var status = ""
    /// The Sources list the instance took off the end of a reply's words, shown on a tab
    /// under its bubble.
    var sources: [Source] = []
    /// The pages it links to that the instance has looked up, by address.
    var links: [String: PageLink] = [:]
    /// For a reply, the files it names in code that are in its agent's folder or the shared
    /// one (`mentions`): each path as it wrote it, and the file's name.
    var named: [NamedFile] = []
    /// For a person's message that replies to another, what it replies to.
    var reply: ReplyTo?
    /// Pinned in its conversation (docs/chat.md, "Pinned messages").
    var pinned = false
    /// The emoji on it, in the order they came (docs/chat.md, "Reactions").
    var reactions: [Reaction] = []
    /// For a reply in a group chat, its agent and how it came to it.
    var routed: Routed?
    /// Deleted (docs/chat.md, "Deleting a message"): a mark in its place, with no blocks.
    var deleted = false
    /// The Acta cards it names that the instance has looked up, by id, and those made
    /// from it, in the order they were (docs/chat.md, "Cards in messages").
    var cards: [String: ActaCard] = [:]
    var made: [String] = []
    /// The T3 threads it names or started, in the order its words link them (T3.swift).
    var threads: [ThreadCard] = []
    /// How it came to the open chat, for whether a long one is cut (`Model.shown`).
    var came = Came.before
    /// For a person's message, whether it's their answer to a card or a view in the reply
    /// before it, which that card shows in place of a bubble (docs/agents-that-do-things.md, "An answer stays
    /// on its card").
    var answers = false
    /// Where the person's ask came from on a chat app, and where a reply went back, and
    /// for someone else's message from one, their name (ChatApps.swift).
    var via: Via?
    var sentTo: Via?
    var outside: String?

    var isPerson: Bool { role == "person" }

    /// A source as the tab and its list show it: the title the reply gave, or else the
    /// page's own, or else its site; and its site's icon, if the instance found one.
    func shown(_ s: Source) -> (title: String, site: String, icon: String?) {
        let link = links[s.url]
        let title = [s.title, link?.title ?? "", s.site, s.url]
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .first { !$0.isEmpty } ?? s.url
        return (title, s.site, link?.icon)
    }

    /// A turn that didn't end by itself, which keeps everything it had in view, since
    /// there's no answer to fold its steps under.
    var cutShort: Bool { !live && ["cancelled", "failed", "limit"].contains(status) }

    /// What it says, its text blocks one after another, to copy or select.
    var text: String {
        blocks.filter { $0.kind == "text" && $0.parent == nil && !$0.text.isEmpty }.map(\.text).joined(separator: "\n\n")
    }
}

/// A pinned message, with when it was pinned.
struct Pin: Identifiable, Equatable, Sendable {
    var message: Message
    var at: Int
    var id: String { message.id }
}

/// What a person's message replies to (docs/chat.md, "Replying to a message"), as the instance
/// keeps it with the message, and as the composer's bar shows it while it's written:
/// desktop/src/model.rs's `ReplyTo`.
struct ReplyTo: Equatable, Sendable {
    var message: String
    /// `agent` or `person`.
    var role: String
    /// The agent that said it, for an agent's; the device or agent that sent it, for a person's.
    var agent = ""
    var from = ""
    /// The part selected, or the message's words.
    var text: String
    var part = false
    var ask = false
    var files: [FileRef] = []
    /// The original was deleted since: who said it is kept, and its words are gone.
    var deleted = false

    static func of(_ m: JSON) -> ReplyTo? {
        let r = m["reply"]
        guard !r["message"].text.isEmpty else { return nil }
        return ReplyTo(message: r["message"].text, role: r["role"].text, agent: r["agent"].text, from: r["from"].text, text: r["text"].text, part: r["part"].bool ?? false, ask: r["ask"].bool ?? false, files: r["files"].array.map(FileRef.init), deleted: r["deleted"].bool ?? false)
    }

    /// A reply to `m` in `agent`'s chat: to the part `quote` when one was selected, asking
    /// about it with `ask`. A reply's words are its answer, its last words; a person's, all.
    static func to(_ m: Message, agent: String, quote: String?, ask: Bool) -> ReplyTo {
        let quote = quote?.trimmingCharacters(in: .whitespacesAndNewlines).nilIfEmpty
        let words = m.blocks.filter { $0.kind == "text" && $0.parent == nil }.map { $0.text.trimmingCharacters(in: .whitespacesAndNewlines) }.filter { !$0.isEmpty }
        let text = quote ?? (m.isPerson ? words.joined(separator: "\n") : words.last ?? "")
        return ReplyTo(message: m.id, role: m.role, agent: m.isPerson ? "" : agent, from: m.fromAgent ?? "", text: text, part: quote != nil, ask: ask && quote != nil, files: quote != nil ? [] : m.blocks.compactMap(\.file))
    }

    /// Its words without their Markdown, each line's heading or quote marks taken off, as
    /// the desktop's `spoken` has them.
    var words: String {
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        let plain = String(((try? AttributedString(markdown: text, options: options)) ?? AttributedString(text)).characters)
        return plain.split(separator: "\n", omittingEmptySubsequences: false)
            .map { $0.drop { $0 == "#" || $0 == ">" || $0 == " " } }
            .joined(separator: "\n")
    }

    /// Its first line with something in it.
    var line: String {
        words.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.first { !$0.isEmpty } ?? ""
    }

    /// Its words on one plain line, as the quote over a message shows them, as the
    /// desktop's `one_line`: list marks and rules taken off too, its lines run together
    /// with spaces, and cut at 240 characters with "…".
    var oneLine: String {
        var out: [Substring] = []
        for raw in words.split(separator: "\n") {
            var line = Substring(raw.trimmingCharacters(in: .whitespaces))
            // A rule, or a table's divider, says nothing.
            if line.allSatisfy({ "-=_|: ".contains($0) }) { continue }
            for mark in ["- ", "+ ", "* ", "• "] where line.hasPrefix(mark) {
                line = line.dropFirst(mark.count).drop { $0 == " " }
                break
            }
            for mark in ["[ ] ", "[x] ", "[X] "] where line.hasPrefix(mark) {
                line = line.dropFirst(mark.count).drop { $0 == " " }
                break
            }
            out += line.split { $0.isWhitespace || $0 == "|" }
        }
        let joined = out.joined(separator: " ")
        return joined.count > 240 ? String(joined.prefix(240)) + "…" : joined
    }
}

private extension String {
    var nilIfEmpty: String? { isEmpty ? nil : self }
}

/// One of a reply's sources (docs/chat.md, "Links and sources").
struct Source: Equatable, Sendable {
    var url: String
    /// As the reply wrote it, maybe empty.
    var title: String
    var site: String

    static func of(_ j: JSON) -> Source {
        Source(url: j["url"].text, title: j["title"].text, site: j["site"].text)
    }
}

/// A page a message links to, as the instance looked it up.
struct PageLink: Equatable, Sendable {
    /// The page's own, maybe empty.
    var title: String
    var site: String
    /// Its site's icon, a file to fetch.
    var icon: String?
    /// Its preview picture (its `og:image`), a file to fetch: only for a page pasted in
    /// the composer.
    var image: String? = nil

    static func all(_ j: JSON) -> [String: PageLink] {
        guard case .object(let o) = j else { return [:] }
        return o.mapValues(PageLink.of)
    }

    /// A page as the instance looked it up: `{title, site, icon?, image?}`.
    static func of(_ v: JSON) -> PageLink {
        let file = { (key: String) in v[key].string.flatMap { $0.isEmpty ? nil : $0 } }
        return PageLink(title: v["title"].text, site: v["site"].text, icon: file("icon"), image: file("image"))
    }
}

/// A link pasted in the composer, as it's looked up (`Model.previewLink`).
enum Preview: Equatable, Sendable {
    case loading
    case ready(PageLink)
    /// It couldn't be looked up: it shows as its site.
    case failed
}

/// A message's words with each bare address that was looked up as its page's title,
/// linking to it, as desktop/src/model.rs's `with_link_icons` does. Code stays as it is.
func titledLinks(_ text: String, _ links: [String: PageLink]) -> String {
    guard !links.isEmpty, text.contains("http") else { return text }
    var out: [String] = []
    var fenced = false
    for line in text.components(separatedBy: "\n") {
        let t = line.trimmingCharacters(in: .whitespaces)
        if t.hasPrefix("```") || t.hasPrefix("~~~") {
            fenced.toggle()
            out.append(line)
            continue
        }
        out.append(fenced ? line : titledLine(line, links))
    }
    return out.joined(separator: "\n")
}

/// Whether `c` ends an address in a message's words, as server/links.calx's `url_end`
/// says: a space, `<`, `>`, `"`, a backtick or a backslash. A backslash after an address
/// is an escape, as `\"` in a JSON string, and a link written with it would never close
/// (LOO-598).
func endsAddress(_ c: Character) -> Bool {
    c.isWhitespace || "<>\"`\\".contains(c)
}

/// A page's title as a bare address shows it: at most 60 characters, cut at a word, as
/// desktop/src/model.rs's `short_title`.
func shortTitle(_ title: String) -> String {
    guard title.count > 60 else { return title }
    let cut = String(title.prefix(60))
    let words = cut.range(of: " ", options: .backwards).map { String(cut[..<$0.lowerBound]) } ?? cut
    var end = Substring(words)
    while let last = end.last, " ·-|,:.".contains(last) { end = end.dropLast() }
    return String(end) + "…"
}

private func titledLine(_ line: String, _ links: [String: PageLink]) -> String {
    var out = ""
    var rest = Substring(line)
    while let c = rest.first {
        // An address the person sent as plain text: itself, linking to it, with no title.
        if rest.hasPrefix("<http://") || rest.hasPrefix("<https://"), let end = rest.firstIndex(of: ">") {
            let url = rest[rest.index(after: rest.startIndex)..<end]
            out += "[\(url)](\(url))"
            rest = rest[rest.index(after: end)...]
            continue
        }
        // Inline code and Markdown links stay as written.
        if c == "`" {
            let after = rest.dropFirst()
            guard let end = after.firstIndex(of: "`") else { out += rest; break }
            out += rest[...end]
            rest = after[after.index(after: end)...]
            continue
        }
        if c == "[", let close = rest.range(of: "]("), let end = rest[close.upperBound...].firstIndex(of: ")"), !rest[..<close.lowerBound].contains("\n") {
            out += rest[...end]
            rest = rest[rest.index(after: end)...]
            continue
        }
        if rest.hasPrefix("https://") || rest.hasPrefix("http://") {
            let end = rest.firstIndex(where: endsAddress) ?? rest.endIndex
            var url = rest[..<end]
            while let last = url.last, ".,;:!?)'".contains(last) { url = url.dropLast() }
            if url.isEmpty { url = rest[..<end] }
            if let title = links[String(url)]?.title.trimmingCharacters(in: .whitespaces), !title.isEmpty {
                // A backslash in it stays one, not an escape of what follows it.
                let plain = shortTitle(title).replacingOccurrences(of: "[", with: "").replacingOccurrences(of: "]", with: "").replacingOccurrences(of: "\\", with: "\\\\")
                out += "[\(plain)](\(url))"
            } else {
                out += url
            }
            rest = rest[url.endIndex...]
            continue
        }
        out.append(c)
        rest = rest.dropFirst()
    }
    return out
}

// MARK: Mentions (docs/chat.md, "Mentions")

/// Where a link in a message's words goes, as desktop/src/model.rs's `line_links` tells
/// them apart.
enum LinkTo: Equatable, Sendable {
    /// A page on the web.
    case page
    /// An agent it mentions, by id.
    case agent(String)
    /// A file it mentions, in the agent's folder or the shared one: the agent, and the
    /// path as a reply would name it.
    case file(agent: String, path: String)
    /// A file sent with the message, by its SHA-256.
    case attached(String)
    /// A skill picked from the + menu, by its name.
    case skill(String)
    case other

    init(_ link: String) {
        if link.hasPrefix("http://") || link.hasPrefix("https://") {
            self = .page
        } else if link.hasPrefix("loom:agent/") {
            self = .agent(String(link.dropFirst("loom:agent/".count)))
        } else if link.hasPrefix("loom:file/") {
            let rest = link.dropFirst("loom:file/".count)
            guard let cut = rest.firstIndex(of: "/") else {
                self = .other
                return
            }
            let path = String(rest[rest.index(after: cut)...])
            self = .file(agent: String(rest[..<cut]), path: path.removingPercentEncoding ?? path)
        } else if link.hasPrefix("loom-file:") {
            self = .attached(String(link.dropFirst("loom-file:".count)))
        } else if link.hasPrefix("loom:skill/") {
            self = .skill(String(link.dropFirst("loom:skill/".count)))
        } else {
            self = .other
        }
    }
}

/// Whether a file of this name is a picture, by its type.
func isPicture(_ name: String) -> Bool {
    let lower = name.lowercased()
    return [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".heic", ".svg"].contains { lower.hasSuffix($0) }
}

/// A person's words with each of the message's files marked where it was attached
/// (`[name]`) made a link to it, `loom-file:` and its SHA-256, which the chat opens, as
/// desktop/src/model.rs's `link_files`. A name that can't be a link's words is left as
/// it is.
func linkFiles(_ text: String, _ files: [FileRef]) -> String {
    var out = text
    for f in files where !f.name.isEmpty && !f.name.contains(where: { "[]`\n".contains($0) }) {
        let mark = "[\(f.name)]"
        // Not one that's a link already.
        var from = out.startIndex
        while let r = out.range(of: mark, range: from..<out.endIndex) {
            if out[r.upperBound...].hasPrefix("(") {
                from = r.upperBound
                continue
            }
            out.replaceSubrange(r, with: "\(mark)(loom-file:\(f.file))")
            break
        }
    }
    return out
}

/// A file a reply names in code that's in its agent's folder or the shared one: its path as
/// the reply wrote it, its name, and for a picture, its thumbnail, kept as the person's
/// file once the instance has made it, which the reply shows (docs/chat.md, "Mentions").
struct NamedFile: Equatable, Sendable {
    var path: String
    var name: String
    var size: Int = 0
    var thumb: String? = nil

    /// Its thumbnail as a picture in the chat draws it, a file like any other.
    var picture: FileRef? {
        thumb.map { FileRef(file: $0, name: name, mime: "image/jpeg", size: size) }
    }
}

/// A mention the composer put in: the words it put in the field, and the `loom:` link it
/// goes as.
struct Mention: Equatable, Sendable {
    var words: String
    var link: String
}

/// An agent as a mention: `@Casper`, going as `loom:agent/<id>`.
func agentMention(id: String, name: String) -> Mention {
    Mention(words: "@\(name)", link: "loom:agent/\(id)")
}

/// A file in `agent`'s folder or the shared one as a mention, its path as a reply would
/// name it, escaped where a Markdown link needs it, as desktop/src/model.rs's
/// `file_mention`.
func fileMention(agent: String, path: String, name: String) -> Mention {
    var escaped = ""
    for c in path {
        if " ()%[]<>\\".contains(c) {
            for byte in String(c).utf8 { escaped += String(format: "%%%02X", byte) }
        } else {
            escaped.append(c)
        }
    }
    return Mention(words: name, link: "loom:file/\(agent)/\(escaped)")
}

/// What the person typed with each mention the composer put in that's still there as
/// it was, as the Markdown link it's sent as, as desktop/src/model.rs's
/// `with_mention_links`. Each mention takes the first of its words not taken already.
func withMentionLinks(_ text: String, _ mentions: [Mention]) -> String {
    var taken: [(range: Range<String.Index>, mention: Mention)] = []
    for m in mentions where !m.words.isEmpty {
        var from = text.startIndex
        while let r = text.range(of: m.words, range: from..<text.endIndex) {
            if taken.contains(where: { $0.range.overlaps(r) }) {
                from = r.upperBound
                continue
            }
            taken.append((r, m))
            break
        }
    }
    var out = ""
    var at = text.startIndex
    for t in taken.sorted(by: { $0.range.lowerBound < $1.range.lowerBound }) {
        out += text[at..<t.range.lowerBound]
        let words = t.mention.words.replacingOccurrences(of: "[", with: "").replacingOccurrences(of: "]", with: "")
        out += "[\(words)](\(t.mention.link))"
        at = t.range.upperBound
    }
    out += text[at...]
    return out
}

/// A reply's words with what it mentions as the person's messages have it, as
/// desktop/src/model.rs's `with_reply_mentions`: an agent reads a mention as `@Casper` or
/// `` `notes/hours.md` `` and writes it back that way, so `@` and the name of one of the
/// person's `agents` becomes that agent's link, and a path in code that the reply names
/// (`files`, in `agent`'s folder or the shared one) becomes the file's. The longest name
/// wins. Links and code blocks stay as they are.
func withReplyMentions(_ text: String, agents: [(id: String, name: String)], files: [NamedFile], agent: String) -> String {
    if !text.contains("@") && (files.isEmpty || !text.contains("`")) { return text }
    let names = agents.filter { !$0.name.isEmpty }.sorted { $0.name.count > $1.name.count }
    var lines: [String] = []
    var fenced = false
    for line in text.components(separatedBy: "\n") {
        let trimmed = line.drop(while: { $0 == " " || $0 == "\t" })
        let fence = trimmed.hasPrefix("```") || trimmed.hasPrefix("~~~")
        if fence { fenced.toggle() }
        if fenced || fence {
            lines.append(line)
            continue
        }
        var out = ""
        var rest = Substring(line)
        var before: Character? = nil
        while let c = rest.first {
            // A path in code: the file's link when the reply named a file there.
            if c == "`" {
                let after = rest.dropFirst()
                guard let end = after.firstIndex(of: "`") else {
                    out += rest
                    break
                }
                let inside = String(after[after.startIndex..<end])
                if let f = files.first(where: { $0.path == inside }) {
                    let m = fileMention(agent: agent, path: f.path, name: f.name)
                    out += "[\(m.words.replacingOccurrences(of: "[", with: "").replacingOccurrences(of: "]", with: ""))](\(m.link))"
                } else {
                    out += rest[rest.startIndex...end]
                }
                before = "`"
                rest = rest[rest.index(after: end)...]
                continue
            }
            // A link stays as it is.
            if c == "[", let close = rest.range(of: "]("), let end = rest[close.upperBound...].firstIndex(of: ")"),
               !rest[rest.startIndex..<close.lowerBound].contains("\n") {
                out += rest[rest.startIndex...end]
                before = ")"
                rest = rest[rest.index(after: end)...]
                continue
            }
            // @ and an agent's name, not in the middle of a word or an address.
            if c == "@", before.map({ !$0.isLetter && !$0.isNumber && $0 != "." && $0 != "/" }) ?? true {
                let after = rest.dropFirst()
                if let found = names.first(where: { n in
                    guard after.hasPrefix(n.name) else { return false }
                    let next = after.dropFirst(n.name.count).first
                    return next.map { !$0.isLetter && !$0.isNumber && $0 != "_" } ?? true
                }) {
                    let m = agentMention(id: found.id, name: found.name)
                    out += "[\(m.words.replacingOccurrences(of: "[", with: "").replacingOccurrences(of: "]", with: ""))](\(m.link))"
                    before = found.name.last
                    rest = after.dropFirst(found.name.count)
                    continue
                }
            }
            out.append(c)
            before = c
            rest = rest.dropFirst()
        }
        lines.append(out)
    }
    return lines.joined(separator: "\n")
}

/// The @ being typed at the end of the composer's text, for the picker: how many
/// characters come before it, and what comes after it. Nil unless it starts the text or
/// follows a space, with no space since, as desktop/src/model.rs's `mention_query`.
func mentionQuery(_ text: String) -> (at: Int, query: String)? {
    guard let at = text.lastIndex(of: "@") else { return nil }
    let query = text[text.index(after: at)...]
    if query.contains(where: \.isWhitespace) || query.count > 40 { return nil }
    if let before = text[..<at].last, !(before.isWhitespace || before == "(") { return nil }
    return (text.distance(from: text.startIndex, to: at), String(query))
}

/// A file the composer's @ picker found (`agent.files`): its path as a reply would name
/// it, its name, and its folder, as the picker shows it.
struct FoundFile: Equatable, Sendable {
    var path: String
    var name: String
    var place: String
}

/// One of the @ picker's choices: one of the person's other agents, with the first line
/// of its instructions, or a file.
enum Pick: Equatable, Sendable {
    case agent(Agent, about: String)
    /// In a group chat, @everyone: every member answers, `count` of them.
    case everyone(count: Int)
    case file(FoundFile)
}

/// The id an @everyone mention links to, which the instance takes as every member of
/// the group chat (`loom:agent/everyone`).
let everyoneId = "everyone"

/// What a message's words need to show their links and mentions, as
/// desktop/src/model.rs's `Inline`.
struct Inline: Equatable, Sendable {
    /// Where the small picture before a link is, by its address: its site's icon, or a
    /// picture sent with the message, once it's fetched.
    var icons: [String: String] = [:]
    /// The agents it mentions that are still there, by id.
    var agents: [String: Agent] = [:]
    /// The pictures of the person's own emoji it has, by id, once fetched (docs/chat.md, "Emoji").
    var emoji: [String: String] = [:]
    /// The Acta cards it names, by id, which its words show as pills (Acta.swift).
    var cards: [String: ActaCard] = [:]
}

struct Tool: Equatable, Sendable {
    var call: String
    var run: String
    var title: String
    var status: String?
    /// Its block in the reply, as tool.started says: where a reply still being written
    /// draws it among its words.
    var block: Int?
    /// The subagent call it sits inside, as tool.started says.
    var parent: String? = nil
    /// Its step in plain words, as the instance put it (server/steps.calx): the tool's
    /// name, what it's doing and what it did. Empty from an instance before them.
    var name = ""
    var doing = ""
    var did = ""
    /// Its words came from all the agent said just before it, which the steps leave out.
    var said = false
    /// Its kind of step, for the icon before its words, as the instance put it
    /// (server/steps.calx, `KINDS`): `command`, `script`, `web`, `device`… Empty from an
    /// instance before them.
    var icon = ""
    /// For a message_agent call, who it asked, where, and once answered, the answer
    /// (protocol.md, "Tool calls").
    var asked: Asked? = nil

    /// What it's doing, or its title from an instance before the words.
    var doingWords: String { !doing.isEmpty ? doing : title.isEmpty ? "Using a tool" : title }
    /// What it did, or its title from an instance before the words.
    var didWords: String {
        if status == "done" && !did.isEmpty { return did }
        return title.isEmpty ? (name.isEmpty ? "Tool request" : name) : title
    }
}

/// A message_agent call's message in the other agent's chat with the person, and its
/// answer there, as `asked` on the call says.
struct Asked: Equatable, Sendable {
    /// The agent asked, by id.
    var agent: String
    var conversation: String
    var message: String
    var text: String
    /// `done`, `failed` or `cancelled` once it's answered; nil while it waits or runs.
    var status: String?
    var answer: String

    init?(_ j: JSON) {
        guard case .object = j else { return nil }
        agent = j["agent"].text
        conversation = j["conversation"].text
        message = j["message"].text
        text = j["text"].text
        status = j["status"].string
        answer = j["reply"]["text"].text
    }
}

/// A done turn's fold line: how many steps it took.
func tookSteps(_ n: Int) -> String {
    n == 1 ? "Took 1 step" : "Took \(n) steps"
}

/// How many steps a fold holds: each block of its parts.
func stepCount(_ parts: [Part]) -> Int {
    parts.reduce(0) { n, p in
        switch p {
        case .words(let run), .tools(let run), .pictures(let run), .held(let run): return n + run.count
        case .beside(_, let words): return n + words.count + 1
        case .block: return n + 1
        case .fold(_, _, _, _, let inner): return n + stepCount(inner)
        }
    }
}

/// A reply still being written: its run's tool calls among the blocks the deltas built,
/// as desktop/src/model.rs's `place_tools` does. A delta for a block past the end fills
/// the gap with empty blocks, so each call goes in its gap, at the block tool.started
/// named, and words written after it come after it. A call with no block, from an older
/// instance, or whose place has something else, goes on the end.
func placeTools(_ blocks: inout [Block], _ tools: [Tool]) {
    var have = Set(blocks.compactMap(\.call))
    for t in tools where have.insert(t.call).inserted {
        var b = Block.text("tool", "")
        b.call = t.call
        b.parent = t.parent
        guard let i = t.block, i >= 0 else {
            blocks.append(b)
            continue
        }
        while blocks.count <= i { blocks.append(.text("", "")) }
        let gap = blocks[i]
        if gap.call == nil && gap.file == nil && gap.card == nil && gap.text.isEmpty {
            blocks[i] = b
        } else {
            blocks.append(b)
        }
    }
}

/// One piece of a reply as it's drawn, its blocks named by their place in the message,
/// as desktop/src/model.rs's `Part`.
enum Part: Equatable, Sendable {
    /// Words, with nothing else between them.
    case words([Int])
    /// A run of tool calls.
    case tools([Int])
    /// Anything else on its own: a thought, a plan, a notice, a file or a card.
    case block(Int)
    /// Two or more pictures next to each other, drawn as one fan the viewer opens.
    case pictures([Int])
    /// Words with pages or files placed inside them, in order: one bubble holding them.
    case held([Int])
    /// A page or a file placed beside words, and those words: over them, on a phone.
    case beside(item: Int, words: [Int])
    /// Steps, folded under one quiet line that opens to show them. While the turn runs
    /// (`working`), one holds them all, its line the step it's on, after its kind's icon
    /// when it's a call (`icon`), and it's there even with no steps yet. Once it's done,
    /// each run of steps between its words is one, in its place, saying how many. `nth`
    /// is which of the reply's folds it is, from 0, which keeps it open or shut.
    case fold(words: String, icon: String = "", working: Bool, nth: Int = 0, parts: [Part])

    /// The words in it, as desktop/src/model.rs's `Part::words`.
    func words(_ m: Message) -> [Int] {
        switch self {
        case .words(let run), .beside(_, let run): return run
        case .held(let run): return run.filter { m.blocks[$0].kind == "text" }
        default: return []
        }
    }
}

/// How a reply reads, as a chat does (docs/design.md, "Words in order, steps folded"), as
/// desktop/src/model.rs's `parts` lays it out with every tool call shown, and its thoughts
/// only while the person's prefs show them (`thoughts`). Once its turn is
/// done, its words are the answer, wherever they came, in the order they came: each run
/// of steps between them (its thoughts and tool calls) folds under a line of its own,
/// where it happened. While it works, what it said and did so far are steps, folded
/// under one line that is the latest step. Files, plans, notices and words that ask the
/// person something stay in view. A turn cut short keeps all it had in view, and so does
/// a person's message.
func parts(_ m: Message, tools: [Tool], thoughts: Bool = true, waiting: Set<String> = []) -> [Part] {
    let n = m.blocks.count
    // A subagent's calls and words aren't the reply's: the phone leaves them out.
    let nested = insideACall(m)
    func said(_ i: Int) -> Bool {
        m.blocks[i].kind == "text" && !nested[i] && !m.blocks[i].text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }
    func drawn(_ i: Int) -> Bool {
        let b = m.blocks[i]
        if nested[i] { return false }
        switch b.kind {
        case "text": return said(i)
        // Thoughts only while the person's prefs show them (Settings → Chat → Thoughts).
        case "thought": return thoughts && !b.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        case "plan": return !b.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !b.plan.isEmpty
        case "tool", "notice": return true
        case "file": return b.file != nil
        case "card": return b.card != nil
        // One that can't be drawn says so in its place.
        case "view": return true
        case "app": return b.app != nil
        default: return false
        }
    }
    let all = (0..<n).filter(drawn)
    if m.role != "agent" || m.cutShort { return layOut(m, all) }
    // Words the call after them says as its step (`Tool.said`) aren't the answer's or a
    // step of their own.
    func worded(_ i: Int) -> Bool {
        guard m.blocks[i].kind == "text" else { return false }
        let next = m.blocks[(i + 1)...].first { $0.kind != "thought" && $0.parent == m.blocks[i].parent }
        guard let next, next.kind == "tool" else { return false }
        return tools.first { $0.call == next.call }?.said ?? false
    }
    // Its last words are the answer's even where a call after them said them, so a turn
    // that ends on a call still has words.
    let last = m.live ? nil : (0..<n).reversed().first(where: said)
    // While the turn runs, words that ask only stay once more has come after them, so
    // words still coming don't show and then fold away. Once it's done, its words all do.
    func stays(_ i: Int) -> Bool {
        switch m.blocks[i].kind {
        case "text" where m.live: return asks(m.blocks[i].text) && i + 1 < n
        case "text": return i == last || m.blocks[i].answer || !worded(i)
        case "thought", "tool": return false
        default: return true
        }
    }
    if m.live {
        let kept = all.filter(stays)
        let steps = all.filter { !stays($0) && !worded($0) }
        let (words, icon) = workingLine(m, tools: tools, waiting: waiting)
        return layOut(m, kept) + [.fold(words: words, icon: icon, working: true, parts: layOut(m, steps))]
    }
    // In the order it came: what stays in view, and each run of steps between, folded
    // under its own line.
    var out: [Part] = []
    var kept: [Int] = []
    var steps: [Int] = []
    var folds = 0
    func fold() {
        guard !steps.isEmpty else { return }
        out.append(.fold(words: tookSteps(steps.count), working: false, nth: folds, parts: layOut(m, steps)))
        folds += 1
        steps = []
    }
    for i in all {
        if stays(i) {
            fold()
            kept.append(i)
        } else if !worded(i) {
            out += layOut(m, kept)
            kept = []
            steps.append(i)
        }
    }
    fold()
    return out + layOut(m, kept)
}

/// Where a bubble sits in its group of bubbles from the same sender, one after another:
/// whether one comes just before it and just after it, as desktop/src/model.rs's `Joined`.
struct Joined: Equatable, Sendable {
    var above = false
    var below = false

    /// The bubble at `i` of a group of `n`.
    static func at(_ i: Int, of n: Int) -> Joined {
        Joined(above: i > 0, below: i + 1 < n)
    }
}

/// A bubble's corners, as radii, as desktop/src/model.rs's `corners`: the person's own
/// (`mine`) on the right, an agent's on the left. The corners on the sender's side are
/// small where the bubble joins another, as a messaging app's are; an agent's first is
/// small at the top anyway, its corner by the thread squared off as a speech bubble's tail.
struct Corners: Equatable, Sendable {
    var topLeading: CGFloat
    var topTrailing: CGFloat
    var bottomTrailing: CGFloat
    var bottomLeading: CGFloat
}

extension Corners {
    init(mine: Bool, joined: Joined) {
        let round = Tokens.Radius.bubble, small = Tokens.Radius.bubbleJoined
        let top = joined.above || !mine ? small : round
        let bottom = joined.below ? small : round
        if mine {
            (topLeading, topTrailing, bottomTrailing, bottomLeading) = (round, top, bottom, round)
        } else {
            (topLeading, topTrailing, bottomTrailing, bottomLeading) = (top, round, round, bottom)
        }
    }
}

/// How each message in the chat joins the ones beside it, as desktop/src/model.rs's
/// `person_joins`: the person's messages next to each other, each with words, are one
/// group, and so are those another agent sent with message_agent, each its own sender's.
/// An agent's reply joins only its own bubbles (`parts`).
func personJoins(_ messages: [Message]) -> [Joined] {
    let senders: [String?] = messages.map { m in
        guard m.isPerson, !m.deleted, m.watchLine == nil,
              m.blocks.contains(where: { $0.kind == "text" && !$0.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }) else { return nil }
        // Someone else's from a chat app, each their own (ChatApps.swift).
        if let theirs = m.theirs { return "chat:\(theirs)" }
        return m.fromAgent.map { "agent:\($0)" } ?? "person"
    }
    return senders.indices.map { i in
        guard let me = senders[i] else { return Joined() }
        return Joined(above: i > 0 && senders[i - 1] == me, below: i + 1 < senders.count && senders[i + 1] == me)
    }
}

/// Words that ask the person something, which stay in view though they came mid-turn.
private func asks(_ text: String) -> Bool {
    text.trimmingCharacters(in: .whitespacesAndNewlines).hasSuffix("?")
}

/// The blocks `shown`, in order, with words next to each other as one group, tool calls
/// next to each other as one run, and two or more pictures next to each other as one
/// fan. Words with pages or files placed `inside` them are one bubble holding them all,
/// and one placed `beside` words goes with those after it, or else those before it, as
/// desktop/src/model.rs's `lay_out` (docs/agents-that-do-things.md, "Where things go in a reply").
private func layOut(_ m: Message, _ shown: [Int]) -> [Part] {
    func fit(_ i: Int) -> Fit { m.blocks[i].file == nil && m.blocks[i].view == nil ? .across : m.blocks[i].fit }
    func picture(_ i: Int) -> Bool { fit(i) == .across && m.blocks[i].file?.isImage == true }
    var out: [Part] = []
    for i in shown {
        if fit(i) == .inside {
            switch out.last {
            case .held(let run)?, .words(let run)?: out[out.count - 1] = .held(run + [i])
            default: out.append(.held([i]))
            }
            continue
        }
        if m.blocks[i].kind == "text", case .held(let run)? = out.last {
            out[out.count - 1] = .held(run + [i])
            continue
        }
        if picture(i) {
            if case .pictures(let run)? = out.last {
                out[out.count - 1] = .pictures(run + [i])
                continue
            }
            if case .block(let j)? = out.last, picture(j) {
                out[out.count - 1] = .pictures([j, i])
                continue
            }
        }
        let kind = m.blocks[i].kind
        switch (kind, out.last) {
        case ("text", .words(let run)?):
            out[out.count - 1] = .words(run + [i])
        case ("tool", .tools(let run)?):
            out[out.count - 1] = .tools(run + [i])
        case ("text", _): out.append(.words([i]))
        case ("tool", _): out.append(.tools([i]))
        default: out.append(.block(i))
        }
    }
    // Pages or files inside no words are each on their own, as across.
    let held = out.flatMap { part -> [Part] in
        if case .held(let run) = part, !run.contains(where: { m.blocks[$0].kind == "text" }) {
            return run.map { .block($0) }
        }
        return [part]
    }
    // One beside words goes with those after it, or else before it.
    var placed: [Part] = []
    var k = 0
    while k < held.count {
        let part = held[k]
        k += 1
        guard case .block(let item) = part, fit(item) == .beside else {
            placed.append(part)
            continue
        }
        if k < held.count, case .words(let words) = held[k] {
            placed.append(.beside(item: item, words: words))
            k += 1
        } else if case .words(let words)? = placed.last {
            placed[placed.count - 1] = .beside(item: item, words: words)
        } else {
            placed.append(part)
        }
    }
    return placed
}

/// A person's message's files as they're drawn, above its words, as
/// desktop/src/model.rs's `file_parts`: each on its own, and two or more pictures as one
/// fan, wherever they were among the others.
func fileParts(_ m: Message) -> [Part] {
    let files = m.blocks.indices.filter { m.blocks[$0].file != nil }
    let pictures = files.filter { m.blocks[$0].file?.isImage == true }
    let others = files.filter { m.blocks[$0].file?.isImage != true }
    return layOut(m, pictures) + others.map { .block($0) }
}

/// Where a picture behind the first sits in a fan, at rest, as desktop/src/app.rs's
/// `FanCard` (docs/weft.md, "Pictures"): its picture's place among them, how far its middle is
/// to the side of the first's, as a share of the card's width, its tilt in degrees and
/// its size. The phone has no pointer, so its fan never opens further.
struct FanCard: Equatable, Sendable {
    var picture: Int
    var x: CGFloat
    var tilt: CGFloat
    var scale: CGFloat
}

/// The cards behind the first in a fan of `n` pictures, the ones furthest back first, as
/// desktop/src/app.rs's `fan_cards` lays them out at rest:
/// - two: one behind, tilted to the right;
/// - three: one each side, apart already;
/// - four: tight, the fourth furthest back on the left, the side a reader starts from;
/// - five or more: tight, two each side. Only five are drawn.
///
/// The numbers are the sketch's, in points at the chat's 240-wide card.
func fanCards(_ n: Int) -> [FanCard] {
    func card(_ picture: Int, _ x: CGFloat, _ tilt: CGFloat, _ scale: CGFloat) -> FanCard {
        FanCard(picture: picture, x: x / 240, tilt: tilt, scale: scale)
    }
    switch n {
    case ..<2: return []
    case 2: return [card(1, 24, 6, 0.95)]
    case 3: return [card(1, -27, -7, 0.94), card(2, 27, 7, 0.94)]
    case 4: return [card(3, -20, -8, 0.92), card(1, -12, -4, 0.96), card(2, 12, 4, 0.96)]
    default: return [card(3, -20, -8, 0.92), card(4, 20, 8, 0.92), card(1, -12, -4, 0.96), card(2, 12, 4, 0.96)]
    }
}

/// How far a fan of `n` pictures reaches past its front card, with the tilted corners of
/// the ones behind, as shares of the card's width: to the left, to the right, and above
/// and below it. `aspect` is the card's height over its width. The fan keeps that room,
/// so nothing of it is cut off.
func fanReach(_ n: Int, aspect: CGFloat) -> (left: CGFloat, right: CGFloat, up: CGFloat) {
    var out: (left: CGFloat, right: CGFloat, up: CGFloat) = (0, 0, 0)
    for c in fanCards(n) {
        let t = abs(c.tilt) * .pi / 180
        let half = (c.scale * (cos(t) + aspect * sin(t)) - 1) / 2
        out.left = max(out.left, half - c.x)
        out.right = max(out.right, half + c.x)
        out.up = max(out.up, (c.scale * (sin(t) + aspect * cos(t)) - aspect) / 2)
    }
    return out
}

/// What a fan's corner says, as desktop/src/app.rs's `fan_count`: how many pictures there
/// are, all of them, however many it draws.
func fanCount(_ n: Int) -> String {
    "\(n)"
}

/// A person's words without the marks (`[name]`) of the pictures in a stack where they
/// only list them, as desktop/src/model.rs's `unmark_stacked`: two or more standing
/// together with nothing but spaces between, or one alone on its line. A mark among
/// other words is part of what was said, and stays.
func unmarkStacked(_ text: String, _ stacked: [FileRef]) -> String {
    var left = stacked.filter { !$0.name.isEmpty }.map { "[\($0.name)]" }
    if left.isEmpty { return text }
    var lines: [String] = []
    for line in text.split(separator: "\n", omittingEmptySubsequences: false).map(String.init) {
        // The stacked pictures' marks on this line, each picture's first, in order.
        var marks: [Range<String.Index>] = []
        var from = line.startIndex
        while let open = line[from...].firstIndex(of: "[") {
            if let k = left.firstIndex(where: { line[open...].hasPrefix($0) }) {
                let end = line.index(open, offsetBy: left.remove(at: k).count)
                marks.append(open..<end)
                from = end
            } else {
                from = line.index(after: open)
            }
        }
        // Marks with only spaces between them stand together.
        var runs: [(range: Range<String.Index>, count: Int)] = []
        for mark in marks {
            if let last = runs.last, line[last.range.upperBound..<mark.lowerBound].allSatisfy(\.isWhitespace) {
                runs[runs.count - 1] = (last.range.lowerBound..<mark.upperBound, last.count + 1)
            } else {
                runs.append((mark, 1))
            }
        }
        var out = ""
        var at = line.startIndex
        var cut = false
        for run in runs {
            let alone = line[..<run.range.lowerBound].allSatisfy(\.isWhitespace) && line[run.range.upperBound...].allSatisfy(\.isWhitespace)
            if run.count >= 2 || alone {
                out += line[at..<run.range.lowerBound]
                at = line[run.range.upperBound...].firstIndex { !$0.isWhitespace } ?? line.endIndex
                cut = true
            }
        }
        if !cut {
            lines.append(line)
            continue
        }
        out += line[at...]
        // A line that was only marks goes with them.
        let kept = out.replacingOccurrences(of: "\\s+$", with: "", options: .regularExpression)
        if !kept.isEmpty { lines.append(kept) }
    }
    return lines.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
}

/// The step a running turn is on, in a line, with its kind of step when it's a call (""
/// otherwise): the first line of what it last said, the tool it last called, or that
/// it's thinking.
private func workingLine(_ m: Message, tools: [Tool], waiting: Set<String>) -> (String, String) {
    // While a subagent works, the line is its call, not what it says or does inside.
    let nested = insideACall(m)
    for (i, b) in m.blocks.enumerated().reversed() where !nested[i] {
        switch b.kind {
        case "text":
            if let line = b.text.split(separator: "\n").lazy.map({ $0.trimmingCharacters(in: .whitespaces) }).first(where: { !$0.isEmpty }) {
                return (line.count > 160 ? "\(line.prefix(160))…" : line, "")
            }
        case "tool":
            // A call while it runs; once it has ended, with nothing after it yet, the
            // agent is thinking about what it gave, though no thoughts stream.
            let t = tools.first { $0.call == b.call }
            if let call = b.call, waiting.contains(call) { return ("Waiting for approval", t?.icon ?? "") }
            if let s = t?.status, ["done", "failed", "denied", "cancelled"].contains(s) { return (thinking, "think") }
            return ("\(t?.doingWords ?? "Using a tool")…", t?.icon ?? "")
        case "thought":
            return (thoughtLine(b.text), "think")
        default:
            break
        }
    }
    return (thinking, "think")
}

/// The working line while the agent thinks with nothing to say what about.
private let thinking = "Thinking"

/// What the agent is thinking about, in one short line, from its thoughts as they
/// stream: the newest of the bold headings Claude's summarised thoughts start each part
/// with ("**Checking the CI run**"), or else the first sentence of their newest part,
/// cut at about 60 characters. Never more of the thought than that. As
/// desktop/src/model.rs's `thought_line`.
func thoughtLine(_ text: String) -> String {
    var heading: Substring?
    var part = ""
    for para in text.components(separatedBy: "\n\n").map({ $0.trimmingCharacters(in: .whitespacesAndNewlines) }) where !para.isEmpty {
        part = para
        let first = para.split(separator: "\n", omittingEmptySubsequences: false).first.map { $0.trimmingCharacters(in: .whitespaces) } ?? ""
        if first.hasPrefix("**"), let close = first.dropFirst(2).range(of: "**") {
            let h = first.dropFirst(2)[..<close.lowerBound].trimmingCharacters(in: .whitespaces)
            if !h.isEmpty { heading = Substring(h) }
        }
    }
    var line: String
    if let h = heading {
        line = String(h)
        while let last = line.last, ".:…".contains(last) { line.removeLast() }
    } else {
        let flat = part.split(whereSeparator: \.isWhitespace).joined(separator: " ").replacingOccurrences(of: "**", with: "")
        var end = flat.endIndex
        var i = flat.startIndex
        while i < flat.endIndex {
            let next = flat.index(after: i)
            if ".!?".contains(flat[i]), next == flat.endIndex || flat[next].isWhitespace {
                end = i
                break
            }
            i = next
        }
        line = flat[..<end].trimmingCharacters(in: .whitespaces)
    }
    if line.isEmpty { return thinking }
    let most = 60
    guard line.count > most else { return line }
    // At a word, where there's one in the last third.
    let head = String(line.prefix(most))
    if let space = head.lastIndex(of: " "), head.distance(from: head.startIndex, to: space) > most * 2 / 3 {
        return "\(head[..<space])…"
    }
    return "\(head)…"
}

/// What an approval's card shows of the call, as the core shaped it (core/asks.calx):
/// what kind of call it is, its arguments as labelled lines, how many more there were,
/// the command or script it runs, and everything for Details.
struct Shown: Equatable, Sendable {
    /// One of what a call is given: what it is and its value. A value that was an id the
    /// instance named (LOO-514) is the name, with the `id`, shown on a long press, what
    /// it's the id of (`agent`, `routine`, `conversation`, …), for the mark before it,
    /// and an agent's thread colour.
    struct Line: Equatable, Sendable {
        var label: String
        var value: String
        var id = ""
        var kind = ""
        var color = ""
    }

    /// One tool a call runs: what it does, the service it reaches, a few of its arguments
    /// as chips, and how many more it was given.
    struct Step: Equatable, Sendable {
        var title: String
        var badge: Badge?
        var chips: [Line]
        var more: Int
    }

    /// `script`, `mcp`, `plugin`, `device`, `install`, or empty.
    var what = ""
    var lines: [Line] = []
    var more = 0
    var code = ""
    var raw = ""
    /// What it does in plain words, and where it goes, small ("acta · search").
    var title = ""
    var place = ""
    /// The services it reaches, at most two.
    var badges: [Badge] = []
    /// What loom knows it does (`reads`, `changes`, `deletes`, `runs`) and how the card
    /// says it, or both empty.
    var effect = ""
    var effectWords = ""
    var steps: [Step] = []
    var stepsMore = 0
    /// Why the agent makes the call, in its own words.
    var reason = ""

    /// From the core's `shown`, or, for a question kept before the core shaped them, its
    /// `detail` as it came, for Details.
    init(_ a: JSON) {
        let s = a["shown"]
        guard !s.isNull else {
            switch a["detail"] {
            case .string(let d): raw = d
            case .null: raw = ""
            case let other: raw = other.pretty
            }
            title = a["title"].text
            return
        }
        func lines(_ j: JSON) -> [Line] {
            j.array.map { Line(label: $0["label"].text, value: $0["value"].text, id: $0["id"].text, kind: $0["kind"].text, color: $0["color"].text) }
        }
        what = s["what"].text
        self.lines = lines(s["lines"])
        more = s["more"].int ?? 0
        code = s["code"].text
        raw = s["raw"].text
        title = s["title"].text.isEmpty ? a["title"].text : s["title"].text
        place = s["place"].text
        badges = s["badges"].array.compactMap(Badge.init)
        effect = s["effect"]["kind"].text
        effectWords = s["effect"]["words"].text
        steps = s["steps"].array.map { Step(title: $0["title"].text, badge: Badge($0["badge"]), chips: lines($0["chips"]), more: $0["more"].int ?? 0) }
        stepsMore = s["steps_more"].int ?? 0
        reason = s["reason"].text
    }
}

/// A service's badge on a card (`shared/badge.calx`): its initial on one of the thread
/// colours, by name, or an MCP server's own icon, a file's SHA-256, with the one it gave
/// for a dark background when it gave one.
struct Badge: Equatable, Sendable {
    var name: String
    var initial: String
    var color: String
    var icon: String
    var iconDark: String

    init?(_ j: JSON) {
        name = j["name"].text
        guard !name.isEmpty else { return nil }
        initial = j["initial"].text
        color = j["color"].text
        icon = j["icon"].text
        iconDark = j["icon_dark"].text
    }

    /// The icon it's drawn with in the theme, or "" for its initial.
    func icon(dark: Bool) -> String {
        dark && !iconDark.isEmpty ? iconDark : icon
    }

    /// Every icon it has, for fetching.
    var icons: [String] { [icon, iconDark].filter { !$0.isEmpty } }
}

struct Approval: Identifiable, Equatable, Sendable {
    var call: String
    var run: String
    /// The kind of tool it is, as `tool.started` says: `execute`, `delete`, `other`…
    var kind: String
    var title: String
    var shown: Shown
    var canAlways: Bool
    /// Loom counts it risky: Allow is held, not tapped (`holdTime`).
    var risky = false
    /// Its buttons' words where they aren't Allow and Deny, as `approval.needed` says them.
    var yes: String?
    var no: String?
    /// How the person answered it here, while the instance hasn't said yet.
    var answered: Answer?
    /// For a secret's first use in a place, what it asks (Vault.swift).
    var secret: FirstUse?
    /// For a worker's call, its job and its lead's chat, where the question shows; for a
    /// view's tool call, the view's title and its chat.
    var worker: WorkerOf?
    var id: String { call }

    struct Answer: Equatable, Sendable {
        var allow: Bool
        var always: Bool
    }
}

struct Run: Equatable, Sendable {
    var id: String
    var conversation: String
    var agent: String
    var message: String
    /// A routine's quiet run, or a step of its flow: the chat shows only what its agent
    /// posts, never the run itself.
    var quiet = false
}

/// A routine's prompt that an instance kept in the chat before routines ran quietly
/// (docs/routines.md, "Routines"): stored, but not shown.
/// Now, in Unix ms, as the instance's times are.
func nowMs() -> Int { Int(Date.now.timeIntervalSince1970 * 1000) }

func routinePrompt(_ m: JSON) -> Bool {
    m["role"].text == "person" && m["from"].text.hasPrefix("rt_")
}

struct Device: Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    var kind: String
    /// When it was last connected (Unix ms), or 0 for never or not known.
    var seen: Int = 0
    var online = false
}

/// A device asking to be added to the account (protocol.md, "Adding a device"), with the
/// four digits it shows too.
struct LinkAsk: Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    var kind: String
    var check: String
    var expires: Int
}

/// One of the person's skills, as the + menu lists it.
struct PlusSkill: Equatable, Sendable {
    var name: String
    var description: String
}

/// One of the person's routines, as the + menu lists it: how its last run went
/// (`done`, `quiet`, `failed`, ..., or empty before the first) and when.
struct PlusRoutine: Equatable, Sendable {
    var id: String
    var name: String
    var agent: String
    var status: String
    var at: Int

    /// How its last run went, in words, and whether it went wrong: "Ran 14:05 ✓".
    var went: (String, Bool) {
        let when = When.time(at)
        switch status {
        case "": return ("Not run yet", false)
        case "running": return ("Running now", false)
        case "waiting": return ("Waiting for its chat", false)
        case "done", "quiet": return ("Ran \(when) ✓", false)
        case "skipped": return ("Skipped \(when)", false)
        default: return ("Failed \(when)", true)
        }
    }
}

/// A file sent or received lately in one of the person's chats (`files.recent`).
struct RecentFile: Equatable, Sendable {
    var file: FileRef
    var at: Int
}

/// What a row of the + menu opens.
enum PlusSub: Sendable {
    case recent, skills, routines
}

/// One row of the composer's + menu.
enum PlusRow: Equatable, Sendable {
    case attach
    /// The emoji picker (docs/chat.md, "Emoji").
    case emoji
    case open(PlusSub)
    case file(RecentFile)
    case skill(PlusSkill)
    case routine(PlusRoutine)
    /// A board of the person's Acta, with Acta connected (docs/integrations.md, "Acta beside the chat").
    case boards
    /// The sheet that starts a T3 thread, with T3 connected (docs/integrations.md, "T3 threads").
    case startT3
}

/// A skill picked from the + menu as a mention: its name, going as `loom:skill/<name>`.
func skillMention(_ name: String) -> Mention {
    Mention(words: name, link: "loom:skill/\(name)")
}

/// A file picked to go with the next message.
struct Attachment: Identifiable, Equatable, Sendable {
    var id: String
    var name: String
    /// Where it is on this phone, to show it while it goes up.
    var path: String
    var file: FileRef?
    var error: String?
}

/// What an agent's thread shows.
enum Mood: Sendable {
    case idle, thinking, writing, tool, waiting, failed
}

/// Where the connection to the instance is.
enum Conn: Equatable, Sendable {
    case starting, connecting, live, offline(retryMs: Int), signedOut, updateNeeded
}

private struct Queued: Sendable {
    var cid: String
    var agent: String?
    var conversation: String?
    var text: String
    var files: Int
    /// What it replies to, as the core worked it out.
    var reply: ReplyTo?
    /// The id its message has, once the instance stored it or keeps it in the
    /// conversation's queue while the agent answers (`ack`, with `queued`): it's shown
    /// until that message comes.
    var message: String?

    init(_ q: JSON) {
        cid = q["cid"].text
        agent = q["agent"].string
        conversation = q["conversation"].string
        text = q["text"].text
        files = q["files"].array.count
        reply = ReplyTo.of(q)
    }
}

@MainActor
@Observable
final class Model {
    var conn: Conn = .starting
    var synced = false
    var loginError: String?
    var loggingIn = false
    var agents: [Agent] = [] {
        didSet { agentById = Dictionary(agents.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a }) }
    }
    @ObservationIgnored private var agentById: [String: Agent] = [:]
    /// How the agent list groups them, as the core says.
    var sidebar: [SideSection] = []
    /// An agent or a group chat to put in the folder asked for last, once it's made.
    private var folderFor: String?
    var conversations: [Conversation] = [] {
        didSet { conversationById = Dictionary(conversations.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a }) }
    }
    @ObservationIgnored private var conversationById: [String: Conversation] = [:]
    var runs: [Run] = []
    var tools: [Tool] = [] {
        didSet { toolByCall = Dictionary(tools.map { ($0.call, $0) }, uniquingKeysWith: { a, _ in a }) }
    }
    @ObservationIgnored private var toolByCall: [String: Tool] = [:]
    var approvals: [Approval] = []
    /// Answers given here, by call, until the instance takes them.
    var answering: [String: Approval.Answer] = [:]
    var devices: [Device] = []
    /// The code that adds a device, while Add a device shows one: the QR code's text, the
    /// code to paste on a computer, and when it expires (Unix ms).
    var addCode: (qr: String, text: String, expires: Int)?
    /// The name of the device that joined with it, once one has.
    var joined: String?
    /// Devices asking to be added, until one of the person's devices answers.
    var asks: [LinkAsk] = []
    /// This phone used a code, and waits for a yes on the device that showed it: the
    /// check both show.
    var adding: String?
    /// While it waits: the apps signed in to the account that can say yes, the one that
    /// made the code first, each with whether it's connected now; when the wait ends,
    /// and when it started, for the bar that runs out under the check.
    var askOn: [(name: String, online: Bool)] = []
    var addingUntil: Date?
    var addingSince: Date?
    /// The code of the last sign-in that failed, so the screen can turn to what's left:
    /// `no_device` to the password.
    var loginFailed: String?
    /// Whether the account has a password, as welcome says it, and why the last one
    /// wasn't set.
    var hasPassword: Bool?
    var passwordError: String?
    /// What's new: the releases the person hasn't seen, and the sheet (Model/WhatsNew.swift).
    var whatsNew = WhatsNewState()
    /// Free up space: the server's disk and the images loom no longer needs (Model/Space.swift).
    var space = SpaceState()
    /// Usage counts: what the owner said, the last report and the next (Model/Counts.swift).
    var counts = CountsState()
    /// Commands this server answered `unknown_command` for: an older server, whose
    /// optional settings leave out what needs them (Model/Older.swift).
    var lacking: Set<String> = []
    /// Each agent program's name as people know it ("Claude Agent" for `claude-acp`), by
    /// its name, as `acp.list` gives it.
    var programTitles: [String: String] = [:]
    /// The limits of the person's plan with each program that reports them, by its name,
    /// and what the agent last asked about used (Usage.swift).
    var limits: [String: PlanLimits] = [:]
    var agentUsage: AgentUsage?
    /// The secrets the agent last asked about may use, and the others (Vault.swift).
    var agentSecrets: AgentSecrets?
    /// The agent programs the person has, in the instance's order, for a new agent's brain.
    var programNames: [String] = []
    /// Whether the instance runs sandboxes, as `acp.list` says.
    var sandboxes = false
    /// Whether the instance keeps a secluded agent to its own folder, so an agent can be
    /// made secluded there (LOO-462), as `acp.list` says.
    var canPrivate = false
    private var programsWanted = false
    /// The selected agent's messages, oldest first, with the queued ones last.
    var messages: [Message] = [] {
        didSet {
            var idx: [String: Int] = Dictionary(minimumCapacity: messages.count)
            for (i, m) in messages.enumerated() { idx[m.id] = i }
            messageIndexById = idx
        }
    }
    @ObservationIgnored private var messageIndexById: [String: Int] = [:]
    /// Whether the selected chat's messages have come since it was selected.
    var messagesCame = false
    var moreMessages = false
    /// Whether the selected chat's messages are on their way: none have come yet, or they
    /// came as none while the core fetches them (`more`, then `core.filled`), as for a
    /// chat this phone hasn't opened before (LOO-551).
    var messagesComing: Bool { messages.isEmpty && (!messagesCame || moreMessages) }
    /// How many more of the chat's messages it asks for, to reach one a quote goes to.
    private var messagesMore = 0
    /// Asked for more of them, which haven't come yet.
    private(set) var reaching = false
    /// The message the next message replies to, while it's written.
    var replying: ReplyTo?
    /// Continue in your own chat was tapped in a thread: the agent's composer takes the
    /// cursor once it's on screen.
    var writeNow = false
    /// The message a quote was tapped to go to, until the chat is there.
    var jumpTo: String?
    /// The shown chat's pinned messages, the newest pin first, as far as they've been
    /// loaded; how many it has; whether there are more, and more are being asked for; the
    /// chat they're of; and whether they're to be asked for again (docs/chat.md, "Pinned
    /// messages", desktop/src/model.rs's `pins`).
    var pins: [Pin] = []
    var pinsCount = 0
    private(set) var pinsMore = false
    private(set) var pinsLoading = false
    private var pinsFor: String?
    private var pinsStale = false
    /// The pin last taken off, where it was among the pins, for Undo.
    private(set) var unpinned: (pin: Pin, at: Int)?
    var selected: String?
    /// A thread with the selected agent, another agent's or one an agent made, while it's
    /// shown in its chat's place.
    private(set) var thread: String?
    /// The group chat shown in the chat's place, by its conversation.
    var room: String?
    /// Every agent and group chat in the person's order, as the core gives it
    /// (core/sidebar.calx), for a move to rearrange.
    var sideOrder: [String] = []
    /// New group chat's form: the members and colour picked so far.
    var roomForm = RoomForm()
    /// The room.create sent last, to show the group chat once it's made.
    var makingRoom: MakingRoom?
    /// What a group chat used, as `room.summary` gives it, for its settings.
    var roomUsage: RoomUsage?
    /// How each reply still being written in a group chat came to its agent, by its message.
    var routedLive: [String: Routed] = [:]
    /// This device's id and the account's, from `welcome`.
    var me: (user: String, device: String)?
    /// The messages the agents list's search found (`messages.search`), and the search
    /// they're for, which a newer one takes the place of (LOO-643).
    var hits: [MessageHit] = []
    var hitsFor = ""
    var searchID = ""
    /// The person's username, from `welcome`, kept once heard (an instance before 0.7.4
    /// doesn't say it).
    var username: String?
    /// The instance's address and which instance it is, as `core.conn` says them once
    /// the core knows: the address a loom is listed by, and the id `loom://chat` links and
    /// pushes name it by (core/README.md, `core.conn`).
    var server: String?
    var instance: String?
    /// Something to tell the person, once.
    var notice: String?
    var profileDrafts: [String: AgentProfileDraft] = [:]
    var brainPicker = BrainPickerState()
    var catalogGeneration = 0
    /// What the update bar says: a newer loom on the App Store, or a newer server.
    var storeBar = StoreBar()
    /// Files for the next message.
    var attachments: [Attachment] = []
    /// Files whose piece in the composer was taken out, kept until the message goes in
    /// case an undo puts the piece back (`syncAttachments`).
    var dropped: [Attachment] = []
    /// What's written and not sent in each chat, by `Unsent.key` (Unsent.swift); the chat
    /// whose files and reply are `attachments` and `replying` now; and whether the drafts
    /// changed since the loom's folder last had them.
    var unsent: [String: Unsent] = [:]
    var unsentFor: String?
    var unsentChanged = false
    /// The links pasted in the composer, by address, as they're looked up.
    var linkPreviews: [String: Preview] = [:]
    /// An agent whose chat a tap on its mention asked for, for the list to open.
    var openAgent: String?
    /// What the composer's + menu lists: the person's skills, their routines, and the
    /// files sent or received lately in their chats, newest first.
    var skills: [PlusSkill] = []
    var routines: [PlusRoutine] = []
    /// The same routines whole, for Settings → Routines (Routines.swift), and whether
    /// `routine.list` is to be asked again.
    var routineList: [Routine] = []
    var routinesStale = false
    /// The person's default picks for each program's options (`defaults.get`'s `config`),
    /// for a routine's model and effort.
    var defaultPicks: JSON = .null
    /// What a new topic in a long chat does (docs/acp.md, "One endless chat"): `ask`, `fresh`
    /// or `keep`, as the person's defaults say.
    var newTopic = "fresh"
    /// Whether agents' programs suggest the person's next message (`defaults.get`'s
    /// `suggest`), and the suggestion set aside in each conversation, which stays aside
    /// until another comes (docs/chat.md, "A suggested next message").
    var suggestDefault = false
    var suggestionsAside: [String: String] = [:]
    /// Whether agents offer to report bugs they find in loom itself (`defaults.get`'s
    /// `report_bugs`), on until the person turns it off (LoomBug.swift).
    var reportBugsDefault = true
    /// Whether the server's defaults have `report_bugs` at all: a server older than 0.7.1
    /// has no bug reports, so Settings leaves the toggle out.
    var reportBugsHere = false
    /// The open routine's runs, newest first, and which routine they're for; and when the
    /// schedule on its page would run next (`routine.next`), for which schedule, and the
    /// command that asked.
    var routineRuns: [RoutineRun] = []
    var routineRunsFor: String?
    /// The open routine's versions, newest first (`routine.revisions`, LOO-455).
    var routineVersions: [RoutineVersion] = []
    /// Words a card's button put in the composer for the person to go on writing, such
    /// as Change on a new routine's card, until the composer takes them.
    var startWords: String?
    /// What the open routine's script keeps between runs, by key; and the page's last
    /// test run, and the command that asked, so a late answer to an older one is dropped.
    var routineState: [RoutineStateEntry] = []
    var routineTest: RoutineTest?
    var routineTestAsk = ""
    var scheduleNext: [Int] = []
    var scheduleNextFor: JSON = .null
    var scheduleNextAsk = ""
    /// All `routine.next` was last asked with, and what it said the page's routine would
    /// cost.
    var scheduleNextArgs: JSON = .null
    var scheduleEstimate: RoutineEstimate?
    /// The routine cards' Details open, and Test the gate's runs, by routine
    /// (RoutineCard.swift).
    var routineCardDetails: Set<String> = []
    var routineCardTests: [String: RoutineTest] = [:]
    var recentFiles: [RecentFile] = []
    /// The person's own emoji, the suggestion row and the picker (docs/chat.md, "Emoji").
    let emoji = Emojis()
    /// Acta's cards, their sheets and boards (Acta.swift), T3's threads and their start
    /// sheet (T3.swift), and Spools (Spools.swift).
    var acta = ActaState()
    var t3 = T3State()
    /// Each agent's computer, and the one the computer sheet watches (Model/Computer.swift).
    var computers = ComputerState()
    /// Who has the mouse and keys on the person's PCs (PcControl.swift).
    var pcHeld: [PcHeld] = []
    /// Each agent's workers in Background mode, and the one peeked at (Model/Workers.swift).
    var workers = WorkersState()
    var spools = SpoolsState()
    /// The component shop: Shop's grid, a package's sheet, and the shop's cards (Shop.swift).
    var shop = ShopState()
    /// The person's MCP servers, as `mcp.list` last gave them, for Spools' Installed.
    var mcpServers: [McpServer] = []
    /// Files the core has fetched, by SHA-256, or SHA-256 and ".thumb": where they are.
    var files: [String: String] = [:]
    /// A file fetched to be opened, for the screen to show.
    var toOpen: URL?
    /// What a view's script copied from a press here (`view.copy`), for the app to put on
    /// the clipboard, and the fetches of pictures it copied.
    var toCopy: [Copied] = []
    var copyGets: Set<String> = []
    /// Pictures of views asked for from their menu (`view.export`), by the command's id;
    /// the fetches of those to save, with their names; and the one fetched to save, for
    /// the screen to offer to Files.
    var viewOuts: [String: ViewOut] = [:]
    var saveGets: [String: String] = [:]
    var toSave: SavedPicture?
    /// A stack of pictures shown big, to page through.
    var viewing: Viewing?
    /// The pictures a reply names that the viewer waits for the instance to keep as the
    /// person's (`viewNamed`): the ask's id, and each one's file once it's answered, or
    /// nil inside for one that couldn't be kept.
    var mentionStack: (id: String, files: [FileRef??])?
    /// The person's secrets, for the Secrets page, read again when they change.
    var secrets: [SecretItem] = []
    var secretsStale = false
    /// The Secrets page's values shown and the ask cards' answers (Vault.swift).
    var vault = VaultState()
    /// Secret cards whose answer went and hasn't come back, and what the instance said to
    /// one it refused, by call.
    private var secretSending: Set<String> = []
    private var secretErrors: [String: String] = [:]
    /// Turn on, on the cards routines leave when they turn off on their own: the ones on
    /// their way, by routine, and what the instance said to ones it refused
    /// (RoutineOff.swift).
    var routineOnSending: Set<String> = []
    var routineOnErrors: [String: String] = [:]
    /// Switch back and New chat, on the cards of chats on a fallback model: the ones on
    /// their way, by chat, and what the instance said to ones it refused
    /// (ModelFallback.swift).
    var modelBackSending: Set<String> = []
    var fallbackChatSending: Set<String> = []
    var fallbackErrors: [String: String] = [:]
    /// Try again, on failed replies' cards: the ones on their way, by reply, and what
    /// the instance said to ones it refused (RunFailed.swift).
    var retrySending: Set<String> = []
    var retryErrors: [String: String] = [:]
    /// Answers on access cards on their way, by call, and what the instance said to ones it
    /// refused (Access.swift).
    var accessSending: Set<String> = []
    var accessErrors: [String: String] = [:]
    /// Move back, on the cards of group chat members on their backup: the ones on their
    /// way, by card, and what the instance said to ones it refused (MemberBackup.swift).
    var memberBackSending: Set<String> = []
    var memberBackErrors: [String: String] = [:]
    /// The answers on draft cards on their way, by `message/card`, and what the instance
    /// said to ones it refused (Drafts.swift).
    var draftSending: Set<String> = []
    var draftErrors: [String: String] = [:]
    /// The answers on bug report cards on their way, by `message/card`, and what the
    /// instance said to ones it refused (LoomBug.swift).
    var bugSending: Set<String> = []
    var bugErrors: [String: String] = [:]
    /// Sign in on the cards of spools agents asked to connect (SpoolCard.swift): the ones
    /// on their way and what the instance said to ones it refused, by card, and the cards
    /// this phone signed in from, with their server, whose sign-in page opens here.
    var spoolSending: Set<String> = []
    var spoolErrors: [String: String] = [:]
    var spoolWaiting: [String: String] = [:]
    /// Connect on Composio's apps on their way, as "card\ttoolkit" (or "pane:server\ttoolkit"
    /// for Spools' pane), what the instance said to ones it refused, the cards showing all
    /// their apps, and the cards whose Remove is on its way.
    var spoolAppsSending: Set<String> = []
    var spoolAppsWhy: [String: String] = [:]
    var spoolMoreApps: Set<String> = []
    var spoolTidying: Set<String> = []
    /// A page to open in the person's browser, such as an app's link from Composio.
    var toBrowse: URL?
    /// Settings › Voice and dictation (Voice.swift), and Add on voice_setup cards: the ones on
    /// their way and what the instance said to ones it refused, by card.
    var voice = VoiceState()
    var voiceCardSending: Set<String> = []
    var voiceCardErrors: [String: String] = [:]
    /// Live mode, as the core last said it (Live.swift).
    var liveMode = LiveState()
    /// What's picked on the choices and toggles of forms not sent yet, by
    /// `message/card/field`; the forms whose answers went and haven't come back, by their
    /// send's cid, with their `message/card`; and what the instance said to ones it
    /// refused, by `message/card`.
    private var formPicks: [String: JSON] = [:]
    private var formSending: [String: String] = [:]
    private var formErrors: [String: String] = [:]
    /// Answers to choices cards and views that went and haven't come back, by their
    /// send's cid: so the card shows the answer while it's on its way (desktop/src/model.rs's
    /// `answers_going`). Words the person typed as an answer that the instance refused go
    /// back in the composer.
    private var answersGoing: [String: Answering] = [:]
    var answerBack: String?
    /// When an agent's reply last grew, and when its last run finished or failed.
    var lastDelta: [String: Date] = [:]
    var finished: [String: Date] = [:]
    var failed: [String: Date] = [:]
    /// The person's MCP servers they're signed in to, from `mcp.list`, as whom (empty
    /// when the sign-in didn't say).
    var mcpSignedIn: [String: String] = [:]
    /// MCP servers whose sign-in page is open here, and why the last sign-in to one
    /// here didn't finish.
    var mcpSigning: Set<String> = []
    var mcpSignInErrors: [String: String] = [:]
    /// A sign-in page the instance gave, for the session to open: the server and its
    /// address.
    var toSignIn: (server: String, url: URL)?
    /// Whether `mcp.list` is to be asked again.
    var mcpStale = false
    /// The files the @ picker found: for which agent, for what, and the files.
    private var foundFiles: (agent: String, query: String, files: [FoundFile]) = ("", "", [])
    /// The `agent.files` asked for and not answered yet: its id, the agent and the query.
    private var filesAsking: (id: String, agent: String, query: String)?
    /// Frames the model has to send that no screen asked for, such as fetching a file a
    /// message mentions once the instance has it ready: sent with the next fetches.
    var pending: [JSON] = []

    /// Replies being written, by message id: their blocks so far.
    var live: [String: [Block]] = [:]
    /// What the views in the chat keep (Weft/WeftModel.swift).
    var weft = WeftState()
    /// The person's saved apps, and the one open on its own (Weft/WeftApps.swift).
    var apps = WeftApps()
    /// Live views: each one's newest badge, those updating, and the list beside the
    /// routines (LiveViews.swift).
    var liveViews = LiveViewsState()
    private var queued: [Queued] = []
    /// The chat's row each message the person sent here is drawn in, by its id: the row it
    /// had while it waited to go (its `cid`), so it stays in place once it's stored.
    private(set) var sentRows: [String: String] = [:]
    /// The messages that came to the open chat, or were written in it, since it opened.
    private var cameLive: Set<String> = []
    /// The first reply that came to each agent's chat while it wasn't open, by agent.
    private var firstUnread: [String: String] = [:]
    /// The open chat's first reply that came while it was shut, while it stays open.
    private var unreadFrom: String?
    /// The chat was left for the agents list, where it stays selected: what comes to it
    /// now is unread, and it opens again afresh (`leaveChat`).
    private var away = false
    /// The long messages in the open chat folded or opened by hand since it opened, by
    /// their cut's key (`folds`).
    private(set) var foldFlips: Set<String> = []
    var dirty: Set<CoreList> = []
    private var getting: [String: (key: String, open: Bool)] = [:]
    private var nextId = 0

    init() {
        dirty = [.agents, .conversations, .runs, .tools, .approvals, .outbox, .devices, .sidebar]
    }

    func id(_ prefix: String) -> String {
        nextId += 1
        return "\(prefix)_\(nextId)"
    }

    // MARK: What the screens read

    func agent(_ id: String) -> Agent? { agentById[id] }
    func conversationRecord(_ id: String) -> Conversation? { conversationById[id] }
    func hasMessage(_ id: String) -> Bool { messageIndexById[id] != nil }

    /// The conversation an agent's chat shows: the one the instance marks `main`, however
    /// new any other is. An instance from before `main` marks none, and its chat is then
    /// its newest that may be one.
    func conversation(of agent: String?) -> String? {
        guard let agent else { return nil }
        if let main = conversations.first(where: { $0.agent == agent && $0.main }) { return main.id }
        return conversations.first { $0.agent == agent && $0.isChat }?.id
    }

    /// The selected agent's chat, or a thread with it while that's open.
    var conversation: String? { room ?? thread ?? conversation(of: selected) }

    /// The threads other agents (and plugins' panels) keep with `agent`, and the ones
    /// agents made beside its chat, labelled with their titles, newest first.
    func asks(_ agent: String) -> [Ask] {
        conversations.filter { $0.agent == agent && !$0.main && ($0.askedBy != nil || $0.madeBy != nil) }.map { c in
            if let asker = c.askedBy {
                let by = self.agent(asker)
                return Ask(id: c.id, by: by, label: by.map { "From \($0.name)" } ?? c.title)
            }
            let title = c.title.trimmingCharacters(in: .whitespaces)
            return Ask(id: c.id, by: c.madeBy.flatMap { self.agent($0) }, label: title.isEmpty ? "New conversation" : c.title, made: true)
        }
    }

    /// Shows another agent's thread with the selected agent in its chat's place, or
    /// with nil, its chat again.
    func open(thread: String?) {
        guard self.thread != thread else { return }
        self.thread = thread
        messages = []
        messagesCame = false
        swapUnsent()
        chatOpened(unreadFrom: nil)
        dirty.insert(.messages)
    }

    /// A chat just opened: what it has is all there from before, read, and folded or
    /// opened only as `folds` says, but for the replies from `unreadFrom` on.
    func chatOpened(unreadFrom first: String?) {
        cameLive = []
        foldFlips = []
        unreadFrom = first
        cardsChatOpened()
    }

    /// What the person has read in each conversation, as far as this phone knows: what the
    /// instance keeps (`read`), and what it marked read since.
    private var conversationRead: [String: Int] = [:]

    /// The app isn't in front of the person (in the background, or the phone locked):
    /// nothing is marked read meanwhile, so their other devices still notify, until they
    /// come back to it.
    var unseen = false

    /// Marks what's open read (protocol.md, "Unread"), as the desktop does, so its dots
    /// clear: a group chat or a thread as it shows, or else each of the selected agent's
    /// conversations but the threads beside its chat and group chats, each up to its
    /// newest message, as they open and as messages come while they're open. Nothing while
    /// the chat is left for the agents list. The frames to send, once each.
    func readFrames() -> [JSON] {
        guard synced, !away, !unseen else { return [] }
        let open: [Conversation]
        if let c = room ?? thread {
            open = conversations.filter { $0.id == c }
        } else if let agent = selected {
            open = conversations.filter { $0.agent == agent && !$0.side && !$0.besideChat && $0.room == nil }
        } else {
            open = []
        }
        var out: [JSON] = []
        for c in open where c.last > max(conversationRead[c.id] ?? 0, c.read ?? 0) {
            conversationRead[c.id] = c.last
            out.append(["t": "cmd", "id": JSON(id("app.read")), "name": "conversation.read", "args": ["conversation": JSON(c.id), "at": JSON(c.last)]])
        }
        return out
    }

    /// Whether conversation `c` has a reply the person hasn't read (protocol.md, "Unread"):
    /// its newest agent's message is newer than what's read, on the instance or here. None
    /// is while the instance keeps no reads, as one from before them, or while it's open.
    func hasUnread(_ c: Conversation) -> Bool {
        guard readsKnown, !c.side else { return false }
        if !away && (c.id == room || c.id == thread || (room == nil && thread == nil && c.agent == selected && !c.besideChat)) { return false }
        return c.replied > max(c.read ?? 0, conversationRead[c.id] ?? 0)
    }

    /// Whether the instance keeps what's read: some conversation has `read`.
    private var readsKnown: Bool { conversations.contains { $0.read != nil } }

    /// Whether an agent has a reply unread in its chat, or its other conversations but the
    /// threads beside its chat, for its dot in the list.
    func unread(agent: String) -> Bool {
        conversations.contains { $0.agent == agent && $0.room == nil && !$0.besideChat && hasUnread($0) }
    }

    /// Whether a group chat has a reply unread.
    func unread(room id: String) -> Bool {
        conversations.first { $0.id == id }.map(hasUnread) ?? false
    }

    /// The agent that asked in a thread beside `agent`'s chat that has a reply unread, for
    /// a dot in its colour (or "" for a thread an agent made, or a plugin's): the newest.
    func askUnread(_ agent: String) -> String? {
        conversations.first { $0.agent == agent && $0.besideChat && hasUnread($0) }.map { $0.askedBy ?? $0.madeBy ?? "" }
    }

    /// Whether the thread beside a chat has a reply unread.
    func askUnread(thread id: String) -> Bool {
        conversations.first { $0.id == id }.map(hasUnread) ?? false
    }

    /// The chat is left for the agents list. Its agent stays selected, so its chat opens
    /// again at once, but as a chat opened again: afresh, with what came meanwhile unread.
    func leaveChat() {
        away = true
    }

    /// The group chat open opened again from the agents list: afresh.
    func reopenRoom() {
        guard away else { return }
        away = false
        chatOpened(unreadFrom: nil)
    }

    /// Folds a long message in the open chat, by its cut's key, or opens it: so it stays
    /// while the chat is open (`folds`).
    func flipFold(_ key: String) {
        if foldFlips.remove(key) == nil { foldFlips.insert(key) }
    }

    /// The selected chat's messages, with the replies still being written at the end.
    var shown: [Message] {
        // A person's answer to a card or a view shows on that card (docs/agents-that-do-things.md, "An answer
        // stays on its card").
        var out = messages.filter { !$0.answers }
        let conversation = self.conversation
        // A routine's quiet run shows only what its agent posts, which comes as messages.
        for r in runs where !r.quiet && r.conversation == conversation {
            if out.contains(where: { $0.id == r.message }) { continue }
            var blocks = live[r.message] ?? []
            placeTools(&blocks, tools.filter { $0.run == r.id })
            out.append(Message(id: r.message, role: "agent", at: .max, blocks: blocks, live: true, routed: routedLive[r.message]))
        }
        // A choices card shows the answer it keeps, one on its way, or, from an instance
        // before cards kept them, the message after it; and a card goes quiet once the
        // chat has gone on past its reply, as desktop/src/model.rs's `shown` does.
        for i in out.indices {
            if !out[i].blocks.contains(where: { $0.card != nil }) { continue }
            let next = i + 1 < out.count ? out[i + 1] : nil
            var sentComputed = false
            var sentCache: String?
            func nextSent() -> String? {
                if !sentComputed {
                    sentComputed = true
                    sentCache = next.flatMap { $0.isPerson ? $0.blocks.filter { $0.kind == "text" }.map { $0.text.trimmingCharacters(in: .whitespacesAndNewlines) }.joined(separator: "\n") : nil }
                }
                return sentCache
            }
            for j in out[i].blocks.indices {
                guard var c = out[i].blocks[j].card else { continue }
                if c.type == "choices" {
                    c.message = out[i].id
                    if c.answered == nil {
                        if let a = answersGoing.values.first(where: { $0.message == out[i].id && $0.card == c.id }) {
                            let text = a.text.trimmingCharacters(in: .whitespacesAndNewlines)
                            c.chosen = c.options.firstIndex { $0.trimmingCharacters(in: .whitespaces) == text }
                            c.ownAnswer = c.chosen == nil ? text : nil
                            c.sending = true
                        } else {
                            c.chosen = nextSent().flatMap { t in c.options.firstIndex { $0.trimmingCharacters(in: .whitespaces) == t } }
                        }
                    }
                }
                if c.signsIn {
                    c.signedAs = mcpSignedIn[c.server]
                    c.signing = mcpSigning.contains(c.server)
                    c.signInError = mcpSignInErrors[c.server]
                }
                if c.type == "secret_ask" {
                    c.sending = secretSending.contains(c.call)
                    c.error = secretErrors[c.call] ?? ""
                }
                if c.type == "secret_new" {
                    c.sending = vault.asksSending.contains(c.call)
                    c.error = vault.asksErrors[c.call] ?? ""
                }
                if c.type == "spool_connect" {
                    c.message = out[i].id
                    c.sending = spoolSending.contains(c.id)
                    c.error = spoolErrors[c.id] ?? ""
                    c.apps = spoolAppsSeen(c.id, c.apps)
                    c.moreApps = spoolMoreApps.contains(c.id)
                    c.tidying = spoolTidying.contains(c.id)
                }
                if c.type == "voice_setup" {
                    c.message = out[i].id
                    c.sending = voiceCardSending.contains(c.id)
                    c.error = voiceCardErrors[c.id] ?? ""
                }
                if c.type == "run_failed" {
                    c.message = out[i].id
                    c.sending = retrySending.contains(out[i].id)
                    c.error = retryErrors[out[i].id] ?? ""
                }
                if c.type == "access" {
                    c.sending = accessSending.contains(c.call)
                    c.error = accessErrors[c.call] ?? ""
                    // Only the device the tool is on says yes.
                    let on = c.access?.device ?? ""
                    // Any device answers a folder's card (LOO-804); a device's tool, only that device.
                    let folder = c.access?.kind == "folder"
                    c.access?.here = folder || (!on.isEmpty && on == me?.device)
                }
                if c.type == "routine_off" {
                    c.sending = routineOnSending.contains(c.routine)
                    c.error = routineOnErrors[c.routine] ?? ""
                }
                if c.type == "routine" {
                    c.message = out[i].id
                    routineCardNow(&c)
                }
                if c.type == "shop_install" || c.type == "shop_publish" { shopCardNow(&c, message: out[i].id) }
                if c.type == "draft" {
                    let key = "\(out[i].id)/\(c.id)"
                    c.message = out[i].id
                    c.sending = draftSending.contains(key)
                    c.error = draftErrors[key] ?? ""
                }
                if c.type == "loom_bug" {
                    let key = "\(out[i].id)/\(c.id)"
                    c.message = out[i].id
                    c.sending = bugSending.contains(key)
                    c.error = bugErrors[key] ?? ""
                }
                if c.type == "form" {
                    let key = "\(out[i].id)/\(c.id)"
                    c.message = out[i].id
                    for k in c.picks.indices { if let p = formPicks["\(key)/\(k)"] { c.picks[k] = p } }
                    c.sending = formSending.values.contains(key)
                    c.error = formErrors[key] ?? ""
                }
                c.passed = next != nil
                c.live = out[i].live
                out[i].blocks[j].card = c
            }
        }
        // How each came, for whether a long one is cut (`folds`): one still being
        // written, waiting to go, or come since the chat opened, while it's open; one
        // from the first that came while the chat was shut on, unread.
        let unread: Set<String> = unreadFrom.flatMap { messageIndexById[$0] }.map { Set(messages[$0...].map(\.id)) } ?? []
        for i in out.indices {
            let m = out[i]
            let came: Came = m.live || m.queued || cameLive.contains(m.id) ? .live : unread.contains(m.id) ? .unread : .before
            if out[i].came != came { out[i].came = came }
        }
        return out
    }

    /// The questions waiting in the selected chat, each with the answer given here while
    /// the instance hasn't taken it yet.
    var shownApprovals: [Approval] {
        let conversation = self.conversation
        return approvals.filter { a in
            // A worker's question shows in its lead's chat.
            if let w = a.worker { return w.lead == conversation }
            return runs.contains { $0.id == a.run && $0.conversation == conversation }
        }.map { a in
            var a = a
            a.answered = answering[a.call]
            return a
        }
    }

    func tool(_ call: String?) -> Tool? {
        guard let call else { return nil }
        return toolByCall[call]
    }

    /// What an agent's thread shows at `now`.
    func mood(_ agent: String, at now: Date = .now) -> Mood {
        // A question waits for the person whoever's run asked, a routine's quiet one too.
        for r in runs where r.agent == agent {
            if approvals.contains(where: { $0.run == r.id }) { return .waiting }
        }
        // Otherwise a routine's quiet run isn't shown as working.
        var hasActive = false
        for r in runs where r.agent == agent && !r.quiet {
            hasActive = true
            if tools.contains(where: { $0.run == r.id && $0.status == nil }) { return .tool }
        }
        if hasActive {
            if let at = lastDelta[agent], now.timeIntervalSince(at) < 0.7 { return .writing }
            return .thinking
        }
        if let at = failed[agent], now.timeIntervalSince(at) < 600 { return .failed }
        return .idle
    }

    /// An agent program's name as people know it: the instance's title for it, or its
    /// own with a capital, as `claude` is Claude.
    func programTitle(_ program: String) -> String {
        programTitles[program] ?? program.prefix(1).uppercased() + program.dropFirst()
    }

    /// What the agents list says under an agent's name, in words (`listLine`).
    func preview(_ agent: Agent) -> String {
        let line = listLine(agent)
        return line.by.map { "\($0): \(line.text)" } ?? line.text
    }

    /// Whether the selected chat's agent is answering, so the button stops it. A
    /// routine's quiet run isn't shown, so it isn't stopped from here.
    var busy: Bool {
        let conversation = self.conversation
        return runs.contains { !$0.quiet && $0.conversation == conversation }
    }

    var uploading: Bool { attachments.contains { $0.file == nil && $0.error == nil } }

    /// This device, as the instance knows it.
    var thisDevice: Device? {
        guard let me else { return nil }
        return devices.first { $0.id == me.device }
    }

    /// A reply to another agent's message just before it (message_agent): that agent's
    /// name, as its answer went back to it.
    func sentBack(_ m: Message) -> String? {
        guard m.role == "agent", !m.live, !m.deleted, let i = messageIndexById[m.id], i > 0 else { return nil }
        let before = messages[i - 1]
        guard before.role == "person", before.fromAgent != nil else { return nil }
        return before.from
    }

    /// Opens agent `agent`'s chat at `message`, the message another agent sent it, from the
    /// asking agent's step.
    func openAsked(agent: String, message: String) {
        select(agent)
        jumpTo = message
    }

    /// Opens chat `conversation` at `message`, from a view's reminder tapped: a group chat,
    /// or its agent's chat or one of that agent's threads. `agent` is the one that showed
    /// the view, or "" to take the conversation's.
    func openReminded(conversation: String, agent: String, message: String) {
        let c = conversationById[conversation]
        if c?.room != nil {
            openAgent = "room:" + conversation
            jumpTo = message
            return
        }
        let owner = agent.isEmpty ? c?.agent ?? "" : agent
        guard !owner.isEmpty else { return }
        openAsked(agent: owner, message: message)
        let other = c.map { !$0.main && $0.agent == owner } ?? false
        open(thread: other ? conversation : nil)
        openAgent = owner
    }

    // MARK: Taking frames from the core

    func select(_ agent: String?) {
        let back = away
        away = false
        // Its chat shows the failed reply's card, so the list needn't say it (LOO-508).
        if let agent { failed[agent] = nil }
        // Picking an agent leaves a group chat, even for one of its members.
        guard selected != agent || room != nil else {
            // Its chat opened again from the agents list: afresh (`leaveChat`).
            if back { chatOpened(unreadFrom: agent.flatMap { firstUnread.removeValue(forKey: $0) }) }
            return
        }
        selected = agent
        room = nil
        workers.peek = nil
        workersStale()
        thread = nil
        messages = []
        messagesCame = false
        messagesMore = 0
        jumpTo = nil
        // The chat left keeps its files and reply with its draft, and this one's come back.
        swapUnsent()
        // The replies that came while its chat was shut are unread while it's open.
        chatOpened(unreadFrom: agent.flatMap { firstUnread.removeValue(forKey: $0) })
        dirty.insert(.messages)
    }

    /// Takes a frame from the core.
    func take(_ f: JSON) {
        if emoji.take(f) || voiceFrame(f) || liveFrame(f) || computerFrame(f) || pcFrame(f) || spaceFrame(f) || countsFrame(f) { return }
        switch f["t"].text {
        case "acp.changed":
            programsWanted = true
            catalogGeneration += 1
        case "core.conn":
            let state = f["state"].text
            if let s = f["server"].string, !s.isEmpty { server = s }
            if let i = f["instance"].string, !i.isEmpty { instance = i }
            switch state {
            case "connecting": conn = .connecting
            case "live": conn = .live
            case "offline": conn = .offline(retryMs: f["retry_ms"].int ?? 0)
            case "signed_out": conn = .signedOut
            case "update_needed": conn = .updateNeeded
            default: conn = .starting
            }
            if state != "live" {
                synced = false
                weftLost()
                shopLost()
                liveLost()
                // What was sent on the connection that went is never answered.
                roomCreateLost(nil)
                for (key, draft) in profileDrafts where draft.saving != nil {
                    profileDrafts[key]?.saving = nil
                    profileDrafts[key]?.error = "Connection lost. Check your changes before retrying."
                }
            }
            if state == "signed_out" {
                profileDrafts = [:]
                loggingIn = false
                me = nil
                // Drafts are the person's, and go when they're signed out.
                if !unsent.isEmpty {
                    unsent = [:]
                    unsentChanged = true
                }
            }
        case "core.store":
            storeBar = StoreBar(f)
        case "core.login":
            loggingIn = false
            if f["waiting"].bool == true {
                // The code was used, and waits for a yes on one of the person's apps.
                if adding == nil { addingSince = Date() }
                adding = f["check"].text
                if let ms = f["expires"].int { addingUntil = Date(timeIntervalSince1970: Double(ms) / 1000) }
                if case .array(let on) = f["ask_on"] {
                    askOn = on.map { (name: $0["name"].text, online: $0["online"].bool ?? false) }
                }
                loginError = nil
            } else {
                adding = nil
                loginError = f["error"].isNull ? nil : f["error"]["message"].string ?? f["error"]["code"].text
                loginFailed = f["error"].isNull ? nil : f["error"]["code"].text
            }
        case "welcome":
            me = (f["user"].text, f["device"].text)
            if let name = f["username"].string, !name.isEmpty { username = name }
            olderWelcome()
            hasPassword = f["has_password"].bool
            whatsNewWelcome(f)
            countsWelcome(f)
        case "whatsnew":
            // Release notes the instance read after this connection's welcome.
            whatsNewCame(f)
        case "synced":
            synced = true
            pending += weftSynced()
            liveSynced()
            dirty.formUnion(CoreList.allCases)
            watchesStale()
            computersSynced()
            shopSynced()
            programsWanted = true
            workersStale()
            // The core tells what catching up brought here, not an event at a time
            // (core/README.md): the text of replies that ended meanwhile goes, and an
            // agent whose last run failed shows it.
            let going = Set(f["runs"].array.map { $0["message"].text })
            live = live.filter { going.contains($0.key) }
            for e in f["held"]["ended"].array {
                failed[e["agent"].text] = e["status"].text == "failed" ? .now : nil
            }
        case "core.data":
            data(f)
        case "core.filled":
            // Older messages of a conversation came: the shown one is read again.
            if f["conversation"].text == conversation { dirty.insert(.messages) }
        case "core.queued":
            // A form's answers, or an answer to a choices card or a view, wait on their
            // card, not as a message in the queue: since the app opened, too.
            let cid = f["cid"].text
            if formSending[cid] != nil { break }
            if case .object = f["form"] {
                formSending[cid] = "\(f["form"]["message"].text)/\(f["form"]["card"].text)"
                dirty.insert(.messages)
                break
            }
            if let a = Answering(f) {
                if answersGoing[cid] == nil { answersGoing[cid] = a }
                dirty.insert(.messages)
                break
            }
            queued.append(Queued(f))
            placeQueued()
        case "core.file":
            fileCame(f)
        case "ack":
            // One that waits in the instance's queue stays shown until its message is stored.
            let cid = f["cid"].text
            formSending[cid] = nil
            // Its card has it by now: the instance changed the reply first.
            answersGoing[cid] = nil
            // Stored, or waiting in the instance's queue: it stays shown until its message
            // comes (`message.created`), in the row it had while it waited to go.
            if let i = queued.firstIndex(where: { $0.cid == cid }), let message = f["message"].string {
                queued[i].message = message
                sentRows[message] = cid
            } else {
                queued.removeAll { $0.cid == cid }
            }
            dirty.insert(.messages)
        case "delta":
            delta(f)
        case "view":
            viewFrame(f)
        case "view.frame":
            viewChanged(f)
        case "live":
            // A live view's update started (LiveViews.swift); not voice's live mode,
            // whose frames are the core's `core.live`.
            liveUpdatingFrame(f)
        case "view.invalid":
            viewInvalid(f)
        case "view.copy":
            viewCopy(f)
        case "view.open":
            // An address a view's script opened from a press here.
            let url = f["url"].text
            if url.hasPrefix("https://") || url.hasPrefix("http://") { toBrowse = URL(string: url) }
        case "view.sound":
            // A view's logic played or stopped a sound (protocol.md, "Views").
            WeftAudio.shared.delta(f)
        case "card":
            // A card in a reply still being written, new or changed: it takes its
            // block's place whole.
            let message = f["message"].text
            let block = f["block"].int ?? 0
            guard let card = Card(f["card"]), block >= 0 else { break }
            spoolSeen(f["card"])
            // Whether the person signed in since, for a card that signs in.
            if card.signsIn { mcpStale = true }
            // A secret card that's answered waits on nothing, and the secrets are read
            // again once one is kept.
            if card.type == "secret_ask" && card.state != "asking" {
                secretSending.remove(card.call)
                secretErrors[card.call] = nil
                if !card.saved.isEmpty { secretsStale = true }
            }
            vaultCard(card)
            var blocks = live.removeValue(forKey: message) ?? []
            while blocks.count <= block { blocks.append(.text("", "")) }
            blocks[block] = Block(kind: "card", text: "", call: nil, file: nil, card: card)
            live[message] = blocks
        case "event":
            event(f)
        case "connect":
            // A server connected from Spools moved to its next step (Spools.swift).
            connectFrame(f)
        case "apps":
            // How Composio's apps stand for one of the person's servers (Spools.swift).
            appsFrame(f)
        case "core.moved":
            // The instance moved, and the core followed it there (protocol.md, "moved").
            notice = "Your instance moved to \(f["address"].text). The app is connected there now."
        case "result":
            result(f)
        case "error":
            // A form's answers the instance refused: its card says why.
            if let key = formSending.removeValue(forKey: f["ref"].text) {
                formErrors[key] = f["message"].text
                dirty.insert(.messages)
                break
            }
            // An answer the instance refused, as the card was answered already: the card
            // goes back to how it stands, and typed words wait in the composer again.
            if let a = answersGoing.removeValue(forKey: f["ref"].text) {
                if a.typed { answerBack = a.text }
                // A view's form with a field that isn't right says so under the field.
                if f["code"].text != "invalid" { notice = f["message"].text }
                dirty.insert(.messages)
                break
            }
            // A move the core won't follow (`moved_unsigned`, `moved_elsewhere`) says why
            // here too, and the app stays where it is.
            let code = f["code"].text
            if code != "offline" {
                notice = f["message"].string ?? code
            } else {
                // A room.create that didn't go: Make is on again.
                roomCreateLost(f["for"].text)
            }
        default:
            break
        }
    }

    private func event(_ f: JSON) {
        let kind = f["kind"].text
        workerEvent(kind, f)
        let family = kind.split(separator: ".").first.map(String.init) ?? kind
        if kind == "message.created" || kind == "message.updated" {
            for b in f["message"]["blocks"].array {
                let raw = b["card"]
                spoolSeen(raw)
                if let card = Card(raw) {
                    if card.signsIn { mcpStale = true }
                    if card.type == "secret_ask" && card.state != "asking" {
                        secretSending.remove(card.call)
                        secretErrors[card.call] = nil
                        if !card.saved.isEmpty { secretsStale = true }
                    }
                    vaultCard(card)
                }
            }
        }
        if kind == "message.created" || kind == "message.updated" { liveMessage(f["message"]) }
        if kind == "limits.updated" { limitsUpdated(f) }
        switch family {
        case "agent":
            dirty.insert(.agents)
        case "live":
            // A live view changed, updated or ended (LiveViews.swift).
            if kind == "live.changed" { liveChanged(f["live"]) }
        case "view":
            if kind == "view.changed" {
                viewChanged(f)
                liveViewChanged(f)
            }
        case "app":
            if kind == "app.changed" { appChanged(f) }
            if kind == "app.removed" { appRemoved(f) }
        case "group":
            dirty.insert(.sidebar)
        case "conversation":
            dirty.formUnion([.conversations, .messages])
        case "message":
            let id = f["message"]["id"].text
            live[id] = nil
            if kind == "message.created" { queued.removeAll { $0.message == id } }
            if f["conversation"].string == conversation {
                // The event carries the message: it goes in its place at once, as the
                // desktop's does, so a reply that was being written, or a message that
                // was waiting to go, is never gone from the chat until the page is read
                // again, which it still is.
                placeMessage(kind, f["message"])
                dirty.insert(.messages)
            }
            // For whether a long one is cut (`folds`). Catch-up is what came before.
            if kind == "message.created" && synced {
                let about = conversations.first { $0.id == f["conversation"].string }
                if f["conversation"].string == conversation && !away {
                    // Came while its chat is open: it shows whole.
                    cameLive.insert(id)
                } else if f["message"]["role"].text == "agent", let c = about, c.isChat, c.room == nil {
                    // A reply in an agent's chat while it's shut: unread when it opens.
                    if firstUnread[c.agent] == nil { firstUnread[c.agent] = id }
                }
            }
            // A pin put on or taken off, a pinned message changed, or one gone that may
            // have been pinned: the pins are asked for again.
            if f["conversation"].string == pinsFor,
               kind == "message.deleted" || (kind == "message.updated" && (!f["message"]["pinned"].isNull || pins.contains { $0.id == id })) {
                pinsStale = true
            }
            dirty.insert(.conversations)
        case "run":
            dirty.insert(.runs)
            if kind == "run.finished" {
                if let r = runs.first(where: { $0.id == f["run"].text }) {
                    let status = f["status"].text
                    if (status == "failed" || status == "limit") && !r.quiet {
                        // Couldn't finish, as the reply's card says, unless its chat is
                        // open, where the card is seen already (LOO-508).
                        if selected != r.agent || away { failed[r.agent] = .now }
                    } else if !r.quiet {
                        // A routine's quiet run never showed working, so it doesn't snap.
                        finished[r.agent] = .now
                        // A turn that ended well is past the one that failed.
                        failed[r.agent] = nil
                    }
                }
                dirty.formUnion([.tools, .approvals])
            }
        case "tool":
            dirty.insert(.tools)
        case "approval":
            dirty.insert(.approvals)
        case "device":
            dirty.insert(.devices)
            if kind == "device.added", addCode != nil {
                addCode = nil
                joined = f["device"]["name"].text
            }
        case "link":
            if kind == "link.asked" {
                let a = f["ask"]
                let ask = LinkAsk(id: a["id"].text, name: a["name"].text, kind: a["kind"].text, check: a["check"].text, expires: a["expires"].int ?? 0)
                if ask.expires > nowMs(), !asks.contains(where: { $0.id == ask.id }) { asks.append(ask) }
            } else if kind == "link.answered" {
                let id = f["ask"].text
                asks.removeAll { $0.id == id }
            }
        case "account":
            if let has = f["has_password"].bool { hasPassword = has }
        case "whatsnew":
            whatsNewHidden(f)
        case "watch":
            // The person's watches, for Follow on a card's sheet and a board.
            takeWatchEvent(kind, f)
        case "routine":
            // A routine made, changed or deleted, here or elsewhere.
            routinesStale = true
        case "shop":
            // The person's packages from the shop, or what they published (Shop.swift).
            if kind == "shop.changed" { shopChanged(f) }
        case "voice":
            // The person's voice settings, changed here or on another device.
            if kind == "voice.updated" { voice.take(f["voice"]) }
        case "defaults":
            if !f["defaults"].isNull { takeDefaults(f["defaults"]) }
        default:
            break
        }
    }

    private func delta(_ f: JSON) {
        let message = f["message"].text
        let block = f["block"].int ?? 0
        // Taken out while it changes, so appending to its text doesn't copy it first.
        var blocks = live.removeValue(forKey: message) ?? []
        while blocks.count <= block {
            blocks.append(.text(f["kind"].text, ""))
        }
        // The core sends only what adds to the text, so the piece goes on the end. `pos`
        // counts UTF-8 bytes.
        let pos = f["pos"].int ?? 0
        let have = blocks[block].text.utf8.count
        // A subagent's words, which aren't the reply's.
        if let parent = f["parent"].string { blocks[block].parent = parent }
        // A handed-on turn's line, and the worker it went to.
        if let worker = f["worker"].string { blocks[block].worker = worker }
        if pos <= have {
            if pos < have {
                blocks[block].text = String(decoding: Array(blocks[block].text.utf8.prefix(pos)), as: UTF8.self)
            }
            blocks[block].text += f["text"].text
        }
        live[message] = blocks
        // Written a few times a second at most, not at each delta: every view that shows
        // the agent's thread reads it, and each write draws them all again.
        if let r = runs.first(where: { $0.message == message }), !r.quiet {
            let now = Date.now
            if lastDelta[r.agent].map({ now.timeIntervalSince($0) > 0.25 }) ?? true {
                lastDelta[r.agent] = now
            }
        }
    }

    private func result(_ f: JSON) {
        if brainPicker.receive(f) { return }
        if f["id"].text.hasPrefix("app.profile_") {
            profileAnswered(f)
            return
        }
        if weftResult(f) || appResult(f) || liveResult(f) { return }
        if whatsNewResult(f) { return }
        if searchResult(f) { return }
        if countsResult(f) { return }
        if mcpResult(f) || actaResult(f) || t3Result(f) || spoolsResult(f) || shopResult(f) || routineResult(f) || voiceResult(f) || vaultResult(f) || secretGiven(f) || computerResult(f) || workersResult(f) || agentUsageCame(f) { return }
        // What's marked read: quietly, as an instance from before it kept reads refuses it.
        if f["id"].text.hasPrefix("app.read_") { return }
        if f["id"].text == "app.acp" {
            // Quietly: without the titles, programs show by their own names.
            var titles: [String: String] = [:]
            for p in f["value"]["programs"].array {
                if let title = p["title"].string { titles[p["name"].text] = title }
            }
            programTitles = titles
            programNames = f["value"]["programs"].array.map { $0["name"].text }.filter { !$0.isEmpty }
            sandboxes = f["value"]["sandboxes"].bool ?? false
            canPrivate = f["value"]["private"].bool ?? false
            computers.here = f["value"]["computers"].bool ?? false
            limitsCame(programs: f["value"]["programs"].array)
            return
        }
        let error = f["error"].isNull ? nil : f["error"]["message"].string
        switch f["id"].text {
        case "app.pins", "app.pins.more":
            pinsLoading = false
            guard error == nil, f["error"].isNull else { break }
            let v = f["value"]
            let came = v["messages"].array.map { Pin(message: messageOf($0), at: $0["pinned"]["at"].int ?? 0) }
            if f["id"].text == "app.pins" {
                pins = came
            } else {
                pins += came.filter { p in !pins.contains { $0.id == p.id } }
            }
            pinsMore = v["more"].bool ?? false
            pinsCount = v["count"].int ?? pins.count
        case let id where id.hasPrefix("app.room_create"):
            roomCreateAnswered(f)
        case let id where id.hasPrefix("app.room_summary:"):
            if error == nil { roomUsageCame(f) }
        case let id where id.hasPrefix("app.private"):
            // Refused, as for an agent in a group chat: said.
            if let error { notice = error }
        case let id where id.hasPrefix("app.context"):
            // Compact now, or Start a fresh session: the chat shows what came of it, and
            // a refusal, as while the agent is answering, is said.
            if let error { notice = error }
        case let id where id.hasPrefix("app.preview:"):
            // A link pasted in the composer, looked up: its preview, or its site when
            // the lookup failed.
            guard let hash = id.firstIndex(of: "#") else { break }
            let url = String(id[id.index(after: hash)...])
            linkPreviews[url] = error == nil && !f["value"]["link"].isNull ? .ready(PageLink.of(f["value"]["link"])) : .failed
        case let id where id.hasPrefix("app.folder_new"):
            // A folder made for an agent or a group chat: it goes in.
            let agent = folderFor
            folderFor = nil
            if let error {
                notice = error
            } else if let agent, let group = f["value"]["group"]["id"].string, let c = regroup(agent, group) {
                pending.append(c)
            }
        case let id where id.hasPrefix("app.agent_files"):
            // The files the @ picker asked for, unless it has asked for others since.
            guard let asking = filesAsking, asking.id == id else { break }
            filesAsking = nil
            let files = f["value"]["files"].array.map { FoundFile(path: $0["path"].text, name: $0["name"].text, place: $0["where"].text) }
            foundFiles = (asking.agent, asking.query, files)
        case let id where id.hasPrefix("app.plus_skills"):
            skills = f["value"]["skills"].array.map { PlusSkill(name: $0["name"].text, description: $0["description"].text) }
        case let id where id.hasPrefix("app.plus_routines"):
            if error == nil { takeRoutines(f["value"]["routines"].array) }
        case let id where id.hasPrefix("app.recent_files"):
            recentFiles = f["value"]["files"].array.map { RecentFile(file: FileRef($0), at: $0["at"].int ?? 0) }
        case let id where id.hasPrefix("app.agent_file.pictures"):
            // One of the pictures a reply names, for the viewer: it opens on them once
            // they're all kept, without those that couldn't be.
            guard var asked = mentionStack, let hash = id.lastIndex(of: "#"), String(id[..<hash]) == asked.id,
                  let k = Int(id[id.index(after: hash)...]), k < asked.files.count else { break }
            asked.files[k] = .some(f["value"]["file"].isNull ? nil : FileRef(f["value"]["file"]))
            mentionStack = asked
            if asked.files.allSatisfy({ $0 != nil }) {
                mentionStack = nil
                view(asked.files.compactMap { $0 ?? nil })
            }
        case let id where id.hasPrefix("app.agent_file"):
            // A file a message mentions, kept as the person's: a picture opens big, as the
            // chat's do, and anything else once it's here.
            if let error {
                notice = error
            } else if !f["value"]["file"].isNull {
                let file = FileRef(f["value"]["file"])
                if file.isImage {
                    view([file])
                } else if let frame = open(file) {
                    pending.append(frame)
                }
            }
        case let id where id.hasPrefix(draftAnswer):
            takeDraftAnswer(id, error: error)
        case let id where id.hasPrefix(bugAnswer):
            // Report on GitHub or Add to it instead: the issue's page opens (LoomBug.swift).
            takeBugAnswer(id, link: f["value"]["link"].text, error: error)
        case let id where id.hasPrefix(spoolAnswer):
            spoolAnswered(id, error: error)
        case let id where id.hasPrefix(spoolAppAnswer) || id.hasPrefix(spoolTidyAnswer):
            // Connect on one of Composio's apps, or Remove on what a sign-in replaced.
            spoolAppAnswered(id, link: f["value"]["link"].text, error: error)
        case let id where id.hasPrefix(modelBackAnswer) || id.hasPrefix(fallbackChatAnswer):
            // Switch back or New chat, on a fallback card (ModelFallback.swift).
            _ = takeFallbackAnswer(id, error: error)
        case let id where id.hasPrefix(runRetryAnswer):
            // Try again, on a failed reply's card (RunFailed.swift).
            takeRetryAnswer(id, error: error)
        case let id where id.hasPrefix(accessAnswer):
            // Allow, Ask each time or Not now, on an access card (Access.swift).
            takeAccessAnswer(id, error: error)
        case let id where id.hasPrefix(memberBackAnswer):
            // Move back, on a group chat member's backup card (MemberBackup.swift).
            takeMemberBackAnswer(id, error: error)
        case let id where id.hasPrefix(routineOnAnswer):
            // The card's own message.updated says it's on; a refusal shows on the card,
            // which still has Turn on.
            let routine = String(id.dropFirst(routineOnAnswer.count))
            routineOnSending.remove(routine)
            if let error { routineOnErrors[routine] = error }
        case let id where id.hasPrefix("app.secret_fill:"):
            // The card's own frame says how it went; a refusal shows on the card, which
            // still asks.
            if let error {
                let call = String(id.dropFirst("app.secret_fill:".count))
                secretSending.remove(call)
                secretErrors[call] = error
            }
        case let id where id.hasPrefix("app.secrets"):
            if let error {
                notice = error
            } else {
                takeSecrets(f)
            }
        case let id where id.hasPrefix("app.secret_"):
            if let error { notice = error }
            secretsStale = true
        case let id where id.hasPrefix("app.add_code"):
            if let error {
                notice = error
            } else {
                let v = f["value"]
                addCode = (v["qr"].text, v["text"].text, v["expires"].int ?? 0)
                joined = nil
            }
        case let id where id.hasPrefix("app.device_list"):
            if let error {
                notice = error
            } else {
                devices = f["value"]["devices"].array.map {
                    Device(id: $0["id"].text, name: $0["name"].text, kind: $0["kind"].text, seen: $0["seen"].int ?? 0, online: $0["online"].bool ?? false)
                }
            }
        case let id where id.hasPrefix("app.password_set"):
            if let error {
                passwordError = error
            } else {
                passwordError = nil
                hasPassword = true
            }
        default:
            if let error { notice = error }
        }
    }

    private func data(_ f: JSON) {
        guard let what = CoreList(rawValue: f["what"].text) else { return }
        let items = f["items"].array
        switch what {
        case .sidebar:
            takeSidebar(items)
        case .agents:
            agents = listed(items.map {
                Agent(id: $0["id"].text, name: $0["name"].text, color: $0["color"].text, program: $0["acp_agent"].text, shape: $0["shape"].text, drawing: points($0["drawing"]), pinned: $0["pinned"].int, order: $0["order"].int, group: $0["group"].string, hidden: !$0["hidden"].isNull, instructions: $0["instructions"].text, forLine: $0["for"].text,
                      options: $0["options"].array.map(ConfigOption.init), config: stringsOf($0["config"]), permission: $0["permission"].text,
                      isPrivate: $0["private"].bool ?? false, isolated: $0["isolated"].bool ?? false)
            })
            profileDrafts = profileDrafts.filter { agent($0.key) != nil }
            if let s = selected, agent(s) == nil { select(nil) }
        case .conversations:
            let before = conversation
            conversations = items.map(Conversation.init)
            if conversation != before { dirty.insert(.messages) }
        case .runs:
            runs = items.map {
                Run(id: $0["run"].text, conversation: $0["conversation"].text, agent: $0["agent"].text, message: $0["message"].text, quiet: !$0["routine"].text.isEmpty || !$0["worker"].text.isEmpty || ($0["quiet"].bool ?? false))
            }
            routedLive = Dictionary(items.compactMap { r in Routed.of(r).map { (r["message"].text, $0) } }, uniquingKeysWith: { a, _ in a })
        case .tools:
            tools = items.map {
                Tool(call: $0["call"].text, run: $0["run"].text, title: $0["title"].text, status: $0["status"].string, block: $0["block"].int, parent: $0["parent"].string, name: $0["name"].text, doing: $0["doing"].text, did: $0["did"].text, said: $0["said"].bool ?? false, icon: $0["icon"].text, asked: Asked($0["asked"]))
            }
        case .approvals:
            approvals = items.map { a in
                Approval(call: a["call"].text, run: a["run"].text, kind: a["tool"].text, title: a["title"].text, shown: Shown(a), canAlways: a["can_always"].bool ?? false, risky: a["risky"].bool ?? false, yes: a["yes"].string, no: a["no"].string, secret: FirstUse(a), worker: a["worker"]["lead"].string.map { WorkerOf(job: a["worker"]["job"].text, lead: $0) } ?? a["view"]["conversation"].string.map { WorkerOf(job: a["view"]["title"].text, lead: $0) })
            }
            // An answer given here is for a question that's still open.
            let open = Set(approvals.map(\.call))
            answering = answering.filter { open.contains($0.key) }
        case .outbox:
            // The outbox has only what the instance hasn't acked: keep those it queued.
            let waiting = queued.filter { $0.message != nil }
            queued = items.map(Queued.init)
            queued += waiting.filter { w in !queued.contains { $0.cid == w.cid } }
            placeQueued()
        case .devices:
            devices = items.map { Device(id: $0["id"].text, name: $0["name"].text, kind: $0["kind"].text) }
        case .messages:
            moreMessages = f["more"].bool ?? false
            messagesCame = true
            // Loom's own lines across the chat (a compaction, a fresh session) are the
            // desktop's; a watch's lines show here too, as quiet rows, the line a T3 thread
            // started from loom lands in shows as its card, and so does a routine's that
            // turned off on its own.
            messages = items.filter { !routinePrompt($0) && ($0["role"].text != "loom" || isWatchLine($0) || !threadsOf($0).isEmpty || isRoutineOffLine($0) || isFallbackLine($0) || isMemberBackupLine($0) || isChatLine($0)) }.map(messageOf)
            reaching = false
            placeQueued()
            // The tool calls these messages name.
            dirty.insert(.tools)
            // A sign-in card for a server not known to be signed in: whether it is since,
            // as on another device.
            if messages.flatMap(\.blocks).contains(where: { b in b.card.map { $0.signsIn && mcpSignedIn[$0.server] == nil } ?? false }) {
                mcpStale = true
            }
        }
    }

    /// A stored message, as the instance keeps it.
    private func messageOf(_ m: JSON) -> Message {
        var cards: [String: ActaCard] = [:]
        if case .object(let o) = m["cards"] {
            for (id, c) in o { cards[id] = ActaCard(c) }
        }
        var message = Message(id: m["id"].text, role: m["role"].text, at: m["at"].int ?? 0, blocks: m["blocks"].array.map(Block.of), from: from(m["from"].text), fromAgent: m["from"].text.hasPrefix("a_") ? m["from"].text : nil, status: m["status"].text, sources: m["sources"].array.map(Source.of).filter { !$0.url.isEmpty }, links: PageLink.all(m["links"]), named: m["mentions"].array.map { NamedFile(path: $0["path"].text, name: $0["name"].text, size: $0["size"].int ?? 0, thumb: $0["thumb"].string) }.filter { !$0.path.isEmpty }, reply: ReplyTo.of(m), pinned: !m["pinned"].isNull, routed: Routed.of(m), deleted: !m["deleted"].isNull,
                              cards: cards, made: m["made_cards"].array.map { $0["id"].text }.filter { cards[$0] != nil }, threads: threadsOf(m))
        // A person's answer to a card or a view, which that card shows in its place.
        message.via = Via(m["via"])
        message.sentTo = Via(m["sent_to"])
        message.outside = m["outside"]["name"].string
        message.reactions = Reaction.all(m["reactions"])
        message.answers = message.isPerson && ["answer", "form"].contains { k in
            if case .object = m[k] { return true }
            return false
        }
        return weftNewest(message)
    }

    /// Takes the answer to one of the MCP commands the model sent, if it is one: the
    /// servers' sign-ins, a sign-in page to open, or a sign-in finished. Its error goes on
    /// the sign-in card, not in a notice.
    private func mcpResult(_ f: JSON) -> Bool {
        let id = f["id"].text
        let error = f["error"].isNull ? nil : f["error"]["message"].string ?? f["error"]["code"].text
        if id.hasPrefix("app.mcp_list") {
            if error == nil {
                var signed: [String: String] = [:]
                for s in f["value"]["servers"].array where s["sign_in"].text == "signed_in" {
                    signed[s["name"].text] = s["signed_in_as"].text
                }
                mcpSignedIn = signed
                mcpServers = f["value"]["servers"].array.map(McpServer.init)
            }
            return true
        }
        func after(_ prefix: String) -> String? {
            id.hasPrefix(prefix) ? String(id.dropFirst(prefix.count)) : nil
        }
        if let server = after("app.mcp_sign_in:") {
            if let error {
                signInEnded(server, error: error)
            } else if let url = URL(string: f["value"]["url"].text), ["https", "http"].contains(url.scheme?.lowercased()) {
                toSignIn = (server, url)
            } else {
                signInEnded(server, error: "The instance gave no page to sign in on.")
            }
            return true
        }
        if let server = after("app.mcp_signed_in:") {
            mcpSigning.remove(server)
            if let error {
                mcpSignInErrors[server] = error
            } else {
                mcpSignInErrors[server] = nil
                let name = f["value"]["server"].string ?? server
                mcpSignedIn[name] = f["value"]["signed_in_as"].text
            }
            mcpStale = true
            return true
        }
        return false
    }

    /// Who sent a person message other than the person: another agent. (A routine's
    /// prompt isn't shown.)
    private func from(_ id: String) -> String? {
        id.hasPrefix("a_") ? agent(id)?.name ?? "Another agent" : nil
    }

    /// A message an event carries, for the chat open (`message.created` or
    /// `message.updated`): in its place, or at the end of the stored ones, before the
    /// queued ones, as the page read again will have it. One the chat doesn't show (a
    /// routine's prompt, loom's own lines) isn't put in, nor any before the chat's page
    /// has come.
    private func placeMessage(_ kind: String, _ m: JSON) {
        guard messagesCame, kind == "message.created" || kind == "message.updated", case .object = m else { return }
        guard !routinePrompt(m), m["role"].text != "loom" || isWatchLine(m) || !threadsOf(m).isEmpty || isRoutineOffLine(m) || isFallbackLine(m) || isMemberBackupLine(m) || isChatLine(m) else { return }
        let message = messageOf(m)
        if let i = messages.firstIndex(where: { !$0.queued && $0.id == message.id }) {
            messages[i] = message
        } else if kind == "message.created" {
            messages.insert(message, at: messages.firstIndex { $0.queued } ?? messages.endIndex)
            placeQueued()
        }
    }

    /// The chat's row the message `id` is drawn in (`sentRows`).
    func row(_ id: String) -> String { sentRows[id] ?? id }

    /// The queued messages for the shown chat go after its stored ones.
    private func placeQueued() {
        messages.removeAll { $0.queued }
        // Those whose message is here now are done with.
        queued.removeAll { q in q.message.map { m in messages.contains { $0.id == m } } ?? false }
        let conversation = self.conversation
        for q in queued {
            if let m = q.message, messages.contains(where: { $0.id == m }) { continue }
            let here = q.conversation.map { $0 == conversation } ?? (q.agent != nil && q.agent == selected)
            guard here else { continue }
            var text = q.text
            if q.files > 0 {
                let files = q.files == 1 ? "1 file" : "\(q.files) files"
                text = text.isEmpty ? files : "\(text)\n\n\(files)"
            }
            messages.append(Message(id: q.cid, role: "person", at: .max, blocks: [.text("text", text)], queued: true, reply: q.reply))
        }
    }

    /// What a view's script copied from a press here (protocol.md, "Views"): words go on
    /// the clipboard at once, and a picture once its file is here.
    func viewCopy(_ f: JSON) {
        if let words = f["text"].string {
            toCopy.append(.text(words))
            return
        }
        let sha = f["file"].text
        guard !sha.isEmpty else { return }
        if let path = files[sha] {
            toCopy.append(.picture(path))
            return
        }
        let get = id("app.get")
        getting[get] = (sha, false)
        copyGets.insert(get)
        pending.append(["t": "file.get", "id": JSON(get), "file": JSON(sha), "name": JSON(f["name"].text)])
    }

    /// The picture `view.export` made for a view's menu, or why it didn't: onto the
    /// clipboard, or fetched to be offered to Files.
    func viewExported(_ ask: String, _ f: JSON) {
        guard let out = viewOuts.removeValue(forKey: ask) else { return }
        if !f["error"].isNull {
            notice = "The picture couldn't be made: \(f["error"]["message"].text)"
            return
        }
        let made = f["value"]
        if out == .copy {
            viewCopy(made)
            return
        }
        let sha = made["file"].text
        guard !sha.isEmpty else { return }
        let name = made["name"].string ?? "View.png"
        if let path = files[sha] {
            toSave = SavedPicture(path: path, name: name)
            return
        }
        let get = id("app.get")
        getting[get] = (sha, false)
        saveGets[get] = name
        pending.append(["t": "file.get", "id": JSON(get), "file": JSON(sha), "name": JSON(name)])
    }

    private func fileCame(_ f: JSON) {
        if viewFileCame(f) { return }
        let id = f["id"].text
        let error = f["error"].isNull ? nil : f["error"]["message"].text
        if let i = attachments.firstIndex(where: { $0.id == id }) {
            if error == nil, !f["file"].isNull {
                attachments[i].file = FileRef(f["file"])
            } else {
                attachments[i].error = error ?? "It didn't go up."
            }
            return
        }
        if parkedFileCame(id, file: error == nil && !f["file"].isNull ? FileRef(f["file"]) : nil, error: error) { return }
        guard let (key, open) = getting.removeValue(forKey: id) else { return }
        let copy = copyGets.remove(id) != nil
        let save = saveGets.removeValue(forKey: id)
        if error == nil, let path = f["path"].string {
            files[key] = path
            if open { toOpen = URL(fileURLWithPath: path) }
            if copy { toCopy.append(.picture(path)) }
            if let name = save { toSave = SavedPicture(path: path, name: name) }
        } else if open || copy || save != nil {
            notice = error ?? "The file couldn't be fetched."
        }
    }

    // MARK: What the app sends

    /// The frames to send the core for the lists that changed, and the thumbnails the
    /// shown chat needs.
    func fetches() -> [JSON] {
        var out: [JSON] = pending
        pending = []
        var lists = dirty
        dirty = []
        // The sidebar groups the agents by what they are, and who's waiting by the
        // questions open in their runs.
        if !lists.isDisjoint(with: [.agents, .runs, .approvals, .conversations]) { lists.insert(.sidebar) }
        if mcpStale {
            mcpStale = false
            out.append(["t": "cmd", "id": JSON(id("app.mcp_list")), "name": "mcp.list"])
        }
        if programsWanted {
            programsWanted = false
            out.append(["t": "cmd", "id": "app.acp", "name": "acp.list"])
        }
        computerFetches(&out)
        workersFetches(&out)
        for l in CoreList.allCases where lists.contains(l) {
            if l == .messages {
                guard let conversation else {
                    // No chat yet: there's nothing to come.
                    messages = []
                    messagesCame = selected != nil
                    placeQueued()
                    continue
                }
                out.append(["t": "core.get", "id": "app.messages", "what": "messages", "conversation": JSON(conversation), "limit": JSON(200 + messagesMore)])
            } else if l == .tools {
                // Only the calls the shown chat's blocks name, and the runs going on: a
                // heavy user has tens of thousands of calls, and this comes at each one.
                let calls = messages.flatMap(\.blocks).compactMap(\.call)
                out.append(["t": "core.get", "id": "app.tools", "what": "tools", "calls": JSON(calls), "runs": JSON(runs.map(\.id))])
            } else if l == .devices && synced {
                // From the instance, with when each was last connected.
                out.append(["t": "cmd", "id": JSON(id("app.device_list")), "name": "device.list"])
            } else {
                out.append(["t": "core.get", "id": JSON("app.\(l.rawValue)"), "what": JSON(l.rawValue)])
            }
        }
        if secretsStale {
            secretsStale = false
            out.append(["t": "cmd", "id": JSON(id("app.secrets")), "name": "secret.list"])
        }
        if routinesStale && synced {
            routinesStale = false
            out.append(["t": "cmd", "id": JSON(id("app.plus_routines")), "name": "routine.list", "args": [:]])
            // And the open routine's runs, which a run that ended changed.
            if let f = loadRoutineRuns(routineRunsFor) { out.append(f) }
            if let r = routineRunsFor {
                out.append(loadRoutineState(r))
                out.append(loadRoutineVersions(r))
            }
        }
        // The shown chat's pins, for the count on its header and the Pinned sheet: as many
        // as are loaded, and at least a page. Never a thread's.
        let chat = thread == nil ? conversation : nil
        if chat != pinsFor {
            pinsFor = chat
            pins = []
            pinsCount = 0
            pinsMore = false
            pinsLoading = false
            unpinned = nil
            pinsStale = chat != nil
        }
        if pinsStale, let chat {
            pinsStale = false
            out.append(["t": "cmd", "id": "app.pins", "name": "messages.pinned", "args": ["conversation": JSON(chat), "limit": JSON(min(max(pins.count, Model.pinsPage), 100))]])
        }
        let shownNow = self.shown
        let shownBlocks = shownNow.flatMap(\.blocks)
        var wanted = shownBlocks.compactMap(\.file).filter(\.isImage).map(\.file)
        // The icons of the badges on its cards and its questions.
        let cardBadges = shownBlocks.compactMap { $0.card?.badge }
        let askBadges = approvals.flatMap { $0.shown.badges + $0.shown.steps.compactMap(\.badge) }
        wanted += (cardBadges + askBadges).flatMap(\.icons)
        // The icons of the sites its messages link to. A page's picture is shown only
        // under a pointer, which the iPhone hasn't, so it isn't fetched.
        wanted += shownNow.flatMap { $0.links.values.compactMap(\.icon) }
        // And the links pasted in the composer.
        for case .ready(let l) in linkPreviews.values { if let icon = l.icon { wanted.append(icon) } }
        // The thumbnails of the pictures its replies name.
        wanted += shownNow.flatMap { $0.named.compactMap(\.thumb) }
        // And the pictures of its pins, which may be older than what's loaded.
        let pinBlocks = pins.flatMap(\.message.blocks)
        wanted += pins.flatMap { $0.message.blocks.compactMap(\.file).filter(\.isImage).map(\.file) + $0.message.named.compactMap(\.thumb) }
        // And those of pictures sent before and picked to go again, which the composer
        // has no file of its own to draw.
        wanted += attachments.filter { $0.path.isEmpty && isPicture($0.name) }.compactMap { $0.file?.file }
        // And the icons Spools' entries and the person's servers gave of their own.
        wanted += (spools.entries + spools.search.entries).compactMap(\.badge).flatMap(\.icons) + mcpServers.compactMap(\.badge).flatMap(\.icons)
        // What the Acta cards and the T3 threads of the chat need asked.
        out += cardFetches(now: nowMs())
        out += t3Fetches()
        out += readFrames()
        var gettingKeys = Set(getting.values.map(\.key))
        for sha in Set(wanted) {
            let key = "\(sha).thumb"
            if files[key] != nil || !gettingKeys.insert(key).inserted { continue }
            let id = id("app.get")
            getting[id] = (key, false)
            out.append(["t": "file.get", "id": JSON(id), "file": JSON(sha), "thumb": true])
        }
        // The pictures of the pages its agents made, whole, in the light and the dark.
        let pages = (shownBlocks + pinBlocks).compactMap(\.file).filter(\.isPage)
        for sha in Set(pages.flatMap { [$0.picture?.file, $0.pictureDark?.file].compactMap { $0 } }) {
            if files[sha] != nil || !gettingKeys.insert(sha).inserted { continue }
            let id = id("app.get")
            getting[id] = (sha, false)
            out.append(["t": "file.get", "id": JSON(id), "file": JSON(sha), "name": "page.jpg"])
        }
        // And each page itself, which the chat shows live over its picture (LOO-99).
        for f in Dictionary(pages.map { ($0.file, $0) }, uniquingKeysWith: { a, _ in a }).values {
            if files[f.file] != nil || !gettingKeys.insert(f.file).inserted { continue }
            let id = id("app.get")
            getting[id] = (f.file, false)
            out.append(["t": "file.get", "id": JSON(id), "file": JSON(f.file), "name": JSON(f.name.isEmpty ? "page.html" : f.name)])
        }
        // The pictures views show, whole, and the app open on its own; a sound's or a
        // video's file by its own name, so its player knows its kind.
        let viewBlocks = shownBlocks + pinBlocks
        let names = weftMediaNames(viewBlocks.compactMap(\.view) + [apps.view].compactMap { $0 })
        for sha in weftPictures(viewBlocks).union(apps.view?.pictures ?? []) {
            if files[sha] != nil || !gettingKeys.insert(sha).inserted { continue }
            let id = id("app.get")
            getting[id] = (sha, false)
            out.append(["t": "file.get", "id": JSON(id), "file": JSON(sha), "name": JSON(names[sha] ?? "picture")])
        }
        // And each video sent in the chat, whole and by a name with its end, as a view's
        // is: its player needs the file (docs/chat.md, "Videos").
        for f in viewBlocks.compactMap(\.file).filter(\.isVideo) {
            if files[f.file] != nil || !gettingKeys.insert(f.file).inserted { continue }
            let id = id("app.get")
            getting[id] = (f.file, false)
            out.append(["t": "file.get", "id": JSON(id), "file": JSON(f.file), "name": JSON(f.videoName)])
        }
        // And each view's tree for what was picked in it, again where it changed.
        out += weftSettle()
        // The pictures of the person's own emoji, and anyone's in the chat.
        let words = shown.flatMap(\.blocks).map(\.text)
        out += emoji.fetches(wanted: words.flatMap { Emoji.tokens($0).map(\.id) })
        return out
    }

    /// The next message, with the attachments that are up and each mention the composer
    /// put in that's still there as its link. Nil while one is still going up, or with
    /// nothing to send.
    func send(_ text: String, mentions: [Mention] = []) -> JSON? {
        guard let agent = selected, !uploading else { return nil }
        // An agent's name typed after @ without the picker is a mention too.
        let text = withReplyMentions(withMentionLinks(text, mentions), agents: agents.map { (id: $0.id, name: $0.name) }, files: [], agent: agent).trimmingCharacters(in: .whitespacesAndNewlines)
        let files = attachments.compactMap { $0.file?.file }
        if text.isEmpty && files.isEmpty { return nil }
        // Words typed while a choices card waits answer it, in the person's own words; a
        // message with files, or one replying to something, is a message of its own.
        let answers = files.isEmpty && replyingHere == nil ? choicesWaiting : nil
        attachments = []
        dropped = []
        var frame: [String: JSON] = ["t": "send", "agent": JSON(agent), "text": JSON(text)]
        if let answers { answerWith(&frame, answers, typed: true) }
        // Into the conversation the chat shows: a thread an agent made while it's open, or
        // the agent's chat, which the core finds (and makes) while there's none. Into a
        // group chat, the instance picks who answers.
        if let room {
            frame.removeValue(forKey: "agent")
            frame["conversation"] = JSON(room)
        } else if let shown = conversation {
            frame["conversation"] = JSON(shown)
        }
        if !files.isEmpty { frame["files"] = JSON(files) }
        if let r = replyingHere {
            var reply: [String: JSON] = ["message": JSON(r.message)]
            if r.part { reply["quote"] = JSON(r.text) }
            if r.ask { reply["ask"] = true }
            frame["reply"] = .object(reply)
        }
        replying = nil
        return .object(frame)
    }

    // MARK: Replying to a message (docs/chat.md, "Replying to a message")

    /// Starts a reply to the chat's message `message`: to the part `quote` when one was
    /// selected, asking about it with `ask`.
    func reply(to message: String, quote: String? = nil, ask: Bool = false) {
        guard let m = messages.first(where: { $0.id == message && !$0.live && !$0.queued }) else { return }
        replying = ReplyTo.to(m, agent: selected ?? "", quote: quote, ask: ask)
    }

    /// What the message being written replies to, while it's in the chat on screen.
    var replyingHere: ReplyTo? {
        guard let r = replying, messages.contains(where: { $0.id == r.message }) else { return nil }
        return r
    }

    // MARK: Pinned messages (docs/chat.md, "Pinned messages")

    /// How many pins the Pinned sheet asks for at a time.
    static let pinsPage = 30

    /// Pins a message of the chat, or takes its pin off.
    func pin(_ message: String, _ pinned: Bool) -> JSON {
        ["t": "cmd", "id": JSON(id("app.pin")), "name": "message.pin", "args": ["message": JSON(message), "pinned": JSON(pinned)]]
    }

    /// The next page of older pins, while there are more and none are being asked for.
    func loadMorePins() -> JSON? {
        guard pinsMore, !pinsLoading, let chat = pinsFor, let last = pins.last else { return nil }
        pinsLoading = true
        return ["t": "cmd", "id": "app.pins.more", "name": "messages.pinned", "args": ["conversation": JSON(chat), "before": JSON(last.id), "limit": JSON(Model.pinsPage)]]
    }

    /// Takes a pin off from the Pinned sheet: it goes from the list at once, kept for Undo,
    /// which puts it back where it was.
    func unpin(_ message: String) -> JSON? {
        guard let at = pins.firstIndex(where: { $0.id == message }) else { return nil }
        unpinned = (pins.remove(at: at), at)
        pinsCount = max(pinsCount - 1, 0)
        return pin(message, false)
    }

    /// Puts the pin last taken off back, at its place and with its time.
    func undoUnpin() -> JSON? {
        guard let u = unpinned else { return nil }
        let (p, at) = (u.pin, u.at)
        unpinned = nil
        if !pins.contains(where: { $0.id == p.id }) {
            pins.insert(p, at: min(at, pins.count))
            pinsCount += 1
        }
        return ["t": "cmd", "id": JSON(id("app.pin")), "name": "message.pin", "args": ["message": JSON(p.id), "pinned": true, "at": JSON(p.at)]]
    }

    /// Undo's time is up.
    func forgetUnpinned() { unpinned = nil }

    /// Asks for more of the chat's older messages, to reach one a quote goes to. False when
    /// the chat has no more.
    func loadFurtherBack() -> Bool {
        guard moreMessages, messagesMore < 1800 else { return false }
        messagesMore += 200
        reaching = true
        dirty.insert(.messages)
        return true
    }

    /// Starts sending a file for the next message.
    func attach(path: String, name: String) -> JSON {
        let id = id("app.up")
        attachments.append(Attachment(id: id, name: name, path: path))
        return ["t": "file.upload", "id": JSON(id), "path": JSON(path)]
    }

    /// Keeps the files for the next message in step with their pieces in the composer,
    /// `shown` (the attachments' ids, in the order they're written), as
    /// desktop/src/model.rs's `sync_attachments`: a file whose piece was taken out is
    /// dropped, and comes back when an undo puts it back.
    func syncAttachments(_ shown: [String]) {
        let all = attachments + dropped
        let kept = shown.compactMap { id in all.first { $0.id == id } }
        let gone = all.filter { a in !shown.contains(a.id) }
        if kept.map(\.id) != attachments.map(\.id) { attachments = kept }
        if gone.map(\.id) != dropped.map(\.id) { dropped = gone }
    }

    /// Looks up a link pasted in the composer (`link.preview`), unless it has been.
    func previewLink(_ url: String) -> JSON? {
        switch linkPreviews[url] {
        case .loading, .ready: return nil
        default: break
        }
        linkPreviews[url] = .loading
        return ["t": "cmd", "id": JSON(id("app.preview:") + "#" + url), "name": "link.preview", "args": ["url": JSON(url)]]
    }

    /// Opens a file: at once if it's here, or once it's fetched.
    func open(_ f: FileRef) -> JSON? {
        if let path = files[f.file] {
            toOpen = URL(fileURLWithPath: path)
            return nil
        }
        let id = id("app.get")
        getting[id] = (f.file, true)
        return ["t": "file.get", "id": JSON(id), "file": JSON(f.file), "name": JSON(f.name)]
    }

    // MARK: Mentions

    /// A reply's words with what it mentions as the person's messages show it
    /// (`withReplyMentions`), so the person sees the same whoever wrote them.
    func replyWords(_ m: Message, _ text: String) -> String {
        withReplyMentions(text, agents: agents.map { (id: $0.id, name: $0.name) }, files: m.named, agent: selected ?? "")
    }

    /// What a message's words need to show their links and mentions: the icons of the
    /// sites it links to and the thumbnails of the pictures sent with it, once they're
    /// fetched, and the agents it mentions.
    func inline(_ m: Message) -> Inline {
        var out = Inline()
        out.cards = m.cards
        for (url, link) in m.links {
            if let icon = link.icon, let path = files["\(icon).thumb"] { out.icons[url] = path }
        }
        for f in m.blocks.compactMap(\.file) where f.isImage {
            if let path = files["\(f.file).thumb"] { out.icons["loom-file:\(f.file)"] = path }
        }
        // A picture a reply names, by its tiny thumbnail where it's named.
        for n in m.named {
            if let thumb = n.thumb, let path = files["\(thumb).thumb"] { out.icons[fileMention(agent: selected ?? "", path: n.path, name: n.name).link] = path }
        }
        // A reply names agents as @Name, which become links only as it's shown.
        let words = m.role == "agent" ? m.blocks.map { replyWords(m, $0.text) } : m.blocks.map(\.text)
        for w in words {
            for t in Emoji.tokens(w) { out.emoji[t.id] = emoji.paths[t.id] }
        }
        if words.contains(where: { $0.contains("loom:agent/") }) {
            for a in agents where words.contains(where: { $0.contains("loom:agent/\(a.id))") }) {
                out.agents[a.id] = a
            }
        }
        return out
    }

    /// Asks for the files in the shown agent's folder and the shared one that match
    /// `query`, for the composer's @ picker, unless it has them or is asking already.
    func findFiles(_ query: String) -> JSON? {
        guard let agent = selected else { return nil }
        if foundFiles.agent == agent && foundFiles.query == query { return nil }
        if let a = filesAsking, a.agent == agent, a.query == query { return nil }
        let id = id("app.agent_files")
        filesAsking = (id, agent, query)
        return ["t": "cmd", "id": JSON(id), "name": "agent.files", "args": ["agent": JSON(agent), "query": JSON(query)]]
    }

    /// The @ picker's choices for `query`: the person's other agents whose names have it,
    /// those starting with it first, at most five, then at most eight of the files found
    /// for it.
    func picks(_ query: String) -> [Pick] {
        let q = query.lowercased()
        // An empty query matches every agent, which `contains` wouldn't say.
        // In a group chat, its members, the selected one too.
        let members = roomOpen?.members
        let matching = agents.filter { a in (members?.contains(a.id) ?? (a.id != selected)) && (q.isEmpty || a.name.lowercased().contains(q)) }
        let starting = matching.filter { $0.name.lowercased().hasPrefix(q) }
        let rest = matching.filter { !$0.name.lowercased().hasPrefix(q) }
        var out: [Pick] = []
        // In a group chat, @everyone first: every member answers (docs/chat.md, "The router").
        if let members, ["everyone", "alle", "all"].contains(where: { $0.hasPrefix(q) }) {
            out.append(.everyone(count: members.count))
        }
        out += (starting + rest).prefix(5).map { a in
            let line = a.instructions.split(separator: "\n").lazy.map { $0.trimmingCharacters(in: .whitespaces) }.first { !$0.isEmpty } ?? ""
            let about = String(line.drop { $0 == "#" || $0 == " " }.prefix(48))
            return .agent(a, about: about)
        }
        if foundFiles.agent == selected && foundFiles.query == query {
            out += foundFiles.files.prefix(8).map { .file($0) }
        }
        return out
    }

    /// The composer's text with what the @ picker chose in place of the @ at `at` and
    /// what follows it, and a space after, with the mention it put in.
    func pick(_ pick: Pick, at: Int, in text: String) -> (text: String, mention: Mention)? {
        guard at <= text.count else { return nil }
        let mention: Mention
        switch pick {
        case .agent(let a, _): mention = agentMention(id: a.id, name: a.name)
        // A group chat has no agent selected; only a file needs one.
        case .everyone: mention = agentMention(id: everyoneId, name: "everyone")
        case .file(let f):
            guard let agent = selected else { return nil }
            mention = fileMention(agent: agent, path: f.path, name: f.name)
        }
        return (String(text.prefix(at)) + mention.words + " ", mention)
    }

    // MARK: The composer's + menu (docs/chat.md, "The composer's + menu")

    /// Asks for what the + menu lists: the person's skills, their routines, and the files
    /// sent lately in their chats.
    func loadPlus() -> [JSON] {
        [
            ["t": "cmd", "id": JSON(id("app.plus_skills")), "name": "skill.list", "args": [:]],
            ["t": "cmd", "id": JSON(id("app.plus_routines")), "name": "routine.list", "args": [:]],
            ["t": "cmd", "id": JSON(id("app.recent_files")), "name": "files.recent", "args": ["limit": 50]],
            askT3Servers(),
        ]
    }

    /// The + menu's groups, in order: what adds to the message and what it does. With
    /// something typed in its search, every group's rows that match it instead, the lists
    /// beside the menu among them, names that start with it first, as
    /// desktop/src/model.rs's `plus_groups`.
    func plusGroups(_ query: String) -> [[PlusRow]] {
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        if q.isEmpty {
            var act: [PlusRow] = [.open(.skills), .open(.routines)]
            if hasActa { act.append(.boards) }
            if !t3.servers.isEmpty { act.append(.startT3) }
            return [[.attach, .open(.recent), .emoji], act]
        }
        func found<T>(_ rows: [T], _ name: (T) -> (String, String), _ row: (T) -> PlusRow) -> [PlusRow] {
            let hits = rows.compactMap { r -> (Bool, T)? in
                let (n, also) = name(r)
                if n.lowercased().contains(q) { return (n.lowercased().hasPrefix(q), r) }
                return also.lowercased().contains(q) ? (false, r) : nil
            }
            return (hits.filter(\.0) + hits.filter { !$0.0 }).map { row($0.1) }
        }
        var add: [PlusRow] = "attach files".contains(q) ? [.attach] : []
        if "emoji".contains(q) { add.append(.emoji) }
        add += found(recentFiles, { ($0.file.name, "") }, PlusRow.file)
        var act = found(skills, { ($0.name, $0.description) }, PlusRow.skill)
            + found(plusRoutines, { ($0.name, "") }, PlusRow.routine)
        if hasActa && "boards".contains(q) { act.append(.boards) }
        if !t3.servers.isEmpty && "start a t3 thread".contains(q) { act.append(.startT3) }
        return [add, act].filter { !$0.isEmpty }
    }

    /// The list a row of the + menu opens.
    func plusSub(_ which: PlusSub) -> [PlusRow] {
        switch which {
        case .recent: recentFiles.map(PlusRow.file)
        case .skills: skills.map(PlusRow.skill)
        case .routines: plusRoutines.map(PlusRow.routine)
        }
    }

    /// The person's routines as the + menu lists them, this agent's first.
    var plusRoutines: [PlusRoutine] {
        routines.filter { $0.agent == selected } + routines.filter { $0.agent != selected }
    }

    /// A file from the + menu's recent files, for the next message: it's on the instance
    /// already, so nothing goes up. Whether it was added, which it isn't when it waits
    /// already.
    /// Where an attached picture is drawn from: its file on this phone, or for one sent
    /// before and picked to go again, its thumbnail once that has come.
    func picturePath(_ a: Attachment) -> String {
        guard a.path.isEmpty else { return a.path }
        return a.file.flatMap { files["\($0.file).thumb"] } ?? ""
    }

    func attachSent(_ f: FileRef) -> Bool {
        if attachments.contains(where: { $0.file?.file == f.file }) { return false }
        attachments.append(Attachment(id: id("app.sent"), name: f.name, path: "", file: f))
        return true
    }

    /// Deletes a message for every device, leaving a mark in its place (docs/chat.md,
    /// "Deleting a message"). The mark comes back with `message.updated`.
    func deleteMessage(_ message: String) -> JSON {
        ["t": "cmd", "id": JSON(id("app.unsay")), "name": "message.delete", "args": ["message": JSON(message)]]
    }

    /// Runs a routine now, from the + menu.
    func runRoutine(_ id: String) -> JSON {
        ["t": "cmd", "id": JSON(self.id("app.routine_run")), "name": "routine.run", "args": ["id": JSON(id)]]
    }

    /// Opens a file a message mentions, from its `loom:file/AGENT/PATH` link: the
    /// instance keeps it as the person's first, then it's fetched and shown.
    func openFileMention(_ link: String) -> JSON? {
        guard case .file(let agent, let path) = LinkTo(link) else { return nil }
        return ["t": "cmd", "id": JSON(id("app.agent_file")), "name": "agent.file", "args": ["agent": JSON(agent), "path": JSON(path)]]
    }

    /// Opens a file sent with a message where its name links to it: a picture big, to
    /// page through, and anything else once it's fetched.
    func openAttached(_ sha: String) -> JSON? {
        guard let f = shown.flatMap(\.blocks).compactMap(\.file).first(where: { $0.file == sha }) else { return nil }
        if f.isImage {
            view([f])
            return nil
        }
        return open(f)
    }

    /// Opens the viewer on the pictures a reply names, at the first: the instance keeps
    /// each as the person's first, and the viewer opens once they're all kept.
    func viewNamed(_ named: [NamedFile]) -> [JSON] {
        guard let agent = selected, !named.isEmpty else { return [] }
        let group = id("app.agent_file.pictures")
        mentionStack = (group, Array(repeating: nil, count: named.count))
        return named.enumerated().map { k, n in
            ["t": "cmd", "id": JSON("\(group)#\(k)"), "name": "agent.file", "args": ["agent": JSON(agent), "path": JSON(n.path)]]
        }
    }

    /// Shows a stack of pictures big, at its first.
    func view(_ stack: [FileRef]) {
        guard !stack.isEmpty else { return }
        viewing = Viewing(stack: stack)
    }

    /// Opens the pictures attached in the composer with these ids in the viewer, each
    /// drawn from its copy on this phone while there is one, so it shows before it's gone
    /// up, and with a bin that takes the one shown out of the message (`remove`).
    func viewAttached(_ ids: [String], remove: @escaping (String) -> Void) {
        var stack: [FileRef] = []
        var attached: [String] = []
        for id in ids {
            guard let a = attachments.first(where: { $0.id == id }) else { continue }
            if !a.path.isEmpty {
                let key = "attached:\(a.id)"
                files[key] = a.path
                stack.append(FileRef(file: key, name: a.name, mime: "image/jpeg", size: 0))
            } else if let f = a.file {
                stack.append(f)
            } else {
                continue
            }
            attached.append(a.id)
        }
        guard !stack.isEmpty else { return }
        viewing = Viewing(stack: stack, attached: attached, remove: remove)
    }

    /// Fetches a picture whole, for the viewer, unless it's here or on its way.
    func whole(_ f: FileRef) -> JSON? {
        if files[f.file] != nil || getting.values.contains(where: { $0.key == f.file }) { return nil }
        let id = id("app.get")
        getting[id] = (f.file, false)
        return ["t": "file.get", "id": JSON(id), "file": JSON(f.file), "name": JSON(f.name)]
    }

    func login(server: String, username: String, password: String, device: JSON) -> JSON {
        loggingIn = true
        loginError = nil
        var frame: [String: JSON] = ["t": "login", "id": JSON(id("app.login")), "username": JSON(username.trimmingCharacters(in: .whitespaces)),
                                     "password": JSON(password), "device": device]
        // Left out, the core uses the instance it last knew.
        let server = server.trimmingCharacters(in: .whitespaces)
        if !server.isEmpty { frame["server"] = JSON(server) }
        return .object(frame)
    }

    /// Joins the instance in a code another device shows under Add a device: its QR
    /// code's text, the link, or the code pasted. It waits for a yes on that device.
    func link(qr: String, device: JSON) -> JSON {
        loggingIn = true
        loginError = nil
        loginFailed = nil
        adding = nil
        askOn = []
        return ["t": "link", "id": JSON(id("app.link")), "qr": JSON(qr.trimmingCharacters(in: .whitespacesAndNewlines)), "device": device]
    }

    /// What the check says while this phone waits, in parts so the names stand apart:
    /// "Say yes in loom on" the apps when one is connected, else "Open loom on" them "and
    /// say yes". At most two are named, the one that made the code first.
    var askOnWords: (before: String, names: [String], after: String) {
        let names = askOn.prefix(2).map(\.name)
        if names.isEmpty { return ("Say yes in loom on your other device", [], " if it shows the same four digits") }
        if askOn.contains(where: \.online) { return ("Say yes in loom on ", names, " if it shows the same four digits") }
        return ("Open loom on ", names, " and say yes if it shows the same four digits")
    }

    /// Stops waiting for a yes on the other device.
    func cancelLink() -> JSON {
        adding = nil
        loggingIn = false
        return ["t": "link.cancel"]
    }

    /// A new code for Add a device.
    func makeAddCode() -> JSON {
        addCode = nil
        joined = nil
        return ["t": "cmd", "id": JSON(id("app.add_code")), "name": "link.create"]
    }

    /// The asks still waiting, the ones that ran out let go.
    var openAsks: [LinkAsk] {
        let now = nowMs()
        return asks.filter { $0.expires > now }
    }

    /// The person's yes or no, here, to a device asking to be added.
    func answerAsk(_ ask: String, allow: Bool) -> JSON {
        asks.removeAll { $0.id == ask }
        return ["t": "cmd", "id": JSON(id("app.link_answer")), "name": "link.answer", "args": ["ask": JSON(ask), "allow": JSON(allow)]]
    }

    /// Asks the instance for the person's devices again, with when each was last on.
    func loadDevices() { dirty.insert(.devices) }

    /// Signs one of the person's devices out, for good.
    func removeDevice(_ device: String) -> JSON {
        devices.removeAll { $0.id == device }
        return ["t": "cmd", "id": JSON(id("app.device_revoke")), "name": "device.revoke", "args": ["device": JSON(device)]]
    }

    /// The first password of an account a link code made, which has none.
    func setPassword(_ password: String) -> JSON {
        passwordError = nil
        return ["t": "cmd", "id": JSON(id("app.password_set")), "name": "password.set", "args": ["password": JSON(password)]]
    }

    /// Stops the one reply `message` while it's going, as its Stop in a group chat does
    /// where several answer at once.
    func cancelReply(_ message: String) -> JSON? {
        guard let run = runs.first(where: { !$0.quiet && $0.message == message }) else { return nil }
        return ["t": "cancel", "run": JSON(run.id)]
    }

    /// How many replies are going in the shown chat.
    var repliesGoing: Int {
        guard let conversation else { return 0 }
        return runs.filter { !$0.quiet && $0.conversation == conversation }.count
    }

    /// Stops every reply going in the shown chat: one in an agent's chat, each

    /// member's in a group chat where several answer at once.
    func cancel() -> [JSON] {
        guard let conversation else { return [] }
        return runs.filter { !$0.quiet && $0.conversation == conversation }.map { ["t": "cancel", "run": JSON($0.id)] }
    }

    /// The person's answer to a question: its card says how at once, until the instance
    /// takes the question away.
    func approve(_ call: String, allow: Bool, always: Bool = false) -> JSON {
        answering[call] = Approval.Answer(allow: allow, always: always)
        return ["t": "approve", "call": JSON(call), "allow": JSON(allow), "always": JSON(always)]
    }

    /// An answer picked on an agent's choices card, or a reply action in a view (`about`:
    /// the reply's `message`, and its `card`, or its `view` and the `node` pressed). It
    /// goes as the person's answer, which the card keeps (docs/agents-that-do-things.md, "An answer stays on its
    /// card"); with no `about`, as a message of their own.
    func choose(_ answer: String, about: JSON = .null) -> JSON? {
        guard let agent = selected else { return nil }
        let text = answer.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty { return nil }
        var frame: [String: JSON] = ["t": "send", "agent": JSON(agent), "text": JSON(text)]
        if let room {
            frame.removeValue(forKey: "agent")
            frame["conversation"] = JSON(room)
        } else if let shown = conversation {
            frame["conversation"] = JSON(shown)
        }
        answerWith(&frame, about, typed: false)
        return .object(frame)
    }

    /// A send that answers a card or a view: it says which, and the card shows it while
    /// it's on its way.
    private func answerWith(_ frame: inout [String: JSON], _ about: JSON, typed: Bool) {
        guard case .object = about else { return }
        let cid = id("m_answer")
        frame["cid"] = JSON(cid)
        frame["answer"] = about
        if var a = Answering(.object(frame)) {
            a.typed = typed
            answersGoing[cid] = a
        }
    }

    /// The choices card of the chat's newest message, while it waits for an answer:
    /// words typed then answer it, in the person's own words (`send`).
    private var choicesWaiting: JSON? {
        guard let newest = shown.last(where: { !$0.queued && $0.role != "loom" }) else { return nil }
        for c in newest.blocks.compactMap(\.card) where c.type == "choices" && c.takesAnswers && !c.choiceAnswered {
            return ["message": JSON(newest.id), "card": JSON(c.id)]
        }
        return nil
    }

    /// Picks `value` on field `field` of the form `card` in reply `message`: an option of
    /// a choice, or a toggle on or off.
    func pickForm(message: String, card: String, field: Int, value: JSON) {
        formPicks["\(message)/\(card)/\(field)"] = value
        formErrors["\(message)/\(card)"] = nil
    }

    /// Send on the form `card` in reply `message`, with what's typed in its text and
    /// number fields: its answers go as the person's next message. Nil, saying which on
    /// the card, while a required field has nothing in it.
    func sendForm(message: String, card: String, typed: [String]) -> JSON? {
        let key = "\(message)/\(card)"
        guard let agent = selected,
              let found = messages.first(where: { $0.id == message })?.blocks.compactMap(\.card).first(where: { $0.id == card && $0.type == "form" })
        else { return nil }
        let picks = found.formFields.indices.map { formPicks["\(key)/\($0)"] ?? found.formFields[$0].value }
        switch formAnswers(found.formFields, typed: typed, picks: picks) {
        case .failure(let missing):
            formErrors[key] = "\(missing.label) needs an answer."
            return nil
        case .success(let answers):
            let cid = id("m_form")
            formErrors[key] = nil
            formSending[cid] = key
            var frame: [String: JSON] = ["t": "send", "cid": JSON(cid), "agent": JSON(agent), "text": "",
                                         "form": ["message": JSON(message), "card": JSON(card), "answers": answers]]
            // Into the chat the form is in, as `send` does: the instance takes a form's
            // answers only there.
            if let room {
                frame.removeValue(forKey: "agent")
                frame["conversation"] = JSON(room)
            } else if let shown = conversation {
                frame["conversation"] = JSON(shown)
            }
            return .object(frame)
        }
    }

    /// The person's answer to the MCP server an agent proposed on card `call`: `add`, with
    /// each secret it needs that they don't have yet, `cancel`, or `later`, for one waiting
    /// on a sign-in.
    func answerMcpAdd(_ call: String, _ answer: String, secrets: [String: String] = [:]) -> JSON {
        ["t": "cmd", "id": JSON(id("app.mcp_add")), "name": "mcp.add_answer",
         "args": ["call": JSON(call), "answer": JSON(answer), "secrets": .object(secrets.mapValues { JSON($0) })]]
    }

    /// What the person filled in on the secret card for `call`, which `agent` asked for:
    /// each field's value, and the name to keep it as where Save as is on (`keep`). Nil,
    /// saying so on the card, while a field is empty, since Fill with nothing would be a no.
    func answerSecret(agent: String, call: String, values: [String], names: [String], keep: [Bool]) -> JSON? {
        if values.isEmpty || values.contains(where: \.isEmpty) {
            secretErrors[call] = "Fill in each field, or say Not now."
            return nil
        }
        let fields: [JSON] = values.indices.map { (k) -> JSON in
            let name = k < names.count ? names[k].trimmingCharacters(in: .whitespaces) : ""
            let kept = k < keep.count && keep[k] && !name.isEmpty
            return kept ? ["value": JSON(values[k]), "save": JSON(name)] : ["value": JSON(values[k])]
        }
        secretErrors[call] = nil
        secretSending.insert(call)
        return ["t": "cmd", "id": JSON("app.secret_fill:\(call)"), "name": "browser.secret",
                "args": ["agent": JSON(agent), "fields": .array(fields)]]
    }

    /// Not now, on the secret card for `call`.
    func declineSecret(agent: String, call: String) -> JSON {
        secretErrors[call] = nil
        secretSending.insert(call)
        return ["t": "cmd", "id": JSON("app.secret_fill:\(call)"), "name": "browser.secret",
                "args": ["agent": JSON(agent), "fields": .array([])]]
    }

    /// Has the Secrets page's list read again.
    func loadSecrets() { secretsStale = true }

    func deleteSecret(_ name: String) -> JSON {
        secrets.removeAll { $0.name == name }
        return ["t": "cmd", "id": JSON(id("app.secret_delete")), "name": "secret.delete", "args": ["name": JSON(name)]]
    }

    /// Takes the site `site` off where the secret `name` may be filled in.
    func removeSecretSite(_ name: String, _ site: String) -> JSON? {
        guard let i = secrets.firstIndex(where: { $0.name == name }) else { return nil }
        secrets[i].sites.removeAll { $0 == site }
        return ["t": "cmd", "id": JSON(id("app.secret_sites")), "name": "secret.sites",
                "args": ["name": JSON(name), "sites": JSON(secrets[i].sites)]]
    }

    /// Asks the instance where to sign in to the person's MCP server `server`, with the
    /// browser coming back to `redirect` (docs/acp.md, "Signing in to MCP servers"). Its card
    /// says Signing in… until the sign-in ends; the page comes as `toSignIn`.
    func signIn(_ server: String, redirect: String) -> JSON? {
        guard mcpSigning.insert(server).inserted else { return nil }
        mcpSignInErrors[server] = nil
        return ["t": "cmd", "id": JSON("app.mcp_sign_in:\(server)"), "name": "mcp.sign_in", "args": ["name": JSON(server), "redirect": JSON(redirect)]]
    }

    /// What the browser brought back to the redirect, as it came, for the instance to
    /// swap for tokens.
    func signedIn(_ server: String, query: String) -> JSON {
        ["t": "cmd", "id": JSON("app.mcp_signed_in:\(server)"), "name": "mcp.signed_in", "args": ["query": JSON(query)]]
    }

    /// A sign-in that ended here without coming back: the card is live again, saying why.
    func signInEnded(_ server: String, error: String) {
        mcpSigning.remove(server)
        mcpSignInErrors[server] = error
    }

    // MARK: The agent list's folders (docs/chat.md, "The sidebar")

    /// Hides an agent, or shows it again.
    func hideAgent(_ agent: String, _ hidden: Bool) -> JSON {
        ["t": "cmd", "id": JSON(id("app.hide_agent")), "name": "agent.hide", "args": ["agent": JSON(agent), "hidden": JSON(hidden)]]
    }

    /// How an agent made secluded starts, under Make secluded in the long press (LOO-494),
    /// and what it loses, as Make secluded says before it does (LOO-462).
    static let privateStarts = "It starts fresh, in a sandbox of its own: only its own folder and the internet."
    static let privateLoses = privateStarts + " It loses your profile, skills, devices and connections, the shared notes, folder and tables, and messages with your other agents."

    /// Why an agent can't be made secluded on this instance (LOO-462).
    static let privateNotHere = "This computer can't keep an agent to its own folder yet."

    /// Makes an agent private, or normal again (docs/agents.md, "Secluded agents"). Made
    /// private, the instance runs it in a sandbox of its own (LOO-462). It refuses one
    /// in a group chat, or where nothing keeps it to its own folder, and says why.
    func makePrivate(_ agent: String, _ on: Bool) -> JSON {
        ["t": "cmd", "id": JSON(id("app.private")), "name": "agent.update", "args": ["agent": JSON(agent), "private": JSON(on)]]
    }

    /// Makes a folder, with `agent` in it once it's made. Nil for a blank name.
    func newFolder(_ name: String, agent: String?) -> JSON? {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else { return nil }
        folderFor = agent
        return ["t": "cmd", "id": JSON(id("app.folder_new")), "name": "group.create", "args": ["name": JSON(name)]]
    }

    /// Renames a folder. Nil for a blank name, which keeps the one it has.
    func renameFolder(_ folder: String, _ name: String) -> JSON? {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else { return nil }
        for i in sidebar.indices {
            if case .folder(let id, _, let collapsed) = sidebar[i].part, id == folder {
                sidebar[i].part = .folder(id: id, name: name, collapsed: collapsed)
            }
        }
        return ["t": "cmd", "id": JSON(id("app.folder")), "name": "group.update", "args": ["group": JSON(folder), "name": JSON(name)]]
    }

    /// Opens or shuts a folder, at once here, and on the person's other devices.
    func collapseFolder(_ folder: String, _ collapsed: Bool) -> JSON {
        for i in sidebar.indices {
            if case .folder(let id, let name, _) = sidebar[i].part, id == folder {
                sidebar[i].part = .folder(id: id, name: name, collapsed: collapsed)
            }
        }
        return ["t": "cmd", "id": JSON(id("app.folder")), "name": "group.update", "args": ["group": JSON(folder), "collapsed": JSON(collapsed)]]
    }

    /// Deletes a folder. Its agents stay, out of any folder.
    func deleteFolder(_ folder: String) -> JSON {
        ["t": "cmd", "id": JSON(id("app.folder")), "name": "group.delete", "args": ["group": JSON(folder)]]
    }

    func startFresh() -> JSON? {
        guard let agent = selected else { return nil }
        return ["t": "cmd", "id": JSON(id("app.fresh")), "name": "conversation.create", "args": ["agent": JSON(agent)]]
    }

    // MARK: The context of the chat's session (docs/acp.md, "One endless chat")

    /// How full the open chat's session context is, once its program has said. In a
    /// group chat, the session of the member that answered last.
    var context: ContextFill? {
        guard let chat = conversation else { return nil }
        return conversations.first { $0.id == chat }?.context
    }

    /// The next message the open chat's program suggests, unless the person set it aside
    /// (docs/chat.md, "A suggested next message").
    var suggestion: String? {
        guard let chat = conversation,
              let words = conversations.first(where: { $0.id == chat })?.suggestion,
              !words.isEmpty, suggestionsAside[chat] != words else { return nil }
        return words
    }

    /// Sets the open chat's suggestion aside, until another comes.
    func setSuggestionAside() {
        guard let chat = conversation, let words = suggestion else { return }
        suggestionsAside[chat] = words
    }

    /// Turns suggesting the person's next message on or off for every agent that follows
    /// the default.
    func setSuggestDefault(_ on: Bool) -> JSON {
        suggestDefault = on
        return ["t": "cmd", "id": JSON(id("app.defaults_put")), "name": "defaults.put", "args": ["suggest": JSON(on)]]
    }

    /// The context card's title: "Context", or in a group chat, whose it is.
    func contextTitle(_ fill: ContextFill) -> String {
        guard room != nil, let name = fill.agent.flatMap({ agent($0) })?.name else { return "Context" }
        return "\(name)'s context"
    }

    /// The card's name for what fills the session besides its tools' output: "Claude,
    /// words and instructions", by the program of the agent whose session it is.
    func contextRestLabel(_ fill: ContextFill) -> String {
        guard let program = (fill.agent ?? selected).flatMap({ agent($0) })?.program, !program.isEmpty else {
            return "Words and instructions"
        }
        return "\(programTitle(program)), words and instructions"
    }

    /// Compacts the open chat's session now, in a turn the person doesn't see: the chat
    /// gets the compaction's line.
    func compactNow() -> JSON? { contextCommand("conversation.compact") }

    /// Starts the open chat's next turn in a fresh session, given the newest of the chat.
    func freshSession() -> JSON? { contextCommand("conversation.fresh") }

    private func contextCommand(_ name: String) -> JSON? {
        guard let chat = conversation, let fill = context else { return nil }
        var args: [String: JSON] = ["conversation": JSON(chat)]
        if room != nil, let agent = fill.agent { args["agent"] = JSON(agent) }
        return ["t": "cmd", "id": JSON(id("app.context")), "name": JSON(name), "args": .object(args)]
    }
}
