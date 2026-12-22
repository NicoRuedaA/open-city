//! Caída articulada: quien sale despedido o muere cae como un cuerpo suelto,
//! con brazos y piernas por su lado, y no como una tabla.
//!
//! Son 15 puntos (caderas, hombros, rodillas…) unidos por distancias fijas,
//! con peso y suelo. La física del juego sigue siendo la de
//! [`KnockedDown`]: aquí solo se decide la postura, y las caderas van adonde
//! va el cuerpo. Los huesos del modelo se orientan hacia esos puntos.

use crate::driving::KnockedDown;
use crate::rocketbox::RocketboxAvatar;
use bevy::app::AnimationSystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use std::collections::HashMap;

const PELVIS: usize = 0;
const NECK: usize = 1;
const HEAD: usize = 2;
const N: usize = 15;
/// Hueso de cada punto. El de la cabeza va en la coronilla (ver `HEAD_M`).
const POINTS: [&str; N] = [
    "Pelvis", "Neck", "Head", "L UpperArm", "L Forearm", "L Hand", "R UpperArm", "R Forearm", "R Hand", "L Thigh", "L Calf", "L Foot", "R Thigh", "R Calf", "R Foot",
];
const HEAD_M: f32 = 0.17;
/// Grosor del cuerpo en cada punto: a qué altura del suelo descansa.
const THICK: [f32; N] = [0.11, 0.11, 0.09, 0.09, 0.05, 0.04, 0.09, 0.05, 0.04, 0.10, 0.07, 0.06, 0.10, 0.07, 0.06];
/// Distancias que no cambian: tronco rígido y huesos de brazos y piernas.
const LINKS: [(usize, usize); 22] = [
    (0, 1), (1, 2), (3, 6), (9, 12), (1, 3), (1, 6), (0, 9), (0, 12), (3, 9), (6, 12), (3, 12), (6, 9), (3, 0), (6, 0),
    (3, 4), (4, 5), (6, 7), (7, 8), (9, 10), (10, 11), (12, 13), (13, 14),
];
/// Distancias mínimas: el cuerpo no se pliega sobre sí mismo.
const APART: [(usize, usize, f32); 10] = [
    (9, 11, 0.42), (12, 14, 0.42), (3, 5, 0.26), (6, 8, 0.26), (2, 0, 0.68), (10, 13, 0.16), (11, 14, 0.16), (2, 3, 0.20), (2, 6, 0.20), (5, 8, 0.12),
];
/// Huesos orientados por dos puntos, tras el tronco: hueso, desde, hasta, padre
/// (`None`: el tronco).
const LIMBS: [(&str, usize, usize, Option<usize>); 9] = [
    ("Head", NECK, HEAD, None),
    ("L UpperArm", 3, 4, None),
    ("L Forearm", 4, 5, Some(1)),
    ("R UpperArm", 6, 7, None),
    ("R Forearm", 7, 8, Some(3)),
    ("L Thigh", 9, 10, None),
    ("L Calf", 10, 11, Some(5)),
    ("R Thigh", 12, 13, None),
    ("R Calf", 13, 14, Some(7)),
];
/// Huesos que siguen a su padre con la postura que tenían.
const STIFF: [&str; 10] = ["Spine", "Spine1", "Spine2", "Neck", "L Clavicle", "R Clavicle", "L Hand", "R Hand", "L Foot", "R Foot"];
/// Tiempo en volver a la postura de pie (s).
const RISE_S: f32 = 0.6;

/// Puntos del cuerpo y su movimiento.
#[derive(Debug, Clone)]
struct Body {
    at: [Vec3; N],
    before: [Vec3; N],
    links: [f32; LINKS.len()],
}

