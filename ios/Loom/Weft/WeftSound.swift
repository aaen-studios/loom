import AVFoundation
import SwiftUI
import UIKit

// A view's sounds (docs/weft-spec.md, "Sound"): what the instance resolved, read once with
// the view, and played here as the desktop plays them (desktop/src/weft/audio.rs): an
// `AVAudioEngine` whose source node asks `WeftMixer` for each buffer, sequencers scheduled
// to the sample with their swing, and the step heard now lit by `current`. A view sounds
// only after a press in it, while it's on screen, the app is in front and Views can play
// sound is on, in the ambient session, which the ring switch silences.

/// Where a sound comes from, and how loud it is.
struct WSound: Equatable, Sendable {
    enum Src: Equatable, Sendable {
        case drum(String)
        case file(String)
        case synth(WSynth)
    }

    var src: Src
    var volume: Double

    /// A view's `sounds`, by name.
    static func all(_ v: JSON) -> [String: WSound] {
        guard case .object(let o) = v else { return [:] }
        var out: [String: WSound] = [:]
        for (name, s) in o.prefix(32) {
            let src: Src
            if let d = s["src"].string {
                guard d.hasPrefix("drum:") else { continue }
                src = .drum(String(d.dropFirst(5)))
            } else if let f = s["file"].string {
                src = .file(f)
            } else if case .object = s["synth"] {
                src = .synth(WSynth(s["synth"]))
            } else {
                continue
            }
            out[name] = WSound(src: src, volume: s["volume"].double ?? 1)
        }
        return out
    }
}

/// A voice the app makes: its wave and pitch, its envelope in seconds, a glide and a filter.
struct WSynth: Equatable, Sendable {
    var wave: String
    var freq: Double
    var attack: Double
    var decay: Double
    var sustain: Double
    var hold: Double
    var release: Double
    var to: Double?
    var glide: Double?
    var filter: (kind: String, freq: Double, q: Double)?
    var volume: Double

    init(_ v: JSON) {
        wave = v["wave"].string ?? "sine"
        freq = v["freq"].double ?? 440
        attack = v["attack"].double ?? 0.005
        decay = v["decay"].double ?? 0.25
        sustain = v["sustain"].double ?? 0
        hold = v["hold"].double ?? 0
        release = v["release"].double ?? 0.08
        to = v["to"].double
        glide = v["glide"].double
        if case .object = v["filter"] {
            filter = (v["filter"]["type"].string ?? "lowpass", v["filter"]["freq"].double ?? 2000, v["filter"]["q"].double ?? 0.7)
        }
        volume = v["volume"].double ?? 1
    }

    var held: Double { attack + decay + hold }

    static func == (a: WSynth, b: WSynth) -> Bool {
        a.wave == b.wave && a.freq == b.freq && a.attack == b.attack && a.decay == b.decay && a.sustain == b.sustain && a.hold == b.hold
            && a.release == b.release && a.to == b.to && a.glide == b.glide && a.volume == b.volume
            && a.filter?.kind == b.filter?.kind && a.filter?.freq == b.filter?.freq && a.filter?.q == b.filter?.q
    }
}

struct WSeqTrack: Equatable, Sendable {
    var sound: String
    /// Each step's strength, 0 to 1.
    var steps: [Double]
    var volume: Double
    /// Semitones up or down.
    var pitch: Double
}

/// A sequencer: tracks of steps played in time, `steps` to a bar of four beats.
struct WSeq: Equatable, Sendable {
    var name: String
    var bpm: Double
    var steps: Int
    /// 0 to 0.5: every second step late by that much of a step.
    var swing: Double
    var playing: Bool
    var volume: Double
    var looped: Bool
    var tracks: [WSeqTrack]

    /// How many seconds a step lasts.
    var stepSecs: Double { 240 / max(bpm, 1) / Double(max(steps, 1)) }

    /// A view's `seqs`, by name.
    static func all(_ v: JSON) -> [WSeq] {
        guard case .object(let o) = v else { return [] }
        return o.keys.sorted().prefix(4).map { name in
            let s = o[name] ?? .null
            let tracks = s["tracks"].array.prefix(8).map { t in
                WSeqTrack(sound: t["sound"].text, steps: t["steps"].array.prefix(64).map { min(max($0.double ?? 0, 0), 1) },
                          volume: t["volume"].double ?? 1, pitch: t["pitch"].double ?? 0)
            }
            return WSeq(name: name, bpm: min(max(s["bpm"].double ?? 120, 20), 300), steps: min(max(s["steps"].int ?? 16, 1), 64),
                        swing: min(max(s["swing"].double ?? 0, 0), 0.5), playing: s["playing"].bool == true,
                        volume: s["volume"].double ?? 1, looped: s["loop"].bool != false, tracks: Array(tracks))
        }
    }
}

