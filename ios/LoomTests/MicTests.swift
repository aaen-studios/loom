import AVFoundation
import Foundation
import Testing
@testable import Loom

/// The mic's tap and timer, run where the system runs them: on the audio engine's
/// realtime thread and the mic's queue, off the main actor. A block of the main actor's
/// traps there under Swift 6, as dictation and live mode did on an iPhone in 0.5.9; the
/// simulator has no mic, so only this runs them there.
@Suite struct MicTests {
    /// The frames the mic sent the core.
    final class Sent: @unchecked Sendable {
        private let lock = NSLock()
        private var frames: [JSON] = []
        func add(_ f: JSON) { lock.lock(); frames.append(f); lock.unlock() }
        var all: [JSON] { lock.lock(); defer { lock.unlock() }; return frames }
    }

    /// Ten frames of a mono float buffer at 16 kHz, rising from silence.
    static func buffer() -> AVAudioPCMBuffer {
        let format = AVAudioFormat(standardFormatWithSampleRate: 16_000, channels: 1)!
        let b = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: 10)!
        b.frameLength = 10
        for i in 0..<10 { b.floatChannelData![0][i] = Float(i) / 10 }
        return b
    }

    @Test func tapAndTimerRunOffTheMainActor() async {
        let sent = Sent()
        let mic = Mic { sent.add($0) }
        let tap = mic.tap()
        let tick = mic.tick()
        let buffer = Self.buffer()
        let when = AVAudioTime(hostTime: 0)
        nonisolated(unsafe) let heard = (tap, buffer, when)
        await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
            DispatchQueue(label: "test.realtime").async {
                heard.0(heard.1, heard.2)
                DispatchQueue(label: "test.mic").async {
                    tick()
                    done.resume()
                }
            }
        }
        let frames = sent.all
        #expect(frames.count == 1)
        #expect(frames.first?["t"] == "voice.audio")
        let pcm = Data(base64Encoded: frames.first?["pcm"].text ?? "") ?? Data()
        #expect(pcm.count == 20)
    }

    /// A tick with nothing heard sends nothing.
    @Test func quietTickSendsNothing() async {
        let sent = Sent()
        let mic = Mic { sent.add($0) }
        let tick = mic.tick()
        await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
            DispatchQueue.global().async {
                tick()
                done.resume()
            }
        }
        #expect(sent.all.isEmpty)
    }
}
