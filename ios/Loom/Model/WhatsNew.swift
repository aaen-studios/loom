import Foundation

// What's new (docs/updates.md, "What's new"), as desktop/src/model/whatsnew.rs keeps it: the
// notes of the releases the person hasn't seen, which `welcome` brings (or a `whatsnew`
// frame when the instance reads them later), shown in a sheet until they hide them, which
// hides them on every device of theirs (`whatsnew.hide`, then `whatsnew.hidden`). Opened
// again from Settings, it shows the newest releases (`whatsnew.list`). The instance
// decides what's unseen and splits the notes into sections; this keeps what it said and
// what's open.

/// One release's notes, as the instance gives them.
struct Release: Equatable, Identifiable {
    var version: String
    /// When its tag was made, Unix ms.
    var date: Int
    /// Its page on GitHub.
    var url: String
    /// The words before its first section, Markdown: what the release is about.
    var intro: String
    /// Each area of its notes under its heading ("Views", "Fixes"), Markdown.
    var sections: [(title: String, markdown: String)]
    /// Thanks, last: each person its notes credit (release-notes/README.md, "Credits").
    var thanks: [Thanks]

    var id: String { version }

    init(_ v: JSON) {
        version = v["version"].text
        date = v["date"].int ?? 0
        url = v["url"].text
        intro = v["intro"].text
        sections = v["sections"].array.map { s in (s["title"].text, Release.markdown(s)) }
        thanks = v["thanks"].array.map(Thanks.init)
    }

    /// What's under a section's heading. A section from an instance before `markdown`
    /// (0.6.0 and older) has only its items, made a list again here, or its words.
    static func markdown(_ s: JSON) -> String {
        let md = s["markdown"].text
        if !md.isEmpty { return md }
        let items = s["items"].array.map(\.text)
        if s["words"].bool == true { return items.joined(separator: "\n\n") }
        return items.map { "- " + $0.replacingOccurrences(of: "\n", with: "\n  ") }.joined(separator: "\n")
    }

    static func == (a: Release, b: Release) -> Bool {
        a.version == b.version && a.date == b.date && a.intro == b.intro
            && a.sections.map(\.title) == b.sections.map(\.title) && a.sections.map(\.markdown) == b.sections.map(\.markdown)
            && a.thanks == b.thanks
    }

    /// Its date as the sheet says it: "1 December", with the year when it isn't this one's.
    var day: String {
        let d = Date(timeIntervalSince1970: TimeInterval(date) / 1000)
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_GB")
        f.dateFormat = Calendar.current.isDate(d, equalTo: Date(), toGranularity: .year) ? "d MMMM" : "d MMMM yyyy"
        return f.string(from: d)
    }
}

/// A person a release thanks: their name, what they did as Markdown ("**TrygveDev**
/// reported [#482](…)."), and their GitHub picture, or the initial in its place.
struct Thanks: Equatable {
    var name: String
    var initial: String
    var markdown: String
    /// The picture's file, empty without one.
    var avatar: Data

    init(_ v: JSON) {
        name = v["name"].text
        initial = v["initial"].text
        markdown = v["markdown"].text
        avatar = Data(base64Encoded: v["avatar"].text) ?? Data()
    }
}

/// A version's three numbers, to compare.
private func numbers(_ v: String) -> [Int] {
    let main = v.split(separator: "-").first.map(String.init) ?? ""
    var n = main.split(separator: ".").map { Int($0) ?? 0 }
    while n.count < 3 { n.append(0) }
    return Array(n.prefix(3))
}

/// What's new as the app has it.
struct WhatsNewState {
    /// The releases the person hasn't seen, newest first, as the instance said last.
    var unseen: [Release] = []
    /// The newest releases, once What's new was opened again.
    var listed: [Release] = []
    /// Whether the sheet is open, and whether it shows `listed` rather than `unseen`.
    var open = false
    var showingListed = false
    /// The releases opened in it besides the first, by version.
    var expanded: Set<String> = []
    /// The newest release hidden, here or on another device, so notes that were on their
    /// way as it was hidden don't open it again.
    var hidden = ""