/// A node's `step`: the sequencer and the step it lights.
struct WStep: Equatable, Sendable {
    var seq: String
    var at: Int

    init?(_ v: JSON) {
        let a = v.array
        guard a.count == 2, let s = a[0].string, let i = a[1].int else { return nil }
        seq = s
        at = i
    }
}

/// A pressable node's own effects: the sound and the haptic a press plays, here, at once.
struct WPressFx: Equatable, Sendable {
    var sound: String?
    var haptic: String?

    init?(_ v: JSON) {
        guard case .object = v else { return nil }
        sound = v["sound"].string
        haptic = v["haptic"].string
    }
}

// MARK: The mixer

/// A sound's samples, as floats, `channels` interleaved.
final class WSample: @unchecked Sendable {
    let rate: Double
    let channels: Int
    let data: [Float]

    init(rate: Double, channels: Int, data: [Float]) {
        self.rate = rate
        self.channels = max(channels, 1)
        self.data = data
    }

    var frames: Int { data.count / channels }

    /// A file's samples, up to `most` seconds; none for one AVFoundation can't read.
    static func read(_ url: URL, most: Double = 60) -> WSample? {
        guard let file = try? AVAudioFile(forReading: url) else { return nil }
        let fmt = file.processingFormat
        let want = AVAudioFrameCount(min(Double(file.length), most * fmt.sampleRate))
        guard want > 0, let buf = AVAudioPCMBuffer(pcmFormat: fmt, frameCapacity: want), (try? file.read(into: buf, frameCount: want)) != nil,
              let ch = buf.floatChannelData else { return nil }
        let n = Int(buf.frameLength), c = Int(fmt.channelCount)
        var data = [Float](repeating: 0, count: n * c)
        for f in 0 ..< n { for k in 0 ..< c { data[f * c + k] = ch[k][f] } }
        return WSample(rate: fmt.sampleRate, channels: c, data: data)
    }
}

/// RBJ's biquad.
struct WBiquad {
    var b0: Float = 1, b1: Float = 0, b2: Float = 0, a1: Float = 0, a2: Float = 0
    var x1: Float = 0, x2: Float = 0, y1: Float = 0, y2: Float = 0

    init(_ kind: String, freq: Double, q: Double, rate: Double) {
        let w = 2 * Double.pi * min(max(freq, 10), rate * 0.45) / rate
        let (s, c) = (sin(w), cos(w))
        let alpha = s / (2 * max(q, 0.05))
        let a0 = 1 + alpha
        var (nb0, nb1, nb2): (Double, Double, Double)
        switch kind {
        case "highpass": (nb0, nb1, nb2) = ((1 + c) / 2, -(1 + c), (1 + c) / 2)
        case "bandpass": (nb0, nb1, nb2) = (alpha, 0, -alpha)
        default: (nb0, nb1, nb2) = ((1 - c) / 2, 1 - c, (1 - c) / 2)
        }
        b0 = Float(nb0 / a0); b1 = Float(nb1 / a0); b2 = Float(nb2 / a0)
        a1 = Float(-2 * c / a0); a2 = Float((1 - alpha) / a0)
    }

    mutating func run(_ x: Float) -> Float {
        let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2
        x2 = x1; x1 = x; y2 = y1; y1 = y
        return y
    }
}

/// One sound playing.
struct WVoice {
    enum Source {
        case sample(WSample)
        case synth(WSynth)
    }

    var sound: String
    var src: Source
    /// The frame it starts at, on the mixer's clock.
    var start: Int64
    var gain: Float
    /// How far through its source it is, in the source's frames, for a sample.
    var pos: Double = 0
    var step: Double
    var t: Double = 0
    var phase: Double = 0
    var noise: UInt32 = 0x9e37_79b9
    var filter: WBiquad?
    var fade: Float?
    var done = false

    init(_ sound: String, _ src: Source, start: Int64, gain: Double, pitch: Double, rate: Double) {
        self.sound = sound
        self.src = src
        self.start = start
        self.gain = Float(gain)
        let up = pow(2, pitch / 12)
        switch src {
        case .sample(let s): step = s.rate / rate * up
        case .synth(let y):
            step = up
            if let f = y.filter { filter = WBiquad(f.kind, freq: f.freq, q: f.q, rate: rate) }
        }
    }

