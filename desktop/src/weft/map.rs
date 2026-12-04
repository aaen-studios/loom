//! A map in a view (docs/weft-ir.md, "Maps"): the basemap's tiles, drawn here from the
//! vector tiles the instance keeps (`GET /tiles`, through the core's `tile.get`), in
//! Protomaps' grayscale flavour in the light and its dark one in the dark; and the
//! view's route, area and markers over them. The instance found every place and said
//! where the map starts; panning and zooming are the app's, at the display's rate.
//!
//! A tile is decoded and drawn into a picture on a thread of its own, at its zoom's
//! widths, and kept: the map shows it scaled between zooms, its parent's in its place
//! while it comes. Zoom is as Protomaps' styles have it: the world is 512 pixels wide at
//! zoom 0.

use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::*;
use serde_json::{json, Value};

use super::{Color, Op, Press};

/// The deepest zoom there are tiles for, and the deepest a map is drawn.
pub const TILE_ZOOM_MOST: u8 = 15;
pub const ZOOM_MOST: f64 = 18.0;
/// The room kept round the markers when a map fits them, as the instance frames it:
/// top, sides, bottom (shared/weft/map.calx).
const PAD_TOP: f64 = 48.0;
const PAD_SIDE: f64 = 60.0;
const PAD_BOTTOM: f64 = 24.0;
/// The tiles' pictures kept, and drawn at once on threads of their own.
const PICTURES_KEPT: usize = 64;
const DRAWING_MOST: usize = 4;
/// How long a tile that couldn't be had waits before it's asked for again.
const AGAIN: Duration = Duration::from_secs(30);

/// A map node, as the instance resolved it.
#[derive(Clone, Debug, PartialEq)]
pub struct MapNode {
    /// Where it starts: its middle and zoom, or none while its place is being found.
    pub center: Option<(f64, f64)>,
    pub zoom: f64,
    /// The bounds of what's on it, `[south, west, north, east]`, which the map fits to its
    /// own size when the view didn't say where it's centred.
    pub fit: Option<[f64; 4]>,
    pub markers: Vec<Marker>,
    pub route: Vec<(f64, f64)>,
    pub area: Vec<(f64, f64)>,
    /// Whether every marker's label shows; with many, a press shows one's.
    pub labels: bool,
    /// The handler a press on a marker goes to, for its logic.
    pub on: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub lat: f64,
    pub lon: f64,
    pub title: String,
    pub icon: Option<Arc<Vec<Op>>>,
    pub color: Option<Color>,
    pub press: Option<Press>,
    /// What its logic hears of it: the marker as the view gave it.
    pub value: Value,
}

fn pair(v: &Value) -> Option<(f64, f64)> {
    let a = v.as_array()?;
    Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?))
}

fn points(v: Option<&Value>) -> Vec<(f64, f64)> {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(pair).take(2000).collect(),
        _ => Vec::new(),
    }
}

impl MapNode {
    pub fn of(v: &Value, ops: impl Fn(Option<&Value>) -> Option<Vec<Op>>) -> MapNode {
        let markers = match v.get("markers") {
            Some(Value::Array(a)) => a
                .iter()
                .take(500)
                .filter_map(|m| {
                    Some(Marker {
                        lat: m.get("lat")?.as_f64()?,
                        lon: m.get("lon")?.as_f64()?,
                        title: m
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        icon: ops(m.get("ops")).filter(|o| !o.is_empty()).map(Arc::new),
                        color: m.get("color").and_then(Color::of),
                        press: m.get("press").and_then(Press::of),
                        value: m.get("value").cloned().unwrap_or(Value::Null),
                    })
                })
                .collect(),
            _ => Vec::new(),
        };
        let fit = v.get("fit").and_then(Value::as_array).and_then(|a| {
            let n: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
            (n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
        });
        MapNode {
            center: v.get("center").and_then(pair),
            zoom: v
                .get("zoom")
                .and_then(Value::as_f64)
                .unwrap_or(1.0)
                .clamp(0.0, ZOOM_MOST),
            fit,
            markers,
            route: points(v.get("route")),
            area: points(v.get("area")),
            labels: v.get("labels").and_then(Value::as_bool) != Some(false),
            on: v
                .get("on")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        }
    }
}

// --- Where things are ---

/// Where a spot is on the world, from 0 to 1 across and down (Web Mercator).
pub fn world(lat: f64, lon: f64) -> (f64, f64) {
    let la = lat.clamp(-85.05112878, 85.05112878).to_radians();
    let x = (lon + 180.0) / 360.0;
    let y = (1.0 - (la.tan() + 1.0 / la.cos()).ln() / PI) / 2.0;
    (x, y)
}

/// The world's width in pixels at `zoom`.
pub fn world_px(zoom: f64) -> f64 {
    512.0 * 2f64.powf(zoom)
}

/// Where the map shows: its middle on the world, from 0 to 1, and its zoom. `moved` once
/// the person moved it, so a new frame from the instance doesn't take it back; `drag`
/// while a press on it is held: where it was pressed, and the middle then.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cam {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    pub moved: bool,
    /// The frame it was set from (`frame_key`), and the size it was fitted to.
    pub from: u64,
    pub size: (f32, f32),
    pub drag: Option<Drag>,
    /// The marker whose label a press shows, on a map with many.
    pub shown: Option<usize>,
    /// The last press, for a double press.
    pub last_press: Option<(Instant, f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub at: (f32, f32),
    pub from: (f64, f64),
    pub moved: bool,
}

impl Cam {
    /// The pixel on the screen of `(x, y)` on the world, in a map `w` × `h` at `origin`.
    pub fn screen(&self, x: f64, y: f64, b: Bounds<Pixels>) -> (f32, f32) {
        let k = world_px(self.zoom);
        let (w, h) = (b.size.width.f() as f64, b.size.height.f() as f64);
        (
            (b.origin.x.f() as f64 + w / 2.0 + (x - self.x) * k) as f32,
            (b.origin.y.f() as f64 + h / 2.0 + (y - self.y) * k) as f32,
        )
    }

    /// The point on the world under the pixel `(sx, sy)`.
    pub fn at(&self, sx: f32, sy: f32, b: Bounds<Pixels>) -> (f64, f64) {
        let k = world_px(self.zoom);
        let (w, h) = (b.size.width.f() as f64, b.size.height.f() as f64);
        (
            self.x + (sx as f64 - b.origin.x.f() as f64 - w / 2.0) / k,
            self.y + (sy as f64 - b.origin.y.f() as f64 - h / 2.0) / k,
        )
    }

    /// Zoomed by `by` (levels) about the pixel `(sx, sy)`, which stays where it is.
    pub fn zoomed(mut self, by: f64, sx: f32, sy: f32, b: Bounds<Pixels>) -> Cam {
        let (px_, py_) = self.at(sx, sy, b);
        let z = (self.zoom + by).clamp(0.0, ZOOM_MOST);
        let k = world_px(self.zoom) / world_px(z);
        self.x = px_ - (px_ - self.x) * k;
        self.y = py_ - (py_ - self.y) * k;
        self.zoom = z;
        self.moved = true;
        self.kept()
    }

