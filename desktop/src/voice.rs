//! The mic and the speaker for loom's voice (docs/voice.md, "Voice"). The app only records
//! and plays: what the mic hears goes to the core as 16-bit PCM about every 100 ms
//! (`voice.audio`), which hears it with the engine the person picked, and the speech
//! the core writes (`core.speak`) is played here. The core decides everything else.
//! It records from the mic picked on Settings › Voice, or the system's default.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// One of the system's inputs: cpal's id for it, which stays the same across restarts
/// and is kept in prefs.json, and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Input {
    pub id: String,
    pub name: String,
}

/// The system's inputs as they are now: the default's name, and each input.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inputs {
    pub default: Option<String>,
    pub all: Vec<Input>,
}

impl Inputs {
    /// Whether the input `id` is plugged in.
    pub fn has(&self, id: &str) -> bool {
        self.all.iter().any(|i| i.id == id)
    }

    /// The name of the mic loom records from with `picked`: the picked one while it's
    /// plugged in, otherwise the default's.
    pub fn in_use(&self, picked: Option<&Input>) -> Option<String> {
        match picked {
            Some(i) if self.has(&i.id) => Some(i.name.clone()),
            _ => self.default.clone(),
        }
    }
}

fn input_name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|d| d.name().to_string())
}

/// The system's inputs. It can take a moment, so it's called on a thread of its own.
pub fn inputs() -> Inputs {
    let host = cpal::default_host();
    let default = host.default_input_device().as_ref().and_then(input_name);
    let all = host
        .input_devices()
        .map(|ds| {
            ds.filter_map(|d| {
                Some(Input {
                    id: d.id().ok()?.to_string(),
                    name: input_name(&d)?,
                })
            })
            .collect()
        })
        .unwrap_or_default();
    Inputs { default, all }
}

/// The inputs, listed on a thread of their own, out of what it gives once they're there.
pub fn list_inputs() -> Receiver<Inputs> {
    let (to, from) = channel();
    let _ = std::thread::Builder::new()
        .name("loom-inputs".into())
        .spawn(move || {
            let _ = to.send(inputs());
            crate::wake::wake();
        });
    from
}

/// How loud a piece of 16-bit PCM is, from 0 for silence to 1, by its RMS from -60 dBFS
/// to 0: what Settings › Voice's meter shows.
pub fn level(pcm: &[u8]) -> f32 {
    let n = pcm.len() / 2;
    if n == 0 {
        return 0.0;
    }
    let sum: f64 = pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f64::from(i16::from_le_bytes(*b)).powi(2))
        .sum();
    let rms = (sum / n as f64).sqrt() / 32768.0;
    if rms <= 0.0 {
        return 0.0;
    }
    ((20.0 * rms.log10() + 60.0) / 60.0).clamp(0.0, 1.0) as f32
}

/// How long the mic waits before it tries again while the device is busy: another app,
/// or loom's own meter letting it go, can hold it for a moment. Three more tries, under
/// a second in all, since the click waits for them.
const BUSY_WAITS: [Duration; 3] = [
    Duration::from_millis(100),
    Duration::from_millis(200),
    Duration::from_millis(400),
];

/// How long dropping a Mic waits for its stream to close, so the next one can open the
/// device.
const LET_GO: Duration = Duration::from_millis(500);

/// The ALSA devices that reach the sound server, PipeWire's or PulseAudio's, which shares
/// the mic with every app. With no mic picked, loom records through the first of them
/// that's there, and through ALSA's `default` after them, which on some systems is the
/// card itself, and a card takes one app at a time (#748).
#[cfg(target_os = "linux")]
const SHARED: &[&str] = &["alsa:pipewire", "alsa:pulse"];
#[cfg(not(target_os = "linux"))]
const SHARED: &[&str] = &[];

/// Where the mic is opened from: the device picked, one of the sound server's, or
/// cpal's default.
#[derive(Debug, PartialEq, Eq)]
enum Way<D> {
    Picked(D),
    Shared(D),
    Default,
}

