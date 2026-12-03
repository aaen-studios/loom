import Foundation
import Testing
@testable import Loom

/// A view's sounds as the phone plays them (docs/weft-spec.md, "Sound"): the sequencer to
/// the sample, with its swing, as the desktop's engine (desktop/src/weft/audio.rs).
@Suite struct WeftSoundTests {
    /// A click: half loud for a hundred frames.
    let click = WSample(rate: 48000, channels: 1, data: [Float](repeating: 0.5, count: 100))

    private func seq(_ steps: [Double], playing: Bool = true, swing: Double = 0.2) -> WSeq {
        WSeq(name: "beat", bpm: 102, steps: 16, swing: swing, playing: playing, volume: 1, looped: true,
             tracks: [WSeqTrack(sound: "kick", steps: steps, volume: 1, pitch: 0)])
    }

    private func mixer(_ s: WSeq) -> WeftMixer {
        let m = WeftMixer(rate: 48000)
        m.set("v", sounds: ["kick": WSound(src: .drum("kick"), volume: 1)], seqs: [s], drum: { _ in click })
        m.open("v", true)
        return m
    }

    /// Renders `frames` in buffers of 480, as an engine asks for them.
    private func render(_ m: WeftMixer, _ frames: Int) -> [Float] {
        var out: [Float] = []
        var l = [Float](repeating: 0, count: 480), r = l
        while out.count < frames {
            l.withUnsafeMutableBufferPointer { lp in r.withUnsafeMutableBufferPointer { rp in m.render(480, lp.baseAddress!, rp.baseAddress!) } }
            out += l
        }
        return out
    }

    @Test func twoBarsPlayEachStepAtItsSample() {
        // A hit on every second step, so the swung ones are heard too.
        let steps: [Double] = (0 ..< 16).map { $0 % 2 == 0 || $0 == 3 ? 1 : 0 }
        let m = mixer(seq(steps))
        let step = 240.0 / 102 / 16 * 48000
        let out = render(m, Int(step * 32) + 480)
        for i in 0 ..< 32 where steps[i % 16] > 0 {
            let late = i % 2 == 1 ? 0.2 * step : 0
            let at = Int((Double(i) * step + late).rounded(.down))
            #expect(out[at] > 0, "step \(i) at \(at)")
            #expect(at == 0 || out[at - 1] == 0, "nothing just before step \(i)")
        }
    }

    @Test func thePlayheadIsTheStepHeard() {
        let m = mixer(seq([1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0], swing: 0))
        let step = 240.0 / 102 / 16 * 48000
        _ = render(m, Int(step * 5.5))
        #expect(m.heads("v", heard: step * 5.5) == ["beat": 5])
        #expect(m.heads("v", heard: step * 2.5) == ["beat": 2])
        m.set("v", sounds: m.decks["v"].map { d in d.sounds.mapValues(\.0) } ?? [:], seqs: [seq([1], playing: false)], drum: { _ in click })
        #expect(m.heads("v", heard: step * 6).isEmpty)
    }

    @Test func aViewThatMayNotSoundIsSilent() {
        let m = mixer(seq([1, 1, 1, 1]))
        m.open("v", false)
        #expect(render(m, 48000).allSatisfy { $0 == 0 })
    }

    @Test func aViewSoundsThirtyTwoVoicesAtMost() {
        let long = WSample(rate: 48000, channels: 1, data: [Float](repeating: 0.01, count: 48000))
        let m = WeftMixer(rate: 48000)
        m.set("v", sounds: ["pad": WSound(src: .drum("pad"), volume: 1)], seqs: [], drum: { _ in long })
        m.open("v", true)
        for _ in 0 ..< 40 { m.play("v", "pad") }
        #expect(m.decks["v"]?.voices.count == 32)
    }

    /// One that doesn't loop plays its bar once each time the view starts it.
    @Test func aSequencerThatDoesntLoopPlaysOnceAStart() {
        var s = seq([1, 0, 0, 0], swing: 0)
        s.looped = false
        let m = mixer(s)
        _ = render(m, 48000 * 3)
        #expect(m.decks["v"]?.runs.first?.playing == false)
        let sounds = m.decks["v"].map { d in d.sounds.mapValues(\.0) } ?? [:]
        var louder = s
        louder.volume = 0.5
        m.set("v", sounds: sounds, seqs: [louder], drum: { _ in click })
        #expect(m.decks["v"]?.runs.first?.playing == false)
        var off = louder
        off.playing = false
        m.set("v", sounds: sounds, seqs: [off], drum: { _ in click })
        m.set("v", sounds: sounds, seqs: [louder], drum: { _ in click })
        #expect(m.decks["v"]?.runs.first?.fresh == true)
    }

    /// Only a view that may sound keeps the engine; a file's samples reach every view
    /// that plays it, and stay when the rest of the sound changes.
    @Test func filesAndTheEngine() {
        let m = mixer(seq([1]))
        #expect(m.busy)
        m.open("v", false)
        #expect(!m.busy)
        m.shown("v", true)
        #expect(m.busy)
        m.shown("v", false)
        let pad = { (v: Double) in ["pad": WSound(src: .file("ab12"), volume: v)] }
        m.set("a", sounds: pad(1), seqs: [], drum: { _ in nil })
        m.set("b", sounds: pad(1), seqs: [], drum: { _ in nil })
        #expect(m.missing("a") == ["ab12"])
        m.fileCame("ab12", click)
        #expect(m.missing("a").isEmpty && m.missing("b").isEmpty)
        m.set("a", sounds: pad(0.4), seqs: [], drum: { _ in nil })
        #expect(m.missing("a").isEmpty)
    }

    @Test func readsAViewsSoundsAndSequencers() {
        let v: JSON = ["sounds": ["kick": ["src": "drum:kick"], "blip": ["synth": ["wave": "square", "freq": 880]]],
                       "seqs": ["beat": ["bpm": 102, "steps": 16, "swing": .number(0.2), "playing": true, "tracks": [["sound": "kick", "steps": [1, 0, .number(0.5)]]]]]]
        let s = WSound.all(v["sounds"])
        #expect(s["kick"]?.src == .drum("kick"))
        if case .synth(let y)? = s["blip"]?.src { #expect(y.wave == "square" && y.freq == 880) } else { Issue.record("a synth") }
        let q = WSeq.all(v["seqs"])
        #expect(q.first?.playing == true && q.first?.tracks.first?.steps == [1, 0, 0.5])
        #expect(WStep(["beat", 3]) == WStep(["beat", 3]) && WStep(["beat", 3])?.at == 3)
    }
}
