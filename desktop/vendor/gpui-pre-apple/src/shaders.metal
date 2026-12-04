#include <metal_stdlib>
#include <simd/simd.h>

using namespace metal;

float4 hsla_to_rgba(Hsla hsla);
float3 srgb_to_linear(float3 color);
float3 linear_to_srgb(float3 color);
float4 srgb_to_oklab(float4 color);
float4 oklab_to_srgb(float4 color);
float4 to_device_position(float2 unit_vertex, Bounds_ScaledPixels bounds,
                          constant Size_DevicePixels *viewport_size);
float4 to_device_position_transformed(float2 unit_vertex, Bounds_ScaledPixels bounds,
                          TransformationMatrix transformation,
                          constant Size_DevicePixels *input_viewport_size);

float2 to_tile_position(float2 unit_vertex, AtlasTile tile,
                        constant Size_DevicePixels *atlas_size);
float4 distance_from_clip_rect(float2 unit_vertex, Bounds_ScaledPixels bounds,
                               Bounds_ScaledPixels clip_bounds);
float4 distance_from_clip_rect_transformed(float2 unit_vertex, Bounds_ScaledPixels bounds,
                               Bounds_ScaledPixels clip_bounds, TransformationMatrix transformation);
float corner_dash_velocity(float dv1, float dv2);
float dash_alpha(float t, float period, float length, float dash_velocity,
                 float antialias_threshold);
float quarter_ellipse_sdf(float2 point, float2 radii);
float pick_corner_radius(float2 center_to_point, Corners_ScaledPixels corner_radii);
float quad_sdf(float2 point, Bounds_ScaledPixels bounds,
               Corners_ScaledPixels corner_radii);
float quad_sdf_impl(float2 center_to_point, float corner_radius);
float gaussian(float x, float sigma);
float2 erf(float2 x);
float blur_along_x(float x, float y, float sigma, float corner,
                   float2 half_size);
float4 over(float4 below, float4 above);
float radians(float degrees);
float4 fill_color(Background background, float2 position, Bounds_ScaledPixels bounds,
  float4 solid_color, float4 color0, float4 color1);
// loom: for primitives projected onto the window (`Projection` in GPUI's scene.rs).
float3 project_point(Projection projection, float2 position);
float4 to_device_position_projected(float3 shown,
                                    constant Size_DevicePixels *input_viewport_size);
float4 distance_from_clip_rect_local(float2 position, Bounds_ScaledPixels clip_bounds);
float4 distance_from_clip_rect_projected(float3 shown, Bounds_ScaledPixels clip_bounds);
float projected_margin(Projection projection, float2 corner);
float2 projected_corner(float2 unit_vertex, Bounds_ScaledPixels bounds,
                        Projection projection);
float projected_scale(float2 position);
float2 transform_point(TransformationMatrix transformation, float2 position);
float mask_coverage(float2 position, Bounds_ScaledPixels mask, float scale);
float plane_clip_coverage(PlaneClip clip, float2 position);
float projected_clips(Projection projection, Bounds_ScaledPixels content_mask, float2 local,
                      float scale, float2 window);
float4 distance_from_mask_projected(float2 position, Bounds_ScaledPixels mask,
                                    Projection projection);

struct GradientColor {
  float4 solid;
  float4 color0;
  float4 color1;
};
GradientColor prepare_fill_color(uint tag, uint color_space, Hsla solid, Hsla color0, Hsla color1);

// loom: with where it is in its own plane, and how far it is inside the clip on the window
// when it's projected (the last four distances).
struct QuadVertexOutput {
  uint quad_id [[flat]];
  float4 position [[position]];
  float4 border_color [[flat]];
  float4 background_solid [[flat]];
  float4 background_color0 [[flat]];
  float4 background_color1 [[flat]];
  float2 local_position;
  float clip_distance [[clip_distance]][8];
};

struct QuadFragmentInput {
  uint quad_id [[flat]];
  float4 position [[position]];
  float4 border_color [[flat]];
  float4 background_solid [[flat]];
  float4 background_color0 [[flat]];
  float4 background_color1 [[flat]];
  float2 local_position;
};

