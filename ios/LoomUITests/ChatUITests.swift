import UIKit
import XCTest

/// The chat as a person uses it, on sample frames: the emoji picker in the keyboard's
/// place (LOO-361), a long message cut with Show more (LOO-357) and a picture pasted in
/// the composer (LOO-549). Each step keeps a
/// screenshot in the result bundle, and in the folder `LOOM_UI_SHOTS` names, when it
/// names one.
@MainActor
final class ChatUITests: XCTestCase {
    /// The app on sample frames, at the Builder's chat, whose reply with the release
    /// notes is long enough to be cut. The chat opens at its end, where the secret ask
    /// card is tall enough to push the earlier messages out of sight, so a test that needs
    /// one has the chat go to it with `-jump`: `msg_2` is the long reply.
    private func builder(at message: String? = nil) -> XCUIApplication {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-open", "a_1"] + (message.map { ["-jump", $0] } ?? [])
        app.launch()
        XCTAssertTrue(smiley(app).waitForExistence(timeout: 20), "the chat's composer")
        return app
    }

    /// The composer's smiley, found by its identifier, as the system keyboard has an Emoji
    /// key too. Its label says what it brings up: `Emoji`, or `Keyboard` while the picker
    /// is up.
    private func smiley(_ app: XCUIApplication) -> XCUIElement {
        app.buttons["smiley"]
    }

    /// Waits for the smiley to say it brings up `label`.
    private func smiley(_ app: XCUIApplication, says label: String, timeout: TimeInterval = 5) -> Bool {
        let says = XCTNSPredicateExpectation(predicate: NSPredicate(format: "label == %@", label), object: smiley(app))
        return XCTWaiter().wait(for: [says], timeout: timeout) == .completed
    }

    /// Waits for `element` to be on screen, where a tap reaches it.
    private func onScreen(_ element: XCUIElement, timeout: TimeInterval = 10) -> Bool {
        let hittable = XCTNSPredicateExpectation(predicate: NSPredicate(format: "exists == true AND hittable == true"), object: element)
        return XCTWaiter().wait(for: [hittable], timeout: timeout) == .completed
    }

    /// Opens the emoji picker with the composer's smiley.
    private func openPicker(_ app: XCUIApplication) -> XCUIElement {
        smiley(app).tap()
        let find = app.textFields["Find an emoji"]
        XCTAssertTrue(find.waitForExistence(timeout: 5), "the picker")
        XCTAssertTrue(smiley(app, says: "Keyboard"), "the smiley is a keyboard while the picker is up")
        return find
    }

    // MARK: The emoji picker (LOO-361)

