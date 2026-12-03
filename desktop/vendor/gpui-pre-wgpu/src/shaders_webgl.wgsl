@group(1) @binding(0) var t_instances: texture_2d<u32>;

// Each texel of `t_instances` packs four 32-bit words of instance data. Most
// records are read strictly front to back through a cursor that keeps the
// most recently fetched texel and only touches the texture again when the next
// word crosses a texel boundary. This fetches each texel exactly once per
// record load instead of once per word. The `read_*` functions must therefore
// consume their words in struct declaration order; skipping or re-reading words
// would still return correct data (the cursor re-fetches whenever the texel
// index changes) but would forfeit the single-fetch-per-texel guarantee.
struct InstanceCursor {
    word_index: u32,
    texel_index: u32,
    texel: vec4<u32>,
    width: u32,
}

fn fetch_instance_texel(texel_index: u32, width: u32) -> vec4<u32> {
    let coordinate = vec2<i32>(
        i32(texel_index % width),
        i32(texel_index / width),
    );
    return textureLoad(t_instances, coordinate, 0);
}

fn instance_cursor(word_index: u32) -> InstanceCursor {
    let width = textureDimensions(t_instances).x;
    let texel_index = word_index / 4u;
    return InstanceCursor(
        word_index,
        texel_index,
        fetch_instance_texel(texel_index, width),
        width,
    );
}

fn read_word(cursor: ptr<function, InstanceCursor>) -> u32 {
    let word_index = (*cursor).word_index;
    let texel_index = word_index / 4u;
    if texel_index != (*cursor).texel_index {
        (*cursor).texel = fetch_instance_texel(texel_index, (*cursor).width);
        (*cursor).texel_index = texel_index;
    }
    (*cursor).word_index = word_index + 1u;
    return (*cursor).texel[word_index % 4u];
}

fn read_f32(cursor: ptr<function, InstanceCursor>) -> f32 {
    return bitcast<f32>(read_word(cursor));
}

fn read_i32(cursor: ptr<function, InstanceCursor>) -> i32 {
    return bitcast<i32>(read_word(cursor));
}

fn read_vec2_f32(cursor: ptr<function, InstanceCursor>) -> vec2<f32> {
    return vec2<f32>(read_f32(cursor), read_f32(cursor));
}

fn read_vec2_i32(cursor: ptr<function, InstanceCursor>) -> vec2<i32> {
    return vec2<i32>(read_i32(cursor), read_i32(cursor));
}

fn read_hsla(cursor: ptr<function, InstanceCursor>) -> Hsla {
    return Hsla(
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
    );
}

fn read_bounds(cursor: ptr<function, InstanceCursor>) -> Bounds {
    return Bounds(read_vec2_f32(cursor), read_vec2_f32(cursor));
}

fn read_corners(cursor: ptr<function, InstanceCursor>) -> Corners {
    return Corners(
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
    );
}

fn read_edges(cursor: ptr<function, InstanceCursor>) -> Edges {
    return Edges(
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
    );
}

fn read_color_stop(cursor: ptr<function, InstanceCursor>) -> LinearColorStop {
    return LinearColorStop(read_hsla(cursor), read_f32(cursor));
}

fn read_background(cursor: ptr<function, InstanceCursor>) -> Background {
    return Background(
        read_word(cursor),
        read_word(cursor),
        read_hsla(cursor),
        read_f32(cursor),
        array<LinearColorStop, 2>(
            read_color_stop(cursor),
            read_color_stop(cursor),
        ),
        read_word(cursor),
    );
}

fn read_atlas_tile(cursor: ptr<function, InstanceCursor>) -> AtlasTile {
    return AtlasTile(
        AtlasTextureId(
            read_word(cursor),
            read_word(cursor),
        ),
        read_word(cursor),
        read_word(cursor),
        AtlasBounds(
            read_vec2_i32(cursor),
            read_vec2_i32(cursor),
        ),
    );
}

fn read_transformation(cursor: ptr<function, InstanceCursor>) -> TransformationMatrix {
    return TransformationMatrix(
        mat2x2<f32>(
            read_vec2_f32(cursor),
            read_vec2_f32(cursor),
        ),
        read_vec2_f32(cursor),
    );
}

// loom: a 3 × 3 matrix, nine words.
fn read_matrix(cursor: ptr<function, InstanceCursor>) -> array<f32, 9> {
    return array<f32, 9>(
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
        read_f32(cursor),
    );
}

