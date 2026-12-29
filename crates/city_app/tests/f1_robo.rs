//! Subir, bajar y volcar (vídeo del 2026-12-22): robar un coche parado no lo lanza por los aires,
//! al autobús se sube por el morro, un calcinado no arranca y el que vuelca se endereza.

use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::blast::Wreck;
use city_app::boarding::{enter_exit_vehicle, leave_wreck, right_overturned, thrown_off};
use city_app::driving::VehicleDamage;
use city_app::player::{CameraMode, Driving, Notice};
use city_app::traffic::{AiCar, Traffic, CAR_HEIGHT};
use city_app::wanted::Crime;
use city_physics::character::{spawn_player, CharacterPlugin, CharacterSchemeConfig, PlayerCharacter};
use city_physics::vehicle::*;
use city_sim::traffic::{LaneGraph, TrafficSim, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};
use std::time::Duration;

/// Las calles a mano de la ciudad de ejemplo.
fn streets() -> LaneGraph {
    city_proto::city::open(&["ejemplo".into()], false);
    LaneGraph::of(&city_proto::city::current().zones[1])
}

/// Calle con un vehículo del tráfico parado y el jugador en `feet`, en el sistema del vehículo.
fn street(size: Vec3, y: f32, feet: Vec3) -> (App, Entity, Transform) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin))
        .add_plugins((PhysicsPlugins::default(), VehiclePlugin, CharacterPlugin))
        .init_asset::<CharacterSchemeConfig>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<CameraMode>()
        .init_resource::<Driving>()
        .add_message::<Notice>()
        .add_message::<Crime>()
        .add_message::<city_app::drivers::Carjacked>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(Update, (enter_exit_vehicle, leave_wreck, thrown_off, right_overturned).chain());
    let sim = TrafficSim::new(streets(), 1, 7);
    let (id, (c, d)) = (sim.vehicles[0].id, sim.pose(&sim.vehicles[0]));
    app.insert_resource(Traffic(vec![sim]));
    let at = Transform::from_xyz(c[0], y, c[1]).looking_to(Vec3::new(d[0], 0.0, d[1]), Vec3::Y);
    app.finish();
    app.cleanup();
    let w = app.world_mut();
    w.spawn(city_physics::ground());
    let car = w
        .spawn((AiCar { sim: 0, id: id as usize, y, stealable: true }, RigidBody::Kinematic, Collider::cuboid(size.x, size.y, size.z), at))
        .id();
    w.run_system_once(move |mut commands: Commands, mut configs: ResMut<Assets<CharacterSchemeConfig>>| {
        spawn_player(&mut commands, &mut configs, (at.translation + at.rotation * feet).with_y(0.0));
    })
    .unwrap();
    run(&mut app, 60);
    app.world_mut().resource_mut::<Traffic>().0[0].vehicles[0].v = 0.0;
    (app, car, at)
}

const CAR_M: Vec3 = Vec3::new(VEHICLE_WIDTH_M, CAR_HEIGHT, VEHICLE_LENGTH_M);
const BUS_M: Vec3 = Vec3::new(2.55, 3.32, 12.2);

fn run(app: &mut App, frames: usize) {
    for _ in 0..frames {
        app.update();
    }
}

fn press_f(app: &mut App) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::KeyF);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
}

fn driven(app: &App) -> Option<Entity> {
    app.world().resource::<Driving>().0
}

fn state(app: &App, e: Entity) -> (Transform, Vec3) {
    (*app.world().get::<Transform>(e).unwrap(), app.world().get::<LinearVelocity>(e).unwrap().0)
}

#[test]
fn stealing_a_stopped_vehicle_leaves_it_on_the_ground() {
    // Jugador pegado a la puerta del coche y al morro del autobús.
    for (size, y, feet, spec) in [
        (CAR_M, CAR_HEIGHT / 2.0, Vec3::new(-1.25, 0.0, -0.6), VehicleSpec::CAR),
        (BUS_M, 1.66, Vec3::new(0.4, 0.0, -6.8), VehicleSpec::BUS),
    ] {
        let (mut app, car, _) = street(size, y, feet);
        press_f(&mut app);
        assert_eq!(driven(&app), Some(car), "sube");
        assert_eq!(*app.world().get::<VehicleSpec>(car).unwrap(), spec);
        for _ in 0..90 {
            app.update();
            let (t, v) = state(&app, car);
            assert!((t.translation.y - spec.rest_y_m).abs() < 0.12 && v.length() < 0.6, "altura {} velocidad {}", t.translation.y, v.length());
        }
        app.world_mut().get_mut::<VehicleIntent>(car).unwrap().throttle = 1.0;
        run(&mut app, 240);
        let (t, v) = state(&app, car);
        assert!(v.dot(t.rotation * Vec3::NEG_Z) > 5.0 && (t.rotation * Vec3::Y).y > 0.98, "arranca derecho: {v}");
    }
}

#[test]
fn burnt_vehicles_do_not_start_and_throw_the_driver_out() {
    let (mut app, car, _) = street(CAR_M, CAR_HEIGHT / 2.0, Vec3::new(-1.25, 0.0, 0.0));
    press_f(&mut app);
    run(&mut app, 30);
    app.world_mut().entity_mut(car).insert(Wreck(0.0));
    run(&mut app, 2);
    assert_eq!(driven(&app), None, "sale del calcinado");
    press_f(&mut app);
    assert_eq!(driven(&app), None, "no vuelve a subir");
    app.world_mut().entity_mut(car).remove::<Wreck>();
    let mut dmg = VehicleDamage::default();
    dmg.hurt(1.0);
    app.world_mut().entity_mut(car).insert(dmg);
    press_f(&mut app);
    assert_eq!(driven(&app), None, "ni con el motor destrozado");
}

