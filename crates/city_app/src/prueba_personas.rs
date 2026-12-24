//! `OC_PRUEBA=personas`: comprueba qué le pasa a la gente cuando se le hace
//! daño, por el mismo camino que al jugar (cámara al hombro, apuntar y clic;
//! coche conducido). Deja el resultado en `logs/personas.txt`.

use crate::driving::{steal_car, KnockedDown};
use crate::hud::PlayerHealth;
use crate::pedestrian::{Pedestrian, HALF_HEIGHT};
use crate::player::{CameraMode, Driving, MainCamera};
use crate::rocketbox::RocketboxPed;
use crate::traffic::{AiCar, Traffic};
use crate::weapon::{Ammo, GripState, WeaponKind};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::Vehicle;
use city_render::breakable::Vida;
use city_stream::Debris;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug)]
enum Caso {
    /// Arma, distancia (m), disparos como mucho.
    Tiro(WeaponKind, f32, u32),
    /// Igual, con la persona ya en el suelo.
    TiroTumbado(WeaponKind, f32, u32),
    /// Velocidad del coche (m/s), conducido o no.
    Coche(f32, bool),
    /// Lado del cascote (m) que cae desde 4 m.
    Cascote(f32),
    /// Lo mismo sobre el jugador, que sí tiene cuerpo físico.
    CascoteJugador(f32),
}

const CASOS: &[Caso] = &[
    Caso::Tiro(WeaponKind::Rifle, 5.0, 6),
    Caso::Tiro(WeaponKind::Rifle, 12.0, 6),
    Caso::Tiro(WeaponKind::Rifle, 25.0, 6),
    Caso::Tiro(WeaponKind::Pistol, 5.0, 6),
    Caso::Tiro(WeaponKind::Pistol, 12.0, 6),
    Caso::TiroTumbado(WeaponKind::Rifle, 8.0, 6),
    Caso::Tiro(WeaponKind::Launcher, 14.0, 3),
    Caso::Coche(4.0, true),
    Caso::Coche(9.0, true),
    Caso::Coche(15.0, true),
    Caso::Coche(12.0, false),
    Caso::Cascote(0.25),
    Caso::Cascote(0.7),
    Caso::CascoteJugador(0.5),
    Caso::CascoteJugador(0.3),
    Caso::CascoteJugador(0.7),
];

struct EnCurso {
    objetivo: Entity,
    crowd: bool,
    vida0: f32,
    fase: u8,
    t: f32,
    disparos: u32,
    coche: Option<Entity>,
    dir: Vec3,
    /// Lo más cerca que ha pasado el coche (m) y su velocidad ahí.
    cerca: (f32, f32),
    antes: Vec3,
}

#[derive(Resource, Default)]
pub struct Personas {
    turno: usize,
    caso: Option<EnCurso>,
    usados: HashSet<Entity>,
    texto: String,
}

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "personas"))
}

type Gente<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Transform, Option<&'static Vida>, Option<&'static Pedestrian>, Has<KnockedDown>, Has<RocketboxPed>),
    (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<PlayerCharacter>, Without<MainCamera>, Without<AiCar>),
