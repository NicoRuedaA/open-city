//! Muebles Poly Haven (CC0) de la habitación piloto: importación con
//! `tools/polyhaven/import.py` (Blender hi/lo + texturas KTX2/BC7 +
//! manifiesto con procedencia); aquí se valida el resultado como
//! comprobación 10 de `validate`, igual que Rocketbox es la 8 y Meshy la 9.

use crate::meshy::{check_glb, check_ktx2};
use crate::{Report, Status};
use std::path::Path;

/// Presupuesto PROVISIONAL (2026-12-20, pendiente de aprobación de Nico;
/// budgets.toml): mueble de interior LOD0 ≤ 15.000 triángulos, LOD1 ≤
/// 4.000, texturas BC7 residentes ≤ 8 MB por modelo y ≤ 64 MB en total
/// (solo residen los de la habitación piloto).
const MAX_HI_TRIS: u64 = 15_000;
const MAX_LO_TRIS: u64 = 4_000;
const MAX_TEXTURE_GPU_BYTES: u64 = 8_000_000;
const MAX_TOTAL_TEXTURE_GPU_BYTES: u64 = 64_000_000;
const EXPECTED_MODELS: [&str; 13] = [
    "sofa",
    "mesa_baja",
    "mueble_tv",
    "tv",
    "estanteria",
    "mesa_comedor",
    "silla_comedor",
    "cama",
    "mesilla",
    "lampara_mesa",
    "sillon",
    "lampara_techo",
    "mesa_auxiliar",
];

/// Comprobación 10 de `validate`: manifiesto Poly Haven, presupuestos, GLB
/// limpio para Bevy (sin extensiones requeridas, nodos hi/lo, imágenes KTX2
/// BC7 externas) y nota de licencia CC0 presente. Con LFS sin descargar,
/// no aplica.
pub fn validate(root: &Path, report: &mut Report) {
    let dir = root.join("assets/polyhaven");
    let manifest_path = dir.join("manifiesto.json");
    let Ok(text) = std::fs::read_to_string(&manifest_path) else {
        report.add(
            "polyhaven",
            10,
            Status::Error,
            "falta assets/polyhaven/manifiesto.json (python3 tools/polyhaven/import.py)".into(),
        );
        return;
    };
    let manifest: serde_json::Value = match serde_json::from_str(&text) {
        Ok(m) => m,
        Err(e) => {
            report.add("polyhaven", 10, Status::Error, format!("manifiesto.json: {e}"));
            return;
        }
    };
    let license_ok = std::fs::read_to_string(dir.join("README.md"))
        .is_ok_and(|l| l.contains("Poly Haven") && l.contains("CC0"));
    if !license_ok {
        report.add(
            "polyhaven",
            10,
            Status::Error,
            "README.md ausente o sin la nota de licencia CC0 de Poly Haven".into(),
        );
    }
    let models = manifest["models"].as_array().cloned().unwrap_or_default();
    let mut errors = 0;
    let mut lfs_pending = false;
    let mut total_gpu = 0u64;
    for expected in EXPECTED_MODELS {
        if !models.iter().any(|m| m["name"] == expected) {
            errors += 1;
            report.add(
                "polyhaven",
                10,
                Status::Error,
                format!("falta el modelo {expected} en el manifiesto"),
            );
        }
    }
    for model in &models {
        let name = model["name"].as_str().unwrap_or("?");
        if model["license"] != "CC0" || model["polyhaven_id"].as_str().is_none() {
            errors += 1;
            report.add(
                "polyhaven",
                10,
                Status::Error,
                format!("{name}: sin procedencia Poly Haven CC0 en el manifiesto"),
            );
        }
        for (key, max) in [("hi_tris", MAX_HI_TRIS), ("lo_tris", MAX_LO_TRIS)] {
            let tris = model[key].as_u64().unwrap_or(u64::MAX);
            if tris > max {
                errors += 1;
                report.add(
                    "polyhaven",
                    10,
                    Status::Error,
                    format!("{name} {key}: {tris} tris > {max}"),
                );
            }
        }
        let gpu = model["texture_gpu_bytes"].as_u64().unwrap_or(u64::MAX);
        total_gpu = total_gpu.saturating_add(gpu);
        if gpu > MAX_TEXTURE_GPU_BYTES {
            errors += 1;
            report.add(
                "polyhaven",
                10,
                Status::Error,
                format!("{name}: texturas GPU por encima de presupuesto"),
            );
        }
        let glb_path = dir.join(model["file"].as_str().unwrap_or(""));
        match check_glb(&glb_path, name) {
            Ok(()) => {}
            Err(e) if e == "lfs" => lfs_pending = true,
            Err(e) => {
                errors += 1;
                report.add("polyhaven", 10, Status::Error, format!("{name}: {e}"));
            }
        }
        for tex in model["textures"].as_array().cloned().unwrap_or_default() {
            let tex_path = dir.join(tex["file"].as_str().unwrap_or(""));
            match check_ktx2(&tex_path) {
                Ok(()) => {}
                Err(e) if e == "lfs" => lfs_pending = true,
                Err(e) => {
                    errors += 1;
                    report.add(
                        "polyhaven",
                        10,
                        Status::Error,
                        format!("{name} textura {}: {e}", tex["file"]),
                    );
                }
            }
        }
    }
    if total_gpu > MAX_TOTAL_TEXTURE_GPU_BYTES {
        errors += 1;
        report.add(
            "polyhaven",
            10,
            Status::Error,
            format!("texturas GPU totales {total_gpu} > {MAX_TOTAL_TEXTURE_GPU_BYTES}"),
        );
    }
    if errors == 0 && license_ok {
        if lfs_pending {
            report.add(
                "polyhaven",
                10,
                Status::NotApplicable,
                format!(
                    "{} modelos en manifiesto; binarios LFS sin descargar",
                    models.len()
                ),
            );
        } else {
            report.add(
                "polyhaven",
                10,
                Status::Ok,
                format!(
                    "{} modelos, LOD/texturas en presupuesto, GLB limpio Bevy, licencia CC0 presente",
                    models.len()
                ),
            );
        }
    }
}
