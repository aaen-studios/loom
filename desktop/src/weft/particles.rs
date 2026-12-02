//! A view's particles (docs/weft-ir.md, "Particles"): what an `emit` says, and the
//! particles it throws, moved each frame at the display's rate. The same numbers as
//! the web's (design/weft.js), so a view's confetti flies alike in each app. Nothing
//! here is the view's: its logic says when to burst, and this only moves what it threw.

use serde_json::Value;

use super::Color;

/// The most particles alive in one view.
pub const MOST: usize = 2000;
/// The most pixels particles fly past their box.
pub const SPILL_MOST: f32 = 240.0;
/// The longest step one frame moves them, so a slow frame doesn't throw them far.
pub const STEP_MOST: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Rect,
    Circle,
    Triangle,
    Line,
    Star,
}

/// What an `emit` says, with what it leaves out as the instance starts it. Each pair
/// is `[from, to]`, picked from for each particle.
#[derive(Clone, Debug, PartialEq)]
pub struct Emit {
    pub count: usize,
    pub rate: f32,
    pub x: [f32; 2],
    pub y: [f32; 2],
    pub angle: [f32; 2],
    pub speed: [f32; 2],
    pub gravity: [f32; 2],
    pub wind: [f32; 2],
    pub drag: [f32; 2],
    pub wobble: [f32; 2],
    pub spin: [f32; 2],
    pub life: [f32; 2],
    pub size: [f32; 2],
    pub fade: [f32; 2],
    pub shape: Vec<Shape>,
    pub colors: Vec<Color>,
    pub shrink: bool,
}

impl Emit {
    pub fn of(v: &Value) -> Emit {
        let span = |k: &str, or: [f32; 2]| -> [f32; 2] {
            let n = |x: &Value| x.as_f64().filter(|x| x.is_finite()).map(|x| x as f32);
            match v.get(k) {
                Some(Value::Array(a)) if a.len() == 2 => match (n(&a[0]), n(&a[1])) {
                    (Some(p), Some(q)) => [p, q],
                    _ => or,
                },
                Some(x) => n(x).map(|x| [x, x]).unwrap_or(or),
                None => or,
            }
        };
        let most = |k: &str, or: f64| {
            v.get(k)
                .and_then(Value::as_f64)
                .filter(|x| x.is_finite())
                .unwrap_or(or)
                .clamp(0.0, MOST as f64)
        };
        let listed = |k: &str| -> Vec<Value> {
            match v.get(k) {
                Some(Value::Array(a)) => a.clone(),
                Some(s @ Value::String(_)) => vec![s.clone()],
                _ => Vec::new(),
            }
        };
        let mut shape: Vec<Shape> = listed("shape")
            .iter()
            .filter_map(|s| match s.as_str()? {
                "rect" => Some(Shape::Rect),
                "circle" => Some(Shape::Circle),
                "triangle" => Some(Shape::Triangle),
                "line" => Some(Shape::Line),
                "star" => Some(Shape::Star),
                _ => None,
            })
            .collect();
        if shape.is_empty() {
            shape.push(Shape::Circle);
        }
        let mut colors: Vec<Color> = listed("colors").iter().filter_map(Color::of).collect();
        if colors.is_empty() {
            colors.push(Color::Token("accent".into(), 1.0));
        }
        Emit {
            count: most("count", 80.0) as usize,
            rate: most("rate", 0.0) as f32,
            x: span("x", [0.5, 0.5]),
            y: span("y", [0.5, 0.5]),
            angle: span("angle", [0.0, 360.0]),
            speed: span("speed", [100.0, 300.0]),
            gravity: span("gravity", [0.0, 0.0]),
            wind: span("wind", [0.0, 0.0]),
            drag: span("drag", [0.0, 0.0]),
            wobble: span("wobble", [0.0, 0.0]),
            spin: span("spin", [0.0, 0.0]),
            life: span("life", [1.0, 2.0]),
            size: span("size", [4.0, 8.0]),
            fade: span("fade", [0.3, 0.3]),
            shape,
            colors,
            shrink: v.get("shrink") == Some(&Value::Bool(true)),
        }
    }
}

/// One particle, in its box's pixels from its top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    g: f32,
    wind: f32,
    drag: f32,
    wob: f32,
    sway: f32,
    phase: f32,
    rot: f32,
    spin: f32,
    age: f32,
    life: f32,
    size: f32,
    fade: f32,
    shape: Shape,
    ink: usize,
}

/// A particle as it shows now: where, how big, turned how far (degrees), how opaque,
/// and which of its emitter's colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub rot: f32,
    pub alpha: f32,
    pub shape: Shape,
    pub ink: usize,
}

