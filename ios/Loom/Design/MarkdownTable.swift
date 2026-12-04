import SwiftUI
import UIKit

/// A Markdown table in a message (docs/chat.md, "Long messages and tables"), as the desktop
/// reads one (`model::pieces`, `table_cells`, `table_divider`): a header, its divider,
/// which says each column's alignment, and the rows under them, each cell its own
/// inline Markdown.
struct MarkdownTable: Equatable, Sendable {
    enum Align: Equatable, Sendable { case leading, center, trailing }

    var head: [String]
    var aligns: [Align]
    var rows: [[String]]

    /// How many columns it has: its widest row's, the header's included.
    var columns: Int { max(head.count, rows.map(\.count).max() ?? 0, aligns.count) }

    /// Its rows, the header first, each as wide as the table, with a missing cell empty.
    var grid: [[String]] {
        let n = columns
        return ([head] + rows).map { r in (0..<n).map { $0 < r.count ? r[$0] : "" } }
    }

    func align(_ column: Int) -> Align { column < aligns.count ? aligns[column] : .leading }

    /// A table row's cells, as written: `| a | b |` or `a | b`, a `\|` kept in its cell.
    /// Nil for a line that isn't one.
    static func cells(_ line: String) -> [String]? {
        var s = Substring(line.trimmingCharacters(in: .whitespaces))
        guard s.contains("|") else { return nil }
        if s.hasPrefix("|") { s = s.dropFirst() }
        if s.hasSuffix("|") && !s.dropLast().hasSuffix("\\") { s = s.dropLast() }
        var out: [String] = []
        var cell = ""
        var i = s.startIndex
        while i < s.endIndex {
            let c = s[i]
            let next = s.index(after: i)
            if c == "\\", next < s.endIndex, s[next] == "|" {
                cell.append("|")
                i = s.index(after: next)
                continue
            }
            if c == "|" {
                out.append(cell.trimmingCharacters(in: .whitespaces))
                cell = ""
            } else {
                cell.append(c)
            }
            i = next
        }
        out.append(cell.trimmingCharacters(in: .whitespaces))
        return out
    }

    /// The alignments a table's divider, under its header, gives its columns
    /// (`|---|:--:|--:|`). Nil for a line that isn't one.
    static func divider(_ line: String) -> [Align]? {
        guard let cells = cells(line), !cells.isEmpty else { return nil }
        var out: [Align] = []
        for c in cells {
            let left = c.hasPrefix(":"), right = c.hasSuffix(":") && c.count > 1
            let dashes = c.drop { $0 == ":" }.reversed().drop { $0 == ":" }
            guard !dashes.isEmpty, dashes.allSatisfy({ $0 == "-" }) else { return nil }
            out.append(left && right ? .center : right ? .trailing : .leading)
        }
        return out
    }

    /// The table that starts at `lines[i]`, a header with its divider under it, and the
    /// line after its last row. Nil when no table starts there.
    static func at(_ lines: [String], _ i: Int) -> (MarkdownTable, end: Int)? {
        guard i + 1 < lines.count, let head = cells(lines[i]), let aligns = divider(lines[i + 1]) else { return nil }
        var rows: [[String]] = []
        var end = i + 2
        while end < lines.count, !lines[end].trimmingCharacters(in: .whitespaces).isEmpty, let r = cells(lines[end]) {
            rows.append(r)
            end += 1
        }
        return (MarkdownTable(head: head, aligns: aligns, rows: rows), end)
    }

    // MARK: Copying it

    enum CopyAs { case csv, markdown, text }

    /// "3 rows" under it: its rows under the header (`model::table_rows`).
    var rowCount: String { rows.count == 1 ? "1 row" : "\(rows.count) rows" }

    /// Its cells as plain words, without their Markdown.
    var plain: [[String]] {
        grid.map { $0.map { String(MarkdownView.inline($0).characters).trimmingCharacters(in: .whitespaces) } }
    }

    /// It as CSV (RFC 4180, a cell with a comma, a quote or a line break in quotes), as a
    /// Markdown table, or as plain text in columns, as the desktop copies it
    /// (`model::table_copy`).
    func copy(_ how: CopyAs) -> String {
        let rows = plain
        switch how {
        case .csv:
            return rows.map { r in
                r.map { v in
                    v.contains(where: { $0 == "," || $0 == "\"" || $0 == "\n" || $0 == "\r" })
                        ? "\"" + v.replacingOccurrences(of: "\"", with: "\"\"") + "\"" : v
                }.joined(separator: ",")
            }.joined(separator: "\r\n")
        case .markdown:
            var out: [String] = []
            for (n, r) in rows.enumerated() {
                out.append("| " + r.map { $0.replacingOccurrences(of: "|", with: "\\|") }.joined(separator: " | ") + " |")
                if n == 0 { out.append("| " + Array(repeating: "---", count: r.count).joined(separator: " | ") + " |") }
            }
            return out.joined(separator: "\n")
        case .text:
            let n = columns
            let wide = (0..<n).map { c in rows.map { $0[c].count }.max() ?? 0 }
            return rows.map { r in
                (0..<n).map { c in c + 1 == n ? r[c] : r[c] + String(repeating: " ", count: wide[c] - r[c].count) }
                    .joined(separator: "  ")
                    .replacingOccurrences(of: "\\s+$", with: "", options: .regularExpression)
            }.joined(separator: "\n")
        }
    }