impl Body {
    fn new(at: [Vec3; N], vel: Vec3) -> Self {
        // Un golpe fuerte también lo voltea: la cabeza sale hacia donde va.
        let spin = Vec3::Y.cross(vel.with_y(0.0)) * 0.45;
        let mut before = at;
        for i in 0..N {
            before[i] -= (vel + spin.clamp_length_max(5.0).cross(at[i] - at[PELVIS])) * STEP_S;
        }
        Self { at, before, links: LINKS.map(|(a, b)| at[a].distance(at[b])) }
    }

    /// Un paso con el suelo en `ground` y las caderas cerca de `hips` (en planta).
    fn step(&mut self, ground: f32, hips: Vec3) {
        for i in 0..N {
            let v = (self.at[i] - self.before[i]).clamp_length_max(0.4) * 0.996;
            self.before[i] = self.at[i];
            self.at[i] += v + Vec3::NEG_Y * 9.81 * STEP_S * STEP_S;
        }
        let pull = (hips - self.at[PELVIS]).with_y(0.0) * 0.08;
        self.at.iter_mut().for_each(|p| *p += pull);
        for _ in 0..10 {
            for (k, (a, b)) in LINKS.into_iter().enumerate() {
                self.keep(a, b, self.links[k], false);
            }
            for (a, b, min) in APART {
                self.keep(a, b, min, true);
            }
            for i in 0..N {
                self.at[i].y = self.at[i].y.max(ground + THICK[i]);
            }
        }
        // En el suelo roza y se para.
        for i in 0..N {
            if self.at[i].y <= ground + THICK[i] + 0.005 {
                let slide = self.at[i] - self.before[i];
                self.before[i] = self.at[i] - Vec3::new(slide.x * 0.72, slide.y.min(0.0) * 0.2, slide.z * 0.72);
            }
        }
    }

    fn keep(&mut self, a: usize, b: usize, len: f32, only_apart: bool) {
        let d = self.at[b] - self.at[a];
        let now = d.length().max(1e-4);
        if only_apart && now >= len {
            return;
        }
        let fix = d * ((now - len) / now * 0.5);
        self.at[a] += fix;
        self.at[b] -= fix;
    }

    /// Orientación del tronco: de caderas a cuello y de hombro a hombro.
    fn trunk(&self) -> Quat {
        let up = (self.at[NECK] - self.at[PELVIS]).normalize_or(Vec3::Y);
        let side = (self.at[6] - self.at[3]) + (self.at[12] - self.at[9]);
        let side = (side - up * side.dot(up)).normalize_or(up.any_orthonormal_vector());
        Quat::from_mat3(&Mat3::from_cols(side, up, side.cross(up)))
    }
}

const STEP_S: f32 = 1.0 / 90.0;

#[derive(Component)]
struct Ragdoll {
    body: Body,
    /// Orientación de cada hueso al empezar, y la del tronco.
    trunk: Quat,
    pelvis: Quat,
    limbs: [(Quat, Vec3); LIMBS.len()],
    /// Giro global del padre de cada hueso que cuelga del tronco.
    parents: [Quat; LIMBS.len()],
    stiff: [Quat; STIFF.len()],
    bones: HashMap<String, Entity>,
    ground: f32,
    left_s: f32,
    moving_s: f32,
    pushes: u32,
    /// Tiempo que lleva levantándose.
    rising: Option<f32>,
}

pub struct RagdollPlugin;

impl Plugin for RagdollPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (start, pose).chain().after(AnimationSystems).before(TransformSystems::Propagate).run_if(crate::hud::not_paused));
    }
}

/// Huesos del modelo por nombre, sin el prefijo.
fn find_bones(root: Entity, children: &Query<&Children>, names: &Query<&Name>) -> HashMap<String, Entity> {
    children
        .iter_descendants(root)
        .filter_map(|e| Some((names.get(e).ok()?.strip_prefix("Bip01 ")?.to_string(), e)))
        .filter(|(n, _)| POINTS.contains(&n.as_str()) || STIFF.contains(&n.as_str()))
        .collect()
}