    /// Its next frame, left and right, or none once it's done.
    mutating func frame(_ rate: Double) -> (Float, Float)? {
        var out: (Float, Float)
        switch src {
        case .sample(let s):
            let i = Int(pos)
            if i >= s.frames { return nil }
            let k = Float(pos - Double(i))
            let j = min(i + 1, s.frames - 1)
            let l = s.data[i * s.channels] + (s.data[j * s.channels] - s.data[i * s.channels]) * k
            let r = s.channels > 1 ? s.data[i * s.channels + 1] + (s.data[j * s.channels + 1] - s.data[i * s.channels + 1]) * k : l
            pos += step
            out = (l, r)
        case .synth(let y):
            let end = y.held + y.release
            if t >= end { return nil }
            var env: Double
            if t < y.attack { env = t / max(y.attack, 1e-6) }
            else if t < y.attack + y.decay { env = 1 - (1 - y.sustain) * (t - y.attack) / max(y.decay, 1e-6) }
            else if t < y.held { env = y.sustain }
            else { env = y.sustain * (1 - (t - y.held) / max(y.release, 1e-6)) }
            if y.release > 0, t >= y.held, y.sustain == 0 { env = 0 }
            var f = y.freq * step
            if let to = y.to {
                let g = y.glide ?? y.held
                f *= pow(to / max(y.freq, 1e-6), min(t / max(g, 1e-6), 1))
            }
            let p = phase
            var v: Double
            switch y.wave {
            case "square": v = p < 0.5 ? 1 : -1
            case "saw": v = 2 * p - 1
            case "triangle": v = 1 - 4 * abs(p - 0.5)
            case "noise":
                noise ^= noise << 13; noise ^= noise >> 17; noise ^= noise << 5
                v = Double(noise) / Double(UInt32.max) * 2 - 1
            default: v = sin(2 * .pi * p)
            }
            phase = (p + f / rate).truncatingRemainder(dividingBy: 1)
            t += 1 / rate
            var x = Float(v * env * y.volume)
            if filter != nil { x = filter!.run(x) }
            out = (x, x)
        }
        var g = gain
        if let f = fade {
            let next = f - Float(1 / (0.01 * rate))
            if next <= 0 { return nil }
            fade = next
            g *= next
        }
        return (out.0 * g, out.1 * g)
    }
}

/// A sequencer playing: the step it plays next, where on the grid that is, and the last
/// steps it started, for the playhead.
struct WSeqRun {
    var seq: WSeq
    /// Whether it plays: from when the view starts it until the view stops it, or one
    /// that doesn't loop reaches its end.
    var playing: Bool
    /// Whether the view said it plays, as it last said: only that turning true starts the
    /// bar, so one that doesn't loop plays once each time it's started.
    var asked: Bool
    var fresh: Bool
    var next = 0
    var grid: Double = 0
    var heads: [(Int64, Int)] = []

    init(_ seq: WSeq) {
        self.seq = seq
        playing = seq.playing
        asked = seq.playing
        fresh = seq.playing
    }

    /// The sequencer as its view says it now: from the next step on, and a bar from its
    /// start where it starts playing.
    mutating func take(_ s: WSeq) {
        if s.playing && !asked {
            playing = true
            fresh = true
            heads = []
        }
        if !s.playing {
            playing = false
            heads = []
        }
        asked = s.playing
        if next >= s.steps { next = 0 }
        seq = s
    }
}

/// What one view sounds.
struct WDeck {
    var sounds: [String: (WSound, WVoice.Source?)] = [:]
    var runs: [WSeqRun] = []
    var voices: [WVoice] = []
    var open = false
    /// On screen in the foreground: its sequencers keep time, and light their playhead
    /// silently until it may sound.
    var shown = false
    var gain: Float = 0
    /// How loud it was just now, four ways, for the bars of the header's chip.
    var meter: [Float] = [0, 0, 0, 0]
}

/// Every view's sounds, mixed. It plays nothing by itself: the engine asks it for each
/// buffer, and a test for as many frames as it wants.
final class WeftMixer: @unchecked Sendable {
    static let voices = 32
    static let falls: [Double] = [0.07, 0.12, 0.18, 0.26]
    let rate: Double
    private(set) var frame: Int64 = 0
    var decks: [String: WDeck] = [:]
    var master: Float = 1
    let lock = NSLock()

