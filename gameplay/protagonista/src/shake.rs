//! Interruptor de sacudida de cámara (`K`, ajustes o `OC_SACUDIDA=0`).
//!
//! Desde que entra `crate::feel`, la sacudida en sí la produce `city_feel` (trauma al cuadrado
//! con desplazamiento y giro, más FOV y retroceso) aplicada por `feel::apply_camera`. Este
//! recurso conserva el interruptor y el nivel para los menús, ajustes y `config.rs` de siempre.

use crate::player::Notice;
use bevy::prelude::*;

#[derive(Resource, Debug, Clone)]
pub struct CameraShake {
    pub enabled: bool,
    /// Giro máximo de referencia (grados) con la sacudida a tope.
    pub max_deg: f32,
    /// Referencia de decaimiento por segundo (el modelo real vive en `city_feel`).
    pub decay: f32,
    /// Distancia (m) de referencia a la que la sacudida queda en la mitad.
    pub half_m: f32,
    /// Trauma actual (0..1), reflejo de `city_feel` para la interfaz.
    pub level: f32,
}

impl Default for CameraShake {
    fn default() -> Self {
        Self {
            enabled: std::env::var("OC_SACUDIDA").map_or(true, |v| v != "0"),
            max_deg: 2.4,
            decay: 1.5,
            half_m: 14.0,
            level: 0.0,
        }
    }
}

impl CameraShake {
    /// Compatibilidad: suma energía directamente al trauma de `city_feel` si está activo.
    pub fn add(&mut self, power: f32, dist: f32) {
        self.level = (self.level + power / (1.0 + (dist / self.half_m).powi(2))).min(1.0);
    }

    pub fn toggle(&mut self) -> Notice {
        self.enabled = !self.enabled;
        if !self.enabled {
            self.level = 0.0;
        }
        Notice(format!(
            "Sacudida de cámara: {} (K)",
            if self.enabled {
                "activada"
            } else {
                "desactivada"
            }
        ))
    }
}

pub struct ShakePlugin;

impl Plugin for ShakePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraShake>()
            .add_systems(Update, (toggle, mirror_level));
    }
}

fn toggle(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut shake: ResMut<CameraShake>,
    notice: Option<MessageWriter<Notice>>,
) {
    if keys.is_some_and(|k| k.just_pressed(KeyCode::KeyK)) {
        let n = shake.toggle();
        if let Some(mut w) = notice {
            w.write(n);
        }
    }
}

fn mirror_level(feel: Option<Res<crate::feel::Feel>>, mut shake: ResMut<CameraShake>) {
    if let Some(f) = feel {
        let level = if shake.enabled { f.last.trauma_01 } else { 0.0 };
        if (shake.level - level).abs() > 1e-4 {
            shake.level = level;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_resets_level_and_flips_state() {
        let mut near = CameraShake::default();
        near.add(0.9, 5.0);
        assert!(near.level > 0.7);
        assert!(near.enabled);
        near.toggle();
        assert!(!near.enabled && near.level == 0.0);
    }
}
