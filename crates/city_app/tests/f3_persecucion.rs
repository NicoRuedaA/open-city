//! Persecución con física (petición del 2026-12-23): las patrullas corren, alcanzan, embisten y
//! encierran. Las calles son las de la ciudad de ejemplo, sin edificios: aquí se miden los conductores, no los
//! choques contra muros. `-- --nocapture` escribe las medidas.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_app::driving::VehicleDamage;
use city_app::player::{Driving, MainCamera, Notice};
use city_app::police::{CarState, Chase, PoliceCar};
use city_app::pursuit::{patrol_spec, route_speed, steer_to, Escape, Pursuer, PursuitPlugin};
use city_app::roadblock::{flat_tyres, Punctured, RoadblockPlugin, SpikeStrip};
use city_app::traffic::{AiCar, Traffic, CAR_HEIGHT};
use city_app::wanted::Crime;
use city_app::witness::Alert;
use city_physics::vehicle::*;
use city_sim::traffic::{LaneGraph, TrafficSim, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M};
use city_types::DistrictCoord;
use std::time::Duration;

const DT: f32 = 1.0 / 60.0;
/// Vuelta a la manzana: Mayor hacia el este, Centro al norte y vuelta por Norte y Poniente.
const LAP: [[f32; 2]; 5] = [[385.0, 138.5], [402.5, 70.0], [330.0, 5.5], [261.5, 70.0], [300.0, 138.5]];

struct Run {
    app: App,
    me: Entity,
    leg: usize,
}

/// Jugador en la avenida con `patrols` coches de policía en camino, a unos 60 m por detrás.
fn chase(level: u8, patrols: usize) -> Run {
    city_proto::city::open(&["ejemplo".into()], false);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin))
        .add_plugins((PhysicsPlugins::default(), VehiclePlugin))
        .add_message::<Crime>()
        .add_message::<Notice>()
        .init_resource::<Alert>()
        .insert_resource(Chase { seen: true, ..default() })
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(DT)))
        .add_plugins((PursuitPlugin, RoadblockPlugin));
    let mut plaza = TrafficSim::new(LaneGraph::of(&city_proto::city::current().zones[1]), 0, 7);
    let near = [340.0, 138.5];
    let ids: Vec<u32> = (0..patrols).filter_map(|_| plaza.spawn_emergency(near, 45.0)).collect();
    let poses: Vec<_> = ids.iter().map(|id| plaza.pose(&plaza.vehicles[plaza.index_of(*id).unwrap()])).collect();
    let (lane, s, _) = plaza.nearest_road_point(near).unwrap();
    let (c, d) = plaza.graph.lane(lane).pose_at(s);
    app.insert_resource(Traffic(vec![TrafficSim::new(LaneGraph::district(DistrictCoord::new(0, 0)), 0, 1), plaza]));
    app.finish();
    app.cleanup();
    for i in 0..level as u64 {
        app.world_mut().resource_mut::<Alert>().0.report(i, [near[0], 0.0, near[1]]);
    }
    let w = app.world_mut();
    w.spawn(city_physics::ground());
    let spec = VehicleSpec::SPORT;
    let fwd = Vec3::new(d[0], 0.0, d[1]);
    let me = w.spawn((spec.body(), VehicleDamage::default(), Transform::from_xyz(c[0], spec.rest_y_m, c[1]).looking_to(fwd, Vec3::Y))).id();
    w.spawn((MainCamera { yaw: 0.0, pitch: 0.0 }, Transform::from_xyz(c[0], 3.0, c[1]).looking_to(fwd, Vec3::Y)));
    for (id, (p, d)) in ids.iter().zip(poses) {
        w.spawn((
            AiCar { sim: 1, id: *id as usize, y: CAR_HEIGHT / 2.0, stealable: false },
            PoliceCar::sent(*id, 1, near),
            RigidBody::Kinematic,
            Collider::cuboid(VEHICLE_WIDTH_M, CAR_HEIGHT, VEHICLE_LENGTH_M),
            Transform::from_xyz(p[0], CAR_HEIGHT / 2.0, p[1]).looking_to(Vec3::new(d[0], 0.0, d[1]), Vec3::Y),
        ));
    }
    app.insert_resource(Driving(Some(me)));
    Run { app, me, leg: 0 }
}