    init(rate: Double) { self.rate = rate }

    /// The view `key`'s sounds and sequencers, as its tree says them now. A file's sound
    /// keeps its samples while it plays the same file, and one not decoded yet sounds
    /// once it is (`fileCame`).
    func set(_ key: String, sounds: [String: WSound], seqs: [WSeq], drum: (String) -> WSample?) {
        var d = decks[key] ?? WDeck()
        var kept: [String: (WSound, WVoice.Source?)] = [:]
        for (name, s) in sounds {
            if let had = d.sounds[name], had.0 == s, had.1 != nil { kept[name] = had; continue }
            switch s.src {
            case .drum(let n): kept[name] = (s, drum(n).map { .sample($0) })
            case .file: kept[name] = (s, d.sounds[name].flatMap { $0.0.src == s.src ? $0.1 : nil })
            case .synth(let y): kept[name] = (s, .synth(y))
            }
        }
        d.sounds = kept
        d.runs.removeAll { r in !seqs.contains { $0.name == r.seq.name } }
        for s in seqs {
            if let i = d.runs.firstIndex(where: { $0.seq.name == s.name }) { d.runs[i].take(s) } else { d.runs.append(WSeqRun(s)) }
        }
        decks[key] = d
    }

    /// The files the view's sounds want and don't have, by SHA-256.
    func missing(_ key: String) -> [String] {
        guard let d = decks[key] else { return [] }
        return d.sounds.values.compactMap { e -> String? in
            if e.1 == nil, case .file(let sha) = e.0.src { return sha }
            return nil
        }
    }

    /// A file's samples, decoded, for each sound of any view that plays it.
    func fileCame(_ sha: String, _ sample: WSample) {
        for key in decks.keys {
            guard var d = decks[key] else { continue }
            for (name, (s, src)) in d.sounds where src == nil && s.src == .file(sha) { d.sounds[name] = (s, .sample(sample)) }
            decks[key] = d
        }
    }

    func open(_ key: String, _ open: Bool) { decks[key]?.open = open }

    func shown(_ key: String, _ shown: Bool) { decks[key]?.shown = shown }

    /// Plays the view's sound `name` once, `at` frames from now, if it may sound.
    func play(_ key: String, _ name: String, volume: Double = 1, pitch: Double = 0, at: Int64 = 0) {
        guard var d = decks[key], d.open, let (s, src) = d.sounds[name], let src else { return }
        add(&d, WVoice(name, src, start: frame + at, gain: s.volume * volume, pitch: pitch, rate: rate))
        decks[key] = d
    }

    /// Stops the view's sound `name`, or all of them for "".
    func stop(_ key: String, _ name: String) {
        guard var d = decks[key] else { return }
        for i in d.voices.indices where name.isEmpty || d.voices[i].sound == name { d.voices[i].fade = d.voices[i].fade ?? 1 }
        decks[key] = d
    }

    private func add(_ d: inout WDeck, _ v: WVoice) {
        if d.voices.count >= Self.voices { d.voices.removeFirst() }
        d.voices.append(v)
    }

    /// The step each of the view's sequencers plays at `heard`, the frame heard now.
    func heads(_ key: String, heard: Double) -> [String: Int] {
        var out: [String: Int] = [:]
        for r in decks[key]?.runs ?? [] where r.playing {
            if let h = r.heads.last(where: { Double($0.0) <= heard }) { out[r.seq.name] = h.1 }
        }
        return out
    }

    func going(_ key: String) -> Bool {
        guard let d = decks[key] else { return false }
        return d.runs.contains { $0.playing } || !d.voices.isEmpty
    }

    /// Whether anything may be heard or seen: a sequencer of a view on screen or that may
    /// sound plays, or a voice rings out. The engine pauses once nothing has a while.
    var busy: Bool { decks.values.contains { d in ((d.open || d.shown) && d.runs.contains { $0.playing }) || !d.voices.isEmpty } }

    func forget(_ key: String) { decks[key] = nil }

