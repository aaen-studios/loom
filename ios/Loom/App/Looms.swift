import Foundation
import Observation

/// The looms this phone is signed in to (docs/architecture.md, "Several servers in one
/// app"), as the desktop keeps its servers: each a `Session` with a core, a cache and a
/// sign-in of its own, in a folder of its own: the first in the app's folder, each other
/// one under `servers/` (`servers/2`, `servers/3`), listed in `server-list`, and the one
/// on screen kept in `last-server`. Switching signs nothing out, and every loom stays
/// connected while the app runs, so its replies notify. Signing out of one forgets it and
/// its folder; the first's core stays, since it's the one that looks for the app's updates,
/// and comes back for the next loom added.
@MainActor
@Observable
final class Looms {
    /// Every loom's session: the first, then the others in the order they were added.
    private(set) var sessions: [Session]
    /// The loom on screen, by its folder.
    private(set) var here: String
    /// A loom being added in its sheet, until it's signed in or the person cancels: a new
    /// folder's, or the first's while it's signed out.
    private(set) var adding: Session?
    /// What Add a loom's sheet opened with: a `loom://add` link, for its code to be used.
    private(set) var addingLink: String?
    /// The names the person gave looms on this phone, by address (Rename).
    private(set) var names: [String: String]
    /// Something to say on the loom on screen once it's there, such as a loom that was
    /// signed in already.
    @ObservationIgnored private let sample: Bool?
    @ObservationIgnored private var leaving: Set<String> = []
    @ObservationIgnored private var active = true
    /// The phone's APNs token once the system gave it, for a loom added after.
    @ObservationIgnored private var pushToken: Data?
    /// Whether the list of looms is kept on the phone: not for sample frames, whose looms
    /// come from the launch.
    @ObservationIgnored private let kept: Bool

    static let namesKey = "loom.names"

    init(sample: Bool? = nil) {
        self.sample = sample
        names = UserDefaults.standard.dictionary(forKey: Looms.namesKey) as? [String: String] ?? [:]
        let args = ProcessInfo.processInfo.arguments
        #if LOOM_CORE
        kept = !(sample ?? args.contains("-sample"))
        #else
        kept = false
        #endif
        var dirs = kept ? Looms.keptDirs() : []
        // `-looms` at launch, with `-sample`: a second loom, for the screens of a phone
        // signed in to two.
        if args.contains("-looms"), !dirs.contains("servers/2") { dirs.append("servers/2") }
        let first = Session(sample: sample)
        sessions = [first] + dirs.map { Session(sample: sample, dir: $0) }
        let last = kept ? Looms.lastDir() : ""
        here = dirs.contains(last) ? last : ""
        for s in sessions { watch(s) }
        placed()
    }

    /// The loom on screen.
    var current: Session {
        sessions.first { $0.dir == here } ?? sessions[0]
    }

    /// The looms the person has, as the yarn's menu lists them: each signed in, or once
    /// out of its own accord, still listed for signing in again. The first is listed while
    /// it's signed in or is the only one.
    var listed: [Session] {
        sessions.filter { $0.dir != "" || $0.model.conn != .signedOut || sessions.count == 1 }
    }

    /// Whether the phone has several looms, which the list's pill and notifications say.
    var several: Bool { listed.count > 1 }

    /// A loom's name: the one the person gave it here, or its address's host.
    func name(_ s: Session) -> String {
        let address = s.model.server ?? ""
        if let given = names[address], !given.isEmpty { return given }
        return Looms.host(address) ?? (s.dir.isEmpty ? "loom" : "New loom")
    }

    /// An address as a loom's name reads: without its scheme, its port or a path.
    nonisolated static func host(_ address: String) -> String? {
        guard !address.isEmpty else { return nil }
        let bare = address.replacingOccurrences(of: "https://", with: "").replacingOccurrences(of: "http://", with: "").replacingOccurrences(of: "noise://", with: "")
        let host = bare.split(separator: "/").first.map(String.init) ?? bare
        return host.isEmpty ? nil : host
    }

    /// The line under a loom's name in the menu: who's signed in, and where.
    func line(_ s: Session) -> String {
        if s.model.conn == .signedOut { return "Signed out" }
        let address = Looms.host(s.model.server ?? "") ?? ""
        return [s.model.username ?? "", address].filter { !$0.isEmpty }.joined(separator: " · ")
    }

