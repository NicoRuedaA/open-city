//! Los ajustes de conducción de cada coche ([`car_files::tuning`]) puestos en su [`VehicleSpec`].

use crate::vehicle::VehicleSpec;
use bevy::prelude::*;
use car_files::cars::{CarFile, Drives};
use car_files::tuning::KNOBS;
pub use car_files::tuning::{Tuning, FILE};
use std::path::Path;

/// Algo que se puede ajustar.
pub struct Field {
    /// Nombre en el archivo.
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub decimals: usize,
    /// Rango enorme: el mando va por proporción y no por distancia.
    pub log: bool,
    pub help: &'static str,
    pub get: fn(&VehicleSpec) -> f32,
    pub set: fn(&mut VehicleSpec, f32),
}

const BASE: Field = Field { key: "", group: "", label: "", unit: "", decimals: 2, log: false, help: "", get: |_| 0.0, set: |_, _| {} };

/// Los mismos que [`KNOBS`], en el orden en que se aplican y se enseñan.
pub const FIELDS: [Field; KNOBS.len()] = [
    Field { key: "empuje", group: "Motor", label: "Empuje", unit: " m/s²", decimals: 1, help: "Aceleración máxima en primera. Cada marcha da menos.", get: |s| s.drive_ms2, set: |s, v| s.drive_ms2 = v, ..BASE },
    Field { key: "traccion_trasera", group: "Motor", label: "Tracción trasera", help: "0, delantera; 0,5, a las cuatro; 1, trasera.", get: |s| s.rear_drive, set: |s, v| s.rear_drive = v, ..BASE },
    Field { key: "nitro_fuerza", group: "Motor", label: "Nitro: fuerza", unit: " ×", help: "Por cuánto multiplica el empuje. Con 1 no se nota.", get: |s| s.nitro.0, set: |s, v| s.nitro.0 = v, ..BASE },
    Field { key: "nitro_segundos", group: "Motor", label: "Nitro: duración", unit: " s", decimals: 1, help: "Lo que dura una carga. Con 0 no hay nitro.", get: |s| s.nitro.1, set: |s, v| s.nitro.1 = v, ..BASE },
    Field { key: "freno", group: "Frenos", label: "Freno", unit: " m/s²", decimals: 1, help: "Frenada máxima. El agarre pone el límite: con más freno que agarre, patina.", get: |s| s.brake_ms2, set: |s, v| s.brake_ms2 = v, ..BASE },
    Field { key: "freno_motor", group: "Frenos", label: "Freno motor", unit: " m/s²", decimals: 1, help: "Lo que frena al soltar el gas.", get: |s| s.engine_brake_ms2, set: |s, v| s.engine_brake_ms2 = v, ..BASE },
    Field { key: "agarre", group: "Agarre y giro", label: "Agarre", help: "Veces su peso que aguantan los neumáticos de lado. Un coche de calle, 1,5; uno de carreras, más de 2.", get: |s| s.grip, set: |s, v| s.grip = v, ..BASE },
    Field { key: "respuesta_giro", group: "Agarre y giro", label: "Respuesta al giro", help: "Solo en la conducción clásica: cuánto del giro de las ruedas llega al coche. Con 1 acaba en trompo.", get: |s| s.turn_in, set: |s, v| s.turn_in = v, ..BASE },
    Field { key: "carga_aire", group: "Agarre y giro", label: "Carga del aire", unit: " g", help: "Lo que el aire aprieta el coche contra el suelo a 200 km/h, en veces su peso.", get: |s| s.downforce * AIR, set: |s, v| s.downforce = v / AIR, ..BASE },
    Field { key: "masa_kg", group: "Peso", label: "Peso", unit: " kg", decimals: 0, log: true, help: "Cuenta en los choques y saltos. No cambia lo que acelera ni lo que frena: eso va en m/s².", get: |s| s.mass_kg, set: |s, v| s.mass_kg = v, ..BASE },
    Field { key: "centro_masas", group: "Peso", label: "Altura del peso", unit: " m", help: "Altura del centro de masas respecto al centro de la caja. Más alto, más se inclina y antes vuelca.", get: |s| s.mass_y_m, set: |s, v| s.mass_y_m = v, ..BASE },
    Field { key: "suspension_largo", group: "Suspensión", label: "Largo", unit: " m", help: "Lo que puede estirarse. Más larga, más alto queda el coche.", get: |s| s.travel_m, set: |s, v| s.travel_m = v, ..BASE },
    Field { key: "suspension_hundida", group: "Suspensión", label: "Hundida en reposo", unit: " m", decimals: 3, help: "Lo que baja con el coche parado. Menos, más dura; más, más blanda.", get: |s| s.sag_m, set: |s, v| s.sag_m = v, ..BASE },
    Field { key: "amortiguacion", group: "Suspensión", label: "Amortiguación", help: "Con poca, bota; con 1, no rebota nada.", get: |s| s.damping, set: |s, v| s.damping = v, ..BASE },
    Field { key: "estabilizadora", group: "Suspensión", label: "Barra estabilizadora", help: "Une las dos ruedas de cada eje: con más, el coche se inclina menos en las curvas.", get: |s| s.anti_roll, set: |s, v| s.anti_roll = v, ..BASE },
    Field { key: "batalla", group: "Ruedas y caja", label: "Distancia entre ejes", unit: " m", help: "Entre las ruedas de delante y las de detrás. Más corta, gira más.", get: |s| s.anchors[2].z - s.anchors[0].z, set: |s, v| s.anchors.iter_mut().for_each(|a| a.z = a.z.signum() * v / 2.0), ..BASE },
    Field { key: "via", group: "Ruedas y caja", label: "Ancho entre ruedas", unit: " m", help: "Entre las ruedas de un lado y las del otro. Más ancho, vuelca menos.", get: |s| s.anchors[1].x - s.anchors[0].x, set: |s, v| s.anchors.iter_mut().for_each(|a| a.x = a.x.signum() * v / 2.0), ..BASE },
    Field { key: "radio_rueda", group: "Ruedas y caja", label: "Radio de rueda", unit: " m", help: "El que usa la física; el dibujo no cambia.", get: |s| s.wheel_radius_m, set: |s, v| s.wheel_radius_m = v, ..BASE },
    Field { key: "caja_ancho", group: "Ruedas y caja", label: "Caja: ancho", unit: " m", help: "Caja con la que choca.", get: |s| s.size_m.x, set: |s, v| s.size_m.x = v, ..BASE },
    Field { key: "caja_alto", group: "Ruedas y caja", label: "Caja: alto", unit: " m", help: "Caja con la que choca. No llega al suelo, para poder subir bordillos.", get: |s| s.size_m.y, set: |s, v| s.size_m.y = v, ..BASE },
    Field { key: "caja_largo", group: "Ruedas y caja", label: "Caja: largo", unit: " m", help: "Caja con la que choca.", get: |s| s.size_m.z, set: |s, v| s.size_m.z = v, ..BASE },
];

