//! Vehículos que no son una sola caja con cuatro ruedas: con remolque, articulados, de orugas o gigantes.
//!
//! Lo cuenta `conjunto.json`, que deja `tools/conjunto.py`. La física sigue siendo la del coche de delante; lo demás
//! son partes que se enganchan a él: lo arrastrado sigue la trazada de su enganche, sin empujar al que tira, y todo
//! forma una sola caja de choque que se dobla, así que un remolque también tropieza con las paredes.

use crate::car::{Current, TestCar};
use crate::models::{Entry, Garage, Look, Model, Piece, ORIGIN_M};
use crate::vehicle::{Vehicle, VehicleIntent, VehicleSpec};
use avian3d::prelude::*;
use bevy::prelude::*;
use serde::Deserialize;
use std::f32::consts::{PI, TAU};
use std::path::Path;

pub const FILE: &str = "conjunto.json";

/// Dónde se apoya: ancho entre los apoyos, los de delante y los de detrás, y el radio de sus ruedas (m).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Feet {
    #[serde(rename = "via")]
    pub track: f32,
    #[serde(rename = "delante")]
    pub front: f32,
    #[serde(rename = "detras")]
    pub rear: f32,
    #[serde(rename = "radio")]
    pub radius: f32,
}

/// Caja con la que choca (m): el alto y el suelo, desde el asfalto; lo largo, en los ejes del modelo.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Hull {
    #[serde(rename = "ancho")]
    pub width: f32,
    #[serde(rename = "alto")]
    pub top: f32,
    #[serde(rename = "delante")]
    pub front: f32,
    #[serde(rename = "detras")]
    pub rear: f32,
    #[serde(rename = "suelo")]
    pub floor: f32,
}

/// Una parte enganchada a otra (la 0 es el vehículo).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Link {
    #[serde(rename = "carpeta")]
    pub folder: String,
    #[serde(rename = "de")]
    pub to: usize,
    /// El enganche, en los ejes de la otra y en los suyos.
    #[serde(rename = "enganche")]
    pub hitch: Vec3,
    #[serde(rename = "aqui")]
    pub here: Vec3,
    /// La mueve el volante, como en una pala articulada; si no, va arrastrada.
    #[serde(rename = "gira")]
    pub steered: bool,
    /// Lo más que se dobla (grados).
    #[serde(rename = "tope")]
    pub most: f32,
    /// Lleva el color de la chapa.
    #[serde(rename = "pintado")]
    pub painted: bool,
}

/// Una oruga: la malla del eslabón y, en orden de marcha, el sitio de cada uno y su inclinación.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Belt {
    #[serde(rename = "malla")]
    pub mesh: usize,
    #[serde(rename = "parte")]
    pub part: usize,
    #[serde(rename = "sitios")]
    pub spots: Vec<[f32; 4]>,
}

/// El fuelle de un autobús articulado: la malla de un anillo, a cuánto está cada uno y qué parte lo dobla.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Bellows {
    #[serde(rename = "malla")]
    pub mesh: usize,
    #[serde(rename = "remolque")]
    pub link: usize,
    #[serde(rename = "sitios")]
    pub spots: Vec<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Convoy {
    #[serde(rename = "masa_kg")]
    pub mass_kg: f32,
    #[serde(rename = "apoyos")]
    pub feet: Option<Feet>,
    #[serde(rename = "caja")]
    pub hull: Option<Hull>,
    #[serde(rename = "remolques")]
    pub links: Vec<Link>,
    #[serde(rename = "orugas")]
    pub belts: Vec<Belt>,
    #[serde(rename = "fuelles")]
    pub bellows: Vec<Bellows>,
}

/// Una caja más alta que esto (veces su ancho) volcaría: de una grúa solo choca lo de abajo.
const SLIM: f32 = 1.5;

