//! A view's sounds and sequencers as the instance resolved them (docs/weft-ir.md,
//! "Sound"): read once with the view, for `audio` to play. Every default is filled in
//! by the instance, so nothing here decides anything.

use std::collections::HashMap;

use serde_json::Value;

/// Where a sound comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Src {
    /// One of loom's drums, by name (`kick`).
    Drum(String),
    /// A person's file, by its SHA-256.
    File(String),
    Synth(Synth),
}

/// A sound a view names.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub src: Src,
    pub volume: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Sine,
    Square,
    Saw,
    Triangle,
    Noise,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FilterKind {
    Low,
    High,
    Band,
}

/// A voice the app makes: its wave and pitch, its envelope (seconds, sustain a level),
/// a glide to `to` Hz over `glide` seconds (the note's length without), and a filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Synth {
    pub wave: Wave,
    pub freq: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub hold: f32,
    pub release: f32,
    pub to: Option<f32>,
    pub glide: Option<f32>,
    pub filter: Option<(FilterKind, f32, f32)>,
    pub volume: f32,
}

impl Synth {
    /// How long the note sounds before its release starts: its attack, its decay and
    /// its hold.
    pub fn held(&self) -> f32 {
        self.attack + self.decay + self.hold
    }
}

/// One track of a sequencer: its sound, and each step's strength, 0 to 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub sound: String,
    pub steps: Vec<f32>,
    pub volume: f32,
    /// Semitones up or down.
    pub pitch: f32,
}

/// A sequencer: tracks of steps played in time, `steps` to a bar of four beats.
#[derive(Clone, Debug, PartialEq)]
pub struct Seq {
    pub bpm: f32,
    pub steps: usize,
    /// 0 to 0.5: every second step late by that much of a step.
    pub swing: f32,
    pub playing: bool,
    pub volume: f32,
    pub looped: bool,
    pub tracks: Vec<Track>,
}

impl Seq {
    /// How many seconds a step lasts.
    pub fn step_secs(&self) -> f64 {
        240.0 / f64::from(self.bpm.max(1.0)) / self.steps.max(1) as f64
    }
}

fn f(v: &Value, k: &str, or: f32) -> f32 {
    v.get(k).and_then(Value::as_f64).map_or(or, |x| x as f32)
}

impl Synth {
    fn of(v: &Value) -> Synth {
        Synth {
            wave: match v.get("wave").and_then(Value::as_str) {
                Some("square") => Wave::Square,
                Some("saw") => Wave::Saw,
                Some("triangle") => Wave::Triangle,
                Some("noise") => Wave::Noise,
                _ => Wave::Sine,
            },
            freq: f(v, "freq", 440.0),
            attack: f(v, "attack", 0.005),
            decay: f(v, "decay", 0.25),
            sustain: f(v, "sustain", 0.0),
            hold: f(v, "hold", 0.0),
            release: f(v, "release", 0.08),
            to: v.get("to").and_then(Value::as_f64).map(|x| x as f32),
            glide: v.get("glide").and_then(Value::as_f64).map(|x| x as f32),
            filter: v.get("filter").map(|fl| {
                (
                    match fl.get("type").and_then(Value::as_str) {
                        Some("highpass") => FilterKind::High,
                        Some("bandpass") => FilterKind::Band,
                        _ => FilterKind::Low,
                    },
                    f(fl, "freq", 2000.0),
                    f(fl, "q", 0.7),
                )
            }),
            volume: f(v, "volume", 1.0),
        }
    }
}

/// A view's `sounds`, by name.
pub fn sounds(v: Option<&Value>) -> HashMap<String, Sound> {
    let Some(Value::Object(m)) = v else {
        return HashMap::new();
    };
    m.iter()
        .take(32)
        .filter_map(|(name, s)| {
            let src = if let Some(d) = s.get("src").and_then(Value::as_str) {
                Src::Drum(d.strip_prefix("drum:")?.to_string())
            } else if let Some(sha) = s.get("file").and_then(Value::as_str) {
                Src::File(sha.to_string())
            } else {
                Src::Synth(Synth::of(s.get("synth")?))
            };
            Some((
                name.clone(),
                Sound {
                    src,
                    volume: f(s, "volume", 1.0),
                },
            ))
        })
        .collect()
}