vertex QuadVertexOutput quad_vertex(uint unit_vertex_id [[vertex_id]],
                                    uint quad_id [[instance_id]],
                                    constant float2 *unit_vertices
                                    [[buffer(QuadInputIndex_Vertices)]],
                                    constant Quad *quads
                                    [[buffer(QuadInputIndex_Quads)]],
                                    constant Size_DevicePixels *viewport_size
                                    [[buffer(QuadInputIndex_ViewportSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  Quad quad = quads[quad_id];
  float4 device_position;
  float4 clip_distance;
  float4 projected_clip_distance = float4(1.);
  float2 local_position;
  if (quad.projection.projected != 0u) {
    // loom: corners placed past its bounds by the projection, the content mask in its own
    // plane and the projection's clip on the window.
    local_position = projected_corner(unit_vertex, quad.bounds, quad.projection);
    float3 shown = project_point(quad.projection, local_position);
    device_position = to_device_position_projected(shown, viewport_size);
    clip_distance = distance_from_mask_projected(local_position, quad.content_mask.bounds,
                                                 quad.projection);
    projected_clip_distance =
        distance_from_clip_rect_projected(shown, quad.projection.clip);
  } else {
    device_position = to_device_position(unit_vertex, quad.bounds, viewport_size);
    clip_distance = distance_from_clip_rect(unit_vertex, quad.bounds,
                                            quad.content_mask.bounds);
    local_position = unit_vertex * float2(quad.bounds.size.width, quad.bounds.size.height) +
                     float2(quad.bounds.origin.x, quad.bounds.origin.y);
  }
  float4 border_color = hsla_to_rgba(quad.border_color);

  GradientColor gradient = prepare_fill_color(
    quad.background.tag,
    quad.background.color_space,
    quad.background.solid,
    quad.background.colors[0].color,
    quad.background.colors[1].color
  );

  QuadVertexOutput output;
  output.quad_id = quad_id;
  output.position = device_position;
  output.border_color = border_color;
  output.background_solid = gradient.solid;
  output.background_color0 = gradient.color0;
  output.background_color1 = gradient.color1;
  output.local_position = local_position;
  for (int i = 0; i < 4; i++) {
    output.clip_distance[i] = clip_distance[i];
    output.clip_distance[i + 4] = projected_clip_distance[i];
  }
  return output;
}

// loom: a projected quad shows only inside its content mask, its edges smoothed, and inside
// the clip in an outer transform's plane.
float4 quad_color(QuadFragmentInput input, constant Quad *quads);

fragment float4 quad_fragment(QuadFragmentInput input [[stage_in]],
                              constant Quad *quads
                              [[buffer(QuadInputIndex_Quads)]]) {
  float scale = projected_scale(input.local_position);
  float4 color = quad_color(input, quads);
  Quad quad = quads[input.quad_id];
  if (quad.projection.projected != 0u) {
    color.a *= projected_clips(quad.projection, quad.content_mask.bounds,
                               input.local_position, scale, input.position.xy);
  }
  return color;
}

float4 quad_color(QuadFragmentInput input, constant Quad *quads) {
  Quad quad = quads[input.quad_id];
  // loom: a projected quad is drawn in its own plane, its edges smoothed over a window's
  // pixel by measuring how many of those one of its own covers. One that isn't is drawn
  // on the window's pixels, scale 1, exactly as before.
  float measured_scale = projected_scale(input.local_position);
  bool projected = quad.projection.projected != 0u;
  float2 position = projected ? input.local_position : input.position.xy;
  float aa_scale = projected ? measured_scale : 1.0;
  float4 background_color = fill_color(quad.background, position, quad.bounds,
    input.background_solid, input.background_color0, input.background_color1);

  bool unrounded = quad.corner_radii.top_left == 0.0 &&
    quad.corner_radii.bottom_left == 0.0 &&
    quad.corner_radii.top_right == 0.0 &&
    quad.corner_radii.bottom_right == 0.0;

  // Fast path when the quad is not rounded and doesn't have any border
  // loom: not for a projected quad, whose edges are smoothed below.
  if (!projected &&
      quad.border_widths.top == 0.0 &&
      quad.border_widths.left == 0.0 &&
      quad.border_widths.right == 0.0 &&
      quad.border_widths.bottom == 0.0 &&
      unrounded) {
    return background_color;
  }

  float2 size = float2(quad.bounds.size.width, quad.bounds.size.height);
  float2 half_size = size / 2.0;
  float2 point = position - float2(quad.bounds.origin.x, quad.bounds.origin.y);
  float2 center_to_point = point - half_size;

  // Signed distance field threshold for inclusion of pixels. 0.5 is the
  // minimum distance between the center of the pixel and the edge.
  // loom: in the quad's own pixels.
  float antialias_threshold = 0.5 / aa_scale;

  // Radius of the nearest corner
  float corner_radius = pick_corner_radius(center_to_point, quad.corner_radii);

  // Width of the nearest borders
  float2 border = float2(
    center_to_point.x < 0.0 ? quad.border_widths.left : quad.border_widths.right,
    center_to_point.y < 0.0 ? quad.border_widths.top : quad.border_widths.bottom
  );

  // 0-width borders are reduced so that `inner_sdf >= antialias_threshold`.
  // The purpose of this is to not draw antialiasing pixels in this case.
  float2 reduced_border = float2(
    border.x == 0.0 ? -antialias_threshold : border.x,
    border.y == 0.0 ? -antialias_threshold : border.y);

  // Vector from the corner of the quad bounds to the point, after mirroring
  // the point into the bottom right quadrant. Both components are <= 0.
  float2 corner_to_point = fabs(center_to_point) - half_size;

  // Vector from the point to the center of the rounded corner's circle, also
  // mirrored into bottom right quadrant.
  float2 corner_center_to_point = corner_to_point + corner_radius;

  // Whether the nearest point on the border is rounded
  bool is_near_rounded_corner =
    corner_center_to_point.x >= 0.0 &&
    corner_center_to_point.y >= 0.0;

  // Vector from straight border inner corner to point.
  //
  // 0-width borders are turned into width -1 so that inner_sdf is > 1.0 near
  // the border. Without this, antialiasing pixels would be drawn.
  float2 straight_border_inner_corner_to_point = corner_to_point + reduced_border;

  // Whether the point is beyond the inner edge of the straight border
  bool is_beyond_inner_straight_border =
    straight_border_inner_corner_to_point.x > 0.0 ||
    straight_border_inner_corner_to_point.y > 0.0;


  // Whether the point is far enough inside the quad, such that the pixels are
  // not affected by the straight border.
  bool is_within_inner_straight_border =
    straight_border_inner_corner_to_point.x < -antialias_threshold &&
    straight_border_inner_corner_to_point.y < -antialias_threshold;

  // Fast path for points that must be part of the background
  if (is_within_inner_straight_border && !is_near_rounded_corner) {
    return background_color;
  }

  // Signed distance of the point to the outside edge of the quad's border
  float outer_sdf = quad_sdf_impl(corner_center_to_point, corner_radius);

  // Approximate signed distance of the point to the inside edge of the quad's
  // border. It is negative outside this edge (within the border), and
  // positive inside.
  //
  // This is not always an accurate signed distance:
  // * The rounded portions with varying border width use an approximation of
  //   nearest-point-on-ellipse.
  // * When it is quickly known to be outside the edge, -1.0 is used.
  float inner_sdf = 0.0;
  if (corner_center_to_point.x <= 0.0 || corner_center_to_point.y <= 0.0) {
    // Fast paths for straight borders
    inner_sdf = -max(straight_border_inner_corner_to_point.x,
                     straight_border_inner_corner_to_point.y);
  } else if (is_beyond_inner_straight_border) {
    // Fast path for points that must be outside the inner edge
    inner_sdf = -1.0;
  } else if (reduced_border.x == reduced_border.y) {
    // Fast path for circular inner edge.
    inner_sdf = -(outer_sdf + reduced_border.x);
  } else {
    float2 ellipse_radii = max(float2(0.0), float2(corner_radius) - reduced_border);
    inner_sdf = quarter_ellipse_sdf(corner_center_to_point, ellipse_radii);
  }

  // Negative when inside the border
  float border_sdf = max(inner_sdf, outer_sdf);

  float4 color = background_color;
  if (border_sdf < antialias_threshold) {
    float4 border_color = input.border_color;

    // Dashed border logic when border_style == 1
    if (quad.border_style == 1) {
      // Position along the perimeter in "dash space", where each dash
      // period has length 1
      float t = 0.0;

      // Total number of dash periods, so that the dash spacing can be
      // adjusted to evenly divide it
      float max_t = 0.0;

      // Border width is proportional to dash size. This is the behavior
      // used by browsers, but also avoids dashes from different segments
      // overlapping when dash size is smaller than the border width.
      //
      // Dash pattern: (2 * border width) dash, (1 * border width) gap
      const float dash_length_per_width = 2.0;
      const float dash_gap_per_width = 1.0;
      const float dash_period_per_width = dash_length_per_width + dash_gap_per_width;

      // Since the dash size is determined by border width, the density of
      // dashes varies. Multiplying a pixel distance by this returns a
      // position in dash space - it has units (dash period / pixels). So
      // a dash velocity of (1 / 10) is 1 dash every 10 pixels.
      float dash_velocity = 0.0;

      // Dividing this by the border width gives the dash velocity
      const float dv_numerator = 1.0 / dash_period_per_width;

      if (unrounded) {
        // When corners aren't rounded, the dashes are separately laid
        // out on each straight line, rather than around the whole
        // perimeter. This way each line starts and ends with a dash.
        bool is_horizontal = corner_center_to_point.x < corner_center_to_point.y;

        // Choosing the right border width for dashed borders.
        // TODO: A better solution exists taking a look at the whole file.
        // this does not fix single dashed borders at the corners
        float2 dashed_border = float2(
        fmax(quad.border_widths.bottom, quad.border_widths.top),
        fmax(quad.border_widths.right, quad.border_widths.left));

        float border_width = is_horizontal ? dashed_border.x : dashed_border.y;
        dash_velocity = dv_numerator / border_width;
        t = is_horizontal ? point.x : point.y;
        t *= dash_velocity;
        max_t = is_horizontal ? size.x : size.y;
        max_t *= dash_velocity;
      } else {
        // When corners are rounded, the dashes are laid out clockwise
        // around the whole perimeter.

        float r_tr = quad.corner_radii.top_right;
        float r_br = quad.corner_radii.bottom_right;
        float r_bl = quad.corner_radii.bottom_left;
        float r_tl = quad.corner_radii.top_left;

        float w_t = quad.border_widths.top;
        float w_r = quad.border_widths.right;
        float w_b = quad.border_widths.bottom;
        float w_l = quad.border_widths.left;

        // Straight side dash velocities
        float dv_t = w_t <= 0.0 ? 0.0 : dv_numerator / w_t;
        float dv_r = w_r <= 0.0 ? 0.0 : dv_numerator / w_r;
        float dv_b = w_b <= 0.0 ? 0.0 : dv_numerator / w_b;
        float dv_l = w_l <= 0.0 ? 0.0 : dv_numerator / w_l;

        // Straight side lengths in dash space
        float s_t = (size.x - r_tl - r_tr) * dv_t;
        float s_r = (size.y - r_tr - r_br) * dv_r;
        float s_b = (size.x - r_br - r_bl) * dv_b;
        float s_l = (size.y - r_bl - r_tl) * dv_l;

        float corner_dash_velocity_tr = corner_dash_velocity(dv_t, dv_r);
        float corner_dash_velocity_br = corner_dash_velocity(dv_b, dv_r);
        float corner_dash_velocity_bl = corner_dash_velocity(dv_b, dv_l);
        float corner_dash_velocity_tl = corner_dash_velocity(dv_t, dv_l);

        // Corner lengths in dash space
        float c_tr = r_tr * (M_PI_F / 2.0) * corner_dash_velocity_tr;
        float c_br = r_br * (M_PI_F / 2.0) * corner_dash_velocity_br;
        float c_bl = r_bl * (M_PI_F / 2.0) * corner_dash_velocity_bl;
        float c_tl = r_tl * (M_PI_F / 2.0) * corner_dash_velocity_tl;

        // Cumulative dash space upto each segment
        float upto_tr = s_t;
        float upto_r = upto_tr + c_tr;
        float upto_br = upto_r + s_r;
        float upto_b = upto_br + c_br;
        float upto_bl = upto_b + s_b;
        float upto_l = upto_bl + c_bl;
        float upto_tl = upto_l + s_l;
        max_t = upto_tl + c_tl;

        if (is_near_rounded_corner) {
          float radians = atan2(corner_center_to_point.y, corner_center_to_point.x);
          float corner_t = radians * corner_radius;

          if (center_to_point.x >= 0.0) {
            if (center_to_point.y < 0.0) {
              dash_velocity = corner_dash_velocity_tr;
              // Subtracted because radians is pi/2 to 0 when
              // going clockwise around the top right corner,
              // since the y axis has been flipped
              t = upto_r - corner_t * dash_velocity;
            } else {
              dash_velocity = corner_dash_velocity_br;
              // Added because radians is 0 to pi/2 when going
              // clockwise around the bottom-right corner
              t = upto_br + corner_t * dash_velocity;
            }
          } else {
            if (center_to_point.y >= 0.0) {
              dash_velocity = corner_dash_velocity_bl;
              // Subtracted because radians is pi/1 to 0 when
              // going clockwise around the bottom-left corner,
              // since the x axis has been flipped
              t = upto_l - corner_t * dash_velocity;
            } else {
              dash_velocity = corner_dash_velocity_tl;
              // Added because radians is 0 to pi/2 when going
              // clockwise around the top-left corner, since both
              // axis were flipped
              t = upto_tl + corner_t * dash_velocity;
            }
          }
        } else {
          // Straight borders
          bool is_horizontal = corner_center_to_point.x < corner_center_to_point.y;
          if (is_horizontal) {
            if (center_to_point.y < 0.0) {
              dash_velocity = dv_t;
              t = (point.x - r_tl) * dash_velocity;
            } else {
              dash_velocity = dv_b;
              t = upto_bl - (point.x - r_bl) * dash_velocity;
            }
          } else {
            if (center_to_point.x < 0.0) {
              dash_velocity = dv_l;
              t = upto_tl - (point.y - r_tl) * dash_velocity;
            } else {
              dash_velocity = dv_r;
              t = upto_r + (point.y - r_tr) * dash_velocity;
            }
          }
        }
      }

      float dash_length = dash_length_per_width / dash_period_per_width;
      float desired_dash_gap = dash_gap_per_width / dash_period_per_width;

      // Straight borders should start and end with a dash, so max_t is
      // reduced to cause this.
      max_t -= unrounded ? dash_length : 0.0;
      if (max_t >= 1.0) {
        // Adjust dash gap to evenly divide max_t
        float dash_count = floor(max_t);
        float dash_period = max_t / dash_count;
        border_color.a *= dash_alpha(t, dash_period, dash_length, dash_velocity,
                                     antialias_threshold);
      } else if (unrounded) {
        // When there isn't enough space for the full gap between the
        // two start / end dashes of a straight border, reduce gap to
        // make them fit.
        float dash_gap = max_t - dash_length;
        if (dash_gap > 0.0) {
          float dash_period = dash_length + dash_gap;
          border_color.a *= dash_alpha(t, dash_period, dash_length, dash_velocity,
                                       antialias_threshold);
        }
      }
    }

    // Blend the border on top of the background and then linearly interpolate
    // between the two as we slide inside the background.
    float4 blended_border = over(background_color, border_color);
    color = mix(background_color, blended_border,
                saturate((antialias_threshold - inner_sdf) * aa_scale));
  }

  return color * float4(1.0, 1.0, 1.0, saturate((antialias_threshold - outer_sdf) * aa_scale));
}

// Returns the dash velocity of a corner given the dash velocity of the two
// sides, by returning the slower velocity (larger dashes).
//
// Since 0 is used for dash velocity when the border width is 0 (instead of
// +inf), this returns the other dash velocity in that case.
//
// An alternative to this might be to appropriately interpolate the dash
// velocity around the corner, but that seems overcomplicated.
float corner_dash_velocity(float dv1, float dv2) {
  if (dv1 == 0.0) {
    return dv2;
  } else if (dv2 == 0.0) {
    return dv1;
  } else {
    return min(dv1, dv2);
  }
}

// Returns alpha used to render antialiased dashes.
// `t` is within the dash when `fmod(t, period) < length`.
float dash_alpha(
    float t, float period, float length, float dash_velocity,
    float antialias_threshold) {
  float half_period = period / 2.0;
  float half_length = length / 2.0;
  // Value in [-half_period, half_period]
  // The dash is in [-half_length, half_length]
  float centered = fmod(t + half_period - half_length, period) - half_period;
  // Signed distance for the dash, negative values are inside the dash
  float signed_distance = abs(centered) - half_length;
  // Antialiased alpha based on the signed distance
  return saturate(antialias_threshold - signed_distance / dash_velocity);
}

// This approximates distance to the nearest point to a quarter ellipse in a way
// that is sufficient for anti-aliasing when the ellipse is not very eccentric.
// The components of `point` are expected to be positive.
//
// Negative on the outside and positive on the inside.
float quarter_ellipse_sdf(float2 point, float2 radii) {
  // Scale the space to treat the ellipse like a unit circle
  float2 circle_vec = point / radii;
  float unit_circle_sdf = length(circle_vec) - 1.0;
  // Approximate up-scaling of the length by using the average of the radii.
  //
  // TODO: A better solution would be to use the gradient of the implicit
  // function for an ellipse to approximate a scaling factor.
  return unit_circle_sdf * (radii.x + radii.y) * -0.5;
}

// loom: with where it is in its own plane, and how far it is inside the clip on the window
// when it's projected (the last four distances).
struct ShadowVertexOutput {
  float4 position [[position]];
  float4 color [[flat]];
  uint shadow_id [[flat]];
  float2 local_position;
  float clip_distance [[clip_distance]][8];
};

struct ShadowFragmentInput {
  float4 position [[position]];
  float4 color [[flat]];
  uint shadow_id [[flat]];
  float2 local_position;
};

vertex ShadowVertexOutput shadow_vertex(
    uint unit_vertex_id [[vertex_id]], uint shadow_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(ShadowInputIndex_Vertices)]],
    constant Shadow *shadows [[buffer(ShadowInputIndex_Shadows)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(ShadowInputIndex_ViewportSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  Shadow shadow = shadows[shadow_id];

  Bounds_ScaledPixels bounds;
  if (shadow.inset != 0u) {
    bounds = shadow.element_bounds;
  } else {
    // Leave room for the gaussian tail outside the shadow rect.
    float margin = 3. * shadow.blur_radius;
    bounds = shadow.bounds;
    bounds.origin.x -= margin;
    bounds.origin.y -= margin;
    bounds.size.width += 2. * margin;
    bounds.size.height += 2. * margin;
  }

  float4 device_position;
  float4 clip_distance;
  float4 projected_clip_distance = float4(1.);
  float2 local_position;
  if (shadow.projection.projected != 0u) {
    // loom: placed as a projected quad is.
    local_position = projected_corner(unit_vertex, bounds, shadow.projection);
    float3 shown = project_point(shadow.projection, local_position);
    device_position = to_device_position_projected(shown, viewport_size);
    clip_distance = distance_from_mask_projected(local_position, shadow.content_mask.bounds,
                                                 shadow.projection);
    projected_clip_distance =
        distance_from_clip_rect_projected(shown, shadow.projection.clip);
  } else {
    device_position = to_device_position(unit_vertex, bounds, viewport_size);
    clip_distance =
        distance_from_clip_rect(unit_vertex, bounds, shadow.content_mask.bounds);
    local_position = unit_vertex * float2(bounds.size.width, bounds.size.height) +
                     float2(bounds.origin.x, bounds.origin.y);
  }
  float4 color = hsla_to_rgba(shadow.color);

  ShadowVertexOutput output;
  output.position = device_position;
  output.color = color;
  output.shadow_id = shadow_id;
  output.local_position = local_position;
  for (int i = 0; i < 4; i++) {
    output.clip_distance[i] = clip_distance[i];
    output.clip_distance[i + 4] = projected_clip_distance[i];
  }
  return output;
}

// loom: a projected shadow shows only inside its clips, as a projected quad does.
float4 shadow_color(ShadowFragmentInput input, constant Shadow *shadows);

fragment float4 shadow_fragment(ShadowFragmentInput input [[stage_in]],
                                constant Shadow *shadows
                                [[buffer(ShadowInputIndex_Shadows)]]) {
  float scale = projected_scale(input.local_position);
  float4 color = shadow_color(input, shadows);
  Shadow shadow = shadows[input.shadow_id];
  if (shadow.projection.projected != 0u) {
    color.a *= projected_clips(shadow.projection, shadow.content_mask.bounds,
                               input.local_position, scale, input.position.xy);
  }
  return color;
}

float4 shadow_color(ShadowFragmentInput input, constant Shadow *shadows) {
  Shadow shadow = shadows[input.shadow_id];
  // loom: a projected shadow is drawn in its own plane, as a projected quad is.
  float measured_scale = projected_scale(input.local_position);
  bool projected = shadow.projection.projected != 0u;
  float2 position = projected ? input.local_position : input.position.xy;
  float aa_scale = projected ? measured_scale : 1.0;

  float2 origin = float2(shadow.bounds.origin.x, shadow.bounds.origin.y);
  float2 size = float2(shadow.bounds.size.width, shadow.bounds.size.height);
  float2 half_size = size / 2.;
  float2 center = origin + half_size;
  float2 point = position - center;
  float corner_radius;
  if (point.x < 0.) {
    if (point.y < 0.) {
      corner_radius = shadow.corner_radii.top_left;
    } else {
      corner_radius = shadow.corner_radii.bottom_left;
    }
  } else {
    if (point.y < 0.) {
      corner_radius = shadow.corner_radii.top_right;
    } else {
      corner_radius = shadow.corner_radii.bottom_right;
    }
  }

  float alpha;
  if (shadow.blur_radius == 0.) {
    float distance = quad_sdf(position, shadow.bounds, shadow.corner_radii);
    alpha = saturate(0.5 - distance * aa_scale);
  } else {
    // The signal is only non-zero in a limited range, so don't waste samples
    float low = point.y - half_size.y;
    float high = point.y + half_size.y;
    float start = clamp(-3. * shadow.blur_radius, low, high);
    float end = clamp(3. * shadow.blur_radius, low, high);

    // Accumulate samples (we can get away with surprisingly few samples)
    float step = (end - start) / 4.;
    float y = start + step * 0.5;
    alpha = 0.;
    for (int i = 0; i < 4; i++) {
      alpha += blur_along_x(point.x, point.y - y, shadow.blur_radius,
                            corner_radius, half_size) *
               gaussian(y, shadow.blur_radius) * step;
      y += step;
    }
  }

  if (shadow.inset != 0u) {
    // The inset shadow is the complement of the (blurred) hole rect, clipped to the element.
    // `saturate(0.5 - d)` gives a 1-pixel antialiased edge: d <= -0.5 -> 1, d >= 0.5 -> 0.
    alpha = 1. - alpha;
    float element_distance = quad_sdf(position, shadow.element_bounds,
                                      shadow.element_corner_radii);
    alpha *= saturate(0.5 - element_distance * aa_scale);
  }

  return input.color * float4(1., 1., 1., alpha);
}

// loom: with where it is in its own plane, and how far it is inside the clip on the window
// when it's projected (the last four distances).
struct UnderlineVertexOutput {
  float4 position [[position]];
  float4 color [[flat]];
  uint underline_id [[flat]];
  float2 local_position;
  float clip_distance [[clip_distance]][8];
};

struct UnderlineFragmentInput {
  float4 position [[position]];
  float4 color [[flat]];
  uint underline_id [[flat]];
  float2 local_position;
};

vertex UnderlineVertexOutput underline_vertex(
    uint unit_vertex_id [[vertex_id]], uint underline_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(UnderlineInputIndex_Vertices)]],
    constant Underline *underlines [[buffer(UnderlineInputIndex_Underlines)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(ShadowInputIndex_ViewportSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  Underline underline = underlines[underline_id];
  float4 device_position;
  float4 clip_distance;
  float4 projected_clip_distance = float4(1.);
  float2 local_position;
  if (underline.projection.projected != 0u) {
    // loom: placed as a projected quad is.
    local_position = projected_corner(unit_vertex, underline.bounds, underline.projection);
    float3 shown = project_point(underline.projection, local_position);
    device_position = to_device_position_projected(shown, viewport_size);
    clip_distance = distance_from_mask_projected(local_position, underline.content_mask.bounds,
                                                 underline.projection);
    projected_clip_distance =
        distance_from_clip_rect_projected(shown, underline.projection.clip);
  } else {
    device_position = to_device_position(unit_vertex, underline.bounds, viewport_size);
    clip_distance = distance_from_clip_rect(unit_vertex, underline.bounds,
                                            underline.content_mask.bounds);
    local_position =
        unit_vertex * float2(underline.bounds.size.width, underline.bounds.size.height) +
        float2(underline.bounds.origin.x, underline.bounds.origin.y);
  }
  float4 color = hsla_to_rgba(underline.color);
  UnderlineVertexOutput output;
  output.position = device_position;
  output.color = color;
  output.underline_id = underline_id;
  output.local_position = local_position;
  for (int i = 0; i < 4; i++) {
    output.clip_distance[i] = clip_distance[i];
    output.clip_distance[i + 4] = projected_clip_distance[i];
  }
  return output;
}

// loom: a projected underline shows only inside its clips, as a projected quad does.
float4 underline_color(UnderlineFragmentInput input, constant Underline *underlines);

fragment float4 underline_fragment(UnderlineFragmentInput input [[stage_in]],
                                   constant Underline *underlines
                                   [[buffer(UnderlineInputIndex_Underlines)]]) {
  float scale = projected_scale(input.local_position);
  float4 color = underline_color(input, underlines);
  Underline underline = underlines[input.underline_id];
  if (underline.projection.projected != 0u) {
    color.a *= projected_clips(underline.projection, underline.content_mask.bounds,
                               input.local_position, scale, input.position.xy);
  }
  return color;
}

float4 underline_color(UnderlineFragmentInput input, constant Underline *underlines) {
  const float WAVE_FREQUENCY = 2.0;
  const float WAVE_HEIGHT_RATIO = 0.8;

  Underline underline = underlines[input.underline_id];
  // loom: a projected underline is drawn in its own plane, as a projected quad is.
  float measured_scale = projected_scale(input.local_position);
  bool projected = underline.projection.projected != 0u;
  float2 position = projected ? input.local_position : input.position.xy;
  float aa_scale = projected ? measured_scale : 1.0;
  if (underline.wavy) {
    float half_thickness = underline.thickness * 0.5;
    float2 origin =
        float2(underline.bounds.origin.x, underline.bounds.origin.y);

    float2 st = ((position - origin) / underline.bounds.size.height) -
                float2(0., 0.5);
    float frequency = (M_PI_F * WAVE_FREQUENCY * underline.thickness) / underline.bounds.size.height;
    float amplitude = (underline.thickness * WAVE_HEIGHT_RATIO) / underline.bounds.size.height;

    float sine = sin(st.x * frequency) * amplitude;
    float dSine = cos(st.x * frequency) * amplitude * frequency;
    float distance = (st.y - sine) / sqrt(1. + dSine * dSine);
    float distance_in_pixels = distance * underline.bounds.size.height;
    float distance_from_top_border = distance_in_pixels - half_thickness;
    float distance_from_bottom_border = distance_in_pixels + half_thickness;
    float alpha = saturate(
        0.5 - max(-distance_from_bottom_border, distance_from_top_border) * aa_scale);
    return input.color * float4(1., 1., 1., alpha);
  } else if (projected) {
    // loom: a straight one projected has its edges smoothed, as a quad's are.
    Corners_ScaledPixels square = {0., 0., 0., 0.};
    float distance = quad_sdf(position, underline.bounds, square);
    return input.color * float4(1., 1., 1., saturate(0.5 - distance * aa_scale));
  } else {
    return input.color;
  }
}

// loom: with how far it is inside the clip on the window when it's projected, and for a
// projected one where it is in its own plane, the texels its tile may be sampled from, and
// where it is once moved by its transformation, where its content mask is.
struct MonochromeSpriteVertexOutput {
  float4 position [[position]];
  float2 tile_position;
  float4 color [[flat]];
  float4 clip_distance;
  float4 projected_clip_distance;
  uint sprite_id [[flat]];
  float2 local_position;
  float4 tile_clamp [[flat]];
  float2 mask_position;
};

struct MonochromeSpriteFragmentInput {
  float4 position [[position]];
  float2 tile_position;
  float4 color [[flat]];
  float4 clip_distance;
  float4 projected_clip_distance;
  uint sprite_id [[flat]];
  float2 local_position;
  float4 tile_clamp [[flat]];
  float2 mask_position;
};

vertex MonochromeSpriteVertexOutput monochrome_sprite_vertex(
    uint unit_vertex_id [[vertex_id]], uint sprite_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(SpriteInputIndex_Vertices)]],
    constant MonochromeSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(SpriteInputIndex_ViewportSize)]],
    constant Size_DevicePixels *atlas_size
    [[buffer(SpriteInputIndex_AtlasTextureSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  MonochromeSprite sprite = sprites[sprite_id];
  float2 bounds_origin = float2(sprite.bounds.origin.x, sprite.bounds.origin.y);
  float2 bounds_size = float2(sprite.bounds.size.width, sprite.bounds.size.height);
  float4 device_position;
  float4 clip_distance;
  float4 projected_clip_distance = float4(1.);
  float4 tile_clamp = float4(0., 0., 1., 1.);
  float2 mask_position = float2(0.);
  if (sprite.projection.projected != 0u) {
    // loom: moved by its transformation, then projected. A glyph's tile ends at its
    // outermost inked pixels, so its quad reaches a window's pixel past them, as a
    // projected image's does, and those pixels sample the tile's edge.
    float2 corner = transform_point(sprite.transformation,
                                    unit_vertex * bounds_size + bounds_origin);
    float margin = projected_margin(sprite.projection, corner);
    unit_vertex = (unit_vertex * (bounds_size + 2. * margin) - margin) / bounds_size;
    float2 transformed = transform_point(sprite.transformation,
                                         unit_vertex * bounds_size + bounds_origin);
    mask_position = transformed;
    float3 shown = project_point(sprite.projection, transformed);
    device_position = to_device_position_projected(shown, viewport_size);
    clip_distance = distance_from_mask_projected(transformed, sprite.content_mask.bounds,
                                                 sprite.projection);
    projected_clip_distance =
        distance_from_clip_rect_projected(shown, sprite.projection.clip);
    float2 atlas = float2((float)atlas_size->width, (float)atlas_size->height);
    float2 tile_origin =
        float2(sprite.tile.bounds.origin.x, sprite.tile.bounds.origin.y);
    float2 tile_size = max(
        float2(sprite.tile.bounds.size.width, sprite.tile.bounds.size.height),
        float2(1., 1.));
    tile_clamp = float4(tile_origin + 0.5, tile_origin + tile_size - 0.5) /
                 atlas.xyxy;
  } else {
    device_position = to_device_position_transformed(
        unit_vertex, sprite.bounds, sprite.transformation, viewport_size);
    clip_distance = distance_from_clip_rect_transformed(
        unit_vertex, sprite.bounds, sprite.content_mask.bounds, sprite.transformation);
  }
  float2 tile_position = to_tile_position(unit_vertex, sprite.tile, atlas_size);
  float4 color = hsla_to_rgba(sprite.color);
  return MonochromeSpriteVertexOutput{
      device_position,
      tile_position,
      color,
      clip_distance,
      projected_clip_distance,
      sprite_id,
      unit_vertex * bounds_size + bounds_origin,
      tile_clamp,
      mask_position};
}

fragment float4 monochrome_sprite_fragment(
    MonochromeSpriteFragmentInput input [[stage_in]],
    constant MonochromeSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
    texture2d<float> atlas_texture [[texture(SpriteInputIndex_AtlasTexture)]]) {
  // loom: measured before anything returns early, as derivatives need.
  float aa_scale = projected_scale(input.local_position);
  float mask_scale = projected_scale(input.mask_position);
  if (any(input.clip_distance < float4(0.0)) ||
      any(input.projected_clip_distance < float4(0.0))) {
    return float4(0.0);
  }

  constexpr sampler atlas_texture_sampler(mag_filter::linear,
                                          min_filter::linear);
  float4 sample = atlas_texture.sample(
      atlas_texture_sampler,
      clamp(input.tile_position, input.tile_clamp.xy, input.tile_clamp.zw));
  float4 color = input.color;
  color.a *= sample.a;
  MonochromeSprite sprite = sprites[input.sprite_id];
  if (sprite.projection.projected != 0u) {
    // loom: a projected glyph shows inside its bounds and its clips, its edges smoothed over
    // a window's pixel. One that isn't is drawn exactly as before.
    Corners_ScaledPixels square = {0., 0., 0., 0.};
    float distance = quad_sdf(input.local_position, sprite.bounds, square);
    color.a *= saturate(0.5 - distance * aa_scale) *
               projected_clips(sprite.projection, sprite.content_mask.bounds,
                               input.mask_position, mask_scale, input.position.xy);
  }
  return color;
}

// loom: the image's own position (before it's moved) for the rounded corners, and the
// texels its tile may be sampled from. And how far it is inside the clip on the window when
// it's projected (the last four distances).
struct PolychromeSpriteVertexOutput {
  float4 position [[position]];
  float2 tile_position;
  uint sprite_id [[flat]];
  float2 local_position;
  float4 tile_clamp [[flat]];
  // loom: where it is once moved by its transformation, where its content mask is.
  float2 mask_position;
  float clip_distance [[clip_distance]][8];
};

struct PolychromeSpriteFragmentInput {
  float4 position [[position]];
  float2 tile_position;
  uint sprite_id [[flat]];
  float2 local_position;
  float4 tile_clamp [[flat]];
  float2 mask_position;
};

// loom: whether a transformation moves anything.
bool is_transformed(TransformationMatrix transformation) {
  return transformation.rotation_scale[0][0] != 1. ||
         transformation.rotation_scale[0][1] != 0. ||
         transformation.rotation_scale[1][0] != 0. ||
         transformation.rotation_scale[1][1] != 1. ||
         transformation.translation[0] != 0. ||
         transformation.translation[1] != 0.;
}

vertex PolychromeSpriteVertexOutput polychrome_sprite_vertex(
    uint unit_vertex_id [[vertex_id]], uint sprite_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(SpriteInputIndex_Vertices)]],
    constant PolychromeSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(SpriteInputIndex_ViewportSize)]],
    constant Size_DevicePixels *atlas_size
    [[buffer(SpriteInputIndex_AtlasTextureSize)]]) {

  float2 unit_vertex = unit_vertices[unit_vertex_id];
  PolychromeSprite sprite = sprites[sprite_id];
  float2 bounds_origin = float2(sprite.bounds.origin.x, sprite.bounds.origin.y);
  float2 bounds_size = float2(sprite.bounds.size.width, sprite.bounds.size.height);
  bool projected = sprite.projection.projected != 0u;
  // loom: sampling stays inside the tile, which with no transformation it always is.
  float4 tile_clamp = float4(0., 0., 1., 1.);
  if (is_transformed(sprite.transformation) || projected) {
    // loom: a moved image's quad is a pixel larger each way in its own space, so its
    // edges are smoothed outside as well as inside. Those pixels sample the tile's edge.
    // A projected one's reaches a window's pixel past them, as a projected quad's does.
    float margin = 1.;
    if (projected) {
      float2 corner = transform_point(sprite.transformation,
                                      unit_vertex * bounds_size + bounds_origin);
      margin = projected_margin(sprite.projection, corner);
    }
    unit_vertex = (unit_vertex * (bounds_size + 2. * margin) - margin) / bounds_size;
    float2 atlas = float2((float)atlas_size->width, (float)atlas_size->height);
    float2 tile_origin =
        float2(sprite.tile.bounds.origin.x, sprite.tile.bounds.origin.y);
    float2 tile_size = max(
        float2(sprite.tile.bounds.size.width, sprite.tile.bounds.size.height),
        float2(1., 1.));
    tile_clamp = float4(tile_origin + 0.5, tile_origin + tile_size - 0.5) /
                 atlas.xyxy;
  }
  float4 device_position;
  float4 clip_distance;
  float4 projected_clip_distance = float4(1.);
  float2 mask_position = float2(0.);
  if (projected) {
    // loom: moved by its transformation, then projected.
    float2 transformed = transform_point(sprite.transformation,
                                         unit_vertex * bounds_size + bounds_origin);
    mask_position = transformed;
    float3 shown = project_point(sprite.projection, transformed);
    device_position = to_device_position_projected(shown, viewport_size);
    clip_distance = distance_from_mask_projected(transformed, sprite.content_mask.bounds,
                                                 sprite.projection);
    projected_clip_distance =
        distance_from_clip_rect_projected(shown, sprite.projection.clip);
  } else {
    // loom: positioned with the transformation, as a monochrome sprite is.
    device_position = to_device_position_transformed(
        unit_vertex, sprite.bounds, sprite.transformation, viewport_size);
    clip_distance = distance_from_clip_rect_transformed(
        unit_vertex, sprite.bounds, sprite.content_mask.bounds,
        sprite.transformation);
  }
  float2 tile_position = to_tile_position(unit_vertex, sprite.tile, atlas_size);
  PolychromeSpriteVertexOutput output;
  output.position = device_position;
  output.tile_position = tile_position;
  output.sprite_id = sprite_id;
  output.local_position = unit_vertex * bounds_size + bounds_origin;
  output.tile_clamp = tile_clamp;
  output.mask_position = mask_position;
  for (int i = 0; i < 4; i++) {
    output.clip_distance[i] = clip_distance[i];
    output.clip_distance[i + 4] = projected_clip_distance[i];
  }
  return output;
}

