//! Caída articulada: quien sale despedido o muere cae como un cuerpo, no como
//! una tabla ni como un trapo.
//!
//! Son 17 puntos (caderas, hombros, rodillas…) unidos por distancias fijas,
//! cada uno con su peso. Lo que lo distingue de una tela:
//! - rodillas, codos, cuello y tobillos doblan solo hacia donde doblan;
//! - los músculos aguantan la postura un instante y ceden poco a poco, una
//!   pierna antes que la otra;
//! - las articulaciones rozan: brazos y piernas no se agitan sueltos.
//!
//! El cuerpo se mueve solo, choca con suelo, bordillos y paredes, y arrastra
//! consigo a su dueño ([`KnockedDown`]). Los huesos del modelo se orientan
//! hacia los puntos.

use crate::driving::KnockedDown;
use crate::figures::RocketboxAvatar;
use avian3d::prelude::{RigidBody, SpatialQuery, SpatialQueryFilter};
use bevy::app::AnimationSystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use std::collections::HashMap;

const PELVIS: usize = 0;
const NECK: usize = 1;
const HEAD: usize = 2;
const N: usize = 17;
/// Hueso de cada punto. El de la cabeza va en la coronilla (ver `HEAD_M`).
const POINTS: [&str; N] = [
    "Pelvis", "Neck", "Head", "L UpperArm", "L Forearm", "L Hand", "R UpperArm", "R Forearm", "R Hand", "L Thigh", "L Calf", "L Foot", "R Thigh", "R Calf", "R Foot", "L Toe0",
    "R Toe0",
];
const HEAD_M: f32 = 0.17;
/// Grosor del cuerpo en cada punto: a qué altura del suelo descansa.
const THICK: [f32; N] = [0.11, 0.11, 0.09, 0.09, 0.05, 0.04, 0.09, 0.05, 0.04, 0.10, 0.07, 0.06, 0.10, 0.07, 0.06, 0.03, 0.03];
/// Peso que lleva cada punto (kg): el tronco manda y las manos lo siguen.
const MASS: [f32; N] = [16.0, 14.0, 5.0, 6.0, 2.0, 1.2, 6.0, 2.0, 1.2, 8.0, 5.0, 2.0, 8.0, 5.0, 2.0, 0.8, 0.8];
/// Distancias que no cambian: tronco y huesos de brazos y piernas.
const LINKS: [(usize, usize); 20] = [
    (0, 1), (1, 2), (3, 6), (9, 12), (1, 3), (1, 6), (0, 9), (0, 12), (3, 0), (6, 0), (9, 1), (12, 1),
    (3, 4), (4, 5), (6, 7), (7, 8), (9, 10), (10, 11), (12, 13), (13, 14),
];
const TOES: [(usize, usize); 2] = [(11, 15), (14, 16)];
/// De hombro a cadera: ceden un poco, lo que gira la cintura.
const WAIST: [(usize, usize); 4] = [(3, 9), (6, 12), (3, 12), (6, 9)];
const WAIST_GIVE: f32 = 0.018;
/// Distancias mínimas entre puntos: no se atraviesa a sí mismo.
const APART: [(usize, usize, f32); 7] = [(10, 13, 0.15), (11, 14, 0.13), (10, 14, 0.13), (11, 13, 0.13), (5, 8, 0.10), (5, 2, 0.17), (8, 2, 0.17)];
/// Lo que se apartan del eje del tronco codos, manos, rodillas y pies.
const CLEAR: [(usize, f32); 8] = [(4, 0.19), (5, 0.17), (7, 0.19), (8, 0.17), (10, 0.20), (11, 0.20), (13, 0.20), (14, 0.20)];
const LIMB_N: usize = 11;
/// Huesos orientados por dos puntos, tras el tronco: hueso, desde, hasta, padre
/// (`None`: el tronco) y lado (−1 izquierdo, 1 derecho).
const LIMBS: [(&str, usize, usize, Option<usize>, f32); LIMB_N] = [
    ("Head", NECK, HEAD, None, 0.0),
    ("L UpperArm", 3, 4, None, -1.0),
    ("L Forearm", 4, 5, Some(1), -1.0),
    ("R UpperArm", 6, 7, None, 1.0),
    ("R Forearm", 7, 8, Some(3), 1.0),
    ("L Thigh", 9, 10, None, -1.0),
    ("L Calf", 10, 11, Some(5), -1.0),
    ("R Thigh", 12, 13, None, 1.0),
    ("R Calf", 13, 14, Some(7), 1.0),
    ("L Foot", 11, 15, Some(6), -1.0),
    ("R Foot", 14, 16, Some(8), 1.0),
];
/// Columna: de las caderas a los hombros se reparte el giro de la cintura.
const SPINE: [&str; 3] = ["Spine", "Spine1", "Spine2"];
/// Huesos que siguen a su padre con la postura que tenían.
const STIFF: [&str; 5] = ["Neck", "L Clavicle", "R Clavicle", "L Hand", "R Hand"];
/// Tiempo en volver a la postura de pie (s).
const RISE_S: f32 = 0.6;
const STEP_S: f32 = 1.0 / 90.0;
/// Tiempo que tarda en asentarse una vez tendido (s).
const SETTLE_S: f32 = 1.8;
/// Parte de cada corrección de una articulación que no da velocidad.
const CALM: f32 = 0.6;
/// Por debajo de esta velocidad (m/s) es un tiro: no lo levanta del suelo.
const SHOT_MS: f32 = 2.5;

