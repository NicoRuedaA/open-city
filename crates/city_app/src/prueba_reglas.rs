//! `OC_PRUEBA=reglas`: recorre en la partida real las reglas de vehículos, caídas, escombros,
//! reaparición, atascos y policía. Deja lo medido en `logs/reglas.txt`; dura unos dos minutos.

use crate::blast::Wreck;
use crate::driving::VehicleDamage;
use crate::hud::PlayerHealth;
use crate::pedestrian::Pedestrian;
use crate::player::{CameraMode, Driving, MainCamera, Notice};
use crate::police::{CarState, Police, PoliceCar, RespawnPoint};
use crate::traffic::{unseen, AiCar, Traffic};
use crate::weapon::Explosion;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::{MoveIntent, PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::Vehicle;
use city_render::breakable::{Breakable, PropKind};
use city_stream::Debris;
use std::collections::HashMap;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "reglas"))
}

/// Calle abierta donde espera el jugador.
const CALLE: Vec3 = Vec3::new(409.0, 0.0, 193.0);
/// Suelo despejado para las caídas.
const LLANO: Vec3 = Vec3::new(384.0, 0.0, 199.0);
/// Donde el autobús quemado corta un sentido de la avenida.
const CORTE: Vec3 = Vec3::new(330.0, 0.0, 179.1);

#[derive(Resource, Default)]
pub struct Reglas {
    paso: u32,
    /// Inicio del paso y siguiente intento (s de juego).
    t: f32,
    otra: f32,
    texto: String,
    avisos: Vec<String>,
    coche: Option<Entity>,
    cosa: Option<Entity>,
    bus: Option<Entity>,
    quemado_en: Option<f32>,
    retirado: bool,
    vida: f32,
    vida_min: f32,
    donde: Vec3,
    andar: Vec3,
    esperas: HashMap<Entity, (Vec3, f32)>,
    recolocados: u32,
    muestras: Vec<(usize, usize, f32)>,
    n: u32,
    /// Tiroteo: tiros y aciertos al empezar la fase, y vida perdida en ella.
    tiros: (u32, u32),
    perdida: f32,
}