fragment float4 polychrome_sprite_fragment(
    PolychromeSpriteFragmentInput input [[stage_in]],
    constant PolychromeSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
    texture2d<float> atlas_texture [[texture(SpriteInputIndex_AtlasTexture)]]) {
  PolychromeSprite sprite = sprites[input.sprite_id];
  // loom: a projected image's edges are smoothed over a window's pixel, as a projected
  // quad's are, and it shows only inside its clips.
  float measured_scale = projected_scale(input.local_position);
  float mask_scale = projected_scale(input.mask_position);
  bool projected = sprite.projection.projected != 0u;
  float aa_scale = projected ? measured_scale : 1.0;
  constexpr sampler atlas_texture_sampler(mag_filter::linear,
                                          min_filter::linear);
  float4 sample = atlas_texture.sample(
      atlas_texture_sampler,
      clamp(input.tile_position, input.tile_clamp.xy, input.tile_clamp.zw));
  // loom: rounded in the image's own space, so the corners turn with it. An image that
  // isn't moved keeps the screen position, so it's drawn to the bit as before.
  float2 sdf_position = is_transformed(sprite.transformation) || projected
                            ? input.local_position
                            : input.position.xy;
  float distance =
      quad_sdf(sdf_position, sprite.bounds, sprite.corner_radii);

  float4 color = sample;
  if (sprite.grayscale) {
    float grayscale = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
    color.r = grayscale;
    color.g = grayscale;
    color.b = grayscale;
  }
  color.a *= sprite.opacity * saturate(0.5 - distance * aa_scale);
  if (projected) {
    color.a *= projected_clips(sprite.projection, sprite.content_mask.bounds,
                               input.mask_position, mask_scale, input.position.xy);
  }
  return color;
}

