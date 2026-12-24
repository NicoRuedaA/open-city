// Escombros: el color del vértice tiñe la capa que dice su alfa (el orden es
// el de `rubble::Surface`). El relieve se orienta con las derivadas, así que
// los trozos no necesitan tangentes.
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

const GLASS: i32 = 7;
const EARTH: i32 = 4;
const TILE: i32 = 5;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    var tint = vec4(1.0, 1.0, 1.0, 8.0);
    @if(VERTEX_COLORS) {
        tint = in.color;
    }
    let layer = i32(round(tint.a));
    let uv = in.uv;
    let ux = dpdx(uv);
    let uy = dpdy(uv);
    let px = dpdx(in.world_position.xyz);
    let py = dpdy(in.world_position.xyz);
    var color = tint.rgb;
    if (layer < GLASS) {
        // La media de la capa (su versión más pequeña) da el tono exacto.
        let mean = textureSampleLevel(albedo_map, map_sampler, vec2(0.5), layer, 12.0).rgb;
        color *= textureSampleGrad(albedo_map, map_sampler, uv, layer, ux, uy).rgb / max(mean, vec3(0.02));
        let arm = textureSampleGrad(arm_map, map_sampler, uv, layer, ux, uy).rgb;
        pbr.material.perceptual_roughness = clamp(arm.g, 0.3, 1.0);
        pbr.diffuse_occlusion = min(pbr.diffuse_occlusion, vec3(arm.r));
        pbr.specular_occlusion = min(pbr.specular_occlusion, arm.r);
        let n = textureSampleGrad(relief_map, map_sampler, uv, layer, ux, uy).xyz * 2.0 - 1.0;
        let turn = sign(ux.x * uy.y - uy.x * ux.y);
        let t = (px * uy.y - py * ux.y) * turn;
        let b = (px * uy.x - py * ux.x) * turn;
        if (dot(t, t) > 0.0 && dot(b, b) > 0.0) {
            pbr.N = normalize(n.x * normalize(t) + n.y * normalize(b) + max(n.z, 0.05) * pbr.N);
        }
        // Polvo del derrumbe posado en lo que mira hacia arriba.
        if (layer != EARTH) {
            let dust = smoothstep(0.55, 0.98, pbr.N.y) * select(0.38, 0.15, layer == TILE) * arm.r;
            color = mix(color, vec3(0.36, 0.33, 0.29), dust);
        }
    } else if (layer == GLASS) {
        pbr.material.perceptual_roughness = 0.08;
        pbr.material.reflectance = vec3(0.6);
    }
    pbr.material.base_color = vec4(color, 1.0);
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
