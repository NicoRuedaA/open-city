//! Puentes en la ciudad de prueba (`tools/ciudades/prueba_puentes`), con la física y el tráfico de verdad:
//! se cruzan a pie y en coche por arriba y por abajo, nadie se cae y los caminos no confunden las dos
//! alturas. Sin ventana.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_physics::character::{spawn_player, CharacterPlugin, CharacterSchemeConfig, MoveIntent, PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::{spawn_vehicle, Vehicle, VehicleIntent, VehiclePlugin};
use city_proto::city::City;
use city_proto::relief::Relief;
use city_sim::layout::{headroom, Layout};
use city_sim::traffic::{LaneGraph, LaneKind, Obstacle, TrafficSim};
use std::time::Duration;

const HZ: f64 = 60.0;
/// Altura del paso elevado y ejes de los dos puentes (`city.toml`).
const HIGH_M: f32 = 4.7;
const HIGH_Z: f32 = 192.0;
const RIVER_Z: f32 = 64.0;

fn city() -> City {
    City::load(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/ciudades/prueba_puentes"))).unwrap()
}

/// La misma, con el suelo de `relief.toml` en vez del de una ciudad llana, que es otra física.
fn with_relief() -> City {
    let mut city = city();
    city.relief = Some(Relief { at: [-32.0, -32.0], cell: 2.0, heights: vec![vec![0.0; 161]; 161] });
    city
}

fn world(city: City, more: impl FnOnce(&mut Commands, &mut Assets<CharacterSchemeConfig>) + Send + Sync + 'static) -> App {
    let mut app = App::new();
    let mut more = Some(more);
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), TransformPlugin, bevy::mesh::MeshPlugin, PhysicsPlugins::default(), CharacterPlugin, VehiclePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / HZ)))
        .add_systems(Startup, move |mut commands: Commands, mut cfg: ResMut<Assets<CharacterSchemeConfig>>| {
            let hollows: Vec<_> = city.zones.iter().flat_map(|z| &z.scenery.hollows).map(|h| (city_sim::hollow::outline(&h.corners), h.floor)).collect();
            city_physics::spawn_ground(&mut commands, city.plain(2000.0), city.relief.as_ref(), &city.tunnels, &city.rooms, &hollows);
            for span in &city.spans {
                commands.spawn(city_physics::bridge(span, &|x, z| city.bed(x, z)));
            }
            more.take().unwrap()(&mut commands, &mut cfg);
        });
    app.finish();
    app.cleanup();
    app.update();
    app
}

fn walker(city: City, feet: Vec3) -> App {
    let mut app = world(city, move |commands, cfg| {
        spawn_player(commands, cfg, feet);
    });
    go(&mut app, feet.xz(), 1.0, |_| {});
    app
}

/// Anda derecho hacia `to`, en planta, hasta llegar o cansarse, y enseña los pies en cada paso.
fn go(app: &mut App, to: Vec2, seconds: f64, mut each: impl FnMut(Vec3)) -> Vec3 {
    let mut feet = Vec3::ZERO;
    for _ in 0..(seconds * HZ) as u32 {
        let w = app.world_mut();
        for (tf, mut i) in w.query_filtered::<(&Transform, &mut MoveIntent), With<PlayerCharacter>>().iter_mut(w) {
            let gap = to - tf.translation.xz();
            let direction = if gap.length() > 0.15 { gap.normalize() } else { Vec2::ZERO };
            *i = MoveIntent { direction: Vec3::new(direction.x, 0.0, direction.y), run: true, jump: false, crouch: false };
        }
        app.update();
        let w = app.world_mut();
        feet = w.query_filtered::<&Transform, With<PlayerCharacter>>().single(w).unwrap().translation - Vec3::Y * FLOAT_HEIGHT_M;
        each(feet);
        if feet.xz().distance(to) < 0.2 {
            break;
        }
    }
    feet
}

#[test]
fn the_test_city_has_no_faults() {
    for city in [city(), with_relief()] {
        assert_eq!(city.problems(), Vec::<String>::new());
        for (zone, layout) in city.zones.iter().zip(Layout::all(&city)) {
            assert_eq!(layout.problems(zone), Vec::<String>::new());
            assert_eq!(headroom(&city, zone), Vec::<String>::new());
        }
    }
}

