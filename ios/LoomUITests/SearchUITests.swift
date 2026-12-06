import XCTest

/// The agents list's search finding messages (LOO-643): a Messages section with each
/// match's words, the typed words in bold, its agent and when, and a tap opening the chat
/// at the message. Each step keeps a screenshot, as `shot` does.
@MainActor
final class SearchUITests: XCTestCase {
    func testTheSearchFindsMessagesAndOpensOne() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample"]
        app.launch()
        XCTAssertTrue(app.buttons["Builder"].waitForExistence(timeout: 20), "the list")
        app.swipeDown()
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.waitForExistence(timeout: 5), "its search")
        search.tap()
        search.typeText("unpaid")
        XCTAssertTrue(app.staticTexts["Messages"].waitForExistence(timeout: 5), "a Messages section")
        let hit = app.buttons.matching(NSPredicate(format: "label CONTAINS[c] 'unpaid'")).firstMatch
        XCTAssertTrue(hit.waitForExistence(timeout: 5), "with the message that has the words")
        shot(app, "search messages")
        hit.tap()
        XCTAssertTrue(app.staticTexts["Builder"].waitForExistence(timeout: 5), "its chat opened")
        shot(app, "search opened")
    }
}
