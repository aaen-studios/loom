import CoreGraphics
import SwiftUI
import Testing
@testable import Loom

/// Tables and the rest of GitHub's Markdown in a message (docs/chat.md, "Long messages and
/// tables"), as desktop/src/model.rs reads them (`pieces`, `table_cells`, `table_copy`).
@MainActor @Suite struct TableTests {
    @Test func aTableIsItsHeaderItsColumnsAlignmentsAndItsRows() {
        let parts = MarkdownView.parse("Today:\n\n| Item | kcal | Note |\n|:---|---:|:-:|\n| Toast | 355 | **warm** |\n| Eggs | 210 |\n\nOn track.")
        guard parts.count == 3, case .table(let t) = parts[1] else {
            Issue.record("no table in \(parts)")
            return
        }
        #expect(parts[0] == .paragraph("Today:"))
        #expect(parts[2] == .paragraph("On track."))
        #expect(t.head == ["Item", "kcal", "Note"])
        #expect(t.aligns == [.leading, .trailing, .center])
        #expect(t.rows == [["Toast", "355", "**warm**"], ["Eggs", "210"]])
        // A short row keeps its columns, its missing cells empty.
        #expect(t.grid.last == ["Eggs", "210", ""])
        #expect(t.rowCount == "2 rows")
    }

    @Test func aTableNeedsItsDividerAndEndsAtABlankLine() {
        // Without a divider, lines of pipes show as they were written.
        #expect(MarkdownView.parse("| a | b |\n| 1 | 2 |") == [.raw("| a | b |\n| 1 | 2 |")])
        let parts = MarkdownView.parse("a | b\n--- | ---\n1 | 2\n\n3 | 4")
        guard case .table(let t) = parts.first else {
            Issue.record("no table in \(parts)")
            return
        }
        // Without the outer pipes too.
        #expect(t.head == ["a", "b"])
        #expect(t.rows == [["1", "2"]])
        #expect(parts.count == 2)
    }

    @Test func anEscapedPipeStaysInItsCell() {
        #expect(MarkdownTable.cells(#"| a \| b | c |"#) == ["a | b", "c"])
        #expect(MarkdownTable.cells("no pipes") == nil)
        #expect(MarkdownTable.divider("|---|:--|--:|:-:|") == [.leading, .leading, .trailing, .center])
        #expect(MarkdownTable.divider("| a | --- |") == nil)
    }

    @Test func aTableInACodeBlockStaysCode() {
        let parts = MarkdownView.parse("```\n| a | b |\n|---|---|\n```")
        #expect(parts == [.code(language: "", text: "| a | b |\n|---|---|")])
    }

    @Test func aTableIsCopiedAsCSVMarkdownOrText() {
        let t = MarkdownTable(head: ["Item", "Note"], aligns: [.leading, .leading], rows: [["**Toast**", "warm, \"crisp\""], ["Eggs", "a | b"]])
        #expect(t.copy(.csv) == "Item,Note\r\nToast,\"warm, \"\"crisp\"\"\"\r\nEggs,a | b")
        #expect(t.copy(.markdown) == "| Item | Note |\n| --- | --- |\n| Toast | warm, \"crisp\" |\n| Eggs | a \\| b |")
        #expect(t.copy(.text) == "Item   Note\nToast  warm, \"crisp\"\nEggs   a | b")
    }

    @Test func columnsFitTheBubbleOrTheTableScrolls() {
        // They fit: each its widest line, the room left shared out in proportion.
        #expect(MarkdownTable.widths([100, 50], room: 300) == [200, 100])
        // Too wide for their widest lines, they shrink alike, none under its floor.
        let w = MarkdownTable.widths([300, 60], room: 300)!
        #expect(abs(w.reduce(0, +) - 300) < 0.01)
        #expect(w[1] == 60)
        #expect(w[0] >= MarkdownTable.floor(300))
        // Narrow columns are their own floor.
        #expect(MarkdownTable.floor(60) == 60)
        #expect(MarkdownTable.floor(200) == 120)
        #expect(MarkdownTable.floor(800) == 280)
        // Not even the floors fit: it scrolls, each column at most `widest`.
        #expect(MarkdownTable.widths([200, 200, 200], room: 300) == nil)
        #expect(MarkdownTable.scrollWidths([200, 600]) == [200, 280])
    }

    @Test func taskItemsAreBoxes() {
        #expect(MarkdownView.item("- [ ] Pack") ?? ("", "") == (MarkdownView.taskOpen, "Pack"))
        #expect(MarkdownView.item("* [x] Book") ?? ("", "") == (MarkdownView.taskDone, "Book"))
        #expect(MarkdownView.item("1. [X] First") ?? ("", "") == (MarkdownView.taskDone, "First"))
        #expect(MarkdownView.item("- plain") ?? ("", "") == ("•", "plain"))
        #expect(MarkdownView.item("2) two") ?? ("", "") == ("2.", "two"))
    }

    @Test func footnotesShowAsTheDesktopShowsThem() {
        // `[1]` in italics, straight after a word too, and code left as it is.
        let s = MarkdownView.inline("Prices[^1] and `code[^2]`")
        #expect(String(s.characters) == "Prices[1] and code[^2]")
        let mark = s.runs.first { String(s[$0.range].characters) == "[1]" }
        #expect(mark?.inlinePresentationIntent?.contains(.emphasized) == true)
        // A footnote's own line is its own paragraph.
        #expect(MarkdownView.parse("Text\n[^1]: Per person.") == [.paragraph("Text"), .paragraph("[^1]: Per person.")])
        #expect(String(MarkdownView.inline("[^1]: Per person.").characters) == "[1]: Per person.")
        // Strikethrough is drawn struck through.
        let struck = MarkdownView.inline("~~old~~ new")
        #expect(String(struck.characters) == "old new")
        #expect(struck.runs.first?.strikethroughStyle == .single)
    }
}
