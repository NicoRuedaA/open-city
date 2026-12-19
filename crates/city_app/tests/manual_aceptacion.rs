//! Tests de aceptación de disparo MANUAL (petición de Nico, 2026-12-19): marcados
//! `#[ignore]` para que `cargo test` normal no los ejecute. Se lanzan cuando él
//! quiera con `tools/tests-manuales.sh` o `cargo test -- --ignored manual_`.
//! Cubren los criterios del documento 06 §5 que no tenían test propio; el resto
//! ya tiene test automático en el repo y el script los incluye por nombre.

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

/// Personajes Rocketbox (fase 2): selección residente ≤ 24 identidades,
/// sin Police_Male_05/06 (gorra de capitán blanco), presupuestos de
/// triángulos por LOD y de texturas GPU del manifiesto, y coincidencia
/// con las identidades que usa el juego.
#[test]
#[ignore = "manual: tools/tests-manuales.sh"]
fn manual_rocketbox_residentes_presupuesto() {
    let text = std::fs::read_to_string(format!("{ASSETS}/rocketbox/manifiesto.json"))
        .expect("assets/rocketbox/manifiesto.json");
    let m: serde_json::Value = serde_json::from_str(&text).unwrap();
    let identities = m["identities"].as_array().unwrap();
    assert!(identities.len() <= 24, "{} identidades residentes > 24", identities.len());
    let max_tris = [15_000u64, 5_000, 2_500];
    let mut total_gpu = 0u64;
    let mut names = Vec::new();
    for id in identities {
        let name = id["id"].as_str().unwrap();
        names.push(name);
        assert!(name != "Police_Male_05" && name != "Police_Male_06", "{name}: gorra de capitán blanco, fuera");
        for (lod, max) in max_tris.iter().enumerate() {
            let tris = id["lods"][lod]["tris"].as_u64().unwrap();
            assert!(tris <= *max, "{name} lod{lod}: {tris} > {max}");
        }
        let gpu = id["texture_gpu_bytes"].as_u64().unwrap();
        assert!(gpu <= 12_000_000, "{name}: texturas GPU {gpu} > 12 MB");
        total_gpu += gpu;
        let clips: Vec<&str> = id["clips"].as_array().unwrap().iter().filter_map(|c| c.as_str()).collect();
        assert!(clips.contains(&"walk") && clips.contains(&"idle_breathe"), "{name}: clips {clips:?}");
    }
    assert!(total_gpu <= 216_000_000, "texturas residentes {total_gpu} > ~216 MB");
    let game: Vec<&str> = city_app::rocketbox::IDENTITIES.iter().map(|(id, _)| *id).collect();
    assert_eq!(names, game, "manifiesto y juego deben coincidir");
    println!(
        "{} identidades residentes, {:.1} MB de texturas GPU",
        identities.len(),
        total_gpu as f64 / 1e6
    );
}
