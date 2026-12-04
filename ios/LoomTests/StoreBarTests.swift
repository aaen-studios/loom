import Foundation
import Testing
@testable import Loom

/// The update bar's state, as `core.store` says it (core/store.calx), and closing it.
@MainActor
@Suite struct StoreBarTests {
    @Test func aNewerVersionOnTheAppStoreComesWithItsPage() {
        let m = Model()
        m.take(["t": "core.store", "version": "0.7.2", "url": "https://apps.apple.com/app/loom/id1"])
        #expect(m.storeBar == StoreBar(version: "0.7.2", url: URL(string: "https://apps.apple.com/app/loom/id1")))
        #expect(m.storeBar.shown)
    }

    @Test func aNewerServerIsSaidWithoutAPage() {
        let m = Model()
        m.take(["t": "core.store", "server": "0.7.3"])
        #expect(m.storeBar == StoreBar(server: "0.7.3"))
        #expect(m.storeBar.shown)
    }

    @Test func closingItHidesItAtOnceAndTellsTheCore() {
        let m = Model()
        m.take(["t": "core.store", "version": "0.7.2", "url": "https://apps.apple.com/app/loom/id1"])
        let sent = m.hideStoreBar()
        #expect(sent["t"].text == "store.hide")
        #expect(!m.storeBar.shown)
        // The core says nothing again until a newer version.
        m.take(["t": "core.store"])
        #expect(!m.storeBar.shown)
    }
}
