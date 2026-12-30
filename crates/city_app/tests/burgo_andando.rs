//! El Burgo de Osma andando, con la física de verdad y sin ventana: de la Plaza Mayor a la Catedral bajo los
//! soportales y a San Agustín, y los dos puentes. El recorrido está en tools/ciudades/burgo/recorrido.json.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_physics::character::{spawn_player, CharacterPlugin, CharacterSchemeConfig, MoveIntent, PlayerCharacter, FLOAT_HEIGHT_M};
use city_proto::city::{City, Piece};
use std::time::Duration;

const HZ: f64 = 60.0;

fn burgo() -> &'static City {
    static CITY: std::sync::OnceLock<City> = std::sync::OnceLock::new();
    CITY.get_or_init(|| City::read(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/burgo_de_osma"))).unwrap())
}

fn app(feet: Vec3) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), TransformPlugin, bevy::mesh::MeshPlugin, PhysicsPlugins::default(), CharacterPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / HZ)))
        .add_systems(Startup, move |mut commands: Commands, mut cfg: ResMut<Assets<CharacterSchemeConfig>>| {
            let city = burgo();
            let hollows: Vec<_> = city.zones.iter().flat_map(|z| &z.scenery.hollows).map(|h| (city_sim::hollow::outline(&h.corners), h.floor)).collect();
            city_physics::spawn_ground(&mut commands, city.plain(2000.0), city.relief.as_ref(), &city.tunnels, &city.rooms, &hollows);
            for span in &city.spans {
                commands.spawn(city_physics::bridge(span, &|x, z| city.bed(x, z)));
            }
            for p in city.zones.iter().flat_map(|z| z.pieces()) {
                let Piece::Model { at: [x, z], y, yaw_deg, scale, solid, absolute, .. } = p else { continue };
                let up = if *absolute { 0.0 } else { city.ground(*x, *z) };
                let tf = Transform::from_xyz(*x, *y + up, *z).with_rotation(Quat::from_rotation_y(yaw_deg.to_radians())).with_scale(Vec3::splat(*scale));
                for s in solid {
                    let size = Vec3::from(s.size) * *scale;
                    let rot = tf.rotation * Quat::from_rotation_y(s.yaw_deg.to_radians()) * Quat::from_rotation_z(s.tilt_deg.to_radians());
                    commands.spawn((RigidBody::Static, Collider::cuboid(size.x, size.y, size.z), Transform::from_translation(tf.transform_point(s.center.into())).with_rotation(rot)));
                }
            }
            spawn_player(&mut commands, &mut cfg, feet);
        });
    app.finish();
    app.cleanup();
    app.update();
    go(&mut app, feet.xz(), 1.0);
    app
}

/// Anda derecho hacia `to` hasta llegar o hasta que pasen `seconds`. Devuelve dónde quedan los pies.
fn go(app: &mut App, to: Vec2, seconds: f64) -> Vec3 {
    let mut feet = Vec3::ZERO;
    for _ in 0..(seconds * HZ) as u32 {
        let w = app.world_mut();
        let (tf, mut i) = w.query_filtered::<(&Transform, &mut MoveIntent), With<PlayerCharacter>>().single_mut(w).unwrap();
        feet = tf.translation - Vec3::Y * FLOAT_HEIGHT_M;
        let gap = to - feet.xz();
        let there = gap.length() < 0.2;
        *i = MoveIntent { direction: if there { Vec3::ZERO } else { Vec3::new(gap.x, 0.0, gap.y).normalize() }, run: false, jump: false, crouch: false };
        app.update();
        if there && seconds > 1.0 {
            break;
        }
    }
    feet
}

fn on_ground(p: Vec2) -> Vec3 {
    Vec3::new(p.x, burgo().ground(p.x, p.y), p.y)
}

/// Sigue los puntos, siempre a menos de `step` metros del suelo. Devuelve los metros andados.
fn follow(points: &[Vec2], step: f32) -> f32 {
    let mut app = app(on_ground(points[0]));
    let mut long = 0.0;
    for w in points.windows(2) {
        let end = go(&mut app, w[1], 3.0 + w[0].distance(w[1]) as f64);
        assert!(end.xz().distance(w[1]) < 0.5, "de {} a {} se queda en {end}", w[0], w[1]);
        let up = end.y - burgo().ground(end.x, end.z);
        assert!(up.abs() < step, "en {end} está a {up:.2} m del suelo");
        long += w[0].distance(w[1]);
    }
    long
}

#[test]
fn from_the_main_square_to_the_cathedral_and_san_agustin() {
    let path: Vec<[f32; 2]> = serde_json::from_str(include_str!("../../../tools/ciudades/burgo/recorrido.json")).unwrap();
    let path: Vec<Vec2> = path.into_iter().map(Vec2::from).collect();
    let start = Vec2::from(burgo().file.start.at);
    assert!(path[0].distance(start) < 2.0, "empieza donde aparece el jugador");
    let long = follow(&path, 0.45);
    println!("{long:.0} m andados");
    assert!(long > 400.0);
}

/// Los dos puentes se cruzan a pie y sus pretiles no dejan caer al río.
#[test]
fn the_bridges_are_crossed_on_foot_without_falling() {
    for (a, b, half) in [([182.0, -140.5], [106.0, -149.8], 7.0), ([4.0, 51.6], [66.0, 79.1], 5.5)] {
        let (a, b) = (Vec2::from(a), Vec2::from(b));
        follow(&[a, a.lerp(b, 0.5), b], 0.3);
        for side in [1.0, -1.0] {
            let mid = a.lerp(b, 0.5);
            let mut app = app(on_ground(mid) + Vec3::Y * 0.1);
            let end = go(&mut app, mid + (b - a).normalize().perp() * side * 30.0, 12.0);
            let up = end.y - burgo().ground(mid.x, mid.y);
            assert!(up > -0.4 && end.xz().distance(mid) < half, "se cae del puente: {end}, {up:.2} m");
        }
    }
}

/// Lo más alto a lo que se llega andando derecho 30 segundos desde `feet`, probando doce rumbos; si no
/// basta y quedan `legs`, se sigue desde donde se ha llegado.
fn climbs_out(feet: Vec3, legs: u32) -> bool {
    let ends: Vec<Vec3> = (0..12)
        .map(|dir| go(&mut app(feet), feet.xz() + Vec2::from_angle(dir as f32 * std::f32::consts::TAU / 12.0) * 45.0, 30.0))
        .collect();
    ends.iter().any(|e| e.y > -5.0) || (legs > 1 && ends.iter().filter(|e| e.y > feet.y + 1.0).any(|e| climbs_out(*e, legs - 1)))
}

/// Quien cae al río sale andando por alguna de las orillas, también desde debajo de los puentes.
#[test]
fn whoever_falls_in_the_river_can_walk_out() {
    for wet in [[146.0, -110.0], [36.0, 50.0], [30.0, 66.0], [146.0, -142.5]] {
        let wet = Vec2::from(wet);
        let hollow = burgo().zones.iter().flat_map(|z| &z.scenery.hollows).find(|h| city_sim::layout::inside(&h.corners.iter().map(|c| Vec2::from(*c)).collect::<Vec<_>>(), wet));
        let bed = hollow.map_or(burgo().ground(wet.x, wet.y), |h| h.floor);
        assert!(climbs_out(Vec3::new(wet.x, bed, wet.y), 2), "desde {wet} no se sale del agua");
    }
}
