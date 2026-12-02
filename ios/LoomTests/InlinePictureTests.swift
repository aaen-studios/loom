import Foundation
import Testing
import UIKit
@testable import Loom

/// A picture's tiny copy beside a file's name fills its square, its middle kept, so a
/// tall or a wide picture is never stretched or taller than its line (LOO-585).
@MainActor
@Suite struct InlinePictureTests {
    @Test func aTallPictureCoversTheBoxDownItsMiddle() {
        let box = CGRect(x: 2, y: 3, width: 16, height: 16)
        let r = Pictures.filling(CGSize(width: 1320, height: 2868), in: box)
        #expect(abs(r.width - 16) < 0.001)
        #expect(abs(r.height - 16 * 2868 / 1320) < 0.001)
        #expect(abs(r.midX - box.midX) < 0.001 && abs(r.midY - box.midY) < 0.001)
    }

    @Test func aWidePictureCoversTheBoxAcrossItsMiddle() {
        let box = CGRect(x: 0, y: 0, width: 14, height: 14)
        let r = Pictures.filling(CGSize(width: 3000, height: 400), in: box)
        #expect(abs(r.height - 14) < 0.001)
        #expect(abs(r.width - 14 * 3000 / 400) < 0.001)
        #expect(abs(r.midX - 7) < 0.001 && abs(r.midY - 7) < 0.001)
    }

    @Test func aSquarePictureIsTheBox() {
        let box = CGRect(x: 4, y: 4, width: 14, height: 14)
        #expect(Pictures.filling(CGSize(width: 512, height: 512), in: box) == box)
        // One with no size still has somewhere to go.
        #expect(Pictures.filling(.zero, in: box) == box)
    }

    /// A tall picture's tiny copy in a message is 14 points square, its middle band at
    /// its middle, with none of its top or bottom bands.
    @Test func aTallPicturesTinyCopyIsItsMiddleSquare() throws {
        let tall = UIGraphicsImageRenderer(size: CGSize(width: 30, height: 90)).image { c in
            UIColor.red.setFill()
            c.fill(CGRect(x: 0, y: 0, width: 30, height: 30))
            UIColor.green.setFill()
            c.fill(CGRect(x: 0, y: 30, width: 30, height: 30))
            UIColor.blue.setFill()
            c.fill(CGRect(x: 0, y: 60, width: 30, height: 30))
        }
        let path = FileManager.default.temporaryDirectory
            .appendingPathComponent("loo585-\(UUID().uuidString).png").path
        try #require(tall.pngData()).write(to: URL(fileURLWithPath: path))
        defer { try? FileManager.default.removeItem(atPath: path) }
        let icon = try #require(MarkdownView.siteIcon(path))
        #expect(icon.size == CGSize(width: 14, height: 14))
        let cg = try #require(icon.cgImage)
        let px = try #require(pixel(cg, x: cg.width / 2, y: 1))
        // Green at its top edge's middle, not the red band above.
        #expect(px.g > 200 && px.r < 60 && px.b < 60, "\(px)")
    }

    private func pixel(_ image: CGImage, x: Int, y: Int) -> (r: UInt8, g: UInt8, b: UInt8)? {
        var data = [UInt8](repeating: 0, count: 4)
        guard let ctx = CGContext(data: &data, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
                                  space: CGColorSpaceCreateDeviceRGB(),
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
        ctx.draw(image, in: CGRect(x: -x, y: -(image.height - 1 - y), width: image.width, height: image.height))
        return (data[0], data[1], data[2])
    }
}
