import Foundation
import Testing
@testable import Loom

/// An agent's computer on the phone (docs/computers.md, "Agent computers", "Watching and taking
/// over"), as desktop/src/model/computer.rs's tests have it: how it is, the sheet's watch
/// and pictures, and taking control.
@MainActor
@Suite struct ComputerTests {
    func listed(_ m: Model, computers: Bool) {
        m.take(["t": "result", "id": "app.acp", "ok": true, "value": ["programs": [], "computers": JSON(computers)]])
    }

    func state(_ m: Model, _ state: String, agent: String = "a_1", person: Bool = false) {
        m.take(["t": "computer.state", "agent": JSON(agent), "available": true, "why": "", "state": JSON(state), "person": JSON(person), "asked": ""])
    }

    func picture(_ agent: String) -> Picture {
        var bytes = Data(#"{"t":"computer.frame","agent":"\#(agent)","width":1280,"height":800}"#.utf8)
        bytes.append(0x0A)
        bytes.append(contentsOf: [0xFF, 0xD8, 0xFF, 0x0A, 0xD9])
        return Picture(message: bytes)!
    }

    @Test func aBinaryMessageIsItsHeadAndItsJPEG() {
        let p = picture("a_1")
        #expect(p.head["t"].text == "computer.frame")
        #expect(p.head["agent"].text == "a_1")
        // A newline in the JPEG is the JPEG's.
        #expect(p.jpeg == Data([0xFF, 0xD8, 0xFF, 0x0A, 0xD9]))
        #expect(Picture(message: Data("not a picture".utf8)) == nil)
    }

    @Test func theOpenChatsComputerIsAskedAboutOnlyWhereComputersRun() {
        let m = caughtUp()
        m.select("a_1")
        #expect(!m.fetches().contains { $0["name"] == "computer.watch" })
        #expect(!m.showsComputer("a_1"))
        listed(m, computers: true)
        let asked = m.fetches().filter { $0["name"] == "computer.watch" }
        #expect(asked.count == 1)
        #expect(asked[0]["args"] == ["agent": "a_1", "on": false])
        // Once a connection.
        #expect(!m.fetches().contains { $0["name"] == "computer.watch" })
        m.take(["t": "result", "id": asked[0]["id"], "ok": true, "value": ["agent": "a_1", "available": true, "why": "", "state": "asleep", "person": false, "asked": ""]])
        #expect(m.showsComputer("a_1"))
        #expect(!m.computer("a_1").running)
    }

    @Test func theSheetWatchesAndShowsOnlyItsComputersScreen() throws {
        let m = caughtUp()
        let watch = try #require(m.watchComputer("a_1"))
        #expect(watch["name"] == "computer.watch")
        #expect(watch["args"] == ["agent": "a_1", "on": true, "follow": false, "codecs": ["h264"]])
        #expect(m.watchComputer("a_1") == nil)
        state(m, "running")
        m.takePicture(picture("a_2"))
        #expect(m.computers.picture == nil)
        m.takePicture(picture("a_1"))
        #expect(m.computers.picture != nil)
        // Asleep, its screen isn't the screen any more.
        state(m, "asleep")
        #expect(m.computers.picture == nil)
        let stop = try #require(m.watchComputer(nil))
        #expect(stop["args"] == ["agent": "a_1", "on": false])
    }

    @Test func theScreenAsVideoStartsAtAKeyFrame() throws {
        // Its NAL units, without their start codes, three bytes or four.
        let units = ScreenVideo.nalUnits([0, 0, 0, 1, 9, 16, 0, 0, 1, 0x67, 66, 0, 0, 0, 1, 0x65, 136])
        #expect(units == [[9, 16], [0x67, 66], [0x65, 136]])
        let m = caughtUp()
        _ = try #require(m.watchComputer("a_1"))
        state(m, "running")
        func unit(_ key: Bool, _ body: [UInt8]) -> Picture {
            var bytes = Data(#"{"t":"computer.frame","agent":"a_1","width":1920,"height":1080,"codec":"h264","key":\#(key)}"#.utf8)
            bytes.append(0x0A)
            bytes.append(contentsOf: body)
            return Picture(message: bytes)!
        }
        // Before a key frame, nothing's decoded.
        m.takePicture(unit(false, [0, 0, 0, 1, 9, 48, 0, 0, 0, 1, 0x41, 154]))
        #expect(m.computers.decoded == nil && m.computers.video == nil)
        #expect(m.computers.screen.width == 1920)
        // A key frame that doesn't decode has it watch again, for another.
        m.takePicture(unit(true, [0, 0, 0, 1, 9, 16, 0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 2, 0, 0, 1, 0x65, 3]))
        #expect(m.computers.decoded == nil && !m.computers.keyed)
        #expect(m.fetches().contains { $0["name"] == "computer.watch" && $0["args"]["codecs"] == ["h264"] })
    }

    @Test func theInstanceHearsTheSizeTheScreenIsShownAt() throws {
        let m = caughtUp()
        // Not watching yet: kept for the watch.
        #expect(m.showScreen(width: 1170, height: 731) == nil)
        let watch = try #require(m.watchComputer("a_1"))
        #expect(watch["args"]["width"] == 1184 && watch["args"]["height"] == 736)
        #expect(m.showScreen(width: 1180, height: 736) == nil)
        let wider = try #require(m.showScreen(width: 2340, height: 1462))
        #expect(wider["args"]["width"] == 2368)
    }

    @Test func inputWaitsForControlAndGoesInTheScreensPixels() throws {
        let m = caughtUp()
        _ = m.watchComputer("a_1")
        state(m, "running")
        #expect(m.computerInput(["kind": "click", "x": 40, "y": 60]) == nil)
        let take = try #require(m.takeComputer(true))
        #expect(take["name"] == "computer.take")
        m.take(["t": "result", "id": take["id"], "ok": true, "value": ["agent": "a_1", "available": true, "why": "", "state": "running", "person": true, "asked": ""]])
        let click = try #require(m.computerInput(["kind": "click", "x": 40, "y": 60, "button": "left", "count": 1]))
        #expect(click["name"] == "computer.input")
        #expect(click["args"]["agent"] == "a_1" && click["args"]["x"] == 40)
        // Refused as no longer theirs: they don't have it.
        m.take(["t": "result", "id": click["id"], "ok": false, "error": ["code": "not_yours", "message": "Take control first."]])
        #expect(!m.computer("a_1").person)
        state(m, "running", person: true)
        let give = try #require(m.takeComputer(false))
        #expect(give["name"] == "computer.give")
        #expect(!m.computer("a_1").person)
    }

    @Test func theSampleComputerWakesAndShowsItsScreen() async throws {
        let session = try await sampleSession()
        let m = session.model
        try #require(await eventually { m.computers.here })
        session.send(m.watchComputer("a_1"))
        try #require(await eventually { m.computer("a_1").running && m.computers.picture != nil })
        session.send(m.takeComputer(true))
        try #require(await eventually { m.computer("a_1").person })
        let before = m.computers.picture
        session.send(m.computerInput(["kind": "text", "text": "hi"]))
        #expect(await eventually { m.computers.picture != before })
        session.send(m.watchComputer(nil))
    }
}
