//! Apertura de la mira estilo CS:GO: cada disparo suma separación (con tope), la ráfaga
//! sostiene la apertura y al soltar el gatillo vuelve rápida y limpiamente. Moverse (y
//! estar en el aire) también abre en modo dinámico.

use crate::resolve::MAX_SPREAD_GAP;

/// Velocidad a la que la apertura por movimiento llega al máximo (m/s; correr en open-city).
pub const MOVE_SPEED_FOR_MAX_MS: f32 = 5.0;
/// Apertura extra al correr en línea recta (px de referencia).
pub const MOVE_SPREAD_PX: f32 = 4.5;
/// Apertura extra en el aire (px de referencia).
pub const AIR_SPREAD_PX: f32 = 7.5;
/// Constante de recuperación mientras se dispara en ráfaga (s): sostiene la apertura
/// entre disparos para que se vea abrirse poco a poco.
pub const BLOOM_BURST_TAU_S: f32 = 0.42;
/// Constante de recuperación al soltar el gatillo (s): vuelve a la base en ~0,3 s.
pub const BLOOM_RELEASE_TAU_S: f32 = 0.07;
/// Margen tras el intervalo de disparo del arma para considerar que sigue la ráfaga.
pub const BURST_GRACE: f32 = 1.25;
/// Tope de ese margen (s): un arma lenta (pistola, lanzamisiles) no espera su cadencia
/// entera para empezar a cerrar.
pub const BURST_GRACE_MAX_S: f32 = 0.20;

/// Estado de apertura por disparo (px de referencia sumados al `gap`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrosshairSpread {
    pub bloom_px: f32,
    pub interval_s: f32,
    pub since_shot_s: f32,
}

impl Default for CrosshairSpread {
    fn default() -> Self {
        Self { bloom_px: 0.0, interval_s: 0.2, since_shot_s: 99.0 }
    }
}

impl CrosshairSpread {
    /// Cuánto suma un disparo según la cadencia del arma (s entre disparos): los rifles
    /// rápidos abren más por disparo; el lanzamisiles da un golpe grande pero aislado.
    pub fn kick_for_interval(interval_s: f32) -> f32 {
        (2.6 + interval_s.clamp(0.05, 1.0) * 3.2).clamp(2.6, 5.2)
    }

    /// Registra un disparo del jugador. El pico se suma al actual con tope.
    pub fn on_shot(&mut self, interval_s: f32) {
        let interval = interval_s.clamp(0.05, 2.0);
        self.interval_s = interval;
        let kick = Self::kick_for_interval(interval);
        self.bloom_px = (self.bloom_px + kick).min(MAX_SPREAD_GAP);
        self.since_shot_s = 0.0;
    }

    /// Avanza el tiempo `dt` (s): recuperación lenta dentro de la ráfaga y rápida al soltar.
    pub fn step(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        self.since_shot_s += dt;
        if self.bloom_px <= 0.0 {
            self.bloom_px = 0.0;
            return;
        }
        let grace = (self.interval_s * BURST_GRACE).min(BURST_GRACE_MAX_S);
        let in_burst = self.since_shot_s <= grace;
        let tau = if in_burst { BLOOM_BURST_TAU_S } else { BLOOM_RELEASE_TAU_S };
        self.bloom_px *= (-dt / tau).exp();
        if self.bloom_px < 0.005 {
            self.bloom_px = 0.0;
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Apertura por moverse (`speed_ms` horizontal) y por estar en el aire, en px de referencia.
pub fn movement_gap_px(speed_ms: f32, airborne: bool) -> f32 {
    let t = (speed_ms.max(0.0) / MOVE_SPEED_FOR_MAX_MS).clamp(0.0, 1.0);
    t * MOVE_SPREAD_PX + if airborne { AIR_SPREAD_PX } else { 0.0 }
}
