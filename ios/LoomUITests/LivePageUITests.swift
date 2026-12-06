import XCTest

/// An agent's page live in the chat (LOO-99): Gardener's forecast, over its picture,
/// whose Rain tab works where it is. Each step keeps a screenshot, as `shot` does.
@MainActor
final class LivePageUITests: XCTestCase {
    func testThePageWorksWhereItIs() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-open", "a_4", "-jump", "msg_48", "-top"]
        app.launch()
        let page = app.webViews.firstMatch
        XCTAssertTrue(page.waitForExistence(timeout: 20), "the page, live in the reply")
        let rain = page.buttons["Rain"]
        XCTAssertTrue(rain.waitForExistence(timeout: 10), "with its own buttons")
        XCTAssertTrue(page.staticTexts["2°"].exists, "on its first tab")
        shot(app, "page live")
        rain.tap()
        XCTAssertTrue(page.staticTexts["8 mm"].waitForExistence(timeout: 5), "and its Rain tab works in the chat")
        shot(app, "page rain")
    }
}
