//! Lo que car-editor añade a la conducción. Las pruebas de la conducción están en `crates/city_app/tests/f1_vehicle.rs`, en open-city.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use car_editor::vehicle::*;
use std::time::Duration;

const HZ: f64 = 60.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin))
        .add_plugins((PhysicsPlugins::default(), VehiclePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / HZ)))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(car_editor::track::ground());
            // Orientado hacia +X (yaw −90°).
            spawn_vehicle(&mut commands, Transform::from_xyz(0.0, 1.2, 0.0).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)));
        });
    app.finish();
    app.cleanup();
    app
}

/// En el programa el movimiento se ve suavizado y a otro ritmo que la física. No ha de cambiar cómo conduce.
#[test]
fn smoothing_does_not_change_the_driving() {
    let run = |hz: f64, smooth: bool| {
        let mut app = app();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / hz))).add_systems(FixedPreUpdate, car_editor::car::exact_pose);
        app.update();
        let w = app.world_mut();
        let e = w.query_filtered::<Entity, With<Vehicle>>().single(w).unwrap();
        if smooth {
            w.entity_mut(e).insert(TransformInterpolation);
        }
        // Un acelerón y una curva, contando en pasos de física.
        let mut left = [128, 256, 96].into_iter().zip([(0.0, 0.0), (1.0, 0.0), (0.4, 0.8)]);
        let (mut until, mut intent) = (0, VehicleIntent::default());
        let steps = |app: &App| (app.world().resource::<Time<Fixed>>().elapsed_secs_f64() * 64.0).round() as u32;
        loop {
            if steps(&app) >= until {
                let Some((n, (throttle, steer))) = left.next() else { break };
                (until, intent) = (until + n, VehicleIntent { throttle, steer, ..default() });
            }
            *app.world_mut().get_mut::<VehicleIntent>(e).unwrap() = intent;
            app.update();
        }
        let w = app.world();
        (w.get::<Position>(e).unwrap().0, w.get::<LinearVelocity>(e).unwrap().0.length())
    };
    let (exact, smooth) = (run(64.0, false), run(256.0, true));
    println!("{exact:?} {smooth:?}");
    assert!(exact.0.distance(smooth.0) < 0.5 && (exact.1 - smooth.1).abs() < 0.2, "{exact:?} {smooth:?}");
}
