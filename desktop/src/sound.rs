//! Playing loom's sounds (design/sounds), which the app carries. The core says which to
//! play and how loud (`core.sound`, and a notification's `sound`); this only plays it.
//! On Windows the app plays it itself, and not while Focus Assist or Do Not Disturb is
//! on; on a Mac a sound with no notification plays through NSSound; on Linux the app plays
//! it through cpal, and not while Omarchy's or GNOME's Do Not Disturb is on.

/// The WAV of one of loom's sounds, by its file name without `.wav`.
pub fn bytes(file: &str) -> Option<&'static [u8]> {
    Some(match file {
        "loom-reply" => include_bytes!("../../design/sounds/loom-reply.wav"),
        "loom-waiting" => include_bytes!("../../design/sounds/loom-waiting.wav"),
        "loom-routine" => include_bytes!("../../design/sounds/loom-routine.wav"),
        "loom-failed" => include_bytes!("../../design/sounds/loom-failed.wav"),
        "loom-sent" => include_bytes!("../../design/sounds/loom-sent.wav"),
        "loom-dictation-on" => include_bytes!("../../design/sounds/loom-dictation-on.wav"),
        "loom-dictation-off" => include_bytes!("../../design/sounds/loom-dictation-off.wav"),
        _ => return None,
    })
}

/// A 16-bit PCM WAV with its samples scaled to `volume`, 0 to 1. The header is the
/// 44 bytes `std.wave` writes, so the samples start after it.
#[cfg_attr(not(windows), allow(dead_code))]
fn at_volume(wav: &[u8], volume: f32) -> Vec<u8> {
    let v = volume.clamp(0.0, 1.0);
    let mut out = wav.to_vec();
    if out.len() <= 44 {
        return out;
    }
    for s in out[44..].as_chunks_mut::<2>().0 {
        let x = f32::from(i16::from_le_bytes(*s)) * v;
        s.copy_from_slice(&(x.round() as i16).to_le_bytes());
    }
    out
}

/// Whether Windows says the person shouldn't be disturbed now: Focus Assist or Do Not
/// Disturb, quiet time, a presentation, or a game or video full screen.
#[cfg(windows)]
pub fn do_not_disturb() -> bool {
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    let mut state = 0;
    // SAFETY: the call writes one QUERY_USER_NOTIFICATION_STATE to the pointer it's given.
    let hr = unsafe { SHQueryUserNotificationState(&mut state) };
    hr >= 0
        && matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE | QUNS_QUIET_TIME
        )
}

/// The sound playing now, kept until the next one takes its place, since Windows reads
/// it from memory while it plays.
#[cfg(windows)]
static PLAYING: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());

