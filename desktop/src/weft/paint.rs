//! What a view paints itself, inside its box: drawings (SVG, canvas and icons), charts
//! and rings. Everything here was worked out by the instance; this only scales it to
//! the box and paints it (docs/weft-ir.md, "Drawings" and "Charts").

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use gpui_kit::*;

use super::draw::Theme;
use super::particles::{Dot, Shape};
use super::raster;
use super::{Chart, Color, Ink, Op, Paint, Seg};

/// A drawing or a box's paint drawn on the CPU (`raster`), as GPUI shows it: kept while
/// what it was drawn from stays the same, by `key`. A drawing's ops are held with it, so
/// the address its key has can't be another's while it's kept.
pub struct Pic {
    key: u64,
    image: Arc<RenderImage>,
    _ops: Option<Arc<Vec<Op>>>,
}

#[cfg(test)]
impl Pic {
    /// A picture of nothing, kept by `key`.
    pub fn blank(key: u64) -> Pic {
        Pic {
            key,
            image: Arc::new(RenderImage::new(Vec::<image::Frame>::new())),
            _ops: None,
        }
    }

    pub fn key(&self) -> u64 {
        self.key
    }
}

/// Pictures whose drawings went away with their view, for the next one drawn to take
/// out of GPUI's atlas, which only a window can.
static ORPHANS: Mutex<Vec<Arc<RenderImage>>> = Mutex::new(Vec::new());

/// Lets GPUI's atlas go of a picture no longer shown.
pub fn orphan(p: Pic) {
    if let Ok(mut o) = ORPHANS.lock() {
        o.push(p.image);
    }
}

/// Lets GPUI's atlas go of a picture no longer shown, now.
pub fn let_go(p: Pic, window: &mut Window) {
    drop_orphans(window);
    let _ = window.drop_image(p.image);
}

fn drop_orphans(window: &mut Window) {
    let gone: Vec<Arc<RenderImage>> = match ORPHANS.lock() {
        Ok(mut o) => o.drain(..).collect(),
        Err(_) => return,
    };
    for image in gone {
        let _ = window.drop_image(image);
    }
}

/// How a colour shows, as straight RGBA from 0 to 1.
fn rgba_of(t: Theme, c: &Color, current: Hsla) -> raster::Rgba {
    let r: Rgba = t.color(c, current).into();
    [r.r, r.g, r.b, r.a]
}

/// `kept`'s picture, drawn again by `make` (into `w` × `h` device pixels) when `key`
/// changed, the one it replaces let go of.
fn kept_picture(
    kept: &RefCell<Option<Pic>>,
    key: u64,
    ops: Option<&Arc<Vec<Op>>>,
    window: &mut Window,
    make: impl FnOnce() -> Option<tiny_skia::Pixmap>,
) -> Option<Arc<RenderImage>> {
    drop_orphans(window);
    let fresh = kept.borrow().as_ref().map(|p| p.key) != Some(key);
    if fresh {
        let pix = make()?;
        let (w, h) = (pix.width(), pix.height());
        let buffer = image::RgbaImage::from_raw(w, h, raster::into_bgra(pix))?;
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
        let pic = Pic {
            key,
            image,
            _ops: ops.cloned(),
        };
        if let Some(old) = kept.replace(Some(pic)) {
            let _ = window.drop_image(old.image);
        }
    }
    let k = kept.borrow();
    k.as_ref().map(|p| p.image.clone())
}

/// The app's fonts, shaped and drawn by GPUI's text system, for words in a drawing
/// drawn on the CPU: at its size in device pixels, upright, smoothed in grey.
struct AppFonts {
    text: std::rc::Rc<WindowTextSystem>,
}

/// Glyphs drawn for pictures, kept, as GPUI keeps those it draws in its atlas.
type GlyphPixels = Option<(Bounds<DevicePixels>, std::rc::Rc<[u8]>)>;

thread_local! {
    static GLYPHS: RefCell<HashMap<RenderGlyphParams, GlyphPixels>> = RefCell::default();
}

impl AppFonts {
    fn line(&self, w: &raster::Words) -> ShapedLine {
        let family = if w.mono {
            crate::prefs::mono_font()
        } else {
            crate::tokens::font::UI
        };
        let run = TextRun {
            len: w.text.len(),
            font: Font {
                weight: FontWeight(w.weight),
                ..font(family)
            },
            color: black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        self.text.shape_line(
            SharedString::from(w.text.to_string()),
            px(w.size),
            &[run],
            None,
        )
    }

    fn pixels(&self, params: RenderGlyphParams) -> GlyphPixels {
        GLYPHS.with(|g| {
            if let Some(had) = g.borrow().get(&params) {
                return had.clone();
            }
            let drawn = self
                .text
                .glyph_pixels(&params)
                .ok()
                .map(|(b, data)| (b, std::rc::Rc::from(data)));
            let mut g = g.borrow_mut();
            // Words that change every frame don't keep every size they were drawn at.
            if g.len() > 4096 {
                g.clear();
            }
            g.insert(params, drawn.clone());
            drawn
        })
    }
}

impl raster::Fonts for AppFonts {
    fn measure(&self, w: &raster::Words) -> Option<[f32; 3]> {
        let line = self.line(w);
        Some([line.width.f(), line.ascent.f(), line.descent.f()])
    }

    fn glyphs(&self, w: &raster::Words, x: f32, y: f32) -> Vec<raster::Glyph> {
        let line = self.line(w);
        let mut out = Vec::new();
        for run in &line.runs {
            for g in &run.glyphs {
                // Placed as GPUI places a glyph: a quarter of a pixel across at most.
                let gx = ((x + g.position.x.f()) * 4.0).round() / 4.0;
                let gy = (y + g.position.y.f()).round();
                let whole = gx.floor();
                let params = RenderGlyphParams {
                    font_id: run.font_id,
                    glyph_id: g.id,
                    font_size: px(w.size),
                    subpixel_variant: point((((gx - whole) * 4.0).round() as u8) % 4, 0),
                    scale_factor: 1.0,
                    is_emoji: g.is_emoji,
                    subpixel_rendering: false,
                    dilation: 0,
                };
                let Some((b, data)) = self.pixels(params) else {
                    continue;
                };
                if data.is_empty() {
                    continue;
                }
                out.push(raster::Glyph {
                    x: whole as i32 + b.origin.x.0,
                    y: gy as i32 + b.origin.y.0,
                    w: b.size.width.0.max(0) as u32,
                    h: b.size.height.0.max(0) as u32,
                    data,
                    color: g.is_emoji,
                });
            }
        }
        out
    }
}

/// A drawing GPUI's paths can't draw (`Op::rich`), drawn on the CPU into a picture at
/// the screen's scale, its words too, and painted in `b`, its corners rounded by
/// `radii`. The node's transform turns it with the node (`Moved`).
#[allow(clippy::too_many_arguments)]
pub fn picture(
    ops: &Arc<Vec<Op>>,
    vb: [f32; 4],
    fill: bool,
    b: Bounds<Pixels>,
    radii: Corners<Pixels>,
    t: Theme,
    current: Hsla,
    paths: &HashMap<String, String>,
    kept: &RefCell<Option<Pic>>,
    window: &mut Window,
) {
    let s = window.scale_factor();
    let (bw, bh) = (b.size.width.f(), b.size.height.f());
    let (w, h) = ((bw * s).ceil() as u32, (bh * s).ceil() as u32);
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return;
    }
    let mut hash = DefaultHasher::new();
    (Arc::as_ptr(ops) as usize, w, h, t.p.dark).hash(&mut hash);
    // Zoomed, the part of it on show.
    vb.map(f32::to_bits).hash(&mut hash);
    // A picture that has come since, drawn again with it: hash only files this drawing uses.
    for op in ops.iter() {
        let sha = match op {
            Op::Image { file, .. } | Op::Tiles { file, .. } => file,
            _ => continue,
        };
        sha.hash(&mut hash);
        paths.get(sha).hash(&mut hash);
    }
    for c in [
        rgba_of(t, &Color::Current, current),
        rgba_of(t, &Color::Token("accent".into(), 1.0), current),
    ] {
        c.map(f32::to_bits).hash(&mut hash);
    }
    // The fonts its words are drawn in, the mono one the person's choice.
    (crate::prefs::mono_font(), crate::tokens::font::UI).hash(&mut hash);
    let key = hash.finish();
    let fonts = AppFonts {
        text: window.text_system().clone(),
    };
    let Some(image) = kept_picture(kept, key, Some(ops), window, || {
        let (vw, vh) = (vb[2].max(0.001), vb[3].max(0.001));
        let (sx, sy) = if fill {
            (bw / vw, bh / vh)
        } else {
            let k = (bw / vw).min(bh / vh);
            (k, k)
        };
        let (ox, oy) = (
            (bw - vw * sx) / 2.0 - vb[0] * sx,
            (bh - vh * sy) / 2.0 - vb[1] * sy,
        );
        let m = [sx * s, 0.0, 0.0, sy * s, ox * s, oy * s];
        let color = |c: &Color| rgba_of(t, c, current);
        let file = |sha: &str| raster::file_pixmap(paths.get(sha)?);
        Some(raster::picture(ops, m, w, h, &color, &file, &fonts)?.pixmap)
    }) else {
        return;
    };
    let _ = window.paint_image(b, b, radii, image, 0, false);
}

/// `m`'s turn and skew without its size, for a drawing's words, which are drawn upright
/// at their point: none where `m` neither turns nor skews.
pub fn turn_of(m: &[f32; 6]) -> [f32; 4] {
    if m[1].abs() < 1e-6 && m[2].abs() < 1e-6 {
        return [1.0, 0.0, 0.0, 1.0];
    }
    let n = ((m[0] * m[0] + m[1] * m[1]).sqrt() + (m[2] * m[2] + m[3] * m[3]).sqrt()) / 2.0;
    if n <= 0.0 {
        return [1.0, 0.0, 0.0, 1.0];
    }
    [m[0] / n, m[1] / n, m[2] / n, m[3] / n]
}

