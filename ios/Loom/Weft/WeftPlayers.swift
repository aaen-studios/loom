import AVFoundation
import AVKit
import SwiftUI
import UIKit

// A view's `<audio>` and `<video>` (docs/weft-spec.md, "Audio and video"): loom's own
// players, the same as the desktop's and the web's. A sound is a row: a round play
// button, its waveform as the scrubber (the played part in ink, the rest faint) and the
// time. A video is its picture with a bar under it, never over it: play, the scrubber, the
// time, volume and full screen, which is the system's own player. Each plays once the
// person presses its play (a video with `autoplay` plays muted by itself), and moves only
// while its view is on screen and the app is in front; a video is muted until its volume
// is pressed; and whether it's heard is the sound's to say (`WeftAudio`).

/// One `<audio>` or `<video>` as the person has it, kept from one drawing of its view to
/// the next by its view's key and its node.
@MainActor
@Observable
final class WPlayer {
    let key: String
    let file: String
    let video: Bool
    @ObservationIgnored let player: AVPlayer
    /// The person pressed play, or it played by itself, and it hasn't been paused since.
    var wanted = false
    /// It has played: a video's poster gives way to its picture.
    var began = false
    /// A video's sound is off until its volume is pressed.
    var quiet = true
    /// Where it is and how long it is, in seconds (0 until it's known).
    var at = 0.0
    var secs = 0.0
    var ended = false
    /// Where the person holds its scrubber.
    var scrub: Double?
    /// How loud each twentieth of a second of it is, for the waveform.
    var peaks: [Float] = []
    /// Shown by the system's player, over everything.
    var full = false
    @ObservationIgnored var looped = false
    @ObservationIgnored private var ticks: Any?
    @ObservationIgnored private var ends: NSObjectProtocol?
    @ObservationIgnored private var sent = Date.distantPast

    init(key: String, file: String, video: Bool, path: String) {
        self.key = key
        self.file = file
        self.video = video
        let item = AVPlayerItem(url: URL(fileURLWithPath: path))
        player = AVPlayer(playerItem: item)
        player.isMuted = true
        player.actionAtItemEnd = .pause
        ticks = player.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 30), queue: .main) { [weak self] t in
            MainActor.assumeIsolated {
                guard let self, self.scrub == nil, t.seconds.isFinite else { return }
                self.at = t.seconds
            }
        }
        ends = NotificationCenter.default.addObserver(forName: AVPlayerItem.didPlayToEndTimeNotification, object: item, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.came() }
        }
        Task { [weak self] in
            let d = try? await item.asset.load(.duration)
            if let s = d?.seconds, s.isFinite { self?.secs = s }
        }
        if !video { look(path) }
    }

    /// The end: around again, or it stops there.
    private func came() {
        if looped {
            player.seek(to: .zero)
            at = 0
            WPlayers.shared.gate()
        } else {
            ended = true
            wanted = false
            at = secs
            WPlayers.shared.gate()
        }
    }

    /// Its waveform, decoded once off the main thread.
    func look(_ path: String) {
        if let p = WPlayers.looks[file] {
            peaks = p
            return
        }
        let file = self.file
        Task.detached(priority: .utility) {
            let p = await WPlayers.peaks(URL(fileURLWithPath: path))
            await MainActor.run {
                WPlayers.looks[file] = p
                WPlayers.shared.all.values.filter { $0.file == file }.forEach { $0.peaks = p }
            }
        }
    }

    var playing: Bool { wanted && !ended }

    /// Play, or pause: from the start again once it ended.
    func toggle() {
        WeftAudio.shared.press(key)
        if playing {
            wanted = false
        } else {
            if ended {
                ended = false
                send(0, exact: true)
            }
            wanted = true
            began = true
            WeftAudio.shared.prepare()
        }
        WPlayers.shared.gate()
    }

    /// The video's sound on, or off again.
    func volume() {
        WeftAudio.shared.press(key)
        quiet.toggle()
        if !quiet, video, let path = WPlayers.shared.paths[file], peaks.isEmpty { look(path) }
        WPlayers.shared.gate()
    }

    /// The scrubber held at `f` of the way, or let go there: it sends the file there, as
    /// often as a twelfth of a second while it's held.
    func scrubbed(_ f: Double, done: Bool) {
        WeftAudio.shared.press(key)
        guard secs > 0 else { return }
        let to = min(max(f, 0), 1) * secs
        scrub = done ? nil : to
        if done || Date.now.timeIntervalSince(sent) >= 0.08 {
            sent = Date.now
            ended = false
            send(to, exact: done)
        }
    }

    private func send(_ secs: Double, exact: Bool) {
        at = secs
        let t = CMTime(seconds: secs, preferredTimescale: 600)
        let near = exact ? CMTime.zero : CMTime(seconds: 0.1, preferredTimescale: 600)
        player.seek(to: t, toleranceBefore: near, toleranceAfter: near)
    }

    /// How loud it is now, four ways, from its waveform, for the chat's chip.
    var meter: [Float] {
        guard !peaks.isEmpty else { return [0.3, 0.3, 0.3, 0.3] }
        return (0 ..< 4).map { i in
            let k = Int(((at - Double(i) * 0.05) / 0.05).rounded(.down))
            return k >= 0 && k < peaks.count ? peaks[k] : 0
        }
    }

    func letGo() {
        player.pause()
        if let ticks { player.removeTimeObserver(ticks) }
        if let ends { NotificationCenter.default.removeObserver(ends) }
        ticks = nil
        ends = nil
    }
}

