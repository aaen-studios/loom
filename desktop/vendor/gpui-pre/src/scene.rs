// todo("windows"): remove
#![cfg_attr(windows, allow(dead_code))]

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    AtlasTextureId, AtlasTile, Background, Bounds, ContentMask, Corners, Edges, Hsla, Pixels,
    Point, Radians, ScaledPixels, Size, bounds_tree::BoundsTree, point,
};
use std::{
    fmt::Debug,
    iter::Peekable,
    ops::{Add, Range, Sub},
    slice,
};

#[allow(non_camel_case_types, unused)]
#[expect(missing_docs)]
pub type PathVertex_ScaledPixels = PathVertex<ScaledPixels>;

#[expect(missing_docs)]
pub type DrawOrder = u32;

/// A boolean stored as a `u32` so that GPU-facing structs contain no
/// compiler-inserted padding bytes, which would be undefined behavior to
/// reinterpret as `&[u8]` when writing instance buffers. Guaranteed to be
/// `0` or `1` by construction; shaders read it as a `u32`/`uint`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct PaddedBool32(u32);

impl From<bool> for PaddedBool32 {
    fn from(value: bool) -> Self {
        PaddedBool32(value as u32)
    }
}

#[derive(Default)]
#[expect(missing_docs)]
pub struct Scene {
    pub(crate) paint_operations: Vec<PaintOperation>,
    primitive_bounds: BoundsTree<ScaledPixels>,
    layer_stack: Vec<DrawOrder>,
    pub shadows: Vec<Shadow>,
    pub quads: Vec<Quad>,
    pub paths: Vec<Path<ScaledPixels>>,
    pub underlines: Vec<Underline>,
    pub monochrome_sprites: Vec<MonochromeSprite>,
    pub subpixel_sprites: Vec<SubpixelSprite>,
    pub polychrome_sprites: Vec<PolychromeSprite>,
    pub surfaces: Vec<PaintSurface>,
}

#[expect(missing_docs)]
impl Scene {
    pub fn clear(&mut self) {
        self.paint_operations.clear();
        self.primitive_bounds.clear();
        self.layer_stack.clear();
        self.paths.clear();
        self.shadows.clear();
        self.quads.clear();
        self.underlines.clear();
        self.monochrome_sprites.clear();
        self.subpixel_sprites.clear();
        self.polychrome_sprites.clear();
        self.surfaces.clear();
    }

    pub fn len(&self) -> usize {
        self.paint_operations.len()
    }

    pub fn push_layer(&mut self, bounds: Bounds<ScaledPixels>) {
        let order = self.primitive_bounds.insert(bounds);
        self.layer_stack.push(order);
        self.paint_operations
            .push(PaintOperation::StartLayer(bounds));
    }

    pub fn pop_layer(&mut self) {
        self.layer_stack.pop();
        self.paint_operations.push(PaintOperation::EndLayer);
    }

    pub fn insert_primitive(&mut self, primitive: impl Into<Primitive>) {
        let mut primitive = primitive.into();
        // loom: a transformed image covers the box around its moved corners rather than its
        // bounds, so that box is what's culled and what later primitives are ordered against.
        let bounds = match &primitive {
            Primitive::PolychromeSprite(sprite)
                if sprite.transformation != TransformationMatrix::unit() =>
            {
                sprite.transformation.transform_bounds(sprite.bounds)
            }
            primitive => *primitive.bounds(),
        };
        let clipped_bounds = bounds.intersect(&primitive.content_mask().bounds);

        if clipped_bounds.is_empty() {
            return;
        }

        // loom: a projected primitive covers the box around its corners as they show, inside
        // the clip it was projected in, so that's what's culled and ordered against.
        let clipped_bounds = match primitive.projection() {
            Some(projection) if projection.is_projected() => {
                projection.screen_bounds(clipped_bounds)
            }
            _ => clipped_bounds,
        };

        if clipped_bounds.is_empty() {
            return;
        }

        let order = self
            .layer_stack
            .last()
            .copied()
            .unwrap_or_else(|| self.primitive_bounds.insert(clipped_bounds));
        match &mut primitive {
            Primitive::Shadow(shadow) => {
                shadow.order = order;
                self.shadows.push(*shadow);
            }
            Primitive::Quad(quad) => {
                quad.order = order;
                self.quads.push(*quad);
            }
            Primitive::Path(path) => {
                path.order = order;
                path.id = PathId(self.paths.len());
                self.paths.push(path.clone());
            }
            Primitive::Underline(underline) => {
                underline.order = order;
                self.underlines.push(*underline);
            }
            Primitive::MonochromeSprite(sprite) => {
                sprite.order = order;
                self.monochrome_sprites.push(*sprite);
            }
            Primitive::SubpixelSprite(sprite) => {
                sprite.order = order;
                self.subpixel_sprites.push(*sprite);
            }
            Primitive::PolychromeSprite(sprite) => {
                sprite.order = order;
                self.polychrome_sprites.push(*sprite);
            }
            Primitive::Surface(surface) => {
                surface.order = order;
                self.surfaces.push(surface.clone());
            }
        }
        self.paint_operations
            .push(PaintOperation::Primitive(primitive));
    }

    pub fn replay(&mut self, range: Range<usize>, prev_scene: &Scene) {
        for operation in &prev_scene.paint_operations[range] {
            match operation {
                PaintOperation::Primitive(primitive) => self.insert_primitive(primitive.clone()),
                PaintOperation::StartLayer(bounds) => self.push_layer(*bounds),
                PaintOperation::EndLayer => self.pop_layer(),
            }
        }
    }

    pub fn finish(&mut self) {
        self.shadows.sort_by_key(|shadow| shadow.order);
        self.quads.sort_by_key(|quad| quad.order);
        self.paths.sort_by_key(|path| path.order);
        self.underlines.sort_by_key(|underline| underline.order);
        self.monochrome_sprites
            .sort_by_key(|sprite| (sprite.order, sprite.tile.texture_id.index));
        self.subpixel_sprites
            .sort_by_key(|sprite| (sprite.order, sprite.tile.texture_id.index));
        self.polychrome_sprites
            .sort_by_key(|sprite| (sprite.order, sprite.tile.texture_id.index));
        self.surfaces.sort_by_key(|surface| surface.order);
    }

