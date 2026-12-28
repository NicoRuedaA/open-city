//! Las medidas del modelo de un coche: `coche.json` y el índice de `coche.glb`, sin leer las mallas. De
//! aquí salen la caja con la que choca y el sitio de sus ruedas.

use crate::cars::Drives;
use serde_json::Value;
use std::path::Path;

/// Orden de las mallas en `coche.glb` (`PIEZAS` en el conversor).
pub const PIECES: [&str; 7] = ["pintura", "resto", "calcas", "vidrio", "faros", "pilotos", "rueda"];
/// Altura del origen del modelo sobre el suelo (m).
pub const ORIGIN_M: f32 = 0.75;

/// Lo que la chapa sobresale por fuera del centro de la rueda (m). Los retrovisores no cuentan: si contaran,
/// en una calle estrecha no pasaría nadie.
const FENDER_M: f32 = 0.13;
/// En un camión, la caja sobresale más.
const TRUCK_FENDER_M: f32 = 0.24;
/// Lo que se le quita a la caja por cada punta (m), para que los golpes entren un poco en la chapa.
const BUMPER_M: f32 = 0.04;

#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub wheels: Vec<[f32; 3]>,
    pub radius: f32,
    /// Las que llevan la otra malla de rueda (gemelas de un camión, la de atrás de un patinete), y su radio.
    pub twin: (Vec<usize>, f32),
    /// Los focos del puente, si es patrulla.
    pub beacons: Vec<[f32; 3]>,
    /// Chapa y todo lo que no son ruedas.
    pub bounds: ([f32; 3], [f32; 3]),
    /// Triángulos de cada malla, en el orden del archivo.
    pub triangles: Vec<usize>,
    /// Archivos de `atlas`, `arm` y, si la trae, `pintura`.
    pub images: (String, String, Option<String>),
}

impl Model {
    pub fn read(dir: &Path) -> Result<Self, String> {
        let (wheels, radius, beacons, twin) = std::fs::read_to_string(dir.join("coche.json")).ok().and_then(|t| read_meta(&t)).ok_or("falta coche.json o está mal")?;
        let glb = dir.join("coche.glb");
        if !glb.is_file() {
            return Err("falta coche.glb".into());
        }
        let gltf = read_index(&glb).ok_or("coche.glb está mal")?;
        let bounds = read_bounds(&gltf).ok_or("coche.glb está mal")?;
        // Sin KTX-Software el conversor deja PNG.
        let image = |name: &str| ["ktx2", "png"].map(|x| format!("{name}.{x}")).into_iter().find(|f| dir.join(f).exists());
        let (Some(atlas), Some(arm)) = (image("atlas"), image("arm")) else { return Err("falta la textura `atlas` o `arm`".into()) };
        Ok(Self { wheels, radius, twin, beacons, bounds, triangles: triangles(&gltf), images: (atlas, arm, image("pintura")) })
    }

    /// Ancho de la caja de choque, alto desde el suelo y largo (m).
    pub fn size(&self, drives: Drives) -> [f32; 3] {
        box_size(self.bounds, &self.wheels, self.radius, drives)
    }
}

fn box_size((mut lo, mut hi): ([f32; 3], [f32; 3]), wheels: &[[f32; 3]], radius: f32, drives: Drives) -> [f32; 3] {
    let track = wheels.iter().map(|w| w[0].abs()).fold(0.0, f32::max);
    // En una monorrueda, la rueda es lo que más ocupa.
    for w in wheels {
        for (k, r) in [0.0, radius, radius].into_iter().enumerate() {
            (lo[k], hi[k]) = (lo[k].min(w[k] - r), hi[k].max(w[k] + r));
        }
    }
    let widest = match drives {
        Drives::Patinete => f32::MAX,
        Drives::Camion => 2.0 * (track + TRUCK_FENDER_M),
        _ => 2.0 * (track + FENDER_M),
    };
    [(hi[0] - lo[0]).min(widest), hi[1] + ORIGIN_M, hi[2] - lo[2] - 2.0 * BUMPER_M]
}

/// El índice de un `.glb`, sin leer las mallas.
fn read_index(path: &Path) -> Option<Value> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0; 20];
    file.read_exact(&mut head).ok()?;
    let length = u32::from_le_bytes(head[12..16].try_into().ok()?) as u64;
    if &head[..4] != b"glTF" || length > file.metadata().ok()?.len() {
        return None;
    }
    let mut text = vec![0; length as usize];
    file.read_exact(&mut text).ok()?;
    serde_json::from_slice(&text).ok()
}