    // MARK: Its columns

    /// A column's least width while the table fits its bubble: wide enough that its
    /// words wrap only between them, about half its widest line, between `floorLeast`
    /// and `widest` points, and never wider than its widest line (`render_table` on the
    /// desktop, with the phone's narrower bounds).
    static let floorLeast: CGFloat = 120
    static let widest: CGFloat = 280

    static func floor(_ most: CGFloat) -> CGFloat { min(most, max(floorLeast, min(most / 2, widest))) }

    /// The columns' widths in `room` points, from each one's widest line (`most`), as the
    /// desktop lays them out: each its widest line with the room left over shared out in
    /// proportion when they fit; else every column grown from nothing alike, each stopping
    /// at its widest line and none narrower than its floor (`floor`). Nil when even the
    /// floors don't fit, and the table scrolls sideways.
    static func widths(_ most: [CGFloat], room: CGFloat) -> [CGFloat]? {
        let total = most.reduce(0, +)
        guard total > 0 else { return most }
        if total <= room {
            return most.map { $0 + (room - total) * $0 / total }
        }
        let floors = most.map(floor)
        guard floors.reduce(0, +) <= room else { return nil }
        // The common width every column that isn't held grows to: found by halving.
        var lo: CGFloat = 0, hi = most.max() ?? 0
        for _ in 0..<40 {
            let t = (lo + hi) / 2
            let sum = zip(most, floors).map { min(max(t, $1), $0) }.reduce(0, +)
            if sum > room { hi = t } else { lo = t }
        }
        return zip(most, floors).map { min(max(lo, $1), $0) }
    }

    /// The columns' widths while the table scrolls sideways: each its widest line, but no
    /// wider than `widest`, where its words wrap.
    static func scrollWidths(_ most: [CGFloat]) -> [CGFloat] { most.map { min($0, widest) } }
}

/// A table in a message, drawn as the desktop draws it (LOO-583): a frame with rounded
/// corners in the strong line's colour, the header row tinted, a line between every row
/// and column, and each column aligned as its divider says, its numbers tabular. A table
/// wider than its bubble scrolls sideways inside the frame, which stays where it is.
/// Under it, how many rows it has and Copy, whose menu has the other ways to copy it.
struct TableView: View {
    var table: MarkdownTable
    var links: Inline
    var side: CGFloat
    @State private var copied = false

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.xs + 2) {
            let shape = RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous)
            ViewThatFits(in: .horizontal) {
                cells(scrolls: false)
                ScrollView(.horizontal, showsIndicators: false) { cells(scrolls: true) }
                    .noEdgeEffect()
                    // The frame clips it, with its corners.
                    .scrollClipDisabled()
                    // `-tableEnd` at launch starts each one scrolled to its end, for screenshots.
                    .defaultScrollAnchor(ProcessInfo.processInfo.arguments.contains("-tableEnd") ? .trailing : .leading)
            }
            .background(P.bg)
            .clipShape(shape)
            .overlay(shape.strokeBorder(P.lineStrong, lineWidth: 1))
            line
        }
    }

    private func cells(scrolls: Bool) -> some View {
        let grid = table.grid
        let n = table.columns
        return TableGrid(columns: n, scrolls: scrolls) {
            ForEach(grid.indices, id: \.self) { r in
                ForEach(0..<n, id: \.self) { c in
                    cell(grid[r][c], row: r, column: c, lastRow: r == grid.count - 1, lastColumn: c == n - 1)
                }
            }
        }
    }

    private func cell(_ s: String, row: Int, column: Int, lastRow: Bool, lastColumn: Bool) -> some View {
        let align = table.align(column)
        let a: Alignment = align == .center ? .top : align == .trailing ? .topTrailing : .topLeading
        let t: TextAlignment = align == .center ? .center : align == .trailing ? .trailing : .leading
        return MarkdownView.text(s, links: links, side: side)
            .font(Fonts.ui(Tokens.PhoneSize.small + 1, row == 0 ? .medium : .regular, relativeTo: .subheadline))
            .monospacedDigit()
            .foregroundStyle(P.ink)
            .multilineTextAlignment(t)
            .lineSpacing(2)
            .padding(.horizontal, 12)
            .padding(.vertical, 7)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: a)
            .background { Rectangle().fill(row == 0 ? P.raised : Color.clear) }
            .overlay(alignment: .trailing) {
                if !lastColumn { Rectangle().fill(P.lineStrong).frame(width: 1) }
            }
            .overlay(alignment: .bottom) {
                if !lastRow { Rectangle().fill(P.lineStrong).frame(height: 1) }
            }
    }

    /// "3 rows" and Copy, which copies it as CSV, beside a chevron with Copy as CSV, Copy
    /// as Markdown and Copy as text.
    private var line: some View {
        HStack(spacing: Tokens.Space.s) {
            Text(table.rowCount)
            HStack(spacing: 0) {
                Button {
                    put(.csv)
                } label: {
                    Label(copied ? "Copied" : "Copy", systemImage: copied ? "checkmark" : "doc.on.doc")
                        .labelStyle(TightLabel())
                        .padding(.horizontal, Tokens.Space.s)
                        .frame(height: 24)
                }
                .accessibilityLabel(copied ? "Copied" : "Copy as CSV")
                Rectangle().fill(P.line).frame(width: 1, height: 24)
                Menu {
                    Button("Copy as CSV") { put(.csv) }
                    Button("Copy as Markdown") { put(.markdown) }
                    Button("Copy as text") { put(.text) }
                } label: {
                    Image(systemName: "chevron.down")
                        .font(.system(size: 10, weight: .semibold))
                        .frame(width: 22, height: 24)
                        .contentShape(Rectangle())
                }
                .accessibilityLabel("Copy as")
            }
            .buttonStyle(.plain)
            .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.row, style: .continuous).strokeBorder(P.line, lineWidth: 1))
        }
        .font(Fonts.caption)
        .foregroundStyle(P.ink3)
    }

    private func put(_ how: MarkdownTable.CopyAs) {
        UIPasteboard.general.string = table.copy(how)
        copied = true
        Task {
            try? await Task.sleep(for: .seconds(1.5))
            copied = false
        }
    }
}

