// Desgaste de los modelos de la ciudad (weathered.rs). Todo sale de la posición en el mundo, en metros.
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
    mesh_view_bindings::view,
};

import bevy_pbr::render::mesh_bindings::mesh;
@if(BINDLESS)
import bevy_render::bindless::bindless_textures_2d;

struct Wear {
    /// Esquina de la rejilla de alturas (x, z) y lado de su celda.
    field: vec4<f32>,
    /// Relieve de las juntas (m), cambio de tono, churretes y suciedad a ras de suelo.
    wear: vec4<f32>,
    /// Rugosidad de lo gastado y de lo sano, 1 si es un suelo y 1 si ya trae relieve.
    finish: vec4<f32>,
};

@if(BINDLESS) {
struct WearIndices {
    numbers: u32,        // 50
    ground: u32,         // 51
    ground_sampler: u32, // 52
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage> wear_indices: array<WearIndices>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> wear_numbers: array<Wear>;
}
@else {
@group(constants::MATERIAL_BIND_GROUP) @binding(50) var<uniform> wear_numbers: Wear;
@group(constants::MATERIAL_BIND_GROUP) @binding(51) var ground_map: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(52) var ground_sampler: sampler;
}

const LUM: vec3<f32> = vec3(0.2126, 0.7152, 0.0722);

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

/// Manchas suaves de 0 a 1, de más o menos un metro.
fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), u.x), mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), u.x), mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

/// Una celda del mapa de alturas. Se pide por su número y no pasando la textura a la función: así lo hace el motor.
fn cell(ground: u32, at: vec2<i32>) -> f32 {
    @if(BINDLESS)
    return textureLoad(bindless_textures_2d[ground], at, 0).r;
    @if(!BINDLESS)
    return textureLoad(ground_map, at, 0).r;
}

