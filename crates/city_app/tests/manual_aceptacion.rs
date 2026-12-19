//! Tests de aceptación de disparo MANUAL (petición de Nico, 2026-12-19): marcados
//! `#[ignore]` para que `cargo test` normal no los ejecute. Se lanzan cuando él
//! quiera con `tools/tests-manuales.sh` o `cargo test -- --ignored manual_`.
//! Cubren los criterios del documento 06 §5 que no tenían test propio; el resto
//! ya tiene test automático en el repo y el script los incluye por nombre.

use city_app::pedestrian_gen::PedestrianLibrary;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

/// Peatones generados (MakeHuman CC0): 200 semillas, presupuesto de triángulos,
/// variación real de parámetros y malla construible sin ventana.
#[test]
#[ignore = "manual: tools/tests-manuales.sh"]
fn manual_peatones_generados_presupuesto_y_variacion() {
    let lib = PedestrianLibrary::load(std::path::Path::new(ASSETS)).expect("assets/pedestrians");
    let mut max_tris = 0;
    let mut conjuntos = std::collections::BTreeSet::new();
    let mut peinados = std::collections::BTreeSet::new();
    let mut sexos = (0, 0);
    for seed in 0..200u64 {
        let p = lib.params(seed * 7919 + 13);
        assert_eq!(
            p,
            lib.params(seed * 7919 + 13),
            "determinista por semilla"
        );
        let tris = lib.triangles(&p);
        max_tris = max_tris.max(tris);
        assert!(tris <= 14_500, "semilla {seed}: {tris} triángulos > 14.500");
        conjuntos.insert(p.conjunto);
        peinados.insert(p.peinado);
        if p.sexo > 0.5 {
            sexos.1 += 1
        } else {
            sexos.0 += 1
        }
        if seed < 8 {
            let mesh = lib.mesh(&p);
            assert!(
                mesh.count_vertices() > 4_000,
                "vértices: {}",
                mesh.count_vertices()
            );
            // Marcha: pesos de hueso presentes y normalizados (sin vértices
            // huérfanos que colapsen al origen al animar).
            let pesos = mesh
                .attribute(bevy::prelude::Mesh::ATTRIBUTE_JOINT_WEIGHT)
                .expect("pesos de hueso");
            assert!(mesh.attribute(bevy::prelude::Mesh::ATTRIBUTE_JOINT_INDEX).is_some());
            if let bevy::mesh::VertexAttributeValues::Float32x4(pesos) = pesos {
                assert_eq!(pesos.len(), mesh.count_vertices());
                for w in pesos {
                    let suma: f32 = w.iter().sum();
                    assert!((suma - 1.0).abs() < 0.01, "pesos sin normalizar: {w:?}");
                }
            } else {
                panic!("formato de pesos inesperado");
            }
        }
    }
    println!(
        "máx. triángulos/peatón vestido: {max_tris}; conjuntos: {}; peinados: {}; sexos: {sexos:?}",
        conjuntos.len(),
        peinados.len()
    );
    assert!(conjuntos.len() >= 8, "variedad de conjuntos: {conjuntos:?}");
    assert!(peinados.len() >= 4, "variedad de peinados: {peinados:?}");
    assert!(
        sexos.0 > 50 && sexos.1 > 50,
        "ambos sexos presentes: {sexos:?}"
    );
}
