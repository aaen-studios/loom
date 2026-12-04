import Foundation

// Free up space (docs/updates.md, "Room on the disk"), as desktop/src/model.rs keeps it: the
// core's `space` asks the instance which of its container images loom no longer needs,
// and how full its disk is (`core.space`), and with `free` removes them. The phone has
// no downloaded updates of its own, so it lists only the server's.

struct SpaceState: Equatable {
    var diskFree: Int?
    var diskTotal: Int?
    /// Each image that goes, by name, with the room it frees.
    var images: [(name: String, size: Int)] = []
    /// Why the images couldn't be looked at, or "".
    var error = ""
    /// What Remove freed, once it has.
    var freed: Int?
    var busy = false
    /// Whether the instance said anything a person may see: an owner or admin's alone.
    var shown = false

    static func == (a: SpaceState, b: SpaceState) -> Bool {
        a.diskFree == b.diskFree && a.diskTotal == b.diskTotal && a.images.map(\.name) == b.images.map(\.name)
            && a.images.map(\.size) == b.images.map(\.size) && a.error == b.error && a.freed == b.freed && a.busy == b.busy && a.shown == b.shown
    }

    /// The room removing it all frees.
    var total: Int { images.reduce(0) { $0 + $1.size } }

    /// What the sheet lists: loom's own server images on one line, the computers' on another.
    var lines: [(String, Int)] {
        var tags: [String] = []
        var tagsSize = 0
        var computers = 0
        var computersSize = 0
        for i in images {
            if i.name.hasPrefix("ghcr.io/aaen-studios/loom:") {
                tags.append(String(i.name.dropFirst("ghcr.io/aaen-studios/loom:".count)))
                tagsSize += i.size
            } else {
                computers += 1
                computersSize += i.size
            }
        }
        var out: [(String, Int)] = []
        if !tags.isEmpty { out.append(("loom \(tags.joined(separator: ", "))", tagsSize)) }
        if computers > 0 { out.append((computers == 1 ? "Old computer image" : "Old computer images (\(computers))", computersSize)) }
        return out
    }
}

/// `n` bytes, as `shared/space.calx` says them: "1.6 GB", "376 MB".
func sizeText(_ n: Int) -> String {
    if n >= 1_000_000_000 {
        let tenths = (n + 50_000_000) / 100_000_000
        return "\(tenths / 10).\(tenths % 10) GB"
    }
    if n >= 1_000_000 { return "\((n + 500_000) / 1_000_000) MB" }
    if n >= 1000 { return "\((n + 500) / 1000) KB" }
    return "\(max(n, 0)) bytes"
}

extension Model {
    /// Asks what Free up space would remove, or with `free`, to remove it.
    func loadSpace(free: Bool = false) -> JSON {
        space.busy = true
        if !free { space.freed = nil }
        return ["t": "space", "id": JSON(id("app.space")), "free": JSON(free)]
    }

    func spaceFrame(_ f: JSON) -> Bool {
        guard f["t"].text == "core.space" else { return false }
        var s = space
        s.busy = false
        s.diskFree = f["disk_free"].int
        s.diskTotal = f["disk_total"].int
        s.images = f["images"].array.map { (name: $0["name"].text, size: $0["size"].int ?? 0) }
        s.error = f["images_error"].text
        s.shown = s.diskTotal != nil || !s.images.isEmpty || !s.error.isEmpty
        if f["free"].bool == true { s.freed = f["freed"].int ?? 0 }
        space = s
        return true
    }
}
