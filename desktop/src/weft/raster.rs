//! What GPUI's paths can't draw in a view's drawing (blurs, shadows, blend modes,
//! gradients of more than two stops, radial and conic ones, and pixels), drawn on the
//! CPU with tiny-skia into a picture at the screen's scale (docs/weft-ir.md,
//! "Drawings"). A drawing that needs any of it is drawn here whole, its words too, in
//! the app's fonts (`Fonts`), each in its place among the rest and in the layers it's
//! in, as the web and the iPhone draw them. A box's rich paint is drawn here too.

use std::cell::RefCell;
use std::rc::Rc;

use tiny_skia as sk;

use super::{Blend, Cells, Color, Fx, Ink, Op, Paint, Seg};

thread_local! {
    /// Reusable layer pixmaps so multi-MB allocations don't trigger mmap/page-fault churn per frame.
    static LAYER_POOL: RefCell<Vec<sk::Pixmap>> = const { RefCell::new(Vec::new()) };
    /// Reusable scratch buffers for `blur`.
    static BLUR_SCRATCH: RefCell<(Vec<u8>, Vec<u8>, Vec<u32>)> =
        const { RefCell::new((Vec::new(), Vec::new(), Vec::new())) };
}

fn take_layer(w: u32, h: u32) -> Option<sk::Pixmap> {
    let hit = LAYER_POOL.with(|pool| {
        let mut pool = pool.borrow_mut();
        let idx = pool
            .iter()
            .position(|p| p.width() == w && p.height() == h)?;
        Some(pool.swap_remove(idx))
    });
    if let Some(mut pix) = hit {
        pix.data_mut().fill(0);
        return Some(pix);
    }
    sk::Pixmap::new(w, h)
}

fn recycle_layer(pix: sk::Pixmap) {
    LAYER_POOL.with(|pool| {
        let mut pool = pool.borrow_mut();
        if pool.len() < 8 {
            pool.push(pix);
        }
    });
}

/// A colour as straight RGBA, each from 0 to 1.
pub type Rgba = [f32; 4];

/// Words to draw: what they say, how big in device pixels, how heavy, and whether in
/// the mono font.
pub struct Words<'a> {
    pub text: &'a str,
    pub size: f32,
    pub weight: f32,
    pub mono: bool,
}

/// A glyph's pixels and where they go, in device pixels: its coverage, a byte a pixel,
/// or for an emoji (`color`) its colours, four bytes a pixel in BGRA, not premultiplied.
#[derive(Clone)]
pub struct Glyph {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub data: Rc<[u8]>,
    pub color: bool,
}

/// The app's fonts, as a drawing drawn here needs them (`paint` gives GPUI's).
pub trait Fonts {
    /// How wide `w` is, and how far its font reaches above and below its baseline.
    fn measure(&self, w: &Words) -> Option<[f32; 3]>;
    /// `w`'s glyphs, its baseline starting at (`x`, `y`).
    fn glyphs(&self, w: &Words, x: f32, y: f32) -> Vec<Glyph>;
}

/// A drawing's picture: premultiplied RGBA, `w` × `h` device pixels.
pub struct Picture {
    pub pixmap: sk::Pixmap,
}

/// Where words start on their baseline from the point they're put at, upright, in
/// device pixels: back by their width as their `anchor` says, and down to the baseline
/// from their middle or their top as `base` says, as the web's SVG puts them.
pub fn start(
    width: f32,
    ascent: f32,
    descent: f32,
    size: f32,
    anchor: &str,
    base: &str,
) -> (f32, f32) {
    let back = match anchor {
        "middle" => 0.5,
        "end" => 1.0,
        _ => 0.0,
    };
    let middle = (ascent - descent) / 2.0;
    let down = match base {
        "middle" => middle,
        "hanging" => size * 0.4 + middle,
        _ => 0.0,
    };
    (-back * width, down)
}

/// A glyph's coverage in colour `c`, `alpha` see-through, as premultiplied RGBA.
fn glyph_px(g: &Glyph, i: usize, c: Rgba) -> [f32; 4] {
    if g.color {
        let p = &g.data[i * 4..i * 4 + 4];
        let a = p[3] as f32 / 255.0 * c[3];
        [
            p[2] as f32 / 255.0 * a,
            p[1] as f32 / 255.0 * a,
            p[0] as f32 / 255.0 * a,
            a,
        ]
    } else {
        let a = g.data[i] as f32 / 255.0 * c[3];
        [c[0] * a, c[1] * a, c[2] * a, a]
    }
}

/// Whether `g` has the pixels it says.
fn whole(g: &Glyph) -> bool {
    let n = g.w as usize * g.h as usize;
    n > 0 && g.data.len() >= n * if g.color { 4 } else { 1 }
}