/// Presión del aire (1/m) → parte del peso a 200 km/h.
const AIR: f32 = (200.0 / 3.6) * (200.0 / 3.6) / 9.81;

pub fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.key == key)
}

impl Field {
    /// Entre qué valores va.
    pub fn range(&self) -> (f32, f32) {
        KNOBS.iter().find(|k| k.0 == self.key).map_or((0.0, 0.0), |k| (k.1[0], k.1[1]))
    }
}

/// El coche con sus ajustes. Sin ninguno, el mismo.
pub fn tuned(stock: VehicleSpec, tuning: &Tuning) -> VehicleSpec {
    let mut out = stock;
    for f in &FIELDS {
        if let Some(v) = tuning.0.get(f.key) {
            (f.set)(&mut out, *v);
        }
    }
    if out == stock { stock } else { out.settled() }
}

/// Pone un ajuste; si es el de su clase (`stock`), deja de contar como cambiado.
pub fn put(tuning: &mut Tuning, f: &'static Field, stock: &VehicleSpec, value: f32) {
    // Lo que el mando redondea al pintarse no es un cambio. Con una pizca de más, por los que caen justo a medias.
    let step = 0.51 * 10f32.powi(-(f.decimals as i32));
    if ((f.get)(stock) - value).abs() < step {
        tuning.0.remove(f.key);
    } else {
        tuning.0.insert(f.key, value);
    }
}

/// Lo que se escribe en [`FILE`].
pub fn text(tuning: &Tuning) -> String {
    let mut s = String::from("# Ajustes de conducción hechos con car-editor. Solo lo que cambia respecto a su clase.\n");
    for f in &FIELDS {
        if let Some(v) = tuning.0.get(f.key) {
            let value = format!("{v:.*}", f.decimals.max(1));
            s += &format!("{} = {value}   # {}{}\n", f.key, f.label, if f.unit.is_empty() { String::new() } else { format!(" ({})", f.unit.trim()) });
        }
    }
    s
}

/// Guarda los del coche. Sin ninguno, quita el archivo.
pub fn write(tuning: &Tuning, dir: &Path) -> std::io::Result<()> {
    let path = dir.join(FILE);
    if tuning.0.is_empty() {
        return if path.exists() { std::fs::remove_file(path) } else { Ok(()) };
    }
    std::fs::write(path, text(tuning))
}

