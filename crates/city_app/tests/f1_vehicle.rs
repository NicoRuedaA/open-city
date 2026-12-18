//! Vehículo básico (documento 06 §1) con física real (Avian3D), sin ventana.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_physics::vehicle::*;
use std::time::Duration;

const HZ: f64 = 60.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin))
        .add_plugins((PhysicsPlugins::default(), VehiclePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / HZ)))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((RigidBody::Static, Collider::half_space(Vec3::Y)));
            // Orientado hacia +X (yaw −90°).
            spawn_vehicle(&mut commands, Transform::from_xyz(0.0, 1.2, 0.0).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)));
        });
    app.finish();
    app.cleanup();
    app
}

fn drive(app: &mut App, intent: VehicleIntent, seconds: f64) -> (Transform, Vec3, [bool; 4]) {
    for _ in 0..(seconds * HZ) as u32 {
        let w = app.world_mut();
        for mut i in w.query::<&mut VehicleIntent>().iter_mut(w) {
            *i = intent;
        }
        app.update();
    }
    let w = app.world_mut();
    let (t, v, veh) = w.query::<(&Transform, &LinearVelocity, &Vehicle)>().single(w).unwrap();
    (*t, v.0, veh.grounded)
}

fn heading(t: &Transform) -> f32 {
    let f = t.rotation * Vec3::NEG_Z;
    f.z.atan2(f.x)
}

#[test]
fn rests_on_suspension_accelerates_turns_and_brakes() {
    let mut app = app();
    let (t, v, g) = drive(&mut app, VehicleIntent::default(), 3.0);
    assert_eq!(g, [true; 4], "4 ruedas en el suelo");
    // Altura de reposo prevista: anclaje a 0,55 m (0,65 − 0,10 de compresión) + 0,30 = 0,85 m.
    assert!((t.translation.y - 0.85).abs() < 0.08, "altura de reposo {}", t.translation.y);
    assert!(v.length() < 0.05, "en reposo: {v}");
    assert!((t.rotation * Vec3::Y).y > 0.999, "sin inclinación");

    let (t, v, _) = drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 7.0);
    let speed = v.dot(t.rotation * Vec3::NEG_Z);
    assert!(speed > 12.5 && speed < 14.5, "velocidad máxima ≈ 13,9 m/s: {speed}");
    assert!(t.translation.z.abs() < 0.5, "en línea recta: deriva lateral {}", t.translation.z);

    let h0 = heading(&t);
    let (t, _, g) = drive(&mut app, VehicleIntent { throttle: 0.3, steer: 1.0, brake: false }, 2.0);
    let turned = (heading(&t) - h0).abs().to_degrees();
    assert!(turned > 30.0, "gira: {turned}°");
    assert_eq!(g, [true; 4], "no vuelca al girar");

    let (_, v, _) = drive(&mut app, VehicleIntent { brake: true, ..default() }, 4.0);
    assert!(v.length() < 0.3, "frena hasta parar: {v}");
}

#[test]
fn reverses() {
    let mut app = app();
    drive(&mut app, VehicleIntent::default(), 2.0);
    let (t, v, _) = drive(&mut app, VehicleIntent { throttle: -0.5, ..default() }, 3.0);
    assert!(v.dot(t.rotation * Vec3::NEG_Z) < -2.0, "marcha atrás: {v}");
}
