//! Ajustes de conducción de un coche: `coches/listos/<carpeta>/conduccion.toml` (docs/CONDUCCION.md).
//!
//! Solo lleva lo que se aparta de los de su clase. Lo escribe car-editor, y también vale a mano. Qué
//! cambia cada uno en el coche está en `car_driving::tuning`.

use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = "conduccion.toml";

/// Nombre en el archivo y entre qué valores va.
pub const KNOBS: [(&str, [f32; 2]); 21] = [
    ("empuje", [1.0, 25.0]),
    ("traccion_trasera", [0.0, 1.0]),
    ("nitro_fuerza", [1.0, 4.0]),
    ("nitro_segundos", [0.0, 12.0]),
    ("freno", [2.0, 30.0]),
    ("freno_motor", [0.0, 5.0]),
    ("agarre", [0.3, 3.5]),
    ("respuesta_giro", [0.05, 1.0]),
    ("carga_aire", [0.0, 3.0]),
    ("masa_kg", [40.0, 40_000.0]),
    ("centro_masas", [-1.8, 0.8]),
    ("suspension_largo", [0.12, 0.9]),
    ("suspension_hundida", [0.02, 0.4]),
    ("amortiguacion", [0.05, 1.5]),
    ("estabilizadora", [0.0, 2.0]),
    ("batalla", [0.4, 12.0]),
    ("via", [0.2, 3.0]),
    ("radio_rueda", [0.08, 1.2]),
    ("caja_ancho", [0.2, 4.0]),
    ("caja_alto", [0.2, 5.0]),
    ("caja_largo", [0.4, 20.0]),
];

/// Lo que se aparta de su clase, por el nombre de [`KNOBS`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tuning(pub BTreeMap<&'static str, f32>);

impl Tuning {
    /// Los del coche; sin archivo, ninguno. Devuelve también lo que está mal, que no se usa.
    pub fn read(dir: &Path) -> (Self, Vec<String>) {
        match std::fs::read_to_string(dir.join(FILE)) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
            Err(e) => (Self::default(), vec![format!("{FILE}: {e}")]),
        }
    }

    pub fn parse(text: &str) -> (Self, Vec<String>) {
        let table: toml::Table = match text.parse() {
            Ok(t) => t,
            Err(e) => return (Self::default(), vec![format!("{FILE}: {e}")]),
        };
        let (mut out, mut notes) = (Self::default(), Vec::new());
        for (key, value) in table {
            let Some((name, [min, max])) = KNOBS.iter().find(|k| k.0 == key) else {
                notes.push(format!("{FILE}: no conozco `{key}`"));
                continue;
            };
            match value.as_float().map(|v| v as f32).or(value.as_integer().map(|v| v as f32)) {
                Some(v) if v.is_finite() => {
                    if !(*min..=*max).contains(&v) {
                        notes.push(format!("{FILE}: `{key}` va de {min} a {max}, y pone {v}"));
                    }
                    out.0.insert(name, v.clamp(*min, *max));
                }
                _ => notes.push(format!("{FILE}: `{key}` tiene que ser un número")),
            }
        }
        (out, notes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_wrong_is_told_and_the_rest_is_kept() {
        let (t, notes) = Tuning::parse("agarre = 2.1   # Agarre\nmasa_kg = 1800\nfreno = 99\nturbo = 1\nvia = \"ancha\"\n");
        assert_eq!(t.0, BTreeMap::from([("agarre", 2.1), ("masa_kg", 1800.0), ("freno", 30.0)]));
        assert_eq!(notes.len(), 3, "{notes:?}");
        let (t, notes) = Tuning::parse("agarre = ");
        assert!(t.0.is_empty() && notes.len() == 1);
        assert_eq!(Tuning::read(Path::new("/no/existe")), Default::default());
    }
}