    #[cfg_attr(
        all(
            any(target_os = "linux", target_os = "freebsd"),
            not(any(feature = "x11", feature = "wayland"))
        ),
        allow(dead_code)
    )]
    pub fn batches(&self) -> impl Iterator<Item = PrimitiveBatch> + '_ {
        BatchIterator {
            shadows_start: 0,
            shadows_iter: self.shadows.iter().peekable(),
            quads_start: 0,
            quads_iter: self.quads.iter().peekable(),
            paths_start: 0,
            paths_iter: self.paths.iter().peekable(),
            underlines_start: 0,
            underlines_iter: self.underlines.iter().peekable(),
            monochrome_sprites_start: 0,
            monochrome_sprites_iter: self.monochrome_sprites.iter().peekable(),
            subpixel_sprites_start: 0,
            subpixel_sprites_iter: self.subpixel_sprites.iter().peekable(),
            polychrome_sprites_start: 0,
            polychrome_sprites_iter: self.polychrome_sprites.iter().peekable(),
            surfaces_start: 0,
            surfaces_iter: self.surfaces.iter().peekable(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Default)]
#[cfg_attr(
    all(
        any(target_os = "linux", target_os = "freebsd"),
        not(any(feature = "x11", feature = "wayland"))
    ),
    allow(dead_code)
)]
pub(crate) enum PrimitiveKind {
    Shadow,
    #[default]
    Quad,
    Path,
    Underline,
    MonochromeSprite,
    SubpixelSprite,
    PolychromeSprite,
    Surface,
}

pub(crate) enum PaintOperation {
    Primitive(Primitive),
    StartLayer(Bounds<ScaledPixels>),
    EndLayer,
}

#[derive(Clone)]
#[expect(missing_docs)]
pub enum Primitive {
    Shadow(Shadow),
    Quad(Quad),
    Path(Path<ScaledPixels>),
    Underline(Underline),
    MonochromeSprite(MonochromeSprite),
    SubpixelSprite(SubpixelSprite),
    PolychromeSprite(PolychromeSprite),
    Surface(PaintSurface),
}

#[expect(missing_docs)]
impl Primitive {
    pub fn bounds(&self) -> &Bounds<ScaledPixels> {
        match self {
            Primitive::Shadow(shadow) => &shadow.bounds,
            Primitive::Quad(quad) => &quad.bounds,
            Primitive::Path(path) => &path.bounds,
            Primitive::Underline(underline) => &underline.bounds,
            Primitive::MonochromeSprite(sprite) => &sprite.bounds,
            Primitive::SubpixelSprite(sprite) => &sprite.bounds,
            Primitive::PolychromeSprite(sprite) => &sprite.bounds,
            Primitive::Surface(surface) => &surface.bounds,
        }
    }

    pub fn content_mask(&self) -> &ContentMask<ScaledPixels> {
        match self {
            Primitive::Shadow(shadow) => &shadow.content_mask,
            Primitive::Quad(quad) => &quad.content_mask,
            Primitive::Path(path) => &path.content_mask,
            Primitive::Underline(underline) => &underline.content_mask,
            Primitive::MonochromeSprite(sprite) => &sprite.content_mask,
            Primitive::SubpixelSprite(sprite) => &sprite.content_mask,
            Primitive::PolychromeSprite(sprite) => &sprite.content_mask,
            Primitive::Surface(surface) => &surface.content_mask,
        }
    }

    /// loom: how it's projected onto the window, for the primitives that can be. A path is
    /// moved on the CPU before it's inserted.
    pub fn projection(&self) -> Option<&Projection> {
        match self {
            Primitive::Shadow(shadow) => Some(&shadow.projection),
            Primitive::Quad(quad) => Some(&quad.projection),
            Primitive::Underline(underline) => Some(&underline.projection),
            Primitive::MonochromeSprite(sprite) => Some(&sprite.projection),
            Primitive::SubpixelSprite(sprite) => Some(&sprite.projection),
            Primitive::PolychromeSprite(sprite) => Some(&sprite.projection),
            Primitive::Surface(surface) => Some(&surface.projection),
            Primitive::Path(_) => None,
        }
    }
}

#[cfg_attr(
    all(
        any(target_os = "linux", target_os = "freebsd"),
        not(any(feature = "x11", feature = "wayland"))
    ),
    allow(dead_code)
)]
struct BatchIterator<'a> {
    shadows_start: usize,
    shadows_iter: Peekable<slice::Iter<'a, Shadow>>,
    quads_start: usize,
    quads_iter: Peekable<slice::Iter<'a, Quad>>,
    paths_start: usize,
    paths_iter: Peekable<slice::Iter<'a, Path<ScaledPixels>>>,
    underlines_start: usize,
    underlines_iter: Peekable<slice::Iter<'a, Underline>>,
    monochrome_sprites_start: usize,
    monochrome_sprites_iter: Peekable<slice::Iter<'a, MonochromeSprite>>,
    subpixel_sprites_start: usize,
    subpixel_sprites_iter: Peekable<slice::Iter<'a, SubpixelSprite>>,
    polychrome_sprites_start: usize,
    polychrome_sprites_iter: Peekable<slice::Iter<'a, PolychromeSprite>>,
    surfaces_start: usize,
    surfaces_iter: Peekable<slice::Iter<'a, PaintSurface>>,
}

impl<'a> Iterator for BatchIterator<'a> {
    type Item = PrimitiveBatch;

