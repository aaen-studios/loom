import Foundation
import Testing
@testable import Loom

/// Usage counts (docs/updates.md, "Usage counts"), as desktop/src/model/counts.rs keeps them: the
/// owner is asked until they answer, on any device, and What's sent shows the bytes the
/// instance kept.
@MainActor
@Suite struct CountsTests {
    static let body = #"{"v":1,"day":"2026-12-03","version":"0.7.1","os":"linux","kind":"server","counts":{"agents":4,"messages":"10-49","views":3,"routines":12}}"#

    @Test func theOwnerIsAskedUntilTheyAnswer() {
        let m = Model()
        m.take(["t": "welcome", "user": "u_1", "device": "d_1", "counts_ask": true])
        #expect(m.counts.ask)
        let said = m.setCounts(false)
        #expect(said["name"].text == "instance.counts" && said["args"]["on"].bool == false)
        #expect(!m.counts.ask && m.counts.on == false)
        // Answered on another device: its frame takes the question away here too.
        m.take(["t": "welcome", "user": "u_1", "device": "d_1", "counts_ask": true])
        m.take(["t": "counts", "on": true, "may": true])
        #expect(!m.counts.ask && m.counts.on == true)
        m.take(["t": "welcome", "user": "u_1", "device": "d_1"])
        #expect(!m.counts.ask)
    }

    @Test func whatsSentShowsTheBytesTheInstanceKept() {
        let m = Model()
        let ask = m.loadCounts()
        let sent = Int(Date(timeIntervalSinceNow: -3600).timeIntervalSince1970 * 1000)
        let next = Int(Date(timeIntervalSinceNow: 7200).timeIntervalSince1970 * 1000)
        m.take(["t": "result", "id": ask["id"], "ok": true, "value": [
            "on": true, "may": true,
            "last": ["body": JSON(Self.body), "day": "2026-12-03", "at": JSON(sent), "sent": true],
            "next": ["body": JSON(Self.body), "day": "2026-12-04", "at": JSON(next)],
        ]])
        #expect(m.counts.last?.body == Self.body)
        #expect(m.counts.lastSaid.hasPrefix("Sent ") && m.counts.lastSaid.hasSuffix(" to loom.rip"))
        #expect(m.counts.lastLine?.hasPrefix("Last sent ") == true)
        #expect(m.counts.nextSaid().hasPrefix("Today's so far, sent after "))
    }

    @Test func aReportThatDidntGoSaysWhy() {
        let m = Model()
        m.take(["t": "counts", "on": false, "may": false,
                "last": ["body": JSON(Self.body), "day": "2026-12-03", "at": 1_796_400_000_000, "sent": false, "why": "loom.rip answered 503"],
                "next": ["body": JSON(Self.body), "day": "2026-12-04", "at": 0]])
        #expect(m.counts.lastSaid.hasSuffix(": loom.rip answered 503"))
        #expect(m.counts.nextSaid() == "Only sent if this is on")
        #expect(!m.counts.may)
        #expect(CountsState().lastSaid == "Nothing sent yet" && CountsState().lastLine == nil)
    }
}
