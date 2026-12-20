//! Modelos Meshy de Nico (bus, tren, taxi, marquesina, banco, farola,
//! reloj, estatua): generados por él con Meshy, plan Pro con permiso
//! comercial confirmado el 2026-12-19. No son CC0. La importación
//! (GLB hi/lo + textura KTX2/BC7 + manifiesto) la hace
//! `tools/meshy/import.py`; aquí se valida el resultado como comprobación 9
//! de `validate`, igual que Rocketbox es la 8.

use crate::{Report, Status};
use std::path::Path;

/// Presupuesto Meshy (budgets.toml): LOD0 ≤ 36.000 triángulos, LOD1 ≤
/// 12.000, textura BC7 residente ≤ 6 MB por modelo y ≤ 32 MB en total
/// (los 8 modelos residen siempre en la plaza).
const MAX_HI_TRIS: u64 = 36_000;
const MAX_LO_TRIS: u64 = 12_000;
const MAX_TEXTURE_GPU_BYTES: u64 = 6_000_000;
const MAX_TOTAL_TEXTURE_GPU_BYTES: u64 = 32_000_000;
const EXPECTED_MODELS: [&str; 8] = [
    "bus",
    "tren",
    "taxi",
    "marquesina",
    "banco",
    "farola",
    "reloj",
    "estatua",
];

/// Comprobación 9 de `validate`: manifiesto Meshy, presupuestos, GLB limpio
/// para Bevy (sin extensiones requeridas, nodos hi/lo, imagen KTX2 BC7
/// externa) y nota de licencia presente. Con LFS sin descargar, no aplica.
pub fn validate(root: &Path, report: &mut Report) {
    let dir = root.join("assets/meshy");
    let manifest_path = dir.join("manifiesto.json");
    let Ok(text) = std::fs::read_to_string(&manifest_path) else {
        report.add(
            "meshy",
            9,
            Status::Error,
            "falta assets/meshy/manifiesto.json (python3 tools/meshy/import.py <fuente>)".into(),
        );
        return;
    };
    let manifest: serde_json::Value = match serde_json::from_str(&text) {
        Ok(m) => m,
        Err(e) => {
            report.add("meshy", 9, Status::Error, format!("manifiesto.json: {e}"));
            return;
        }
    };
    let license_ok = std::fs::read_to_string(dir.join("README.md"))
        .is_ok_and(|l| l.contains("Meshy") && l.contains("Pro") && l.contains("2026-12-19"));
    if !license_ok {
        report.add(
            "meshy",
            9,
            Status::Error,
            "README.md ausente o sin la nota de licencia Meshy Pro".into(),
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
                "meshy",
                9,
                Status::Error,
                format!("falta el modelo {expected} en el manifiesto"),
            );
        }
    }
    for model in &models {
        let name = model["name"].as_str().unwrap_or("?");
        for (key, max) in [("hi_tris", MAX_HI_TRIS), ("lo_tris", MAX_LO_TRIS)] {
            let tris = model[key].as_u64().unwrap_or(u64::MAX);
            if tris > max {
                errors += 1;
                report.add(
                    "meshy",
                    9,
                    Status::Error,
                    format!("{name} {key}: {tris} tris > {max}"),
                );
            }
        }
        let gpu = model["texture"]["gpu_bytes"].as_u64().unwrap_or(u64::MAX);
        total_gpu = total_gpu.saturating_add(gpu);
        if gpu > MAX_TEXTURE_GPU_BYTES {
            errors += 1;
            report.add(
                "meshy",
                9,
                Status::Error,
                format!("{name}: textura GPU por encima de presupuesto"),
            );
        }
        let glb_path = dir.join(model["file"].as_str().unwrap_or(""));
        match check_glb(&glb_path, name) {
            Ok(()) => {}
            Err(e) if e == "lfs" => lfs_pending = true,
            Err(e) => {
                errors += 1;
                report.add("meshy", 9, Status::Error, format!("{name}: {e}"));
            }
        }
        let tex_path = dir.join(model["texture"]["file"].as_str().unwrap_or(""));
        match check_ktx2(&tex_path) {
            Ok(()) => {}
            Err(e) if e == "lfs" => lfs_pending = true,
            Err(e) => {
                errors += 1;
                report.add("meshy", 9, Status::Error, format!("{name} textura: {e}"));
            }
        }
    }
    if total_gpu > MAX_TOTAL_TEXTURE_GPU_BYTES {
        errors += 1;
        report.add(
            "meshy",
            9,
            Status::Error,
            format!("texturas GPU totales {total_gpu} > {MAX_TOTAL_TEXTURE_GPU_BYTES}"),
        );
    }
    if errors == 0 && license_ok {
        if lfs_pending {
            report.add(
                "meshy",
                9,
                Status::NotApplicable,
                format!(
                    "{} modelos en manifiesto; binarios LFS sin descargar",
                    models.len()
                ),
            );
        } else {
            report.add(
                "meshy",
                9,
                Status::Ok,
                format!(
                    "{} modelos, LOD/texturas en presupuesto, GLB limpio Bevy, licencia Meshy Pro presente",
                    models.len()
                ),
            );
        }
    }
}

fn read_maybe_lfs(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.starts_with(b"version https://git-lfs.github.com") {
        return Err("lfs".into());
    }
    Ok(bytes)
}

pub(crate) fn check_glb(path: &Path, name: &str) -> Result<(), String> {
    let bytes = read_maybe_lfs(path)?;
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return Err("no es GLB".into());
    }
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).map_err(|e| format!("JSON GLB: {e}"))?;
    if json.get("extensionsRequired").is_some() {
        return Err(format!(
            "extensionsRequired presente: {}",
            json["extensionsRequired"]
        ));
    }
    let nodes: Vec<&str> = json["nodes"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x["name"].as_str()).collect())
        .unwrap_or_default();
    for suffix in ["hi", "lo"] {
        let want = format!("{name}-{suffix}");
        if !nodes.contains(&want.as_str()) {
            return Err(format!("sin nodo {want} (hay {nodes:?})"));
        }
    }
    for img in json["images"].as_array().cloned().unwrap_or_default() {
        if img["mimeType"] != "image/ktx2" || img.get("uri").is_none() {
            return Err(format!("imagen no KTX2 externa: {img}"));
        }
    }
    Ok(())
}

pub(crate) fn check_ktx2(path: &Path) -> Result<(), String> {
    let bytes = read_maybe_lfs(path)?;
    const MAGIC: &[u8] = b"\xabKTX 20\xbb\r\n\x1a\n";
    if bytes.len() < 32 || &bytes[0..12] != MAGIC {
        return Err("no es KTX2".into());
    }
    // vkFormat en el offset 12: 145 = BC7_UNORM_BLOCK, 146 = BC7_SRGB_BLOCK.
    let vk = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    if vk != 145 && vk != 146 {
        return Err(format!("vkFormat {vk}, esperado BC7 (145/146)"));
    }
    Ok(())
}
