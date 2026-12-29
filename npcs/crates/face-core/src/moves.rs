//! What single muscles of the face do: closed eyes, a dropped jaw, the corners
//! of the mouth pulled up. Expressions are made of these, and so is a face that
//! blinks and speaks.
//!
//! The movements are those of Google's GNM Head v4.0 (Apache-2.0, see
//! `data/LICENSE-GNM.txt`), one for each parameter of the OpenXR extension
//! `XR_ANDROID_face_tracking`; see `tools/build_moves.py`.

use crate::math::Vec3;

const MOVES: &[u8] = include_bytes!("../data/gnm-moves.bin");
const NAME: usize = 24;
const COUNT: usize = 68;

/// In the order of the file; `l` is the left side of the player.
const NAMES: [&str; COUNT] = [
    "brow_lowerer_l",
    "brow_lowerer_r",
    "cheek_puff_l",
    "cheek_puff_r",
    "cheek_raiser_l",
    "cheek_raiser_r",
    "cheek_suck_l",
    "cheek_suck_r",
    "chin_raiser_b",
    "chin_raiser_t",
    "dimpler_l",
    "dimpler_r",
    "eyes_closed_l",
    "eyes_closed_r",
    "eyes_look_down_l",
    "eyes_look_down_r",
    "eyes_look_left_l",
    "eyes_look_left_r",
    "eyes_look_right_l",
    "eyes_look_right_r",
    "eyes_look_up_l",
    "eyes_look_up_r",
    "inner_brow_raiser_l",
    "inner_brow_raiser_r",
    "jaw_drop",
    "jaw_sideways_left",
    "jaw_sideways_right",
    "jaw_thrust",
    "lid_tightener_l",
    "lid_tightener_r",
    "lip_corner_depressor_l",
    "lip_corner_depressor_r",
    "lip_corner_puller_l",
    "lip_corner_puller_r",
    "lip_funneler_lb",
    "lip_funneler_lt",
    "lip_funneler_rb",
    "lip_funneler_rt",
    "lip_pressor_l",
    "lip_pressor_r",
    "lip_pucker_l",
    "lip_pucker_r",
    "lip_stretcher_l",
    "lip_stretcher_r",
    "lip_suck_lb",
    "lip_suck_lt",
    "lip_suck_rb",
    "lip_suck_rt",
    "lip_tightener_l",
    "lip_tightener_r",
    "lips_toward",
    "lower_lip_depressor_l",
    "lower_lip_depressor_r",
    "mouth_left",
    "mouth_right",
    "nose_wrinkler_l",
    "nose_wrinkler_r",
    "outer_brow_raiser_l",
    "outer_brow_raiser_r",
    "upper_lid_raiser_l",
    "upper_lid_raiser_r",
    "upper_lip_raiser_l",
    "upper_lip_raiser_r",
    "tongue_out",
    "tongue_left",
    "tongue_right",
    "tongue_up",
    "tongue_down",
];

/// How far every muscle of a face goes: for faces that blink, speak or change
/// from one expression to another. All of them at rest by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Muscles([i16; COUNT]);

impl Default for Muscles {
    fn default() -> Self {
        Self([0; COUNT])
    }
}

impl Muscles {
    /// Steps between a muscle at rest and one that goes all the way.
    const FULL: f64 = 1000.0;