/// Every player, and when each may move and be heard.
@MainActor
final class WPlayers {
    static let shared = WPlayers()
    var all: [String: WPlayer] = [:]
    /// Where each file played is, by SHA-256, for a video's waveform once it's heard.
    var paths: [String: String] = [:]
    /// Each file's waveform, by SHA-256, once it's decoded.
    static var looks: [String: [Float]] = [:]

    /// The player of node `node` in the view `key`, made the first time; a new file
    /// starts it again.
    func player(_ key: String, _ node: String, _ m: WMedia, path: String) -> WPlayer {
        let id = "\(key)\u{1f}\(node)"
        paths[m.file] = path
        if let p = all[id], p.file == m.file {
            p.looped = m.looped
            return p
        }
        all[id]?.letGo()
        let p = WPlayer(key: key, file: m.file, video: m.video, path: path)
        p.looped = m.looped
        all[id] = p
        return p
    }

    /// The players not on screen for a minute go, as their views' sounds do.
    func drop(_ key: String) {
        for (id, p) in all where p.key == key {
            p.letGo()
            all[id] = nil
        }
    }

    /// Each player plays while it's wanted and its view is on screen (or it's full
    /// screen), heard as its view may sound and its own volume says.
    func gate() {
        let audio = WeftAudio.shared
        // One full screen is the system player's to play and pause.
        for p in all.values where !p.full {
            // Muted first, so a muted video starts without a sound.
            p.player.isMuted = !audio.mayPlay(p.key) || (p.video && p.quiet)
            p.player.volume = Float(audio.level)
            let move = p.playing && audio.shown(p.key)
            if move && p.player.timeControlStatus == .paused {
                p.player.play()
            } else if !move && p.player.timeControlStatus != .paused {
                p.player.pause()
            }
        }
        audio.recheck()
    }

    /// The views whose players are heard now, by key, with their meters.
    func heard() -> [(key: String, meter: [Float])] {
        all.values.filter { $0.playing && !($0.video && $0.quiet) }.map { ($0.key, $0.meter) }
    }

    /// "m:ss", as the players say a time.
    nonisolated static func clock(_ secs: Double) -> String {
        let s = secs.isFinite ? Int(max(secs, 0)) : 0
        return "\(s / 60):" + String(format: "%02d", s % 60)
    }

    /// How loud each bar of a waveform `width` wide is, each bar about 3 wide and 2 apart,
    /// the loudest of its part of the file.
    nonisolated static func bars(_ peaks: [Float], _ width: Double) -> [Float] {
        let count = max(8, Int(((width + 2) / 5).rounded()))
        return (0 ..< count).map { i in
            guard !peaks.isEmpty else { return 0 }
            let a = i * peaks.count / count
            let z = min(max((i + 1) * peaks.count / count, a + 1), peaks.count)
            return peaks[a ..< z].max() ?? 0
        }
    }