/// Hasta dónde llega una articulación: mínimo y máximo de la dirección del
/// hueso hacia fuera, a lo largo del que lo sujeta (hacia los pies) y hacia delante.
type Reach = [(f32, f32); 3];

fn reach(limb: usize) -> Reach {
    match limb {
        // Cabeza: aquí «a lo largo» es hacia arriba.
        0 => [(-0.45, 0.45), (0.6, 1.0), (-0.45, 0.6)],
        1 | 3 => [(-0.25, 1.0), (-0.55, 1.0), (-0.6, 1.0)],
        // Codo y rodilla: bisagras contrarias.
        2 | 4 => [(-0.45, 0.35), (-0.8, 1.0), (0.0, 1.0)],
        5 | 7 => [(-0.2, 0.6), (-0.3, 1.0), (-0.5, 1.0)],
        6 | 8 => [(-0.12, 0.12), (-0.88, 1.0), (-1.0, 0.0)],
        _ => [(-0.25, 0.25), (-0.25, 0.9), (0.4, 1.0)],
    }
}

/// Postura floja a la que tiende cada hueso al ceder los músculos.
fn slack(limb: usize) -> Vec3 {
    match limb {
        0 => Vec3::new(0.1, 0.9, 0.4),
        1 | 3 => Vec3::new(0.35, 0.85, 0.3),
        2 | 4 => Vec3::new(-0.1, 0.8, 0.6),
        5 | 7 => Vec3::new(0.12, 0.8, 0.6),
        6 | 8 => Vec3::new(0.0, 0.45, -0.9),
        _ => Vec3::new(0.0, 0.5, 0.85),
    }
}

/// Puntos del cuerpo y su movimiento.
#[derive(Debug, Clone)]
struct Body {
    at: [Vec3; N],
    before: [Vec3; N],
    links: [f32; LINKS.len()],
    toes: [f32; TOES.len()],
    waist: [f32; WAIST.len()],
    /// Al empezar: tronco por las caderas y por los hombros, dirección de cada
    /// hueso y hacia dónde mira lo que cuelga de él.
    hips: Quat,
    chest: Quat,
    dirs: [Vec3; LIMB_N],
    front: [Vec3; LIMB_N],
    /// Postura de cada hueso respecto al que lo sujeta (ver [`Reach`]).
    held: [Vec3; LIMB_N],
    clock_s: f32,
    /// Lo más deprisa que se mueve cualquier punto (m/s).
    top_ms: f32,
    /// Tiempo que lleva tendido.
    lying_s: f32,
    /// Y con todo en el suelo.
    still_s: f32,
    /// Lo que aguantan los músculos de cada lado (s).
    tone_s: [f32; 2],
}

impl Body {
    /// `walk`: velocidad que llevaba. `vel`: la del golpe. `seed`: cada uno cae a su manera.
    fn new(at: [Vec3; N], walk: Vec3, vel: Vec3, seed: u32) -> Self {
        let side = |a: usize, b: usize| (at[b] - at[a]).normalize_or(Vec3::X);
        let (hips, chest) = (trunk(&at, side(9, 12)), trunk(&at, side(3, 6)));
        let dirs = LIMBS.map(|(_, a, b, ..)| (at[b] - at[a]).normalize_or(Vec3::NEG_Y));
        let front = std::array::from_fn(|k| {
            let t = if LIMBS[k].1 >= 9 { hips } else { chest };
            Quat::from_rotation_arc(t * Vec3::NEG_Y, dirs[k]) * (t * Vec3::NEG_Z)
        });
        let mut body = Self {
            at,
            before: at,
            links: LINKS.map(|(a, b)| at[a].distance(at[b])),
            toes: TOES.map(|(a, b)| at[a].distance(at[b])),
            waist: WAIST.map(|(a, b)| at[a].distance(at[b])),
            hips,
            chest,
            dirs,
            front,
            held: [Vec3::Y; LIMB_N],
            clock_s: 0.0,
            lying_s: 0.0,
            still_s: 0.0,
            top_ms: 0.0,
            tone_s: [0.0; 2],
        };
        let swings = body.swings();
        body.held = std::array::from_fn(|k| body.local(k, &swings));
        body.shove(walk, vel, seed);
        body
    }

    /// Un golpe: lo lanza y le quita las fuerzas.
    fn shove(&mut self, walk: Vec3, vel: Vec3, seed: u32) {
        let dice = |k: u32| (seed.wrapping_mul(2_654_435_761).wrapping_add(k.wrapping_mul(1_640_531_527)) >> 8 & 0xffff) as f32 / 65535.0;
        let gentle = vel.length() < SHOT_MS;
        let walk = walk.clamp_length_max(if gentle { 1.8 } else { 6.0 });
        self.top_ms = if gentle { 7.0 } else { 25.0 };
        let low = self.at.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let tall = (self.at[NECK].y - low).max(0.3);
        // Un golpe fuerte también lo voltea: la cabeza sale hacia donde va.
        let spin = (Vec3::Y.cross(vel.with_y(0.0)) * 0.45).clamp_length_max(5.0);
        for i in 0..N {
            let own = if gentle {
                // La bala empuja el pecho; los pies se quedan donde están.
                let high = ((self.at[i].y - low) / tall).clamp(0.0, 1.1);
                vel.with_y(0.0) * high * 1.5 + walk * (0.35 + 0.65 * high)
            } else {
                walk + vel + spin.cross(self.at[i] - self.at[PELVIS])
            };
            self.before[i] = self.at[i] - own * STEP_S;
        }
        (self.clock_s, self.lying_s, self.still_s) = (0.0, 0.0, 0.0);
        // Unos se desploman en el acto y otros aguantan casi medio segundo.
        let hold = if gentle { 0.36 + 0.38 * dice(1) } else { 0.15 };
        let weak = 0.55 + 0.3 * dice(2);
        self.tone_s = if dice(3) < 0.5 { [hold, hold * weak] } else { [hold * weak, hold] };
    }

