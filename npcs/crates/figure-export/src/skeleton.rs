//! The bones of a model, with the names that most programs know, and the moves
//! on them.

use body_core::{Clip, ClipFrame, Mimic, Rig};
use glam::{DQuat, DVec3, Vec3};

use crate::shape::{Weights, strongest};

pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    /// Place (m) in the pose of the model. No bone is turned there.
    pub place: DVec3,
}

/// Turns of all bones against their parents and place of the hips, for every
/// moment.
pub struct Track {
    pub turns: Vec<Vec<DQuat>>,
    pub hips: Vec<DVec3>,
    pub mimics: Vec<Mimic>,
    /// How far (degrees) the eyes look up from the head.
    pub looks: Vec<f64>,
}

pub struct Skeleton {
    pub bones: Vec<Bone>,
    /// Joints of the rig; bones have the same numbers, and more come after.
    joints: usize,
    /// For the arms from right to left: the one that keeps the shoulder from
    /// twisting, and the one that takes part of the turn of the hand.
    twists: [[usize; 2]; 2],
    /// Cloth that hangs around both legs, in front and behind.
    drapes: [usize; 2],
}

pub const HEAD: usize = 5;
/// The right one; both look the same way.
const EYE: usize = 6;
pub const CHEST: usize = 3;
/// Clavicle, shoulder, elbow and wrist.
const ARMS: [[usize; 4]; 2] = [[8, 9, 10, 11], [32, 33, 34, 35]];
/// Hip, knee, ankle and toes.
pub const LEGS: [[usize; 4]; 2] = [[56, 57, 58, 59], [60, 61, 62, 63]];

/// Names of the joints of the rig, in their order.
fn names() -> Vec<String> {
    let trunk = [
        "Hips", "Spine", "Spine1", "Spine2", "Neck", "Head", "RightEye", "LeftEye",
    ];
    let mut names: Vec<String> = trunk.map(String::from).to_vec();
    for side in ["Right", "Left"] {
        for part in ["Shoulder", "Arm", "ForeArm", "Hand"] {
            names.push(format!("{side}{part}"));
        }
        for finger in ["Thumb", "Index", "Middle", "Ring", "Pinky"] {
            names.extend((1..=4).map(|k| format!("{side}Hand{finger}{k}")));
        }
    }
    for side in ["Right", "Left"] {
        for part in ["UpLeg", "Leg", "Foot", "ToeBase"] {
            names.push(format!("{side}{part}"));
        }
    }
    names
}

fn quat([x, y, z, w]: [f64; 4]) -> DQuat {
    DQuat::from_xyzw(x, y, z, w).normalize()
}

/// The part of a turn around an axis.
fn twist(turn: DQuat, axis: DVec3) -> DQuat {
    let along = axis * turn.xyz().dot(axis);
    let own = DQuat::from_xyzw(along.x, along.y, along.z, turn.w);
    if own.length_squared() < 1e-9 {
        return DQuat::IDENTITY;
    }
    let own = own.normalize();
    if own.w < 0.0 { -own } else { own }
}

