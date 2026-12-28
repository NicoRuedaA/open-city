//! La ciudad en marcha, para el resto del juego: en qué distrito cae cada punto, dónde están sus
//! ficheros y cómo se cambia por otra (docs/CIUDADES.md). El formato es de `city_proto::city`.

use bevy::asset::io::AssetSourceBuilder;
use bevy::prelude::*;
use city_types::DistrictCoord;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub use city_proto::city::{current, City, Network, Point, Zone};

/// Distrito en el que cae `p`, o el más cercano.
pub fn zone(p: Vec3) -> usize {
    current().nearest_zone([p.x, p.z])
}

/// Red de calles de `p`: su número en `Traffic`.
pub fn network(p: Vec3) -> usize {
    current().network_at([p.x, p.z])
}

/// ¿Está `p` en un distrito de calles a mano? Ahí no hay mapa de aceras: se anda en línea recta.
pub fn is_free(p: Vec3) -> bool {
    current().is_free_at(p.x, p.z)
}

/// Distrito en cuadrícula, el que tiene mapa de aceras. Sin él, el primero, donde nadie lo usa.
pub fn walk_district() -> DistrictCoord {
    current().grid().or(current().zones.first()).map_or(DistrictCoord::new(0, 0), |z| z.coord)
}

/// Punto del plano a `y` metros del suelo.
pub fn spot(p: Point, y: f32) -> Vec3 {
    Vec3::new(p[0], ground([p[0], 0.0, p[1]].into()) + y, p[1])
}

/// Altura del suelo de la ciudad bajo `p` (0 en una llana). No cuenta lo construido encima.
pub fn ground(p: Vec3) -> f32 {
    current().ground(p.x, p.z)
}

/// `p`, a `y` metros del suelo que tiene debajo.
pub fn on_ground(p: Vec3, y: f32) -> Vec3 {
    p.with_y(ground(p) + y)
}

/// Hacia dónde mira el suelo en `p`.
pub fn up(p: Vec3) -> Vec3 {
    let [east, south] = current().slope(p.x, p.z);
    if east == 0.0 && south == 0.0 { Vec3::Y } else { Vec3::new(-east, 1.0, -south).normalize() }
}

/// Giro para tumbar sobre la cuesta algo hecho para un suelo llano.
pub fn tilt(p: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, up(p))
}

/// Algo largo que mira hacia `dir` (en el plano) con su origen a `y` metros del suelo, apoyado en
/// la cuesta: el morro sube o baja con ella. `half` es lo que hay del centro a cada eje.
pub fn parked(at: Vec3, dir: Vec3, y: f32, half: f32) -> Transform {
    let dir = dir.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let (front, back) = (ground(at + dir * half), ground(at - dir * half));
    let along = Vec3::new(dir.x, (front - back) / (2.0 * half), dir.z);
    Transform::from_translation(at.with_y((front + back) / 2.0 + y)).looking_to(along, up(at))
}

/// Del centro de un coche a cada eje (m), para [`parked`].
pub const AXLE_M: f32 = 1.35;

/// Carpeta de lo que es del juego y no de una ciudad.
pub fn assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Deja cargar los ficheros de la ciudad como `ciudad://…`. Va antes que los del motor.
pub struct CityFilesPlugin(pub PathBuf);

impl Default for CityFilesPlugin {
    fn default() -> Self {
        Self(current().root.clone())
    }
}

impl Plugin for CityFilesPlugin {
    fn build(&self, app: &mut App) {
        app.register_asset_source(city_render::plaza::CITY_SOURCE, AssetSourceBuilder::platform_default(&self.0.to_string_lossy(), None));
    }
}

/// Abre la ciudad: `OC_CIUDAD`, la elegida en el menú o la de siempre. Devuelve los avisos.
pub fn open() -> Vec<String> {
    let asked = std::env::var(VARIABLE).ok();
    // Los modos automáticos no miran lo que elige quien juega, salvo que se les dé su carpeta.
    let chosen = (!crate::modes::automatic() || std::env::var_os("OC_SAVES").is_some()).then(|| std::fs::read_to_string(choice_file()).ok()).flatten().map(|s| s.trim().to_owned());
    // Son nombres de carpeta y nada más.
    let wanted: Vec<String> = asked.into_iter().chain(chosen).filter(|id| !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\'])).collect();
    city_proto::city::open(&wanted)
}

const VARIABLE: &str = "OC_CIUDAD";

/// Donde se apunta la ciudad elegida, junto a los ajustes.
pub fn choice_file() -> PathBuf {
    crate::save_files::folder().join("ciudad.txt")
}

static RESTART: AtomicBool = AtomicBool::new(false);

/// Apunta la ciudad para la próxima vez y pide volver a arrancar al cerrar.
pub fn choose(id: &str) -> std::io::Result<()> {
    let file = choice_file();
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::save_files::write_safely(&file, id.as_bytes())?;
    RESTART.store(true, Ordering::Relaxed);
    Ok(())
}

/// Con el juego ya cerrado, lo abre otra vez si se ha elegido otra ciudad.
pub fn restart_if_asked() {
    if !RESTART.load(Ordering::Relaxed) {
        return;
    }
    if let Err(e) = std::env::current_exe().and_then(relaunch) {
        eprintln!("no se ha podido volver a abrir el juego: {e}");
    }
}

fn relaunch(exe: PathBuf) -> std::io::Result<()> {
    let mut game = std::process::Command::new(exe);
    // Manda lo elegido en el menú, no la variable con la que se arrancó.
    game.args(std::env::args_os().skip(1)).env_remove(VARIABLE);
    // Donde se puede, en el mismo proceso: quien lo lanzó desde una consola sigue con él.
    #[cfg(unix)]
    return Err(std::os::unix::process::CommandExt::exec(&mut game));
    #[cfg(not(unix))]
    game.spawn().map(|_| ())
}

/// Ciudad instalada, para el menú.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub id: String,
    pub name: String,
    /// De qué va, o por qué no se puede abrir.
    pub about: String,
    pub works: bool,
}

/// Todas las instaladas, con la abierta la primera.
pub fn cards() -> Vec<Card> {
    let mut out: Vec<Card> = city_proto::city::installed()
        .into_iter()
        .map(|id| match City::load(&city_proto::city::cities_dir().join(&id)) {
            Ok(c) => Card { name: c.file.name, about: c.file.description, works: true, id },
            Err(e) => Card { name: id.clone(), about: format!("No se puede abrir. {e}"), works: false, id },
        })
        .collect();
    out.sort_by_key(|c| c.id != current().id);
    out
}
