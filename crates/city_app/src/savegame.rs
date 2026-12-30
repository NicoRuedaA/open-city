//! Guardar y cargar la partida (F5/F9 o los menús).
//!
//! Va todo junto: quien juega ([`SaveData`]), los edificios ([`crate::save_city`]) y los archivos
//! ([`crate::save_files`]). Solo se da por guardada si se ha escrito entera. A quien juega se le
//! dice en una frase; los detalles van al registro.
//!
//! De quien juega se guarda la posición, la vista, la vida, el chaleco, el dinero, la hora, las
//! armas con sus balas, el nivel de búsqueda y el último coche conducido con sus golpes y mejoras
//! ([`SavedCar`]; taxi, autobús y coches quemados, no). Si guardas conduciendo, al cargar apareces
//! a pie junto al coche. No se guardan el mobiliario urbano roto, el tráfico, la gente, los
//! impactos de bala ni el encargo en marcha.

use crate::blast::Wreck;
use crate::driving::VehicleDamage;
use crate::hud::{Clock, PlayerHealth, Wallet, MAX_ARMOR, MAX_HEALTH};
use crate::minigames::BestAura;
use crate::missions::{BestLap, Mission};
use crate::player::{Driving, MainCamera, Notice};
use crate::roadblock::Punctured;
use crate::save_city::City;
use crate::save_files;
use crate::shop::{fit, Parts, Tuned, MAX_PART};
use crate::traffic::{park_car, CarLook, CarLooks};
use city_render::car_models::RealCar;
use crate::weapon::{Ammo, GripState, WeaponKind, MAX_RESERVE};
use crate::witness::Alert;
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{Vehicle, VehicleSpec};
use std::collections::BTreeMap;

/// Petición de guardar o cargar, además de F5 y F9.
#[derive(Message, Debug, Clone, Copy)]
pub struct SaveGameRequest;
#[derive(Message, Debug, Clone, Copy)]
pub struct LoadGameRequest;

/// Cómo ha acabado una petición, para los menús.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct SaveOutcome {
    pub text: String,
    pub ok: bool,
    pub loaded: bool,
}

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MyCar>()
            .add_message::<SaveGameRequest>()
            .add_message::<LoadGameRequest>()
            .add_message::<SaveOutcome>()
            .add_systems(Update, (remember_car, land.run_if(crate::hud::not_paused)))
            // Al cargar se quitan y ponen edificios y escombros enteros: al final del fotograma,
            // cuando nadie más tiene nada pendiente con ellos, y antes del streaming.
            .add_systems(Last, save_load.before(crate::parcel::apply_streaming).run_if(crate::tourist::playing));
    }
}

/// ¿Hay una partida que se pueda continuar?
pub fn exists() -> bool {
    std::fs::read_to_string(save_files::source().join(save_files::PLAYER_FILE)).is_ok_and(|s| SaveData::from_json(&s).is_some())
}

/// Lo que se guarda de quien juega (`partida.json`). Los edificios van aparte ([`crate::save_city`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SaveData {
    pub pos: [f32; 3],
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub health: f32,
    pub armor: f32,
    pub money: u32,
    pub clock_s: f32,
    pub weapon: WeaponKind,
    pub ammo: [u32; 4],
    pub reserve: [u32; 4],
    pub owned: [bool; 4],
    pub alert_level: u8,
    pub alert_pos: Option<[f32; 3]>,
    /// Mejor vuelta de la contrarreloj (s).
    pub best_lap_s: Option<f32>,
    /// Más aura en cada nivel del minijuego.
    pub best_aura: BTreeMap<String, u32>,
    pub car: Option<SavedCar>,
}

/// Tu último coche, con sus golpes y sus mejoras.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedCar {
    pub stock: VehicleSpec,
    pub look: CarLook,
    /// Carpeta de su modelo, si no es de los que trae el juego.
    pub real: Option<String>,
    pub parts: Parts,
    pub health: f32,
    pub flat: bool,
    pub pos: [f32; 3],
    /// Hacia dónde mira (x, z).
    pub dir: [f32; 2],
}