impl Particle {
    /// How it shows, or none once it has faded away.
    pub fn dot(&self, shrink: bool) -> Option<Dot> {
        let left = self.life - self.age;
        let fading = self.life * self.fade;
        let alpha = if fading > 0.0 && left < fading {
            (left / fading).max(0.0)
        } else {
            1.0
        };
        let size = self.size * if shrink { alpha } else { 1.0 };
        if size <= 0.0 || alpha <= 0.0 {
            return None;
        }
        let sway = if self.wob != 0.0 {
            (self.age * self.sway * std::f32::consts::TAU + self.phase).sin() * self.wob
        } else {
            0.0
        };
        Some(Dot {
            x: self.x + sway,
            y: self.y,
            size,
            rot: self.rot,
            alpha,
            shape: self.shape,
            ink: self.ink,
        })
    }
}

/// A particles node's particles, kept by its id as the view draws again.
#[derive(Clone, Debug)]
pub struct System {
    pub parts: Vec<Particle>,
    seed: u32,
    /// The part of a particle a stream owes, between frames.
    carry: f32,
    /// Its `burst` as it was last drawn, once it has been.
    last: Option<Option<String>>,
    /// Whether a burst waits to be thrown.
    pub due: bool,
    warm: bool,
}

impl System {
    pub fn new(id: &str) -> System {
        System {
            parts: Vec::new(),
            seed: hash_of(id),
            carry: 0.0,
            last: None,
            due: false,
            warm: false,
        }
    }

    /// Its `burst` as the tree has it now: a change from what it was bursts it, but
    /// not the first sight of it.
    pub fn saw(&mut self, burst: Option<&str>) {
        let now = burst.map(str::to_string);
        if self.last.as_ref().is_some_and(|had| *had != now) {
            self.due = true;
        }
        self.last = Some(now);
    }

    /// The next number from its seed, 0 to 1: the same for the same id each time.
    fn rand(&mut self) -> f32 {
        self.seed = self.seed.wrapping_add(0x6d2b_79f5);
        let mut t = self.seed;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64 / 4_294_967_296.0) as f32
    }

    fn pick(&mut self, v: [f32; 2]) -> f32 {
        v[0] + (v[1] - v[0]) * self.rand()
    }

    /// One particle, from where `e` says, in a box `w` by `h`.
    fn spawn(&mut self, e: &Emit, w: f32, h: f32) -> Particle {
        let a = self.pick(e.angle).to_radians();
        let v = self.pick(e.speed);
        let x = self.pick(e.x) * w;
        let y = self.pick(e.y) * h;
        let g = self.pick(e.gravity);
        let wind = self.pick(e.wind);
        let drag = self.pick(e.drag).clamp(0.0, 1.0);
        let wob = self.pick(e.wobble);
        let sway = 0.6 + 0.8 * self.rand();
        let phase = self.rand() * std::f32::consts::TAU;
        let rot = self.rand() * 360.0;
        let spin = self.pick(e.spin);
        let life = self.pick(e.life).max(0.05);
        let size = self.pick(e.size);
        let fade = self.pick(e.fade).clamp(0.0, 1.0);
        let shape = e.shape[((self.rand() * e.shape.len() as f32) as usize).min(e.shape.len() - 1)];
        let ink = ((self.rand() * e.colors.len() as f32) as usize).min(e.colors.len() - 1);
        Particle {
            x,
            y,
            vx: a.cos() * v,
            vy: a.sin() * v,
            g,
            wind,
            drag,
            wob,
            sway,
            phase,
            rot,
            spin,
            age: 0.0,
            life,
            size,
            fade,
            shape,
            ink,
        }
    }

    /// Throws `e.count` at once, as many as there's room for with `others` alive in
    /// the view's other systems.
    pub fn burst(&mut self, e: &Emit, w: f32, h: f32, others: usize) {
        let room = MOST.saturating_sub(others + self.parts.len());
        for _ in 0..e.count.min(room) {
            let p = self.spawn(e, w, h);
            self.parts.push(p);
        }
    }

    /// A stream's particles as they'd be had it been throwing them all along, so snow
    /// is already falling when it shows. Once.
    pub fn warm(&mut self, e: &Emit, w: f32, h: f32, spill: f32, others: usize) {
        if self.warm || e.rate <= 0.0 {
            return;
        }
        self.warm = true;
        let dt = 1.0 / 30.0;
        let mut t = 0.0;
        while t < e.life[1] {
            self.stream(e, dt, w, h, others);
            self.step(dt, w, h, spill);
            t += dt;
        }
    }

    /// What a stream throws in `dt` seconds.
    pub fn stream(&mut self, e: &Emit, dt: f32, w: f32, h: f32, others: usize) {
        if e.rate <= 0.0 {
            return;
        }
        self.carry += e.rate * dt;
        while self.carry >= 1.0 {
            self.carry -= 1.0;
            if others + self.parts.len() < MOST {
                let p = self.spawn(e, w, h);
                self.parts.push(p);
            }
        }
    }

    /// Each particle moved `dt` seconds on, those gone dropped: past their life, or
    /// past the bottom or a side beyond `spill` and going away.
    pub fn step(&mut self, dt: f32, w: f32, h: f32, spill: f32) {
        self.parts.retain_mut(|p| {
            p.vx += p.wind * dt;
            p.vy += p.g * dt;
            let k = (1.0 - p.drag).powf(dt);
            p.vx *= k;
            p.vy *= k;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.rot += p.spin * dt;
            p.age += dt;
            let m = spill + p.size + p.wob;
            let gone = p.age >= p.life
                || (p.y > h + m && p.vy >= 0.0)
                || (p.x < -m && p.vx <= 0.0)
                || (p.x > w + m && p.vx >= 0.0);
            !gone
        });
    }

    /// Whether it has anything to move: particles alive, or a stream.
    pub fn moving(&self, e: &Emit) -> bool {
        !self.parts.is_empty() || e.rate > 0.0
    }
}