/// What `f` draws, turned by `l` (`turn_of`) about (`x`, `y`) in the window's pixels.
fn turned<R>(
    l: [f32; 4],
    x: f32,
    y: f32,
    window: &mut Window,
    f: impl FnOnce(&mut Window) -> R,
) -> R {
    if l == [1.0, 0.0, 0.0, 1.0] {
        return f(window);
    }
    let m = [
        l[0],
        l[2],
        x - l[0] * x - l[2] * y,
        l[1],
        l[3],
        y - l[1] * x - l[3] * y,
        0.0,
        0.0,
        1.0,
    ];
    window.with_transform(ProjectiveTransform { m }, f)
}

fn hash_color(c: &Color, h: &mut DefaultHasher) {
    std::mem::discriminant(c).hash(h);
    match c {
        Color::Token(name, a) => {
            name.hash(h);
            a.to_bits().hash(h);
        }
        Color::Rgba(n) => n.hash(h),
        Color::Shown(n, a) => {
            n.hash(h);
            a.to_bits().hash(h);
        }
        Color::Transparent | Color::Current => {}
    }
}

fn hash_paint(p: &Paint, h: &mut DefaultHasher) {
    std::mem::discriminant(p).hash(h);
    match p {
        Paint::Color(c) => hash_color(c, h),
        Paint::Linear(angle, stops) => {
            angle.to_bits().hash(h);
            for (at, c) in stops {
                at.to_bits().hash(h);
                hash_color(c, h);
            }
        }
        Paint::Radial(center, stops) => {
            center.map(f32::to_bits).hash(h);
            for (at, c) in stops {
                at.to_bits().hash(h);
                hash_color(c, h);
            }
        }
        Paint::Conic(params, stops) => {
            params.map(f32::to_bits).hash(h);
            for (at, c) in stops {
                at.to_bits().hash(h);
                hash_color(c, h);
            }
        }
    }
}

/// A box's rich paint (`Paint::rich`) in `b`, its corners rounded by `radii`.
pub fn box_paint(
    p: &Paint,
    b: Bounds<Pixels>,
    radii: Corners<Pixels>,
    t: Theme,
    current: Hsla,
    kept: &RefCell<Option<Pic>>,
    window: &mut Window,
) {
    let s = window.scale_factor();
    let (w, h) = (
        (b.size.width.f() * s).ceil() as u32,
        (b.size.height.f() * s).ceil() as u32,
    );
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return;
    }
    let mut hash = DefaultHasher::new();
    hash_paint(p, &mut hash);
    (w, h, t.p.dark).hash(&mut hash);
    rgba_of(t, &Color::Token("accent".into(), 1.0), current)
        .map(f32::to_bits)
        .hash(&mut hash);
    rgba_of(t, &Color::Current, current)
        .map(f32::to_bits)
        .hash(&mut hash);
    let Some(image) = kept_picture(kept, hash.finish(), None, window, || {
        let color = |c: &Color| rgba_of(t, c, current);
        raster::paint_box(p, w, h, &color)
    }) else {
        return;
    };
    let _ = window.paint_image(b, b, radii, image, 0, false);
}

/// A point in the drawing's space, through `m`, an affine matrix as SVG's.
fn at(m: &[f32; 6], x: f32, y: f32) -> Point<Pixels> {
    point(
        px(m[0] * x + m[2] * y + m[4]),
        px(m[1] * x + m[3] * y + m[5]),
    )
}

