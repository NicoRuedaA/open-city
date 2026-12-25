// Aura de los que combaten en la plaza: una llamarada de energía en un cuadrado que mira a la
// cámara y, con el otro modo, ondas que salen de los pies por el suelo. Todo se dibuja aquí.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, globals},
    pbr_types,
    pbr_functions,
    view_transformations,
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

struct Aura {
    // Color y fuerza (0 apagada, 1 normal, más al rematar).
    color: vec4<f32>,
    // x: 1 = suelo; y: destello de 0 a 1; z: semilla; w: noche.
    params: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> aura: Aura;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let c = floor(p);
    let f = fract(p);
    let k = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(c), hash(c + vec2(1.0, 0.0)), k.x), mix(hash(c + vec2(0.0, 1.0)), hash(c + vec2(1.0, 1.0)), k.x), k.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    return 0.55 * noise(p) + 0.29 * noise(p * 2.07 + 5.3) + 0.16 * noise(p * 4.3 + 11.7);
}

// Cuánta luz (x) y cuánto de blanco (y) hay en `p`: x de −1 a 1, y de los pies (0) a la punta (1).
fn flame(p: vec2<f32>, t: f32, power: f32) -> vec2<f32> {
    let seed = aura.params.z * 17.0;
    // Las lenguas suben y se afilan hacia arriba.
    let lick = fbm(vec2(p.x * 3.4 + seed, p.y * 2.6 - t * 2.3));
    let fine = fbm(vec2(p.x * 8.0 - seed, p.y * 4.5 - t * 4.1));
    let sway = (noise(vec2(seed, p.y * 1.7 - t * 1.4)) - 0.5) * 0.35 * p.y;
    let reach = 0.62 + 0.38 * min(power, 1.4) / 1.4;
    let h = p.y / reach;
    // Estrecha en los pies, ancha a la cintura y en punta arriba.
    let width = mix(0.34, 0.66, smoothstep(0.0, 0.30, h)) * (1.0 - pow(clamp(h, 0.0, 1.0), 1.8)) * (0.42 + 1.10 * lick);
    let d = (abs(p.x + sway) - width) / 0.26;
    // Cada lengua acaba a su altura.
    let tip = 0.52 + 0.95 * noise(vec2(p.x * 6.5 + seed * 3.0, t * 1.9)) * (1.0 - 0.55 * abs(p.x));
    let body = smoothstep(0.30, -0.80, d) * smoothstep(tip, tip - 0.30, h);
    // Más encendido en el canto que por dentro, como una llama.
    let rim = exp(-pow(d + 0.22, 2.0) * 7.0) * smoothstep(tip + 0.12, tip - 0.25, h);
    let streaks = pow(noise(vec2(p.x * 17.0 + seed, p.y * 1.3 - t * 5.5)), 5.0) * body;
    // Chispas que suben sueltas.
    let cell = vec2(p.x * 9.0, p.y * 7.0 - t * 2.6);
    let id = floor(cell);
    let at = fract(cell) - 0.5 - (vec2(hash(id), hash(id + 7.7)) - 0.5) * 0.6;
    let spark = step(0.80, hash(id + 3.1 + seed)) * smoothstep(0.17, 0.02, length(at * vec2(1.0, 0.45))) * smoothstep(1.0, 0.6, abs(p.x)) * smoothstep(1.0, 0.5, p.y);
    let light = body * (0.10 + 0.42 * fine) + rim * (0.50 + 0.85 * fine) + streaks * 1.1 + spark * 1.2;
    return vec2(light * smoothstep(0.0, 0.05, p.y), clamp(rim * fine * 0.9 + streaks * 1.4 + spark, 0.0, 1.0));
}

// Ondas que se abren por el suelo, con el disco encendido debajo.
fn ground(p: vec2<f32>, t: f32) -> vec2<f32> {
    let r = length(p);
    let turn = atan2(p.y, p.x);
    let rough = fbm(vec2(turn * 2.2 + aura.params.z * 9.0, r * 3.0 - t * 0.7));
    let wave = pow(fract(r * 1.9 - t * 1.0 + rough * 0.22), 7.0);
    let arcs = pow(1.0 - abs(noise(vec2(turn * 4.5, r * 6.0 - t * 3.0)) * 2.0 - 1.0), 14.0);
    let edge = smoothstep(1.0, 0.45, r);
    return vec2((0.42 * exp(-r * r * 6.0) + 0.75 * wave + 0.55 * arcs * r) * edge, 0.35 * wave * edge + 0.5 * arcs * edge);
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let t = globals.time;
    let power = aura.color.a;
    let p = vec2(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y);
    var lit: vec2<f32>;
    if (aura.params.x > 0.5) {
        lit = ground(in.uv * 2.0 - 1.0, t);
    } else {
        lit = flame(p, t, power);
        // Destello: se llena de luz de golpe.
        let burst = aura.params.y * exp(-dot(vec2(p.x * 1.5, (p.y - 0.42) * 1.6), vec2(p.x * 1.5, (p.y - 0.42) * 1.6)) * 2.2);
        lit = vec2(lit.x + 1.6 * burst, clamp(lit.y + burst, 0.0, 1.0));
    }
    var a = clamp(lit.x * power, 0.0, 1.0);
    @if(DEPTH_PREPASS) {
        // Se funde con lo que tiene detrás, sin corte recto.
        let here = view_transformations::depth_ndc_to_view_z(in.position.z);
        let behind = view_transformations::depth_ndc_to_view_z(prepass_depth(in.position, 0u));
        if (aura.params.x < 0.5) {
            a *= smoothstep(0.0, 0.30, here - behind);
        }
    }
    let hot = mix(aura.color.rgb, vec3(1.0), lit.y * 0.75);
    let bright = mix(2.4, 1.15, aura.params.w) * (1.0 + 0.8 * aura.params.y);
    var pbr = pbr_types::pbr_input_new();
    pbr.material.flags = pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_BLEND | pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    pbr.world_position = in.world_position;
    pbr.frag_coord = in.position;
    var out: FragmentOutput;
    out.color = pbr_functions::main_pass_post_lighting_processing(pbr, vec4(hot * bright, a));
    return out;
}