/// A view's `seqs`, by name, in the order it gives them.
pub fn seqs(v: Option<&Value>) -> Vec<(String, Seq)> {
    let Some(Value::Object(m)) = v else {
        return Vec::new();
    };
    m.iter()
        .take(4)
        .map(|(name, s)| {
            let tracks = match s.get("tracks") {
                Some(Value::Array(a)) => a
                    .iter()
                    .take(8)
                    .map(|t| Track {
                        sound: t
                            .get("sound")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        steps: match t.get("steps") {
                            Some(Value::Array(xs)) => xs
                                .iter()
                                .take(64)
                                .map(|x| x.as_f64().unwrap_or(0.0).clamp(0.0, 1.0) as f32)
                                .collect(),
                            _ => Vec::new(),
                        },
                        volume: f(t, "volume", 1.0),
                        pitch: f(t, "pitch", 0.0),
                    })
                    .collect(),
                _ => Vec::new(),
            };
            (
                name.clone(),
                Seq {
                    bpm: f(s, "bpm", 120.0).clamp(20.0, 300.0),
                    steps: s
                        .get("steps")
                        .and_then(Value::as_u64)
                        .unwrap_or(16)
                        .clamp(1, 64) as usize,
                    swing: f(s, "swing", 0.0).clamp(0.0, 0.5),
                    playing: s.get("playing").and_then(Value::as_bool) == Some(true),
                    volume: f(s, "volume", 1.0),
                    looped: s.get("loop").and_then(Value::as_bool) != Some(false),
                    tracks,
                },
            )
        })
        .collect()
}

/// A node's `step`: the sequencer and the step it lights, `["beat", 3]`.
pub fn step(v: Option<&Value>) -> Option<(String, usize)> {
    let a = v?.as_array()?;
    Some((
        a.first()?.as_str()?.to_string(),
        a.get(1)?.as_u64()? as usize,
    ))
}

/// A pressable node's own effects (`fx`): the sound a press plays, at once, here.
pub fn fx_sound(v: Option<&Value>) -> Option<String> {
    v?.get("sound")?.as_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_a_views_sounds_and_sequencers() {
        let v = json!({
            "sounds": {
                "kick": {"src": "drum:kick"},
                "pad": {"file": "9c1e", "volume": 0.6},
                "blip": {"synth": {"wave": "square", "freq": 880, "attack": 0.004, "decay": 0.12,
                    "sustain": 0, "hold": 0, "release": 0.05, "filter": {"type": "highpass", "freq": 300, "q": 1}}}
            },
            "seqs": {"beat": {"bpm": 102, "steps": 16, "swing": 0.2, "playing": true, "volume": 0.9, "loop": true,
                "tracks": [{"sound": "kick", "steps": [1, 0, 0.5, 0]}]}}
        });
        let s = sounds(v.get("sounds"));
        assert_eq!(s["kick"].src, Src::Drum("kick".into()));
        assert_eq!(s["pad"].src, Src::File("9c1e".into()));
        assert_eq!(s["pad"].volume, 0.6);
        let Src::Synth(blip) = &s["blip"].src else {
            panic!("a synth");
        };
        assert_eq!(blip.wave, Wave::Square);
        assert_eq!(blip.filter, Some((FilterKind::High, 300.0, 1.0)));
        let q = seqs(v.get("seqs"));
        assert_eq!(q[0].0, "beat");
        assert!(q[0].1.playing && q[0].1.looped);
        assert_eq!(q[0].1.tracks[0].steps, vec![1.0, 0.0, 0.5, 0.0]);
        assert!((q[0].1.step_secs() - 240.0 / 102.0 / 16.0).abs() < 1e-9);
        assert_eq!(step(Some(&json!(["beat", 3]))), Some(("beat".into(), 3)));
        assert_eq!(
            fx_sound(Some(&json!({"sound": "kick", "haptic": "light"}))),
            Some("kick".into())
        );
    }
}