    /// Kept on the world: up and down it stays inside it, and across it goes round.
    pub fn kept(mut self) -> Cam {
        self.x = self.x.rem_euclid(1.0);
        self.y = self.y.clamp(0.0, 1.0);
        self
    }
}

/// What a frame from the instance is known by, so a new one sets the map again.
pub fn frame_key(m: &MapNode) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    format!("{:?}{:?}{:?}", m.center, m.zoom, m.fit).hash(&mut h);
    h.finish()
}

/// Where the map starts in a box `w` × `h`: its `fit` fitted with room round it, or its
/// centre and zoom as the instance said.
pub fn start(m: &MapNode, w: f32, h: f32) -> Cam {
    let mut c = Cam {
        zoom: m.zoom,
        from: frame_key(m),
        size: (w, h),
        ..Cam::default()
    };
    if let Some((lat, lon)) = m.center {
        (c.x, c.y) = world(lat, lon);
    }
    if let Some([s, west, n, e]) = m.fit {
        let (x0, y1) = world(s, west);
        let (x1, y0) = world(n, e);
        let room_w = (w as f64 - 2.0 * PAD_SIDE).max(32.0);
        let room_h = (h as f64 - PAD_TOP - PAD_BOTTOM).max(32.0);
        let mut zoom = 12.0f64;
        if x1 - x0 > 1e-9 || y1 - y0 > 1e-9 {
            let across = (room_w / (512.0 * (x1 - x0).max(1e-9))).log2();
            let down = (room_h / (512.0 * (y1 - y0).max(1e-9))).log2();
            zoom = across.min(down).clamp(0.0, 12.0);
        }
        c.zoom = zoom;
        c.x = (x0 + x1) / 2.0;
        c.y = ((y0 + y1) / 2.0 - (PAD_TOP - PAD_BOTTOM) / 2.0 / world_px(zoom)).clamp(0.0, 1.0);
    }
    c
}

// --- Vector tiles (Mapbox Vector Tile 2.1, as protobuf) ---

struct Pb<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Pb<'a> {
    fn new(b: &'a [u8]) -> Pb<'a> {
        Pb { b, i: 0 }
    }

    fn more(&self) -> bool {
        self.i < self.b.len()
    }

    fn varint(&mut self) -> Option<u64> {
        let mut out = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *self.b.get(self.i)?;
            self.i += 1;
            out |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Some(out);
            }
        }
        None
    }

    fn key(&mut self) -> Option<(u64, u8)> {
        let k = self.varint()?;
        Some((k >> 3, (k & 7) as u8))
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.varint()? as usize;
        let end = self.i.checked_add(n)?;
        let out = self.b.get(self.i..end)?;
        self.i = end;
        Some(out)
    }

    fn fixed(&mut self, n: usize) -> Option<&'a [u8]> {
        let out = self.b.get(self.i..self.i + n)?;
        self.i += n;
        Some(out)
    }

    fn skip(&mut self, wire: u8) -> Option<()> {
        match wire {
            0 => self.varint().map(|_| ()),
            1 => self.fixed(8).map(|_| ()),
            2 => self.bytes().map(|_| ()),
            5 => self.fixed(4).map(|_| ()),
            _ => None,
        }
    }

    fn packed(&mut self) -> Option<Vec<u64>> {
        let mut p = Pb::new(self.bytes()?);
        let mut out = Vec::new();
        while p.more() {
            out.push(p.varint()?);
        }
        Some(out)
    }
}

/// A tile's value: words or a number, as its features name them.
#[derive(Clone, Debug, PartialEq)]
enum Val {
    Text(String),
    Num(f64),
    Yes(bool),
}

fn val(b: &[u8]) -> Option<Val> {
    let mut p = Pb::new(b);
    let mut out = None;
    while p.more() {
        let (f, w) = p.key()?;
        out = Some(match (f, w) {
            (1, 2) => Val::Text(String::from_utf8_lossy(p.bytes()?).into_owned()),
            (2, 5) => Val::Num(f32::from_le_bytes(p.fixed(4)?.try_into().ok()?) as f64),
            (3, 1) => Val::Num(f64::from_le_bytes(p.fixed(8)?.try_into().ok()?)),
            (4, 0) | (5, 0) => Val::Num(p.varint()? as i64 as f64),
            (6, 0) => {
                let n = p.varint()?;
                Val::Num(((n >> 1) as i64 ^ -((n & 1) as i64)) as f64)
            }
            (7, 0) => Val::Yes(p.varint()? != 0),
            _ => {
                p.skip(w)?;
                continue;
            }
        });
    }
    out
}

/// One of a tile's features: its kind of shape, what of its properties the styles read,
/// and its rings or lines (or points), in the tile's own units, 0 to 1 across it.
#[derive(Clone, Debug, Default)]
pub struct Feature {
    pub shape: u8,
    pub kind: String,
    pub detail: String,
    pub detail_num: f64,
    pub min_zoom: f64,
    pub rank: f64,
    pub name: String,
    pub tunnel: bool,
    pub bridge: bool,
    pub link: bool,
    pub parts: Vec<Vec<(f32, f32)>>,
}

/// A tile's layers by name, each its features.
pub type Layers = HashMap<String, Vec<Feature>>;

/// The layers of the vector tile `b`; none when it isn't one.
pub fn decode(b: &[u8]) -> Option<Layers> {
    let mut out = Layers::new();
    let mut p = Pb::new(b);
    while p.more() {
        let (f, w) = p.key()?;
        if f == 3 && w == 2 {
            let (name, feats) = layer(p.bytes()?)?;
            out.entry(name).or_default().extend(feats);
        } else {
            p.skip(w)?;
        }
    }
    Some(out)
}

fn layer(b: &[u8]) -> Option<(String, Vec<Feature>)> {
    let mut p = Pb::new(b);
    let (mut name, mut keys, mut vals, mut raw, mut extent) =
        (String::new(), Vec::new(), Vec::new(), Vec::new(), 4096.0f32);
    while p.more() {
        let (f, w) = p.key()?;
        match (f, w) {
            (1, 2) => name = String::from_utf8_lossy(p.bytes()?).into_owned(),
            (2, 2) => raw.push(p.bytes()?),
            (3, 2) => keys.push(String::from_utf8_lossy(p.bytes()?).into_owned()),
            (4, 2) => vals.push(val(p.bytes()?)),
            (5, 0) => extent = (p.varint()? as f32).max(1.0),
            _ => p.skip(w)?,
        }
    }
    let feats = raw
        .into_iter()
        .filter_map(|b| feature(b, &keys, &vals, extent))
        .collect();
    Some((name, feats))
}