/// FNV-1a, as the web seeds its systems by their node's id.
fn hash_of(s: &str) -> u32 {
    let mut h: u32 = 2_166_136_261;
    for c in s.encode_utf16() {
        h = (h ^ u32::from(c)).wrapping_mul(16_777_619);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_emit_takes_what_it_says_and_starts_the_rest() {
        let e = Emit::of(&json!({"count": 140, "speed": [380, 900], "gravity": 1100,
            "shape": ["rect", "circle", "blob"], "colors": ["@pink", "#ffffffb0"]}));
        assert_eq!(e.count, 140);
        assert_eq!(e.speed, [380.0, 900.0]);
        assert_eq!(e.gravity, [1100.0, 1100.0]);
        assert_eq!(e.shape, vec![Shape::Rect, Shape::Circle]);
        assert_eq!(e.colors.len(), 2);
        assert_eq!(e.life, [1.0, 2.0]);
        let none = Emit::of(&Value::Null);
        assert_eq!(none.count, 80);
        assert_eq!(none.shape, vec![Shape::Circle]);
        assert_eq!(none.colors, vec![Color::Token("accent".into(), 1.0)]);
        assert_eq!(Emit::of(&json!({"count": 1e9})).count, MOST);
    }

    #[test]
    fn its_numbers_are_the_same_each_time() {
        // FNV-1a, as design/weft.js's hashOf.
        assert_eq!(hash_of("a"), 0xe40c_292c);
        let mut s = System::new("n3");
        let a = s.rand();
        let b = s.rand();
        assert!((0.0..1.0).contains(&a) && (0.0..1.0).contains(&b) && a != b);
        let mut again = System::new("n3");
        assert_eq!(again.rand(), a);
    }

    #[test]
    fn a_burst_comes_when_burst_changes_not_at_first_sight() {
        let mut s = System::new("n1");
        s.saw(Some("0"));
        assert!(!s.due);
        s.saw(Some("0"));
        assert!(!s.due);
        s.saw(Some("1"));
        assert!(s.due);
    }

    #[test]
    fn a_burst_falls_and_is_gone_by_its_life() {
        let e = Emit::of(&json!({"count": 50, "gravity": 1000, "life": [0.5, 0.5]}));
        let mut s = System::new("n1");
        s.burst(&e, 200.0, 100.0, 0);
        assert_eq!(s.parts.len(), 50);
        let y0: f32 = s.parts.iter().map(|p| p.y).sum();
        s.step(0.05, 200.0, 100.0, 0.0);
        let y1: f32 = s.parts.iter().map(|p| p.y).sum();
        assert_ne!(y0, y1);
        for _ in 0..20 {
            s.step(0.05, 200.0, 100.0, 0.0);
        }
        assert!(s.parts.is_empty());
        assert!(!s.moving(&e));
    }

    #[test]
    fn a_view_holds_two_thousand_at_most() {
        let e = Emit::of(&json!({"count": 2000}));
        let mut s = System::new("n1");
        s.burst(&e, 100.0, 100.0, 1500);
        assert_eq!(s.parts.len(), 500);
        s.burst(&e, 100.0, 100.0, 1500);
        assert_eq!(s.parts.len(), 500);
    }

    #[test]
    fn snow_is_falling_when_it_shows() {
        let e = Emit::of(&json!({"rate": 24, "y": -0.04, "angle": [80, 100],
            "speed": [45, 110], "life": [6, 8]}));
        let mut s = System::new("n1");
        s.warm(&e, 380.0, 240.0, 0.0, 0);
        assert!(!s.parts.is_empty());
        let n = s.parts.len();
        s.warm(&e, 380.0, 240.0, 0.0, 0);
        assert_eq!(s.parts.len(), n);
    }

    #[test]
    fn it_fades_over_the_end_of_its_life() {
        let e = Emit::of(&json!({"count": 1, "speed": 0, "life": 1, "fade": 0.5, "shrink": true}));
        let mut s = System::new("n1");
        s.burst(&e, 10.0, 10.0, 0);
        assert_eq!(s.parts[0].dot(true).map(|d| d.alpha), Some(1.0));
        s.step(0.75, 10.0, 10.0, 0.0);
        let d = s.parts[0].dot(true).expect("still there");
        assert!((d.alpha - 0.5).abs() < 0.01);
        assert!(d.size < s.parts[0].size);
    }
}
