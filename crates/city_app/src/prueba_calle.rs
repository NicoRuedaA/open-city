//! `OC_PRUEBA=calle`: recorre en la partida real los conductores, las peleas y los atracos, con las
//! mismas teclas que al jugar. Deja `logs/calle.txt` y fotos `logs/calle-*.png`; `OC_PRUEBA_CASOS=0-1`
//! hace solo esos pasos.

use crate::aura::Fighter;
use crate::driving::KnockedDown;
use crate::drivers::{Afoot, AtWheel, Manned};
use crate::grudge::{Angry, Grudge, Temper};
use crate::hud::{PlayerHealth, Wallet};
use crate::pedestrian::{Busy, Panic, Pedestrian, HALF_HEIGHT};
use crate::player::{CameraMode, Driving, MainCamera, Notice};
use crate::police::Police;
use crate::rocketbox::{is_police, RocketboxPed};
use crate::stickup::{Broke, Cash, Clerk, HeldUp};
use crate::traffic::AiCar;
use crate::witness::Alert;
use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::Vehicle;
use city_render::breakable::Vida;
use city_render::car_models::RealCar;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "calle"))
}

#[derive(Resource, Default)]
pub struct Calle {
    paso: u32,
    /// Inicio del paso (s) y acciones ya hechas en él.
    t: f32,
    n: u32,
    quien: Option<Entity>,
    coche: Option<Entity>,
    dinero: u32,
    vida: f32,
    texto: String,
}