    /// Whether something new waits in a loom: a reply not read, or a question.
    func waiting(_ s: Session) -> Bool {
        s.model.conversations.contains(where: s.model.hasUnread) || !s.model.shownApprovals.isEmpty
    }

    // MARK: Switching

    /// Puts the loom in `dir` on screen, or, for one that's signed out, opens its sign-in.
    func show(_ dir: String) {
        guard let s = sessions.first(where: { $0.dir == dir }) else { return }
        if s.model.conn == .signedOut && several {
            startAdding(s)
            return
        }
        here = dir
        keepLast()
        placed()
    }

    /// Renames the loom, on this phone: its address keeps the name, and an empty one
    /// goes back to the address.
    func rename(_ s: Session, to name: String) {
        guard let address = s.model.server, !address.isEmpty else { return }
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        names[address] = trimmed.isEmpty || trimmed == Looms.host(address) ? nil : trimmed
        UserDefaults.standard.set(names, forKey: Looms.namesKey)
        placed()
    }

    // MARK: Adding and signing out

    /// Opens Add a loom: the sign-in in a sheet, with a core of its own. The first loom's,
    /// when it's signed out and off screen; a new folder's otherwise. With `link`, a
    /// `loom://add` code to use at once.
    func startAdding(_ again: Session? = nil, link: String? = nil) {
        if adding == nil {
            if let again {
                adding = again
            } else if let first = sessions.first, first.dir != here, first.model.conn == .signedOut {
                adding = first
            } else {
                let dirs = sessions.map(\.dir)
                let n = (2...).first { !dirs.contains("servers/\($0)") } ?? 2
                let dir = "servers/\(n)"
                // A folder left by one that never signed in starts afresh.
                try? FileManager.default.removeItem(at: Session.dataFolder(dir))
                let s = Session(sample: sample, signedIn: false, dir: dir)
                s.onScreen = false
                watch(s)
                if let pushToken { s.registered(pushToken: pushToken) }
                adding = s
            }
        }
        addingLink = link
        if let link, let s = adding, s.model.conn == .signedOut, !s.model.loggingIn {
            s.send(s.model.link(qr: link, device: Session.device))
        }
    }

    /// Add a loom's Cancel: a new folder's core stops and its folder goes.
    func cancelAdding() {
        guard let s = adding else { return }
        adding = nil
        addingLink = nil
        if s.model.adding != nil { s.send(s.model.cancelLink()) }
        if !sessions.contains(where: { $0 === s }) { forget(s) }
    }

    /// Signs out of the loom on screen, and only that one: another comes on screen, and
    /// a loom other than the first is forgotten with its folder.
    func signOut() {
        let s = current
        leaving.insert(s.dir)
        s.signOut()
        placed()
    }

    /// Stops a loom's core and takes it from the app, with its folder. The first stays.
    private func forget(_ s: Session) {
        guard !s.dir.isEmpty else { return }
        s.stop()
        sessions.removeAll { $0 === s }
        keepDirs()
        let folder = Session.dataFolder(s.dir)
        if folder.path.hasPrefix(Session.dataFolder().path), folder != Session.dataFolder() {
            try? FileManager.default.removeItem(at: folder)
        }
    }

    // MARK: What each core says

    private func watch(_ s: Session) {
        s.changed = { [weak self] in self?.settle() }
    }

    /// After each batch of frames from any core: a loom being added that's in now joins
    /// the list and comes on screen, one signed out of here goes, and the screen moves off
    /// a loom that's out.
    private func settle() {
        if let s = adding, s.model.me != nil {
            adding = nil
            addingLink = nil
            let address = s.model.server ?? ""
            if !address.isEmpty, let known = sessions.first(where: { $0 !== s && $0.model.server == address && $0.model.conn != .signedOut }) {
                // Signed in already: that one comes on screen, and this core goes.
                forget(s)
                here = known.dir
                known.model.notice = "This phone is signed in to \(name(known)) already."
            } else {
                if !sessions.contains(where: { $0 === s }) {
                    sessions.append(s)
                    keepDirs()
                }
                here = s.dir
            }
            keepLast()
        }
        for s in sessions where leaving.contains(s.dir) && s.model.conn == .signedOut {
            leaving.remove(s.dir)
            forget(s)
        }
        // The screen is on a loom that's in, while there's one.
        if current.model.conn == .signedOut, adding !== current,
           let other = sessions.first(where: { $0.model.conn != .signedOut && $0.model.conn != .starting }) {
            here = other.dir
            keepLast()
        }
        if !sessions.contains(where: { $0.dir == here }) { here = "" }
        placed()
    }

