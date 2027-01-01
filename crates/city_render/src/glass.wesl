// Cristal de fachada: lo que se ve detrás se calcula desde el ojo, sin
// construirlo. Las coordenadas dicen la medida del hueco y qué hay dentro
// (`city_procgen`, pane_code): una casa con cortinas o la tienda del rótulo.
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
    mesh_view_bindings as view_bindings,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var walls: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var map_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var goods: texture_2d_array<f32>;
// Noche, de 0 a 1.
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> night: vec4<f32>;

// Fondo de la tienda, dónde está lo expuesto y alto del techo (m).
const SHOP_DEPTH: f32 = 4.2;
const SHOW_DEPTH: f32 = 0.50;
const SHOP_TOP: f32 = 3.25;
const HOME_DEPTH: f32 = 3.4;
const CURTAIN_DEPTH: f32 = 0.10;
// Luz (cd/m²) de una superficie blanca dentro.
const SHOP_LIGHT: f32 = 620.0;
const HOME_LIGHT: f32 = 95.0;
const CURTAIN_LIGHT: f32 = 700.0;

fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

struct Pane {
    size: vec2<f32>,
    // Desde el centro del hueco hacia la derecha, y desde arriba.
    at: vec2<f32>,
    shop: i32,
}

fn decode(uv: vec2<f32>) -> Pane {
    let code = floor(uv / 32.0);
    let at = uv - code * 32.0 - 1.0;
    let tall = floor(code.y / 16.0);
    let size = vec2(code.x, tall) * 0.1;
    return Pane(size, vec2(at.x - size.x * 0.5, at.y), i32(code.y - tall * 16.0));
}

// `eye`: del ojo al cristal, a la derecha, arriba y adentro. `along` es la
// posición a lo largo de la calle: dos lunas seguidas enseñan la misma tienda.
fn shop_behind(pane: Pane, eye: vec3<f32>, along: f32, dist: f32, spread: f32) -> vec3<f32> {
    let layer = pane.shop - 1;
    // Altura local dentro de la tienda: funciona a cualquier cota sobre el mar.
    let sill = select(0.50, 0.02, pane.size.y > 2.65);
    let y = sill + max(pane.size.y - pane.at.y, 0.0);
    let top = max(SHOP_TOP, sill + pane.size.y + 0.20);
    var t = SHOP_DEPTH / eye.z;
    var color = vec3(0.0);
    let t_floor = select(1.0e6, (y - 0.03) / max(-eye.y, 1.0e-4), eye.y < 0.0);
    let t_top = select(1.0e6, (top - y) / max(eye.y, 1.0e-4), eye.y > 0.0);
    if (t_floor < t) {
        t = t_floor;
        let p = vec2(along + eye.x * t, eye.z * t);
        let cell = floor(p / 0.40);
        let joint = max(abs(fract(p.x / 0.40) - 0.5), abs(fract(p.y / 0.40) - 0.5));
        let line = smoothstep(0.485, 0.495, joint) * saturate(1.0 - spread * t * 60.0);
        color = mix(vec3(0.42, 0.36, 0.29), vec3(0.50, 0.44, 0.36), hash(vec3(cell, 3.0))) * (1.0 - 0.35 * line);
        // La luz de la calle entra un par de metros.
        color *= 0.50 + 0.75 * exp(-p.y * 0.9);
    } else if (t_top < t) {
        t = t_top;
        let p = vec2(along + eye.x * t, eye.z * t);
        let lamp = abs(fract(p / vec2(1.8, 1.4)) - 0.5);
        let edge = 0.01 + spread * t;
        let on = (1.0 - smoothstep(0.16, 0.16 + edge, lamp.x)) * (1.0 - smoothstep(0.10, 0.10 + edge, lamp.y));
        color = mix(vec3(0.50, 0.48, 0.44), vec3(3.2, 2.95, 2.5), on);
    } else {
        let uv = vec2((along + eye.x * t) / 6.0, 1.0 - (y + eye.y * t) / 3.0);
        let lod = log2(max(spread * (dist + t) * 171.0, 1.0));
        color = textureSampleLevel(walls, map_sampler, vec2(uv.x, clamp(uv.y, 0.004, 0.996)), layer, lod).rgb * 0.85;
    }
    // Género junto al cristal, solo si hay antepecho donde apoyarlo.
    let t_show = SHOW_DEPTH / eye.z;
    if (sill > 0.25 && t_show < t) {
        let p = vec2(along + eye.x * t_show, y + eye.y * t_show - sill);
        if (p.y > 0.0 && p.y < 1.5) {
            let lod = log2(max(spread * (dist + t_show) * 341.0, 1.0));
            let s = textureSampleLevel(goods, map_sampler, vec2(p.x / 3.0, clamp(1.0 - p.y / 1.5, 0.004, 0.996)), layer, lod);
            color = mix(color, s.rgb * 1.05, smoothstep(0.25, 0.75, s.a));
        } else if (p.y <= 0.0) {
            // Tablero del escaparate, hasta donde llega lo expuesto.
            color = vec3(0.34, 0.25, 0.17) * 1.1;
        }
    }
    return color * SHOP_LIGHT;
}

