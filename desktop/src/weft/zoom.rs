//! A drawing or a picture the person zooms and pans (docs/weft-ir.md, "Zoom"): the
//! part of it on show, worked out here at the display's rate with no trip to the
//! instance. A drawing is drawn with its `vb` narrowed to that part, so its pointer
//! values stay in its own space; a picture is drawn bigger and moved in its box.

/// A drawing's or a picture's zoom: how much bigger it's drawn (`s`), between the
/// least and the most its node allows, and where the part on show starts, as fractions
/// of the whole from its top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub s: f32,
    pub x: f32,
    pub y: f32,
    pub min: f32,
    pub max: f32,
}

impl Zoom {
    /// Not zoomed, at `[min, max]`: the whole of it, as it's drawn without zoom.
    pub fn new(min: f32, max: f32) -> Zoom {
        let min = min.clamp(0.1, 1.0);
        Zoom {
            s: 1.0,
            x: 0.0,
            y: 0.0,
            min,
            max: max.max(min),
        }
        .kept()
    }

    /// Whether it's drawn bigger than it is, so a drag pans it.
    pub fn zoomed(&self) -> bool {
        self.s > 1.001
    }

    /// The part on show, as fractions: `[x, y, w, h]`.
    pub fn part(&self) -> [f32; 4] {
        [self.x, self.y, 1.0 / self.s, 1.0 / self.s]
    }

    /// The part of `vb` on show, in its own space.
    pub fn shown(&self, vb: [f32; 4]) -> [f32; 4] {
        let [x, y, w, h] = self.part();
        [vb[0] + x * vb[2], vb[1] + y * vb[3], w * vb[2], h * vb[3]]
    }

    /// Kept in the whole: zoomed in, the part on show stays inside it; zoomed out,
    /// the whole sits in the middle.
    fn kept(mut self) -> Zoom {
        self.s = self.s.clamp(self.min, self.max);
        let side = 1.0 / self.s;
        let keep = |v: f32| {
            if side <= 1.0 {
                v.clamp(0.0, 1.0 - side)
            } else {
                (1.0 - side) / 2.0
            }
        };
        self.x = keep(self.x);
        self.y = keep(self.y);
        self
    }

    /// Zoomed by `by` (more than 1 is in) about the point `at`, as fractions of the box
    /// it's drawn in, which stays where it is.
    pub fn about(self, at: (f32, f32), by: f32) -> Zoom {
        if !by.is_finite() || by <= 0.0 {
            return self;
        }
        let s = (self.s * by).clamp(self.min, self.max);
        // The point under `at`, as a fraction of the whole, before and after.
        let (px, py) = (self.x + at.0 / self.s, self.y + at.1 / self.s);
        Zoom {
            s,
            x: px - at.0 / s,
            y: py - at.1 / s,
            ..self
        }
        .kept()
    }

    /// Moved by `d`, as fractions of the box it's drawn in: what was under the pointer
    /// follows it.
    pub fn pan(self, d: (f32, f32)) -> Zoom {
        Zoom {
            x: self.x - d.0 / self.s,
            y: self.y - d.1 / self.s,
            ..self
        }
        .kept()
    }

    /// A double press: back to the whole from zoomed in, else twice as big about `at`.
    pub fn double(self, at: (f32, f32)) -> Zoom {
        if self.zoomed() {
            Zoom { s: 1.0, ..self }.kept()
        } else {
            self.about(at, 2.0)
        }
    }

    /// How much a wheel's turn (pixels, more than 0 towards the person) zooms: out
    /// towards the person, in away.
    pub fn wheel_factor(dy: f32) -> f32 {
        (-dy * 0.004).exp()
    }
}

/// The part of `vb` on show, `{x, y, w, h}`, rounded to hundredths, which `onZoom`
/// hears.
pub fn heard(shown: [f32; 4]) -> serde_json::Value {
    let r = |v: f32| (f64::from(v) * 100.0).round() / 100.0;
    serde_json::json!({"x": r(shown[0]), "y": r(shown[1]), "w": r(shown[2]), "h": r(shown[3])})
}