impl Convoy {
    /// Lo que dice la carpeta del vehículo; casi ninguno trae nada.
    pub fn read(dir: &Path) -> Result<(Self, Vec<Model>), String> {
        let path = dir.join(FILE);
        if !path.exists() {
            return Ok(Default::default());
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{FILE}: {e}"))?;
        let out: Self = serde_json::from_str(&text).map_err(|e| format!("{FILE}: {e}"))?;
        // Cada parte cuelga de una anterior: así se colocan todas de una pasada.
        if out.links.iter().enumerate().any(|(i, l)| l.to > i || l.folder.contains(['/', '\\', '.'])) || out.belts.iter().any(|b| b.part > out.links.len() || b.spots.len() < 3) || out.bellows.iter().any(|b| b.link >= out.links.len()) {
            return Err(format!("{FILE}: las partes no encajan"));
        }
        let parts = out.links.iter().map(|l| Model::read(&dir.join(&l.folder)).map_err(|e| format!("{}: {e}", l.folder))).collect::<Result<_, _>>()?;
        Ok((out, parts))
    }

    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }

    pub fn is_tracked(&self) -> bool {
        self.belts.iter().any(|b| b.part == 0)
    }

    /// Gira doblándose por el medio: sus ruedas no se tuercen.
    pub fn bends(&self) -> bool {
        self.links.iter().any(|l| l.steered)
    }

    /// ¿Va esta rueda por dentro de una oruga?
    pub fn on_belt(&self, wheel: Vec3) -> bool {
        self.belts.iter().filter(|b| b.part == 0 && (b.spots[0][0] - wheel.x).abs() < 0.6).any(|b| {
            let (lo, hi) = b.spots.iter().fold((f32::MAX, f32::MIN), |(lo, hi), s| (lo.min(s[2]), hi.max(s[2])));
            (lo..hi).contains(&wheel.z)
        })
    }

    /// El camión corriente, con los apoyos, la caja y el peso de este.
    pub fn fit(&self, spec: VehicleSpec) -> VehicleSpec {
        let (Some(feet), Some(hull)) = (&self.feet, &self.hull) else { return spec };
        let tall = (hull.top - hull.floor).min(hull.width * SLIM).max(0.6);
        let rest_y_m = hull.floor + tall / 2.0;
        let y = feet.radius + spec.travel_m - spec.sag_m - rest_y_m;
        VehicleSpec {
            size_m: Vec3::new(hull.width, tall, hull.rear - hull.front),
            mass_kg: self.mass_kg.max(100.0),
            anchors: spec.anchors.map(|a| Vec3::new(a.x.signum() * feet.track / 2.0, y, if a.z < 0.0 { feet.front } else { feet.rear })),
            wheel_radius_m: feet.radius,
            // Cuanto más estrecho, más abajo el peso, para que no vuelque.
            mass_y_m: (feet.track * 0.35).min(0.9) - rest_y_m,
            rest_y_m,
            ..spec
        }
    }

    /// Lo que la caja y los apoyos están corridos a lo largo respecto al origen del modelo (m).
    pub fn shift(&self) -> (f32, f32) {
        match (&self.hull, &self.feet) {
            (Some(h), Some(f)) => ((h.front + h.rear) / 2.0, (f.front + f.rear) / 2.0),
            _ => (0.0, 0.0),
        }
    }
}

/// Lo que se ha doblado una parte.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Towed {
    pub index: usize,
    /// Por dónde va su eje, en el mundo; nada, recién puesta.
    axle: Option<Vec3>,
    pub yaw: f32,
    pitch: f32,
    /// A cuánto ruedan sus ruedas (m/s).
    pub speed: f32,
}

/// Un eslabón de una oruga.
#[derive(Component)]
struct Shoe {
    belt: usize,
    index: usize,
}

/// Un anillo de un fuelle.
#[derive(Component)]
struct Ring {
    bellows: usize,
    index: usize,
}

/// Las cajas con las que choca, en los ejes del cuerpo: centro, giro y tamaño.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Boxes(pub Vec<(Vec3, Quat, Vec3)>);

/// Lo que se dibuja de más: las partes y las mallas de `conjunto.glb`.
#[derive(Default)]
pub struct Extra {
    pub looks: Vec<Look>,
    meshes: Vec<Handle<Mesh>>,
    rubber: Handle<StandardMaterial>,
}

