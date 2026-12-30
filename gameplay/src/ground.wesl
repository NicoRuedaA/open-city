// Suelo de pruebas: una línea fina cada metro, otra gruesa cada diez y otra de color cada cien. Los
// ejes del centro van en rojo (este-oeste) y azul (norte-sur).
import bevy_pbr::render::{
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
};

// x: medio lado del cuadrado (m).
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> ground: vec4<f32>;

// Cuánto de línea hay en `p`, con líneas de `width` metros cada `step`. De lejos se funden en su media
// en vez de parpadear.
fn lines(p: vec2<f32>, d: vec2<f32>, step: f32, width: f32) -> f32 {
    let uv = p / step;
    let spread = d / step;
    let w = width / step;
    let drawn = clamp(vec2(w), spread, vec2(0.5));
    let soft = spread * 1.5;
    let away = 1.0 - abs(fract(uv) * 2.0 - 1.0);
    var g = 1.0 - smoothstep(drawn - soft, drawn + soft, away);
    g *= clamp(vec2(w) / drawn, vec2(0.0), vec2(1.0));
    g = mix(g, vec2(w), clamp(spread * 2.0 - 1.0, vec2(0.0), vec2(1.0)));
    return mix(g.x, 1.0, g.y);
}

fn axis(x: f32, d: f32, width: f32) -> f32 {
    let drawn = max(width, d);
    return (1.0 - smoothstep(drawn - d, drawn + d, abs(x))) * clamp(width / drawn, 0.0, 1.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    let dx = dpdx(p);
    let dy = dpdy(p);
    let d = max(vec2(length(vec2(dx.x, dy.x)), length(vec2(dx.y, dy.y))), vec2(1e-5));
    var color = pbr.material.base_color.rgb;
    // Cuadros de diez metros, apenas distintos: ayudan a ver que se avanza.
    let cell = floor(p / 10.0);
    let odd = abs((cell.x + cell.y) % 2.0);
    color *= mix(1.0, 1.0 + 0.16 * odd, 1.0 - smoothstep(1.0, 6.0, max(d.x, d.y)));
    if (max(abs(p.x), abs(p.y)) < ground.x) {
        color = mix(color, vec3(0.20, 0.21, 0.23), lines(p, d, 1.0, 0.03) * 0.75);
        color = mix(color, vec3(0.42, 0.44, 0.47), lines(p, d, 10.0, 0.10));
        color = mix(color, vec3(0.80, 0.55, 0.10), lines(p, d, 100.0, 0.22));
        color = mix(color, vec3(0.75, 0.06, 0.05), axis(p.y, d.y, 0.12));
        color = mix(color, vec3(0.05, 0.18, 0.80), axis(p.x, d.x, 0.12));
    }
    pbr.material.base_color = vec4(color, 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