fn feature(b: &[u8], keys: &[String], vals: &[Option<Val>], extent: f32) -> Option<Feature> {
    let mut p = Pb::new(b);
    let mut f = Feature::default();
    let (mut tags, mut geom) = (Vec::new(), Vec::new());
    while p.more() {
        let (k, w) = p.key()?;
        match (k, w) {
            (2, 2) => tags = p.packed()?,
            (3, 0) => f.shape = p.varint()? as u8,
            (4, 2) => geom = p.packed()?,
            _ => p.skip(w)?,
        }
    }
    for kv in tags.as_chunks::<2>().0 {
        let (Some(key), Some(Some(v))) = (keys.get(kv[0] as usize), vals.get(kv[1] as usize))
        else {
            continue;
        };
        let words = || match v {
            Val::Text(s) => s.clone(),
            Val::Num(n) => n.to_string(),
            Val::Yes(y) => y.to_string(),
        };
        let number = || match v {
            Val::Num(n) => *n,
            Val::Text(s) => s.parse().unwrap_or(0.0),
            Val::Yes(y) => *y as u8 as f64,
        };
        match key.as_str() {
            "kind" => f.kind = words(),
            "kind_detail" => {
                f.detail = words();
                f.detail_num = number();
            }
            "min_zoom" => f.min_zoom = number(),
            "population_rank" => f.rank = number(),
            "name" => f.name = words(),
            "is_tunnel" => f.tunnel = number() != 0.0,
            "is_bridge" => f.bridge = number() != 0.0,
            "is_link" => f.link = number() != 0.0,
            _ => {}
        }
    }
    // Its geometry: MoveTo, LineTo and ClosePath, each point moved from the last.
    let (mut x, mut y, mut i) = (0i64, 0i64, 0usize);
    let mut part: Vec<(f32, f32)> = Vec::new();
    let unit = |v: i64| v as f32 / extent;
    while i < geom.len() {
        let c = geom[i];
        i += 1;
        let (id, count) = (c & 7, (c >> 3) as usize);
        match id {
            1 | 2 => {
                for _ in 0..count {
                    let (dx, dy) = (*geom.get(i)?, *geom.get(i + 1)?);
                    i += 2;
                    x += ((dx >> 1) as i64) ^ -((dx & 1) as i64);
                    y += ((dy >> 1) as i64) ^ -((dy & 1) as i64);
                    if id == 1 && !part.is_empty() && f.shape != 1 {
                        f.parts.push(std::mem::take(&mut part));
                    }
                    if f.shape == 1 {
                        f.parts.push(vec![(unit(x), unit(y))]);
                    } else {
                        part.push((unit(x), unit(y)));
                    }
                }
            }
            7 => {
                if let Some(first) = part.first().copied() {
                    part.push(first);
                }
                f.parts.push(std::mem::take(&mut part));
            }
            _ => return None,
        }
    }
    if !part.is_empty() {
        f.parts.push(part);
    }
    Some(f)
}

// --- The flavours (@protomaps/basemaps v4: grayscale and dark) ---

/// The colours a flavour draws with, as `0xRRGGBB`.
struct Flavor {
    background: u32,
    earth: u32,
    park: u32,
    wood: u32,
    scrub: u32,
    glacier: u32,
    sand: u32,
    zoo: u32,
    hospital: u32,
    industrial: u32,
    school: u32,
    beach: u32,
    aerodrome: u32,
    pedestrian: u32,
    pier: u32,
    water: u32,
    buildings: u32,
    other: u32,
    minor: u32,
    link: u32,
    major: u32,
    highway: u32,
    casing: u32,
    railway: u32,
    boundaries: u32,
    city_label: u32,
    city_halo: u32,
    /// Its landcover at low zooms, by kind, where it has one.
    landcover: &'static [(&'static str, u32)],
}

const GRAYSCALE: Flavor = Flavor {
    background: 0xa3a3a3,
    earth: 0xcccccc,
    park: 0xc2c2c2,
    wood: 0xc2c2c2,
    scrub: 0xc2c2c2,
    glacier: 0xd2d2d2,
    sand: 0xd2d2d2,
    zoo: 0xc7c7c7,
    hospital: 0xd0d0d0,
    industrial: 0xc6c6c6,
    school: 0xd0d0d0,
    beach: 0xd2d2d2,
    aerodrome: 0xc9c9c9,
    pedestrian: 0xc4c4c4,
    pier: 0xb8b8b8,
    water: 0xa3a3a3,
    buildings: 0xe0e0e0,
    other: 0xe0e0e0,
    minor: 0xebebeb,
    link: 0xebebeb,
    major: 0xebebeb,
    highway: 0xebebeb,
    casing: 0xcccccc,
    railway: 0xf5f5f5,
    boundaries: 0x5c5c5c,
    city_label: 0x474747,
    city_halo: 0xcccccc,
    landcover: &[],
};

const DARK: Flavor = Flavor {
    background: 0x34373d,
    earth: 0x1f1f1f,
    park: 0x192a24,
    wood: 0x202121,
    scrub: 0x222323,
    glacier: 0x1c1c1c,
    sand: 0x212123,
    zoo: 0x222323,
    hospital: 0x252424,
    industrial: 0x222222,
    school: 0x262323,
    beach: 0x28282a,
    aerodrome: 0x1e1e1e,
    pedestrian: 0x1e1e1e,
    pier: 0x333333,
    water: 0x31353f,
    buildings: 0x111111,
    other: 0x333333,
    minor: 0x3d3d3d,
    link: 0x3d3d3d,
    major: 0x3d3d3d,
    highway: 0x474747,
    casing: 0x1f1f1f,
    railway: 0x000000,
    boundaries: 0x5b6374,
    city_label: 0x7a7a7a,
    city_halo: 0x212121,
    landcover: &[
        ("grassland", 0x1e291f),
        ("barren", 0x262624),
        ("urban_area", 0x1c1c1c),
        ("farmland", 0x1f2420),
        ("glacier", 0x2b2b2b),
        ("scrub", 0x22241e),
        ("forest", 0x1c2925),
    ],
};

fn flavor(dark: bool) -> &'static Flavor {
    if dark {
        &DARK
    } else {
        &GRAYSCALE
    }
}

/// MapLibre's exponential interpolation of `stops` (`[zoom, value]`) at `z`.
fn interp(z: f64, base: f64, stops: &[(f64, f64)]) -> f64 {
    let Some(first) = stops.first() else {
        return 0.0;
    };
    if z <= first.0 {
        return first.1;
    }
    for w in stops.windows(2) {
        let ((z0, v0), (z1, v1)) = (w[0], w[1]);
        if z <= z1 {
            let t = if (base - 1.0).abs() < 1e-9 {
                (z - z0) / (z1 - z0)
            } else {
                (base.powf(z - z0) - 1.0) / (base.powf(z1 - z0) - 1.0)
            };
            return v0 + (v1 - v0) * t;
        }
    }
    stops.last().map_or(0.0, |s| s.1)
}

// --- Drawing a tile ---

fn sk_color(rgb: u32, alpha: f32) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
        (alpha.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

fn sk_path(parts: &[Vec<(f32, f32)>], side: f32, closed: bool) -> Option<tiny_skia::Path> {
    let mut b = tiny_skia::PathBuilder::new();
    for part in parts {
        let Some(first) = part.first() else {
            continue;
        };
        b.move_to(first.0 * side, first.1 * side);
        for p in &part[1..] {
            b.line_to(p.0 * side, p.1 * side);
        }
        if closed {
            b.close();
        }
    }
    b.finish()
}

fn fill_shape(pix: &mut tiny_skia::Pixmap, f: &Feature, side: f32, rgb: u32, alpha: f32) {
    if f.shape != 3 {
        return;
    }
    if let Some(path) = sk_path(&f.parts, side, true) {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(sk_color(rgb, alpha));
        paint.anti_alias = true;
        pix.fill_path(
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            None,
        );
    }
}

fn stroke_line(
    pix: &mut tiny_skia::Pixmap,
    f: &Feature,
    side: f32,
    rgb: u32,
    alpha: f32,
    width: f32,
    dash: Option<Vec<f32>>,
) {
    if f.shape != 2 || width <= 0.05 {
        return;
    }
    if let Some(path) = sk_path(&f.parts, side, false) {
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(sk_color(rgb, alpha));
        paint.anti_alias = true;
        let s = tiny_skia::Stroke {
            width,
            line_cap: tiny_skia::LineCap::Round,
            line_join: tiny_skia::LineJoin::Round,
            dash: dash.and_then(|d| tiny_skia::StrokeDash::new(d, 0.0)),
            ..tiny_skia::Stroke::default()
        };
        pix.stroke_path(&path, &paint, &s, tiny_skia::Transform::identity(), None);
    }
}

/// A place's name, where it shows on its tile (0 to 1), most important first.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub rank: f64,
    pub min_zoom: f64,
    pub big: bool,
}

