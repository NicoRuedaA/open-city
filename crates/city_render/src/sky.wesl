// Noche y nubes encima del cielo de día. Lo transparente deja ver el cielo de
// siempre; la bóveda va en el infinito, así que nunca tapa la ciudad.
import bevy_pbr::render::{
    mesh_view_bindings::{view, globals},
    view_transformations::position_world_to_clip,
};

struct Sky {
    // Noche, nubes, y hacia el sol en planta (x, z).
    state: vec4<f32>,
    moon: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Sky;

struct In {
    @location(0) position: vec3<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) dir: vec3<f32>,
}

@vertex
fn vertex(in: In) -> Out {
    var out: Out;
    out.dir = normalize(in.position);
    out.clip = position_world_to_clip(view.world_position + in.position);
    // Profundidad invertida: 0 es el infinito.
    out.clip.z = 0.0;
    return out;
}

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), u.x), mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn fbm(p0: vec2<f32>, octaves: i32) -> f32 {
    var p = p0;
    var sum = 0.0;
    var a = 0.5;
    for (var i = 0; i < octaves; i++) {
        sum += a * noise(p);
        p = vec2(p.x * 1.6 - p.y * 1.2, p.x * 1.2 + p.y * 1.6) + 3.7;
        a *= 0.5;
    }
    return sum;
}

// Estrellas: puntos redondos del tamaño de un píxel, repartidos por igual en toda la bóveda. Cada una sale de un cubo de
// una rejilla que la corta: con meridianos y paralelos se estiraban hacia el cenit.
const STAR_CELLS: f32 = 60.0;
// Lo que se aparta una estrella del centro de su cubo, y lo lejos de la bóveda que puede estar ese punto. Lo que queda
// hasta el borde del cubo es sitio para el punto entero.
const STAR_SHIFT: f32 = 0.12;
const STAR_SHELL: f32 = 0.22;

fn stars(d: vec3<f32>) -> vec3<f32> {
    let pixel = 0.5 * (length(dpdx(d)) + length(dpdy(d)));
    let cell = floor(d * STAR_CELLS);
    let seed = cell.xy + cell.z * vec2(37.0, 17.0);
    let h = hash2(seed + 17.0);
    let at = cell + 0.5 + STAR_SHIFT * (2.0 * vec3(hash2(seed + 3.0), hash2(seed + 9.0), hash2(seed + 21.0)) - 1.0);
    if (h < 0.75 || abs(length(at) - STAR_CELLS) > STAR_SHELL) {
        return vec3(0.0);
    }
    let off = length(d - normalize(at));
    let size = clamp(0.75 * pixel, 0.0004, 0.5 * (0.5 - STAR_SHIFT - STAR_SHELL) / STAR_CELLS);
    let twinkle = 0.8 + 0.2 * sin(globals.time * (2.0 + 5.0 * h) + h * 400.0);
    let bright = pow((h - 0.75) / 0.25, 8.0) * 1.5 + 0.05;
    let tint = mix(vec3(1.0, 0.85, 0.7), vec3(0.75, 0.85, 1.0), hash2(seed + 31.0));
    return tint * bright * twinkle * exp(-off * off / (size * size));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let d = normalize(in.dir);
    let night = sky.state.x;
    let clouds = sky.state.y;
    let up = max(d.y, 0.0);

    // Noche despejada: casi negro arriba y el resplandor de la ciudad abajo.
    var clear = mix(vec3(0.020, 0.026, 0.050), vec3(0.0035, 0.0060, 0.0170), smoothstep(0.0, 0.55, up));
    clear += vec3(0.050, 0.030, 0.014) * exp(-up * 7.0);
    clear += stars(d) * smoothstep(0.03, 0.22, up) * smoothstep(0.6, 1.0, night);
    let m = normalize(sky.moon.xyz);
    let to_moon = acos(clamp(dot(d, m), -1.0, 1.0));
    if (to_moon < 0.035) {
        // Disco con sus manchas.
        let side = normalize(cross(m, vec3(0.0, 1.0, 0.0)));
        let q = vec2(dot(d, side), dot(d, cross(side, m))) * 90.0;
        let disc = 1.0 - smoothstep(0.0195, 0.0205, to_moon);
        clear = mix(clear, vec3(1.0, 0.97, 0.88) * (0.75 + 0.75 * fbm(q + 4.0, 4)), disc);
    }
    clear += vec3(0.05, 0.06, 0.085) * exp(-to_moon * 9.0) * night;

    // Ocaso: franja cálida donde se ha puesto el sol.
    let dusk = saturate(4.0 * night * (1.0 - night));
    let toward = 0.5 + 0.5 * dot(normalize(d.xz + vec2(1.0e-4)), sky.state.zw);
    let glow = dusk * exp(-up * mix(9.0, 3.6, toward)) * (0.22 + 0.95 * toward * toward);
    var color = clear + vec3(1.25, 0.46, 0.17) * glow;
    var alpha = max(smoothstep(0.0, 0.6, night), saturate(glow * 1.2));

    // Capa de nubes a unos mil metros, que se mueve con el viento.
    if (clouds > 0.0) {
        let p = d.xz / (up + 0.16) * 1.15 + vec2(0.011, 0.006) * globals.time;
        let body = fbm(p, 4);
        let fine = fbm(p * 2.7 + 9.0, 3);
        let thick = smoothstep(1.0 - clouds * 1.15, 1.25 - clouds * 1.15, body + 0.18 * fine);
        let shade = 0.62 + 0.55 * body - 0.22 * fine;
        let day_cloud = mix(vec3(0.60, 0.62, 0.65), vec3(0.36, 0.39, 0.43), clouds) * shade * 1.15;
        let low = exp(-up * 4.0);
        let night_cloud = (vec3(0.016, 0.019, 0.026) + vec3(0.050, 0.031, 0.016) * low) * shade * 1.4;
        let dark = smoothstep(0.1, 0.85, night);
        let lit = mix(day_cloud, night_cloud, dark) + vec3(0.55, 0.20, 0.08) * glow * (1.0 - 0.7 * clouds);
        // Cerca del horizonte se cierra en bruma gris.
        let cover = max(thick, clouds * clouds * exp(-up * 7.0));
        color = mix(color, lit, cover);
        alpha = max(alpha, cover);
    }
    return vec4(color, alpha);
}
