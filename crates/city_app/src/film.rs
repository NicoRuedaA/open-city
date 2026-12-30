//! Modo de grabación: rueda un plano del tráiler fotograma a fotograma, en vídeo y sin tirones,
//! tarde lo que tarde cada uno en pintarse.
//!
//! `OC_RODAJE=<plano>` elige un plano de `tools/trailer/planos.json` y `OC_RODAJE_SALIDA=<vídeo>`
//! dice dónde dejarlo (hace falta ffmpeg). El tamaño es el de `OC_BENCH_RES` (1920x1080); si es más
//! alto que ancho se usa la cámara `vertical` del plano, si la tiene. Al lado del vídeo queda
//! `<vídeo>.json`, con cuándo y a qué distancia suena cada cosa, para ponerle el sonido al montar.
//!
//! El juego va a su aire hasta el segundo `desde` del plano, mientras carga. A partir de ahí cada
//! fotograma dura 1/60 s de vídeo, por el ritmo que pida el plano (`ritmo`: cámara lenta).
//! `dispara` es el segundo del vídeo en que el protagonista dispara adonde diga `OC_WEAPON_DEMO`.
//! El plano también dirige a los actores, siempre en segundos del vídeo:
//! - `coche`: dónde espera el que se conduce (`en`, `rumbo` en grados desde el norte y `kmh` de salida)
//!   y `volante`: `[segundo, gas, giro, freno de mano, nitro]`. Hace falta `OC_DRIVE_DEMO`.
//! - `despeja`: `[x, z, x, z]`, esquinas de la zona de la que se retiran los restos sueltos y el tráfico antes de grabar.
//! - `arrollado`: `[x, z, x, z, vx, vz]`, zona por la que ya ha pasado un coche a esa velocidad (m/s): lunas rotas y
//!   sillas por los suelos.
//! - `recto`: el coche vuelve solo a la línea de la que salió, aunque le empujen.
//! - `policia`: `estrellas` y `coches`, filas de `[derecha, detrás, km/h]` respecto al que se conduce. Salen al
//!   empezar y persiguen por su cuenta. `vertical` los coloca de otra forma en ese formato.
//! - `protagonista`: dónde espera (los pies) y `camina`: `[segundo, x, z, corre]`, adónde va.
//! - `misiles`: `[segundo, desde, hasta]`. Mientras se graba, al protagonista no le pasa nada.
//! `a_compas` lo retrasa hasta que empiece un compás del combate de aura.
//! Los demás ajustes del plano (`juego`) los pone `tools/trailer/rueda.py` al arrancarlo.

use crate::aura::Show;
use crate::player::{CameraMode, Driving, MainCamera};
use crate::police::{CarVisual, Chase};
use city_render::breakable::Breakable;
use crate::traffic::{AiCar, Traffic};
use crate::weapon::{Explosion, ShotFired};
use crate::witness::Alert;
use avian3d::prelude::{AngularVelocity, LinearVelocity, RigidBody};
use bevy::camera::PerspectiveProjection;
use bevy::ecs::entity::EntityHashSet;
use bevy::ecs::system::SystemParam;
use bevy::post_process::motion_blur::MotionBlur;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::time::TimeUpdateStrategy;
use bevy::transform::TransformSystems;
use city_physics::character::{MoveIntent, PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::VehicleIntent;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::thread::JoinHandle;
use std::time::Duration;

const FPS: u32 = 60;
/// Fotogramas en espera de escribirse: si ffmpeg no da abasto, el juego le espera.
const QUEUE: usize = 12;
/// Cuánto tarda la cámara de «estela» en pasar por donde el protagonista (s).
const TRAIL_S: f32 = 0.42;

pub fn enabled() -> bool {
    std::env::var_os("OC_RODAJE").is_some()
}

/// De qué cuelga un encuadre. Los puntos van en sus ejes, girados solo en horizontal.
#[derive(Debug, Clone, PartialEq)]
enum Anchor {
    World,
    Player,
    /// Por donde pasó el protagonista hace un momento, mirando hacia él.
    Trail,
    /// El coche que se conduce.
    Car,
    Named(String),
}

/// Cómo se llega a un encuadre desde el anterior.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ease {
    /// A velocidad constante.
    Even,
    /// Arranca y frena despacio.
    Soft,
    /// Latigazo: sale despacio y llega de golpe, pasándose un poco.
    Whip,
    /// Sin transición.
    Cut,
}

