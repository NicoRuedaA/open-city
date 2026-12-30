//! Los números del motor que se cambian sin tocar código: `data/*.toml` (`data/LEEME.md`). Valen para todas
//! las ciudades. Son tres sistemas que no dependen uno de otro: qué está cargado ([`Loading`]), con cuánto
//! detalle se dibuja ([`Detail`]) y cuándo se entra en un edificio ([`Buildings`]).

use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Aparece a `on` metros y no se va hasta `off`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Band {
    #[serde(rename = "poner")]
    pub on: f32,
    #[serde(rename = "quitar")]
    pub off: f32,
}

impl Band {
    /// ¿Toca tenerlo a `d` metros, si ahora está puesto (`now`) o no?
    pub fn holds(self, d: f32, now: bool) -> bool {
        d <= if now { self.off } else { self.on }
    }

    fn check(self, what: &str) -> Result<(), String> {
        positive(what, &[self.on, self.off])?;
        ordered(what, "poner", self.on, "quitar", self.off)
    }
}

fn positive(what: &str, all: &[f32]) -> Result<(), String> {
    if all.iter().all(|v| v.is_finite() && *v >= 0.0) { Ok(()) } else { Err(format!("{what}: las distancias son números de 0 en adelante")) }
}

fn ordered(what: &str, a: &str, low: f32, b: &str, high: f32) -> Result<(), String> {
    if low <= high { Ok(()) } else { Err(format!("{what}: «{b}» ({high}) no puede ser menor que «{a}» ({low})")) }
}

trait Check {
    fn check(&self) -> Result<(), String>;
}

// --------------------------------------------------------------- carga.toml

/// Qué partes del mapa están puestas.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loading {
    #[serde(rename = "cuadrados")]
    pub squares: Squares,
    #[serde(rename = "coches")]
    pub cars: CarLoading,
    #[serde(rename = "gente")]
    pub people: PeopleLoading,
    #[serde(rename = "subida")]
    pub upload: Upload,
}

/// A qué ritmo pasan los modelos a la tarjeta gráfica.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upload {
    #[serde(rename = "megas_por_segundo")]
    pub mb_per_s: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Squares {
    #[serde(rename = "completo")]
    pub near: Band,
    #[serde(rename = "ligero")]
    pub mid: Band,
    #[serde(rename = "bulto")]
    pub far: Band,
    /// Hasta aquí los bultos llevan las copas de los árboles.
    #[serde(rename = "copas")]
    pub crowns: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CarLoading {
    #[serde(rename = "alrededor")]
    pub around: Band,
    /// El aparcado de adorno que pasa a ser uno de verdad.
    #[serde(rename = "aparcados")]
    pub parked: Band,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeopleLoading {
    #[serde(rename = "cerca")]
    pub from: f32,
    #[serde(rename = "lejos")]
    pub to: f32,
    #[serde(rename = "quitar")]
    pub off: f32,
}

impl Check for Loading {
    fn check(&self) -> Result<(), String> {
        let s = &self.squares;
        for (what, b) in [("cuadrados.completo", s.near), ("cuadrados.ligero", s.mid), ("cuadrados.bulto", s.far), ("coches.alrededor", self.cars.around), ("coches.aparcados", self.cars.parked)] {
            b.check(what)?;
        }
        ordered("cuadrados", "completo", s.near.off, "ligero", s.mid.on)?;
        ordered("cuadrados", "ligero", s.mid.off, "bulto", s.far.on)?;
        positive("cuadrados.copas", &[s.crowns])?;
        positive("subida.megas_por_segundo", &[self.upload.mb_per_s])?;
        let p = &self.people;
        positive("gente", &[p.from, p.to, p.off])?;
        ordered("gente", "cerca", p.from, "lejos", p.to)?;
        ordered("gente", "lejos", p.to, "quitar", p.off)
    }
}

// ------------------------------------------------------------- detalle.toml

/// Con cuánto detalle se dibuja cada cosa. Metros desde la cámara.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Detail {
    #[serde(rename = "edificios")]
    pub buildings: Steps,
    #[serde(rename = "fachadas")]
    pub facades: Full,
    #[serde(rename = "coches")]
    pub cars: Tiers,
    #[serde(rename = "taxis")]
    pub taxis: Full,
    #[serde(rename = "autobuses")]
    pub buses: Full,
    #[serde(rename = "gente")]
    pub people: Steps,
    #[serde(rename = "arboles")]
    pub trees: Tiers,
    #[serde(rename = "piezas")]
    pub parts: Parts,
    #[serde(rename = "muebles")]
    pub indoors: Full,
    #[serde(rename = "setos")]
    pub hedges: Reach,
    #[serde(rename = "cesped")]
    pub grass: Fade,
    #[serde(rename = "banderas")]
    pub flags: Reach,
    #[serde(rename = "mobiliario")]
    pub street: Street,
}

/// Completo, ligero y bulto.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tiers {
    #[serde(rename = "completo")]
    pub full: f32,
    #[serde(rename = "ligero")]
    pub light: f32,
}

