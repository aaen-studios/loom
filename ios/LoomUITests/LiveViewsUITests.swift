import XCTest

/// Live views as a person uses them (LOO-627), on the sample's Phase 6 dashboard
/// (`-liveViews`): the line under it and its ⋯ menu, which pauses it; a failed update's
/// line and why; the view following the chat at its end; the bar under the header and its
/// sheet; and the list beside the routines, a row swiped and a view's page. Each step keeps
/// a screenshot, as `shot` does, in light and dark.
@MainActor
final class LiveViewsUITests: XCTestCase {
    private func launch(_ args: [String]) -> XCUIApplication {
        continueAfterFailure = false
        if ProcessInfo.processInfo.environment["LOOM_UI_MODE"] == nil { XCUIDevice.shared.appearance = .light }
        let app = XCUIApplication()
        app.launchArguments = ["-sample"] + args
        app.launch()
        return app
    }

    /// The line under the view, by what it says first.
    private func line(_ app: XCUIApplication, _ start: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH %@", start)).firstMatch
    }

    /// A screenshot in light and dark; or, with `LOOM_UI_MODE` set, as the simulator is,
    /// named so, where the runner can't change its appearance (ios/README.md, "Driving it").
    private func both(_ app: XCUIApplication, _ name: String) {
        if let mode = ProcessInfo.processInfo.environment["LOOM_UI_MODE"], !mode.isEmpty {
            shot(app, "\(name) \(mode)")
            return
        }
        shot(app, "\(name) light")
        XCUIDevice.shared.appearance = .dark
        shot(app, "\(name) dark")
        XCUIDevice.shared.appearance = .light
    }

    func testTheLineAndItsMenuPauseIt() {
        let app = launch(["-open", "a_1", "-liveViews", "-liveStill"])
        XCTAssertTrue(line(app, "Live · updated 2 min ago").waitForExistence(timeout: 20), "the line under the view")
        both(app, "live inline")
        let menu = app.buttons["Live view"]
        XCTAssertTrue(menu.exists, "its ⋯")
        menu.tap()
        XCTAssertTrue(app.buttons["Update now"].waitForExistence(timeout: 5), "Update now in its menu")
        XCTAssertTrue(app.buttons["Renew"].exists && app.buttons["Pause"].exists && app.buttons["Stop"].exists, "with Renew, Pause and Stop")
        both(app, "live menu")
        app.buttons["Pause"].tap()
        XCTAssertTrue(line(app, "Paused").waitForExistence(timeout: 5), "it pauses")
        menu.tap()
        XCTAssertTrue(app.buttons["Resume"].waitForExistence(timeout: 5), "and offers Resume")
        XCTAssertFalse(app.buttons["Update now"].exists, "but not Update now")
        app.buttons["Resume"].tap()
        XCTAssertTrue(line(app, "Live").waitForExistence(timeout: 5), "live again")
    }

    func testAFailedUpdateSaysWhy() {
        let app = launch(["-open", "a_1", "-liveViews", "-liveState", "failed"])
        let failed = line(app, "Live · couldn't update at")
        XCTAssertTrue(failed.waitForExistence(timeout: 20), "the failed line")
        both(app, "live failed")
        failed.tap()
        XCTAssertTrue(app.staticTexts["The script threw: board aaen-studios/calcite didn't answer (502)"].waitForExistence(timeout: 5), "why, from a tap")
        both(app, "live failed why")
    }

    func testFollowingTheChat() {
        let app = launch(["-open", "a_1", "-liveViews", "follow", "-liveStill"])
        XCTAssertTrue(line(app, "Live · updated").waitForExistence(timeout: 20), "the view at the chat's end")
        both(app, "live follow")
        // Its message, further up, with the line that goes to it.
        let up = launch(["-open", "a_1", "-liveViews", "follow", "-liveStill", "-jump", "msg_live_view"])
        let left = line(up, "Calcite · Phase 6 is at the bottom of the chat")
        XCTAssertTrue(left.waitForExistence(timeout: 20), "the line in its message")
        sleep(1)
        both(up, "live follow line")
        left.tap()
        let copy = line(up, "Live · updated")
        XCTAssertTrue(copy.waitForExistence(timeout: 5), "goes to it")
        sleep(1)
        XCTAssertTrue(up.windows.firstMatch.frame.contains(copy.frame), "on screen")
    }

    func testTheHeaderBarOpensItsSheet() {
        let app = launch(["-open", "a_1", "-liveViews", "header", "-liveStill"])
        let bar = app.buttons["Calcite · Phase 6, 1 of 5 done"]
        XCTAssertTrue(bar.waitForExistence(timeout: 20), "the bar under the header")
        XCTAssertTrue(line(app, "Calcite · Phase 6 is pinned at the top").exists, "and the line in its message")
        both(app, "live header")
        // A tap at its middle, as a finger's: the bar's element is listed under the
        // navigation bar's, where XCUITest's own tap on it lands elsewhere.
        bar.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
        XCTAssertTrue(app.buttons["Renew"].waitForExistence(timeout: 5) && app.buttons["Pause"].exists && app.buttons["Stop"].exists, "its sheet's buttons")
        both(app, "live sheet")
    }

    func testTheListBesideTheRoutines() {
        let app = launch(["-liveViews", "-liveStill", "-settings", "-routines"])
        let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Calcite · Phase 6'")).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 20), "the dashboard's row")
        let paused = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", "Scribe · paused · it failed 3 updates in a row")).firstMatch
        XCTAssertTrue(paused.exists, "the paused one says why")
        both(app, "live list")
        row.tap()
        XCTAssertTrue(app.buttons["Show in chat"].waitForExistence(timeout: 5), "its page")
        both(app, "live page")
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(row.waitForExistence(timeout: 5), "back at the list")
        row.swipeLeft()
        XCTAssertTrue(app.buttons["Renew"].waitForExistence(timeout: 5) && app.buttons["Stop"].exists, "Renew and Stop, swiped")
        both(app, "live list swiped")
        app.buttons["Stop"].tap()
        let ended = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Calcite · Phase 6' AND label CONTAINS 'ended at'")).firstMatch
        XCTAssertTrue(ended.waitForExistence(timeout: 5), "Stop ends it")
    }
}