/// A glyph onto `dst` where it says, in colour `c`, over what's there.
fn blit(dst: &mut sk::Pixmap, g: &Glyph, c: Rgba) {
    if !whole(g) {
        return;
    }
    let (dw, dh) = (dst.width() as i32, dst.height() as i32);
    let data = dst.data_mut();
    for row in 0..g.h as i32 {
        let y = g.y + row;
        if y < 0 || y >= dh {
            continue;
        }
        for col in 0..g.w as i32 {
            let x = g.x + col;
            if x < 0 || x >= dw {
                continue;
            }
            let s = glyph_px(g, (row * g.w as i32 + col) as usize, c);
            if s[3] <= 0.0 {
                continue;
            }
            let at = ((y * dw + x) * 4) as usize;
            for k in 0..4 {
                let d = data[at + k] as f32 / 255.0;
                data[at + k] = ((s[k] + d * (1.0 - s[3])).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
}

/// A glyph as a picture of its own, in colour `c`.
fn glyph_pixmap(g: &Glyph, c: Rgba) -> Option<sk::Pixmap> {
    if !whole(g) {
        return None;
    }
    let mut pix = sk::Pixmap::new(g.w, g.h)?;
    for (i, p) in pix.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let s = glyph_px(g, i, c);
        for k in 0..4 {
            p[k] = (s[k].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    Some(pix)
}

/// Words onto `dst` at (`x`, `y`) in the drawing's space, `ts` putting it on the
/// device: upright, on whole pixels, where it only scales and moves; turned, skewed
/// or stretched with it otherwise, as the web's SVG turns them.
#[allow(clippy::too_many_arguments)]
fn say(
    dst: &mut sk::Pixmap,
    fonts: &dyn Fonts,
    w: &Words,
    (x, y): (f32, f32),
    anchor: &str,
    base: &str,
    ts: sk::Transform,
    unit: f32,
    c: Rgba,
) {
    let Some([width, ascent, descent]) = fonts.measure(w) else {
        return;
    };
    let (sx, sy) = start(width, ascent, descent, w.size, anchor, base);
    let mut p = sk::Point::from_xy(x, y);
    ts.map_point(&mut p);
    // What the drawing's matrix does besides scaling evenly and moving.
    let unit = unit.max(0.0001);
    let r = [ts.sx / unit, ts.ky / unit, ts.kx / unit, ts.sy / unit];
    let upright = (r[0] - 1.0).abs() < 1e-3
        && r[1].abs() < 1e-3
        && r[2].abs() < 1e-3
        && (r[3] - 1.0).abs() < 1e-3;
    if upright {
        for g in fonts.glyphs(w, p.x + sx, p.y + sy) {
            blit(dst, &g, c);
        }
        return;
    }
    let turn = sk::Transform::from_row(r[0], r[1], r[2], r[3], p.x, p.y);
    for g in fonts.glyphs(w, 0.0, 0.0) {
        let Some(pix) = glyph_pixmap(&g, c) else {
            continue;
        };
        dst.draw_pixmap(
            0,
            0,
            pix.as_ref(),
            &sk::PixmapPaint {
                quality: sk::FilterQuality::Bilinear,
                ..Default::default()
            },
            turn.pre_translate(sx + g.x as f32, sy + g.y as f32),
            None,
        );
    }
}

fn matrix(m: &[f32; 6]) -> sk::Transform {
    sk::Transform::from_row(m[0], m[1], m[2], m[3], m[4], m[5])
}

fn sk_color(c: Rgba) -> sk::Color {
    sk::Color::from_rgba(
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
        c[3].clamp(0.0, 1.0),
    )
    .unwrap_or(sk::Color::TRANSPARENT)
}

fn blend_mode(b: Blend) -> sk::BlendMode {
    match b {
        Blend::Normal => sk::BlendMode::SourceOver,
        Blend::Multiply => sk::BlendMode::Multiply,
        Blend::Screen => sk::BlendMode::Screen,
        Blend::Overlay => sk::BlendMode::Overlay,
        Blend::Darken => sk::BlendMode::Darken,
        Blend::Lighten => sk::BlendMode::Lighten,
        Blend::Plus => sk::BlendMode::Plus,
        Blend::Difference => sk::BlendMode::Difference,
    }
}

/// A path's commands as tiny-skia's path, or none for one with nothing in it.
pub fn path_of(d: &[Seg]) -> Option<sk::Path> {
    let mut b = sk::PathBuilder::new();
    let mut open = false;
    for s in d {
        match *s {
            Seg::M(x, y) => {
                b.move_to(x, y);
                open = true;
            }
            Seg::L(x, y) if open => b.line_to(x, y),
            Seg::C(x1, y1, x2, y2, x, y) if open => b.cubic_to(x1, y1, x2, y2, x, y),
            Seg::Q(x1, y1, x, y) if open => b.quad_to(x1, y1, x, y),
            Seg::Z if open => b.close(),
            _ => {}
        }
    }
    b.finish()
}

/// A rectangle with its corners rounded by `r`, into `b`.
fn rounded(b: &mut sk::PathBuilder, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r <= 0.0 {
        if let Some(rect) = sk::Rect::from_xywh(x, y, w, h) {
            b.push_rect(rect);
        }
        return;
    }
    let k = 0.552_284_8 * r;
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    b.close();
}

/// A gradient's stops, each its place and colour, `alpha` more see-through.
fn stops(s: &[(f32, Color)], color: &dyn Fn(&Color) -> Rgba, alpha: f32) -> Vec<sk::GradientStop> {
    s.iter()
        .map(|(at, c)| {
            let mut c = color(c);
            c[3] *= alpha;
            sk::GradientStop::new(at.clamp(0.0, 1.0), sk_color(c))
        })
        .collect()
}

/// The colour `t` of the way through `stops` (each its place and colour), straight.
fn along(stops: &[(f32, Rgba)], t: f32) -> Rgba {
    let Some(first) = stops.first() else {
        return [0.0; 4];
    };
    if t <= first.0 {
        return first.1;
    }
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if t <= b {
            let k = if b > a { (t - a) / (b - a) } else { 1.0 };
            // Mixed premultiplied, as CSS mixes a gradient's colours.
            let (pa, pb) = (ca[3], cb[3]);
            let alpha = pa + (pb - pa) * k;
            let mut out = [0.0, 0.0, 0.0, alpha];
            for i in 0..3 {
                let v = ca[i] * pa + (cb[i] * pb - ca[i] * pa) * k;
                out[i] = if alpha > 0.0 { v / alpha } else { 0.0 };
            }
            return out;
        }
    }
    stops[stops.len() - 1].1
}

/// What paints with `ink` in the space `ts` puts the drawing in, or a conic gradient's
/// middle, start and stops when it's one, which tiny-skia hasn't and `conic` draws.
enum Shade {
    Shader(sk::Shader<'static>),
    Conic([f32; 3], Vec<(f32, Rgba)>),
}

fn shade(
    ink: &Ink,
    color: &dyn Fn(&Color) -> Rgba,
    alpha: f32,
    ts: sk::Transform,
) -> Option<Shade> {
    let solid = |c: Rgba| {
        let mut c = c;
        c[3] *= alpha;
        sk::Shader::SolidColor(sk_color(c))
    };
    Some(Shade::Shader(match ink {
        Ink::Color(c) => solid(color(c)),
        Ink::Linear([x1, y1, x2, y2], s) => {
            let st = stops(s, color, alpha);
            if (x1 - x2).abs() < 1e-6 && (y1 - y2).abs() < 1e-6 {
                solid(color(&s.last()?.1))
            } else {
                sk::LinearGradient::new(
                    sk::Point::from_xy(*x1, *y1),
                    sk::Point::from_xy(*x2, *y2),
                    st,
                    sk::SpreadMode::Pad,
                    ts,
                )?
            }
        }
        Ink::Radial([cx, cy, r], s) => {
            let p = sk::Point::from_xy(*cx, *cy);
            match sk::RadialGradient::new(
                p,
                p,
                r.max(0.001),
                stops(s, color, alpha),
                sk::SpreadMode::Pad,
                ts,
            ) {
                Some(sh) => sh,
                None => solid(color(&s.last()?.1)),
            }
        }
        Ink::Conic(c, s) => {
            let list = s
                .iter()
                .map(|(at, c)| {
                    let mut c = color(c);
                    c[3] *= alpha;
                    (*at, c)
                })
                .collect();
            return Some(Shade::Conic(*c, list));
        }
    }))
}

/// A conic gradient over what `mask` covers, `ts` putting its space on the device.
fn conic(
    dst: &mut sk::Pixmap,
    mask: &sk::Mask,
    c: [f32; 3],
    list: &[(f32, Rgba)],
    ts: sk::Transform,
    blend: sk::BlendMode,
) {
    let Some(inv) = ts.invert() else {
        return;
    };
    let (w, h) = (dst.width(), dst.height());
    let Some(mut layer) = sk::Pixmap::new(w, h) else {
        return;
    };
    let cover = mask.data();
    let px = layer.data_mut();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let m = cover[i];
            if m == 0 {
                continue;
            }
            let mut p = sk::Point::from_xy(x as f32 + 0.5, y as f32 + 0.5);
            inv.map_point(&mut p);
            // CSS's angle: 0 is up, and it turns clockwise.
            let turn =
                ((p.x - c[0]).atan2(c[1] - p.y).to_degrees() - c[2]).rem_euclid(360.0) / 360.0;
            let col = along(list, turn);
            let a = col[3] * m as f32 / 255.0;
            px[i * 4] = (col[0] * a * 255.0).round() as u8;
            px[i * 4 + 1] = (col[1] * a * 255.0).round() as u8;
            px[i * 4 + 2] = (col[2] * a * 255.0).round() as u8;
            px[i * 4 + 3] = (a * 255.0).round() as u8;
        }
    }
    dst.draw_pixmap(
        0,
        0,
        layer.as_ref(),
        &sk::PixmapPaint {
            blend_mode: blend,
            ..Default::default()
        },
        sk::Transform::identity(),
        None,
    );
}

/// How a stroke is drawn.
struct Line<'a> {
    sw: f32,
    dash: &'a [f32],
    round_cap: bool,
    round_join: bool,
}

/// Fills (or strokes, with `line`) `path` in `ink` onto `dst`.
#[allow(clippy::too_many_arguments)]
fn put(
    dst: &mut sk::Pixmap,
    path: &sk::Path,
    ink: &Ink,
    line: Option<&Line>,
    even: bool,
    alpha: f32,
    blend: sk::BlendMode,
    ts: sk::Transform,
    color: &dyn Fn(&Color) -> Rgba,
) {
    let Some(sh) = shade(ink, color, alpha, ts) else {
        return;
    };
    let rule = if even {
        sk::FillRule::EvenOdd
    } else {
        sk::FillRule::Winding
    };
    let stroke = line.map(|l| sk::Stroke {
        width: l.sw,
        line_cap: if l.round_cap {
            sk::LineCap::Round
        } else {
            sk::LineCap::Butt
        },
        line_join: if l.round_join {
            sk::LineJoin::Round
        } else {
            sk::LineJoin::Miter
        },
        dash: if l.dash.len() >= 2
            && l.dash.iter().all(|d| *d >= 0.0)
            && l.dash.iter().any(|d| *d > 0.0)
        {
            let mut list = l.dash.to_vec();
            if list.len() % 2 == 1 {
                list.extend_from_slice(l.dash);
            }
            sk::StrokeDash::new(list, 0.0)
        } else {
            None
        },
        ..Default::default()
    });
    match sh {
        Shade::Shader(shader) => {
            let paint = sk::Paint {
                shader,
                blend_mode: blend,
                anti_alias: true,
                ..Default::default()
            };
            match &stroke {
                Some(s) => dst.stroke_path(path, &paint, s, ts, None),
                None => dst.fill_path(path, &paint, rule, ts, None),
            }
        }
        Shade::Conic(c, list) => {
            let Some(mut mask) = sk::Mask::new(dst.width(), dst.height()) else {
                return;
            };
            match &stroke {
                Some(s) => {
                    let scale = (ts.sx * ts.sx + ts.ky * ts.ky).sqrt().max(0.001);
                    if let Some(outline) = path.stroke(s, scale) {
                        mask.fill_path(&outline, sk::FillRule::Winding, true, ts);
                    }
                }
                None => mask.fill_path(path, rule, true, ts),
            }
            conic(dst, &mask, c, &list, ts, blend);
        }
    }
}

/// The smallest box of `pix` that has anything drawn in it, as `x0, y0, x1, y1`.
fn content(pix: &sk::Pixmap) -> Option<(u32, u32, u32, u32)> {
    let (w, h) = (pix.width() as usize, pix.height() as usize);
    let pixels = pix.pixels();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    for y in 0..h {
        let row = &pixels[y * w..(y + 1) * w];
        let Some(first) = row.iter().position(|p| p.alpha() != 0) else {
            continue;
        };
        let last = row.iter().rposition(|p| p.alpha() != 0).unwrap_or(first);
        x0 = x0.min(first);
        x1 = x1.max(last + 1);
        y0 = y0.min(y);
        y1 = y + 1;
    }
    (x1 > x0 && y1 > y0).then_some((x0 as u32, y0 as u32, x1 as u32, y1 as u32))
}

/// Three box blurs' widths that together blur as a Gaussian of `sigma` does.
fn boxes(sigma: f32) -> [usize; 3] {
    let ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let mut lo = ideal.floor() as usize;
    if lo.is_multiple_of(2) {
        lo = lo.saturating_sub(1).max(1);
    }
    let hi = lo + 2;
    let m = ((12.0 * sigma * sigma - 3.0 * (lo * lo) as f32 - 12.0 * lo as f32 - 9.0)
        / (-4.0 * lo as f32 - 4.0))
        .round();
    let m = m.clamp(0.0, 3.0) as usize;
    [0, 1, 2].map(|i| if i < m { lo } else { hi })
}

/// One box blur of radius `r` along rows (or, with `down`, columns) of an RGBA buffer
/// `w` × `h`, from `src` into `dst`, what's past its edges clear.
/// Uses fixed-point reciprocal multiplication and split inner loops for SIMD vectorization.
fn box_pass(
    src: &[u8],
    dst: &mut [u8],
    sum_buf: &mut Vec<u32>,
    w: usize,
    h: usize,
    r: usize,
    down: bool,
) {
    if r == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let n = (2 * r + 1) as u64;
    // Fixed-point 1/n in Q24: `(s * recip + (1 << 23)) >> 24` matches `(s + n/2) / n`.
    let recip = ((1u64 << 24) + (n / 2)) / n;
    let round = 1u64 << 23;
    if down {
        let row = w * 4;
        sum_buf.clear();
        sum_buf.resize(row, 0);
        let init_end = r.min(h.saturating_sub(1));
        for i in 0..=init_end {
            let line = &src[i * row..(i + 1) * row];
            for (s, &v) in sum_buf.iter_mut().zip(line) {
                *s += v as u32;
            }
        }
        let mid_end = h.saturating_sub(r + 1);
        for i in 0..h {
            let out = &mut dst[i * row..(i + 1) * row];
            for (d, &s) in out.iter_mut().zip(sum_buf.iter()) {
                *d = ((s as u64 * recip + round) >> 24) as u8;
            }
            if i >= r && i < mid_end {
                let add_line = &src[(i + r + 1) * row..(i + r + 2) * row];
                let sub_line = &src[(i - r) * row..(i - r + 1) * row];
                for ((s, &a), &b) in sum_buf.iter_mut().zip(add_line).zip(sub_line) {
                    *s = *s + a as u32 - b as u32;
                }
            } else {
                if i + r + 1 < h {
                    let add_line = &src[(i + r + 1) * row..(i + r + 2) * row];
                    for (s, &a) in sum_buf.iter_mut().zip(add_line) {
                        *s += a as u32;
                    }
                }
                if i >= r {
                    let sub_line = &src[(i - r) * row..(i - r + 1) * row];
                    for (s, &b) in sum_buf.iter_mut().zip(sub_line) {
                        *s -= b as u32;
                    }
                }
            }
        }
        return;
    }
    let stride = w * 4;
    let init_end = r.min(w.saturating_sub(1));
    let mid_start = r.min(w);
    let mid_end = w.saturating_sub(r + 1).max(mid_start);
    for line in 0..h {
        let srow = &src[line * stride..(line + 1) * stride];
        let drow = &mut dst[line * stride..(line + 1) * stride];
        let mut sum = [0u32; 4];
        for i in 0..=init_end {
            let at = i * 4;
            sum[0] += srow[at] as u32;
            sum[1] += srow[at + 1] as u32;
            sum[2] += srow[at + 2] as u32;
            sum[3] += srow[at + 3] as u32;
        }
        for i in 0..mid_start {
            let at = i * 4;
            drow[at] = ((sum[0] as u64 * recip + round) >> 24) as u8;
            drow[at + 1] = ((sum[1] as u64 * recip + round) >> 24) as u8;
            drow[at + 2] = ((sum[2] as u64 * recip + round) >> 24) as u8;
            drow[at + 3] = ((sum[3] as u64 * recip + round) >> 24) as u8;
            let add = i + r + 1;
            if add < w {
                let a = add * 4;
                sum[0] += srow[a] as u32;
                sum[1] += srow[a + 1] as u32;
                sum[2] += srow[a + 2] as u32;
                sum[3] += srow[a + 3] as u32;
            }
        }
        for i in mid_start..mid_end {
            let at = i * 4;
            drow[at] = ((sum[0] as u64 * recip + round) >> 24) as u8;
            drow[at + 1] = ((sum[1] as u64 * recip + round) >> 24) as u8;
            drow[at + 2] = ((sum[2] as u64 * recip + round) >> 24) as u8;
            drow[at + 3] = ((sum[3] as u64 * recip + round) >> 24) as u8;
            let a = (i + r + 1) * 4;
            let b = (i - r) * 4;
            sum[0] = sum[0] + srow[a] as u32 - srow[b] as u32;
            sum[1] = sum[1] + srow[a + 1] as u32 - srow[b + 1] as u32;
            sum[2] = sum[2] + srow[a + 2] as u32 - srow[b + 2] as u32;
            sum[3] = sum[3] + srow[a + 3] as u32 - srow[b + 3] as u32;
        }
        for i in mid_end..w {
            let at = i * 4;
            drow[at] = ((sum[0] as u64 * recip + round) >> 24) as u8;
            drow[at + 1] = ((sum[1] as u64 * recip + round) >> 24) as u8;
            drow[at + 2] = ((sum[2] as u64 * recip + round) >> 24) as u8;
            drow[at + 3] = ((sum[3] as u64 * recip + round) >> 24) as u8;
            let add = i + r + 1;
            if add < w {
                let a = add * 4;
                sum[0] += srow[a] as u32;
                sum[1] += srow[a + 1] as u32;
                sum[2] += srow[a + 2] as u32;
                sum[3] += srow[a + 3] as u32;
            }
            if i >= r {
                let b = (i - r) * 4;
                sum[0] -= srow[b] as u32;
                sum[1] -= srow[b + 1] as u32;
                sum[2] -= srow[b + 2] as u32;
                sum[3] -= srow[b + 3] as u32;
            }
        }
    }
}

/// `pix` blurred as a Gaussian of `sigma` pixels would, over what's drawn in it and
/// three sigmas round it. Large sigmas blur at 1/2× or 1/4× resolution and bilinearly
/// upsample back (LOO-696), preserving total weight and visual smoothness.
#[cfg(test)]
pub fn blur(pix: &mut sk::Pixmap, sigma: f32) {
    blur_at(pix, sigma, true);
}

fn blur_at(pix: &mut sk::Pixmap, sigma: f32, allow_downsample: bool) {
    if sigma < 0.3 {
        return;
    }
    let Some((cx0, cy0, cx1, cy1)) = content(pix) else {
        return;
    };
    let pad = (sigma * 3.0).ceil() as u32 + 1;
    let (w_all, h_all) = (pix.width(), pix.height());
    let (x0, y0) = (cx0.saturating_sub(pad), cy0.saturating_sub(pad));
    let (x1, y1) = ((cx1 + pad).min(w_all), (cy1 + pad).min(h_all));
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);

    // Downsample large blurs when the layer wasn't already rasterized at reduced scale.
    let scale: usize = if !allow_downsample {
        1
    } else if sigma >= 10.0 && w >= 16 && h >= 16 {
        4
    } else if sigma >= 4.0 && w >= 8 && h >= 8 {
        2
    } else {
        1
    };

    BLUR_SCRATCH.with(|scratch| {
        let (a, b, sum_buf) = &mut *scratch.borrow_mut();
        if scale == 1 {
            let need = w * h * 4;
            a.resize(need, 0);
            b.resize(need, 0);
            {
                let data = pix.data();
                for y in 0..h {
                    let from = ((y0 as usize + y) * w_all as usize + x0 as usize) * 4;
                    a[y * w * 4..(y + 1) * w * 4].copy_from_slice(&data[from..from + w * 4]);
                }
            }
            for size in boxes(sigma) {
                let r = (size - 1) / 2;
                box_pass(&a[..need], &mut b[..need], sum_buf, w, h, r, false);
                box_pass(&b[..need], &mut a[..need], sum_buf, w, h, r, true);
            }
            let data = pix.data_mut();
            for y in 0..h {
                let to = ((y0 as usize + y) * w_all as usize + x0 as usize) * 4;
                data[to..to + w * 4].copy_from_slice(&a[y * w * 4..(y + 1) * w * 4]);
            }
            return;
        }

        let dw = w.div_ceil(scale);
        let dh = h.div_ceil(scale);
        let need = dw * dh * 4;
        a.resize(need, 0);
        b.resize(need, 0);
        {
            let data = pix.data();
            let area = (scale * scale) as u32;
            let half = area / 2;
            let shift = if scale == 4 { 4 } else { 2 };
            for dy in 0..dh {
                let sy0 = dy * scale;
                let sy1 = (sy0 + scale).min(h);
                for dx in 0..dw {
                    let sx0 = dx * scale;
                    let sx1 = (sx0 + scale).min(w);
                    let mut acc = [0u32; 4];
                    for sy in sy0..sy1 {
                        let row_base = ((y0 as usize + sy) * w_all as usize + x0 as usize) * 4;
                        for sx in sx0..sx1 {
                            let p = row_base + sx * 4;
                            acc[0] += data[p] as u32;
                            acc[1] += data[p + 1] as u32;
                            acc[2] += data[p + 2] as u32;
                            acc[3] += data[p + 3] as u32;
                        }
                    }
                    let out = (dy * dw + dx) * 4;
                    a[out] = ((acc[0] + half) >> shift) as u8;
                    a[out + 1] = ((acc[1] + half) >> shift) as u8;
                    a[out + 2] = ((acc[2] + half) >> shift) as u8;
                    a[out + 3] = ((acc[3] + half) >> shift) as u8;
                }
            }
        }
        let s_down = sigma / scale as f32;
        for size in boxes(s_down) {
            let r = (size - 1) / 2;
            box_pass(&a[..need], &mut b[..need], sum_buf, dw, dh, r, false);
            box_pass(&b[..need], &mut a[..need], sum_buf, dw, dh, r, true);
        }
        // Bilinear upsample back into pix[x0..x1, y0..y1] with precomputed X weights.
        let inv_scale = 1.0 / scale as f32;
        let max_dx = dw - 1;
        let max_dy = dh - 1;
        let x_lut: Vec<(usize, usize, u32, u32)> = (0..w)
            .map(|x| {
                let fx = ((x as f32 + 0.5) * inv_scale - 0.5).clamp(0.0, max_dx as f32);
                let ix0 = fx.floor() as usize;
                let ix1 = (ix0 + 1).min(max_dx);
                let wx1 = ((fx - ix0 as f32) * 256.0).round() as u32;
                (ix0 * 4, ix1 * 4, 256 - wx1, wx1)
            })
            .collect();
        let data = pix.data_mut();
        for y in 0..h {
            let fy = ((y as f32 + 0.5) * inv_scale - 0.5).clamp(0.0, max_dy as f32);
            let iy0 = fy.floor() as usize;
            let iy1 = (iy0 + 1).min(max_dy);
            let wy1 = ((fy - iy0 as f32) * 256.0).round() as u32;
            let wy0 = 256 - wy1;
            let row0 = &a[iy0 * dw * 4..(iy0 + 1) * dw * 4];
            let row1 = &a[iy1 * dw * 4..(iy1 + 1) * dw * 4];
            let dst_row =
                &mut data[((y0 as usize + y) * w_all as usize + x0 as usize) * 4..][..w * 4];
            for (x, &(o0, o1, wx0, wx1)) in x_lut.iter().enumerate() {
                let w00 = wx0 * wy0;
                let w10 = wx1 * wy0;
                let w01 = wx0 * wy1;
                let w11 = wx1 * wy1;
                let to = x * 4;
                dst_row[to] = ((row0[o0] as u32 * w00
                    + row0[o1] as u32 * w10
                    + row1[o0] as u32 * w01
                    + row1[o1] as u32 * w11
                    + 32768)
                    >> 16) as u8;
                dst_row[to + 1] = ((row0[o0 + 1] as u32 * w00
                    + row0[o1 + 1] as u32 * w10
                    + row1[o0 + 1] as u32 * w01
                    + row1[o1 + 1] as u32 * w11
                    + 32768)
                    >> 16) as u8;
                dst_row[to + 2] = ((row0[o0 + 2] as u32 * w00
                    + row0[o1 + 2] as u32 * w10
                    + row1[o0 + 2] as u32 * w01
                    + row1[o1 + 2] as u32 * w11
                    + 32768)
                    >> 16) as u8;
                dst_row[to + 3] = ((row0[o0 + 3] as u32 * w00
                    + row0[o1 + 3] as u32 * w10
                    + row1[o0 + 3] as u32 * w01
                    + row1[o1 + 3] as u32 * w11
                    + 32768)
                    >> 16) as u8;
            }
        }
    });
}

/// Resolution factor for a blurred layer (`1.0`, `0.5`, or `0.25`): drawing and blurring
/// a heavily blurred layer at 1/2× or 1/4× resolution cuts pixel work 4–16× with
/// imperceptible difference once blurred and bilinearly upsampled (LOO-696).
fn blur_layer_scale(fx: &Fx, unit: f32, w: u32, h: u32, parent_scale: f32) -> f32 {
    if parent_scale != 1.0 || fx.blur <= 0.0 || fx.shadow.is_some() {
        return 1.0;
    }
    let sigma = fx.blur * unit;
    if sigma >= 10.0 && w >= 32 && h >= 32 {
        0.25
    } else if sigma >= 4.0 && w >= 16 && h >= 16 {
        0.5
    } else {
        1.0
    }
}

fn scaled_m(m: &[f32; 6], s: f32) -> [f32; 6] {
    [m[0] * s, m[1] * s, m[2] * s, m[3] * s, m[4] * s, m[5] * s]
}

/// `src`, with its effects, onto `dst`: blurred, over its shadow, mixed by its blend,
/// `alpha` see-through. `unit` is how many device pixels a unit of the drawing is, and
/// `layer_scale` is `src`'s scale relative to `dst` (1.0, 0.5, or 0.25).
fn composite(
    mut src: sk::Pixmap,
    fx: &Fx,
    alpha: f32,
    dst: &mut sk::Pixmap,
    unit: f32,
    layer_scale: f32,
    color: &dyn Fn(&Color) -> Rgba,
) {
    if fx.blur > 0.0 {
        blur_at(&mut src, fx.blur * unit, layer_scale == 1.0);
    }
    let out = match &fx.shadow {
        Some(sh) => {
            let c = color(&sh.color);
            let Some(mut shadow) = take_layer(src.width(), src.height()) else {
                recycle_layer(src);
                return;
            };
            {
                let from = src.data();
                let to = shadow.data_mut();
                for i in 0..from.len() / 4 {
                    let a = from[i * 4 + 3] as f32 / 255.0 * c[3];
                    to[i * 4] = (c[0] * a * 255.0).round() as u8;
                    to[i * 4 + 1] = (c[1] * a * 255.0).round() as u8;
                    to[i * 4 + 2] = (c[2] * a * 255.0).round() as u8;
                    to[i * 4 + 3] = (a * 255.0).round() as u8;
                }
            }
            blur_at(&mut shadow, sh.blur / 2.0 * unit, true);
            let Some(mut both) = take_layer(src.width(), src.height()) else {
                recycle_layer(shadow);
                recycle_layer(src);
                return;
            };
            both.draw_pixmap(
                (sh.x * unit).round() as i32,
                (sh.y * unit).round() as i32,
                shadow.as_ref(),
                &sk::PixmapPaint::default(),
                sk::Transform::identity(),
                None,
            );
            recycle_layer(shadow);
            both.draw_pixmap(
                0,
                0,
                src.as_ref(),
                &sk::PixmapPaint::default(),
                sk::Transform::identity(),
                None,
            );
            recycle_layer(src);
            both
        }
        None => src,
    };
    let (ts, quality) = if layer_scale < 1.0 {
        let inv = 1.0 / layer_scale;
        (
            sk::Transform::from_scale(inv, inv),
            sk::FilterQuality::Bilinear,
        )
    } else {
        (sk::Transform::identity(), sk::FilterQuality::Nearest)
    };
    dst.draw_pixmap(
        0,
        0,
        out.as_ref(),
        &sk::PixmapPaint {
            opacity: alpha.clamp(0.0, 1.0),
            blend_mode: blend_mode(fx.blend),
            quality,
        },
        ts,
        None,
    );
    recycle_layer(out);
}

/// What's drawn into: the picture itself, or a group's layer with what it does once
/// it's done.
struct Target {
    pix: sk::Pixmap,
    fx: Fx,
    alpha: f32,
    scale: f32,
}

/// A group: where what's in it goes, its matrix, and the alpha what's in it takes.
struct Group {
    target: usize,
    m: [f32; 6],
    alpha: f32,
}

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

/// How many device pixels a unit is through `m`, on average across its axes.
fn unit_of(m: &[f32; 6]) -> f32 {
    ((m[0] * m[0] + m[1] * m[1]).sqrt() + (m[2] * m[2] + m[3] * m[3]).sqrt()) / 2.0
}

/// A drawing's ops as a picture `w` × `h` device pixels, `m` putting the drawing's
/// space on it, `color` saying how each of its colours shows, `file` giving each of
/// the person's files it draws, by its SHA-256, when it's here, and `fonts` its words.
pub fn picture(
    ops: &[Op],
    m: [f32; 6],
    w: u32,
    h: u32,
    color: &dyn Fn(&Color) -> Rgba,
    file: &dyn Fn(&str) -> Option<Rc<sk::Pixmap>>,
    fonts: &dyn Fonts,
) -> Option<Picture> {
    let mut targets = vec![Target {
        pix: sk::Pixmap::new(w.max(1), h.max(1))?,
        fx: Fx::default(),
        alpha: 1.0,
        scale: 1.0,
    }];
    let mut stack = vec![Group {
        target: 0,
        m,
        alpha: 1.0,
    }];
    for op in ops {
        let top = stack
            .last()
            .map(|g| (g.target, g.m, g.alpha))
            .unwrap_or((0, m, 1.0));
        let (target, gm, galpha) = top;
        let ts = matrix(&gm);
        let unit = unit_of(&gm);
        match op {
            Op::Push {
                m: own, alpha, fx, ..
            } => {
                let inner = times(&gm, own);
                if fx.any() {
                    let parent_scale = targets[target].scale;
                    let ls =
                        blur_layer_scale(fx, unit_of(&inner), w.max(1), h.max(1), parent_scale);
                    let lw = ((targets[target].pix.width() as f32 * ls).ceil() as u32).max(1);
                    let lh = ((targets[target].pix.height() as f32 * ls).ceil() as u32).max(1);
                    targets.push(Target {
                        pix: take_layer(lw, lh)?,
                        fx: fx.clone(),
                        alpha: galpha * alpha,
                        scale: ls,
                    });
                    stack.push(Group {
                        target: targets.len() - 1,
                        m: if ls < 1.0 {
                            scaled_m(&inner, ls)
                        } else {
                            inner
                        },
                        alpha: 1.0,
                    });
                } else {
                    stack.push(Group {
                        target,
                        m: inner,
                        alpha: galpha * alpha,
                    });
                }
            }
            Op::Pop => {
                if stack.len() > 1 {
                    close(&mut stack, &mut targets, &gm, color);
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
                fx,
            } => {
                let c = match fill {
                    Some(Ink::Color(c)) => color(c),
                    _ => color(&Color::Current),
                };
                let text = text.replace('\n', " ");
                if text.is_empty() {
                    continue;
                }
                let words = Words {
                    text: &text,
                    size: size * unit,
                    weight: *weight,
                    mono: *mono,
                };
                // In its layer, so its group's effects and blend take it too, and with
                // effects of its own on a layer of its own first, as a shape is.
                let at = (*x, *y);
                if fx.any() {
                    let tw = targets[target].pix.width();
                    let th = targets[target].pix.height();
                    let mut one = take_layer(tw, th)?;
                    say(&mut one, fonts, &words, at, anchor, base, ts, unit, c);
                    composite(
                        one,
                        fx,
                        galpha * alpha,
                        &mut targets[target].pix,
                        unit,
                        1.0,
                        color,
                    );
                } else {
                    let mut c = c;
                    c[3] *= galpha * alpha;
                    say(
                        &mut targets[target].pix,
                        fonts,
                        &words,
                        at,
                        anchor,
                        base,
                        ts,
                        unit,
                        c,
                    );
                }
            }
            Op::Image {
                file: sha,
                r,
                src,
                flip,
                smooth,
                alpha,
            } => {
                let Some(pic) = file(sha) else {
                    continue;
                };
                let (iw, ih) = (pic.width() as f32, pic.height() as f32);
                // Its part stretched over its rect, or the whole filling it and cut to
                // it, as CSS's `object-fit: cover`.
                let (part, at, cut) = match src {
                    Some(p) => (*p, *r, None),
                    None => {
                        let k = (r[2] / iw).max(r[3] / ih);
                        let (cw, ch) = (iw * k, ih * k);
                        let at = [r[0] + (r[2] - cw) / 2.0, r[1] + (r[3] - ch) / 2.0, cw, ch];
                        ([0.0, 0.0, iw, ih], at, Some(*r))
                    }
                };
                sprite(
                    &mut targets[target].pix,
                    &pic,
                    Sprite {
                        part,
                        at,
                        cut,
                        flip: *flip,
                        smooth: *smooth,
                        alpha: galpha * alpha,
                    },
                    ts,
                );
            }
            Op::Tiles {
                file: sha,
                tile,
                at,
                cols,
                rows,
                cells,
                smooth,
                alpha,
            } => {
                let Some(pic) = file(sha) else {
                    continue;
                };
                let (tw, th) = (tile[0], tile[1]);
                let across = (pic.width() as f32 / tw).floor() as i32;
                let down = (pic.height() as f32 / th).floor() as i32;
                if across < 1 || down < 1 {
                    continue;
                }
                let (cw, ch) = (at[2] / *cols as f32, at[3] / *rows as f32);
                // Each tile cut out of the set once, however many cells it's in.
                let mut cut: std::collections::HashMap<i32, Option<(sk::Pixmap, [u32; 4])>> =
                    std::collections::HashMap::new();
                for (i, &t) in cells.iter().enumerate() {
                    if t < 0 || t / across >= down {
                        continue;
                    }
                    let part = [(t % across) as f32 * tw, (t / across) as f32 * th, tw, th];
                    let Some((own, p)) = cut
                        .entry(t)
                        .or_insert_with(|| {
                            let p = pixels_of(&pic, part)?;
                            Some((cut_out(&pic, p)?, p))
                        })
                        .as_ref()
                    else {
                        continue;
                    };
                    let (c, rw) = ((i as u32 % cols) as f32, (i as u32 / cols) as f32);
                    let s = Sprite {
                        part,
                        at: [at[0] + c * cw, at[1] + rw * ch, cw, ch],
                        cut: None,
                        flip: [false; 2],
                        smooth: *smooth,
                        alpha: galpha * alpha,
                    };
                    put_part(&mut targets[target].pix, own, *p, &s, ts);
                }
            }
            _ => {
                let fx = fx_of(op);
                if fx.any() {
                    // On a layer of its own, then onto where it goes with its effects.
                    let parent_scale = targets[target].scale;
                    let tw = targets[target].pix.width();
                    let th = targets[target].pix.height();
                    let ls = blur_layer_scale(&fx, unit, tw, th, parent_scale);
                    let lw = ((tw as f32 * ls).ceil() as u32).max(1);
                    let lh = ((th as f32 * ls).ceil() as u32).max(1);
                    let mut one = take_layer(lw, lh)?;
                    let op_ts = if ls < 1.0 {
                        matrix(&scaled_m(&gm, ls))
                    } else {
                        ts
                    };
                    draw_op(&mut one, op, op_ts, 1.0, sk::BlendMode::SourceOver, color);
                    composite(
                        one,
                        &fx,
                        galpha * op_alpha(op),
                        &mut targets[target].pix,
                        unit * ls,
                        ls,
                        color,
                    );
                } else {
                    draw_op(
                        &mut targets[target].pix,
                        op,
                        ts,
                        galpha * op_alpha(op),
                        sk::BlendMode::SourceOver,
                        color,
                    );
                }
            }
        }
    }
    while stack.len() > 1 {
        let gm = stack.last().map(|g| g.m).unwrap_or(m);
        close(&mut stack, &mut targets, &gm, color);
    }
    let pixmap = targets.swap_remove(0).pix;
    Some(Picture { pixmap })
}

/// Ends the group on top of `stack`, putting its layer, when it has one, where it goes.
fn close(
    stack: &mut Vec<Group>,
    targets: &mut Vec<Target>,
    m: &[f32; 6],
    color: &dyn Fn(&Color) -> Rgba,
) {
    let Some(g) = stack.pop() else {
        return;
    };
    let below = stack.last().map(|b| b.target).unwrap_or(0);
    if g.target != below && g.target == targets.len() - 1 {
        if let Some(t) = targets.pop() {
            composite(
                t.pix,
                &t.fx,
                t.alpha,
                &mut targets[below].pix,
                unit_of(m),
                t.scale,
                color,
            );
        }
    }
}

fn fx_of(op: &Op) -> Fx {
    match op {
        Op::Path { fx, .. }
        | Op::Dots { fx, .. }
        | Op::Rects { fx, .. }
        | Op::Pixels { fx, .. } => fx.clone(),
        _ => Fx::default(),
    }
}

fn op_alpha(op: &Op) -> f32 {
    match op {
        Op::Path { alpha, .. }
        | Op::Dots { alpha, .. }
        | Op::Rects { alpha, .. }
        | Op::Pixels { alpha, .. } => *alpha,
        _ => 1.0,
    }
}

/// One op that isn't words or a group onto `dst`, `alpha` see-through.
fn draw_op(
    dst: &mut sk::Pixmap,
    op: &Op,
    ts: sk::Transform,
    alpha: f32,
    blend: sk::BlendMode,
    color: &dyn Fn(&Color) -> Rgba,
) {
    match op {
        Op::Path {
            d,
            fill,
            stroke,
            sw,
            dash,
            round_cap,
            round_join,
            even,
            draw,
            ..
        } => {
            let Some(path) = path_of(d) else {
                return;
            };
            if let Some(ink) = fill {
                put(dst, &path, ink, None, *even, alpha, blend, ts, color);
            }
            if let Some(ink) = stroke {
                let line = Line {
                    sw: *sw,
                    dash,
                    round_cap: *round_cap,
                    round_join: *round_join,
                };
                // A stroke drawing in is as much of the path's length as it says.
                let part = (*draw < 1.0).then(|| path_of(&super::motion::trimmed(d, *draw)));
                match part {
                    Some(Some(p)) => put(dst, &p, ink, Some(&line), false, alpha, blend, ts, color),
                    Some(None) => {}
                    None => put(dst, &path, ink, Some(&line), false, alpha, blend, ts, color),
                }
            }
        }
        Op::Dots {
            xyr, fill, fills, ..
        } => {
            batch(
                dst,
                xyr.as_chunks::<3>().0.iter().map(|d| (&d[..], 0.0)),
                fill,
                fills,
                alpha,
                blend,
                ts,
                color,
                |b, d, _| {
                    if d[2] > 0.0 {
                        b.push_circle(d[0], d[1], d[2]);
                    }
                },
            );
        }
        Op::Rects {
            xywh,
            r,
            fill,
            fills,
            ..
        } => {
            batch(
                dst,
                xywh.as_chunks::<4>().0.iter().map(|d| (&d[..], *r)),
                fill,
                fills,
                alpha,
                blend,
                ts,
                color,
                |b, d, r| {
                    if d[2] > 0.0 && d[3] > 0.0 {
                        rounded(b, d[0], d[1], d[2], d[3], r);
                    }
                },
            );
        }
        Op::Pixels {
            at,
            cols,
            rows,
            cells,
            smooth,
            ..
        } => {
            let Some(grid) = cells_of(*cols, *rows, cells, color) else {
                return;
            };
            let place = ts.pre_concat(sk::Transform::from_row(
                at[2] / *cols as f32,
                0.0,
                0.0,
                at[3] / *rows as f32,
                at[0],
                at[1],
            ));
            dst.draw_pixmap(
                0,
                0,
                grid.as_ref(),
                &sk::PixmapPaint {
                    opacity: alpha.clamp(0.0, 1.0),
                    blend_mode: blend,
                    quality: if *smooth {
                        sk::FilterQuality::Bilinear
                    } else {
                        sk::FilterQuality::Nearest
                    },
                },
                place,
                None,
            );
        }
        _ => {}
    }
}

/// Many shapes, each `shape` adding its path: in one colour, one fill; each in its
/// own, one fill a colour.
#[allow(clippy::too_many_arguments)]
fn batch<'a>(
    dst: &mut sk::Pixmap,
    items: impl Iterator<Item = (&'a [f32], f32)>,
    fill: &Option<Ink>,
    fills: &[Color],
    alpha: f32,
    blend: sk::BlendMode,
    ts: sk::Transform,
    color: &dyn Fn(&Color) -> Rgba,
    shape: impl Fn(&mut sk::PathBuilder, &[f32], f32),
) {
    if fills.is_empty() {
        let mut b = sk::PathBuilder::new();
        for (d, r) in items {
            shape(&mut b, d, r);
        }
        if let (Some(path), Some(ink)) = (
            b.finish(),
            fill.as_ref().or(Some(&Ink::Color(Color::Current))),
        ) {
            put(dst, &path, ink, None, false, alpha, blend, ts, color);
        }
        return;
    }
    // Each colour once, with every shape in it.
    let mut by: Vec<(&Color, sk::PathBuilder)> = Vec::new();
    for (i, (d, r)) in items.enumerate() {
        let c = fills.get(i).unwrap_or(&fills[fills.len() - 1]);
        let at = match by.iter().position(|(k, _)| *k == c) {
            Some(k) => k,
            None => {
                by.push((c, sk::PathBuilder::new()));
                by.len() - 1
            }
        };
        shape(&mut by[at].1, d, r);
    }
    for (c, b) in by {
        if let Some(path) = b.finish() {
            put(
                dst,
                &path,
                &Ink::Color(c.clone()),
                None,
                false,
                alpha,
                blend,
                ts,
                color,
            );
        }
    }
}

/// A pixels op's cells as a picture a pixel a cell.
fn cells_of(
    cols: u32,
    rows: u32,
    cells: &Cells,
    color: &dyn Fn(&Color) -> Rgba,
) -> Option<sk::Pixmap> {
    let mut grid = sk::Pixmap::new(cols, rows)?;
    let px = grid.data_mut();
    match cells {
        Cells::Rgba(bytes) => {
            for (i, c) in bytes.as_chunks::<4>().0.iter().enumerate() {
                let a = c[3] as u32;
                px[i * 4] = ((c[0] as u32 * a + 127) / 255) as u8;
                px[i * 4 + 1] = ((c[1] as u32 * a + 127) / 255) as u8;
                px[i * 4 + 2] = ((c[2] as u32 * a + 127) / 255) as u8;
                px[i * 4 + 3] = c[3];
            }
        }
        Cells::Palette(palette, idx) => {
            let shown: Vec<[u8; 4]> = palette
                .iter()
                .map(|c| {
                    let c = color(c);
                    let a = c[3].clamp(0.0, 1.0);
                    [
                        (c[0] * a * 255.0).round() as u8,
                        (c[1] * a * 255.0).round() as u8,
                        (c[2] * a * 255.0).round() as u8,
                        (a * 255.0).round() as u8,
                    ]
                })
                .collect();
            for (i, k) in idx.iter().enumerate() {
                if let Some(c) = k.and_then(|k| shown.get(k as usize)) {
                    px[i * 4..i * 4 + 4].copy_from_slice(c);
                }
            }
        }
    }
    Some(grid)
}

/// A box's rich paint (`Paint::rich`) over `w` × `h` device pixels.
pub fn paint_box(p: &Paint, w: u32, h: u32, color: &dyn Fn(&Color) -> Rgba) -> Option<sk::Pixmap> {
    let mut pix = sk::Pixmap::new(w.max(1), h.max(1))?;
    let (fw, fh) = (w as f32, h as f32);
    let rect = sk::PathBuilder::from_rect(sk::Rect::from_xywh(0.0, 0.0, fw, fh)?);
    let id = sk::Transform::identity();
    let ink = match p {
        Paint::Color(c) => Ink::Color(c.clone()),
        Paint::Linear(angle, s) => {
            // CSS's angle: 0 is up, clockwise; its line as long as the box is across
            // that way, through its middle.
            let a = angle.to_radians();
            let (dx, dy) = (a.sin(), -a.cos());
            let len = (fw * dx).abs() + (fh * dy).abs();
            let (mx, my) = (fw / 2.0, fh / 2.0);
            Ink::Linear(
                [
                    mx - dx * len / 2.0,
                    my - dy * len / 2.0,
                    mx + dx * len / 2.0,
                    my + dy * len / 2.0,
                ],
                s.clone(),
            )
        }
        Paint::Radial([cx, cy], s) => {
            // As far as the farthest corner, as CSS's `farthest-corner`.
            let (x, y) = (cx * fw, cy * fh);
            let r = [(0.0, 0.0), (fw, 0.0), (0.0, fh), (fw, fh)]
                .iter()
                .map(|(a, b)| ((a - x) * (a - x) + (b - y) * (b - y)).sqrt())
                .fold(0.0f32, f32::max);
            Ink::Radial([x, y, r.max(1.0)], s.clone())
        }
        Paint::Conic([cx, cy, from], s) => Ink::Conic([cx * fw, cy * fh, *from], s.clone()),
    };
    put(
        &mut pix,
        &rect,
        &ink,
        None,
        false,
        1.0,
        sk::BlendMode::SourceOver,
        id,
        color,
    );
    Some(pix)
}

/// A picture file as a pixmap, or none when it can't be read.
pub fn file_pixmap(path: &str) -> Option<Rc<sk::Pixmap>> {
    // The pictures read last, kept: a game draws from the same sheets every frame.
    thread_local! {
        static READ: std::cell::RefCell<Vec<(String, Rc<sk::Pixmap>)>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    if let Some(p) = READ.with_borrow_mut(|read| {
        let i = read.iter().position(|(p, _)| p == path)?;
        let hit = read.remove(i);
        let pic = hit.1.clone();
        read.push(hit);
        Some(pic)
    }) {
        return Some(p);
    }
    let pic = Rc::new(read_pixmap(path)?);
    READ.with_borrow_mut(|read| {
        if read.len() >= 8 {
            read.remove(0);
        }
        read.push((path.to_string(), pic.clone()));
    });
    Some(pic)
}

/// Where a drawing's picture, or part of it, goes (docs/weft-ir.md, "Drawings").
struct Sprite {
    /// The part of the picture, `x, y, w, h` in its pixels.
    part: [f32; 4],
    /// The rect in the drawing's space it's stretched over.
    at: [f32; 4],
    /// What it's cut to, when not `at`.
    cut: Option<[f32; 4]>,
    flip: [bool; 2],
    smooth: bool,
    alpha: f32,
}

/// The whole pixels of `pic` that `part` (`x, y, w, h`) takes in, `[x0, y0, x1, y1]`,
/// within the picture: none where it takes in none.
fn pixels_of(pic: &sk::Pixmap, part: [f32; 4]) -> Option<[u32; 4]> {
    let [px, py, pw, ph] = part;
    let (x0, y0) = (px.floor().max(0.0) as u32, py.floor().max(0.0) as u32);
    let (x1, y1) = (
        ((px + pw).ceil().max(0.0) as u32).min(pic.width()),
        ((py + ph).ceil().max(0.0) as u32).min(pic.height()),
    );
    (x1 > x0 && y1 > y0).then_some([x0, y0, x1, y1])
}

/// Those pixels of `pic` as a picture of their own, so a part's edge is its own and
/// not the next sprite's on the sheet.
fn cut_out(pic: &sk::Pixmap, p: [u32; 4]) -> Option<sk::Pixmap> {
    sk::IntRect::from_xywh(p[0] as i32, p[1] as i32, p[2] - p[0], p[3] - p[1])
        .and_then(|r| pic.clone_rect(r))
}

/// Part of `pic` onto `dst` as `s` says, `ts` putting the drawing's space on it.
fn sprite(dst: &mut sk::Pixmap, pic: &sk::Pixmap, s: Sprite, ts: sk::Transform) {
    let Some(p) = pixels_of(pic, s.part) else {
        return;
    };
    if p == [0, 0, pic.width(), pic.height()] {
        put_part(dst, pic, p, &s, ts);
    } else if let Some(own) = cut_out(pic, p) {
        put_part(dst, &own, p, &s, ts);
    }
}

/// `part`, the pixels `p` of a picture, onto `dst` where `s` puts them. The part of
/// `s.part` past the picture's edge draws nothing. Where `ts` neither turns nor
/// skews, its edges go on whole device pixels, so tiles side by side leave no seam.
fn put_part(dst: &mut sk::Pixmap, part: &sk::Pixmap, p: [u32; 4], s: &Sprite, ts: sk::Transform) {
    let ([px, py, pw, ph], [ax, ay, aw, ah]) = (s.part, s.at);
    if pw <= 0.0 || ph <= 0.0 || aw <= 0.0 || ah <= 0.0 {
        return;
    }
    let (kx, ky) = (aw / pw, ah / ph);
    // Where the pixels it has go across and down the box, mirrored in it by `flip`.
    let span = |from: f32, to: f32, start: f32, size: f32, k: f32, flip: bool| {
        let (lo, hi) = (from * k, to * k);
        if flip {
            (start + size - hi, start + size - lo)
        } else {
            (start + lo, start + hi)
        }
    };
    let (l, r) = span(p[0] as f32 - px, p[2] as f32 - px, ax, aw, kx, s.flip[0]);
    let (t, b) = span(p[1] as f32 - py, p[3] as f32 - py, ay, ah, ky, s.flip[1]);
    let place = sk::Transform::from_row(
        if s.flip[0] { -kx } else { kx },
        0.0,
        0.0,
        if s.flip[1] { -ky } else { ky },
        if s.flip[0] { r } else { l },
        if s.flip[1] { b } else { t },
    );
    // What it fills: its pixels' rect, within the box and what it's cut to.
    let [cx, cy, cw, ch] = s.cut.unwrap_or(s.at);
    let (l, r) = (l.max(ax).max(cx), r.min(ax + aw).min(cx + cw));
    let (t, b) = (t.max(ay).max(cy), b.min(ay + ah).min(cy + ch));
    if r <= l || b <= t {
        return;
    }
    let shader = sk::Pattern::new(
        part.as_ref(),
        sk::SpreadMode::Pad,
        if s.smooth {
            sk::FilterQuality::Bicubic
        } else {
            sk::FilterQuality::Nearest
        },
        s.alpha.clamp(0.0, 1.0),
        ts.pre_concat(place),
    );
    let mut paint = sk::Paint {
        shader,
        ..Default::default()
    };
    if ts.kx == 0.0 && ts.ky == 0.0 {
        let (x0, x1) = (ts.sx * l + ts.tx, ts.sx * r + ts.tx);
        let (y0, y1) = (ts.sy * t + ts.ty, ts.sy * b + ts.ty);
        let (x0, x1) = (x0.min(x1).round(), x0.max(x1).round());
        let (y0, y1) = (y0.min(y1).round(), y0.max(y1).round());
        if let Some(rect) = sk::Rect::from_ltrb(x0, y0, x1, y1) {
            paint.anti_alias = false;
            dst.fill_rect(rect, &paint, sk::Transform::identity(), None);
        }
    } else if let Some(rect) = sk::Rect::from_ltrb(l, t, r, b) {
        dst.fill_rect(rect, &paint, ts, None);
    }
}

fn read_pixmap(path: &str) -> Option<sk::Pixmap> {
    // By its bytes: the app keeps a file as `picture`, with no ending to go by.
    let img = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .ok()?
        .decode()
        .ok()?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let mut data = img.into_raw();
    for p in data.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
    sk::Pixmap::from_vec(data, sk::IntSize::from_wh(w, h)?)
}

/// A picture as GPUI takes one: BGRA, not premultiplied, consuming the pixmap in place.
pub fn into_bgra(pix: sk::Pixmap) -> Vec<u8> {
    let mut out = pix.take();
    bgra_in_place(&mut out);
    out
}

/// A picture as GPUI takes one: BGRA, not premultiplied.
#[allow(dead_code)]
pub fn bgra(pix: &sk::Pixmap) -> Vec<u8> {
    let mut out = pix.data().to_vec();
    bgra_in_place(&mut out);
    out
}

fn bgra_in_place(out: &mut [u8]) {
    const RECIP: [u32; 256] = {
        let mut t = [0u32; 256];
        let mut a = 1usize;
        while a < 256 {
            t[a] = ((255u32 << 16) + (a as u32 / 2)) / a as u32;
            a += 1;
        }
        t
    };
    for p in out.as_chunks_mut::<4>().0 {
        let a = p[3];
        if a == 255 || a == 0 {
            p.swap(0, 2);
            continue;
        }
        let inv = RECIP[a as usize];
        let r = ((p[0] as u32 * inv + 32768) >> 16).min(255) as u8;
        let g = ((p[1] as u32 * inv + 32768) >> 16).min(255) as u8;
        let b = ((p[2] as u32 * inv + 32768) >> 16).min(255) as u8;
        p[0] = b;
        p[1] = g;
        p[2] = r;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn ink(c: &Color) -> Rgba {
        match c {
            Color::Rgba(n) => [
                ((n >> 24) & 0xff) as f32 / 255.0,
                ((n >> 16) & 0xff) as f32 / 255.0,
                ((n >> 8) & 0xff) as f32 / 255.0,
                (n & 0xff) as f32 / 255.0,
            ],
            _ => [0.0, 0.0, 0.0, 1.0],
        }
    }

    fn at(p: &sk::Pixmap, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * p.width() + x) * 4) as usize;
        let d = p.data();
        [d[i], d[i + 1], d[i + 2], d[i + 3]]
    }

    /// A font whose every letter is a solid block half as wide as it's tall, its top
    /// at the ascent, 0.8 of its size.
    struct Blocks;

    impl Fonts for Blocks {
        fn measure(&self, w: &Words) -> Option<[f32; 3]> {
            let n = w.text.chars().count() as f32;
            Some([n * w.size / 2.0, w.size * 0.8, w.size * 0.2])
        }

        fn glyphs(&self, w: &Words, x: f32, y: f32) -> Vec<Glyph> {
            let (gw, gh) = ((w.size / 2.0) as u32, w.size as u32);
            (0..w.text.chars().count())
                .map(|i| Glyph {
                    x: (x + i as f32 * w.size / 2.0).round() as i32,
                    y: (y - w.size * 0.8).round() as i32,
                    w: gw,
                    h: gh,
                    data: vec![255u8; (gw * gh) as usize].into(),
                    color: false,
                })
                .collect()
        }
    }

    #[test]
    fn sprites_and_tiles_come_from_part_of_a_picture() {
        // A sheet 4 by 2: red on the left half, blue on the right.
        let mut sheet = sk::Pixmap::new(4, 2).unwrap();
        for (i, p) in sheet.data_mut().chunks_mut(4).enumerate() {
            p.copy_from_slice(if i % 4 < 2 {
                &[255, 0, 0, 255]
            } else {
                &[0, 0, 255, 255]
            });
        }
        let sheet = Rc::new(sheet);
        let file = |_: &str| Some(sheet.clone());
        let (red, blue, clear) = ([255, 0, 0, 255], [0, 0, 255, 255], [0, 0, 0, 0]);
        let unit = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let image = |src: Option<[f32; 4]>, flip: [bool; 2]| Op::Image {
            file: "s".into(),
            r: [0.0, 0.0, 8.0, 8.0],
            src,
            flip,
            smooth: false,
            alpha: 1.0,
        };
        // Its blue half over the whole box, sharp.
        let ops = [image(Some([2.0, 0.0, 2.0, 2.0]), [false; 2])];
        let p = picture(&ops, unit, 8, 8, &ink, &file, &Blocks)
            .unwrap()
            .pixmap;
        assert_eq!((at(&p, 0, 0), at(&p, 7, 7)), (blue, blue));
        // The whole sheet mirrored across: blue on the left.
        let ops = [image(Some([0.0, 0.0, 4.0, 2.0]), [true, false])];
        let p = picture(&ops, unit, 8, 8, &ink, &file, &Blocks)
            .unwrap()
            .pixmap;
        assert_eq!((at(&p, 1, 4), at(&p, 6, 4)), (blue, red));
        // Tiles 2 by 2: tile 1 is blue, 0 red, and -1 none.
        let ops = [Op::Tiles {
            file: "s".into(),
            tile: [2.0, 2.0],
            at: [0.0, 0.0, 8.0, 8.0],
            cols: 2,
            rows: 2,
            cells: Arc::new(vec![1, 0, -1, 1]),
            smooth: false,
            alpha: 1.0,
        }];
        let p = picture(&ops, unit, 8, 8, &ink, &file, &Blocks)
            .unwrap()
            .pixmap;
        assert_eq!(
            [at(&p, 1, 1), at(&p, 6, 1), at(&p, 1, 6), at(&p, 6, 6)],
            [blue, red, clear, blue]
        );
        // Edge to edge, with no seam where tiles meet.
        assert_eq!((at(&p, 3, 1), at(&p, 4, 1)), (blue, red));
        // A part running past the sheet's edge draws only what's on the sheet, where
        // it falls in the box: its last two columns over the left half.
        let ops = [image(Some([2.0, 0.0, 4.0, 2.0]), [false; 2])];
        let p = picture(&ops, unit, 8, 8, &ink, &file, &Blocks)
            .unwrap()
            .pixmap;
        assert_eq!((at(&p, 3, 4), at(&p, 5, 4)), (blue, clear));
    }

    fn square(c: u32, x: f32, y: f32, side: f32) -> Op {
        Op::Path {
            d: vec![
                Seg::M(x, y),
                Seg::L(x + side, y),
                Seg::L(x + side, y + side),
                Seg::L(x, y + side),
                Seg::Z,
            ],
            fill: Some(Ink::Color(Color::Rgba(c))),
            stroke: None,
            sw: 1.0,
            dash: vec![],
            round_cap: false,
            round_join: false,
            even: false,
            alpha: 1.0,
            fx: Fx::default(),
            draw: 1.0,
        }
    }

    fn word(text: &str, x: f32, y: f32, c: u32) -> Op {
        Op::Text {
            x,
            y,
            text: text.into(),
            size: 10.0,
            weight: 400.0,
            mono: false,
            fill: Some(Ink::Color(Color::Rgba(c))),
            anchor: "start".into(),
            base: "alphabetic".into(),
            alpha: 1.0,
            fx: Fx::default(),
        }
    }

    fn draw(ops: &[Op], m: [f32; 6], w: u32, h: u32) -> sk::Pixmap {
        picture(ops, m, w, h, &ink, &|_| None, &Blocks)
            .unwrap()
            .pixmap
    }

    const ONE: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

    #[test]
    fn words_are_drawn_in_their_place_among_the_rest() {
        // A word, then a square over it: the square shows. The other way, the word.
        let under = draw(
            &[
                word("ab", 2.0, 12.0, 0xff0000ff),
                square(0x0000ffff, 0.0, 0.0, 20.0),
            ],
            ONE,
            20,
            20,
        );
        assert_eq!(at(&under, 4, 8), [0, 0, 255, 255]);
        let over = draw(
            &[
                square(0x0000ffff, 0.0, 0.0, 20.0),
                word("ab", 2.0, 12.0, 0xff0000ff),
            ],
            ONE,
            20,
            20,
        );
        assert_eq!(at(&over, 4, 8), [255, 0, 0, 255]);
        // Its baseline at y, its top at the ascent: 12 - 8 = 4.
        assert_eq!(at(&over, 4, 3), [0, 0, 255, 255]);
        assert_eq!(at(&over, 4, 4), [255, 0, 0, 255]);
    }

    #[test]
    fn words_take_their_layers_effects() {
        // In a blurred group, a word spreads past its letters; in a multiplied one, it
        // mixes with what's under it.
        let blurred = draw(
            &[
                Op::Push {
                    m: ONE,
                    alpha: 1.0,
                    fx: Fx {
                        blur: 2.0,
                        ..Fx::default()
                    },
                    motion: None,
                },
                word("a", 10.0, 20.0, 0x000000ff),
                Op::Pop,
            ],
            ONE,
            30,
            30,
        );
        // The letter is 10 to 15 across and 12 to 22 down; 3 px left of it, some shows.
        assert!(at(&blurred, 7, 17)[3] > 0, "{:?}", at(&blurred, 7, 17));
        assert!(at(&blurred, 12, 17)[3] < 255);
        let mixed = draw(
            &[
                square(0x808080ff, 0.0, 0.0, 30.0),
                Op::Push {
                    m: ONE,
                    alpha: 0.5,
                    fx: Fx {
                        blend: Blend::Multiply,
                        ..Fx::default()
                    },
                    motion: None,
                },
                word("a", 10.0, 20.0, 0x808080ff),
                Op::Pop,
            ],
            ONE,
            30,
            30,
        );
        // 0.5 × 0.5 multiplied, at half: 0.5 × 0.25 + 0.5 × 0.5 = 0.375, about 96.
        let c = at(&mixed, 12, 17);
        assert!((90..=102).contains(&c[0]), "{c:?}");
    }

    #[test]
    fn words_turn_with_their_drawing_and_are_placed_by_their_anchor() {
        // Turned a quarter: the word runs down from where it's put, not across.
        let k = std::f32::consts::FRAC_PI_2;
        let (sin, cos) = k.sin_cos();
        let turned = [cos, sin, -sin, cos, 20.0, 0.0];
        let pix = draw(&[word("abc", 0.0, 0.0, 0xff0000ff)], turned, 30, 30);
        // Across 15 px and 8 px up from its baseline: turned, 15 down and 8 to the right.
        assert!(at(&pix, 22, 10)[3] > 200, "{:?}", at(&pix, 22, 10));
        assert_eq!(at(&pix, 10, 2)[3], 0);
        assert_eq!(
            start(30.0, 8.0, 2.0, 10.0, "middle", "middle"),
            (-15.0, 3.0)
        );
        assert_eq!(start(30.0, 8.0, 2.0, 10.0, "end", "hanging"), (-30.0, 7.0));
        assert_eq!(
            start(30.0, 8.0, 2.0, 10.0, "start", "alphabetic"),
            (0.0, 0.0)
        );
    }

    #[test]
    fn blurs_spread_and_keep_their_weight() {
        let mut p = sk::Pixmap::new(41, 41).unwrap();
        let i = (20 * 41 + 20) * 4;
        p.data_mut()[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
        blur(&mut p, 3.0);
        let total: u32 = p
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| c[3] as u32)
            .sum();
        // One pixel's weight, spread, with a little lost to rounding.
        assert!((200..=300).contains(&total), "{total}");
        assert!(at(&p, 20, 20)[3] > at(&p, 24, 20)[3] && at(&p, 24, 20)[3] > 0);
    }

    #[test]
    fn draws_pixels_sharp_and_dots_in_their_colours() {
        let ops = vec![
            Op::Pixels {
                at: [0.0, 0.0, 20.0, 10.0],
                cols: 2,
                rows: 1,
                cells: Cells::Palette(
                    vec![Color::Rgba(0xff0000ff), Color::Rgba(0x0000ffff)],
                    vec![Some(0), Some(1)],
                ),
                smooth: false,
                alpha: 1.0,
                fx: Fx::default(),
            },
            Op::Dots {
                xyr: vec![5.0, 15.0, 3.0, 15.0, 15.0, 3.0],
                fill: None,
                fills: vec![Color::Rgba(0x00ff00ff), Color::Rgba(0xffffffff)],
                alpha: 1.0,
                fx: Fx::default(),
            },
        ];
        let pic = picture(
            &ops,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            20,
            20,
            &ink,
            &|_| None,
            &Blocks,
        )
        .unwrap();
        assert_eq!(at(&pic.pixmap, 9, 5), [255, 0, 0, 255]);
        assert_eq!(at(&pic.pixmap, 10, 5), [0, 0, 255, 255]);
        assert_eq!(at(&pic.pixmap, 5, 15), [0, 255, 0, 255]);
        assert_eq!(at(&pic.pixmap, 15, 15), [255, 255, 255, 255]);
    }

    #[test]
    fn a_group_blends_as_one_layer() {
        let square = |c: u32| Op::Path {
            d: vec![
                Seg::M(0.0, 0.0),
                Seg::L(10.0, 0.0),
                Seg::L(10.0, 10.0),
                Seg::L(0.0, 10.0),
                Seg::Z,
            ],
            fill: Some(Ink::Color(Color::Rgba(c))),
            stroke: None,
            sw: 1.0,
            dash: vec![],
            round_cap: false,
            round_join: false,
            even: false,
            alpha: 1.0,
            fx: Fx::default(),
            draw: 1.0,
        };
        let ops = vec![
            square(0x808080ff),
            Op::Push {
                m: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                alpha: 1.0,
                fx: Fx {
                    blend: Blend::Multiply,
                    ..Fx::default()
                },
                motion: None,
            },
            square(0x808080ff),
            Op::Pop,
        ];
        let pic = picture(
            &ops,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            10,
            10,
            &ink,
            &|_| None,
            &Blocks,
        )
        .unwrap();
        let c = at(&pic.pixmap, 5, 5);
        // 0.5 × 0.5: a quarter.
        assert!((60..=68).contains(&c[0]), "{c:?}");
    }

    #[test]
    fn a_conic_gradient_turns_from_its_angle() {
        let p = paint_box(
            &Paint::Conic(
                [0.5, 0.5, 0.0],
                vec![
                    (0.0, Color::Rgba(0xff0000ff)),
                    (1.0, Color::Rgba(0x0000ffff)),
                ],
            ),
            40,
            40,
            &ink,
        )
        .unwrap();
        // Just right of the top it's nearly red; just left of it, nearly blue.
        let (right, left) = (at(&p, 21, 2), at(&p, 18, 2));
        assert!(right[0] > 200 && left[2] > 200, "{right:?} {left:?}");
    }

    /// What a frame of the gallery's aurora costs, drawn at the chat's width, 682 × 340,
    /// at 2×: `cargo test --release aurora_frame -- --ignored --nocapture`, once
    /// `tests/weft/gallery_trees.calx` has written the iPhone's sample views.
    #[test]
    #[ignore = "a measurement"]
    fn aurora_frame() {
        let text = std::fs::read_to_string("../ios/Loom/Core/SampleViews.json").unwrap();
        let all: serde_json::Value = serde_json::from_str(&text).unwrap();
        let aurora = all
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == "aurora")
            .unwrap();
        let view = super::super::View::of(&aurora["view"]).unwrap();
        fn draw(n: &super::super::Node) -> Option<(std::sync::Arc<Vec<Op>>, [f32; 4])> {
            if let super::super::Kind::Draw { ops, vb, .. } = &n.kind {
                return Some((ops.clone(), *vb));
            }
            n.c.iter().find_map(draw)
        }
        let (ops, vb) = draw(&view.tree).unwrap();
        let (w, h, s) = (682u32, 340u32, 2.0f32);
        let k = (w as f32 / vb[2]).min(h as f32 / vb[3]) * s;
        let m = [k, 0.0, 0.0, k, -vb[0] * k, -vb[1] * k];
        let start = std::time::Instant::now();
        let n = 10;
        for _ in 0..n {
            picture(&ops, m, w * 2, h * 2, &ink, &|_| None, &Blocks).unwrap();
        }
        let each = start.elapsed() / n;
        println!(
            "aurora: {} ops, {each:?} a frame at {}x{}",
            ops.len(),
            w * 2,
            h * 2
        );
    }
}