    /// How loud each twentieth of a second of a file's sound is, 0 to 1 of its loudest.
    nonisolated static func peaks(_ url: URL) async -> [Float] {
        let asset = AVURLAsset(url: url)
        guard let track = try? await asset.loadTracks(withMediaType: .audio).first,
              let reader = try? AVAssetReader(asset: asset) else { return [] }
        let out = AVAssetReaderTrackOutput(track: track, outputSettings: [
            AVFormatIDKey: kAudioFormatLinearPCM, AVLinearPCMIsFloatKey: true, AVLinearPCMBitDepthKey: 32,
            AVLinearPCMIsNonInterleaved: false, AVSampleRateKey: 8000, AVNumberOfChannelsKey: 1,
        ])
        guard reader.canAdd(out) else { return [] }
        reader.add(out)
        reader.startReading()
        let per = 400
        var (peaks, peak, n) = ([Float](), Float(0), 0)
        while let buf = out.copyNextSampleBuffer(), let block = CMSampleBufferGetDataBuffer(buf) {
            let length = CMBlockBufferGetDataLength(block)
            let count = length / 4
            var samples = [Float](repeating: 0, count: count)
            let copied = samples.withUnsafeMutableBytes { b in
                CMBlockBufferCopyDataBytes(block, atOffset: 0, dataLength: count * 4, destination: b.baseAddress!)
            }
            guard copied == noErr else { continue }
            for s in samples {
                peak = max(peak, abs(s))
                n += 1
                if n == per {
                    peaks.append(peak)
                    (peak, n) = (0, 0)
                }
            }
        }
        if n > 0 { peaks.append(peak) }
        let most = max(peaks.max() ?? 0, 1e-4)
        return peaks.map { $0 / most }
    }
}

// MARK: Drawing

/// A filled play or pause, as loom's players draw them.
struct WPlayGlyph: View {
    let pause: Bool
    let side: Double

    var body: some View {
        Canvas { g, size in
            let k = size.width / 24
            if pause {
                for left in [6.0, 14.0] {
                    g.fill(Path(roundedRect: CGRect(x: left * k, y: 4.5 * k, width: 4 * k, height: 15 * k), cornerRadius: k), with: .foreground)
                }
            } else {
                var p = Path()
                p.move(to: CGPoint(x: 7 * k, y: 4.5 * k))
                p.addLine(to: CGPoint(x: 19 * k, y: 12 * k))
                p.addLine(to: CGPoint(x: 7 * k, y: 19.5 * k))
                p.closeSubpath()
                g.fill(p, with: .foreground)
            }
        }
        .frame(width: side, height: side)
    }
}

/// An `<audio>` or a `<video>` in a view.
struct WMediaView: View {
    let node: WNode
    let media: WMedia
    let s: WStyle
    let ctx: WCtx

    var body: some View {
        let path = ctx.files[media.file]
        if let path, !ctx.media.isEmpty {
            WPlayerView(player: WPlayers.shared.player(ctx.media, node.id, media, path: path), media: media, s: s, poster: ctx.files[media.poster], ctx: ctx)
        } else {
            WPlayerFace(player: nil, media: media, s: s, poster: ctx.files[media.poster], ctx: ctx)
        }
    }
}

/// A player with its file: it plays by itself where the video says, once it's on screen.
struct WPlayerView: View {
    let player: WPlayer
    let media: WMedia
    let s: WStyle
    let poster: String?
    let ctx: WCtx

    var body: some View {
        WPlayerFace(player: player, media: media, s: s, poster: poster, ctx: ctx)
            .onAppear {
                if media.video && media.autoplay && !player.began {
                    player.wanted = true
                    player.began = true
                    WeftAudio.shared.prepare()
                }
                #if DEBUG
                // With no one to tap, `-playViews` presses each player's play, for
                // screenshots of them playing.
                if ProcessInfo.processInfo.arguments.contains("-playViews") && !player.began {
                    player.toggle()
                    return
                }
                #endif
                WPlayers.shared.gate()
            }
    }
}