/// Where `at` (the window's pixels) is in a box at `origin`, `size` big, as fractions
/// of it, for a drawing fitted in it (`vb`, unless it fills) or a picture filling it.
pub fn fraction(
    at: (f32, f32),
    origin: (f32, f32),
    size: (f32, f32),
    fitted: Option<[f32; 4]>,
) -> (f32, f32) {
    let (x, y) = (at.0 - origin.0, at.1 - origin.1);
    let (w, h) = (size.0.max(1e-6), size.1.max(1e-6));
    match fitted {
        Some([_, _, vw, vh]) => {
            let k = (w / vw.max(1e-6)).min(h / vh.max(1e-6)).max(1e-6);
            let (dw, dh) = (vw * k, vh * k);
            ((x - (w - dw) / 2.0) / dw, (y - (h - dh) / 2.0) / dh)
        }
        None => (x / w, y / h),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn it_zooms_about_the_pointer() {
        let z = Zoom::new(1.0, 8.0).about((0.25, 0.5), 2.0);
        assert!(near(z.s, 2.0));
        // The point under the pointer stays: a quarter across before and after.
        assert!(near(z.x + 0.25 / z.s, 0.25) && near(z.y + 0.5 / z.s, 0.5));
        assert_eq!(
            z.shown([0.0, 0.0, 200.0, 100.0]),
            [z.x * 200.0, z.y * 100.0, 100.0, 50.0]
        );
        // Never past its most, nor out past the whole.
        let far = z.about((1.0, 1.0), 100.0);
        assert!(near(far.s, 8.0) && far.x <= 1.0 - 1.0 / 8.0 + 1e-6);
        let back = far.about((0.5, 0.5), 0.0001);
        assert!(near(back.s, 1.0) && near(back.x, 0.0) && near(back.y, 0.0));
    }

    #[test]
    fn a_drag_pans_inside_the_whole() {
        let z = Zoom::new(1.0, 4.0).about((0.0, 0.0), 2.0);
        assert!(near(z.x, 0.0));
        // Dragged left by a quarter of the box: an eighth further across the whole.
        let moved = z.pan((-0.25, 0.0));
        assert!(near(moved.x, 0.125));
        // Not past its far edge.
        assert!(near(moved.pan((-10.0, 0.0)).x, 0.5));
        // Not zoomed, it doesn't move.
        assert!(near(Zoom::new(1.0, 4.0).pan((0.3, 0.3)).x, 0.0));
    }

    #[test]
    fn a_double_press_goes_in_then_back() {
        let z = Zoom::new(1.0, 4.0).double((0.5, 0.5));
        assert!(near(z.s, 2.0) && z.zoomed());
        let back = z.double((0.1, 0.1));
        assert!(near(back.s, 1.0) && !back.zoomed());
        // Zoomed out, the whole sits in the middle.
        let out = Zoom::new(0.5, 4.0).about((0.0, 0.0), 0.5);
        assert!(near(out.s, 0.5) && near(out.x, -0.5));
        assert!(Zoom::wheel_factor(-100.0) > 1.0 && Zoom::wheel_factor(100.0) < 1.0);
    }

    #[test]
    fn the_pointer_is_a_fraction_of_the_drawing() {
        // 100 by 100 fitted in 200 by 100: in the middle, 100 wide.
        let f = fraction(
            (100.0, 50.0),
            (0.0, 0.0),
            (200.0, 100.0),
            Some([0.0, 0.0, 100.0, 100.0]),
        );
        assert!(near(f.0, 0.5) && near(f.1, 0.5));
        let p = fraction((50.0, 25.0), (0.0, 0.0), (200.0, 100.0), None);
        assert!(near(p.0, 0.25) && near(p.1, 0.25));
        assert_eq!(heard([1.234, 2.0, 3.0, 4.5678])["h"], 4.57);
    }
}
