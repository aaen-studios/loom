//! Folio characters. The site and GPUI share contours on a 100-unit grid.
//! Each segment starts with its degree (0 moves the pen), then control points
//! and the endpoint. The moving tail starts at the common join (-30, 8).
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::Instant;

use gpui_kit::*;
use lyon::tessellation::{LineCap, LineJoin};
use serde::{Deserialize, Serialize};

use crate::model::{Agent, Mood};
use crate::thread;

pub const NAMES: [&str; 15] = [
    "Biscuit", "Pip", "Juniper", "Moss", "Otto", "Casper", "Sprout", "Bun", "Finn", "Dot", "Scout",
    "Clover", "Rook", "Peach", "Tango",
];

type Contour = Vec<Vec<f32>>;
static CAST: LazyLock<BTreeMap<String, Contour>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../design/loops.json")).expect("Loop contours")
});

/// Only strands present on this desktop's first Folio launch get automatic
/// faces. The server keeps the originals, including all the drawing points.
#[derive(Default)]
pub struct LegacyLooks {
    file: Option<PathBuf>,
    presets: Option<BTreeMap<String, Look>>,
    pending: BTreeMap<String, (String, String)>,
    pub errors: BTreeMap<String, String>,
}

// Keep reading the original string-only migration file.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Look {
    Automatic(String),
    Local { original: String, face: String },
}

impl LegacyLooks {
    fn key(a: &Agent) -> String {
        if a.shape == "drawn" {
            // A drawing edited on another device is a new choice too.
            format!("drawn:{}", thread::seed_of(&format!("{:?}", a.drawing)))
        } else if a.shape == PICTURE {
            // So is a picture another device gave it.
            format!("picture:{}", a.picture)
        } else {
            a.shape.clone()
        }
    }

    pub fn load(folder: PathBuf) -> Self {
        let file = folder.join("loop-defaults.json");
        let presets = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok());
        Self {
            file: Some(file),
            presets,
            ..Self::default()
        }
    }

    fn save(&self) -> bool {
        if let Some(file) = &self.file {
            let temp = file.with_extension("tmp");
            return std::fs::write(&temp, serde_json::to_vec(&self.presets).unwrap())
                .and_then(|_| std::fs::rename(temp, file))
                .is_ok();
        }
        false
    }

    pub fn apply(&mut self, agents: &mut [Agent]) {
        if self.file.is_none() || agents.is_empty() {
            return;
        }
        if self.presets.is_none() {
            self.presets = Some(
                agents
                    .iter()
                    .filter(|a| a.outline().is_some())
                    .map(|a| (a.id.clone(), Look::Automatic(Self::key(a))))
                    .collect(),
            );
            self.save();
        }
        let presets = self.presets.as_mut().unwrap();
        let before = presets.len();
        for a in agents {
            match presets.get(&a.id) {
                None => {}
                Some(Look::Automatic(original)) if original == &Self::key(a) => a.shape.clear(),
                Some(Look::Local { original, face })
                    if original == &Self::key(a) && NAMES.contains(&face.as_str()) =>
                {
                    a.shape.clone_from(face);
                }
                _ => {
                    presets.remove(&a.id);
                }
            }
        }
        if presets.len() != before {
            self.save();
        }
    }

    pub fn local(&self, agent: &str) -> Option<&str> {
        match self.presets.as_ref()?.get(agent)? {
            Look::Local { face, .. } => Some(face),
            _ => None,
        }
    }

    pub fn picking(&mut self, agent: &str, command: &str, shape: &str) {
        self.errors.remove(agent);
        self.pending
            .insert(agent.into(), (command.into(), shape.into()));
    }

    pub fn disconnected(&mut self) {
        self.pending.clear();
    }

    pub fn answered(
        &mut self,
        id: &str,
        agents: &mut [Agent],
        error: Option<String>,
        legacy: bool,
    ) {
        // Only the latest pick for this agent can change its local override.
        let Some(key) = self
            .pending
            .iter()
            .find_map(|(a, (cmd, _))| (cmd == id).then(|| a.clone()))
        else {
            return;
        };
        let (_, shape) = self.pending.remove(&key).unwrap();
        let Some(a) = agents.iter_mut().find(|a| a.id == key) else {
            return;
        };
        let looks = self.presets.get_or_insert_default();
        let previous = if let Some(message) = error {
            if !legacy || !NAMES.contains(&shape.as_str()) {
                self.errors.insert(key, message);
                return;
            }
            let original = match looks.get(&key) {
                Some(Look::Automatic(s) | Look::Local { original: s, .. }) => s.clone(),
                None => Self::key(a),
            };
            looks.insert(
                key.clone(),
                Look::Local {
                    original,
                    face: shape.clone(),
                },
            )
        } else {
            // A server may not echo an unchanged strand or drawing. Clear
            // the local face immediately on acknowledgement in that case.
            a.shape.clone_from(&shape);
            if looks.remove(&key).is_none() {
                return;
            }
            None
        };
        if !self.save() {
            if legacy {
                let looks = self.presets.as_mut().unwrap();
                looks.remove(&key);
                if let Some(old) = previous {
                    looks.insert(key.clone(), old);
                }
            }
            self.errors.insert(
                key,
                "Could not save the preference on this computer.".into(),
            );
        } else if legacy {
            a.shape = shape;
        }
    }
}

