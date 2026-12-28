//! Coches con modelo propio: `coches/listos/<carpeta>/` (docs/COCHES.md).
//!
//! ```text
//! coches/listos/
//!   grupos.toml            qué coches usa la calle, la policía…
//!   furgo_vieja/
//!     ficha.toml           cómo es: etiquetas, conducción, colores ([`CarFile`])
//!     conduccion.toml      ajustes de conducción, si los tiene ([`Tuning`])
//!     coche.glb, *.ktx2    el modelo (`coches/tools/convierte.py`)
//!     coche.json           sitio de las ruedas y de las luces de policía
//! ```
//!
//! La ficha dice cómo es el coche, nunca quién lo lleva. Quién lleva qué lo dicen los grupos, que
//! eligen por etiquetas, y cada ciudad puede cambiarlos con su `coches.toml`.

use crate::tuning::Tuning;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// Etiqueta con reglas propias: estos coches solo salen en los grupos que la piden.
pub const POLICE: &str = "policia";
/// Grupo de los coches que circulan.
pub const STREET: &str = "calle";
/// Licencia de lo que se usa en casa y no se puede repartir.
pub const PRIVATE: &str = "privado";
pub const MAX_FREQUENCY: u32 = 10;

/// Pinturas de la calle, con el nombre que llevan en las fichas.
pub const PAINTS: [(&str, [f32; 3]); 9] = [
    ("blanco", [0.88, 0.88, 0.86]),
    ("azul", [0.10, 0.20, 0.42]),
    ("gris", [0.55, 0.56, 0.58]),
    ("negro", [0.09, 0.09, 0.10]),
    ("rojo", [0.62, 0.08, 0.07]),
    ("crema", [0.82, 0.80, 0.74]),
    ("antracita", [0.24, 0.26, 0.28]),
    ("verde", [0.16, 0.32, 0.24]),
    ("naranja", [0.80, 0.52, 0.10]),
];
/// La chapa como viene en el modelo, sin teñir.
pub const OWN_PAINT: &str = "propio";

/// Color de una ficha: `propio`, uno de [`PAINTS`] o `#rrggbb`.
pub fn paint(name: &str) -> Option<[f32; 3]> {
    if name == OWN_PAINT {
        return Some([1.0; 3]);
    }
    if let Some(hex) = name.strip_prefix('#') {
        let n = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6 && hex.is_ascii())?;
        return Some([16, 8, 0].map(|s| (n >> s & 255) as f32 / 255.0));
    }
    PAINTS.iter().find(|p| p.0 == name).map(|p| p.1)
}

/// Con qué carácter se conduce (docs/CONDUCCION.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drives {
    Utilitario,
    Berlina,
    Todoterreno,
    Deportivo,
    /// Largo, alto y pesado. Pasa por la calle, no lo pide nadie más.
    Camion,
    /// Se va encima y no dentro: patinetes, monociclos y monorruedas ([`Rider`]).
    Patinete,
}

impl Drives {
    pub const ALL: [Self; 6] = [Self::Utilitario, Self::Berlina, Self::Todoterreno, Self::Deportivo, Self::Camion, Self::Patinete];

    pub fn label(self) -> &'static str {
        match self {
            Self::Utilitario => "Utilitario",
            Self::Berlina => "Berlina",
            Self::Todoterreno => "Todoterreno",
            Self::Deportivo => "Deportivo",
            Self::Camion => "Camión",
            Self::Patinete => "Patinete",
        }
    }

    /// Como se escribe en la ficha.
    pub fn key(self) -> &'static str {
        match self {
            Self::Utilitario => "utilitario",
            Self::Berlina => "berlina",
            Self::Todoterreno => "todoterreno",
            Self::Deportivo => "deportivo",
            Self::Camion => "camion",
            Self::Patinete => "patinete",
        }
    }
}

fn usual() -> u32 {
    5
}

