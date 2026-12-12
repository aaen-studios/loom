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

    /// Live mode's mic records as a voice chat, through the system's voice processing, and
    /// plays the agent's speech through its own engine, so the echo cancellation knows
    /// the speech and takes it out of what the mic hears (LOO-700); dictation's plays
    /// nothing. It needs the mic, `xcrun simctl privacy booted grant microphone
    /// no.aaenz.loom` on the simulator. The speech is silence, so nothing sounds.
    @MainActor
    @Test(.enabled(if: AVAudioApplication.shared.recordPermission == .granted))
    func liveSpeechPlaysThroughTheMic() async throws {
        let wav = FileManager.default.temporaryDirectory.appendingPathComponent("loom-mic-test.wav")
        do {
            let settings: [String: Any] = [AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: 24_000, AVNumberOfChannelsKey: 1,
                                           AVLinearPCMBitDepthKey: 16, AVLinearPCMIsFloatKey: false]
            let file = try AVAudioFile(forWriting: wav, settings: settings)
            let quiet = try #require(AVAudioPCMBuffer(pcmFormat: file.processingFormat, frameCapacity: 4_800))
            quiet.frameLength = 4_800
            try file.write(from: quiet)
        }
        defer { try? FileManager.default.removeItem(at: wav) }
        let dictation = Mic { _ in }
        #expect(!dictation.play(wav.path))
        let sent = Sent()
        let mic = Mic { frame in sent.add(frame["t"]) }
        try #require(mic.start(live: true))
        #expect(AVAudioSession.sharedInstance().mode == .voiceChat)
        #expect(mic.play(wav.path))
        // The engine can stop as its I/O settles, even after accepting the first clip.
        #expect(await eventually(within: 3) { sent.all.contains("voice.audio") })
        #expect(mic.play(wav.path, from: 0.1))
        mic.hush()
        mic.stop()
        #expect(!mic.play(wav.path))
    }
}