/// The ways to open the mic, in the order they're tried, and whether the picked one
/// wasn't there. `find` gives the input with an id while it's plugged in. A picked mic
/// is the only way while it's there; otherwise the `shared` ones that are there, then
/// the default.
fn ways<D>(
    picked: Option<&str>,
    shared: &[&str],
    find: impl Fn(&str) -> Option<D>,
) -> (Vec<Way<D>>, bool) {
    if let Some(d) = picked.and_then(&find) {
        return (vec![Way::Picked(d)], false);
    }
    let mut out: Vec<Way<D>> = shared
        .iter()
        .filter_map(|id| find(id))
        .map(Way::Shared)
        .collect();
    out.push(Way::Default);
    (out, picked.is_some())
}

/// Opens the first of `ways` that opens. While one of them was busy, all of them are
/// tried again after each of `waits`; otherwise, or once the waits are over, it gives
/// the error to say: a busy one's, or the last one's.
fn first_open<W, T, E>(
    ways: &[W],
    waits: &[Duration],
    mut open: impl FnMut(&W) -> Result<T, E>,
    is_busy: impl Fn(&E) -> bool,
    mut wait: impl FnMut(Duration),
) -> Result<T, E> {
    let mut waits = waits.iter();
    loop {
        let mut busy = None;
        let mut last = None;
        for w in ways {
            match open(w) {
                Ok(t) => return Ok(t),
                Err(e) if is_busy(&e) => busy = Some(e),
                Err(e) => last = Some(e),
            }
        }
        match (busy, waits.next()) {
            (Some(_), Some(&w)) => wait(w),
            (Some(e), None) => return Err(e),
            (None, _) => return Err(last.expect("there's always a way to open the mic")),
        }
    }
}

/// Why the mic didn't open, in words, and whether it was busy, which is worth another try.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    pub busy: bool,
    pub said: String,
}

fn failed_from(kind: cpal::ErrorKind, msg: &str) -> Failed {
    if kind == cpal::ErrorKind::DeviceNotAvailable || msg.contains("560947818") {
        return Failed::said("There's no mic.");
    }
    if kind == cpal::ErrorKind::DeviceBusy {
        return Failed {
            busy: true,
            said: "The mic is busy. Another app may be using it.".into(),
        };
    }
    Failed::said(format!("The mic didn't start: {msg}"))
}

impl From<cpal::Error> for Failed {
    fn from(e: cpal::Error) -> Self {
        let msg = e.to_string();
        failed_from(e.kind(), &msg)
    }
}

impl Failed {
    fn said(said: impl Into<String>) -> Self {
        Failed {
            busy: false,
            said: said.into(),
        }
    }
}

/// Opens `device` and starts it, its pieces going to `to`: the stream, its rate and its
/// channels.
fn open(device: &cpal::Device, to: Sender<Vec<u8>>) -> Result<(cpal::Stream, u32, u16), Failed> {
    let config = device.default_input_config()?;
    let rate = config.sample_rate();
    let channels = config.channels();
    let bytes = (rate as usize / 10) * channels as usize * 2;
    let mut gather = Gather {
        piece: Vec::with_capacity(bytes),
        bytes,
        to,
    };
    let on_error = |e| eprintln!("loom: the mic: {e}");
    let stream = match config.sample_format() {
        cpal::SampleFormat::I16 => device.build_input_stream(
            config.into(),
            move |data: &[i16], _: &_| gather.take(data.iter().copied()),
            on_error,
            None,
        ),
        cpal::SampleFormat::U16 => device.build_input_stream(
            config.into(),
            move |data: &[u16], _: &_| gather.take(data.iter().map(|&s| (s as i32 - 32768) as i16)),
            on_error,
            None,
        ),
        cpal::SampleFormat::I32 => device.build_input_stream(
            config.into(),
            move |data: &[i32], _: &_| gather.take(data.iter().map(|&s| (s >> 16) as i16)),
            on_error,
            None,
        ),
        cpal::SampleFormat::F32 => device.build_input_stream(
            config.into(),
            move |data: &[f32], _: &_| gather.take(data.iter().map(|&s| f32_to_i16(s))),
            on_error,
            None,
        ),
        other => {
            return Err(Failed::said(format!(
                "The mic gives {other} samples, which loom can't read."
            )))
        }
    }?;
    stream.play()?;
    Ok((stream, rate, channels))
}