/// Las medidas y el carácter de una clase.
pub fn class(drives: Drives) -> VehicleSpec {
    match drives {
        Drives::Utilitario => VehicleSpec::COMPACT,
        Drives::Berlina => VehicleSpec::SEDAN,
        Drives::Todoterreno => VehicleSpec::SUV,
        Drives::Deportivo => VehicleSpec::SPORT,
        Drives::Camion => VehicleSpec::TRUCK,
        Drives::Patinete => VehicleSpec::SCOOTER,
    }
}

/// Un coche sin ajustes: su clase (`spec`), con las medidas de su modelo y su velocidad punta.
pub fn stock(spec: VehicleSpec, file: &CarFile, size: Vec3) -> VehicleSpec {
    let spec = spec.fitted(size);
    VehicleSpec { max_speed_ms: file.top_kmh.map_or(spec.max_speed_ms, |v| v as f32 / 3.6), ..spec }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3 * b.abs().max(1.0)
    }

    #[test]
    fn rounding_on_screen_is_not_a_change() {
        let f = field("caja_largo").unwrap();
        for n in 0..4000 {
            let stock = VehicleSpec { size_m: Vec3::new(1.8, 0.6, 3.0 + n as f32 * 0.0025), ..VehicleSpec::SEDAN };
            let mut t = Tuning::default();
            for shown in [(stock.size_m.z as f64 * 100.0).round() / 100.0, (stock.size_m.z as f64 * 100.0).floor() / 100.0] {
                if (shown - stock.size_m.z as f64).abs() < 0.005001 {
                    put(&mut t, f, &stock, shown as f32);
                }
            }
            assert!(t.0.is_empty(), "{}", stock.size_m.z);
            put(&mut t, f, &stock, stock.size_m.z + 0.01);
            assert_eq!(t.0.len(), 1);
        }
    }

    #[test]
    fn every_field_reads_back_what_it_writes_and_fits_every_class() {
        for drives in Drives::ALL {
            let size = match drives {
                Drives::Camion => Vec3::new(2.5, 3.4, 9.0),
                Drives::Patinete => Vec3::new(0.6, 1.2, 1.1),
                _ => Vec3::new(1.8, 1.45, 4.3),
            };
            let base = class(drives).fitted(size);
            for (f, (key, [min, max])) in FIELDS.iter().zip(KNOBS) {
                assert_eq!((f.key, f.range()), (key, (min, max)));
                let now = (f.get)(&base);
                assert!((min..=max).contains(&now), "{drives:?} {key}: {now} fuera de {min} a {max}");
                let want = min + 0.4 * (max - min);
                let (t, notes) = Tuning::parse(&format!("{key} = {want:?}"));
                assert!(notes.is_empty(), "{notes:?}");
                let got = (f.get)(&tuned(base, &t));
                assert!(near(got, want), "{drives:?} {key}: {got} por {want}");
            }
        }
    }

    #[test]
    fn a_car_without_tuning_is_the_same() {
        for drives in Drives::ALL {
            let base = class(drives).fitted(Vec3::new(1.8, 1.45, 4.3));
            assert_eq!(tuned(base, &Tuning::default()), base);
            // La altura que se calcula al tocar algo es la que ya tenían.
            assert!(near(base.settled().rest_y_m, base.rest_y_m), "{drives:?}: {} y {}", base.settled().rest_y_m, base.rest_y_m);
        }
    }

    #[test]
    fn only_changes_are_saved_and_they_come_back() {
        let base = VehicleSpec::SEDAN;
        let mut t = Tuning::default();
        for f in &FIELDS {
            put(&mut t, f, &base, (f.get)(&base));
        }
        assert!(t.0.is_empty());
        put(&mut t, field("agarre").unwrap(), &base, 2.1);
        put(&mut t, field("masa_kg").unwrap(), &base, 1800.0);
        put(&mut t, field("suspension_largo").unwrap(), &base, 0.5);
        let (back, notes) = Tuning::parse(&text(&t));
        assert_eq!((&back, notes.len()), (&t, 0), "{}", text(&t));
        let s = tuned(base, &back);
        assert!(near(s.grip, 2.1) && near(s.mass_kg, 1800.0) && near(s.rest_y_m, base.rest_y_m + 0.2));
        let (t, notes) = Tuning::parse("agarre = 99\nturbo = 1\nfreno = \"mucho\"\n");
        assert_eq!((t.0["agarre"], notes.len()), (3.5, 3));
    }
}
