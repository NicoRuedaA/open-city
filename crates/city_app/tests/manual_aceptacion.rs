//! Tests de aceptación de disparo MANUAL (petición de Nico, 2026-12-19): marcados
//! `#[ignore]` para que `cargo test` normal no los ejecute. Se lanzan cuando él
//! quiera con `tools/tests-manuales.sh` o `cargo test -- --ignored manual_`.
//! Cubren los criterios del documento 06 §5 que no tenían test propio; el resto
//! ya tiene test automático en el repo y el script los incluye por nombre.

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

/// Gente del juego (`npcs/fabrica`) y jugador (Rocketbox): presupuestos de
/// triángulos por LOD y de texturas GPU de los manifiestos, y coincidencia con
/// las identidades que usa el juego.
#[test]
#[ignore = "manual: tools/tests-manuales.sh"]
fn manual_rocketbox_residentes_presupuesto() {
    let read = |folder: &str| -> Vec<serde_json::Value> {
        let path = format!("{ASSETS}/{folder}/manifiesto.json");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let m: serde_json::Value = serde_json::from_str(&text).unwrap();
        m["identities"].as_array().unwrap().clone()
    };
    let mut identities = read("npcs");
    let player = city_app::rocketbox::DEFAULT_PLAYER_IDENTITY;
    identities.extend(read("rocketbox").into_iter().filter(|id| id["id"] == player));
    let max_tris = [15_000u64, 5_000, 2_500];
    let mut total_gpu = 0u64;
    let mut names = Vec::new();
    for id in &identities {
        let name = id["id"].as_str().unwrap();
        names.push(name);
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
    let game: Vec<&str> = city_app::rocketbox::cast().identities.iter().map(|own| own.id.as_str()).collect();
    assert_eq!(names, game, "manifiesto y juego deben coincidir");
    println!("{} identidades residentes, {:.1} MB de texturas GPU", identities.len(), total_gpu as f64 / 1e6);
}
