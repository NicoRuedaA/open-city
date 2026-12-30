//! Vehículo básico (documento 06 §1) con física real (Avian3D), sin ventana.

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use city_physics::vehicle::{handling::HandlingStyle, *};
use std::time::Duration;

const HZ: f64 = 60.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin))
        .add_plugins((PhysicsPlugins::default(), VehiclePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / HZ)))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(city_physics::ground());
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
    // De 0 a más de 100 km/h en 7 s, sin pasar del tope de 200.
    assert!(speed > 28.0 && speed < MAX_SPEED_MS, "acelera fuerte: {speed}");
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
    use city_app::player::{player_input, CameraMode, Crouching, Driving, MainCamera};
    use city_physics::character::{MoveIntent, PlayerCharacter};
    let mut app = app();
    app.init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<CameraMode>()
        .init_resource::<Crouching>()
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
    let fast = fwd(&t, v);
    let (t, v, _) = drive(&mut app, VehicleIntent { throttle: -1.0, ..default() }, 1.2);
    assert!(fwd(&t, v) < fast - 11.0 && fwd(&t, v) > -1.0, "S frena, aún no retrocede: {}", fwd(&t, v));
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

/// Conduce anotando cada paso: velocidad, ángulo de deslizamiento (grados),
/// giro (rad/s) e inclinación.
fn trace(app: &mut App, seconds: f64, mut mando: impl FnMut(f32) -> VehicleIntent) -> Vec<(f32, f32, f32, f32)> {
    let mut slip = 0.0;
    (0..(seconds * HZ) as u32)
        .map(|_| {
            let w = app.world_mut();
            *w.query::<&mut VehicleIntent>().single_mut(w).unwrap() = mando(slip);
            app.update();
            let w = app.world_mut();
            let (t, v, a, veh) = w.query::<(&Transform, &LinearVelocity, &AngularVelocity, &Vehicle)>().single(w).unwrap();
            slip = veh.slip_ms.atan2(veh.speed_ms.abs()).to_degrees();
            if std::env::var_os("OC_TRACE").is_some() {
                println!("v {:5.1} km/h  marcha {} {:.2}  ángulo {slip:6.1}  giro {:5.2}  ruedas {:5.1}  derrape {:.2}  alto {:.2}", v.length() * 3.6, veh.gear, veh.rpm, a.y, veh.steer_angle.to_degrees(), veh.drift, (t.rotation * Vec3::Y).y);
            }
            (v.length(), slip, a.y, (t.rotation * Vec3::Y).y)
        })
        .collect()
}

fn rolling(seconds: f64) -> App {
    let mut app = app();
    drive(&mut app, VehicleIntent::default(), 2.0);
    drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, seconds);
    app
}

/// Derrape con teclado: freno de mano un instante y gas, con contravolante
/// tardío, sin él o insistiendo hacia dentro, y a los dos lados. Se sostiene, no
/// acaba en trompo ni vuelca, y al soltar el volante o el gas se endereza.
#[test]
fn a_drift_holds_with_throttle_and_recovers() {
    for (name, steer) in [("volante suelto", 0.0), ("hacia dentro", 1.0)] {
        for side in [1.0f32, -1.0] {
            let mut app = rolling(4.0);
            println!("== {name} {side}");
            trace(&mut app, 0.4, |_| VehicleIntent { throttle: 1.0, steer: side, handbrake: true, ..default() });
            let held = trace(&mut app, 1.8, |_| VehicleIntent { throttle: 1.0, steer: side * steer, ..default() });
            let peak = held.iter().map(|s| s.1.abs()).fold(0.0, f32::max);
            let long = held.iter().filter(|s| s.1.abs() > 12.0).count() as f64 / HZ;
            // Girando se mantiene cruzado; con el volante suelto agarra enseguida.
            let right = if steer > 0.0 { long > 1.2 } else { long < 1.0 };
            assert!(right && peak < 70.0, "{name} {side}: derrape de {long:.1} s, ángulo máximo {peak:.0}°");
            assert!(held.iter().all(|s| s.3 > 0.9), "{name}: sin volcar");
            let after = trace(&mut app, 2.0, |_| VehicleIntent::default());
            assert!(after.last().unwrap().1.abs() < 5.0, "{name} {side}: se endereza: {:.1}°", after.last().unwrap().1);
        }
    }
}