/// The tile `layers` at zoom `z`, drawn `side` pixels square in the flavour for `dark`,
/// at `k` device pixels a CSS pixel; and its places' names.
pub fn draw_tile(
    layers: &Layers,
    z: u8,
    side: u32,
    k: f32,
    dark: bool,
) -> Option<(tiny_skia::Pixmap, Vec<Label>)> {
    let fl = flavor(dark);
    let mut pix = tiny_skia::Pixmap::new(side, side)?;
    pix.fill(sk_color(fl.background, 1.0));
    let s = side as f32;
    let zf = z as f64;
    let none: Vec<Feature> = Vec::new();
    let of = |name: &str| layers.get(name).unwrap_or(&none);
    for f in of("earth") {
        fill_shape(&mut pix, f, s, fl.earth, 1.0);
    }
    if !fl.landcover.is_empty() && z <= 7 {
        for f in of("landcover") {
            if let Some((_, c)) = fl.landcover.iter().find(|(k, _)| *k == f.kind) {
                fill_shape(
                    &mut pix,
                    f,
                    s,
                    *c,
                    interp(zf, 1.0, &[(5.0, 1.0), (7.0, 0.0)]) as f32,
                );
            }
        }
    }
    let park_alpha = interp(zf, 1.0, &[(6.0, 0.0), (11.0, 1.0)]) as f32;
    for f in of("landuse") {
        let k_ = f.kind.as_str();
        let (c, a) = match k_ {
            "national_park" | "park" | "cemetery" | "protected_area" | "nature_reserve"
            | "forest" | "golf_course" => (fl.park, park_alpha),
            "wood" => (fl.wood, park_alpha),
            "scrub" | "grassland" | "grass" => (fl.scrub, park_alpha),
            "glacier" => (fl.glacier, park_alpha),
            "sand" => (fl.sand, park_alpha),
            "military" | "naval_base" | "airfield" => (fl.zoo, park_alpha),
            "allotments" | "village_green" | "playground" => (fl.park, 0.7),
            "hospital" => (fl.hospital, 1.0),
            "industrial" => (fl.industrial, 1.0),
            "school" | "university" | "college" => (fl.school, 1.0),
            "beach" => (fl.beach, 1.0),
            "zoo" => (fl.zoo, 1.0),
            "aerodrome" => (fl.aerodrome, 1.0),
            "pedestrian" | "dam" => (fl.pedestrian, 1.0),
            "pier" => (fl.pier, 1.0),
            _ => continue,
        };
        fill_shape(&mut pix, f, s, c, a);
    }
    for f in of("water") {
        fill_shape(&mut pix, f, s, fl.water, 1.0);
        if f.kind == "river" && z >= 9 {
            let w = interp(zf, 1.6, &[(9.0, 0.0), (9.5, 1.0), (18.0, 12.0)]) as f32 * k;
            stroke_line(&mut pix, f, s, fl.water, 1.0, w, None);
        } else if f.kind == "stream" && z >= 14 {
            stroke_line(&mut pix, f, s, fl.water, 1.0, 0.5 * k, None);
        }
    }
    if z >= 14 {
        for f in of("buildings") {
            fill_shape(&mut pix, f, s, fl.buildings, 0.5);
        }
    }
    let roads = of("roads");
    // Casings of the bigger roads under them, before zoom 12.
    if z < 12 {
        for f in roads {
            if f.link {
                continue;
            }
            let base = match f.kind.as_str() {
                "highway" => interp(
                    zf,
                    1.6,
                    &[
                        (3.0, 0.0),
                        (6.0, 1.1),
                        (12.0, 1.6),
                        (15.0, 5.0),
                        (18.0, 15.0),
                    ],
                ),
                "major_road" if z >= 9 => interp(
                    zf,
                    1.6,
                    &[(6.0, 0.0), (12.0, 1.6), (15.0, 3.0), (18.0, 13.0)],
                ),
                _ => continue,
            };
            let casing = interp(zf, 1.6, &[(7.0, 0.0), (7.5, 1.0)]);
            stroke_line(
                &mut pix,
                f,
                s,
                fl.casing,
                1.0,
                ((base + 2.0 * casing) as f32) * k,
                None,
            );
        }
    }
    for f in roads {
        let (c, w, dash, alpha) = match (f.kind.as_str(), f.link) {
            (_, true) => (
                fl.link,
                interp(zf, 1.6, &[(13.0, 0.0), (13.5, 1.0), (18.0, 11.0)]),
                None,
                1.0,
            ),
            ("other" | "path", _) if f.detail != "pier" => (
                fl.other,
                interp(zf, 1.6, &[(14.0, 0.5), (20.0, 12.0)]),
                None,
                1.0,
            ),
            ("minor_road", _) => (
                fl.minor,
                interp(
                    zf,
                    1.6,
                    &[(11.0, 0.0), (12.5, 0.5), (15.0, 2.0), (18.0, 11.0)],
                ),
                None,
                1.0,
            ),
            ("major_road", _) => (
                fl.major,
                interp(
                    zf,
                    1.6,
                    &[(6.0, 0.0), (12.0, 1.6), (15.0, 3.0), (18.0, 13.0)],
                ),
                None,
                1.0,
            ),
            ("highway", _) => (
                fl.highway,
                interp(
                    zf,
                    1.6,
                    &[
                        (3.0, 0.0),
                        (6.0, 1.1),
                        (12.0, 1.6),
                        (15.0, 5.0),
                        (18.0, 15.0),
                    ],
                ),
                None,
                1.0,
            ),
            ("rail", _) => {
                let w = interp(zf, 1.6, &[(3.0, 0.0), (6.0, 0.15), (18.0, 9.0)]);
                (
                    fl.railway,
                    w,
                    Some(vec![
                        (0.3 * w * k as f64) as f32,
                        (0.75 * w * k as f64) as f32,
                    ]),
                    0.5,
                )
            }
            _ => continue,
        };
        // A road in a tunnel shows quieter.
        let a = if f.tunnel { alpha * 0.6 } else { alpha };
        stroke_line(
            &mut pix,
            f,
            s,
            c,
            a,
            w as f32 * k,
            dash.filter(|d| d.iter().all(|x| *x > 0.05)),
        );
    }
    for f in of("boundaries") {
        let country = f.detail_num <= 2.0;
        let dash = (z >= 4).then(|| vec![2.0 * k, 1.0 * k]);
        stroke_line(
            &mut pix,
            f,
            s,
            fl.boundaries,
            1.0,
            if country { 0.7 } else { 0.4 } * k,
            dash,
        );
    }
    let mut labels = Vec::new();
    for f in of("places") {
        if f.name.is_empty() || f.shape != 1 {
            continue;
        }
        let shows = match f.kind.as_str() {
            "locality" => true,
            "country" => z <= 5,
            "region" => (4..=7).contains(&z),
            _ => false,
        };
        if !shows || f.min_zoom > zf + 1.0 {
            continue;
        }
        if let Some(&(x, y)) = f.parts.first().and_then(|p| p.first()) {
            if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y) {
                continue;
            }
            labels.push(Label {
                x,
                y,
                text: f.name.clone(),
                rank: f.rank + if f.kind == "country" { 100.0 } else { 0.0 },
                min_zoom: f.min_zoom,
                big: f.kind != "locality" || f.rank >= 11.0,
            });
        }
    }
    labels.sort_by(|a, b| {
        b.rank
            .partial_cmp(&a.rank)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Some((pix, labels))
}

// --- The tiles, kept ---

/// A tile by its zoom and place.
pub type TileId = (u8, u32, u32);

/// A tile's picture, kept by the tile, the flavour and its size in device pixels.
type PicKey = (TileId, bool, u32);

enum File {
    /// Asked of the core, since then.
    Asked(Instant),
    Here(PathBuf),
    Failed(Instant),
}

struct Pic {
    image: Arc<RenderImage>,
    labels: Arc<Vec<Label>>,
}

#[derive(Default)]
struct Tiles {
    files: HashMap<TileId, File>,
    pics: HashMap<PicKey, Pic>,
    /// When each picture was last drawn, by a count of draws, for which to let go.
    last: HashMap<PicKey, u64>,
    tick: u64,
    drawing: HashSet<PicKey>,
    /// Pictures let go, for the next frame to take out of GPUI's atlas.
    gone: Vec<Arc<RenderImage>>,
    /// Tiles to ask the core for, which the next map drawn sends.
    wanted: Vec<TileId>,
}

impl Tiles {
    /// Marks the picture `key` drawn now.
    fn touch(&mut self, key: PicKey) {
        self.tick += 1;
        let tick = self.tick;
        self.last.insert(key, tick);
    }
}

static TILES: LazyLock<Mutex<Tiles>> = LazyLock::new(|| Mutex::new(Tiles::default()));

/// Where maps' `tile.get` frames go: the app's core. The app sets it when it starts, so
/// a map anywhere, a chat's, an app card's or a shop preview's, gets its tiles.
pub struct TileSink(pub SendTiles);

/// Sends `tile.get` frames to the core.
pub type SendTiles = Rc<dyn Fn(Vec<Value>, &mut App)>;

impl Global for TileSink {}

/// Asks the core for `tiles`, through the app's sink.
pub fn ask(tiles: &[TileId], cx: &mut App) {
    let Some(sink) = cx.try_global::<TileSink>().map(|s| s.0.clone()) else {
        return;
    };
    sink(frames(tiles), cx);
}

/// The `tile.get` frames for `tiles`.
pub fn frames(tiles: &[TileId]) -> Vec<Value> {
    tiles
        .iter()
        .map(|(z, x, y)| json!({"t": "tile.get", "id": format!("app.tile:{z}/{x}/{y}"), "z": z, "x": x, "y": y}))
        .collect()
}

/// Whether `frame` is the core's answer to a tile's `tile.get`.
pub fn is_tile(frame: &Value) -> bool {
    frame.get("t").and_then(Value::as_str) == Some("core.file")
        && frame
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| id.starts_with("app.tile:"))
}