    fn next(&mut self) -> Option<Self::Item> {
        let mut orders_and_kinds = [
            (
                self.shadows_iter.peek().map(|s| s.order),
                PrimitiveKind::Shadow,
            ),
            (self.quads_iter.peek().map(|q| q.order), PrimitiveKind::Quad),
            (self.paths_iter.peek().map(|q| q.order), PrimitiveKind::Path),
            (
                self.underlines_iter.peek().map(|u| u.order),
                PrimitiveKind::Underline,
            ),
            (
                self.monochrome_sprites_iter.peek().map(|s| s.order),
                PrimitiveKind::MonochromeSprite,
            ),
            (
                self.subpixel_sprites_iter.peek().map(|s| s.order),
                PrimitiveKind::SubpixelSprite,
            ),
            (
                self.polychrome_sprites_iter.peek().map(|s| s.order),
                PrimitiveKind::PolychromeSprite,
            ),
            (
                self.surfaces_iter.peek().map(|s| s.order),
                PrimitiveKind::Surface,
            ),
        ];
        orders_and_kinds.sort_by_key(|(order, kind)| (order.unwrap_or(u32::MAX), *kind));

        let first = orders_and_kinds[0];
        let second = orders_and_kinds[1];
        let (batch_kind, max_order_and_kind) = if first.0.is_some() {
            (first.1, (second.0.unwrap_or(u32::MAX), second.1))
        } else {
            return None;
        };

        match batch_kind {
            PrimitiveKind::Shadow => {
                let shadows_start = self.shadows_start;
                let mut shadows_end = shadows_start + 1;
                self.shadows_iter.next();
                while self
                    .shadows_iter
                    .next_if(|shadow| (shadow.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    shadows_end += 1;
                }
                self.shadows_start = shadows_end;
                Some(PrimitiveBatch::Shadows(shadows_start..shadows_end))
            }
            PrimitiveKind::Quad => {
                let quads_start = self.quads_start;
                let mut quads_end = quads_start + 1;
                self.quads_iter.next();
                while self
                    .quads_iter
                    .next_if(|quad| (quad.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    quads_end += 1;
                }
                self.quads_start = quads_end;
                Some(PrimitiveBatch::Quads(quads_start..quads_end))
            }
            PrimitiveKind::Path => {
                let paths_start = self.paths_start;
                let mut paths_end = paths_start + 1;
                self.paths_iter.next();
                while self
                    .paths_iter
                    .next_if(|path| (path.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    paths_end += 1;
                }
                self.paths_start = paths_end;
                Some(PrimitiveBatch::Paths(paths_start..paths_end))
            }
            PrimitiveKind::Underline => {
                let underlines_start = self.underlines_start;
                let mut underlines_end = underlines_start + 1;
                self.underlines_iter.next();
                while self
                    .underlines_iter
                    .next_if(|underline| (underline.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    underlines_end += 1;
                }
                self.underlines_start = underlines_end;
                Some(PrimitiveBatch::Underlines(underlines_start..underlines_end))
            }
            PrimitiveKind::MonochromeSprite => {
                let texture_id = self.monochrome_sprites_iter.peek().unwrap().tile.texture_id;
                let sprites_start = self.monochrome_sprites_start;
                let mut sprites_end = sprites_start + 1;
                self.monochrome_sprites_iter.next();
                while self
                    .monochrome_sprites_iter
                    .next_if(|sprite| {
                        (sprite.order, batch_kind) < max_order_and_kind
                            && sprite.tile.texture_id == texture_id
                    })
                    .is_some()
                {
                    sprites_end += 1;
                }
                self.monochrome_sprites_start = sprites_end;
                Some(PrimitiveBatch::MonochromeSprites {
                    texture_id,
                    range: sprites_start..sprites_end,
                })
            }
            PrimitiveKind::SubpixelSprite => {
                let texture_id = self.subpixel_sprites_iter.peek().unwrap().tile.texture_id;
                let sprites_start = self.subpixel_sprites_start;
                let mut sprites_end = sprites_start + 1;
                self.subpixel_sprites_iter.next();
                while self
                    .subpixel_sprites_iter
                    .next_if(|sprite| {
                        (sprite.order, batch_kind) < max_order_and_kind
                            && sprite.tile.texture_id == texture_id
                    })
                    .is_some()
                {
                    sprites_end += 1;
                }
                self.subpixel_sprites_start = sprites_end;
                Some(PrimitiveBatch::SubpixelSprites {
                    texture_id,
                    range: sprites_start..sprites_end,
                })
            }
            PrimitiveKind::PolychromeSprite => {
                let texture_id = self.polychrome_sprites_iter.peek().unwrap().tile.texture_id;
                let sprites_start = self.polychrome_sprites_start;
                let mut sprites_end = sprites_start + 1;
                self.polychrome_sprites_iter.next();
                while self
                    .polychrome_sprites_iter
                    .next_if(|sprite| {
                        (sprite.order, batch_kind) < max_order_and_kind
                            && sprite.tile.texture_id == texture_id
                    })
                    .is_some()
                {
                    sprites_end += 1;
                }
                self.polychrome_sprites_start = sprites_end;
                Some(PrimitiveBatch::PolychromeSprites {
                    texture_id,
                    range: sprites_start..sprites_end,
                })
            }
            PrimitiveKind::Surface => {
                let surfaces_start = self.surfaces_start;
                let mut surfaces_end = surfaces_start + 1;
                self.surfaces_iter.next();
                while self
                    .surfaces_iter
                    .next_if(|surface| (surface.order, batch_kind) < max_order_and_kind)
                    .is_some()
                {
                    surfaces_end += 1;
                }
                self.surfaces_start = surfaces_end;
                Some(PrimitiveBatch::Surfaces(surfaces_start..surfaces_end))
            }
        }
    }
}

#[derive(Debug)]
#[cfg_attr(
    all(
        any(target_os = "linux", target_os = "freebsd"),
        not(any(feature = "x11", feature = "wayland"))
    ),
    allow(dead_code)
)]
#[allow(missing_docs)]
pub enum PrimitiveBatch {
    Shadows(Range<usize>),
    Quads(Range<usize>),
    Paths(Range<usize>),
    Underlines(Range<usize>),
    MonochromeSprites {
        texture_id: AtlasTextureId,
        range: Range<usize>,
    },
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    SubpixelSprites {
        texture_id: AtlasTextureId,
        range: Range<usize>,
    },
    PolychromeSprites {
        texture_id: AtlasTextureId,
        range: Range<usize>,
    },
    Surfaces(Range<usize>),
}

impl PrimitiveBatch {
    #[expect(missing_docs)]
    pub fn label(&self) -> String {
        match self {
            Self::Shadows(range) => format!("shadows ({})", range.len()),
            Self::Quads(range) => format!("quads ({})", range.len()),
            Self::Paths(range) => format!("paths ({})", range.len()),
            Self::Underlines(range) => format!("underlines ({})", range.len()),
            Self::MonochromeSprites { texture_id, range } => {
                format!(
                    "monochrome sprites ({}) on atlas {}",
                    range.len(),
                    texture_id.index
                )
            }
            Self::SubpixelSprites { texture_id, range } => {
                format!(
                    "subpixel sprites ({}) on atlas {}",
                    range.len(),
                    texture_id.index
                )
            }
            Self::PolychromeSprites { texture_id, range } => {
                format!(
                    "polychrome sprites ({}) on atlas {}",
                    range.len(),
                    texture_id.index
                )
            }
            Self::Surfaces(range) => format!("surfaces ({})", range.len()),
        }
    }
}

#[derive(Default, Debug, Copy, Clone)]
#[repr(C)]
#[expect(missing_docs)]
pub struct Quad {
    pub order: DrawOrder,
    pub border_style: BorderStyle,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub background: Background,
    pub border_color: Hsla,
    pub corner_radii: Corners<ScaledPixels>,
    pub border_widths: Edges<ScaledPixels>,
    /// loom: how it's projected onto the window. Kept last, as on every primitive, so the
    /// shaders' structs only gain a field at the end.
    pub projection: Projection,
}

impl From<Quad> for Primitive {
    fn from(quad: Quad) -> Self {
        Primitive::Quad(quad)
    }
}

#[derive(Debug, Copy, Clone)]
#[repr(C)]
#[expect(missing_docs)]
pub struct Underline {
    pub order: DrawOrder,
    pub pad: u32, // align to 8 bytes
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub color: Hsla,
    pub thickness: ScaledPixels,
    pub wavy: PaddedBool32,
    /// loom: how it's projected onto the window.
    pub projection: Projection,
}

impl From<Underline> for Primitive {
    fn from(underline: Underline) -> Self {
        Primitive::Underline(underline)
    }
}

#[derive(Debug, Copy, Clone)]
#[repr(C)]
#[expect(missing_docs)]
pub struct Shadow {
    pub order: DrawOrder,
    pub blur_radius: ScaledPixels,
    pub bounds: Bounds<ScaledPixels>,
    pub corner_radii: Corners<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub color: Hsla,
    pub element_bounds: Bounds<ScaledPixels>,
    pub element_corner_radii: Corners<ScaledPixels>,
    /// 0 = drop shadow (rendered outside the element), 1 = inset shadow (rendered inside).
    pub inset: u32,
    pub pad: u32, // align to 8 bytes
    /// loom: how it's projected onto the window.
    pub projection: Projection,
}

impl From<Shadow> for Primitive {
    fn from(shadow: Shadow) -> Self {
        Primitive::Shadow(shadow)
    }
}

/// The style of a border.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[repr(C)]
pub enum BorderStyle {
    /// A solid border.
    #[default]
    Solid = 0,
    /// A dashed border.
    Dashed = 1,
}

/// A data type representing a 2 dimensional transformation that can be applied to an element.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct TransformationMatrix {
    /// 2x2 matrix containing rotation and scale,
    /// stored row-major
    pub rotation_scale: [[f32; 2]; 2],
    /// translation vector
    pub translation: [f32; 2],
}

impl Eq for TransformationMatrix {}

impl TransformationMatrix {
    /// The unit matrix, has no effect.
    pub fn unit() -> Self {
        Self {
            rotation_scale: [[1.0, 0.0], [0.0, 1.0]],
            translation: [0.0, 0.0],
        }
    }