/// De una punta a la otra por la calzada y por la acera, pegado al suelo que dice la ciudad: ni un escalón
/// al entrar ni al salir.
#[test]
fn a_walker_crosses_both_bridges() {
    for city in [city(), with_relief()] {
        for (from, to) in [([100.0, RIVER_Z + 1.0], [156.0, RIVER_Z + 1.0]), ([156.0, RIVER_Z - 5.0], [100.0, RIVER_Z - 5.0]), ([8.0, HIGH_Z + 5.0], [180.0, HIGH_Z + 5.0])] {
            let (from, to) = (Vec2::from(from), Vec2::from(to));
            let mut app = walker(city.clone(), Vec3::new(from.x, 0.0, from.y));
            let mut top = 0.0f32;
            let there = go(&mut app, to, 90.0, |p| {
                let off = p.y - city.ground(p.x, p.z);
                assert!(off.abs() < 0.2, "a {off} de su suelo en {p}");
                top = top.max(p.y);
            });
            assert!(there.xz().distance(to) < 0.5 && top > 0.6, "de {from} a {to}: {there}, sube a {top}");
        }
    }
}

/// Andando de frente contra la barandilla, en muchos sitios, no se cae nadie: ni al río ni a la calle.
#[test]
fn the_railings_hold() {
    let city = city();
    let mut app = walker(city.clone(), Vec3::new(44.0, HIGH_M, HIGH_Z));
    let mut held = 0;
    for x in [44.0f32, 60.0, 76.0, 100.0, 128.0, 146.0, 160.0] {
        for side in [-1.0f32, 1.0] {
            go(&mut app, Vec2::new(x, HIGH_Z), 12.0, |_| {});
            let end = go(&mut app, Vec2::new(x + side * 2.0, HIGH_Z + side * 30.0), 3.0, |_| {});
            assert!((end.y - city.ground(end.x, end.z)).abs() < 0.25 && (end.z - HIGH_Z).abs() < 6.0, "en x = {x}: {end}");
            held += 1;
        }
    }
    assert_eq!(held, 14);
}

/// Por debajo del paso elevado se pasa por la calle, y por el fondo del río, bajo los dos puentes.
#[test]
fn a_walker_goes_under() {
    for city in [city(), with_relief()] {
        let mut app = walker(city.clone(), Vec3::new(60.0, 0.0, 170.0));
        let there = go(&mut app, Vec2::new(60.0, 214.0), 20.0, |p| assert!(p.y.abs() < 0.15, "la calle es llana: {p}"));
        assert!(there.z > 213.0, "{there}");
        let mut app = walker(city.clone(), Vec3::new(120.0, -5.0, 40.0));
        let there = go(&mut app, Vec2::new(120.0, 230.0), 60.0, |p| assert!((p.y + 5.0).abs() < 0.2, "por el fondo: {p}"));
        assert!(there.z > 229.0, "{there}");
        // La rampa es maciza: desde el lado no se entra debajo.
        let mut app = walker(city, Vec3::new(30.0, 0.0, 175.0));
        let there = go(&mut app, Vec2::new(30.0, 210.0), 10.0, |_| {});
        assert!(there.z < HIGH_Z - 6.0 && there.y < 0.3, "{there}");
    }
}

/// El camino a pie de los agentes, recorrido con la física: de una orilla a la otra, y del tablero a la
/// calle que tiene debajo.
#[test]
fn a_chase_on_foot_finds_the_bridge() {
    let city = city();
    for (from, to) in [([90.0, 0.0, 110.0], [160.0, 0.0, 100.0]), ([160.0, 0.0, 30.0], [90.0, 0.0, 20.0]), ([60.0, HIGH_M, 190.0], [60.0, 0.0, 190.0]), ([68.0, 0.0, 192.0], [90.0, HIGH_M, 192.0])] {
        let way = city.way(from, to);
        assert!(way.len() > 3, "{way:?}");
        let mut app = walker(city.clone(), from.into());
        for p in &way[1..] {
            let feet = go(&mut app, Vec2::new(p[0], p[2]), 60.0, |p| assert!(p.y > -0.3, "se cae al río en {p}"));
            assert!(feet.distance(Vec3::from(*p)) < 0.6, "de {from:?} a {to:?}, en {p:?}: {feet}. {way:?}");
        }
    }
}