fn smooth(low: f64, high: f64, value: f64) -> f64 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Skeleton {
    pub fn new(rig: &Rig, place: &dyn Fn(DVec3) -> DVec3) -> Self {
        let names = names();
        assert_eq!(names.len(), rig.joints.len(), "joints of the body");
        let mut bones: Vec<Bone> = (names.into_iter().zip(&rig.joints))
            .zip(&rig.parents)
            .map(|((name, &joint), &parent)| Bone {
                name,
                parent,
                place: place(DVec3::from(joint)),
            })
            .collect();
        let joints = bones.len();
        let mut add = |name: String, parent: usize, place: DVec3| {
            bones.push(Bone {
                name,
                parent: Some(parent),
                place,
            });
            bones.len() - 1
        };
        let at = |joint: usize| place(DVec3::from(rig.joints[joint]));
        let twists = [0, 1].map(|side| {
            let own = ["Right", "Left"][side];
            let [_, shoulder, elbow, wrist] = ARMS[side];
            [
                add(format!("{own}ArmTwist"), shoulder, at(shoulder)),
                add(
                    format!("{own}ForeArmTwist"),
                    elbow,
                    at(elbow).midpoint(at(wrist)),
                ),
            ]
        });
        let middle = at(LEGS[0][0]).midpoint(at(LEGS[1][0]));
        let drapes = ["DrapeFront", "DrapeBack"].map(|name| add(name.into(), 0, middle));
        Self {
            bones,
            joints,
            twists,
            drapes,
        }
    }

    /// The bones of the arm share the weights of those that twist with it.
    fn with_twists(&self, list: &mut Vec<(usize, f32)>, point: DVec3) {
        for (side, [_, shoulder, elbow, wrist]) in ARMS.into_iter().enumerate() {
            let [upper, lower] = self.twists[side];
            let along = |a: usize, b: usize| {
                let (a, b) = (self.bones[a].place, self.bones[b].place);
                (point - a).dot(b - a) / (b - a).length_squared()
            };
            for (bone, twist, share) in [
                (
                    shoulder,
                    upper,
                    1.0 - smooth(0.05, 0.75, along(shoulder, elbow)),
                ),
                (elbow, lower, smooth(0.1, 0.8, along(elbow, wrist))),
            ] {
                for k in 0..list.len() {
                    if list[k].0 == bone {
                        let own = list[k].1;
                        list[k].1 = own * (1.0 - share as f32);
                        list.push((twist, own * share as f32));
                    }
                }
            }
        }
    }

    /// Bones that a point of the skin follows.
    pub fn skin(&self, rig: &Rig, point: usize, place: DVec3) -> Vec<(usize, f32)> {
        let body = &rig.follows[point];
        // From the jaw up there is no body to follow.
        let own = match rig.share.get(point) {
            _ if body.is_empty() => 1.0,
            Some(&share) => share,
            None => 0.0,
        };
        let mut list: Vec<_> = (body.iter())
            .map(|&(joint, share)| (joint, share * (1.0 - own)))
            .collect();
        list.push((HEAD, own));
        self.with_twists(&mut list, place);
        list
    }

    /// What hangs around both legs, as skirts and the hem of shirts: following
    /// only the nearest leg it would open in the middle. `loose` is how much
    /// goes on its own.
    pub fn hang(&self, position: Vec3, weights: Weights, loose: f32) -> Weights {
        let hips = LEGS.map(|leg| self.bones[leg[0]].place.as_vec3());
        let ease = |low: f32, high: f32, at: f32| {
            let t = ((at - low) / (high - low)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let is_leg = |bone: usize| LEGS.iter().flatten().any(|&leg| leg == bone);
        let own = weights.0.into_iter().zip(weights.1);
        let own: f32 = own
            .filter(|(bone, _)| is_leg(usize::from(*bone)))
            .map(|(_, share)| share)
            .sum();
        // Never less than what is under it, which would come through.
        let legs = own.max(1.0 - ease(hips[0].y - 0.14, hips[0].y + 0.1, position.y));
        let mut list: Vec<_> = (weights.0.into_iter().zip(weights.1))
            .map(|(bone, share)| (usize::from(bone), share))
            .filter(|(bone, _)| !is_leg(*bone))
            .collect();
        let rest: f32 = list.iter().map(|(_, share)| share).sum();
        if rest > 0.0 {
            for (_, share) in &mut list {
                *share *= (1.0 - legs) / rest;
            }
        } else {
            list.push((0, 1.0 - legs));
        }
        let left = ease(hips[0].x, hips[1].x, position.x);
        let front = ease(-0.08, 0.08, position.z - hips[0].z);
        let [ahead, behind] = self.drapes;
        list.push((ahead, legs * loose * front));
        list.push((behind, legs * loose * (1.0 - front)));
        list.push((LEGS[0][0], legs * (1.0 - loose) * (1.0 - left)));
        list.push((LEGS[1][0], legs * (1.0 - loose) * left));
        strongest(list)
    }

    /// Hair goes with the head, and what hangs under the neck stays on the
    /// back.
    pub fn hair(&self, position: Vec3) -> Weights {
        let neck = self.bones[4].place.y as f32;
        let low = ((neck + 0.02 - position.y) / 0.12).clamp(0.0, 1.0) * 0.8;
        strongest(vec![(HEAD, 1.0 - low), (CHEST, low)])
    }

    /// A move on these bones.
    pub fn track(&self, rig: &Rig, clip: &Clip, place: &dyn Fn(DVec3) -> DVec3) -> Track {
        let mut turns = vec![Vec::with_capacity(clip.frames.len()); self.bones.len()];
        for frame in &clip.frames {
            for (bone, turn) in self.moment(rig, frame).into_iter().enumerate() {
                let own: &mut Vec<DQuat> = &mut turns[bone];
                // Two numbers stand for the same turn: always the nearest one.
                let near = own.last().is_none_or(|last| last.dot(turn) >= 0.0);
                own.push(if near { turn } else { -turn });
            }
        }
        let hips = clip.frames.iter();
        let looks = turns[EYE].iter();
        let looks = looks.map(|turn| (*turn * DVec3::Z).y.clamp(-1.0, 1.0).asin().to_degrees());
        Track {
            looks: looks.collect(),
            turns,
            hips: hips.map(|frame| place(DVec3::from(frame.hips))).collect(),
            mimics: clip.frames.iter().map(|frame| frame.mimic).collect(),
        }
    }

    fn moment(&self, rig: &Rig, frame: &ClipFrame) -> Vec<DQuat> {
        let mut turns: Vec<DQuat> = (0..self.joints)
            .map(|joint| quat(frame.against_parent(rig, joint)))
            .collect();
        turns.resize(self.bones.len(), DQuat::IDENTITY);
        for (side, [_, shoulder, elbow, wrist]) in ARMS.into_iter().enumerate() {
            let way = |a: usize, b: usize| (self.bones[b].place - self.bones[a].place).normalize();
            let [upper, lower] = self.twists[side];
            let own = twist(turns[shoulder], way(shoulder, elbow));
            turns[upper] = DQuat::IDENTITY.slerp(own.inverse(), 0.75);
            let own = twist(turns[wrist], way(elbow, wrist));
            turns[lower] = DQuat::IDENTITY.slerp(own, 0.6);
        }
        // The leg that is farthest ahead pushes the cloth in front of both, and
        // the other one what is behind.
        let swings = LEGS.map(|[hip, knee, ..]| {
            let still = self.bones[knee].place - self.bones[hip].place;
            let now = turns[hip] * still;
            let swing = |way: DVec3| way.z.atan2(-way.y);
            swing(now) - swing(still)
        });
        let [front, back] = self.drapes;
        turns[front] = DQuat::from_rotation_x(-swings[0].max(swings[1]).max(0.0));
        turns[back] = DQuat::from_rotation_x(-swings[0].min(swings[1]).min(0.0));
        turns
    }
}
