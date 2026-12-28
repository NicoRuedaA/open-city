@group(0) @binding(0) var picture: texture_2d<f32>;

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4f(corner * 2.0 - 1.0, 0.0, 1.0);
}

// Every pixel is the mean of four.
@fragment
fn fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let first = vec2i(position.xy) * 2;
    let sum = textureLoad(picture, first, 0) + textureLoad(picture, first + vec2i(1, 0), 0)
        + textureLoad(picture, first + vec2i(0, 1), 0) + textureLoad(picture, first + vec2i(1, 1), 0);
    return sum / 4.0;
}