/// Un coche con su suspensión, por el carril, a unos 50 km/h: cruza los dos puentes sin despegar ni salirse, y
/// pasa por debajo.
#[test]
fn a_car_drives_over_and_under() {
    // De dónde a dónde, y altura del suelo por la que va.
    type Leg = (Vec2, Vec2, fn(&City, Vec3) -> f32);
    let over: fn(&City, Vec3) -> f32 = |c, p| c.ground(p.x, p.z);
    let legs: [Leg; 4] = [
        (Vec2::new(70.0, RIVER_Z + 2.0), Vec2::new(186.0, RIVER_Z + 2.0), over),
        (Vec2::new(4.0, HIGH_Z + 2.0), Vec2::new(186.0, HIGH_Z + 2.0), over),
        (Vec2::new(190.0, HIGH_Z - 2.0), Vec2::new(4.0, HIGH_Z - 2.0), over),
        (Vec2::new(58.0, 90.0), Vec2::new(58.0, 236.0), |_, _| 0.0),
    ];
    for city in [city(), with_relief()] {
        for (from, to, floor) in legs {
            let dir = (to - from).normalize();
            let start = Transform::from_xyz(from.x, 1.0, from.y).looking_to(Vec3::new(dir.x, 0.0, dir.y), Vec3::Y);
            let mut app = world(city.clone(), move |commands, _| {
                spawn_vehicle(commands, start);
            });
            let mut intent = VehicleIntent::default();
            let (mut done, mut air) = (false, 0);
            for tick in 0..(40.0 * HZ) as u32 {
                let w = app.world_mut();
                *w.query::<&mut VehicleIntent>().single_mut(w).unwrap() = intent;
                app.update();
                let w = app.world_mut();
                let (t, v, car) = w.query::<(&Transform, &LinearVelocity, &Vehicle)>().single(w).unwrap();
                let (p, f) = (t.translation, t.rotation * Vec3::NEG_Z);
                if tick < 60 {
                    continue;
                }
                let gap = to - p.xz();
                if gap.dot(dir) < 2.0 {
                    done = true;
                    break;
                }
                let off = p.y - floor(&city, p);
                assert!((0.5..1.4).contains(&off) && (t.rotation * Vec3::Y).y > 0.9, "a {off} de su suelo en {p}");
                assert!((p.xz() - from).dot(dir.perp()).abs() < 1.0, "se sale del carril en {p}");
                air = if car.grounded.contains(&true) { 0 } else { air + 1 };
                assert!(air < 20, "despega en {p}");
                // Al volante: hacia un punto del carril 12 m por delante.
                let ahead = (from + dir * ((p.xz() - from).dot(dir) + 12.0) - p.xz()).normalize();
                let side = f.x * ahead.y - f.z * ahead.x;
                intent = VehicleIntent { throttle: if v.length() < 14.0 { 0.6 } else { 0.0 }, steer: (-side * 2.0).clamp(-1.0, 1.0), ..default() };
            }
            assert!(done, "de {from} a {to} no llega");
        }
    }
}

