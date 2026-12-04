import Foundation

/// What the update bar says (docs/updates.md, "Updates and versions"), as the core works it out
/// (core/store.calx) and says it in `core.store`: a newer loom on the App Store, with its
/// page, or else a server that runs a newer loom than the app, or nothing.
struct StoreBar: Equatable {
    /// The App Store's newer version.
    var version: String?
    /// Its page on the App Store, which Update opens.
    var url: URL?
    /// The server's version, newer than the app's, while the App Store has nothing newer.
    var server: String?

    init(version: String? = nil, url: URL? = nil, server: String? = nil) {
        self.version = version
        self.url = url
        self.server = server
    }

    init(_ f: JSON) {
        version = f["version"].string
        url = f["url"].string.flatMap(URL.init(string:))
        server = f["server"].string
    }

    var shown: Bool { version != nil || server != nil }
}

extension Model {
    /// The bar closed: it's gone at once, and the core keeps it hidden until a newer
    /// version than the one it showed.
    func hideStoreBar() -> JSON {
        storeBar = StoreBar()
        return ["t": "store.hide"]
    }
}