impl Calle {
    fn anota(&mut self, linea: String) {
        info!("CALLE {linea}");
        self.texto += &linea;
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/calle.txt", &self.texto);
    }
    fn sigue(&mut self, ahora: f32) {
        (self.paso, self.t, self.n, self.quien) = (self.paso + 1, ahora, 0, None);
    }
    /// Una sola vez, pasados `s` segundos del paso; en orden.
    fn toca(&mut self, ahora: f32, n: u32, s: f32) -> bool {
        let ya = self.n == n && ahora - self.t >= s;
        self.n += u32::from(ya);
        ya
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/calle-{nombre}.png")));
}

type Gente<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Transform, Option<&'static Vida>, Option<&'static Pedestrian>, Option<&'static Name>, (Has<KnockedDown>, Has<HeldUp>, Has<Angry>, Has<Panic>, Has<Broke>)),
    (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<Police>, Without<Fighter>, Without<Clerk>, Without<PlayerCharacter>, Without<MainCamera>, Without<AiCar>),
>;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut r: ResMut<Calle>,
    (mut salud, mut modo, driving, wallet, mut alert): (ResMut<PlayerHealth>, ResMut<CameraMode>, Res<Driving>, Res<Wallet>, ResMut<Alert>),
    (mut keys, mut mouse): (ResMut<ButtonInput<KeyCode>>, ResMut<ButtonInput<MouseButton>>),
    mut cam: Query<(&mut MainCamera, &Transform), Without<PlayerCharacter>>,
    mut jugador: Query<(Entity, &mut Transform), With<PlayerCharacter>>,
    gente: Gente,
    coches: Query<(Entity, &Transform, &AiCar, Has<RealCar>, Has<Manned>), Without<PlayerCharacter>>,
    fisicos: Query<&Transform, (With<Vehicle>, Without<PlayerCharacter>, Without<MainCamera>)>,
    (sentados, echados): (Query<&AtWheel>, Query<(Entity, &Transform), (With<Afoot>, Without<PlayerCharacter>)>),
    puestos: Query<(&Transform, &Clerk, Has<HeldUp>), Without<PlayerCharacter>>,
    billetes: Query<(&Cash, &Transform), Without<PlayerCharacter>>,
    spatial: SpatialQuery,
    mut avisos: MessageReader<Notice>,
    mut salir: MessageWriter<AppExit>,
) {
    if real.elapsed_secs_f64() < 12.0 {
        return;
    }
    let r = &mut *r;
    let ahora = time.elapsed_secs();
    let (Ok((yo, mut yo_t)), Ok((mut mc, ojo))) = (jugador.single_mut(), cam.single_mut()) else { return };
    for a in avisos.read() {
        r.anota(format!("  aviso: {}", a.0));
    }
    // Sin policía: aquí se mira a la gente.
    alert.0 = Default::default();
    keys.release(KeyCode::KeyF);
    mouse.release(MouseButton::Left);
    let mirar = |mc: &mut MainCamera, a: Vec3| {
        let d = a - ojo.translation;
        mc.yaw = (-d.x).atan2(-d.z);
        mc.pitch = d.y.atan2(d.with_y(0.0).length());
    };
    // De lado, para ver los brazos de los dos.
    let de_lado = |mc: &mut MainCamera, a: Vec3, b: Vec3| {
        let d = (b - a).with_y(0.0).cross(Vec3::Y);
        (mc.yaw, mc.pitch) = ((-d.x).atan2(-d.z), -0.1);
    };
    let pecho = |t: &Transform, p: Option<&Pedestrian>| t.translation + Vec3::Y * if p.is_some() { 1.25 - HALF_HEIGHT } else { 1.25 };
    // Alguien tranquilo con sitio libre a `d` m, y hacia dónde.
    let alguien = |d: f32| {
        let mut todos: Vec<_> = gente
            .iter()
            .filter(|(_, _, v, p, n, (kd, held, mad, scared, broke))| {
                !(*kd || *held || *mad || *scared || *broke) && v.is_some_and(|v| v.hp >= 100.0) && p.is_none_or(|p| p.placed) && !n.is_some_and(|n| is_police(n) || n.contains("sin coche"))
            })
            .map(|(e, t, _, p, ..)| (t.translation.distance(yo_t.translation), e, pecho(t, p)))
            .collect();
        todos.sort_by(|a, b| a.0.total_cmp(&b.0));
        todos.into_iter().find_map(|(_, e, at)| {
            (0..12).find_map(|i| {
                let dir = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 12.0) * Vec3::X;
                let libre = spatial.cast_ray(at, Dir3::new(dir).unwrap(), d + 3.5, true, &SpatialQueryFilter::from_excluded_entities([yo])).is_none();
                libre.then_some((e, at, dir))
            })
        })
    };
    let quien = r.quien.and_then(|e| gente.get(e).ok());
    let rango = std::env::var("OC_PRUEBA_CASOS").ok();
    let (ini, fin) = rango.as_deref().and_then(|v| v.split_once('-')).map_or((0, 5), |(a, b)| (a.parse().unwrap_or(0), b.parse().unwrap_or(5)));
    r.paso = r.paso.max(ini);
    if r.paso > fin {
        if ahora - r.t > 1.0 {
            salir.write(AppExit::Success);
        }
        return;
    }
    match r.paso {
        // Un coche con conductor a la vista: se le corta el paso, pita, y se le quita.
        0 => {
            salud.hp = 100.0;
            *modo = CameraMode::ThirdPerson;
            let real = |e: Entity| coches.get(e).ok();
            if r.coche.is_none() {
                let cerca = coches.iter().filter(|(_, _, ai, real, manned)| ai.stealable && *real && *manned).min_by(|a, b| a.1.translation.distance(yo_t.translation).total_cmp(&b.1.translation.distance(yo_t.translation)));
                let Some((e, t, ..)) = cerca else { return };
                (r.coche, r.t) = (Some(e), ahora);
                yo_t.translation = crate::city::on_ground(t.translation + t.forward() * 9.0, 1.05);
            }
            let Some((_, t, ..)) = real(r.coche.unwrap()) else { return };
            mirar(&mut mc, t.translation + Vec3::Y * 0.3);
            if r.toca(ahora, 0, 4.0) {
                r.anota(format!("conductores a la vista: {}", sentados.iter().count()));
                foto(&mut commands, "1-pita");
            }
            if ahora - r.t > 4.3 && r.n < 3 {
                yo_t.translation = crate::city::on_ground(t.translation - t.right() * 1.9 + t.forward() * 0.3, 1.05);
            }
            if r.toca(ahora, 1, 5.2) {
                foto(&mut commands, "2-puerta");
            }
            if r.toca(ahora, 2, 5.6) {
                keys.press(KeyCode::KeyF);
                r.sigue(ahora);
            }
        }
        1 => {
            if let Some((_, t)) = echados.iter().next() {
                if driving.0.is_some() {
                    mirar(&mut mc, t.translation);
                } else {
                    de_lado(&mut mc, yo_t.translation, t.translation);
                }
            }
            for (i, s) in [0.25, 0.9, 2.2, 3.6].into_iter().enumerate() {
                if r.toca(ahora, i as u32, s) {
                    r.anota(format!("robado: conduzco {}, personas en la calle {}", driving.0.is_some(), echados.iter().count()));
                    foto(&mut commands, &format!("3-fuera-{i}"));
                }
            }
            // Uno con mal genio saca al jugador de su coche.
            if r.toca(ahora, 4, 4.5) && let Some((e, _)) = echados.iter().next() {
                commands.entity(e).remove::<Panic>().insert((Busy, Grudge::new(Temper::Fights, 0.0)));
            }
            if r.n == 5 && (driving.0.is_none() || ahora - r.t > 14.0) {
                let donde = driving.0.and_then(|e| fisicos.get(e).ok()).map(|t| t.translation);
                r.anota(format!("me ha sacado del coche: {} a los {:.1} s {donde:?}", driving.0.is_none(), ahora - r.t));
                foto(&mut commands, "4-sacado");
                (r.n, r.vida) = (6, salud.hp);
            }
            for (i, s) in [11.6, 11.9, 12.2].into_iter().enumerate() {
                if r.toca(ahora, 6 + i as u32, s) {
                    foto(&mut commands, &format!("5-pega-{i}"));
                }
            }
            if r.n == 9 && ahora - r.t > 15.0 {
                r.anota(format!("vida del jugador: {:.0} -> {:.0}", r.vida, salud.hp));
                echados.iter().for_each(|(e, _)| commands.entity(e).despawn());
                if driving.0.is_some() {
                    keys.press(KeyCode::KeyF);
                }
                r.sigue(ahora);
            }
        }
        // A puñetazos.
        2 => {
            salud.hp = 100.0;
            if r.quien.is_none() {
                let Some((e, at, dir)) = alguien(1.0) else { return };
                (r.quien, r.t) = (Some(e), ahora);
                yo_t.translation = crate::city::on_ground(at + dir * 1.1, 1.05);
                return;
            }
            let Some((_, t, vida, _, _, (tumbado, ..))) = quien else { return r.sigue(ahora) };
            de_lado(&mut mc, yo_t.translation, t.translation);
            for (i, s) in [0.8f32, 1.5, 2.2].into_iter().enumerate() {
                let i = i as u32 * 2;
                if r.toca(ahora, i, s) {
                    if !tumbado {
                        let lado = (yo_t.translation - t.translation).with_y(0.0).normalize_or(Vec3::X);
                        yo_t.translation = crate::city::on_ground(t.translation + lado, 1.05);
                    }
                    mouse.press(MouseButton::Left);
                }
                if r.toca(ahora, i + 1, s + 0.15) {
                    r.anota(format!("golpe {}: vida {:.0}, tumbado {tumbado}", i / 2 + 1, vida.map_or(0.0, |v| v.hp)));
                    foto(&mut commands, &format!("6-golpe-{}", i / 2));
                }
            }
            if r.toca(ahora, 6, 3.2) {
                r.anota(format!("tras tres golpes: tumbado {tumbado}, montones de dinero {}", billetes.iter().count()));
                foto(&mut commands, "7-tumbado");
                r.sigue(ahora);
            }
        }
        // Atraco por la calle.
        3 => {
            salud.hp = 100.0;
            if r.quien.is_none() {
                let Some((e, at, dir)) = alguien(3.5) else { return };
                (r.quien, r.t, r.dinero) = (Some(e), ahora, wallet.0);
                yo_t.translation = crate::city::on_ground(at + dir * 3.5, 1.05);
                return;
            }
            let Some((_, t, _, p, _, (_, manos, ..))) = quien else { return r.sigue(ahora) };
            if r.n < 3 {
                mirar(&mut mc, pecho(t, p));
                mouse.press(MouseButton::Right);
            }
            if r.toca(ahora, 0, 1.6) {
                r.anota(format!("apuntado: manos arriba {manos}"));
                foto(&mut commands, "8-manos-arriba");
            }
            if r.toca(ahora, 1, 2.4) {
                foto(&mut commands, "9-suelta");
            }
            if r.toca(ahora, 2, 4.0) {
                mouse.release(MouseButton::Right);
                let cerca = billetes.iter().min_by(|a, b| a.1.translation.distance(yo_t.translation).total_cmp(&b.1.translation.distance(yo_t.translation)));
                if let Some((c, t)) = cerca {
                    r.anota(format!("en el suelo ${}", c.amount));
                    yo_t.translation = crate::city::on_ground(t.translation, 1.05);
                }
            }
            if r.toca(ahora, 3, 4.6) {
                r.anota(format!("dinero: {} -> {}", r.dinero, wallet.0));
                r.sigue(ahora);
            }
        }
        // Atraco a un puesto.
        4 => {
            salud.hp = 100.0;
            let Some((t, clerk, manos)) = puestos.iter().next() else {
                r.anota("la ciudad no tiene puestos".into());
                r.sigue(ahora);
                return;
            };
            if r.n == 0 {
                (r.dinero, r.n, r.t) = (wallet.0, 1, ahora);
                yo_t.translation = crate::city::on_ground(t.translation + t.forward() * 3.4 + t.right() * 0.6, 1.05);
            }
            mirar(&mut mc, t.translation + Vec3::Y * 0.4);
            if ahora - r.t > 1.2 && r.n < 5 {
                mouse.press(MouseButton::Right);
            }
            if r.toca(ahora, 1, 1.0) {
                foto(&mut commands, "10-puesto");
            }
            if r.toca(ahora, 2, 3.4) {
                r.anota(format!("{clerk:?}, manos arriba {manos}"));
                foto(&mut commands, "11-atraco");
            }
            if r.toca(ahora, 3, 13.0) {
                r.anota(format!("caja: {} -> {}", r.dinero, wallet.0));
            }
            if r.toca(ahora, 4, 13.2) {
                mouse.release(MouseButton::Right);
            }
            if r.toca(ahora, 5, 14.7) {
                foto(&mut commands, "12-llama");
                r.sigue(ahora);
            }
        }
        // Alguien con mal genio le planta cara al jugador.
        5 => {
            if r.quien.is_none() {
                let Some((e, at, dir)) = alguien(2.5) else { return };
                (r.quien, r.t, r.vida) = (Some(e), ahora, salud.hp + salud.armor);
                yo_t.translation = crate::city::on_ground(at + dir * 2.5, 1.05);
                commands.entity(e).insert((Busy, Grudge::new(Temper::Fights, 0.0)));
                return;
            }
            let Some((_, t, ..)) = quien else { return r.sigue(ahora) };
            de_lado(&mut mc, yo_t.translation, t.translation);
            for (i, s) in [1.5, 1.65, 1.8, 2.8, 2.95, 3.1].into_iter().enumerate() {
                if r.toca(ahora, i as u32, s) {
                    foto(&mut commands, &format!("13-planta-cara-{i}"));
                }
            }
            if r.toca(ahora, 6, 6.0) {
                r.anota(format!("me planta cara: vida y chaleco {:.0} -> {:.0}", r.vida, salud.hp + salud.armor));
                r.sigue(ahora);
            }
        }
        _ => {}
    }
}
