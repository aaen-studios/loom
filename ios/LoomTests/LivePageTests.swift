import Foundation
import Testing
@testable import Loom

/// An agent's page live in the chat (LOO-99): the model fetches the page itself beside
/// its pictures, and the web view it's in serves the page alone, under the panel's
/// policy, and goes nowhere else.
@MainActor
@Suite struct LivePageTests {
    @Test func theSchemeServesThePageAlone() {
        #expect(LivePage.Pages.isPage(URL(string: "loom-page://page/index.html")!))
        #expect(!LivePage.Pages.isPage(URL(string: "loom-page://page/other.js")!))
        #expect(!LivePage.Pages.isPage(URL(string: "loom-page://elsewhere/index.html")!))
        #expect(!LivePage.Pages.isPage(URL(string: "https://page/index.html")!))
    }

    @Test func itReachesNoNetworkAndKeepsNothing() {
        // The desktop's panel policy (desktop/src/panel.rs, `CSP`), word for word.
        for rule in ["default-src 'none'", "connect-src 'none'", "frame-src 'none'", "form-action 'none'", "sandbox allow-scripts"] {
            #expect(LivePage.policy.contains(rule))
        }
        for api in ["localStorage", "indexedDB", "RTCPeerConnection", "serviceWorker"] {
            #expect(LivePage.prelude.contains(api))
        }
    }

    @Test func theModelFetchesAPageBesideItsPictures() async throws {
        let session = try await sampleSession()
        session.model.select("a_4")
        session.flush()
        #expect(await eventually { session.model.files["sample-forecast-page"] != nil })
        let page = try #require(session.model.files["sample-forecast-page"])
        #expect((try? String(contentsOfFile: page, encoding: .utf8))?.contains("<button") == true)
    }
}