    /// The releases the sheet shows, newest first.
    var shown: [Release] { showingListed ? listed : unseen }
}

let whatsNewList = "app.whatsnew"

extension Model {
    /// `welcome`'s `whatsnew`: the sheet opens with the releases the person hasn't seen.
    func whatsNewWelcome(_ f: JSON) {
        let unseen = notHidden(f)
        if unseen.isEmpty {
            whatsNew.unseen = []
            if !whatsNew.showingListed { whatsNew.open = false }
            return
        }
        showWhatsNew(unseen)
    }

    /// The `whatsnew` frame: notes the instance read after the app connected. The sheet
    /// opens with them, unless it shows them already.
    func whatsNewCame(_ f: JSON) {
        let unseen = notHidden(f)
        if unseen.isEmpty || (whatsNew.open && !whatsNew.showingListed && unseen == whatsNew.unseen) { return }
        showWhatsNew(unseen)
    }

    /// A frame's `whatsnew`, without what was hidden already.
    private func notHidden(_ f: JSON) -> [Release] {
        let unseen = f["whatsnew"].array.map(Release.init)
        if whatsNew.hidden.isEmpty { return unseen }
        let upTo = numbers(whatsNew.hidden)
        return unseen.filter { upTo.lexicographicallyPrecedes(numbers($0.version)) }
    }

    private func showWhatsNew(_ unseen: [Release]) {
        if unseen != whatsNew.unseen || !whatsNew.open { whatsNew.expanded = [] }
        whatsNew.unseen = unseen
        whatsNew.showingListed = false
        whatsNew.open = true
    }

    /// Keeps `version` as hidden, when it's newer than what was.
    private func markHidden(_ version: String) {
        if whatsNew.hidden.isEmpty || numbers(whatsNew.hidden).lexicographicallyPrecedes(numbers(version)) { whatsNew.hidden = version }
    }

    /// `whatsnew.hidden`: hidden on one of the person's devices, so it closes here too.
    func whatsNewHidden(_ f: JSON) {
        markHidden(f["version"].text)
        let upTo = numbers(f["version"].text)
        whatsNew.unseen.removeAll { numbers($0.version).lexicographicallyPrecedes(upTo) || numbers($0.version) == upTo }
        if whatsNew.unseen.isEmpty, !whatsNew.showingListed { whatsNew.open = false }
    }

    /// Opens What's new again, from Settings: the newest releases, once the instance gives them.
    func openWhatsNew() -> JSON {
        ["t": "cmd", "id": JSON(id(whatsNewList)), "name": "whatsnew.list", "args": [:]]
    }

    func whatsNewResult(_ f: JSON) -> Bool {
        guard f["id"].text.hasPrefix(whatsNewList) else { return false }
        guard f["error"].isNull else { return true }
        whatsNew.listed = f["value"]["releases"].array.map(Release.init)
        whatsNew.unseen = f["value"]["unseen"].array.map(Release.init)
        whatsNew.expanded = []
        whatsNew.showingListed = true
        whatsNew.open = !whatsNew.listed.isEmpty
        return true
    }

    /// Got it, or the sheet pulled down: it closes, and the releases it showed that the
    /// person hadn't seen are hidden on every device of theirs.
    func hideWhatsNew() -> JSON? {
        whatsNew.open = false
        whatsNew.showingListed = false
        whatsNew.expanded = []
        guard let newest = whatsNew.unseen.first?.version else { return nil }
        whatsNew.unseen = []
        markHidden(newest)
        return ["t": "cmd", "id": JSON(id("app.whatsnew_hide")), "name": "whatsnew.hide", "args": ["version": JSON(newest)]]
    }
}