    /// Move the origin by a given point
    pub fn translate(self, point: Point<ScaledPixels>) -> Self {
        self.compose(Self {
            rotation_scale: [[1.0, 0.0], [0.0, 1.0]],
            translation: [point.x.0, point.y.0],
        })
    }

    /// Clockwise rotation in radians around the origin
    pub fn rotate(self, angle: Radians) -> Self {
        self.compose(Self {
            rotation_scale: [
                [angle.0.cos(), -angle.0.sin()],
                [angle.0.sin(), angle.0.cos()],
            ],
            translation: [0.0, 0.0],
        })
    }

    /// Scale around the origin
    pub fn scale(self, size: Size<f32>) -> Self {
        self.compose(Self {
            rotation_scale: [[size.width, 0.0], [0.0, size.height]],
            translation: [0.0, 0.0],
        })
    }

    /// Perform matrix multiplication with another transformation
    /// to produce a new transformation that is the result of
    /// applying both transformations: first, `other`, then `self`.
    #[inline]
    pub fn compose(self, other: TransformationMatrix) -> TransformationMatrix {
        if other == Self::unit() {
            return self;
        }
        // Perform matrix multiplication
        TransformationMatrix {
            rotation_scale: [
                [
                    self.rotation_scale[0][0] * other.rotation_scale[0][0]
                        + self.rotation_scale[0][1] * other.rotation_scale[1][0],
                    self.rotation_scale[0][0] * other.rotation_scale[0][1]
                        + self.rotation_scale[0][1] * other.rotation_scale[1][1],
                ],
                [
                    self.rotation_scale[1][0] * other.rotation_scale[0][0]
                        + self.rotation_scale[1][1] * other.rotation_scale[1][0],
                    self.rotation_scale[1][0] * other.rotation_scale[0][1]
                        + self.rotation_scale[1][1] * other.rotation_scale[1][1],
                ],
            ],
            translation: [
                self.translation[0]
                    + self.rotation_scale[0][0] * other.translation[0]
                    + self.rotation_scale[0][1] * other.translation[1],
                self.translation[1]
                    + self.rotation_scale[1][0] * other.translation[0]
                    + self.rotation_scale[1][1] * other.translation[1],
            ],
        }
    }