/// Como los del Pisuerga: 153 m entre dos orillas a distinta altura (18 y 13,5), sobre un valle del relieve y
/// no un `[[hollow]]`, y con la raya entre dos distritos en medio del río.
fn long_bridge() -> City {
    let mut city = city();
    // Una sola calle recta, con sus dos aceras.
    let map = city.zones[0].streets.clone().unwrap();
    let streets = |from: f32, to: f32| {
        let mut map = map.clone();
        map.crossings.clear();
        map.nodes.truncate(2);
        map.streets.truncate(1);
        map.blocks.truncate(2);
        let x0 = (from / 256.0).floor() * 256.0;
        for (node, (id, x)) in map.nodes.iter_mut().zip([("a", from), ("b", to)]) {
            (node.id, node.at) = (id.into(), [x, 128.0]);
        }
        (map.streets[0].through, map.streets[0].stop_before) = (vec!["a".into(), "b".into()], vec![0.0, 0.0]);
        for (block, [z0, z1]) in map.blocks.iter_mut().zip([[0.0, 124.0], [132.0, 256.0]]) {
            block.corners = [[x0, z0], [x0 + 256.0, z0], [x0 + 256.0, z1], [x0, z1]].map(|[x, z]| [x, z, 0.0, 0.0]).to_vec();
        }
        map
    };
    let link = |x, node: &str| city_proto::city::LinkEnd { district: [x, 0], node: node.into() };
    city.file.links = vec![city_proto::city::Link { from: link(0, "b"), to: link(1, "a") }];
    city.zones = (0..2)
        .map(|x| city_proto::city::Zone {
            coord: city_types::DistrictCoord::new(x, 0),
            streets: Some(if x == 0 { streets(20.0, 246.0) } else { streets(266.0, 492.0) }),
            open: vec![1 - x as usize],
            scenery: Default::default(),
            crowd: Default::default(),
            ..city.zones[0].clone()
        })
        .collect();
    city.networks = vec![vec![0, 1]];
    let ground = |x: f32| {
        let bank = if x < 260.0 { 18.0 } else { 13.5 };
        // La orilla cae 5 m después de donde empieza el puente.
        let into = ((x - 185.0).min(328.0 - x) / 20.0).clamp(0.0, 1.0);
        bank + (7.0 - bank) * into
    };
    city.relief = Some(Relief { at: [-32.0, -32.0], cell: 2.0, heights: vec![(0..300).map(|j| ground(j as f32 * 2.0 - 32.0)).collect(); 161] });
    let axis = (0..=9).map(|k| k as f32 / 9.0).map(|t| [180.0 + 153.0 * t, 128.0, 18.0 - 4.5 * t + 1.2 * 4.0 * t * (1.0 - t)]).collect();
    city.spans = vec![city_proto::bridge::Span::new(city_proto::bridge::Bridge { axis, open: None, piers: vec![38.0, 76.0, 114.0], ..city.file.bridges[0].clone() })];
    city
}

#[test]
fn a_long_bridge_joins_two_districts_with_uneven_banks() {
    let city = long_bridge();
    assert_eq!(city.problems(), Vec::<String>::new());
    for (zone, layout) in city.zones.iter().zip(Layout::all(&city)) {
        assert_eq!((layout.problems(zone), headroom(&city, zone)), (Vec::new(), Vec::new()));
    }
    // El trozo que une los dos distritos está entero sobre el agua: también va por arriba.
    let mut sim = TrafficSim::new(graph(&city), 8, 3);
    assert!(sim.graph.lanes.iter().all(|l| l.roof.is_empty()) && sim.graph.lanes.iter().filter(|l| !l.over.is_empty()).count() == 6);
    let mut crossed = 0;
    for _ in 0..64 * 120 {
        sim.step(1.0 / 64.0, &[]);
        for v in &sim.vehicles {
            let p = sim.pose(v).0;
            assert!(city.ground(p[0], p[1]) > 13.3 && !sim.graph.lane(v.lane).is_lower(p), "por el fondo en {p:?}");
            crossed += usize::from((p[0] - 256.0).abs() < 5.0);
        }
    }
    assert!(crossed > 100, "{crossed}");
    // Y con la física, de una orilla a la otra.
    let mut app = walker(city.clone(), Vec3::new(174.0, 18.0, 133.0));
    let there = go(&mut app, Vec2::new(340.0, 133.0), 60.0, |p| assert!((p.y - city.ground(p.x, p.z)).abs() < 0.2, "{p}"));
    assert!(there.x > 339.0 && (there.y - 13.5).abs() < 0.2, "{there}");
    let start = Transform::from_xyz(150.0, 19.0, 130.0).looking_to(Vec3::X, Vec3::Y);
    let mut app = world(city.clone(), move |commands, _| {
        spawn_vehicle(commands, start);
    });
    let mut last = Vec3::ZERO;
    for tick in 0..(22.0 * HZ) as u32 {
        let w = app.world_mut();
        let (mut intent, v) = w.query::<(&mut VehicleIntent, &LinearVelocity)>().single_mut(w).unwrap();
        *intent = VehicleIntent { throttle: if v.length() < 14.0 { 0.6 } else { 0.0 }, ..default() };
        app.update();
        let w = app.world_mut();
        last = w.query_filtered::<&Transform, With<Vehicle>>().single(w).unwrap().translation;
        let off = last.y - city.ground(last.x, last.z);
        assert!(tick < 60 || (0.5..1.4).contains(&off), "a {off} del tablero en {last}");
    }
    assert!(last.x > 345.0, "{last}");
}

