// Césped y tierra: el color del vértice dice cuánta tierra asoma (rojo), lo
// seca que está la hierba (verde), un azar suave (azul) y, si baja de 1, cuánto
// tiran la tierra a caliza y la hierba a paja (alfa). En la frontera gana lo
// que más sobresale, así que la hierba clarea a matas y no en línea recta.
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

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var albedo_map: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var map_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var relief_map: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var arm_map: texture_2d_array<f32>;

const GRASS: i32 = 0;
const EARTH: i32 = 1;
const TILE_M: f32 = 2.4;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    var ground = vec3(0.10, 0.20, 0.5);
    var pale = 0.0;
    @if(VERTEX_COLORS) {
        ground = in.color.rgb;
        pale = 1.0 - in.color.a;
    }
    let uv = in.world_position.xz / TILE_M;
    // La misma hierba girada y a otro tamaño: no se nota que se repite.
    let turned = vec2(uv.x * 0.61 - uv.y * 0.47, uv.x * 0.47 + uv.y * 0.61) + vec2(0.37, 0.11);
    let arm_a = textureSample(arm_map, map_sampler, uv, GRASS).rgb;
    let arm_b = textureSample(arm_map, map_sampler, turned, GRASS).rgb;
    let other = smoothstep(0.40, 0.60, ground.b + 0.3 * (arm_b.b - arm_a.b));
    let grass_a = textureSample(albedo_map, map_sampler, uv, GRASS).rgb;
    let grass_b = textureSample(albedo_map, map_sampler, turned, GRASS).rgb;
    let grass_arm = mix(arm_a, arm_b, other);
    var grass = mix(grass_a, grass_b, other);
    // Tonos ajustados al sol del juego: sin esto la hierba sale lima.
    grass = grass * mix(vec3(0.56, 0.56, 0.72), vec3(1.05, 0.78, 0.95), ground.g);
    var earth = textureSample(albedo_map, map_sampler, uv, EARTH).rgb * vec3(0.60, 0.64, 0.70);
    // El mismo dibujo con otro color: 0,075 y 0,13 son lo que brillan de media la hierba y la tierra.
    let shine = vec3(0.2126, 0.7152, 0.0722);
    grass = mix(grass, vec3(0.50, 0.355, 0.15) * (0.35 + 0.65 * dot(grass, shine) / 0.075), pale);
    earth = mix(earth, vec3(0.47, 0.40, 0.295) * (0.40 + 0.60 * dot(earth, shine) / 0.13), pale);
    let earth_arm = textureSample(arm_map, map_sampler, uv, EARTH).rgb;

    let edge = 4.0 * ground.r * (1.0 - ground.r);
    let bare = smoothstep(0.38, 0.62, ground.r + 0.55 * edge * (earth_arm.b - grass_arm.b));
    let arm = mix(grass_arm, earth_arm, bare);
    let relief = mix(
        textureSample(relief_map, map_sampler, uv, GRASS).xyz,
        textureSample(relief_map, map_sampler, uv, EARTH).xyz,
        bare,
    ) * 2.0 - 1.0;
    // En cuesta, el relieve menudo va sobre la inclinación del suelo.
    pbr.N = normalize(normalize(in.world_normal) * max(relief.z, 0.05) + vec3(relief.x, 0.0, -relief.y));
    pbr.material.base_color = vec4(mix(grass, earth, bare), 1.0);
    pbr.material.perceptual_roughness = clamp(arm.g, 0.3, 1.0);
    pbr.diffuse_occlusion = min(pbr.diffuse_occlusion, vec3(arm.r));
    pbr.specular_occlusion = min(pbr.specular_occlusion, arm.r);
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