fn read_bounds(gltf: &Value) -> Option<([f32; 3], [f32; 3])> {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    // La rueda, la última de las de cerca, va medida desde su propio centro.
    for mesh in gltf["meshes"].as_array()?.iter().take(PIECES.len() - 1) {
        for part in mesh["primitives"].as_array()? {
            let at = &gltf["accessors"][part["attributes"]["POSITION"].as_u64()? as usize];
            for k in 0..3 {
                (lo[k], hi[k]) = (lo[k].min(at["min"][k].as_f64()? as f32), hi[k].max(at["max"][k].as_f64()? as f32));
            }
        }
    }
    (0..3).all(|k| lo[k] < hi[k]).then_some((lo, hi))
}

fn triangles(gltf: &Value) -> Vec<usize> {
    let count = |part: &Value| {
        let accessor = part["indices"].as_u64().or(part["attributes"]["POSITION"].as_u64())?;
        Some(gltf["accessors"][accessor as usize]["count"].as_u64()? as usize / 3)
    };
    gltf["meshes"].as_array().map(|m| m.iter().map(|m| m["primitives"].as_array().map_or(0, |p| p.iter().filter_map(count).sum())).collect()).unwrap_or_default()
}

/// Sitio de las ruedas, su radio, los focos del puente y las ruedas distintas, de `coche.json`.
type Meta = (Vec<[f32; 3]>, f32, Vec<[f32; 3]>, (Vec<usize>, f32));

fn read_meta(text: &str) -> Option<Meta> {
    let v: Value = serde_json::from_str(text).ok()?;
    let num = |v: &Value| v.as_f64().map(|n| n as f32);
    let spot = |w: &Value| Some([num(&w[0])?, num(&w[1])?, num(&w[2])?]);
    let wheels = v["wheels"].as_array()?.iter().map(spot).collect::<Option<Vec<_>>>().filter(|w| !w.is_empty())?;
    let beacons = v["beacons"].as_array().and_then(|a| a.iter().map(spot).collect::<Option<Vec<_>>>()).unwrap_or_default();
    let radius = num(&v["radius"])?;
    let twin = v["twin"].as_array().map(|a| a.iter().filter_map(|i| Some(i.as_u64()? as usize)).collect()).unwrap_or_default();
    Some((wheels, radius, beacons, (twin, num(&v["twin_radius"]).unwrap_or(radius))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_is_as_long_as_the_car_and_leaves_the_mirrors_out() {
        let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3);
        let part = |lo: [f32; 3], hi: [f32; 3]| serde_json::json!({ "min": lo, "max": hi });
        let gltf = serde_json::json!({
            "accessors": [part([-1.05, -0.6, -3.0], [1.05, 0.7, 2.9]), part([-0.8, -0.6, -2.0], [0.8, 0.7, 3.0])],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }, { "primitives": [{ "attributes": { "POSITION": 1 } }] }],
        });
        let bounds = read_bounds(&gltf).unwrap();
        let size = box_size(bounds, &[[-0.8, -0.4, -1.5], [0.8, -0.4, 1.5]], 0.3, Drives::Berlina);
        assert!(near(size, [1.86, 1.45, 5.92]), "{size:?}");
        assert!(read_bounds(&serde_json::json!({})).is_none() && read_bounds(&serde_json::json!({ "meshes": [] })).is_none());
        // Una monorrueda abulta lo que su rueda.
        let size = box_size(bounds, &[[0.0, 2.25, 0.0]], 3.5, Drives::Patinete);
        assert!(near(size, [2.1, 6.5, 6.92]), "{size:?}");
    }

    #[test]
    fn wheel_file_is_read_and_bad_ones_are_ignored() {
        let (w, r, ..) = read_meta(r#"{"wheels": [[-0.9, -0.4, -1.5], [0.9, -0.4, -1.5]], "radius": 0.33}"#).unwrap();
        assert_eq!((w[1], r), ([0.9, -0.4, -1.5], 0.33));
        let (.., twin) = read_meta(r#"{"wheels": [[0, 0, 0], [0, 0, 1]], "radius": 0.5, "twin": [1], "twin_radius": 0.4}"#).unwrap();
        assert_eq!(twin, (vec![1], 0.4));
        assert!(["{}", "nada", r#"{"wheels": [], "radius": 1}"#].iter().all(|t| read_meta(t).is_none()));
    }
}
