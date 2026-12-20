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
    // MVP GTA: salida alegre y tope arcade de 25 m/s (90 km/h).
    assert!(speed > 17.0 && speed < 25.5, "acelera fuerte hacia 25 m/s: {speed}");
    assert!(t.translation.z.abs() < 0.5, "en línea recta: deriva lateral {}", t.translation.z);

    let h0 = heading(&t);
    let (t, _, g) = drive(&mut app, VehicleIntent { throttle: 0.3, steer: 1.0, ..default() }, 2.0);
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

/// Ruta real de entrada (`player_input`): W avanza y S da marcha atrás (fallo informado por el
/// usuario el 2026-12-18: ambas teclas hacían marcha atrás).
#[test]
fn keyboard_w_forward_s_reverse() {
    use city_app::player::{player_input, CameraMode, Driving, MainCamera};
    use city_physics::character::{MoveIntent, PlayerCharacter};
    let mut app = app();
    app.init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<CameraMode>()
        .insert_resource(Driving(None))
        .add_systems(Update, player_input);
    app.world_mut().spawn((MoveIntent::default(), PlayerCharacter));
    app.world_mut().spawn((MainCamera { yaw: 0.0, pitch: 0.0 }, Transform::default()));
    app.update();
    let car = {
        let w = app.world_mut();
        w.query_filtered::<Entity, With<Vehicle>>().single(w).unwrap()
    };
    app.insert_resource(Driving(Some(car)));
    let run = |app: &mut App, key: Option<KeyCode>, seconds: f64| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release_all();
        if let Some(k) = key {
            keys.press(k);
        }
        for _ in 0..(seconds * HZ) as u32 {
            app.update();
        }
        let w = app.world_mut();
        let (t, v) = w.query::<(&Transform, &LinearVelocity)>().get(w, car).unwrap();
        v.0.dot(t.rotation * Vec3::NEG_Z)
    };
    run(&mut app, None, 1.0);
    let fwd = run(&mut app, Some(KeyCode::KeyW), 3.0);
    assert!(fwd > 2.0, "W: velocidad hacia delante {fwd}");
    // Frenar hasta parar y luego S.
    run(&mut app, Some(KeyCode::Space), 4.0);
    let back = run(&mut app, Some(KeyCode::KeyS), 3.0);
    assert!(back < -2.0, "S: marcha atrás {back}");
}

/// MVP GTA: S frena antes de dar marcha atrás y el freno de mano derrapa
/// (velocidad lateral alta sin volcar).
#[test]
fn s_brakes_first_and_handbrake_drifts() {
    let mut app = app();
    drive(&mut app, VehicleIntent::default(), 2.0);
    let (t, v, _) = drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 4.0);
    let fwd = |t: &Transform, v: Vec3| v.dot(t.rotation * Vec3::NEG_Z);
    assert!(fwd(&t, v) > 10.0, "en marcha: {}", fwd(&t, v));
    // S mantenido: primero frena hasta parar y solo entonces retrocede.
    let (t, v, _) = drive(&mut app, VehicleIntent { throttle: -1.0, ..default() }, 1.2);
    assert!(fwd(&t, v) < 6.0 && fwd(&t, v) > -1.0, "S frena, aún no retrocede: {}", fwd(&t, v));
    let (t, v, _) = drive(&mut app, VehicleIntent { throttle: -1.0, ..default() }, 4.0);
    assert!(fwd(&t, v) < -2.0 && fwd(&t, v) > -8.5, "luego marcha atrás con tope: {}", fwd(&t, v));

    // Derrape: a velocidad, giro + freno de mano suelta la trasera.
    let mut app = self::app();
    drive(&mut app, VehicleIntent::default(), 2.0);
    drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 4.0);
    let mut max_slip = 0.0f32;
    for _ in 0..(1.5 * HZ) as u32 {
        let w = app.world_mut();
        for mut i in w.query::<&mut VehicleIntent>().iter_mut(w) {
            *i = VehicleIntent { throttle: 0.4, steer: 1.0, handbrake: true, ..default() };
        }
        app.update();
        let w = app.world_mut();
        let veh = w.query::<&Vehicle>().single(w).unwrap();
        max_slip = max_slip.max(veh.slip_ms.abs());
    }
    let w = app.world_mut();
    let (t, g) = w.query::<(&Transform, &Vehicle)>().single(w).map(|(t, v)| (*t, v.grounded)).unwrap();
    assert!(max_slip > 2.0, "derrapa: velocidad lateral {max_slip} m/s");
    assert!((t.rotation * Vec3::Y).y > 0.7, "sin volcar: {:?}", t.rotation * Vec3::Y);
    assert_eq!(g, [true; 4], "ruedas en el suelo tras el derrape");
}