impl Extra {
    pub fn load(entry: &Entry, tint: [f32; 3], assets: &AssetServer, materials: &mut Assets<StandardMaterial>) -> Self {
        let c = &entry.convoy;
        let looks = c.links.iter().zip(&entry.parts).map(|(l, m)| Look::load(&format!("{}/{}", entry.id, l.folder), m, if l.painted { tint } else { [1.0; 3] }, assets, materials)).collect();
        let count = c.belts.iter().map(|b| b.mesh + 1).chain(c.bellows.iter().map(|b| b.mesh + 1)).max().unwrap_or(0);
        Self {
            looks,
            meshes: (0..count).map(|i| assets.load(bevy::gltf::GltfAssetLabel::Primitive { mesh: i, primitive: 0 }.from_asset(format!("{}://{}/conjunto.glb", car_files::SOURCE, entry.id)))).collect(),
            rubber: if count > 0 { materials.add(StandardMaterial { metallic: 0.2, perceptual_roughness: 0.75, ..default() }) } else { default() },
        }
    }

    /// Como [`Look::loaded`].
    pub fn loaded(&self, assets: &AssetServer) -> Option<bool> {
        let mut all = true;
        for look in &self.looks {
            all &= look.loaded(assets)?;
        }
        for m in &self.meshes {
            match assets.get_load_state(m) {
                Some(bevy::asset::LoadState::Failed(_)) => return None,
                Some(bevy::asset::LoadState::Loaded) => {}
                _ => all = false,
            }
        }
        Some(all)
    }

    /// Cuelga las partes de `parent`, unas de otras. `up` es lo que se sube el modelo ([`Look::spawn`]).
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands, entry: &Entry, up: f32) {
        self.hang(parent, entry, 0, up);
    }

    fn hang(&self, parent: &mut ChildSpawnerCommands, entry: &Entry, part: usize, up: f32) {
        let c = &entry.convoy;
        let bit = |mesh: usize| (Name::new("eslabón"), Piece("rueda"), Mesh3d(self.meshes[mesh].clone()), MeshMaterial3d(self.rubber.clone()));
        for (k, b) in c.belts.iter().enumerate().filter(|(_, b)| b.part == part) {
            for index in 0..b.spots.len() {
                parent.spawn((bit(b.mesh), Shoe { belt: k, index }, shoe(b, index as f32, up)));
            }
        }
        for (k, b) in c.bellows.iter().enumerate().filter(|(_, b)| c.links[b.link].to == part) {
            for index in 0..b.spots.len() {
                parent.spawn((bit(b.mesh), Ring { bellows: k, index }, joint(c.links[b.link].hitch + Vec3::Y * up, Quat::IDENTITY, Vec3::NEG_Z * b.spots[index])));
            }
        }
        for (i, l) in c.links.iter().enumerate().filter(|(_, l)| l.to == part) {
            parent.spawn((Name::new(l.folder.clone()), Towed { index: i, ..default() }, joint(l.hitch + Vec3::Y * up, Quat::IDENTITY, l.here), Visibility::default())).with_children(|p| {
                self.looks[i].spawn(p, &entry.parts[i], 0.0);
                self.hang(p, entry, i + 1, 0.0);
            });
        }
    }
}

/// Una parte cuyo punto `here` queda en `hitch`, girada.
fn joint(hitch: Vec3, turn: Quat, here: Vec3) -> Transform {
    Transform::from_translation(hitch - turn * here).with_rotation(turn)
}

/// Sitio de un eslabón que va por el paso `at` de su oruga.
fn shoe(b: &Belt, at: f32, up: f32) -> Transform {
    let n = b.spots.len();
    let (i, t) = (at.floor(), at - at.floor());
    let [a, b] = [0.0, 1.0].map(|k| b.spots[(i + k).rem_euclid(n as f32) as usize % n]);
    let turn = (b[3] - a[3] + PI).rem_euclid(TAU) - PI;
    let spot = |s: [f32; 4]| Vec3::new(s[0], s[1], s[2]);
    Transform::from_translation(spot(a).lerp(spot(b), t) + Vec3::Y * up).with_rotation(Quat::from_rotation_x(a[3] + turn * t))
}

fn heading(v: Vec3) -> f32 {
    v.x.atan2(v.z)
}

