// Humo, polvo y fuego: un cuadrado que mira a la cámara.
// - Se desvanece al acercarse a lo que tiene detrás (partícula suave), para
//   que no se vea el corte recto contra paredes y suelo.
// - El humo recibe el sol, la sombra y la luz ambiente; el fuego brilla solo.
// - Se hace transparente pegado a la cámara, para no tapar el impacto.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings as view_bindings,
    mesh_view_types,
    pbr_types,
    pbr_functions,
    shadows,
    view_transformations,
};
@if(DEPTH_PREPASS)
import bevy_pbr::prepass::utils::prepass_depth;

struct Puff {
    color: vec4<f32>,
    // x: metros de fundido con el fondo; y: metros de fundido con la cámara;
    // z: 1 = lo ilumina la escena, 0 = brilla solo; w: 1 = suma (fuego).
    params: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> puff: Puff;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var tex_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var color = puff.color * textureSample(tex, tex_sampler, in.uv);
    let to_eye = view_bindings::view.world_position.xyz - in.world_position.xyz;
    let dist = length(to_eye);
    let view_z = view_transformations::depth_ndc_to_view_z(in.position.z);

    @if(DEPTH_PREPASS) {
        let behind = view_transformations::depth_ndc_to_view_z(prepass_depth(in.position, 0u));
        color.a *= smoothstep(0.0, 1.0, (view_z - behind) / max(puff.params.x, 0.001));
    }
    if (puff.params.y > 0.0) {
        color.a *= smoothstep(0.25, 1.0, dist / puff.params.y);
    }

    if (puff.params.z > 0.5) {
        // El humo dispersa la luz en todas direcciones: no depende de hacia
        // dónde mire el cuadrado.
        var light = view_bindings::lights.ambient_color.rgb;
        let n = to_eye / max(dist, 0.001);
        for (var i = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
            let sun = view_bindings::lights.directional_lights[i];
            var lit = 1.0;
            if ((sun.flags & mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
                lit = shadows::fetch_directional_shadow(i, in.world_position, n, view_z, in.position.xy);
            }
            light += sun.color.rgb * lit * 0.16;
        }
        color = vec4(color.rgb * light * view_bindings::view.exposure, color.a);
    }

    var pbr = pbr_types::pbr_input_new();
    var mode = pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_BLEND;
    if (puff.params.w > 0.5) {
        mode = pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_ADD;
    }
    pbr.material.flags = mode | pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    pbr.world_position = in.world_position;
    pbr.frag_coord = in.position;
    var out: FragmentOutput;
    out.color = pbr_functions::main_pass_post_lighting_processing(pbr, color);
    return out;
}
