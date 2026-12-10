import XCTest

/// A phone signed in to two looms (`-looms`, LOO-811): the loom's yarn beside Settings
/// at the bottom of the list, its menu listing each with who's signed in and where, a
/// switch to the other, and Add a loom's sheet. Each step keeps a screenshot, as `shot`
/// does.
@MainActor
final class LoomsUITests: XCTestCase {
    func testTheYarnSwitchesLoomsAndAddsOne() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-looms"]
        app.launch()
        let looms = app.buttons["Looms"]
        XCTAssertTrue(looms.waitForExistence(timeout: 20), "the loom's yarn, with two looms")
        XCTAssertTrue(app.buttons["Settings"].exists && app.buttons["New"].exists, "beside Settings, and New")
        XCTAssertTrue(app.staticTexts["loom.example.com"].exists, "the loom on screen under the title")
        shot(app, "looms list")

        looms.tap()
        XCTAssertTrue(app.buttons["Add a loom…"].waitForExistence(timeout: 5), "its menu")
        XCTAssertTrue(app.buttons["Rename \u{201c}loom.example.com\u{201d}…"].exists, "Rename")
        let work = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'work.example.com'")).firstMatch
        XCTAssertTrue(work.exists, "the other loom")
        shot(app, "looms menu")
        let said = work.label + " " + (work.value as? String ?? "")
        // iOS 26 draws the item's second line but leaves it out of the item's accessibility,
        // which iOS 27 has (LOO-751).
        if #available(iOS 27, *) {
            XCTAssertTrue(said.contains("sam · work.example.com") || app.staticTexts["sam · work.example.com"].exists, "with who's signed in and where: \(said)")
        }
        work.tap()
        XCTAssertTrue(app.staticTexts["work.example.com"].waitForExistence(timeout: 5), "the other loom on screen")
        XCTAssertTrue(app.buttons["Scribe"].waitForExistence(timeout: 10), "with its own agents")
        shot(app, "looms switched")

        app.buttons["Looms"].tap()
        app.buttons["Add a loom…"].tap()
        XCTAssertTrue(app.navigationBars["Add a loom"].waitForExistence(timeout: 5), "Add a loom's sheet")
        XCTAssertTrue(app.buttons["Scan a code"].exists, "the sign-in in it")
        shot(app, "looms add")
        app.navigationBars["Add a loom"].buttons["Cancel"].tap()
        XCTAssertTrue(app.buttons["Looms"].waitForExistence(timeout: 5), "cancelled, the list again")
    }
}