/// Plays one of loom's sounds at `volume`, unless the person isn't to be disturbed.
#[cfg(windows)]
pub fn play(file: &str, volume: f32) {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    let Some(wav) = bytes(file) else {
        return;
    };
    if do_not_disturb() {
        return;
    }
    let scaled = at_volume(wav, volume);
    let Ok(mut playing) = PLAYING.lock() else {
        return;
    };
    // SAFETY: with SND_MEMORY the first argument points at a whole WAV in memory, which
    // stays alive in PLAYING until a later call has started another in its place.
    unsafe {
        PlaySoundW(
            scaled.as_ptr() as *const u16,
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
    *playing = scaled;
}

/// Plays one of loom's sounds at `volume` through NSSound.
#[cfg(target_os = "macos")]
pub fn play(file: &str, volume: f32) {
    if let Some(wav) = bytes(file) {
        crate::mac::play_sound(wav, volume);
    }
}

/// Plays one of loom's sounds at `volume`, unless the person isn't to be disturbed, in
/// place of what's playing, as on Windows.
#[cfg(target_os = "linux")]
pub fn play(file: &str, volume: f32) {
    if let Some(wav) = bytes(file) {
        linux::play(wav, volume.clamp(0.0, 1.0), true);
    }
}

/// Plays speech the core wrote, a whole WAV, in place of what's playing. Focus Assist
/// doesn't hush it, as the person asked for it.
#[cfg(windows)]
pub fn play_speech(wav: Vec<u8>) {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    let Ok(mut playing) = PLAYING.lock() else {
        return;
    };
    // SAFETY: as in `play`, the WAV stays alive in PLAYING until another takes its place.
    unsafe {
        PlaySoundW(
            wav.as_ptr() as *const u16,
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
    *playing = wav;
}

/// Stops what's playing.
#[cfg(windows)]
pub fn stop_speech() {
    use windows_sys::Win32::Media::Audio::PlaySoundW;
    // SAFETY: a null sound stops the one playing.
    unsafe {
        PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
    }
}

#[cfg(target_os = "macos")]
pub fn play_speech(wav: Vec<u8>) {
    crate::mac::play_owned(wav);
}

#[cfg(target_os = "macos")]
pub fn stop_speech() {
    crate::mac::stop_sound();
}

/// Plays speech the core wrote, in place of what's playing. Do Not Disturb doesn't hush
/// it, as the person asked for it.
#[cfg(target_os = "linux")]
pub fn play_speech(wav: Vec<u8>) {
    linux::play(&wav, 1.0, false);
}

/// Stops what's playing.
#[cfg(target_os = "linux")]
pub fn stop_speech() {
    linux::stop();
}

/// Sounds on Linux, through cpal to the system's default output (PipeWire or PulseAudio
/// through ALSA): each on a thread of its own, which opens a stream for as long as it
/// plays. The newest takes the place of what's playing, as PlaySound's does on Windows.
#[cfg(any(target_os = "linux", test))]
mod linux {
    use crate::weft::audio::Sample;
    #[cfg(target_os = "linux")]
    use std::sync::atomic::{AtomicU64, Ordering};

    /// The sound that may play: each that starts counts it up, and stops the one before.
    #[cfg(target_os = "linux")]
    static NOW: AtomicU64 = AtomicU64::new(0);

    #[cfg(target_os = "linux")]
    pub fn stop() {
        NOW.fetch_add(1, Ordering::SeqCst);
    }

    /// Plays a 16-bit WAV at `volume`, unless `hushable` and the person isn't to be
    /// disturbed.
    #[cfg(target_os = "linux")]
    pub fn play(wav: &[u8], volume: f32, hushable: bool) {
        let Some(sample) = crate::weft::audio::read_wav(wav) else {
            eprintln!("loom: a sound that isn't a 16-bit WAV");
            return;
        };
        let me = NOW.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = std::thread::Builder::new()
            .name("loom-sound".into())
            .spawn(move || {
                if hushable && super::do_not_disturb() {
                    return;
                }
                if let Err(e) = out(Cursor::new(sample, volume), me) {
                    eprintln!("loom: a sound didn't play: {e}");
                }
            });
    }

    /// A sound on its way out: where it is in its frames, read at the output's rate and
    /// into its channels.
    pub struct Cursor {
        sample: Sample,
        volume: f32,
        /// The frame it's at, in the sound's own frames.
        at: f64,
    }

    impl Cursor {
        pub fn new(sample: Sample, volume: f32) -> Cursor {
            Cursor {
                sample,
                volume,
                at: 0.0,
            }
        }

        /// Fills `buf`, frames of `channels` at `rate`, from where it is, with silence
        /// past its end, and says whether there's more. Between two of its frames it's
        /// the line between them. One channel goes to every channel; more go to as many,
        /// the rest silent, or folded into one.
        pub fn fill(&mut self, buf: &mut [f32], channels: usize, rate: f32) -> bool {
            let s = &self.sample;
            let frames = s.data.len() / s.channels.max(1);
            let step = f64::from(s.rate) / f64::from(rate);
            let value = |frame: usize, c: usize| -> f32 {
                if frame >= frames {
                    return 0.0;
                }
                let row = &s.data[frame * s.channels..(frame + 1) * s.channels];
                if s.channels == 1 {
                    row[0]
                } else if channels == 1 {
                    row.iter().sum::<f32>() / s.channels as f32
                } else {
                    row.get(c).copied().unwrap_or(0.0)
                }
            };
            for out in buf.chunks_mut(channels.max(1)) {
                let i = self.at.floor() as usize;
                let t = (self.at - self.at.floor()) as f32;
                for (c, o) in out.iter_mut().enumerate() {
                    let v = value(i, c) * (1.0 - t) + value(i + 1, c) * t;
                    *o = v * self.volume;
                }
                self.at += step;
            }
            (self.at as usize) < frames
        }
    }

    /// Plays `cursor` through the default output until it ends or another sound starts.
    #[cfg(target_os = "linux")]
    fn out(cursor: Cursor, me: u64) -> Result<(), String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        use std::sync::atomic::AtomicBool;
        use std::sync::{Arc, Mutex};
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("no output")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let (rate, channels) = (config.sample_rate() as f32, config.channels() as usize);
        let cursor = Arc::new(Mutex::new(cursor));
        let more = Arc::new(AtomicBool::new(true));
        let fill = {
            let (cursor, more) = (cursor.clone(), more.clone());
            move |buf: &mut [f32]| match cursor.lock() {
                Ok(mut c) => more.store(c.fill(buf, channels, rate), Ordering::SeqCst),
                Err(_) => buf.fill(0.0),
            }
        };
        let on_error = |e| eprintln!("loom: a sound: {e}");
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_output_stream(
                config.into(),
                move |data: &mut [f32], _: &_| fill(data),
                on_error,
                None,
            ),
            cpal::SampleFormat::I16 => {
                let mut buf = Vec::<f32>::new();
                device.build_output_stream(
                    config.into(),
                    move |data: &mut [i16], _: &_| {
                        buf.resize(data.len(), 0.0);
                        fill(&mut buf);
                        for (d, s) in data.iter_mut().zip(&buf) {
                            *d = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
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
                    move |data: &mut [i32], _: &_| {
                        buf.resize(data.len(), 0.0);
                        fill(&mut buf);
                        for (d, s) in data.iter_mut().zip(&buf) {
                            *d = (f64::from(s.clamp(-1.0, 1.0)) * 2147483647.0) as i32;
                        }
                    },
                    on_error,
                    None,
                )
            }
            other => return Err(format!("the output takes {other:?} samples")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        while more.load(Ordering::SeqCst) && NOW.load(Ordering::SeqCst) == me {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        // What the output has taken but not yet played, before the stream closes.
        if NOW.load(Ordering::SeqCst) == me {
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        Ok(())
    }
}

/// Whether the person has said not to be disturbed, on Linux: Omarchy's Do Not Disturb
/// (`omarchy-shell notifications isDnd`), or GNOME's (`show-banners` off). Asked from a
/// sound's own thread, as each takes a few milliseconds.
#[cfg(target_os = "linux")]
fn do_not_disturb() -> bool {
    let said = |program: &str, args: &[&str]| {
        std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let omarchy = said("omarchy-shell", &["notifications", "isDnd"]);
    let gnome = omarchy.is_none().then(|| {
        said(
            "gsettings",
            &["get", "org.gnome.desktop.notifications", "show-banners"],
        )
    });
    quiet(omarchy.as_deref(), gnome.flatten().as_deref())
}

/// Whether Omarchy's answer, or GNOME's when Omarchy's isn't there, says to be quiet.
#[cfg(any(target_os = "linux", test))]
fn quiet(omarchy: Option<&str>, gnome_banners: Option<&str>) -> bool {
    match (omarchy, gnome_banners) {
        (Some(o), _) => o == "on",
        (None, Some(g)) => g == "false",
        (None, None) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{at_volume, bytes};

    #[test]
    fn every_sound_loom_names_is_carried() {
        for f in [
            "loom-reply",
            "loom-waiting",
            "loom-routine",
            "loom-failed",
            "loom-sent",
            "loom-dictation-on",
            "loom-dictation-off",
        ] {
            let wav = bytes(f).expect(f);
            assert_eq!(&wav[..4], b"RIFF");
            assert_eq!(&wav[36..40], b"data");
        }
        assert!(bytes("loom-nothing").is_none());
    }

    #[test]
    fn a_sound_plays_at_its_volume() {
        let wav = bytes("loom-sent").unwrap();
        let half = at_volume(wav, 0.5);
        assert_eq!(half.len(), wav.len());
        assert_eq!(&half[..44], &wav[..44]);
        let peak = |w: &[u8]| {
            w[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| i16::from_le_bytes(*s).unsigned_abs())
                .max()
                .unwrap()
        };
        let (full, halved) = (peak(wav), peak(&half));
        assert!(halved.abs_diff(full / 2) <= 1, "{full} {halved}");
        assert_eq!(peak(&at_volume(wav, 0.0)), 0);
    }

    /// On Linux a sound is read at the output's rate, between its frames on the line between
    /// them, at its volume, into the output's channels: one into every one, two into as
    /// many with the rest silent, or folded into one (LOO-746).
    #[test]
    fn a_sound_is_read_at_the_outputs_rate_and_channels() {
        use super::linux::Cursor;
        use crate::weft::audio::Sample;
        let mono = Sample {
            rate: 24000.0,
            channels: 1,
            data: vec![0.0, 1.0, 0.5, -0.5],
        };
        let mut c = Cursor::new(mono, 0.5);
        let mut buf = vec![9.0; 16];
        assert!(!c.fill(&mut buf, 2, 48000.0));
        let heard: Vec<f32> = [0.0, 0.5, 1.0, 0.75, 0.5, 0.0, -0.5, -0.25]
            .iter()
            .flat_map(|v: &f32| [v * 0.5, v * 0.5])
            .collect();
        assert_eq!(buf, heard);
        // Past its end it's silent.
        assert!(!c.fill(&mut buf, 2, 48000.0));
        assert!(buf.iter().all(|v| *v == 0.0));
        // Two channels into six, and into one; and more to come.
        let stereo = || Sample {
            rate: 48000.0,
            channels: 2,
            data: vec![0.2, -0.2, 0.4, 0.0, 0.6, 0.2],
        };
        let mut six = vec![9.0; 6];
        assert!(Cursor::new(stereo(), 1.0).fill(&mut six, 6, 48000.0));
        assert_eq!(six, [0.2, -0.2, 0.0, 0.0, 0.0, 0.0]);
        let mut one = vec![9.0; 3];
        assert!(!Cursor::new(stereo(), 1.0).fill(&mut one, 1, 48000.0));
        assert_eq!(one, [0.0, 0.2, 0.4]);
    }

    /// Omarchy's Do Not Disturb, or GNOME's banners off when Omarchy's shell isn't there,
    /// keep loom's sounds quiet on Linux.
    #[test]
    fn do_not_disturb_hushes_the_sounds() {
        use super::quiet;
        assert!(quiet(Some("on"), None));
        assert!(!quiet(Some("off"), Some("false")));
        assert!(quiet(None, Some("false")));
        assert!(!quiet(None, Some("true")));
        assert!(!quiet(None, None));
    }

    /// Plays a sound through the system's output, which PipeWire lists by this program's
    /// name while it plays. It makes a sound, so CI leaves it out:
    /// `cargo test plays_through -- --ignored`.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn plays_through_the_system() {
        super::play("loom-reply", 0.3);
        std::thread::sleep(std::time::Duration::from_millis(250));
        let listed = std::process::Command::new("pactl")
            .args(["list", "sink-inputs"])
            .output()
            .expect("pactl");
        let listed = String::from_utf8_lossy(&listed.stdout);
        let exe = std::env::current_exe().unwrap();
        let name = exe.file_name().unwrap().to_string_lossy();
        assert!(listed.contains(&format!("ALSA [{name}]")), "{listed}");
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
