import XCTest

/// Dragging in a view (docs/weft-spec.md, "Dragging"), on the gallery's views: a long
/// press lifts a row of the todo list and lets it go a place up, where it shows until a
/// tree comes; and one lifts a card of the Kanban board onto another column, lit while
/// the card is over it. Each drag holds a few seconds before it's let go, for pictures
/// of it lifted taken from outside, and keeps a screenshot once it's let go.
@MainActor
final class WeftDragUITests: XCTestCase {
    private func launch(_ view: String) -> XCUIApplication {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-open", "a_1", "-weft", view, "-jump", "msg_weft_0", "-top"]
        app.launch()
        return app
    }

    private func name(_ base: String) -> String {
        let mode = ProcessInfo.processInfo.environment["LOOM_UI_MODE"] ?? ""
        return mode.isEmpty ? base : "\(base) \(mode)"
    }

    func testARowDraggedUpTakesItsNewPlace() {
        let app = launch("todo-sort")
        let row = app.staticTexts["Fill up the tank"]
        let above = app.staticTexts["Pack the car"]
        XCTAssertTrue(row.waitForExistence(timeout: 20), "the last row")
        XCTAssertTrue(above.exists, "and the one two up")
        XCTAssertGreaterThan(row.frame.minY, above.frame.minY)
        let from = row.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        let to = above.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: -0.2))
        from.press(forDuration: 0.6, thenDragTo: to, withVelocity: .slow, thenHoldForDuration: 4)
        // Its new order shows while the sample sends no tree back, once the row has settled
        // in its place, which a slow simulator takes a moment for (LOO-751).
        let until = Date().addingTimeInterval(5)
        while row.frame.minY >= above.frame.minY && Date() < until { Thread.sleep(forTimeInterval: 0.2) }
        XCTAssertLessThan(row.frame.minY, above.frame.minY, "it's above the row it was let go on")
        shot(app, name("weft drag sorted"))
    }

    func testACardDraggedToAnotherColumn() {
        let app = launch("kanban")
        let card = app.staticTexts["Buy firewood"]
        let done = app.staticTexts["Book the cabin"]
        XCTAssertTrue(card.waitForExistence(timeout: 20), "a card in Todo")
        XCTAssertTrue(done.exists, "and one in Done")
        let from = card.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        let to = done.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        from.press(forDuration: 0.6, thenDragTo: to, withVelocity: .slow, thenHoldForDuration: 4)
        shot(app, name("weft drag dropped"))
    }
}