    /// Plays the next `n` frames into `left` and `right`.
    func render(_ n: Int, _ left: UnsafeMutablePointer<Float>, _ right: UnsafeMutablePointer<Float>) {
        for i in 0 ..< n { left[i] = 0; right[i] = 0 }
        let f0 = frame
        for key in decks.keys {
            guard var d = decks[key] else { continue }
            var hits: [(String, Int64, Double, Double)] = []
            for k in d.runs.indices where d.runs[k].playing {
                if d.runs[k].fresh {
                    d.runs[k].fresh = false
                    d.runs[k].next = 0
                    d.runs[k].grid = Double(f0)
                }
                let step = d.runs[k].seq.stepSecs * rate
                while true {
                    let r = d.runs[k]
                    // Its place on the grid, and every second step late by its swing.
                    let late = r.next % 2 == 1 ? r.seq.swing * step : 0
                    let at = max(r.grid + late, Double(f0))
                    if at >= Double(f0 + Int64(n)) { break }
                    let fr = Int64(at.rounded(.down))
                    for t in r.seq.tracks {
                        let hit = r.next < t.steps.count ? t.steps[r.next] : 0
                        if hit > 0 { hits.append((t.sound, fr, hit * t.volume * r.seq.volume, t.pitch)) }
                    }
                    d.runs[k].heads.append((fr, r.next))
                    if d.runs[k].heads.count > 32 { d.runs[k].heads.removeFirst() }
                    d.runs[k].grid += step
                    d.runs[k].next += 1
                    if d.runs[k].next >= r.seq.steps {
                        d.runs[k].next = 0
                        if !r.seq.looped {
                            d.runs[k].playing = false
                            break
                        }
                    }
                }
            }
            if d.open {
                for (name, fr, g, pitch) in hits {
                    if let (s, src) = d.sounds[name], let src { add(&d, WVoice(name, src, start: fr, gain: s.volume * g, pitch: pitch, rate: rate)) }
                }
            }
            let target: Float = d.open ? master : 0
            var peak: Float = 0
            if d.voices.isEmpty {
                d.gain = target
            } else {
                let ease = Float(1 / (0.01 * rate))
                var gains = [Float](repeating: 0, count: n)
                for i in 0 ..< n {
                    d.gain += min(max(target - d.gain, -ease), ease)
                    gains[i] = d.gain
                }
                for v in d.voices.indices {
                    let from = Int(min(max(d.voices[v].start - f0, 0), Int64(n)))
                    for i in from ..< n {
                        guard let (l, r) = d.voices[v].frame(rate) else { d.voices[v].done = true; break }
                        left[i] += l * gains[i]
                        right[i] += r * gains[i]
                        if d.open { peak = max(peak, abs(l), abs(r)) }
                    }
                }
                d.voices.removeAll { $0.done }
            }
            for m in 0 ..< 4 { d.meter[m] = max(d.meter[m] * Float(exp(-Double(n) / (Self.falls[m] * rate))), min(peak, 1)) }
            decks[key] = d
        }
        for i in 0 ..< n {
            left[i] = min(max(left[i], -1), 1)
            right[i] = min(max(right[i], -1), 1)
        }
        frame += Int64(n)
    }
}

// MARK: The engine

/// The engine's clock: the frame its last buffer started at, and the host time that
/// buffer plays at.
final class WClock: @unchecked Sendable {
    private let lock = NSLock()
    private var at: (frame: Int64, host: UInt64)?

    func set(_ frame: Int64, _ host: UInt64) { lock.withLock { at = (frame, host) } }
    /// The engine paused: no step is heard.
    func clear() { lock.withLock { at = nil } }
    var now: (frame: Int64, host: UInt64)? { lock.withLock { at } }
}

/// The app's side: the engine, its clock, and whether each view may sound.
@MainActor
@Observable
final class WeftAudio {
    static let shared = WeftAudio()

    @ObservationIgnored let mixer = WeftMixer(rate: 48000)
    @ObservationIgnored private var engine: AVAudioEngine?
    @ObservationIgnored private var drums: [String: WSample] = [:]
    @ObservationIgnored private var sums: [String: Int] = [:]
    /// Files being decoded, or that couldn't be, by SHA-256.
    @ObservationIgnored private var tried: Set<String> = []
    /// Views no longer on screen, since when: they're let go after a minute.
    @ObservationIgnored private var away: [String: Date] = [:]
    /// Whether it's looking each second whether anything plays, to pause the engine.
    @ObservationIgnored private var watching = false
    @ObservationIgnored private let clock = WClock()
    @ObservationIgnored private var pressed: Set<String> = []
    @ObservationIgnored private var seen: Set<String> = []
    /// The views muted here, by key, which the header's chip and a view's menu set.
    private(set) var muted: Set<String> = []
    @ObservationIgnored private var background = false
    @ObservationIgnored private var off = false
    @ObservationIgnored private var volume = 0.8
    /// Bumped as what plays changes, so the chat's header asks again.
    private(set) var changes = 0