struct PathRasterizationVertexOutput {
  float4 position [[position]];
  float2 st_position;
  uint vertex_id [[flat]];
  float clip_rect_distance [[clip_distance]][4];
};

struct PathRasterizationFragmentInput {
  float4 position [[position]];
  float2 st_position;
  uint vertex_id [[flat]];
};

vertex PathRasterizationVertexOutput path_rasterization_vertex(
  uint vertex_id [[vertex_id]],
  constant PathRasterizationVertex *vertices [[buffer(PathRasterizationInputIndex_Vertices)]],
  constant Size_DevicePixels *atlas_size [[buffer(PathRasterizationInputIndex_ViewportSize)]]
) {
  PathRasterizationVertex v = vertices[vertex_id];
  float2 vertex_position = float2(v.xy_position.x, v.xy_position.y);
  float4 position = float4(
    vertex_position * float2(2. / atlas_size->width, -2. / atlas_size->height) + float2(-1., 1.),
    0.,
    1.
  );
  return PathRasterizationVertexOutput{
      position,
      float2(v.st_position.x, v.st_position.y),
      vertex_id,
      {
        v.xy_position.x - v.bounds.origin.x,
        v.bounds.origin.x + v.bounds.size.width - v.xy_position.x,
        v.xy_position.y - v.bounds.origin.y,
        v.bounds.origin.y + v.bounds.size.height - v.xy_position.y
      }
  };
}