#[test]
fn getting_out_skips_the_blocked_side() {
    let (mut app, car, at) = street(CAR_M, CAR_HEIGHT / 2.0, Vec3::new(1.25, 0.0, 0.0));
    let wall = Transform::from_translation(at.translation + at.rotation * Vec3::new(-1.4, 1.0, 0.0)).with_rotation(at.rotation);
    app.world_mut().spawn((RigidBody::Static, Collider::cuboid(0.3, 4.0, 8.0), wall));
    press_f(&mut app);
    run(&mut app, 30);
    press_f(&mut app);
    assert_eq!(driven(&app), None);
    let w = app.world_mut();
    let p = w.query_filtered::<&Transform, With<PlayerCharacter>>().single(w).unwrap().translation;
    let (t, _) = state(&app, car);
    let local = t.rotation.inverse() * (p - t.translation);
    assert!(local.x > 1.0, "baja por la derecha: {local}");
}

#[test]
fn an_overturned_car_rights_itself() {
    let (mut app, car, _) = street(CAR_M, CAR_HEIGHT / 2.0, Vec3::new(-1.25, 0.0, 0.0));
    press_f(&mut app);
    run(&mut app, 30);
    for roll in [std::f32::consts::PI, std::f32::consts::FRAC_PI_2] {
        let mut t = app.world_mut().get_mut::<Transform>(car).unwrap();
        t.translation.y = 1.4;
        t.rotation *= Quat::from_rotation_z(roll);
        run(&mut app, 300);
        let (t, v) = state(&app, car);
        assert!((t.rotation * Vec3::Y).y > 0.98 && v.length() < 0.5, "giro {roll}: {:?}", t.rotation * Vec3::Y);
        assert!((t.translation.y - VehicleSpec::CAR.rest_y_m).abs() < 0.1, "altura {}", t.translation.y);
    }
}

/// En patinete, un golpe seco tira al jugador y le quita vida; frenar, no.
#[test]
fn a_hard_hit_throws_the_player_off_a_scooter() {
    let size = VehicleSpec::SCOOTER.size_m.with_y(CAR_HEIGHT);
    let (mut app, scooter, at) = street(size, CAR_HEIGHT / 2.0, Vec3::new(-1.0, 0.0, 0.0));
    app.init_resource::<city_app::hud::PlayerHealth>();
    app.world_mut().entity_mut(scooter).insert(city_app::driving::Character(VehicleSpec::SCOOTER));
    press_f(&mut app);
    run(&mut app, 30);
    assert_eq!(driven(&app), Some(scooter), "se sube");
    let fwd = at.rotation * Vec3::NEG_Z;
    for v in [2.0, 4.0, 6.0, 4.0, 3.0] {
        app.world_mut().get_mut::<LinearVelocity>(scooter).unwrap().0 = fwd * v;
        app.update();
    }
    assert_eq!(driven(&app), Some(scooter), "frenando sigue encima");
    app.world_mut().get_mut::<LinearVelocity>(scooter).unwrap().0 = fwd * 6.0;
    app.update();
    app.world_mut().get_mut::<LinearVelocity>(scooter).unwrap().0 = Vec3::ZERO;
    app.update();
    assert_eq!(driven(&app), None, "se cae");
    let hp = app.world().resource::<city_app::hud::PlayerHealth>().hp;
    assert!((60.0..99.0).contains(&hp), "vida {hp}");
}

/// Un camión que circula se roba en marcha: se queda en el suelo, sigue rodando sin saltos y obedece.
#[test]
fn a_moving_truck_is_stolen_without_a_jolt() {
    let truck = VehicleSpec::TRUCK.fitted(Vec3::new(2.5, 3.6, 9.0));
    let (mut app, e, at) = street(Vec3::new(2.5, 3.6, 9.0), 1.8, Vec3::new(-1.7, 0.0, -2.5));
    app.world_mut().entity_mut(e).insert(city_app::driving::Character(truck));
    app.world_mut().resource_mut::<Traffic>().0[0].vehicles[0].v = 5.0;
    press_f(&mut app);
    assert_eq!(driven(&app), Some(e), "sube");
    assert_eq!(*app.world().get::<VehicleSpec>(e).unwrap(), truck);
    let fwd = at.rotation * Vec3::NEG_Z;
    for i in 0..60 {
        app.update();
        let (t, v) = state(&app, e);
        assert!((t.translation.y - truck.rest_y_m).abs() < 0.12 && (t.rotation * Vec3::Y).y > 0.99, "{i}: altura {} de {}", t.translation.y, truck.rest_y_m);
        assert!((1.5..5.6).contains(&v.dot(fwd)) && v.y.abs() < 0.6, "{i}: velocidad {v}");
    }
    app.world_mut().get_mut::<VehicleIntent>(e).unwrap().throttle = 1.0;
    run(&mut app, 240);
    let (t, v) = state(&app, e);
    assert!(v.dot(t.rotation * Vec3::NEG_Z) > 8.0 && (t.rotation * Vec3::Y).y > 0.98, "acelera derecho: {v}");
}