/// A player as it looks now; without a player, its file isn't here yet.
struct WPlayerFace: View {
    let player: WPlayer?
    let media: WMedia
    let s: WStyle
    let poster: String?
    let ctx: WCtx

    var body: some View {
        let r = s.r ?? [0, 0, 0, 0]
        if media.video {
            VStack(spacing: 0) {
                screen
                    .frame(maxWidth: .infinity, maxHeight: s.h != nil ? .infinity : nil)
                    .aspectRatio(s.h != nil ? nil : media.aspect, contentMode: .fit)
                    .clipShape(UnevenRoundedRectangle(topLeadingRadius: r[0], bottomLeadingRadius: media.controls ? 0 : r[3], bottomTrailingRadius: media.controls ? 0 : r[2], topTrailingRadius: r[1]))
                if media.controls {
                    bar
                        .clipShape(UnevenRoundedRectangle(bottomLeadingRadius: r[3], bottomTrailingRadius: r[2]))
                }
            }
        } else {
            row
        }
    }

    private var at: Double { player.map { $0.scrub ?? $0.at } ?? 0 }
    private var secs: Double { player?.secs ?? 0 }
    private var played: Double { secs > 0 ? min(max(at / secs, 0), 1) : 0 }
    private var time: some View {
        Text("\(WPlayers.clock(at)) / \(WPlayers.clock(secs))")
            .font(weftFont(11.5, mono: true))
            .foregroundStyle(P.ink3)
            .lineLimit(1)
            .fixedSize()
    }

    /// A sound: the round play button, the waveform and the time.
    private var row: some View {
        HStack(spacing: 10) {
            Button {
                player?.toggle()
            } label: {
                WPlayGlyph(pause: player?.playing == true, side: 13)
                    .foregroundStyle(player == nil ? P.ink3 : P.buttonInk)
                    .frame(width: 30, height: 30)
                    .background(Circle().fill(player == nil ? P.raised2 : P.button))
            }
            .buttonStyle(.plain)
            .disabled(player == nil)
            .accessibilityLabel(player?.playing == true ? "Pause" : "Play")
            wave
            time
        }
        .frame(height: 30)
    }

