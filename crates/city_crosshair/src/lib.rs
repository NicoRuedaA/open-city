//! Lógica pura de la mira (sin Bevy): qué forma y color dibuja, cuánto se abre con el
//! disparo y el movimiento (estilo CS:GO), el destello de acierto de cuatro trazos y la
//! síntesis de su sonido. El render nativo (`city_render::reticle`) y el puente con el
//! juego (`city_app::crosshair`) solo consumen lo que se decide aquí.

mod colors;
mod hit;
mod resolve;
mod spread;
mod style;

pub use colors::*;
pub use hit::*;
pub use resolve::*;
pub use spread::*;
pub use style::*;

#[cfg(test)]
mod tests;
