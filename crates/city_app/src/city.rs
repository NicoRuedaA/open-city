//! La ciudad en marcha, para el resto del juego: en qué distrito cae cada punto, dónde están sus
//! ficheros y cómo se cambia por otra (docs/CIUDADES.md). El formato es de `city_proto::city`.

pub use gameplay::ground::{is_below, pushed, flight, spot, ground, on_ground, up, tilt, parked, AXLE_M};
pub use gameplay::ground::{zone, net};
use bevy::asset::io::AssetSourceBuilder;
use bevy::prelude::*;
use city_types::DistrictCoord;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub use city_proto::city::{current, City, Point, Zone};

/// Metros en el plano de `a` a `b`. De un paso inferior a la calle de encima, o de debajo de un puente a su
/// tablero, no se llega andando en línea recta: cuenta como lejos. De lo cubierto a su rampa, sí.
pub fn apart(a: Vec3, b: Vec3) -> f32 {
    const LEVEL_M: f32 = 60.0;
    a.xz().distance(b.xz()) + if is_below(a) == is_below(b) || current().share_tunnel(a.to_array(), b.to_array()) { 0.0 } else { LEVEL_M }
}

/// Punto de un carril, a la altura de su calzada.
pub fn on_lane(lane: &city_sim::traffic::Lane, [x, z]: Point) -> Vec3 {
    Vec3::new(x, if lane.is_lower([x, z]) { current().ground_below(x, z) } else { current().ground(x, z) }, z)
}

/// ¿Está `p` en un distrito de calles a mano? Ahí no hay mapa de aceras: se anda en línea recta.
pub fn is_free(p: Vec3) -> bool {
    current().is_free_at(p.x, p.z)
}

/// Camino a pie de `from` a `to` donde se anda en línea recta ([`City::way`]).
pub fn way(from: [f32; 3], to: [f32; 3]) -> Vec<[f32; 3]> {
    current().way(from, to)
}

/// ¿Se ven, sin una pared de una casa del decorado por medio?
pub fn in_sight(a: [f32; 3], b: [f32; 3]) -> bool {
    city_proto::rooms::in_sight(&current().rooms, a, b)
}

/// ¿Se está en `spot` como en `foot`: los dos en la calle, o en la misma casa del decorado y en el mismo
/// piso? Un peldaño no vale.
pub fn same_floor(spot: Vec3, foot: Vec3) -> bool {
    const STEP_M: f32 = 0.3;
    let room = |p: Vec3| current().room_at(p.x, p.z);
    match (room(spot), room(foot)) {
        (None, None) => true,
        (Some(a), Some(b)) => std::ptr::eq(a, b) && (a.ground_near(spot.x, foot.y, spot.z) - foot.y).abs() < STEP_M,
        _ => false,
    }
}

/// Distrito en cuadrícula, el que tiene mapa de aceras. Sin él, el primero, donde nadie lo usa.
pub fn walk_district() -> DistrictCoord {
    current().grid().or(current().zones.first()).map_or(DistrictCoord::new(0, 0), |z| z.coord)
}

/// Carpeta de lo que es del juego y no de una ciudad.
pub fn assets_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// Deja cargar los ficheros de la ciudad como `ciudad://…` y los coches como `coches://…`. Va antes que los
/// del motor.
pub struct CityFilesPlugin(pub PathBuf);

impl Default for CityFilesPlugin {
    fn default() -> Self {
        Self(current().root.clone())
    }
}

impl Plugin for CityFilesPlugin {
    fn build(&self, app: &mut App) {
        app.register_asset_source(city_render::plaza::CITY_SOURCE, crate::packed_files::source(&self.0.to_string_lossy()));
        app.register_asset_source(crate::territory::HOUSES, crate::territory::source());
        app.register_asset_source(car_files::SOURCE, AssetSourceBuilder::platform_default(&assets_dir().join("..").join(car_files::DIR).to_string_lossy(), None));
    }
}

/// Abre la ciudad: `OC_CIUDAD`, la elegida en el menú o la de siempre. Devuelve los avisos.
pub fn open() -> Vec<String> {
    let asked = std::env::var(VARIABLE).ok();
    // Los modos automáticos no miran lo que elige quien juega, salvo que se les dé su carpeta.
    let chosen = (!crate::modes::automatic() || std::env::var_os("OC_SAVES").is_some()).then(|| std::fs::read_to_string(choice_file()).ok()).flatten().map(|s| s.trim().to_owned());
    // Son nombres de carpeta y nada más.
    let wanted: Vec<String> = asked.into_iter().chain(chosen).filter(|id| !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\'])).collect();
    // El recorrido de medida entra en una casa del barrio en cuadrícula, que con el municipio no está;
    // y el bench de Rocketbox corre sin HUD ni tráfico, que el municipio espera.
    let whole = !crate::bench::bench_enabled() && crate::rocketbox::bench_count().is_none() && std::env::var_os("OC_SIN_MUNICIPIO").is_none();
    city_proto::city::open(&wanted, whole)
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