/// A fondo en curva sin freno de mano: gira y no se cruza solo.
#[test]
fn full_throttle_cornering_is_stable() {
    let mut app = rolling(5.0);
    let s = trace(&mut app, 2.5, |_| VehicleIntent { throttle: 1.0, steer: 1.0, ..default() });
    assert!(s.iter().all(|s| s.1.abs() < 15.0 && s.3 > 0.95), "ángulo máximo {:.1}", s.iter().map(|s| s.1.abs()).fold(0.0, f32::max));
    assert!(s.last().unwrap().2 > 0.35, "gira: {} rad/s", s.last().unwrap().2);
}

/// De morro contra un muro: no rebota ni se da la vuelta, y con gas y volante sale.
#[test]
fn a_wall_neither_bounces_nor_spins_the_car() {
    let mut app = app();
    drive(&mut app, VehicleIntent::default(), 2.0);
    let wall = Transform::from_xyz(50.0, 3.0, 0.0).with_rotation(Quat::from_rotation_y(0.35));
    app.world_mut().spawn((RigidBody::Static, Collider::cuboid(1.0, 6.0, 60.0), wall));
    let (_, v, _) = drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 3.0);
    assert!(v.length() > 12.0, "llega lanzado: {v}");
    let mut back = 0.0f32;
    for _ in 0..90 {
        let (t, v, _) = drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 1.01 / HZ);
        back = back.min(v.x);
        assert!(heading(&t).abs().to_degrees() < 75.0, "no se da la vuelta: {:.0}°", heading(&t).to_degrees());
    }
    assert!(back > -1.5, "no rebota: {back}");
    let (t0, _, _) = drive(&mut app, VehicleIntent::default(), 0.1);
    let side = -heading(&t0).signum();
    let (t, v, _) = drive(&mut app, VehicleIntent { throttle: 1.0, steer: if side == 0.0 { 1.0 } else { side }, ..default() }, 3.0);
    assert!(v.length() > 2.0, "se despega: {v} rumbo {:.0}°", heading(&t).to_degrees());
}

/// Un salto cae sobre las ruedas y sin balanceo.
#[test]
fn jumps_land_on_the_wheels() {
    let mut app = rolling(3.0);
    let w = app.world_mut();
    let (mut v, mut a) = w.query_filtered::<(&mut LinearVelocity, &mut AngularVelocity), With<Vehicle>>().single_mut(w).unwrap();
    v.0.y = 9.0;
    a.0 = Vec3::new(1.2, 0.0, 1.0);
    let (t, _, g) = drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 4.0);
    assert!((t.rotation * Vec3::Y).y > 0.98 && g == [true; 4], "{:?} {g:?}", t.rotation * Vec3::Y);
}

const STREET: [VehicleSpec; 5] = [VehicleSpec::COMPACT, VehicleSpec::SEDAN, VehicleSpec::SUV, VehicleSpec::TAXI, VehicleSpec::SPORT];

fn app_with(spec: VehicleSpec) -> App {
    let mut app = app();
    app.update();
    let w = app.world_mut();
    let e = w.query_filtered::<Entity, With<Vehicle>>().single(w).unwrap();
    w.entity_mut(e).insert((spec, Mass(spec.mass_kg), CenterOfMass(Vec3::Y * spec.mass_y_m)));
    drive(&mut app, VehicleIntent::default(), 2.0);
    app
}

/// Segundos de 0 a 100 km/h (o los que se le den).
fn to_100(app: &mut App, intent: VehicleIntent, limit: f64) -> f64 {
    trace(app, limit, |_| intent).iter().position(|s| s.0 > 100.0 / 3.6).map_or(limit, |i| i as f64 / HZ)
}