#[allow(clippy::type_complexity)]
fn start(
    mut commands: Commands,
    fallen: Query<(Entity, &KnockedDown), (With<RocketboxAvatar>, Without<Ragdoll>)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    globals: Query<&GlobalTransform>,
    locals: Query<&Transform>,
) {
    for (e, kd) in &fallen {
        let bones = find_bones(e, &children, &names);
        let global = |n: &str| bones.get(n).and_then(|b| globals.get(*b).ok());
        // Lejos o recién aparecido, el modelo puede no estar aún: cae como antes.
        let mut at = [Vec3::ZERO; N];
        if !POINTS.iter().zip(&mut at).all(|(n, p)| global(n).map(|g| *p = g.translation()).is_some()) || at[HEAD].distance(at[PELVIS]) < 0.3 {
            continue;
        }
        at[HEAD] += (at[HEAD] - at[NECK]).normalize_or(Vec3::Y) * HEAD_M;
        let body = Body::new(at, kd.push().1);
        let turn = |n: &str| global(n).map_or(Quat::IDENTITY, |g| g.rotation());
        let limbs = LIMBS.map(|(n, a, b, _)| (turn(n), (at[b] - at[a]).normalize_or(Vec3::Y)));
        let up = LIMBS.map(|(n, ..)| bones.get(n).and_then(|b| parents.get(*b).ok()).and_then(|p| globals.get(p.parent()).ok()).map_or(Quat::IDENTITY, |g| g.rotation()));
        let stiff = STIFF.map(|n| bones.get(n).and_then(|b| locals.get(*b).ok()).map_or(Quat::IDENTITY, |t| t.rotation));
        commands.entity(e).insert(Ragdoll {
            trunk: body.trunk(),
            pelvis: turn("Pelvis"),
            limbs,
            parents: up,
            stiff,
            bones,
            ground: kd.ground_y(),
            left_s: 0.0,
            moving_s: 0.0,
            pushes: kd.push().0,
            rising: None,
            body,
        });
    }
}