    /// Tells each session whether it's on screen and what notifications call it.
    private func placed() {
        let named = several
        for s in sessions {
            s.onScreen = s.dir == here
            s.label = named ? name(s) : nil
            s.model.unseen = !active || !s.onScreen
        }
    }

    // MARK: The system

    /// Someone started or stopped looking at the app: every loom's core is told, and only
    /// the one on screen reads what's open.
    func active(_ active: Bool, returning: Bool) {
        self.active = active
        for s in sessions { s.active(active, returning: returning) }
        adding?.active(active, returning: returning)
        placed()
    }

    /// The phone's APNs token, for every loom to register (`push.register` on each
    /// `welcome`).
    func registered(pushToken token: Data) {
        pushToken = token
        for s in sessions { s.registered(pushToken: token) }
        adding?.registered(pushToken: token)
    }

    /// A `loom:` address the system opened the app with. A code that adds this phone
    /// (`loom://add?…`) signs in to the first loom while it's signed out, and otherwise
    /// opens Add a loom with it. Everything else is the loom on screen's.
    func opened(_ url: URL) {
        let text = url.absoluteString
        // A chat a link names (LOO-708): on the loom whose instance it names, brought on screen.
        if let (conversation, instance) = chatLink(text) {
            guard let s = sessions.first(where: { $0.model.instance == instance }) else {
                current.model.notice = "That chat is in a loom this phone isn't signed in to."
                return
            }
            if s.dir != here { show(s.dir) }
            s.model.openChat(conversation)
            return
        }
        if text.hasPrefix("loom://add?") || text.hasPrefix("loom://link?"), current.model.conn != .signedOut {
            startAdding(link: text)
            return
        }
        (adding ?? current).opened(url)
    }

    /// The loom a notification came from: by its folder for one a core showed, and by
    /// its instance for a push, or the first for a push that doesn't say.
    func session(for said: Said) -> Session? {
        sessions.first { said.from(loom: $0.dir, instance: $0.model.instance) }
    }

    /// A notification tapped: its loom comes on screen first.
    func opening(_ said: Said) -> Session? {
        guard let s = session(for: said) else { return nil }
        if s.dir != here, s.model.conn != .signedOut { show(s.dir) }
        return s
    }

    // MARK: Kept on the phone

    /// Keeps the looms besides the first, and the one on screen, unless they're samples.
    private func keepDirs() {
        if kept { Looms.keep(dirs: sessions.map(\.dir).filter { !$0.isEmpty }) }
    }

    private func keepLast() {
        if kept { Looms.keep(last: here) }
    }

    private static var folder: URL { Session.dataFolder() }

    /// The looms besides the first, by folder, as `server-list` keeps them.
    static func keptDirs() -> [String] {
        let text = (try? String(contentsOf: folder.appendingPathComponent("server-list"), encoding: .utf8)) ?? ""
        return text.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter(isDir)
    }

    /// Whether `dir` is a folder the app made for a loom: `servers/` and a number.
    nonisolated static func isDir(_ dir: String) -> Bool {
        guard dir.hasPrefix("servers/") else { return false }
        let n = dir.dropFirst("servers/".count)
        return !n.isEmpty && n.allSatisfy(\.isASCII) && n.allSatisfy(\.isNumber)
    }

    static func lastDir() -> String {
        let text = (try? String(contentsOf: folder.appendingPathComponent("last-server"), encoding: .utf8)) ?? ""
        let dir = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return isDir(dir) ? dir : ""
    }

    static func keep(last dir: String) {
        try? dir.write(to: folder.appendingPathComponent("last-server"), atomically: true, encoding: .utf8)
    }

    static func keep(dirs: [String]) {
        try? dirs.joined(separator: "\n").write(to: folder.appendingPathComponent("server-list"), atomically: true, encoding: .utf8)
    }
}