/// El que se va contra la barandilla no cae: ni al sesgo a 70 km/h.
#[test]
fn a_car_does_not_break_through_the_railing() {
    let city = city();
    let start = Transform::from_xyz(70.0, HIGH_M + 1.0, HIGH_Z).looking_to(Vec3::new(1.0, 0.0, 0.0), Vec3::Y);
    let mut app = world(city, move |commands, _| {
        spawn_vehicle(commands, start);
    });
    for tick in 0..(8.0 * HZ) as u32 {
        let w = app.world_mut();
        let (mut intent, mut v) = w.query::<(&mut VehicleIntent, &mut LinearVelocity)>().single_mut(w).unwrap();
        *intent = VehicleIntent { throttle: 0.3, ..default() };
        if tick == 60 {
            v.0 = Vec3::new(18.0, 0.0, 7.0);
        }
        app.update();
        let w = app.world_mut();
        let p = w.query_filtered::<&Transform, With<Vehicle>>().single(w).unwrap().translation;
        assert!(p.x > 150.0 || (p.y > HIGH_M - 0.2 && (p.z - HIGH_Z).abs() < 6.5), "se cae en {p}");
    }
}

fn graph(city: &City) -> LaneGraph {
    LaneGraph::network(city, 0)
}

/// Cada carril sabe por qué altura va, y el camino por la calle también.
#[test]
fn routes_keep_to_their_level() {
    let city = city();
    let sim = TrafficSim::new(graph(&city), 0, 1);
    let (street, deck) = ([58.0, HIGH_Z], [58.0, HIGH_Z + 2.0]);
    let lane = |p, under| sim.graph.lane(sim.nearest_road_point_from(p, under).unwrap().0);
    let (low, high) = (lane(street, true), lane(deck, false));
    assert!(low.is_lower(street) && low.over.is_empty() && !low.below, "{low:?}");
    assert!(high.roof.is_empty() && high.over.len() == 1 && !high.is_lower(deck), "{high:?}");
    assert!((low.pose_at(5.0).1[1]).abs() > 0.9 && high.pose_at(5.0).1[0].abs() > 0.9, "uno va de norte a sur y el otro de oeste a este");
    // Los del Puente del Río no tienen ninguna calle debajo.
    assert!(lane([128.0, RIVER_Z + 2.0], false).over.len() == 1);
    let long = |a, b| sim.road_route_from(a, [0.0, 1.0], b, 3000.0).map(|r| {
        let end = *r.last().unwrap();
        (r.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum::<f32>(), end)
    });
    // De la calle a ella misma, 40 m; al tablero que tiene encima, dando toda la vuelta.
    let (near, end) = long(([58.0, 150.0], false), (street, true)).unwrap();
    assert!((36.0..60.0).contains(&near) && (end[1] - HIGH_Z).abs() < 14.0, "{near} m, hasta {end:?}");
    let (around, end) = long(([58.0, 150.0], false), (deck, false)).unwrap();
    assert!(around > 300.0 && (end[1] - HIGH_Z).abs() < 4.0, "{around} m, hasta {end:?}");
    let (down, _) = long((deck, false), (street, true)).unwrap();
    assert!(down > 300.0, "del tablero a la calle no se salta: {down} m");
    // Una patrulla sale por donde puede llegar.
    let mut sim = TrafficSim::new(graph(&city), 0, 1);
    let id = sim.spawn_emergency_for(street, true, 30.0).unwrap();
    assert!(sim.set_destination_at(id, street, true));
    for _ in 0..64 * 120 {
        sim.step(1.0 / 64.0, &[]);
        if sim.to_destination(id).is_some_and(|d| d < 3.0) {
            break;
        }
    }
    let v = sim.vehicles[sim.index_of(id).unwrap()];
    let p = sim.pose(&v).0;
    assert!(sim.graph.lane(v.lane).goes_under() && (p[0] - street[0]).hypot(p[1] - street[1]) < 14.0, "acaba en {p:?}");
}