// loom: a `PlaneClip`, 16 words.
fn read_plane_clip(cursor: ptr<function, InstanceCursor>) -> PlaneClip {
    return PlaneClip(
        read_matrix(cursor),
        read_word(cursor),
        read_word(cursor),
        read_word(cursor),
        read_bounds(cursor),
    );
}

// loom: a `Projection`, 32 words, the last 16 its clip in an outer transform's plane.
fn read_projection(cursor: ptr<function, InstanceCursor>) -> Projection {
    return Projection(
        read_matrix(cursor),
        read_word(cursor),
        read_word(cursor),
        read_word(cursor),
        read_bounds(cursor),
        read_plane_clip(cursor),
    );
}

// loom: a `PathPlane`, 44 words.
fn read_path_plane(cursor: ptr<function, InstanceCursor>) -> PathPlane {
    return PathPlane(
        read_matrix(cursor),
        read_word(cursor),
        read_word(cursor),
        read_word(cursor),
        read_bounds(cursor),
        read_bounds(cursor),
        read_bounds(cursor),
        read_corners(cursor),
        read_plane_clip(cursor),
    );
}

// loom: a matrix and the three words after it, from the three texels they fill.
fn matrix_of_texels(texel0: vec4<u32>, texel1: vec4<u32>, texel2: vec4<u32>) -> array<f32, 9> {
    let values0 = bitcast<vec4<f32>>(texel0);
    let values1 = bitcast<vec4<f32>>(texel1);
    let values2 = bitcast<vec4<f32>>(texel2);
    return array<f32, 9>(
        values0.x, values0.y, values0.z, values0.w,
        values1.x, values1.y, values1.z, values1.w,
        values2.x,
    );
}

// loom: a `Projection` from the eight texels it fills, the last four its outer clip.
fn projection_of_texels(texel0: vec4<u32>, texel1: vec4<u32>, texel2: vec4<u32>, texel3: vec4<u32>,
                        texel4: vec4<u32>, texel5: vec4<u32>, texel6: vec4<u32>, texel7: vec4<u32>) -> Projection {
    let values3 = bitcast<vec4<f32>>(texel3);
    let values7 = bitcast<vec4<f32>>(texel7);
    return Projection(
        matrix_of_texels(texel0, texel1, texel2),
        texel2.y,
        texel2.z,
        texel2.w,
        Bounds(values3.xy, values3.zw),
        PlaneClip(
            matrix_of_texels(texel4, texel5, texel6),
            texel6.y,
            texel6.z,
            texel6.w,
            Bounds(values7.xy, values7.zw),
        ),
    );
}

