// Bordes borrosos con la velocidad: cada punto se mezcla con los que hay entre
// él y el centro de la imagen. El centro, donde está el coche, queda nítido.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct SpeedBlur {
    // x: fuerza [0, 1]; lo demás no se usa.
    params: vec4<f32>,
};

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> blur: SpeedBlur;

const SAMPLES: i32 = 8;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let out = in.uv - vec2<f32>(0.5, 0.52);
    // El coche ocupa la parte baja del centro: ahí se empieza más lejos.
    let far = smoothstep(0.20, 0.72, length(out * vec2<f32>(1.0, 0.85)));
    let reach = out * far * blur.params.x * 0.16;
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < SAMPLES; i++) {
        let k = f32(i) / f32(SAMPLES - 1);
        sum += textureSampleLevel(screen, samp, in.uv - reach * k, 0.0).rgb;
    }
    return vec4<f32>(sum / f32(SAMPLES), textureSampleLevel(screen, samp, in.uv, 0.0).a);
}