fragment float4 path_rasterization_fragment(
  PathRasterizationFragmentInput input [[stage_in]],
  constant PathRasterizationVertex *vertices [[buffer(PathRasterizationInputIndex_Vertices)]]
) {
  float2 dx = dfdx(input.st_position);
  float2 dy = dfdy(input.st_position);

  PathRasterizationVertex v = vertices[input.vertex_id];
  PathPlane plane = v.plane;

  // loom: where the fragment is in the plane the path was laid out in, and how many of the
  // window's pixels one of that plane's covers there.
  ProjectiveTransform t = plane.inverse;
  float3 shown = float3(input.position.xy, 1.);
  float3 own = float3(dot(float3(t.m[0], t.m[1], t.m[2]), shown),
                      dot(float3(t.m[3], t.m[4], t.m[5]), shown),
                      dot(float3(t.m[6], t.m[7], t.m[8]), shown));
  float2 local = own.xy / max(own.z, 1e-6);
  float scale = projected_scale(local);
  bool projected = plane.projected != 0u;

  Background background = v.color;
  // loom: its gradient across its bounds in its own plane, so it turns with it.
  Bounds_ScaledPixels path_bounds = plane.bounds;
  float alpha;
  if (length(float2(dx.x, dy.x)) < 0.001) {
    alpha = 1.0;
  } else {
    float2 gradient = float2(
      (2. * input.st_position.x) * dx.x - dx.y,
      (2. * input.st_position.x) * dy.x - dy.y
    );
    float f = (input.st_position.x * input.st_position.x) - input.st_position.y;
    float distance = f / length(gradient);
    alpha = saturate(0.5 - distance);
  }
  // loom: inside a transform its content mask is in its own plane, smoothed, and so is the
  // clip in an outer transform's plane; one cut to rounded corners is cut there too.
  if (projected) {
    alpha *= mask_coverage(local, plane.mask, scale) *
             plane_clip_coverage(plane.outer, input.position.xy);
  }
  if (plane.rounded != 0u) {
    alpha *= saturate(0.5 - quad_sdf(local, plane.clip, plane.radii) * scale);
  }

  GradientColor gradient_color = prepare_fill_color(
    background.tag,
    background.color_space,
    background.solid,
    background.colors[0].color,
    background.colors[1].color
  );

  float4 color = fill_color(
    background,
    projected ? local : input.position.xy,
    path_bounds,
    gradient_color.solid,
    gradient_color.color0,
    gradient_color.color1
  );
  return float4(color.rgb * color.a * alpha, alpha * color.a);
}