/// Como [`Tiers`], y no se cambia de versión hasta pasarse del límite por `slack`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Steps {
    #[serde(rename = "completo")]
    pub full: f32,
    #[serde(rename = "ligero")]
    pub light: f32,
    #[serde(rename = "margen")]
    pub slack: f32,
}

impl Steps {
    /// Versión que toca a `d` metros (0 completa, 1 ligera, 2 bulto), si ahora lleva `now`.
    pub fn pick(self, d: f32, now: Option<usize>) -> usize {
        let Some(now) = now else { return (d >= self.full) as usize + (d > self.light) as usize };
        // Al alejarse, el límite se retrasa; al acercarse, se adelanta.
        let past = |edge: f32, k: usize| d > if now <= k { edge + self.slack } else { edge - self.slack };
        past(self.full, 0) as usize + past(self.light, 1) as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Full {
    #[serde(rename = "completo")]
    pub full: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reach {
    #[serde(rename = "hasta")]
    pub to: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fade {
    #[serde(rename = "desde")]
    pub from: f32,
    #[serde(rename = "hasta")]
    pub to: f32,
}

/// Hasta dónde se dibujan las piezas de los modelos de una ciudad, según su tamaño.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parts {
    #[serde(rename = "menudo")]
    pub tiny: f32,
    #[serde(rename = "pequeno")]
    pub small: f32,
    #[serde(rename = "mediano")]
    pub medium: f32,
    #[serde(rename = "grande")]
    pub large: f32,
}

/// Hasta dónde se dibuja lo de la calle.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Street {
    #[serde(rename = "semaforos")]
    pub signals: f32,
    #[serde(rename = "farolas")]
    pub lamps: f32,
    #[serde(rename = "coches_aparcados")]
    pub parked_cars: f32,
    #[serde(rename = "motos")]
    pub motorbikes: f32,
    #[serde(rename = "contenedores")]
    pub containers: f32,
    #[serde(rename = "senales")]
    pub signs: f32,
    #[serde(rename = "bancos")]
    pub benches: f32,
    #[serde(rename = "papeleras")]
    pub bins: f32,
    #[serde(rename = "bolardos")]
    pub bollards: f32,
    #[serde(rename = "menudo")]
    pub small: f32,
}

impl Check for Detail {
    fn check(&self) -> Result<(), String> {
        for (what, s) in [("edificios", self.buildings), ("gente", self.people)] {
            positive(what, &[s.full, s.light, s.slack])?;
            ordered(what, "completo", s.full, "ligero", s.light)?;
            // Si los dos márgenes se pisan, la versión ligera no se vería nunca.
            if s.full + s.slack > s.light - s.slack {
                return Err(format!("{what}: «margen» ({}) es demasiado grande para lo que hay entre «completo» y «ligero»", s.slack));
            }
        }
        for (what, t) in [("coches", self.cars), ("arboles", self.trees)] {
            positive(what, &[t.full, t.light])?;
            ordered(what, "completo", t.full, "ligero", t.light)?;
        }
        let p = &self.parts;
        positive("piezas", &[p.tiny, p.small, p.medium, p.large])?;
        for (what, v) in [("fachadas", self.facades.full), ("taxis", self.taxis.full), ("autobuses", self.buses.full), ("muebles", self.indoors.full), ("setos", self.hedges.to), ("banderas", self.flags.to)] {
            positive(what, &[v])?;
        }
        positive("cesped", &[self.grass.from, self.grass.to])?;
        ordered("cesped", "desde", self.grass.from, "hasta", self.grass.to)?;
        let s = &self.street;
        positive("mobiliario", &[s.signals, s.lamps, s.parked_cars, s.motorbikes, s.containers, s.signs, s.benches, s.bins, s.bollards, s.small])
    }
}

// ----------------------------------------------------------- edificios.toml

/// Cuándo se puede entrar en un edificio.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Buildings {
    #[serde(rename = "interior")]
    pub interior: Band,
    #[serde(rename = "puerta_abierta")]
    pub open_door: Band,
    /// Los que se tienen en memoria.
    #[serde(rename = "preparados")]
    pub ready: Band,
    #[serde(rename = "casas")]
    pub houses: Houses,
}

/// Casas que se hacen con los datos del Catastro.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Houses {
    #[serde(rename = "hacer")]
    pub made: Band,
    /// En coche no da tiempo a entrar: solo las que se tienen encima.
    #[serde(rename = "deprisa")]
    pub fast: f32,
    #[serde(rename = "rota")]
    pub broken: f32,
    #[serde(rename = "apuntando")]
    pub aim: f32,
    #[serde(rename = "maximo")]
    pub most: usize,
}