impl SavedCar {
    fn to_json(&self) -> serde_json::Value {
        let p = self.parts;
        serde_json::json!({
            "model": self.stock.name, "color": self.look.color, "id": self.look.id, "coche": self.real,
            "parts": [p.engine, p.tyres, p.armour, p.nitro],
            "health": self.health, "flat": self.flat, "pos": self.pos, "dir": self.dir,
        })
    }

    fn from_json(v: &serde_json::Value) -> Option<Self> {
        let numbers = |k: &str, n: usize| v.get(k)?.as_array().filter(|a| a.len() == n)?.iter().map(|x| x.as_f64().map(|x| x as f32)).collect::<Option<Vec<f32>>>();
        let model = v.get("model")?.as_str()?;
        let stock = [VehicleSpec::COMPACT, VehicleSpec::SEDAN, VehicleSpec::SUV, VehicleSpec::SPORT, VehicleSpec::TRUCK, VehicleSpec::SCOOTER].into_iter().find(|s| s.name == model)?;
        let (parts, pos, dir) = (numbers("parts", 4)?, numbers("pos", 3)?, numbers("dir", 2)?);
        let level = |i: usize| (parts[i].max(0.0) as u8).min(MAX_PART);
        Some(Self {
            stock,
            look: CarLook { color: v.get("color")?.as_u64()? as usize, id: v.get("id")?.as_u64()? as usize },
            real: v.get("coche").and_then(|c| c.as_str()).map(str::to_owned),
            parts: Parts { engine: level(0), tyres: level(1), armour: level(2), nitro: level(3) },
            health: (v.get("health")?.as_f64()? as f32).clamp(0.05, 1.0),
            flat: v.get("flat")?.as_bool()?,
            pos: [pos[0], pos[1], pos[2]],
            dir: [dir[0], dir[1]],
        })
    }
}

/// Último coche conducido: es el que se guarda.
#[derive(Resource, Debug, Default)]
pub struct MyCar(pub Option<Entity>);

fn remember_car(driving: Res<Driving>, mut mine: ResMut<MyCar>) {
    if driving.0.is_some() && mine.0 != driving.0 {
        mine.0 = driving.0;
    }
}

impl SaveData {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "version": 1,
            "pos": self.pos,
            "cam_yaw": self.cam_yaw,
            "cam_pitch": self.cam_pitch,
            "health": self.health,
            "armor": self.armor,
            "money": self.money,
            "clock_s": self.clock_s,
            "weapon": self.weapon.name(),
            "ammo": self.ammo,
            "reserve": self.reserve,
            "owned": self.owned,
            "alert_level": self.alert_level,
            "alert_pos": self.alert_pos,
            "best_lap_s": self.best_lap_s,
            "best_aura": self.best_aura,
            "car": self.car.as_ref().map(SavedCar::to_json),
        })
    }

    pub fn from_json(s: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(s).ok()?;
        if v.get("version")?.as_u64()? != 1 {
            return None;
        }
        let arr3 = |k: &str| -> Option<[f32; 3]> {
            let a = v.get(k)?.as_array()?;
            if a.len() != 3 {
                return None;
            }
            Some([
                a[0].as_f64()? as f32,
                a[1].as_f64()? as f32,
                a[2].as_f64()? as f32,
            ])
        };
        let ammo_a = v.get("ammo")?.as_array()?;
        if ammo_a.len() != 3 && ammo_a.len() != 4 {
            return None;
        }
        // Partidas de antes del francotirador: el hueco nuevo nace vacío.
        let mut ammo = [0u32; 4];
        for (i, a) in ammo_a.iter().enumerate() {
            ammo[i] = a.as_u64()? as u32;
        }
        // Partidas de antes de la armería: se quedan con todas las armas.
        let list = |k: &str| v.get(k).and_then(|a| a.as_array()).filter(|a| a.len() == 3 || a.len() == 4);
        let reserve = list("reserve").map_or([MAX_RESERVE; 4], |a| std::array::from_fn(|i| a.get(i).and_then(|x| x.as_u64()).unwrap_or(0).min(MAX_RESERVE as u64) as u32));
        let owned = list("owned").map_or([true; 4], |a| std::array::from_fn(|i| a.get(i).and_then(|x| x.as_bool()).unwrap_or(false)));
        Some(Self {
            pos: arr3("pos")?,
            cam_yaw: v.get("cam_yaw")?.as_f64()? as f32,
            cam_pitch: v.get("cam_pitch")?.as_f64()? as f32,
            health: (v.get("health")?.as_f64()? as f32).clamp(1.0, MAX_HEALTH),
            armor: v.get("armor").and_then(|a| a.as_f64()).map_or(MAX_ARMOR, |a| (a as f32).clamp(0.0, MAX_ARMOR)),
            money: v.get("money").and_then(|m| m.as_u64()).map_or(Wallet::default().0, |m| m.min(u32::MAX as u64) as u32),
            clock_s: v.get("clock_s").and_then(|c| c.as_f64()).map_or(Clock::default().0, |c| (c as f32).rem_euclid(86_400.0)),
            weapon: WeaponKind::from_name(v.get("weapon")?.as_str()?)?,
            ammo,
            reserve,
            owned,
            best_lap_s: v.get("best_lap_s").and_then(|b| b.as_f64()).map(|b| b as f32),
            best_aura: v.get("best_aura").and_then(|b| b.as_object()).into_iter().flatten().filter_map(|(k, a)| Some((k.clone(), u32::try_from(a.as_u64()?).ok()?))).collect(),
            car: v.get("car").and_then(SavedCar::from_json),
            alert_level: (v.get("alert_level")?.as_u64()? as u8).min(5),
            alert_pos: match v.get("alert_pos") {
                Some(serde_json::Value::Null) | None => None,
                Some(_) => Some(arr3("alert_pos")?),
            },
        })
    }
}