/// Cada coche de la calle derrapa, no vuelca y se endereza; el deportivo es el
/// más rápido y el todoterreno el más lento.
#[test]
fn every_street_car_drifts_and_has_its_own_pace() {
    let mut pace = Vec::new();
    for spec in STREET {
        let mut app = app_with(spec);
        pace.push(to_100(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 15.0));
        println!("== {} 0-100 en {:.1} s", spec.name, pace.last().unwrap());
        let mut app = app_with(spec);
        drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 4.0);
        trace(&mut app, 0.4, |_| VehicleIntent { throttle: 1.0, steer: 1.0, handbrake: true, ..default() });
        let held = trace(&mut app, 1.8, |_| VehicleIntent { throttle: 1.0, steer: 1.0, ..default() });
        let peak = held.iter().map(|s| s.1.abs()).fold(0.0, f32::max);
        let long = held.iter().filter(|s| s.1.abs() > 12.0).count() as f64 / HZ;
        println!("   derrape {long:.1} s, hasta {peak:.0}°");
        assert!(long > 0.5 && peak < 75.0, "{}: {long:.1} s, {peak:.0}°", spec.name);
        assert!(held.iter().all(|s| s.3 > 0.85), "{} vuelca", spec.name);
        let after = trace(&mut app, 2.0, |_| VehicleIntent::default());
        assert!(after.last().unwrap().1.abs() < 5.0, "{} no se endereza", spec.name);
        // Volantazos a fondo y con nitro, a los dos lados: no vuelca.
        let mut app = app_with(spec);
        drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 3.0);
        for steer in [1.0, -1.0, 1.0] {
            let s = trace(&mut app, 0.8, |_| VehicleIntent { throttle: 1.0, steer, nitro: true, slow: steer < 0.0, ..default() });
            assert!(s.iter().all(|s| s.3 > 0.8), "{} vuelca con nitro", spec.name);
        }
    }
    assert!(pace[4] < pace[1] && pace[1] < pace[2], "{pace:?}");
}

/// El nitro y la salida perfecta se notan; soltar el freno pasado de vueltas, no.
#[test]
fn nitro_and_a_perfect_launch_are_faster() {
    let gas = VehicleIntent { throttle: 1.0, ..default() };
    let plain = to_100(&mut app_with(VehicleSpec::SEDAN), gas, 15.0);
    let nitro = to_100(&mut app_with(VehicleSpec::SEDAN), VehicleIntent { nitro: true, ..gas }, 15.0);
    let launch = |hold: f64| {
        let mut app = app_with(VehicleSpec::SEDAN);
        let (t, v, _) = drive(&mut app, VehicleIntent { handbrake: true, ..gas }, hold);
        assert!(v.length() < 0.3 && t.translation.x.abs() < 0.5, "parado mientras sube de vueltas");
        to_100(&mut app, gas, 15.0)
    };
    let (perfect, late) = (launch(1.2), launch(2.2));
    println!("== normal {plain:.2} s, nitro {nitro:.2}, salida perfecta {perfect:.2}, pasada {late:.2}");
    assert!(nitro < plain - 0.7 && perfect < plain - 0.2 && late > perfect + 0.15);
}

/// Llega a `kmh`, dobla 80° a la izquierda con `mando` y sale con gas.
/// Devuelve (m que se come hacia delante, s, km/h a la salida, giro final en grados).
fn corner(spec: VehicleSpec, kmh: f32, mando: VehicleIntent) -> (f32, f64, f32, f32) {
    corner_with(HandlingStyle::City, spec, kmh, mando)
}

fn corner_with(style: HandlingStyle, spec: VehicleSpec, kmh: f32, mando: VehicleIntent) -> (f32, f64, f32, f32) {
    let trail = std::env::var_os("OC_TRACE").is_some();
    let mut app = app_with(spec);
    app.insert_resource(style);
    let gas = VehicleIntent { throttle: 1.0, ..default() };
    let mut now = drive(&mut app, gas, 1.0 / HZ);
    for _ in 0..1200 {
        if now.1.length() * 3.6 >= kmh {
            break;
        }
        now = drive(&mut app, gas, 1.0 / HZ);
    }
    let (x0, h0) = (now.0.translation.x, heading(&now.0));
    // Izquierda: el rumbo baja.
    let turned = |t: &Transform| (h0 - heading(t)).to_degrees().rem_euclid(360.0);
    let (mut far, mut s) = (0.0f32, 0.0);
    while !(80.0..270.0).contains(&turned(&now.0)) && s < 8.0 {
        now = drive(&mut app, mando, 1.0 / HZ);
        far = far.max(now.0.translation.x - x0);
        s += 1.0 / HZ;
    }
    for _ in 0..(1.2 * HZ) as u32 {
        now = drive(&mut app, gas, 1.0 / HZ);
        far = far.max(now.0.translation.x - x0);
    }
    assert!((now.0.rotation * Vec3::Y).y > 0.85, "{} vuelca a {kmh}", spec.name);
    if trail {
        println!("   rumbo del coche {:.0}°, de la marcha {:.0}°", turned(&now.0), (-now.1.z).atan2(now.1.x).to_degrees());
    }
    (far, s, now.1.length() * 3.6, turned(&now.0))
}