/// Dónde queda el eje de un remolque cuando su enganche pasa a `hitch`: a la misma distancia y en la dirección en la que
/// estaba, sin doblarse más de `most` respecto a `back`, lo que tiene detrás quien tira. Devuelve también lo doblado.
fn follow(hitch: Vec3, axle: Option<Vec3>, back: Vec3, long: f32, most: f32) -> (Vec3, f32) {
    let flat = |v: Vec3| v.with_y(0.0).normalize_or(Vec3::Z);
    let back = flat(back);
    // Si lo han llevado a otro sitio, se pone recto.
    let way = axle.map(|a| (a - hitch).with_y(0.0)).filter(|d| (0.3 * long..2.0 * long + 1.0).contains(&d.length())).map_or(back, flat);
    let yaw = ((heading(way) - heading(back) + PI).rem_euclid(TAU) - PI).clamp(-most, most);
    (hitch + Quat::from_rotation_y(yaw) * back * long, yaw)
}

/// Del enganche al centro de sus ejes (m); negativo, si va por delante.
fn reach(link: &Link, model: &Model) -> f32 {
    model.wheels.iter().map(|w| w.z).sum::<f32>() / model.wheels.len().max(1) as f32 - link.here.z
}

pub struct ConvoyPlugin;

impl Plugin for ConvoyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, pivot).add_systems(Update, (tow, belts, rings, harden).chain().after(crate::car::Placed));
    }
}

/// Una máquina de orugas gira en el sitio si no se le da gas: una va hacia delante y la otra hacia atrás.
fn pivot(time: Res<Time>, garage: Res<Garage>, current: Res<Current>, mut cars: Query<(&Vehicle, &VehicleIntent, &mut AngularVelocity, &mut LinearVelocity), With<TestCar>>) {
    let Some((entry, (v, intent, mut w, mut vel))) = garage.cars.get(current.index).zip(current.entity.and_then(|e| cars.get_mut(e).ok())) else { return };
    let turning = intent.steer.abs() > 0.1 && intent.throttle.abs() < 0.05 && !intent.brake && !intent.handbrake;
    if entry.convoy.is_tracked() && turning && v.speed_ms.abs() < 1.5 && v.grounded.iter().filter(|g| **g).count() > 2 {
        let ease = 1.0 - (-time.delta_secs() * 8.0).exp();
        w.y += (intent.steer * PIVOT - w.y) * ease;
        let still = vel.0 * (1.0 - ease);
        vel.0 = still.with_y(vel.0.y);
    }
}

/// Lo que gira en el sitio (rad/s).
const PIVOT: f32 = 0.6;