/// The mic while it records: what it heard comes out of `chunks`, each 16-bit
/// little-endian PCM at `rate`, `channels` interleaved. Dropping it stops it, and waits
/// a moment for the device to close, so the next mic can open it.
pub struct Mic {
    stop: Sender<()>,
    /// Ends once the stream's thread has closed it.
    closed: Receiver<()>,
    pub chunks: Receiver<Vec<u8>>,
    pub rate: u32,
    pub channels: u16,
    /// The mic's name.
    pub name: String,
    /// Whether the mic picked wasn't plugged in, so this is the default.
    pub fell_back: bool,
}

/// Samples as 16-bit little-endian bytes, from any of the mic's formats.
fn push_i16(out: &mut Vec<u8>, s: i16) {
    out.extend_from_slice(&s.to_le_bytes());
}

fn f32_to_i16(x: f32) -> i16 {
    (x.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Gathers what the mic hears into pieces of about 100 ms, each sent as it fills.
struct Gather {
    piece: Vec<u8>,
    bytes: usize,
    to: Sender<Vec<u8>>,
}

impl Gather {
    fn take(&mut self, more: impl Iterator<Item = i16>) {
        for s in more {
            push_i16(&mut self.piece, s);
        }
        if self.piece.len() >= self.bytes {
            let _ = self.to.send(std::mem::take(&mut self.piece));
            crate::wake::wake();
        }
    }
}

impl Drop for Gather {
    fn drop(&mut self) {
        if !self.piece.is_empty() {
            let _ = self.to.send(std::mem::take(&mut self.piece));
            crate::wake::wake();
        }
    }
}

impl Mic {
    /// Starts the mic `picked` (an `Input`'s id), or the default with none or while
    /// that one isn't plugged in, or says why it can't. The default goes through the
    /// sound server on Linux, and a busy device is tried again for under a second.
    pub fn start(picked: Option<&str>) -> Result<Mic, Failed> {
        let picked = picked.map(String::from);
        let (stop, stopped) = channel::<()>();
        let (closing, closed) = channel::<()>();
        let (to, chunks) = channel::<Vec<u8>>();
        type Opened = (u32, u16, String, bool);
        let (said, opened) = channel::<Result<Opened, Failed>>();
        // The stream stays on a thread of its own, which owns it until it's stopped.
        std::thread::Builder::new()
            .name("loom-mic".into())
            .spawn(move || {
                let host = cpal::default_host();
                let find = |id: &str| {
                    id.parse::<cpal::DeviceId>()
                        .ok()
                        .and_then(|id| host.device_by_id(&id))
                        .filter(DeviceTrait::supports_input)
                };
                let (ways, fell_back) = ways(picked.as_deref(), SHARED, find);
                let default = || host.default_input_device();
                let started = first_open(
                    &ways,
                    &BUSY_WAITS,
                    |way| {
                        // The default's name, through the sound server too, as the
                        // server records from the system's default.
                        let (device, name) = match way {
                            Way::Picked(d) => (d.clone(), input_name(d)),
                            Way::Shared(d) => (d.clone(), default().as_ref().and_then(input_name)),
                            Way::Default => {
                                let d = default().ok_or_else(|| Failed::said("There's no mic."))?;
                                let name = input_name(&d);
                                (d, name)
                            }
                        };
                        let (stream, rate, channels) = open(&device, to.clone())?;
                        Ok((stream, rate, channels, name.unwrap_or_else(|| "Mic".into())))
                    },
                    |f: &Failed| f.busy,
                    std::thread::sleep,
                );
                // Only the stream's own sender is left, so `chunks` ends with it.
                drop(to);
                let (stream, rate, channels, name) = match started {
                    Ok(s) => s,
                    Err(f) => {
                        let _ = said.send(Err(f));
                        return;
                    }
                };
                let _ = said.send(Ok((rate, channels, name, fell_back)));
                // Until it's stopped, or the Mic is dropped.
                let _ = stopped.recv();
                drop(stream);
                drop(closing);
            })
            .map_err(|e| Failed::said(format!("The mic didn't start: {e}")))?;
        let (rate, channels, name, fell_back) = opened
            .recv()
            .map_err(|_| Failed::said("The mic didn't start."))??;
        Ok(Mic {
            stop,
            closed,
            chunks,
            rate,
            channels,
            name,
            fell_back,
        })
    }

    /// The `voice.audio` frames for what the mic heard since the last call.
    pub fn frames(&self) -> Vec<serde_json::Value> {
        self.frames_with_levels().0
    }

    /// The `voice.audio` frames and ~50 ms RMS levels for the composer's waveform.
    pub fn frames_with_levels(&self) -> (Vec<serde_json::Value>, Vec<f32>) {
        use base64::Engine;
        let mut frames = Vec::new();
        let mut levels = Vec::new();
        for pcm in self.chunks.try_iter() {
            let mid = (pcm.len() / 4) * 2;
            if mid > 0 && mid < pcm.len() {
                levels.push(level(&pcm[..mid]));
                levels.push(level(&pcm[mid..]));
            } else {
                levels.push(level(&pcm));
            }
            frames.push(serde_json::json!({
                "t": "voice.audio",
                "pcm": base64::engine::general_purpose::STANDARD.encode(pcm),
                "rate": self.rate,
                "channels": self.channels,
            }));
        }
        (frames, levels)
    }

    /// Stops the mic, and gives the last of what it heard.
    pub fn stop(self) -> Vec<serde_json::Value> {
        let _ = self.stop.send(());
        // The stream's thread drops its gatherer, which sends the rest, once it ends.
        let mut out = Vec::new();
        while let Ok(pcm) = self
            .chunks
            .recv_timeout(std::time::Duration::from_millis(300))
        {
            use base64::Engine;
            out.push(serde_json::json!({
                "t": "voice.audio",
                "pcm": base64::engine::general_purpose::STANDARD.encode(pcm),
                "rate": self.rate,
                "channels": self.channels,
            }));
        }
        out
    }
}

impl Drop for Mic {
    /// Stops the stream and waits, for `LET_GO` at most, until its thread has closed the
    /// device, so a mic started next, such as dictation's after the meter's, finds it free.
    fn drop(&mut self) {
        let _ = self.stop.send(());
        let _ = self.closed.recv_timeout(LET_GO);
    }
}

/// Plays speech the core wrote (`core.speak`), in place of what's playing.
pub fn speak(file: &str) {
    match std::fs::read(file) {
        Ok(wav) => crate::sound::play_speech(wav),
        Err(e) => eprintln!("loom: can't read {file}: {e}"),
    }
}

/// Stops the speech playing.
pub fn hush() {
    crate::sound::stop_speech();
}

#[cfg(test)]
mod tests {
    use super::{
        f32_to_i16, first_open, level, ways, Failed, Gather, Input, Inputs, Way, BUSY_WAITS,
    };
    use std::time::Duration;

    const LINUX: &[&str] = &["alsa:pipewire", "alsa:pulse"];

    /// A `find` over the inputs `there`.
    fn among<'a>(there: &'a [&'a str]) -> impl Fn(&str) -> Option<String> + 'a {
        move |id| there.contains(&id).then(|| id.to_string())
    }

    #[test]
    fn the_default_goes_through_the_sound_server_first() {
        let there = ["alsa:hw:CARD=0,DEV=0", "alsa:pulse", "alsa:pipewire"];
        let (w, fell_back) = ways(None, LINUX, among(&there));
        assert_eq!(
            w,
            vec![
                Way::Shared("alsa:pipewire".to_string()),
                Way::Shared("alsa:pulse".to_string()),
                Way::Default
            ]
        );
        assert!(!fell_back);
        // Only the ones that are there, and the default always last.
        let (w, _) = ways(None, LINUX, among(&["alsa:pulse"]));
        assert_eq!(w, vec![Way::Shared("alsa:pulse".to_string()), Way::Default]);
        let (w, _) = ways(None, LINUX, among(&[]));
        assert_eq!(w, vec![Way::Default]);
        // Elsewhere the default is the system's own.
        let (w, _) = ways(None, &[], among(&there));
        assert_eq!(w, vec![Way::Default]);
    }

    #[test]
    fn a_picked_mic_is_the_only_way_while_it_is_there() {
        let there = ["alsa:hw:CARD=1,DEV=0", "alsa:pipewire"];
        let (w, fell_back) = ways(Some("alsa:hw:CARD=1,DEV=0"), LINUX, among(&there));
        assert_eq!(w, vec![Way::Picked("alsa:hw:CARD=1,DEV=0".to_string())]);
        assert!(!fell_back);
        // Unplugged: the default, through the sound server, and it says it fell back.
        let (w, fell_back) = ways(Some("alsa:hw:CARD=2,DEV=0"), LINUX, among(&there));
        assert_eq!(
            w,
            vec![Way::Shared("alsa:pipewire".to_string()), Way::Default]
        );
        assert!(fell_back);
    }

    #[test]
    fn only_a_busy_mic_is_worth_another_try() {
        let busy = Failed::from(cpal::Error::from(cpal::ErrorKind::DeviceBusy));
        assert!(busy.busy);
        assert_eq!(busy.said, "The mic is busy. Another app may be using it.");
        for kind in [
            cpal::ErrorKind::DeviceNotAvailable,
            cpal::ErrorKind::PermissionDenied,
            cpal::ErrorKind::UnsupportedConfig,
        ] {
            assert!(!Failed::from(cpal::Error::from(kind)).busy, "{kind:?}");
        }
        assert!(!Failed::said("There's no mic.").busy);
    }

    #[test]
    fn a_busy_mic_is_tried_again_for_under_a_second() {
        assert!(BUSY_WAITS.iter().sum::<Duration>() < Duration::from_secs(1));
        // Busy twice, then free.
        let mut tries = 0;
        let mut waited = Vec::new();
        let got = first_open(
            &["default"],
            &BUSY_WAITS,
            |_| {
                tries += 1;
                if tries < 3 {
                    Err("busy")
                } else {
                    Ok(tries)
                }
            },
            |e| *e == "busy",
            |d| waited.push(d),
        );
        assert_eq!(got, Ok(3));
        assert_eq!(waited, BUSY_WAITS[..2].to_vec());
        // Busy every time: each wait, then the busy error.
        let mut tries = 0;
        let mut waited = Vec::new();
        let got: Result<(), _> = first_open(
            &["default"],
            &BUSY_WAITS,
            |_| {
                tries += 1;
                Err("busy")
            },
            |e| *e == "busy",
            |d| waited.push(d),
        );
        assert_eq!(got, Err("busy"));
        assert_eq!(tries, 1 + BUSY_WAITS.len());
        assert_eq!(waited, BUSY_WAITS.to_vec());
    }

    #[test]
    fn a_mic_that_fails_otherwise_says_so_at_once() {
        let mut tries = 0;
        let mut waited = 0;
        let got: Result<(), _> = first_open(
            &["pipewire", "default"],
            &BUSY_WAITS,
            |w| {
                tries += 1;
                Err(format!("{w} is gone"))
            },
            |e: &String| e.contains("busy"),
            |_| waited += 1,
        );
        // The last way's error, with no wait.
        assert_eq!(got, Err("default is gone".to_string()));
        assert_eq!((tries, waited), (2, 0));
    }

    #[test]
    fn the_next_way_is_tried_before_waiting() {
        // The sound server isn't running, and the default is busy once.
        let mut opened = Vec::new();
        let mut busy_once = true;
        let got = first_open(
            &["pipewire", "default"],
            &BUSY_WAITS,
            |w| {
                opened.push(*w);
                match *w {
                    "pipewire" => Err("refused"),
                    _ if std::mem::take(&mut busy_once) => Err("busy"),
                    w => Ok(w),
                }
            },
            |e| *e == "busy",
            |_| {},
        );
        assert_eq!(got, Ok("default"));
        assert_eq!(opened, ["pipewire", "default", "pipewire", "default"]);
        // Busy beats a plain failure in what's said.
        let got: Result<(), _> = first_open(
            &["pipewire", "default"],
            &[],
            |w| Err(if *w == "pipewire" { "busy" } else { "gone" }),
            |e| *e == "busy",
            |_| {},
        );
        assert_eq!(got, Err("busy"));
    }

    #[test]
    fn the_meter_reads_by_loudness() {
        assert_eq!(level(&[]), 0.0);
        assert_eq!(level(&[0, 0, 0, 0]), 0.0);
        let full: Vec<u8> = [32767i16, -32767]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        assert!(level(&full) > 0.99);
        // -30 dBFS is halfway.
        let s = (32768.0 * 10f64.powf(-1.5)).round() as i16;
        let half: Vec<u8> = [s, -s].iter().flat_map(|s| s.to_le_bytes()).collect();
        assert!((level(&half) - 0.5).abs() < 0.01);
    }

    #[test]
    fn the_mic_in_use_is_the_picked_one_while_it_is_there() {
        let usb = Input {
            id: "wasapi:usb".into(),
            name: "USB Mic".into(),
        };
        let inputs = Inputs {
            default: Some("Laptop Mic".into()),
            all: vec![usb.clone()],
        };
        assert_eq!(inputs.in_use(Some(&usb)).as_deref(), Some("USB Mic"));
        assert_eq!(inputs.in_use(None).as_deref(), Some("Laptop Mic"));
        let gone = Input {
            id: "wasapi:gone".into(),
            name: "Headset".into(),
        };
        assert_eq!(inputs.in_use(Some(&gone)).as_deref(), Some("Laptop Mic"));
    }

    #[test]
    fn coreaudio_bad_object_says_no_mic() {
        let failed = super::failed_from(
            cpal::ErrorKind::Other,
            "An error unknown to the coreaudio-rs API occurred, OSStatus: 560947818",
        );
        assert!(!failed.busy);
        assert_eq!(failed.said, "There's no mic.");
    }

    #[test]
    fn floats_become_16_bit() {
        assert_eq!(f32_to_i16(0.0), 0);
        assert_eq!(f32_to_i16(1.0), 32767);
        assert_eq!(f32_to_i16(-2.0), -32767);
        assert_eq!(f32_to_i16(0.5), 16384);
    }

    #[test]
    fn what_the_mic_hears_goes_in_pieces() {
        let (to, from) = std::sync::mpsc::channel();
        let mut g = Gather {
            piece: Vec::new(),
            bytes: 8,
            to,
        };
        g.take([1i16, 2, 3].into_iter());
        assert!(from.try_recv().is_err());
        g.take([4i16].into_iter());
        assert_eq!(from.try_recv().unwrap(), vec![1, 0, 2, 0, 3, 0, 4, 0]);
        g.take([-1i16].into_iter());
        drop(g);
        assert_eq!(from.try_recv().unwrap(), vec![255, 255]);
    }
}