/// Quien juega y lo suyo.
#[derive(SystemParam)]
struct Me<'w, 's> {
    driving: ResMut<'w, Driving>,
    health: ResMut<'w, PlayerHealth>,
    wallet: ResMut<'w, Wallet>,
    clock: ResMut<'w, Clock>,
    grip: ResMut<'w, GripState>,
    ammo: ResMut<'w, Ammo>,
    alert: ResMut<'w, Alert>,
    mine: ResMut<'w, MyCar>,
    best: ResMut<'w, BestLap>,
    aura: ResMut<'w, BestAura>,
    mission: ResMut<'w, Mission>,
    looks: Option<ResMut<'w, CarLooks>>,
    materials: Option<ResMut<'w, Assets<StandardMaterial>>>,
    player: Query<'w, 's, (Entity, &'static mut Transform, &'static mut Visibility, Option<&'static mut LinearVelocity>), With<PlayerCharacter>>,
    #[allow(clippy::type_complexity)]
    cars: Query<
        'w,
        's,
        (&'static Transform, &'static VehicleSpec, Option<&'static VehicleDamage>, Option<&'static CarLook>, Option<&'static RealCar>, Option<&'static Tuned>, Option<&'static Punctured>),
        (With<Vehicle>, Without<Wreck>, Without<PlayerCharacter>),
    >,
    cam: Query<'w, 's, &'static mut MainCamera>,
}

impl Me<'_, '_> {
    fn capture(&self) -> Option<SaveData> {
        let (_, pt, _, _) = self.player.single().ok()?;
        // Conduciendo se guarda el punto del coche; al cargar, a pie.
        let pos = self.driving.0.and_then(|e| self.cars.get(e).ok()).map_or(pt.translation, |c| c.0.translation - c.0.rotation * Vec3::X * 2.0);
        let car = self.mine.0.and_then(|e| self.cars.get(e).ok()).and_then(|(t, spec, dmg, look, real, tuned, flat)| {
            let whole = flat.map_or(*spec, |f| f.whole());
            let (stock, parts) = tuned.map_or((whole, Parts::default()), |t| (t.stock, t.parts));
            let dir = (t.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z);
            Some(SavedCar { stock, look: *look?, real: real.map(|r| r.name().to_owned()), parts, health: dmg.map_or(1.0, |d| d.health), flat: flat.is_some(), pos: (t.translation - Vec3::Y * spec.rest_y_m).to_array(), dir: [dir.x, dir.z] })
        });
        let (yaw, pitch) = self.cam.single().map_or((0.0, -0.2), |c| (c.yaw, c.pitch));
        Some(SaveData {
            // Donde el suelo está por debajo de 0, también a ras de él.
            pos: above_ground(pos, 0.15).to_array(),
            cam_yaw: yaw,
            cam_pitch: pitch,
            health: self.health.hp,
            armor: self.health.armor,
            money: self.wallet.0,
            clock_s: self.clock.0,
            weapon: self.grip.kind,
            ammo: self.ammo.mag,
            reserve: self.ammo.reserve,
            owned: self.ammo.owned,
            alert_level: self.alert.0.level,
            alert_pos: self.alert.0.last_position,
            best_lap_s: self.best.0,
            best_aura: self.aura.0.clone(),
            car,
        })
    }

    fn restore(&mut self, commands: &mut Commands, d: &SaveData) {
        if let Ok((pe, mut pt, mut vis, vel)) = self.player.single_mut() {
            // Siempre a pie al cargar.
            self.driving.0 = None;
            *vis = Visibility::Inherited;
            commands.entity(pe).remove::<(RigidBodyDisabled, ColliderDisabled)>();
            pt.translation = above_ground(d.pos.into(), 0.0) + Vec3::Y * 0.5;
            pt.rotation = Quat::from_rotation_y(d.cam_yaw);
            if let Some(mut vel) = vel {
                vel.0 = Vec3::ZERO;
            }
            if d.pos[1] > crate::city::ground(d.pos.into()) + UPSTAIRS_M {
                commands.insert_resource(Landing { at: pt.translation, waited_s: 0.0 });
            }
        }
        if let Ok(mut c) = self.cam.single_mut() {
            (c.yaw, c.pitch) = (d.cam_yaw, d.cam_pitch);
        }
        (self.health.hp, self.health.armor) = (d.health, d.armor);
        // Sin regeneración inmediata al cargar: cuenta desde ahora.
        self.health.since_damage_s = 0.0;
        (self.wallet.0, self.clock.0) = (d.money, d.clock_s);
        self.grip.kind = d.weapon;
        (self.ammo.mag, self.ammo.reserve, self.ammo.owned) = (d.ammo, d.reserve, d.owned);
        self.ammo.reloading = None;
        self.best.0 = d.best_lap_s;
        self.aura.0 = d.best_aura.clone();
        // Un encargo a medias no se guarda: se pierde sin cobrar.
        if let Some(m) = &mut self.mission.0 {
            m.left_s = 0.0;
        }
        if let (Some(c), Some(looks), Some(materials)) = (&d.car, &mut self.looks, &mut self.materials) {
            if let Some(old) = self.mine.0.filter(|e| self.cars.contains(*e)) {
                commands.entity(old).despawn();
            }
            let (e, stock) = park_car(commands, looks, materials, c.stock, c.look, c.real.as_deref(), above_ground(c.pos.into(), 0.02), Vec3::new(c.dir[0], 0.0, c.dir[1]).normalize_or(Vec3::NEG_Z));
            let (mut spec, mut dmg) = (stock, VehicleDamage::at(c.health));
            fit(commands, e, Tuned { stock, parts: c.parts }, &mut spec, &mut dmg, c.flat);
            commands.entity(e).insert((spec, dmg));
            self.mine.0 = Some(e);
        }
        self.alert.0.level = d.alert_level;
        self.alert.0.last_position = d.alert_pos;
    }
}

/// Una partida de antes de que la ciudad tuviera cuestas trae alturas de suelo llano: nada queda
/// enterrado, como poco a `y` metros del suelo.
fn above_ground(p: Vec3, y: f32) -> Vec3 {
    p.with_y(p.y.max(crate::city::ground(p) + y))
}

/// Por encima de esta altura (m) hace falta el suelo de un edificio para no caerse.
const UPSTAIRS_M: f32 = 0.6;

/// Partida cargada dentro de un edificio: se espera a que tenga suelo.
#[derive(Resource)]
struct Landing {
    at: Vec3,
    waited_s: f32,
}

fn land(
    mut commands: Commands,
    time: Res<Time>,
    landing: Option<ResMut<Landing>>,
    ray: SpatialQuery,
    old: Query<(), With<crate::parcel::Retired>>,
    mut player: Query<(Entity, &mut Transform, &mut LinearVelocity), With<PlayerCharacter>>,
) {
    let (Some(mut l), Ok((e, mut t, mut vel))) = (landing, player.single_mut()) else { return };
    l.waited_s += time.delta_secs();
    // El edificio retirado conserva su suelo unos fotogramas: no cuenta.
    let floor = l.waited_s > 0.3 && old.is_empty() && ray.cast_ray(l.at, Dir3::NEG_Y, 1.8, true, &SpatialQueryFilter::from_excluded_entities([e])).is_some();
    if floor || l.waited_s > 6.0 {
        commands.remove_resource::<Landing>();
        return;
    }
    t.translation = l.at;
    vel.0 = Vec3::ZERO;
}

#[allow(clippy::too_many_arguments)]
fn save_load(
    keys: Res<ButtonInput<KeyCode>>,
    mut save_req: MessageReader<SaveGameRequest>,
    mut load_req: MessageReader<LoadGameRequest>,
    mut commands: Commands,
    mut me: Me,
    mut city: City,
    mut notice: MessageWriter<Notice>,
    mut outcome: MessageWriter<SaveOutcome>,
    paused: Res<crate::hud::Paused>,
) {
    // Primero se vacían las dos: `||` dejaría peticiones para el fotograma siguiente.
    let (save, load) = (save_req.read().count() > 0, load_req.read().count() > 0);
    let mut say = |text: &str, ok: bool, loaded: bool| {
        // Con un menú abierto ya lo dice el menú, salvo al cargar: entonces se cierra.
        if !paused.active || (ok && loaded) {
            notice.write(Notice(text.into()));
        }
        outcome.write(SaveOutcome { text: text.into(), ok, loaded });
    };
    if save || keys.just_pressed(KeyCode::F5) {
        let Some(data) = me.capture() else { return };
        let (dir, chunks) = (save_files::game(), city.capture());
        let changes: usize = chunks.iter().map(|c| c.log.records.len()).sum();
        let (debris, files) = (chunks.iter().map(|c| c.debris.len()).sum::<usize>(), chunks.len());
        match save_files::write(&dir, data.to_json(), chunks) {
            Ok(()) => {
                info!("partida guardada en {}: {changes} cambios en {files} chunks y {debris} escombros", dir.display());
                say("Partida guardada", true, false);
            }
            Err(e) => {
                error!("no se pudo guardar en {}: {e}", dir.display());
                say(failure(&e), false, false);
            }
        }
    }
    if load || keys.just_pressed(KeyCode::F9) {
        let dir = save_files::source();
        let files = match save_files::read(&dir) {
            Ok(f) => f,
            Err(e) => {
                warn!("no se pudo cargar de {}: {e}", dir.display());
                return say(if e.kind() == std::io::ErrorKind::NotFound { "No hay ninguna partida guardada" } else { "No se ha podido leer la partida" }, false, true);
            }
        };
        let Some(data) = SaveData::from_json(&files.player) else {
            warn!("partida.json no válido en {}", dir.display());
            return say("La partida guardada está dañada y no se puede cargar", false, true);
        };
        me.restore(&mut commands, &data);
        let damaged = city.restore(&mut commands, &files.chunks);
        info!("partida cargada de {}: {damaged} edificios con cambios, {} archivos ilegibles", dir.display(), files.damaged);
        say(if files.damaged == 0 { "Partida cargada" } else { "Partida cargada, pero falta parte de los destrozos" }, true, true);
    }
}

/// El motivo, en una frase.
fn failure(e: &std::io::Error) -> &'static str {
    use std::io::ErrorKind::*;
    match e.kind() {
        StorageFull | QuotaExceeded => "No se ha podido guardar: el disco está lleno",
        PermissionDenied | ReadOnlyFilesystem => "No se ha podido guardar: no hay permiso para escribir en la carpeta de partidas",
        _ => "No se ha podido guardar la partida",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrip() {
        let d = SaveData {
            pos: [388.0, 0.15, 238.0],
            cam_yaw: 0.5,
            cam_pitch: -0.15,
            health: 64.0,
            armor: 35.0,
            money: 1250,
            clock_s: 3600.0,
            weapon: WeaponKind::Pistol,
            ammo: [0, 17, 9, 5],
            reserve: [2, 60, 48, 15],
            owned: [true, false, true, true],
            alert_level: 2,
            alert_pos: Some([388.0, 0.0, 238.0]),
            best_lap_s: Some(48.5),
            best_aura: [("seis_siete/Normal".to_string(), 13_400)].into(),
            car: Some(SavedCar {
                stock: VehicleSpec::SPORT,
                look: CarLook { color: 4, id: 13 },
                real: Some("furgo_vieja".into()),
                parts: Parts { engine: 2, tyres: 1, armour: 3, nitro: 0 },
                health: 0.5,
                flat: true,
                pos: [360.0, 0.0, 182.0],
                dir: [1.0, 0.0],
            }),
        };
        assert_eq!(SaveData::from_json(&d.to_json().to_string()), Some(d));
    }

    #[test]
    fn save_rejects_garbage_and_clamps() {
        assert_eq!(SaveData::from_json("no es json"), None);
        assert_eq!(SaveData::from_json(r#"{"version":2}"#), None);
        let d = SaveData::from_json(
            r#"{"version":1,"pos":[1,2,3],"cam_yaw":0,"cam_pitch":0,"health":999,"weapon":"rifle","ammo":[1,30,12],"alert_level":9,"alert_pos":null}"#,
        )
        .expect("válido");
        assert_eq!(d.health, MAX_HEALTH);
        assert_eq!(d.alert_level, 5);
        assert_eq!(d.alert_pos, None);
        // Partida de antes de que hubiera chaleco, dinero y hora.
        assert_eq!((d.armor, d.money, d.clock_s), (MAX_ARMOR, Wallet::default().0, Clock::default().0));
        // Y de antes de la armería: con todas las armas y sin coche.
        assert_eq!((d.owned, d.reserve, d.best_lap_s, d.best_aura.len(), d.car), ([true; 4], [MAX_RESERVE; 4], None, 0, None));
        // El cargador de tres huecos se extiende con el francotirador vacío.
        assert_eq!(d.ammo, [1, 30, 12, 0]);
    }

    #[test]
    fn three_slot_saves_extend_with_an_empty_sniper_slot() {
        let d = SaveData::from_json(
            r#"{"version":1,"pos":[1,2,3],"cam_yaw":0,"cam_pitch":0,"health":80,"weapon":"sniper","ammo":[0,12,7],"reserve":[3,40,15],"owned":[true,true,true],"alert_level":0,"alert_pos":null}"#,
        )
        .expect("partida de 3 huecos válida");
        assert_eq!(d.weapon, WeaponKind::Sniper);
        assert_eq!(d.ammo, [0, 12, 7, 0]);
        assert_eq!(d.reserve, [3, 40, 15, 0]);
        assert_eq!(d.owned, [true, true, true, false]);
        // Al guardar siempre se escriben los cuatro huecos.
        let json = d.to_json();
        assert_eq!(json["ammo"].as_array().unwrap().len(), 4);
        assert_eq!(json["reserve"].as_array().unwrap().len(), 4);
        assert_eq!(json["owned"].as_array().unwrap().len(), 4);
        // Y un guardado con cuatro huecos vuelve igual.
        let with_sniper = SaveData {
            ammo: [0, 12, 7, 5],
            reserve: [3, 40, 15, 10],
            owned: [true, true, true, true],
            weapon: WeaponKind::Sniper,
            ..d.clone()
        };
        assert_eq!(SaveData::from_json(&with_sniper.to_json().to_string()), Some(with_sniper));
        // Una longitud que no sea 3 ni 4 sigue rechazándose.
        assert_eq!(
            SaveData::from_json(r#"{"version":1,"pos":[1,2,3],"cam_yaw":0,"cam_pitch":0,"health":80,"weapon":"pistol","ammo":[0,12],"alert_level":0}"#),
            None
        );
    }
}
