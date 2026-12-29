//! Comprobación 9: los coches de `coches/listos` (docs/COCHES.md): por qué no sale
//! uno y con qué licencia va.

use crate::{glb, Report, Status};
use city_proto::cars::{car_dirs, read_groups, Car, Drives, Garage, PRIVATE};
use city_proto::tuning::Tuning;
use std::path::Path;

/// Mallas de `coche.glb`: siete piezas de cerca, siete a media distancia y dos de lejos. Dos más si lleva
/// dos clases de rueda (`twin` en coche.json).
const MESHES: usize = 16;

/// Lo que puede medir cada clase, con retrovisores, y sus ruedas. Las mismas que en `coches/tools/colecciones.py`.
struct Limits {
    width: [f32; 2],
    height: [f32; 2],
    length: [f32; 2],
    wheels: std::ops::RangeInclusive<usize>,
    radius: [f32; 2],
}

/// Del cuadriciclo al furgón largo.
const CAR: Limits = Limits { width: [1.1, 2.4], height: [0.9, 3.0], length: [2.3, 7.6], wheels: 4..=4, radius: [0.2, 0.6] };
/// Más largos, no caben en las curvas.
const TRUCK: Limits = Limits { width: [1.8, 3.3], height: [1.8, 4.2], length: [4.5, 12.0], wheels: 4..=12, radius: [0.25, 0.7] };
/// Del hoverboard a la monorrueda de 1917, que va dentro de su rueda.
const SCOOTER: Limits = Limits { width: [0.2, 1.7], height: [0.2, 2.2], length: [0.2, 3.7], wheels: 1..=4, radius: [0.05, 1.1] };
/// Los que no salen a la calle (`frecuencia = 0`): no tienen que caber en ella. La dragalina mide 121 m con su pluma, y las
/// ruedas de una oruga van ocultas.
const PARKED: Limits = Limits { width: [0.2, 50.0], height: [0.2, 80.0], length: [0.2, 130.0], wheels: 1..=64, radius: [0.01, 3.0] };

fn limits(car: &Car) -> Limits {
    match car.file.drives {
        _ if car.file.frequency == 0 => PARKED,
        Drives::Camion => TRUCK,
        Drives::Patinete => SCOOTER,
        _ => CAR,
    }
}
const MOST_TRIANGLES: u64 = 110_000;
const MOST_BYTES: u64 = 40_000_000;

