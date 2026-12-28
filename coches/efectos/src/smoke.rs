//! Humo de las ruedas.

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use car_driving::vehicle::{Vehicle, VehicleSpec};
pub use city_render::destruction::Puff;
/// Dibuja las bocanadas. El juego ya lo lleva dentro de `CityRenderPlugin`.
pub use city_render::PuffPlugin;

/// Humo de las ruedas traseras al derrapar o quemar goma.
pub fn tyre_smoke(time: Res<Time>, mut commands: Commands, mut wait: Local<f32>, cars: Query<(&Transform, &LinearVelocity, &Vehicle, &VehicleSpec)>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.05;
    for (t, vel, v, spec) in &cars {
        if !v.skidding {
            continue;
        }
        for (i, anchor) in spec.anchors.iter().enumerate().skip(2).filter(|(i, _)| v.grounded[*i]) {
            let at = t.translation + t.rotation * (*anchor - Vec3::Y * (spec.rest_y_m + anchor.y - 0.12));
            let mut puff = Puff::new(vel.0 * 0.18 + Vec3::Y * 0.5, 0.28, 1.7, 0.9, [0.95, 0.95, 0.96], 0.16 + 0.16 * v.drift);
            puff.rise = 0.5;
            puff.seed = (time.elapsed_secs() * 811.0) as u32 ^ (i as u32 * 7919);
            commands.spawn((puff, Transform::from_translation(at), Visibility::default()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El humo se queda sobre el suelo que le dicen, sin preguntar a ninguna ciudad.
    #[test]
    fn smoke_stays_above_the_given_ground() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PuffPlugin { ground: |_| 5.0 }))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(16)))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<city_render::destruction::PuffMaterial>>();
        let puff = app.world_mut().spawn((Puff::new(Vec3::ZERO, 0.3, 1.0, 2.0, [1.0; 3], 0.3), Transform::default(), Visibility::default())).id();
        (0..3).for_each(|_| app.update());
        assert!(app.world().get::<Transform>(puff).unwrap().translation.y > 5.2);
    }
}