impl Run {
    /// Un paso con el jugador dando la vuelta a la plaza sin pasar de `kmh`.
    fn step(&mut self, kmh: f32) {
        let w = self.app.world();
        let (t, v) = (*w.get::<Transform>(self.me).unwrap(), w.get::<Vehicle>(self.me).unwrap().speed_ms);
        let here = [t.translation.x, t.translation.z];
        if (LAP[self.leg][0] - here[0]).hypot(LAP[self.leg][1] - here[1]) < 16.0 {
            self.leg = (self.leg + 1) % LAP.len();
        }
        let fwd = t.rotation * Vec3::NEG_Z;
        let route = w.resource::<Traffic>().0[1].road_route(here, [fwd.x, fwd.z], LAP[self.leg], 70.0).unwrap_or_default();
        let look = (v * 0.5).clamp(6.0, 18.0);
        let at = |p: &[f32; 2]| Vec3::new(p[0], t.translation.y, p[1]);
        let aim = route.iter().map(at).find(|p| p.distance(t.translation) > look && (*p - t.translation).dot(fwd) > 0.0).unwrap_or(at(&LAP[self.leg]));
        let to = aim - t.translation;
        let angle = fwd.cross(to).y.atan2(fwd.dot(to));
        let intent = if kmh <= 0.0 { VehicleIntent { brake: true, ..default() } } else { steer_to(angle, v, (kmh / 3.6).min(route_speed(here, &route))) };
        *self.app.world_mut().get_mut::<VehicleIntent>(self.me).unwrap() = intent;
        self.app.update();
    }
    fn my(&self) -> (Vec3, Vec3) {
        let w = self.app.world();
        (w.get::<Transform>(self.me).unwrap().translation, w.get::<LinearVelocity>(self.me).unwrap().0)
    }
    /// Distancia, velocidad y altura del techo de cada patrulla física.
    fn patrols(&mut self) -> Vec<(f32, f32, f32)> {
        let me = self.my().0;
        let w = self.app.world_mut();
        w.query_filtered::<(&Transform, &LinearVelocity), With<Pursuer>>().iter(w).map(|(t, v)| (t.translation.distance(me), v.0.length(), (t.rotation * Vec3::Y).y)).collect()
    }
}

/// Encerrada en un atasco, una patrulla maniobra sin salir de él: eso también es estar parada, y su dotación
/// tiene que poder bajarse. Con la calle libre, no lo es.
#[test]
fn a_patrol_shuffling_in_a_jam_counts_as_held() {
    for jam in [true, false] {
        let mut run = chase(1, 1);
        for _ in 0..(1.0 / DT) as usize {
            run.step(60.0);
        }
        let w = run.app.world_mut();
        let t = *w.query_filtered::<&Transform, With<Pursuer>>().single(w).unwrap();
        if jam {
            for (side, size) in [(Vec3::X * 2.0, Vec3::new(0.5, 3.0, 9.0)), (Vec3::NEG_X * 2.0, Vec3::new(0.5, 3.0, 9.0)), (Vec3::Z * 3.8, Vec3::new(5.0, 3.0, 0.5)), (Vec3::NEG_Z * 3.8, Vec3::new(5.0, 3.0, 0.5))] {
                w.spawn((RigidBody::Static, Collider::cuboid(size.x, size.y, size.z), Transform::from_translation(t.transform_point(side)).with_rotation(t.rotation)));
            }
        }
        let mut held = 0.0f32;
        for _ in 0..(8.0 / DT) as usize {
            run.step(60.0);
            let w = run.app.world_mut();
            held = held.max(w.query::<&Pursuer>().single(w).unwrap().held_s);
        }
        assert_eq!(held > 5.0, jam, "con atasco {jam}: parada {held:.1} s");
    }
}

/// A 90 km/h por la plaza: hoy bastaba para dejarlas atrás; ahora le alcanzan y le dan.
#[test]
fn patrols_catch_and_ram_a_fleeing_car() {
    let mut run = chase(3, 3);
    let (mut top, mut near_s, mut hits, mut flips, mut high) = (0.0f32, 0.0f32, 0, 0, 0.0f32);
    let mut before = run.my().1;
    for i in 0..(40.0 / DT) as usize {
        run.step(90.0);
        let v = run.my().1;
        hits += ((v - before).with_y(0.0).length() > 1.2) as i32;
        before = v;
        let p = run.patrols();
        if i == 5 {
            assert_eq!(p.len(), 3, "las tres pasan a física");
        }
        top = p.iter().map(|p| p.1).fold(top, f32::max);
        near_s += if p.iter().any(|p| p.0 < 12.0) { DT } else { 0.0 };
        flips += p.iter().filter(|p| p.2 < 0.3).count();
        let w = run.app.world_mut();
        high = w.query_filtered::<&Transform, With<Pursuer>>().iter(w).map(|t| t.translation.y).fold(high, f32::max);
    }
    println!("punta de las patrullas {:.0} km/h, {near_s:.0} de 40 s a menos de 12 m, {hits} golpes, volcadas {flips}, altura máxima {high:.1} m", top * 3.6);
    assert!(top * 3.6 > 85.0, "corren: {:.0} km/h", top * 3.6);
    assert!(near_s > 10.0, "se le pegan: {near_s:.0} s");
    assert!(hits >= 2, "le embisten: {hits}");
    assert_eq!(flips, 0, "no vuelcan solas");
    assert!(high < 2.0, "ni salen volando al recolocarse: {high:.1} m");
}