/// `a` then `b`: `b` applied in `a`'s space.
fn times(a: &[f32; 6], b: &[f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

fn with_alpha(mut c: Hsla, a: f32) -> Hsla {
    c.a *= a;
    c
}

/// What an ink paints, in the space `m` puts the drawing in.
fn background(t: Theme, ink: &Ink, current: Hsla, alpha: f32, m: &[f32; 6]) -> Background {
    let stops = |s: &[(f32, Color)]| -> Option<(LinearColorStop, LinearColorStop)> {
        let (a, b) = (s.first()?, s.last()?);
        Some((
            linear_color_stop(with_alpha(t.color(&a.1, current), alpha), a.0),
            linear_color_stop(with_alpha(t.color(&b.1, current), alpha), b.0),
        ))
    };
    match ink {
        Ink::Color(c) => with_alpha(t.color(c, current), alpha).into(),
        Ink::Linear([x1, y1, x2, y2], s) => {
            let (a, b) = (at(m, *x1, *y1), at(m, *x2, *y2));
            // CSS's angle: 0 is up, and it turns clockwise.
            let angle = (b.x.f() - a.x.f()).atan2(a.y.f() - b.y.f()).to_degrees();
            match stops(s) {
                Some((from, to)) => linear_gradient(angle.rem_euclid(360.0), from, to),
                None => transparent_black().into(),
            }
        }
        // Drawn on the CPU (`picture`); here only as their last colour.
        Ink::Radial(_, s) | Ink::Conic(_, s) => match s.last() {
            Some((_, c)) => with_alpha(t.color(c, current), alpha).into(),
            None => transparent_black().into(),
        },
    }
}

/// The rounded box a drawing is cut to, as the web's `svg` with rounded corners cuts what's
/// in it: its paths are cut by GPUI, and a quad that reaches a corner is drawn as a path.
#[derive(Clone, Copy)]
pub struct Cut {
    pub b: Bounds<Pixels>,
    pub r: Corners<Pixels>,
}

impl Cut {
    /// The squares at its corners its rounding cuts into, as `x0, y0, x1, y1`.
    fn corners(&self) -> [[f32; 4]; 4] {
        let (x0, y0) = (self.b.origin.x.f(), self.b.origin.y.f());
        let (x1, y1) = (x0 + self.b.size.width.f(), y0 + self.b.size.height.f());
        let r = [
            self.r.top_left.f(),
            self.r.top_right.f(),
            self.r.bottom_right.f(),
            self.r.bottom_left.f(),
        ];
        [
            [x0, y0, x0 + r[0], y0 + r[0]],
            [x1 - r[1], y0, x1, y0 + r[1]],
            [x1 - r[2], y1 - r[2], x1, y1],
            [x0, y1 - r[3], x0 + r[3], y1],
        ]
    }

    /// Whether the box `x0, y0, x1, y1` reaches into a corner it rounds.
    pub fn touches(&self, [x0, y0, x1, y1]: [f32; 4]) -> bool {
        self.corners()
            .iter()
            .any(|c| c[2] > c[0] && x0 < c[2] && x1 > c[0] && y0 < c[3] && y1 > c[1])
    }

    fn path(&self, p: Path<Pixels>) -> Path<Pixels> {
        p.clip_corners(self.b, self.r)
    }
}

/// `p`, cut to `cut` when it has one.
fn cut_path(p: Path<Pixels>, cut: Option<&Cut>) -> Path<Pixels> {
    match cut {
        Some(c) => c.path(p),
        None => p,
    }
}

/// The box around `r` (`x, y, w, h`) once `m` moves it, as `x0, y0, x1, y1`.
fn box_through(m: &[f32; 6], r: [f32; 4]) -> [f32; 4] {
    let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for (x, y) in [
        (r[0], r[1]),
        (r[0] + r[2], r[1]),
        (r[0], r[1] + r[3]),
        (r[0] + r[2], r[1] + r[3]),
    ] {
        let p = at(m, x, y);
        out = [
            out[0].min(p.x.f()),
            out[1].min(p.y.f()),
            out[2].max(p.x.f()),
            out[3].max(p.y.f()),
        ];
    }
    out
}

/// Where a drawing's `vb` goes in `b`, keeping its shape unless `fill`, as an affine
/// matrix as SVG's.
fn fit(vb: [f32; 4], fill: bool, b: Bounds<Pixels>) -> [f32; 6] {
    let (vw, vh) = (vb[2].max(0.001), vb[3].max(0.001));
    let (bw, bh) = (b.size.width.f(), b.size.height.f());
    let (sx, sy) = if fill {
        (bw / vw, bh / vh)
    } else {
        let s = (bw / vw).min(bh / vh);
        (s, s)
    };
    [
        sx,
        0.0,
        0.0,
        sy,
        b.origin.x.f() + (bw - vw * sx) / 2.0 - vb[0] * sx,
        b.origin.y.f() + (bh - vh * sy) / 2.0 - vb[1] * sy,
    ]
}

/// Whether a picture or words in a drawing in `b` reach into a corner `cut` rounds: GPUI
/// can cut its paths and quads to a rounded corner but not those, so such a drawing is
/// drawn on the CPU (`picture`), which cuts it whole. Words are placed as `ops_onto` draws
/// them, `width` giving how wide they are: their text, size in pixels, weight and whether
/// they're mono.
pub fn reaches_corners(
    ops: &[Op],
    vb: [f32; 4],
    fill: bool,
    cut: &Cut,
    width: &mut dyn FnMut(&str, f32, f32, bool) -> f32,
) -> bool {
    let mut stack = vec![fit(vb, fill, cut.b)];
    for op in ops {
        let m = *stack.last().unwrap_or(&[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let shown = match op {
            Op::Push { m: own, .. } => {
                stack.push(times(&m, own));
                continue;
            }
            Op::Pop => {
                if stack.len() > 1 {
                    stack.pop();
                }
                continue;
            }
            Op::Image { r, .. } => box_through(&m, *r),
            Op::Text {
                x,
                y,
                text,
                size,
                weight,
                mono,
                anchor,
                base,
                ..
            } => {
                let p = at(&m, *x, *y);
                let scale =
                    ((m[0] * m[0] + m[1] * m[1]).sqrt() + (m[2] * m[2] + m[3] * m[3]).sqrt()) / 2.0;
                let size = size * scale;
                let w = width(&text.replace('\n', " "), size, *weight, *mono);
                let back = match anchor.as_str() {
                    "middle" => 0.5,
                    "end" => 1.0,
                    _ => 0.0,
                };
                let x0 = p.x.f() - back * w;
                // As tall as `words` lays them out, about their middle or their baseline.
                let (top, bottom) = match base.as_str() {
                    "middle" => (p.y.f() - size * 0.625, p.y.f() + size * 0.625),
                    "hanging" => (p.y.f() - size * 0.225, p.y.f() + size * 1.025),
                    _ => (p.y.f() - size, p.y.f() + size * 0.3),
                };
                [x0, top, x0 + w, bottom]
            }
            _ => continue,
        };
        if cut.touches(shown) {
            return true;
        }
    }
    false
}

/// Dots and rects on GPUI's paths: each a quad, rounded, where nothing turns them nor
/// reaches a corner `cut` rounds, and a path otherwise. `round` is a dot's, `r` a rect's
/// corners.
#[allow(clippy::too_many_arguments)]
fn shapes(
    list: &[f32],
    per: usize,
    r: f32,
    fill: &Option<Ink>,
    fills: &[Color],
    alpha: f32,
    m: &[f32; 6],
    cut: Option<&Cut>,
    t: Theme,
    current: Hsla,
    window: &mut Window,
) {
    let flat = m[1].abs() < 1e-6 && m[2].abs() < 1e-6;
    let ink = fill.clone().unwrap_or(Ink::Color(Color::Current));
    for (i, d) in list.chunks_exact(per).enumerate() {
        let bg = match fills.get(i).or(fills.last()) {
            Some(c) => with_alpha(t.color(c, current), alpha).into(),
            None => background(t, &ink, current, alpha, m),
        };
        let (x, y, w, h, corner) = if per == 3 {
            (d[0] - d[2], d[1] - d[2], 2.0 * d[2], 2.0 * d[2], d[2])
        } else {
            (d[0], d[1], d[2], d[3], r)
        };
        if w <= 0.0 || h <= 0.0 {
            continue;
        }
        let cornered = cut.is_some_and(|c| c.touches(box_through(m, [x, y, w, h])));
        if flat && !cornered {
            let (a, b) = (at(m, x, y), at(m, x + w, y + h));
            let (l, top) = (a.x.min(b.x), a.y.min(b.y));
            let size_ = size((a.x - b.x).abs(), (a.y - b.y).abs());
            let k = corner * m[0].abs().min(m[3].abs());
            window.paint_quad(
                gpui_kit::fill(Bounds::new(point(l, top), size_), bg).corner_radii(px(k)),
            );
        } else {
            let d = if per == 3 {
                ellipse_segs(d[0], d[1], d[2])
            } else {
                rect_segs(x, y, w, h, corner)
            };
            if let Some(p) = path_of(&d, m, PathBuilder::fill()) {
                window.paint_path(cut_path(p, cut), bg);
            }
        }
    }
}

fn ellipse_segs(cx_: f32, cy: f32, r: f32) -> Vec<Seg> {
    let k = 0.552_284_8 * r;
    vec![
        Seg::M(cx_ + r, cy),
        Seg::C(cx_ + r, cy + k, cx_ + k, cy + r, cx_, cy + r),
        Seg::C(cx_ - k, cy + r, cx_ - r, cy + k, cx_ - r, cy),
        Seg::C(cx_ - r, cy - k, cx_ - k, cy - r, cx_, cy - r),
        Seg::C(cx_ + k, cy - r, cx_ + r, cy - k, cx_ + r, cy),
        Seg::Z,
    ]
}

fn rect_segs(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<Seg> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r == 0.0 {
        return vec![
            Seg::M(x, y),
            Seg::L(x + w, y),
            Seg::L(x + w, y + h),
            Seg::L(x, y + h),
            Seg::Z,
        ];
    }
    let k = 0.552_284_8 * r;
    vec![
        Seg::M(x + r, y),
        Seg::L(x + w - r, y),
        Seg::C(x + w - r + k, y, x + w, y + r - k, x + w, y + r),
        Seg::L(x + w, y + h - r),
        Seg::C(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h),
        Seg::L(x + r, y + h),
        Seg::C(x + r - k, y + h, x, y + h - r + k, x, y + h - r),
        Seg::L(x, y + r),
        Seg::C(x, y + r - k, x + r - k, y, x + r, y),
        Seg::Z,
    ]
}

fn path_of(d: &[Seg], m: &[f32; 6], mut b: PathBuilder) -> Option<Path<Pixels>> {
    let mut open = false;
    for s in d {
        match *s {
            Seg::M(x, y) => {
                if open {
                    b.close();
                }
                b.move_to(at(m, x, y));
                open = true;
            }
            Seg::L(x, y) => b.line_to(at(m, x, y)),
            Seg::C(x1, y1, x2, y2, x, y) => {
                b.cubic_bezier_to(at(m, x, y), at(m, x1, y1), at(m, x2, y2))
            }
            Seg::Q(x1, y1, x, y) => b.curve_to(at(m, x, y), at(m, x1, y1)),
            Seg::Z => {
                b.close();
                open = false;
            }
        }
    }
    b.build().ok()
}

/// The words `text` painted with their `anchor` (0 start, 0.5 middle, 1 end) at x and
/// their middle at y, or their baseline when `baseline` says so.
#[allow(clippy::too_many_arguments)]
pub fn words(
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    weight: f32,
    mono: bool,
    color: Hsla,
    anchor: f32,
    baseline: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let text: String = text.replace('\n', " ");
    if text.is_empty() {
        return 0.0;
    }
    let line = shaped(text, size, weight, mono, color, window);
    let w = line.width.f();
    let h = size * 1.25;
    let top = if baseline {
        y - line.ascent.f() - (h - (line.ascent.f() + line.descent.f())) / 2.0
    } else {
        y - h / 2.0
    };
    let _ = line.paint(
        point(px(x - w * anchor), px(top)),
        px(h),
        TextAlign::Left,
        None,
        window,
        cx,
    );
    w
}

/// `text` laid out on a line as `words` paints it.
fn shaped(
    text: String,
    size: f32,
    weight: f32,
    mono: bool,
    color: Hsla,
    window: &mut Window,
) -> ShapedLine {
    let family = if mono {
        crate::prefs::mono_font()
    } else {
        crate::tokens::font::UI
    };
    let run = TextRun {
        len: text.len(),
        font: Font {
            weight: FontWeight(weight),
            ..font(family)
        },
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(SharedString::from(text), px(size), &[run], None)
}

/// How wide `words` paints `text` at `size` pixels, with its weight, mono or not.
pub fn words_width(text: &str, size: f32, weight: f32, mono: bool, window: &mut Window) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    shaped(text.to_string(), size, weight, mono, black(), window)
        .width
        .f()
}

/// How wide `text` is, at `size`.
fn width_of(text: &str, size: f32, window: &mut Window) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let run = TextRun {
        len: text.len(),
        font: font(crate::tokens::font::UI),
        color: black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(SharedString::from(text.to_string()), px(size), &[run], None)
        .width
        .f()
}

/// A drawing's ops, its `vb` scaled into `b`, keeping its shape unless `fill`, and
/// turned, scaled or skewed by `tf`, the node's transform, when it has one. `paths`
/// are where its pictures' files are, by SHA-256; one not there yet is left out. With
/// `cut`, the rounded corners of its box, it's cut to its box with those corners, as the
/// web's `svg` cuts what's in it.
#[allow(clippy::too_many_arguments)]
pub fn drawing(
    ops: &[Op],
    vb: [f32; 4],
    fill: bool,
    tf: Option<[f32; 6]>,
    b: Bounds<Pixels>,
    cut: Option<Corners<Pixels>>,
    t: Theme,
    current: Hsla,
    paths: &HashMap<String, String>,
    window: &mut Window,
    cx: &mut App,
) {
    let fit = fit(vb, fill, b);
    let m = match tf {
        Some(tf) => times(&tf, &fit),
        None => fit,
    };
    let rounded = cut.filter(|r| {
        [r.top_left, r.top_right, r.bottom_right, r.bottom_left]
            .iter()
            .any(|c| c.f() > 0.0)
    });
    match rounded {
        Some(r) => {
            let cut = Cut { b, r };
            window.with_content_mask(Some(ContentMask { bounds: b }), |window| {
                ops_onto(ops, m, Some(&cut), t, current, paths, window, cx)
            })
        }
        None => ops_onto(ops, m, None, t, current, paths, window, cx),
    }
}

/// A drawing's ops on GPUI's paths, `m` putting its space in the window, cut to `cut`.
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn ops_onto(
    ops: &[Op],
    m: [f32; 6],
    cut: Option<&Cut>,
    t: Theme,
    current: Hsla,
    paths: &HashMap<String, String>,
    window: &mut Window,
    cx: &mut App,
) {
    let mut stack: Vec<([f32; 6], f32)> = vec![(m, 1.0)];
    for op in ops {
        let (m, group_alpha) = *stack
            .last()
            .unwrap_or(&([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 1.0));
        let scale = ((m[0] * m[0] + m[1] * m[1]).sqrt() + (m[2] * m[2] + m[3] * m[3]).sqrt()) / 2.0;
        match op {
            Op::Push { m: own, alpha, .. } => stack.push((times(&m, own), group_alpha * alpha)),
            Op::Dots {
                xyr,
                fill,
                fills,
                alpha,
                ..
            } => shapes(
                xyr,
                3,
                0.0,
                fill,
                fills,
                group_alpha * alpha,
                &m,
                cut,
                t,
                current,
                window,
            ),
            Op::Rects {
                xywh,
                r,
                fill,
                fills,
                alpha,
                ..
            } => shapes(
                xywh,
                4,
                *r,
                fill,
                fills,
                group_alpha * alpha,
                &m,
                cut,
                t,
                current,
                window,
            ),
            // Drawn on the CPU (`picture`).
            Op::Pixels { .. } | Op::Tiles { .. } => {}
            Op::Pop => {
                if stack.len() > 1 {
                    stack.pop();
                }
            }
            Op::Path {
                d,
                fill,
                stroke,
                sw,
                dash,
                round_cap,
                round_join,
                alpha,
                draw,
                ..
            } => {
                let a = group_alpha * alpha;
                if let Some(ink) = fill {
                    if let Some(p) = path_of(d, &m, PathBuilder::fill()) {
                        window.paint_path(cut_path(p, cut), background(t, ink, current, a, &m));
                    }
                }
                // A stroke drawing in is as much of the path's length as it says.
                let part;
                let d = if *draw < 1.0 {
                    part = super::motion::trimmed(d, *draw);
                    &part
                } else {
                    d
                };
                if let Some(ink) = stroke.as_ref().filter(|_| !d.is_empty()) {
                    let mut builder = PathBuilder::stroke(px((sw * scale).max(0.5)));
                    if !dash.is_empty() {
                        let scaled: Vec<Pixels> = dash.iter().map(|d| px(d * scale)).collect();
                        builder = builder.dash_array(&scaled);
                    }
                    if let Some(p) = path_of(d, &m, builder) {
                        window.paint_path(cut_path(p, cut), background(t, ink, current, a, &m));
                    }
                    if *round_cap || *round_join {
                        if let Ink::Color(c) = ink {
                            let color = with_alpha(t.color(c, current), a);
                            for p in rounds(d, &m, *round_cap, *round_join) {
                                let r = (sw * scale / 2.0).max(0.25);
                                let (x, y) = (p.x.f(), p.y.f());
                                // One in a corner the drawing is cut to, as a path, cut.
                                let near = [x - r, y - r, x + r, y + r];
                                if let Some(c) = cut.filter(|c| c.touches(near)) {
                                    let dot = ellipse_segs(x, y, r);
                                    let id = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                                    if let Some(p) = path_of(&dot, &id, PathBuilder::fill()) {
                                        window.paint_path(c.path(p), color);
                                    }
                                    continue;
                                }
                                window.paint_quad(
                                    gpui_kit::fill(
                                        Bounds::new(
                                            point(p.x - px(r), p.y - px(r)),
                                            size(px(2.0 * r), px(2.0 * r)),
                                        ),
                                        color,
                                    )
                                    .corner_radii(px(r)),
                                );
                            }
                        }
                    }
                }
            }
            Op::Text {
                x,
                y,
                text,
                size,
                weight,
                mono,
                fill,
                anchor,
                base,
                alpha,
                ..
            } => {
                let color = match fill {
                    Some(Ink::Color(c)) => t.color(c, current),
                    _ => current,
                };
                let p = at(&m, *x, *y);
                let anchor = match anchor.as_str() {
                    "middle" => 0.5,
                    "end" => 1.0,
                    _ => 0.0,
                };
                let size = size * scale;
                let y = match base.as_str() {
                    "middle" => p.y.f(),
                    "hanging" => p.y.f() + size * 0.4,
                    _ => p.y.f(),
                };
                turned(turn_of(&m), p.x.f(), p.y.f(), window, |window| {
                    words(
                        text,
                        p.x.f(),
                        y,
                        size,
                        *weight,
                        *mono,
                        with_alpha(color, group_alpha * alpha),
                        anchor,
                        base != "middle" && base != "hanging",
                        window,
                        cx,
                    )
                });
            }
            Op::Image { file, r, flip, .. } => {
                let Some(path) = paths.get(file) else {
                    continue;
                };
                // Its box through the drawing's matrix, upright: on a turned or skewed
                // canvas, the box around the turned one.
                let corners = [
                    at(&m, r[0], r[1]),
                    at(&m, r[0] + r[2], r[1]),
                    at(&m, r[0], r[1] + r[3]),
                    at(&m, r[0] + r[2], r[1] + r[3]),
                ];
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for p in corners {
                    (x0, x1) = (x0.min(p.x.f()), x1.max(p.x.f()));
                    (y0, y1) = (y0.min(p.y.f()), y1.max(p.y.f()));
                }
                let source = Resource::Path(Arc::from(std::path::Path::new(path)));
                let Some(Ok(image)) = window.use_asset::<ImgResourceLoader>(&source, cx) else {
                    continue;
                };
                let s = image.size(0);
                let shown = [x0, y0, x1 - x0, y1 - y0];
                // A part of a picture is drawn on the CPU (`Op::rich`).
                let c = cover(shown, s.width.0 as f32, s.height.0 as f32);
                let at = Bounds::new(point(px(x0), px(y0)), size(px(shown[2]), px(shown[3])));
                let whole = Bounds::new(point(px(c[0]), px(c[1])), size(px(c[2]), px(c[3])));
                if flip[0] || flip[1] {
                    // Mirrored about the box's middle, in the scene's scaled pixels.
                    let k = window.scale_factor();
                    let (mx, my) = ((x0 + shown[2] / 2.0) * k, (y0 + shown[3] / 2.0) * k);
                    let mirror = TransformationMatrix::unit()
                        .translate(point(ScaledPixels(mx), ScaledPixels(my)))
                        .scale(size(
                            if flip[0] { -1.0 } else { 1.0 },
                            if flip[1] { -1.0 } else { 1.0 },
                        ))
                        .translate(point(ScaledPixels(-mx), ScaledPixels(-my)));
                    let _ = window.paint_image_transformed(
                        at,
                        whole,
                        Corners::default(),
                        image,
                        0,
                        false,
                        mirror,
                    );
                } else {
                    let _ = window.paint_image(at, whole, Corners::default(), image, 0, false);
                }
            }
        }
    }
}

/// Where a picture `iw` by `ih` goes to cover the box `x, y, w, h`, as the web
/// renderer's SVG puts it (`xMidYMid slice`): scaled to fill it, its middle on the
/// box's, with what's outside the box cut.
pub fn cover(r: [f32; 4], iw: f32, ih: f32) -> [f32; 4] {
    if iw <= 0.0 || ih <= 0.0 {
        return r;
    }
    let s = (r[2] / iw).max(r[3] / ih);
    let (w, h) = (iw * s, ih * s);
    [r[0] + (r[2] - w) / 2.0, r[1] + (r[3] - h) / 2.0, w, h]
}

/// An arc of a circle around (cx, cy), from `from` to `to` as fractions of a turn from
/// the top, clockwise, as points.
fn arc(cx_: f32, cy: f32, r: f32, from: f32, to: f32) -> Vec<Point<Pixels>> {
    let steps = (((to - from).abs() * 96.0).ceil() as usize).max(2);
    (0..=steps)
        .map(|i| {
            let f = from + (to - from) * i as f32 / steps as f32;
            let a = f * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            point(px(cx_ + r * a.cos()), px(cy + r * a.sin()))
        })
        .collect()
}

/// A ring's track and how far along it is, in `b`, through `tf` when it's transformed.
pub fn ring(
    b: Bounds<Pixels>,
    value: f32,
    width: f32,
    track: Hsla,
    color: Hsla,
    tf: Option<[f32; 6]>,
    window: &mut Window,
) {
    let (w, h) = (b.size.width.f(), b.size.height.f());
    let r = (w.min(h) - width) / 2.0;
    let (cx_, cy) = (b.origin.x.f() + w / 2.0, b.origin.y.f() + h / 2.0);
    let moved = |q: Point<Pixels>| match &tf {
        Some(m) => at(m, q.x.f(), q.y.f()),
        None => q,
    };
    let width = match &tf {
        Some(m) => {
            width * ((m[0] * m[0] + m[1] * m[1]).sqrt() + (m[2] * m[2] + m[3] * m[3]).sqrt()) / 2.0
        }
        None => width,
    };
    for (from, to, c) in [(0.0, 1.0, track), (0.0, value, color)] {
        if to - from <= 0.0 {
            continue;
        }
        let pts = arc(cx_, cy, r, from, to);
        let mut p = PathBuilder::stroke(px(width));
        p.move_to(moved(pts[0]));
        for q in &pts[1..] {
            p.line_to(moved(*q));
        }
        if let Ok(path) = p.build() {
            window.paint_path(path, c);
        }
    }
}

/// The x ticks whose words a chart shows, by where each tick's words would sit (their
/// left and right ends): every one where they clear each other, and where they'd run
/// together, every second, third and so on, the fewest skipped that clear each other,
/// always with the first and the last, as design/weft.js does on the web.
pub fn x_words_shown(spans: &[(f32, f32)]) -> Vec<usize> {
    const GAP: f32 = 6.0;
    let Some(last) = spans.len().checked_sub(1) else {
        return Vec::new();
    };
    for k in 1..=spans.len() {
        let mut kept: Vec<usize> = (0..spans.len())
            .filter(|&i| i % k == 0 && (i == last || spans[i].1 + GAP <= spans[last].0))
            .collect();
        if kept.last() != Some(&last) {
            kept.push(last);
        }
        if kept
            .windows(2)
            .all(|p| spans[p[1]].0 >= spans[p[0]].1 + GAP)
        {
            return kept;
        }
    }
    vec![0]
}

/// Where a chart's plot goes in `b`, with room for its ticks' words.
pub fn plot_of(ch: &Chart, b: Bounds<Pixels>, window: &mut Window) -> Bounds<Pixels> {
    if ch.kind == "pie" || ch.kind == "donut" {
        return b;
    }
    if ch.kind == "sparkline" {
        return Bounds::new(
            point(b.origin.x + px(2.0), b.origin.y + px(2.0)),
            size(b.size.width - px(4.0), b.size.height - px(4.0)),
        );
    }
    let left = if ch.y_labels && !ch.y.is_empty() {
        ch.y.iter()
            .map(|(_, l)| width_of(l, 11.0, window))
            .fold(0.0, f32::max)
            + 8.0
    } else {
        4.0
    };
    let bottom = if ch.x_labels && !ch.x.is_empty() {
        20.0
    } else {
        4.0
    };
    let right = 6.0;
    let top = goal_room(ch);
    Bounds::new(
        point(b.origin.x + px(left), b.origin.y + px(top)),
        size(
            (b.size.width - px(left + right)).max(px(1.0)),
            (b.size.height - px(top + bottom)).max(px(1.0)),
        ),
    )
}

/// The room over a chart's plot: more for bars across with a goal, whose words go
/// over the plot, at the top of their line down it.
fn goal_room(ch: &Chart) -> f32 {
    if ch.kind == "hbar" && ch.goal.is_some() {
        20.0
    } else {
        6.0
    }
}

/// Which tip is nearest `x`, a fraction across the plot (for bars across, `y`, a
/// fraction up it: their rows), or for a pie the slice at the point `(fx, fy)` from
/// its middle.
pub fn tip_at(ch: &Chart, fx: f32, fy: f32) -> Option<usize> {
    if ch.tips.is_empty() {
        return None;
    }
    if ch.kind == "pie" || ch.kind == "donut" {
        let r = (fx * fx + fy * fy).sqrt();
        if r > 1.0 || r < ch.hole {
            return None;
        }
        let turn = (fx.atan2(-fy) / std::f32::consts::TAU).rem_euclid(1.0);
        let slices = &ch.series.first()?.slices;
        return slices.iter().position(|s| turn >= s[0] && turn < s[1]);
    }
    if !(0.0..=1.0).contains(&fx) || !(0.0..=1.0).contains(&fy) {
        return None;
    }
    let along = if ch.kind == "hbar" { fy } else { fx };
    ch.tips
        .iter()
        .enumerate()
        .filter_map(|(i, t)| t.at.map(|a| (i, (a - along).abs())))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The tip a bar is at: the one nearest its middle along the chart's x (for bars
/// across, up its rows).
pub fn tip_of_bar(ch: &Chart, q: &[f32; 4]) -> Option<usize> {
    let mid = if ch.kind == "hbar" {
        (q[2] + q[3]) / 2.0
    } else {
        (q[0] + q[1]) / 2.0
    };
    ch.tips
        .iter()
        .enumerate()
        .filter_map(|(i, t)| t.at.map(|a| (i, (a - mid).abs())))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// What a press at `(fx, fy)` picks, as fractions of the plot (for a pie, from its
/// middle, as `tip_at` takes them): the tip, and the series of the bar under it or the
/// point nearest it, where there's more than one.
pub fn pick_at(ch: &Chart, fx: f32, fy: f32) -> Option<(usize, Option<usize>)> {
    if ch.kind == "pie" || ch.kind == "donut" {
        return tip_at(ch, fx, fy).map(|k| (k, None));
    }
    let across = ch.kind == "hbar";
    for (si, s) in ch.series.iter().enumerate() {
        for q in &s.bars {
            let (along, up) = if across { (fy, fx) } else { (fx, fy) };
            let (a0, a1, v0, v1) = if across {
                (q[2], q[3], q[0], q[1])
            } else {
                (q[0], q[1], q[2], q[3])
            };
            if along >= a0 && along <= a1 && up >= v0.min(v1) - 0.02 && up <= v0.max(v1) + 0.02 {
                return tip_of_bar(ch, q).map(|k| (k, Some(si)));
            }
        }
    }
    let k = tip_at(ch, fx, fy)?;
    let at = ch.tips.get(k)?.at?;
    // The series whose point at that x is nearest the pointer.
    let series = ch
        .series
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let q = s.points.iter().find(|q| (q[0] - at).abs() < 0.0001)?;
            Some((i, (q[1] - fy).abs()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i);
    Some((k, series))
}

/// The first and last tips inside a brush from `a` to `b`, fractions across the plot,
/// or none when it holds none.
pub fn band_tips(ch: &Chart, a: f32, b: f32) -> Option<(usize, usize)> {
    let (lo, hi) = (a.min(b), a.max(b));
    let inside: Vec<usize> = ch
        .tips
        .iter()
        .enumerate()
        .filter(|(_, t)| t.at.is_some_and(|x| x >= lo - 0.0001 && x <= hi + 0.0001))
        .map(|(i, _)| i)
        .collect();
    Some((*inside.first()?, *inside.last()?))
}

/// A line through `pts`, curved through them when `smooth` (Catmull-Rom).
fn line_through(pts: &[Point<Pixels>], smooth: bool, b: &mut PathBuilder) {
    let Some(first) = pts.first() else {
        return;
    };
    b.move_to(*first);
    if !smooth || pts.len() < 3 {
        for p in &pts[1..] {
            b.line_to(*p);
        }
        return;
    }
    for i in 0..pts.len() - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let (p1, p2) = (pts[i], pts[i + 1]);
        let p3 = pts[(i + 2).min(pts.len() - 1)];
        let c1 = point(p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
        let c2 = point(p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
        b.cubic_bezier_to(p2, c1, c2);
    }
}

fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b): (Rgba, Rgba) = (a.into(), b.into());
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
    .into()
}

/// How see-through a chart's bars, slices and dots are beside the one picked.
const UNPICKED: f32 = 0.28;

/// A chart, in `b`, with the tip `hover` shown, the tip picked marked and the others
/// faded, and a brush's band from one fraction across the plot to another.
#[allow(clippy::too_many_arguments)]
pub fn chart(
    ch: &Chart,
    b: Bounds<Pixels>,
    t: Theme,
    hover: Option<usize>,
    band: Option<(f32, f32)>,
    window: &mut Window,
    cx: &mut App,
) {
    let p = t.p;
    let ink3 = p.ink_3;
    let picked = ch.picked.filter(|k| *k < ch.tips.len());
    let picked_at = picked.and_then(|k| ch.tips[k].at);
    let plot = plot_of(ch, b, window);
    let (x0, y0) = (plot.origin.x.f(), plot.origin.y.f());
    let (w, h) = (plot.size.width.f(), plot.size.height.f());
    let fx = |f: f32| x0 + f * w;
    let fy = |f: f32| y0 + h - f * h;
    let series_color = |i: usize| -> Hsla {
        ch.series
            .get(i)
            .and_then(|s| s.color.as_ref())
            .map(|c| t.color(c, p.ink))
            .unwrap_or_else(|| t.color(&Color::Token(format!("chart-{}", i % 8 + 1), 1.0), p.ink))
    };
    let round = ch.kind == "pie" || ch.kind == "donut";
    // Bars across: the instance placed them, value along x and rows along y.
    let across = ch.kind == "hbar";
    if !round && ch.kind != "sparkline" {
        // The grid, under everything.
        if ch.grid == "y" || ch.grid == "both" {
            for (at, _) in &ch.y {
                let y = fy(*at);
                window.paint_quad(fill(
                    Bounds::new(point(px(x0), px(y)), size(px(w), px(1.0))),
                    with_alpha(p.line, 0.8),
                ));
            }
        }
        if ch.grid == "x" || ch.grid == "both" {
            for (at, _) in &ch.x {
                let x = fx(*at);
                window.paint_quad(fill(
                    Bounds::new(point(px(x), px(y0)), size(px(1.0), px(h))),
                    with_alpha(p.line, 0.8),
                ));
            }
        }
        if ch.y_labels {
            for (at, label) in &ch.y {
                let lit = across && picked_at.is_some_and(|a| (a - at).abs() < 0.0001);
                words(
                    label,
                    x0 - 8.0,
                    fy(*at),
                    11.0,
                    if lit { 600.0 } else { 400.0 },
                    false,
                    if lit { p.ink } else { ink3 },
                    1.0,
                    false,
                    window,
                    cx,
                );
            }
        }
        if ch.x_labels {
            let n = ch.x.len();
            // The first and last keep inside the plot.
            let anchors: Vec<f32> =
                ch.x.iter()
                    .enumerate()
                    .map(|(i, (at, _))| {
                        if n > 1 && i == 0 && *at < 0.02 {
                            0.0
                        } else if n > 1 && i == n - 1 && *at > 0.98 {
                            1.0
                        } else {
                            0.5
                        }
                    })
                    .collect();
            let spans: Vec<(f32, f32)> =
                ch.x.iter()
                    .zip(&anchors)
                    .map(|((at, label), anchor)| {
                        let w = words_width(label, 11.0, 400.0, false, window);
                        let from = fx(*at) - w * anchor;
                        (from, from + w)
                    })
                    .collect();
            for i in x_words_shown(&spans) {
                let (at, label) = &ch.x[i];
                let anchor = anchors[i];
                // The picked one's words in ink, bolder.
                let lit = !across && picked_at.is_some_and(|a| (a - at).abs() < 0.0001);
                words(
                    label,
                    fx(*at),
                    y0 + h + 12.0,
                    11.0,
                    if lit { 600.0 } else { 400.0 },
                    false,
                    if lit { p.ink } else { ink3 },
                    anchor,
                    false,
                    window,
                    cx,
                );
            }
        }
    }
    // Faded beside the one picked.
    let fade = |c: Hsla, lit: bool| {
        if picked.is_some() && !lit {
            with_alpha(c, c.a * UNPICKED)
        } else {
            c
        }
    };
    for (i, s) in ch.series.iter().enumerate() {
        let color = series_color(i);
        match s.mark.as_str() {
            "line" | "area" => {
                let pts: Vec<Point<Pixels>> = s
                    .points
                    .iter()
                    .map(|q| point(px(fx(q[0])), px(fy(q[1]))))
                    .collect();
                if pts.len() >= 2 && s.mark == "area" {
                    let mut area = PathBuilder::fill();
                    line_through(&pts, s.smooth, &mut area);
                    // Down to its base, back along it.
                    let stacked = s.points.iter().any(|q| q[2] != 0.0);
                    if stacked {
                        for q in s.points.iter().rev() {
                            area.line_to(point(px(fx(q[0])), px(fy(q[2]))));
                        }
                    } else {
                        area.line_to(point(pts[pts.len() - 1].x, px(fy(0.0))));
                        area.line_to(point(pts[0].x, px(fy(0.0))));
                    }
                    area.close();
                    if let Ok(path) = area.build() {
                        window.paint_path(path, with_alpha(color, 0.18));
                    }
                }
                if pts.len() >= 2 {
                    let mut line =
                        PathBuilder::stroke(px(if ch.kind == "sparkline" { 1.5 } else { 2.0 }));
                    line_through(&pts, s.smooth, &mut line);
                    if let Ok(path) = line.build() {
                        window.paint_path(path, color);
                    }
                }
                if s.dots {
                    for c in pts {
                        let bounds =
                            Bounds::new(point(c.x - px(4.), c.y - px(4.)), size(px(8.), px(8.)));
                        window.paint_quad(
                            fill(bounds, p.bg)
                                .corner_radii(px(4.))
                                .border_widths(px(1.6))
                                .border_color(color),
                        );
                    }
                }
            }
            "bar" => {
                for q in &s.bars {
                    let (l, r) = (fx(q[0]), fx(q[1]));
                    let (top, bottom) = (fy(q[3]), fy(q[2]));
                    let bounds = Bounds::new(
                        point(px(l), px(top)),
                        size(px((r - l).max(1.0)), px((bottom - top).max(0.0))),
                    );
                    // Its end rounded: a column's top, or a bar across's right.
                    let corners = if across {
                        let radius = px(((bottom - top) / 4.0).min(3.0));
                        Corners {
                            top_left: px(0.0),
                            top_right: radius,
                            bottom_right: radius,
                            bottom_left: px(0.0),
                        }
                    } else {
                        let radius = px(((r - l) / 4.0).min(3.0));
                        Corners {
                            top_left: radius,
                            top_right: radius,
                            bottom_right: px(0.0),
                            bottom_left: px(0.0),
                        }
                    };
                    let lit = picked.is_some() && tip_of_bar(ch, q) == picked;
                    window.paint_quad(fill(bounds, fade(color, lit)).corner_radii(corners));
                }
            }
            "dot" => {
                for q in &s.points {
                    let r = if q[2] > 0.0 { q[2] } else { 3.5 };
                    let c = point(px(fx(q[0])), px(fy(q[1])));
                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(c.x - px(r), c.y - px(r)),
                                size(px(2.0 * r), px(2.0 * r)),
                            ),
                            fade(
                                with_alpha(color, 0.85),
                                picked_at.is_some_and(|a| (a - q[0]).abs() < 0.0001),
                            ),
                        )
                        .corner_radii(px(r)),
                    );
                }
            }
            "slices" => {
                let (cx_, cy) = (x0 + w / 2.0, y0 + h / 2.0);
                let r = w.min(h) / 2.0 - 2.0;
                for (k, sl) in s.slices.iter().enumerate() {
                    let c = s
                        .colors
                        .get(k)
                        .map(|c| t.color(c, p.ink))
                        .unwrap_or_else(|| series_color(k));
                    let c = fade(c, picked == Some(k));
                    let lift = if hover == Some(k) || picked == Some(k) {
                        3.0
                    } else {
                        0.0
                    };
                    let outer = arc(cx_, cy, r + lift, sl[0], sl[1]);
                    let mut path = PathBuilder::fill();
                    path.move_to(outer[0]);
                    for q in &outer[1..] {
                        path.line_to(*q);
                    }
                    if ch.hole > 0.0 {
                        let inner = arc(cx_, cy, r * ch.hole, sl[1], sl[0]);
                        for q in &inner {
                            path.line_to(*q);
                        }
                    } else {
                        path.line_to(point(px(cx_), px(cy)));
                    }
                    path.close();
                    if let Ok(built) = path.build() {
                        window.paint_path(built, c);
                    }
                    // A thin gap between slices, in the chat's own colour.
                    let edge = arc(cx_, cy, r + lift, sl[0], sl[0]);
                    let mut gap = PathBuilder::stroke(px(1.5));
                    gap.move_to(point(px(cx_), px(cy)));
                    gap.line_to(edge[0]);
                    if let Ok(built) = gap.build() {
                        window.paint_path(built, p.bg);
                    }
                }
                if ch.hole > 0.0 {
                    let hole = r * ch.hole;
                    window.paint_quad(
                        fill(
                            Bounds::new(
                                point(px(cx_ - hole), px(cy - hole)),
                                size(px(2.0 * hole), px(2.0 * hole)),
                            ),
                            p.bg,
                        )
                        .corner_radii(px(hole)),
                    );
                }
            }
            "cells" => {
                let from = s
                    .colors
                    .first()
                    .map(|c| t.color(c, p.ink))
                    .unwrap_or(p.raised_2);
                let to = s.colors.get(1).map(|c| t.color(c, p.ink)).unwrap_or(color);
                for q in &s.cells {
                    let (l, r) = (fx(q[0]), fx(q[1]));
                    let (top, bottom) = (fy(q[3]), fy(q[2]));
                    let bounds = Bounds::new(
                        point(px(l + 1.0), px(top + 1.0)),
                        size(
                            px((r - l - 2.0).max(1.0)),
                            px((bottom - top - 2.0).max(1.0)),
                        ),
                    );
                    window.paint_quad(fill(bounds, mix(from, to, q[4])).corner_radii(px(3.0)));
                }
            }
            _ => {}
        }
    }
    // The point picked on a line: a line down at its x, and each series' point there.
    if let (Some(at), false, false) = (picked_at, round, across) {
        if ch
            .series
            .iter()
            .any(|s| s.mark == "line" || s.mark == "area")
        {
            point_marks(ch, at, fx, fy, y0, h, &series_color, p, window);
        }
    }
    // A brush being dragged: a band across the plot from where it started, and the
    // tips it holds, first and last, in a box at its top.
    if let (Some((a, z)), false) = (band, round) {
        let (l, r) = (fx(a.min(z).clamp(0.0, 1.0)), fx(a.max(z).clamp(0.0, 1.0)));
        window.paint_quad(fill(
            Bounds::new(point(px(l), px(y0)), size(px((r - l).max(1.0)), px(h))),
            with_alpha(p.ink, 0.07),
        ));
        for x in [l, r] {
            window.paint_quad(fill(
                Bounds::new(point(px(x), px(y0)), size(px(1.0), px(h))),
                p.ink_3,
            ));
        }
        if let Some((k0, k1)) = band_tips(ch, a, z) {
            let label = if k0 == k1 {
                ch.tips[k0].title.clone()
            } else {
                format!("{} – {}", ch.tips[k0].title, ch.tips[k1].title)
            };
            let bw = width_of(&label, 12.0, window) + 20.0;
            let mid = ((l + r) / 2.0).clamp(
                b.origin.x.f() + bw / 2.0,
                b.origin.x.f() + b.size.width.f() - bw / 2.0,
            );
            let top = y0 + 4.0;
            window.paint_quad(
                fill(
                    Bounds::new(point(px(mid - bw / 2.0), px(top)), size(px(bw), px(26.0))),
                    p.raised,
                )
                .corner_radii(px(8.0))
                .border_widths(px(1.0))
                .border_color(p.line),
            );
            words(
                &label,
                mid,
                top + 13.0,
                12.0,
                600.0,
                false,
                p.ink,
                0.5,
                false,
                window,
                cx,
            );
        }
    }
    if let Some((at, label)) = &ch.goal {
        // A line at its value: across a chart of columns, down one of bars across, its
        // words at the top, on the side with room.
        let mut line = PathBuilder::stroke(px(1.0)).dash_array(&[px(4.0), px(3.0)]);
        let (lx, ly, anchor) = if across {
            let x = fx(*at);
            line.move_to(point(px(x), px(y0 - 4.0)));
            line.line_to(point(px(x), px(y0 + h)));
            if *at > 0.7 {
                (x - 4.0, y0 - 8.0, 1.0)
            } else {
                (x + 4.0, y0 - 8.0, 0.0)
            }
        } else {
            let y = fy(*at);
            line.move_to(point(px(x0), px(y)));
            line.line_to(point(px(x0 + w), px(y)));
            (x0 + w - 2.0, y - 8.0, 1.0)
        };
        if let Ok(path) = line.build() {
            window.paint_path(path, p.ink_3);
        }
        words(
            label, lx, ly, 11.0, 500.0, false, p.ink_2, anchor, false, window, cx,
        );
    }
    // What's under the pointer.
    let Some(k) = hover else {
        return;
    };
    let Some(tip) = ch.tips.get(k) else {
        return;
    };
    let mut anchor_x = x0 + w / 2.0;
    // Its box at the top, or for bars across off its row (tip_across).
    let tip_top = b.origin.y.f() + 2.0;
    let mut row = None;
    if across {
        if let Some(at) = tip.at {
            let y = fy(at);
            window.paint_quad(fill(
                Bounds::new(point(px(x0), px(y)), size(px(w), px(1.0))),
                with_alpha(p.ink_3, 0.6),
            ));
            row = Some(row_of(ch, at, fx, fy));
        }
    } else if !round {
        if let Some(at) = tip.at {
            anchor_x = fx(at);
            point_marks(ch, at, fx, fy, y0, h, &series_color, p, window);
        }
    }
    // Its box: the title, then each value with its series' colour.
    let lines: Vec<(String, Option<Hsla>)> = std::iter::once((tip.title.clone(), None))
        .chain(tip.values.iter().enumerate().map(|(i, v)| {
            let c = if round {
                ch.series
                    .first()
                    .and_then(|s| s.colors.get(k))
                    .map(|c| t.color(c, p.ink))
            } else {
                Some(series_color(i))
            };
            let name = if round || ch.series.len() < 2 {
                v.clone()
            } else {
                match ch.series.get(i) {
                    Some(s) if !s.name.is_empty() => format!("{}  {}", s.name, v),
                    _ => v.clone(),
                }
            };
            (name, c)
        }))
        .collect();
    let widest = lines
        .iter()
        .map(|(l, c)| width_of(l, 12.0, window) + if c.is_some() { 14.0 } else { 0.0 })
        .fold(0.0, f32::max);
    let (bw, bh) = (widest + 20.0, lines.len() as f32 * 18.0 + 12.0);
    let (left, top) = match row {
        Some(r) => {
            let (ox, oy) = (b.origin.x.f(), b.origin.y.f());
            let (l, t) = tip_across(
                r.offset(-ox, -oy),
                (bw, bh),
                (b.size.width.f(), b.size.height.f()),
                anchor_x - ox,
            );
            (l + ox, t + oy)
        }
        None => {
            let mut left = anchor_x + 10.0;
            if left + bw > b.origin.x.f() + b.size.width.f() {
                left = anchor_x - 10.0 - bw;
            }
            (left.max(b.origin.x.f()), tip_top)
        }
    };
    window.paint_quad(
        fill(
            Bounds::new(point(px(left), px(top)), size(px(bw), px(bh))),
            p.raised,
        )
        .corner_radii(px(8.0))
        .border_widths(px(1.0))
        .border_color(p.line),
    );
    for (i, (line, c)) in lines.iter().enumerate() {
        let y = top + 6.0 + 9.0 + i as f32 * 18.0;
        let mut x = left + 10.0;
        if let Some(c) = c {
            window.paint_quad(
                fill(
                    Bounds::new(point(px(x), px(y - 4.0)), size(px(8.0), px(8.0))),
                    *c,
                )
                .corner_radii(px(2.0)),
            );
            x += 14.0;
        }
        let (weight, color) = if i == 0 {
            (600.0, p.ink)
        } else {
            (400.0, p.ink_2)
        };
        words(
            line, x, y, 12.0, weight, false, color, 0.0, false, window, cx,
        );
    }
}

/// A line down a chart's plot at `at`, a fraction across, and each line's point there:
/// what's hovered, or picked.
#[allow(clippy::too_many_arguments)]
fn point_marks(
    ch: &Chart,
    at: f32,
    fx: impl Fn(f32) -> f32,
    fy: impl Fn(f32) -> f32,
    y0: f32,
    h: f32,
    series_color: &dyn Fn(usize) -> Hsla,
    p: crate::app::Palette,
    window: &mut Window,
) {
    window.paint_quad(fill(
        Bounds::new(point(px(fx(at)), px(y0)), size(px(1.0), px(h))),
        with_alpha(p.ink_3, 0.6),
    ));
    for (i, s) in ch.series.iter().enumerate() {
        if s.mark == "line" || s.mark == "area" {
            if let Some(q) = s.points.iter().find(|q| (q[0] - at).abs() < 0.0001) {
                let c = point(px(fx(q[0])), px(fy(q[1])));
                window.paint_quad(
                    fill(
                        Bounds::new(point(c.x - px(4.0), c.y - px(4.0)), size(px(8.0), px(8.0))),
                        series_color(i),
                    )
                    .corner_radii(px(4.0))
                    .border_widths(px(2.0))
                    .border_color(p.bg),
                );
            }
        }
    }
}

/// A row of bars across, in pixels: its top and bottom, and where its bars start and
/// end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub top: f32,
    pub bottom: f32,
    pub start: f32,
    pub end: f32,
}

impl Row {
    fn offset(self, dx: f32, dy: f32) -> Row {
        Row {
            top: self.top + dy,
            bottom: self.bottom + dy,
            start: self.start + dx,
            end: self.end + dx,
        }
    }
}

/// The row of `ch`'s bars across at `at`, a fraction up its plot, placed by `fx` and `fy`.
pub fn row_of(ch: &Chart, at: f32, fx: impl Fn(f32) -> f32, fy: impl Fn(f32) -> f32) -> Row {
    let (mut lo, mut hi) = (at, at);
    let (mut start, mut end) = (f32::INFINITY, f32::NEG_INFINITY);
    for q in ch
        .series
        .iter()
        .filter(|s| s.mark == "bar")
        .flat_map(|s| s.bars.iter())
        .filter(|q| at >= q[2] - 1e-6 && at <= q[3] + 1e-6)
    {
        lo = lo.min(q[2]);
        hi = hi.max(q[3]);
        start = start.min(q[0]);
        end = end.max(q[1]);
    }
    if !start.is_finite() {
        (start, end) = (0.0, 0.0);
    }
    Row {
        top: fy(hi),
        bottom: fy(lo),
        start: fx(start),
        end: fx(end),
    }
}

/// Where a tip `size` big goes in a chart `room` big, from its top left, so it never
/// covers the row of bars across it's for: under the row where it fits, else over it,
/// beside `anchor`; else level with the row, beside its bars' end, or before their start.
/// As design/weft.js's `tipAcross`.
pub fn tip_across(row: Row, size: (f32, f32), room: (f32, f32), anchor: f32) -> (f32, f32) {
    let ((bw, bh), (w, h)) = (size, room);
    let beside = |x: f32| {
        if x + 10.0 + bw <= w {
            x + 10.0
        } else {
            (x - 10.0 - bw).max(0.0)
        }
    };
    if row.bottom + 6.0 + bh <= h {
        return (beside(anchor), row.bottom + 6.0);
    }
    if row.top - 6.0 - bh >= 0.0 {
        return (beside(anchor), row.top - 6.0 - bh);
    }
    let top = ((row.top + row.bottom - bh) / 2.0).min(h - bh).max(0.0);
    if row.end + 10.0 + bw <= w {
        (row.end + 10.0, top)
    } else if row.start - 10.0 - bw >= 0.0 {
        (row.start - 10.0 - bw, top)
    } else if w - row.end >= row.start {
        ((w - bw).max(0.0), top)
    } else {
        (0.0, top)
    }
}

/// A check box's mark, in `b`.
pub fn check(b: Bounds<Pixels>, c: Hsla, window: &mut Window) {
    let (x, y, w, h) = (
        b.origin.x.f(),
        b.origin.y.f(),
        b.size.width.f(),
        b.size.height.f(),
    );
    let at = |u: f32, v: f32| point(px(x + u * w), px(y + v * h));
    let mut p = PathBuilder::stroke(px((w * 0.125).max(1.5)));
    p.move_to(at(0.26, 0.52));
    p.line_to(at(0.43, 0.69));
    p.line_to(at(0.75, 0.33));
    if let Ok(path) = p.build() {
        window.paint_path(path, c);
    }
}

/// Particles as they show, in the box that starts `inset` into `b`, each in its
/// colour of `inks`, at the person's text `scale`.
pub fn particles(
    dots: &[Dot],
    inks: &[Hsla],
    b: Bounds<Pixels>,
    inset: f32,
    scale: f32,
    window: &mut Window,
) {
    let (ox, oy) = (b.origin.x.f() + inset, b.origin.y.f() + inset);
    for d in dots {
        let mut c = inks.get(d.ink).copied().unwrap_or_default();
        c.a *= d.alpha;
        let (x, y, big) = (ox + d.x * scale, oy + d.y * scale, d.size * scale);
        let r = big / 2.0;
        if d.shape == Shape::Circle {
            window.paint_quad(
                fill(
                    Bounds {
                        origin: point(px(x - r), px(y - r)),
                        size: Size {
                            width: px(big),
                            height: px(big),
                        },
                    },
                    c,
                )
                .corner_radii(px(r)),
            );
            continue;
        }
        let (sin, cos) = d.rot.to_radians().sin_cos();
        let at = |u: f32, v: f32| point(px(x + u * cos - v * sin), px(y + u * sin + v * cos));
        let corners: Vec<(f32, f32)> = match d.shape {
            Shape::Rect => vec![(-r, -r * 0.6), (r, -r * 0.6), (r, r * 0.6), (-r, r * 0.6)],
            Shape::Triangle => vec![(0.0, -r), (r * 0.866, r * 0.5), (-r * 0.866, r * 0.5)],
            Shape::Star => (0..10)
                .map(|i| {
                    let k = if i % 2 == 1 { r * 0.45 } else { r };
                    let a = i as f32 * std::f32::consts::PI / 5.0 - std::f32::consts::FRAC_PI_2;
                    (a.cos() * k, a.sin() * k)
                })
                .collect(),
            Shape::Line | Shape::Circle => Vec::new(),
        };
        let mut p = if d.shape == Shape::Line {
            let mut p = PathBuilder::stroke(px((big / 6.0).max(1.0)));
            p.move_to(at(-r, 0.0));
            p.line_to(at(r, 0.0));
            p
        } else {
            let mut p = PathBuilder::fill();
            p.move_to(at(corners[0].0, corners[0].1));
            for q in &corners[1..] {
                p.line_to(at(q.0, q.1));
            }
            p
        };
        if d.shape != Shape::Line {
            p.close();
        }
        if let Ok(path) = p.build() {
            window.paint_path(path, c);
        }
    }
}

/// Pixels as a number, for working out where things go.
pub trait F {
    fn f(self) -> f32;
}

impl F for Pixels {
    fn f(self) -> f32 {
        f32::from(self)
    }
}

/// Where a stroke's round ends and corners go: the ends of each open piece of the
/// path when `caps`, and the corners between its lines when `joins`. A piece that's
/// a single point, as a dot in an icon is, has its end there either way.
fn rounds(d: &[Seg], m: &[f32; 6], caps: bool, joins: bool) -> Vec<Point<Pixels>> {
    let mut out = Vec::new();
    let mut piece: Vec<(f32, f32)> = Vec::new();
    let mut closed = false;
    let flush = |piece: &mut Vec<(f32, f32)>, closed: bool, out: &mut Vec<Point<Pixels>>| {
        if piece.is_empty() {
            return;
        }
        let (first, last) = (piece[0], piece[piece.len() - 1]);
        let dot = piece
            .iter()
            .all(|p| (p.0 - first.0).abs() < 0.01 && (p.1 - first.1).abs() < 0.01);
        if dot || (caps && !closed) {
            out.push(at(m, first.0, first.1));
            out.push(at(m, last.0, last.1));
        }
        if joins && piece.len() > 2 {
            for p in &piece[1..piece.len() - 1] {
                out.push(at(m, p.0, p.1));
            }
        }
        piece.clear();
    };
    for s in d {
        match *s {
            Seg::M(x, y) => {
                flush(&mut piece, closed, &mut out);
                closed = false;
                piece.push((x, y));
            }
            Seg::L(x, y) | Seg::C(_, _, _, _, x, y) | Seg::Q(_, _, x, y) => piece.push((x, y)),
            Seg::Z => closed = true,
        }
    }
    flush(&mut piece, closed, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::{cover, reaches_corners, tip_across, turn_of, x_words_shown, Cut, Row};
    use crate::weft::{Fx, Op};
    use gpui_kit::{point, px, size, Bounds, Corners};

    /// Where eight days' words sit along a plot `w` wide, the first from its left and
    /// the last to its right, the rest about their ticks.
    fn days(w: f32) -> Vec<(f32, f32)> {
        let widths = [27.0, 27.0, 27.0, 34.0, 34.0, 34.0, 34.0, 34.0];
        widths
            .iter()
            .enumerate()
            .map(|(i, width)| {
                let at = w * i as f32 / 7.0;
                let anchor = match i {
                    0 => 0.0,
                    7 => 1.0,
                    _ => 0.5,
                };
                (at - width * anchor, at - width * anchor + width)
            })
            .collect()
    }

    #[test]
    fn x_words_that_would_touch_are_skipped() {
        // A phone's chart, 270 px of plot: "21 Nov" would run into "24 Nov" (LOO-734).
        assert_eq!(x_words_shown(&days(270.0)), vec![0, 2, 4, 7]);
        // The desktop's, 600 px: all eight fit.
        assert_eq!(x_words_shown(&days(600.0)), (0..8).collect::<Vec<_>>());
        // So narrow that the first and last don't clear each other: the last alone.
        assert_eq!(x_words_shown(&days(40.0)), vec![7]);
        assert_eq!(x_words_shown(&[(0.0, 30.0)]), vec![0]);
        assert!(x_words_shown(&[]).is_empty());
    }

    /// Whether a tip at `at`, `size` big, covers any of `row`.
    fn covers(at: (f32, f32), size: (f32, f32), row: Row) -> bool {
        at.1 < row.bottom && at.1 + size.1 > row.top && at.0 < row.end && at.0 + size.0 > row.start
    }

    #[test]
    fn a_tip_never_covers_its_row_of_bars_across() {
        // A phone's narrow chart, 300 by 220, with four rows: the top row's tip goes under
        // it, the bottom row's over it, as LOO-618's "+ vanilla cache" was covered.
        let (size, room, anchor) = ((150.0, 48.0), (300.0, 220.0), 180.0);
        let top = Row {
            top: 20.0,
            bottom: 52.0,
            start: 120.0,
            end: 290.0,
        };
        let at = tip_across(top, size, room, anchor);
        assert_eq!(at.1, 58.0);
        assert!(!covers(at, size, top));
        let bottom = Row {
            top: 158.0,
            bottom: 190.0,
            start: 120.0,
            end: 150.0,
        };
        let at = tip_across(bottom, size, room, anchor);
        assert_eq!(at.1, 158.0 - 6.0 - 48.0);
        assert!(!covers(at, size, bottom));
        // A chart of one tall row: beside its bars' end where there's room, else before
        // their start.
        let only = Row {
            top: 10.0,
            bottom: 60.0,
            start: 40.0,
            end: 90.0,
        };
        let at = tip_across(only, size, (300.0, 70.0), anchor);
        assert_eq!(at.0, 100.0);
        assert!(!covers(at, size, only));
        let long = Row {
            end: 260.0,
            start: 200.0,
            ..only
        };
        let at = tip_across(long, size, (300.0, 70.0), anchor);
        assert_eq!(at.0, 40.0);
        assert!(!covers(at, size, long));
    }

    fn cut(r: f32) -> Cut {
        Cut {
            b: Bounds::new(point(px(10.0), px(20.0)), size(px(100.0), px(50.0))),
            r: Corners {
                top_left: px(r),
                top_right: px(r),
                bottom_right: px(r),
                bottom_left: px(r),
            },
        }
    }

    #[test]
    fn a_rounded_box_cuts_what_reaches_its_corners() {
        let c = cut(8.0);
        // In the middle, along an edge between corners, and outside the box: not cut.
        assert!(!c.touches([40.0, 30.0, 60.0, 50.0]));
        assert!(!c.touches([30.0, 20.0, 80.0, 24.0]));
        assert!(!c.touches([200.0, 0.0, 220.0, 10.0]));
        // Over the top left corner, and into the bottom right one: cut.
        assert!(c.touches([5.0, 15.0, 12.0, 22.0]));
        assert!(c.touches([100.0, 60.0, 120.0, 80.0]));
        // Square corners cut nothing.
        assert!(!cut(0.0).touches([5.0, 15.0, 12.0, 22.0]));
    }

    #[test]
    fn a_picture_or_words_in_a_corner_send_a_drawing_to_the_cpu() {
        let image = |x: f32, y: f32| Op::Image {
            file: "a".into(),
            r: [x, y, 20.0, 10.0],
            src: None,
            flip: [false; 2],
            smooth: true,
            alpha: 1.0,
        };
        let words = |x: f32, anchor: &str| Op::Text {
            x,
            y: 25.0,
            text: "hi".into(),
            size: 10.0,
            weight: 400.0,
            mono: false,
            fill: None,
            anchor: anchor.into(),
            base: "middle".into(),
            alpha: 1.0,
            fx: Fx::default(),
        };
        // A viewBox as big as the box, so the drawing's units are its pixels, from (10, 20).
        let vb = [0.0, 0.0, 100.0, 50.0];
        let c = cut(8.0);
        // Words 0.6 of their size wide a letter.
        let reaches = |ops: &[Op], c: &Cut| {
            reaches_corners(ops, vb, false, c, &mut |s, size, _, _| {
                s.chars().count() as f32 * size * 0.6
            })
        };
        assert!(!reaches(&[image(40.0, 20.0)], &c));
        assert!(reaches(&[image(0.0, 0.0)], &c));
        // Moved there by its group.
        let moved = [
            Op::Push {
                m: [1.0, 0.0, 0.0, 1.0, -40.0, -20.0],
                alpha: 1.0,
                fx: Fx::default(),
                motion: None,
            },
            image(40.0, 20.0),
            Op::Pop,
        ];
        assert!(reaches(&moved, &c));
        // Words by their anchor and their width: centred in the box, or ending at its right
        // edge halfway down, they reach no corner, and from its left edge they reach a big one.
        assert!(!reaches(&[words(50.0, "middle")], &c));
        assert!(!reaches(&[words(100.0, "end")], &c));
        assert!(reaches(&[words(0.0, "start")], &cut(30.0)));
    }

    #[test]
    fn a_canvas_picture_covers_its_rect() {
        // As the web renderer's does: a wide one in a square is cut at its sides, a tall
        // one at its top and bottom, and one of no size is left as the rect.
        assert_eq!(
            cover([10.0, 5.0, 40.0, 40.0], 200.0, 100.0),
            [-10.0, 5.0, 80.0, 40.0]
        );
        assert_eq!(
            cover([0.0, 0.0, 40.0, 40.0], 50.0, 100.0),
            [0.0, -20.0, 40.0, 80.0]
        );
        assert_eq!(cover([1.0, 2.0, 3.0, 4.0], 0.0, 9.0), [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn a_drawing_s_words_turn_as_it_does() {
        // Turned 30° and twice as big, as a wheel's label: turned 30°, at their own size.
        let (sin, cos) = 30f32.to_radians().sin_cos();
        let l = turn_of(&[2.0 * cos, 2.0 * sin, -2.0 * sin, 2.0 * cos, 40.0, 7.0]);
        for (got, want) in l.iter().zip([cos, sin, -sin, cos]) {
            assert!((got - want).abs() < 1e-5, "{l:?}");
        }
        // Stretched to fill its box without turning: upright, as before.
        assert_eq!(
            turn_of(&[3.0, 0.0, 0.0, 1.5, 9.0, 9.0]),
            [1.0, 0.0, 0.0, 1.0]
        );
    }
}
