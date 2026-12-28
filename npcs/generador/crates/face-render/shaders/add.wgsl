@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var skin: texture_2d<f32>;

struct Sums {
    @location(0) picture: vec4f,
    @location(1) skin: vec4f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4f(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fragment(@builtin(position) position: vec4f) -> Sums {
    let pixel = vec2i(position.xy);
    return Sums(textureLoad(picture, pixel, 0), textureLoad(skin, pixel, 0));
}