    /// loom: a rotation by `angle` (clockwise, as [`Self::rotate`]) about `center`, a point in
    /// logical pixels, for a window whose scale factor is `scale_factor`. The matrix works in
    /// scaled pixels, as the scene does.
    pub fn rotation_about(center: Point<Pixels>, angle: Radians, scale_factor: f32) -> Self {
        Self::unit()
            .translate(center.scale(scale_factor))
            .rotate(angle)
            .translate(center.scale(-scale_factor))
    }

    /// loom: the smallest rectangle holding `bounds` once transformed.
    pub fn transform_bounds(&self, bounds: Bounds<ScaledPixels>) -> Bounds<ScaledPixels> {
        let [[a, b], [c, d]] = self.rotation_scale;
        let (x0, y0) = (bounds.origin.x.0, bounds.origin.y.0);
        let (x1, y1) = (x0 + bounds.size.width.0, y0 + bounds.size.height.0);
        let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| {
            (
                a * x + b * y + self.translation[0],
                c * x + d * y + self.translation[1],
            )
        });
        let (mut min_x, mut min_y) = corners[0];
        let (mut max_x, mut max_y) = corners[0];
        for (x, y) in corners {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        Bounds {
            origin: Point::new(ScaledPixels(min_x), ScaledPixels(min_y)),
            size: Size {
                width: ScaledPixels(max_x - min_x),
                height: ScaledPixels(max_y - min_y),
            },
        }
    }

    /// Apply transformation to a point, mainly useful for debugging
    pub fn apply(&self, point: Point<Pixels>) -> Point<Pixels> {
        let input = [point.x.0, point.y.0];
        let mut output = self.translation;
        for (i, output_cell) in output.iter_mut().enumerate() {
            for (k, input_cell) in input.iter().enumerate() {
                *output_cell += self.rotation_scale[i][k] * *input_cell;
            }
        }
        Point::new(output[0].into(), output[1].into())
    }
}

impl Default for TransformationMatrix {
    fn default() -> Self {
        Self::unit()
    }
}

/// loom: a projective transform of the plane, a 3 × 3 matrix stored row by row. It takes
/// the point (x, y) to `((m0 x + m1 y + m2) / w, (m3 x + m4 y + m5) / w)`, where
/// `w = m6 x + m7 y + m8`, so besides turning, scaling, skewing and moving what's drawn it
/// can show it in perspective, turned about an axis in the screen's plane.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct ProjectiveTransform {
    /// The matrix, row by row.
    pub m: [f32; 9],
}

/// loom: below this a point's `w` is taken to be at or behind the eye, where it has no place
/// on the screen.
const MIN_W: f32 = 1e-6;

impl ProjectiveTransform {
    /// The transform that leaves every point where it is.
    pub fn identity() -> Self {
        Self {
            m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }

    /// A move by `x` and `y`.
    pub fn translation(x: f32, y: f32) -> Self {
        Self {
            m: [1.0, 0.0, x, 0.0, 1.0, y, 0.0, 0.0, 1.0],
        }
    }

    /// A scale by `x` and `y` about the origin.
    pub fn scale(x: f32, y: f32) -> Self {
        Self {
            m: [x, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, 1.0],
        }
    }

    /// A turn by `angle` about the origin, clockwise on the screen, as CSS's `rotate`.
    pub fn rotation(angle: Radians) -> Self {
        let (sin, cos) = angle.0.sin_cos();
        Self {
            m: [cos, -sin, 0.0, sin, cos, 0.0, 0.0, 0.0, 1.0],
        }
    }

    /// The plane's part of a 3D transform, a 4 × 4 matrix row by row acting on column
    /// vectors, as CSS's `matrix3d` (transposed): what it does to points with `z = 0`, seen
    /// along the z axis. Its perspective, if any, is in its last row.
    pub fn from_3d(m: [[f32; 4]; 4]) -> Self {
        Self {
            m: [
                m[0][0], m[0][1], m[0][3], m[1][0], m[1][1], m[1][3], m[3][0], m[3][1], m[3][3],
            ],
        }
    }

    /// The same transform for a window drawn at `scale_factor` device pixels to the point.
    pub fn scaled(&self, scale_factor: f32) -> Self {
        let m = self.m;
        Self {
            m: [
                m[0],
                m[1],
                m[2] * scale_factor,
                m[3],
                m[4],
                m[5] * scale_factor,
                m[6] / scale_factor,
                m[7] / scale_factor,
                m[8],
            ],
        }
    }

    /// Whether it leaves every point where it is.
    pub fn is_identity(&self) -> bool {
        *self == Self::identity()
    }

    /// Whether it only moves points, keeping their size and the way they face.
    pub fn is_translation(&self) -> bool {
        let m = self.m;
        m[0] == 1.0
            && m[1] == 0.0
            && m[3] == 0.0
            && m[4] == 1.0
            && m[6] == 0.0
            && m[7] == 0.0
            && m[8] == 1.0
    }

    /// The transform that applies `other` and then this one.
    pub fn compose(&self, other: &Self) -> Self {
        let (a, b) = (&self.m, &other.m);
        let mut m = [0.0; 9];
        for row in 0..3 {
            for col in 0..3 {
                m[row * 3 + col] =
                    a[row * 3] * b[col] + a[row * 3 + 1] * b[3 + col] + a[row * 3 + 2] * b[6 + col];
            }
        }
        Self { m }
    }

    /// The transform that undoes this one, or none when it flattens the plane to a line.
    pub fn inverse(&self) -> Option<Self> {
        let m = self.m;
        let c0 = m[4] * m[8] - m[5] * m[7];
        let c1 = m[5] * m[6] - m[3] * m[8];
        let c2 = m[3] * m[7] - m[4] * m[6];
        let det = m[0] * c0 + m[1] * c1 + m[2] * c2;
        if !det.is_finite() || det.abs() <= f32::EPSILON * f32::EPSILON {
            return None;
        }
        let k = 1.0 / det;
        Some(Self {
            m: [
                c0 * k,
                (m[2] * m[7] - m[1] * m[8]) * k,
                (m[1] * m[5] - m[2] * m[4]) * k,
                c1 * k,
                (m[0] * m[8] - m[2] * m[6]) * k,
                (m[2] * m[3] - m[0] * m[5]) * k,
                c2 * k,
                (m[1] * m[6] - m[0] * m[7]) * k,
                (m[0] * m[4] - m[1] * m[3]) * k,
            ],
        })
    }

    /// Where it takes the point (`x`, `y`), or none for a point it puts at or behind the eye.
    pub fn apply_xy(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let m = self.m;
        let w = m[6] * x + m[7] * y + m[8];
        if w <= MIN_W {
            return None;
        }
        Some((
            (m[0] * x + m[1] * y + m[2]) / w,
            (m[3] * x + m[4] * y + m[5]) / w,
        ))
    }

    /// Where it takes `point`, or none for a point it puts at or behind the eye.
    pub fn apply(&self, point: Point<Pixels>) -> Option<Point<Pixels>> {
        let (x, y) = self.apply_xy(point.x.0, point.y.0)?;
        Some(Point::new(Pixels(x), Pixels(y)))
    }

    /// The smallest rectangle holding the rectangle from (`x0`, `y0`) to (`x1`, `y1`) once
    /// transformed, as its two corners, or none when part of it goes at or behind the eye.
    fn transform_corners(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> Option<[f32; 4]> {
        let mut out = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            let (x, y) = self.apply_xy(x, y)?;
            out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
        }
        Some(out)
    }

    /// The smallest rectangle holding `bounds` once transformed, or none when part of it goes
    /// at or behind the eye.
    pub fn transform_bounds(&self, bounds: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
        let (o, s) = (bounds.origin, bounds.size);
        let [x0, y0, x1, y1] =
            self.transform_corners(o.x.0, o.y.0, o.x.0 + s.width.0, o.y.0 + s.height.0)?;
        Some(Bounds::from_corners(
            Point::new(Pixels(x0), Pixels(y0)),
            Point::new(Pixels(x1), Pixels(y1)),
        ))
    }

    /// [`Self::transform_bounds`] in scaled pixels.
    pub fn transform_scaled_bounds(
        &self,
        bounds: Bounds<ScaledPixels>,
    ) -> Option<Bounds<ScaledPixels>> {
        let (o, s) = (bounds.origin, bounds.size);
        let [x0, y0, x1, y1] =
            self.transform_corners(o.x.0, o.y.0, o.x.0 + s.width.0, o.y.0 + s.height.0)?;
        Some(Bounds::from_corners(
            Point::new(ScaledPixels(x0), ScaledPixels(y0)),
            Point::new(ScaledPixels(x1), ScaledPixels(y1)),
        ))
    }
}

impl Default for ProjectiveTransform {
    fn default() -> Self {
        Self::identity()
    }
}

/// loom: a clip in a plane other than a primitive's own: the content mask between two
/// transforms, in the outer one's plane, which clips what's drawn inside the inner one
/// exactly, turned as that plane is, where the window's clip is only the box around it. Its
/// edges are smoothed over a window's pixel. One that doesn't clip (`clipped` is 0) lets
/// everything show.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct PlaneClip {
    /// From the window, in scaled pixels, to the plane the clip is in.
    pub inverse: ProjectiveTransform,
    /// 1 when it clips.
    pub clipped: u32,
    /// Aligns `bounds` to 8 bytes.
    pub pad: [u32; 2],
    /// The clip, in its plane's scaled pixels.
    pub bounds: Bounds<ScaledPixels>,
}