/// The core's answer to a tile's `tile.get`: where it's kept here, or that it couldn't
/// be had, so it's asked for again later.
pub fn came(frame: &Value) {
    let Some(id) = frame
        .get("id")
        .and_then(Value::as_str)
        .and_then(|s| s.strip_prefix("app.tile:"))
    else {
        return;
    };
    let n: Vec<u32> = id.split('/').filter_map(|p| p.parse().ok()).collect();
    if n.len() != 3 {
        return;
    }
    let tile = (n[0] as u8, n[1], n[2]);
    let file = match frame.get("path").and_then(Value::as_str) {
        Some(p) => File::Here(PathBuf::from(p)),
        None => File::Failed(Instant::now()),
    };
    if let Ok(mut t) = TILES.lock() {
        t.files.insert(tile, file);
    }
}

/// Draws the tile `key` from its file on a thread of its own, and keeps its picture.
fn start_drawing(key: PicKey, path: PathBuf, k: f32) {
    std::thread::spawn(move || {
        let drawn = std::fs::read(&path).ok().and_then(|bytes| {
            let layers = decode(&bytes)?;
            let (pix, labels) = draw_tile(&layers, key.0 .0, key.2, k, key.1)?;
            let (w, h) = (pix.width(), pix.height());
            let buffer = image::RgbaImage::from_raw(w, h, super::raster::bgra(&pix))?;
            Some(Pic {
                image: Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])),
                labels: Arc::new(labels),
            })
        });
        if let Ok(mut t) = TILES.lock() {
            t.drawing.remove(&key);
            match drawn {
                Some(p) => {
                    t.pics.insert(key, p);
                    t.touch(key);
                    // The pictures drawn longest ago let go, past the most kept.
                    while t.pics.len() > PICTURES_KEPT {
                        let Some(old) = t
                            .pics
                            .keys()
                            .min_by_key(|k| t.last.get(k).copied().unwrap_or(0))
                            .copied()
                        else {
                            break;
                        };
                        t.last.remove(&old);
                        if let Some(p) = t.pics.remove(&old) {
                            t.gone.push(p.image);
                        }
                    }
                }
                // A file that isn't a tile is asked for again later.
                None => {
                    t.files.insert(key.0, File::Failed(Instant::now()));
                }
            }
        }
    });
}

/// What a map shows of one tile this frame: its picture and where it goes, cut to the
/// part of it that's this tile's when it's a parent's in its place.
struct Shown {
    image: Arc<RenderImage>,
    at: Bounds<Pixels>,
    labels: Option<Arc<Vec<Label>>>,
}

