import XCTest

/// The agents list as a person sees it, on sample frames shaped as a list of seven
/// (`-many`): Casper pinned as a card, each row with what was said last and when, the
/// secluded ones marked, a tap opening a chat, a long press with its menu, and New in the
/// toolbar. Each step keeps a screenshot, as `shot` does, in light and dark.
@MainActor
final class AgentsUITests: XCTestCase {
    func testTheRowsSayWhatWasSaidAndOpenTheChat() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-many"]
        app.launch()
        let casper = app.buttons["Casper"]
        XCTAssertTrue(casper.waitForExistence(timeout: 20), "Casper's pinned card")
        XCTAssertTrue((casper.value as? String ?? "").hasPrefix("Done: Thursday at 10:30"), "with Casper's newest reply")
        let postmaster = app.buttons["Postmaster, secluded"]
        XCTAssertTrue(postmaster.exists, "a secluded agent's row says so")
        XCTAssertTrue((postmaster.value as? String ?? "").hasPrefix("Two things need you"), "and what it said last")
        XCTAssertTrue((postmaster.value as? String ?? "").hasSuffix("Yesterday"), "and when")
        XCTAssertTrue(app.buttons["Scout"].exists && !(app.buttons["Scout"].value as? String ?? "").contains("Claude Agent"), "no program name where something was said")
        XCTAssertTrue(app.staticTexts["Waiting on you"].exists, "Scribe waits")
        XCTAssertTrue(app.buttons["Settings"].exists && app.buttons["New"].exists, "the toolbar")
        shot(app, "agents light")
        XCUIDevice.shared.appearance = .dark
        shot(app, "agents dark")
        XCUIDevice.shared.appearance = .light

        app.buttons["New"].tap()
        XCTAssertTrue(app.buttons["New group chat"].waitForExistence(timeout: 5), "New's menu")
        XCTAssertTrue(app.buttons["New folder"].exists)
        shot(app, "agents new")
        app.buttons["New folder"].tap()
        XCTAssertTrue(app.alerts["New folder"].waitForExistence(timeout: 5), "named in an alert")
        app.alerts["New folder"].buttons["Cancel"].tap()

        app.buttons["Ledger, secluded"].press(forDuration: 1)
        XCTAssertTrue(app.buttons["Move to folder"].waitForExistence(timeout: 5), "a row's long-press menu")
        XCTAssertTrue(app.buttons["Make normal"].exists && app.buttons["Hide"].exists)
        shot(app, "agents menu")
        app.buttons["Hide"].tap()
        let hidden = app.buttons["Hidden · 1"]
        XCTAssertTrue(hidden.waitForExistence(timeout: 5), "Hidden · 1")
        hidden.tap()
        XCTAssertTrue(app.buttons["Ledger, secluded"].waitForExistence(timeout: 5), "opened, Ledger is there")
        shot(app, "agents hidden")

        app.buttons["Scout"].tap()
        XCTAssertFalse(app.staticTexts["Waiting on you"].waitForExistence(timeout: 3), "Scout's chat opened over the list")
        shot(app, "agents chat")
    }
}
