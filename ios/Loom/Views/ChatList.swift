import SwiftUI
import UIKit

/// One row of the chat: a message, a live view that follows the chat, a question waiting,
/// or the line over the oldest message saying the earlier ones are on the computer.
struct ChatRow: Identifiable, Equatable {
    enum Kind: Equatable {
        case earlier
        case message(Message)
        case live(LivePlaces.Spot)
        case approval(Approval)
    }

    var id: String
    var kind: Kind
    /// The space over it, from the row before.
    var gap: CGFloat
    /// How a message joins those from the same sender beside it (`personJoins`).
    var joined = Joined()
}

/// What every row is drawn with besides itself: the chat's agent, a group chat's colour,
/// the message a quote lit, the steps and thoughts open, and the live views drawn
/// elsewhere.
struct ChatRowContext: Equatable {
    var agent: Agent?
    var tint: String?
    var lit: String?
    var open: Set<String>
    var moved: [String: LivePlacement]
}

/// The chat's scroll, as a screen sees it: whether the person scrolled up from the end,
/// for Jump to latest, and going to the end or to a row.
@MainActor
@Observable
final class ChatScroll {
    /// Scrolled up from the end, past a line or two: Jump to latest shows.
    fileprivate(set) var away = false
    @ObservationIgnored fileprivate weak var list: ChatListView?

    /// To the end, following it from there as the chat grows.
    func toEnd(animated: Bool = true) {
        list?.toEnd(animated: animated)
    }

    /// To row `id`, placed at `anchor` (top, center or bottom). False while the chat
    /// doesn't have it.
    @discardableResult
    func to(_ id: String, anchor: UnitPoint, animated: Bool = true) -> Bool {
        list?.scroll(to: id, anchor: anchor, animated: animated) ?? false
    }
}

/// The chat's messages, in a collection view of UIKit's whose cells draw each row in
/// SwiftUI. It follows its end as the chat grows, set in the same layout pass, so a reply
/// streaming in never lags or jumps; a drag up stops that, and a drag back to the end or
/// Jump to latest starts it again. Further up, what's in sight stays where it is while
/// rows above it are measured, older ones come in over it, or new ones come under it.
/// Only the rows that changed are drawn again.
struct ChatList: UIViewRepresentable {
    var rows: [ChatRow]
    /// What every row is drawn with besides itself: when it changes, the rows are drawn again.
    var context: ChatRowContext
    var scroll: ChatScroll
    /// A tap anywhere in the chat, as it goes on to what it hit.
    var tapped: () -> Void
    var row: (ChatRow) -> AnyView

    func makeUIView(context: Context) -> ChatListView {
        ChatListView()
    }

    func updateUIView(_ list: ChatListView, context: Context) {
        list.content = row
        list.tapped = tapped
        list.scroll = scroll
        scroll.list = list
        list.update(rows, context: self.context)
    }
}

/// A row's cell, which knows the row it draws.
final class ChatCell: UICollectionViewCell {
    var row: String?
}

final class ChatListView: UICollectionView, UICollectionViewDelegate {
    var content: (ChatRow) -> AnyView = { _ in AnyView(EmptyView()) }
    var tapped: () -> Void = {}
    weak var scroll: ChatScroll?
    /// Whether it follows its end as the chat grows: until the person drags it up.
    private(set) var following = true
    private var rows: [String: ChatRow] = [:]
    private var order: [String] = []
    private var context: ChatRowContext?
    private var source: UICollectionViewDiffableDataSource<Int, String>!
    /// One of its own scrolls is moving it: what it does in each layout pass waits.
    private var moving = false
    /// Its height in the last layout pass, for the keyboard's coming and going.
    private var lastHeight: CGFloat = 0

    /// How far from the end counts as at it.
    private static let near: CGFloat = 8
    /// How far up from the end Jump to latest shows.
    private static let away: CGFloat = 40

