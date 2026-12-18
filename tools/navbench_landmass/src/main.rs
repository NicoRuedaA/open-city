//! Candidata C de la prueba de NavMesh (documento 02 §4): generación con `rerecast` 0.5.1 +
//! rutas con `landmass` 0.9.4 (núcleo de `bevy_landmass` 0.13). Por región (planta).
//! Ejecutar: `cargo run --release`.

#[path = "../../navbench/src/geom.rs"]
mod geom;
use geom::*;
use landmass::{Archipelago, ArchipelagoOptions, FromAgentRadius, Island, NavigationMesh, PermittedAnimationLinks, PathStep, Transform, XYZ};
use glam30::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// Juego (Y arriba) → landmass `XYZ` (Z arriba): (x, y, z) → (x, −z, y), que conserva la
/// orientación (rotación de 90° sobre X).
fn to_lm(v: [f32; 3]) -> Vec3 {
    Vec3::new(v[0], -v[2], v[1])
}

fn build(t: &Tris, region: usize) -> Archipelago<XYZ> {
    let (poly, _detail) = build_region(t, FLOORS[region]);
    let (verts, polys) = polygons(&poly);
    let mesh = NavigationMesh::<XYZ> {
        vertices: verts.into_iter().map(to_lm).collect(),
        polygon_type_indices: vec![0; polys.len()],
        polygons: polys,
        height_mesh: None,
    };
    let valid = mesh.validate().expect("NavigationMesh válida");
    let mut arch = Archipelago::<XYZ>::new(ArchipelagoOptions::from_agent_radius(AGENT_RADIUS));
    arch.add_island(Island::new(Transform { translation: Vec3::ZERO, rotation: 0.0 }, Arc::new(valid)));
    arch.update(0.0);
    arch
}

fn main() {
    let intact = load(&excluded(true, &[]));
    let broken = load(&excluded(true, &CASCADE_FROM_100));
    println!("C rerecast + landmass");
    let (ms, archs) = median_ms(11, || (0..3).map(|r| build(&intact, r)).collect::<Vec<_>>());
    println!("  generación 3 regiones: {ms:.2} ms");
    let (ms, _) = median_ms(11, || (1..3).map(|r| build(&broken, r)).collect::<Vec<_>>());
    println!("  regeneración tras WallBreached 100 (regiones P1 y P2): {ms:.2} ms");
    let costs = HashMap::new();
    for (label, r, a, b) in QUERIES {
        let arch = &archs[r];
        let sd = <XYZ as landmass::CoordinateSystem>::SampleDistance::from_agent_radius(AGENT_RADIUS);
        let (ms, p) = median_ms(1001, || {
            let pa = arch.sample_point(to_lm(a), &sd).ok()?;
            let pb = arch.sample_point(to_lm(b), &sd).ok()?;
            arch.find_path(&pa, &pb, &costs, PermittedAnimationLinks::All).ok().map(|steps| {
                steps
                    .iter()
                    .filter_map(|s| match s {
                        PathStep::Waypoint(v) => Some([v.x, v.z, -v.y]),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
        });
        match p {
            Some(p) => println!("    {label}: {ms:.4} ms, {} tramos, {:.2} m", p.len(), path_len(a, &p)),
            None => println!("    {label}: {ms:.4} ms, SIN RUTA"),
        }
    }
}
