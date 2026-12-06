import XCTest

/// A loom's first agent made on the phone (LOO-71): the empty list's Make your first
/// agent, the sheet with its brain, name and colour, and the agent in the list once made.
/// Each step keeps a screenshot, as `shot` does.
@MainActor
final class NewAgentUITests: XCTestCase {
    func testTheFirstAgentIsMadeHere() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-empty"]
        app.launch()
        let make = app.buttons["Make your first agent"]
        XCTAssertTrue(make.waitForExistence(timeout: 20), "the empty list's button")
        shot(app, "new empty")
        make.tap()
        XCTAssertTrue(app.navigationBars["New agent"].waitForExistence(timeout: 5), "the sheet")
        XCTAssertTrue(app.buttons["Claude Code"].exists && app.buttons["Codex"].exists, "the loom's brains")
        let name = app.textFields["Name"]
        name.tap()
        name.press(forDuration: 1)
        if app.menuItems["Select All"].waitForExistence(timeout: 2) { app.menuItems["Select All"].tap() }
        name.typeText("Juniper")
        app.buttons["Teal"].tap()
        shot(app, "new sheet")
        app.navigationBars["New agent"].buttons["Make"].tap()
        XCTAssertTrue(app.buttons["Juniper"].waitForExistence(timeout: 10), "Juniper in the list")
        shot(app, "new made")
    }
}
