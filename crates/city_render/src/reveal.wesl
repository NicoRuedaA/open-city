// Revelado de película de las ciudades con `[sky]`: la curva AgX con la gama de Blender (como en three.js, MIT), más
// contraste y color, sombras frías, luces cálidas y esquinas algo más oscuras. Es el de Pucela (`web/js/post.js`).
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Reveal {
    // Contraste, saturación, esquinas y tono cálido.
    look: vec4<f32>,
}

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var screen_sampler: sampler;
@group(0) @binding(2) var<uniform> reveal: Reveal;

fn agx(color: vec3<f32>) -> vec3<f32> {
    let to_wide = mat3x3(vec3(0.6274, 0.0691, 0.0164), vec3(0.3293, 0.9195, 0.0880), vec3(0.0433, 0.0113, 0.8956));
    let from_wide = mat3x3(vec3(1.6605, -0.1246, -0.0182), vec3(-0.5876, 1.1329, -0.1006), vec3(-0.0728, -0.0083, 1.1187));
    let inset = mat3x3(vec3(0.856627153, 0.137318973, 0.111898213), vec3(0.095121241, 0.761241991, 0.076799419), vec3(0.048251606, 0.101439036, 0.811302368));
    let outset = mat3x3(vec3(1.127100582, -0.141329763, -0.141329763), vec3(-0.110606643, 1.157823702, -0.110606643), vec3(-0.016493939, -0.016493939, 1.251936407));
    let c = inset * (to_wide * color);
    let x = clamp((log2(max(c, vec3(1.0e-10))) + 12.47393) / 16.5, vec3(0.0), vec3(1.0));
    let x2 = x * x;
    let x4 = x2 * x2;
    let y = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
    return clamp(from_wide * pow(max(outset * y, vec3(0.0)), vec3(2.2)), vec3(0.0), vec3(1.0));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureSample(screen, screen_sampler, in.uv);
    var c = pow(agx(max(scene.rgb, vec3(0.0))), vec3(reveal.look.x));
    c = mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, reveal.look.y);
    let l = dot(c, vec3(0.2126, 0.7152, 0.0722));
    c *= mix(vec3(1.0), mix(vec3(0.99, 0.995, 1.012), vec3(1.025, 1.0, 0.965), smoothstep(0.05, 0.7, l)), reveal.look.w);
    let q = in.uv - 0.5;
    c *= 1.0 - dot(q, q) * reveal.look.z;
    return vec4(max(c, vec3(0.0)), scene.a);
}