/// `ficha.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarFile {
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "conduce_como")]
    pub drives: Drives,
    #[serde(rename = "etiquetas", default)]
    pub tags: Vec<String>,
    /// De 0 (no sale nunca) a [`MAX_FREQUENCY`], comparado con los demás de su clase.
    #[serde(rename = "frecuencia", default = "usual")]
    pub frequency: u32,
    /// Vacío, cualquiera de la calle.
    #[serde(rename = "colores", default)]
    pub paints: Vec<String>,
    /// Velocidad punta (km/h). Sin ella, la de los de su clase.
    #[serde(rename = "punta_kmh", default)]
    pub top_kmh: Option<u32>,
    #[serde(rename = "autor")]
    pub author: String,
    #[serde(rename = "licencia")]
    pub license: String,
    #[serde(rename = "procedencia", default)]
    pub provenance: String,
    /// Puesto de conducción. Sin él no se ve a nadie al volante.
    #[serde(rename = "conductor", default)]
    pub seat: Option<Seat>,
    /// En los que se va encima, cómo se va. Sin ello no se ve a nadie.
    #[serde(rename = "montado", default)]
    pub rider: Option<Rider>,
}

/// Quien va encima de un patinete, en los ejes de [`Seat`]. De pies y manos, primero los izquierdos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rider {
    #[serde(rename = "cadera")]
    pub hip: [f32; 3],
    /// Dónde pisa cada pie.
    #[serde(rename = "pies")]
    pub feet: [[f32; 3]; 2],
    /// Puños del manillar. Sin manillar, los brazos van sueltos.
    #[serde(rename = "manos", default)]
    pub hands: Option<[[f32; 3]; 2]>,
    #[serde(rename = "sentado", default)]
    pub sits: bool,
}

/// En metros desde el origen del modelo: x a la derecha, y arriba, −z hacia el morro. El origen está
/// en el centro del coche, a 0,75 m del suelo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    #[serde(rename = "cadera")]
    pub hip: [f32; 3],
    /// Lo que se echa hacia atrás la espalda (radianes).
    #[serde(rename = "espalda")]
    pub recline: f32,
    /// Alto del forro del techo.
    #[serde(rename = "techo")]
    pub roof: f32,
    /// Centro del volante, su radio y hacia dónde sube el aro.
    #[serde(rename = "volante")]
    pub wheel: [f32; 3],
    #[serde(rename = "radio_volante")]
    pub rim: f32,
    #[serde(rename = "subida_volante")]
    pub rim_up: [f32; 3],
    /// Tobillos: alto y fondo.
    #[serde(rename = "pedales")]
    pub pedals: [f32; 2],
}

impl CarFile {
    pub fn is_police(&self) -> bool {
        self.tags.iter().any(|t| t == POLICE)
    }

    /// Lo que está mal en la ficha.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.name.trim().is_empty() {
            out.push("falta el nombre (`nombre`)".into());
        }
        if self.frequency > MAX_FREQUENCY {
            out.push(format!("`frecuencia` va de 0 a {MAX_FREQUENCY}, y pone {}", self.frequency));
        }
        if self.top_kmh.is_some_and(|v| !(5..=350).contains(&v)) {
            out.push("`punta_kmh` va de 5 a 350".into());
        }
        if self.drives == Drives::Patinete && self.rider.is_none() {
            out.push("a un patinete hay que decirle dónde van los pies y la cadera (`[montado]`)".into());
        }
        for c in self.paints.iter().filter(|c| paint(c).is_none()) {
            let known: Vec<_> = PAINTS.iter().map(|p| p.0).collect();
            out.push(format!("no conozco el color «{c}»: vale {OWN_PAINT}, {} o uno como \"#1e90ff\"", known.join(", ")));
        }
        out
    }

    /// Color de la chapa del coche número `n` de la calle, que iba a llevar `street`.
    pub fn tint(&self, n: usize, street: [f32; 3]) -> [f32; 3] {
        self.paints.get(n % self.paints.len().max(1)).and_then(|c| paint(c)).unwrap_or(street)
    }
}

