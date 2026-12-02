import UIKit

/// Settings › App icon. Automatic is the app's own icon, whose light and dark looks iOS
/// switches between with the phone's appearance; Light and Dark are the alternate icons
/// (design/logo/ios, ios/project.yml), which stay as they are.
enum AppIcon: String, CaseIterable, Identifiable {
    case automatic, light, dark

    var id: String { rawValue }

    var title: String {
        switch self {
        case .automatic: "Automatic"
        case .light: "Light"
        case .dark: "Dark"
        }
    }

    /// The alternate icon's name in the asset catalog, or nil for the app's own.
    var name: String? {
        switch self {
        case .automatic: nil
        case .light: "AppIcon-Light"
        case .dark: "AppIcon-Dark"
        }
    }

    /// The one the phone shows now.
    @MainActor static var current: AppIcon {
        let name = UIApplication.shared.alternateIconName
        return allCases.first { $0.name == name } ?? .automatic
    }

    /// Shows `self` on the home screen. iOS says so in an alert of its own.
    @MainActor func use() {
        let app = UIApplication.shared
        guard app.supportsAlternateIcons, app.alternateIconName != name else { return }
        app.setAlternateIconName(name) { error in
            if let error { print("loom: the app icon stays: \(error.localizedDescription)") }
        }
    }
}