fn load_quad(instance_id: u32) -> Quad {
    // Keep this fixed-layout decoder explicit. Some WebGL shader compilers fail
    // to optimize the cursor's branches and dynamic vector indexing for quads.
    // loom: 18 texels, the last eight its projection.
    let first_texel_index = instance_id * 18u;
    let width = textureDimensions(t_instances).x;
    let texel0 = fetch_instance_texel(first_texel_index, width);
    let texel1 = fetch_instance_texel(first_texel_index + 1u, width);
    let texel2 = fetch_instance_texel(first_texel_index + 2u, width);
    let texel3 = fetch_instance_texel(first_texel_index + 3u, width);
    let texel4 = fetch_instance_texel(first_texel_index + 4u, width);
    let texel5 = fetch_instance_texel(first_texel_index + 5u, width);
    let texel6 = fetch_instance_texel(first_texel_index + 6u, width);
    let texel7 = fetch_instance_texel(first_texel_index + 7u, width);
    let texel8 = fetch_instance_texel(first_texel_index + 8u, width);
    let texel9 = fetch_instance_texel(first_texel_index + 9u, width);
    let texel10 = fetch_instance_texel(first_texel_index + 10u, width);
    let texel11 = fetch_instance_texel(first_texel_index + 11u, width);
    let texel12 = fetch_instance_texel(first_texel_index + 12u, width);
    let texel13 = fetch_instance_texel(first_texel_index + 13u, width);
    let texel14 = fetch_instance_texel(first_texel_index + 14u, width);
    let texel15 = fetch_instance_texel(first_texel_index + 15u, width);
    let texel16 = fetch_instance_texel(first_texel_index + 16u, width);
    let texel17 = fetch_instance_texel(first_texel_index + 17u, width);

    let values0 = bitcast<vec4<f32>>(texel0);
    let values1 = bitcast<vec4<f32>>(texel1);
    let values2 = bitcast<vec4<f32>>(texel2);
    let values3 = bitcast<vec4<f32>>(texel3);
    let values4 = bitcast<vec4<f32>>(texel4);
    let values5 = bitcast<vec4<f32>>(texel5);
    let values6 = bitcast<vec4<f32>>(texel6);
    let values7 = bitcast<vec4<f32>>(texel7);
    let values8 = bitcast<vec4<f32>>(texel8);
    let values9 = bitcast<vec4<f32>>(texel9);

    return Quad(
        texel0.x,
        texel0.y,
        Bounds(values0.zw, values1.xy),
        Bounds(values1.zw, values2.xy),
        Background(
            texel2.z,
            texel2.w,
            Hsla(values3.x, values3.y, values3.z, values3.w),
            values4.x,
            array<LinearColorStop, 2>(
                LinearColorStop(
                    Hsla(values4.y, values4.z, values4.w, values5.x),
                    values5.y,
                ),
                LinearColorStop(
                    Hsla(values5.z, values5.w, values6.x, values6.y),
                    values6.z,
                ),
            ),
            texel6.w,
        ),
        Hsla(values7.x, values7.y, values7.z, values7.w),
        Corners(values8.x, values8.y, values8.z, values8.w),
        Edges(values9.x, values9.y, values9.z, values9.w),
        projection_of_texels(texel10, texel11, texel12, texel13, texel14, texel15, texel16, texel17),
    );
}

fn load_shadow(instance_id: u32) -> Shadow {
    // loom: 60 words, the last 32 its projection.
    var cursor = instance_cursor(instance_id * 60u);
    return Shadow(
        read_word(&cursor),
        read_f32(&cursor),
        read_bounds(&cursor),
        read_corners(&cursor),
        read_bounds(&cursor),
        read_hsla(&cursor),
        read_bounds(&cursor),
        read_corners(&cursor),
        read_word(&cursor),
        read_word(&cursor),
        read_projection(&cursor),
    );
}

fn load_path_vertex(vertex_id: u32) -> PathRasterizationVertex {
    // loom: 70 words, the last 44 the plane its path was laid out in.
    var cursor = instance_cursor(vertex_id * 70u);
    return PathRasterizationVertex(
        read_vec2_f32(&cursor),
        read_vec2_f32(&cursor),
        read_background(&cursor),
        read_bounds(&cursor),
        read_path_plane(&cursor),
    );
}

fn load_path_sprite(instance_id: u32) -> PathSprite {
    var cursor = instance_cursor(instance_id * 4u);
    return PathSprite(read_bounds(&cursor));
}

fn load_underline(instance_id: u32) -> Underline {
    // loom: 48 words, the last 32 its projection.
    var cursor = instance_cursor(instance_id * 48u);
    return Underline(
        read_word(&cursor),
        read_word(&cursor),
        read_bounds(&cursor),
        read_bounds(&cursor),
        read_hsla(&cursor),
        read_f32(&cursor),
        read_word(&cursor),
        read_projection(&cursor),
    );
}

fn load_mono_sprite(instance_id: u32) -> MonochromeSprite {
    // loom: 60 words, the last 32 its projection.
    var cursor = instance_cursor(instance_id * 60u);
    return MonochromeSprite(
        read_word(&cursor),
        read_word(&cursor),
        read_atlas_tile(&cursor),
        read_bounds(&cursor),
        read_bounds(&cursor),
        read_hsla(&cursor),
        read_transformation(&cursor),
        read_projection(&cursor),
    );
}

fn load_poly_sprite(instance_id: u32) -> PolychromeSprite {
    // loom: 62 words, with the transformation and then the projection at the end.
    var cursor = instance_cursor(instance_id * 62u);
    return PolychromeSprite(
        read_word(&cursor),
        read_word(&cursor),
        read_atlas_tile(&cursor),
        read_word(&cursor),
        read_f32(&cursor),
        read_bounds(&cursor),
        read_bounds(&cursor),
        read_corners(&cursor),
        read_transformation(&cursor),
        read_projection(&cursor),
    );
}
