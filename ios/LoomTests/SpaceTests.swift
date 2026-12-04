import Testing
@testable import Loom

/// Free up space (docs/updates.md, "Room on the disk"), as desktop/src/model.rs keeps it: the
/// server's disk and its old images from `core.space`, listed in two lines, and what
/// Remove freed.
@MainActor
@Suite struct SpaceTests {
    @Test func listsWhatGoesAndSaysWhatItFreed() {
        let m = Model()
        let ask = m.loadSpace()
        #expect(ask["t"].text == "space" && ask["free"].bool == false && m.space.busy)
        m.take(["t": "core.space", "free": false, "disk_free": 38_000_000_000, "disk_total": 150_000_000_000,
                "images": [["name": "ghcr.io/aaen-studios/loom:0.5.3", "size": 1_200_000_000],
                           ["name": "ghcr.io/aaen-studios/loom:latest", "size": 0],
                           ["name": "localhost/loom-computer:0123456789ab", "size": 2_400_000_000]]])
        #expect(m.space.shown && !m.space.busy)
        #expect(m.space.total == 3_600_000_000 && sizeText(m.space.total) == "3.6 GB")
        #expect(m.space.lines.map(\.0) == ["loom 0.5.3, latest", "Old computer image"])
        _ = m.loadSpace(free: true)
        m.take(["t": "core.space", "free": true, "images": [], "freed": 3_500_000_000])
        #expect(m.space.freed == 3_500_000_000)
    }

    @Test func aMemberSeesNoStorage() {
        let m = Model()
        m.take(["t": "core.space", "free": false, "images": [], "downloads": []])
        #expect(!m.space.shown)
    }
}
