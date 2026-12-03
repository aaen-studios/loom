import XCTest

/// A view's menus and sheets (docs/weft-spec.md, "Menus and sheets"), on the gallery's
/// recipes (`-weft recipes`): a row's ⋯ opens its menu, and Add opens the sheet it names,
/// with the agent's thread and the view's title on top and Close. Each step keeps a
/// screenshot, as `shot` does, in light and dark.
@MainActor
final class WeftMenusUITests: XCTestCase {
    private func launch() -> XCUIApplication {
        continueAfterFailure = false
        // As the run asks, whatever a test before left it as.
        XCUIDevice.shared.appearance = ProcessInfo.processInfo.environment["LOOM_UI_MODE"] == "dark" ? .dark : .light
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-open", "a_1", "-weft", "recipes"]
        app.launch()
        return app
    }

    /// A screenshot in light and dark; or, with `LOOM_UI_MODE` set, as the simulator is,
    /// named so (ios/README.md, "Driving it").
    private func both(_ app: XCUIApplication, _ name: String) {
        if let mode = ProcessInfo.processInfo.environment["LOOM_UI_MODE"], !mode.isEmpty {
            shot(app, "\(name) \(mode)")
            return
        }
        shot(app, "\(name) light")
        XCUIDevice.shared.appearance = .dark
        shot(app, "\(name) dark")
        XCUIDevice.shared.appearance = .light
    }

    func testARowsMenuAndTheAddSheet() {
        let app = launch()
        let more = app.buttons["More for Fiskesuppe"]
        XCTAssertTrue(more.waitForExistence(timeout: 20), "a row's ⋯")
        more.tap()
        XCTAssertTrue(app.buttons["Rename"].waitForExistence(timeout: 5), "Rename in its menu")
        XCTAssertTrue(app.buttons["Delete"].exists, "and Delete")
        both(app, "weft menu")
        // Out of the menu, and Add opens the sheet it names.
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.12)).tap()
        XCTAssertTrue(app.buttons["Rename"].waitForNonExistence(timeout: 5), "the menu closes")
        app.buttons["Add"].firstMatch.tap()
        XCTAssertTrue(app.staticTexts["New recipe"].waitForExistence(timeout: 5), "the sheet, with its title")
        XCTAssertTrue(app.buttons["Close"].exists, "and Close on top")
        both(app, "weft sheet")
        app.buttons["Close"].tap()
        XCTAssertTrue(app.staticTexts["New recipe"].waitForNonExistence(timeout: 5), "Close closes it")
    }
}