/// Las esquinas de la ciudad: con volante y freno (o freno de mano) el coche se
/// cruza y sale con velocidad, sin abrirse hasta el edificio de enfrente.
#[test]
fn street_corners_can_be_taken_fast() {
    let w = VehicleIntent { throttle: 1.0, steer: 1.0, ..default() };
    let s = VehicleIntent { throttle: -1.0, steer: 1.0, ..default() };
    let hand = VehicleIntent { throttle: 1.0, steer: 1.0, handbrake: true, ..default() };
    for spec in STREET {
        for (name, kmh, m) in [("gas", 50.0, w), ("gas", 80.0, w), ("freno", 80.0, s), ("freno", 110.0, s), ("mano", 60.0, hand), ("mano", 80.0, hand)] {
            let (far, t, out, turned) = corner(spec, kmh, m);
            println!("== {:<12} {name:<6} {kmh:>4}: {far:5.1} m, {t:.2} s, sale a {out:3.0}, gira {turned:3.0}°", spec.name);
            // Del centro de la calle al edificio de enfrente hay unos 18 m en el cruce.
            let (room, keep) = match name {
                "freno" if kmh < 100.0 => (18.0, 0.55),
                "freno" => (35.0, 0.55),
                "mano" if kmh < 70.0 => (18.0, 0.6),
                "mano" => (28.0, 0.6),
                _ if kmh < 60.0 => (18.0, 1.0),
                _ => (34.0, 1.0),
            };
            assert!(far < room && out > kmh * keep && turned < 150.0, "{} {name} {kmh}: {far:.1} m, sale a {out:.0}, gira {turned:.0}°", spec.name);
        }
    }
}

/// Maniobra del vídeo del 2026-12-23 18-43: llega a `kmh`, cruza el coche durante `cross_s` con
/// `entry` y sale con `exit`. Devuelve por fotograma de la salida (s, km/h, giro del morro, giro
/// de la marcha), en grados, y los m comidos hacia delante.
fn slide_and_go(spec: VehicleSpec, kmh: f32, entry: VehicleIntent, cross_s: f64, exit: VehicleIntent) -> (Vec<(f32, f32, f32, f32)>, f32) {
    let mut app = app_with(spec);
    let gas = VehicleIntent { throttle: 1.0, ..default() };
    let mut now = drive(&mut app, gas, 1.0 / HZ);
    while now.1.length() * 3.6 < kmh {
        now = drive(&mut app, gas, 1.0 / HZ);
    }
    let x0 = now.0.translation.x;
    let mut far = 0.0f32;
    let mut out = Vec::new();
    let steps = (cross_s * HZ) as usize;
    for i in 0..steps + (3.0 * HZ) as usize {
        now = drive(&mut app, if i < steps { entry } else { exit }, 1.0 / HZ);
        far = far.max(now.0.translation.x - x0);
        if i >= steps {
            let left = |x: f32, z: f32| (-z).atan2(x).to_degrees().rem_euclid(360.0);
            let f = now.0.rotation * Vec3::NEG_Z;
            out.push(((i - steps) as f32 / HZ as f32, now.1.length() * 3.6, left(f.x, f.z), left(now.1.x, now.1.z)));
        }
    }
    (out, far)
}