fn home_behind(pane: Pane, eye: vec3<f32>, y: f32, who: vec3<f32>, spread: f32) -> vec3<f32> {
    let kind = hash(who);
    let paint = mix(vec3(0.70, 0.62, 0.48), vec3(0.58, 0.64, 0.62), hash(who + 7.0)) * (0.7 + 0.5 * hash(who + 11.0));
    let top = pane.at.y + 0.30;
    let foot = pane.size.y - pane.at.y + select(0.95, 0.0, pane.size.y > 2.0);
    var t = HOME_DEPTH / eye.z;
    var color = paint * 0.55;
    let t_top = select(1.0e6, top / max(eye.y, 1.0e-4), eye.y > 0.0);
    let t_floor = select(1.0e6, foot / max(-eye.y, 1.0e-4), eye.y < 0.0);
    if (t_top < t) {
        t = t_top;
        color = vec3(0.72, 0.70, 0.66) * (0.30 + 1.5 * exp(-eye.z * t * 1.5));
    } else if (t_floor < t) {
        t = t_floor;
        color = vec3(0.40, 0.26, 0.15) * (0.30 + 1.2 * exp(-eye.z * t * 0.9));
    } else {
        // Un cuadro o un armario en la pared.
        let p = vec2(pane.at.x + eye.x * t, eye.y * t + foot);
        let c = vec2((hash(who + 3.0) - 0.5) * 1.6, 1.75);
        let half = vec2(0.32 + 0.3 * hash(who + 5.0), 0.28);
        let d = max(abs(p.x - c.x) - half.x, abs(p.y - c.y) - half.y);
        color = mix(color, vec3(0.13, 0.10, 0.08), 1.0 - smoothstep(0.0, 0.03, abs(d)));
    }
    color *= HOME_LIGHT;
    // Cortinas: recogidas, a medias o echadas; alguna casa no tiene.
    let open = select(0.18 + 0.62 * hash(who + 13.0), 0.0, kind < 0.22) + select(0.0, 1.0, kind > 0.86);
    let t_cloth = CURTAIN_DEPTH / eye.z;
    let x = pane.at.x + eye.x * t_cloth;
    let half = pane.size.x * 0.5;
    let from_wall = half - abs(x);
    let cover = half * (1.0 - open);
    let fine = saturate(1.0 - spread * 90.0);
    let wave = sin(x * 62.0 + 2.0 * sin(x * 17.0 + kind * 40.0));
    let edge = cover + 0.012 * sin(y * 9.0 + kind * 30.0) - from_wall;
    let cloth = smoothstep(-0.004 - spread * 3.0, 0.004 + spread * 3.0, edge);
    let tint = mix(vec3(0.86, 0.84, 0.78), mix(vec3(0.80, 0.70, 0.52), vec3(0.62, 0.70, 0.70), hash(who + 19.0)), step(0.55, hash(who + 17.0)));
    // Arriba le da sombra el dintel.
    let shade = (0.74 + 0.26 * wave * fine) * smoothstep(-0.10, 0.45, pane.at.y) * 0.9;
    return mix(color, tint * shade * CURTAIN_LIGHT, cloth);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let n = normalize(in.world_normal);
    // Lo que se suma evita dividir entre cero si la luna acaba tumbada.
    let right = normalize(cross(vec3(0.0, 1.0, 0.0), n) + vec3(1.0e-4, 0.0, 0.0));
    let pane = decode(in.uv);
    let ray = p - view_bindings::view.world_position;
    let dist = length(ray);
    let d = ray / dist;
    let eye = vec3(dot(d, right), d.y, max(-dot(d, n), 0.02));
    // Metros que tapa un punto de pantalla por cada metro de distancia.
    let spread = length(fwidth(d)) * 0.7;

    let middle = p - right * pane.at.x + vec3(0.0, pane.at.y, 0.0);
    let who = floor(middle * 2.0 + 0.137);
    var inside: vec3<f32>;
    let dark = smoothstep(0.35, 0.85, night.x);
    if (pane.shop > 0) {
        // De noche, solo la luz de dentro: el escaparate destaca igual.
        inside = shop_behind(pane, eye, dot(p, right), dist, spread) * mix(vec3(1.0), vec3(0.62, 0.52, 0.38), dark);
    } else {
        inside = home_behind(pane, eye, p.y, who, spread * dist);
        // Sin luz de la calle: unas casas encendidas, cada una a su hora y con
        // su bombilla, y las demás a oscuras.
        let awake = step(0.58, hash(who + 23.0) + 0.12 * (1.0 - night.x));
        let bulb = mix(vec3(1.0, 0.62, 0.30), vec3(0.95, 0.83, 0.62), hash(who + 29.0)) * (0.35 + 0.45 * hash(who + 37.0));
        inside *= mix(vec3(1.0), bulb * awake + vec3(0.004, 0.005, 0.008), dark);
    }

    // Ninguna luna es del todo plana: el reflejo baila un poco.
    let bend = vec2(
        sin(p.y * 2.3 + who.x) + 0.5 * sin(dot(p, right) * 5.1 + who.z),
        sin(dot(p, right) * 1.9 + who.z) + 0.5 * sin(p.y * 4.3 + who.x),
    );
    pbr.N = normalize(n + (right * bend.x + vec3(0.0, bend.y, 0.0)) * 0.006);
    let grazing = pow(1.0 - saturate(dot(pbr.N, -d)), 5.0);
    pbr.material.base_color = vec4(0.004, 0.006, 0.006, 1.0);
    // Polvo en los bordes, donde no llega el trapo.
    let rim = min(min(pane.at.x + pane.size.x * 0.5, pane.size.x * 0.5 - pane.at.x), min(pane.at.y, pane.size.y - pane.at.y));
    let dust = 0.05 * exp(-max(rim, 0.0) * 9.0) + 0.010;
    pbr.material.base_color = vec4(pbr.material.base_color.rgb + vec3(0.8, 0.76, 0.68) * dust, 1.0);

    let through = vec3(0.84, 0.91, 0.88) * (1.0 - 0.04 - 0.96 * grazing) * (1.0 - dust);
    pbr.material.emissive = vec4(inside * through * view_bindings::view.exposure, 0.0);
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
