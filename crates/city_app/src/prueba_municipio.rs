//! `OC_PRUEBA=municipio`: recorre los sitios conocidos del municipio, siempre igual, para ver si carga a
//! tiempo y si va fluido. En cada uno espera a que esté todo puesto, da una vuelta entera con la cámara y
//! sigue las calles a [`SPEED`] m/s, como en coche, por el mismo camino cada vez. Deja
//! `logs/municipio.txt` y dos fotos por sitio, `logs/municipio-<sitio>-*.png`.
//!
//! El sitio `vuelta` es otra cosa: llega a la plaza desde lejos, en línea recta y a [`BACK_SPEED`] m/s, para
//! ver si montar un distrito hecho a mano da tirones. La foto de `plaza` lo enseña recién montado.
//!
//! `OC_PRUEBA_CASOS=catedral,puerto` visita solo esos sitios, que son de Palma. En otra ciudad se le dan
//! puntos: `OC_PRUEBA_CASOS=160:95,10700:3050`. Con `OC_NO_VSYNC=1` mide lo que da de sí.

use crate::city;
use crate::player::{CameraMode, MainCamera};
use crate::territory::Outskirts;
use crate::traffic::{AiCar, Traffic};
use crate::witness::Alert;
use avian3d::prelude::{ColliderDisabled, LinearVelocity};
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_sim::traffic::{LaneGraph, LaneId};

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "municipio"))
}

const PLACES: [(&str, [f32; 2]); 8] = [
    (BACK, [1300.0, 128.0]),
    ("plaza", [384.0, 128.0]),
    ("catedral", [647.0, 1236.0]),
    ("bellver", [-955.0, 3174.0]),
    ("aeropuerto", [7070.0, -2088.0]),
    ("platja", [10702.0, -301.0]),
    ("son-moix", [-2188.0, 387.0]),
    ("puerto", [201.0, 2719.0]),
];

/// Un punto cualquiera, `x:z` en metros: así se prueba una ciudad que no está en la lista.
fn point(text: &str) -> Option<(&'static str, [f32; 2])> {
    let (x, z) = text.trim().split_once(':')?;
    let at = [x.parse().ok()?, z.parse().ok()?];
    Some((format!("{x}_{z}").leak(), at))
}

/// La vuelta a la plaza: hasta dónde llega (x) y a qué velocidad.
const BACK: &str = "vuelta";
const BACK_TO_X: f32 = 384.0;
const BACK_SPEED: f32 = 27.8;

/// Segundos que se espera como mucho a que esté todo, que dura la vuelta y que dura el recorrido.
const LOAD_S: f32 = 25.0;
const TURN_S: f32 = 4.0;
const DRIVE_S: f32 = 12.0;
/// A esto se recorren las calles (m/s).
const SPEED: f32 = 20.0;
/// Lo que se pide: fotogramas en el segundo más lento y milisegundos del peor.
const MIN_FPS: usize = 60;
const MAX_MS: f32 = 33.3;

/// Fotogramas de un rato: cuánto duró cada uno (ms).
#[derive(Default)]
struct Frames(Vec<f32>);