impl Ease {
    fn at(self, x: f32) -> f32 {
        match self {
            Ease::Even => x,
            Ease::Soft => x * x * (3.0 - 2.0 * x),
            Ease::Whip => {
                let s = x * x * (3.0 - 2.0 * x);
                let s = s * s * (3.0 - 2.0 * s);
                s + 0.05 * (std::f32::consts::PI * x).sin() * x.powi(4)
            }
            Ease::Cut => f32::from(x >= 1.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Key {
    t: f32,
    anchor: Anchor,
    /// A qué se pega el punto de mira, si no es a lo mismo que la cámara.
    aim: Anchor,
    eye: Vec3,
    look: Vec3,
    fov: f32,
    ease: Ease,
}

/// Lo que hacen los actores del plano.
#[derive(Debug, Clone, PartialEq, Default)]
struct Script {
    /// Sitio en el suelo, rumbo (rad) y velocidad (m/s) del coche al empezar.
    car: Option<(Vec3, f32, f32)>,
    wheel: Vec<(f32, [f32; 4])>,
    /// Pies del protagonista al empezar.
    lead: Option<Vec3>,
    walk: Vec<(f32, Vec3, bool)>,
    missiles: Vec<(f32, Vec3, Vec3)>,
    /// Suelo que tiene que estar libre de restos al empezar.
    swept: Vec<Rect>,
    /// Por donde ya ha pasado un coche al empezar: la zona y a qué velocidad.
    rammed: Vec<(Rect, Vec2)>,
    /// Estrellas y patrullas (m a la derecha, m por detrás, m/s) al empezar.
    police: Option<(u8, Vec<[f32; 3]>)>,
    straight: bool,
}

/// Filas de números de un campo del plano.
fn rows<const N: usize>(plan: &Value, name: &str) -> Result<Vec<[f32; N]>, String> {
    let rows = plan.get(name).and_then(Value::as_array).into_iter().flatten();
    rows.map(|r| {
        let r = r.as_array().ok_or(format!("«{name}» va por filas"))?.iter().map(num).collect::<Result<Vec<_>, _>>()?;
        r.try_into().map_err(|_| format!("«{name}» lleva {N} números por fila"))
    })
    .collect()
}

impl Script {
    fn parse(plan: &Value, tall: bool) -> Result<Self, String> {
        let car = plan.get("coche").map(|c| Ok::<_, String>((Vec3::new(num(&c["en"][0])?, 0.0, num(&c["en"][1])?), -num(&c["rumbo"])?.to_radians(), num(&c["kmh"])? / 3.6)));
        let missiles = plan.get("misiles").and_then(Value::as_array).into_iter().flatten().map(|m| Ok::<_, String>((num(&m[0])?, point(&m[1])?, point(&m[2])?)));
        let police = plan.get("policia").map(|p| Ok::<_, String>((num(&p["estrellas"])? as u8, rows::<3>(p, if tall && p.get("vertical").is_some() { "vertical" } else { "coches" })?.into_iter().map(|[x, z, v]| [x, z, v / 3.6]).collect())));
        Ok(Self {
            police: police.transpose()?,
            straight: plan.get("recto").and_then(Value::as_bool).unwrap_or_default(),
            car: car.transpose()?,
            wheel: rows::<5>(plan, "volante")?.into_iter().map(|[t, gas, turn, hand, nitro]| (t, [gas, turn, hand, nitro])).collect(),
            lead: plan.get("protagonista").map(point).transpose()?,
            swept: rows::<4>(plan, "despeja")?.into_iter().map(|[x0, z0, x1, z1]| Rect::new(x0, z0, x1, z1)).collect(),
            rammed: rows::<6>(plan, "arrollado")?.into_iter().map(|[x0, z0, x1, z1, vx, vz]| (Rect::new(x0, z0, x1, z1), Vec2::new(vx, vz))).collect(),
            walk: rows::<4>(plan, "camina")?.into_iter().map(|[t, x, z, run]| (t, Vec3::new(x, 0.0, z), run > 0.0)).collect(),
            missiles: missiles.collect::<Result<_, _>>()?,
        })
    }

    /// Mandos del coche en el segundo `t`.
    fn wheel_at(&self, t: f32) -> Option<VehicleIntent> {
        let (_, [throttle, steer, hand, nitro]) = *self.wheel.iter().rev().find(|w| t >= w.0 - 1e-4)?;
        Some(VehicleIntent { throttle, steer, handbrake: hand > 0.0, nitro: nitro > 0.0, ..default() })
    }

    /// Hacia dónde anda en el segundo `t` quien está en `at`; al llegar se para.
    fn step_at(&self, t: f32, at: Vec3) -> MoveIntent {
        let Some((_, to, run)) = self.walk.iter().rev().find(|w| t >= w.0 - 1e-4) else { return MoveIntent::default() };
        let way = (*to - at).with_y(0.0);
        if way.length() < 0.25 { MoveIntent::default() } else { MoveIntent { direction: way.normalize(), run: *run, jump: false, crouch: false } }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Shot {
    from_s: f32,
    seconds: f32,
    keys: Vec<Key>,
    /// Desde qué segundo del vídeo y a qué velocidad va el juego.
    pace: Vec<(f32, f32)>,
    /// Temblor de cámara en mano (grados).
    hand: f32,
    shutter: f32,
    script: Script,
    /// Segundo del vídeo en que dispara el protagonista.
    fires_s: Option<f32>,
    /// Espera al principio de un compás del combate de aura, para casarlo con la música.
    on_bar: bool,
}

fn num(v: &Value) -> Result<f32, String> {
    v.as_f64().map(|n| n as f32).ok_or(format!("{v} no es un número"))
}

fn point(v: &Value) -> Result<Vec3, String> {
    match v.as_array().map(Vec::as_slice) {
        Some([x, y, z]) => Ok(Vec3::new(num(x)?, num(y)?, num(z)?)),
        _ => Err(format!("{v} no es un punto [x, y, z]")),
    }
}

impl Shot {
    fn parse(plan: &Value, tall: bool) -> Result<Self, String> {
        let or = |name: &str, usual: f32| plan.get(name).map_or(Ok(usual), num);
        let keys = plan.get("vertical").filter(|_| tall).or(plan.get("camara")).and_then(Value::as_array).ok_or("falta «camara»")?;
        let keys = keys
            .iter()
            .map(|k| {
                let on = |field: &str, usual: &str| match k.get(field).and_then(Value::as_str).unwrap_or(usual) {
                    "mundo" => Ok(Anchor::World),
                    "jugador" => Ok(Anchor::Player),
                    "estela" => Ok(Anchor::Trail),
                    "coche" => Ok(Anchor::Car),
                    name => name.strip_prefix("a:").map(|n| Anchor::Named(n.into())).ok_or(format!("«{name}» no es un ancla")),
                };
                let own = k.get("en").and_then(Value::as_str).unwrap_or("mundo");
                Ok(Key {
                    t: num(&k["t"])?,
                    anchor: on("en", "mundo")?,
                    aim: on("mira_en", own)?,
                    eye: point(&k["ojo"])?,
                    look: point(&k["mira"])?,
                    fov: k.get("fov").map_or(Ok(58.0), num)?.to_radians(),
                    ease: match k.get("paso").and_then(Value::as_str).unwrap_or("suave") {
                        "igual" => Ease::Even,
                        "suave" => Ease::Soft,
                        "latigo" => Ease::Whip,
                        "corte" => Ease::Cut,
                        other => return Err(format!("«{other}» no es un paso")),
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        if keys.is_empty() || keys.windows(2).any(|k| k[1].t <= k[0].t) {
            return Err("los encuadres van en orden y al menos hay uno".into());
        }
        let pace = plan.get("ritmo").and_then(Value::as_array).into_iter().flatten().map(|p| Ok((num(&p[0])?, num(&p[1])?))).collect::<Result<Vec<_>, String>>()?;
        if pace.iter().any(|p| !(0.01..=4.0).contains(&p.1)) {
            return Err("el ritmo va de 0,01 a 4".into());
        }
        Ok(Self { from_s: or("desde", 9.0)?, seconds: or("dura", 5.0)?, keys, pace, hand: or("mano", 0.0)?, shutter: or("obturador", 0.5)?, script: Script::parse(plan, tall)?, fires_s: plan.get("dispara").map(num).transpose()?, on_bar: plan.get("a_compas").is_some_and(|v| v == true) })
    }

    fn frames(&self) -> u32 {
        (self.seconds * FPS as f32).round() as u32
    }

    /// Velocidad del juego en el segundo `t` del vídeo.
    fn pace_at(&self, t: f32) -> f32 {
        self.pace.iter().rev().find(|p| t >= p.0 - 1e-4).map_or(1.0, |p| p.1)
    }

    /// Cámara en el segundo `t`; `place` da la posición y el rumbo de un ancla.
    fn camera(&self, t: f32, place: impl Fn(&Anchor) -> Option<(Vec3, f32)>) -> Option<(Vec3, Quat, f32)> {
        let pose = |k: &Key| {
            let (at, yaw) = place(&k.anchor)?;
            let turn = Quat::from_rotation_y(yaw);
            let (aim, aim_yaw) = place(&k.aim)?;
            let (eye, look) = (at + turn * k.eye, aim + Quat::from_rotation_y(aim_yaw) * k.look);
            let d = look - eye;
            Some((eye, (-d.x).atan2(-d.z), d.y.atan2(d.xz().length()), k.fov))
        };
        let next = self.keys.iter().position(|k| k.t > t);
        let (a, b, x) = match next {
            Some(0) => (&self.keys[0], &self.keys[0], 0.0),
            Some(i) => (&self.keys[i - 1], &self.keys[i], (t - self.keys[i - 1].t) / (self.keys[i].t - self.keys[i - 1].t)),
            None => (self.keys.last()?, self.keys.last()?, 0.0),
        };
        // Hasta el corte, lo siguiente no cuenta: puede no haber salido aún (el proyectil).
        let b = if b.ease == Ease::Cut { a } else { b };
        let ((eye, yaw, pitch, fov), to) = (pose(a)?, pose(b)?);
        let x = b.ease.at(x);
        // Por el lado corto.
        let turn = (to.1 - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let wave = |a: f32, b: f32| ((t * a).sin() + (t * b + 1.3).sin()) * 0.5 * self.hand.to_radians();
        let rot = Quat::from_euler(EulerRot::YXZ, yaw + turn * x + wave(1.9, 3.7), pitch + (to.2 - pitch) * x + wave(2.3, 4.6), wave(1.3, 2.9) * 0.6);
        Some((eye.lerp(to.0, x), rot, fov + (to.3 - fov) * x))
    }
}

/// Aviso de que toca disparar. Solo está si el plano dice cuándo (`dispara`); si no, manda `OC_WEAPON_DEMO`.
#[derive(Resource)]
pub struct FireCue(pub bool);

/// Un fotograma encargado.
#[derive(Component)]
struct Frame(u32);

#[derive(Resource)]
pub(crate) struct Film {
    shot: Shot,
    out: String,
    /// Fotogramas encargados y recibidos.
    asked: u32,
    got: u32,
    rolling: bool,
    pipe: Option<SyncSender<(u32, Vec<u8>)>>,
    writer: Option<JoinHandle<()>>,
    /// Por dónde iba el combate de aura en el fotograma anterior.
    beat_s: f32,
    /// Lo que suena, y cuándo.
    events: Vec<Value>,
    /// Último fotograma con los pasos apuntados.
    noted: u32,
    /// Por dónde ha ido pasando el protagonista.
    steps: std::collections::VecDeque<(f32, Vec3)>,
}

impl Film {
    fn t(&self) -> f32 {
        self.asked as f32 / FPS as f32
    }
}

/// Escribe los fotogramas en orden en ffmpeg.
fn writer(out: &str, size: UVec2, pixels: &str) -> std::io::Result<(SyncSender<(u32, Vec<u8>)>, JoinHandle<()>)> {
    let mut ffmpeg = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", pixels, "-s", &format!("{}x{}", size.x, size.y), "-r", &FPS.to_string(), "-i", "-"])
        .args(["-an", "-c:v", "libx264", "-preset", "veryfast", "-crf", "10", "-pix_fmt", "yuv420p", out])
        .stdin(Stdio::piped())
        .spawn()?;
    let mut to = ffmpeg.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
    let (pipe, frames) = sync_channel::<(u32, Vec<u8>)>(QUEUE);
    let thread = std::thread::spawn(move || {
        let (mut early, mut next) = (BTreeMap::new(), 0);
        for (n, data) in frames {
            early.insert(n, data);
            while let Some(data) = early.remove(&next) {
                if let Err(e) = to.write_all(&data) {
                    error!("rodaje: ffmpeg ya no recibe: {e}");
                    return;
                }
                next += 1;
            }
        }
        drop(to);
        match ffmpeg.wait() {
            Ok(s) if s.success() => {}
            other => error!("rodaje: ffmpeg acabó mal: {other:?}"),
        }
    });
    Ok((pipe, thread))
}

pub struct FilmPlugin;

impl Plugin for FilmPlugin {
    fn build(&self, app: &mut App) {
        let Ok(name) = std::env::var("OC_RODAJE") else { return };
        let (w, h) = crate::bench::bench_resolution();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/trailer/planos.json");
        let shot = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str::<Value>(&s).map_err(|e| e.to_string()))
            .and_then(|plans| Shot::parse(plans.get(&name).ok_or("no está en la lista")?, h > w))
            .unwrap_or_else(|e| panic!("OC_RODAJE={name}: {e} ({path})"));
        let out = std::env::var("OC_RODAJE_SALIDA").unwrap_or(format!("{name}.mp4"));
        if shot.fires_s.is_some() {
            app.insert_resource(FireCue(false));
        }
        app.insert_resource(Film { shot, out, asked: 0, got: 0, rolling: false, pipe: None, writer: None, beat_s: 0.0, events: Vec::new(), noted: 0, steps: default() })
            .add_systems(Startup, |mut mode: ResMut<CameraMode>| *mode = CameraMode::Fly)
            // El teclado borra cada fotograma la orden de andar: hay que girar el cuerpo después de darla.
            .add_systems(PostUpdate, (clear_set, sweep, ram_before, note_sounds, direct.after(crate::driving::drive_demo), crate::player::smooth_player_facing, roll).chain().before(crate::feel::apply_camera).before(TransformSystems::Propagate))
            .add_systems(PostUpdate, note_steps.after(TransformSystems::Propagate))
            .add_observer(keep);
    }
}

/// Nada en pantalla que no sea la ciudad: ni la mira, ni los avisos, ni los aros de las tiendas.
fn clear_set(mut rings: Query<&mut Visibility, With<crate::marker::Marker>>, mut screens: Query<&mut Node, Without<ChildOf>>) {
    for mut seen in &mut rings {
        seen.set_if_neq(Visibility::Hidden);
    }
    for mut screen in &mut screens {
        if screen.display != Display::None {
            screen.display = Display::None;
        }
    }
}

/// Quita los restos sueltos y el tráfico de donde va a pasar el coche: lo que se derriba antes de grabar no
/// puede volcarlo.
#[allow(clippy::type_complexity)]
fn sweep(mut commands: Commands, film: Res<Film>, mut traffic: Option<ResMut<Traffic>>, cars: Query<(Entity, &AiCar, &Transform)>, loose: Query<(Entity, &RigidBody, &Transform), (Without<PlayerCharacter>, Without<city_physics::vehicle::VehicleSpec>, Without<AiCar>, Without<ChildOf>)>) {
    if film.rolling || film.shot.script.swept.is_empty() {
        return;
    }
    let swept = |at: &Transform| film.shot.script.swept.iter().any(|r| r.contains(at.translation.xz()));
    for (e, body, at) in &loose {
        if *body == RigidBody::Dynamic && swept(at) {
            commands.entity(e).despawn();
        }
    }
    let Some(traffic) = &mut traffic else { return };
    for (e, car, _) in cars.iter().filter(|c| swept(c.2)) {
        traffic.0[car.sim].remove(car.id as u32);
        commands.entity(e).despawn();
    }
}

/// Rompe y aparta lo que un coche ya se ha llevado por delante, con tiempo para que los trozos caigan antes de grabar.
fn ram_before(film: Res<Film>, props: Query<(Entity, &Transform, &Breakable)>, mut done: Local<EntityHashSet>, mut hits: MessageWriter<crate::blast::CarHit>) {
    if film.rolling || film.shot.script.rammed.is_empty() {
        return;
    }
    for (e, t, b) in &props {
        let Some((_, vel)) = film.shot.script.rammed.iter().find(|(zone, _)| zone.contains(t.translation.xz())) else { continue };
        if done.insert(e) && let Some(hit) = crate::blast::CarHit::by_car(e, b.kind, Vec3::new(vel.x, 0.0, vel.y)) {
            hits.write(hit);
        }
    }
}

/// Mueve a los actores según el guion del plano.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn direct(
    mut commands: Commands,
    film: Res<Film>,
    driving: Res<Driving>,
    mut life: ResMut<crate::hud::PlayerHealth>,
    mut cars: Query<(&mut Transform, &mut LinearVelocity, &mut AngularVelocity, &mut VehicleIntent, &city_physics::vehicle::VehicleSpec), Without<PlayerCharacter>>,
    mut lead: Query<(&mut Transform, &mut LinearVelocity, &mut MoveIntent), With<PlayerCharacter>>,
    mut fired: Local<usize>,
    (mut called, visual, mut alert, mut chase): (Local<bool>, Option<Res<CarVisual>>, ResMut<Alert>, ResMut<Chase>),
) {
    let (script, t) = (&film.shot.script, film.t());
    life.hp = 100.0;
    if let Some((mut at, mut speed, mut turn, mut intent, spec)) = driving.0.and_then(|e| cars.get_mut(e).ok()) {
        if let Some((place, yaw, ms)) = script.car.filter(|_| film.asked <= 1) {
            // Espera en su sitio y sale ya en marcha.
            let rot = Quat::from_rotation_y(yaw);
            *at = crate::city::parked(place, rot * Vec3::NEG_Z, spec.rest_y_m, crate::city::AXLE_M);
            (speed.0, turn.0) = (if film.rolling { at.rotation * Vec3::NEG_Z * ms } else { Vec3::ZERO }, Vec3::ZERO);
        }
        if let (true, Some((stars, cars)), Some(visual)) = (film.rolling, &script.police, &visual) {
            if !std::mem::replace(&mut *called, true) {
                for k in 0..*stars {
                    alert.0.report(3_000_000 + u64::from(k), at.translation.to_array());
                }
                for [right, behind, ms] in cars {
                    crate::pursuit::spawn_patrol(&mut commands, visual, *stars, at.with_translation(at.transform_point(Vec3::new(*right, 0.0, *behind))), *ms);
                }
            }
            // No le pierden de vista: así persiguen desde el primer fotograma.
            chase.seen = true;
            alert.0.last_position = Some(at.translation.to_array());
        }
        if let Some(wheel) = script.wheel_at(if film.rolling { t } else { -1.0 }) {
            *intent = wheel;
            if let (true, Some((from, yaw, _))) = (script.straight, script.car) {
                intent.steer = keep_line(&at, from, Quat::from_rotation_y(yaw) * Vec3::NEG_Z);
            }
        } else if script.car.is_some() {
            *intent = VehicleIntent { brake: true, ..default() };
        }
    } else if let Ok((mut at, mut speed, mut intent)) = lead.single_mut() {
        if let Some(feet) = script.lead.filter(|_| !film.rolling) {
            (at.translation, speed.0) = (feet + Vec3::Y * (crate::city::ground(feet) + FLOAT_HEIGHT_M), Vec3::ZERO);
        }
        if film.rolling && !script.walk.is_empty() {
            *intent = script.step_at(t, at.translation);
        }
    }
    while film.rolling && let Some((_, from, to)) = script.missiles.get(*fired).filter(|m| t >= m.0) {
        *fired += 1;
        crate::weapon::spawn_test_missile(&mut commands, *from, (*to - *from).normalize_or(Vec3::NEG_Y));
    }
}

/// Giro del volante para volver a la recta que pasa por `from` hacia `dir`.
fn keep_line(car: &Transform, from: Vec3, dir: Vec3) -> f32 {
    let along = (car.translation - from).dot(dir) + 14.0;
    let to = (from + dir * along - car.translation).with_y(0.0).normalize_or_zero();
    ((car.rotation * Vec3::NEG_Z).cross(to).y * 2.2).clamp(-1.0, 1.0)
}

/// Dónde está aquello a lo que se pega la cámara.
#[derive(SystemParam)]
struct Places<'w, 's> {
    driving: Res<'w, Driving>,
    player: Query<'w, 's, &'static Transform, (With<PlayerCharacter>, Without<MainCamera>)>,
    named: Query<'w, 's, (&'static Name, &'static Transform), (Without<MainCamera>, Without<PlayerCharacter>)>,
    all: Query<'w, 's, &'static Transform, Without<MainCamera>>,
}

impl Places<'_, '_> {
    fn of(&self, anchor: &Anchor, trail: Vec3) -> Option<(Vec3, f32)> {
        let heading = |t: &Transform| {
            let ahead = t.rotation * Vec3::NEG_Z;
            (t.translation, (-ahead.x).atan2(-ahead.z))
        };
        match anchor {
            Anchor::World => Some((Vec3::ZERO, 0.0)),
            // El cuerpo del jugador gira a golpes: solo cuenta dónde está.
            Anchor::Player => self.player.single().ok().map(|t| (t.translation, 0.0)),
            Anchor::Trail => self.player.single().ok().map(|t| {
                // Parado no hay estela: mira a donde mira él.
                let way = (t.translation - trail).with_y(0.0);
                let way = if way.length() > 0.2 { way } else { t.rotation * Vec3::NEG_Z };
                (trail, (-way.x).atan2(-way.z))
            }),
            Anchor::Car => self.driving.0.and_then(|e| self.all.get(e).ok()).map(heading),
            Anchor::Named(name) => self.named.iter().find(|(n, _)| n.as_str() == name).map(|(_, t)| heading(t)),
        }
    }
}

/// Apunta lo que se oye, con el segundo del vídeo y la distancia a la cámara.
fn note_sounds(mut film: ResMut<Film>, mut shots: MessageReader<ShotFired>, mut booms: MessageReader<Explosion>, flats: Query<&Transform, Added<crate::roadblock::Punctured>>, cam: Query<&Transform, With<MainCamera>>, player: Query<&Transform, With<PlayerCharacter>>) {
    let (Ok(cam), me) = (cam.single(), player.single().map(|t| t.translation).unwrap_or_default()) else { return };
    let t = film.t();
    let mut new: Vec<Value> = shots.read().map(|s| json!({"t": t, "que": s.kind.name(), "a_m": s.from.unwrap_or(me).distance(cam.translation)})).collect();
    new.extend(booms.read().map(|b| json!({"t": t, "que": "explosion", "a_m": b.pos.distance(cam.translation), "radio_m": b.radius_m, "en": b.pos.to_array()})));
    new.extend(flats.iter().map(|at| json!({"t": t, "que": "pinchazo", "a_m": at.translation.distance(cam.translation)})));
    if film.rolling {
        film.events.extend(new);
    }
}

/// Apunta en cada fotograma por dónde va el protagonista, dónde tiene los pies y qué lo tapa.
/// Con eso `revisa.py` encuentra los fallos que a ojo se escapan: andar sin avanzar, patinar o que
/// la cámara atraviese una pared.
#[allow(clippy::type_complexity)]
fn note_steps(
    mut film: ResMut<Film>,
    lead: Query<(Entity, &GlobalTransform), With<PlayerCharacter>>,
    body: Query<(Entity, &crate::rocketbox::RocketboxAvatar), With<crate::player::PlayerVisualRoot>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    kids: Query<&Children>,
    bones: Query<(&Name, &GlobalTransform)>,
    space: avian3d::prelude::SpatialQuery,
) {
    if !film.rolling || film.shot.script.walk.is_empty() || film.asked == film.noted {
        return;
    }
    let (Ok((me, at)), Ok((root, avatar)), Ok(cam)) = (lead.single(), body.single(), cam.single()) else { return };
    film.noted = film.asked;
    let bone = |what: &str| kids.iter_descendants(root).filter_map(|e| bones.get(e).ok()).find(|(n, _)| n.as_str().ends_with(what)).map(|(_, t)| t.translation().to_array());
    let (eye, chest) = (cam.translation(), at.translation() + Vec3::Y * 0.3);
    let hidden = Dir3::new(chest - eye).ok().and_then(|way| {
        let skip = avian3d::prelude::SpatialQueryFilter::from_excluded_entities([me]);
        space.cast_ray(eye, way, eye.distance(chest), true, &skip).map(|hit| hit.distance)
    });
    let (speed, air) = avatar.gait();
    let note = json!({"t": (film.asked - 1) as f32 / FPS as f32, "que": "paso", "en": at.translation().to_array(), "piernas_ms": speed, "corre": avatar.running(), "aire": air,
        "izq": bone("L Toe0"), "der": bone("R Toe0"), "tapado_a_m": hidden, "camara": eye.to_array()});
    film.events.push(note);
}

#[allow(clippy::too_many_arguments)]
fn roll(
    mut commands: Commands,
    time: Res<Time<Virtual>>,
    mut fixed: ResMut<Time<Fixed>>,
    mut strategy: ResMut<TimeUpdateStrategy>,
    mut film: ResMut<Film>,
    mut mode: ResMut<CameraMode>,
    mut cam: Query<(&mut Transform, &mut Projection, Option<&mut MotionBlur>), With<MainCamera>>,
    places: Places,
    (show, cue): (Option<Res<Show>>, Option<ResMut<FireCue>>),
    mut exit: MessageWriter<AppExit>,
) {
    let film = &mut *film;
    *mode = CameraMode::Fly;
    let t = film.t();
    // Un paso por fotograma de juego: el de hace TRAIL_S.
    let now = time.elapsed_secs();
    if let Some((at, _)) = places.of(&Anchor::Player, Vec3::ZERO) {
        film.steps.push_back((now, at));
    }
    while film.steps.len() > 1 && film.steps[1].0 <= now - TRAIL_S {
        film.steps.pop_front();
    }
    let trail = film.steps.front().map(|s| s.1).unwrap_or_default();
    if let Ok((mut at, mut lens, blur)) = cam.single_mut()
        && let Some((eye, rot, fov)) = film.shot.camera(t, |a| places.of(a, trail))
    {
        *at = Transform::from_translation(eye).with_rotation(rot);
        if let Projection::Perspective(PerspectiveProjection { fov: f, .. }) = &mut *lens {
            *f = fov;
        }
        if let Some(mut blur) = blur {
            (blur.shutter_angle, blur.samples) = (film.shot.shutter, 12);
        }
    }
    if !film.rolling {
        // Un compás de los bailes dura dos segundos.
        let was = std::mem::replace(&mut film.beat_s, show.as_ref().map_or(0.0, |s| s.clock.rem_euclid(2.0)));
        if time.elapsed_secs() < film.shot.from_s || (film.shot.on_bar && film.beat_s >= was) {
            return;
        }
        film.rolling = true;
        info!("rodaje: acción a los {:.2} s", time.elapsed_secs());
        if let Some(show) = show {
            film.events.push(json!({"t": 0.0, "que": "baile", "a_s": show.clock, "asalto": show.round}));
        }
    }
    if let Some(mut cue) = cue
        && film.shot.fires_s.is_some_and(|s| t >= s)
    {
        cue.0 = true;
    }
    if film.asked < film.shot.frames() {
        if film.asked % (FPS / 4) == 0
            && let Some((at, _)) = places.of(&Anchor::Car, trail)
        {
            film.events.push(json!({"t": t, "que": "coche", "en": at.to_array()}));
        }
        // El siguiente fotograma dura siempre lo mismo, y la física da un paso en cada uno.
        let step = Duration::from_secs_f32(film.shot.pace_at(t) / FPS as f32);
        *strategy = TimeUpdateStrategy::ManualDuration(step);
        fixed.set_timestep(step);
        commands.spawn((Screenshot::primary_window(), Frame(film.asked)));
        film.asked += 1;
    } else if film.got == film.asked && film.writer.is_some() {
        film.pipe = None;
        if let Some(writer) = film.writer.take() {
            let _ = writer.join();
        }
        if let Err(e) = std::fs::write(format!("{}.json", film.out), Value::from(std::mem::take(&mut film.events)).to_string()) {
            error!("rodaje: {e}");
        }
        info!("rodaje: {} fotogramas en {}", film.got, film.out);
        exit.write(AppExit::Success);
    }
}

fn keep(shot: On<ScreenshotCaptured>, frames: Query<&Frame>, mut film: ResMut<Film>) {
    let Ok(frame) = frames.get(shot.entity) else { return };
    let film = &mut *film;
    if film.writer.is_none() {
        use bevy::render::render_resource::TextureFormat as F;
        let pixels = match shot.image.texture_descriptor.format {
            F::Bgra8Unorm | F::Bgra8UnormSrgb => "bgra",
            F::Rgba8Unorm | F::Rgba8UnormSrgb => "rgba",
            other => panic!("rodaje: no sé grabar en {other:?}"),
        };
        let (pipe, thread) = writer(&film.out, shot.image.size(), pixels).unwrap_or_else(|e| panic!("rodaje: no arranca ffmpeg: {e}"));
        (film.pipe, film.writer) = (Some(pipe), Some(thread));
    }
    if let (Some(pipe), Some(data)) = (&film.pipe, &shot.image.data) {
        let _ = pipe.send((frame.0, data.clone()));
    }
    film.got += 1;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(plan: Value) -> Shot {
        Shot::parse(&plan, false).unwrap()
    }

    #[test]
    fn every_planned_shot_can_be_filmed_both_ways() {
        let plans: Value = serde_json::from_str(include_str!("../../../tools/trailer/planos.json")).unwrap();
        let plans = plans.as_object().unwrap();
        assert!(!plans.is_empty());
        for (name, plan) in plans {
            for tall in [false, true] {
                let shot = Shot::parse(plan, tall).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(shot.keys[0].t == 0.0 && shot.seconds <= 30.0 && shot.from_s >= 6.0, "{name}");
            }
        }
    }

    #[test]
    fn camera_moves_between_keys_the_short_way() {
        let shot = shot(json!({"dura": 2, "camara": [
            {"t": 0, "ojo": [0, 1, 0], "mira": [0.1, 1, 5], "fov": 40},
            {"t": 1, "ojo": [2, 1, 0], "mira": [1.9, 1, 5], "fov": 60, "paso": "igual"},
            {"t": 1.5, "ojo": [9, 1, 0], "mira": [9, 1, -5], "paso": "corte"}]}));
        let at = |t: f32| shot.camera(t, |_| Some((Vec3::ZERO, 0.0))).unwrap();
        let (eye, rot, fov) = at(0.5);
        assert!((eye.x - 1.0).abs() < 1e-4 && (fov.to_degrees() - 50.0).abs() < 1e-3);
        assert!((rot * Vec3::NEG_Z).z > 0.99, "da la vuelta entera");
        assert_eq!(at(1.4).0.x, 2.0);
        assert_eq!(at(1.6).0.x, 9.0);
        assert_eq!(at(60.0).0.x, 9.0);
        // Pegada a algo que se mueve y gira.
        let (eye, rot, _) = shot.camera(0.0, |_| Some((Vec3::X * 10.0, std::f32::consts::PI))).unwrap();
        assert!((eye - Vec3::new(10.0, 1.0, 0.0)).length() < 1e-4 && (rot * Vec3::NEG_Z).z < -0.99);
    }

    #[test]
    fn a_cut_can_wait_for_something_that_does_not_exist_yet() {
        let shot = shot(json!({"dura": 2, "camara": [
            {"t": 0, "ojo": [0, 1, 0], "mira": [0, 1, 5]},
            {"t": 1, "en": "a:proyectil", "ojo": [0, 0, 1], "mira": [0, 0, -5], "paso": "corte"}]}));
        let place = |flying: bool| move |a: &Anchor| (*a == Anchor::World || flying).then_some((Vec3::X * 7.0 * f32::from(*a != Anchor::World), 0.0));
        assert_eq!(shot.camera(0.9, place(false)).unwrap().0, Vec3::Y);
        assert_eq!(shot.camera(1.0, place(true)).unwrap().0, Vec3::new(7.0, 0.0, 1.0));
    }

    #[test]
    fn actors_follow_their_script() {
        let s = shot(json!({"camara": [{"t": 0, "ojo": [0, 1, 0], "mira": [0, 1, 5]}],
            "coche": {"en": [380, 170], "rumbo": 90, "kmh": 72}, "volante": [[0, 1, 0, 0, 1], [1.5, 0.2, -1, 1, 0]],
            "camina": [[0, 10, 0, 1], [2, 10, 5, 0]], "misiles": [[1, [0, 1, 0], [5, 1, 0]]], "despeja": [[360, 243, 440, 230]],
            "policia": {"estrellas": 3, "coches": [[-3, 9, 108]]}})).script;
        let (at, yaw, ms) = s.car.unwrap();
        assert_eq!((at, ms), (Vec3::new(380.0, 0.0, 170.0), 20.0));
        assert!((Quat::from_rotation_y(yaw) * Vec3::NEG_Z).distance(Vec3::X) < 1e-5, "rumbo 90 es el este");
        assert!(s.wheel_at(-1.0).is_none() && s.wheel_at(1.0).unwrap().nitro);
        assert_eq!((s.wheel_at(2.0).unwrap().steer, s.wheel_at(2.0).unwrap().handbrake), (-1.0, true));
        assert_eq!((s.step_at(1.0, Vec3::ZERO).direction, s.step_at(1.0, Vec3::ZERO).run), (Vec3::X, true));
        assert_eq!(s.step_at(3.0, Vec3::new(10.0, 0.9, 5.1)).direction, Vec3::ZERO, "ya ha llegado");
        assert_eq!(s.missiles.len(), 1);
        assert_eq!(s.police, Some((3, vec![[-3.0, 9.0, 30.0]])));
        let two = json!({"camara": [{"t": 0, "ojo": [0, 1, 0], "mira": [0, 1, 5]}], "policia": {"estrellas": 3, "coches": [[-3, 9, 108]], "vertical": [[2, 7, 108]]}});
        assert_eq!([false, true].map(|tall| Shot::parse(&two, tall).unwrap().script.police.unwrap().1[0][0]), [-3.0, 2.0]);
        assert!(s.swept[0].contains(Vec2::new(400.0, 236.0)) && !s.swept[0].contains(Vec2::new(388.0, 212.0)));
        assert!(Shot::parse(&json!({"camara": [{"t": 0, "ojo": [0, 1, 0], "mira": [0, 1, 5]}], "volante": [[0, 1]]}), false).is_err());
        let s = Shot::parse(&json!({"camara": [{"t": 0, "ojo": [0, 1, 0], "mira": [0, 1, 5]}], "arrollado": [[376, 149, 380, 150, 0, -4]]}), false).unwrap().script;
        assert!(s.rammed[0].0.contains(Vec2::new(379.0, 149.4)) && s.rammed[0].1 == Vec2::new(0.0, -4.0));
    }

    #[test]
    fn a_pushed_car_steers_back_to_its_line() {
        let car = |x: f32| Transform::from_xyz(x, 0.5, -20.0);
        assert!(keep_line(&car(0.0), Vec3::ZERO, Vec3::NEG_Z).abs() < 1e-4);
        assert!(keep_line(&car(2.0), Vec3::ZERO, Vec3::NEG_Z) > 0.1, "a la derecha de la línea: gira a la izquierda");
        assert!(keep_line(&car(-2.0), Vec3::ZERO, Vec3::NEG_Z) < -0.1);
    }

    #[test]
    fn slow_motion_starts_when_asked() {
        let shot = shot(json!({"camara": [{"t": 0, "ojo": [0, 0, 0], "mira": [0, 0, 1]}], "ritmo": [[1, 0.25], [2, 1]]}));
        assert_eq!([0.5, 1.0, 1.9, 2.5].map(|t| shot.pace_at(t)), [1.0, 0.25, 0.25, 1.0]);
        assert!(Shot::parse(&json!({"camara": []}), false).is_err());
    }

    #[test]
    fn eases_start_and_end_in_place() {
        for ease in [Ease::Even, Ease::Soft, Ease::Whip, Ease::Cut] {
            assert!(ease.at(0.0).abs() < 1e-5 && (ease.at(1.0) - 1.0).abs() < 1e-4, "{ease:?}");
        }
    }
}
