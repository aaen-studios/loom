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

    /// A 0.7.1 app on a 0.7.0 server: Settings asked, and the server didn't have the
    /// command. Nothing's said, and Settings leaves Usage counts out until it connects again.
    @Test func aServerWithoutCountsLeavesThemOutQuietly() {
        let m = Model()
        m.take(["t": "welcome", "user": "u_1", "device": "d_1"])
        #expect(m.showsCounts)
        let ask = m.loadCounts()
        m.take(["t": "result", "id": ask["id"], "ok": false,
                "error": ["code": "unknown_command", "message": "Version 1 has no command instance.counts."]])
        #expect(m.notice == nil)
        #expect(!m.showsCounts)
        // Any other refusal is still said.
        let set = m.setCounts(true)
        m.take(["t": "result", "id": set["id"], "ok": false, "error": ["code": "not_allowed", "message": "Only the owner says."]])
        #expect(m.notice == "Only the owner says.")
        m.take(["t": "welcome", "user": "u_1", "device": "d_1"])
        #expect(m.showsCounts)
    }

    /// Offer to report loom bugs shows only where the server's defaults have it.
    @Test func reportBugsShowsOnlyWhereTheServerHasIt() {
        let m = Model()
        m.takeDefaults(["busy": "steer"])
        #expect(!m.reportBugsHere)
        m.takeDefaults(["busy": "steer", "report_bugs": false])
        #expect(m.reportBugsHere && !m.reportBugsDefault)
    }
}