/// Al soltar el freno y dar gas, el coche deja de resbalar y sale hacia donde apunta.
#[test]
fn the_car_bites_and_goes_where_it_points() {
    let hand = VehicleIntent { throttle: 1.0, steer: 1.0, handbrake: true, ..default() };
    let foot = VehicleIntent { throttle: -1.0, steer: 1.0, ..default() };
    let gas = VehicleIntent { throttle: 1.0, ..default() };
    let nitro = VehicleIntent { nitro: true, ..gas };
    let turning = VehicleIntent { steer: 1.0, ..gas };
    for spec in [VehicleSpec::SUV, VehicleSpec::SEDAN, VehicleSpec::SPORT] {
        for (name, kmh, entry, exit) in [("mano y gas", 100.0, hand, gas), ("mano y nitro", 100.0, hand, nitro), ("freno y nitro", 100.0, foot, nitro), ("mano, gas y volante", 100.0, hand, turning), ("mano y nitro", 140.0, hand, nitro), ("mano fija girando", 120.0, hand, hand), ("mano fija sin girar", 120.0, hand, VehicleIntent { steer: 0.0, ..hand }), ("freno fijo girando", 120.0, foot, foot)] {
            let (run, far) = slide_and_go(spec, kmh, entry, 0.7, exit);
            let gap = |r: &(f32, f32, f32, f32)| ((r.2 - r.3 + 540.0) % 360.0 - 180.0).abs();
            let bite = run.iter().find(|r| gap(r) < 8.0).map_or(9.9, |r| r.0);
            let line: Vec<String> = run.iter().step_by(18).take(7).map(|r| format!("{:3.0}/{:3.0}°@{:3.0}", r.2, r.3, r.1)).collect();
            let (_, end, ..) = *run.last().unwrap();
            println!("== {:<11} {name:<20}{kmh:4.0}: agarra en {bite:.2} s, avanza {far:3.0} m | {}", spec.name, line.join("  "));
            match name {
                "mano y gas" => assert!(bite < 1.1 && far < 32.0 && end > 85.0, "{} {name}: {bite:.2} s, {far:.0} m", spec.name),
                "mano y nitro" if kmh < 120.0 => assert!(bite < 0.8 && far < 30.0 && end > 105.0, "{} {name}: {bite:.2} s, {far:.0} m", spec.name),
                "mano y nitro" => assert!(bite < 1.0 && far < 65.0, "{} {name}: {bite:.2} s, {far:.0} m", spec.name),
                "freno y nitro" => assert!(bite < 0.5 && end > 105.0, "{} {name}: {bite:.2} s", spec.name),
                // El freno de mano sin girar para el coche en vez de dejarlo patinando de lado.
                "mano fija sin girar" => assert!(far < 52.0 && end < 45.0, "{} {name}: {far:.0} m, {end:.0} km/h", spec.name),
                _ => {}
            }
        }
    }
}

fn classic(mut app: App) -> App {
    app.insert_resource(HandlingStyle::Classic);
    app
}

/// Conducción clásica (tecla G): cruzado con el freno de mano, gas y algo de
/// contravolante sostienen el derrape sin trompo; en la de ciudad se corta antes.
#[test]
fn classic_throttle_and_countersteer_sustain_the_drift() {
    let gas = VehicleIntent { throttle: 1.0, ..default() };
    for spec in STREET {
        let slide = |mut app: App, steer: f32| {
            drive(&mut app, gas, 4.0);
            trace(&mut app, 0.8, |_| VehicleIntent { steer: 1.0, handbrake: true, ..gas });
            let s = trace(&mut app, 4.0, |_| VehicleIntent { steer, ..gas });
            let long = s.iter().filter(|s| s.1.abs() > 12.0).count() as f64 / HZ;
            let peak = s.iter().map(|s| s.1.abs()).fold(0.0, f32::max);
            assert!(s.iter().all(|s| s.3 > 0.9), "{} vuelca", spec.name);
            let after = trace(&mut app, 2.5, |_| VehicleIntent::default()).last().unwrap().1;
            assert!(after.abs() < 5.0, "{} no se endereza: {after:.0}°", spec.name);
            (long, peak)
        };
        let (city, held, free) = (slide(app_with(spec), 0.0), slide(classic(app_with(spec)), -0.4), slide(classic(app_with(spec)), 0.0));
        println!("== {:<12} solo gas: ciudad {:.1} s, clásica {:.1} s y {:.0}° | con contravolante {:.1} s y {:.0}°", spec.name, city.0, free.0, free.1, held.0, held.1);
        assert!(held.0 > 3.0 && held.1 < 60.0, "{}: {held:?}", spec.name);
        // Sin tocar el volante sale solo; de tracción trasera, tras cruzarse un rato.
        assert!(free.1 < 60.0 && (spec.rear_drive < 1.0 || free.0 > city.0), "{}: {free:?} {city:?}", spec.name);
    }
}