/// The pictures to draw the tiles `want` from: each one's own, or its nearest parent's
/// kept in its place; with what's asked for and started meanwhile. Whether any is still
/// coming, so the map is drawn again.
fn pictures_for(
    want: &[(TileId, Bounds<Pixels>)],
    dark: bool,
    side: u32,
    k: f32,
) -> (Vec<Shown>, Vec<Arc<RenderImage>>, Vec<TileId>, bool) {
    let mut out = Vec::new();
    let mut coming = false;
    let Ok(mut t) = TILES.lock() else {
        return (out, Vec::new(), Vec::new(), false);
    };
    let gone = std::mem::take(&mut t.gone);
    let now = Instant::now();
    for &(tile, at) in want {
        let key = (tile, dark, side);
        if let Some(p) = t.pics.get(&key) {
            out.push(Shown {
                image: p.image.clone(),
                at,
                labels: Some(p.labels.clone()),
            });
            t.touch(key);
            continue;
        }
        let (ask, here) = match t.files.get(&tile) {
            None => (true, None),
            Some(File::Failed(when)) => (now.duration_since(*when) > AGAIN, None),
            Some(File::Asked(when)) => (now.duration_since(*when) > AGAIN * 2, None),
            Some(File::Here(path)) => (false, Some(path.clone())),
        };
        // Drawn again while it comes; one that couldn't be had waits for the next draw.
        if ask || !matches!(t.files.get(&tile), Some(File::Failed(_))) {
            coming = true;
        }
        if ask {
            t.files.insert(tile, File::Asked(now));
            t.wanted.push(tile);
        }
        if let Some(path) = here {
            if !t.drawing.contains(&key) && t.drawing.len() < DRAWING_MOST {
                t.drawing.insert(key);
                start_drawing(key, path, k);
            }
        }
        // Meanwhile its nearest parent kept, in any size, the part of it that's this
        // tile's stretched over its place.
        let (z, x, y) = tile;
        for up in 1..=z.min(6) {
            let (pz, px_, py_) = (z - up, x >> up, y >> up);
            let found = t
                .pics
                .iter()
                .find(|((pt, pd, _), _)| *pt == (pz, px_, py_) && *pd == dark)
                .map(|(_, p)| p.image.clone());
            if let Some(image) = found {
                let n = (1u32 << up) as f32;
                let (ox, oy) = ((x - (px_ << up)) as f32, (y - (py_ << up)) as f32);
                let (w, h) = (at.size.width.f() * n, at.size.height.f() * n);
                out.insert(
                    0,
                    Shown {
                        image,
                        at: Bounds::new(
                            point(
                                px(at.origin.x.f() - ox * w / n),
                                px(at.origin.y.f() - oy * h / n),
                            ),
                            size(px(w), px(h)),
                        ),
                        labels: None,
                    },
                );
                break;
            }
        }
    }
    let wanted = std::mem::take(&mut t.wanted);
    (out, gone, wanted, coming)
}

// --- Painting a map ---

/// What a map paints with: the theme's colours, the agent's, and the view's background,
/// which a marker's label is.
#[derive(Clone, Copy)]
pub struct Look {
    pub dark: bool,
    pub bg: Hsla,
    pub ink: Hsla,
    pub line: Hsla,
    pub tint: Hsla,
    pub scale: f32,
}

/// Where each marker's label and point were drawn last, by its place in the map's list,
/// for a press to find.
pub type Hits = Vec<(Bounds<Pixels>, usize)>;

/// The tiles a map `b` on the screen needs at `cam`: each tile's place, the zoom they're
/// at, going round the world across.
fn tiles_seen(cam: &Cam, b: Bounds<Pixels>) -> (u8, Vec<(TileId, Bounds<Pixels>)>) {
    let tz = (cam.zoom.round() as i64).clamp(0, TILE_ZOOM_MOST as i64) as u8;
    let n = 1i64 << tz;
    let tile_px = world_px(cam.zoom) / n as f64;
    let (x0, y0) = cam.at(b.origin.x.f(), b.origin.y.f(), b);
    let (x1, y1) = cam.at(
        b.origin.x.f() + b.size.width.f(),
        b.origin.y.f() + b.size.height.f(),
        b,
    );
    let (tx0, tx1) = (
        (x0 * n as f64).floor() as i64,
        (x1 * n as f64).floor() as i64,
    );
    let (ty0, ty1) = (
        ((y0 * n as f64).floor() as i64).max(0),
        ((y1 * n as f64).floor() as i64).min(n - 1),
    );
    let mut out = Vec::new();
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1.min(tx0 + 16) {
            let (sx, sy) = cam.screen(tx as f64 / n as f64, ty as f64 / n as f64, b);
            let at = Bounds::new(
                point(px(sx), px(sy)),
                size(px(tile_px as f32), px(tile_px as f32)),
            );
            out.push(((tz, tx.rem_euclid(n) as u32, ty as u32), at));
        }
    }
    (tz, out)
}

/// The corners of `part` that are the map's own, rounded as its box is.
fn corners_of(part: Bounds<Pixels>, b: Bounds<Pixels>, r: f32) -> Corners<Pixels> {
    let near = |a: f32, c: f32| (a - c).abs() < 0.5;
    let (l, t) = (
        near(part.origin.x.f(), b.origin.x.f()),
        near(part.origin.y.f(), b.origin.y.f()),
    );
    let (rt, bt) = (
        near(
            part.origin.x.f() + part.size.width.f(),
            b.origin.x.f() + b.size.width.f(),
        ),
        near(
            part.origin.y.f() + part.size.height.f(),
            b.origin.y.f() + b.size.height.f(),
        ),
    );
    Corners {
        top_left: px(if l && t { r } else { 0.0 }),
        top_right: px(if rt && t { r } else { 0.0 }),
        bottom_right: px(if rt && bt { r } else { 0.0 }),
        bottom_left: px(if l && bt { r } else { 0.0 }),
    }
}

fn hsla_of(rgb: u32) -> Hsla {
    gpui_kit::rgb(rgb).into()
}