    init() {
        let size = NSCollectionLayoutSize(widthDimension: .fractionalWidth(1), heightDimension: .estimated(100))
        let section = NSCollectionLayoutSection(group: .vertical(layoutSize: size, subitems: [NSCollectionLayoutItem(layoutSize: size)]))
        super.init(frame: .zero, collectionViewLayout: UICollectionViewCompositionalLayout(section: section))
        backgroundColor = .clear
        // Its rows' own buttons and menus answer taps; a row isn't picked as a whole.
        allowsSelection = false
        alwaysBounceVertical = true
        keyboardDismissMode = .interactive
        contentInsetAdjustmentBehavior = .never
        contentInset = Self.edges
        selfSizingInvalidation = .enabledIncludingConstraints
        delegate = self
        let cell = UICollectionView.CellRegistration<ChatCell, String> { [weak self] cell, _, id in
            guard let self, let row = self.rows[id] else { return }
            cell.row = id
            let view = self.content(row)
            cell.contentConfiguration = UIHostingConfiguration { view }.margins(.all, 0).minSize(height: 0)
            cell.backgroundConfiguration = .clear()
        }
        source = UICollectionViewDiffableDataSource(collectionView: self) { list, path, id in
            list.dequeueConfiguredReusableCell(using: cell, for: path, item: id)
        }
        let tap = UITapGestureRecognizer(target: self, action: #selector(tap(_:)))
        tap.cancelsTouchesInView = false
        tap.delegate = alongside
        addGestureRecognizer(tap)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    @objc private func tap(_ g: UITapGestureRecognizer) {
        tapped()
    }

    /// Lets the chat's tap go on beside what the rows recognize. Its own, as the scroll
    /// view is its pan's delegate already.
    private final class Alongside: NSObject, UIGestureRecognizerDelegate {
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
            true
        }
    }

    private let alongside = Alongside()

    // MARK: Rows

    /// The chat's rows now: the new ones put in, the gone ones taken out, and those that
    /// changed, or all with `context` changed, drawn again.
    func update(_ new: [ChatRow], context: ChatRowContext) {
        var ids: [String] = []
        ids.reserveCapacity(new.count)
        var byId: [String: ChatRow] = Dictionary(minimumCapacity: new.count)
        var changed: [String] = []
        var sameOrder = new.count == order.count
        for (i, r) in new.enumerated() {
            ids.append(r.id)
            if sameOrder && order[i] != r.id { sameOrder = false }
            byId[r.id] = r
            if let old = rows[r.id], old != r { changed.append(r.id) }
        }
        let redraw = context != self.context
        rows = byId
        self.context = context
        if !sameOrder {
            let stayed = Set(order)
            var snapshot = NSDiffableDataSourceSnapshot<Int, String>()
            snapshot.appendSections([0])
            snapshot.appendItems(ids)
            snapshot.reconfigureItems((redraw ? ids : changed).filter { stayed.contains($0) })
            order = ids
            // At once, with no fade: a sent message is there the moment it's written.
            apply(snapshot)
        } else if redraw || !changed.isEmpty {
            var snapshot = source.snapshot()
            snapshot.reconfigureItems(redraw ? ids : changed)
            apply(snapshot)
        }
    }

    /// The rows changed. Further up the chat, the row in sight stays where it is on screen,
    /// as older messages come in over it, or rows above it are taken out or change: what
    /// UIKit doesn't keep still by itself. Rows measured as they come near, it does.
    private func apply(_ snapshot: NSDiffableDataSourceSnapshot<Int, String>) {
        // Laid out first only when scrolled up so `anchor()` reads current cell frames;
        // while following the tail, the pre-apply pass is unnecessary work.
        let before: Anchor?
        if following {
            before = nil
        } else {
            layoutIfNeeded()
            before = anchor()
        }
        source.apply(snapshot, animatingDifferences: false)
        layoutIfNeeded()
        if let before, !moving { hold(before) }
    }

    // MARK: Following and holding still

    /// The offset at which its end is in sight.
    private var end: CGFloat {
        max(-adjustedContentInset.top, contentSize.height + adjustedContentInset.bottom - bounds.height)
    }

    private func clamped(_ y: CGFloat) -> CGFloat {
        min(max(y, -adjustedContentInset.top), end)
    }

    /// A row in sight and where it is on screen, to keep it there.
    private struct Anchor {
        var row: String
        var y: CGFloat
    }

    /// The topmost row in sight.
    private func anchor() -> Anchor? {
        let top = contentOffset.y
        var best: (y: CGFloat, row: String)?
        for case let cell as ChatCell in visibleCells {
            guard let row = cell.row, cell.frame.maxY > top else { continue }
            if best == nil || cell.frame.minY < best!.y { best = (cell.frame.minY, row) }
        }
        return best.map { Anchor(row: $0.row, y: $0.y - contentOffset.y) }
    }

    /// Scrolls so the row `before` names is where it was on screen.
    private func hold(_ before: Anchor) {
        guard let path = source.indexPath(for: before.row), let a = layoutAttributesForItem(at: path) else { return }
        let moved = (a.frame.minY - contentOffset.y) - before.y
        if abs(moved) > 0.5 { contentOffset.y = clamped(contentOffset.y + moved) }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        alignShort()
        settle()
    }

    /// The space over its first row and under its last.
    private static let edges = UIEdgeInsets(top: Tokens.Space.l, left: 0, bottom: Tokens.Space.s, right: 0)

    /// A chat shorter than the screen sits at its bottom, over the composer, as its newest
    /// messages always do: the space over it grows to fill the rest.
    private func alignShort() {
        let free = max(0, bounds.height - contentSize.height - Self.edges.top - Self.edges.bottom)
        let top = Self.edges.top + free
        if abs(contentInset.top - top) > 0.5 { contentInset.top = top }
    }

    /// After a layout pass: at the end while it follows; else with what was over the
    /// composer still there when the keyboard comes or goes.
    private func settle() {
        let height = bounds.height
        defer { lastHeight = height }
        guard !moving else { return }
        if following {
            // While a finger drags it or it coasts, it's theirs: it comes to the end as
            // they let go (`scrollViewWillEndDragging`).
            if isDragging || isDecelerating { return }
            let end = self.end
            if abs(contentOffset.y - end) > 0.5 { contentOffset.y = end }
            return
        }
        if lastHeight > 0, abs(height - lastHeight) > 0.5, !isTracking {
            contentOffset.y = clamped(contentOffset.y + lastHeight - height)
        }
    }

    func scrollViewDidScroll(_ s: UIScrollView) {
        let fromEnd = end - contentOffset.y
        if !moving && (isDragging || isDecelerating) {
            if fromEnd <= Self.near {
                following = true
            } else if isDragging && panGestureRecognizer.translation(in: self).y > 0 {
                // Dragged toward the older messages: it stops following.
                following = false
            }
        }
        let away = !following && fromEnd > Self.away
        if scroll?.away != away { scroll?.away = away }
        #if DEBUG
        FrameMeter.shared.fromEnd = fromEnd
        FrameMeter.shared.following = following
        #endif
    }

    /// A finger takes it, from one of its own scrolls too.
    func scrollViewWillBeginDragging(_ s: UIScrollView) {
        moving = false
    }

    /// Let go while it follows, or coasting to the end: it comes to rest at the end.
    func scrollViewWillEndDragging(_ s: UIScrollView, withVelocity velocity: CGPoint, targetContentOffset target: UnsafeMutablePointer<CGPoint>) {
        if following || end - target.pointee.y <= Self.near {
            following = true
            target.pointee.y = end
        }
    }

    func scrollViewDidEndDragging(_ s: UIScrollView, willDecelerate decelerate: Bool) {
        if !decelerate { settleAtEnd() }
    }

    func scrollViewDidEndDecelerating(_ s: UIScrollView) {
        settleAtEnd()
    }

    func scrollViewDidEndScrollingAnimation(_ s: UIScrollView) {
        moving = false
        if end - contentOffset.y <= Self.near { following = true }
        setNeedsLayout()
    }

    /// Come to rest while it follows: to the end the chat has now, which grew while the
    /// finger had it.
    private func settleAtEnd() {
        guard following, end - contentOffset.y > 0.5 else { return }
        moving = true
        setContentOffset(CGPoint(x: contentOffset.x, y: end), animated: true)
    }

    /// To the end, following it from there. From further than two screens up, most of the
    /// way at once and the rest moving, so it doesn't race through the whole chat.
    func toEnd(animated: Bool) {
        following = true
        if scroll?.away == true { scroll?.away = false }
        layoutIfNeeded()
        guard animated, window != nil, end - contentOffset.y > 1 else {
            contentOffset.y = end
            return
        }
        if end - contentOffset.y > bounds.height * 2 {
            contentOffset.y = end - bounds.height
            layoutIfNeeded()
        }
        moving = true
        setContentOffset(CGPoint(x: contentOffset.x, y: end), animated: true)
    }

    /// To row `id` at `anchor`: where it is once the rows around it are measured, found
    /// first at once and then moved to, when it's near.
    func scroll(to id: String, anchor: UnitPoint, animated: Bool) -> Bool {
        guard let path = source.indexPath(for: id) else { return false }
        following = false
        let at: UICollectionView.ScrollPosition = anchor == .top ? .top : anchor == .bottom ? .bottom : .centeredVertically
        let start = contentOffset
        for _ in 0..<2 {
            scrollToItem(at: path, at: at, animated: false)
            layoutIfNeeded()
        }
        let target = CGPoint(x: start.x, y: clamped(contentOffset.y))
        if animated, window != nil, abs(target.y - start.y) > 1, abs(target.y - start.y) < bounds.height * 2 {
            contentOffset = start
            moving = true
            setContentOffset(target, animated: true)
        } else {
            contentOffset = target
            if end - target.y <= Self.near { following = true }
        }
        return true
    }
}