    private init() {
        let p = SoundPrefs.load()
        off = !p.views
        volume = p.volume
        let c = NotificationCenter.default
        c.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { WeftAudio.shared.inBackground(true) }
        }
        c.addObserver(forName: UIApplication.willEnterForegroundNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { WeftAudio.shared.inBackground(false) }
        }
    }

    static func key(_ message: String, _ view: String) -> String { "\(message)\u{1f}\(view)" }

    private func drum(_ name: String) -> WSample? {
        if let d = drums[name] { return d }
        guard let url = Bundle.main.url(forResource: name, withExtension: "wav"), let s = WSample.read(url) else { return nil }
        drums[name] = s
        return s
    }

    /// A view as it's drawn, or its files came: its sounds and sequencers taken when they
    /// changed, and the files they want that the app has decoded.
    func sync(_ key: String, _ view: WeftView, files: [String: String]) {
        if view.stopped != nil {
            forget(key)
            return
        }
        if view.sounds.isEmpty && view.seqs.isEmpty && sums[key] == nil { return }
        var h = Hasher()
        h.combine(view.sounds.count)
        for (k, s) in view.sounds.sorted(by: { $0.key < $1.key }) { h.combine(k); h.combine("\(s)") }
        for s in view.seqs { h.combine("\(s)") }
        let sum = h.finalize()
        if sums[key] != sum {
            sums[key] = sum
            let drums = Set(view.sounds.values.compactMap { if case .drum(let d) = $0.src { d } else { nil } }).reduce(into: [String: WSample]()) { $0[$1] = drum($1) }
            mixer.lock.withLock { mixer.set(key, sounds: view.sounds, seqs: view.seqs, drum: { drums[$0] }) }
            regate()
            changes += 1
        }
        for sha in mixer.lock.withLock({ mixer.missing(key) }) {
            if let path = files[sha] { decode(sha, path) }
        }
    }

    /// Decodes a file off the main thread, for every view that wants it: one at a time,
    /// and one that can't be decoded isn't tried again.
    private func decode(_ sha: String, _ path: String) {
        guard tried.insert(sha).inserted else { return }
        let mixer = self.mixer
        Task.detached(priority: .userInitiated) {
            guard let s = WSample.read(URL(fileURLWithPath: path)) else { return }
            mixer.lock.withLock { mixer.fileCame(sha, s) }
            // Decoded, it may be wanted again: a view drawn later, or drawn again.
            await MainActor.run { _ = WeftAudio.shared.tried.remove(sha) }
        }
    }

    /// Lets a view go: its voices stop, and it's taken whole when it's next drawn.
    private func forget(_ key: String) {
        let had = mixer.lock.withLock {
            let had = mixer.decks[key] != nil
            mixer.forget(key)
            return had
        }
        sums[key] = nil
        if had { changes += 1 }
    }

    /// Whether the view may sound: on screen (or its video full screen), pressed in here,
    /// not muted, and views can play sound.
    func mayPlay(_ key: String, full: Bool = false) -> Bool {
        !off && !background && (full || seen.contains(key)) && pressed.contains(key) && !muted.contains(key)
    }

    /// Whether the view is on screen with the app in front: its players move only then.
    func shown(_ key: String) -> Bool { !background && seen.contains(key) }

    /// loom's volume for views (Settings › Sounds).
    var level: Double { volume }

    /// The audio session, for a player: as loom's sounds have it.
    func prepare() {
        if !Mic.on { try? AVAudioSession.sharedInstance().setCategory(.ambient) }
        try? AVAudioSession.sharedInstance().setActive(true)
    }

    /// Tells the mixer which views may sound now and which are on screen, and plays on
    /// a sequencer of theirs.
    private func regate() {
        let keys = Set(mixer.lock.withLock { Array(mixer.decks.keys) })
        let master = Float(volume)
        let gates = keys.map { k in (k, mayPlay(k), !background && seen.contains(k)) }
        let busy = mixer.lock.withLock {
            mixer.master = master
            for (k, open, shown) in gates {
                mixer.open(k, open)
                mixer.shown(k, shown)
            }
            return mixer.busy
        }
        if busy { start() }
        WPlayers.shared.gate()
    }

    /// The person pressed in the view: from now on it may sound here.
    func press(_ key: String) {
        if pressed.insert(key).inserted {
            regate()
            changes += 1
        }
    }

    /// A press's own sound and haptic (`fx`), at once, here.
    func fx(_ key: String, _ fx: WPressFx) {
        press(key)
        if let s = fx.sound, mayPlay(key) {
            mixer.lock.withLock { mixer.play(key, s) }
            start()
        }
        if let h = fx.haptic, !off { Self.haptic(h) }
    }

    /// `view.sound` from the instance.
    func delta(_ f: JSON) {
        let key = Self.key(f["message"].text, f["view"].text)
        if f["op"].text == "stop" {
            mixer.lock.withLock { mixer.stop(key, f["sound"].text) }
            return
        }
        guard mayPlay(key) else { return }
        let at = Int64(max(f["at"].double ?? 0, 0) / 1000 * mixer.rate)
        mixer.lock.withLock { mixer.play(key, f["sound"].text, volume: f["volume"].double ?? 1, pitch: f["pitch"].double ?? 0, at: at) }
        start()
    }

    /// Asks again what plays: the chat's chip, once nothing does.
    func recheck() { changes += 1 }

    /// A view came on screen or went off it. One off it a minute is let go.
    func onScreen(_ key: String, _ on: Bool) {
        if on {
            seen.insert(key)
            away[key] = nil
        } else {
            seen.remove(key)
            away[key] = Date()
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(61))
                let audio = WeftAudio.shared
                if let since = audio.away[key], since.timeIntervalSinceNow <= -60 {
                    audio.away[key] = nil
                    audio.forget(key)
                    WPlayers.shared.drop(key)
                }
            }
        }
        regate()
        changes += 1
    }

    func prefs(views: Bool, volume: Double) {
        guard off == views || self.volume != volume else { return }
        off = !views
        self.volume = volume
        regate()
        changes += 1
    }

    func mute(_ keys: [String], _ muted: Bool) {
        if muted { self.muted.formUnion(keys) } else { self.muted.subtract(keys) }
        regate()
        changes += 1
    }

    private func inBackground(_ b: Bool) {
        background = b
        regate()
        if b { engine?.pause() } else if mixer.lock.withLock({ mixer.busy }) { start() }
    }

    /// The step each of the view's sequencers plays as it's heard now.
    func heads(_ key: String) -> [String: Int] {
        guard let c = clock.now else { return [:] }
        let s = AVAudioSession.sharedInstance()
        let since = AVAudioTime.seconds(forHostTime: mach_absolute_time()) - AVAudioTime.seconds(forHostTime: c.host)
        let heard = Double(c.frame) + (since - s.outputLatency) * mixer.rate
        return mixer.lock.withLock { mixer.heads(key, heard: heard) }
    }

    /// Whether anything of the view's plays while the engine runs: it's drawn each frame
    /// while it does.
    func going(_ key: String) -> Bool { engine?.isRunning == true && mixer.lock.withLock { mixer.going(key) } }

    /// What of the views in the messages `inChat` says are the chat's plays, which the
    /// person pressed in here: their keys, whether they're all muted, and the meters.
    func playing(_ inChat: (String) -> Bool) -> (keys: [String], muted: Bool, meter: [Float])? {
        guard !off else { return nil }
        func ours(_ k: String) -> Bool { inChat(String(k.split(separator: "\u{1f}").first ?? "")) }
        var (keys, meter): ([String], [Float]) = mixer.lock.withLock {
            let keys = mixer.decks.keys.filter { k in
                pressed.contains(k) && mixer.going(k) && ours(k)
            }
            var m: [Float] = [0, 0, 0, 0]
            for k in keys { for i in 0 ..< 4 { m[i] = max(m[i], mixer.decks[k]?.meter[i] ?? 0) } }
            return (keys, m)
        }
        // And its players heard, their meters from their waveforms.
        for (k, m) in WPlayers.shared.heard() where pressed.contains(k) && ours(k) {
            if !keys.contains(k) { keys.append(k) }
            for i in 0 ..< 4 { meter[i] = max(meter[i], m[i]) }
        }
        guard !keys.isEmpty else { return nil }
        keys.sort()
        return (keys, keys.allSatisfy { muted.contains($0) }, meter)
    }

    private func start() {
        if background { return }
        defer { watchIdle() }
        if let e = engine {
            if !e.isRunning { try? e.start() }
            return
        }
        if !Mic.on { try? AVAudioSession.sharedInstance().setCategory(.ambient) }
        try? AVAudioSession.sharedInstance().setActive(true)
        let e = AVAudioEngine()
        let fmt = AVAudioFormat(standardFormatWithSampleRate: mixer.rate, channels: 2)!
        let node = Self.source(fmt, mixer, clock)
        e.attach(node)
        e.connect(node, to: e.mainMixerNode, format: fmt)
        try? e.start()
        engine = e
    }

    /// While the engine runs, looks each second whether anything may be heard, and
    /// pauses it once nothing has been for five. On the main actor, as everything that
    /// starts it is, so nothing asks to play in between.
    private func watchIdle() {
        guard !watching, engine?.isRunning == true else { return }
        watching = true
        Task { @MainActor in
            let audio = WeftAudio.shared
            var quiet = 0
            while let e = audio.engine, e.isRunning {
                try? await Task.sleep(for: .seconds(1))
                quiet = audio.mixer.lock.withLock { audio.mixer.busy } ? 0 : quiet + 1
                if quiet >= 5 {
                    e.pause()
                    audio.clock.clear()
                    audio.changes += 1
                    break
                }
            }
            audio.watching = false
        }
    }

    /// The engine's source: each buffer the mixer's, on the audio thread, and the clock
    /// kept as it's asked for.
    private nonisolated static func source(_ fmt: AVAudioFormat, _ mixer: WeftMixer, _ clock: WClock) -> AVAudioSourceNode {
        AVAudioSourceNode(format: fmt) { @Sendable _, stamp, count, list -> OSStatus in
            let abl = UnsafeMutableAudioBufferListPointer(list)
            guard abl.count >= 2, let l = abl[0].mData?.assumingMemoryBound(to: Float.self),
                  let r = abl[1].mData?.assumingMemoryBound(to: Float.self) else { return noErr }
            mixer.lock.lock()
            let at = mixer.frame
            mixer.render(Int(count), l, r)
            mixer.lock.unlock()
            clock.set(at, stamp.pointee.mHostTime)
            return noErr
        }
    }

    /// A haptic by its name (docs/weft-spec.md, "Sound").
    static func haptic(_ name: String) {
        switch name {
        case "light": UIImpactFeedbackGenerator(style: .light).impactOccurred()
        case "medium": UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        case "heavy": UIImpactFeedbackGenerator(style: .heavy).impactOccurred()
        case "soft": UIImpactFeedbackGenerator(style: .soft).impactOccurred()
        case "rigid": UIImpactFeedbackGenerator(style: .rigid).impactOccurred()
        case "select": UISelectionFeedbackGenerator().selectionChanged()
        case "success": UINotificationFeedbackGenerator().notificationOccurred(.success)
        case "warning": UINotificationFeedbackGenerator().notificationOccurred(.warning)
        case "error": UINotificationFeedbackGenerator().notificationOccurred(.error)
        default: break
        }
    }
}

