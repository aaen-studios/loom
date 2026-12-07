import Foundation

/// The app's versions (ios/RELEASING.md, "Versions"). The bundle's own version is only the
/// release's major and minor, as 0.7, so TestFlight reviews a build per minor release; the
/// release itself, as 0.7.4, comes as LoomVersion, which CI sets.
enum AppVersion {
    /// loom's release, as 0.7.4.
    static var loom: String {
        let info = Bundle.main.infoDictionary
        let given = info?["LoomVersion"] as? String ?? ""
        return given.isEmpty ? (info?["CFBundleShortVersionString"] as? String ?? "") : given
    }

    /// The build's number, as 81.1.
    static var build: String {
        Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? ""
    }
}