impl Default for PlaneClip {
    fn default() -> Self {
        Self {
            inverse: ProjectiveTransform::identity(),
            clipped: 0,
            pad: [0; 2],
            bounds: Bounds::default(),
        }
    }
}

impl PlaneClip {
    /// `bounds`, in the plane `inverse` takes the window to.
    pub fn new(inverse: ProjectiveTransform, bounds: Bounds<ScaledPixels>) -> Self {
        Self {
            inverse,
            clipped: 1,
            pad: [0; 2],
            bounds,
        }
    }

    /// Whether `position` on the window, in scaled pixels, is inside it.
    pub fn contains(&self, position: Point<ScaledPixels>) -> bool {
        if self.clipped == 0 {
            return true;
        }
        self.inverse
            .apply_xy(position.x.0, position.y.0)
            .is_some_and(|(x, y)| {
                self.bounds
                    .contains(&point(ScaledPixels(x), ScaledPixels(y)))
            })
    }
}

/// loom: how a primitive is projected onto the window. Its own bounds, content mask and
/// corners are in its own plane; `transform` takes that plane to the window, in scaled
/// pixels, and `clip` is what clips it there, as the content mask did where the transform
/// was pushed, with `outer` the content mask between it and a transform outside it,
/// exactly. Its content mask and `outer` are smoothed over a window's pixel. A primitive that
/// isn't projected (`projected` is 0) is drawn as GPUI draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Projection {
    /// From the primitive's plane to the window, in scaled pixels.
    pub transform: ProjectiveTransform,
    /// 1 when it's projected, 0 when it's drawn as GPUI draws it.
    pub projected: u32,
    /// Aligns `clip` to 8 bytes.
    pub pad: [u32; 2],
    /// What clips it on the window, in scaled pixels.
    pub clip: Bounds<ScaledPixels>,
    /// What clips it in the plane of a transform outside its own.
    pub outer: PlaneClip,
}

impl Default for Projection {
    fn default() -> Self {
        Self {
            transform: ProjectiveTransform::identity(),
            projected: 0,
            pad: [0; 2],
            clip: Bounds::default(),
            outer: PlaneClip::default(),
        }
    }
}

impl Projection {
    /// A primitive projected by `transform` and clipped to `clip` on the window, and by
    /// `outer` in the plane of a transform outside it.
    pub fn new(
        transform: ProjectiveTransform,
        clip: Bounds<ScaledPixels>,
        outer: PlaneClip,
    ) -> Self {
        Self {
            transform,
            projected: 1,
            pad: [0; 2],
            clip,
            outer,
        }
    }

    /// Whether it's projected at all.
    pub fn is_projected(&self) -> bool {
        self.projected != 0
    }