/// Vídeo del 2026-12-23 22-20: en la clásica cada derrape acababa casi parado (de 148 a
/// 14 km/h). Con gas tiene que conservar buena parte y volver a ganar velocidad.
#[test]
fn classic_drift_keeps_its_speed() {
    for spec in STREET {
        for (hold, keep) in [(0.4, 0.6), (0.8, 0.55), (2.0, 0.4)] {
            let mut app = classic(app_with(spec));
            let gas = VehicleIntent { throttle: 1.0, ..default() };
            let start = (0..400).map(|_| trace(&mut app, 0.05, |_| gas)[2].0 * 3.6).find(|v| *v > 110.0).unwrap();
            let h0 = heading(&drive(&mut app, gas, 0.02).0);
            let mut s = trace(&mut app, hold, |_| VehicleIntent { steer: 1.0, handbrake: true, ..gas });
            // Al soltar freno de mano y volante, el gas lo saca de la curva.
            s.extend(trace(&mut app, 4.0, |_| gas));
            let slide = s.iter().filter(|s| s.1.abs() > 12.0).count() as f64 / HZ;
            let turned = (heading(&drive(&mut app, gas, 0.02).0) - h0).to_degrees();
            let (low, end) = (s.iter().map(|s| s.0 * 3.6).fold(f32::MAX, f32::min), s.last().unwrap().0 * 3.6);
            let peak = s.iter().map(|s| s.1.abs()).fold(0.0, f32::max);
            println!("== {:<12} mano {hold} s: de {start:.0} baja a {low:.0} y a los 4 s va a {end:.0} km/h; {peak:.0}° de ángulo, {slide:.1} s cruzado, gira {turned:.0}°", spec.name);
            assert!(end > low + 15.0 || slide < 0.1, "{} {hold}: no recupera, {low:.0} a {end:.0}", spec.name);
            assert!(low > start * keep, "{} {hold}: {low:.0} de {start:.0}", spec.name);
            assert!(peak < 75.0 && s.iter().all(|s| s.3 > 0.9), "{} {hold}: {peak:.0}°", spec.name);
        }
    }
}

/// Clásica: sin ayuda hay que levantar el pie para doblar una esquina, el nitro
/// empuja por las ruedas y nadie vuelca dando volantazos, tampoco en cámara lenta.
#[test]
fn classic_corners_nitro_and_swerves() {
    let gas = VehicleIntent { throttle: 1.0, ..default() };
    for spec in STREET {
        let turn = |style, kmh, throttle| corner_with(style, spec, kmh, VehicleIntent { throttle, steer: 1.0, ..default() }).0;
        let (lifting, flat_out, city) = (turn(HandlingStyle::Classic, 50.0, 0.0), turn(HandlingStyle::Classic, 50.0, 1.0), turn(HandlingStyle::City, 50.0, 1.0));
        let plain = to_100(&mut classic(app_with(spec)), gas, 15.0);
        let nitro = to_100(&mut classic(app_with(spec)), VehicleIntent { nitro: true, ..gas }, 15.0);
        println!("== {:<12} esquina a 50: {lifting:.0} m sin gas, {flat_out:.0} m con gas ({city:.0} m en la de ciudad) | 0-100 {plain:.1} s, con nitro {nitro:.1}", spec.name);
        assert!(lifting < 16.0 && flat_out > lifting + 3.0 && flat_out > city, "{}", spec.name);
        assert!(nitro < plain - 0.7, "{}: {nitro:.1} {plain:.1}", spec.name);
        for slow in [false, true] {
            let mut app = classic(app_with(spec));
            drive(&mut app, gas, 3.0);
            for steer in [1.0, -1.0, 1.0, -1.0] {
                let s = trace(&mut app, 0.8, |_| VehicleIntent { steer, nitro: true, slow, ..gas });
                assert!(s.iter().all(|s| s.3 > 0.9), "{} vuelca, cámara lenta {slow}", spec.name);
            }
        }
    }
}