#[allow(clippy::type_complexity)]
fn tow(
    time: Res<Time>,
    garage: Res<Garage>,
    current: Res<Current>,
    spatial: SpatialQuery,
    bodies: Query<&RigidBody>,
    mut cars: Query<(&Transform, &Vehicle, &mut Boxes), (With<TestCar>, Without<Towed>)>,
    mut parts: Query<(&mut Towed, &mut Transform), Without<TestCar>>,
) {
    let Some((entry, (car, v, mut boxes))) = garage.cars.get(current.index).zip(current.entity.and_then(|e| cars.get_mut(e).ok())) else { return };
    let c = &entry.convoy;
    let up = ORIGIN_M - entry.stock().rest_y_m;
    let filter = SpatialQueryFilter::from_excluded_entities(current.entity);
    let mut state: Vec<Option<(Mut<Towed>, Mut<Transform>)>> = c.links.iter().map(|_| None).collect();
    for (t, at) in &mut parts {
        let i = t.index;
        if let Some(slot) = state.get_mut(i) {
            *slot = Some((t, at));
        }
    }
    // Cada parte, en los ejes del cuerpo.
    let mut poses = vec![Transform::from_xyz(0.0, up, 0.0)];
    let mut speeds = vec![v.speed_ms];
    let mut hard = vec![(Vec3::Z * c.shift().0, Quat::IDENTITY, entry.spec().size_m)];
    let ease = 1.0 - (-time.delta_secs() * 10.0).exp();
    for ((l, m), slot) in c.links.iter().zip(&entry.parts).zip(state) {
        let Some((mut t, mut at)) = slot else { return };
        let mut asphalt = None;
        let parent = poses[l.to];
        let world = Transform { scale: Vec3::ONE, ..*car } * parent;
        let long = reach(l, m);
        if l.steered {
            // La de delante tuerce hacia donde se gira, y la de detrás, al revés.
            t.yaw = (v.steer_angle * 1.2).clamp(-l.most.to_radians(), l.most.to_radians()) * -long.signum();
            t.pitch = 0.0;
        } else {
            let long = long.max(0.5);
            let hitch = world.transform_point(l.hitch);
            let (axle, yaw) = follow(hitch, t.axle, world.rotation * Vec3::Z, long, l.most.to_radians());
            // Sus ruedas, en el suelo: en una cuesta se dobla también hacia arriba o hacia abajo.
            let from = axle.with_y(hitch.y + 4.0);
            let ground = spatial.cast_ray_predicate(from, Dir3::NEG_Y, 12.0, true, &filter, &|e| bodies.get(e).is_ok_and(|b| b.is_static())).map(|h| from.y - h.distance);
            asphalt = ground;
            if let Some(ground) = ground {
                let drop = (hitch.y - (l.here.y + ORIGIN_M) - ground) / long;
                let line = world.rotation * Quat::from_rotation_y(yaw) * Vec3::Z;
                let want = (drop.clamp(-0.6, 0.6).asin() - (-line.y).clamp(-1.0, 1.0).asin()).clamp(-0.5, 0.5);
                t.pitch = if t.axle.is_none() { want } else { t.pitch + (want - t.pitch) * ease };
            }
            // Si al doblarse se mete en una pared, se queda como estaba: ya empujará la caja entera.
            let stuck = t.axle.is_some() && (yaw - t.yaw).abs() > 1e-4 && {
                let pose = parent * joint(l.hitch, Quat::from_rotation_y(yaw) * Quat::from_rotation_x(t.pitch), l.here);
                clear_of(crate_of(l, m, &pose), car, asphalt).is_some_and(|(at, turn, size)| {
                    let size = (size - Vec3::splat(0.1)).max(Vec3::splat(0.1));
                    let hits = spatial.shape_intersections(&Collider::cuboid(size.x, size.y, size.z), car.transform_point(at), car.rotation * turn, &filter);
                    hits.into_iter().any(|e| bodies.get(e).is_ok_and(|b| b.is_static()))
                })
            };
            if stuck {
                t.axle = Some(hitch + Quat::from_rotation_y(t.yaw) * (world.rotation * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z) * long);
            } else {
                (t.axle, t.yaw) = (Some(axle), yaw);
            }
        }
        let turn = Quat::from_rotation_y(t.yaw) * Quat::from_rotation_x(t.pitch);
        let lift = if l.to == 0 { up } else { 0.0 };
        *at = joint(l.hitch + Vec3::Y * lift, turn, l.here);
        let pose = parent * joint(l.hitch, turn, l.here);
        t.speed = speeds[l.to] * t.yaw.cos();
        speeds.push(t.speed);
        if !l.steered {
            hard.extend(clear_of(crate_of(l, m, &pose), car, asphalt));
        }
        poses.push(pose);
    }
    // Rehacerla despierta los contactos: solo si se ha movido algo.
    let moved = |a: &(Vec3, Quat, Vec3), b: &(Vec3, Quat, Vec3)| a.0.distance(b.0) > 0.01 || a.1.angle_between(b.1) > 0.004 || a.2 != b.2;
    if !c.is_plain() && (boxes.0.len() != hard.len() || boxes.0.iter().zip(&hard).any(|(a, b)| moved(a, b))) {
        boxes.0 = hard;
    }
}

/// La caja de un remolque: por encima de sus bajos, y empezando algo por detrás del enganche para poder doblarse.
fn crate_of(l: &Link, m: &Model, pose: &Transform) -> (Vec3, Quat, Vec3) {
    let (lo, hi) = m.bounds();
    let track = m.wheels.iter().map(|w| w.x.abs()).fold(0.0, f32::max);
    let width = (hi.x - lo.x).min(2.0 * track + 0.4).max(0.4);
    let hitch = l.here.y + ORIGIN_M;
    // Un semirremolque va por encima del camión.
    let floor = if hitch > 0.9 { 1.1 } else { 0.45 } - ORIGIN_M;
    let top = hi.y.min(floor + width * SLIM).max(floor + 0.3);
    let front = lo.z.max(l.here.z + width * 0.5).min(hi.z - 0.5);
    let middle = Vec3::new(0.0, (floor + top) / 2.0, (front + hi.z) / 2.0);
    (pose.transform_point(middle), pose.rotation, Vec3::new(width, top - floor, hi.z - front))
}

