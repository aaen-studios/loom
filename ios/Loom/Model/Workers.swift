import Foundation

// A lead's workers on the phone (docs/agents.md, "Background mode"), as desktop/src/model.rs
// works them out: each agent's, from `worker.list` and `worker.updated`; those at work
// for the chat open, for "Working on N things"; a worker's newest steps (`worker.peek`);
// and stopping one or all.

/// A worker an agent in Background mode started.
struct Worker: Identifiable, Equatable, Sendable {
    var id: String
    var agent: String
    var job: String
    /// `running`, `waiting`, `done`, `failed` or `stopped`.
    var state: String
    /// How long it had run when the instance said, and when that was here.
    var ms: Int
    var seen: Date
    var at: Int
    /// `folder`, `worktree` or `computer`.
    var place: String
    var path: String
    var lead: String
    /// What it asked its lead, while it waits.
    var asked: String

    init(_ w: JSON, now: Date = .now) {
        id = w["id"].text
        agent = w["agent"].text
        job = w["job"].text
        state = w["state"].text
        ms = w["ms"].int ?? 0
        seen = now
        at = w["at"].int ?? 0
        place = w["place"]["kind"].string ?? "folder"
        path = w["place"]["path"].text
        lead = w["lead"].text
        asked = w["asked"].text
    }

    /// Whether it's still at work: running, or waiting on its lead.
    var open: Bool { state == "running" || state == "waiting" }

    /// How long it's run by `now`, in ms.
    func ran(_ now: Date = .now) -> Int {
        state == "running" ? ms + max(0, Int(now.timeIntervalSince(seen) * 1000)) : ms
    }

    /// How long it's run, short: 48 s, 2 min, 1 h 5 min; or that it waits.
    func when(_ now: Date = .now) -> String {
        if state == "waiting" { return "Waiting" }
        let secs = ran(now) / 1000
        if secs < 60 { return "\(secs) s" }
        if secs < 3600 { return "\(secs / 60) min" }
        return "\(secs / 3600) h \(secs % 3600 / 60) min"
    }

    /// Its SF Symbol, by where it works.
    var symbol: String {
        switch place {
        case "computer": "desktopcomputer"
        case "worktree": "arrow.triangle.branch"
        default: "folder"
        }
    }
}

/// A worker's newest steps and what it's said, as `worker.peek` gives them.
struct WorkerPeek: Equatable, Sendable {
    var worker: String
    var steps: [String] = []
    var words = ""
}

struct WorkersState {
    /// Every worker this phone knows of, every agent's.
    var all: [Worker] = []
    /// Each agent's limits, by agent id: how many at once, and the day's tokens used
    /// and allowed.
    var rooms: [String: (most: Int, today: Int, budget: Int)] = [:]
    /// The agents whose workers to ask for again.
    var stale: Set<String> = []
    /// The worker whose steps show, and asking for them again.
    var peek: WorkerPeek?
    var peekStale = false
}

private let listId = "app.workers:"
private let peekId = "app.worker_peek"
private let cmdId = "app.worker_cmd"

extension Model {
    /// The workers at work for the open chat, oldest first.
    var workersHere: [Worker] {
        guard let conversation else { return [] }
        return workers.all.filter { $0.open && $0.lead == conversation }.sorted { $0.at < $1.at }
    }

    /// Asks for the open agent's workers again.
    func workersStale() {
        if let selected { workers.stale.insert(selected) }
    }

    /// Shows worker `id`'s steps.
    func peekWorker(_ id: String) {
        workers.peek = WorkerPeek(worker: id)
        workers.peekStale = true
    }

    /// Stops worker `id`.
    func stopWorker(_ id: String) -> JSON {
        ["t": "cmd", "id": JSON(self.id(cmdId)), "name": "worker.stop", "args": ["worker": JSON(id)]]
    }

    /// Stops all of `agent`'s workers.
    func stopWorkers(_ agent: String) -> JSON {
        ["t": "cmd", "id": JSON(id(cmdId)), "name": "worker.stop_all", "args": ["agent": JSON(agent)]]
    }

    func workersFetches(_ out: inout [JSON]) {
        guard synced else { return }
        for agent in workers.stale.sorted() {
            out.append(["t": "cmd", "id": JSON(listId + agent), "name": "worker.list", "args": ["agent": JSON(agent)]])
        }
        workers.stale = []
        if workers.peekStale, let p = workers.peek {
            workers.peekStale = false
            out.append(["t": "cmd", "id": JSON(peekId), "name": "worker.peek", "args": ["worker": JSON(p.worker)]])
        }
    }

    /// A `worker.updated` event, or a step of the worker peeked at.
    func workerEvent(_ kind: String, _ f: JSON) {
        if kind == "tool.started", workers.peek != nil { workers.peekStale = true }
        guard kind == "worker.updated" else { return }
        let w = Worker(f["worker"])
        if workers.peek?.worker == w.id {
            if w.open { workers.peekStale = true } else { workers.peek = nil }
        }
        // Its agent's tokens today changed once it's done.
        if !w.open { workers.stale.insert(w.agent) }
        if let i = workers.all.firstIndex(where: { $0.id == w.id }) {
            workers.all[i] = w
        } else {
            workers.all.append(w)
        }
    }

    func workersResult(_ f: JSON) -> Bool {
        let id = f["id"].text
        if id.hasPrefix(listId) {
            let agent = String(id.dropFirst(listId.count))
            let v = f["value"]
            if !v.isNull {
                workers.all.removeAll { $0.agent == agent }
                workers.all += v["workers"].array.map { Worker($0) }
                workers.rooms[agent] = (v["most"].int ?? 0, v["tokens_today"].int ?? 0, v["budget"].int ?? 0)
            }
            return true
        }
        if id == peekId {
            let v = f["value"]
            if var p = workers.peek, v["worker"]["id"].text == p.worker {
                p.steps = v["steps"].array.map(\.text)
                p.words = v["words"].text
                workers.peek = p
            }
            return true
        }
        if id.hasPrefix(cmdId) {
            if !f["error"].isNull { notice = f["error"]["message"].string ?? f["error"]["code"].text }
            return true
        }
        return false
    }
}

/// Which worker's call an approval is, and its lead's chat, where the question shows.
struct WorkerOf: Equatable, Sendable {
    var job: String
    var lead: String
}
