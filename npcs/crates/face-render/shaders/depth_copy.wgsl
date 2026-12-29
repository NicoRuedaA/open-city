@group(0) @binding(0) var source: texture_depth_multisampled_2d;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4f(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    return vec4f(textureLoad(source, vec2i(position.xy), 0), 0.0, 0.0, 1.0);
}

// Of whatever is nearest in the pixel: the background between the hairs of a
// beard must not blur them.
@fragment
fn nearest(@builtin(position) position: vec4f) -> @location(0) vec4f {
    var depth = 1.0;
    for (var k = 0; k < 4; k += 1) {
        depth = min(depth, textureLoad(source, vec2i(position.xy), k));
    }
    return vec4f(depth, 0.0, 0.0, 1.0);
}