/// Camiones y patinetes: se quedan a su altura, llegan a su velocidad, giran a tope sin volcar y frenan.
#[test]
fn trucks_and_scooters_stay_upright() {
    let truck = |x, y, z| VehicleSpec::TRUCK.fitted(Vec3::new(x, y, z));
    let scooter = |x, z, kmh: f32| VehicleSpec { max_speed_ms: kmh / 3.6, ..VehicleSpec::SCOOTER.fitted(Vec3::new(x, 1.1, z)) };
    // (vehículo, hueco para girar en grados cada dos segundos)
    let all = [
        ("corto", truck(2.0, 2.3, 5.2), 25.0),
        ("alto", truck(2.55, 4.0, 9.2), 14.0),
        ("largo", truck(2.55, 3.8, 11.2), 10.0),
        ("patinete", scooter(0.43, 1.0, 25.0), 60.0),
        ("de gasolina", scooter(0.5, 1.2, 48.0), 45.0),
        ("hoverboard", scooter(0.64, 0.25, 14.0), 45.0),
        ("monorrueda", scooter(1.59, 3.5, 60.0), 30.0),
    ];
    for (name, spec, turns) in all {
        // Con su caja entera, no solo su peso y sus ruedas.
        let mut app = app();
        app.update();
        let w = app.world_mut();
        let e = w.query_filtered::<Entity, With<Vehicle>>().single(w).unwrap();
        w.entity_mut(e).insert((spec.body(), Transform::from_xyz(0.0, spec.rest_y_m + 0.1, 0.0)));
        let (t, v, g) = drive(&mut app, VehicleIntent::default(), 5.0);
        assert!(g == [true; 4] && v.length() < 0.05, "{name}: en reposo {v}, {g:?}");
        assert!((t.translation.y - spec.rest_y_m).abs() < 0.08, "{name}: altura {} y es {}", t.translation.y, spec.rest_y_m);
        let (t, v, _) = drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 12.0);
        let speed = v.dot(t.rotation * Vec3::NEG_Z);
        assert!(speed > spec.max_speed_ms * 0.6 && speed < spec.max_speed_ms * 1.05, "{name}: {speed} m/s de {}", spec.max_speed_ms);
        let mut last = heading(&t);
        let mut turned = 0.0;
        for i in 0..40 {
            // Volantazos a fondo a un lado y a otro.
            let steer = if i < 20 { 1.0 } else { -1.0 };
            let (t, _, _) = drive(&mut app, VehicleIntent { throttle: 0.6, steer, ..default() }, 0.1);
            assert!((t.rotation * Vec3::Y).y > 0.93, "{name}: se vuelca, {}", (t.rotation * Vec3::Y).y);
            let h = heading(&t);
            if i < 20 {
                turned += (h - last + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            }
            last = h;
        }
        assert!(turned.abs().to_degrees() > turns, "{name}: solo gira {}°", turned.to_degrees());
        let (t, v, _) = drive(&mut app, VehicleIntent { brake: true, ..default() }, 5.0);
        assert!(v.length() < 0.3 && (t.rotation * Vec3::Y).y > 0.99, "{name}: frena, {v}");
    }
}

/// Los ajustes de `conduccion.toml` se notan al conducir: otra altura, más freno y más punta de aceleración.
#[test]
fn tuning_changes_how_a_car_drives() {
    let tuning = |text: &str| {
        let (t, notes) = city_proto::tuning::Tuning::parse(text);
        assert!(notes.is_empty(), "{notes:?}");
        city_physics::tuning::tuned(VehicleSpec::SEDAN, &t)
    };
    // Altura en reposo, velocidad tras 3 s de gas y metros de frenada.
    let measure = |spec: VehicleSpec| {
        let mut app = app();
        app.update();
        let w = app.world_mut();
        let e = w.query_filtered::<Entity, With<Vehicle>>().single(w).unwrap();
        w.entity_mut(e).insert((spec.body(), Transform::from_xyz(0.0, spec.rest_y_m + 0.1, 0.0)));
        let (t, v, g) = drive(&mut app, VehicleIntent::default(), 4.0);
        assert!(g == [true; 4] && v.length() < 0.05, "en reposo {v}, {g:?}");
        assert!((t.translation.y - spec.rest_y_m).abs() < 0.08, "altura {} y es {}", t.translation.y, spec.rest_y_m);
        let rest = t.translation.y;
        let (from, v, _) = drive(&mut app, VehicleIntent { throttle: 1.0, ..default() }, 3.0);
        let (to, _, _) = drive(&mut app, VehicleIntent { brake: true, ..default() }, 5.0);
        // La frenada, como si las dos fueran desde 20 m/s.
        (rest, v.length(), from.translation.distance(to.translation) * (20.0 / v.length()).powi(2))
    };
    let stock = measure(tuning(""));
    let own = measure(tuning("suspension_largo = 0.5\nempuje = 14\nagarre = 2.6\nfreno = 22\nmasa_kg = 900\n"));
    println!("berlina {stock:?}, ajustada {own:?}");
    assert!((own.0 - stock.0 - 0.2).abs() < 0.04, "más alta: {own:?} y {stock:?}");
    assert!(own.1 > stock.1 * 1.2, "acelera más: {own:?} y {stock:?}");
    assert!(own.2 < stock.2 * 0.75, "frena antes: {own:?} y {stock:?}");
}