>;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut r: ResMut<Personas>,
    mut salud: ResMut<PlayerHealth>,
    mut modo: ResMut<CameraMode>,
    mut driving: ResMut<Driving>,
    (mut grip, mut ammo): (ResMut<GripState>, ResMut<Ammo>),
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut cam: Query<(&mut MainCamera, &Transform), (Without<PlayerCharacter>, Without<AiCar>)>,
    mut jugador: Query<(Entity, &mut Transform), (With<PlayerCharacter>, Without<AiCar>)>,
    gente: Gente,
    coches: Query<(Entity, &Transform, &AiCar)>,
    fisicos: Query<&Transform, (With<Vehicle>, Without<PlayerCharacter>)>,
    mut traffic: ResMut<Traffic>,
    spatial: SpatialQuery,
    mut salir: MessageWriter<AppExit>,
) {
    if real.elapsed_secs_f64() < 12.0 {
        return;
    }
    let r = &mut *r;
    let ahora = time.elapsed_secs();
    let Ok((yo, mut yo_t)) = jugador.single_mut() else { return };
    // `OC_PRUEBA_CASOS=0-6`: solo esos, para repartir la prueba en dos.
    let rango = std::env::var("OC_PRUEBA_CASOS").ok();
    let (ini, ultimo) = rango.as_deref().and_then(|v| v.split_once('-')).map_or((0, CASOS.len() - 1), |(a, b)| (a.parse().unwrap(), b.parse().unwrap()));
    r.turno = r.turno.max(ini);
    let Some(&caso) = CASOS.get(r.turno).filter(|_| r.turno <= ultimo) else {
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/personas.txt", &r.texto);
        info!("\n{}", r.texto);
        salir.write(AppExit::Success);
        return;
    };
    let pecho = |t: &Transform, crowd: bool| {
        let pies = if crowd { 0.0 } else { HALF_HEIGHT };
        t.translation + t.rotation * Vec3::Y * (1.15 - pies) * t.scale.y
    };
    if r.caso.is_none() {
        (salud.hp, salud.armor) = (100.0, 0.0);
        *modo = CameraMode::ThirdPerson;
        let quiere_crowd = r.turno % 2 == 0;
        let centro = Vec3::new(388.0, 0.0, 205.0);
        let mut mejores: Vec<_> = gente
            .iter()
            .filter(|(e, _, v, p, kd, _)| {
                !r.usados.contains(e) && !*kd && v.is_some_and(|v| v.hp >= 100.0) && p.is_none_or(|p| p.placed)
            })
            .map(|(e, t, v, _, _, c)| ((c != quiere_crowd) as u8 as f32 * 600.0 + t.translation.distance(centro), e, *t, v.unwrap().hp, c))
            .collect();
        mejores.sort_by(|a, b| a.0.total_cmp(&b.0));
        let d = match caso {
            Caso::Tiro(_, d, _) | Caso::TiroTumbado(_, d, _) => d,
            Caso::Coche(..) => 14.0,
            _ => 9.0,
        };
        // Alguien con sitio libre alrededor para ponerse a esa distancia.
        let sitio = mejores.iter().find_map(|(_, e, t, hp, c)| {
            (0..16).find_map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 16.0;
                let dir = Vec3::new(a.cos(), 0.0, a.sin());
                let desde = pecho(t, *c);
                let libre = [0.0f32, -0.7, 0.7].iter().all(|l| {
                    let o = desde + dir.cross(Vec3::Y) * *l;
                    spatial.cast_ray(o, Dir3::new(dir).unwrap(), d + 3.5, true, &SpatialQueryFilter::from_excluded_entities([yo])).is_none()
                });
                libre.then_some((*e, *hp, *c, dir))
            })
        });
        let Some((e, hp, crowd, dir)) = sitio else {
            r.texto += &format!("{caso:?}: nadie con sitio libre\n");
            r.turno += 1;
            return;
        };
        r.usados.insert(e);
        commands.queue(move |w: &mut World| info!("PERSONAS {caso:?}: {:?}, policía {}", w.get::<Name>(e), w.get::<crate::police::Police>(e).is_some()));
        r.caso = Some(EnCurso { objetivo: e, crowd, vida0: hp, fase: 0, t: ahora, disparos: 0, coche: None, dir, cerca: (99.0, 0.0), antes: Vec3::ZERO });
    }
    let c = r.caso.as_mut().unwrap();
    let Ok((_, t, vida, _, tumbado, _)) = gente.get(c.objetivo) else {
        r.texto += &format!("{caso:?}: la persona ya no existe\n");
        r.turno += 1;
        r.caso = None;
        return;
    };
    let hp = vida.map_or(100.0, |v| v.hp);
    let blanco = pecho(t, c.crowd);
    // La cámara mira al blanco.
    if let Ok((mut mc, ct)) = cam.single_mut() {
        let d = blanco - ct.translation;
        mc.yaw = (-d.x).atan2(-d.z);
        mc.pitch = d.y.atan2(d.with_y(0.0).length());
    }
    let mut fin: Option<String> = None;
    let suelo = blanco.with_y(0.0);
    match caso {
        Caso::Tiro(arma, d, max) | Caso::TiroTumbado(arma, d, max) => {
            grip.kind = arma;
            *ammo = Ammo::default();
            if !mouse.pressed(MouseButton::Right) {
                mouse.press(MouseButton::Right);
            }
            match c.fase {
                0 => {
                    yo_t.translation = (suelo + c.dir * d).with_y(1.05);
                    if matches!(caso, Caso::TiroTumbado(..)) {
                        commands.entity(c.objetivo).insert(KnockedDown::thrown(t, Vec3::Y * 0.5, c.crowd));
                    }
                    c.fase = 1;
                    c.t = ahora;
                }
                1 if ahora - c.t > 1.1 => {
                    mouse.release(MouseButton::Left);
                    if hp <= 0.0 || c.disparos >= max {
                        c.fase = 2;
                    } else {
                        mouse.press(MouseButton::Left);
                        c.disparos += 1;
                    }
                    c.t = ahora - if arma == WeaponKind::Launcher { 0.0 } else { 0.6 };
                }
                2 if ahora - c.t > 1.4 => {
                    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
                    let _ = std::fs::create_dir_all("logs");
                    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/persona-{}.png", r.turno)));
                    c.fase = 3;
                    c.t = ahora;
                }
                3 if ahora - c.t > 0.5 => {
                    mouse.release(MouseButton::Right);
                    fin = Some(format!("{} disparos", c.disparos));
                }
                _ => {}
            }
        }
        Caso::Coche(v, conducido) => match c.fase {
            0 => {
                yo_t.translation = (suelo + c.dir.cross(Vec3::Y) * 12.0).with_y(1.05);
                let Some((e, ct, ai)) = coches.iter().filter(|x| x.2.stealable).min_by(|a, b| a.1.translation.distance(suelo).total_cmp(&b.1.translation.distance(suelo))) else {
                    return;
                };
                steal_car(&mut commands, &mut traffic, e, ai.sim, ai.id, ct, city_physics::vehicle::VehicleSpec::CAR, f32::INFINITY);
                c.coche = Some(e);
                if conducido {
                    driving.0 = Some(e);
                }
                c.fase = 1;
                c.t = ahora;
            }
            1 if ahora - c.t > 0.1 => {
                let q = Quat::from_rotation_arc(Vec3::NEG_Z, -c.dir);
                let p = (suelo + c.dir * 11.0).with_y(0.85);
                commands.entity(c.coche.unwrap()).insert((Position(p), Rotation(q), Transform::from_translation(p).with_rotation(q)));
                c.fase = 2;
                c.t = ahora;
            }
            2 => {
                if let Ok(p) = fisicos.get(c.coche.unwrap()) && !tumbado {
                    let d = p.translation.distance(suelo.with_y(p.translation.y));
                    if d < c.cerca.0 {
                        c.cerca = (d, p.translation.distance(c.antes) / time.delta_secs().max(1e-3));
                    }
                    c.antes = p.translation;
                    let hacia = (suelo - p.translation).with_y(0.0).normalize_or(Vec3::X);
                    commands.entity(c.coche.unwrap()).insert((LinearVelocity(hacia * v), Rotation(Quat::from_rotation_arc(Vec3::NEG_Z, hacia))));
                }
                if tumbado || ahora - c.t > 6.0 {
                    c.fase = 3;
                    c.t = ahora;
                }
            }
            3 if ahora - c.t > 1.5 => {
                driving.0 = None;
                commands.entity(c.coche.unwrap()).despawn();
                fin = Some(format!("el coche pasó a {:.1} m del centro, a {:.1} m/s", c.cerca.0, c.cerca.1));
            }
            _ => {}
        },
        Caso::Cascote(lado) | Caso::CascoteJugador(lado) => {
            let a_mi = matches!(caso, Caso::CascoteJugador(_));
            match c.fase {
                0 => {
                    yo_t.translation = (suelo + c.dir * 9.0).with_y(1.05);
                    c.fase = 1;
                    c.t = ahora;
                }
                1 if ahora - c.t > 0.5 => {
                    let sobre = if a_mi { yo_t.translation } else { blanco };
                    let size = Vec3::splat(lado);
                    commands.spawn((
                        Name::new("debris"),
                        Debris { size: size.to_array(), parcel: city_types::ParcelId(u64::MAX), node: city_types::StructuralNodeId(0), color: [0.6; 3], seed: 7 },
                        Transform::from_translation(sobre.with_y(4.0)),
                        Visibility::default(),
                        RigidBody::Dynamic,
                        Collider::cuboid(lado, lado, lado),
                        LinearVelocity(Vec3::NEG_Y * 9.0),
                    ));
                    c.fase = 2;
                    c.t = ahora;
                }
                2 if ahora - c.t > 1.5 => {
                    fin = Some(if a_mi { format!("jugador en {:.1} con vida {:.0}", yo_t.translation, salud.hp) } else { String::new() });
                }
                _ => {}
            }
        }
    }
    let _ = yo;
    if let Some(extra) = fin {
        let que = if hp <= 0.0 { "MUERTO" } else if tumbado { "tumbado" } else { "en pie" };
        r.texto += &format!("{caso:?} ({}): vida {:.0} -> {hp:.0}, {que}. {extra}\n", if c.crowd { "multitud" } else { "peatón" }, c.vida0);
        r.turno += 1;
        r.caso = None;
    }
}