    /// Lo pone a dar vueltas (rad/s) alrededor de las caderas.
    fn tumble(&mut self, spin: Vec3) {
        for i in 0..N {
            self.before[i] -= spin.cross(self.at[i] - self.at[PELVIS]) * STEP_S;
        }
    }

    fn trunks(&self) -> (Quat, Quat) {
        (trunk(&self.at, self.at[12] - self.at[9]), trunk(&self.at, self.at[6] - self.at[3]))
    }

    /// Giro de cada hueso desde la postura en que empezó a caer. Sigue a su
    /// padre y luego se dobla hacia su punto, sin retorcerse.
    fn swings(&self) -> [Quat; LIMB_N] {
        let (hips, chest) = self.trunks();
        let (hips, chest) = (hips * self.hips.inverse(), chest * self.chest.inverse());
        let mut all = [Quat::IDENTITY; LIMB_N];
        for (k, (_, a, b, parent, _)) in LIMBS.into_iter().enumerate() {
            let carry = match parent {
                Some(p) => all[p],
                None if a >= 9 => hips,
                None => chest,
            };
            let want = (self.at[b] - self.at[a]).normalize_or(Vec3::Y);
            all[k] = Quat::from_rotation_arc((carry * self.dirs[k]).normalize_or(Vec3::Y), want) * carry;
        }
        all
    }

    /// Ejes de la articulación: hacia fuera, a lo largo del hueso que sujeta y
    /// hacia delante.
    fn axes(&self, k: usize, swings: &[Quat; LIMB_N]) -> Mat3 {
        let (_, a, _, parent, side) = LIMBS[k];
        let (along, front) = match parent {
            Some(p) => {
                let along = (swings[p] * self.dirs[p]).normalize_or(Vec3::NEG_Y);
                (along, swings[p] * self.front[p])
            }
            None => {
                let (hips, chest) = self.trunks();
                let t = if a >= 9 { hips } else { chest };
                (t * if k == 0 { Vec3::Y } else { Vec3::NEG_Y }, t * Vec3::NEG_Z)
            }
        };
        let front = (front - along * front.dot(along)).normalize_or(along.any_orthonormal_vector());
        // A la derecha de quien mira hacia `front` con la cabeza al otro lado de `along`.
        let right = if k == 0 { front.cross(along) } else { along.cross(front) };
        Mat3::from_cols(right * if side < 0.0 { -1.0 } else { 1.0 }, along, front)
    }

    fn local(&self, k: usize, swings: &[Quat; LIMB_N]) -> Vec3 {
        let (_, a, b, ..) = LIMBS[k];
        self.axes(k, swings).transpose() * (self.at[b] - self.at[a]).normalize_or(Vec3::Y)
    }

    /// Acerca el hueso `k` a la dirección `want`, en parte. Lo que gira el hueso
    /// lo gira al revés aquello que lo sujeta: solo, un cuerpo no se da impulso.
    fn aim(&mut self, k: usize, want: Vec3, part: f32) {
        let (_, a, b, parent, _) = LIMBS[k];
        let joint = self.at[a];
        let bone = self.at[b] - joint;
        let dir = bone.normalize_or(Vec3::Y);
        let Some(axis) = dir.cross(want).try_normalize() else { return };
        let angle = dir.angle_between(want).min(1.0) * part;
        let holds = match (parent, a) {
            (Some(p), _) => [LIMBS[p].1; 2],
            (_, 3) => [PELVIS, 6],
            (_, 6) => [PELVIS, 3],
            (_, 9) => [NECK, 12],
            (_, 12) => [NECK, 9],
            _ => [PELVIS, PELVIS],
        };
        let mut push = [(b, axis.cross(bone) / bone.length_squared().max(1e-4)), (a, Vec3::ZERO), (holds[0], Vec3::ZERO), (holds[1], Vec3::ZERO)];
        let arms = holds.map(|q| axis.cross(self.at[q] - joint));
        let spread = arms[0].length_squared() + arms[1].length_squared();
        if spread > 1e-3 {
            (push[2].1, push[3].1) = (-arms[0] / spread, -arms[1] / spread);
        }
        push[1].1 = -(push[0].1 + push[2].1 + push[3].1);
        let give: f32 = push.iter().map(|(i, g)| g.length_squared() / MASS[*i]).sum();
        for (i, g) in push {
            let fix = g * (angle / (give.max(1e-6) * MASS[i]));
            self.at[i] += fix;
            // Casi sin impulso: un músculo que cede no da patadas.
            self.before[i] += fix * CALM;
        }
    }

    /// Mueve `b` y, al revés, `a`, cada uno según su peso.
    fn nudge(&mut self, a: usize, b: usize, fix: Vec3) {
        let share = MASS[a] / (MASS[a] + MASS[b]);
        self.at[b] += fix * share;
        self.at[a] -= fix * (1.0 - share);
    }

