import XCTest

/// The composer's + sheet as a person uses it, on sample frames: the system's sheet with
/// Add and Close, its search, the photos' row, the groups, and Skills pushed and back.
/// Each step keeps a screenshot, as `shot` does, in light and dark.
@MainActor
final class PlusUITests: XCTestCase {
    func testThePlusSheetIsTheSystemsWithEveryRow() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-open", "a_1", "-plus"]
        app.launch()
        XCTAssertTrue(app.navigationBars["Add"].waitForExistence(timeout: 20), "the sheet, titled Add")
        XCTAssertTrue(app.buttons["Close"].exists, "with Close")
        XCTAssertTrue(app.searchFields["Find a file, skill or routine"].exists, "the system's search")
        XCTAssertTrue(app.buttons["Photos"].exists, "the photo picker's tile")
        for row in ["Files", "Recent files", "Emoji", "Skills", "Routines"] {
            XCTAssertTrue(app.buttons[row].exists, row)
        }
        shot(app, "plus light")
        XCUIDevice.shared.appearance = .dark
        shot(app, "plus dark")
        XCUIDevice.shared.appearance = .light

        app.buttons["Skills"].tap()
        XCTAssertTrue(app.navigationBars["Skills"].waitForExistence(timeout: 5), "Skills pushed")
        XCTAssertTrue(skill(app).waitForExistence(timeout: 5), "with the person's skills")
        shot(app, "plus skills")
        app.navigationBars["Skills"].buttons.element(boundBy: 0).tap()
        XCTAssertTrue(app.navigationBars["Add"].waitForExistence(timeout: 5), "and back")

        let search = app.searchFields["Find a file, skill or routine"]
        search.tap()
        search.typeText("rev")
        XCTAssertTrue(skill(app).waitForExistence(timeout: 5), "search finds the skill")
        shot(app, "plus search")
    }

    /// The sample's review skill, whose row says when it's for after its name.
    private func skill(_ app: XCUIApplication) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'review'")).firstMatch
    }

    func testCloseShutsIt() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-open", "a_1", "-plus"]
        app.launch()
        XCTAssertTrue(app.buttons["Close"].waitForExistence(timeout: 20))
        app.buttons["Close"].tap()
        XCTAssertFalse(app.navigationBars["Add"].waitForExistence(timeout: 3), "Close shuts it")
    }
}
