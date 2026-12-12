import AVFoundation
import Foundation

/// The mic, for loom's dictation and live mode (docs/voice.md, "Voice", "Live mode"): what it
/// hears goes to the core as 16-bit little-endian PCM at the mic's own rate and channels,
/// in base64, about every 100 ms (`voice.audio`), straight from the mic's thread, and the
/// core does the rest.
///
/// In live mode it records as a voice chat does, through the system's voice processing,
/// whose echo cancellation takes what plays through it out of what the mic hears, on the
/// speaker and on earbuds; and the agent's speech plays through it (`play`), so the mic
/// doesn't hear the agent as the person (LOO-700).
final class Mic: @unchecked Sendable {
    /// Whether the audio session plays and records, for a mic recording or live mode
    /// muted, so loom's own sounds and speech leave it as it is.
    @MainActor static var on = false

    /// The speech the core writes: 16-bit mono at 24 kHz (std.wave), as the engine plays it.
    static let speech = AVAudioFormat(standardFormatWithSampleRate: 24_000, channels: 1)!

    private let engine = AVAudioEngine()
    /// Live mode's speech, played in the mic's own engine.
    private let voice = AVAudioPlayerNode()
    private var voiceFormat: AVAudioFormat?
    private var live = false
    private let lock = NSLock()
    private var held = Data()
    private var rate = 0
    private var channels = 1
    private let queue = DispatchQueue(label: "loom.mic")
    private var timer: DispatchSourceTimer?
    private let send: @Sendable (JSON) -> Void

    init(send: @escaping @Sendable (JSON) -> Void) {
        self.send = send
    }

