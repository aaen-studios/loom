//! Weft's sounds on the desktop (docs/weft-spec.md, "Sound"): one output stream (cpal)
//! for every view, a mixer of 32 voices a view, a synth, loom's drums, a person's files
//! decoded in Rust (symphonia), and each view's sequencers played to the sample against
//! the stream's own clock. The instance resolved every sound and sequencer; this plays
//! them, as a drawing is drawn.
//!
//! A view sounds only after the person's press in it, while it's on screen, the window
//! is shown, Views can play sound is on and the view isn't muted. Until then its
//! sequencers keep their clock and light their playhead silently, and `play` does
//! nothing.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::sound::{FilterKind, Seq, Sound, Src, Synth, Wave};
use super::View;

/// The most voices a view sounds at once: past it, the oldest gives way.
pub const VOICES: usize = 32;
/// A person's sound file is 10 MB at most, and plays 60 s at most.
pub const FILE_MOST: u64 = 10 * 1024 * 1024;
pub const SECONDS_MOST: f32 = 60.0;
/// How long a voice fades when it's stopped, and a view when it goes quiet, so
/// neither clicks.
const FADE_SECS: f32 = 0.01;
/// How long the stream stays open with nothing to play.
const IDLE: Duration = Duration::from_secs(5);
/// How long a view no longer drawn keeps its sounds and sequencers.
const AWAY: Duration = Duration::from_secs(60);

/// loom's drums (design/sounds/weft, scripts/weft_drums.calx), as WAVs.
pub fn drum_wav(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "kick" => include_bytes!("../../../design/sounds/weft/kick.wav"),
        "snare" => include_bytes!("../../../design/sounds/weft/snare.wav"),
        "hat" => include_bytes!("../../../design/sounds/weft/hat.wav"),
        "openhat" => include_bytes!("../../../design/sounds/weft/openhat.wav"),
        "clap" => include_bytes!("../../../design/sounds/weft/clap.wav"),
        "rim" => include_bytes!("../../../design/sounds/weft/rim.wav"),
        "tom" => include_bytes!("../../../design/sounds/weft/tom.wav"),
        "cowbell" => include_bytes!("../../../design/sounds/weft/cowbell.wav"),
        "shaker" => include_bytes!("../../../design/sounds/weft/shaker.wav"),
        "crash" => include_bytes!("../../../design/sounds/weft/crash.wav"),
        _ => return None,
    })
}

/// A sound's samples: frames of `channels` interleaved, at `rate`.
#[derive(Debug)]
pub struct Sample {
    pub rate: f32,
    pub channels: usize,
    pub data: Vec<f32>,
}

impl Sample {
    fn frames(&self) -> usize {
        self.data.len() / self.channels.max(1)
    }
}

/// A 16-bit PCM WAV, as std.wave writes loom's drums.
pub fn read_wav(wav: &[u8]) -> Option<Sample> {
    if wav.len() < 12 || &wav[..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return None;
    }
    let (mut at, mut rate, mut channels, mut bits) = (12, 0u32, 0u16, 0u16);
    while at + 8 <= wav.len() {
        let id = &wav[at..at + 4];
        let len = u32::from_le_bytes(wav[at + 4..at + 8].try_into().ok()?) as usize;
        let body = wav.get(at + 8..(at + 8 + len).min(wav.len()))?;
        if id == b"fmt " && body.len() >= 16 {
            channels = u16::from_le_bytes([body[2], body[3]]);
            rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
            bits = u16::from_le_bytes([body[14], body[15]]);
        } else if id == b"data" {
            if bits != 16 || channels == 0 {
                return None;
            }
            let data = body
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| f32::from(i16::from_le_bytes(*s)) / 32768.0)
                .collect();
            return Some(Sample {
                rate: rate as f32,
                channels: channels as usize,
                data,
            });
        }
        at += 8 + len + (len & 1);
    }
    None
}

/// One of loom's drums, decoded once.
fn drum(name: &str) -> Option<Arc<Sample>> {
    static DRUMS: OnceLock<Mutex<HashMap<String, Arc<Sample>>>> = OnceLock::new();
    let kept = DRUMS.get_or_init(Mutex::default);
    let mut kept = kept.lock().ok()?;
    if let Some(s) = kept.get(name) {
        return Some(s.clone());
    }
    let s = Arc::new(read_wav(drum_wav(name)?)?);
    kept.insert(name.to_string(), s.clone());
    Some(s)
}

// --- Decoding a person's files ---

mod decode {
    use std::fs::File;
    use std::path::Path;

    use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
    use symphonia::core::codecs::CodecParameters;
    use symphonia::core::errors::Error;
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
    use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
    use symphonia::core::meta::MetadataOptions;

    /// A file opened for decoding: its reader, its first audio track's decoder, and
    /// that track's rate and channels.
    pub struct Open {
        reader: Box<dyn FormatReader>,
        decoder: Box<dyn AudioDecoder>,
        track: u32,
        pub rate: u32,
        pub channels: usize,
        scratch: Vec<f32>,
    }

    pub fn open(path: &Path) -> Option<Open> {
        let file = File::open(path).ok()?;
        let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
        let reader = symphonia::default::get_probe()
            .probe(
                &Hint::new(),
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .ok()?;
        let track = reader.default_track(TrackType::Audio)?;
        let Some(CodecParameters::Audio(params)) = &track.codec_params else {
            return None;
        };
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .ok()?;
        Some(Open {
            track: track.id,
            rate: params.sample_rate.unwrap_or(44100),
            channels: params.channels.as_ref().map_or(2, |c| c.count()).max(1),
            reader,
            decoder,
            scratch: Vec::new(),
        })
    }

    impl Open {
        /// The next packet's frames, interleaved, as `channels` channels; none at the
        /// end or on an error it can't get past.
        pub fn next(&mut self) -> Option<Vec<f32>> {
            loop {
                let packet = match self.reader.next_packet() {
                    Ok(Some(p)) => p,
                    _ => return None,
                };
                if packet.track_id != self.track {
                    continue;
                }
                match self.decoder.decode(&packet) {
                    Ok(buf) => {
                        let got = buf.spec().channels().count().max(1);
                        buf.copy_to_vec_interleaved(&mut self.scratch);
                        if got == self.channels {
                            return Some(self.scratch.clone());
                        }
                        // A packet with other channels than the track said: as many as
                        // the track has, the first taken for any it lacks.
                        let frames = self.scratch.len() / got;
                        let mut out = Vec::with_capacity(frames * self.channels);
                        for f in 0..frames {
                            for c in 0..self.channels {
                                out.push(self.scratch[f * got + c.min(got - 1)]);
                            }
                        }
                        return Some(out);
                    }
                    Err(Error::DecodeError(_)) => continue,
                    Err(_) => return None,
                }
            }
        }

        /// Goes to `secs` into the file, or as near before it as the file allows.
        pub fn seek(&mut self, secs: f64) -> bool {
            use symphonia::core::formats::{SeekMode, SeekTo};
            use symphonia::core::units::Time;
            let Some(time) = Time::try_from_secs_f64(secs.max(0.0)) else {
                return false;
            };
            let to = SeekTo::Time {
                time,
                track_id: Some(self.track),
            };
            if self.reader.seek(SeekMode::Accurate, to).is_err() {
                return false;
            }
            self.decoder.reset();
            true
        }

        /// How long the file is in seconds, decoding it to its end, and how loud each
        /// `step` seconds of it are, 0 to 1 of its loudest.
        pub fn look(mut self, step: f64) -> (f64, Vec<f32>) {
            let per = ((step * f64::from(self.rate)) as usize).max(1);
            let (mut peaks, mut frames, mut peak, mut n) = (Vec::new(), 0u64, 0.0f32, 0);
            while let Some(chunk) = self.next() {
                for frame in chunk.chunks(self.channels) {
                    peak = frame.iter().fold(peak, |m, x| m.max(x.abs()));
                    n += 1;
                    if n == per {
                        peaks.push(peak);
                        peak = 0.0;
                        n = 0;
                    }
                }
                frames += (chunk.len() / self.channels) as u64;
            }
            if n > 0 {
                peaks.push(peak);
            }
            let most = peaks.iter().fold(1e-4f32, |m, p| m.max(*p));
            for p in &mut peaks {
                *p /= most;
            }
            (frames as f64 / f64::from(self.rate.max(1)), peaks)
        }
    }
}

/// A sound's or a video's file as its waveform shows it: how long it is, and how loud
/// each twentieth of a second, 0 to 1 of its loudest.
#[derive(Debug)]
pub struct Look {
    pub secs: f64,
    pub peaks: Vec<f32>,
}

/// The file `sha`'s look, decoded once off the UI thread: none until it's ready, or
/// for a file with no sound loom decodes.
pub fn look(sha: &str, path: &Path) -> Option<Arc<Look>> {
    static LOOKS: OnceLock<Mutex<HashMap<String, Option<Arc<Look>>>>> = OnceLock::new();
    let looks = LOOKS.get_or_init(Mutex::default);
    let mut kept = looks.lock().ok()?;
    if let Some(l) = kept.get(sha) {
        return l.clone();
    }
    kept.insert(sha.to_string(), None);
    let (sha, path) = (sha.to_string(), path.to_path_buf());
    let _ = std::thread::Builder::new()
        .name("loom-weft-look".into())
        .spawn(move || {
            let Some(open) = decode::open(&path) else {
                return;
            };
            let (secs, peaks) = open.look(0.05);
            if let Ok(mut kept) = looks.lock() {
                kept.insert(sha, Some(Arc::new(Look { secs, peaks })));
            }
        });
    None
}

/// A person's file played as it's decoded, for `<audio>` and a video's sound: its
/// decoding thread keeps a second or two ahead in `queue`, and the mixer takes from
/// the front. A video's file with no sound loom decodes plays silence at 48 kHz, so it
/// keeps its clock all the same.
#[derive(Debug, Default)]
pub struct Stream {
    queue: Mutex<VecDeque<f32>>,
    rate: Mutex<f32>,
    channels: Mutex<usize>,
    /// The file has ended and won't loop.
    ended: AtomicBool,
    /// It's been let go: the decoding thread stops.
    quit: AtomicBool,
    /// The frames of the file played since its start, or since where it was sent.
    taken: AtomicU64,
    /// Where the person sent it, in seconds, for the decoding thread to go to.
    seek: Mutex<Option<f64>>,
}

impl Stream {
    /// Where it is in the file, in seconds.
    fn at(&self) -> f64 {
        let rate = self.rate.lock().map_or(0.0, |r| f64::from(*r));
        if rate > 0.0 {
            self.taken.load(Ordering::Relaxed) as f64 / rate
        } else {
            0.0
        }
    }