/// Un grupo: los coches que llevan todas las `etiquetas` y ninguna de `sin`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    #[serde(rename = "etiquetas", default)]
    pub tags: Vec<String>,
    #[serde(rename = "sin", default)]
    pub without: Vec<String>,
}

impl Group {
    pub fn takes(&self, car: &CarFile) -> bool {
        // Aunque el grupo no lo diga: una patrulla no circula como un coche cualquiera.
        (!car.is_police() || self.tags.iter().any(|t| t == POLICE)) && self.tags.iter().all(|t| car.tags.contains(t)) && !self.without.iter().any(|t| car.tags.contains(t))
    }
}

pub type Groups = BTreeMap<String, Group>;

/// Lee `grupos.toml` o el `coches.toml` de una ciudad; `None` si no está.
pub fn read_groups(path: &Path) -> Result<Option<Groups>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).map(Some).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Car {
    /// Nombre de su carpeta.
    pub id: String,
    pub file: CarFile,
    pub tuning: Tuning,
}

impl Car {
    pub fn read(dir: &Path) -> Result<Self, String> {
        let id = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let path = dir.join("ficha.toml");
        if !path.is_file() {
            // Lo que pasa al descomprimir un zip que ya traía su carpeta.
            let deeper = std::fs::read_dir(dir).ok().and_then(|d| d.flatten().find(|e| e.path().join("ficha.toml").is_file()));
            return Err(match deeper {
                Some(e) => format!("la ficha está una carpeta más adentro: saca «{}» y ponla directamente en coches/listos", e.file_name().to_string_lossy()),
                None => "falta ficha.toml".into(),
            });
        }
        if id.contains(['#', ':', '%', '?']) {
            return Err("el nombre de la carpeta no puede llevar # : % ni ?".into());
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("ficha.toml: {e}"))?;
        let file: CarFile = toml::from_str(&text).map_err(|e| format!("ficha.toml: {e}"))?;
        Ok(Self { id, file, tuning: Tuning::read(dir).0 })
    }
}

/// Los coches instalados y quién usa cada uno.
#[derive(Debug, Clone, Default)]
pub struct Garage {
    /// Por orden de carpeta.
    pub cars: Vec<Arc<Car>>,
    pub groups: Groups,
}

impl Garage {
    /// `dir`: `coches/listos`. `city`: la carpeta de la ciudad, que puede cambiar grupos. Lo que está
    /// mal se salta y se cuenta en los avisos.
    pub fn read(dir: &Path, city: Option<&Path>) -> (Self, Vec<String>) {
        let (mut out, mut notes) = (Self::default(), Vec::new());
        for path in [Some(dir.join("grupos.toml")), city.map(|c| c.join("coches.toml"))].into_iter().flatten() {
            match read_groups(&path) {
                Ok(groups) => out.groups.extend(groups.unwrap_or_default()),
                Err(e) => notes.push(e),
            }
        }
        for folder in car_dirs(dir) {
            let id = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
            match Car::read(&folder).and_then(|c| c.file.problems().into_iter().next().map_or(Ok(c), Err)) {
                Ok(c) => {
                    // Un ajuste mal escrito no deja al coche sin salir.
                    notes.extend(Tuning::read(&folder).1.into_iter().map(|n| format!("coche «{id}»: {n}")));
                    out.cars.push(Arc::new(c));
                }
                Err(e) => notes.push(format!("coche «{id}»: {e}")),
            }
        }
        (out, notes)
    }

    pub fn get(&self, id: &str) -> Option<&Arc<Car>> {
        self.cars.iter().find(|c| c.id == id)
    }

