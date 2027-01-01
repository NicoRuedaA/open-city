// Agua del estanque: oleaje que se mueve, fondo de mosaico visto a través del
// agua (se tuerce y se oscurece con la profundidad), reflejo que crece al
// mirar de lado y ondas y espuma donde cae algo.
// Se pinta en el paso diferido, para que salga en los reflejos y los reciba.
@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
};
import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
};
@if(!PREPASS_PIPELINE)
import bevy_pbr::render::mesh_view_bindings::globals;
@if(PREPASS_PIPELINE)
import bevy_render::globals::Globals;
@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

struct Water {
    // xy: dónde cayó; z: cuándo; w: fuerza.
    drops: array<vec4<f32>, 16>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> water: Water;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var waves: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var waves_sampler: sampler;
// x: 0 estanque, 1 fuente, 2 río; y: noche.
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> look: vec4<f32>;
// Color propio de un río; con w = 0, el de siempre.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> tint: vec4<f32>;

const DEPTH: f32 = 0.55;

fn wave(p: vec2<f32>, t: f32) -> vec2<f32> {
    let a = textureSample(waves, waves_sampler, p * 0.21 + vec2(0.020, 0.013) * t).xy;
    let b = textureSample(waves, waves_sampler, p.yx * 0.37 - vec2(0.017, 0.026) * t).xy;
    return (a + b - 1.0) * 0.30;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let t = globals.time;
    let p = in.world_position.xz;
    var slope = wave(p, t);
    if (look.x > 1.5) {
        // El río corre hacia el este, con ondas más largas.
        let q = p * vec2(0.35, 0.55) - vec2(0.30, 0.06) * t;
        slope = wave(q, t * 0.6) * 0.8 + wave(p * 0.13 - vec2(0.05, 0.0) * t, 0.0) * 0.4;
    } else if (look.x > 0.5) {
        // Los chorros la tienen revuelta; una piscina (1,25), casi quieta.
        slope = select(slope * 1.5 + wave(p * 2.3, t * 5.0) * 0.9, slope * 0.6, look.x > 1.1);
    }
    var foam = 0.0;
    for (var i = 0; i < 16; i = i + 1) {
        let d = water.drops[i];
        let age = t - d.z;
        if (d.w <= 0.0 || age < 0.0 || age > 4.0) {
            continue;
        }
        let v = p - d.xy;
        let r = max(length(v), 0.001);
        let x = r - 1.7 * age;
        let ring = d.w * exp(-age * 1.1) * exp(-abs(x) * 2.0) * cos(x * 10.0);
        slope += v / r * ring * 0.55;
        foam += d.w * exp(-age * 1.6) * smoothstep(0.35 + 1.1 * age, 0.0, r);
    }
    // Un río baja a escalones, lámina a lámina: su canto se pinta como la superficie, o sale una raya blanca.
    if (is_front && in.world_normal.y > select(0.5, -0.5, look.x > 1.5)) {
        let n = normalize(vec3(-slope.x, 1.0, -slope.y));
        pbr.N = n;
        pbr.clearcoat_N = n;
        // Fondo: dónde toca el rayo ya torcido por el agua.
        let down = refract(-pbr.V, n, 0.75);
        let path = DEPTH / max(-down.y, 0.2);
        let hit = p + down.xz * path;
        let cell = abs(fract(hit * 3.2) - 0.5);
        let grout = smoothstep(0.44, 0.49, max(cell.x, cell.y));
        let id = floor(hit * 3.2);
        let shade = fract(sin(dot(id, vec2(12.9898, 78.233))) * 43758.5453);
        var bottom = mix(vec3(0.040, 0.066, 0.056), vec3(0.070, 0.098, 0.082), shade);
        bottom = mix(bottom, vec3(0.11, 0.12, 0.10), grout * 0.6);
        // Redes de luz del sol en el fondo.
        let c = wave(hit * 1.7, t * 1.6) * 3.0;
        let net = pow(1.0 - clamp(abs(c.x + c.y) * 2.4, 0.0, 1.0), 4.0);
        bottom *= 0.85 + 0.9 * net;
        let clear = exp(-path * vec3(1.3, 0.70, 0.75));
        var color = bottom * clear + vec3(0.005, 0.014, 0.013) * (1.0 - clear);
        if (look.x > 1.5) {
            // Turbia: no se ve el fondo, solo manchas de verde.
            let mud = textureSample(waves, waves_sampler, p * 0.013 - vec2(0.0030, 0.0) * t).x;
            color = mix(vec3(0.075, 0.098, 0.055), tint.rgb, tint.w) * (0.75 + 0.5 * mud);
        } else if (look.x > 0.5) {
            let glow = 0.35 + 0.65 * net;
            color = color * 1.6 + vec3(0.030, 0.058, 0.050);
            pbr.material.emissive = vec4(vec3(0.55, 0.80, 0.90) * smoothstep(0.1, 0.8, look.y) * 0.9 * glow, 1.0);
        }
        let spots = textureSample(waves, waves_sampler, p * 0.9 + t * 0.03).x;
        foam = clamp(foam * smoothstep(0.30, 0.62, spots + foam * 0.35), 0.0, 1.0);
        color = mix(color, vec3(0.80, 0.86, 0.86), foam);
        pbr.material.base_color = vec4(color, 1.0);
        pbr.material.perceptual_roughness = mix(0.07, 0.8, foam);
    }
    @if(PREPASS_PIPELINE)
    let out = deferred_output(in, pbr);
    @if(!PREPASS_PIPELINE)
    var out: FragmentOutput;
    @if(!PREPASS_PIPELINE)
    out.color = apply_pbr_lighting(pbr);
    @if(!PREPASS_PIPELINE)
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