    /// Un paso con el suelo de cada punto en `floor`.
    fn step(&mut self, floor: &[f32; N]) {
        // Quieto del todo: no se toca más hasta otro golpe.
        if self.still_s > SETTLE_S {
            self.before = self.at;
            return;
        }
        self.clock_s += STEP_S;
        self.rub(floor);
        // Tendido, se asienta despacio: nada lo mueve ya de golpe.
        let lying = self.at[PELVIS].y < floor[PELVIS] + 0.4 && self.at[NECK].y < floor[NECK] + 0.45;
        self.lying_s = if lying { self.lying_s + STEP_S } else { 0.0 };
        // Con una pierna o un brazo aún en alto, primero han de caer.
        let limbs_down = [5, 8, 11, 14].into_iter().all(|i| self.at[i].y < floor[i] + 0.22);
        self.still_s = if lying && (limbs_down || self.lying_s > 2.5) { self.still_s + STEP_S } else { 0.0 };
        let calm = (self.still_s / SETTLE_S).clamp(0.0, 1.0);
        // Con este roce un pie en alto baja a un metro por segundo, sin sacudidas.
        let slow = ((self.lying_s - 0.3) / 0.6).clamp(0.0, 1.0);
        let drag = 0.998 - 0.1 * slow - 0.1 * calm;
        let top = (if self.lying_s > 0.1 { 2.5 * (1.0 - calm) + 0.05 } else { self.top_ms }) * STEP_S;
        for i in 0..N {
            let v = (self.at[i] - self.before[i]).clamp_length_max(top) * drag;
            self.before[i] = self.at[i];
            self.at[i] += v + Vec3::NEG_Y * 9.81 * STEP_S * STEP_S;
        }
        self.hold(floor);
        for _ in 0..10 {
            for (k, (a, b)) in LINKS.into_iter().enumerate() {
                self.keep(a, b, self.links[k], self.links[k]);
            }
            for (k, (a, b)) in TOES.into_iter().enumerate() {
                self.keep(a, b, self.toes[k], self.toes[k]);
            }
            for (k, (a, b)) in WAIST.into_iter().enumerate() {
                self.keep(a, b, self.waist[k] * (1.0 - WAIST_GIVE), self.waist[k] * (1.0 + WAIST_GIVE));
            }
            for (a, b, min) in APART {
                self.keep(a, b, min, f32::MAX);
            }
            self.clear();
            self.bend();
            for i in 0..N {
                self.at[i].y = self.at[i].y.max(floor[i] + THICK[i]);
            }
        }
        // En el suelo roza y se para.
        for i in 0..N {
            let foot = [11, 14, 15, 16].contains(&i);
            if self.at[i].y <= floor[i] + THICK[i] + if foot { 0.05 } else { 0.005 } {
                let slide = self.at[i] - self.before[i];
                let grip = if foot { 0.35 } else { 0.86 };
                self.before[i] = self.at[i] - Vec3::new(slide.x * grip, slide.y.min(0.0) * 0.2, slide.z * grip);
            }
        }
    }

    /// Roce de las articulaciones: cada punto se acerca al movimiento del cuerpo
    /// entero, que ni se frena ni deja de girar por eso.
    fn rub(&mut self, floor: &[f32; N]) {
        let total: f32 = MASS.iter().sum();
        let (mut mid, mut vel) = (Vec3::ZERO, Vec3::ZERO);
        for i in 0..N {
            mid += self.at[i] * MASS[i] / total;
            vel += (self.at[i] - self.before[i]) * MASS[i] / total;
        }
        let (mut turn, mut heavy) = (Vec3::ZERO, Mat3::ZERO);
        for i in 0..N {
            let r = self.at[i] - mid;
            turn += r.cross(self.at[i] - self.before[i]) * MASS[i];
            heavy += (Mat3::from_diagonal(Vec3::splat(r.length_squared())) - Mat3::from_cols(r * r.x, r * r.y, r * r.z)) * MASS[i];
        }
        if heavy.determinant() < 1e-4 {
            return;
        }
        // Con el pecho o la cabeza en el suelo ya no da la voltereta: se aplasta.
        let down = [NECK, HEAD].into_iter().any(|i| self.at[i].y < floor[i] + THICK[i] + 0.06);
        let spin = heavy.inverse() * turn * if down { 0.8 } else { 1.0 };
        for i in 0..N {
            let v = self.at[i] - self.before[i];
            let whole = vel + spin.cross(self.at[i] - mid);
            let own = ((v - whole) * 0.93).clamp_length_max(6.0 * STEP_S);
            self.before[i] = self.at[i] - whole - own;
        }
    }

    /// Los músculos: mantienen la postura y van cediendo hacia la floja.
    fn hold(&mut self, floor: &[f32; N]) {
        let swings = self.swings();
        for k in 0..LIMB_N {
            let tone = self.tone_s[usize::from(LIMBS[k].4 > 0.0)];
            let left = 1.0 - (self.clock_s / tone.max(0.01)).min(1.0);
            let part = 0.30 * left * left * (3.0 - 2.0 * left);
            // Sin fuerzas, un brazo o una pierna rectos no lo dejan apoyado en alto.
            let part = if [2, 4, 6, 8].contains(&k) && self.lying_s == 0.0 { part.max(0.02) } else { part };
            // Tendido boca abajo, una espinilla en vertical acaba estirándose.
            let end = LIMBS[k].2;
            let thigh = self.axes(k, &swings) * Vec3::Y;
            if self.lying_s > 0.2 && [6, 8].contains(&k) && thigh.y < 0.1 && self.at[end].y > floor[end] + 0.2 {
                self.aim(k, thigh, 0.02);
                continue;
            }
            if part < 1e-3 {
                continue;
            }
            let want = self.held[k].lerp(slack(k), 1.0 - left).normalize_or(self.held[k]);
            self.aim(k, self.axes(k, &swings) * want, part);
        }
    }

