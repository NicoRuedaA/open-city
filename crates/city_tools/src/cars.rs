//! Comprobación 9: los coches de `assets/coches` (docs/COCHES.md). No van en git: se miran los que
//! tenga cada uno, para saber por qué no sale uno o si se puede repartir.

use crate::{glb, Report, Status};
use city_proto::cars::{car_dirs, read_groups, Car, Garage, PRIVATE};
use std::path::Path;

/// Mallas de `coche.glb`: siete piezas de cerca, siete a media distancia y dos de lejos.
const MESHES: usize = 16;
/// Hoy todos los coches chocan como uno de 1,8 × 4,2 m: con otro tamaño se atravesarían cosas.
const LENGTH_M: [f32; 2] = [3.4, 5.2];
const WIDTH_M: [f32; 2] = [1.4, 2.4];
const HEIGHT_M: [f32; 2] = [0.9, 2.2];
const MOST_TRIANGLES: u64 = 110_000;
const MOST_BYTES: u64 = 40_000_000;

pub fn check(root: &Path, r: &mut Report) {
    let dir = root.join("assets/coches");
    let groups = match read_groups(&dir.join("grupos.toml")) {
        Ok(Some(g)) => g,
        Ok(None) => return r.add("coches", 9, Status::Error, "falta assets/coches/grupos.toml".into()),
        Err(e) => return r.add("coches", 9, Status::Error, e),
    };
    let mut garage = Garage { groups, ..Default::default() };
    for folder in car_dirs(&dir) {
        let id = format!("coches/{}", folder.file_name().unwrap_or_default().to_string_lossy());
        match Car::read(&folder) {
            Ok(car) => {
                let problems = problems(&folder, &car);
                if problems.is_empty() {
                    let share = if car.file.license == PRIVATE { "; solo para este ordenador: no se puede repartir" } else { "; se puede repartir" };
                    r.add(&id, 9, Status::Ok, format!("«{}» puede circular{share}", car.file.name));
                    garage.cars.push(car.into());
                }
                problems.into_iter().for_each(|p| r.add(&id, 9, Status::Error, p));
            }
            Err(e) => r.add(&id, 9, Status::Error, e),
        }
    }
    for name in garage.groups.keys() {
        let who: Vec<_> = garage.cars.iter().filter(|c| garage.groups[name].takes(&c.file) && c.file.frequency > 0).map(|c| c.id.as_str()).collect();
        r.add("coches", 9, Status::Ok, format!("grupo {name}: {}", if who.is_empty() { "el que trae el juego".into() } else { who.join(", ") }));
    }
}

fn problems(dir: &Path, car: &Car) -> Vec<String> {
    let mut out: Vec<String> = car.file.problems().into_iter().map(|p| format!("ficha.toml: {p}")).collect();
    let license = car.file.license.as_str();
    if !matches!(license, "CC0-1.0" | "CC-BY-4.0" | PRIVATE) {
        out.push(format!("ficha.toml: licencia «{license}» no admitida: CC0-1.0, CC-BY-4.0 o {PRIVATE} (solo para ti)"));
    }
    if car.file.author.trim().is_empty() {
        out.push("ficha.toml: hay que decir quién lo ha hecho (`autor`)".into());
    }
    if license != PRIVATE && car.file.provenance.trim().is_empty() {
        out.push("ficha.toml: para repartirlo hay que decir de dónde sale (`procedencia`)".into());
    }
    for t in ["atlas", "arm"] {
        if !["ktx2", "png"].iter().any(|x| dir.join(format!("{t}.{x}")).is_file()) {
            out.push(format!("falta la textura {t}.ktx2 (o .png)"));
        }
    }
    match std::fs::read_to_string(dir.join("coche.json")).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string())) {
        Ok(v) => {
            let points = |k: &str| v[k].as_array().map_or(0, |a| a.iter().filter(|p| p.as_array().is_some_and(|p| p.len() == 3 && p.iter().all(|n| n.is_number()))).count());
            if points("wheels") != 4 || !v["radius"].as_f64().is_some_and(|r| (0.2..0.6).contains(&r)) {
                out.push("coche.json: hacen falta cuatro ruedas (`wheels`) y su radio, de 0,2 a 0,6 m (`radius`)".into());
            }
            if car.file.is_police() && points("beacons") < 2 {
                out.push("coche.json: es de policía y no tiene sus dos luces (`beacons`)".into());
            }
        }
        Err(e) => out.push(format!("coche.json: {e}")),
    }
    match glb::meshes(&dir.join("coche.glb")) {
        Ok(m) => out.extend(shape(&m)),
        Err(e) => out.push(format!("coche.glb: {e}")),
    }
    let bytes: u64 = std::fs::read_dir(dir).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0);
    if bytes > MOST_BYTES {
        out.push(format!("pesa {} MB, y el tope son {}", bytes / 1_000_000, MOST_BYTES / 1_000_000));
    }
    out
}

fn shape(m: &[glb::MeshInfo]) -> Vec<String> {
    let mut out = Vec::new();
    if m.len() != MESHES {
        return vec![format!("coche.glb: tiene {} mallas y son {MESHES}: hay que pasarlo por tools/coches/convierte.py", m.len())];
    }
    // La rueda, la última de las siete de cerca, va medida desde su propio centro.
    let (lo, hi) = m[..6].iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), x| (std::array::from_fn(|i| lo[i].min(x.min[i])), std::array::from_fn(|i| hi[i].max(x.max[i]))));
    // El suelo está a 0,75 m por debajo del origen.
    for (what, size, [min, max]) in [("ancho", hi[0] - lo[0], WIDTH_M), ("alto", hi[1] + 0.75, HEIGHT_M), ("largo", hi[2] - lo[2], LENGTH_M)] {
        if !(min..=max).contains(&size) {
            out.push(format!("coche.glb: mide {size:.1} m de {what} y tiene que estar entre {min} y {max}"));
        }
    }
    let triangles: u64 = m.iter().map(|x| x.triangles).sum();
    if triangles > MOST_TRIANGLES {
        out.push(format!("coche.glb: {triangles} triángulos (límite {MOST_TRIANGLES})"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meshes(half: [f32; 3]) -> Vec<glb::MeshInfo> {
        vec![glb::MeshInfo { triangles: 100, min: [-half[0], -0.6, -half[2]], max: half }; MESHES]
    }

    #[test]
    fn a_car_of_another_size_is_explained() {
        assert!(shape(&meshes([0.95, 0.7, 2.1])).is_empty());
        let bus = shape(&meshes([1.3, 2.5, 6.0]));
        assert_eq!(bus.len(), 3, "{bus:?}");
        assert!(shape(&meshes([0.95, 0.7, 2.1])[..5])[0].contains("convierte.py"));
    }

    #[test]
    fn a_folder_with_only_its_file_says_all_that_is_missing() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/coches/fichas/patrulla");
        let car = Car::read(&dir).unwrap();
        let p = problems(&dir, &car);
        for part in ["atlas", "arm", "coche.json", "coche.glb"] {
            assert!(p.iter().any(|x| x.contains(part)), "{part}: {p:?}");
        }
    }
}