struct PathSpriteVertexOutput {
  float4 position [[position]];
  float2 texture_coords;
};

vertex PathSpriteVertexOutput path_sprite_vertex(
  uint unit_vertex_id [[vertex_id]],
  uint sprite_id [[instance_id]],
  constant float2 *unit_vertices [[buffer(SpriteInputIndex_Vertices)]],
  constant PathSprite *sprites [[buffer(SpriteInputIndex_Sprites)]],
  constant Size_DevicePixels *viewport_size [[buffer(SpriteInputIndex_ViewportSize)]]
) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  PathSprite sprite = sprites[sprite_id];
  // Don't apply content mask because it was already accounted for when
  // rasterizing the path.
  float4 device_position =
      to_device_position(unit_vertex, sprite.bounds, viewport_size);

  float2 screen_position = float2(sprite.bounds.origin.x, sprite.bounds.origin.y) + unit_vertex * float2(sprite.bounds.size.width, sprite.bounds.size.height);
  float2 texture_coords = screen_position / float2(viewport_size->width, viewport_size->height);

  return PathSpriteVertexOutput{
    device_position,
    texture_coords
  };
}

fragment float4 path_sprite_fragment(
  PathSpriteVertexOutput input [[stage_in]],
  texture2d<float> intermediate_texture [[texture(SpriteInputIndex_AtlasTexture)]]
) {
  constexpr sampler intermediate_texture_sampler(mag_filter::linear, min_filter::linear);
  return intermediate_texture.sample(intermediate_texture_sampler, input.texture_coords);
}

// loom: with where it is in its own plane, which it is, and how far it is inside the clip on
// the window when it's projected (the last four distances).
struct SurfaceVertexOutput {
  float4 position [[position]];
  float2 texture_position;
  float2 local_position;
  uint surface_id [[flat]];
  float clip_distance [[clip_distance]][8];
};

struct SurfaceFragmentInput {
  float4 position [[position]];
  float2 texture_position;
  float2 local_position;
  uint surface_id [[flat]];
};

vertex SurfaceVertexOutput surface_vertex(
    uint unit_vertex_id [[vertex_id]], uint surface_id [[instance_id]],
    constant float2 *unit_vertices [[buffer(SurfaceInputIndex_Vertices)]],
    constant SurfaceBounds *surfaces [[buffer(SurfaceInputIndex_Surfaces)]],
    constant Size_DevicePixels *viewport_size
    [[buffer(SurfaceInputIndex_ViewportSize)]],
    constant Size_DevicePixels *texture_size
    [[buffer(SurfaceInputIndex_TextureSize)]]) {
  float2 unit_vertex = unit_vertices[unit_vertex_id];
  SurfaceBounds surface = surfaces[surface_id];
  float2 origin = float2(surface.bounds.origin.x, surface.bounds.origin.y);
  float2 size = float2(surface.bounds.size.width, surface.bounds.size.height);
  float4 device_position;
  float4 clip_distance;
  float4 projected_clip_distance = float4(1.);
  float2 local_position;
  if (surface.projection.projected != 0u) {
    // loom: placed as a projected quad is, its texture spread over its bounds in its own
    // plane, sampled at its edge past them.
    local_position = projected_corner(unit_vertex, surface.bounds, surface.projection);
    float3 shown = project_point(surface.projection, local_position);
    device_position = to_device_position_projected(shown, viewport_size);
    clip_distance = distance_from_mask_projected(local_position, surface.content_mask.bounds,
                                                 surface.projection);
    projected_clip_distance =
        distance_from_clip_rect_projected(shown, surface.projection.clip);
  } else {
    device_position = to_device_position(unit_vertex, surface.bounds, viewport_size);
    clip_distance = distance_from_clip_rect(unit_vertex, surface.bounds,
                                            surface.content_mask.bounds);
    local_position = unit_vertex * size + origin;
  }
  // We are going to copy the whole texture, so the texture position corresponds
  // to the current vertex of the unit triangle.
  float2 texture_position = (local_position - origin) / max(size, float2(1.));
  SurfaceVertexOutput output;
  output.position = device_position;
  output.texture_position = texture_position;
  output.local_position = local_position;
  output.surface_id = surface_id;
  for (int i = 0; i < 4; i++) {
    output.clip_distance[i] = clip_distance[i];
    output.clip_distance[i + 4] = projected_clip_distance[i];
  }
  return output;
}

fragment float4 surface_fragment(SurfaceFragmentInput input [[stage_in]],
                                 constant SurfaceBounds *surfaces
                                 [[buffer(SurfaceInputIndex_Surfaces)]],
                                 texture2d<float> y_texture
                                 [[texture(SurfaceInputIndex_YTexture)]],
                                 texture2d<float> cb_cr_texture
                                 [[texture(SurfaceInputIndex_CbCrTexture)]]) {
  // loom: measured before anything branches, as derivatives need.
  float scale = projected_scale(input.local_position);
  constexpr sampler texture_sampler(mag_filter::linear, min_filter::linear);
  const float4x4 ycbcrToRGBTransform =
      float4x4(float4(+1.0000f, +1.0000f, +1.0000f, +0.0000f),
               float4(+0.0000f, -0.3441f, +1.7720f, +0.0000f),
               float4(+1.4020f, -0.7141f, +0.0000f, +0.0000f),
               float4(-0.7010f, +0.5291f, -0.8860f, +1.0000f));
  float2 texture_position = saturate(input.texture_position);
  float4 ycbcr = float4(
      y_texture.sample(texture_sampler, texture_position).r,
      cb_cr_texture.sample(texture_sampler, texture_position).rg, 1.0);

  float4 color = ycbcrToRGBTransform * ycbcr;
  SurfaceBounds surface = surfaces[input.surface_id];
  if (surface.projection.projected != 0u) {
    // loom: a projected surface's edges are smoothed over a window's pixel, and it shows
    // only inside its clips, as a projected quad does.
    Corners_ScaledPixels square = {0., 0., 0., 0.};
    float distance = quad_sdf(input.local_position, surface.bounds, square);
    color.a = saturate(0.5 - distance * scale) *
              projected_clips(surface.projection, surface.content_mask.bounds,
                              input.local_position, scale, input.position.xy);
  }
  return color;
}

float4 hsla_to_rgba(Hsla hsla) {
  float h = hsla.h * 6.0; // Now, it's an angle but scaled in [0, 6) range
  float s = hsla.s;
  float l = hsla.l;
  float a = hsla.a;

  float c = (1.0 - fabs(2.0 * l - 1.0)) * s;
  float x = c * (1.0 - fabs(fmod(h, 2.0) - 1.0));
  float m = l - c / 2.0;

  float r = 0.0;
  float g = 0.0;
  float b = 0.0;

  if (h >= 0.0 && h < 1.0) {
    r = c;
    g = x;
    b = 0.0;
  } else if (h >= 1.0 && h < 2.0) {
    r = x;
    g = c;
    b = 0.0;
  } else if (h >= 2.0 && h < 3.0) {
    r = 0.0;
    g = c;
    b = x;
  } else if (h >= 3.0 && h < 4.0) {
    r = 0.0;
    g = x;
    b = c;
  } else if (h >= 4.0 && h < 5.0) {
    r = x;
    g = 0.0;
    b = c;
  } else {
    r = c;
    g = 0.0;
    b = x;
  }

  float4 rgba;
  rgba.x = (r + m);
  rgba.y = (g + m);
  rgba.z = (b + m);
  rgba.w = a;
  return rgba;
}

float3 srgb_to_linear(float3 color) {
  return pow(color, float3(2.2));
}

float3 linear_to_srgb(float3 color) {
  return pow(color, float3(1.0 / 2.2));
}

// Converts a sRGB color to the Oklab color space.
// Reference: https://bottosson.github.io/posts/oklab/#converting-from-linear-srgb-to-oklab
float4 srgb_to_oklab(float4 color) {
  // Convert non-linear sRGB to linear sRGB
  color = float4(srgb_to_linear(color.rgb), color.a);

  float l = 0.4122214708 * color.r + 0.5363325363 * color.g + 0.0514459929 * color.b;
  float m = 0.2119034982 * color.r + 0.6806995451 * color.g + 0.1073969566 * color.b;
  float s = 0.0883024619 * color.r + 0.2817188376 * color.g + 0.6299787005 * color.b;

  float l_ = pow(l, 1.0/3.0);
  float m_ = pow(m, 1.0/3.0);
  float s_ = pow(s, 1.0/3.0);

  return float4(
   	0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
   	1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
   	0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
   	color.a
  );
}

