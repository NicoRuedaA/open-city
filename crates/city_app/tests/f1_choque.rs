//! Choques contra el tráfico (vídeo del 2026-12-23 17-50): el coche golpeado sale despedido, quien
//! embiste sigue adelante y el golpeado acaba volviendo a circular.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::crash::{knock_traffic, rejoin_traffic, spin_out, Knocked};
use city_app::driving::Character;
use city_app::player::{Driving, MainCamera};
use city_app::traffic::{AiCar, Traffic, CAR_HEIGHT};
use city_app::wanted::Crime;
use city_physics::vehicle::{handling::HandlingStyle, *};
use city_sim::traffic::{LaneGraph, TrafficSim, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};
use std::time::Duration;

/// Las calles a mano de la ciudad de ejemplo.
fn streets() -> LaneGraph {
    city_proto::city::open(&["ejemplo".into()], false);
    LaneGraph::of(&city_proto::city::current().zones[1])
}

/// Coche del tráfico (`own` m/s) y el del jugador detrás o de frente, a `kmh`,
/// desplazado `side` m de su eje. Devuelve (jugador, golpeado, velocidad de ida).
fn crash(spec: VehicleSpec, size: Vec3, kmh: f32, own: f32, head_on: bool, side: f32) -> (App, Entity, Entity, Vec3) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin))
        .add_plugins((PhysicsPlugins::default(), VehiclePlugin))
        .add_message::<Crime>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(FixedUpdate, (spin_out, knock_traffic).chain())
        .add_systems(Update, rejoin_traffic);
    let mut sim = TrafficSim::new(streets(), 1, 7);
    sim.vehicles[0].v = own;
    let (id, (c, d)) = (sim.vehicles[0].id, sim.pose(&sim.vehicles[0]));
    app.insert_resource(Traffic(vec![sim]));
    app.finish();
    app.cleanup();
    let w = app.world_mut();
    w.spawn(city_physics::ground());
    let at = Transform::from_xyz(c[0], size.y / 2.0, c[1]).looking_to(Vec3::new(d[0], 0.0, d[1]), Vec3::Y);
    let other = w
        .spawn((
            AiCar { sim: 0, id: id as usize, y: size.y / 2.0, stealable: true },
            Character(VehicleSpec::SEDAN),
            RigidBody::Kinematic,
            Collider::cuboid(size.x, size.y, size.z),
            at,
        ))
        .id();
    let fwd = at.rotation * Vec3::NEG_Z * if head_on { -1.0 } else { 1.0 };
    let from = (at.translation - fwd * (size.z / 2.0 + 8.0) + at.rotation * Vec3::X * side).with_y(spec.rest_y_m);
    let me = w.spawn((spec.body(), LinearVelocity(fwd * kmh / 3.6), Transform::from_translation(from).looking_to(fwd, Vec3::Y))).id();
    app.insert_resource(Driving(Some(me)));
    (app, me, other, fwd)
}

const CAR_M: Vec3 = Vec3::new(VEHICLE_WIDTH_M, CAR_HEIGHT, VEHICLE_LENGTH_M);

#[test]
fn hitting_traffic_throws_it_and_keeps_the_player_moving() {
    for spec in [VehicleSpec::COMPACT, VehicleSpec::SUV, VehicleSpec::SPORT] {
        for (name, own, head_on, side, keep) in [("alcance parado", 0.0, false, 0.0, 0.5), ("esquina parado", 0.0, false, 1.2, 0.55), ("de frente", 8.0, true, 0.0, 0.35), ("de frente de refilón", 8.0, true, 1.2, 0.45)] {
            let (mut app, me, other, fwd) = crash(spec, CAR_M, 75.0, own, head_on, side);
            let (mut low, mut tilt, mut spin) = (f32::MAX, 1.0f32, 0.0f32);
            let start = app.world().get::<Transform>(other).unwrap().translation;
            let (mut rise, mut lean, mut fastest) = (0.0f32, 1.0f32, 0.0f32);
            for _ in 0..75 {
                app.world_mut().get_mut::<VehicleIntent>(me).unwrap().throttle = 1.0;
                app.update();
                let w = app.world();
                low = low.min(w.get::<LinearVelocity>(me).unwrap().0.dot(fwd));
                tilt = tilt.min((w.get::<Transform>(me).unwrap().rotation * Vec3::Y).y);
                let o = w.get::<Transform>(other).unwrap();
                rise = rise.max(o.translation.y - VehicleSpec::SEDAN.rest_y_m);
                lean = lean.min((o.rotation * Vec3::Y).y);
                fastest = fastest.max(w.get::<LinearVelocity>(other).unwrap().0.length());
                spin = spin.max(w.get::<AngularVelocity>(other).map_or(0.0, |a| a.0.y.abs()));
            }
            // Sin nadie que lo empuje, hasta que se pare.
            app.world_mut().despawn(me);
            let mut stop_s = 0.0;
            while app.world().get::<LinearVelocity>(other).unwrap().0.length() > 0.5 && stop_s < 10.0 {
                app.update();
                stop_s += 1.0 / 60.0;
            }
            let w = app.world();
            let far = w.get::<Transform>(other).unwrap().translation.distance(start);
            println!("== {:<12} {name:<20} de 75 a {:3.0} km/h; el otro: {:3.0} km/h, sube {rise:.2} m, vuelco {lean:.2}, giro {spin:.1} rad/s, para a {far:.0} m ({stop_s:.1} s después)", spec.name, low * 3.6, fastest * 3.6);
            assert!(w.get::<Knocked>(other).is_some() && w.get::<AiCar>(other).is_none(), "sale del tráfico");
            assert!(low * 3.6 > 75.0 * keep, "{} {name}: baja a {:.0} km/h", spec.name, low * 3.6);
            // Con peso: no vuela ni resbala media calle.
            assert!(rise < 0.1 && lean > 0.93 && far < 30.0, "{} {name}: sube {rise:.2} m, para a {far:.0} m", spec.name);
            assert!(tilt > 0.8, "{} {name}: vuelca", spec.name);
        }
    }
}