impl Reglas {
    fn anota(&mut self, linea: String) {
        info!("REGLAS {linea}");
        self.texto += &linea;
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/reglas.txt", &self.texto);
    }
    fn sigue(&mut self, ahora: f32) {
        self.paso += 1;
        self.t = ahora;
        self.otra = ahora;
        self.n = 0;
        self.avisos.clear();
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/{nombre}.png")));
}

/// Cámara fija sobre la calzada, de espaldas al corte de la avenida.
fn mira(mc: &mut MainCamera, ojo: &mut Transform) {
    *ojo = Transform::from_xyz(402.0, 6.5, 176.0).looking_at(Vec3::new(413.0, 0.0, 190.0), Vec3::Y);
    let (yaw, pitch, _) = ojo.rotation.to_euler(EulerRot::YXZ);
    (mc.yaw, mc.pitch) = (yaw, pitch);
}

/// El paseo del jugador, después de leer el teclado.
pub fn andar(r: Res<Reglas>, mut q: Query<&mut MoveIntent, With<PlayerCharacter>>) {
    if let Ok(mut i) = q.single_mut() {
        *i = MoveIntent { direction: r.andar, run: (15..=16).contains(&r.paso), jump: false, crouch: false };
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    mut r: ResMut<Reglas>,
    (mut salud, mut modo, driving, mut keys): (ResMut<PlayerHealth>, ResMut<CameraMode>, Res<Driving>, ResMut<ButtonInput<KeyCode>>),
    (mut avisos, mut explosiones, mut salir): (MessageReader<Notice>, MessageWriter<Explosion>, MessageWriter<AppExit>),
    cfg: Res<crate::config::DestructionConfig>,
    (mut alert, mut reaparece, traffic): (ResMut<crate::witness::Alert>, ResMut<RespawnPoint>, Res<Traffic>),
    mut cam: Query<(&mut MainCamera, &mut Transform), (Without<PlayerCharacter>, Without<Vehicle>, Without<AiCar>)>,
    mut jugador: Query<(&mut Transform, &mut LinearVelocity), (With<PlayerCharacter>, Without<Vehicle>)>,
    ai: Query<(Entity, &Transform, &AiCar, &Name, Has<PoliceCar>), (Without<PlayerCharacter>, Without<Vehicle>)>,
    mut fisicos: Query<(&mut Transform, &mut LinearVelocity, &mut VehicleDamage, Has<Wreck>), (With<Vehicle>, Without<PlayerCharacter>)>,
    cosas: Query<(&Transform, &Breakable, Entity), (Without<PlayerCharacter>, Without<Vehicle>, Without<AiCar>, Without<MainCamera>)>,
    escombros: Query<&Transform, (With<Debris>, Without<PlayerCharacter>, Without<Vehicle>, Without<AiCar>, Without<MainCamera>)>,
    agentes: Query<(&Transform, &Pedestrian, Entity), (With<Police>, Without<PlayerCharacter>, Without<Vehicle>, Without<AiCar>, Without<MainCamera>)>,
    patrullas: Query<&PoliceCar>,
    (spatial, tapan, vistos, tiros): (SpatialQuery, Query<(), Or<(With<Vehicle>, With<PoliceCar>)>>, Query<&InheritedVisibility>, Res<crate::police_fire::PoliceFire>),
) {
    if real.elapsed_secs_f64() < 12.0 {
        return;
    }
    let r = &mut *r;
    let ahora = time.elapsed_secs();
    let Ok((mut yo, mut vel)) = jugador.single_mut() else { return };
    let Ok((mut mc, mut ojo)) = cam.single_mut() else { return };
    keys.release(KeyCode::KeyF);
    r.avisos.extend(avisos.read().map(|n| n.0.clone()));
    if r.t == 0.0 {
        r.t = ahora;
        // `OC_PRUEBA_CASOS=10`: empieza en ese paso.
        r.paso = std::env::var("OC_PRUEBA_CASOS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        *modo = CameraMode::ThirdPerson;
    }
    let pasa = ahora - r.t;
    // Aquí se mide la vida: sin chaleco.
    salud.armor = 0.0;
    r.vida_min = r.vida_min.min(salud.hp);

    // Siempre: coches recolocados tras un atasco y retirada del autobús.
    for (e, t, c, _, patrulla) in &ai {
        let mut espera = traffic.0[c.sim].waiting_s(c.id as u32);
        // Al recolocarlo la espera vuelve a cero antes de que se mueva la malla.
        if let Some((antes, esperaba)) = r.esperas.get(&e)
            && antes.distance(t.translation) < 0.001
        {
            espera = espera.max(*esperaba);
        }
        if let Some((antes, esperaba)) = r.esperas.insert(e, (t.translation, espera))
            && esperaba > if patrulla { 19.0 } else { 49.0 }
            && antes.distance(t.translation) > 25.0
        {
            r.recolocados += 1;
            let linea = format!(
                "atasco: {} parado {esperaba:.0} s en ({:.0}, {:.0}) pasa a ({:.0}, {:.0}); a la vista antes: {}, despues: {}",
                if patrulla { "patrulla" } else { "coche" },
                antes.x, antes.z, t.translation.x, t.translation.z, !unseen(&ojo, antes), !unseen(&ojo, t.translation)
            );
            r.anota(linea);
        }
    }
    if let (Some(b), Some(t0), false) = (r.bus, r.quemado_en, r.retirado)
        && fisicos.get(b).is_err()
    {
        r.retirado = true;
        let linea = format!("restos: el autobus quemado se retira a los {:.0} s, con la camara a otro lado", ahora - t0);
        r.anota(linea);
    }

    let suelo = |p: Vec3| crate::city::on_ground(p, FLOAT_HEIGHT_M + 0.05);
    let misil = |pos: Vec3| Explosion { pos, dir: Vec3::ZERO, radius_m: cfg.blast_radius_m, damage: cfg.blast_damage, force: cfg.blast_force };
    match r.paso {
        // Subir al autobús por el morro y a un coche por el lado.
        0 | 5 => {
            let quiere_bus = r.paso == 0;
            if driving.0.is_some() {
                let e = driving.0.unwrap();
                if quiere_bus { r.bus = Some(e) } else { r.coche = Some(e) }
                let linea = format!("{}: sube en el intento {}; aviso: {:?}", if quiere_bus { "autobus" } else { "coche" }, r.n, r.avisos.last());
                r.anota(linea);
                r.vida = salud.hp;
                r.donde = fisicos.get(e).map_or(Vec3::ZERO, |f| f.0.translation);
                r.sigue(ahora);
            } else if ahora > r.otra {
                r.otra = ahora + 0.8;
                r.n += 1;
                let Some((_, t, ..)) = ai
                    .iter()
                    .filter(|(_, _, c, n, p)| (n.as_str() == "bus") == quiere_bus && c.stealable && !*p)
                    .min_by(|a, b| a.1.translation.distance(CALLE).total_cmp(&b.1.translation.distance(CALLE)))
                else {
                    r.anota("sin vehiculo para la prueba".into());
                    r.sigue(ahora);
                    return;
                };
                let lado = if quiere_bus { *t.forward() * (6.1 + 1.2) } else { *t.left() * 2.0 };
                yo.translation = suelo(t.translation + lado);
                vel.0 = Vec3::ZERO;
                if r.n == 1 {
                    let linea = format!("{}: jugador a {:.1} m del centro y a ~1 m de la chapa", if quiere_bus { "autobus" } else { "coche" }, lado.length());
                    r.anota(linea);
                }
                keys.press(KeyCode::KeyF);
            } else if pasa > 40.0 {
                r.anota("NO SUBE".into());
                r.sigue(ahora);
            }
        }
        // Recién subido no salta: se mira 1,5 s y se baja.
        1 => {
            let Some(f) = r.bus.and_then(|b| fisicos.get(b).ok()) else { return };
            r.vida = r.vida.max(f.0.translation.y - r.donde.y);
            if pasa > 1.5 {
                let linea = format!("autobus: tras subir, velocidad {:.1} m/s, altura {:+.2} m", f.1.length(), f.0.translation.y - r.donde.y);
                r.anota(linea);
                keys.press(KeyCode::KeyF);
                r.sigue(ahora);
            }
        }
        // Dos misiles al autobús.
        2 => {
            let Some(b) = r.bus else { return };
            let Ok(f) = fisicos.get(b) else { return };
            if r.n == 0 && pasa > 0.5 {
                let linea = format!("autobus: al pulsar otra vez, conduciendo = {}", driving.0.is_some());
                r.anota(linea);
                yo.translation = suelo(CALLE);
                r.n = 1;
            }
            if (r.n == 1 && pasa > 1.0) || (r.n == 2 && pasa > 3.0) {
                explosiones.write(misil(f.0.translation + *f.0.left() * 1.4));
                r.n += 1;
            }
            if r.n == 2 && pasa > 2.8 && r.otra <= r.t {
                r.otra = ahora;
                let linea = format!("autobus: tras un misil, estado {:.0} %", f.2.health * 100.0);
                r.anota(linea);
            }
            if f.3 {
                let linea = format!("autobus: calcinado {:.1} s despues del segundo misil", pasa - 3.0);
                r.anota(linea);
                r.quemado_en = Some(ahora);
                yo.translation = suelo(f.0.translation + *f.0.forward() * 7.3);
                vel.0 = Vec3::ZERO;
                keys.press(KeyCode::KeyF);
                r.sigue(ahora);
            } else if pasa > 15.0 {
                r.anota("autobus: NO ARDE".into());
                r.sigue(ahora);
            }
        }
        // No se sube a un calcinado; después corta la avenida.
        3 => {
            if pasa < 0.4 {
                return;
            }
            let linea = format!("calcinado: conduciendo = {}; aviso: {:?}", driving.0.is_some(), r.avisos.last());
            r.anota(linea);
            if let Some(b) = r.bus
                && let Ok(mut f) = fisicos.get_mut(b)
            {
                f.0.translation = CORTE.with_y(f.0.translation.y.max(1.7));
                // Atravesado: corta del todo un sentido.
                f.0.rotation = Quat::from_rotation_y(-0.115);
                f.1 .0 = Vec3::ZERO;
                commands.entity(b).insert(RigidBody::Static);
            }
            salud.hp = 100.0;
            yo.translation = suelo(CALLE);
            r.sigue(ahora);
        }
        // Seto: se cae a través de él; bajar 0,8 y 3 m no duele.
        4 => {
            let pruebas = ["seto", "0,8 m", "3 m", "9 m"];
            if ahora < r.otra {
                return;
            }
            if r.n > 0 {
                let linea = format!("caida {}: vida {:.0}, altura final {:.2} m (de pie en el suelo: {FLOAT_HEIGHT_M:.2})", pruebas[r.n as usize - 1], salud.hp, yo.translation.y);
                r.anota(linea);
            }
            salud.hp = 100.0;
            salud.since_damage_s = 0.0;
            r.otra = ahora + 2.5;
            vel.0 = Vec3::ZERO;
            match r.n {
                0 => {
                    let seto = cosas.iter().filter(|(_, b, _)| b.kind == PropKind::Hedge && b.height_m > 0.6).min_by(|a, b| a.0.translation.distance(CALLE).total_cmp(&b.0.translation.distance(CALLE)));
                    let Some((t, b, _)) = seto else { return };
                    yo.translation = t.translation.with_y(b.height_m + FLOAT_HEIGHT_M + 0.1);
                    let linea = format!("seto de {:.2} m en ({:.0}, {:.0})", b.height_m, t.translation.x, t.translation.z);
                    r.anota(linea);
                }
                1 => yo.translation = crate::city::on_ground(LLANO, FLOAT_HEIGHT_M + 0.8),
                2 => yo.translation = crate::city::on_ground(LLANO, FLOAT_HEIGHT_M + 3.0),
                3 => yo.translation = crate::city::on_ground(LLANO, FLOAT_HEIGHT_M + 9.0),
                _ => {
                    r.sigue(ahora);
                    return;
                }
            }
            r.n += 1;
        }
        // Volcado: se endereza con el jugador dentro.
        6 => {
            let Some(c) = r.coche else { return r.sigue(ahora) };
            let Ok(mut f) = fisicos.get_mut(c) else { return r.sigue(ahora) };
            if r.n == 0 && pasa > 1.0 {
                let linea = format!("coche: tras subir, velocidad {:.1} m/s, altura {:+.2} m", f.1.length(), f.0.translation.y - r.donde.y);
                r.anota(linea);
                f.0.translation.y += 1.2;
                let giro = f.0.rotation * Quat::from_rotation_z(std::f32::consts::PI);
                f.0.rotation = giro;
                f.1 .0 = Vec3::ZERO;
                r.n = 1;
                r.otra = ahora;
            }
            if r.n == 1 && ahora - r.otra > 6.0 {
                let linea = format!("volcado: a los 6 s, ruedas abajo = {}, sigue dentro = {}, vida {:.0}", f.0.up().y > 0.9, driving.0 == Some(c), salud.hp);
                r.anota(linea);
                keys.press(KeyCode::KeyF);
                r.sigue(ahora);
            }
        }
        // Derrumbe de una fachada con el jugador lejos.
        7 => {
            if r.n == 0 {
                yo.translation = suelo(CALLE);
                vel.0 = Vec3::ZERO;
            }
            if r.n < 18 && ahora > r.otra {
                r.otra = ahora + 0.2;
                explosiones.write(misil(crate::city::on_ground(Vec3::new(338.0 + (r.n % 6) as f32 * 2.8, 0.0, 253.5), 2.0 + (r.n / 6) as f32 * 3.2)));
                r.n += 1;
            }
            if pasa > 16.0 {
                // El trozo con más trozos cerca, para ponerse encima.
                let todos: Vec<Vec3> = escombros.iter().map(|t| t.translation).filter(|p| p.y < crate::city::ground(*p) + 4.0).collect();
                let Some(p) = todos.iter().step_by(4).max_by_key(|p| todos.iter().filter(|q| q.distance(**p) < 2.0).count()) else {
                    r.anota("escombros: NO HAY".into());
                    return r.sigue(ahora);
                };
                let alto = todos.iter().filter(|q| q.with_y(0.0).distance(p.with_y(0.0)) < 0.8).map(|q| q.y).fold(f32::MIN, f32::max) - crate::city::ground(*p);
                r.donde = p.with_y(0.0);
                let linea = format!("escombros: {} trozos; jugador encima de la pila, a {alto:.1} m de alto", todos.len());
                r.anota(linea);
                yo.translation = crate::city::on_ground(*p, alto + FLOAT_HEIGHT_M + 0.4);
                vel.0 = Vec3::ZERO;
                salud.hp = 100.0;
                r.vida_min = 100.0;
                r.sigue(ahora);
                foto(&mut commands, "1-escombros");
            }
        }
        // Diez segundos andando por la pila quieta.
        8 => {
            r.andar = Quat::from_rotation_y(pasa * 1.3) * Vec3::X;
            if pasa > 10.0 {
                r.andar = Vec3::ZERO;
                let linea = format!("escombros: 10 s andando por la pila, vida minima {:.0}; avisos: {:?}", r.vida_min, r.avisos);
                r.anota(linea);
                // Reaparecer justo ahí.
                reaparece.0 = r.donde;
                salud.hp = 0.0;
                r.vida_min = 100.0;
                r.sigue(ahora);
            }
        }
        9 => {
            if pasa < 0.5 {
                r.vida_min = 100.0;
            }
            if pasa > 8.0 {
                let cerca = escombros.iter().map(|t| t.translation.distance(yo.translation)).fold(f32::INFINITY, f32::min);
                let linea = format!(
                    "reaparicion sobre la pila: a {:.1} m del punto, trozo mas cercano a {cerca:.1} m, vida minima en 8 s {:.0}",
                    yo.translation.with_y(0.0).distance(r.donde), r.vida_min
                );
                r.anota(linea);
                foto(&mut commands, "2-reaparicion");
                r.sigue(ahora);
            }
        }
        // Diez toneladas de hormigón sobre una palmera y sobre un quiosco.
        10 | 11 => {
            *modo = CameraMode::Fly;
            let palmera = r.paso == 10;
            let nombre = if palmera { "palmera" } else { "quiosco" };
            let kind = if palmera { PropKind::Tree } else { PropKind::Shelter };
            if r.n == 0 {
                // La palmera, sin otro árbol al lado que la tape.
                let arboles: Vec<Vec3> = cosas.iter().filter(|c| c.1.kind == PropKind::Tree).map(|c| c.0.translation).collect();
                let t_libre = |p: Vec3| arboles.iter().filter(|a| a.distance(p) < 9.0).count() <= 1;
                let cosa = cosas
                    .iter()
                    .filter(|(t, b, _)| b.kind == kind && (!palmera || (b.height_m > 9.0 && t_libre(t.translation))))
                    .min_by(|a, b| a.0.translation.distance(CALLE).total_cmp(&b.0.translation.distance(CALLE)));
                let Some((t, b, e)) = cosa else {
                    r.anota(format!("{nombre}: no hay en la escena"));
                    return r.sigue(ahora);
                };
                (r.cosa, r.donde, r.vida) = (Some(e), t.translation, b.height_m);
                r.n = 1;
                r.otra = ahora + 1.0;
            }
            let lejos = r.vida.max(5.0);
            *ojo = Transform::from_translation(r.donde + Vec3::new(lejos * 0.9 + 4.0, lejos * 0.55 + 1.5, lejos * 0.9 + 4.0)).looking_at(r.donde + Vec3::Y * lejos * 0.35, Vec3::Y);
            (mc.yaw, mc.pitch, _) = ojo.rotation.to_euler(EulerRot::YXZ);
            if r.n == 1 && ahora > r.otra {
                foto(&mut commands, &format!("5-{nombre}-antes"));
                r.n = 2;
                r.otra = ahora + 0.3;
            } else if r.n == 2 && ahora > r.otra {
                for i in 0..12u32 {
                    let a = i as f32 * 2.4;
                    let lado = Vec3::new(1.1, 0.7, 0.9);
                    commands.spawn((
                        Name::new("debris"),
                        Debris { size: lado.to_array(), parcel: city_types::ParcelId(u64::MAX), node: city_types::StructuralNodeId(0), color: [0.6, 0.58, 0.55], seed: i },
                        Transform::from_translation(r.donde + Vec3::new(a.cos() * 0.9, r.vida * 0.8 + 2.0 + i as f32 * 0.8, a.sin() * 0.9)),
                        Visibility::default(),
                        RigidBody::Dynamic,
                        Collider::cuboid(lado.x, lado.y, lado.z),
                        Mass(900.0),
                        LinearVelocity(Vec3::new(1.0, -7.0, 0.5)),
                        city_physics::debris::DEBRIS_CCD,
                    ));
                }
                r.n = 3;
                r.otra = ahora;
            }
            for (k, s) in [1.6, 5.0].into_iter().enumerate() {
                if r.n == 3 + k as u32 && ahora - r.otra > s {
                    r.n += 1;
                    foto(&mut commands, &format!("5-{nombre}-{s}s"));
                }
            }
            if r.n == 5 && ahora - r.otra > 5.3 {
                let queda = r.cosa.and_then(|e| cosas.get(e).ok()).map(|(t, ..)| t.up().y);
                let linea = match queda {
                    None => format!("{nombre}: se deshace bajo el hormigon"),
                    Some(y) if y < 0.7 => format!("{nombre}: cae, tumbada (vertical {y:.2})"),
                    Some(y) => format!("{nombre}: SIGUE EN PIE (vertical {y:.2})"),
                };
                r.anota(linea);
                r.sigue(ahora);
            }
        }
        // Cinco estrellas en la calle: cobertura y separación.
        12 => {
            if r.n == 0 {
                yo.translation = suelo(CALLE);
                vel.0 = Vec3::ZERO;
                *modo = CameraMode::Fly;
                r.n = 1;
            }
            salud.hp = 100.0;
            if alert.0.level < 5 {
                alert.0.report(7_000_000 + (ahora * 10.0) as u64, yo.translation.to_array());
            }
            mira(&mut mc, &mut ojo);
            if ahora > r.otra + 1.0 {
                r.otra = ahora;
                let gente: Vec<Vec3> = agentes.iter().filter(|(_, p, _)| p.placed).map(|(t, ..)| t.translation).collect();
                let pecho = crate::city::on_ground(yo.translation, 0.75);
                let tapados = gente
                    .iter()
                    .filter(|a| {
                        let d = crate::city::on_ground(**a, 0.75) - pecho;
                        Dir3::new(d).is_ok_and(|dir| spatial.cast_ray_predicate(pecho, dir, d.length(), true, &SpatialQueryFilter::default(), &|e| tapan.contains(e)).is_some())
                    })
                    .count();
                let junto = gente.iter().enumerate().flat_map(|(i, a)| gente[i + 1..].iter().map(move |b| a.with_y(0.0).distance(b.with_y(0.0)))).fold(f32::INFINITY, f32::min);
                r.muestras.push((gente.len(), tapados, junto));
                if r.muestras.len() % 12 == 0 {
                    let cola: Vec<_> = ai
                        .iter()
                        .map(|(e, t, c, ..)| (t.translation, traffic.0[c.sim].waiting_s(c.id as u32), patrullas.get(e).map(|p| p.state).ok()))
                        .filter(|(p, s, _)| *s > 8.0 && p.distance(CORTE) < 60.0)
                        .map(|(p, s, k)| (p.x.round(), p.z.round(), s.round(), k))
                        .collect();
                    let linea = format!("atasco: parados junto al corte (x, z, segundos, si es patrulla): {cola:?}");
                    r.anota(linea);
                }
            }
            for (k, s) in [30.0, 45.0].into_iter().enumerate() {
                if r.n == k as u32 + 1 && pasa > s {
                    r.n += 1;
                    foto(&mut commands, &format!("{}-policia", 3 + k));
                }
            }
            if pasa > 50.0 {
                let fin = &r.muestras[r.muestras.len().saturating_sub(15)..];
                let linea = format!(
                    "policia: patrullas paradas {}; ultimos 15 s (agentes, tras un coche, separacion minima m): {:?}",
                    patrullas.iter().filter(|c| c.state == CarState::Deployed).count(),
                    fin.iter().map(|m| (m.0, m.1, (m.2 * 100.0).round() / 100.0)).collect::<Vec<_>>()
                );
                r.anota(linea);
                r.sigue(ahora);
            }
        }
        // Un agente alcanzado por una explosión: cómo cae.
        13 => {
            if r.n == 0 {
                let Some((t, _, e)) = agentes.iter().filter(|a| a.1.placed).min_by(|a, b| a.0.translation.distance(CALLE).total_cmp(&b.0.translation.distance(CALLE))) else {
                    r.anota("agente: ninguno".into());
                    return r.sigue(ahora);
                };
                r.cosa = Some(e);
                r.donde = t.translation;
                explosiones.write(misil(t.translation + Vec3::new(1.6, -0.6, 0.8)));
                r.n = 1;
            }
            if let Some((t, ..)) = r.cosa.and_then(|e| agentes.get(e).ok()) {
                r.donde = t.translation;
            }
            *ojo = Transform::from_translation(r.donde + Vec3::new(-3.4, 2.6, 2.6)).looking_at(r.donde, Vec3::Y);
            (mc.yaw, mc.pitch, _) = ojo.rotation.to_euler(EulerRot::YXZ);
            for (k, s) in [0.35, 0.8, 3.0].into_iter().enumerate() {
                if r.n == k as u32 + 1 && pasa > s {
                    r.n += 1;
                    foto(&mut commands, &format!("6-agente-{s}s"));
                    let linea = format!("agente: a los {s} s en {:.1}, visible {:?}", r.donde, r.cosa.map(|e| vistos.get(e).map(|v| v.get())));
                    r.anota(linea);
                }
            }
            if pasa > 3.4 {
                r.sigue(ahora);
            }
        }
        // Tiros de la policía: andando con 2 estrellas y corriendo con 3 y 5.
        14..=16 => {
            let (nombre, nivel, dura) = [("2 estrellas", 2, 12.0), ("3 estrellas", 3, 20.0), ("5 estrellas", 5, 20.0)][r.paso as usize - 14];
            if r.n == 0 {
                yo.translation = suelo(CALLE);
                vel.0 = Vec3::ZERO;
                *modo = CameraMode::Fly;
                salud.hp = 100.0;
                r.vida = 100.0;
                r.perdida = 0.0;
                r.n = 1;
            }
            if alert.0.level < nivel {
                alert.0.report(8_000_000 + (ahora * 10.0) as u64, yo.translation.to_array());
            }
            alert.0.level = alert.0.level.min(nivel);
            r.andar = Quat::from_rotation_y(pasa * 0.6) * Vec3::X;
            // Los agentes tardan en llegar: el reloj de la fase empieza con cuatro cerca.
            let cerca = agentes.iter().filter(|a| a.1.placed && a.0.translation.distance(yo.translation) < 30.0).count();
            if r.n == 1 {
                if cerca < if nivel == 5 { 7 } else { 3 } && pasa < 45.0 {
                    salud.hp = 100.0;
                    r.vida = 100.0;
                    mira(&mut mc, &mut ojo);
                    return;
                }
                r.n = 2;
                r.otra = ahora;
                r.tiros = (tiros.shots, tiros.hits);
            }
            let fase = ahora - r.otra;
            r.perdida += (r.vida - salud.hp).max(0.0);
            if salud.hp < 25.0 {
                salud.hp = 100.0;
            }
            r.vida = salud.hp;
                        mira(&mut mc, &mut ojo);
            // Una foto justo en un disparo.
            if r.paso != 14
                && r.n < 5
                && fase > 4.0 * (r.n - 1) as f32
                && let Some((boca, dir)) = tiros.just_shot()
            {
                *ojo = Transform::from_translation(boca + dir.cross(Vec3::Y).normalize_or_zero() * 2.6 - dir * 2.2 + Vec3::Y * 0.5).looking_at(boca + dir * 0.6, Vec3::Y);
                (mc.yaw, mc.pitch, _) = ojo.rotation.to_euler(EulerRot::YXZ);
                foto(&mut commands, &format!("7-tiros-{nivel}-{}", r.n));
                r.n += 1;
            }
            if fase > dura {
                r.andar = Vec3::ZERO;
                let linea = format!("tiros, {nombre}: {} disparos y {} aciertos en {dura:.0} s, vida perdida {:.0}, agentes cerca {cerca}", tiros.shots - r.tiros.0, tiros.hits - r.tiros.1, r.perdida);
                r.anota(linea);
                r.sigue(ahora);
            }
        }
        _ => {
            mira(&mut mc, &mut ojo);
            let vencido = r.quemado_en.is_none_or(|t| ahora - t > 110.0);
            if r.retirado || vencido {
                let linea = format!("final: coches recolocados {}, autobus retirado {}", r.recolocados, r.retirado);
                r.anota(linea);
                salir.write(AppExit::Success);
            }
        }
    }
}
