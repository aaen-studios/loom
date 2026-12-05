import CoreMedia
import Foundation
import VideoToolbox

/// An agent's computer screen as H.264 (docs/computers.md, "Frames as the browser's";
/// LOO-805), decoded with VideoToolbox, as the desktop decodes it with OpenH264: each
/// access unit in order, from a key frame, which carries the stream's SPS and PPS.
final class ScreenVideo {
    private var session: VTDecompressionSession?
    private var format: CMVideoFormatDescription?
    private var sps: [UInt8] = []
    private var pps: [UInt8] = []

    deinit { reset() }

    /// Decodes `unit`, an access unit in Annex B, giving the picture it makes, or nil
    /// for one that makes none, or that can't be decoded before the next key frame.
    func decode(_ unit: Data) -> CGImage? {
        var slices: [[UInt8]] = []
        for nal in Self.nalUnits([UInt8](unit)) {
            guard let first = nal.first else { continue }
            switch first & 0x1F {
            case 7:
                if nal != sps { sps = nal; reset() }
            case 8:
                if nal != pps { pps = nal; reset() }
            case 1, 5:
                slices.append(nal)
            default:
                break
            }
        }
        guard !slices.isEmpty, let session = madeSession(), let format else { return nil }
        // As the format says: each NAL unit after its length, in 4 big-endian bytes.
        var avcc: [UInt8] = []
        for s in slices {
            let n = UInt32(s.count)
            avcc += [UInt8(n >> 24 & 0xFF), UInt8(n >> 16 & 0xFF), UInt8(n >> 8 & 0xFF), UInt8(n & 0xFF)]
            avcc += s
        }
        let out = Decoded()
        avcc.withUnsafeMutableBytes { raw in
            guard let base = raw.baseAddress else { return }
            var block: CMBlockBuffer?
            guard CMBlockBufferCreateWithMemoryBlock(
                allocator: kCFAllocatorDefault, memoryBlock: base, blockLength: raw.count,
                blockAllocator: kCFAllocatorNull, customBlockSource: nil, offsetToData: 0,
                dataLength: raw.count, flags: 0, blockBufferOut: &block) == noErr, let block else { return }
            var sample: CMSampleBuffer?
            var size = raw.count
            guard CMSampleBufferCreateReady(
                allocator: kCFAllocatorDefault, dataBuffer: block, formatDescription: format,
                sampleCount: 1, sampleTimingEntryCount: 0, sampleTimingArray: nil,
                sampleSizeEntryCount: 1, sampleSizeArray: &size, sampleBufferOut: &sample) == noErr,
                let sample else { return }
            // Without asynchronous decompression it's decoded before this returns, while
            // the bytes it reads are still here.
            let status = VTDecompressionSessionDecodeFrame(session, sampleBuffer: sample, flags: [], infoFlagsOut: nil) { status, _, buffer, _, _ in
                guard status == noErr, let buffer else { return }
                var image: CGImage?
                VTCreateCGImageFromCVPixelBuffer(buffer, options: nil, imageOut: &image)
                out.image = image
            }
            VTDecompressionSessionWaitForAsynchronousFrames(session)
            if status != noErr { out.failed = true }
        }
        if out.failed { reset() }
        return out.image
    }

    /// The session for the stream's SPS and PPS, made once both have come.
    private func madeSession() -> VTDecompressionSession? {
        if let session { return session }
        guard !sps.isEmpty, !pps.isEmpty else { return nil }
        var made: CMVideoFormatDescription?
        let status = sps.withUnsafeBufferPointer { s in
            pps.withUnsafeBufferPointer { p in
                guard let sp = s.baseAddress, let pp = p.baseAddress else { return OSStatus(-1) }
                return CMVideoFormatDescriptionCreateFromH264ParameterSets(
                    allocator: kCFAllocatorDefault, parameterSetCount: 2, parameterSetPointers: [sp, pp],
                    parameterSetSizes: [sps.count, pps.count], nalUnitHeaderLength: 4, formatDescriptionOut: &made)
            }
        }
        guard status == noErr, let made else { return nil }
        let attributes = [kCVPixelBufferPixelFormatTypeKey: kCVPixelFormatType_32BGRA] as CFDictionary
        var s: VTDecompressionSession?
        guard VTDecompressionSessionCreate(
            allocator: kCFAllocatorDefault, formatDescription: made, decoderSpecification: nil,
            imageBufferAttributes: attributes, outputCallback: nil, decompressionSessionOut: &s) == noErr,
            let s else { return nil }
        format = made
        session = s
        return s
    }

    /// Ends the session, for new parameter sets or a stream that failed.
    private func reset() {
        if let session { VTDecompressionSessionInvalidate(session) }
        session = nil
        format = nil
    }

    /// The NAL units in `bytes`, an Annex B stream, without their start codes.
    static func nalUnits(_ bytes: [UInt8]) -> [[UInt8]] {
        var starts: [(code: Int, at: Int)] = []
        var k = 0
        while k + 2 < bytes.count {
            if bytes[k] == 0 && bytes[k + 1] == 0 && bytes[k + 2] == 1 {
                let code = k > 0 && bytes[k - 1] == 0 ? k - 1 : k
                starts.append((code, k + 3))
                k += 3
            } else {
                k += 1
            }
        }
        var out: [[UInt8]] = []
        for (i, s) in starts.enumerated() {
            let end = i + 1 < starts.count ? starts[i + 1].code : bytes.count
            if s.at < end { out.append(Array(bytes[s.at..<end])) }
        }
        return out
    }
}

/// What the decoder's handler gave back.
private final class Decoded: @unchecked Sendable {
    var image: CGImage?
    var failed = false
}