    /// Names of the movements: those of the OpenXR extension
    /// `XR_ANDROID_face_tracking`, as `jaw_drop` or `eyes_closed_l`.
    pub const fn names() -> &'static [&'static str; COUNT] {
        &NAMES
    }

    /// The numbers and sides of a movement: those of both sides of the face for
    /// a name without its side, as `eyes_closed`. The left side is 1, the right
    /// one -1.
    pub(crate) fn find(name: &str) -> impl Iterator<Item = (usize, f64)> {
        NAMES.iter().enumerate().filter_map(move |(index, full)| {
            let side = match full.strip_prefix(name)? {
                "" | "_b" | "_t" => 0.0,
                "_l" | "_lb" | "_lt" => 1.0,
                "_r" | "_rb" | "_rt" => -1.0,
                _ => return None,
            };
            Some((index, side))
        })
    }

    /// One of them, or the same one on both sides, from 0 at rest to 1. `None`
    /// for a name that does not exist.
    pub fn with(mut self, name: &str, amount: f64) -> Option<Self> {
        let mut found = false;
        for (index, _) in Self::find(name) {
            self = self.with_index(index, amount);
            found = true;
        }
        found.then_some(self)
    }

    /// How far a movement goes; the mean of both sides for a name without one.
    pub fn get(&self, name: &str) -> f64 {
        let (sum, count) = Self::find(name).fold((0.0, 0.0), |(sum, count), (index, _)| {
            (sum + self.amount(index), count + 1.0)
        });
        sum / f64::max(count, 1.0)
    }

    pub(crate) fn amount(&self, index: usize) -> f64 {
        f64::from(self.0[index]) / Self::FULL
    }

    pub(crate) fn with_index(mut self, index: usize, amount: f64) -> Self {
        self.0[index] = (amount.clamp(-1.5, 1.5) * Self::FULL).round() as i16;
        self
    }

    /// Part of the way to another face.
    #[must_use]
    pub fn towards(&self, other: &Self, share: f64) -> Self {
        Self(std::array::from_fn(|k| {
            let [from, to] = [self.0[k], other.0[k]].map(f64::from);
            (from + (to - from) * share).round() as i16
        }))
    }
}

/// One movement: the vertices of the head that take part, and how far they go.
pub(crate) struct Movement {
    pub name: &'static str,
    scale: f64,
    vertices: Vec<u16>,
    steps: &'static [[u8; 6]],
}

impl Movement {
    /// All of them, in the order of the file. It is fixed at build time, so
    /// malformed data is a packaging bug.
    pub fn load(vertex_count: usize) -> Vec<Self> {
        let mut rest = MOVES;
        let mut take = |count: usize| {
            let (taken, left) = rest.split_at(count);
            rest = left;
            taken
        };
        let count = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().expect("four bytes"));
        assert_eq!(take(8), b"SFMOVE01", "movement data format");
        let (vertices, moves) = (count(take(4)), count(take(4)));
        assert_eq!(vertices as usize, vertex_count, "movements of another head");
        let all = (0..moves)
            .map(|_| {
                let name = take(NAME);
                let end = name.iter().position(|&byte| byte == 0).unwrap_or(NAME);
                let scale = f32::from_le_bytes(take(4).try_into().expect("four bytes"));
                let count = count(take(4)) as usize;
                let numbers = take((count * 2).next_multiple_of(4));
                let steps = take((count * 6).next_multiple_of(4));
                let name = std::str::from_utf8(&name[..end]);
                Self {
                    name: name.expect("name of a movement"),
                    scale: scale.into(),
                    vertices: (numbers.as_chunks::<2>().0[..count].iter())
                        .map(|&bytes| u16::from_le_bytes(bytes))
                        .collect(),
                    steps: &steps.as_chunks::<6>().0[..count],
                }
            })
            .collect();
        assert!(rest.is_empty(), "movement data size");
        let all: Vec<Self> = all;
        assert!(all.iter().map(|one| one.name).eq(NAMES), "movement names");
        all
    }

    /// The vertices that move, and how far (m).
    pub fn steps(&self) -> impl Iterator<Item = (usize, Vec3)> {
        (self.vertices.iter().zip(self.steps)).map(|(&vertex, bytes)| {
            let step = [0, 2, 4].map(|k| i16::from_le_bytes([bytes[k], bytes[k + 1]]));
            (
                usize::from(vertex),
                step.map(|value| f64::from(value) * self.scale),
            )
        })
    }

    pub fn apply(&self, amount: f64, positions: &mut [Vec3]) {
        if amount == 0.0 {
            return;
        }
        for (vertex, step) in self.steps() {
            for (place, step) in positions[vertex].iter_mut().zip(step) {
                *place += amount * step;
            }
        }
    }
}