    func testASwipeDownOnThePickerAtItsTopPutsItAway() {
        let app = builder()
        let find = openPicker(app)
        shot(app, "picker up")
        // From the grid's first row, under the search and the group tabs, down 150
        // points: the picker is about as tall as the keyboard, so a swipe from lower down
        // runs off the screen.
        let from = find.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).withOffset(CGVector(dx: 0, dy: 100))
        from.press(forDuration: 0.05, thenDragTo: from.withOffset(CGVector(dx: 0, dy: 150)))
        let went = find.waitForNonExistence(timeout: 5)
        shot(app, "picker swiped away")
        XCTAssertTrue(went, "the picker went")
        XCTAssertTrue(smiley(app, says: "Emoji"))
    }

    func testATapInTheChatPutsThePickerAway() {
        let app = builder()
        let find = openPicker(app)
        // The chat keeps its end in sight as the picker comes up, as it does for the
        // keyboard, and the tall ask card is at its end, so the tap goes on whichever of
        // the Builder's plain messages, or the card's plain words, is in sight.
        let said = ["Can you make the release notes", "Did the build on main pass", "The build fix landed",
                    "Which of this month's invoices", "I'll read them from Fiken",
                    "Builder may use it", "to read this month's invoices"]
        let texts = app.staticTexts.matching(NSPredicate(format: said.map { _ in "label CONTAINS %@" }.joined(separator: " OR "), argumentArray: said))
        var words: XCUIElement?
        let until = Date().addingTimeInterval(10)
        while words == nil && Date() < until {
            words = texts.allElementsBoundByIndex.first { $0.isHittable }
        }
        shot(app, "picker up")
        guard let words else { return XCTFail("none of the Builder's messages is in sight over the picker") }
        words.tap()
        let went = find.waitForNonExistence(timeout: 5)
        shot(app, "picker tapped away")
        XCTAssertTrue(went, "the picker went")
        XCTAssertTrue(smiley(app, says: "Emoji"))
    }

    func testTheKeyboardGlyphSwapsTheKeyboardAndThePicker() {
        let app = builder()
        let find = openPicker(app)
        let field = app.textViews["Message"]
        smiley(app).tap()
        XCTAssertTrue(find.waitForNonExistence(timeout: 5), "the picker went for the keyboard")
        XCTAssertTrue(smiley(app, says: "Emoji"))
        shot(app, "keyboard back")
        XCTAssertTrue(field.value(forKey: "hasKeyboardFocus") as? Bool ?? false, "the composer has the cursor")
        smiley(app).tap()
        let back = find.waitForExistence(timeout: 5)
        shot(app, "picker back")
        XCTAssertTrue(back, "the picker came back")
        XCTAssertTrue(smiley(app, says: "Keyboard"))
    }

    // MARK: A long message (LOO-357)

    func testShowMoreOpensALongMessageAndShowLessFoldsIt() {
        let app = builder(at: "msg_2")
        let more = app.buttons["Show more"].firstMatch
        XCTAssertTrue(onScreen(more), "the long reply is cut")
        shot(app, "cut")
        more.tap()
        let less = app.buttons["Show less"].firstMatch
        XCTAssertTrue(less.waitForExistence(timeout: 5), "it opened")
        XCTAssertFalse(app.buttons["Show more"].exists)
        shot(app, "opened")
        less.tap()
        XCTAssertTrue(app.buttons["Show more"].firstMatch.waitForExistence(timeout: 5), "it folded again")
        shot(app, "folded again")
    }

    func testATapOnTheCutWordsOpensThem() {
        let app = builder(at: "msg_2")
        XCTAssertTrue(onScreen(app.buttons["Show more"].firstMatch), "the long reply is cut")
        let words = app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", "Routines run on webhooks")).firstMatch
        XCTAssertTrue(onScreen(words), "the cut words are on screen")
        words.tap()
        let opened = app.buttons["Show less"].firstMatch.waitForExistence(timeout: 5)
        shot(app, "opened by a tap on its words")
        XCTAssertTrue(opened, "it opened")
    }

    // MARK: A picture pasted (LOO-549)

    func testAPicturePastedIsAttached() {
        let app = builder()
        let attached = pastePicture(app)
        let came = attached.waitForExistence(timeout: 10)
        shot(app, "picture pasted")
        XCTAssertTrue(came, "the picture is attached")
    }

    /// Puts a picture on the clipboard and pastes it in the composer with Paste. Gives
    /// the attached picture over the words.
    private func pastePicture(_ app: XCUIApplication) -> XCUIElement {
        let picture = UIGraphicsImageRenderer(size: CGSize(width: 120, height: 80)).image { c in
            UIColor.systemTeal.setFill()
            c.fill(CGRect(x: 0, y: 0, width: 120, height: 80))
        }
        UIPasteboard.general.image = picture
        let field = app.textViews["Message"]
        field.tap()
        field.press(forDuration: 1)
        let paste = app.menuItems["Paste"].firstMatch
        XCTAssertTrue(paste.waitForExistence(timeout: 5), "Paste is offered for a picture")
        shot(app, "paste offered for a picture")
        paste.tap()
        return app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH %@", "Picture, Photo")).firstMatch
    }

    // MARK: A picture attached, tapped (LOO-550)

    func testAPictureAttachedOpensBigWithABin() {
        let app = builder()
        let attached = pastePicture(app)
        XCTAssertTrue(attached.waitForExistence(timeout: 10), "the picture is attached")
        attached.tap()
        let bin = app.buttons["Remove"].firstMatch
        XCTAssertTrue(bin.waitForExistence(timeout: 5), "the viewer, with its bin")
        XCTAssertTrue(app.buttons["Close"].exists)
        shot(app, "attached picture big")
        bin.tap()
        XCTAssertTrue(bin.waitForNonExistence(timeout: 5), "the viewer closed")
        XCTAssertTrue(attached.waitForNonExistence(timeout: 5), "the picture is out of the message")
        shot(app, "attached picture removed")
    }

    // MARK: A chat opened the first time (LOO-551)

    /// Opens `agent`'s chat from the list, as a long one the core hasn't fetched yet
    /// (`-uncached`, `-longChats`): its messages come a moment after it slid in, and show
    /// at once, at their end, with no scroll.
    private func openUncached(_ agent: String, last: String) {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-uncached", "-longChats"]
        app.launch()
        let row = app.staticTexts[agent].firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 20), "the agents list")
        row.tap()
        XCTAssertTrue(smiley(app).waitForExistence(timeout: 10), "the chat's composer")
        // Blank bubbles while they're on their way, and not "Nothing here yet".
        let ghosts = app.descendants(matching: .any)["Loading messages"].firstMatch
        let coming = ghosts.waitForExistence(timeout: 5)
        shot(app, "\(agent) waiting")
        XCTAssertTrue(coming, "the messages show they're on their way")
        XCTAssertFalse(app.staticTexts["Nothing here yet"].exists)
        let newest = app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", last)).firstMatch
        let shown = onScreen(newest, timeout: 14)
        shot(app, "\(agent) came")
        XCTAssertTrue(shown, "the newest message is on screen without a scroll")
        XCTAssertFalse(ghosts.exists, "the blank bubbles went")
    }

    func testAChatOpenedTheFirstTimeShowsItsMessages() {
        openUncached("Builder", last: "I'll read them from Fiken")
    }

    func testALongChatOpenedTheFirstTimeShowsItsNewest() {
        // Its last reply ends with a form.
        openUncached("Gardener", last: "Next watering")
    }
}
