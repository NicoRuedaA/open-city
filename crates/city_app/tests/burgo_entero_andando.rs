//! El Burgo de Osma entero andando, con la física de verdad y sin ventana: de barrio a barrio y por los puentes. Los
//! recorridos están en tools/ciudades/burgo/pueblo/recorridos.json.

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

/// Solo con lo que hay a menos de 30 m del recorrido: la ciudad tiene más de 30.000 choques.
fn app(feet: Vec3, path: &[Vec2]) -> App {
    let path = path.to_vec();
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
                    let at = tf.transform_point(s.center.into()).xz();
                    let reach = 30.0 + s.size[0].max(s.size[2]) / 2.0;
                    if !path.windows(2).any(|w| city_sim::layout::to_segment(at, w[0], w[1]) < reach) {
                        continue;
                    }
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
    let mut app = app(on_ground(points[0]), points);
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

fn walk(name: &str) {
    let all: std::collections::BTreeMap<String, Vec<[f32; 2]>> = serde_json::from_str(include_str!("../../../tools/ciudades/burgo/pueblo/recorridos.json")).unwrap();
    let path: Vec<Vec2> = all.iter().find(|r| r.0.starts_with(name)).unwrap_or_else(|| panic!("falta {name}")).1.iter().copied().map(Vec2::from).collect();
    println!("{name}: {:.0} m andados", follow(&path, 0.5));
}

#[test]
fn to_the_cathedral_and_the_industrial_estate() {
    walk("De la Plaza Mayor a la Catedral");
}

#[test]
fn to_osma() {
    walk("Del polígono al centro de Osma");
}

#[test]
fn to_the_northern_districts() {
    walk("De la Plaza Mayor al ensanche norte");
}

#[test]
fn to_the_eastern_districts() {
    walk("De la Plaza Mayor a la Universidad");
}

#[test]
fn to_la_serna() {
    walk("De la Plaza Mayor a La Serna");
}

#[test]
fn to_santa_lucia() {
    walk("De La Serna a Santa Lucía");
}

#[test]
fn to_the_abion_walk() {
    walk("De la Güera al paseo de la Hoz");
}

#[test]
fn to_the_ruins_of_uxama() {
    walk("Del puente de Osma a la atalaya");
}

#[test]
fn to_the_ring_road_bridge() {
    walk("Del casco al barrio del Carmen");
}

/// Los cuatro puentes se cruzan de punta a punta y no se cae nadie por los lados: sus pretiles vienen en `choques.glb`.
#[test]
fn the_four_bridges_are_crossed_and_hold_whoever_leans_out() {
    assert_eq!(burgo().spans.len(), 4);
    let mut furthest = 0.0f32;
    for span in &burgo().spans {
        let axis = &span.plan.axis;
        let points: Vec<Vec2> = axis.iter().map(|p| Vec2::new(p[0], p[1])).collect();
        let (a, b) = (points[0], *points.last().unwrap());
        let start = Vec3::new(a.x, axis[0][2] + 0.05, a.y);
        let mut game = app(start, &points);
        for p in &points[1..] {
            let end = go(&mut game, *p, 15.0);
            let deck = span.deck(end.x, end.z).map(|d| d.floor);
            assert!(end.xz().distance(*p) < 0.5 && deck.is_none_or(|y| (end.y - y).abs() < 0.25), "{}: hacia {p} se queda en {end}, tablero a {deck:?}", span.plan.name);
        }
        assert!(go(&mut game, b, 0.5).xz().distance(b) < 0.5);
        let long = a.distance(b);
        for k in 1..(long / 3.0) as usize {
            let t = k as f32 * 3.0 / long * (points.len() - 1) as f32;
            let i = (t as usize).min(points.len() - 2);
            let on = points[i].lerp(points[i + 1], t - i as f32);
            let y = axis[i][2] + (axis[i + 1][2] - axis[i][2]) * (t - i as f32);
            let side = (points[i + 1] - points[i]).normalize().perp();
            for s in [-1.0, 1.0] {
                // En las puntas, ya sobre la orilla, se puede salir del puente andando.
                let beyond = on + side * s * (span.plan.half_width + 1.5);
                if burgo().ground(beyond.x, beyond.y) > y - 1.0 {
                    continue;
                }
                let mut game = app(Vec3::new(on.x, y + 0.05, on.y), &[on - side * 12.0, on + side * 12.0]);
                let end = go(&mut game, on + side * s * 12.0, 6.0);
                let out = end.xz().distance(on);
                assert!(end.y > y - 0.3 && out < span.plan.half_width + 2.5, "{}: desde {on} se cae y acaba en {end}, a {out:.1} m del eje", span.plan.name);
                if span.plan.name.contains("Catedral") {
                    furthest = furthest.max((end.xz() - on).dot(side).abs() - span.plan.half_width);
                }
            }
        }
    }
    println!("lo más que se entra en un apartadero del Puente de la Catedral: {furthest:.1} m");
    assert!(furthest > 0.5, "no se entra en los apartaderos");
}
