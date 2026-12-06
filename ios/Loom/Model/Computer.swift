import CoreGraphics
import Foundation

// Each agent's computer on the phone (docs/computers.md, "Agent computers", "Watching and taking
// over"), as desktop/src/model/computer.rs works it out: how it is, as `computer.state`
// says it; the one the sheet watches, and its screen's newest picture; and taking
// control, giving it back, and the person's taps, drags, scrolls and keys
// (`computer.input`).

/// An agent's computer, as `computer.state` says it.
struct AgentComputer: Equatable, Sendable {
    /// Whether the agent has one here, and why not.
    var available = false
    var why = ""
    /// `running`, `waking`, `asleep` or `off`.
    var state = ""
    /// Whether the person has control of it.
    var person = false
    /// What `computer_ask_person` said, while it waits.
    var asked = ""

    init() {}

    init(_ f: JSON) {
        available = f["available"].bool ?? false
        why = f["why"].text
        state = f["state"].text
        person = f["person"].bool ?? false
        asked = f["asked"].text
    }

    var running: Bool { state == "running" }

    /// What the sheet says while there's no screen to show.
    var status: String {
        if !available { return why.isEmpty ? "It has no computer here." : why }
        switch state {
        case "running": return ""
        case "waking": return "Waking its computer…"
        case "asleep": return "Its computer is asleep."
        default: return "Starting its computer…"
        }
    }
}

struct ComputerState {
    /// Each agent's, by agent id, as last heard.
    var of: [String: AgentComputer] = [:]
    /// Whether the instance runs computers, as acp.list says.
    var here = false
    /// The agent whose computer the sheet watches.
    var watching: String?
    /// The size the sheet shows the screen at, in the phone's pixels, as the instance was
    /// last told.
    var size: (Int, Int)?
    /// The screen's newest picture, and the screen's own size, which input is in.
    var picture: Data?
    var screen = (width: 1920.0, height: 1080.0)
    /// As video (LOO-805): the newest picture its access units made, the decoder they
    /// go through in order, and whether it's had a key frame to start from.
    var decoded: CGImage?
    var video: ScreenVideo?
    var keyed = false
    /// What was watched is watched again after a reconnect.
    var rewatch = false
    /// The agents whose computer this phone has asked about since it connected.
    var asked: Set<String> = []
}

private let watchId = "app.computer_watch"
private let handId = "app.computer_hand"
private let inputId = "app.computer_input"

extension Model {
    /// `agent`'s computer, as last heard.
    func computer(_ agent: String) -> AgentComputer {
        computers.of[agent] ?? AgentComputer()
    }

    /// Whether the chat's header shows its computer's button: where the instance runs
    /// computers and the agent has one.
    func showsComputer(_ agent: String) -> Bool {
        computers.here && computer(agent).available
    }

    /// `computer.state`, and a frame of protocol version 1 with the JPEG in base64.
    /// Whether `f` was one.
    func computerFrame(_ f: JSON) -> Bool {
        switch f["t"].text {
        case "computer.state":
            computerState(f)
            return true
        case "computer.frame":
            if let jpeg = Data(base64Encoded: f["data"].text) {
                takeScreen(head: f, jpeg: jpeg)
            }
            return true
        default:
            return false
        }
    }

    private func computerState(_ f: JSON) {
        let agent = f["agent"].text
        let c = AgentComputer(f)
        // A screen that went to sleep or off isn't the screen any more.
        if !c.running && c.state != "waking" && computers.watching == agent {
            computers.picture = nil
            computers.decoded = nil
        }
        computers.of[agent] = c
    }

    /// A binary picture from the core: the watched computer's screen. The browser's page
    /// isn't shown on the phone.
    func takePicture(_ p: Picture) {
        if p.head["t"].text == "computer.frame" { takeScreen(head: p.head, jpeg: p.jpeg) }
    }

    private func takeScreen(head: JSON, jpeg: Data) {
        guard computers.watching == head["agent"].text else { return }
        computers.screen = (head["width"].double ?? 1920, head["height"].double ?? 1080)
        guard head["codec"].text == "h264" else {
            computers.picture = jpeg
            computers.decoded = nil
            return
        }
        // As video (LOO-805): each access unit through the decoder in order, from a key
        // frame. One it can't decode has the phone watch again, which starts the cast
        // again at a key frame.
        if head["key"].bool == true {
            computers.keyed = true
            if computers.video == nil { computers.video = ScreenVideo() }
        }
        guard computers.keyed, let video = computers.video else { return }
        if let image = video.decode(jpeg) {
            computers.decoded = image
            computers.picture = nil
        } else if head["key"].bool == true {
            computers.keyed = false
            computers.video = nil
            computers.rewatch = true
        }
    }