pub fn character(a: &Agent) -> Option<&'static str> {
    if a.outline().is_some() {
        return None;
    }
    // Its own picture stands in for a Loop, and its automatic one stands in for the
    // picture until its file is here.
    let name = if a.shape.is_empty() || a.shape == PICTURE {
        &a.name
    } else {
        &a.shape
    };
    Some(automatic(name))
}

pub fn automatic(name: &str) -> &'static str {
    NAMES
        .into_iter()
        .find(|n| n.eq_ignore_ascii_case(name))
        .unwrap_or_else(|| NAMES[(thread::seed_of(name) % NAMES.len() as u64) as usize])
}

/// The shape that is the agent's own picture (docs/agents.md, "Its picture").
pub const PICTURE: &str = "picture";

/// Where the agent's own picture is on this computer, when it's its look and its file
/// is here.
pub fn picture_of(a: &Agent) -> Option<&str> {
    if a.shape != PICTURE {
        return None;
    }
    a.picture_path.as_deref()
}

/// A picture of an agent's, round as the instance made it, in a thin ring of its
/// colour, in the middle of `size`. It doesn't move, so it shows no mood.
pub fn picture(path: &str, tint: Hsla, size: (f32, f32)) -> AnyElement {
    let side = (size.0.min(size.1) * 0.9).max(8.);
    let ring = if side < 20. { 1. } else { 1.5 };
    div()
        .w(px(size.0))
        .h(px(size.1))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(px(side))
                .flex_none()
                .rounded_full()
                .bg(tint)
                .p(px(ring))
                .child(
                    img(PathBuf::from(path))
                        .size_full()
                        .rounded_full()
                        .object_fit(ObjectFit::Cover),
                ),
        )
        .into_any_element()
}

pub fn agent(
    a: &Agent,
    mood: Mood,
    tint: Hsla,
    size: (f32, f32),
    finished: Option<Instant>,
) -> AnyElement {
    if let Some(path) = picture_of(a) {
        return picture(path, tint, size);
    }
    if let Some(name) = character(a) {
        face(name, mood, tint, size, finished)
    } else {
        thread::strand_in(
            format!("side-{}", a.id),
            mood,
            tint,
            a.outline(),
            size,
            10.,
            finished,
        )
    }
}

pub fn pen(width: f32) -> PathBuilder {
    PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(
        StrokeOptions::default()
            .with_line_width(width)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round),
    ))
}

pub fn face(
    name: &'static str,
    mood: Mood,
    tint: Hsla,
    size: (f32, f32),
    finished: Option<Instant>,
) -> AnyElement {
    draw(name, mood, tint, size, finished, 0.)
}

pub fn bedtime(tint: Hsla, sleep: f32) -> AnyElement {
    draw("Pip", Mood::Idle, tint, (62., 58.), None, sleep)
}

