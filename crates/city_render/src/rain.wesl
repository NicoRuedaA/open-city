// Lluvia: rayas que caen en una caja alrededor de la cámara y, con el otro
// modo, aros de salpicadura en el suelo. Todo se calcula aquí: la malla solo
// trae un punto al azar por gota y la esquina de su cuadrado.
import bevy_pbr::render::{
    mesh_view_bindings::{view, globals},
    view_transformations::position_world_to_clip,
};

struct Rain {
    // Lluvia, noche, altura del suelo y 1 si son salpicaduras.
    state: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rain: Rain;

struct In {
    @location(0) seed: vec3<f32>,
    @location(2) corner: vec2<f32>,
}

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Transparencia y edad de la salpicadura.
    @location(1) look: vec2<f32>,
}

const BOX: vec3<f32> = vec3<f32>(30.0, 16.0, 30.0);
const SPEED: f32 = 11.0;
const WIND: vec3<f32> = vec3<f32>(1.3, 0.0, 0.6);

@vertex
fn vertex(in: In) -> Out {
    var out: Out;
    let eye = view.world_position;
    let t = globals.time;
    // Cuantas menos gotas hay, menos llueve.
    let kept = fract(in.seed.x * 91.7 + in.seed.y * 47.3) < rain.state.x;
    var at: vec3<f32>;
    if (rain.state.w > 0.5) {
        let life = 0.32;
        let turn = t / life + in.seed.y * 7.0;
        let n = floor(turn);
        // Cada vez que muere una sale otra en otro sitio.
        let jump = fract(vec2(in.seed.x + n * 0.618, in.seed.z + n * 0.382)) * BOX.xz;
        let xz = eye.xz + (fract((jump - eye.xz) / BOX.xz) - 0.5) * BOX.xz;
        let age = fract(turn);
        let r = (0.015 + 0.055 * age) * 1.5;
        at = vec3(xz.x + (in.corner.x - 0.5) * 2.0 * r, rain.state.z + 0.012, xz.y + (in.corner.y - 0.5) * 2.0 * r);
        out.look = vec2(0.42 * (1.0 - age) * (1.0 - smoothstep(9.0, 15.0, distance(at, eye))), age);
    } else {
        let fall = vec3(0.0, -SPEED * (0.85 + 0.3 * in.seed.x), 0.0) + WIND;
        let p = in.seed * BOX + fall * t;
        let c = eye + (fract((p - eye) / BOX) - 0.5) * BOX;
        let way = normalize(fall);
        let to_eye = eye - c;
        let dist = length(to_eye);
        let side = normalize(cross(way, to_eye));
        // Ni más fina que un píxel, a la resolución que haya, ni más gruesa que una gota de cerca.
        let pixel = 2.0 * dist / (view.clip_from_view[1][1] * view.viewport.w);
        let drop = max(0.0042, dist * 0.0011);
        let wide = max(drop, 1.4 * pixel);
        at = c + side * (in.corner.x - 0.5) * wide + way * (in.corner.y - 0.5) * 0.46;
        let near = smoothstep(0.7, 2.0, dist) * (1.0 - smoothstep(10.0, 15.0, dist));
        // La que se ensancha para no salir a trozos se aclara a cambio.
        out.look = vec2(0.52 * near * mix(1.0, drop / wide, 0.6) * select(0.0, 1.0, c.y > rain.state.z), -1.0);
    }
    out.uv = in.corner;
    out.clip = select(vec4(0.0, 0.0, -1.0, 1.0), position_world_to_clip(at), kept);
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let bright = mix(vec3(0.62, 0.66, 0.70), vec3(0.105, 0.105, 0.115), smoothstep(0.1, 0.8, rain.state.y));
    var a = in.look.x;
    if (in.look.y >= 0.0) {
        let r = length(in.uv - 0.5) * 2.0;
        a *= smoothstep(0.55, 0.80, r) * (1.0 - smoothstep(0.85, 1.0, r));
    } else {
        a *= (1.0 - abs(in.uv.x - 0.5) * 2.0) * smoothstep(0.0, 0.3, in.uv.y) * smoothstep(1.0, 0.7, in.uv.y);
    }
    return vec4(bright, a);
}