    /// Where `bounds`, in the primitive's own plane, show on the window: the box around
    /// its corners, a pixel larger each way for the edges' smoothing, inside `clip`. Bounds
    /// part of which goes behind the eye may show anywhere in `clip`.
    pub fn screen_bounds(&self, bounds: Bounds<ScaledPixels>) -> Bounds<ScaledPixels> {
        match self.transform.transform_scaled_bounds(bounds) {
            Some(shown) => shown.dilate(ScaledPixels(1.0)).intersect(&self.clip),
            None => self.clip,
        }
    }
}

#[derive(Copy, Clone, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct MonochromeSprite {
    pub order: DrawOrder,
    pub pad: u32,
    pub tile: AtlasTile,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub color: Hsla,
    pub transformation: TransformationMatrix,
    /// loom: how it's projected onto the window, after `transformation` moves it.
    pub projection: Projection,
}

impl From<MonochromeSprite> for Primitive {
    fn from(sprite: MonochromeSprite) -> Self {
        Primitive::MonochromeSprite(sprite)
    }
}

#[derive(Copy, Clone, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct SubpixelSprite {
    pub order: DrawOrder,
    pub pad: u32, // align to 8 bytes
    pub tile: AtlasTile,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub color: Hsla,
    pub transformation: TransformationMatrix,
    /// loom: how it's projected onto the window, after `transformation` moves it.
    pub projection: Projection,
}

impl From<SubpixelSprite> for Primitive {
    fn from(sprite: SubpixelSprite) -> Self {
        Primitive::SubpixelSprite(sprite)
    }
}

#[derive(Copy, Clone, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct PolychromeSprite {
    pub order: DrawOrder,
    pub pad: u32,
    pub tile: AtlasTile,
    pub grayscale: PaddedBool32,
    pub opacity: f32,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    pub corner_radii: Corners<ScaledPixels>,
    /// loom: where the image is drawn, in scaled pixels, as for a monochrome sprite. `bounds`
    /// and `corner_radii` are the image's own rectangle before it's moved. Kept last so the
    /// shaders' structs only gain a field at the end.
    pub transformation: TransformationMatrix,
    /// loom: how it's projected onto the window, after `transformation` moves it.
    pub projection: Projection,
}

impl From<PolychromeSprite> for Primitive {
    fn from(sprite: PolychromeSprite) -> Self {
        Primitive::PolychromeSprite(sprite)
    }
}

#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct PaintSurface {
    pub order: DrawOrder,
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    /// loom: how it's projected onto the window.
    pub projection: Projection,
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    pub image_buffer: objc2_core_foundation::CFRetained<objc2_core_video::CVPixelBuffer>,
}

impl From<PaintSurface> for Primitive {
    fn from(surface: PaintSurface) -> Self {
        Primitive::Surface(surface)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs)]
pub struct PathId(pub usize);

/// loom: the plane a path was laid out in, for what its fragments work out there: its
/// gradient across its own bounds, its content mask, the rounded corners it's cut to
/// (`Path::clip_corners`) and the clip in the plane of a transform outside it. A path moved by
/// a transform (`projected` is 1) is rasterised where it shows, and each of its fragments is
/// taken back to this plane by `inverse`; one that isn't is laid out where it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct PathPlane {
    /// From the window, in scaled pixels, back to the path's own plane.
    pub inverse: ProjectiveTransform,
    /// 1 when it's moved by a transform.
    pub projected: u32,
    /// 1 when it's cut to `clip`, rounded by `radii`.
    pub rounded: u32,
    /// Aligns `bounds` to 8 bytes.
    pub pad: u32,
    /// Its bounds in its own plane, inside its content mask, which its gradient spans.
    pub bounds: Bounds<ScaledPixels>,
    /// Its content mask in its own plane.
    pub mask: Bounds<ScaledPixels>,
    /// What it's cut to, in its own plane, when it's `rounded`.
    pub clip: Bounds<ScaledPixels>,
    /// `clip`'s corners.
    pub radii: Corners<ScaledPixels>,
    /// What clips it in the plane of a transform outside its own.
    pub outer: PlaneClip,
}

impl Default for PathPlane {
    fn default() -> Self {
        Self {
            inverse: ProjectiveTransform::identity(),
            projected: 0,
            rounded: 0,
            pad: 0,
            bounds: Bounds::default(),
            mask: Bounds::default(),
            clip: Bounds::default(),
            radii: Corners::default(),
            outer: PlaneClip::default(),
        }
    }
}

/// A line made up of a series of vertices and control points.
#[derive(Clone, Debug)]
#[expect(missing_docs)]
pub struct Path<P: Clone + Debug + Default + PartialEq> {
    pub id: PathId,
    pub order: DrawOrder,
    pub bounds: Bounds<P>,
    pub content_mask: ContentMask<P>,
    pub vertices: Vec<PathVertex<P>>,
    pub color: Background,
    /// loom: the rounded rectangle it's cut to, in the plane it's laid out in.
    pub corners: Option<(Bounds<P>, Corners<P>)>,
    /// loom: the plane it was laid out in, once it's painted.
    pub plane: PathPlane,
    start: Point<P>,
    current: Point<P>,
    contour_count: usize,
}

impl Path<Pixels> {
    /// Create a new path with the given starting point.
    pub fn new(start: Point<Pixels>) -> Self {
        Self {
            id: PathId(0),
            order: DrawOrder::default(),
            vertices: Vec::new(),
            start,
            current: start,
            bounds: Bounds {
                origin: start,
                size: Default::default(),
            },
            content_mask: Default::default(),
            color: Default::default(),
            corners: None,
            plane: PathPlane::default(),
            contour_count: 0,
        }
    }

    /// loom: cuts the path to `bounds` with its corners rounded by `radii`, in the plane it's
    /// laid out in, as a rounded box's `overflow: hidden` cuts what's in it; the cut's edges
    /// are smoothed. Corners rounder than half the box are rounded by half of it.
    pub fn clip_corners(mut self, bounds: Bounds<Pixels>, radii: Corners<Pixels>) -> Self {
        self.corners = Some((bounds, radii.clamp_radii_for_quad_size(bounds.size)));
        self
    }