fn draw(
    name: &'static str,
    mood: Mood,
    tint: Hsla,
    size: (f32, f32),
    finished: Option<Instant>,
    sleep: f32,
) -> AnyElement {
    let contour = &CAST[name];
    let phase = (thread::seed_of(name) % 113) as f32 / 17.;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let w = bounds.size.width.as_f32();
            let h = bounds.size.height.as_f32();
            let scale = w.min(h) / 100.;
            let x0 = bounds.origin.x.as_f32() + w / 2.;
            let y0 = bounds.origin.y.as_f32() + h / 2. + 5. * scale * sleep;
            let point_at = |x: f32, y: f32| point(px(x0 + x * scale), px(y0 + y * scale));
            let moving = !cx.reduce_motion();
            let t = if moving { thread::now() + phase } else { 0. };
            // The shared thread tick already advances small faces in the rail
            // and header. Only a large portrait needs its own frame request.
            if moving && sleep < 1. && h > 50. && thread::moves(mood, finished) {
                window.request_animation_frame();
            }
            let beat = match mood {
                Mood::Thinking => (2.9 * t).sin() * 0.9,
                Mood::Writing | Mood::Tool => (7. * t).sin(),
                Mood::Waiting => (4. * t).sin().max(0.),
                Mood::Failed => -0.4,
                Mood::Idle => 0.23 * (1.4 * t).sin(),
            };
            let mut path = pen((scale * if h > 45. { 5.3 } else { 6.8 }).max(1.2));
            // Only the tips of ears and loops move. The face and tail join stay fixed.
            let beat = beat * (1. - sleep);
            let p = |x: f32, y: f32| {
                point_at(
                    x + (-y - 20.).max(0.) * beat * 0.15,
                    y + (-y - 22.).max(0.) * 0.65 * sleep,
                )
            };
            for segment in contour {
                match segment.as_slice() {
                    [0., x, y] => path.move_to(p(*x, *y)),
                    [1., x, y] => path.line_to(p(*x, *y)),
                    [2., a, b, x, y] => path.curve_to(p(*x, *y), p(*a, *b)),
                    [3., a, b, c, d, x, y] => path.cubic_bezier_to(p(*x, *y), p(*a, *b), p(*c, *d)),
                    _ => unreachable!("invalid Loop segment"),
                }
            }
            path.move_to(p(-30., 8.));
            if h > 45. {
                path.cubic_bezier_to(p(-47., 10.), p(-29., 34.), p(-50., 31.));
                path.curve_to(p(-48., -2. + beat * 11.), p(-47., 4. + beat * 4.));
            } else {
                path.cubic_bezier_to(p(-9., 39.), p(-31., 26.), p(-33., 39.));
                path.curve_to(p(17. + beat * 9., 37. + beat * 3.), p(7., 40.));
            }
            let blink = moving
                && (t % 5.1 < 0.13 || finished.is_some_and(|at| at.elapsed().as_secs_f32() < 0.48));
            for side in [-10.5, 10.5] {
                let x = side + 4. * beat;
                let y = match mood {
                    Mood::Thinking => -4.,
                    Mood::Failed | Mood::Writing => 3.,
                    _ => 0.,
                };
                if blink || sleep > 0.54 || mood == Mood::Failed {
                    path.move_to(p(x - 4.5, y));
                    path.curve_to(
                        p(x + 4.5, y),
                        p(
                            x,
                            if mood == Mood::Failed || sleep > 0.54 {
                                y + 5.5
                            } else {
                                y - 6.
                            },
                        ),
                    );
                } else {
                    path.move_to(p(x, y - 4.1));
                    path.line_to(p(x, y + 4.1));
                }
            }
            if sleep > 0.1 && sleep < 0.8 {
                path.move_to(p(0., 9.));
                path.line_to(p(
                    0.,
                    9. + 5. * ((sleep - 0.1) * std::f32::consts::PI / 0.7).sin(),
                ));
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, tint);
            }
        },
    )
    .w(px(size.0))
    .h(px(size.1))
    .flex_none()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{CAST, NAMES};

    #[test]
    fn every_loop_has_a_tail_join_and_fits_the_compact_box() {
        assert_eq!(CAST.len(), NAMES.len());
        for name in NAMES {
            let body = &CAST[name];
            assert!(body.iter().any(|v| v.ends_with(&[-30., 8.])), "{name}");
            for cmd in body {
                assert_eq!(cmd.len(), 1 + 2 * (cmd[0] as usize).max(1));
                assert!(cmd[1..].iter().all(|v| v.abs() <= 55.));
            }
        }
    }
}