    /// Un coche de un grupo, y de una clase si se pide: siempre el mismo con el mismo `seed`, y más
    /// veces los de más `frecuencia`. `None` si no hay ninguno que valga.
    pub fn pick(&self, group: &str, drives: Option<Drives>, seed: usize, usable: impl Fn(&Car) -> bool) -> Option<&Arc<Car>> {
        let group = self.groups.get(group)?;
        let fits: Vec<_> = self.cars.iter().filter(|c| group.takes(&c.file) && drives.is_none_or(|d| d == c.file.drives) && usable(c)).collect();
        let total: u64 = fits.iter().map(|c| c.file.frequency as u64).sum();
        let mut n = mix(seed as u64).checked_rem(total)?;
        fits.into_iter().find(|c| {
            let here = n < c.file.frequency as u64;
            n = n.saturating_sub(c.file.frequency as u64);
            here
        })
    }
}

/// Carpetas de coches, en orden.
pub fn car_dirs(dir: &Path) -> Vec<std::path::PathBuf> {
    let hidden = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(['.', '_']));
    let mut v: Vec<_> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !hidden(p)).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Desordena un número (splitmix64), para que coches seguidos no salgan iguales.
fn mix(n: u64) -> u64 {
    let n = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ (n >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(id: &str, drives: Drives, tags: &[&str], frequency: u32) -> Arc<Car> {
        let file = CarFile { name: id.into(), drives, tags: tags.iter().map(|t| t.to_string()).collect(), frequency, paints: vec![], author: "yo".into(), license: "CC0-1.0".into(), provenance: String::new(), top_kmh: None, seat: None, rider: None };
        Arc::new(Car { id: id.into(), file, tuning: Default::default() })
    }

    /// Los grupos que vienen con el juego.
    fn garage(cars: Vec<Arc<Car>>) -> Garage {
        Garage { cars, groups: toml::from_str(include_str!("../../listos/grupos.toml")).unwrap() }
    }

    #[test]
    fn the_shortest_file_works_and_typos_are_told() {
        let short = "nombre = \"Furgo\"\nconduce_como = \"todoterreno\"\nautor = \"Ana\"\nlicencia = \"CC0-1.0\"\n";
        let f: CarFile = toml::from_str(short).unwrap();
        assert_eq!((f.frequency, f.problems().len()), (5, 0));
        assert!(toml::from_str::<CarFile>(&format!("{short}frecuensia = 3\n")).unwrap_err().to_string().contains("frecuensia"));
        let f: CarFile = toml::from_str(&format!("{short}frecuencia = 40\ncolores = [\"fucsia\", \"#1e90ff\"]\n")).unwrap();
        assert_eq!(f.problems().len(), 2, "{:?}", f.problems());
    }

    #[test]
    fn a_scooter_says_where_its_rider_stands() {
        let short = "nombre = \"Patín\"\nconduce_como = \"patinete\"\npunta_kmh = 25\nautor = \"Ana\"\nlicencia = \"CC0-1.0\"\n";
        assert!(toml::from_str::<CarFile>(short).unwrap().problems()[0].contains("montado"));
        let f: CarFile = toml::from_str(&format!("{short}[montado]\ncadera = [0.0, 0.3, 0.1]\npies = [[-0.05, -0.6, 0.0], [0.05, -0.6, 0.1]]\n")).unwrap();
        assert!(f.problems().is_empty() && f.rider.unwrap().hands.is_none());
    }

    #[test]
    fn paints_have_names_codes_and_the_one_of_the_model() {
        assert_eq!(paint("propio"), Some([1.0; 3]));
        assert_eq!(paint("#ff0000"), Some([1.0, 0.0, 0.0]));
        assert_eq!(paint("rojo"), Some(PAINTS[4].1));
        assert!(["", "#", "#fff", "#ñññ", "#gggggg", "fucsia"].iter().all(|c| paint(c).is_none()));
        let mut f = car("a", Drives::Berlina, &[], 1).file.clone();
        assert_eq!(f.tint(3, [0.5; 3]), [0.5; 3], "sin colores, el de la calle");
        f.paints = vec!["propio".into()];
        assert_eq!(f.tint(3, [0.5; 3]), [1.0; 3]);
    }

    #[test]
    fn a_patrol_never_mixes_with_the_street() {
        let g = garage(vec![car("patrulla", Drives::Berlina, &["policia"], 10), car("panda", Drives::Berlina, &[], 1)]);
        for seed in 0..200 {
            assert_eq!(g.pick(STREET, None, seed, |_| true).unwrap().id, "panda");
            assert_eq!(g.pick("policia", None, seed, |_| true).unwrap().id, "patrulla");
        }
        // Ni aunque una ciudad escriba mal su grupo.
        assert!(!Group::default().takes(&g.cars[0].file));
    }

    #[test]
    fn a_plain_patrol_answers_every_star_and_the_special_ones_wait() {
        let g = garage(vec![car("normal", Drives::Berlina, &["policia"], 1), car("veloz", Drives::Deportivo, &["policia", "rapido"], 1)]);
        let seen = |group: &str| (0..99).filter_map(|s| g.pick(group, None, s, |_| true)).map(|c| c.id.as_str()).collect::<std::collections::BTreeSet<_>>();
        for level in 1..=5 {
            assert!(seen(&format!("policia_{level}")).contains("normal"), "{level} estrellas");
        }
        assert!(!seen("policia_1").contains("veloz") && seen("policia_5").contains("veloz"));
    }

    #[test]
    fn frequency_decides_how_often_and_zero_is_never() {
        let g = garage(vec![car("raro", Drives::Utilitario, &[], 1), car("comun", Drives::Utilitario, &[], 9), car("guardado", Drives::Utilitario, &[], 0), car("otro", Drives::Deportivo, &[], 9)]);
        let n = |id: &str| (0..1000).filter(|s| g.pick(STREET, Some(Drives::Utilitario), *s, |_| true).unwrap().id == id).count();
        assert!((60..140).contains(&n("raro")), "{}", n("raro"));
        assert_eq!((n("guardado"), n("otro")), (0, 0));
        assert!(g.pick(STREET, Some(Drives::Todoterreno), 1, |_| true).is_none() && g.pick("no existe", None, 1, |_| true).is_none());
        assert!(g.pick(STREET, None, 1, |_| false).is_none(), "sin modelo en disco");
    }

    #[test]
    fn a_folder_is_enough_and_a_broken_one_does_not_stop_the_rest() {
        let root = std::env::temp_dir().join(format!("oc-coches-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |path: &str, text: &str| {
            let p = root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        let good = "nombre = \"Furgo\"\nconduce_como = \"todoterreno\"\netiquetas = [\"viejo\"]\nautor = \"Ana\"\nlicencia = \"CC0-1.0\"\n";
        put("coches/grupos.toml", "[calle]\n");
        put("coches/Mi furgo/ficha.toml", good);
        put("coches/Mi furgo/conduccion.toml", "agarre = 1.2\nturbo = 3\n");
        put("coches/rota/ficha.toml", "nombre = ");
        put("coches/zip/dentro/ficha.toml", good);
        put("ciudad/coches.toml", "[calle]\nsin = [\"viejo\"]\n");
        let (g, notes) = Garage::read(&root.join("coches"), None);
        assert!(g.get("Mi furgo").is_some_and(|c| c.tuning.0["agarre"] == 1.2) && g.cars.len() == 1);
        assert!(notes.len() == 3 && notes.iter().any(|n| n.contains("turbo")) && notes.iter().any(|n| n.contains("más adentro") && n.contains("dentro")), "{notes:?}");
        assert!(g.pick(STREET, None, 0, |_| true).is_some());
        let (g, _) = Garage::read(&root.join("coches"), Some(&root.join("ciudad")));
        assert!(g.pick(STREET, None, 0, |_| true).is_none(), "manda la ciudad");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
