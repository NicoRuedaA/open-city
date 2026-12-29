//! What people do with their arms while they stand and wait.

use face_core::{Profile, Randomizer, hash_seed};

use crate::anatomy::Anatomy;
use crate::data::{Data, joint};
use crate::math::{
    Vec3, add, conjugate, cross, dot, length, normalize, part_of_turn, scale, sub, times,
    turn_about, turned, twist_around,
};

type Turn = [f64; 4];

/// Joints of a hand after the wrist: thumb, then the fingers from the index to
/// the little one, four each.
const FINGERS: std::ops::RangeInclusive<usize> = 1..=20;
/// Parts of the skeleton that share the twist of the upper arm and of the
/// forearm, and how much of it they take; right and left.
const TWISTS: [[[(usize, f64); 3]; 2]; 2] = [
    [
        [(76, 0.25), (77, 0.5), (78, 0.75)],
        [(82, 0.25), (83, 0.5), (84, 0.75)],
    ],
    [
        [(79, 0.25), (80, 0.5), (81, 0.75)],
        [(85, 0.25), (86, 0.5), (87, 0.75)],
    ],
];

/// How the arms of a standing player rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stance {
    /// Both hang.
    Loose,
    /// The right (0) or the left (1) hand on the hip.
    OneHip(usize),
    Hips,
    /// One hand holds the other behind the back.
    Behind,
    /// One hand holds the other in front of the belt, as in team pictures.
    Front,
}

impl Stance {
    pub fn of(profile: &Profile) -> Self {
        let text = format!("{}:body:arms", profile.seed());
        let mut random = Randomizer::new(hash_seed(&text));
        match random.next_f64() {
            ..0.36 => Self::Loose,
            ..0.46 => Self::OneHip(0),
            ..0.56 => Self::OneHip(1),
            ..0.70 => Self::Hips,
            ..0.86 => Self::Behind,
            _ => Self::Front,
        }
    }

    /// Whether the hand of a side rests on the shirt.
    pub fn touches(self, side: usize) -> bool {
        match self {
            Self::Loose | Self::Front => false,
            Self::OneHip(hand) => hand == side,
            Self::Hips | Self::Behind => true,
        }
    }
}

/// Where a hand goes.
struct Reach {
    wrist: Vec3,
    /// Where the elbow points to.
    elbow: Vec3,
    /// Where the fingers point to, and where the palm looks.
    fingers: Vec3,
    palm: Vec3,
    /// How far the fingers bend, compared with a loose hand.
    curl: f64,
}

/// Three axes at right angles, the first one as given.
fn frame(first: Vec3, near_second: Vec3) -> [Vec3; 3] {
    let third = normalize(cross(first, near_second));
    [first, cross(third, first), third]
}

/// The turn that takes one frame to another one.
fn between(from: [Vec3; 3], to: [Vec3; 3]) -> Turn {
    // Row r, column c of the sum of to[k] * from[k]^T.
    let row = |r: usize| {
        let column = |c: usize| (0..3).map(|k| to[k][r] * from[k][c]).sum::<f64>();
        [column(0), column(1), column(2), 0.0]
    };
    crate::math::Transform([row(0), row(1), row(2)]).turn()
}

impl Anatomy {
    /// Directions of the resting hand: along the fingers, and out of the palm.
    fn hand(&self, side: usize) -> [Vec3; 2] {
        let wrist = joint::ARMS[side][2];
        let at = |k: usize| self.joints[wrist + k];
        let along = normalize(sub(at(9), at(0)));
        // From the little finger to the index.
        let across = sub(at(5), at(17));
        let palm = normalize(cross(along, across));
        // The thumb is on the side of the palm.
        let towards = dot(palm, sub(at(4), at(5)));
        [along, scale(palm, towards.signum())]
    }

    /// Farthest that the trunk goes in a direction, between two heights over
    /// the ground of the average body.
    fn trunk(&self, data: &Data, way: Vec3, [low, high]: [f32; 2]) -> f64 {
        let first = data.active.len();
        (self.points[first..]
            .iter()
            .zip(&data.places[data.share.len()..]))
        .filter(|(_, [along, height])| *along < 0.0 && (low..high).contains(height))
        .map(|(&point, _)| dot(point, way))
        .fold(f64::MIN, f64::max)
    }

