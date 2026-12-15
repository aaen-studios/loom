import Foundation
import Testing
import UIKit
import UniformTypeIdentifiers
@testable import Loom

/// Videos in the chat (docs/chat.md, "Videos"), as desktop/src/model.rs has them: a file
/// block of a video is drawn as a view of one `<video>`, with a view's own player, and
/// its file is fetched whole, by a name its player knows its kind by.
@MainActor
struct VideoTests {
    @Test func aVideoIsAViewOfOnePlayer() throws {
        let clip = FileRef(file: "ab12", name: "IMG_0042", mime: "video/quicktime", size: 9, width: 1080, height: 1920)
        #expect(clip.isVideo && !clip.isImage)
        #expect(clip.videoName == "IMG_0042.mov")
        #expect(FileRef(file: "cd34", name: "Demo.MP4", mime: "video/mp4", size: 9).videoName == "Demo.MP4")
        // A WebM is a file: AVFoundation doesn't read it.
        #expect(!FileRef(file: "ef", name: "a.webm", mime: "video/webm", size: 9).isVideo)
        let view = try #require(clip.videoView)
        #expect(view.id == "video-ab12")
        #expect(view.pictures == ["ab12"])
        #expect(view.mediaNames["ab12"] == "IMG_0042.mov")
        guard case .media(let m) = view.tree.kind else {
            Issue.record("not a player: \(view.tree.kind)")
            return
        }
        // Its bar, its picture's shape, and nothing playing by itself.
        #expect(m.video && m.controls && !m.autoplay && !m.looped)
        #expect(abs(m.aspect - 1080.0 / 1920.0) < 1e-6)
        let square = try #require(FileRef(file: "cd34", name: "a.mp4", mime: "video/mp4", size: 9).videoView)
        guard case .media(let unsized) = square.tree.kind else { return }
        #expect(abs(unsized.aspect - 16.0 / 9.0) < 1e-6)
    }

    @Test func aVideoInTheChatIsFetchedWholeByItsName() throws {
        let m = caughtUp()
        m.select("a_1")
        let block: JSON = ["kind": "file", "file": "ab12", "name": "IMG_0042", "mime": "video/quicktime", "size": 9]
        came(m, [["id": "m_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1_795_187_000_000, "blocks": [block]]])
        let gets = m.fetches().filter { $0["t"] == "file.get" && $0["file"] == "ab12" }
        #expect(gets.count == 1)
        #expect(gets.first?["name"] == "IMG_0042.mov")
        #expect(gets.first?["thumb"] == .null)
        #expect(!m.fetches().contains { $0["t"] == "file.get" && $0["file"] == "ab12" })
    }

    @Test func aPastedVideoIsAttachedNotWords() {
        let movie = NSItemProvider(item: Data([0, 0, 0, 24]) as NSData, typeIdentifier: UTType.mpeg4Movie.identifier)
        #expect(PieceTextView.isVideo(movie) && PieceTextView.isAttached(movie))
        #expect(!PieceTextView.isVideo(NSItemProvider(object: "hello" as NSString)))
    }
}
