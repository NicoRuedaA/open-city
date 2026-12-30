//! Murcia andando, con la física de verdad: bajar al embarcadero, salir del río si uno se cae, y no
//! salirse de las dos salas (la Catedral y la casa). Sin ventana.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_physics::character::{spawn_player, CharacterPlugin, CharacterSchemeConfig, MoveIntent, PlayerCharacter, FLOAT_HEIGHT_M};
use city_proto::city::{City, Piece};
use std::time::Duration;

const HZ: f64 = 60.0;

fn murcia() -> City {
    City::read(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/murcia"))).unwrap()
}

/// El suelo con sus huecos, las cajas de los modelos y los pretiles.
fn app(feet: Vec3) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), TransformPlugin, bevy::mesh::MeshPlugin, PhysicsPlugins::default(), CharacterPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / HZ)))
        .add_systems(Startup, move |mut commands: Commands, mut cfg: ResMut<Assets<CharacterSchemeConfig>>| {
            let city = murcia();
            let hollows: Vec<_> = city.zones.iter().flat_map(|z| &z.scenery.hollows).map(|h| (city_sim::hollow::outline(&h.corners), h.floor)).collect();
            assert!(!hollows.is_empty(), "el río va hundido");
            city_physics::spawn_ground(&mut commands, city.plain(2000.0), city.relief.as_ref(), &city.tunnels, &city.rooms, &hollows);
            for p in city.zones.iter().flat_map(|z| z.pieces()) {
                match p {
                    Piece::Model { at: [x, z], y, yaw_deg, scale, solid, absolute, .. } => {
                        let up = if *absolute { 0.0 } else { city.ground(*x, *z) };
                        let tf = Transform::from_xyz(*x, *y + up, *z).with_rotation(Quat::from_rotation_y(yaw_deg.to_radians())).with_scale(Vec3::splat(*scale));
                        for s in solid {
                            let size = Vec3::from(s.size) * *scale;
                            let rot = tf.rotation * Quat::from_rotation_y(s.yaw_deg.to_radians());
                            commands.spawn((RigidBody::Static, Collider::cuboid(size.x, size.y, size.z), Transform::from_translation(tf.transform_point(s.center.into())).with_rotation(rot)));
                        }
                    }
                    Piece::Strip { .. } => {
                        for (c, size, yaw, pitch) in city.strip_boxes(p) {
                            commands.spawn((RigidBody::Static, Collider::cuboid(size[0], size[1], size[2]), Transform::from_translation(c.into()).with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(pitch))));
                        }
                    }
                    _ => {}
                }
            }
            spawn_player(&mut commands, &mut cfg, feet);
        });
    app.finish();
    app.cleanup();
    go(&mut app, feet.xz(), 1.0);
    app
}

/// Anda derecho hacia `to`, en planta, hasta llegar o cansarse. Devuelve dónde quedan los pies.
fn go(app: &mut App, to: Vec2, seconds: f64) -> Vec3 {
    for _ in 0..(seconds * HZ) as u32 {
        let w = app.world_mut();
        for (tf, mut i) in w.query_filtered::<(&Transform, &mut MoveIntent), With<PlayerCharacter>>().iter_mut(w) {
            let gap = to - tf.translation.xz();
            let direction = if gap.length() > 0.15 { gap.normalize() } else { Vec2::ZERO };
            *i = MoveIntent { direction: Vec3::new(direction.x, 0.0, direction.y), run: false, jump: false, crouch: false };
        }
        app.update();
    }
    let w = app.world_mut();
    w.query_filtered::<&Transform, With<PlayerCharacter>>().single(w).unwrap().translation - Vec3::Y * FLOAT_HEIGHT_M
}

fn ground(p: Vec2) -> f32 {
    static CITY: std::sync::OnceLock<City> = std::sync::OnceLock::new();
    CITY.get_or_init(murcia).ground(p.x, p.y)
}

/// Altura de la calle en el embarcadero (`QUAY_Y` en tools/ciudades/murcia/suelo.py): de ella cuelga el río.
const QUAY_M: f32 = 1.3;

/// Los ejes del embarcadero: `u` a lo largo de la orilla, `v` hacia el agua.
fn quay(u: f32, v: f32) -> Vec2 {
    let (s, c) = (-0.239f32).sin_cos();
    Vec2::new(276.4 + c * u + s * v, 241.7 - s * u + c * v)
}

/// Un punto a `y` metros sobre su suelo o, en el río, sobre la calle del embarcadero.
fn at(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y + if y < -0.5 { QUAY_M } else { ground(p) }, p.y)
}

#[test]
fn the_stairs_go_down_to_the_boats_and_back_up() {
    let mut app = app(at(quay(-7.8, -3.5), 0.0));
    let up = go(&mut app, quay(-7.8, -1.465), 3.0);
    assert!((up.y - QUAY_M).abs() < 0.15, "en la plataforma: {up}");
    let down = go(&mut app, quay(-2.0, -1.465), 6.0);
    assert!((down.y - QUAY_M + 2.82).abs() < 0.15 && down.xz().distance(quay(-2.0, -1.465)) < 0.5, "en la tarima: {down}");
    let back = go(&mut app, quay(-7.8, -1.465), 6.0);
    assert!((back.y - QUAY_M).abs() < 0.15, "otra vez arriba: {back}");
}

#[test]
fn whoever_falls_in_the_river_can_walk_out() {
    let mut app = app(at(quay(-9.0, 1.05), -4.0));
    let wet = go(&mut app, quay(-7.0, 1.05), 2.0);
    assert!(wet.y - QUAY_M < -3.9, "de pie en el fondo: {wet}");
    let out = go(&mut app, quay(-1.5, 1.05), 5.0);
    assert!((out.y - QUAY_M + 2.82).abs() < 0.15, "en la tarima: {out}");
}