    /// Los topes de las articulaciones.
    fn bend(&mut self) {
        let swings = self.swings();
        for k in 0..LIMB_N {
            let now = self.local(k, &swings);
            // Con el brazo por encima de la cabeza no hay un «delante» claro.
            if [2, 4].contains(&k) && self.local(k - 1, &swings).y < -0.4 {
                continue;
            }
            let mut to = now;
            for _ in 0..3 {
                for (i, (min, max)) in reach(k).into_iter().enumerate() {
                    to[i] = to[i].clamp(min, max);
                }
                to = to.normalize_or(now);
            }
            if to.distance_squared(now) > 1e-5 {
                self.aim(k, self.axes(k, &swings) * to, 0.35 * (1.0 - 0.6 * (self.lying_s / 0.9).min(1.0)));
            }
        }
    }

    /// Brazos y piernas fuera del tronco.
    fn clear(&mut self) {
        for (i, min) in CLEAR {
            let axis = self.at[NECK] - self.at[PELVIS];
            let h = ((self.at[i] - self.at[PELVIS]).dot(axis) / axis.length_squared().max(1e-4)).clamp(0.0, 1.0);
            let away = self.at[i] - (self.at[PELVIS] + axis * h);
            let now = away.length();
            if now < min {
                let out = away.normalize_or(Vec3::Y);
                let parts = [(i, 1.0), (PELVIS, h - 1.0), (NECK, -h)];
                let give: f32 = parts.iter().map(|(i, g)| g * g / MASS[*i]).sum();
                for (i, g) in parts {
                    let fix = out * (g * (min - now) * 0.5 / (give * MASS[i]));
                    self.at[i] += fix;
                    self.before[i] += fix * CALM;
                }
            }
        }
    }

    /// Deja la distancia entre `a` y `b` dentro de esos límites.
    fn keep(&mut self, a: usize, b: usize, min: f32, max: f32) {
        let d = self.at[b] - self.at[a];
        let now = d.length().max(1e-4);
        let want = now.clamp(min, max.max(min));
        if want != now {
            self.nudge(a, b, d * ((want - now) / now));
        }
    }
}

/// Orientación del tronco: de caderas a cuello y de izquierda a derecha.
fn trunk(at: &[Vec3; N], side: Vec3) -> Quat {
    let up = (at[NECK] - at[PELVIS]).normalize_or(Vec3::Y);
    let side = (side - up * side.dot(up)).normalize_or(up.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(side, up, side.cross(up)))
}

#[derive(Component)]
struct Ragdoll {
    body: Body,
    /// Orientación de cada hueso al empezar.
    pelvis: Quat,
    spine: [Quat; SPINE.len()],
    limbs: [Quat; LIMB_N],
    /// Giro global del padre de cada hueso que cuelga del tronco, y cuánto
    /// sigue a los hombros (1) o a las caderas (0).
    parents: [(Quat, f32); LIMB_N],
    /// Lo mismo para el padre de cada hueso de la columna.
    below: [(Quat, f32); SPINE.len()],
    stiff: [Quat; STIFF.len()],
    bones: HashMap<String, Entity>,
    ground: f32,
    left_s: f32,
    moving_s: f32,
    pushes: u32,
    /// Tiempo que lleva levantándose.
    rising: Option<f32>,
}

/// Cuánto gira con los hombros un hueso del tronco.
fn with_chest(bone: &str) -> f32 {
    match bone {
        "Pelvis" => 0.0,
        "Spine" => 1.0 / 3.0,
        "Spine1" => 2.0 / 3.0,
        _ => 1.0,
    }
}

pub struct RagdollPlugin;

impl Plugin for RagdollPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, (start, pose).chain().after(AnimationSystems).before(TransformSystems::Propagate).run_if(crate::game::not_paused));
    }
}

/// Huesos del modelo por nombre, sin el prefijo.
fn find_bones(root: Entity, children: &Query<&Children>, names: &Query<&Name>) -> HashMap<String, Entity> {
    children
        .iter_descendants(root)
        .filter_map(|e| Some((names.get(e).ok()?.strip_prefix("Bip01 ")?.to_string(), e)))
        .filter(|(n, _)| POINTS.contains(&n.as_str()) || STIFF.contains(&n.as_str()) || SPINE.contains(&n.as_str()))
        .collect()
}