// Converts an Oklab color to the sRGB color space.
float4 oklab_to_srgb(float4 color) {
  float l_ = color.r + 0.3963377774 * color.g + 0.2158037573 * color.b;
  float m_ = color.r - 0.1055613458 * color.g - 0.0638541728 * color.b;
  float s_ = color.r - 0.0894841775 * color.g - 1.2914855480 * color.b;

  float l = l_ * l_ * l_;
  float m = m_ * m_ * m_;
  float s = s_ * s_ * s_;

  float3 linear_rgb = float3(
   	4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
   	-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
   	-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s
  );

  // Convert linear sRGB to non-linear sRGB
  return float4(linear_to_srgb(linear_rgb), color.a);
}

float4 to_device_position(float2 unit_vertex, Bounds_ScaledPixels bounds,
                          constant Size_DevicePixels *input_viewport_size) {
  float2 position =
      unit_vertex * float2(bounds.size.width, bounds.size.height) +
      float2(bounds.origin.x, bounds.origin.y);
  float2 viewport_size = float2((float)input_viewport_size->width,
                                (float)input_viewport_size->height);
  float2 device_position =
      position / viewport_size * float2(2., -2.) + float2(-1., 1.);
  return float4(device_position, 0., 1.);
}

float4 to_device_position_transformed(float2 unit_vertex, Bounds_ScaledPixels bounds,
                          TransformationMatrix transformation,
                          constant Size_DevicePixels *input_viewport_size) {
  float2 position =
      unit_vertex * float2(bounds.size.width, bounds.size.height) +
      float2(bounds.origin.x, bounds.origin.y);

  // Apply the transformation matrix to the position via matrix multiplication.
  float2 transformed_position = float2(0, 0);
  transformed_position[0] = position[0] * transformation.rotation_scale[0][0] + position[1] * transformation.rotation_scale[0][1];
  transformed_position[1] = position[0] * transformation.rotation_scale[1][0] + position[1] * transformation.rotation_scale[1][1];

  // Add in the translation component of the transformation matrix.
  transformed_position[0] += transformation.translation[0];
  transformed_position[1] += transformation.translation[1];

  float2 viewport_size = float2((float)input_viewport_size->width,
                                (float)input_viewport_size->height);
  float2 device_position =
      transformed_position / viewport_size * float2(2., -2.) + float2(-1., 1.);
  return float4(device_position, 0., 1.);
}


float2 to_tile_position(float2 unit_vertex, AtlasTile tile,
                        constant Size_DevicePixels *atlas_size) {
  float2 tile_origin = float2(tile.bounds.origin.x, tile.bounds.origin.y);
  float2 tile_size = float2(tile.bounds.size.width, tile.bounds.size.height);
  return (tile_origin + unit_vertex * tile_size) /
         float2((float)atlas_size->width, (float)atlas_size->height);
}

// Selects corner radius based on quadrant.
float pick_corner_radius(float2 center_to_point, Corners_ScaledPixels corner_radii) {
  if (center_to_point.x < 0.) {
    if (center_to_point.y < 0.) {
      return corner_radii.top_left;
    } else {
      return corner_radii.bottom_left;
    }
  } else {
    if (center_to_point.y < 0.) {
      return corner_radii.top_right;
    } else {
      return corner_radii.bottom_right;
    }
  }
}

// Signed distance of the point to the quad's border - positive outside the
// border, and negative inside.
float quad_sdf(float2 point, Bounds_ScaledPixels bounds,
               Corners_ScaledPixels corner_radii) {
    float2 half_size = float2(bounds.size.width, bounds.size.height) / 2.0;
    float2 center = float2(bounds.origin.x, bounds.origin.y) + half_size;
    float2 center_to_point = point - center;
    float corner_radius = pick_corner_radius(center_to_point, corner_radii);
    float2 corner_to_point = fabs(center_to_point) - half_size;
    float2 corner_center_to_point = corner_to_point + corner_radius;
    return quad_sdf_impl(corner_center_to_point, corner_radius);
}

// Implementation of quad signed distance field
float quad_sdf_impl(float2 corner_center_to_point, float corner_radius) {
    if (corner_radius == 0.0) {
        // Fast path for unrounded corners
        return max(corner_center_to_point.x, corner_center_to_point.y);
    } else {
        // Signed distance of the point from a quad that is inset by corner_radius
        // It is negative inside this quad, and positive outside
        float signed_distance_to_inset_quad =
            // 0 inside the inset quad, and positive outside
            length(max(float2(0.0), corner_center_to_point)) +
            // 0 outside the inset quad, and negative inside
            min(0.0, max(corner_center_to_point.x, corner_center_to_point.y));

        return signed_distance_to_inset_quad - corner_radius;
    }
}

// A standard gaussian function, used for weighting samples
float gaussian(float x, float sigma) {
  return exp(-(x * x) / (2. * sigma * sigma)) / (sqrt(2. * M_PI_F) * sigma);
}

// This approximates the error function, needed for the gaussian integral
float2 erf(float2 x) {
  float2 s = sign(x);
  float2 a = abs(x);
  float2 r1 = 1. + (0.278393 + (0.230389 + (0.000972 + 0.078108 * a) * a) * a) * a;
  float2 r2 = r1 * r1;
  return s - s / (r2 * r2);
}

float blur_along_x(float x, float y, float sigma, float corner,
                   float2 half_size) {
  float delta = min(half_size.y - corner - abs(y), 0.);
  float curved =
      half_size.x - corner + sqrt(max(0., corner * corner - delta * delta));
  float2 integral =
      0.5 + 0.5 * erf((x + float2(-curved, curved)) * (sqrt(0.5) / sigma));
  return integral.y - integral.x;
}

float4 distance_from_clip_rect(float2 unit_vertex, Bounds_ScaledPixels bounds,
                               Bounds_ScaledPixels clip_bounds) {
  float2 position =
      unit_vertex * float2(bounds.size.width, bounds.size.height) +
      float2(bounds.origin.x, bounds.origin.y);
  return float4(position.x - clip_bounds.origin.x,
                clip_bounds.origin.x + clip_bounds.size.width - position.x,
                position.y - clip_bounds.origin.y,
                clip_bounds.origin.y + clip_bounds.size.height - position.y);
}

float4 distance_from_clip_rect_transformed(float2 unit_vertex, Bounds_ScaledPixels bounds,
                               Bounds_ScaledPixels clip_bounds, TransformationMatrix transformation) {
  float2 position =
      unit_vertex * float2(bounds.size.width, bounds.size.height) +
      float2(bounds.origin.x, bounds.origin.y);
  float2 transformed_position = float2(0, 0);
  transformed_position[0] = position[0] * transformation.rotation_scale[0][0] + position[1] * transformation.rotation_scale[0][1];
  transformed_position[1] = position[0] * transformation.rotation_scale[1][0] + position[1] * transformation.rotation_scale[1][1];
  transformed_position[0] += transformation.translation[0];
  transformed_position[1] += transformation.translation[1];

  return float4(transformed_position.x - clip_bounds.origin.x,
                clip_bounds.origin.x + clip_bounds.size.width - transformed_position.x,
                transformed_position.y - clip_bounds.origin.y,
                clip_bounds.origin.y + clip_bounds.size.height - transformed_position.y);
}

// loom: `position` moved by `transformation`, as `to_device_position_transformed` moves it.
float2 transform_point(TransformationMatrix transformation, float2 position) {
  return float2(position[0] * transformation.rotation_scale[0][0] +
                    position[1] * transformation.rotation_scale[0][1] +
                    transformation.translation[0],
                position[0] * transformation.rotation_scale[1][0] +
                    position[1] * transformation.rotation_scale[1][1] +
                    transformation.translation[1]);
}

// loom: a point of a primitive's plane as it shows on the window, as (x, y, w) before
// dividing by w. The projection's matrix is stored row by row.
float3 project_point(Projection projection, float2 position) {
  float3 p = float3(position, 1.);
  float3 r0 = float3(projection.transform.m[0], projection.transform.m[1],
                     projection.transform.m[2]);
  float3 r1 = float3(projection.transform.m[3], projection.transform.m[4],
                     projection.transform.m[5]);
  float3 r2 = float3(projection.transform.m[6], projection.transform.m[7],
                     projection.transform.m[8]);
  return float3(dot(r0, p), dot(r1, p), dot(r2, p));
}

// loom: a projected point in clip space. Its w is kept, so what's drawn between the corners
// is interpolated in the primitive's own plane, as perspective needs.
float4 to_device_position_projected(float3 shown,
                                    constant Size_DevicePixels *input_viewport_size) {
  float2 viewport_size = float2((float)input_viewport_size->width,
                                (float)input_viewport_size->height);
  return float4(shown.xy / viewport_size * float2(2., -2.) + float2(-1., 1.) * shown.z, 0.,
                shown.z);
}

// loom: how far a point of a primitive's own plane is inside `clip_bounds`, each way.
float4 distance_from_clip_rect_local(float2 position, Bounds_ScaledPixels clip_bounds) {
  return float4(position.x - clip_bounds.origin.x,
                clip_bounds.origin.x + clip_bounds.size.width - position.x,
                position.y - clip_bounds.origin.y,
                clip_bounds.origin.y + clip_bounds.size.height - position.y);
}

// loom: how far a projected point is inside `clip_bounds` on the window, each way, times its
// w, which keeps the sign and interpolates in clip space as the rasteriser needs.
float4 distance_from_clip_rect_projected(float3 shown, Bounds_ScaledPixels clip_bounds) {
  float2 origin = float2(clip_bounds.origin.x, clip_bounds.origin.y);
  float2 far = origin + float2(clip_bounds.size.width, clip_bounds.size.height);
  float2 tl = shown.xy - origin * shown.z;
  float2 br = far * shown.z - shown.xy;
  return float4(tl.x, br.x, tl.y, br.y);
}