/// Los pretiles paran a quien va andando hacia el agua.
#[test]
fn the_parapet_stops_whoever_walks_to_the_water() {
    // Un tramo de cada lado del puente: desde dónde, hacia dónde y por dónde va el pretil.
    for (from, to, a, b) in [([308.0, 240.0], [305.0, 262.0], [293.0, 243.7], [330.0, 254.0]), ([405.0, 275.0], [402.0, 300.0], [372.0, 275.0], [434.0, 292.0])] {
        let mut app = app(at(from.into(), 0.0));
        let end = go(&mut app, to.into(), 8.0);
        let wall = a[1] + (end.x - a[0]) * (b[1] - a[1]) / (b[0] - a[0]);
        let step = end.y - ground(end.xz());
        assert!(step > -0.1 && step < 0.5 && end.z < wall, "se queda en la acera: {end}");
    }
}

/// En las salas se está de pie, se llega al fondo y no se sale por las paredes.
#[test]
fn the_rooms_hold_whoever_walks_in() {
    for door in murcia().file.doors {
        let feet = Vec3::from(door.inside.at) + Vec3::Y * ground(Vec2::new(door.inside.at[0], door.inside.at[2]));
        let ahead = (Vec2::from(door.inside.towards) - feet.xz()).normalize();
        let mut app = app(feet);
        let there = go(&mut app, feet.xz() + ahead * 5.0, 4.0);
        assert!((there.y - feet.y).abs() < 0.15 && there.xz().distance(feet.xz()) > 1.5, "{}: {there}", door.name);
        for far in [ahead, ahead.perp(), -ahead.perp(), -ahead] {
            let wall = go(&mut app, there.xz() + far * 100.0, 12.0);
            assert!((wall.y - feet.y).abs() < 1.2 && wall.xz().distance(feet.xz()) < 55.0, "{}: se sale por {far}: {wall}", door.name);
        }
    }
}

/// El Puente Viejo se cruza por las dos aceras, y sus barandillas no dejan caer al río.
#[test]
fn the_old_bridge_is_crossed_on_foot_without_falling() {
    for (north, south) in [([153.9, 223.2], [165.2, 261.5]), ([163.7, 222.4], [174.8, 260.2])] {
        let mut app = app(at(north.into(), 0.0));
        let there = go(&mut app, south.into(), 34.0);
        assert!((there.y - ground(there.xz())).abs() < 0.15 && there.xz().distance(south.into()) < 0.6, "al otro lado: {there}");
        let middle = go(&mut app, (Vec2::from(north) + Vec2::from(south)) / 2.0, 18.0);
        for side in [Vec2::X, -Vec2::X] {
            let end = go(&mut app, middle.xz() + side * 30.0, 12.0);
            assert!(end.y - ground(end.xz()) > -0.15 && end.xz().distance(middle.xz()) < 13.0, "se queda en el puente: {end}");
        }
    }
}

/// La puerta de cada casa en la que se entra da a sitio libre: ni a un muro ni a otra casa.
#[test]
fn the_doors_of_the_houses_open_to_free_ground() {
    let city = murcia();
    let layouts = city_sim::layout::Layout::all(&city);
    let houses: Vec<_> = std::fs::read_dir(city.root.join("parcels"))
        .unwrap()
        .flatten()
        .map(|d| {
            let folder = d.file_name().to_string_lossy().into_owned();
            let m = city_proto::ParcelManifest::from_toml(&std::fs::read_to_string(d.path().join("manifest.toml")).unwrap()).unwrap();
            let (full, _) = city_procgen::expand_manifest(&m).unwrap().unwrap();
            let place = full.validate(&folder).unwrap();
            let city_proto::ManifestSource::Imported { buildings, .. } = &m.source else { panic!("{folder}: no es importada") };
            let walls: Vec<Vec<Vec2>> = buildings.iter().map(|b| city_sim::layout::footprint(&place, &b.polygon)).collect();
            (folder, full, place, walls)
        })
        .collect();
    assert!(houses.len() >= 9);
    let mut bad = Vec::new();
    for (folder, full, place, _) in &houses {
        let door = full.portals.iter().find(|p| p.rooms.len() == 1).unwrap();
        let [out, inside] = door.nav_offmesh_link.unwrap().map(|p| Vec2::new(p[0], p[2]));
        let (sill, ahead) = (Vec2::new(door.local_pos[0], door.local_pos[2]), (out - inside).normalize());
        for m in [0.7, 1.4, 2.0] {
            let p = city_sim::layout::footprint(place, &[(sill + ahead * m).into()])[0];
            let walled = city.zones.iter().flat_map(|z| z.pieces()).any(|piece| match piece {
                Piece::Model { at, y, yaw_deg, scale, solid, absolute, .. } => solid.iter().any(|s| y + if *absolute { -ground(p) } else { 0.0 } + (s.center[1] - s.size[1] / 2.0) * scale < 2.0 && s.covers(*at, *yaw_deg, *scale, p.into())),
                _ => false,
            });
            let housed = houses.iter().any(|h| h.3.iter().any(|w| city_sim::layout::inside(w, p)));
            let wet = layouts.iter().any(|l| l.in_hollow(p, 0.0));
            if walled || housed || wet {
                bad.push(format!("{folder}: a {m} m de la puerta, en {p}, hay {}", if walled { "un muro" } else if housed { "una casa" } else { "agua" }));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
