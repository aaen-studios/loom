import SwiftUI
import Testing
@testable import Loom

/// What's new (docs/updates.md, "What's new"), as desktop/src/model/whatsnew.rs keeps it: notes
/// the instance read after the app connected open the sheet once, and never again once
/// it was hidden.
@MainActor
@Suite struct WhatsNewTests {
    func release(_ v: String) -> JSON {
        ["version": JSON(v), "date": 1, "url": JSON("https://github.com/aaen-studios/loom/releases/tag/v\(v)"),
         "intro": "", "sections": [["title": "New", "items": ["A `thing`."]]]]
    }

    func came(_ versions: [String]) -> JSON {
        ["t": "whatsnew", "whatsnew": .array(versions.map(release))]
    }

    @Test func notesThatComeLateOpenOnce() {
        let m = Model()
        m.take(["t": "welcome", "device": "d_1"])
        #expect(!m.whatsNew.open)
        m.take(came(["0.6.0", "0.5.9"]))
        #expect(m.whatsNew.open && m.whatsNew.shown.first?.version == "0.6.0")
        // The same again: still the one sheet, as the person left it.
        m.whatsNew.expanded = ["0.5.9"]
        m.take(came(["0.6.0", "0.5.9"]))
        #expect(m.whatsNew.open && m.whatsNew.expanded == ["0.5.9"])
        // Hidden, then notes that were on their way, or a welcome from before the hide
        // reached the instance: it stays shut.
        #expect(m.hideWhatsNew() != nil)
        m.take(came(["0.6.0"]))
        #expect(!m.whatsNew.open)
        m.take(["t": "welcome", "device": "d_1", "whatsnew": [release("0.6.0")]])
        #expect(!m.whatsNew.open)
        // A newer release opens it again, with only what's new since.
        m.take(came(["0.6.1", "0.6.0"]))
        #expect(m.whatsNew.open && m.whatsNew.shown.count == 1)
    }

    @Test func sectionsAreMarkdownUnderTheirTitles() {
        let r = Release(["version": "0.6.1", "date": 2, "url": "", "intro": "Agents have computers.", "sections": [
            ["title": "Views", "items": ["**Live tables.** They update."], "markdown": "- **Live tables.** They update.\n\n### More"],
            // From an instance before `markdown`: its items as a list, its words as words.
            ["title": "Agent computers", "items": ["**One each.** A container.\n- Watch it."]],
            ["title": "", "items": ["Thanks."], "words": true],
        ]])
        #expect(r.intro == "Agents have computers.")
        #expect(r.sections[0].markdown == "- **Live tables.** They update.\n\n### More")
        #expect(r.sections[1].markdown == "- **One each.** A container.\n  - Watch it.")
        #expect(r.sections[2].markdown == "Thanks.")
        #expect(r.thanks.isEmpty)
    }

    /// Credits (release-notes/README.md, "Credits"): an entry's tag small and in the
    /// quietest ink, its links too, and Thanks a row for each person, with their picture
    /// when the instance has it.
    @Test func creditsAreTagsAndThanks() {
        let tagged = MarkdownView.inline("**Fixed.** It works. <small>Reported by [@TrygveDev](https://github.com/TrygveDev) in [#482](https://github.com/aaen-studios/loom/issues/482)</small>")
        let text = String(tagged.characters)
        #expect(text == "Fixed. It works. Reported by @TrygveDev in #482")
        let reported = tagged.range(of: "Reported by")!
        #expect(tagged[reported].foregroundColor == P.ink3)
        let link = tagged.range(of: "#482")!
        #expect(tagged[link].foregroundColor == P.ink3 && tagged[link].link != nil)
        #expect(tagged[tagged.range(of: "It works.")!].foregroundColor == nil)
        // In code it stays as it is.
        #expect(String(MarkdownView.inline("`<small>`").characters) == "<small>")

        let r = Release(["version": "0.6.1", "date": 2, "url": "", "intro": "", "sections": [], "thanks": [
            ["name": "TrygveDev", "initial": "T", "markdown": "**TrygveDev** reported [#482](https://github.com/aaen-studios/loom/issues/482).",
             "login": "TrygveDev", "avatar": JSON(Data([1, 2, 3]).base64EncodedString())],
            ["name": "Kari Nordmann", "initial": "K", "markdown": "**Kari Nordmann** contributed [#12](https://github.com/aaen-studios/loom/pull/12)."],
        ]])
        #expect(r.thanks.map(\.name) == ["TrygveDev", "Kari Nordmann"])
        #expect(r.thanks[0].avatar == Data([1, 2, 3]) && r.thanks[1].avatar.isEmpty)
        #expect(r.thanks[1].initial == "K")
    }

    @Test func hiddenOnAnotherDeviceBeforeTheNotesCame() {
        let m = Model()
        m.take(["t": "event", "kind": "whatsnew.hidden", "version": "0.6.0"])
        m.take(came(["0.6.0"]))
        #expect(!m.whatsNew.open)
    }
}
