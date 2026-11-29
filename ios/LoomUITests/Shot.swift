import XCTest

extension XCTestCase {
    /// Keeps a screenshot of the app as `name`, in the result bundle, and in the folder
    /// `LOOM_UI_SHOTS` names, when it names one.
    func shot(_ app: XCUIApplication, _ name: String) {
        let picture = app.screenshot()
        let a = XCTAttachment(screenshot: picture)
        a.name = name
        a.lifetime = .keepAlways
        add(a)
        if let dir = ProcessInfo.processInfo.environment["LOOM_UI_SHOTS"], !dir.isEmpty {
            let file = URL(fileURLWithPath: dir).appendingPathComponent(name.replacingOccurrences(of: " ", with: "-") + ".png")
            try? FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
            try? picture.pngRepresentation.write(to: file)
        }
    }
}