impl Buildings {
    /// ¿Toca tener puesto lo de dentro? Solo cuentan la distancia y las puertas, no cómo se dibuje la fachada.
    pub fn indoors(&self, d: f32, door_open: bool, now: bool) -> bool {
        self.interior.holds(d, now) || (door_open && self.open_door.holds(d, now))
    }
}

impl Check for Buildings {
    fn check(&self) -> Result<(), String> {
        for (what, b) in [("interior", self.interior), ("puerta_abierta", self.open_door), ("preparados", self.ready), ("casas.hacer", self.houses.made)] {
            b.check(what)?;
        }
        ordered("interior y preparados", "interior", self.interior.off, "preparados", self.ready.on)?;
        positive("casas", &[self.houses.fast, self.houses.broken, self.houses.aim])
    }
}

// ------------------------------------------------------------------- lectura

/// Todo lo de `data/`.
#[derive(Debug, Clone, PartialEq)]
pub struct Data {
    pub loading: Loading,
    pub detail: Detail,
    pub buildings: Buildings,
}

/// Los de serie son los mismos ficheros, metidos en el juego al compilarlo.
const LOADING: &str = include_str!("../../../data/carga.toml");
const DETAIL: &str = include_str!("../../../data/detalle.toml");
const BUILDINGS: &str = include_str!("../../../data/edificios.toml");

fn parse<T: DeserializeOwned + Check>(text: &str) -> Result<T, String> {
    let out: T = toml::from_str(text).map_err(|e| e.to_string())?;
    out.check()?;
    Ok(out)
}

/// Lee uno; si falta o está mal, lo dice y vale el de serie.
fn file<T: DeserializeOwned + Check>(dir: &Path, name: &str, stock: &str, notes: &mut Vec<String>) -> T {
    let path = dir.join(name);
    match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| parse(&t)) {
        Ok(v) => v,
        Err(e) => {
            notes.push(format!("data/{name} no vale, así que se usan los valores de serie: {e}"));
            parse(stock).expect("los valores de serie son correctos")
        }
    }
}

