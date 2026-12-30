// Luz precalculada de cada rincón (skylight.rs). Sustituye a `irradiance_volume.wesl` de bevy_pbr 0.20.1
// (MIT o Apache-2.0), del que conserva el recorrido de las rejillas. Cambia tres cosas:
//
// - Cada zona trae dos rejillas iguales, la del cielo y la del sol rebotado: aquí se suman, no se
//   promedian.
// - Donde no llega ninguna, y en el borde de las que hay, sigue la luz del cielo de siempre. El del motor
//   deja a negro todo lo que queda fuera.
// - Se mira un poco por delante de la superficie, para no coger la luz del otro lado del muro.
import package::light_probe::{light_probe_iterator_new, light_probe_iterator_next};
import package::render::mesh_view_bindings::{
    irradiance_volumes,
    irradiance_volume,
    irradiance_volume_sampler,
    light_probes,
};
import package::render::mesh_view_bindings as bindings;
import package::render::clustered_forward::ClusterableObjectIndexRanges;
import bevy_render::maths::quat_rotate;

/// Tres cuartos del paso de rejilla (`skylight::CELL`), en metros. Igual que en `light_bake.rs`.
const AHEAD: f32 = 1.5;

/// Luz del cielo abierto para una superficie que mira hacia `N`.
@if(ENVIRONMENT_MAP)
fn open_sky(N: vec3<f32>) -> vec3<f32> {
    if (light_probes.view_cubemap_index < 0) {
        return vec3(0.0);
    }
    var dir = quat_rotate(light_probes.view_rotation, N);
    // Los cubos de cielo van al revés en z.
    dir.z = -dir.z;
    @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    let sky = textureSampleLevel(bindings::diffuse_environment_maps[light_probes.view_cubemap_index], bindings::environment_map_sampler, dir, 0.0).rgb;
    @else
    let sky = textureSampleLevel(bindings::diffuse_environment_map, bindings::environment_map_sampler, dir, 0.0).rgb;
    return sky * light_probes.intensity_for_view;
}
@else
fn open_sky(N: vec3<f32>) -> vec3<f32> {
    return vec3(0.0);
}

@if(IRRADIANCE_VOLUMES_ARE_USABLE)
fn irradiance_volume_light(
    world_position: vec3<f32>,
    N: vec3<f32>,
    clusterable_object_index_ranges: ptr<function, ClusterableObjectIndexRanges>,
) -> vec3<f32> {
    var iterator = light_probe_iterator_new(
        world_position,
        /*is_irradiance_volume=*/ true,
        clusterable_object_index_ranges,
    );
    // Cada zona cuenta dos veces: una por rejilla.
    var covered = 0.0;
    var light = vec3(0.0);
    let NN = N * N;
    while (true) {
        var found = light_probe_iterator_next(&iterator);
        if (found.texture_index < 0) {
            break;
        }
        @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
        let grid = irradiance_volumes[found.texture_index];
        @else
        let grid = irradiance_volume;

        let atlas = vec3<f32>(textureDimensions(grid));
        let size = vec3<f32>(textureDimensions(grid) / vec3(1u, 2u, 3u));
        let unit = (found.light_from_world * vec4(world_position + N * AHEAD, 1.0)).xyz;
        let uvw = clamp((unit + 0.5) * size, vec3(0.5), size - vec3(0.5)) / atlas;
        // El lado negativo de cada eje está en la mitad de arriba de `y`; los ejes, en tercios de `z`.
        let neg = select(vec3(0.0), vec3(0.5), N < vec3(0.0));
        let x = textureSampleLevel(grid, irradiance_volume_sampler, uvw + vec3(0.0, neg.x, 0.0), 0.0).rgb;
        let y = textureSampleLevel(grid, irradiance_volume_sampler, uvw + vec3(0.0, neg.y, 1.0 / 3.0), 0.0).rgb;
        let z = textureSampleLevel(grid, irradiance_volume_sampler, uvw + vec3(0.0, neg.z, 2.0 / 3.0), 0.0).rgb;
        light += (x * NN.x + y * NN.y + z * NN.z) * found.intensity * found.weight;
        covered += found.weight * 0.5;
    }
    if (covered >= 1.0) {
        return light / covered;
    }
    return light + open_sky(N) * (1.0 - covered);
}
