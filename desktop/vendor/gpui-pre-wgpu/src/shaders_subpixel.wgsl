// --- subpixel sprites --- //

struct SubpixelSprite {
    order: u32,
    pad: u32,
    tile: AtlasTile,
    bounds: Bounds,
    content_mask: Bounds,
    color: Hsla,
    transformation: TransformationMatrix,
    projection: Projection,
}
@group(1) @binding(0) var<storage, read> b_subpixel_sprites: array<SubpixelSprite>;

// loom: with how far it is inside the clip on the window when it's projected, and for a
// projected one where it is in its own plane, its bounds there, the texels its tile may be
// sampled from, where its content mask is and which it is, as for a monochrome sprite.
struct SubpixelSpriteOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) tile_position: vec2<f32>,
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(3) clip_distances: vec4<f32>,
    @location(4) local_position: vec2<f32>,
    @location(5) projected_clip_distances: vec4<f32>,
    @location(6) @interpolate(flat) tile_clamp: vec4<f32>,
    @location(7) @interpolate(flat) local_bounds: vec4<f32>,
    @location(8) @interpolate(flat) projected: u32,
    @location(9) mask_position: vec2<f32>,
    @location(10) @interpolate(flat) sprite_id: u32,
}

struct SubpixelSpriteFragmentOutput {
    @location(0) @blend_src(0) foreground: vec4<f32>,
    @location(0) @blend_src(1) alpha: vec4<f32>,
}

@vertex
fn vs_subpixel_sprite(@builtin(vertex_index) vertex_id: u32, @builtin(instance_index) instance_id: u32) -> SubpixelSpriteOutput {
    var unit_vertex = vec2<f32>(f32(vertex_id & 1u), 0.5 * f32(vertex_id & 2u));
    let sprite = b_subpixel_sprites[instance_id];

    var out = SubpixelSpriteOutput();
    out.projected_clip_distances = vec4<f32>(1.0);
    out.tile_clamp = vec4<f32>(0.0, 0.0, 1.0, 1.0);
    if (sprite.projection.projected != 0u) {
        // loom: placed as a projected monochrome sprite is.
        let placed = place_projected_sprite(unit_vertex, sprite.bounds, sprite.content_mask, sprite.transformation, sprite.projection);
        unit_vertex = placed.unit_vertex;
        out.position = placed.placed.position;
        out.clip_distances = placed.placed.clip_distances;
        out.projected_clip_distances = placed.placed.projected_clip_distances;
        out.tile_clamp = tile_clamp_of(sprite.tile);
        out.mask_position = placed.mask_position;
    } else {
        out.position = to_device_position_transformed(unit_vertex, sprite.bounds, sprite.transformation);
        out.clip_distances = distance_from_clip_rect_transformed(unit_vertex, sprite.bounds, sprite.content_mask, sprite.transformation);
    }
    out.tile_position = to_tile_position(unit_vertex, sprite.tile);
    out.color = hsla_to_rgba(sprite.color);
    out.local_position = unit_vertex * sprite.bounds.size + sprite.bounds.origin;
    out.local_bounds = vec4<f32>(sprite.bounds.origin, sprite.bounds.size);
    out.projected = sprite.projection.projected;
    out.sprite_id = instance_id;
    return out;
}

@fragment
fn fs_subpixel_sprite(input: SubpixelSpriteOutput) -> SubpixelSpriteFragmentOutput {
    var sample = textureSample(t_sprite, s_sprite, clamp(input.tile_position, input.tile_clamp.xy, input.tile_clamp.zw)).rgb;
    if (gamma_params.is_bgr != 0u) {
        sample = sample.bgr;
    }
    let alpha_corrected = apply_contrast_and_gamma_correction3(sample, input.color.rgb, gamma_params.subpixel_enhanced_contrast, gamma_params.gamma_ratios);
    // loom: measured before anything returns early, as derivatives need.
    let aa_scale = projected_scale(input.local_position);
    let mask_scale = projected_scale(input.mask_position);

    // Alpha clip after using the derivatives.
    if (any(input.clip_distances < vec4<f32>(0.0)) ||
            any(input.projected_clip_distances < vec4<f32>(0.0))) {
        return SubpixelSpriteFragmentOutput(vec4<f32>(0.0), vec4<f32>(0.0));
    }

    // loom: a projected glyph shows inside its bounds and its clips, its edges smoothed over a
    // window's pixel. One that isn't is drawn exactly as before.
    var coverage = 1.0;
    if (input.projected != 0u) {
        let sprite = b_subpixel_sprites[input.sprite_id];
        coverage = projected_coverage(input.local_position, Bounds(input.local_bounds.xy, input.local_bounds.zw), aa_scale)
            * projected_clips(sprite.projection, sprite.content_mask, input.mask_position, mask_scale, input.position.xy);
    }

    var out = SubpixelSpriteFragmentOutput();
    out.foreground = vec4<f32>(input.color.rgb, 1.0);
    out.alpha = vec4<f32>(input.color.a * alpha_corrected * coverage, 1.0);
    return out;
}
