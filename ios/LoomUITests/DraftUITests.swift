import XCTest

/// What's written and not sent stays in its chat (GitHub #676, docs/chat.md, "What isn't sent
/// yet"): through opening another chat and back, and through the app being closed and
/// opened again, on sample frames that keep their drafts (`-keepDrafts`). Each step keeps a
/// screenshot, as `shot` does.
@MainActor
final class DraftUITests: XCTestCase {
    private func launch() -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-keepDrafts"]
        app.launch()
        return app
    }

    private func field(_ app: XCUIApplication) -> XCUIElement {
        app.textViews["Message"]
    }

    /// Opens an agent's chat from the list, and waits for its composer.
    private func open(_ app: XCUIApplication, _ name: String) {
        let row = app.buttons[name].firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 20), "\(name) in the list")
        row.tap()
        XCTAssertTrue(field(app).waitForExistence(timeout: 10), "\(name)'s composer")
    }

    /// Back to the list.
    private func back(_ app: XCUIApplication) {
        app.navigationBars.buttons.element(boundBy: 0).tap()
    }

    private func text(_ app: XCUIApplication) -> String {
        (field(app).value as? String) ?? ""
    }

    /// Empties the composer of what an earlier run left: all of it selected, wherever a
    /// tap put the caret, then deleted.
    private func empty(_ app: XCUIApplication) {
        let words = text(app)
        guard !words.isEmpty, words != "Message" else { return }
        field(app).tap()
        field(app).press(forDuration: 1)
        let all = app.menuItems["Select All"]
        if all.waitForExistence(timeout: 2) { all.tap() }
        field(app).typeText(XCUIKeyboardKey.delete.rawValue)
        XCTAssertEqual(text(app).trimmingCharacters(in: .whitespacesAndNewlines), "", "the composer emptied")
    }

    func testADraftStaysInItsChat() {
        continueAfterFailure = false
        var app = launch()
        open(app, "Builder")
        empty(app)
        field(app).tap()
        field(app).typeText("Check the release notes")
        shot(app, "draft typed")
        back(app)
        // The list says Builder has a draft, with its words.
        let row = app.buttons["Builder"].firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 5))
        XCTAssertTrue(((row.value as? String) ?? "").hasPrefix("Draft: Check the release notes"), "the list's draft line")
        shot(app, "draft in the list")
        open(app, "Scribe")
        empty(app)
        XCTAssertFalse(text(app).contains("release notes"), "another chat's composer is its own")
        back(app)
        open(app, "Builder")
        XCTAssertEqual(text(app), "Check the release notes", "back in its chat")
        shot(app, "draft back")
        // Kept a second after it last changed, and still there once the app opens again.
        back(app)
        sleep(2)
        app.terminate()
        app = launch()
        open(app, "Builder")
        XCTAssertEqual(text(app), "Check the release notes", "back after the app was closed")
        shot(app, "draft after relaunch")
        empty(app)
        back(app)
        sleep(2)
    }
}