    /// After a reconnect: what was watched is watched again, and each agent's computer
    /// asked about again.
    func computersSynced() {
        computers.rewatch = true
        computers.asked = []
    }

    /// What to send for computers: the watch again after a reconnect, and how the open
    /// chat's agent's computer is, without watching it, where the instance runs them.
    func computerFetches(_ out: inout [JSON]) {
        if computers.rewatch {
            computers.rewatch = false
            if let agent = computers.watching { out.append(watchFrame(agent)) }
        }
        guard synced, computers.here, let agent = selected, computers.watching != agent,
              computers.asked.insert(agent).inserted else { return }
        out.append(["t": "cmd", "id": JSON(id(watchId)), "name": "computer.watch", "args": ["agent": JSON(agent), "on": false]])
    }

    /// Watches `agent`'s computer, which makes or wakes it, or stops with nil, as the
    /// sheet opens and closes.
    func watchComputer(_ agent: String?) -> JSON? {
        guard computers.watching != agent else { return nil }
        computers.picture = nil
        computers.decoded = nil
        computers.video = nil
        computers.keyed = false
        let old = computers.watching
        computers.watching = agent
        if let agent { return watchFrame(agent) }
        guard let old else { return nil }
        return ["t": "cmd", "id": JSON(id(watchId)), "name": "computer.watch", "args": ["agent": JSON(old), "on": false]]
    }

    private func watchFrame(_ agent: String) -> JSON {
        // It decodes H.264, so its screen comes as video where the computer can (LOO-805).
        var args: [String: JSON] = ["agent": JSON(agent), "on": true, "follow": false, "codecs": ["h264"]]
        if let size = computers.size {
            args["width"] = JSON(size.0)
            args["height"] = JSON(size.1)
        }
        return ["t": "cmd", "id": JSON(id(watchId)), "name": "computer.watch", "args": .object(args)]
    }

    /// The sheet shows the screen `width` × `height` of the phone's pixels: the instance
    /// is told when that changes, rounded up to 32, so it sends pictures no bigger.
    func showScreen(width: Double, height: Double) -> JSON? {
        func up(_ v: Double) -> Int { Int((max(v, 1) / 32).rounded(.up)) * 32 }
        let size = (up(width), up(height))
        if let s = computers.size, s == size { return nil }
        computers.size = size
        guard let agent = computers.watching else { return nil }
        return watchFrame(agent)
    }

    /// Take control, or Give back, on the watched computer.
    func takeComputer(_ take: Bool) -> JSON? {
        guard let agent = computers.watching else { return nil }
        if !take { computers.of[agent]?.person = false }
        return ["t": "cmd", "id": JSON(id(handId)), "name": JSON(take ? "computer.take" : "computer.give"), "args": ["agent": JSON(agent)]]
    }

    /// The person's tap, drag, scroll, key or text on the watched computer, once they have
    /// control, in the screen's own pixels.
    func computerInput(_ input: [String: JSON]) -> JSON? {
        guard let agent = computers.watching else { return nil }
        let c = computer(agent)
        guard c.running, c.person else { return nil }
        var args = input
        args["agent"] = JSON(agent)
        return ["t": "cmd", "id": JSON(id(inputId)), "name": "computer.input", "args": .object(args)]
    }

    /// The answers to computer commands. Whether `f` was one.
    func computerResult(_ f: JSON) -> Bool {
        let id = f["id"].text
        let error = f["error"]
        if id.hasPrefix(watchId) || id.hasPrefix(handId) {
            if !f["value"]["agent"].isNull { computerState(f["value"]) }
            if !error.isNull {
                // Asked of the agent of the chat open, a refusal isn't the person's to read.
                if id.hasPrefix(handId) { notice = error["message"].string ?? error["code"].text }
                computerNotTheirs(error["code"].text)
            }
            return true
        }
        if id.hasPrefix(inputId) {
            if !error.isNull { computerNotTheirs(error["code"].text) }
            return true
        }
        return false
    }

    /// A command on the watched computer was refused: they don't have it after all.
    private func computerNotTheirs(_ code: String) {
        guard ["not_open", "not_yours"].contains(code), let agent = computers.watching else { return }
        computers.of[agent]?.person = false
    }
}