// loom: how many of the window's pixels one of the plane's covers across at `position`.
float projected_scale_at(Projection projection, float2 position) {
  float3 shown = project_point(projection, position);
  if (shown.z <= 0.) {
    return 1.;
  }
  float2 screen = shown.xy / shown.z;
  ProjectiveTransform t = projection.transform;
  float2 dx = (float2(t.m[0], t.m[3]) - screen * t.m[6]) / shown.z;
  float2 dy = (float2(t.m[1], t.m[4]) - screen * t.m[7]) / shown.z;
  return sqrt(abs(dx.x * dy.y - dx.y * dy.x));
}

// loom: how far a projected primitive's quad reaches past its bounds at a corner, in its own
// pixels, so the smoothing outside its edges shows: a window's pixel, and at least one of
// its own.
float projected_margin(Projection projection, float2 corner) {
  return clamp(1. / max(projected_scale_at(projection, corner), 0.001), 1., 32.);
}

// loom: a corner of a projected primitive's quad, in its own plane.
float2 projected_corner(float2 unit_vertex, Bounds_ScaledPixels bounds,
                        Projection projection) {
  float2 corner = unit_vertex * float2(bounds.size.width, bounds.size.height) +
                  float2(bounds.origin.x, bounds.origin.y);
  return corner + (unit_vertex * 2. - 1.) * projected_margin(projection, corner);
}

// loom: how many of the window's pixels one of the plane's covers across where `position`, a
// point of the plane interpolated across the primitive, is drawn. Distances measured in the
// plane are multiplied by it to smooth edges over a window's pixel.
float projected_scale(float2 position) {
  float2 dx = dfdx(position);
  float2 dy = dfdy(position);
  float area = abs(dx.x * dy.y - dx.y * dy.x);
  return area > 0. ? rsqrt(area) : 1.;
}

// loom: how much of a point of a plane `mask` lets show, its edges smoothed over a window's
// pixel, `scale` being how many of those one of the plane's covers.
float mask_coverage(float2 position, Bounds_ScaledPixels mask, float scale) {
  float2 origin = float2(mask.origin.x, mask.origin.y);
  float2 tl = position - origin;
  float2 br = origin + float2(mask.size.width, mask.size.height) - position;
  float inside = min(min(tl.x, tl.y), min(br.x, br.y));
  return saturate(inside * scale + 0.5);
}

// loom: how much of the window's pixel at `position`, in scaled pixels, a clip in another
// plane (`PlaneClip` in GPUI's scene.rs) lets show. Its scale there is worked out from its
// matrix, without derivatives. One that doesn't clip lets everything show.
float plane_clip_coverage(PlaneClip clip, float2 position) {
  if (clip.clipped == 0u) {
    return 1.;
  }
  ProjectiveTransform t = clip.inverse;
  float3 p = float3(position, 1.);
  float3 q = float3(dot(float3(t.m[0], t.m[1], t.m[2]), p),
                    dot(float3(t.m[3], t.m[4], t.m[5]), p),
                    dot(float3(t.m[6], t.m[7], t.m[8]), p));
  if (q.z <= 0.) {
    return 0.;
  }
  float2 at = q.xy / q.z;
  float2 dx = (float2(t.m[0], t.m[3]) - at * t.m[6]) / q.z;
  float2 dy = (float2(t.m[1], t.m[4]) - at * t.m[7]) / q.z;
  float area = abs(dx.x * dy.y - dx.y * dy.x);
  return mask_coverage(at, clip.bounds, area > 0. ? rsqrt(area) : 1.);
}

// loom: how much of a projected primitive its clips let show where its fragment at `window`
// is `local` in its own plane: its content mask there, its edges smoothed, and the clip in an
// outer transform's plane.
float projected_clips(Projection projection, Bounds_ScaledPixels content_mask, float2 local,
                      float scale, float2 window) {
  return mask_coverage(local, content_mask, scale) *
         plane_clip_coverage(projection.outer, window);
}

// loom: how far inside a projected primitive's content mask a point of its own plane is,
// each way, and a window's pixel more, so the mask's smoothed edges aren't cut by the clip.
float4 distance_from_mask_projected(float2 position, Bounds_ScaledPixels mask,
                                    Projection projection) {
  return distance_from_clip_rect_local(position, mask) + projected_margin(projection, position);
}

float4 over(float4 below, float4 above) {
  float4 result;
  float alpha = above.a + below.a * (1.0 - above.a);
  result.rgb =
      (above.rgb * above.a + below.rgb * below.a * (1.0 - above.a)) / alpha;
  result.a = alpha;
  return result;
}

GradientColor prepare_fill_color(uint tag, uint color_space, Hsla solid,
                                     Hsla color0, Hsla color1) {
  GradientColor out;
  if (tag == 0 || tag == 2 || tag == 3) {
    out.solid = hsla_to_rgba(solid);
  } else if (tag == 1) {
    out.color0 = hsla_to_rgba(color0);
    out.color1 = hsla_to_rgba(color1);

    // Prepare color space in vertex for avoid conversion
    // in fragment shader for performance reasons
    if (color_space == 1) {
      // Oklab
      out.color0 = srgb_to_oklab(out.color0);
      out.color1 = srgb_to_oklab(out.color1);
    }
  }

  return out;
}

float2x2 rotate2d(float angle) {
    float s = sin(angle);
    float c = cos(angle);
    return float2x2(c, -s, s, c);
}

float4 fill_color(Background background,
                      float2 position,
                      Bounds_ScaledPixels bounds,
                      float4 solid_color, float4 color0, float4 color1) {
  float4 color;

  switch (background.tag) {
    case 0:
      color = solid_color;
      break;
    case 1: {
      // -90 degrees to match the CSS gradient angle.
      float gradient_angle = background.gradient_angle_or_pattern_height;
      float radians = (fmod(gradient_angle, 360.0) - 90.0) * (M_PI_F / 180.0);
      float2 direction = float2(cos(radians), sin(radians));

      // Expand the short side to be the same as the long side
      if (bounds.size.width > bounds.size.height) {
          direction.y *= bounds.size.height / bounds.size.width;
      } else {
          direction.x *=  bounds.size.width / bounds.size.height;
      }

      // Get the t value for the linear gradient with the color stop percentages.
      float2 half_size = float2(bounds.size.width, bounds.size.height) / 2.;
      float2 center = float2(bounds.origin.x, bounds.origin.y) + half_size;
      float2 center_to_point = position - center;
      float t = dot(center_to_point, direction) / length(direction);
      // Check the direction to determine whether to use x or y
      if (abs(direction.x) > abs(direction.y)) {
          t = (t + half_size.x) / bounds.size.width;
      } else {
          t = (t + half_size.y) / bounds.size.height;
      }

      // Adjust t based on the stop percentages
      t = (t - background.colors[0].percentage)
        / (background.colors[1].percentage
        - background.colors[0].percentage);
      t = clamp(t, 0.0, 1.0);

      switch (background.color_space) {
        case 0:
          color = mix(color0, color1, t);
          break;
        case 1: {
          float4 oklab_color = mix(color0, color1, t);
          color = oklab_to_srgb(oklab_color);
          break;
        }
      }

      // Dither to reduce banding in gradients (especially dark/alpha).
      // Triangular-distributed noise breaks up 8-bit quantization steps.
      // ±2/255 for RGB (enough for dark-on-dark compositing),
      // ±3/255 for alpha (needs more because alpha × dark color = tiny steps).
      {
        float2 seed = position * 0.6180339887; // golden ratio spread
        float r1 = fract(sin(dot(seed, float2(12.9898, 78.233))) * 43758.5453);
        float r2 = fract(sin(dot(seed, float2(39.3460, 11.135))) * 24634.6345);
        float tri = r1 + r2 - 1.0; // triangular PDF, range [-1, +1]
        color.rgb += tri * 2.0 / 255.0;
        color.a   += tri * 3.0 / 255.0;
      }

      break;
    }
    case 2: {
        float gradient_angle_or_pattern_height = background.gradient_angle_or_pattern_height;
        float pattern_width = (gradient_angle_or_pattern_height / 65535.0f) / 255.0f;
        float pattern_interval = fmod(gradient_angle_or_pattern_height, 65535.0f) / 255.0f;
        float pattern_height = pattern_width + pattern_interval;
        float stripe_angle = M_PI_F / 4.0;
        float pattern_period = pattern_height * sin(stripe_angle);
        float2x2 rotation = rotate2d(stripe_angle);
        float2 relative_position = position - float2(bounds.origin.x, bounds.origin.y);
        float2 rotated_point = rotation * relative_position;
        float pattern = fmod(rotated_point.x, pattern_period);
        float distance = min(pattern, pattern_period - pattern) - pattern_period * (pattern_width / pattern_height) /  2.0f;
        color = solid_color;
        color.a *= saturate(0.5 - distance);
        break;
    }
    case 3: {
        // checkerboard
        float size = background.gradient_angle_or_pattern_height;
        float2 relative_position = position - float2(bounds.origin.x, bounds.origin.y);

        float x_index = floor(relative_position.x / size);
        float y_index = floor(relative_position.y / size);
        float should_be_colored = fmod(x_index + y_index, 2.0);

        color = solid_color;
        color.a *= saturate(should_be_colored);
        break;
    }
  }

  return color;
}
