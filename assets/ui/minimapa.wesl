// Minimapa redondo: la ciudad girada con la cámara, dentro de un aro negro.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

// x, z del centro (m), rumbo de arriba (rad) y metros del centro al borde.
@group(1) @binding(0) var<uniform> view: vec4<f32>;
@group(1) @binding(1) var city: texture_2d<f32>;
@group(1) @binding(2) var city_sampler: sampler;

// Metros que cubre el dibujo y color de fuera de él (el mismo que su campo).
const CITY_M: vec2<f32> = vec2<f32>(512.0, 320.0);
const OUTSIDE: vec3<f32> = vec3<f32>(0.0931, 0.1384, 0.0296);
const RING: f32 = 0.92;

fn ground(uv: vec2<f32>) -> vec3<f32> {
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) {
        return OUTSIDE;
    }
    return textureSampleLevel(city, city_sampler, uv, 0.0).rgb;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv * 2.0 - 1.0;
    let r = length(p);
    let pixel = 2.0 / in.size.x;
    let right = vec2<f32>(cos(view.z), sin(view.z));
    let down = vec2<f32>(-right.y, right.x);
    // Nueve muestras por píxel: el dibujo tiene más detalle que la pantalla.
    var color = vec3<f32>(0.0);
    for (var i = 0; i < 9; i++) {
        let q = (p + (vec2<f32>(f32(i % 3), f32(i / 3)) - 1.0) * pixel / 3.0) * view.w;
        color += ground((view.xy + right * q.x + down * q.y) / CITY_M) / 9.0;
    }
    color *= 1.0 - smoothstep(RING - pixel, RING + pixel, r);
    return vec4<f32>(color, 1.0 - smoothstep(1.0 - 2.0 * pixel, 1.0, r));
}