fn pose(
    time: Res<Time>,
    mut commands: Commands,
    mut bodies: Query<(Entity, &mut Ragdoll, Option<&KnockedDown>)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut r, down) in &mut bodies {
        let Ok(owner) = transforms.get(e).copied() else { continue };
        let weight = match (down, r.rising) {
            (Some(kd), _) => {
                // Otro golpe en el suelo lo vuelve a lanzar.
                let (pushes, vel) = kd.push();
                if pushes != r.pushes || r.rising.is_some() {
                    r.body = Body { links: r.body.links, ..Body::new(r.body.at, vel) };
                    (r.pushes, r.moving_s, r.rising) = (pushes, 0.0, None);
                }
                // Pasado un rato ya está quieto: no se calcula más.
                r.moving_s += dt;
                r.left_s = if r.moving_s < 6.0 { (r.left_s + dt).min(0.1) } else { 0.0 };
                while r.left_s >= STEP_S {
                    r.left_s -= STEP_S;
                    let ground = r.ground;
                    r.body.step(ground, owner.translation);
                }
                1.0
            }
            (None, t) => {
                let t = t.unwrap_or(0.0) + dt;
                r.rising = Some(t);
                if t >= RISE_S {
                    commands.entity(e).remove::<Ragdoll>();
                    continue;
                }
                let u = 1.0 - t / RISE_S;
                u * u * (3.0 - 2.0 * u)
            }
        };
        // Al cambiar el detalle del modelo, los huesos son otros.
        if r.bones.get("Pelvis").is_none_or(|b| !transforms.contains(*b)) {
            r.bones = find_bones(e, &children, &names);
        }
        let Some(&pelvis) = r.bones.get("Pelvis") else { continue };
        // Del dueño a las caderas, con las posiciones de este fotograma.
        let mut above = Vec::new();
        let mut cur = pelvis;
        while let Ok(p) = parents.get(cur) {
            cur = p.parent();
            if cur == e {
                break;
            }
            above.push(cur);
        }
        let base = above.iter().rev().filter_map(|a| transforms.get(*a).ok()).fold(GlobalTransform::from(owner), |g, t| g * *t);
        let turn = r.body.trunk() * r.trunk.inverse();
        let mut set = |bone: Entity, rot: Quat, at: Option<Vec3>| {
            if let Ok(mut t) = transforms.get_mut(bone) {
                t.rotation = t.rotation.slerp(rot, weight);
                if let Some(at) = at {
                    t.translation = t.translation.lerp(at, weight);
                }
            }
        };
        set(pelvis, base.rotation().inverse() * turn * r.pelvis, Some(base.affine().inverse().transform_point3(r.body.at[PELVIS])));
        for (n, rot) in STIFF.iter().zip(r.stiff) {
            if let Some(b) = r.bones.get(*n) {
                set(*b, rot, None);
            }
        }
        let mut done = [Quat::IDENTITY; LIMBS.len()];
        for (k, (n, a, b, parent)) in LIMBS.into_iter().enumerate() {
            let (rest, dir) = r.limbs[k];
            // Sigue a su padre y luego se dobla hacia su punto, sin retorcerse.
            let (carry, above) = match parent {
                Some(p) => (done[p] * r.limbs[p].0.inverse(), done[p]),
                None => (turn, turn * r.parents[k]),
            };
            let want = (r.body.at[b] - r.body.at[a]).normalize_or(Vec3::Y);
            done[k] = Quat::from_rotation_arc((carry * dir).normalize_or(Vec3::Y), want) * carry * rest;
            if let Some(bone) = r.bones.get(n) {
                set(*bone, above.inverse() * done[k], None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing() -> [Vec3; N] {
        [
            [0.0, 0.95, 0.0], [0.0, 1.5, 0.0], [0.0, 1.78, 0.0], [-0.18, 1.45, 0.0], [-0.22, 1.17, 0.02], [-0.24, 0.9, -0.04],
            [0.18, 1.45, 0.0], [0.22, 1.17, 0.02], [0.24, 0.9, -0.04], [-0.09, 0.93, 0.0], [-0.1, 0.52, -0.02], [-0.1, 0.1, 0.02],
            [0.09, 0.93, 0.0], [0.1, 0.52, -0.02], [0.1, 0.1, 0.02],
        ]
        .map(Vec3::from_array)
    }

    #[test]
    fn a_shot_body_ends_up_lying_still_in_one_piece() {
        for vel in [Vec3::new(1.2, 0.6, 0.0), Vec3::new(0.0, 4.0, -8.0), Vec3::new(-0.3, 0.0, 0.3)] {
            let mut b = Body::new(standing(), vel);
            let mut hips = b.at[PELVIS];
            for k in 0..400 {
                if k < 60 {
                    hips += vel.with_y(0.0) * STEP_S;
                }
                b.step(0.0, hips);
            }
            assert!(b.at.iter().all(|p| p.is_finite() && p.y < 0.55), "{vel}: sigue en pie {:?}", b.at);
            assert!(b.at[NECK].y < 0.35 && b.at[PELVIS].y < 0.3, "{vel}: tronco en el suelo {:?}", b.at);
            for (k, (i, j)) in LINKS.into_iter().enumerate() {
                assert!((b.at[i].distance(b.at[j]) - b.links[k]).abs() < 0.05, "{vel}: hueso {i}-{j} estirado");
            }
            let still = b.at.iter().zip(&b.before).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(still / STEP_S < 0.25, "{vel}: sigue moviéndose a {} m/s", still / STEP_S);
        }
    }

    #[test]
    fn trunk_turns_with_the_body() {
        let b = Body::new(standing(), Vec3::ZERO);
        let turn = Quat::from_euler(EulerRot::YXZ, 0.7, 1.1, -0.4);
        let t = Body::new(standing().map(|p| turn * p), Vec3::ZERO);
        assert!((t.trunk() * b.trunk().inverse()).angle_between(turn) < 1e-3);
    }
}
