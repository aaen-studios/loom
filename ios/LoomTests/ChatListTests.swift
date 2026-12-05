import SwiftUI
import Testing
import UIKit
@testable import Loom

/// The chat's list (`ChatListView`) where what's in sight is, as its rows change under it.
@MainActor
@Suite struct ChatListTests {
    private static let context = ChatRowContext(agent: nil, tint: nil, lit: nil, open: [], moved: [:])

    /// Rows `r0`, `r1`, … each as tall as its height here, which it carries as its gap.
    private func rows(_ heights: [CGFloat]) -> [ChatRow] {
        heights.enumerated().map { ChatRow(id: "r\($0.offset)", kind: .earlier, gap: $0.element) }
    }

    /// Twenty rows as tall as the list guesses a row is before it's measured, so a row
    /// measured never moves what's in sight.
    private var twenty: [CGFloat] { Array(repeating: 100, count: 20) }

    /// A list in a window the size of a phone's chat, with `rows`, each drawn as tall as
    /// its gap, scrolled up to read `r10` at its top.
    private func reading(_ rows: [ChatRow]) -> (UIWindow, ChatListView) {
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 600))
        let list = ChatListView()
        list.frame = window.bounds
        list.content = { row in AnyView(Color.clear.frame(height: row.gap)) }
        window.addSubview(list)
        window.isHidden = false
        list.update(rows, context: Self.context)
        list.layoutIfNeeded()
        _ = list.scroll(to: "r10", anchor: .top, animated: false)
        return (window, list)
    }

    /// The offset at which the list's end is in sight.
    private func end(_ list: ChatListView) -> CGFloat {
        max(-list.adjustedContentInset.top, list.contentSize.height + list.adjustedContentInset.bottom - list.bounds.height)
    }

    /// Rows in sight and under it drawn again shorter, as a message whose link came
    /// broken was (LOO-598), never leave the chat scrolled past its end: an empty screen
    /// until a drag.
    @Test func rowsDrawnShorterNeverLeaveItPastItsEnd() {
        let (window, list) = reading(rows(twenty))
        #expect(!list.following)
        #expect(list.contentOffset.y > 900)
        list.update(rows(Array(twenty[..<10]) + Array(repeating: 1, count: 10)), context: Self.context)
        list.layoutIfNeeded()
        #expect(list.contentOffset.y <= end(list) + 0.5)
        #expect(list.visibleCells.contains { ($0 as? ChatCell)?.row == "r9" })
        window.isHidden = true
    }

    /// The same for rows taken out under it.
    @Test func rowsTakenOutNeverLeaveItPastItsEnd() {
        let (window, list) = reading(rows(twenty))
        #expect(!list.following)
        #expect(list.contentOffset.y > 900)
        list.update(rows(Array(twenty[..<10])), context: Self.context)
        list.layoutIfNeeded()
        #expect(list.contentOffset.y <= end(list) + 0.5)
        #expect(list.visibleCells.contains { ($0 as? ChatCell)?.row == "r9" })
        window.isHidden = true
    }
}