/// Velocidad a la que iba cada uno, para que no se pare en seco al caer.
#[derive(Default)]
struct Pace(HashMap<Entity, (Vec3, Vec3)>);

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn start(
    mut commands: Commands,
    time: Res<Time>,
    mut pace: Local<Pace>,
    walking: Query<(Entity, &Transform), (With<RocketboxAvatar>, Without<KnockedDown>)>,
    fallen: Query<(Entity, &KnockedDown, Option<&crate::persons::Launched>), (With<RocketboxAvatar>, Without<Ragdoll>)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    globals: Query<&GlobalTransform>,
    locals: Query<&Transform>,
) {
    let dt = time.delta_secs();
    if dt > 0.0 {
        pace.0.retain(|e, _| walking.contains(*e) || fallen.contains(*e));
        for (e, t) in &walking {
            let own = pace.0.entry(e).or_insert((t.translation, Vec3::ZERO));
            *own = (t.translation, own.1.lerp((t.translation - own.0).with_y(0.0) / dt, 0.3));
        }
    }
    for (e, kd, launched) in &fallen {
        let bones = find_bones(e, &children, &names);
        let global = |n: &str| bones.get(n).and_then(|b| globals.get(*b).ok());
        // Lejos o recién aparecido, el modelo puede no estar aún: cae como antes.
        let mut at = [Vec3::ZERO; N];
        if !POINTS.iter().zip(&mut at).all(|(n, p)| global(n).map(|g| *p = g.translation()).is_some()) || at[HEAD].distance(at[PELVIS]) < 0.3 {
            continue;
        }
        at[HEAD] += (at[HEAD] - at[NECK]).normalize_or(Vec3::Y) * HEAD_M;
        // Más de 6 m/s es un salto de sitio, no velocidad.
        let walk = pace.0.get(&e).map(|p| p.1).filter(|v| v.length() < 6.0).unwrap_or_default();
        let seed = e.to_bits() as u32 ^ at[PELVIS].x.to_bits() ^ at[PELVIS].z.to_bits();
        let mut body = Body::new(at, walk, kd.push().1, seed);
        if let Some(launched) = launched {
            body.tumble(launched.spin);
        }
        let turn = |n: &str| global(n).map_or(Quat::IDENTITY, |g| g.rotation());
        let above = |n: &str| {
            let parent = bones.get(n).and_then(|b| parents.get(*b).ok()).map(|p| p.parent());
            let rot = parent.and_then(|p| globals.get(p).ok()).map_or(Quat::IDENTITY, |g| g.rotation());
            let share = parent.and_then(|p| names.get(p).ok()).and_then(|n| n.strip_prefix("Bip01 ")).map_or(0.0, with_chest);
            (rot, share)
        };
        commands.entity(e).insert(Ragdoll {
            pelvis: turn("Pelvis"),
            spine: SPINE.map(turn),
            limbs: LIMBS.map(|(n, ..)| turn(n)),
            parents: LIMBS.map(|(n, ..)| above(n)),
            below: SPINE.map(above),
            stiff: STIFF.map(|n| bones.get(n).and_then(|b| locals.get(*b).ok()).map_or(Quat::IDENTITY, |t| t.rotation)),
            bones,
            ground: kd.ground_y() + kd.climbed(Vec3::ZERO) - crate::ground::ground(Vec3::ZERO),
            left_s: 0.0,
            moving_s: 0.0,
            pushes: kd.push().0,
            rising: None,
            body,
        });
    }
}

/// Lo que está a `y` metros del suelo de la calle bajo `p`.
fn street(p: Vec3, y: f32) -> f32 {
    crate::ground::ground(p) + y
}

/// Suelo bajo cada punto (calzada, bordillo, escalón); sin nada debajo, a `ground` metros del de la
/// calle.
fn floors(at: &[Vec3; N], ground: f32, spatial: &SpatialQuery, solid: &dyn Fn(Entity) -> bool) -> [f32; N] {
    at.map(|p| {
        let hit = spatial.cast_ray_predicate(p + Vec3::Y * 0.35, Dir3::NEG_Y, 1.6, false, &SpatialQueryFilter::default(), solid);
        hit.filter(|h| h.distance > 0.01 && h.normal.y > 0.6).map_or_else(|| street(p, ground), |h| p.y + 0.35 - h.distance)
    })
}

