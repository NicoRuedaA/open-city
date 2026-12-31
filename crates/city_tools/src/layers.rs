//! Comprobación 1 (documento 05 §2): dependencias internas entre crates según la tabla del
//! documento 02 §3. Se leen con `cargo metadata`; las dependencias de desarrollo no cuentan.

use std::path::Path;

/// Crates internos permitidos por crate (documento 02 §3). `None` = todos.
pub fn allowed(krate: &str) -> Option<Option<&'static [&'static str]>> {
    Some(Some(match krate {
        "city_types" | "car_files" | "city_feel" | "city_crosshair" | "city_moves" => &[],
        "car_driving" => &["car_files"],
        // Lo de `coches/` no usa nada del juego: car-editor funciona sin él.
        "car_effects" => &["car_driving"],
        "car-editor" => &["car_files", "car_driving", "car_effects"],
        "city_proto" => &["city_types", "car_files"],
        "city_procgen" => &["city_types", "city_proto"],
        "city_sim" => &["city_types", "city_proto"],
        "city_stream" => &["city_types", "city_proto", "city_procgen", "city_sim"],
        "city_physics" => &["city_types", "city_proto", "city_sim", "city_stream", "car_driving"],
        "city_render" => &["city_types", "city_proto", "city_sim", "city_stream", "car_files", "car_effects"],
        "city_net" => &["city_types", "city_proto", "city_sim", "city_stream", "city_physics"],
        "city_tools" => &["city_types", "city_proto", "city_procgen", "city_sim"],
        // Lo del protagonista, sin ciudad: ni misiones, ni policía, ni tráfico por su cuenta.
        "gameplay" => &["city_types", "city_proto", "city_sim", "city_stream", "city_physics", "city_render", "car_effects", "city_feel", "city_crosshair", "city_moves"],
        "gameplay_lab" => &["gameplay", "city_types", "city_proto", "city_stream", "city_physics", "city_render", "car_files"],
        "city_app" => return Some(None),
        _ => return None,
    }))
}

/// Errores: (crate, dependencia no permitida) o crate fuera de la tabla.
pub fn check(root: &Path) -> Result<Vec<String>, String> {
    let out = std::process::Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["metadata", "--format-version", "1", "--no-deps", "--offline"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let members: Vec<&serde_json::Value> = meta["packages"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let names: Vec<&str> = members.iter().filter_map(|p| p["name"].as_str()).collect();
    let mut errors = Vec::new();
    for p in &members {
        let name = p["name"].as_str().unwrap_or("?");
        let Some(rule) = allowed(name) else {
            errors.push(format!("{name}: crate fuera de la tabla del documento 02 §3"));
            continue;
        };
        for d in p["dependencies"].as_array().into_iter().flatten() {
            let dep = d["name"].as_str().unwrap_or("?");
            let kind = d["kind"].as_str();
            if kind == Some("dev") || !names.contains(&dep) {
                continue;
            }
            if let Some(list) = rule
                && !list.contains(&dep)
            {
                errors.push(format!("{name} depende de {dep}, no permitido (documento 02 §3)"));
            }
        }
    }
    Ok(errors)
}

#[cfg(test)]
mod tests {
    #[test]
    fn workspace_follows_layer_table() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        assert_eq!(super::check(std::path::Path::new(root)).unwrap(), Vec::<String>::new());
        assert_eq!(super::allowed("city_tools"), Some(Some(&["city_types", "city_proto", "city_procgen", "city_sim"][..])));
        assert_eq!(super::allowed("otro"), None);
    }
}
