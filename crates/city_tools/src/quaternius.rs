//! Modelos Quaternius (CC0): armas del jugador y cocina/baño de los pisos
//! tipo héroe. Importación con `tools/quaternius/import.py` (descarga de
//! Poly Pizza con hash fijado; el interior se normaliza a metros con
//! Blender hi/lo y se recolorea); aquí se valida el resultado como
//! comprobación 11 de `validate`.

use crate::meshy::check_glb;
use crate::{Report, Status};
use std::path::Path;

/// Presupuesto del interior Quaternius (budgets.toml): pieza de
/// cocina/baño hi ≤ 1.000 triángulos, lo ≤ 500, sin texturas (color
/// plano), cambio hi/lo a 25 m en `city_render::interior`.
const MAX_HI_TRIS: u64 = 1_000;
const MAX_LO_TRIS: u64 = 500;
const EXPECTED_INTERIOR: [&str; 8] = [
    "cocina_nevera",
    "cocina_horno",
    "cocina_fregadero",
    "bano_wc",
    "bano_banera",
    "bano_lavabo",
    "bano_lavadora",
    "bano_toallero",
];

/// Comprobación 11 de `validate`: manifiesto Quaternius, licencia CC0
/// por modelo, presupuestos del interior y GLB limpio para Bevy con
/// nodos hi/lo. Con LFS sin descargar, no aplica.
pub fn validate(root: &Path, report: &mut Report) {
    let dir = root.join("assets/quaternius");
    let manifest_path = dir.join("manifiesto.json");
    let Ok(text) = std::fs::read_to_string(&manifest_path) else {
        report.add(
            "quaternius",
            11,
            Status::Error,
            "falta assets/quaternius/manifiesto.json (python3 tools/quaternius/import.py)".into(),
        );
        return;
    };
    let manifest: serde_json::Value = match serde_json::from_str(&text) {
        Ok(m) => m,
        Err(e) => {
            report.add("quaternius", 11, Status::Error, format!("manifiesto.json: {e}"));
            return;
        }
    };
    let license_ok = std::fs::read_to_string(dir.join("README.md"))
        .is_ok_and(|l| l.contains("Quaternius") && l.contains("CC0"));
    if !license_ok {
        report.add(
            "quaternius",
            11,
            Status::Error,
            "README.md ausente o sin la nota de licencia CC0 de Quaternius".into(),
        );
    }
    let models = manifest["models"].as_array().cloned().unwrap_or_default();
    let mut errors = 0;
    let mut lfs_pending = false;
    for expected in EXPECTED_INTERIOR {
        if !models.iter().any(|m| m["name"] == expected) {
            errors += 1;
            report.add(
                "quaternius",
                11,
                Status::Error,
                format!("falta el modelo de interior {expected} en el manifiesto"),
            );
        }
    }
    for model in &models {
        let name = model["name"].as_str().unwrap_or("?");
        if model["license"] != "CC0-1.0" || model["poly_pizza_id"].as_str().is_none() {
            errors += 1;
            report.add(
                "quaternius",
                11,
                Status::Error,
                format!("{name}: sin procedencia Quaternius CC0 en el manifiesto"),
            );
        }
        if !EXPECTED_INTERIOR.contains(&name) {
            continue; // armas: sin nodos hi/lo, presupuesto propio en el manifiesto
        }
        for (key, max) in [("hi_tris", MAX_HI_TRIS), ("lo_tris", MAX_LO_TRIS)] {
            let tris = model[key].as_u64().unwrap_or(u64::MAX);
            if tris > max {
                errors += 1;
                report.add(
                    "quaternius",
                    11,
                    Status::Error,
                    format!("{name} {key}: {tris} tris > {max}"),
                );
            }
        }
        let glb_path = dir.join(model["file"].as_str().unwrap_or(""));
        match check_glb(&glb_path, name) {
            Ok(()) => {}
            Err(e) if e == "lfs" => lfs_pending = true,
            Err(e) => {
                errors += 1;
                report.add("quaternius", 11, Status::Error, format!("{name}: {e}"));
            }
        }
    }
    if errors == 0 && license_ok {
        if lfs_pending {
            report.add(
                "quaternius",
                11,
                Status::NotApplicable,
                format!("{} modelos en manifiesto; binarios LFS sin descargar", models.len()),
            );
        } else {
            report.add(
                "quaternius",
                11,
                Status::Ok,
                format!(
                    "{} modelos (armas + cocina/baño), LOD en presupuesto, GLB limpio Bevy, licencia CC0 presente",
                    models.len()
                ),
            );
        }
    }
}
