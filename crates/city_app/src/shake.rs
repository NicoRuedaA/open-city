//! Sacudida de cámara: explosiones y piezas grandes que caen cerca.
//!
//! Solo gira la imagen unos grados y se apaga sola. Se desactiva con la
//! tecla K, desde los ajustes o arrancando con `OC_SACUDIDA=0`.

use crate::player::{MainCamera, Notice};
use crate::weapon::Explosion;
use bevy::prelude::*;
use city_stream::RubbleHit;

#[derive(Resource, Debug, Clone)]
pub struct CameraShake {
    pub enabled: bool,
    /// Giro máximo (grados) con la sacudida a tope.
    pub max_deg: f32,
    /// Lo que se apaga por segundo (la sacudida va de 0 a 1).
    pub decay: f32,
    /// Distancia (m) a la que se queda en la mitad.
    pub half_m: f32,
    /// Intensidad actual, 0..1.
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
    /// Suma un golpe de potencia `power` (1 = un misil) a `dist` metros.
    pub fn add(&mut self, power: f32, dist: f32) {
        self.level = (self.level + power / (1.0 + (dist / self.half_m).powi(2))).min(1.0);
    }

    pub fn toggle(&mut self) -> Notice {
        self.enabled = !self.enabled;
        self.level = 0.0;
        Notice(format!("Sacudida de cámara: {} (K)", if self.enabled { "activada" } else { "desactivada" }))
    }
}

pub struct ShakePlugin;

impl Plugin for ShakePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraShake>()
            .add_systems(Update, (toggle, collect))
            .add_systems(PostUpdate, apply.before(TransformSystems::Propagate));
    }
}

fn toggle(keys: Option<Res<ButtonInput<KeyCode>>>, mut shake: ResMut<CameraShake>, mut notice: MessageWriter<Notice>) {
    if keys.is_some_and(|k| k.just_pressed(KeyCode::KeyK)) {
        notice.write(shake.toggle());
    }
}

fn collect(
    mut shake: ResMut<CameraShake>,
    mut booms: MessageReader<Explosion>,
    mut hits: MessageReader<RubbleHit>,
    cam: Query<&Transform, With<MainCamera>>,
) {
    let Ok(cam) = cam.single() else { return };
    for b in booms.read() {
        shake.add((b.radius_m / 4.0).min(1.5) * 0.9, b.pos.distance(cam.translation));
    }
    for h in hits.read().filter(|h| h.whole) {
        // Energía del golpe: un forjado de 3 t a 10 m/s son 150 kJ.
        let energy = 0.5 * h.mass_kg * h.speed * h.speed;
        shake.add((energy / 150_000.0).min(1.0) * 0.10, Vec3::from_array(h.pos).distance(cam.translation));
    }
}

pub(crate) fn apply(
    time: Res<Time>,
    mut shake: ResMut<CameraShake>,
    mut cam: Query<&mut Transform, With<MainCamera>>,
    mut last: Local<Option<(Quat, Quat)>>,
) {
    let Ok(mut t) = cam.single_mut() else { return };
    // Si nadie ha recolocado la cámara, se quita primero el giro anterior.
    if let Some((shaken, clean)) = last.take()
        && t.rotation == shaken
    {
        t.rotation = clean;
    }
    shake.level = (shake.level - shake.decay * time.delta_secs()).max(0.0);
    if !shake.enabled || shake.level <= 0.0 {
        return;
    }
    let clean = t.rotation;
    let k = (shake.level * shake.level * shake.max_deg).to_radians();
    // Suma de senos de frecuencias que no encajan: vibra sin repetirse.
    let s = time.elapsed_secs();
    let wave = |a: f32, b: f32| ((s * a).sin() + (s * b).sin()) * 0.5;
    t.rotation = clean * Quat::from_euler(EulerRot::YXZ, k * wave(43.0, 71.0), k * wave(53.0, 89.0), k * 0.7 * wave(37.0, 61.0));
    *last = Some((t.rotation, clean));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_shakes_more_than_far_and_it_can_be_disabled() {
        let mut near = CameraShake::default();
        let mut far = CameraShake::default();
        near.add(0.9, 5.0);
        far.add(0.9, 80.0);
        assert!(near.level > 0.7 && far.level < 0.05, "{} {}", near.level, far.level);
        near.enabled = true;
        near.toggle();
        assert!(!near.enabled && near.level == 0.0);
    }

    #[test]
    fn camera_returns_to_its_place() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).init_resource::<CameraShake>().add_systems(Update, apply);
        let start = Quat::from_rotation_y(0.7);
        let e = app.world_mut().spawn((MainCamera { yaw: 0.7, pitch: 0.0 }, Transform::from_rotation(start))).id();
        app.world_mut().resource_mut::<CameraShake>().enabled = true;
        app.world_mut().resource_mut::<CameraShake>().level = 0.05;
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.update();
        }
        assert_eq!(app.world().get::<Transform>(e).unwrap().rotation, start);
    }
}
