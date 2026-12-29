//! `OC_PRUEBA=casas`: las casas del municipio, por el mismo camino que al jugar. En cada sitio busca la
//! casa más cercana en la que se pueda entrar, abre la puerta con la E y entra andando. Luego la rompe,
//! guarda, la rompe más, carga y comprueba que vuelve lo guardado; se va lejos hasta que se retira, vuelve
//! y tiene que seguir igual. Deja `logs/casas.txt` y fotos `logs/casas-<sitio>-*.png`.
//!
//! `OC_PRUEBA_CASOS=10702:-301,-2188:387` elige los sitios (x:z). Unos 50 s por sitio.

use crate::city;
use crate::player::{CameraMode, MainCamera};
use crate::savegame::{LoadGameRequest, SaveGameRequest};
use crate::territory::Outskirts;
use crate::weapon::Explosion;
use crate::witness::Alert;
use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};
use city_stream::{Debris, LoadedParcels, PortalPart, PortalPartKind};
use city_types::ParcelId;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "casas"))
}

const PLACES: [[f32; 2]; 4] = [[647.0, 1236.0], [-690.0, 2929.0], [1600.0, -900.0], [-3000.0, -1700.0]];
/// Lo que se espera a que cargue algo (s).
const LOAD_S: f32 = 30.0;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
enum Step {
    #[default]
    Arrive,
    Choose,
    Door,
    Enter,
    Break,
    Saved,
    Loaded,
    Away,
    Back,
}

/// La casa que se prueba.
struct Target {
    id: ParcelId,
    /// Volúmenes, en el mundo.
    outline: Vec<Vec<Vec2>>,
    base: f32,
    /// Hueco de la puerta y hacia dónde queda la calle.
    door: Vec2,
    street: Vec2,
}

#[derive(Resource, Default)]
pub struct Casas {
    place: usize,
    step: Step,
    since: f32,
    shots: usize,
    target: Option<Target>,
    /// Piezas caídas y trozos por el suelo al guardar.
    kept: (Vec<u32>, usize),
    text: String,
    bad: u32,
}

impl Casas {
    fn note(&mut self, ok: bool, line: &str) {
        self.bad += u32::from(!ok);
        let line = format!("{} {line}", if ok { "OK   " } else { "FALLO" });
        info!("CASAS {line}");
        self.text += &line;
        self.text.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/casas.txt", &self.text);
    }

    fn go(&mut self, step: Step, now: f32) {
        (self.step, self.since, self.shots) = (step, now, 0);
    }

    fn next(&mut self, now: f32) {
        self.place += 1;
        self.target = None;
        self.go(Step::Arrive, now);
    }
}

