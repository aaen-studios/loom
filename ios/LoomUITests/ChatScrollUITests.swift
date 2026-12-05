import XCTest

/// How the chat scrolls as a person reads it, on sample frames: a long chat (`-longChats`)
/// with a long reply streaming into it (`-stream`). The reply's end stays in sight while
/// the chat follows it; nothing moves under a person who scrolled up to read, and Jump to
/// latest takes them back; a sent message shows at once; the keyboard keeps the end in
/// sight; and a slow drag up stays where it's let go (LOO-488). With `LOOM_METER` naming a
/// folder, the app writes each frame there (`FrameMeter`), and each test prints what it
/// measured as a `SAMPLE` line.
@MainActor
final class ChatScrollUITests: XCTestCase {
    /// The Gardener's chat, long, with its pictures and its form at its end. With
    /// `stream`, a long reply streams into it once the test says so with `startStream()`.
    private func gardener(stream: Bool = false) -> XCUIApplication {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-longChats", "-open", "a_4"] + (stream ? ["-stream", "go"] : [])
        if let dir = meterDir { app.launchEnvironment["LOOM_METER"] = dir }
        app.launch()
        XCTAssertTrue(app.textViews["Message"].waitForExistence(timeout: 20), "the chat's composer")
        return app
    }

    /// Has the reply start streaming, 0.3 seconds from now: a Darwin notification the
    /// app's `-stream go` waits for. A launch on a slow simulator can take longer than any
    /// delay from it.
    private func startStream() {
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), CFNotificationName("no.aaenz.loom.stream" as CFString), nil, nil, true)
    }

    private var meterDir: String? { ProcessInfo.processInfo.environment["LOOM_METER"].flatMap { $0.isEmpty ? nil : $0 } }

    /// Words, found by a part of them.
    private func words(_ app: XCUIApplication, _ part: String) -> XCUIElement {
        app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", part)).firstMatch
    }

    /// Waits for `element` to be on screen, where a tap reaches it.
    private func onScreen(_ element: XCUIElement, timeout: TimeInterval = 10) -> Bool {
        let hittable = XCTNSPredicateExpectation(predicate: NSPredicate(format: "exists == true AND hittable == true"), object: element)
        return XCTWaiter().wait(for: [hittable], timeout: timeout) == .completed
    }

    /// A drag down the chat, as a person's slow scroll up through it is: pressed, moved at
    /// 250 points a second and let go, from `from` to `to` of the window's height.
    private func dragDown(_ app: XCUIApplication, from: CGFloat = 0.3, to: CGFloat = 0.62) {
        let w = app.windows.firstMatch
        w.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: from))
            .press(forDuration: 0.1, thenDragTo: w.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: to)),
                   withVelocity: XCUIGestureVelocity(250), thenHoldForDuration: 0)
    }

    /// The top of the composer, where the chat's end should sit.
    private func composerTop(_ app: XCUIApplication) -> CGFloat {
        app.textViews["Message"].frame.minY
    }

    // MARK: Following a reply as it streams

    func testAStreamingReplyKeepsItsEndInSight() {
        let app = gardener(stream: true)
        startStream()
        let from = Date().timeIntervalSince1970
        // What it measured is printed first, as it is too when the chat doesn't keep up.
        let last = words(app, "whether the basil is ready for a bigger pot")
        let ended = onScreen(last, timeout: 40)
        shot(app, "stream ended")
        let newest = words(app, "the mint looked dry")
        let after = ended && onScreen(newest, timeout: 10)
        let over = after && newest.frame.maxY <= composerTop(app)
        shot(app, "messages after it")
        report("stream", from: from, to: Date().timeIntervalSince1970)
        XCTAssertTrue(ended, "the reply's last words are on screen as they come")
        XCTAssertTrue(after, "the messages after it are on screen as they come")
        XCTAssertTrue(over, "over the composer")
    }

    // MARK: Reading further up while it streams

    func testNothingMovesUnderAPersonReadingFurtherUp() {
        let app = gardener(stream: true)
        Thread.sleep(forTimeInterval: 1.5)
        for _ in 0..<3 {
            dragDown(app, from: 0.25, to: 0.75)
            Thread.sleep(forTimeInterval: 0.8)
        }
        Thread.sleep(forTimeInterval: 1)
        // Words in sight, between the header and the composer, to watch while the reply
        // streams in under them.
        let bottom = composerTop(app) - 20
        let inSight = app.staticTexts.allElementsBoundByIndex.first { t in
            t.label.count > 25 && t.frame.minY > 150 && t.frame.maxY < bottom && t.isHittable
        }
        guard let anchor = inSight else {
            shot(app, "nothing in sight")
            return XCTFail("a message's words are in sight after scrolling up")
        }
        let label = anchor.label
        let watched = app.staticTexts[label].firstMatch
        let rest = watched.frame.minY
        startStream()
        let from = Date().timeIntervalSince1970
        shot(app, "reading further up")
        var drift: CGFloat = 0
        var samples = 0
        let until = Date().addingTimeInterval(22)
        // Through the reply's stream, its end, and the two messages after it.
        while Date() < until {
            if words(app, "the mint looked dry").exists { break }
            drift = max(drift, abs(watched.frame.minY - rest))
            samples += 1
            Thread.sleep(forTimeInterval: 0.3)
        }
        Thread.sleep(forTimeInterval: 1)
        drift = max(drift, abs(watched.frame.minY - rest))
        shot(app, "after the reply came")
        sample("drift: \(String(format: "%.1f", drift)) pt over \(samples) samples, watching \"\(label.prefix(30))\"")
        report("reading up", from: from, to: Date().timeIntervalSince1970)
        XCTAssertLessThanOrEqual(drift, 1, "the message read stays where it was while the reply streams in under it")
        let jump = app.buttons["Jump to latest"]
        XCTAssertTrue(jump.waitForExistence(timeout: 3), "Jump to latest, while scrolled up")
        shot(app, "new messages below")
        // The reply and the two messages after it came since the person scrolled up.
        XCTAssertEqual(jump.value as? String, "3 new messages", "it says what came below")
    }

    func testJumpToLatestGoesToTheEnd() {
        let app = gardener(stream: true)
        Thread.sleep(forTimeInterval: 1.5)
        dragDown(app, from: 0.25, to: 0.75)
        Thread.sleep(forTimeInterval: 1)
        let jump = app.buttons["Jump to latest"]
        XCTAssertTrue(jump.waitForExistence(timeout: 5), "Jump to latest, once scrolled up")
        shot(app, "jump to latest")
        // While the reply streams in, it says so.
        startStream()
        let writing = XCTNSPredicateExpectation(predicate: NSPredicate(format: "value == %@", "Gardener is writing"), object: jump)
        XCTAssertEqual(XCTWaiter().wait(for: [writing], timeout: 15), .completed, "Gardener is writing, while the reply streams in below")
        shot(app, "jump to latest while writing")
        jump.tap()
        XCTAssertTrue(jump.waitForNonExistence(timeout: 5), "it goes at the end")
        let last = words(app, "whether the basil is ready for a bigger pot")
        XCTAssertTrue(onScreen(last, timeout: 30), "and the chat follows the reply from there")
        let newest = words(app, "the mint looked dry")
        XCTAssertTrue(onScreen(newest, timeout: 10), "and the messages after it")
        shot(app, "jumped to latest")
    }

    // MARK: Sending

    func testASentMessageShowsAtOnce() {
        let app = gardener()
        let field = app.textViews["Message"]
        field.tap()
        field.typeText("Are the tomatoes all right tonight?")
        let start = Date()
        app.buttons["send"].tap()
        let sent = words(app, "Are the tomatoes all right tonight?")
        var shownAfter: TimeInterval?
        var waitingShown = false
        let until = Date().addingTimeInterval(3)
        while Date() < until {
            if shownAfter == nil, sent.exists, sent.isHittable { shownAfter = Date().timeIntervalSince(start) }
            if app.staticTexts["Waiting to send"].exists { waitingShown = true }
            if shownAfter != nil && Date().timeIntervalSince(start) > 1.5 { break }
        }
        shot(app, "sent")
        sample("send: on screen after \(shownAfter.map { String(format: "%.2f s", $0) } ?? "never"), Waiting to send shown: \(waitingShown)")
        XCTAssertNotNil(shownAfter, "the sent message is on screen")
        XCTAssertLessThanOrEqual(sent.frame.maxY, composerTop(app), "over the composer")
        XCTAssertFalse(waitingShown, "no Waiting to send for a message that goes at once")
    }

    // MARK: The keyboard

    func testTheKeyboardKeepsTheEndInSight() {
        let app = gardener()
        let newest = words(app, "Next watering")
        XCTAssertTrue(onScreen(newest), "the chat's end")
        app.textViews["Message"].tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 5), "the keyboard")
        Thread.sleep(forTimeInterval: 1)
        shot(app, "keyboard up")
        XCTAssertTrue(newest.isHittable, "the end is in sight over the keyboard")
        XCTAssertLessThanOrEqual(newest.frame.maxY, composerTop(app), "over the composer")
        // Put away with a swipe down the chat.
        dragDown(app, from: 0.3, to: 0.5)
        Thread.sleep(forTimeInterval: 1)
        shot(app, "keyboard down")
        XCTAssertTrue(newest.isHittable, "still in sight with the keyboard put away")
    }

    // MARK: A slow drag up (LOO-488)

    /// The Builder's chat ends with a tall ask card, which made a slow drag up spring back
    /// to the end while the rows above it were laid out.
    func testASlowDragUpTheChatStaysWhereItIsLetGo() {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["-sample", "-open", "a_1"]
        if let dir = meterDir { app.launchEnvironment["LOOM_METER"] = dir }
        app.launch()
        let card = words(app, "Add your Fiken token")
        XCTAssertTrue(onScreen(card, timeout: 20), "the ask card at the chat's end")
        Thread.sleep(forTimeInterval: 1)
        // Each drag watches the highest words in sight. A drag let go while the finger still
        // moves leaves the chat coasting on, as far again as half the drag, and whether the
        // simulator's touches end that way changes from run to run (LOO-809): the words
        // nearest the composer would go out of sight, where the list draws none of them.
        var moves: [String] = []
        for drag in ["once", "twice"] {
            guard let highest = highestWords(app) else {
                shot(app, "nothing in sight before dragging \(drag)")
                return XCTFail("a message's words are in sight before dragging \(drag)")
            }
            let (label, before) = highest
            dragDown(app)
            Thread.sleep(forTimeInterval: 2)
            let watched = app.staticTexts[label].firstMatch
            shot(app, "dragged \(drag)")
            XCTAssertTrue(watched.exists, "\"\(label.prefix(30))\" is still in sight after dragging \(drag)")
            let after = watched.frame.minY
            moves.append("\"\(label.prefix(30))\" \(Int(before)) to \(Int(after))")
            XCTAssertGreaterThan(after, before + 150, "dragging \(drag) moved the chat, and it stayed where it was let go")
        }
        sample("drag: \(moves.joined(separator: ", then "))")
    }

    /// The highest of a message's words in sight, between the header and the composer, and
    /// where they are: what a drag down the chat keeps in sight longest.
    private func highestWords(_ app: XCUIApplication) -> (String, CGFloat)? {
        let bottom = composerTop(app) - 20
        // The chat's rows come top to bottom, so the first is the highest.
        let highest = app.staticTexts.allElementsBoundByIndex.first { t in
            t.label.count > 25 && t.frame.minY > 150 && t.frame.maxY < bottom && t.isHittable
        }
        return highest.map { ($0.label, $0.frame.minY) }
    }

    // MARK: The meter

    /// Prints what a test measured as a `SAMPLE` line, and adds it to `samples.txt` in the
    /// meter's folder, where CI reads them.
    private func sample(_ line: String) {
        print("SAMPLE \(line)")
        guard let dir = meterDir else { return }
        let path = (dir as NSString).appendingPathComponent("samples.txt")
        if !FileManager.default.fileExists(atPath: path) { FileManager.default.createFile(atPath: path, contents: nil) }
        guard let file = FileHandle(forWritingAtPath: path) else { return }
        file.seekToEndOfFile()
        file.write(Data("\(line)\n".utf8))
        try? file.close()
    }

    /// Prints the frames the app drew from `from` to `to`, when it measured them: how many,
    /// the hitches (a frame that took more than one and a half times its share) and their
    /// time per second, the farthest the chat was from its end while it followed, and the
    /// message rows drawn again.
    private func report(_ name: String, from: TimeInterval, to: TimeInterval) {
        guard let dir = meterDir else { return }
        Thread.sleep(forTimeInterval: 1)
        let csv = (dir as NSString).appendingPathComponent("frames.csv")
        // Kept by the test's name, as the next launch starts the file again.
        try? FileManager.default.copyItem(atPath: csv, toPath: (dir as NSString).appendingPathComponent("frames-\(name.replacingOccurrences(of: " ", with: "-")).csv"))
        guard let text = try? String(contentsOfFile: csv, encoding: .utf8) else {
            return sample("\(name): no frames.csv")
        }
        let frames = text.split(separator: "\n").dropFirst().compactMap { line -> [Double]? in
            let v = line.split(separator: ",").compactMap { Double($0) }
            return v.count == 5 && v[0] >= from && v[0] <= to ? v : nil
        }
        guard let first = frames.first, let lastFrame = frames.last else { return sample("\(name): no frames in the window") }
        let seconds = lastFrame[0] - first[0]
        // The display's frame time, the most common gap between frames.
        let gaps = frames.map { $0[1] }.filter { $0 > 0 }.sorted()
        let share = gaps.isEmpty ? 16.7 : gaps[gaps.count / 2]
        let hitches = frames.filter { $0[1] > share * 1.5 }
        let hitchMs = hitches.reduce(0) { $0 + ($1[1] - share) }
        let following = frames.filter { $0[3] == 1 }
        let farthest = following.map { $0[2] }.max() ?? 0
        let away = following.filter { $0[2] > 8 }.count
        let rows = Int(lastFrame[4] - first[4])
        sample(String(format: "%@: %.1f s, %d frames (%.0f fps, frame %.1f ms), %d hitches, %.1f ms/s hitch time, worst %.0f ms; following: farthest %.0f pt from the end, %d frames more than 8 pt away; %d message rows drawn",
                     name, seconds, frames.count, Double(frames.count) / max(seconds, 0.001), share, hitches.count, hitchMs / max(seconds, 0.001), frames.map { $0[1] }.max() ?? 0, farthest, away, rows))
    }
}