/// La caja, recortada por abajo para que no roce el suelo: es una sola pieza con la de quien tira, y se quedarían las
/// dos apoyadas en ella con las ruedas en el aire. Volcado, entera.
fn clear_of((at, turn, size): (Vec3, Quat, Vec3), car: &Transform, ground: Option<f32>) -> Option<(Vec3, Quat, Vec3)> {
    let Some(ground) = ground.filter(|_| (car.rotation * Vec3::Y).y > 0.7) else { return Some((at, turn, size)) };
    let low = |x: f32, z: f32| (car.translation + car.rotation * (at + turn * Vec3::new(x * size.x, -size.y, z * size.z) / 2.0)).y;
    let lowest = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(x, z)| low(x, z)).into_iter().fold(f32::MAX, f32::min);
    let cut = (ground + 0.35 - lowest).max(0.0);
    (size.y - cut > 0.2).then(|| (at + turn * Vec3::Y * cut / 2.0, turn, size - Vec3::Y * cut))
}

/// Pone al cuerpo la caja de choque de todas sus partes juntas.
fn harden(garage: Res<Garage>, current: Res<Current>, mut cars: Query<(&Boxes, &VehicleSpec, &mut Collider, &mut CenterOfMass), Changed<Boxes>>) {
    let Some((entry, (boxes, spec, mut collider, mut center))) = garage.cars.get(current.index).zip(current.entity.and_then(|e| cars.get_mut(e).ok())) else { return };
    if boxes.0.is_empty() {
        return;
    }
    *collider = Collider::compound(boxes.0.iter().map(|(at, turn, size)| (*at, *turn, Collider::cuboid(size.x, size.y, size.z))).collect());
    center.0 = Vec3::new(0.0, spec.mass_y_m, entry.convoy.shift().1);
}

/// Lo que cuesta girarlo: solo cuenta el que tira, no lo que arrastra.
pub fn inertia(spec: &VehicleSpec) -> AngularInertia {
    let s = spec.size_m * spec.size_m;
    AngularInertia::new(Vec3::new(s.y + s.z, s.x + s.z, s.x + s.y) * spec.mass_kg / 12.0)
}

fn belts(time: Res<Time>, garage: Res<Garage>, current: Res<Current>, cars: Query<(&Vehicle, &AngularVelocity)>, mut shoes: Query<(&Shoe, &mut Transform)>, mut gone: Local<(Option<Entity>, Vec<f32>)>) {
    let Some((entry, (v, w))) = garage.cars.get(current.index).zip(current.entity.and_then(|e| cars.get(e).ok())) else { return };
    let c = &entry.convoy;
    if c.belts.is_empty() {
        return;
    }
    if gone.0 != current.entity {
        *gone = (current.entity, vec![0.0; c.belts.len()]);
    }
    for (b, at) in c.belts.iter().zip(&mut gone.1) {
        let step = b.spots.iter().zip(b.spots.iter().cycle().skip(1)).map(|(a, b)| Vec3::from_slice(a).distance(Vec3::from_slice(b))).sum::<f32>() / b.spots.len() as f32;
        // Girando, la de fuera corre más.
        *at = (*at + (v.speed_ms + w.y * b.spots[0][0]) * time.delta_secs() / step.max(0.01)).rem_euclid(b.spots.len() as f32);
    }
    let up = ORIGIN_M - entry.stock().rest_y_m;
    for (s, mut t) in &mut shoes {
        if let Some((b, at)) = c.belts.get(s.belt).zip(gone.1.get(s.belt)) {
            *t = shoe(b, s.index as f32 + at, if b.part == 0 { up } else { 0.0 });
        }
    }
}

fn rings(garage: Res<Garage>, current: Res<Current>, parts: Query<&Towed>, mut rings: Query<(&Ring, &mut Transform)>) {
    let Some(entry) = garage.cars.get(current.index) else { return };
    let c = &entry.convoy;
    let up = ORIGIN_M - entry.stock().rest_y_m;
    for (r, mut t) in &mut rings {
        let Some(b) = c.bellows.get(r.bellows) else { continue };
        let Some(bend) = parts.iter().find(|p| p.index == b.link) else { continue };
        let l = &c.links[b.link];
        let share = (r.index + 1) as f32 / (b.spots.len() + 1) as f32;
        let turn = Quat::from_rotation_y(bend.yaw * share) * Quat::from_rotation_x(bend.pitch * share);
        *t = joint(l.hitch + Vec3::Y * if l.to == 0 { up } else { 0.0 }, turn, Vec3::NEG_Z * b.spots[r.index]);
    }
}

