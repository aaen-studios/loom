import Testing
import UIKit
import UniformTypeIdentifiers
@testable import Loom

/// A picture pasted in the composer, with Paste or from the keyboard's suggestion of the
/// newest screenshot, attached as a photo picked is (LOO-549).
@MainActor
@Suite(.serialized) struct PastePictureTests {
    static func png() -> Data {
        UIGraphicsImageRenderer(size: CGSize(width: 4, height: 4)).pngData { c in
            UIColor.red.setFill()
            c.fill(CGRect(x: 0, y: 0, width: 4, height: 4))
        }
    }

    /// The field, and the pictures it hands the composer.
    @MainActor final class Field {
        let box = ComposerBox()
        let view = PieceTextView()
        var pictures: [Data] = []
        var failed = 0

        init() {
            view.box = box
            view.takePictures()
            box.picturePasted = { [unowned self] in pictures.append($0) }
            box.pictureFailed = { [unowned self] in failed += 1 }
        }

        /// Waits for the pictures loading on the providers' threads.
        func waitFor(_ count: Int) async {
            for _ in 0..<100 where pictures.count + failed < count {
                try? await Task.sleep(for: .milliseconds(20))
            }
        }
    }

    @Test func takesPicturesAsWellAsWords() {
        let f = Field()
        let types = f.view.pasteConfiguration?.acceptableTypeIdentifiers ?? []
        #expect(types.contains(UTType.image.identifier))
        #expect(types.count > 1)
        #expect(f.view.pasteDelegate === f.view)
    }

    @Test func aPictureFromTheKeyboardIsAttached() async {
        let f = Field()
        let shot = NSItemProvider(item: Self.png() as NSData, typeIdentifier: UTType.png.identifier)
        #expect(f.view.canPaste([shot]))
        f.view.paste(itemProviders: [shot])
        await f.waitFor(1)
        #expect(f.pictures == [Self.png()])
        // Nothing goes in the words for it: the attachment's piece is put there once the
        // core has the file.
        #expect(f.view.text.isEmpty)
    }

    @Test func wordsAreNotAPicture() {
        #expect(!PieceTextView.isPicture(NSItemProvider(object: "hello" as NSString)))
        #expect(PieceTextView.isPicture(NSItemProvider(item: Self.png() as NSData, typeIdentifier: UTType.png.identifier)))
    }

    @Test func pastingAPictureAttachesIt() async {
        let f = Field()
        UIPasteboard.general.setData(Self.png(), forPasteboardType: UTType.png.identifier)
        defer { UIPasteboard.general.items = [] }
        #expect(f.view.canPerformAction(#selector(UIResponderStandardEditActions.paste(_:)), withSender: nil))
        f.view.paste(nil)
        await f.waitFor(1)
        #expect(f.pictures.count == 1)
        #expect(UIImage(data: f.pictures.first ?? Data()) != nil)
    }
}