private extension View {
    /// Without the soft edge iOS 26 draws where a scroll view meets its end, which would
    /// cut into the table's last column inside its frame.
    @ViewBuilder
    func noEdgeEffect() -> some View {
        if #available(iOS 26.0, *) {
            scrollEdgeEffectHidden(true, for: .horizontal)
        } else {
            self
        }
    }
}

/// An icon and its words close together, for the small Copy under a table.
private struct TightLabel: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 4) {
            configuration.icon.font(.system(size: 11))
            configuration.title
        }
    }
}

/// A table's cells, row by row, on one grid of columns (`MarkdownTable.widths`). Laid
/// out to fit, its least width is its columns' floors, so `ViewThatFits` takes it while
/// they fit and the scrolling one when they don't; scrolling, each column is its widest
/// line, up to `MarkdownTable.widest`.
struct TableGrid: Layout {
    var columns: Int
    var scrolls: Bool

    struct Cache {
        /// Each column's widest line, unwrapped.
        var most: [CGFloat] = []
    }

    func makeCache(subviews: Subviews) -> Cache {
        var most = Array(repeating: CGFloat(0), count: max(columns, 1))
        for (i, s) in subviews.enumerated() {
            let w = s.sizeThatFits(.unspecified).width.rounded(.up)
            most[i % max(columns, 1)] = max(most[i % max(columns, 1)], w, 48)
        }
        return Cache(most: most)
    }

    private func widths(_ proposal: ProposedViewSize, _ cache: Cache) -> [CGFloat] {
        if scrolls { return MarkdownTable.scrollWidths(cache.most) }
        if let room = proposal.width, room.isFinite, let w = MarkdownTable.widths(cache.most, room: room) { return w }
        return cache.most.map(MarkdownTable.floor)
    }

    private func heights(_ widths: [CGFloat], _ subviews: Subviews) -> [CGFloat] {
        let n = max(columns, 1)
        var out = Array(repeating: CGFloat(0), count: (subviews.count + n - 1) / n)
        for (i, s) in subviews.enumerated() {
            let h = s.sizeThatFits(ProposedViewSize(width: widths[i % n], height: nil)).height
            out[i / n] = max(out[i / n], h.rounded(.up))
        }
        return out
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGSize {
        let w = widths(proposal, cache)
        return CGSize(width: w.reduce(0, +), height: heights(w, subviews).reduce(0, +))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) {
        let w = widths(ProposedViewSize(width: bounds.width, height: bounds.height), cache)
        let h = heights(w, subviews)
        let n = max(columns, 1)
        var y = bounds.minY
        for r in h.indices {
            var x = bounds.minX
            for c in 0..<n {
                let i = r * n + c
                guard i < subviews.count else { break }
                subviews[i].place(at: CGPoint(x: x, y: y), anchor: .topLeading, proposal: ProposedViewSize(width: w[c], height: h[r]))
                x += w[c]
            }
            y += h[r]
        }
    }
}