// MARK: The chat's chip

/// The chip in the chat's navigation bar while views in the chat play: a speaker and bars
/// that move with the sound, in the agent's colour. A tap mutes them all, or lets them
/// sound again.
struct WSoundChip: View {
    let tint: Color
    let inChat: (String) -> Bool

    var body: some View {
        let audio = WeftAudio.shared
        TimelineView(.animation) { _ in
            let now = audio.playing(inChat)
            let muted = now?.muted ?? false
            Button {
                if let now { audio.mute(now.keys, !muted) }
            } label: {
                HStack(spacing: 5) {
                    Image(systemName: muted ? "speaker.slash" : "speaker.wave.2")
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(P.ink)
                    HStack(alignment: .bottom, spacing: 2) {
                        ForEach(0 ..< 4, id: \.self) { i in
                            let level = muted ? 0 : Double((now?.meter[i] ?? 0).squareRoot())
                            RoundedRectangle(cornerRadius: 1).fill(tint).frame(width: 2, height: 12 * (0.35 + 0.65 * level))
                        }
                    }
                    .frame(height: 12, alignment: .bottom)
                }
                .padding(.horizontal, 6)
                .padding(.vertical, 4)
                .background(RoundedRectangle(cornerRadius: 6, style: .continuous).fill(P.hover))
            }
            .buttonStyle(.plain)
            .accessibilityLabel(muted ? "Unmute views" : "Mute views")
            .onChange(of: now == nil) { _, gone in if gone { audio.recheck() } }
        }
    }
}
