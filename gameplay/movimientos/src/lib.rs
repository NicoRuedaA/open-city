//! La biblioteca de movimientos de Cdevida (`assets/movimientos`), tal como la publica, y cómo se
//! ajusta al cuerpo de cada persona.
//!
//! [`Pack`] abre un paquete `.npc` y saca de él un movimiento cuando hace falta, sin leer los demás.
//! [`Rest`] es el esqueleto de alguien, de pie y quieto. [`Move::fit`] lleva el movimiento a ese
//! esqueleto: cada tramo de brazos y piernas apunta hacia donde apunta en el original, aunque el
//! cuerpo sea más ancho o más bajo.

mod fit;
mod pack;

pub use fit::{Fitted, Rest};
pub use pack::{Error, Pack, Sex};

use glam::{Quat, Vec3};
use std::sync::Arc;

/// Un movimiento, sobre el cuerpo de quien lo grabó.
#[derive(Clone, Debug)]
pub struct Move {
    pub name: String,
    /// Lo que dura (s).
    pub seconds: f32,
    /// Al acabar puede volver a empezar sin que se note.
    pub looped: bool,
    /// A qué velocidad avanza (m/s).
    pub speed: f32,
    /// El cuerpo de quien lo grabó.
    pub body: Arc<Rest>,
    /// Por cada hueso de `body`, cuánto se ha girado en cada momento desde que estaba quieto, visto
    /// desde el mundo.
    pub turns: Vec<Vec<Quat>>,
    /// Por cada momento, cuánto se ha apartado la cadera de su sitio (m).
    pub hips: Vec<Vec3>,
}

impl Move {
    pub fn frames(&self) -> usize {
        self.hips.len()
    }

    /// Segundo en el que cae cada momento.
    pub fn times(&self) -> Vec<f32> {
        let last = (self.frames().max(2) - 1) as f32;
        (0..self.frames()).map(|k| self.seconds * k as f32 / last).collect()
    }
}
