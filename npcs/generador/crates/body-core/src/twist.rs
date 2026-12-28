//! Bones that twist along their length, instead of at one end like a hose.

use crate::math::{Vec3, conjugate, normalize, sub, times, turn_about, twist_around};

/// Parts with a number of their own for every joint; more along the bones
/// follow them.
const JOINTS: usize = 64;
/// Bones that begin with their own twist: right and left upper arm and thigh.
const FROM_THE_START: [usize; 4] = [9, 33, 56, 60];

/// A part of the skeleton that the skin follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// The joint that it turns around, and turns with.
    pub joint: usize,
    /// The bone goes on to this joint.
    pub end: usize,
    /// It turns around the bone as this joint does, compared with the one above
    /// it, but only this much of the way, from 0 to 1.
    pub twist: Option<(usize, f32)>,
}

/// All of them: `joints` has the joint of every part.
pub fn parts(joints: &[usize]) -> Vec<Part> {
    let own = |(number, &joint): (usize, &usize)| {
        let first = FROM_THE_START.contains(&joint);
        let share = match number.checked_sub(JOINTS) {
            Some(more) => 0.25 * (more % 3 + 1) as f32,
            None => 0.0,
        };
        let driver = if first { joint } else { joint + 1 };
        Part {
            joint,
            end: joint + 1,
            twist: (first || number >= JOINTS).then_some((driver, share)),
        }
    };
    joints.iter().enumerate().map(own).collect()
}

/// Turn of every part, from those of the joints in space. `rest` is where the
/// joints are before any turn.
pub fn spread(
    parts: &[Part],
    parents: &[Option<usize>],
    rest: &[Vec3],
    turns: &[[f64; 4]],
) -> Vec<[f64; 4]> {
    let own = |part: &Part| {
        let turn = turns[part.joint];
        let Some((driver, share)) = part.twist else {
            return turn;
        };
        let axis = normalize(sub(rest[part.end], rest[part.joint]));
        let above = parents[driver].map_or([0.0, 0.0, 0.0, 1.0], |parent| turns[parent]);
        let [x, y, z, w] = twist_around(times(conjugate(above), turns[driver]), axis);
        let angle = 2.0 * (x * axis[0] + y * axis[1] + z * axis[2]).atan2(w);
        // The turn of an upper arm has all of its twist already.
        let share = f64::from(share) - if driver == part.joint { 1.0 } else { 0.0 };
        times(turn, turn_about(axis, angle * share))
    };
    parts.iter().map(own).collect()
}

/// The turns of the joints that those of the parts come from.
pub fn gathered(parts: &[Part], rest: &[Vec3], turns: &[[f32; 4]]) -> Vec<[f64; 4]> {
    let of = |number: usize| turns[number].map(f64::from);
    (0..rest.len())
        .map(|joint| {
            let turn = of(joint);
            if !FROM_THE_START.contains(&joint) {
                return turn;
            }
            // From the first part to one further along there is only twist.
            let Some((far, share)) = parts.iter().enumerate().rev().find_map(|(number, part)| {
                let (_, share) = part.twist?;
                (part.joint == joint && share > 0.0).then_some((number, f64::from(share)))
            }) else {
                return turn;
            };
            let axis = normalize(sub(rest[joint + 1], rest[joint]));
            let [x, y, z, w] = twist_around(times(conjugate(turn), of(far)), axis);
            let angle = 2.0 * (x * axis[0] + y * axis[1] + z * axis[2]).atan2(w);
            times(turn, turn_about(axis, angle / share))
        })
        .collect()
}
