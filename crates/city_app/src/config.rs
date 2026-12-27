//! Todos los ajustes de la destrucción, en un solo sitio.
//!
//! Se cambian aquí, en `Default`. Cada sistema lee su parte: al arrancar, o
//! al modificar el recurso en marcha, [`DestructionPlugin`] la reparte. La
//! excepción es el derrumbe, que se fija al cargar cada edificio.

use crate::shake::CameraShake;
use crate::sound::RubbleAudio;
use bevy::prelude::*;
use city_physics::debris::DebrisConfig;
use city_render::destruction::FxLimits;
use city_sim::StabilityConfig;

#[derive(Resource, Debug, Clone)]
pub struct DestructionConfig {
    // --- Explosión del lanzamisiles ---
    /// Radio del daño (m).
    pub blast_radius_m: f32,
    /// Daño en el centro. Un paño de fachada tiene 400 de vida; baja con el
    /// cuadrado de la distancia al punto más cercano del objeto.
    pub blast_damage: f32,
    /// Empuje en el centro (N·s): un coche de 1.200 kg sale a 5 m/s.
    pub blast_force: f32,
    /// Parte del daño y del empuje que atraviesa una pared (0..1).
    pub cover_factor: f32,
    /// Espera entre un paño roto y el siguiente más lejano (s). El impactado
    /// rompe siempre en el acto.
    pub blast_step_s: f32,

    // --- Derrumbe por falta de apoyo ---
    /// Voladizo máximo (m) y veces la carga original que aguanta una pieza.
    pub stability: StabilityConfig,
    /// Pasos de simulación (64 por segundo) entre una oleada y la siguiente:
    /// 6 son unos 0,1 s.
    pub wave_ticks: u32,

    // --- Trozos: topes, reposo, velocidad de salida y densidad ---
    pub debris: DebrisConfig,

    // --- Humo, polvo y cascotes que solo se ven ---
    pub fx: FxLimits,

    // --- Sonido del derrumbe ---
    pub sound: RubbleAudio,

    // --- Sacudida de cámara ---
    pub shake: CameraShake,
}

impl Default for DestructionConfig {
    fn default() -> Self {
        Self {
            blast_radius_m: 5.5,
            blast_damage: 1100.0,
            blast_force: 6000.0,
            cover_factor: 0.35,
            blast_step_s: 0.03,
            stability: StabilityConfig { max_overhang_m: 3.5, max_load_ratio: 2.5 },
            wave_ticks: 6,
            debris: DebrisConfig {
                // Topes. Bajarlos aligera los derrumbes grandes, pero se nota.
                max_total: 1500,
                full_detail_max: 740,
                // Despiertos a partir de los que se fijan antes los ya parados.
                max_awake: 400,
                busy_freeze_s: 0.8,
                ..default()
            },
            fx: FxLimits::default(),
            sound: RubbleAudio::default(),
            shake: CameraShake::default(),
        }
    }
}

/// Límites de la simulación de los edificios (`budgets.toml`).
#[derive(Resource, Debug, Clone, Copy)]
pub struct SimConfig {
    pub damaged_hp_ratio: f32,
    pub max_collapses_per_tick: Option<u32>,
}

pub struct DestructionPlugin;

impl Plugin for DestructionPlugin {
    fn build(&self, app: &mut App) {
        let cfg = app.world_mut().get_resource_or_init::<DestructionConfig>().clone();
        app.insert_resource(cfg.debris).insert_resource(cfg.fx).insert_resource(cfg.sound).insert_resource(cfg.shake);
        app.add_systems(PreUpdate, share.run_if(resource_changed::<DestructionConfig>));
    }
}

/// Reparte los ajustes cuando cambian.
fn share(
    cfg: Res<DestructionConfig>,
    mut debris: ResMut<DebrisConfig>,
    mut fx: ResMut<FxLimits>,
    mut sound: ResMut<RubbleAudio>,
    mut shake: ResMut<CameraShake>,
) {
    *debris = cfg.debris.clone();
    *fx = cfg.fx.clone();
    *sound = cfg.sound.clone();
    // Lo que se haya elegido en el juego (tecla K) se respeta.
    *shake = CameraShake { enabled: shake.enabled, level: shake.level, ..cfg.shake.clone() };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_reach_every_system() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, DestructionPlugin));
        app.update();
        app.world_mut().resource_mut::<DestructionConfig>().debris.max_total = 1234;
        app.world_mut().resource_mut::<DestructionConfig>().fx.max_puffs = 99;
        app.update();
        assert_eq!(app.world().resource::<DebrisConfig>().max_total, 1234);
        assert_eq!(app.world().resource::<FxLimits>().max_puffs, 99);
    }
}