/// Quita las partes de antes y las cuelga de nuevo, `up` metros más arriba.
pub fn rehang(commands: &mut Commands, chassis: Entity, look: &Look, extra: &Extra, entry: &Entry, up: f32) {
    commands.entity(chassis).despawn_children().with_children(|p| {
        look.spawn(p, &entry.model, up);
        extra.spawn(p, entry, up);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un remolque de 4 m tras un enganche que va recto, da una curva y sale recto.
    #[test]
    fn a_trailer_cuts_the_corner_and_straightens_out() {
        let (mut axle, mut yaw, mut worst) = (None, 0.0, 0.0f32);
        let (mut at, mut turn) = (Vec3::ZERO, 0.0f32);
        for i in 0..4000 {
            if (500..1500).contains(&i) {
                turn += 0.0015;
            }
            let ahead = Quat::from_rotation_y(turn) * Vec3::NEG_Z;
            at += ahead * 0.02;
            let (a, y) = follow(at, axle, -ahead, 4.0, 1.2);
            assert!((a.distance(at) - 4.0).abs() < 1e-3);
            (axle, yaw) = (Some(a), y);
            worst = worst.max(y.abs());
        }
        // En una curva de 13,3 m de radio, el seno de lo que se dobla es 4 / 13,3.
        assert!((worst - (4.0f32 / 13.33).asin()).abs() < 0.03, "{worst}");
        assert!(yaw.abs() < 0.01, "{yaw}");
    }

    #[test]
    fn backing_up_folds_it_only_to_its_limit() {
        let mut axle = Some(Vec3::new(0.05, 0.0, 4.0));
        let mut yaw = 0.0;
        for i in 0..3000 {
            let (a, y) = follow(Vec3::Z * 0.01 * i as f32, axle, Vec3::Z, 4.0, 1.0);
            (axle, yaw) = (Some(a), y);
        }
        assert!((yaw - 1.0).abs() < 1e-3, "{yaw}");
    }

    #[test]
    fn a_trailer_taken_elsewhere_starts_straight() {
        let (a, yaw) = follow(Vec3::X * 300.0, Some(Vec3::ZERO), Vec3::Z, 4.0, 1.0);
        assert_eq!((a, yaw), (Vec3::new(300.0, 0.0, 4.0), 0.0));
    }

    #[test]
    fn the_crate_never_props_up_the_vehicle() {
        let car = Transform::from_xyz(0.0, 1.9, 0.0).with_rotation(Quat::from_rotation_x(-0.2));
        let tilted = (Vec3::new(0.0, 0.0, 9.0), Quat::from_rotation_x(0.5), Vec3::new(2.5, 2.8, 6.0));
        let (at, turn, size) = clear_of(tilted, &car, Some(0.0)).unwrap();
        for (x, z) in [(-0.5, -0.5), (0.5, 0.5)] {
            assert!(car.transform_point(at + turn * (size * Vec3::new(x, -0.5, z))).y > 0.34);
        }
        assert_eq!(clear_of(tilted, &car, None), Some(tilted), "en el aire, entera");
        let flat = (Vec3::new(0.0, 0.0, 9.0), Quat::IDENTITY, Vec3::new(2.5, 2.0, 6.0));
        assert_eq!(clear_of(flat, &Transform::from_xyz(0.0, 1.9, 0.0), Some(0.0)), Some(flat));
    }

    #[test]
    fn shoes_go_round_and_back_to_their_place() {
        let b = Belt { mesh: 0, part: 0, spots: vec![[1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 1.0, 3.0], [1.0, 1.0, 1.0, -3.0], [1.0, 1.0, 0.0, -0.1]] };
        assert_eq!(shoe(&b, 1.0, 0.0), shoe(&b, 5.0, 0.0));
        assert!((shoe(&b, 0.5, 0.0).translation - Vec3::new(1.0, 0.0, 0.5)).length() < 1e-6);
        // De 3 a −3 rad se va por el lado corto.
        let half = shoe(&b, 1.5, 0.0).rotation;
        assert!(half.angle_between(Quat::from_rotation_x(PI)) < 1e-3);
    }
}
