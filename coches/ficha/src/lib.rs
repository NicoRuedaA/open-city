//! Los coches en disco (docs/COCHES.md): una carpeta por coche en `coches/listos/`. Lo usan el juego y
//! car-editor, así que lo que guarda uno es lo que lee el otro.

pub mod cars;
pub mod model;
pub mod tuning;

/// Dónde están, desde la raíz del proyecto.
pub const DIR: &str = "coches/listos";
/// Su nombre para el motor: `coches://seat_ibiza/coche.glb`.
pub const SOURCE: &str = "coches";