impl Frames {
    /// Fotogramas del segundo más lento, el peor fotograma y cuántos pasan de [`MAX_MS`].
    fn worst(&self) -> (usize, f32, usize) {
        let mut slowest = usize::MAX;
        let (mut from, mut sum) = (0, 0.0);
        for (i, ms) in self.0.iter().enumerate() {
            sum += ms;
            while sum - self.0[from] >= 1000.0 {
                sum -= self.0[from];
                from += 1;
            }
            if sum >= 1000.0 {
                slowest = slowest.min(i + 1 - from);
            }
        }
        (if slowest == usize::MAX { 0 } else { slowest }, self.0.iter().copied().fold(0.0, f32::max), self.0.iter().filter(|ms| **ms > MAX_MS).count())
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Step {
    #[default]
    Arrive,
    Load,
    Turn,
    Drive,
}

#[derive(Resource, Default)]
pub struct Municipio {
    places: Option<Vec<(&'static str, [f32; 2])>>,
    place: usize,
    step: Step,
    since: f32,
    /// Carril por el que se va y metros hechos de él.
    on: Option<(usize, LaneId, f32)>,
    photo: bool,
    frames: Frames,
    /// Metros recorridos con y sin suelo debajo.
    way: [f32; 2],
    text: String,
    bad: u32,
    #[cfg(feature = "perfil")]
    hitches: String,
    /// Lo que entró en los últimos fotogramas.
    #[cfg(feature = "perfil")]
    came: std::collections::VecDeque<String>,
}

/// Apunta qué entra en cada fotograma, para explicar los tirones.
#[cfg(feature = "perfil")]
#[allow(clippy::type_complexity)]
pub fn apuntar(
    mut c: ResMut<Municipio>,
    assets: Res<AssetServer>,
    meshes: Res<Assets<Mesh>>,
    mut events: MessageReader<AssetEvent<Mesh>>,
    mut files: MessageReader<AssetEvent<bevy::gltf::Gltf>>,
    new: (Query<(), Added<Mesh3d>>, Query<(), Added<avian3d::prelude::Collider>>, Query<&city_stream::ParcelLayerRoot, Added<city_stream::LayerReady>>),
) {
    let (mut n, mut bytes, mut gone) = (0, 0, 0);
    for e in events.read() {
        match e {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => {
                n += 1;
                bytes += meshes.get(*id).map_or(0, |m| m.get_vertex_buffer_size());
            }
            AssetEvent::Removed { .. } => gone += 1,
            _ => {}
        }
    }
    let files: Vec<String> = files.read().filter_map(|e| if let AssetEvent::Added { id } = e { assets.get_path(*id).map(|p| p.path().iter().rev().take(2).map(|s| s.to_string_lossy()).collect::<Vec<_>>().join("<")) } else { None }).collect();
    let layers: Vec<&str> = new.2.iter().map(|l| l.layer.file_name()).collect();
    c.came.push_back(format!("    entra: {n} mallas de {} KB, salen {gone}; {} piezas a la vista, {} cuerpos; archivos {files:?}; capas {layers:?}", bytes / 1024, new.0.iter().count(), new.1.iter().count()));
    if c.came.len() > 3 {
        c.came.pop_front();
    }
}

impl Municipio {
    fn note(&mut self, ok: bool, line: &str) {
        self.bad += u32::from(!ok);
        let line = format!("{} {line}", if ok { "OK   " } else { "FALLO" });
        info!("MUNICIPIO {line}");
        self.text += &line;
        self.text.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/municipio.txt", &self.text);
    }

    fn go(&mut self, step: Step, now: f32) {
        (self.step, self.since, self.photo, self.frames.0) = (step, now, false, Vec::new());
        #[cfg(feature = "perfil")]
        crate::perfil::reiniciar();
    }

    fn report(&mut self, what: &str) {
        let (fps, ms, long) = self.frames.worst();
        self.note(fps >= MIN_FPS && ms <= MAX_MS, &format!("{what}: {fps} fps en el segundo más lento, peor fotograma {ms:.1} ms, {long} de más de 33 ms, {} en total", self.frames.0.len()));
        // Con `--features perfil`, además, en qué se va el tiempo.
        #[cfg(feature = "perfil")]
        {
            let hitches = std::mem::take(&mut self.hitches);
            self.note(true, &format!("{what}, por sistemas:\n{}{hitches}", crate::perfil::informe(self.frames.0.len(), 60)));
        }
    }
}

fn photo(commands: &mut Commands, name: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/municipio-{name}.png")));
}

/// Avanza `m` metros por los carriles: en los cruces, por donde menos se gira.
fn advance(graph: &LaneGraph, mut id: LaneId, mut s: f32, m: f32) -> Option<(LaneId, f32)> {
    s += m;
    loop {
        let lane = graph.lane(id);
        if s <= lane.length {
            return Some((id, s));
        }
        s -= lane.length;
        let d = Vec2::from(lane.pose_at(lane.length).1);
        let ahead = |l: &LaneId| {
            let l = graph.lane(*l);
            (Vec2::from(l.pose_at(l.length).1).dot(d) * 1000.0) as i32
        };
        id = *lane.next_lanes.iter().max_by_key(|l| (ahead(l), std::cmp::Reverse(l.0)))?;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut c: ResMut<Municipio>,
    (mut mode, mut health, mut alert): (ResMut<CameraMode>, ResMut<crate::hud::PlayerHealth>, ResMut<Alert>),
    (traffic, out): (Res<Traffic>, Option<Res<Outskirts>>),
    mut cam: Query<&mut MainCamera>,
    mut me: Query<(Entity, &mut Transform, &mut LinearVelocity), With<PlayerCharacter>>,
    cars: Query<&AiCar>,
    (all, meshes, pieces, bodies): (Query<Entity>, Query<(), With<Mesh3d>>, Query<(), With<city_stream::StructMesh>>, Query<(), With<avian3d::prelude::Collider>>),
    mut exit: MessageWriter<AppExit>,
) {
    *mode = CameraMode::ThirdPerson;
    *health = default();
    *alert = default();
    let now = real.elapsed_secs();
    let (Ok((body, mut at, mut speed)), Ok(mut cam)) = (me.single_mut(), cam.single_mut()) else { return };
    if now < 10.0 {
        return;
    }
    let c = &mut *c;
    let Some(out) = out else {
        c.note(false, "esta ciudad no tiene municipio");
        exit.write(AppExit::error());
        return;
    };
    let places = c.places.get_or_insert_with(|| {
        let only = std::env::var("OC_PRUEBA_CASOS").unwrap_or_default();
        let known = PLACES.into_iter().filter(|p| only.is_empty() || only.split(',').any(|o| o.trim() == p.0));
        known.chain(only.split(',').filter_map(point)).collect()
    });
    let Some((name, [x, z])) = places.get(c.place).copied() else {
        let bad = c.bad;
        c.note(bad == 0, &format!("{bad} fallos"));
        exit.write(if bad == 0 { AppExit::Success } else { AppExit::error() });
        return;
    };
    let took = now - c.since;
    c.frames.0.push(real.delta_secs() * 1000.0);
    #[cfg(feature = "perfil")]
    if let Some(h) = crate::perfil::fotograma(real.delta_secs_f64() * 1000.0, 40.0)
        && c.step == Step::Drive
        && c.hitches.len() < 30000
    {
        c.hitches += &h;
        c.hitches.push('\n');
        for l in &c.came {
            c.hitches += l;
            c.hitches.push('\n');
        }
    }
    // Lo lleva la prueba: ni cae ni empuja a nadie.
    speed.0 = Vec3::ZERO;
    let mut put = |p: Vec3| at.translation = p + Vec3::Y * FLOAT_HEIGHT_M;
    match c.step {
        Step::Arrive => {
            commands.entity(body).insert(ColliderDisabled);
            let net = city::net(Vec3::new(x, 0.0, z));
            let sim = &traffic.0[net];
            let near = sim.nearest_road_point([x, z]).map(|(l, s, _)| (net, l, s));
            c.on = near;
            c.way = [0.0; 2];
            c.go(Step::Load, now);
        }
        Step::Load => {
            let Some((net, lane, s)) = c.on else {
                c.note(false, &format!("{name}: no hay ninguna calle"));
                c.place += 1;
                c.step = Step::Arrive;
                return;
            };
            let l = traffic.0[net].graph.lane(lane);
            let (p, d) = l.pose_at(s);
            put(city::on_lane(l, p));
            (cam.yaw, cam.pitch) = ((-d[0]).atan2(-d[1]), -0.12);
            let left = out.pending();
            if (took > 1.5 && left == 0) || took > LOAD_S {
                let (_, worst, _) = c.frames.worst();
                c.note(left == 0, &format!("{name} ({:.0}, {:.0}): todo puesto en {took:.1} s, quedan {left}; peor fotograma al llegar {worst:.0} ms", p[0], p[1]));
                photo(&mut commands, &format!("{name}-1"));
                c.go(Step::Turn, now);
            }
        }
        Step::Turn => {
            let Some((net, lane, s)) = c.on else { return };
            let l = traffic.0[net].graph.lane(lane);
            put(city::on_lane(l, l.pose_at(s).0));
            // Los primeros instantes son de la foto.
            if took < 1.0 {
                c.frames.0.clear();
                #[cfg(feature = "perfil")]
                crate::perfil::reiniciar();
                return;
            }
            cam.yaw += std::f32::consts::TAU * real.delta_secs() / TURN_S;
            if took > TURN_S + 1.0 {
                c.report(&format!("{name}, parado y mirando alrededor"));
                c.note(true, &format!("{name}: {} entidades ({} mallas, {} de casas abiertas, {} cuerpos), {} coches con conductor", all.iter().len(), meshes.iter().len(), pieces.iter().len(), bodies.iter().len(), cars.iter().len()));
                c.go(Step::Drive, now);
            }
        }
        Step::Drive if name == BACK => {
            let on = x - BACK_SPEED * took;
            put(city::spot([on, z], 0.0));
            cam.yaw = std::f32::consts::FRAC_PI_2;
            if on < BACK_TO_X {
                c.report(&format!("{name} a la plaza desde {:.0} m, a {BACK_SPEED:.0} m/s", x - BACK_TO_X));
                c.place += 1;
                c.step = Step::Arrive;
            }
        }
        Step::Drive => {
            let Some((net, lane, s)) = c.on else { return };
            let graph = &traffic.0[net].graph;
            let m = SPEED * real.delta_secs().min(0.1);
            let Some((lane, s)) = advance(graph, lane, s, m) else {
                c.note(false, &format!("{name}: la calle no sigue"));
                c.place += 1;
                c.step = Step::Arrive;
                return;
            };
            c.on = Some((net, lane, s));
            let l = graph.lane(lane);
            let (p, d) = l.pose_at(s);
            let floor = city::on_lane(l, p);
            put(floor);
            let want = (-d[0]).atan2(-d[1]);
            let turn = (want - cam.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            cam.yaw += turn * (real.delta_secs() * 4.0).min(1.0);
            c.way[usize::from(!out.is_solid(floor))] += m;
            if !c.photo && took > DRIVE_S * 0.6 {
                c.photo = true;
                photo(&mut commands, &format!("{name}-2"));
                // Guardar la foto cuesta un fotograma que en el juego no existe.
                c.frames.0.pop();
            }
            if took > DRIVE_S {
                let [on, off] = c.way;
                c.report(&format!("{name}, a {SPEED:.0} m/s"));
                c.note(off < 1.0, &format!("{name}: {on:.0} m con el suelo puesto y {off:.0} m sin él, hasta ({:.0}, {:.0})", p[0], p[1]));
                c.place += 1;
                c.step = Step::Arrive;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slowest_second_is_found_wherever_it_starts() {
        let mut f = Frames(vec![10.0; 150]);
        f.0.extend([50.0; 10]);
        f.0.extend([10.0; 150]);
        // Medio segundo de 50 ms y medio de 10 ms: 10 + 50 fotogramas.
        assert_eq!(f.worst(), (60, 50.0, 10));
        assert_eq!(Frames(vec![10.0; 5]).worst().0, 0);
    }

    #[test]
    fn points_are_read_from_the_list() {
        assert_eq!(point(" 160:-95.5"), Some(("160_-95.5", [160.0, -95.5])));
        assert_eq!((point("catedral"), point("1:x")), (None, None));
    }
}
