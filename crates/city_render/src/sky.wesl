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
    // Hacia el sol, y 1 si el día también se pinta aquí.
    sun: vec4<f32>,
    // Lo que esparce el aire y el brillo; la calima y la saturación; y la luz que entra (`atmosphere.rs`).
    rayleigh: vec4<f32>,
    mie: vec4<f32>,
    sunlight: vec4<f32>,
    // Color de las nubes de buen tiempo, ya revelado.
    fair: vec4<f32>,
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

// Estrellas: una por celda como mucho, en una rejilla sobre la bóveda.
fn stars(d: vec3<f32>) -> vec3<f32> {
    let p = vec2(atan2(d.z, d.x) * 70.0, asin(clamp(d.y, -1.0, 1.0)) * 90.0);
    let cell = floor(p);
    let h = hash2(cell + 17.0);
    if (h < 0.88) {
        return vec3(0.0);
    }
    let c = cell + 0.25 + 0.5 * vec2(hash2(cell + 3.0), hash2(cell + 9.0));
    let off = (p - c) * vec2(cos(asin(clamp(d.y, -1.0, 1.0))), 1.0);
    let size = fwidth(p.y) * 0.62 + 0.012;
    let twinkle = 0.8 + 0.2 * sin(globals.time * (2.0 + 5.0 * h) + h * 400.0);
    let bright = pow((h - 0.88) / 0.12, 6.0) * 1.3 + 0.07;
    let tint = mix(vec3(1.0, 0.85, 0.7), vec3(0.75, 0.85, 1.0), hash2(cell + 31.0));
    return tint * bright * twinkle * exp(-dot(off, off) / (size * size));
}

// Cielo de día de Preetham, como el `Sky` de three.js (MIT). La misma cuenta que `Air::color` en `atmosphere.rs`,
// que es la que reparte la luz; aquí, además, con el disco del sol y unas nubes sueltas.
fn day(d: vec3<f32>) -> vec3<f32> {
    let rayleigh = sky.rayleigh.rgb;
    let mie = sky.mie.rgb;
    let s = sky.sun.xyz;
    let zenith = max(d.y, 0.0);
    let inverse = 1.0 / (zenith + 0.02739 / (1.0 + zenith * (18.6 + 26.0 * zenith)));
    let through = exp(-(rayleigh * 8400.0 + mie * 1250.0) * inverse);
    let toward = dot(d, s);
    let turned = toward * smoothstep(-0.15, 0.0, d.y) * 0.5 + 0.5;
    let r = rayleigh * (0.0596831 * (1.0 + turned * turned));
    let haze = max(1.0 - 1.64 * toward + 0.6724, 1.0e-4);
    let m = mie * (0.3276 * 0.0795775 / (haze * sqrt(haze)) * smoothstep(-0.06, 0.0, d.y));
    let lit = sky.sunlight.rgb * (r + m) / (rayleigh + mie);
    let base = max(lit * (1.0 - through), vec3(0.0));
    let low = pow(clamp(1.0 - s.y, 0.0, 1.0), 5.0);
    var color = base * sqrt(base) * mix(vec3(1.0), sqrt(max(lit * through, vec3(0.0))), low) * 0.04;
    color += vec3(0.0, 0.0003, 0.00075) + through * 0.004;

    // Disco, más oscuro hacia el borde.
    let edge = clamp(1.0 - 2.0 * (1.0 - toward) / 8.66461e-5, 0.0, 1.0);
    let disc = smoothstep(0.0, 0.1, edge) * (vec3(0.561, 0.479, 0.3568) + vec3(0.6585, 0.7815, 0.9648) * sqrt(edge)) * smoothstep(-0.002, 0.002, d.y);
    color += 760.0 * disc * min(sky.sunlight.rgb * through, vec3(80.0)) * (1.0 - smoothstep(0.2, 0.7, sky.state.y));

    let grey = dot(color, vec3(0.2126, 0.7152, 0.0722));
    var seen = min(mix(vec3(grey), color, sky.mie.w) * sky.rayleigh.w, vec3(90.0));

    // Nubes de buen tiempo, pocas y anchas, con la panza más oscura que el borde del lado del sol.
    if (d.y > 0.0) {
        let p = d.xz * (2.0 / (sqrt(d.y * d.y + 0.015) + d.y)) * 0.30 + vec2(0.0012, 0.0007) * globals.time;
        let body = fbm(p, 7);
        let thick = smoothstep(FAIR_FROM, FAIR_FROM + 0.12, body) * smoothstep(0.0, 0.05, d.y);
        if (thick > 0.0) {
            let edge_lit = saturate(0.5 + 3.0 * (body - fbm(p + s.xz * 0.05, 4)));
            seen = mix(seen, sky.fair.rgb * mix(0.85, 1.15, edge_lit), thick * 0.92);
        }
    }
    return seen;
}

// Cuánto cielo dejan las nubes de buen tiempo: más, menos nubes.
const FAIR_FROM: f32 = 0.56;

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let d = normalize(in.dir);
    let night = sky.state.x;
    let clouds = sky.state.y;
    let up = max(d.y, 0.0);

    // Noche despejada: casi negro arriba y el resplandor de la ciudad abajo.
    var clear = mix(vec3(0.020, 0.026, 0.050), vec3(0.0035, 0.0060, 0.0170), smoothstep(0.0, 0.55, up));
    clear += vec3(0.050, 0.030, 0.014) * exp(-up * 7.0);
    if (sky.sun.w > 0.5) {
        // El de Pucela, más claro: es el de los ojos acostumbrados, no el de una foto.
        clear = mix(vec3(0.087, 0.104, 0.180), vec3(0.017, 0.029, 0.075), smoothstep(0.0, 0.5, up));
    }
    // Sobre ese cielo más claro solo se ven las estrellas de más brillo, y menos.
    clear += select(stars(d), max(stars(d) - 0.10, vec3(0.0)) * 0.7, sky.sun.w > 0.5) * smoothstep(0.03, 0.22, up) * smoothstep(0.6, 1.0, night);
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

    if (sky.sun.w > 0.5) {
        // El día calculado ya trae su ocaso: debajo de la noche va él, y no el cielo de fondo.
        color = day(d) + clear * smoothstep(0.0, 1.0, night);
        alpha = 1.0;
    }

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
