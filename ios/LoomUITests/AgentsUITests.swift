import XCTest

/// The agents list as a person sees it, on sample frames shaped as a list of seven
/// (`-many`): Casper pinned as a card, each row with what was said last and when, the
/// secluded ones marked, a tap opening a chat, a long press with its menu, and New in the
/// toolbar. Each step keeps a screenshot, as `shot` does, in light and dark.
@MainActor
final class AgentsUITests: XCTestCase {
    func testSearchEveryDevinModel() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-many", "-still"]
        app.launch()
        let row = app.buttons["Builder"]
        XCTAssertTrue(row.waitForExistence(timeout: 15))
        row.press(forDuration: 1)
        app.buttons["Edit agent"].tap()
        app.segmentedControls.buttons["Brain"].tap()
        XCTAssertTrue(app.buttons["Devin"].waitForExistence(timeout: 5))
        app.buttons["Devin"].tap()
        app.buttons.containing(NSPredicate(format: "label BEGINSWITH 'Model'")).firstMatch.tap()
        let search = app.textFields["model-search"]
        XCTAssertTrue(search.waitForExistence(timeout: 5))
        search.tap()
        search.typeText("6.3")
        XCTAssertTrue(app.buttons["GPT-6.3 Astra"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Adaptive"].exists)
        shot(app, "Devin search")
        app.buttons["GPT-6.3 Astra"].tap()
        XCTAssertTrue(app.buttons["Save"].waitForExistence(timeout: 5))
        shot(app, "Devin agent default")
        app.buttons["Save"].tap()
        XCTAssertTrue(row.wait(for: \.isHittable, toEqual: true, timeout: 5))
    }

    func testEditFromTheListKeepsDraftAndReturnsToList() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-many", "-still"]
        app.launch()
        let row = app.buttons["Builder"]
        XCTAssertTrue(row.waitForExistence(timeout: 15))
        row.press(forDuration: 1)
        app.buttons["Edit agent"].tap()
        XCTAssertTrue(app.buttons["Bun character"].waitForExistence(timeout: 5))
        shot(app, "agent profile")
        app.buttons["Moss character"].tap()
        app.segmentedControls.buttons["Brain"].tap()
        shot(app, "agent brain")
        app.segmentedControls.buttons["Permissions"].tap()
        shot(app, "agent permissions")
        // A short flick can leave the sheet covering a row that still exists.
        let bar = app.navigationBars["Builder"]
        let start = bar.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        let end = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.85))
        start.press(forDuration: 0.1, thenDragTo: end)
        XCTAssertTrue(bar.waitForNonExistence(timeout: 5))
        XCTAssertTrue(row.wait(for: \.isHittable, toEqual: true, timeout: 5))
        row.press(forDuration: 1)
        app.buttons["Edit agent"].tap()
        XCTAssertTrue(app.buttons["Moss character"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.buttons["Moss character"].isSelected)
        app.buttons["Save"].tap()
        XCTAssertTrue(row.wait(for: \.isHittable, toEqual: true, timeout: 5))
        XCTAssertFalse(app.textViews["Message"].exists)
    }

    func testTheRowsSayWhatWasSaidAndOpenTheChat() {
        continueAfterFailure = false
        let app = XCUIApplication()
        // Nothing animating, so the waits after its long press's menu don't take a minute each.
        app.launchArguments = ["-sample", "-many", "-still"]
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

    /// Casper's pinned card draws Casper's thread in its top left (#585), in light and
    /// dark, and with the text at its largest. The card is one element to VoiceOver, so
    /// the thread is looked for in the card's picture: the pixels where it goes that
    /// aren't the card's grey.
    func testThePinnedCardDrawsItsThread() {
        continueAfterFailure = false
        for size in ["", "UICTContentSizeCategoryAccessibilityXXXL"] {
            let app = XCUIApplication()
            app.launchArguments = ["-sample", "-many"] + (size.isEmpty ? [] : ["-UIPreferredContentSizeCategoryName", size])
            app.launch()
            let casper = app.buttons["Casper"]
            XCTAssertTrue(casper.waitForExistence(timeout: 20), "Casper's pinned card")
            for appearance in [XCUIDevice.Appearance.light, .dark] {
                XCUIDevice.shared.appearance = appearance
                let name = "pinned card \(appearance == .dark ? "dark" : "light")\(size.isEmpty ? "" : " largest text")"
                // Long enough for the change of appearance to be drawn.
                Thread.sleep(forTimeInterval: 1)
                let card = casper.screenshot()
                let a = XCTAttachment(screenshot: card)
                a.name = name
                a.lifetime = .keepAlways
                add(a)
                shot(app, name + " screen")
                let marked = Self.inked(card.image, in: CGRect(x: 14, y: 14, width: 40, height: 32), against: CGPoint(x: 7, y: 60))
                XCTAssertGreaterThan(marked, 0.03, "\(name): Casper's thread is drawn in the card's top left")
            }
            XCUIDevice.shared.appearance = .light
            app.terminate()
        }
    }

    /// The share of the pixels in `rect` (in points) of `image` that differ clearly from
    /// the one at `ground`, the card's own colour.
    private static func inked(_ image: UIImage, in rect: CGRect, against ground: CGPoint) -> Double {
        guard let cg = image.cgImage else { return 0 }
        let w = cg.width, h = cg.height
        var px = [UInt8](repeating: 0, count: w * h * 4)
        let drawn = px.withUnsafeMutableBytes { buf -> Bool in
            guard let ctx = CGContext(data: buf.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
                                      space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return false }
            ctx.draw(cg, in: CGRect(x: 0, y: 0, width: w, height: h))
            return true
        }
        guard drawn else { return 0 }
        let scale = Double(w) / Double(image.size.width)
        func at(_ x: Int, _ y: Int) -> (Int, Int, Int) {
            let i = (min(max(y, 0), h - 1) * w + min(max(x, 0), w - 1)) * 4
            return (Int(px[i]), Int(px[i + 1]), Int(px[i + 2]))
        }
        let g = at(Int(ground.x * scale), Int(ground.y * scale))
        let x0 = Int(rect.minX * scale), x1 = Int(rect.maxX * scale), y0 = Int(rect.minY * scale), y1 = Int(rect.maxY * scale)
        var marked = 0, all = 0
        for y in y0..<y1 {
            for x in x0..<x1 {
                let c = at(x, y)
                if abs(c.0 - g.0) + abs(c.1 - g.1) + abs(c.2 - g.2) > 60 { marked += 1 }
                all += 1
            }
        }
        return all == 0 ? 0 : Double(marked) / Double(all)
    }
}