    /// Starts recording, for live mode with `live`. Gives whether it did: there may be no
    /// mic to hear.
    @MainActor
    func start(live: Bool = false) -> Bool {
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setCategory(.playAndRecord, mode: live ? .voiceChat : .default, options: [.defaultToSpeaker, .allowBluetoothHFP])
            try session.setActive(true)
        } catch {
            return false
        }
        let input = engine.inputNode
        if live {
            // Where the device has no voice processing, as some simulators haven't, it
            // records as dictation does, and the core tells the agent's echo apart.
            if (try? input.setVoiceProcessingEnabled(true)) != nil {
                // Loom's own sounds, and other apps', aren't ducked by it.
                input.voiceProcessingOtherAudioDuckingConfiguration = AVAudioVoiceProcessingOtherAudioDuckingConfiguration(enableAdvancedDucking: false, duckingLevel: .min)
            }
            engine.attach(voice)
            engine.connect(voice, to: engine.mainMixerNode, format: Self.speech)
            voiceFormat = Self.speech
            self.live = true
        }
        let format = input.outputFormat(forBus: 0)
        guard format.sampleRate > 0, format.channelCount > 0 else { return false }
        if input.isVoiceProcessingEnabled {
            // Voice processing needs matching I/O formats. The mixer's automatic
            // output can be 44.1 kHz on a 48 kHz mic, stopping the engine at startup.
            engine.connect(engine.mainMixerNode, to: engine.outputNode, format: format)
        }
        rate = Int(format.sampleRate.rounded())
        channels = Int(format.channelCount)
        input.installTap(onBus: 0, bufferSize: 2048, format: format, block: tap())
        engine.prepare()
        do {
            try engine.start()
        } catch {
            input.removeTap(onBus: 0)
            return false
        }
        Mic.on = true
        let t = DispatchSource.makeTimerSource(queue: queue)
        t.schedule(deadline: .now() + .milliseconds(100), repeating: .milliseconds(100))
        t.setEventHandler(handler: tick())
        t.resume()
        timer = t
        return true
    }

    // A block made in `start()` would be the main actor's, and Swift 6 traps when the
    // audio engine's realtime thread or the timer's queue runs it: these are made here,
    // outside the main actor, for those threads.

    /// What the mic's tap runs, on the audio engine's realtime thread, for each buffer.
    nonisolated func tap() -> AVAudioNodeTapBlock {
        { @Sendable [weak self] buffer, _ in self?.heard(buffer) }
    }

    /// What the timer runs, on the mic's queue, every 100 ms.
    nonisolated func tick() -> @Sendable () -> Void {
        { @Sendable [weak self] in self?.flush() }
    }

    /// Stops recording, once what it heard last has gone to the core. With `keep`, the
    /// audio session stays as it is, to play and record, as live mode muted plays on.
    @MainActor
    func stop(keep: Bool = false) {
        timer?.cancel()
        timer = nil
        voice.stop()
        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        queue.sync(execute: tick())
        if !keep { Mic.release() }
    }

    /// Plays live mode's speech, a WAV the core wrote, through the mic's engine, so its
    /// echo is taken out of what the mic hears, in place of what played; `from` seconds
    /// into it, for one that started playing elsewhere. Gives whether it could: only
    /// while live mode records.
    @MainActor
    func play(_ path: String, from: Double = 0) -> Bool {
        guard live, engine.isRunning, let file = try? AVAudioFile(forReading: URL(fileURLWithPath: path)) else { return false }
        voice.stop()
        if file.processingFormat != voiceFormat {
            engine.connect(voice, to: engine.mainMixerNode, format: file.processingFormat)
            voiceFormat = file.processingFormat
        }
        let start = AVAudioFramePosition(max(from, 0) * file.processingFormat.sampleRate)
        guard start < file.length else { return true }
        voice.scheduleSegment(file, startingFrame: start, frameCount: AVAudioFrameCount(file.length - start), at: nil)
        voice.play()
        return true
    }

    /// Stops live mode's speech playing through the mic's engine.
    @MainActor
    func hush() {
        voice.stop()
    }

    /// Lets the audio session go.
    @MainActor
    static func release() {
        guard on else { return }
        on = false
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    private func heard(_ b: AVAudioPCMBuffer) {
        let pcm = Mic.pcm(b)
        guard !pcm.isEmpty else { return }
        lock.lock()
        held.append(pcm)
        lock.unlock()
    }

    private func flush() {
        lock.lock()
        let pcm = held
        held = Data()
        lock.unlock()
        guard !pcm.isEmpty else { return }
        send(["t": "voice.audio", "pcm": JSON(pcm.base64EncodedString()), "rate": JSON(rate), "channels": JSON(channels)])
    }

    /// A buffer as 16-bit little-endian PCM, its channels interleaved.
    static func pcm(_ b: AVAudioPCMBuffer) -> Data {
        let frames = Int(b.frameLength)
        let ch = Int(b.format.channelCount)
        guard frames > 0, ch > 0 else { return Data() }
        let interleaved = b.format.isInterleaved
        var out = [Int16](repeating: 0, count: frames * ch)
        if let f = b.floatChannelData {
            for i in 0..<frames {
                for c in 0..<ch {
                    let v = interleaved ? f[0][i * ch + c] : f[c][i]
                    out[i * ch + c] = Int16(max(-1, min(1, v)) * 32767).littleEndian
                }
            }
        } else if let s = b.int16ChannelData {
            for i in 0..<frames {
                for c in 0..<ch {
                    out[i * ch + c] = (interleaved ? s[0][i * ch + c] : s[c][i]).littleEndian
                }
            }
        } else {
            return Data()
        }
        return out.withUnsafeBufferPointer { Data(buffer: $0) }
    }
}

/// Speech the core wrote (`core.speak`): a reply read aloud or a voice's preview, each in
/// place of what was playing; and in live mode while the mic is muted, each piece of the
/// reply as `core.live` says to play it, which otherwise plays through the mic's engine.
enum Speaker {
    @MainActor private static var playing: AVAudioPlayer?

    /// Plays `path`, `from` seconds into it.
    @MainActor
    static func play(_ path: String, from: Double = 0) {
        stop()
        guard let player = try? AVAudioPlayer(contentsOf: URL(fileURLWithPath: path)) else { return }
        if !Mic.on {
            try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .spokenAudio)
            try? AVAudioSession.sharedInstance().setActive(true)
        }
        if from > 0 {
            guard from < player.duration else { return }
            player.currentTime = from
        }
        player.play()
        playing = player
    }

    @MainActor
    static func stop() {
        playing?.stop()
        playing = nil
    }
}