/// Con una estrella le siguen de cerca sin tocarle.
#[test]
fn one_star_only_follows() {
    let mut run = chase(1, 1);
    let (mut hits, mut near_s) = (0, 0.0f32);
    let mut before = run.my().1;
    for _ in 0..(25.0 / DT) as usize {
        run.step(60.0);
        let v = run.my().1;
        hits += ((v - before).with_y(0.0).length() > 1.2) as i32;
        before = v;
        near_s += if run.patrols().iter().any(|p| p.0 < 20.0) { DT } else { 0.0 };
    }
    println!("una estrella: {near_s:.0} de 25 s a menos de 20 m, {hits} golpes");
    assert!(near_s > 8.0, "le sigue: {near_s:.0} s");
    assert!(hits <= 1, "no embiste: {hits}");
}

/// Al pararse lo rodean y se quedan quietas a su lado: la detención es posible.
#[test]
fn a_stopped_car_gets_boxed_in() {
    let mut run = chase(3, 3);
    for _ in 0..(12.0 / DT) as usize {
        run.step(60.0);
    }
    for _ in 0..(8.0 / DT) as usize {
        run.step(0.0);
    }
    // Maniobran un poco para colocarse: cuenta la media de los segundos siguientes, no un instante.
    let steps = (6.0 / DT) as usize;
    let (mut near, mut speed) = (0.0, 0.0);
    for _ in 0..steps {
        run.step(0.0);
        let p = run.patrols();
        near += p.iter().filter(|p| p.0 < 9.0).count() as f32 / steps as f32;
        speed += p.iter().map(|p| p.1).sum::<f32>() / (p.len() * steps) as f32;
    }
    println!("parado: {near:.1} patrullas a menos de 9 m y a {speed:.1} m/s de media, velocidad propia {:.1} m/s", run.my().1.length());
    assert!(near >= 2.0, "le rodean: {near:.1}");
    assert!(speed < 2.5, "y se paran: {speed:.1} m/s");
}

/// Los pinchos revientan las ruedas del que los pisa y no las del que pasa al lado.
#[test]
fn spikes_burst_the_tyres() {
    for (side, bursts) in [(0.0, true), (6.0, false)] {
        let mut run = chase(0, 0);
        let (at, _) = run.my();
        let t = *run.app.world().get::<Transform>(run.me).unwrap();
        let (fwd, right) = (t.rotation * Vec3::NEG_Z, t.rotation * Vec3::X);
        run.app.world_mut().spawn((SpikeStrip { half_m: 2.0 }, Transform::from_translation((at + fwd * 30.0 + right * side).with_y(0.0)).looking_to(fwd, Vec3::Y)));
        for _ in 0..(5.0 / DT) as usize {
            *run.app.world_mut().get_mut::<VehicleIntent>(run.me).unwrap() = VehicleIntent { throttle: 1.0, ..default() };
            run.app.update();
        }
        let w = run.app.world();
        assert_eq!(w.get::<Punctured>(run.me).is_some(), bursts, "a {side} m de la banda");
        let spec = *w.get::<VehicleSpec>(run.me).unwrap();
        assert_eq!(spec, if bursts { flat_tyres(VehicleSpec::SPORT) } else { VehicleSpec::SPORT });
    }
}

/// Destrozada, se queda sin dotación y deja de perseguir.
#[test]
fn a_wrecked_patrol_is_out() {
    let mut run = chase(2, 1);
    for _ in 0..10 {
        run.step(40.0);
    }
    let w = run.app.world_mut();
    let e = w.query_filtered::<Entity, With<Pursuer>>().single(w).unwrap();
    w.get_mut::<VehicleDamage>(e).unwrap().hurt(0.7);
    for _ in 0..(6.0 / DT) as usize {
        run.step(40.0);
    }
    let w = run.app.world();
    let car = w.get::<PoliceCar>(e).unwrap();
    assert_eq!((car.crew, car.state), (0, CarState::Responding));
    assert!(w.get::<LinearVelocity>(e).unwrap().0.length() < 1.0, "se para");
    assert_eq!(w.resource::<Escape>().downed, 0, "no la has sacado tú");
    assert!(patrol_spec(2).max_speed_ms * 3.6 > 160.0);
}