fn photo(commands: &mut Commands, name: String) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/casas-{name}.png")));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut c: ResMut<Casas>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    cfg: Res<crate::config::DestructionConfig>,
    (mut mode, mut health, mut alert): (ResMut<CameraMode>, ResMut<crate::hud::PlayerHealth>, ResMut<Alert>),
    (traffic, out, loaded): (Res<crate::traffic::Traffic>, Option<Res<Outskirts>>, Res<LoadedParcels>),
    mut cam: Query<&mut MainCamera>,
    mut me: Query<&mut Transform, With<PlayerCharacter>>,
    frames: Query<(&PortalPart, &Children)>,
    prims: Query<(&Aabb, &GlobalTransform)>,
    debris: Query<&Debris>,
    (mut blasts, mut save, mut load, mut exit): (MessageWriter<Explosion>, MessageWriter<SaveGameRequest>, MessageWriter<LoadGameRequest>, MessageWriter<AppExit>),
) {
    *mode = CameraMode::ThirdPerson;
    *health = default();
    *alert = default();
    keys.release(KeyCode::KeyW);
    keys.release(KeyCode::KeyE);
    let now = real.elapsed_secs();
    let (Ok(mut at), Ok(mut cam)) = (me.single_mut(), cam.single_mut()) else { return };
    if now < 10.0 {
        return;
    }
    let c = &mut *c;
    let places: Vec<[f32; 2]> = match std::env::var("OC_PRUEBA_CASOS") {
        Ok(v) => v.split(',').filter_map(|p| p.split_once(':')).filter_map(|(x, z)| Some([x.trim().parse().ok()?, z.trim().parse().ok()?])).collect(),
        Err(_) => PLACES.to_vec(),
    };
    let (Some(out), Some([x, z])) = (out, places.get(c.place).copied()) else {
        let bad = c.bad;
        if !c.text.is_empty() && c.step == Step::Arrive {
            c.note(bad == 0, &format!("{bad} fallos"));
            c.go(Step::Back, now);
        }
        exit.write(if bad == 0 { AppExit::Success } else { AppExit::error() });
        return;
    };
    let took = now - c.since;
    let n = c.place + 1;
    let foot = at.translation - Vec3::Y * FLOAT_HEIGHT_M;
    let put = |at: &mut Transform, p: Vec2| at.translation = city::spot([p.x, p.y], FLOAT_HEIGHT_M + 0.05);
    let fallen = |id: ParcelId| -> Option<Vec<u32>> { loaded.0.get(&id).map(|p| p.collapsed().iter().map(|n| n.0).collect()) };
    let pieces = |id: ParcelId| debris.iter().filter(|d| d.parcel == id).count();
    // Paños de la planta baja, los de más cerca de la puerta primero.
    let walls = |t: &Target| -> Vec<Vec3> {
        let Some(p) = loaded.0.get(&t.id) else { return Vec::new() };
        let root = crate::parcel::parcel_transform(&p.placement).with_translation(crate::parcel::parcel_transform(&p.placement).translation.with_y(t.base));
        let mut v: Vec<Vec3> = p.graph.nodes().iter().filter(|n| !n.is_ground_anchor).flat_map(|n| p.graph.boxes(n.id)).filter(|b| b[1] - b[4] / 2.0 < 0.5 && b[4] > 1.5).map(|b| root.transform_point(Vec3::new(b[0], 1.6, b[2]))).collect();
        v.sort_by(|a, b| a.xz().distance(t.door).total_cmp(&b.xz().distance(t.door)));
        v
    };
    let blast = |w: &mut MessageWriter<Explosion>, pos: Vec3| {
        w.write(Explosion { pos, dir: Vec3::ZERO, radius_m: cfg.blast_radius_m, damage: cfg.blast_damage, force: cfg.blast_force });
    };
    // La cámara mira a la fachada desde la calle.
    let look = |cam: &mut MainCamera, d: Vec2| (cam.yaw, cam.pitch) = ((-d.x).atan2(-d.y), 0.12);
    match c.step {
        Step::Arrive => {
            let sim = &traffic.0[city::net(Vec3::new(x, 0.0, z))];
            let p = sim.nearest_road_point([x, z]).map_or([x, z], |(l, s, _)| sim.graph.lane(l).pose_at(s).0);
            put(&mut at, p.into());
            c.go(Step::Choose, now);
        }
        Step::Choose => {
            if took < 3.0 || (out.pending() > 0 && took < LOAD_S) {
                return;
            }
            let mut best: Option<(f32, Target)> = None;
            for (part, children) in frames.iter().filter(|(p, _)| p.kind == PortalPartKind::Frame) {
                let Some((outline, base)) = out.live_house(part.parcel) else { continue };
                let Some((aabb, gt)) = children.iter().find_map(|c| prims.get(c).ok()) else { continue };
                let middle = gt.transform_point(Vec3::from(aabb.center));
                if (middle.y - base - 1.1).abs() > 1.2 {
                    continue;
                }
                // La puerta es plana: su lado fino mira a la calle y al portal.
                let thin = if aabb.half_extents.x < aabb.half_extents.z { Vec3::X } else { Vec3::Z };
                let normal = gt.affine().transform_vector3(thin).xz().normalize_or(Vec2::X);
                let within = |p: Vec2| outline.iter().any(|o| city_sim::layout::inside(o, p));
                let door = middle.xz();
                let Some(street) = [normal, -normal].into_iter().find(|d| !within(door + *d * 1.6) && within(door - *d * 1.6)) else { continue };
                let d = door.distance(foot.xz());
                if best.as_ref().is_none_or(|b| d < b.0) {
                    best = Some((d, Target { id: part.parcel, outline, base, door, street }));
                }
            }
            match best {
                Some((d, t)) => {
                    c.note(true, &format!("{n}: casa {:?} a {d:.0} m, puerta en ({:.1}, {:.1}), cargada en {took:.1} s", t.id, t.door.x, t.door.y));
                    put(&mut at, t.door + t.street * 1.7);
                    look(&mut cam, -t.street);
                    c.target = Some(t);
                    c.go(Step::Door, now);
                }
                None if took > LOAD_S => {
                    c.note(false, &format!("{n}: ninguna casa con puerta a la calle cerca de ({x}, {z})"));
                    c.next(now);
                }
                None => {}
            }
        }
        Step::Door => {
            let Some(t) = &c.target else { return };
            look(&mut cam, -t.street);
            if c.shots == 0 && took > 1.0 {
                c.shots = 1;
                photo(&mut commands, format!("{n}-1-puerta"));
                keys.press(KeyCode::KeyE);
            } else if took > 2.5 {
                c.go(Step::Enter, now);
            }
        }
        Step::Enter => {
            let Some(t) = &c.target else { return };
            let to = t.door - t.street * 2.2 - foot.xz();
            look(&mut cam, -t.street);
            if to.length() > 0.4 && took < 6.0 {
                (cam.yaw, cam.pitch) = ((-to.x).atan2(-to.y), -0.1);
                keys.press(KeyCode::KeyW);
                return;
            }
            if c.shots == 0 {
                c.shots = 1;
                let within = t.outline.iter().any(|o| city_sim::layout::inside(o, foot.xz()));
                let line = format!("{n}: entra andando por la puerta: {} en {took:.1} s, a {:+.2} m del piso", if within { "dentro" } else { "se queda fuera" }, foot.y - t.base);
                c.note(within && (foot.y - t.base).abs() < 0.4, &line);
                photo(&mut commands, format!("{n}-2-dentro"));
            } else if took > 7.5 {
                let spot = t.door + t.street * 5.5;
                look(&mut cam, -t.street);
                put(&mut at, spot);
                c.go(Step::Break, now);
            }
        }
        Step::Break => {
            let Some(t) = &c.target else { return };
            look(&mut cam, -t.street);
            if c.shots < 5 && took > 0.5 + c.shots as f32 * 0.5 {
                if let Some(p) = walls(t).get(c.shots * 2) {
                    blast(&mut blasts, *p);
                }
                c.shots += 1;
            } else if took > 12.0 {
                let id = t.id;
                let kept = (fallen(id).unwrap_or_default(), pieces(id));
                c.note(!kept.0.is_empty(), &format!("{n}: al romperla caen {} piezas y quedan {} trozos", kept.0.len(), kept.1));
                c.kept = kept;
                photo(&mut commands, format!("{n}-3-rota"));
                save.write(SaveGameRequest);
                c.go(Step::Saved, now);
            }
        }
        Step::Saved => {
            let Some(t) = &c.target else { return };
            look(&mut cam, -t.street);
            if c.shots < 3 && took > 1.5 + c.shots as f32 * 0.5 {
                let w = walls(t);
                if let Some(p) = w.get(w.len().saturating_sub(1 + c.shots * 3)) {
                    blast(&mut blasts, *p);
                }
                c.shots += 1;
            } else if took > 7.0 {
                let more = fallen(t.id).unwrap_or_default().len();
                let line = format!("{n}: tras guardar se rompe más: {more} piezas");
                c.note(more > c.kept.0.len(), &line);
                load.write(LoadGameRequest);
                c.go(Step::Loaded, now);
            }
        }
        Step::Loaded | Step::Back => {
            let Some(t) = &c.target else { return };
            look(&mut cam, -t.street);
            let ready = out.live_house(t.id).is_some() && fallen(t.id).is_some();
            if took < 8.0 || (!ready && took < LOAD_S) {
                return;
            }
            let (now_has, left) = (fallen(t.id).unwrap_or_default(), pieces(t.id));
            let back = c.step == Step::Back;
            let what = if back { "al irse lejos y volver" } else { "al cargar" };
            let same = now_has == c.kept.0;
            let line = format!("{n}: {what}: {} piezas caídas de {}, {left} trozos de {}", now_has.len(), c.kept.0.len(), c.kept.1);
            c.note(ready && same, &line);
            photo(&mut commands, format!("{n}-{}", if back { "5-vuelta" } else { "4-cargada" }));
            if back { c.next(now) } else { c.go(Step::Away, now) }
        }
        Step::Away => {
            let Some(t) = &c.target else { return };
            // Que dé tiempo a la foto.
            if took < 1.0 {
                return;
            }
            put(&mut at, t.door + Vec2::new(900.0, 0.0));
            if took > 4.0 && (fallen(t.id).is_none() || took > LOAD_S) {
                let gone = fallen(t.id).is_none();
                let spot = t.door + t.street * 5.5;
                put(&mut at, spot);
                c.note(gone, &format!("{n}: de lejos la casa se retira en {took:.0} s"));
                c.go(Step::Back, now);
            }
        }
    }
}