/// Altura de la calle bajo un punto.
fn street(ground: u32, field: vec4<f32>, p: vec2<f32>) -> f32 {
    @if(BINDLESS)
    let size = vec2<i32>(textureDimensions(bindless_textures_2d[ground]));
    @if(!BINDLESS)
    let size = vec2<i32>(textureDimensions(ground_map));
    let g = clamp((p - field.xy) / field.z, vec2(0.0), vec2<f32>(size - 1));
    let i = vec2<i32>(floor(g));
    let j = min(i + 1, size - 1);
    let f = g - floor(g);
    let a = mix(cell(ground, i), cell(ground, vec2(j.x, i.y)), f.x);
    let b = mix(cell(ground, vec2(i.x, j.y)), cell(ground, j), f.x);
    return mix(a, b, f.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    @if(BINDLESS)
    let mine = wear_indices[mesh[in.instance_index].material_and_lightmap_bind_group_slot & 0xffffu];
    @if(BINDLESS)
    let look = wear_numbers[mine.numbers];
    @if(!BINDLESS)
    let look = wear_numbers;
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let flat_n = normalize(in.world_normal);
    // Cuánto ocupa un píxel, en metros: lo más fino se apaga antes de que parpadee.
    let px = dpdx(p);
    let py = dpdy(p);
    let pixel = max(length(px), length(py));
    var color = pbr.material.base_color.rgb;
    // Lo ya pulido (cristales pintados en la misma textura) se queda como está.
    let matte = smoothstep(0.35, 0.55, pbr.material.perceptual_roughness);

    let large = noise(p * 0.27);
    let mid = noise(p * 1.3 + 17.0);
    let small = mix(0.5, noise(p * 7.0 + 5.0), 1.0 - smoothstep(0.04, 0.12, pixel));
    let fine = mix(0.5, noise(p * 38.0), 1.0 - smoothstep(0.006, 0.02, pixel));

    let floor_like = look.finish.z;
    // Un suelo visto de lejos y a ras estira las manchas en ondas: ahí se queda liso.
    let calm = select(1.0, 1.0 - smoothstep(0.01, 0.05, pixel), floor_like > 0.5);

    // Tono: grandes manchas suaves y otras menudas.
    let shade = (large - 0.5) * 1.1 + (mid - 0.5) * 0.7 + (small - 0.5) * 0.4;
    color *= 1.0 + look.wear.y * 1.6 * shade * matte * mix(0.35, 1.0, calm);

    let wall = 1.0 - smoothstep(0.35, 0.7, abs(flat_n.y));
    if (floor_like > 0.5) {
        // Manchas de pisadas, chicles y aceite.
        let stain = smoothstep(0.60, 0.85, noise(p * 0.55 + 40.0)) * 0.6 + smoothstep(0.80, 0.90, noise(p * 3.1 + 9.0)) * 0.4;
        color *= 1.0 - 0.28 * stain * calm;
    } else if (wall > 0.0) {
        let across = dot(p.xz, normalize(vec2(-flat_n.z, flat_n.x) + vec2(1e-5, 0.0)));
        // Churretes: franjas que bajan, rotas a trozos.
        let run = noise(vec3(across * 2.6, p.y * 0.16, 3.0)) * 0.65 + noise(vec3(across * 8.0, p.y * 0.35, 8.0)) * 0.35;
        let streak = smoothstep(0.56, 0.82, run) * smoothstep(0.30, 0.65, large) * look.wear.z;
        // Salpicaduras y humedad que sube del suelo.
        @if(BINDLESS)
        let above = p.y - street(mine.ground, look.field, p.xz);
        @if(!BINDLESS)
        let above = p.y - street(0u, look.field, p.xz);
        let splash = (1.0 - smoothstep(0.05, 0.35 + 0.9 * mid, above)) * look.wear.w;
        let dirt = clamp(streak * 0.55 + splash * 0.55, 0.0, 0.75) * wall * matte;
        let lum = dot(color, LUM);
        color = mix(color, vec3(lum) * vec3(0.50, 0.44, 0.36), dirt);
    } else {
        // Tejas y azoteas: hollín y líquenes a corros.
        let lichen = smoothstep(0.52, 0.78, mid * 0.6 + small * 0.4) * look.wear.y * 1.5;
        color = mix(color, vec3(dot(color, LUM)) * vec3(0.78, 0.76, 0.66), clamp(lichen, 0.0, 0.5));
    }

    // Brillo desigual: lo más pisado o lavado, más liso. Lo que ya lo traía lo conserva, con variación.
    let polish = clamp(0.5 + (mid - 0.5) * 0.9 + (small - 0.5) * 0.7 + (fine - 0.5) * 0.4, 0.0, 1.0);
    let rough = mix(look.finish.x, look.finish.y, mix(0.3, polish, calm));
    pbr.material.perceptual_roughness = clamp(mix(pbr.material.perceptual_roughness, rough, 0.8 * matte), 0.05, 1.0);

    // Relieve: lo oscuro del dibujo (juntas) queda hundido, y encima, el poro.
    let near = 1.0 - smoothstep(0.004, 0.02, pixel);
    if (near > 0.0 && matte > 0.0) {
        let drawn = select(sqrt(max(dot(pbr.material.base_color.rgb, LUM), 0.0)), 0.0, look.finish.w > 0.5);
        let height = (drawn * 1.6 + fine * 0.22) * look.wear.x;
        let r1 = cross(py, flat_n);
        let r2 = cross(flat_n, px);
        let det = dot(px, r1);
        let slope = sign(det) * (dpdx(height) * r1 + dpdy(height) * r2);
        let bent = abs(det) * pbr.N - slope * near * matte;
        if (dot(bent, bent) > 0.0) {
            pbr.N = normalize(mix(pbr.N, normalize(bent), 0.8));
        }
    }

    pbr.material.base_color = vec4(max(color, vec3(0.0)), pbr.material.base_color.a);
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
