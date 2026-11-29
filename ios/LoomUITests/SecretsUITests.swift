import XCTest

/// Settings › Secrets as a person uses it, on sample frames (LOO-478): the menu beside +
/// with Export and Import, and Export's sheet, where Include values puts Face ID on its
/// button. Each step keeps a screenshot, as `shot` does.
@MainActor
final class SecretsUITests: XCTestCase {
    func testTheMenuBesidePlusExportsWithIncludeValuesOffAtFirst() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-settings", "-secrets"]
        app.launch()
        let more = app.buttons["More"]
        XCTAssertTrue(more.waitForExistence(timeout: 20), "the menu beside +")
        more.tap()
        let export = app.buttons["Export"]
        XCTAssertTrue(export.waitForExistence(timeout: 5), "Export in the menu")
        XCTAssertTrue(app.buttons["Import"].exists, "and Import")
        shot(app, "secrets menu")
        export.tap()
        let values = app.switches["Include values"]
        XCTAssertTrue(values.waitForExistence(timeout: 5), "the Export sheet")
        XCTAssertEqual(values.value as? String, "0", "Include values is off at first")
        XCTAssertTrue(app.staticTexts["Export 6 secrets"].exists, "for the sample's six")
        // The switch is at the row's right end; a tap on its words doesn't turn it.
        values.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        XCTAssertEqual(values.value as? String, "1", "and turns on")
        shot(app, "secrets export")
    }
}