pub fn check(root: &Path, r: &mut Report) {
    let dir = root.join("coches/listos");
    let groups = match read_groups(&dir.join("grupos.toml")) {
        Ok(Some(g)) => g,
        Ok(None) => return r.add("coches", 9, Status::Error, "falta coches/listos/grupos.toml".into()),
        Err(e) => return r.add("coches", 9, Status::Error, e),
    };
    let mut garage = Garage { groups, ..Default::default() };
    for folder in car_dirs(&dir) {
        let id = format!("coches/{}", folder.file_name().unwrap_or_default().to_string_lossy());
        match Car::read(&folder) {
            Ok(car) => {
                let problems = problems(&folder, &car);
                if problems.is_empty() {
                    let share = if car.file.license == PRIVATE { "; licencia privada: hace falta permiso de su autor" } else { "; se puede repartir" };
                    let street = if car.file.frequency == 0 { "no sale a la calle (`frecuencia = 0`)" } else { "puede circular" };
                    r.add(&id, 9, Status::Ok, format!("«{}» {street}{share}", car.file.name));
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
    out.extend(Tuning::read(dir).1);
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
    let own = limits(car);
    let (mut wheels, mut twins) = (Vec::new(), 0);
    match std::fs::read_to_string(dir.join("coche.json")).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string())) {
        Ok(v) => {
            let points = |k: &str| v[k].as_array().map_or(0, |a| a.iter().filter(|p| p.as_array().is_some_and(|p| p.len() == 3 && p.iter().all(|n| n.is_number()))).count());
            let n = points("wheels");
            let radius = v["radius"].as_f64().unwrap_or(0.0) as f32;
            if !own.wheels.contains(&n) || !(own.radius[0]..own.radius[1]).contains(&radius) {
                let many = if own.wheels.start() == own.wheels.end() { "cuatro ruedas".into() } else { format!("de {} a {} ruedas", own.wheels.start(), own.wheels.end()) };
                out.push(format!("coche.json: hacen falta {many} (`wheels`) y su radio, de {} a {} m (`radius`)", own.radius[0], own.radius[1]));
            }
            twins = v["twin"].as_array().map_or(0, Vec::len);
            if v["twin"].as_array().is_some_and(|a| a.iter().any(|i| i.as_u64().is_none_or(|i| i as usize >= n))) {
                out.push("coche.json: `twin` nombra una rueda que no está".into());
            }
            wheels = v["wheels"].as_array().into_iter().flatten().map(|w| ([0, 1, 2].map(|i| w[i].as_f64().unwrap_or(0.0) as f32), radius)).collect();
            if car.file.is_police() && points("beacons") < 2 {
                out.push("coche.json: es de policía y no tiene sus dos luces (`beacons`)".into());
            }
        }
        Err(e) => out.push(format!("coche.json: {e}")),
    }
    match glb::meshes(&dir.join("coche.glb")) {
        Ok(m) => out.extend(shape(&m, &own, &wheels, MESHES + if twins > 0 { 2 } else { 0 })),
        Err(e) => out.push(format!("coche.glb: {e}")),
    }
    let bytes: u64 = std::fs::read_dir(dir).map(|d| d.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum()).unwrap_or(0);
    if bytes > MOST_BYTES {
        out.push(format!("pesa {} MB, y el tope son {}", bytes / 1_000_000, MOST_BYTES / 1_000_000));
    }
    out
}

/// `wheels`: centro y radio de cada una.
fn shape(m: &[glb::MeshInfo], own: &Limits, wheels: &[([f32; 3], f32)], meshes: usize) -> Vec<String> {
    let mut out = Vec::new();
    if m.len() != meshes {
        return vec![format!("coche.glb: tiene {} mallas y son {meshes}: hay que pasarlo por coches/tools/convierte.py", m.len())];
    }
    // La rueda, la última de las siete de cerca, va medida desde su propio centro.
    let (mut lo, mut hi) = m[..6].iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), x| (std::array::from_fn(|i| lo[i].min(x.min[i])), std::array::from_fn(|i| hi[i].max(x.max[i]))));
    // En una monorrueda, la rueda es lo que más ocupa.
    for (at, r) in wheels {
        for i in [1, 2] {
            (lo[i], hi[i]) = (lo[i].min(at[i] - r), hi[i].max(at[i] + r));
        }
    }
    // El suelo está a 0,75 m por debajo del origen.
    for (what, size, [min, max]) in [("ancho", hi[0] - lo[0], own.width), ("alto", hi[1] + 0.75, own.height), ("largo", hi[2] - lo[2], own.length)] {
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
        let shape = |half, own| shape(&meshes(half), own, &[], MESHES);
        assert!(shape([0.95, 0.7, 2.1], &CAR).is_empty());
        let bus = shape([1.3, 2.5, 6.0], &CAR);
        assert!(shape([1.17, 2.0, 3.7], &CAR).is_empty(), "un furgón largo cabe");
        assert_eq!(bus.len(), 3, "{bus:?}");
        assert!(shape([1.25, 2.9, 5.6], &TRUCK).is_empty(), "un camión de cuatro ejes cabe");
        assert_eq!(shape([1.25, 2.9, 5.6], &SCOOTER).len(), 3);
        assert!(super::shape(&meshes([0.95, 0.7, 2.1])[..5], &CAR, &[], MESHES)[0].contains("convierte.py"));
        // Una monorrueda: el armazón es pequeño y la rueda, de dos metros.
        assert!(super::shape(&meshes([0.2, 0.3, 0.4]), &SCOOTER, &[([0.0, 0.3, 0.0], 1.05)], MESHES).is_empty());
    }

    #[test]
    fn only_what_drives_around_has_to_fit_in_the_streets() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../coches/tools/fichas/patrulla");
        let mut car = Car::read(&dir).unwrap();
        car.file.frequency = 1;
        assert!(!shape(&meshes([1.8, 2.0, 9.0]), &limits(&car), &[], MESHES).is_empty());
        car.file.frequency = 0;
        assert!(shape(&meshes([1.8, 2.0, 9.0]), &limits(&car), &[], MESHES).is_empty());
    }

    #[test]
    fn a_folder_with_only_its_file_says_all_that_is_missing() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../coches/tools/fichas/patrulla");
        let car = Car::read(&dir).unwrap();
        let p = problems(&dir, &car);
        for part in ["atlas", "arm", "coche.json", "coche.glb"] {
            assert!(p.iter().any(|x| x.contains(part)), "{part}: {p:?}");
        }
    }
}