/// Vídeo del 2026-12-23 22-20: en la clásica el coche se subía encima del otro y se
/// quedaba inclinado. Ha de seguir pegado al suelo y apartarlo.
#[test]
fn classic_crashes_stay_flat_and_keep_going() {
    for spec in [VehicleSpec::COMPACT, VehicleSpec::SUV, VehicleSpec::SPORT] {
        for (kmh, own, head_on, side) in [(75.0, 0.0, false, 0.0), (75.0, 0.0, false, 1.2), (117.0, 8.0, false, 0.0), (117.0, 0.0, false, 0.6), (90.0, 8.0, true, 1.2)] {
            let (mut app, me, other, fwd) = crash(spec, CAR_M, kmh, own, head_on, side);
            app.insert_resource(HandlingStyle::Classic);
            let (mut low, mut tilt, mut rise, mut aside) = (f32::MAX, 1.0f32, 0.0f32, 1.0f32);
            for _ in 0..150 {
                app.world_mut().get_mut::<VehicleIntent>(me).unwrap().throttle = 1.0;
                app.update();
                let w = app.world();
                low = low.min(w.get::<LinearVelocity>(me).unwrap().0.dot(fwd) * 3.6);
                aside = aside.min((w.get::<Transform>(me).unwrap().rotation * Vec3::NEG_Z).dot(fwd));
                for (e, rest) in [(me, spec.rest_y_m), (other, VehicleSpec::SEDAN.rest_y_m)] {
                    let t = w.get::<Transform>(e).unwrap();
                    tilt = tilt.min((t.rotation * Vec3::Y).y);
                    rise = rise.max(t.translation.y - rest);
                }
            }
            let end = app.world().get::<LinearVelocity>(me).unwrap().0.length() * 3.6;
            println!("== {:<12} a {kmh:.0} (otro {own:.0} m/s, frente {head_on}, lado {side}): baja a {low:.0}, a los 2,5 s {end:.0} km/h; alto {tilt:.3}, sube {rise:.2} m, se desvía {:.0}°", spec.name, aside.min(1.0).acos().to_degrees());
            assert!(tilt > 0.97 && rise < 0.2, "{}: alto {tilt:.3}, sube {rise:.2}", spec.name);
            assert!(low > kmh * if head_on { 0.4 } else { 0.5 } && end > kmh * 0.6, "{}: {low:.0} {end:.0}", spec.name);
        }
    }
}

#[test]
fn a_nudge_and_the_bus_stay_in_traffic() {
    let (mut app, _, other, _) = crash(VehicleSpec::SEDAN, CAR_M, 6.0, 0.0, false, 0.0);
    (0..60).for_each(|_| app.update());
    assert!(app.world().get::<AiCar>(other).is_some(), "un roce no lo saca de su ruta");
    let (mut app, _, other, _) = crash(VehicleSpec::SEDAN, Vec3::new(2.55, 3.32, 12.2), 60.0, 0.0, false, 0.0);
    (0..60).for_each(|_| app.update());
    assert!(app.world().get::<AiCar>(other).is_some(), "el autobús no se mueve");
}

#[test]
fn a_thrown_car_goes_back_to_traffic_when_nobody_looks() {
    let (mut app, me, other, _) = crash(VehicleSpec::SEDAN, CAR_M, 75.0, 0.0, false, 0.0);
    (0..60).for_each(|_| app.update());
    app.world_mut().despawn(me);
    let far = app.world().get::<Transform>(other).unwrap().translation + Vec3::new(200.0, 2.0, 0.0);
    let cam = app.world_mut().spawn((MainCamera { yaw: 0.0, pitch: 0.0 }, Transform::from_translation(far - Vec3::X * 195.0).looking_to(Vec3::NEG_X, Vec3::Y))).id();
    for _ in 0..60 * 20 {
        for mut i in app.world_mut().query::<&mut VehicleIntent>().iter_mut(app.world_mut()) {
            i.brake = true;
        }
        app.update();
    }
    assert!(app.world().get::<Knocked>(other).is_some(), "a la vista se queda donde está");
    *app.world_mut().get_mut::<Transform>(cam).unwrap() = Transform::from_translation(far);
    (0..200).for_each(|_| app.update());
    let w = app.world();
    let ai = w.get::<AiCar>(other).expect("vuelve al tráfico");
    assert!(w.resource::<Traffic>().0[0].index_of(ai.id as u32).is_some());
    assert!(w.get::<Vehicle>(other).is_none() && *w.get::<RigidBody>(other).unwrap() == RigidBody::Kinematic);
}
