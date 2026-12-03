import XCTest

/// A view's reminders on sample frames (docs/weft-spec.md, "Reminders"): the gallery's
/// pomodoro with two, listed under Reminders in its long press's menu, each with when it
/// comes, and a tap that stops one; and a reminder's notification, whose tap opens the
/// chat at the view. Each step keeps a screenshot, as Shot.swift says.
@MainActor
final class ViewMenuUITests: XCTestCase {
    /// The pomodoro's line under its time, which nothing else in the chat says.
    private let pomodoro = "25 minutes of focus, then 5 off."

    private func reminder(_ app: XCUIApplication, _ words: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", words)).firstMatch
    }

    func testAViewsRemindersAreInItsMenuAndATapStopsOne() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-open", "a_1", "-weft", "pomodoro", "-weftReminders", "-jump", "msg_weft_0", "-top"]
        app.launch()
        let view = app.staticTexts[pomodoro]
        XCTAssertTrue(view.waitForExistence(timeout: 20), "the pomodoro")
        view.press(forDuration: 1.2)
        let reminders = app.buttons["Reminders"]
        XCTAssertTrue(reminders.waitForExistence(timeout: 5), "its menu has Reminders")
        shot(app, "view menu")
        reminders.tap()
        let round = reminder(app, "Time for a break")
        XCTAssertTrue(round.waitForExistence(timeout: 5), "each reminder, with when it comes")
        XCTAssertTrue(reminder(app, "Plan the day").exists)
        shot(app, "view menu reminders")
        round.tap()
        // Stopped: the menu has the other alone.
        XCTAssertTrue(view.waitForExistence(timeout: 5))
        view.press(forDuration: 1.2)
        XCTAssertTrue(app.buttons["Reminders"].waitForExistence(timeout: 5))
        app.buttons["Reminders"].tap()
        XCTAssertTrue(reminder(app, "Plan the day").waitForExistence(timeout: 5))
        XCTAssertFalse(reminder(app, "Time for a break").exists, "the one tapped is stopped")
    }

    func testAReminderNotifiesAndATapOpensItsView() {
        continueAfterFailure = false
        let app = XCUIApplication()
        // From the agents list, so the tap's chat is plainly the reminder's doing.
        app.launchArguments = ["-sample", "-weft", "pomodoro", "-remindNow"]
        app.launch()
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        let allow = springboard.buttons["Allow"]
        if allow.waitForExistence(timeout: 10) { allow.tap() }
        let banner = springboard.otherElements.matching(NSPredicate(format: "label CONTAINS %@", "Time for a break")).firstMatch
        XCTAssertTrue(banner.waitForExistence(timeout: 15), "the reminder's notification")
        let picture = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        picture.name = "reminder notification"
        picture.lifetime = .keepAlways
        add(picture)
        if let dir = ProcessInfo.processInfo.environment["LOOM_UI_SHOTS"], !dir.isEmpty {
            try? FileManager.default.createDirectory(atPath: dir, withIntermediateDirectories: true)
            try? XCUIScreen.main.screenshot().pngRepresentation.write(to: URL(fileURLWithPath: dir).appendingPathComponent("reminder-notification.png"))
        }
        banner.tap()
        XCTAssertTrue(app.staticTexts[pomodoro].waitForExistence(timeout: 10), "a tap opens the chat at its view")
        shot(app, "reminder opened")
    }
}
