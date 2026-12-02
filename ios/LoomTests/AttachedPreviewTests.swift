import Foundation
import Testing
@testable import Loom

/// A picture attached in the composer, tapped: it opens big in the chat's viewer, from
/// its copy on this phone, with a bin that takes it out of the message (LOO-550).
@MainActor
@Suite struct AttachedPreviewTests {
    @Test func aPictureAttachedOpensFromItsCopyHere() throws {
        let m = caughtUp()
        m.select("a_1")
        _ = m.fetches()
        _ = m.attach(path: "/tmp/outgoing/1/Photo 20261202-074012.jpg", name: "Photo 20261202-074012.jpg")
        let a = try #require(m.attachments.last)
        var removed: [String] = []
        m.viewAttached([a.id]) { removed.append($0) }
        let v = try #require(m.viewing)
        #expect(v.stack.map(\.name) == ["Photo 20261202-074012.jpg"])
        #expect(v.attached == [a.id])
        // Drawn from where it is here, before it's gone up, with nothing to fetch.
        #expect(m.files[v.stack[0].file] == "/tmp/outgoing/1/Photo 20261202-074012.jpg")
        #expect(m.whole(v.stack[0]) == nil)
        v.remove?(a.id)
        #expect(removed == [a.id])
    }

    @Test func aFanOpensAtItsFirstWithEachInTurn() throws {
        let m = caughtUp()
        m.select("a_1")
        _ = m.fetches()
        _ = m.attach(path: "/tmp/outgoing/1/a.jpg", name: "a.jpg")
        _ = m.attach(path: "/tmp/outgoing/2/b.jpg", name: "b.jpg")
        let ids = m.attachments.map(\.id)
        m.viewAttached(ids) { _ in }
        let v = try #require(m.viewing)
        #expect(v.stack.map(\.name) == ["a.jpg", "b.jpg"])
        #expect(v.attached == ids)
    }

    @Test func oneSentBeforeOpensAsItsFile() throws {
        let m = caughtUp()
        m.select("a_1")
        _ = m.fetches()
        let f = FileRef(file: "sha_1", name: "leaf.png", mime: "image/png", size: 48_213)
        #expect(m.attachSent(f))
        let a = try #require(m.attachments.last)
        m.viewAttached([a.id]) { _ in }
        #expect(m.viewing?.stack == [f])
        #expect(m.viewing?.attached == [a.id])
    }

    @Test func aChatsPicturesHaveNoBin() {
        let m = caughtUp()
        m.view([FileRef(file: "sha_2", name: "monday.png", mime: "image/png", size: 380_000)])
        #expect(m.viewing?.attached.isEmpty == true)
        #expect(m.viewing?.remove == nil)
    }

    @Test func noneAttachedOpensNothing() {
        let m = caughtUp()
        m.viewAttached(["app.up_9"]) { _ in }
        #expect(m.viewing == nil)
    }
}
