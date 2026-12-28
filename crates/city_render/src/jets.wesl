// Chorros de una fuente: cintas que miran a la cámara y siguen el vuelo del
// agua. La malla trae de dónde sale cada uno, su velocidad y el momento.
import bevy_pbr::render::{
    mesh_view_bindings::{view, globals},
    view_transformations::position_world_to_clip,
};

struct JetWater {
    // x: noche.
    state: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> jet: JetWater;

struct In {
    @location(0) start: vec3<f32>,
    @location(1) speed: vec3<f32>,
    // Segundos desde que sale y lado de la cinta.
    @location(2) info: vec2<f32>,
    // Ancho, lo que se abre por segundo, semilla y parte del recorrido.
    @location(5) shape: vec4<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    // Reloj del agua, lado, parte del recorrido y semilla.
    @location(0) drop: vec4<f32>,
}

fn hash(q: vec2<f32>) -> f32 {
    var p = fract(q * vec2(0.1031, 0.1130));
    p += dot(p, p.yx + 33.33);
    return fract((p.x + p.y) * p.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

@vertex
fn vertex(in: In) -> Out {
    var out: Out;
    let t = in.info.x;
    var p = in.start + in.speed * t;
    p.y -= 4.905 * t * t;
    let way = in.speed - vec3(0.0, 9.81 * t, 0.0);
    let side = cross(way, p - view.world_position);
    p += side / max(length(side), 1e-4) * in.info.y * (in.shape.x + in.shape.y * t);
    out.drop = vec4(globals.time % 600.0 - t, in.info.y, in.shape.w, in.shape.z);
    out.clip = position_world_to_clip(p);
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let x = in.drop.y;
    let age = in.drop.z;
    let seed = in.drop.w;
    let n = noise(vec2(in.drop.x * 24.0 + seed * 31.0, x * 1.6 + seed)) * 0.5 + noise(vec2(in.drop.x * 80.0 + seed * 13.0, x * 5.0 + seed * 3.0)) * 0.55;
    // Cerca de la boca sale entero; luego se rompe en gotas.
    let a = (1.0 - smoothstep(0.25, 1.0, abs(x))) * mix(0.9, smoothstep(0.34, 0.72, n) * 0.9, smoothstep(0.05, 0.4, age)) * (1.0 - 0.3 * age);
    if (a < 0.02) {
        discard;
    }
    let day = vec3(0.80, 0.84, 0.88) * (0.84 + 0.2 * n);
    // De noche la alumbran los focos del fondo.
    let lit = vec3(0.40, 0.44, 0.50) * (0.75 + 0.3 * n);
    return vec4(mix(day, lit, smoothstep(0.1, 0.8, jet.state.x)), a * 0.85);
}