#[allow(clippy::too_many_arguments)]
fn pose(
    time: Res<Time>,
    mut commands: Commands,
    mut bodies: Query<(Entity, &mut Ragdoll, Option<&mut KnockedDown>)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
    spatial: Option<SpatialQuery>,
    statics: Query<&RigidBody>,
) {
    let dt = time.delta_secs().min(0.05);
    let solid = |e: Entity| statics.get(e).is_ok_and(|b| *b == RigidBody::Static);
    for (e, mut r, down) in &mut bodies {
        let r = &mut *r;
        let weight = match (down, r.rising) {
            (Some(mut kd), _) => {
                // Otro golpe en el suelo lo vuelve a lanzar.
                let (pushes, vel) = kd.push();
                if pushes != r.pushes || r.rising.is_some() {
                    r.body.shove(Vec3::ZERO, vel, pushes);
                    (r.pushes, r.moving_s, r.rising) = (pushes, 0.0, None);
                }
                // Pasado un rato ya está quieto: no se calcula más.
                r.moving_s += dt;
                r.left_s = if r.moving_s < 6.0 { (r.left_s + dt).min(0.1) } else { 0.0 };
                if r.left_s >= STEP_S {
                    let from = r.body.at;
                    let floor = spatial.as_ref().map_or_else(|| from.map(|p| street(p, r.ground)), |s| floors(&from, r.ground, s, &solid));
                    while r.left_s >= STEP_S {
                        r.left_s -= STEP_S;
                        r.body.step(&floor);
                    }
                    if let Some(spatial) = &spatial {
                        r.body.stop_at_walls(&from, spatial, &solid);
                    }
                }
                let (hips, neck) = (r.body.at[PELVIS], r.body.at[NECK]);
                kd.carried(hips.lerp(neck, 0.6));
                // El dueño va adonde va el cuerpo, y tendido como él.
                if let Ok(mut t) = transforms.get_mut(e) {
                    (t.translation.x, t.translation.z) = (hips.x, hips.z);
                    if kd.landed() {
                        t.rotation = Quat::from_rotation_arc(Vec3::Y, (neck - hips).normalize_or(Vec3::Y));
                    }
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
        let Ok(owner) = transforms.get(e).copied() else { continue };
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
        let (hips, chest) = r.body.trunks();
        let (hips, chest) = (hips * r.body.hips.inverse(), chest * r.body.chest.inverse());
        let turn = |share: f32| hips.slerp(chest, share);
        let mut set = |bone: Entity, rot: Quat, at: Option<Vec3>| {
            if let Ok(mut t) = transforms.get_mut(bone) {
                t.rotation = t.rotation.slerp(rot, weight);
                if let Some(at) = at {
                    t.translation = t.translation.lerp(at, weight);
                }
            }
        };
        set(pelvis, base.rotation().inverse() * hips * r.pelvis, Some(base.affine().inverse().transform_point3(r.body.at[PELVIS])));
        for (k, n) in SPINE.iter().enumerate() {
            if let Some(b) = r.bones.get(*n) {
                let (parent, share) = r.below[k];
                set(*b, (turn(share) * parent).inverse() * turn(with_chest(n)) * r.spine[k], None);
            }
        }
        for (n, rot) in STIFF.iter().zip(r.stiff) {
            if let Some(b) = r.bones.get(*n) {
                set(*b, rot, None);
            }
        }
        let swings = r.body.swings();
        for (k, (n, _, _, parent, _)) in LIMBS.into_iter().enumerate() {
            let above = match parent {
                Some(p) => swings[p] * r.limbs[p],
                None => turn(r.parents[k].1) * r.parents[k].0,
            };
            if let Some(bone) = r.bones.get(n) {
                set(*bone, above.inverse() * swings[k] * r.limbs[k], None);
            }
        }
    }
}

impl Body {
    /// Lo que en este fotograma ha cruzado una pared vuelve a su lado.
    fn stop_at_walls(&mut self, from: &[Vec3; N], spatial: &SpatialQuery, solid: &dyn Fn(Entity) -> bool) {
        for i in 0..N {
            let way = self.at[i] - from[i];
            let Ok(dir) = Dir3::new(way) else { continue };
            let far = way.length() + THICK[i];
            let hit = spatial.cast_ray_predicate(from[i], dir, far, false, &SpatialQueryFilter::default(), solid);
            if let Some(h) = hit.filter(|h| h.normal.y.abs() < 0.6 && h.normal.dot(way) < 0.0) {
                let deep = THICK[i] - (self.at[i] - (from[i] + dir * h.distance)).dot(h.normal);
                if deep > 0.0 {
                    let v = self.at[i] - self.before[i];
                    self.at[i] += h.normal * deep;
                    self.before[i] = self.at[i] - (v - h.normal * v.dot(h.normal)) * 0.8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// De pie, mirando a −Z.
    fn standing() -> [Vec3; N] {
        [
            [0.0, 0.95, 0.0], [0.0, 1.5, 0.0], [0.0, 1.78, 0.0], [-0.18, 1.45, 0.0], [-0.22, 1.17, 0.02], [-0.24, 0.92, -0.04],
            [0.18, 1.45, 0.0], [0.22, 1.17, 0.02], [0.24, 0.92, -0.04], [-0.09, 0.93, 0.0], [-0.1, 0.52, -0.02], [-0.1, 0.1, 0.02],
            [0.09, 0.93, 0.0], [0.1, 0.52, -0.02], [0.1, 0.1, 0.02], [-0.11, 0.04, -0.12], [0.11, 0.04, -0.12],
        ]
        .map(Vec3::from_array)
    }

    const SHOTS: [Vec3; 4] = [Vec3::new(0.0, 0.6, 1.2), Vec3::new(0.0, 0.6, -1.2), Vec3::new(1.2, 0.6, 0.0), Vec3::new(-1.2, 0.6, 0.0)];

    fn fall(vel: Vec3, seed: u32, secs: f32, each: impl FnMut(f32, &Body)) -> Body {
        fall_walking(Vec3::ZERO, vel, seed, secs, each)
    }

    fn fall_walking(walk: Vec3, vel: Vec3, seed: u32, secs: f32, mut each: impl FnMut(f32, &Body)) -> Body {
        let mut b = Body::new(standing(), walk, vel, seed);
        for k in 0..(secs / STEP_S) as usize {
            b.step(&[0.0; N]);
            each(k as f32 * STEP_S, &b);
        }
        b
    }

    #[test]
    fn a_shot_body_ends_up_lying_still_in_one_piece() {
        for vel in SHOTS.into_iter().chain([Vec3::new(0.0, 4.0, -8.0), Vec3::new(-0.3, 0.0, 0.3)]) {
            for seed in 0..12 {
                let b = fall(vel, seed, 5.6, |_, _| {});
                assert!(b.at.iter().all(|p| p.is_finite() && p.y < 0.6), "{vel} {seed}: sigue en pie {:?}", b.at);
                assert!(b.at[NECK].y < 0.45 && b.at[PELVIS].y < 0.4, "{vel} {seed}: tronco en el suelo {:?}", b.at);
                for (k, (i, j)) in LINKS.into_iter().enumerate() {
                    assert!((b.at[i].distance(b.at[j]) - b.links[k]).abs() < 0.05, "{vel} {seed}: hueso {i}-{j} estirado");
                }
                let still = b.at.iter().zip(&b.before).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
                let up = [5, 8, 11, 14].into_iter().map(|i| b.at[i].y).fold(0.0, f32::max);
                assert!(up < 0.35, "{vel} {seed}: una mano o un pie en el aire, a {up:.2} m");
                assert!(still / STEP_S < 0.25, "{vel} {seed}: sigue moviéndose a {} m/s", still / STEP_S);
            }
        }
    }

    #[test]
    fn a_shot_topples_the_body_instead_of_crumpling_it() {
        for vel in SHOTS {
            for seed in 0..12 {
                let (mut half, mut folded) = (0.0, 1.0f32);
                let b = fall(vel, seed, 4.0, |t, b| {
                    if b.at[NECK].y > 0.75 {
                        half = t;
                    }
                    folded = folded.min(b.at[HEAD].distance(b.at[PELVIS]));
                });
                // Ni a plomo ni a cámara lenta, y volcado hacia donde iba la bala.
                assert!((0.35..1.3).contains(&half), "{vel} {seed}: a media altura en {half} s");
                let moved = (b.at[NECK].lerp(b.at[PELVIS], 0.3)).dot(vel.with_y(0.0).normalize());
                assert!(moved > 0.25, "{vel} {seed}: cae sobre sus pies, {moved} m");
                assert!(folded > 0.6, "{vel} {seed}: la cabeza se mete en el pecho, {folded} m");
            }
        }
    }

    #[test]
    #[ignore = "cifras para ajustar la caída"]
    fn manual_fall_figures() {
        for (name, walk) in [("quieto", 0.0), ("anda", 1.3), ("corre", 3.4)] {
            for vel in SHOTS {
                let mut worst = [0.0f32; 6];
                let mut half = [9.0f32, 0.0];
                let mut loose = HashMap::new();
                let mut air = 0.0f32;
                for seed in 0..40 {
                    let (mut t_half, mut fold) = (0.0, 9.0f32);
                    let b = fall_walking(Vec3::NEG_Z * walk, vel, seed, 5.6, |t, b| {
                        worst[0] = worst[0].max(b.at[PELVIS].y - b.at[NECK].y);
                        worst[1] = worst[1].max(b.at[11].y.max(b.at[14].y));
                        if b.at[NECK].y > 0.75 {
                            t_half = t;
                        }
                        fold = fold.min(b.at[HEAD].distance(b.at[PELVIS]));
                        if t > 1.6 {
                            let v = b.at.iter().zip(&b.before).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max) / STEP_S;
                            worst[2] = worst[2].max(v);
                            if v > 1.2 {
                                let i = (0..N).max_by(|&i, &j| b.at[i].distance(b.before[i]).total_cmp(&b.at[j].distance(b.before[j]))).unwrap();
                                *loose.entry((POINTS[i], seed)).or_insert(0) += 1;
                            }
                        }
                    });
                    air = air.max([5, 8, 11, 14].into_iter().map(|i| b.at[i].y).fold(0.0, f32::max));
                    half = [half[0].min(t_half), half[1].max(t_half)];
                    worst[3] = worst[3].max(b.at[NECK].y);
                    worst[4] = worst[4].max(b.at[PELVIS].y);
                    worst[5] = worst[5].max(-(b.at[NECK].lerp(b.at[PELVIS], 0.3)).dot(vel.with_y(0.0).normalize()));
                }
                println!("{name:7} {vel}: aire {:.2} caderas/cuello {:.2} pies {:.2} tras 1,6 s {:.2} m/s, acaba cuello {:.2} cadera {:.2}, contra la bala {:.2}, media altura {:.2}-{:.2} s", air, worst[0], worst[1], worst[2], worst[3], worst[4], worst[5], half[0], half[1]);
                println!("   {loose:?}");
            }
        }
    }

    #[test]
    fn a_runner_does_not_somersault() {
        for walk in [1.3, 3.4] {
            for vel in SHOTS {
                for seed in 0..12 {
                    let (mut hips, mut feet) = (0.0f32, 0.0f32);
                    fall_walking(Vec3::NEG_Z * walk, vel, seed, 3.0, |_, b| {
                        hips = hips.max(b.at[PELVIS].y - b.at[NECK].y);
                        feet = feet.max(b.at[11].y.max(b.at[14].y));
                    });
                    assert!(hips < 0.35 && feet < 0.9, "a {walk} m/s, {vel} {seed}: caderas {hips:.2} m sobre el cuello, pies a {feet:.2} m");
                }
            }
        }
    }

    #[test]
    fn knees_and_elbows_bend_only_their_way() {
        for vel in SHOTS.into_iter().chain([Vec3::new(3.0, 4.0, -8.0)]) {
            for seed in 0..12 {
                fall(vel, seed, 3.0, |t, b| {
                    let swings = b.swings();
                    for k in [2, 4, 6, 8] {
                        let [side, _, front] = b.local(k, &swings).to_array();
                        let wrong = if k < 5 { -front } else { front };
                        let raised = k < 5 && b.local(k - 1, &swings).y < -0.2;
                        assert!(raised || wrong < 0.35 && side.abs() < 0.75, "{vel} {seed}: {} del revés a los {t:.2} s ({wrong:.2}, {side:.2})", LIMBS[k].0);
                    }
                });
            }
        }
    }

    #[test]
    fn trunk_turns_with_the_body() {
        let b = Body::new(standing(), Vec3::ZERO, Vec3::ZERO, 0);
        let turn = Quat::from_euler(EulerRot::YXZ, 0.7, 1.1, -0.4);
        let t = Body::new(standing().map(|p| turn * p), Vec3::ZERO, Vec3::ZERO, 0);
        assert!((t.trunks().0 * b.trunks().0.inverse()).angle_between(turn) < 1e-3);
    }
}