    fn send(&self, secs: f64) {
        let rate = self.rate.lock().map_or(0.0, |r| f64::from(*r));
        self.taken
            .store((secs.max(0.0) * rate) as u64, Ordering::Relaxed);
        self.ended.store(false, Ordering::Relaxed);
        if let Ok(mut s) = self.seek.lock() {
            *s = Some(secs.max(0.0));
        }
    }
}

fn stream_file(path: PathBuf, looped: bool, from: f64, video: bool) -> Arc<Stream> {
    let s = Arc::new(Stream::default());
    let feed = s.clone();
    let _ = std::thread::Builder::new()
        .name("loom-weft-media".into())
        .spawn(move || {
            let mut from = from;
            // Sent elsewhere: what was decoded ahead goes, and the file goes there.
            let sent = || {
                let secs = feed.seek.lock().ok().and_then(|mut s| s.take())?;
                if let Ok(mut q) = feed.queue.lock() {
                    q.clear();
                }
                Some(secs)
            };
            let Some(mut open) = decode::open(&path) else {
                if !video {
                    // A sound loom can't decode ends at once, each time it's played.
                    while !feed.quit.load(Ordering::Relaxed) {
                        let _ = sent();
                        feed.ended.store(true, Ordering::Relaxed);
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    return;
                }
                // A video with no sound: silence, as long as it's wanted.
                if let Ok(mut r) = feed.rate.lock() {
                    *r = 48000.0;
                }
                if let Ok(mut c) = feed.channels.lock() {
                    *c = 1;
                }
                while !feed.quit.load(Ordering::Relaxed) {
                    let _ = sent();
                    let have = feed.queue.lock().map(|q| q.len()).unwrap_or(0);
                    if have < 48000 {
                        if let Ok(mut q) = feed.queue.lock() {
                            q.extend(std::iter::repeat_n(0.0, 4800));
                        }
                    } else {
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
                return;
            };
            if let Ok(mut r) = feed.rate.lock() {
                *r = open.rate as f32;
            }
            if let Ok(mut c) = feed.channels.lock() {
                *c = open.channels;
            }
            let ahead = open.rate as usize * open.channels * 2;
            // A decoder that has read on gives nothing once it's been to the end, even
            // sent back, so each place it's sent to starts from the file opened again.
            let mut fresh = true;
            // Times round in a row that gave nothing: a file that can't be read past
            // where it is ends there rather than coming round for ever.
            let mut empty = 0;
            'file: loop {
                if !fresh {
                    open = match decode::open(&path) {
                        Some(o) => o,
                        None => break,
                    };
                }
                fresh = false;
                if from > 0.0 && !open.seek(from) {
                    from = 0.0;
                }
                feed.taken
                    .store((from * f64::from(open.rate)) as u64, Ordering::Relaxed);
                // Each time round.
                loop {
                    let mut got = false;
                    loop {
                        loop {
                            if feed.quit.load(Ordering::Relaxed) {
                                return;
                            }
                            if let Some(secs) = sent() {
                                from = secs;
                                empty = 0;
                                continue 'file;
                            }
                            let have = feed.queue.lock().map(|q| q.len()).unwrap_or(0);
                            if have < ahead {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(20));
                        }
                        let Some(chunk) = open.next() else {
                            break;
                        };
                        got = true;
                        if let Ok(mut q) = feed.queue.lock() {
                            q.extend(chunk);
                        }
                    }
                    if !looped {
                        break;
                    }
                    empty = if got { 0 } else { empty + 1 };
                    if empty >= 2 {
                        break 'file;
                    }
                    // Around again, its clock as it is until the loop's first frames
                    // are heard, which count from the start again.
                    open = match decode::open(&path) {
                        Some(o) => o,
                        None => break 'file,
                    };
                    if let Ok(mut q) = feed.queue.lock() {
                        q.push_back(f32::NAN);
                    }
                }
                // The end: what's decoded plays out, and a scrub sends it back.
                loop {
                    if feed.quit.load(Ordering::Relaxed) {
                        return;
                    }
                    if let Some(secs) = sent() {
                        from = secs;
                        continue 'file;
                    }
                    if feed.queue.lock().map_or(true, |q| q.is_empty()) {
                        feed.ended.store(true, Ordering::Relaxed);
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            feed.ended.store(true, Ordering::Relaxed);
        });
    s
}

/// A person's sound file whole, up to `most` seconds: none for one that isn't a sound
/// loom decodes, or is bigger than `FILE_MOST`.
pub fn decode_file(path: &Path, most: f32) -> Option<Sample> {
    if std::fs::metadata(path).ok()?.len() > FILE_MOST {
        return None;
    }
    let mut open = decode::open(path)?;
    let cap = (most * open.rate as f32) as usize * open.channels;
    let mut data = Vec::new();
    while data.len() < cap {
        let Some(chunk) = open.next() else {
            break;
        };
        data.extend(chunk);
    }
    data.truncate(cap);
    if data.is_empty() {
        return None;
    }
    Some(Sample {
        rate: open.rate as f32,
        channels: open.channels,
        data,
    })
}

// --- The mixer ---

/// RBJ's biquad.
#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn new(kind: FilterKind, freq: f32, q: f32, rate: f32) -> Biquad {
        let w = 2.0 * std::f32::consts::PI * freq.clamp(10.0, rate * 0.45) / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q.max(0.05));
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = match kind {
            FilterKind::Low => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0),
            FilterKind::High => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0),
            FilterKind::Band => (alpha, 0.0, -alpha),
        };
        Biquad {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: -2.0 * c / a0,
            a2: (1.0 - alpha) / a0,
            ..Biquad::default()
        }
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// What a voice plays.
#[derive(Clone, Debug)]
enum Source {
    Sample(Arc<Sample>),
    Synth(Synth),
}

/// polyBLEP: what takes the edge off a saw's or a square's jump, so they don't alias.
fn blep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// One sound playing.
#[derive(Debug)]
struct Voice {
    /// Its sound's name, for `stop`.
    sound: String,
    src: Source,
    /// The frame it starts at, from the mixer's clock.
    start: u64,
    gain: f32,
    /// Semitones up or down, as a rate.
    ratio: f64,
    /// Where it is in its sample, in the sample's frames.
    pos: f64,
    // A synth's: its phase, its seconds since it started, its noise and its filter.
    phase: f64,
    t: f64,
    noise: u32,
    filter: Option<Biquad>,
    /// Fading out after a stop, from 1 to 0.
    fade: Option<f32>,
    done: bool,
}

impl Voice {
    fn new(sound: &str, src: Source, start: u64, gain: f32, pitch: f32, rate: f32) -> Voice {
        let filter = match &src {
            Source::Synth(s) => s.filter.map(|(k, f, q)| Biquad::new(k, f, q, rate)),
            _ => None,
        };
        Voice {
            sound: sound.to_string(),
            src,
            start,
            gain,
            ratio: 2f64.powf(f64::from(pitch) / 12.0),
            pos: 0.0,
            phase: 0.0,
            t: 0.0,
            noise: 0x9e37_79b9,
            filter,
            fade: None,
            done: false,
        }
    }

    fn stop(&mut self) {
        if self.fade.is_none() {
            self.fade = Some(1.0);
        }
    }

    /// The next frame, left and right; none once it's played out.
    fn frame(&mut self, rate: f32) -> Option<[f32; 2]> {
        let out = match &self.src {
            Source::Sample(s) => {
                let i = self.pos as usize;
                if i + 1 >= s.frames() {
                    return None;
                }
                let k = (self.pos - i as f64) as f32;
                let at = |f: usize, c: usize| s.data[f * s.channels + c.min(s.channels - 1)];
                let l = at(i, 0) + (at(i + 1, 0) - at(i, 0)) * k;
                let r = at(i, 1) + (at(i + 1, 1) - at(i, 1)) * k;
                self.pos += f64::from(s.rate) / f64::from(rate) * self.ratio;
                [l, r]
            }
            Source::Synth(s) => {
                let s = *s;
                let t = self.t as f32;
                let held = s.held();
                if t >= held + s.release {
                    return None;
                }
                // The envelope: up over its attack, down to its sustain over its decay,
                // held there, then down to nothing over its release.
                let level = |t: f32| {
                    if t < s.attack {
                        t / s.attack.max(1e-6)
                    } else if t < s.attack + s.decay {
                        1.0 + (s.sustain - 1.0) * (t - s.attack) / s.decay.max(1e-6)
                    } else {
                        s.sustain
                    }
                };
                let env = if t < held {
                    level(t)
                } else {
                    level(held) * (1.0 - (t - held) / s.release.max(1e-6))
                };
                let mut f = f64::from(s.freq);
                if let Some(to) = s.to {
                    let over = f64::from(s.glide.unwrap_or(held).max(1e-3));
                    let k = (self.t / over).min(1.0);
                    f *= (f64::from(to) / f).powf(k);
                }
                f *= self.ratio;
                let dt = (f / f64::from(rate)).min(0.5);
                let p = self.phase;
                let y = match s.wave {
                    Wave::Sine => (p * std::f64::consts::TAU).sin(),
                    Wave::Saw => 2.0 * p - 1.0 - blep(p, dt),
                    Wave::Square => {
                        let sq = if p < 0.5 { 1.0 } else { -1.0 };
                        sq + blep(p, dt) - blep((p + 0.5) % 1.0, dt)
                    }
                    Wave::Triangle => 4.0 * (p - 0.5).abs() - 1.0,
                    Wave::Noise => {
                        self.noise ^= self.noise << 13;
                        self.noise ^= self.noise >> 17;
                        self.noise ^= self.noise << 5;
                        f64::from(self.noise) / f64::from(u32::MAX) * 2.0 - 1.0
                    }
                };
                self.phase = (p + dt) % 1.0;
                self.t += 1.0 / f64::from(rate);
                let mut y = y as f32 * env * s.volume;
                if let Some(b) = &mut self.filter {
                    y = b.run(y);
                }
                [y, y]
            }
        };
        let mut g = self.gain;
        if let Some(f) = &mut self.fade {
            *f -= 1.0 / (FADE_SECS * rate);
            if *f <= 0.0 {
                return None;
            }
            g *= *f;
        }
        Some([out[0] * g, out[1] * g])
    }
}

/// A sequencer as it plays: which step comes next and where, and the steps it played
/// lately, for the playhead.
#[derive(Debug)]
struct Run {
    name: String,
    seq: Seq,
    /// Whether it plays: from when the view starts it until the view stops it, or a
    /// sequencer that doesn't loop reaches its end.
    playing: bool,
    /// Whether the view said it plays, as it last said: only that turning true starts
    /// the bar, so one that doesn't loop plays once each time it's started.
    asked: bool,
    /// It starts its bar at the next frame the mixer plays.
    fresh: bool,
    /// The next step, and the frame its place on the straight grid is at.
    next: usize,
    grid: f64,
    /// The steps played lately: the frame each started at, and which.
    heads: VecDeque<(u64, usize)>,
}

impl Run {
    fn new(name: &str, seq: Seq) -> Run {
        Run {
            name: name.to_string(),
            playing: seq.playing,
            asked: seq.playing,
            fresh: seq.playing,
            seq,
            next: 0,
            grid: 0.0,
            heads: VecDeque::new(),
        }
    }

    /// Takes the sequencer as the view says it now: a change plays from the next step,
    /// and starting it starts the bar.
    fn take(&mut self, seq: Seq) {
        if seq.playing && !self.asked {
            self.playing = true;
            self.fresh = true;
            self.heads.clear();
        }
        if !seq.playing {
            self.playing = false;
            self.heads.clear();
        }
        self.asked = seq.playing;
        if self.next >= seq.steps {
            self.next = 0;
        }
        self.seq = seq;
    }
}

/// What one view sounds.
#[derive(Debug, Default)]
struct Deck {
    sounds: HashMap<String, (Sound, Option<Source>)>,
    runs: Vec<Run>,
    voices: Vec<Voice>,
    /// Whether it may sound now.
    open: bool,
    /// Whether it's on screen in a window that's shown: its sequencers keep time, and
    /// light their playhead silently until it may sound.
    shown: bool,
    /// How loud it is now, easing to its master volume while it's open, and to nothing
    /// while it isn't.
    gain: f32,
    /// The view's sounds and sequencers it has, as the view's sum.
    sum: u64,
    /// A file of one of its sounds hadn't come yet.
    missing: bool,
    /// How loud it was just now, four ways: each jumps to the loudest it plays and
    /// falls back at its own pace, for the bars of the chat header's chip.
    meter: [f32; 4],
    /// Its sounds' and videos' files as they play, by node: outside its 32 voices, so
    /// a drum never cuts one off.
    media: HashMap<String, Track>,
}

/// A sound's or a video's file as the mixer plays it.
#[derive(Debug)]
struct Track {
    st: Arc<Stream>,
    paused: bool,
    /// How loud the player wants it: 0 for a video that's muted.
    gain: f32,
    /// How loud it is now, easing to `gain`, or to nothing while it's paused or its view
    /// is off screen, which pauses it once it's quiet.
    now: f32,
    /// Where it is between the file's frames `cur` and `next`, for the mixer's rate.
    pos: f64,
    cur: [f32; 2],
    next: [f32; 2],
}

impl Track {
    fn new(st: Arc<Stream>, gain: f32) -> Track {
        Track {
            st,
            paused: false,
            gain,
            now: 0.0,
            pos: 1.0,
            cur: [0.0; 2],
            next: [0.0; 2],
        }
    }

    /// Whether it may be heard: playing, and not muted.
    fn heard(&self) -> bool {
        !self.paused && self.gain > 0.0 && !self.st.ended.load(Ordering::Relaxed)
    }

    /// The next frame at the mixer's `rate`, or none while it waits on its decoding, or
    /// has ended.
    fn frame(&mut self, rate: f32) -> Option<[f32; 2]> {
        let src_rate = self.st.rate.lock().map(|r| *r).unwrap_or(0.0);
        let channels = self.st.channels.lock().map(|c| *c).unwrap_or(0).max(1);
        if src_rate <= 0.0 {
            return None;
        }
        self.pos += f64::from(src_rate) / f64::from(rate);
        while self.pos >= 1.0 {
            let mut q = self.st.queue.lock().ok()?;
            // The file came round again: its frames count from its start.
            while q.front().is_some_and(|v| v.is_nan()) {
                q.pop_front();
                self.st.taken.store(0, Ordering::Relaxed);
            }
            if q.len() < channels {
                // Not decoded yet: a moment's quiet where it is.
                self.pos = self.pos.min(1.0);
                return None;
            }
            self.pos -= 1.0;
            self.cur = self.next;
            let l = q.pop_front().unwrap_or(0.0);
            let r = if channels > 1 {
                q.pop_front().unwrap_or(l)
            } else {
                l
            };
            for _ in 2..channels {
                q.pop_front();
            }
            self.st.taken.fetch_add(1, Ordering::Relaxed);
            self.next = [l, r];
        }
        let k = self.pos as f32;
        Some([
            self.cur[0] + (self.next[0] - self.cur[0]) * k,
            self.cur[1] + (self.next[1] - self.cur[1]) * k,
        ])
    }
}

impl Drop for Track {
    /// Its decoding stops with it.
    fn drop(&mut self) {
        self.st.quit.store(true, Ordering::Relaxed);
    }
}

/// How fast each of a deck's meters falls back, in seconds.
const METER_FALLS: [f32; 4] = [0.07, 0.12, 0.18, 0.26];

impl Deck {
    /// The meters after `n` frames whose loudest was `peak`.
    fn measure(&mut self, peak: f32, n: usize, rate: f32) {
        for (m, falls) in self.meter.iter_mut().zip(METER_FALLS) {
            *m = (*m * (-(n as f32) / (falls * rate)).exp()).max(peak.min(1.0));
        }
    }

    fn add(&mut self, v: Voice) {
        if self.voices.len() >= VOICES {
            self.voices.remove(0);
        }
        self.voices.push(v);
    }
}

/// Every view's sounds, mixed. It plays nothing by itself: the stream asks it for each
/// buffer, and a test for as many frames as it wants.
#[derive(Debug)]
pub struct Mixer {
    pub rate: f32,
    /// How many frames it has played.
    pub frame: u64,
    decks: HashMap<String, Deck>,
    master: f32,
    scratch: Vec<f32>,
    /// When it last had nothing to play, for the stream to close.
    idle_since: Option<u64>,
}

impl Mixer {
    pub fn new(rate: f32) -> Mixer {
        Mixer {
            rate,
            frame: 0,
            decks: HashMap::new(),
            master: 1.0,
            scratch: Vec::new(),
            idle_since: None,
        }
    }

    /// The view `key`'s sounds and sequencers, as its tree says them now. A file not
    /// decoded yet sounds once it is.
    pub fn set(&mut self, key: &str, sounds: &HashMap<String, Sound>, seqs: &[(String, Seq)]) {
        let deck = self.decks.entry(key.to_string()).or_default();
        deck.sounds.retain(|k, _| sounds.contains_key(k));
        for (name, s) in sounds {
            let same = deck
                .sounds
                .get(name)
                .is_some_and(|(had, src)| had == s && src.is_some());
            if same {
                continue;
            }
            let src = match &s.src {
                Src::Drum(d) => drum(d).map(Source::Sample),
                Src::Synth(sy) => Some(Source::Synth(*sy)),
                // The same file decoded, whatever else of the sound changed.
                Src::File(_) => deck
                    .sounds
                    .get(name)
                    .filter(|(had, _)| had.src == s.src)
                    .and_then(|(_, src)| src.clone()),
            };
            deck.sounds.insert(name.clone(), (s.clone(), src));
        }
        deck.missing = deck.sounds.values().any(|(_, src)| src.is_none());
        deck.runs.retain(|r| seqs.iter().any(|(n, _)| *n == r.name));
        for (name, seq) in seqs {
            match deck.runs.iter_mut().find(|r| r.name == *name) {
                Some(r) => r.take(seq.clone()),
                None => deck.runs.push(Run::new(name, seq.clone())),
            }
        }
    }

    /// A file's samples, decoded, for each sound of any view that plays it.
    pub fn file_came(&mut self, sha: &str, sample: Arc<Sample>) {
        let file = Src::File(sha.to_string());
        for deck in self.decks.values_mut().filter(|d| d.missing) {
            for (s, src) in deck.sounds.values_mut() {
                if s.src == file && src.is_none() {
                    *src = Some(Source::Sample(sample.clone()));
                }
            }
            deck.missing = deck.sounds.values().any(|(_, src)| src.is_none());
        }
    }

    /// The files the view's sounds want and don't have.
    pub fn files_missing(&self, key: &str) -> Vec<String> {
        let Some(deck) = self.decks.get(key).filter(|d| d.missing) else {
            return Vec::new();
        };
        deck.sounds
            .values()
            .filter(|(_, src)| src.is_none())
            .filter_map(|(s, _)| match &s.src {
                Src::File(sha) => Some(sha.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn open(&mut self, key: &str, open: bool) {
        if let Some(d) = self.decks.get_mut(key) {
            d.open = open;
        }
    }

    pub fn shown(&mut self, key: &str, shown: bool) {
        if let Some(d) = self.decks.get_mut(key) {
            d.shown = shown;
        }
    }

    pub fn master(&mut self, volume: f32) {
        self.master = volume.clamp(0.0, 1.0);
    }

    /// Plays the view's sound `name` once, `at` frames from now, if it may sound.
    pub fn play(&mut self, key: &str, name: &str, volume: f32, pitch: f32, at: u64) {
        let start = self.frame + at;
        let rate = self.rate;
        let Some(deck) = self.decks.get_mut(key).filter(|d| d.open) else {
            return;
        };
        let Some((s, Some(src))) = deck.sounds.get(name) else {
            return;
        };
        let v = Voice::new(name, src.clone(), start, s.volume * volume, pitch, rate);
        deck.add(v);
        self.idle_since = None;
    }

    /// Stops the view's sound `name`, or all of them for "".
    pub fn stop(&mut self, key: &str, name: &str) {
        if let Some(deck) = self.decks.get_mut(key) {
            for v in &mut deck.voices {
                if name.is_empty() || v.sound == name {
                    v.stop();
                }
            }
        }
    }

    /// Plays the view's media node `node` from `path`, at `gain`: from where it was,
    /// or from `from` seconds the first time. It sounds as its view may, and moves only
    /// while its view is on screen. A `video`'s file without sound loom decodes plays
    /// silence, for its clock; a sound's ends.
    #[allow(clippy::too_many_arguments)]
    pub fn media_play(
        &mut self,
        key: &str,
        node: &str,
        path: &Path,
        looped: bool,
        from: f64,
        gain: f32,
        video: bool,
    ) {
        let deck = self.decks.entry(key.to_string()).or_default();
        match deck.media.get_mut(node) {
            Some(t) => {
                t.paused = false;
                t.gain = gain;
            }
            None => {
                let st = stream_file(path.to_path_buf(), looped, from, video);
                deck.media.insert(node.to_string(), Track::new(st, gain));
            }
        }
        self.idle_since = None;
    }

    /// Pauses the view's media node `node` where it is.
    pub fn media_pause(&mut self, key: &str, node: &str) {
        if let Some(t) = self.decks.get_mut(key).and_then(|d| d.media.get_mut(node)) {
            t.paused = true;
        }
    }

    /// Lets the view's media node `node` go: it's no longer drawn.
    pub fn media_stop(&mut self, key: &str, node: &str) {
        if let Some(d) = self.decks.get_mut(key) {
            d.media.remove(node);
        }
    }

    /// Sends the view's media node `node` to `secs`.
    pub fn media_seek(&mut self, key: &str, node: &str, secs: f64) {
        if let Some(t) = self.decks.get(key).and_then(|d| d.media.get(node)) {
            t.st.send(secs);
        }
    }

    /// How loud the view's media node `node` plays: 0 while its video is muted.
    pub fn media_gain(&mut self, key: &str, node: &str, gain: f32) {
        if let Some(t) = self.decks.get_mut(key).and_then(|d| d.media.get_mut(node)) {
            t.gain = gain;
        }
    }

    /// Where the view's media node `node` is, in seconds, whether it plays, and whether
    /// it has ended; none before it first played.
    pub fn media_at(&self, key: &str, node: &str) -> Option<(f64, bool, bool)> {
        let t = self.decks.get(key)?.media.get(node)?;
        let ended = t.st.ended.load(Ordering::Relaxed);
        Some((t.st.at(), !t.paused && !ended, ended))
    }

    /// The step each of the view's sequencers plays at `heard`, the frame being heard
    /// now: the last that started by then, while it plays.
    pub fn heads(&self, key: &str, heard: f64) -> Vec<(String, usize)> {
        let Some(deck) = self.decks.get(key) else {
            return Vec::new();
        };
        deck.runs
            .iter()
            .filter(|r| r.playing)
            .filter_map(|r| {
                let (_, step) = r.heads.iter().rev().find(|(f, _)| (*f as f64) <= heard)?;
                Some((r.name.clone(), *step))
            })
            .collect()
    }

    /// How loud the view was just now, four ways (`Deck::meter`).
    pub fn meter(&self, key: &str) -> [f32; 4] {
        self.decks.get(key).map_or([0.0; 4], |d| d.meter)
    }

    /// Every view it has, by key.
    fn keys(&self) -> impl Iterator<Item = &String> {
        self.decks.keys()
    }

    /// Whether any sequencer of the view plays, any of its voices, or a sound or video's
    /// file that may be heard.
    pub fn going(&self, key: &str) -> bool {
        self.decks.get(key).is_some_and(|d| {
            d.runs.iter().any(|r| r.playing)
                || !d.voices.is_empty()
                || d.media.values().any(Track::heard)
        })
    }

    /// Whether anything may be heard or seen: a sequencer of a view on screen or that may
    /// sound plays, a voice rings out, or a file plays in a view on screen. The stream
    /// closes once nothing has for `IDLE`.
    fn busy(&self) -> bool {
        self.decks.values().any(|d| {
            ((d.open || d.shown) && d.runs.iter().any(|r| r.playing))
                || !d.voices.is_empty()
                || (d.shown
                    && d.media
                        .values()
                        .any(|t| !t.paused && !t.st.ended.load(Ordering::Relaxed)))
        })
    }

    /// Lets the view go: its voices stop.
    pub fn forget(&mut self, key: &str) {
        self.decks.remove(key);
    }

    /// Plays the next `out.len() / channels` frames into `out`.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        let channels = channels.max(1);
        let n = out.len() / channels;
        out.fill(0.0);
        let f0 = self.frame;
        let rate = self.rate;
        let master = self.master;
        let mut buf = std::mem::take(&mut self.scratch);
        buf.clear();
        buf.resize(n * 2, 0.0);
        for deck in self.decks.values_mut() {
            // The sequencers' steps that start in these frames.
            let mut hits: Vec<(String, u64, f32, f32)> = Vec::new();
            for r in deck.runs.iter_mut().filter(|r| r.playing) {
                if r.fresh {
                    r.fresh = false;
                    r.next = 0;
                    r.grid = f0 as f64;
                }
                let step = r.seq.step_secs() * f64::from(rate);
                loop {
                    // Its place on the grid, and every second step late by its swing.
                    let late = if r.next % 2 == 1 {
                        f64::from(r.seq.swing) * step
                    } else {
                        0.0
                    };
                    let at = (r.grid + late).max(f0 as f64);
                    if at >= (f0 + n as u64) as f64 {
                        break;
                    }
                    let frame = at.floor() as u64;
                    for t in &r.seq.tracks {
                        let hit = t.steps.get(r.next).copied().unwrap_or(0.0);
                        if hit > 0.0 {
                            hits.push((
                                t.sound.clone(),
                                frame,
                                hit * t.volume * r.seq.volume,
                                t.pitch,
                            ));
                        }
                    }
                    r.heads.push_back((frame, r.next));
                    if r.heads.len() > 32 {
                        r.heads.pop_front();
                    }
                    r.grid += step;
                    r.next += 1;
                    if r.next >= r.seq.steps {
                        r.next = 0;
                        if !r.seq.looped {
                            r.playing = false;
                            break;
                        }
                    }
                }
            }
            if deck.open {
                for (name, frame, gain, pitch) in hits {
                    if let Some((s, Some(src))) = deck.sounds.get(&name) {
                        let v = Voice::new(&name, src.clone(), frame, s.volume * gain, pitch, rate);
                        deck.add(v);
                    }
                }
            }
            let target = if deck.open { master } else { 0.0 };
            if deck.voices.is_empty() && deck.media.is_empty() {
                deck.gain = target;
                deck.measure(0.0, n, rate);
                continue;
            }
            buf.fill(0.0);
            for v in &mut deck.voices {
                let from = v.start.saturating_sub(f0).min(n as u64) as usize;
                for i in from..n {
                    match v.frame(rate) {
                        Some([l, r]) => {
                            buf[i * 2] += l;
                            buf[i * 2 + 1] += r;
                        }
                        None => {
                            v.done = true;
                            break;
                        }
                    }
                }
            }
            deck.voices.retain(|v| !v.done);
            let ease = 1.0 / (FADE_SECS * rate);
            // Its files: each moves while it plays and its view is on screen, a muted
            // one too, and holds where it is once paused and quiet.
            let shown = deck.shown;
            for t in deck.media.values_mut() {
                let still = t.paused || !shown;
                for i in 0..n {
                    let want = if still { 0.0 } else { t.gain };
                    t.now += (want - t.now).clamp(-ease, ease);
                    if still && t.now <= 0.0 {
                        break;
                    }
                    if let Some([l, r]) = t.frame(rate) {
                        buf[i * 2] += l * t.now;
                        buf[i * 2 + 1] += r * t.now;
                    }
                }
            }
            let mut peak = 0.0f32;
            for i in 0..n {
                deck.gain += (target - deck.gain).clamp(-ease, ease);
                let (l, r) = (buf[i * 2] * deck.gain, buf[i * 2 + 1] * deck.gain);
                peak = peak.max(buf[i * 2].abs()).max(buf[i * 2 + 1].abs());
                match channels {
                    1 => out[i] += 0.5 * (l + r),
                    _ => {
                        out[i * channels] += l;
                        out[i * channels + 1] += r;
                    }
                }
            }
            // What the view plays, before loom's volume, while it may sound.
            deck.measure(if deck.open { peak } else { 0.0 }, n, rate);
        }
        for x in out.iter_mut() {
            *x = x.clamp(-1.0, 1.0);
        }
        self.scratch = buf;
        self.frame += n as u64;
        if self.busy() {
            self.idle_since = None;
        } else if self.idle_since.is_none() {
            self.idle_since = Some(self.frame);
        }
    }

    /// Whether it's had nothing to play for `IDLE`.
    fn idle(&self) -> bool {
        self.idle_since
            .is_some_and(|f| (self.frame - f) as f32 > IDLE.as_secs_f32() * self.rate)
    }
}

// --- The output ---

/// The stream's clock: the frame its last buffer started at, when it was asked for, and
/// how long after that it's heard.
#[derive(Clone, Copy, Debug)]
struct Clock {
    frame: u64,
    at: Instant,
    latency: f64,
    rate: f64,
}

impl Clock {
    /// The frame being heard at `now`.
    fn heard(&self, now: Instant) -> f64 {
        let since = now.saturating_duration_since(self.at).as_secs_f64();
        self.frame as f64 + (since - self.latency) * self.rate
    }
}

struct Engine {
    mixer: Arc<Mutex<Mixer>>,
    clock: Arc<Mutex<Option<Clock>>>,
    running: Arc<AtomicBool>,
}

fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine {
        mixer: Arc::new(Mutex::new(Mixer::new(48000.0))),
        clock: Arc::new(Mutex::new(None)),
        running: Arc::new(AtomicBool::new(false)),
    })
}

/// Starts the stream if it isn't playing: the system's output, or with none, a clock
/// that plays to nowhere, so sequencers keep time all the same.
fn ensure() {
    let e = engine();
    if e.running.swap(true, Ordering::SeqCst) {
        return;
    }
    let (mixer, clock, running) = (e.mixer.clone(), e.clock.clone(), e.running.clone());
    let _ = std::thread::Builder::new()
        .name("loom-weft-audio".into())
        .spawn(move || {
            if !output(&mixer, &clock) {
                nowhere(&mixer, &clock);
            }
            if let Ok(mut c) = clock.lock() {
                *c = None;
            }
            running.store(false, Ordering::SeqCst);
            // Something asked to play as the stream closed: callers add what they play
            // before they call `ensure`, so it's seen here or starts a stream itself.
            if mixer.lock().is_ok_and(|m| m.busy()) {
                ensure();
            }
        });
}

/// Plays through the system's default output until the mixer's been idle a while.
/// False when there's no output to play through.
fn output(mixer: &Arc<Mutex<Mixer>>, clock: &Arc<Mutex<Option<Clock>>>) -> bool {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        return false;
    };
    let Ok(config) = device.default_output_config() else {
        return false;
    };
    let rate = config.sample_rate() as f32;
    let channels = config.channels() as usize;
    if let Ok(mut m) = mixer.lock() {
        m.rate = rate;
    }
    // Each buffer the stream asks for, from the mixer, with the clock it was played at.
    let fill = {
        let (m, c) = (mixer.clone(), clock.clone());
        move |buf: &mut [f32], info: &cpal::OutputCallbackInfo| {
            let t = info.timestamp();
            let latency = t.playback.duration_since(t.callback).as_secs_f64();
            let Ok(mut m) = m.lock() else {
                buf.fill(0.0);
                return;
            };
            let frame = m.frame;
            m.render(buf, channels);
            drop(m);
            if let Ok(mut c) = c.lock() {
                *c = Some(Clock {
                    frame,
                    at: Instant::now(),
                    latency,
                    rate: f64::from(rate),
                });
            }
        }
    };
    let on_error = |e| eprintln!("loom: a view's sound: {e}");
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => device.build_output_stream(
            config.into(),
            move |data: &mut [f32], info: &_| fill(data, info),
            on_error,
            None,
        ),
        cpal::SampleFormat::I16 => {
            let mut buf = Vec::<f32>::new();
            device.build_output_stream(
                config.into(),
                move |data: &mut [i16], info: &_| {
                    buf.resize(data.len(), 0.0);
                    fill(&mut buf, info);
                    for (d, s) in data.iter_mut().zip(&buf) {
                        *d = (s * 32767.0) as i16;
                    }
                },
                on_error,
                None,
            )
        }
        cpal::SampleFormat::I32 => {
            let mut buf = Vec::<f32>::new();
            device.build_output_stream(
                config.into(),
                move |data: &mut [i32], info: &_| {
                    buf.resize(data.len(), 0.0);
                    fill(&mut buf, info);
                    for (d, s) in data.iter_mut().zip(&buf) {
                        *d = (f64::from(*s) * 2147483647.0) as i32;
                    }
                },
                on_error,
                None,
            )
        }
        _ => return false,
    };
    let Ok(stream) = stream else {
        return false;
    };
    if stream.play().is_err() {
        return false;
    }
    loop {
        std::thread::sleep(Duration::from_millis(250));
        if mixer.lock().map(|m| m.idle()).unwrap_or(true) {
            break;
        }
    }
    drop(stream);
    true
}

/// A clock with no output: the mixer plays its frames to nowhere, in time.
fn nowhere(mixer: &Arc<Mutex<Mixer>>, clock: &Arc<Mutex<Option<Clock>>>) {
    let start = Instant::now();
    let mut done: u64 = 0;
    let mut buf = Vec::new();
    loop {
        std::thread::sleep(Duration::from_millis(10));
        let Ok(mut m) = mixer.lock() else {
            return;
        };
        let due = (start.elapsed().as_secs_f64() * f64::from(m.rate)) as u64;
        let n = due.saturating_sub(done) as usize;
        done = due;
        let frame = m.frame;
        buf.resize(n * 2, 0.0);
        m.render(&mut buf, 2);
        let rate = f64::from(m.rate);
        let idle = m.idle();
        drop(m);
        if let Ok(mut c) = clock.lock() {
            *c = Some(Clock {
                frame,
                at: Instant::now(),
                latency: 0.0,
                rate,
            });
        }
        if idle {
            return;
        }
    }
}

// --- What the app asks ---

/// Whether each view may sound, as the person and the window say: on the UI thread.
#[derive(Default)]
struct Gate {
    /// Views the person pressed in, here.
    pressed: HashSet<String>,
    /// Views drawn in the frame before this one, and in this one so far.
    on_screen: HashSet<String>,
    seen: HashSet<String>,
    /// Views no longer drawn, since when: their decks go after `AWAY`.
    away: HashMap<String, Instant>,
    muted: HashSet<String>,
    hidden: bool,
    /// Views can play sound (Settings › Sounds), and loom's volume.
    off: bool,
    volume: Option<f32>,
}

thread_local! {
    static GATE: RefCell<Gate> = RefCell::new(Gate::default());
}

/// The key a view's sounds go by: its message and its id, apart by a character
/// neither has.
pub fn key(message: &str, view: &str) -> String {
    format!("{message}\u{1f}{view}")
}

fn may_sound(g: &Gate, key: &str) -> bool {
    !g.off
        && !g.hidden
        && g.on_screen.contains(key)
        && g.pressed.contains(key)
        && !g.muted.contains(key)
}

/// Tells the mixer which views may sound now, and which are on screen.
fn regate() {
    let opens: Vec<(String, bool, bool)> = GATE.with(|g| {
        let g = g.borrow();
        let mut keys: HashSet<&String> = g.on_screen.iter().collect();
        keys.extend(g.pressed.iter());
        keys.into_iter()
            .map(|k| {
                let shown = !g.hidden && g.on_screen.contains(k);
                (k.clone(), may_sound(&g, k), shown)
            })
            .collect()
    });
    let volume = GATE.with(|g| g.borrow().volume.unwrap_or(0.8));
    let busy = {
        let Ok(mut m) = engine().mixer.lock() else {
            return;
        };
        for d in m.decks.values_mut() {
            d.open = false;
            d.shown = false;
        }
        for (k, open, shown) in opens {
            m.open(&k, open);
            m.shown(&k, shown);
        }
        m.master(volume);
        m.busy()
    };
    // A sequencer that may sound now plays on.
    if busy {
        ensure();
    }
}

/// A view's sounds and sequencers, as it's drawn: taken when they've changed, with the
/// files its sounds play from `files` (by SHA-256, as the app keeps them).
pub fn sync(key: &str, view: &View, files: &HashMap<String, String>) {
    let e = engine();
    let wanted = {
        let Ok(mut m) = e.mixer.lock() else {
            return;
        };
        let had = m.decks.get(key).map(|d| d.sum);
        // A view whose script stopped sounds no more; one that never had sounds has no
        // deck to keep.
        if view.stopped.is_some()
            || (had.is_none() && view.sounds.is_empty() && view.seqs.is_empty())
        {
            m.forget(key);
            return;
        }
        if had != Some(view.sound_sum) {
            m.set(key, &view.sounds, &view.seqs);
            if let Some(d) = m.decks.get_mut(key) {
                d.sum = view.sound_sum;
            }
        }
        m.files_missing(key)
    };
    for sha in wanted {
        if let Some(path) = files.get(&sha) {
            decode(&sha, PathBuf::from(path));
        }
    }
    regate();
}

/// Decodes a file off the UI thread, for every view that wants it: one at a time, and
/// one that can't be decoded isn't tried again.
fn decode(sha: &str, path: PathBuf) {
    static TRIED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let tried = TRIED.get_or_init(Mutex::default);
    if !tried.lock().is_ok_and(|mut t| t.insert(sha.to_string())) {
        return;
    }
    let sha = sha.to_string();
    let _ = std::thread::Builder::new()
        .name("loom-weft-decode".into())
        .spawn(move || {
            let Some(s) = decode_file(&path, SECONDS_MOST) else {
                return;
            };
            if let Ok(mut m) = engine().mixer.lock() {
                m.file_came(&sha, Arc::new(s));
            }
            // Decoded, it may be wanted again: a view drawn later, or drawn again.
            if let Ok(mut t) = tried.lock() {
                t.remove(&sha);
            }
        });
}

/// The step each of the view's sequencers plays as it's heard now, and whether
/// anything of the view's plays while the stream does, which draws it again next frame.
pub fn heads(key: &str) -> (Vec<(String, usize)>, bool) {
    let e = engine();
    let running = e.running.load(Ordering::SeqCst);
    let clock = e.clock.lock().ok().and_then(|c| *c);
    let Ok(m) = e.mixer.lock() else {
        return (Vec::new(), false);
    };
    let going = running && m.going(key);
    let Some(c) = clock else {
        return (Vec::new(), going);
    };
    (m.heads(key, c.heard(Instant::now())), going)
}

/// The person pressed in the view: from now on it may sound here.
pub fn pressed(key: &str) {
    let fresh = GATE.with(|g| g.borrow_mut().pressed.insert(key.to_string()));
    if fresh {
        regate();
    }
}

/// A press's own sound (`fx.sound`): at once, here.
pub fn press(key: &str, sound: &str) {
    pressed(key);
    if let Ok(mut m) = engine().mixer.lock() {
        m.play(key, sound, 1.0, 0.0, 0);
    }
    ensure();
}

/// A sound's or a video's file in the view `key` plays, or goes on, as media node
/// `node`, at `gain` (0 for a muted video), from `from` seconds the first time. Heard
/// only as the view may sound; it moves only while the view is on screen.
pub fn media_play(
    key: &str,
    node: &str,
    path: &Path,
    looped: bool,
    from: f64,
    gain: f32,
    video: bool,
) {
    if let Ok(mut m) = engine().mixer.lock() {
        m.media_play(key, node, path, looped, from, gain, video);
    }
    regate();
    ensure();
}

/// The media node pauses where it is.
pub fn media_pause(key: &str, node: &str) {
    if let Ok(mut m) = engine().mixer.lock() {
        m.media_pause(key, node);
    }
}

/// The media node is no longer drawn: its file stops, and its decoding with it.
pub fn media_stop(key: &str, node: &str) {
    if let Ok(mut m) = engine().mixer.lock() {
        m.media_stop(key, node);
    }
}

/// The person scrubbed the media node to `secs`.
pub fn media_seek(key: &str, node: &str, secs: f64) {
    if let Ok(mut m) = engine().mixer.lock() {
        m.media_seek(key, node, secs);
    }
}

/// How loud the media node plays: 0 while its video is muted.
pub fn media_gain(key: &str, node: &str, gain: f32) {
    if let Ok(mut m) = engine().mixer.lock() {
        m.media_gain(key, node, gain);
    }
}

/// Where the media node is, in seconds, whether it plays and whether it ended; none
/// before it first played.
pub fn media_at(key: &str, node: &str) -> Option<(f64, bool, bool)> {
    engine().mixer.lock().ok()?.media_at(key, node)
}

/// Whether the view is on screen in a window that's shown: its players move only then.
pub fn shown(key: &str) -> bool {
    GATE.with(|g| {
        let g = g.borrow();
        !g.hidden && g.on_screen.contains(key)
    })
}

/// `view.sound` from the instance: the view's logic played or stopped a sound.
pub fn delta(f: &Value) {
    let s = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or_default();
    let n = |k: &str, or: f64| f.get(k).and_then(Value::as_f64).unwrap_or(or);
    let key = key(s("message"), s("view"));
    if s("op") == "stop" {
        if let Ok(mut m) = engine().mixer.lock() {
            m.stop(&key, s("sound"));
        }
        return;
    }
    let open = GATE.with(|g| may_sound(&g.borrow(), &key));
    if !open {
        return;
    }
    if let Ok(mut m) = engine().mixer.lock() {
        let at = (n("at", 0.0) / 1000.0 * f64::from(m.rate)).max(0.0) as u64;
        m.play(
            &key,
            s("sound"),
            n("volume", 1.0) as f32,
            n("pitch", 0.0) as f32,
            at,
        );
    }
    ensure();
}

/// A view drawn in this frame.
pub fn seen(key: &str) {
    GATE.with(|g| {
        g.borrow_mut().seen.insert(key.to_string());
    });
}

/// A frame starts: the views drawn in the last one are the ones on screen, and those
/// not drawn for `AWAY` are let go, their samples with them.
pub fn frame() {
    let (changed, gone) = GATE.with(|g| {
        let mut g = g.borrow_mut();
        let seen = std::mem::take(&mut g.seen);
        let changed = seen != g.on_screen;
        if changed {
            let now = Instant::now();
            let left: Vec<String> = g.on_screen.difference(&seen).cloned().collect();
            for k in left {
                g.away.insert(k, now);
            }
            for k in &seen {
                g.away.remove(k);
            }
        }
        g.on_screen = seen;
        let gone: Vec<String> = g
            .away
            .iter()
            .filter(|(_, since)| since.elapsed() >= AWAY)
            .map(|(k, _)| k.clone())
            .collect();
        for k in &gone {
            g.away.remove(k);
        }
        (changed, gone)
    });
    if !gone.is_empty() {
        if let Ok(mut m) = engine().mixer.lock() {
            for k in &gone {
                m.forget(k);
            }
        }
    }
    if changed {
        regate();
    }
}

/// Whether the window is hidden, in the tray or minimised: nothing sounds while it is.
pub fn hidden(hidden: bool) {
    let changed = GATE.with(|g| std::mem::replace(&mut g.borrow_mut().hidden, hidden) != hidden);
    if changed {
        regate();
    }
}

/// Views can play sound, and loom's volume (Settings › Sounds).
pub fn prefs(views: bool, volume: f32) {
    let changed = GATE.with(|g| {
        let mut g = g.borrow_mut();
        let changed = g.off == views || g.volume != Some(volume);
        g.off = !views;
        g.volume = Some(volume);
        changed
    });
    if changed {
        regate();
    }
}

/// Mutes views here, or lets them sound again: the chat header's chip, and Mute in a
/// view's menu.
pub fn mute(keys: &[String], muted: bool) {
    GATE.with(|g| {
        let mut g = g.borrow_mut();
        for key in keys {
            if muted {
                g.muted.insert(key.clone());
            } else {
                g.muted.remove(key);
            }
        }
    });
    regate();
}

/// Whether the person muted the view `key` here, for its menu's Mute or Unmute.
pub fn muted(key: &str) -> bool {
    GATE.with(|g| g.borrow().muted.contains(key))
}

/// What of a chat's views plays, for the header's chip.
#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    /// The views that play, which the person pressed in here, by key.
    pub keys: Vec<String>,
    /// Whether the person muted every one of them.
    pub muted: bool,
    /// How loud they are now, four ways, 0 to 1.
    pub meter: [f32; 4],
}

/// What plays of the views in the messages `in_chat` says are the chat's: none while
/// nothing does, or views can't play sound.
pub fn playing(in_chat: impl Fn(&str) -> bool) -> Option<Playing> {
    let (pressed, muted) = GATE.with(|g| {
        let g = g.borrow();
        if g.off {
            return (HashSet::new(), HashSet::new());
        }
        (g.pressed.clone(), g.muted.clone())
    });
    if pressed.is_empty() {
        return None;
    }
    let m = engine().mixer.lock().ok()?;
    let mut keys: Vec<String> = m
        .keys()
        .filter(|k| pressed.contains(*k) && m.going(k))
        .filter(|k| {
            k.split_once('\u{1f}')
                .is_some_and(|(message, _)| in_chat(message))
        })
        .cloned()
        .collect();
    if keys.is_empty() {
        return None;
    }
    keys.sort();
    let mut meter = [0.0f32; 4];
    for k in &keys {
        for (a, b) in meter.iter_mut().zip(m.meter(k)) {
            *a = a.max(b);
        }
    }
    Some(Playing {
        muted: keys.iter().all(|k| muted.contains(k)),
        keys,
        meter,
    })
}

/// Whether the stream is open, or anything may be heard: the window looks each quarter
/// second whether it's hidden while it is, and draws again once it closes.
pub fn busy() -> bool {
    let e = engine();
    e.running.load(Ordering::SeqCst) || e.mixer.lock().map(|m| m.busy()).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::super::sound::{seqs, sounds, Track};
    use super::*;
    use serde_json::json;

    /// Where a step of a bar starts, in frames from the bar's start, with its swing: every
    /// second step is late by `swing` of a step.
    fn onset(step: usize, step_frames: f64, swing: f32) -> f64 {
        step as f64 * step_frames
            + if step % 2 == 1 {
                f64::from(swing) * step_frames
            } else {
                0.0
            }
    }

    /// The kick's pattern in the video: 1, 3, 9 and 11 of sixteen.
    fn beat(swing: f32) -> (HashMap<String, Sound>, Vec<(String, Seq)>) {
        let v = json!({
            "sounds": {"kick": {"src": "drum:kick"}, "hat": {"src": "drum:hat"}},
            "seqs": {"beat": {"bpm": 102, "steps": 16, "swing": swing, "playing": true, "volume": 1, "loop": true,
                "tracks": [{"sound": "kick", "steps": [1,0,1,0, 0,0,0,0, 1,0,1,0, 0,0,0,0]}]}}
        });
        (sounds(v.get("sounds")), seqs(v.get("seqs")))
    }

    #[test]
    fn every_drum_is_carried() {
        for d in [
            "kick", "snare", "hat", "openhat", "clap", "rim", "tom", "cowbell", "shaker", "crash",
        ] {
            let s = read_wav(drum_wav(d).unwrap()).unwrap();
            assert_eq!((s.rate, s.channels), (44100.0, 1));
            assert!(s.frames() > 1000, "{d}");
        }
        assert!(drum_wav("cymbal").is_none());
    }

    /// Two bars at 102 bpm with swing, played offline: each step starts on the frame it
    /// should, and the kick's first sound is at that frame.
    #[test]
    fn a_sequencer_plays_to_the_sample() {
        let rate = 48000.0;
        let swing = 0.2;
        let (s, q) = beat(swing);
        let mut m = Mixer::new(rate);
        m.set("v", &s, &q);
        m.open("v", true);
        // Already open, at full volume, so the first hit isn't eased in.
        m.decks.get_mut("v").unwrap().gain = 1.0;
        let step = 240.0 / 102.0 / 16.0 * f64::from(rate);
        let frames = (step * 32.0).floor() as usize;
        let mut out = vec![0.0; frames * 2];
        // In buffers of 480 frames, as a stream asks.
        let mut heard = Vec::new();
        for chunk in out.chunks_mut(480 * 2) {
            m.render(chunk, 2);
            for (f, k) in &m.decks["v"].runs[0].heads {
                if !heard.contains(&(*f, *k)) {
                    heard.push((*f, *k));
                }
            }
        }
        assert_eq!(heard.len(), 32, "{heard:?}");
        for (i, (f, k)) in heard.iter().enumerate() {
            assert_eq!(*k, i % 16);
            let want = (i / 16) as f64 * 16.0 * step + onset(i % 16, step, swing);
            assert_eq!(*f, want.floor() as u64, "step {i}");
        }
        // The kick lands on 0, 2, 8 and 10 of each bar. The one on 2 has died by 8, and
        // the one on 10 by the next bar: so on 0 and 8, the frame before is silent, and
        // the kick sounds from the frame its step starts on.
        for i in [0usize, 8, 16, 24] {
            let at = heard[i].0 as usize;
            if at > 0 {
                assert_eq!(out[(at - 1) * 2], 0.0, "step {i}");
            }
            assert!(out[at * 2] != 0.0, "step {i}");
        }
        for i in [2usize, 10, 18, 26] {
            let at = heard[i].0 as usize;
            assert!(
                out[at * 2] != 0.0 && (out[at * 2] - out[(at - 1) * 2]).abs() > 1e-4,
                "step {i}"
            );
        }
    }

    #[test]
    fn the_playhead_is_the_step_heard_and_none_once_stopped() {
        let (s, q) = beat(0.0);
        let mut m = Mixer::new(48000.0);
        m.set("v", &s, &q);
        let mut out = vec![0.0; 48000 * 2];
        m.render(&mut out, 2);
        let step = 240.0 / 102.0 / 16.0 * 48000.0;
        assert_eq!(m.heads("v", 0.0), vec![("beat".to_string(), 0)]);
        assert_eq!(m.heads("v", step * 3.5), vec![("beat".to_string(), 3)]);
        // Shut, it keeps its clock all the same, and sounds nothing.
        assert!(out.iter().all(|x| *x == 0.0));
        let mut stopped = q.clone();
        stopped[0].1.playing = false;
        m.set("v", &s, &stopped);
        assert!(m.heads("v", step * 3.5).is_empty());
    }

    #[test]
    fn a_change_plays_from_the_next_step_and_starting_starts_the_bar() {
        let (s, q) = beat(0.0);
        let mut m = Mixer::new(48000.0);
        m.set("v", &s, &q);
        let mut out = vec![0.0; 4800 * 2];
        m.render(&mut out, 2);
        let step = 240.0 / 102.0 / 16.0 * 48000.0;
        let (next, grid) = (m.decks["v"].runs[0].next, m.decks["v"].runs[0].grid);
        // Twice as fast: the step already coming keeps its place, those after it close up.
        let mut faster = q.clone();
        faster[0].1.bpm = 204.0;
        m.set("v", &s, &faster);
        assert_eq!(m.decks["v"].runs[0].next, next);
        assert!((m.decks["v"].runs[0].grid - grid).abs() < 1e-9);
        let mut more = vec![0.0; 48000 * 2];
        m.render(&mut more, 2);
        let heads: Vec<u64> = m.decks["v"].runs[0].heads.iter().map(|h| h.0).collect();
        let gaps: Vec<u64> = heads.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(
            gaps.first()
                .is_some_and(|g| (*g as f64 - step).abs() <= 1.0),
            "{gaps:?}"
        );
        assert!(
            gaps.last()
                .is_some_and(|g| (*g as f64 - step / 2.0).abs() <= 1.0),
            "{gaps:?}"
        );
        // Stopped and started again: the bar starts at the next frame played.
        let mut off = q.clone();
        off[0].1.playing = false;
        m.set("v", &s, &off);
        m.render(&mut out, 2);
        m.set("v", &s, &q);
        let from = m.frame;
        m.render(&mut out, 2);
        assert_eq!(m.decks["v"].runs[0].heads.front(), Some(&(from, 0)));
    }

    /// One that doesn't loop plays its bar once each time the view starts it, however
    /// else the view changes meanwhile.
    #[test]
    fn a_sequencer_that_doesnt_loop_plays_once_a_start() {
        let (s, mut q) = beat(0.0);
        q[0].1.looped = false;
        let mut m = Mixer::new(48000.0);
        m.set("v", &s, &q);
        let mut bar = vec![0.0; 48000 * 3 * 2];
        m.render(&mut bar, 2);
        assert!(!m.decks["v"].runs[0].playing);
        // Another change, still playing: it stays done.
        let mut louder = q.clone();
        louder[0].1.volume = 0.5;
        m.set("v", &s, &louder);
        assert!(!m.decks["v"].runs[0].playing);
        // Stopped and started: it plays again from the bar's start.
        let mut off = louder.clone();
        off[0].1.playing = false;
        m.set("v", &s, &off);
        m.set("v", &s, &louder);
        assert!(m.decks["v"].runs[0].playing && m.decks["v"].runs[0].fresh);
    }

    /// The stream is kept for what may be heard or seen: a view off screen that may not
    /// sound keeps nothing open, however its sequencers play.
    #[test]
    fn only_a_view_on_screen_or_that_may_sound_keeps_the_stream() {
        let (s, q) = beat(0.0);
        let mut m = Mixer::new(48000.0);
        m.set("v", &s, &q);
        assert!(!m.busy());
        m.shown("v", true);
        assert!(m.busy());
        m.shown("v", false);
        m.open("v", true);
        assert!(m.busy());
        m.open("v", false);
        m.play("v", "kick", 1.0, 0.0, 0);
        assert!(!m.busy());
    }

    /// A file's samples stay with its sound when the rest of it changes, and reach every
    /// view that plays it.
    #[test]
    fn a_file_stays_decoded_and_reaches_every_view() {
        let pad = |volume: f32| sounds(Some(&json!({"pad": {"file": "ab12", "volume": volume}})));
        let mut m = Mixer::new(48000.0);
        m.set("a", &pad(1.0), &[]);
        m.set("b", &pad(1.0), &[]);
        assert_eq!(m.files_missing("a"), vec!["ab12".to_string()]);
        let sample = Arc::new(Sample {
            data: vec![0.5; 480],
            channels: 1,
            rate: 48000.0,
        });
        m.file_came("ab12", sample);
        assert!(m.files_missing("a").is_empty() && m.files_missing("b").is_empty());
        m.set("a", &pad(0.4), &[]);
        assert!(m.files_missing("a").is_empty());
    }

    #[test]
    fn a_view_sounds_32_voices_at_most() {
        let (s, _) = beat(0.0);
        let mut m = Mixer::new(48000.0);
        m.set("v", &s, &[]);
        m.open("v", true);
        for _ in 0..40 {
            m.play("v", "kick", 1.0, 0.0, 0);
        }
        assert_eq!(m.decks["v"].voices.len(), VOICES);
        // Shut, a play does nothing.
        m.open("v", false);
        m.play("v", "hat", 1.0, 0.0, 0);
        assert!(m.decks["v"].voices.iter().all(|v| v.sound == "kick"));
    }

    #[test]
    fn a_synth_rings_for_its_envelope_and_glides() {
        let v = json!({"blip": {"synth": {"wave": "square", "freq": 440, "attack": 0.01, "decay": 0.1,
            "sustain": 0, "hold": 0, "release": 0.05, "to": 880, "glide": 0.1}}});
        let s = sounds(Some(&v));
        let mut m = Mixer::new(48000.0);
        m.set("v", &s, &[]);
        m.open("v", true);
        m.decks.get_mut("v").unwrap().gain = 1.0;
        m.play("v", "blip", 1.0, 0.0, 0);
        let mut out = vec![0.0; 48000 * 2];
        m.render(&mut out, 2);
        let rms = |a: usize, b: usize| {
            (out[a * 2..b * 2].iter().map(|x| x * x).sum::<f32>() / (b - a) as f32 * 0.5).sqrt()
        };
        assert!(rms(400, 2400) > 0.2);
        // Its attack, decay and release are 0.16 s: after them, silence.
        assert!(rms(8000, 48000) == 0.0);
        assert!(m.decks["v"].voices.is_empty());
    }

    #[test]
    fn tracks_follow_their_volume_and_pitch() {
        let (s, _) = beat(0.0);
        let mut q = Seq {
            bpm: 120.0,
            steps: 4,
            swing: 0.0,
            playing: true,
            volume: 0.5,
            looped: false,
            tracks: vec![Track {
                sound: "kick".into(),
                steps: vec![1.0, 0.0, 0.0, 0.0],
                volume: 0.5,
                pitch: 12.0,
            }],
        };
        let mut m = Mixer::new(48000.0);
        m.set("v", &s, &[("beat".into(), q.clone())]);
        m.open("v", true);
        let mut out = vec![0.0; 960 * 2];
        m.render(&mut out, 2);
        let v = &m.decks["v"].voices[0];
        assert!((v.gain - 0.25).abs() < 1e-6 && (v.ratio - 2.0).abs() < 1e-9);
        // Not looped: it stops at the bar's end.
        let mut rest = vec![0.0; 96000 * 2];
        m.render(&mut rest, 2);
        assert!(!m.decks["v"].runs[0].playing);
        // Stopped and started again, it plays its bar again.
        q.playing = false;
        m.set("v", &s, &[("beat".into(), q.clone())]);
        q.playing = true;
        m.set("v", &s, &[("beat".into(), q)]);
        assert!(m.decks["v"].runs[0].fresh);
    }

    /// Writes a bar of the gallery's drum machine as the engine plays it, to
    /// LOOM_WEFT_BAR (a WAV): `cargo test weft::audio -- --ignored`.
    #[test]
    #[ignore]
    fn writes_a_bar() {
        let Ok(path) = std::env::var("LOOM_WEFT_BAR") else {
            return;
        };
        let v = json!({
            "sounds": {"kick": {"src": "drum:kick"}, "snare": {"src": "drum:snare"}, "hat": {"src": "drum:hat"}, "clap": {"src": "drum:clap"}},
            "seqs": {"beat": {"bpm": 102, "steps": 16, "swing": 0.12, "playing": true, "volume": 0.9, "loop": true, "tracks": [
                {"sound": "kick", "steps": [1,0,1,0,0,0,0,0,1,0,1,0,0,0,0,0]},
                {"sound": "snare", "steps": [0,0,0,0,1,0,0,0,0,0,0,0,1,0,0,0]},
                {"sound": "hat", "steps": [1,0,1,0,1,0,1,1,1,0,1,0,1,0,1,0]},
                {"sound": "clap", "steps": [0,0,0,0,0,0,0,0,0,0,0,0,1,0,0,0]}]}}
        });
        let mut m = Mixer::new(44100.0);
        m.set("v", &sounds(v.get("sounds")), &seqs(v.get("seqs")));
        m.open("v", true);
        m.decks.get_mut("v").unwrap().gain = 1.0;
        let frames = (240.0 / 102.0 * 44100.0) as usize;
        let mut out = vec![0.0; frames * 2];
        for chunk in out.chunks_mut(441 * 2) {
            m.render(chunk, 2);
        }
        let mut wav = Vec::new();
        let bytes = (out.len() * 2) as u32;
        wav.extend(b"RIFF");
        wav.extend((36 + bytes).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(44100u32.to_le_bytes());
        wav.extend((44100u32 * 4).to_le_bytes());
        wav.extend(4u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(bytes.to_le_bytes());
        for s in out {
            wav.extend(((s * 32767.0) as i16).to_le_bytes());
        }
        std::fs::write(path, wav).unwrap();
    }

    /// The gallery's sample media (design/weft/media).
    fn media(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../design/weft/media")
            .join(name)
    }

    /// `secs` of the mixer, in buffers of 10 ms, each once the file's decoding is ahead
    /// of it; how loud it was at its loudest.
    fn play_for(m: &mut Mixer, secs: f32, key: &str, node: &str) -> f32 {
        let n = (m.rate * 0.01) as usize;
        let mut out = vec![0.0; n * 2];
        let mut loudest = 0.0f32;
        for _ in 0..(secs * 100.0).round() as usize {
            for _ in 0..400 {
                let t = &m.decks[key].media[node];
                let have = t.st.queue.lock().unwrap().len();
                if have >= n * 4 || t.st.ended.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            m.render(&mut out, 2);
            loudest = out.iter().fold(loudest, |a, s| a.max(s.abs()));
        }
        loudest
    }

    /// A sound's file moves only while its view is on screen, holds where it's paused,
    /// goes where it's sent, and moves on silently while a video's sound is off.
    #[test]
    fn a_file_plays_while_its_view_is_on_screen() {
        let mut m = Mixer::new(48000.0);
        m.media_play("v", "n1", &media("tune.m4a"), false, 0.0, 1.0, false);
        m.open("v", true);
        play_for(&mut m, 0.2, "v", "n1");
        let (at, playing, ended) = m.media_at("v", "n1").unwrap();
        assert!(at < 0.001 && playing && !ended, "off screen it holds: {at}");
        m.shown("v", true);
        let loud = play_for(&mut m, 0.5, "v", "n1");
        let at = m.media_at("v", "n1").unwrap().0;
        assert!((at - 0.5).abs() < 0.03, "{at}");
        assert!(loud > 0.05, "{loud}");
        m.media_pause("v", "n1");
        play_for(&mut m, 0.2, "v", "n1");
        let held = m.media_at("v", "n1").unwrap();
        assert!(!held.1 && held.0 - at < 0.02, "{held:?}");
        m.media_seek("v", "n1", 2.0);
        assert!((m.media_at("v", "n1").unwrap().0 - 2.0).abs() < 0.001);
        // Once its decoding has taken the seek: what was decoded before it is gone.
        for _ in 0..400 {
            if m.decks["v"].media["n1"].st.seek.lock().unwrap().is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        // Muted: it moves on, and nothing's heard once it has faded.
        m.media_gain("v", "n1", 0.0);
        m.media_play("v", "n1", &media("tune.m4a"), false, 0.0, 0.0, false);
        play_for(&mut m, 0.05, "v", "n1");
        let from = m.media_at("v", "n1").unwrap().0;
        let quiet = play_for(&mut m, 0.3, "v", "n1");
        let at = m.media_at("v", "n1").unwrap().0;
        assert!(from >= 2.0 && at - from > 0.28, "{from} to {at}");
        assert!(quiet < 0.001, "{quiet}");
        m.media_stop("v", "n1");
        assert!(m.media_at("v", "n1").is_none());
    }

    /// A file that comes round counts from its start again, and one that doesn't ends.
    #[test]
    fn a_file_comes_round_or_ends() {
        let mut m = Mixer::new(48000.0);
        let secs = decode::open(&media("tune.m4a")).unwrap().look(0.05).0;
        m.media_play("v", "a", &media("tune.m4a"), true, secs - 0.2, 1.0, false);
        m.media_play("v", "b", &media("tune.m4a"), false, secs - 0.2, 1.0, false);
        m.shown("v", true);
        // Each as its decoding keeps up. A seek lands up to half a second early.
        play_for(&mut m, 0.6, "v", "b");
        play_for(&mut m, 0.6, "v", "a");
        let a = m.media_at("v", "a").unwrap();
        assert!(a.0 < 1.0 && a.1 && !a.2, "{a:?}");
        let b = m.media_at("v", "b").unwrap();
        assert!(b.2 && !b.1, "{b:?}");
        // Ended, it keeps nothing playing.
        m.media_stop("v", "a");
        assert!(!m.busy());
    }

    /// A file that comes round goes on counting from its start, its clock moving all
    /// the way round, and what's heard stays a sound; a video's file too.
    #[test]
    fn a_file_keeps_time_as_it_comes_round() {
        for name in ["tune.m4a", "voss.mp4"] {
            let mut m = Mixer::new(48000.0);
            let secs = decode::open(&media(name)).unwrap().look(0.05).0;
            m.media_play("v", "a", &media(name), true, secs - 2.5, 0.5, false);
            m.open("v", true);
            m.shown("v", true);
            play_for(&mut m, 1.5, "v", "a");
            let before = m.media_at("v", "a").unwrap().0;
            assert!(
                before > secs - 1.6 && before < secs - 0.9,
                "{name}: {before} of {secs}"
            );
            // Round, and on from its start.
            let loud = play_for(&mut m, 2.0, "v", "a");
            let after = m.media_at("v", "a").unwrap().0;
            let want = before + 2.0 - secs;
            assert!((after - want).abs() < 0.05, "{name}: {after}, not {want}");
            assert!(loud.is_finite() && loud > 0.01, "{name}: {loud}");
        }
    }

    /// A sound loom can't decode ends at once, and keeps nothing playing; a video's file
    /// without sound plays silence, for its clock.
    #[test]
    fn a_file_without_sound_ends_or_keeps_time() {
        let path =
            std::env::temp_dir().join(format!("loom-weft-nosound-{}.m4a", std::process::id()));
        std::fs::write(&path, b"not a sound").unwrap();
        let mut m = Mixer::new(48000.0);
        m.media_play("v", "a", &path, false, 0.0, 1.0, false);
        m.media_play("v", "b", &path, false, 0.0, 1.0, true);
        m.shown("v", true);
        play_for(&mut m, 0.3, "v", "a");
        let a = m.media_at("v", "a").unwrap();
        assert!(a.2 && !a.1, "{a:?}");
        play_for(&mut m, 0.3, "v", "b");
        let b = m.media_at("v", "b").unwrap();
        assert!(b.1 && !b.2 && b.0 > 0.2, "{b:?}");
        m.media_stop("v", "b");
        assert!(!m.busy());
        let _ = std::fs::remove_file(&path);
    }
}
