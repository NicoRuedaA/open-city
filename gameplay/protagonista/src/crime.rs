//! Delitos del protagonista. Aquí se cometen; quién los ve y qué pasa después lo lleva el juego.

use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrimeKind {
    Theft,
    Collision,
    RunOver,
    RunOverPolice,
    Assault,
    AssaultPolice,
    Shot,
    Destruction,
    /// A puñetazos.
    Brawl,
    /// A alguien por la calle.
    Mugging,
    /// A una tienda.
    Robbery,
}

impl CrimeKind {
    /// Estrellas que suma si hay testigos.
    pub fn severity(self) -> u8 {
        match self {
            CrimeKind::Theft | CrimeKind::Collision | CrimeKind::Shot | CrimeKind::Brawl | CrimeKind::Mugging => 1,
            CrimeKind::RunOver | CrimeKind::Assault | CrimeKind::Destruction | CrimeKind::Robbery => 2,
            CrimeKind::RunOverPolice | CrimeKind::AssaultPolice => 3,
        }
    }
    /// Se oye sin verlo (radio de oído en vez del de vista).
    pub fn loud(self) -> bool {
        matches!(self, CrimeKind::Shot | CrimeKind::Destruction)
    }
    pub fn label(self) -> &'static str {
        match self {
            CrimeKind::Theft => "robo de coche",
            CrimeKind::Collision => "choque",
            CrimeKind::RunOver => "atropello",
            CrimeKind::RunOverPolice => "atropello a un agente",
            CrimeKind::Assault => "agresión",
            CrimeKind::AssaultPolice => "agresión a un agente",
            CrimeKind::Shot => "disparos",
            CrimeKind::Destruction => "destrucción",
            CrimeKind::Brawl => "pelea",
            CrimeKind::Mugging => "atraco",
            CrimeKind::Robbery => "atraco a una tienda",
        }
    }
}

/// Delito cometido por el jugador en `pos`.
#[derive(Message, Debug, Clone, Copy)]
pub struct Crime {
    pub kind: CrimeKind,
    pub pos: Vec3,
}