    /// Middle height (m) of the trunk between two heights of the average body.
    fn level(&self, data: &Data, [low, high]: [f32; 2]) -> f64 {
        let first = data.active.len();
        let heights = (self.points[first..]
            .iter()
            .zip(&data.places[data.share.len()..]))
        .filter(|(_, [along, height])| *along < 0.0 && (low..high).contains(height))
        .map(|(point, _)| point[1]);
        let (sum, count) = heights.fold((0.0, 0.0), |(sum, count), y| (sum + y, count + 1.0));
        sum / f64::max(count, 1.0)
    }

    /// Put the arms of a standing body where its stance has them.
    pub fn rest_arms(
        &self,
        data: &Data,
        profile: &Profile,
        turns: &mut [[f32; 4]],
        stance: Stance,
    ) {
        let text = format!("{}:body:hands", profile.seed());
        let mut random = Randomizer::new(hash_seed(&text));
        let mut around = |range: f64| (random.next_f64() + random.next_f64() - 1.0) * range;
        let leading = usize::from(around(1.0) > 0.0);
        let own = [[0; 3], [0; 3]].map(|three| three.map(|_: i32| around(1.0)));
        for (side, sign) in [-1.0, 1.0].into_iter().enumerate() {
            let [near, far, more] = own[side];
            if stance != Stance::Front && !stance.touches(side) {
                self.loosen(turns, side, 1.0 + 0.45 * near);
                continue;
            }
            let reach = match stance {
                Stance::Loose => continue,
                Stance::OneHip(_) | Stance::Hips => {
                    const BAND: [f32; 2] = [0.99, 1.05];
                    let out = self.trunk(data, [sign, 0.0, 0.0], BAND);
                    Reach {
                        wrist: [
                            sign * (out + 0.046),
                            self.level(data, BAND) + 0.010 * far,
                            self.joints[joint::SPINE[0]][2] - 0.020 + 0.012 * near,
                        ],
                        elbow: [sign, 0.0, -0.55 + 0.25 * near],
                        fingers: [-sign * 0.27, -0.45, 0.85],
                        palm: [-sign * 0.92, -0.35, -0.15],
                        curl: -0.2 + 0.4 * more,
                    }
                }
                Stance::Behind => {
                    const BAND: [f32; 2] = [0.86, 0.94];
                    let out = self.trunk(data, [0.0, 0.0, -1.0], BAND);
                    // One hand lies on the other one.
                    let above = side == leading;
                    Reach {
                        wrist: [
                            sign * if above { 0.050 } else { 0.036 },
                            self.level(data, BAND) + if above { 0.044 } else { 0.010 },
                            -out - if above { 0.082 } else { 0.044 },
                        ],
                        elbow: [sign, 0.0, -0.6],
                        fingers: [-sign * 0.75, -0.66, -0.12],
                        palm: [0.0, 0.0, 1.0],
                        curl: if above { 1.9 } else { 1.2 } + 0.2 * more,
                    }
                }
                Stance::Front => {
                    // In front of the belly, so that the shirt hangs freely.
                    let out = self.trunk(data, [0.0, 0.0, 1.0], [0.90, 1.12]);
                    let above = side == leading;
                    Reach {
                        wrist: [
                            sign * if above { 0.078 } else { 0.066 },
                            self.level(data, [0.92, 0.98]) + if above { 0.026 } else { 0.0 },
                            out + if above { 0.108 } else { 0.072 },
                        ],
                        elbow: [sign, 0.0, -0.45],
                        fingers: [-sign * 0.88, -0.46, 0.05],
                        palm: [0.0, -0.15, -1.0],
                        curl: if above { 1.9 } else { 1.1 } + 0.2 * more,
                    }
                }
            };
            self.reach(data, turns, side, &reach);
        }
    }

    /// Hands that hang go on like the forearm, with the thumb beside the
    /// fingers.
    fn loosen(&self, turns: &mut [[f32; 4]], side: usize, curl: f64) {
        let [_, elbow, wrist] = joint::ARMS[side];
        let along = normalize(sub(self.joints[wrist], self.joints[elbow]));
        let now = |k: usize| turns[k].map(f64::from);
        let bent = times(conjugate(now(elbow)), now(wrist));
        let twist = twist_around(bent, along);
        // What is left without the twist is the bend of the wrist.
        let bend = times(bent, conjugate(twist));
        let straight = times(now(elbow), times(part_of_turn(bend, 0.35), twist));
        self.set_hand(turns, side, straight, curl);
    }

