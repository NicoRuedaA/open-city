//! Banco de pruebas de coches: verlos, ajustarlos y conducirlos en un escenario vacío con líneas.
//! La ficha, los ajustes, la conducción y los efectos son los del juego: `car_files`, `car_driving` y
//! `car_effects`, que vienen de open-city.

pub mod blender;
pub mod camera;
pub mod car;
pub mod cars;
pub mod controls;
pub mod convoy;
pub mod dents;
pub mod effects;
pub mod meter;
pub mod models;
pub mod panel;
pub mod script;
pub mod track;
pub mod view;

pub use car_driving::{tuning, vehicle};

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Carpeta de las fotos de la lista, y su nombre para el motor.
pub const PHOTOS: &str = "miniaturas";

/// La carpeta de car-editor: la que diga `CAR_EDITOR_DIR`, donde se compiló o la de ahora.
pub fn root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let here = |p: &PathBuf| p.join("listos").is_dir();
        std::env::var_os("CAR_EDITOR_DIR").map(PathBuf::from).into_iter().chain([PathBuf::from(env!("CARGO_MANIFEST_DIR"))]).chain(std::env::current_dir()).find(here).unwrap_or_else(|| ".".into())
    })
}

/// Donde está el cielo: en `assets/`, o en la del juego si la carpeta es la suya (`open-city/coches`).
pub fn assets() -> PathBuf {
    ["assets", "../assets"].map(|d| root().join(d)).into_iter().find(|d| d.is_dir()).unwrap_or_else(|| root().join("assets"))
}