/// Paints the map `m` in `b`, with its box's corners `r`: the tiles at `cam`, the places'
/// names, the area, the route and the markers. Gives where the markers are for a press,
/// the tiles to ask the core for, and whether it should be drawn again soon, for tiles
/// still coming.
#[allow(clippy::too_many_arguments)]
pub fn paint(
    m: &MapNode,
    cam: &Cam,
    b: Bounds<Pixels>,
    r: f32,
    look: Look,
    theme: super::draw::Theme,
    window: &mut Window,
    cx: &mut App,
) -> (Hits, Vec<TileId>, bool) {
    let fl = flavor(look.dark);
    let k = window.scale_factor().clamp(1.0, 3.0);
    let (tz, want) = tiles_seen(cam, b);
    // Deeper than the tiles go, they're drawn bigger, up to four times.
    let over = (cam.zoom.round() - tz as f64).clamp(0.0, 2.0);
    let side = ((512.0 * k as f64 * 2f64.powf(over)) as u32).min(2048);
    let (shown, gone, wanted, coming) =
        pictures_for(&want, look.dark, side, k * 2f32.powf(over as f32));
    for image in gone {
        let _ = window.drop_image(image);
    }
    window.paint_quad(fill(b, hsla_of(fl.background)).corner_radii(px(r)));
    let mut names: Vec<(f32, f32, Label)> = Vec::new();
    for s in &shown {
        let part = b.intersect(&s.at);
        if part.size.width.f() <= 0.0 || part.size.height.f() <= 0.0 {
            continue;
        }
        let _ = window.paint_image(
            part,
            s.at,
            corners_of(part, b, r),
            s.image.clone(),
            0,
            false,
        );
        if let Some(ls) = &s.labels {
            for l in ls.iter() {
                let x = s.at.origin.x.f() + l.x * s.at.size.width.f();
                let y = s.at.origin.y.f() + l.y * s.at.size.height.f();
                names.push((x, y, l.clone()));
            }
        }
    }
    // The area, then the route, in the agent's colour.
    let line = |pts: &[(f64, f64)]| -> Vec<Point<Pixels>> {
        pts.iter()
            .map(|(lat, lon)| {
                let (x, y) = world(*lat, *lon);
                let x = nearest_round(x, cam.x);
                let (sx, sy) = cam.screen(x, y, b);
                point(px(sx), px(sy))
            })
            .collect()
    };
    window.with_content_mask(Some(ContentMask { bounds: b }), |window| {
        if m.area.len() >= 3 {
            let pts = line(&m.area);
            let mut f = PathBuilder::fill();
            f.move_to(pts[0]);
            for p in &pts[1..] {
                f.line_to(*p);
            }
            f.close();
            if let Ok(path) = f.build() {
                window.paint_path(path, with_alpha(look.tint, 0.16));
            }
            let mut s = PathBuilder::stroke(px(1.5 * look.scale));
            s.move_to(pts[0]);
            for p in &pts[1..] {
                s.line_to(*p);
            }
            s.close();
            if let Ok(path) = s.build() {
                window.paint_path(path, with_alpha(look.tint, 0.7));
            }
        }
        if m.route.len() >= 2 {
            let pts = line(&m.route);
            let mut s = PathBuilder::stroke(px(2.0 * look.scale));
            s.move_to(pts[0]);
            for p in &pts[1..] {
                s.line_to(*p);
            }
            if let Ok(path) = s.build() {
                window.paint_path(path, with_alpha(look.tint, 0.9));
            }
        }
    });
    // The markers: where each label goes first, so the places' names keep clear of them.
    let mut boxes: Vec<(usize, f32, f32, Bounds<Pixels>, f32)> = Vec::new();
    let s = look.scale;
    for (i, mk) in m.markers.iter().enumerate() {
        let (x, y) = world(mk.lat, mk.lon);
        let (sx, sy) = cam.screen(nearest_round(x, cam.x), y, b);
        let labelled = (m.labels || cam.shown == Some(i)) && !mk.title.is_empty();
        let text_w = if labelled {
            super::paint::words_width(&mk.title, 11.5 * s, 500.0, false, window)
        } else {
            0.0
        };
        let icon_w = if mk.icon.is_some() {
            12.0 * s + 4.0 * s
        } else {
            0.0
        };
        let (w, h) = (text_w + icon_w + 16.0 * s, 22.0 * s);
        let label = Bounds::new(
            point(px(sx - w / 2.0), px(sy - 11.0 * s - h)),
            size(px(w), px(h)),
        );
        boxes.push((i, sx, sy, label, if labelled { 1.0 } else { 0.0 }));
    }
    // The places' names, most important first, each where nothing is yet: not on a
    // marker's label or its spot, and not a marker's own name again.
    let mut taken: Vec<Bounds<Pixels>> = boxes
        .iter()
        .filter(|bx| bx.4 > 0.0)
        .map(|bx| bx.3)
        .collect();
    for bx in &boxes {
        taken.push(Bounds::new(
            point(px(bx.1 - 8.0 * s), px(bx.2 - 8.0 * s)),
            size(px(16.0 * s), px(16.0 * s)),
        ));
    }
    let titles: std::collections::HashSet<String> =
        m.markers.iter().map(|mk| mk.title.to_lowercase()).collect();
    window.with_content_mask(Some(ContentMask { bounds: b }), |window| {
        let mut drawn = 0;
        names.sort_by(|a, b| {
            b.2.rank
                .partial_cmp(&a.2.rank)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (x, y, l) in names {
            if drawn >= 40 || l.min_zoom > cam.zoom + 1.0 || titles.contains(&l.text.to_lowercase())
            {
                continue;
            }
            let size_ = if l.big { 12.0 } else { 11.0 } * s;
            let w = super::paint::words_width(&l.text, size_, 400.0, false, window);
            let at = Bounds::new(
                point(px(x - w / 2.0 - 3.0), px(y - size_ * 0.8)),
                size(px(w + 6.0), px(size_ * 1.6)),
            );
            if !b.contains(&at.origin) || taken.iter().any(|t| t.intersects(&at)) {
                continue;
            }
            taken.push(at);
            drawn += 1;
            let halo = hsla_of(fl.city_halo);
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                super::paint::words(
                    &l.text,
                    x + dx,
                    y + dy,
                    size_,
                    400.0,
                    false,
                    halo,
                    0.5,
                    false,
                    window,
                    cx,
                );
            }
            super::paint::words(
                &l.text,
                x,
                y,
                size_,
                400.0,
                false,
                hsla_of(fl.city_label),
                0.5,
                false,
                window,
                cx,
            );
        }
    });
    let mut hits: Hits = Vec::new();
    window.with_content_mask(Some(ContentMask { bounds: b }), |window| {
        for (i, sx, sy, label, labelled) in boxes {
            let mk = &m.markers[i];
            let tone = mk
                .color
                .as_ref()
                .map(|c| theme.color(c, look.ink))
                .unwrap_or(look.tint);
            // Its point: a small square in its tone, on the spot.
            let dot = Bounds::new(
                point(px(sx - 3.5 * s), px(sy - 3.5 * s)),
                size(px(7.0 * s), px(7.0 * s)),
            );
            window.paint_drop_shadows(
                dot,
                px(2.0 * s).into(),
                &[BoxShadow {
                    color: hsla(0.0, 0.0, 0.0, 0.25),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(2.0),
                    spread_radius: px(0.0),
                    inset: false,
                }],
            );
            window.paint_quad(
                fill(dot, tone)
                    .corner_radii(px(2.0 * s))
                    .border_widths(px(1.0))
                    .border_color(look.bg),
            );
            hits.push((
                Bounds::new(
                    point(px(sx - 8.0 * s), px(sy - 8.0 * s)),
                    size(px(16.0 * s), px(16.0 * s)),
                ),
                i,
            ));
            if labelled == 0.0 {
                continue;
            }
            // Its label: the view's background, a strong line and a soft shadow, with
            // a small tail pointing down at the point.
            let radius = px(7.0 * s);
            window.paint_drop_shadows(
                label,
                radius.into(),
                &[BoxShadow {
                    color: hsla(0.0, 0.0, 0.0, if look.dark { 0.5 } else { 0.14 }),
                    offset: point(px(0.0), px(2.0 * s)),
                    blur_radius: px(6.0 * s),
                    spread_radius: px(0.0),
                    inset: false,
                }],
            );
            let mut tail = PathBuilder::fill();
            let ty = label.origin.y.f() + label.size.height.f();
            tail.move_to(point(px(sx - 5.0 * s), px(ty - 1.0)));
            tail.line_to(point(px(sx + 5.0 * s), px(ty - 1.0)));
            tail.line_to(point(px(sx), px(ty + 5.0 * s)));
            tail.close();
            let mut edge = PathBuilder::stroke(px(1.0));
            edge.move_to(point(px(sx - 5.0 * s), px(ty)));
            edge.line_to(point(px(sx), px(ty + 5.0 * s)));
            edge.line_to(point(px(sx + 5.0 * s), px(ty)));
            if let Ok(p) = edge.build() {
                window.paint_path(p, look.line);
            }
            window.paint_quad(
                fill(label, look.bg)
                    .corner_radii(radius)
                    .border_widths(px(1.0))
                    .border_color(look.line),
            );
            if let Ok(p) = tail.build() {
                window.paint_path(p, look.bg);
            }
            let mut x = label.origin.x.f() + 8.0 * s;
            let mid = label.origin.y.f() + label.size.height.f() / 2.0;
            if let Some(ops) = &mk.icon {
                let ib = Bounds::new(
                    point(px(x), px(mid - 6.0 * s)),
                    size(px(12.0 * s), px(12.0 * s)),
                );
                super::paint::drawing(
                    ops,
                    [0.0, 0.0, 24.0, 24.0],
                    false,
                    None,
                    ib,
                    None,
                    theme,
                    tone,
                    &HashMap::new(),
                    window,
                    cx,
                );
                x += 16.0 * s;
            }
            super::paint::words(
                &mk.title,
                x,
                mid,
                11.5 * s,
                500.0,
                false,
                look.ink,
                0.0,
                false,
                window,
                cx,
            );
            hits.push((label, i));
        }
    });
    (hits, wanted, coming)
}

/// `x` on the world, or the copy of it a turn round the world away, whichever is nearer
/// `to`, so what's near the antimeridian shows on the side the map is looking at.
fn nearest_round(x: f64, to: f64) -> f64 {
    let d = x - to;
    if d > 0.5 {
        x - 1.0
    } else if d < -0.5 {
        x + 1.0
    } else {
        x
    }
}

fn with_alpha(c: Hsla, a: f32) -> Hsla {
    Hsla { a: c.a * a, ..c }
}

/// What a marker pressed at `(x, y)` is, the label drawn over the rest found first.
pub fn hit(hits: &Hits, x: f32, y: f32) -> Option<usize> {
    let at = point(px(x), px(y));
    hits.iter()
        .rev()
        .find(|(b, _)| b.contains(&at))
        .map(|(_, i)| *i)
}

trait F {
    fn f(&self) -> f32;
}

impl F for Pixels {
    fn f(&self) -> f32 {
        f32::from(*self)
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, draw_tile, frames, is_tile, start, world, Cam, MapNode};
    use gpui_kit::{point, px, size, Bounds};
    use serde_json::json;

    /// A vector tile with one layer, `water`, holding one square polygon, and `places`
    /// with one point named Reine, written by hand as protobuf.
    fn tile() -> Vec<u8> {
        fn varint(mut n: u64, out: &mut Vec<u8>) {
            loop {
                let b = (n & 0x7f) as u8;
                n >>= 7;
                if n == 0 {
                    out.push(b);
                    break;
                }
                out.push(b | 0x80);
            }
        }
        fn field(f: u64, bytes: &[u8], out: &mut Vec<u8>) {
            varint((f << 3) | 2, out);
            varint(bytes.len() as u64, out);
            out.extend_from_slice(bytes);
        }
        fn zz(n: i64) -> u64 {
            ((n << 1) ^ (n >> 63)) as u64
        }
        fn packed(xs: &[u64]) -> Vec<u8> {
            let mut o = Vec::new();
            for x in xs {
                varint(*x, &mut o);
            }
            o
        }
        let mut water_feat = Vec::new();
        varint(3 << 3, &mut water_feat);
        varint(3, &mut water_feat);
        let geom = packed(&[
            9,
            zz(0),
            zz(0),
            26,
            zz(4096),
            zz(0),
            zz(0),
            zz(4096),
            zz(-4096),
            zz(0),
            15,
        ]);
        field(4, &geom, &mut water_feat);
        let mut water = Vec::new();
        field(1, b"water", &mut water);
        field(2, &water_feat, &mut water);
        let mut place_feat = Vec::new();
        field(2, &packed(&[0, 0, 1, 1]), &mut place_feat);
        varint(3 << 3, &mut place_feat);
        varint(1, &mut place_feat);
        field(4, &packed(&[9, zz(2048), zz(1024)]), &mut place_feat);
        let mut places = Vec::new();
        field(1, b"places", &mut places);
        field(2, &place_feat, &mut places);
        field(3, b"name", &mut places);
        field(3, b"kind", &mut places);
        let mut v = Vec::new();
        field(1, "Reine".as_bytes(), &mut v);
        field(4, &v, &mut places);
        let mut v = Vec::new();
        field(1, b"locality", &mut v);
        field(4, &v, &mut places);
        let mut out = Vec::new();
        field(3, &water, &mut out);
        field(3, &places, &mut out);
        out
    }

    #[test]
    fn a_vector_tile_decodes_to_its_layers() {
        let layers = decode(&tile()).expect("a tile");
        let water = &layers["water"][0];
        assert_eq!(water.shape, 3);
        assert_eq!(
            water.parts[0],
            vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)]
        );
        let reine = &layers["places"][0];
        assert_eq!(
            (reine.name.as_str(), reine.kind.as_str()),
            ("Reine", "locality")
        );
        assert_eq!(reine.parts[0], vec![(0.5, 0.25)]);
        assert!(decode(&[0xff, 0xff]).is_none());
    }

    #[test]
    fn a_tile_is_drawn_in_its_flavour_with_its_places_names() {
        let layers = decode(&tile()).expect("a tile");
        let (pix, labels) = draw_tile(&layers, 9, 64, 1.0, false).expect("drawn");
        // Water over all of it, grey in the light.
        let p = pix.pixel(32, 32).expect("a pixel");
        assert_eq!((p.red(), p.green(), p.blue()), (0xa3, 0xa3, 0xa3));
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[0].text, "Reine");
        let (dark, _) = draw_tile(&layers, 9, 64, 1.0, true).expect("drawn");
        let p = dark.pixel(32, 32).expect("a pixel");
        assert_eq!((p.red(), p.green(), p.blue()), (0x31, 0x35, 0x3f));
    }

    #[test]
    fn a_map_fits_what_is_on_it_with_room_for_labels() {
        let m = MapNode {
            center: Some((68.08, 13.83)),
            zoom: 7.4,
            fit: Some([67.9327, 13.0888, 68.2343, 14.5686]),
            markers: Vec::new(),
            route: Vec::new(),
            area: Vec::new(),
            labels: true,
            on: None,
        };
        let wide = start(&m, 600.0, 288.0);
        let narrow = start(&m, 360.0, 288.0);
        assert!(wide.zoom > narrow.zoom, "{} {}", wide.zoom, narrow.zoom);
        assert!((7.0..9.0).contains(&wide.zoom), "{}", wide.zoom);
        let b = Bounds::new(point(px(0.0), px(0.0)), size(px(600.0), px(288.0)));
        // Both ends are inside the map, clear of its edges.
        for (lat, lon) in [(67.9327, 13.0888), (68.2343, 14.5686)] {
            let (x, y) = world(lat, lon);
            let (sx, sy) = wide.screen(x, y, b);
            assert!(
                (59.0..=541.0).contains(&sx) && (47.0..=265.0).contains(&sy),
                "{sx} {sy}"
            );
        }
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let b = Bounds::new(point(px(10.0), px(20.0)), size(px(400.0), px(300.0)));
        let c = Cam {
            x: 0.53,
            y: 0.27,
            zoom: 8.0,
            ..Cam::default()
        };
        let before = c.at(100.0, 80.0, b);
        let z = c.zoomed(1.5, 100.0, 80.0, b);
        let after = z.at(100.0, 80.0, b);
        assert!((before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-9);
        assert_eq!(z.zoom, 9.5);
        assert!(z.moved);
    }

    #[test]
    fn tiles_are_asked_of_the_core_each_by_its_id() {
        let f = frames(&[(9, 272, 120), (1, 2, 3)]);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0]["id"], "app.tile:9/272/120");
        assert!(is_tile(
            &json!({"t": "core.file", "id": "app.tile:9/272/120", "path": "x"})
        ));
        assert!(!is_tile(
            &json!({"t": "core.file", "id": "app.emoji.file:e"})
        ));
    }
}