    /// Turn a hand, whose fingers go with it and bend some more or less.
    fn set_hand(&self, turns: &mut [[f32; 4]], side: usize, hand: Turn, curl: f64) {
        let wrist = joint::ARMS[side][2];
        let back = conjugate(turns[wrist].map(f64::from));
        let [along, palm] = self.hand(side);
        // Around this axis fingers bend towards the palm.
        let axis = normalize(cross(along, palm));
        for k in FINGERS {
            let own = times(back, turns[wrist + k].map(f64::from));
            let thumb = k <= 4;
            let own = if thumb {
                // Beside the index finger instead of away from it.
                let aside = normalize(sub(self.joints[wrist + 5], self.joints[wrist + 17]));
                let thumb = normalize(sub(self.joints[wrist + 4], self.joints[wrist + 1]));
                let beside = normalize(add(add(along, scale(palm, 0.30)), scale(aside, 0.22)));
                let closer = normalize(cross(thumb, beside));
                let angle = dot(thumb, beside).clamp(-1.0, 1.0).acos();
                times(turn_about(closer, 0.62 * angle), own)
            } else {
                // The outer fingers bend more.
                let finger = ((k - 5) / 4) as f64;
                let step = ((k - 5) % 4) as f64;
                let more = (curl - 1.0) * (0.12 + 0.13 * step.min(2.0)) * (1.0 + 0.18 * finger);
                times(turn_about(axis, more), own)
            };
            turns[wrist + k] = times(hand, own).map(|value| value as f32);
        }
        turns[wrist] = hand.map(|value| value as f32);
    }

    /// Bring a wrist to a place, with the elbow where it bends naturally.
    fn reach(&self, data: &Data, turns: &mut [[f32; 4]], side: usize, to: &Reach) {
        let [shoulder, elbow, wrist] = joint::ARMS[side];
        let at = |k: usize| self.joints[k];
        let start = self.places(data, turns)[shoulder];
        let (upper, lower) = (sub(at(elbow), at(shoulder)), sub(at(wrist), at(elbow)));
        let (long, short) = (length(upper), length(lower));
        let way = sub(to.wrist, start);
        let far = length(way).min((long + short) * 0.985);
        let way = normalize(way);
        // The three sides of the triangle give the place of the elbow.
        let along = (long * long + far * far - short * short) / (2.0 * far);
        let aside = (long * long - along * along).max(0.0).sqrt();
        let out = normalize(sub(to.elbow, scale(way, dot(to.elbow, way))));
        let bend = add(scale(way, along), scale(out, aside));
        let (above, below) = (normalize(bend), normalize(sub(scale(way, far), bend)));
        // Elbows bend like hinges, forwards on the body of the model.
        let hinge = normalize(cross(above, below));
        let rest = normalize(cross(upper, lower));
        let arm = between(frame(normalize(upper), rest), frame(above, hinge));
        let forearm = between(frame(normalize(lower), rest), frame(below, hinge));

        // The forearm turns the palm, and the wrist bends a bit.
        let [fingers, palm] = self.hand(side);
        let flat = |v: Vec3| normalize(sub(v, scale(below, dot(v, below))));
        let (now, wanted) = (flat(turned(forearm, palm)), flat(to.palm));
        let turning = dot(cross(now, wanted), below).atan2(dot(now, wanted));
        let hand = times(turn_about(below, turning.clamp(-1.7, 1.7)), forearm);
        let (now, wanted) = (turned(hand, fingers), normalize(to.fingers));
        let angle = dot(now, wanted).clamp(-1.0, 1.0).acos().min(0.7);
        let hand = if angle > 1e-3 {
            times(turn_about(normalize(cross(now, wanted)), angle), hand)
        } else {
            hand
        };
        self.set_hand(turns, side, hand, to.curl);

        // The skin twists little by little along the bones.
        let trunk = data.parents[shoulder]
            .map_or([0.0, 0.0, 0.0, 1.0], |parent| turns[parent].map(f64::from));
        let mut set = |part: usize, turn: Turn| turns[part] = turn.map(|value| value as f32);
        let twist = |from: Turn, to: Turn, axis: Vec3| {
            twist_around(times(conjugate(from), to), normalize(axis))
        };
        let [above, below] = TWISTS[side];
        let own = twist(trunk, arm, upper);
        set(shoulder, times(arm, conjugate(own)));
        for (part, share) in above {
            set(part, times(arm, part_of_turn(own, share - 1.0)));
        }
        let own = twist(forearm, hand, lower);
        set(elbow, forearm);
        for (part, share) in below {
            set(part, times(forearm, part_of_turn(own, share)));
        }
    }
}