/// Cinco minutos de tráfico: pasan coches por arriba y por abajo, cada uno a su altura y sin saltos, y los
/// que comparten calzada no se tocan.
#[test]
fn traffic_uses_both_levels() {
    let city = city();
    for cars in [6, 14] {
        let mut sim = TrafficSim::new(graph(&city), cars, 7);
        let mut before: std::collections::HashMap<u32, f32> = Default::default();
        let (mut high, mut low, mut river, mut moved) = (0, 0, 0, 0.0);
        for _ in 0..64 * 300 {
            sim.step(1.0 / 64.0, &[]);
            for v in &sim.vehicles {
                let (p, _) = sim.pose(v);
                let lane = sim.graph.lane(v.lane);
                let y = if lane.is_lower(p) { city.ground_below(p[0], p[1]) } else { city.ground(p[0], p[1]) };
                if let Some(was) = before.insert(v.id, y) {
                    assert!((y - was).abs() < 0.08, "salta de {was} a {y} en {p:?}");
                }
                let crossing = (p[1] - HIGH_Z).abs() < 5.0 && (p[0] - 60.0).abs() < 5.0;
                high += usize::from(crossing && y > 4.0);
                low += usize::from(crossing && y < 0.1);
                river += usize::from((p[1] - RIVER_Z).abs() < 5.0 && (p[0] - 128.0).abs() < 2.0 && y > 0.5);
                moved += v.v / 64.0;
            }
            for (a, b) in sim.collisions() {
                let level = |id| {
                    let v = sim.vehicles[sim.index_of(id).unwrap()];
                    sim.graph.lane(v.lane).is_lower(sim.pose(&v).0)
                };
                assert_ne!(level(a), level(b), "chocan {a} y {b}");
            }
        }
        assert!(high > 50 && low > 50 && river > 50 && moved > cars as f32 * 700.0, "{cars} coches: {high} arriba, {low} abajo, {river} sobre el río, {moved} m");
    }
}

/// A quien está parado en el tablero no lo atropellan, y no para a quien va por debajo; ni al revés.
#[test]
fn people_only_stop_the_cars_of_their_level() {
    let city = city();
    let graph = graph(&city);
    for under in [false, true] {
        let person = Obstacle { pos: [58.0, HIGH_Z + 2.0], radius: 0.5, fixed: false };
        for over_lane in [false, true] {
            let mut sim = TrafficSim::new(graph.clone(), 0, 1);
            let lane = sim.graph.lanes.iter().find(|l| {
                let (d, mid) = (l.pose_at(1.0).1, l.nearest(person.pos).1);
                l.kind == LaneKind::Road && mid < 0.6 && if over_lane { d[0] > 0.9 } else { d[1] > 0.9 }
            });
            let lane = lane.unwrap_or_else(|| panic!("sin carril {over_lane}")).id;
            let at = sim.graph.lane(lane).nearest(person.pos).0;
            let id = sim.add_vehicle(lane, 5.0, 4.0, 1.8, f32::INFINITY);
            let mut passed = false;
            for _ in 0..64 * 30 {
                if under { sim.under = vec![person] } else { sim.above = vec![person] }
                sim.step(1.0 / 64.0, &[]);
                let v = sim.vehicles[sim.index_of(id).unwrap()];
                passed |= v.lane != lane || v.s > at + 3.0;
            }
            assert_eq!(passed, under == over_lane, "persona abajo: {under}; coche por arriba: {over_lane}");
        }
    }
}
