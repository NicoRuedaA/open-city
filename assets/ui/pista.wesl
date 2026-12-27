// Pista del minijuego de aura: cuatro carriles en perspectiva por los que bajan las notas.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Road {
    // Segundo de la canción, lo que tarda una nota en bajar, lo que dura un golpe y brillo de los bordes.
    time: vec4<f32>,
    // Por carril: pulsado, acierto (1 recién hecho, 0 pasado), fallo y nota larga en marcha.
    lanes: array<vec4<f32>, 4>,
    colors: array<vec4<f32>, 4>,
    // Carril, segundos que le faltan, lo que dura y cómo está (0 no hay, 1 cae, 2 aguantada, 3 perdida).
    notes: array<vec4<f32>, 48>,
}
@group(1) @binding(0) var<uniform> road: Road;

// Iguales que en `minigames/highway.rs`: media anchura abajo, cuánto encoge arriba y altura de la raya.
const HALF: f32 = 0.47;
const FAR: f32 = 0.34;
const HIT_Y: f32 = 0.84;
// Fondo que mide lo mismo que un ancho de pista.
const DEPTH: f32 = 4.6;

fn over(under: vec4<f32>, color: vec3<f32>, a: f32) -> vec4<f32> {
    let k = clamp(a, 0.0, 1.0);
    return vec4(mix(under.rgb, color, k), under.a + (1.0 - under.a) * k);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let small = mix(FAR, 1.0, uv.y);
    let far = 1.0 / small;
    let hit = 1.0 / mix(FAR, 1.0, HIT_Y);
    let top = 1.0 / FAR;
    // De lado a lado de la pista, de -1 a 1; y a cuántos segundos está este punto de la raya.
    let x = (uv.x - 0.5) / (HALF * small);
    let ahead = (far - hit) / (top - hit) * road.time.y;
    let px = 2.0 / (in.size.x * HALF * small);
    if abs(x) > 1.06 {
        return vec4(0.0);
    }
    let fog = smoothstep(0.0, 0.16, uv.y);
    let lane = u32(clamp(floor((x + 1.0) * 2.0), 0.0, 3.0));
    let state = road.lanes[lane];
    let tint = road.colors[lane].rgb;
    let in_lane = (x + 1.0) * 2.0 - f32(lane) - 0.5;

    var c = vec4(vec3(0.012, 0.014, 0.03) + 0.012 * f32(lane % 2u), 0.86);
    // Columna de luz al pulsar; roja si se ha fallado.
    let rise = exp(-max(ahead, 0.0) / road.time.y * 3.2);
    c = over(c, tint, (0.10 * state.x + 0.30 * state.y + 0.22 * state.w) * rise * (1.0 - abs(in_lane)));
    c = over(c, vec3(0.9, 0.04, 0.04), 0.45 * state.z * rise);
    // Una raya por golpe, más marcada en cada compás.
    let beat = (road.time.x + ahead) / road.time.z;
    let near = abs(beat - round(beat)) * road.time.z / road.time.y * (top - hit) * DEPTH;
    let strong = f32(abs(round(beat) - 4.0 * round(round(beat) / 4.0)) < 0.5);
    c = over(c, vec3(0.55, 0.6, 0.8), (0.12 + 0.3 * strong) * (1.0 - smoothstep(0.012, 0.012 + 3.0 * px, near)));
    // Entre carriles.
    let side = abs(fract((x + 1.0) * 2.0 + 0.5) - 0.5) / 2.0;
    c = over(c, vec3(0.45, 0.5, 0.7), 0.35 * (1.0 - smoothstep(0.004, 0.004 + 1.5 * px, side)));
    // La raya donde hay que pulsar, con un aro por tecla.
    let deep = (far - hit) * DEPTH;
    c = over(c, vec3(0.85, 0.9, 1.0), 0.55 * (1.0 - smoothstep(0.014, 0.014 + 3.0 * px, abs(deep))));
    let ring = length(vec2(in_lane * 0.5, deep));
    c = over(c, vec3(0.01, 0.01, 0.02), 0.9 * (1.0 - smoothstep(0.2, 0.2 + 2.0 * px, ring)));
    c = over(c, tint, (0.25 + 0.6 * state.x) * (1.0 - smoothstep(0.13, 0.13 + 2.0 * px, ring)) * (0.4 + 0.6 * state.x));
    c = over(c, tint, 1.0 - smoothstep(0.022, 0.022 + 2.0 * px, abs(ring - 0.18)));

    // Notas: primero las colas de las largas y después las cabezas.
    for (var i = 0u; i < 48u; i++) {
        let n = road.notes[i];
        if n.w < 0.5 || u32(n.x) != lane || n.z <= 0.0 {
            continue;
        }
        let start = select(n.y, 0.0, n.w == 2.0);
        if ahead >= start && ahead <= n.y + n.z {
            let live = select(select(tint, tint * 1.4 + 0.25, n.w == 2.0), vec3(0.25), n.w == 3.0);
            c = over(c, live, 0.9 * (1.0 - smoothstep(0.055, 0.055 + 2.0 * px, abs(in_lane) * 0.5)));
        }
    }
    for (var i = 0u; i < 48u; i++) {
        let n = road.notes[i];
        if n.w < 0.5 || n.w == 2.0 || u32(n.x) != lane {
            continue;
        }
        let d = length(vec2(in_lane * 0.5, (far - (hit + n.y / road.time.y * (top - hit))) * DEPTH));
        let own = select(tint, vec3(0.22), n.w == 3.0);
        c = over(c, vec3(0.0), 0.9 * (1.0 - smoothstep(0.215, 0.215 + 2.0 * px, d)));
        c = over(c, own, 1.0 - smoothstep(0.19, 0.19 + 2.0 * px, d));
        c = over(c, mix(own, vec3(1.0), 0.85), 1.0 - smoothstep(0.09, 0.09 + 2.0 * px, d));
    }
    // Estallido del acierto: un aro que se abre.
    let burst = 1.0 - state.y;
    c = over(c, mix(tint, vec3(1.0), 0.5), state.y * (1.0 - smoothstep(0.03, 0.07, abs(ring - 0.16 - 0.22 * burst))));
    c = over(c, vec3(1.0), 0.8 * max(state.y - 0.6, 0.0) * 2.5 * (1.0 - smoothstep(0.1, 0.2, ring)));
    // Bordes, que brillan con la racha.
    let edge = abs(abs(x) - 1.0);
    c = over(c, mix(vec3(0.5, 0.55, 0.75), vec3(0.75, 0.42, 1.0), road.time.w), 1.0 - smoothstep(0.012, 0.012 + 2.0 * px, edge));
    c = over(c, vec3(0.75, 0.42, 1.0), 0.6 * road.time.w * (1.0 - smoothstep(0.0, 0.06, edge)));
    c.a *= select(1.0, 1.0 - smoothstep(0.03, 0.06, abs(x) - 1.0), abs(x) > 1.0) * f32(abs(x) < 1.0 + 0.02 + 0.04 * road.time.w);
    return vec4(c.rgb, c.a * fog);
}
