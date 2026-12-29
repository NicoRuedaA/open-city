// Post-FX de game feel: desenfoque radial por calidad, aberración cromática, viñeta,
// destello de impacto y arco direccional de daño.
// Usa textureSampleLevel para no exigir flujo uniforme en ramas y bucles (WGSL).
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct FeelPostFx {
    // x: desenfoque radial, y/z: centro UV, w: aberración cromática.
    blur: vec4<f32>,
    // x: viñeta, y: daño direccional, z/w: vector en pantalla.
    vignette: vec4<f32>,
    flash: vec4<f32>,
    dir_color: vec4<f32>,
    // x: nivel de calidad (0..3), y: multiplicador global de calidad.
    quality: vec4<f32>,
};

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> fx: FeelPostFx;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let dir = uv - fx.blur.yz;
    let dist = length(dir);

    var col: vec3<f32>;
    if (fx.blur.x > 0.002) {
        let tier = i32(fx.quality.x + 0.5);
        var base_steps = 4;
        if (tier == 1) {
            base_steps = 8;
        } else if (tier == 2) {
            base_steps = 16;
        } else if (tier >= 3) {
            base_steps = 24;
        }
        let steps = clamp(i32(round(f32(base_steps) * fx.quality.y)), 4, 24);
        let step_strength = fx.blur.x * 0.085 * smoothstep(0.05, 0.85, dist);
        var accum = vec3<f32>(0.0);
        let inv_steps = 1.0 / f32(steps);
        for (var i = 0; i < steps; i = i + 1) {
            let f = (f32(i) * inv_steps) * step_strength;
            accum = accum + textureSampleLevel(screen, samp, uv - dir * f, 0.0).rgb;
        }
        col = accum * inv_steps;
    } else {
        col = textureSampleLevel(screen, samp, uv, 0.0).rgb;
    }

    if (fx.blur.w > 0.002) {
        var ca_shift = fx.blur.w * 0.014 * dist;
        if (i32(fx.quality.x + 0.5) == 0) {
            ca_shift = ca_shift * 0.6;
        }
        let r = textureSampleLevel(screen, samp, uv + dir * ca_shift, 0.0).r;
        let b = textureSampleLevel(screen, samp, uv - dir * ca_shift, 0.0).b;
        col.r = mix(col.r, r, 0.85);
        col.b = mix(col.b, b, 0.85);
    }

    if (fx.vignette.x > 0.002) {
        let vig = smoothstep(0.32, 1.05, dist);
        col = col * (1.0 - vig * fx.vignette.x * 0.72);
    }

    if (fx.flash.a > 0.001) {
        col = mix(col, fx.flash.rgb, fx.flash.a);
    }

    if (fx.vignette.y > 0.002 && dist > 0.15) {
        let align = max(0.0, dot(normalize(dir), normalize(fx.vignette.zw)));
        let edge_mask = smoothstep(0.38, 0.96, dist) * pow(align, 2.2);
        col = mix(col, fx.dir_color.rgb, clamp(edge_mask * fx.vignette.y * 0.78, 0.0, 0.85));
    }

    return vec4<f32>(col, 1.0);
}
