//! Poses that go on: the movement around each of them.

use crate::Pose;

/// Made by `tools/build_motions.py`.
const MOTIONS: &[u8] = include_bytes!("../data/motions.bin");

/// The movement of a pose, on the average body.
pub struct Motion {
    pub loops: bool,
    pub seconds: f64,
    /// How far (m) the feet are over the ground in every frame.
    lift: Vec<f64>,
    /// Turns of the joints in space in every frame (quaternions).
    frames: Vec<Vec<[f64; 4]>>,
}

/// Values between the two in the middle of four that follow each other, without
/// corners at any of them.
fn smooth(values: [f64; 4], t: f64) -> f64 {
    let [a, b, c, d] = values;
    let (out, back) = ((c - a) / 2.0, (d - b) / 2.0);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * b
        + (t3 - 2.0 * t2 + t) * out
        + (3.0 * t2 - 2.0 * t3) * c
        + (t3 - t2) * back
}

impl Motion {
    /// One for every pose, in the order of [`Pose::ALL`].
    pub fn load(joints: usize) -> Vec<Self> {
        let mut rest = MOTIONS;
        let mut take = |count: usize| {
            let (taken, after) = rest.split_at(count);
            rest = after;
            taken
        };
        let words = |bytes: &[u8]| -> Vec<[u8; 4]> { bytes.as_chunks::<4>().0.to_vec() };
        assert_eq!(take(8), b"SFMOTN01", "motion data format");
        let counts = words(take(8));
        assert_eq!(u32::from_le_bytes(counts[0]) as usize, Pose::ALL.len());
        assert_eq!(u32::from_le_bytes(counts[1]) as usize, joints);
        let all = Pose::ALL.map(|_| {
            let head = words(take(12));
            let frames = u32::from_le_bytes(head[0]) as usize;
            let lift = words(take(frames * 4)).into_iter();
            let turns = take(frames * joints * 8).as_chunks::<8>().0;
            let turn = |bytes: &[u8; 8]| {
                let parts = bytes.as_chunks::<2>().0;
                let turn: [f64; 4] =
                    std::array::from_fn(|k| f64::from(i16::from_le_bytes(parts[k])));
                let size = turn.iter().map(|part| part * part).sum::<f64>().sqrt();
                turn.map(|part| part / size)
            };
            Self {
                loops: u32::from_le_bytes(head[1]) != 0,
                seconds: f32::from_le_bytes(head[2]).into(),
                lift: lift.map(|value| f32::from_le_bytes(value).into()).collect(),
                frames: (turns.chunks(joints))
                    .map(|frame| frame.iter().map(turn).collect())
                    .collect(),
            }
        });
        assert!(rest.is_empty(), "motion data size");
        all.into()
    }

    /// The frames around a moment, and how far it is from the second to the
    /// third of them.
    fn around(&self, seconds: f64) -> ([usize; 4], f64) {
        let last = self.frames.len() - 1;
        let share = seconds / self.seconds;
        let share = if self.loops {
            share.rem_euclid(1.0)
        } else {
            share.clamp(0.0, 1.0)
        };
        let at = share * last as f64;
        let k = (at as usize).min(last - 1);
        // The last frame of what goes round is the first one again.
        let around = if self.loops {
            [(k + last - 1) % last, k, k + 1, (k + 2) % last]
        } else {
            [k.saturating_sub(1), k, k + 1, (k + 2).min(last)]
        };
        (around, at - k as f64)
    }

    /// Turns of the joints at a moment.
    pub fn turns(&self, seconds: f64) -> Vec<[f64; 4]> {
        let (around, t) = self.around(seconds);
        let near = around.map(|k| &self.frames[k]);
        (0..near[0].len())
            .map(|joint| {
                let middle = near[1][joint];
                // A turn has two signs: all with that of the same one.
                let same = near.map(|frame| {
                    let turn = frame[joint];
                    let along: f64 = turn.iter().zip(middle).map(|(a, b)| a * b).sum();
                    turn.map(|part| part * if along < 0.0 { -1.0 } else { 1.0 })
                });
                let turn: [f64; 4] = std::array::from_fn(|k| smooth(same.map(|turn| turn[k]), t));
                let size = turn.iter().map(|part| part * part).sum::<f64>().sqrt();
                turn.map(|part| part / size)
            })
            .collect()
    }

    pub fn lift(&self, seconds: f64) -> f64 {
        let (around, t) = self.around(seconds);
        smooth(around.map(|k| self.lift[k]), t).max(0.0)
    }
}