impl Data {
    /// Lee la carpeta. Devuelve también los avisos de lo que esté mal.
    pub fn read(dir: &Path) -> (Self, Vec<String>) {
        let mut notes = Vec::new();
        let data = Self { loading: file(dir, "carga.toml", LOADING, &mut notes), detail: file(dir, "detalle.toml", DETAIL, &mut notes), buildings: file(dir, "edificios.toml", BUILDINGS, &mut notes) };
        (data, notes)
    }
}

/// La carpeta: `OC_DATA` o la del proyecto.
pub fn dir() -> PathBuf {
    std::env::var_os("OC_DATA").map_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data")), PathBuf::from)
}

static DATA: LazyLock<(Data, Vec<String>)> = LazyLock::new(|| Data::read(&dir()));

/// Los números de esta partida. Se leen una vez, al empezar.
pub fn data() -> &'static Data {
    &DATA.0
}

/// Qué ficheros están mal, para decirlo al empezar.
pub fn notes() -> &'static [String] {
    &DATA.1
}

pub fn loading() -> &'static Loading {
    &data().loading
}

pub fn detail() -> &'static Detail {
    &data().detail
}

pub fn buildings() -> &'static Buildings {
    &data().buildings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_of_the_project_is_right() {
        let (_, notes) = Data::read(&PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data")));
        assert!(notes.is_empty(), "{notes:?}");
    }

    /// Un fichero mal escrito no impide jugar ni estropea los otros.
    #[test]
    fn a_broken_file_only_loses_itself() {
        let dir = std::env::temp_dir().join(format!("oc-data-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("carga.toml"), LOADING).unwrap();
        std::fs::write(dir.join("detalle.toml"), DETAIL.replace("completo = 18", "completo = 21")).unwrap();
        std::fs::write(dir.join("edificios.toml"), BUILDINGS.replace("quitar = 34", "quitar = 3")).unwrap();
        let (data, notes) = Data::read(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(data.detail.cars.full, 21.0);
        assert_eq!(data.buildings, parse(BUILDINGS).unwrap());
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("edificios.toml") && notes[0].contains("interior") && notes[0].contains("quitar"), "{notes:?}");
    }

    #[test]
    fn a_misspelt_name_is_noticed() {
        let e = parse::<Detail>(&DETAIL.replace("[coches]", "[cochez]")).unwrap_err();
        assert!(e.contains("cochez"), "{e}");
    }

    /// En el límite se queda como estaba, tanto al alejarse como al acercarse.
    #[test]
    fn versions_do_not_flicker_on_the_edge() {
        let s = Steps { full: 60.0, light: 150.0, slack: 4.0 };
        assert_eq!([10.0, 59.9, 60.0, 150.0, 151.0].map(|d| s.pick(d, None)), [0, 0, 1, 1, 2]);
        assert_eq!([s.pick(62.0, Some(0)), s.pick(58.0, Some(1)), s.pick(65.0, Some(0)), s.pick(55.0, Some(1))], [0, 1, 1, 0]);
        assert_eq!([s.pick(148.0, Some(2)), s.pick(145.0, Some(2)), s.pick(153.0, Some(1)), s.pick(155.0, Some(1))], [2, 1, 1, 2]);
        assert_eq!([s.pick(10.0, Some(2)), s.pick(400.0, Some(0))], [0, 2]);
    }

    /// Lo de dentro no mira ni un número del detalle ni de la carga.
    #[test]
    fn going_indoors_only_needs_its_own_distances() {
        let b: Buildings = parse(BUILDINGS).unwrap();
        assert!(b.indoors(29.0, false, false) && !b.indoors(32.0, false, false) && b.indoors(32.0, false, true) && !b.indoors(35.0, false, true));
        assert!(b.indoors(45.0, true, false) && !b.indoors(62.0, true, false) && b.indoors(62.0, true, true) && !b.indoors(200.0, true, true));
    }
}