    private var wave: some View {
        let peaks = player?.peaks ?? []
        let f = played
        let player = self.player
        return GeometryReader { geo in
            let w = geo.size.width
            Canvas { g, size in
                let bars = WPlayers.bars(peaks, size.width)
                let n = Double(bars.count)
                let bw = max((size.width - 2 * (n - 1)) / n, 0.5)
                for (i, lv) in bars.enumerated() {
                    let tall = max(Double(lv) * size.height, 3)
                    let lit = (Double(i) + 0.5) / n <= f
                    let rect = CGRect(x: Double(i) * (bw + 2), y: (size.height - tall) / 2, width: bw, height: tall)
                    g.fill(Path(roundedRect: rect, cornerRadius: 1), with: .color(lit ? P.ink : P.ink3.opacity(0.45)))
                }
            }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0, coordinateSpace: .local)
                    .onChanged { v in player?.scrubbed(v.location.x / max(w, 1), done: false) }
                    .onEnded { v in player?.scrubbed(v.location.x / max(w, 1), done: true) }
            )
        }
        .frame(maxWidth: .infinity)
        .frame(height: 30)
        .accessibilityElement()
        .accessibilityLabel("Position")
        .accessibilityValue(WPlayers.clock(at))
    }

    /// A video's picture: its poster until it plays, then the video.
    private var screen: some View {
        ZStack {
            Color.black
            if let player {
                WPlayerLayer(player: player.player, fit: media.fit)
            }
            if player?.began != true, let poster, let ui = UIImage(contentsOfFile: poster) {
                Image(uiImage: ui)
                    .resizable()
                    .aspectRatio(contentMode: media.fit == "cover" ? .fill : .fit)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .clipped()
            }
        }
        .contentShape(Rectangle())
        .onTapGesture { player?.toggle() }
    }

    /// The bar under a video: play, the scrubber, the time, volume and full screen.
    private var bar: some View {
        let ink = player == nil ? P.ink3 : P.ink2
        return HStack(spacing: 10) {
            Button { player?.toggle() } label: {
                WPlayGlyph(pause: player?.playing == true, side: 15).foregroundStyle(ink)
            }
            .accessibilityLabel(player?.playing == true ? "Pause" : "Play")
            track
            time
            Button { player?.volume() } label: {
                Image(systemName: player?.quiet == false ? "speaker.wave.2" : "speaker.slash")
                    .font(.system(size: 13, weight: .medium))
                    .frame(width: 18, height: 18)
                    .foregroundStyle(ink)
            }
            .accessibilityLabel(player?.quiet == false ? "Mute" : "Unmute")
            Button { if let player { WFullPlayer.show(player) } } label: {
                Image(systemName: "arrow.up.left.and.arrow.down.right")
                    .font(.system(size: 13, weight: .medium))
                    .frame(width: 18, height: 18)
                    .foregroundStyle(ink)
            }
            .accessibilityLabel("Full screen")
        }
        .buttonStyle(.plain)
        .disabled(player == nil)
        .padding(.horizontal, 10)
        .frame(height: 38)
        .background(P.raised2)
    }

    private var track: some View {
        let f = played
        let ink = player == nil ? P.ink3 : P.ink2
        return GeometryReader { g in
            let w = g.size.width
            ZStack(alignment: .leading) {
                Capsule().fill(P.lineStrong).frame(height: 4)
                Capsule().fill(ink).frame(width: w * f, height: 4)
                Circle().fill(player == nil ? P.ink3 : P.ink).frame(width: 12, height: 12).offset(x: w * f - 6)
            }
            .frame(width: w, height: g.size.height)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0, coordinateSpace: .local)
                    .onChanged { v in player?.scrubbed(v.location.x / max(w, 1), done: false) }
                    .onEnded { v in player?.scrubbed(v.location.x / max(w, 1), done: true) }
            )
        }
        .frame(height: 16)
        .accessibilityElement()
        .accessibilityLabel("Position")
        .accessibilityValue(WPlayers.clock(at))
    }
}

/// A video's picture, as AVFoundation draws it.
struct WPlayerLayer: UIViewRepresentable {
    let player: AVPlayer
    let fit: String

    final class Screen: UIView {
        override static var layerClass: AnyClass { AVPlayerLayer.self }
        var shown: AVPlayerLayer { layer as! AVPlayerLayer }
    }

    func makeUIView(context: Context) -> Screen {
        let v = Screen()
        v.backgroundColor = .black
        v.isUserInteractionEnabled = false
        return v
    }

    func updateUIView(_ v: Screen, context: Context) {
        if v.shown.player !== player { v.shown.player = player }
        v.shown.videoGravity = fit == "cover" ? .resizeAspectFill : fit == "fill" ? .resize : .resizeAspect
    }
}

/// A video full screen: the system's own player, over everything, until it's closed.
final class WFullPlayer: AVPlayerViewController {
    private var shown: WPlayer?

    static func show(_ p: WPlayer) {
        let top = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first?.rootViewController
        guard var at = top else { return }
        while let next = at.presentedViewController { at = next }
        let vc = WFullPlayer()
        vc.shown = p
        vc.player = p.player
        vc.modalPresentationStyle = .fullScreen
        p.full = true
        p.began = true
        WeftAudio.shared.prepare()
        // Heard as its view may be, the person's press on full screen let it.
        WeftAudio.shared.press(p.key)
        p.player.isMuted = !WeftAudio.shared.mayPlay(p.key, full: true) || (p.video && p.quiet)
        at.present(vc, animated: true)
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        guard isBeingDismissed || presentingViewController == nil else { return }
        shown?.full = false
        // What the system's player did, as the person left it.
        if let p = shown {
            p.wanted = p.player.timeControlStatus != .paused
            p.quiet = p.video && p.player.isMuted && p.quiet
        }
        WPlayers.shared.gate()
    }
}
