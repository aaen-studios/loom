import XCTest

/// Reactions (docs/chat.md, "Reactions"): a long press on a message has 👍 ❤️ 😂, the whole
/// picker and Reply on top of its menu, a reaction put on shows on the bubble's edge, and a
/// tap on it takes it off. Each step keeps a screenshot, as `shot` does.
@MainActor
final class ReactionUITests: XCTestCase {
    private func element(_ app: XCUIApplication, _ words: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", words)).firstMatch
    }

    /// The Builder's answer, with the person's 👍 and 😂 on it.
    private func pressMessage(_ app: XCUIApplication) {
        let message = element(app, "All green on main")
        XCTAssertTrue(message.waitForExistence(timeout: 20), "the Builder's message")
        sleep(2)
        message.press(forDuration: 1)
        sleep(1)
    }

    /// The reactions on the chat's messages with `emoji`: theirs say what a tap does.
    private func marks(_ app: XCUIApplication, _ emoji: String) -> XCUIElementQuery {
        app.buttons.matching(NSPredicate(format: "label == %@ AND (value CONTAINS 'You' OR value CONTAINS 'Builder')", emoji))
    }

    func testAReactionGoesOnAndComesOff() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-open", "a_1", "-jump", "msg_4"]
        app.launch()
        pressMessage(app)
        shot(app, "reaction menu")
        let heart = app.buttons["❤️"].firstMatch
        if !heart.waitForExistence(timeout: 5) { print(app.debugDescription) }
        XCTAssertTrue(heart.exists, "❤️ on top of the menu")
        heart.tap()
        let on = marks(app, "❤️").firstMatch
        if !on.waitForExistence(timeout: 5) { print(app.debugDescription) }
        XCTAssertTrue(on.exists, "❤️ on the bubble")
        shot(app, "reaction on")
        on.tap()
        sleep(2)
        XCTAssertFalse(marks(app, "❤️").firstMatch.exists, "❤️ taken off")
        // The whole picker, from the smiley.
        pressMessage(app)
        let more = app.buttons["More emoji"].firstMatch
        XCTAssertTrue(more.waitForExistence(timeout: 5), "the smiley")
        more.tap()
        sleep(2)
        shot(app, "reaction picker")
    }
}