    /// Scale this path by the given factor.
    pub fn scale(&self, factor: f32) -> Path<ScaledPixels> {
        Path {
            id: self.id,
            order: self.order,
            bounds: self.bounds.scale(factor),
            content_mask: self.content_mask.scale(factor),
            vertices: self
                .vertices
                .iter()
                .map(|vertex| vertex.scale(factor))
                .collect(),
            start: self.start.map(|start| start.scale(factor)),
            current: self.current.scale(factor),
            contour_count: self.contour_count,
            color: self.color,
            corners: self
                .corners
                .map(|(bounds, radii)| (bounds.scale(factor), radii.scale(factor))),
            plane: self.plane,
        }
    }

    /// Move the start, current point to the given point.
    pub fn move_to(&mut self, to: Point<Pixels>) {
        self.contour_count += 1;
        self.start = to;
        self.current = to;
    }

    /// Draw a straight line from the current point to the given point.
    pub fn line_to(&mut self, to: Point<Pixels>) {
        self.contour_count += 1;
        if self.contour_count > 1 {
            self.push_triangle(
                (self.start, self.current, to),
                (point(0., 1.), point(0., 1.), point(0., 1.)),
            );
        }
        self.current = to;
    }

    /// Draw a curve from the current point to the given point, using the given control point.
    pub fn curve_to(&mut self, to: Point<Pixels>, ctrl: Point<Pixels>) {
        self.contour_count += 1;
        if self.contour_count > 1 {
            self.push_triangle(
                (self.start, self.current, to),
                (point(0., 1.), point(0., 1.), point(0., 1.)),
            );
        }

        self.push_triangle(
            (self.current, ctrl, to),
            (point(0., 0.), point(0.5, 0.), point(1., 1.)),
        );
        self.current = to;
    }

    /// Push a triangle to the Path.
    pub fn push_triangle(
        &mut self,
        xy: (Point<Pixels>, Point<Pixels>, Point<Pixels>),
        st: (Point<f32>, Point<f32>, Point<f32>),
    ) {
        self.bounds = self
            .bounds
            .union(&Bounds {
                origin: xy.0,
                size: Default::default(),
            })
            .union(&Bounds {
                origin: xy.1,
                size: Default::default(),
            })
            .union(&Bounds {
                origin: xy.2,
                size: Default::default(),
            });

        self.vertices.push(PathVertex {
            xy_position: xy.0,
            st_position: st.0,
            content_mask: Default::default(),
        });
        self.vertices.push(PathVertex {
            xy_position: xy.1,
            st_position: st.1,
            content_mask: Default::default(),
        });
        self.vertices.push(PathVertex {
            xy_position: xy.2,
            st_position: st.2,
            content_mask: Default::default(),
        });
    }
}

impl<T> Path<T>
where
    T: Clone + Debug + Default + PartialEq + PartialOrd + Add<T, Output = T> + Sub<Output = T>,
{
    #[allow(unused)]
    #[expect(missing_docs)]
    pub fn clipped_bounds(&self) -> Bounds<T> {
        self.bounds.intersect(&self.content_mask.bounds)
    }
}

impl Path<ScaledPixels> {
    /// loom: notes the plane the path is laid out in (`PathPlane`), where it shows until it's
    /// projected: its bounds and content mask, and the rounded corners it's cut to.
    pub fn lay_plane(&mut self) {
        let (clip, radii, rounded) = match self.corners {
            Some((bounds, radii)) => (bounds, radii, 1),
            None => (Bounds::default(), Corners::default(), 0),
        };
        self.plane = PathPlane {
            inverse: ProjectiveTransform::identity(),
            projected: 0,
            rounded,
            pad: 0,
            bounds: self.clipped_bounds(),
            mask: self.content_mask.bounds,
            clip,
            radii,
            outer: PlaneClip::default(),
        };
    }

    /// loom: the path moved by `projection` on the CPU, before it's rasterised. Its content
    /// mask becomes the box the mask shows as, a pixel larger for its edges' smoothing,
    /// inside the projection's clip; its fragments are taken back to the plane it was laid out
    /// in (`lay_plane`), where its gradient, its mask and its corners are worked out. False
    /// when part of it goes at or behind the eye, or the transform flattens it, and then it
    /// isn't drawn.
    pub fn project(&mut self, projection: &Projection) -> bool {
        let transform = &projection.transform;
        let Some(inverse) = transform.inverse() else {
            return false;
        };
        self.plane.inverse = inverse;
        self.plane.projected = 1;
        self.plane.outer = projection.outer;
        let mut min = (f32::INFINITY, f32::INFINITY);
        let mut max = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for vertex in &mut self.vertices {
            let at = vertex.xy_position;
            let Some((x, y)) = transform.apply_xy(at.x.0, at.y.0) else {
                return false;
            };
            vertex.xy_position = point(ScaledPixels(x), ScaledPixels(y));
            min = (min.0.min(x), min.1.min(y));
            max = (max.0.max(x), max.1.max(y));
        }
        if !self.vertices.is_empty() {
            self.bounds = Bounds::from_corners(
                point(ScaledPixels(min.0), ScaledPixels(min.1)),
                point(ScaledPixels(max.0), ScaledPixels(max.1)),
            );
        }
        let mask = transform
            .transform_scaled_bounds(self.content_mask.bounds)
            .map_or(projection.clip, |shown| {
                shown.dilate(ScaledPixels(1.0)).intersect(&projection.clip)
            });
        self.content_mask = ContentMask { bounds: mask };
        true
    }
}

impl From<Path<ScaledPixels>> for Primitive {
    fn from(path: Path<ScaledPixels>) -> Self {
        Primitive::Path(path)
    }
}

#[derive(Clone, Debug)]
#[repr(C)]
#[expect(missing_docs)]
pub struct PathVertex<P: Clone + Debug + Default + PartialEq> {
    pub xy_position: Point<P>,
    pub st_position: Point<f32>,
    pub content_mask: ContentMask<P>,
}

#[expect(missing_docs)]
impl PathVertex<Pixels> {
    pub fn scale(&self, factor: f32) -> PathVertex<ScaledPixels> {
        PathVertex {
            xy_position: self.xy_position.scale(factor),
            st_position: self.st_position,
            content_mask: self.content_mask.scale(factor),
        }
    }
}
