//! Moves that were recorded, laid on the skeleton of everybody.
//!
//! The data has turns of the bones, and places of the hips and the feet for legs
//! of 1 m. So everybody moves like the people who were recorded, with their own
//! size, and the legs are bent again for the feet to stand where they should.

use std::sync::OnceLock;

use face_core::Presentation;

use super::holding::{Grip, Hand, InHands, Pose, Uses};
use super::{
    Body, CLAVICLES, Clip, ClipFrame, Held, Mimic, Obstacle, Partner, STILL, Step, Turn, along,
    axes, between, mixed, unit,
};
use crate::data::joint;
use crate::math::{
    Vec3, add, conjugate, cross, dot, length, lerp, normalize, scale, smoothstep, sub, times,
    turn_around, turned,
};
use crate::{FRAMES_PER_SECOND, Motion, Prop};

/// Made by `tools/build_captures.py`.
const CAPTURES: &[u8] = include_bytes!("../../data/captures.bin");

/// Numbers and turns of a frame, and where each kind of turn begins.
const NUMBERS: usize = 25;
const TURNS: usize = 50;
const ARMS: [usize; 2] = [6, 10];
const LEGS: [usize; 2] = [14, 17];
const FINGERS: [usize; 2] = [20, 35];

/// How far (degrees) a jaw goes that is all open, as in `FaceMove::JawOpen`.
const OPEN: f64 = 17.0;

/// How somebody of the recordings stands.
pub(super) struct Stand {
    /// Height of the hips over the balls of the feet, for legs of 1 m.
    hips: f64,
    /// Where the right upper arm, forearm and hand go, and the palm looks.
    pub arm: [Vec3; 4],
    /// Lengths of a hand up to the knuckles, and of a leg (m).
    pub hand: f64,
    leg: f64,
}

/// What a recorded hand holds: its pose, seen from the wrist (m) of a hand that
/// hangs, and the turns of the fingers.
pub(super) struct Hold {
    pub pose: Pose,
    pub fingers: [Turn; 15],
}

/// Where a thing is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum On {
    Hips,
    Hand(usize),
    Ground,
}

/// Something that is used in a move, from a moment to another one (0 to 1).
struct Thing {
    name: String,
    on: On,
    when: [f64; 2],
    /// One, or one for every frame.
    poses: Vec<Pose>,
}

/// A recorded move.
struct Take {
    /// Frames per second.
    rate: f64,
    /// Meters per second for legs of 1 m.
    speed: f64,
    /// Whether the last moment is the first one again.
    repeats: bool,
    frames: Vec<Moment>,
    /// When (0 to 1), and how strong: brows down and up, eyes narrow, upper lip
    /// up, jaw open, eyes wide, eyes closed, lower lip down.
    faces: Vec<[f64; 9]>,
    hits: Vec<f64>,
    partner: Option<(String, [f64; 4])>,
    things: Vec<Thing>,
}

/// A recorded move of the woman and of the man.
struct Pair {
    name: String,
    /// Whether it is one of the action moves, whose people stand otherwise.
    acts: bool,
    takes: [Take; 2],
}

#[derive(Clone)]
struct Moment {
    numbers: [f64; NUMBERS],
    turns: [Turn; TURNS],
}

struct Captures {
    /// Of the woman and the man of the captures, and of those of the action moves.
    stands: [Stand; 4],
    pairs: Vec<Pair>,
    /// Name of the move, the hand (0, 1, or 2 for the left one before it taps),
    /// and how the woman and the man of the action moves hold it.
    holds: Vec<(String, usize, [Hold; 2])>,
}

/// Takes numbers from the data.
struct Reader(&'static [u8]);

impl Reader {
    fn take(&mut self, count: usize) -> &'static [u8] {
        let (taken, after) = self.0.split_at(count);
        self.0 = after;
        taken
    }

    fn word(&mut self) -> [u8; 4] {
        self.take(4).try_into().expect("four bytes")
    }

    fn count(&mut self) -> usize {
        u32::from_le_bytes(self.word()) as usize
    }

    fn real(&mut self) -> f64 {
        f64::from(f32::from_le_bytes(self.word()))
    }

    fn reals<const N: usize>(&mut self) -> [f64; N] {
        [0; N].map(|_| self.real())
    }

    fn name(&mut self, size: usize) -> String {
        let name = self.take(size);
        let end = name.iter().position(|&byte| byte == 0).unwrap_or(size);
        String::from_utf8(name[..end].to_vec()).expect("a name in the captures")
    }

    fn pose(&mut self) -> Pose {
        (self.reals(), unit(self.reals()))
    }

    fn moment(&mut self) -> Moment {
        let bytes = self.take(2 * (NUMBERS + 4 * TURNS));
        let value = |k: usize| f64::from(i16::from_le_bytes([bytes[2 * k], bytes[2 * k + 1]]));
        Moment {
            numbers: std::array::from_fn(|k| match k {
                9 | 10 | 23 | 24 => value(k) / 32_767.0,
                11..=13 => value(k) / 100.0,
                14 | 15 => value(k) / 2_000.0,
                _ => value(k) / 5_000.0,
            }),
            turns: std::array::from_fn(|k| {
                unit([0, 1, 2, 3].map(|part| value(NUMBERS + 4 * k + part)))
            }),
        }
    }

    fn thing(&mut self) -> Thing {
        Thing {
            name: self.name(8),
            on: match self.count() {
                0 => On::Hips,
                3 => On::Ground,
                hand => On::Hand(hand - 1),
            },
            when: self.reals(),
            poses: (0..self.count()).map(|_| self.pose()).collect(),
        }
    }

    fn a_take(&mut self) -> Take {
        let frames = self.count();
        let (rate, speed, repeats) = (self.count() as f64, self.real(), self.count() == 1);
        let [faces, hits, partners, things] = [0; 4].map(|_| self.count());
        Take {
            rate,
            speed,
            repeats,
            frames: (0..frames).map(|_| self.moment()).collect(),
            faces: (0..faces).map(|_| self.reals()).collect(),
            hits: (0..hits).map(|_| self.real()).collect(),
            partner: (0..partners).map(|_| (self.name(16), self.reals())).last(),
            things: (0..things).map(|_| self.thing()).collect(),
        }
    }
}

/// The file is fixed at build time, so malformed data is a packaging bug.
fn captures() -> &'static Captures {
    static ALL: OnceLock<Captures> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut data = Reader(CAPTURES);
        assert_eq!(data.take(8), b"SFCAPT02", "capture data format");
        let moves = data.count();
        assert_eq!(data.count(), TURNS, "turns of a captured frame");
        let holds = data.count();
        let stands = [0; 4].map(|_| Stand {
            hips: data.real(),
            arm: [0; 4].map(|_| data.reals()),
            hand: data.real(),
            leg: data.real(),
        });
        let pairs = (0..moves).map(|_| Pair {
            name: data.name(16),
            acts: data.count() == 1,
            takes: [0; 2].map(|_| data.a_take()),
        });
        let pairs = pairs.collect();
        let holds = (0..holds).map(|_| {
            let (name, hand) = (data.name(16), data.count());
            let own = [0; 2].map(|_| Hold {
                pose: data.pose(),
                fingers: [0; 15].map(|_| unit(data.reals())),
            });
            (name, hand, own)
        });
        let holds = holds.collect();
        assert!(data.0.is_empty(), "capture data size");
        Captures {
            stands,
            pairs,
            holds,
        }
    })
}

impl Take {
    fn seconds(&self) -> f64 {
        (self.frames.len() - 1) as f64 / self.rate
    }

    /// A moment from 0 to 1, without corners at the recorded ones.
    fn at(&self, at: f64) -> Moment {
        let last = self.frames.len() - 1;
        let place = at.clamp(0.0, 1.0) * last as f64;
        let k = (place as usize).min(last - 1);
        let t = place - k as f64;
        let near = match self.repeats {
            true => [(k + last - 1) % last, k, k + 1, (k + 2) % last],
            false => [k.saturating_sub(1), k, k + 1, (k + 2).min(last)],
        };
        let near = near.map(|k| &self.frames[k]);
        let smooth = |[a, b, c, d]: [f64; 4]| {
            let (out, back) = ((c - a) / 2.0, (d - b) / 2.0);
            super::cubic([b, c], [out, back], 1.0, t)
        };
        Moment {
            numbers: std::array::from_fn(|k| match k {
                // Feet that stand must not swing past their place.
                3..11 | 23.. => near[1].numbers[k] + (near[2].numbers[k] - near[1].numbers[k]) * t,
                _ => smooth(near.map(|moment| moment.numbers[k])),
            }),
            turns: std::array::from_fn(|k| {
                let middle = near[1].turns[k];
                // A turn has two signs: all with that of the same one.
                let same = near.map(|moment| {
                    let turn = moment.turns[k];
                    let along: f64 = (0..4).map(|part| turn[part] * middle[part]).sum();
                    turn.map(|part| if along < 0.0 { -part } else { part })
                });
                unit([0, 1, 2, 3].map(|part| smooth(same.map(|turn| turn[part]))))
            }),
        }
    }

    /// What the face does at a moment from 0 to 1.
    fn face(&self, at: f64) -> Mimic {
        let next = self.faces.partition_point(|face| face[0] <= at);
        let (Some(b), Some(a)) = (
            self.faces.get(next).or(self.faces.last()),
            self.faces.get(next.saturating_sub(1)),
        ) else {
            return Mimic::default();
        };
        let share = smoothstep(a[0], b[0].max(a[0] + 1e-6), at);
        let [
            brows_down,
            brows,
            squint,
            upper_lip,
            jaw,
            wide,
            blink,
            lower_lip,
        ] = std::array::from_fn(|k| (a[k + 1] + (b[k + 1] - a[k + 1]) * share).clamp(0.0, 1.0));
        Mimic {
            blink,
            jaw,
            brows,
            brows_down,
            squint,
            wide,
            upper_lip,
            lower_lip,
            ..Mimic::default()
        }
    }
}

/// What the face does while the body moves, at a moment from 0 to 1.
fn feeling(motion: Motion, jaw: f64, at: f64) -> Mimic {
    let ends = smoothstep(0.0, 0.12, at) * (1.0 - smoothstep(0.86, 1.0, at));
    let face = |smile: f64, brows: f64| Mimic {
        smile,
        brows,
        ..Mimic::default()
    };
    match motion {
        // They have to go on from the end to the beginning.
        Motion::Laugh => face(0.95, 0.3),
        Motion::Clap => face(0.6, 0.2),
        Motion::Strut => face(0.15, 0.0),
        Motion::Nod => face(0.4 * ends, 0.2 * ends),
        Motion::Shrug => face(0.0, 0.8 * along(&[[0.1, 0.0], [0.45, 1.0], [0.9, 0.0]], at)),
        Motion::Argue => face(0.0, 0.35),
        // Eyes close at the height of a yawn or a cough.
        Motion::Yawn => Mimic {
            blink: smoothstep(0.35, 0.7, jaw),
            brows: 0.6 * jaw,
            ..Mimic::default()
        },
        Motion::Cough => Mimic {
            blink: smoothstep(0.08, 0.17, jaw),
            ..Mimic::default()
        },
        _ => Mimic::default(),
    }
}

/// How far the skin of a head is from its middle, in every direction. Hands that
/// were recorded at another face would go into a wider one.
struct Skull {
    middle: Vec3,
    reach: [[f64; AROUND]; HIGH],
}

const AROUND: usize = 24;
const HIGH: usize = 12;

impl Skull {
    fn new(body: &Body) -> Self {
        let rig = body.rig;
        let own = rig.points.iter().zip(&rig.share);
        let own = || {
            own.clone()
                .filter(|(_, share)| **share > 0.99)
                .map(|(p, _)| *p)
        };
        let [low, high] = [f64::min, f64::max]
            .map(|pick| own().reduce(|a, b| [0, 1, 2].map(|k| pick(a[k], b[k]))));
        let middle = scale(add(low.unwrap_or_default(), high.unwrap_or_default()), 0.5);
        let mut reach = [[0.0f64; AROUND]; HIGH];
        for point in own() {
            let way = sub(point, middle);
            let far = length(way);
            let [up, around] = Self::cell(way);
            // Between the points there is skin too.
            for row in [up.floor(), up.ceil()] {
                for column in [around.floor(), around.ceil()] {
                    let row = (row as usize).min(HIGH - 1);
                    let own = &mut reach[row][column as usize % AROUND];
                    *own = own.max(far);
                }
            }
        }
        Self { middle, reach }
    }

    /// Row and column of a direction.
    fn cell([x, y, z]: Vec3) -> [f64; 2] {
        let up = y.atan2(x.hypot(z)) / std::f64::consts::PI + 0.5;
        let around = (x.atan2(z) / std::f64::consts::TAU).rem_euclid(1.0);
        [up * (HIGH - 1) as f64, around * AROUND as f64]
    }

    /// How deep a point is inside.
    fn depth(&self, point: Vec3) -> f64 {
        let way = sub(point, self.middle);
        let [up, around] = Self::cell(way);
        let row = (up as usize).min(HIGH - 2);
        let (up, column) = (up - row as f64, around as usize);
        let at = |row: usize| {
            let [a, b] = [column, column + 1].map(|k| self.reach[row][k % AROUND]);
            a + (b - a) * around.fract()
        };
        at(row) + (at(row + 1) - at(row)) * up - length(way)
    }
}

/// A thing of a move, as somebody uses it: on what, from when until when, and
/// its poses, seen from the wrist of a hand that hangs or from between the hips
/// (units).
struct Used {
    prop: Prop,
    on: On,
    when: [f64; 2],
    poses: Vec<Pose>,
    /// How the fingers are bent around it since the recorded ones.
    bends: [Turn; 15],
}

/// The most that is needed around every frame, less the farther it is in time,
/// and without corners.
fn widened(needs: &[Vec3], repeats: bool) -> Vec<Vec3> {
    const SOON: usize = 9;
    const SMOOTH: usize = 4;
    // The last frame of those that repeat is the first one.
    let last = needs.len() - 1;
    let near = |k: usize, wide: usize| {
        (0..=2 * wide).filter_map(move |j| {
            let other = match repeats {
                true => (k + j + wide * last - wide) % last,
                false => (k + j).checked_sub(wide).filter(|&other| other <= last)?,
            };
            Some((other, j.abs_diff(wide) as f64 / (wide + 1) as f64))
        })
    };
    let most: Vec<Vec3> = (0..=last)
        .map(|k| {
            let own = near(k, SOON).map(|(other, far)| {
                // All of it is needed as long as the next step looks around.
                let share = 1.0 - smoothstep(SMOOTH as f64 / (SOON + 1) as f64, 1.0, far);
                scale(needs[other], share)
            });
            own.max_by(|a, b| length(*a).total_cmp(&length(*b)))
                .expect("its own")
        })
        .collect();
    (0..=last)
        .map(|k| {
            let (mut sum, mut all) = ([0.0; 3], 0.0);
            for (other, far) in near(k, SMOOTH) {
                sum = add(sum, scale(most[other], 1.0 - far));
                all += 1.0 - far;
            }
            scale(sum, 1.0 / all)
        })
        .collect()
}

/// The solution of three equations.
fn solved(rows: [Vec3; 3], right: Vec3) -> Vec3 {
    let all = dot(rows[0], cross(rows[1], rows[2]));
    // Rows and columns are the same ones here.
    let own = [
        dot(right, cross(rows[1], rows[2])),
        dot(rows[0], cross(right, rows[2])),
        dot(rows[0], cross(rows[1], right)),
    ];
    scale(own, 1.0 / all)
}

/// How fingers are bent around something since they were recorded.
fn bends(grip: &Grip, fingers: &[Turn; 15]) -> [Turn; 15] {
    std::array::from_fn(|k| times(grip.fingers[k], conjugate(fingers[k])))
}

impl Used {
    /// Its pose at a moment from 0 to 1.
    fn pose(&self, at: f64) -> Pose {
        let last = self.poses.len() - 1;
        let place = at * last as f64;
        let k = (place as usize).min(last.saturating_sub(1));
        let ((from, own), (to, next)) = (self.poses[k], self.poses[(k + 1).min(last)]);
        let share = place - k as f64;
        (lerp(from, to, share), mixed(own, next, share))
    }

    /// How much it is there, with a while (0 to 1) to come and go.
    fn share(&self, at: f64, soon: f64) -> f64 {
        let [from, to] = self.when;
        smoothstep(from - soon, from, at) * (1.0 - smoothstep(to, to + soon, at))
    }
}

impl Body<'_> {
    /// A recorded move, by its key.
    pub(super) fn plays(mut self, motion: Motion) -> Clip {
        let all = captures();
        let man = match self.presentation {
            Presentation::Feminine => 0,
            Presentation::Masculine => 1,
            Presentation::Neutral => usize::from(self.random.next_f64() < 0.5),
        };
        let pair = (all.pairs.iter())
            .find(|pair| pair.name == motion.key())
            .expect("a capture for every such motion");
        // Some were recorded by the man only.
        let one = if pair.takes[man].frames.is_empty() {
            1 - man
        } else {
            man
        };
        let take = &pair.takes[one];
        let stand = &all.stands[2 * usize::from(pair.acts) + one];
        let leg = self.legs.each_ref().map(|leg| leg.long.iter().sum::<f64>());
        let leg = (leg[0] + leg[1]) / 2.0;
        // Long legs swing slower, as pendulums do; what hands do takes the same
        // time for everybody.
        const RECORDED: f64 = 0.81;
        let slower = match take.speed > 0.0 || !take.repeats {
            true => (leg * self.unit / RECORDED).sqrt(),
            false => 1.0,
        };
        let wanted = take.seconds() * slower / self.manner.pace;
        let count = self.moments(wanted).max(8);
        let seconds = count as f64 / FRAMES_PER_SECOND;
        let speed = take.speed * leg * take.seconds() / seconds;

        let blinks = self.blinks(seconds);
        let speech = matches!(
            motion,
            Motion::Chat | Motion::Argue | Motion::CalmDown | Motion::ShowWay | Motion::Call
        );
        let mouth = speech.then(|| self.speech(seconds));
        let skull = Skull::new(&self);
        let moments: Vec<_> = (0..=count)
            .map(|moment| take.at(moment as f64 / count as f64))
            .collect();
        let lifts = (!take.repeats).then(|| self.lifts(&moments, leg));
        let lift = |number: usize, side: usize| lifts.as_ref().map(|own| own[number][side]);
        // Hips and legs of other proportions: lower, if a foot is out of reach.
        let mut low = 0.0f64;
        for (number, moment) in moments.iter().enumerate() {
            let frame = self.trunk(moment, stand, leg, 0.0);
            for side in 0..2 {
                if !take.repeats && moment.numbers[9 + side] < 0.5 {
                    continue;
                }
                let step = self.foot(moment, side, leg, lift(number, side));
                let gap = sub(step.ankle, self.hip(&frame, side));
                let most = 0.998 * self.legs[side].long.iter().sum::<f64>();
                let flat = gap[0].hypot(gap[2]).min(most);
                low = low.max(-gap[1] - (most * most - flat * flat).sqrt());
            }
        }
        let low = low.min(0.035 / self.unit);

        // What they hold, for which both hands are needed.
        let own_hands = || [0, 1].map(|side| Hand::new(&self, &all.stands[2 + one], side));
        let uses = (all.holds.iter().any(|(name, ..)| name == motion.key())).then(|| Uses {
            hands: own_hands(),
            grips: [None, None, None],
        });
        let uses = uses.map(|mut uses| {
            for (name, hand, own) in &all.holds {
                if name == motion.key() {
                    let thing = match (motion, hand) {
                        (Motion::Drink, _) => Prop::Cup,
                        (Motion::Note, 0) => Prop::Pen,
                        (Motion::Note, _) => Prop::Notebook,
                        _ => Prop::Phone,
                    };
                    let touch = match (motion, hand) {
                        (Motion::Note, 0) => [true, true, true, false, false],
                        // Its tip is over the edge until it presses.
                        (Motion::Photo, 2) => [true, false, true, true, false],
                        (Motion::Photo, _) => [true, true, true, true, false],
                        _ => [true; 5],
                    };
                    let around = uses.hands[(*hand).min(1)].around(thing, &own[one], touch);
                    uses.grips[*hand] = Some(around);
                }
            }
            uses
        });
        let mut used = Vec::new();
        let mut firsts = [STILL; 2];
        if pair.acts && !take.things.is_empty() {
            let hands = own_hands();
            firsts = hands.each_ref().map(|hand| hand.first);
            used = self.used(take, stand, leg, &hands);
        }
        let skin = (!take.repeats).then(|| self.body_skin());

        let ups = [0, 1].map(|side| {
            let own = moments.iter();
            let own = own.map(|moment| Self::is_up(moment, stand, side));
            if take.repeats {
                return own.collect::<Vec<_>>();
            }
            let own: Vec<Vec3> = own.map(|up| [up, 0.0, 0.0]).collect();
            widened(&own, false).into_iter().map(|own| own[0]).collect()
        });
        let mut held: Vec<InHands> = Vec::new();
        let mut frames = Vec::with_capacity(count + 1);
        for (number, moment) in moments.iter().enumerate() {
            let at = number as f64 / count as f64;
            let mut frame = self.trunk(moment, stand, leg, low);
            frame.gone = [14, 15].map(|k| moment.numbers[k] * leg);
            let legs = |frame: &mut ClipFrame| {
                for (side, thigh) in LEGS.into_iter().enumerate() {
                    let mut step = self.foot(moment, side, leg, lift(number, side));
                    if !take.repeats {
                        let stands = moment.numbers[9 + side].clamp(0.0, 1.0);
                        self.keep_bent(frame, side, &mut step, 1.0 - stands);
                    }
                    let hinge = turned(moment.turns[thigh], [1.0, 0.0, 0.0]);
                    self.set_leg_around(frame, side, step, hinge);
                }
            };
            legs(&mut frame);
            let carries = self.carries && !pair.acts && uses.is_none();
            for (side, ups) in ups.iter().enumerate() {
                if carries && side == 1 {
                    self.swing_arm(&mut frame, side, [0.0, 1.5, 0.0, 2.0]);
                } else {
                    self.arm(&mut frame, moment, stand, side, ups[number]);
                }
            }
            if let Some(skin) = &skin {
                // Somebody who lies or kneels touches the ground too.
                let high = moment.numbers[16] * leg;
                let touches = 1.0 - smoothstep(0.05, 0.18, high * self.unit);
                let own = self.lowest(&frame, skin);
                let up = (touches * (high + 0.006 / self.unit - own)).max(-own);
                if up.abs() > 1e-9 {
                    frame.hips[1] += up;
                    legs(&mut frame);
                }
                self.lean_hands(&mut frame, moment, stand, leg, &used, at);
            }
            if let Some(uses) = &uses {
                let marks = self.marks.as_ref().expect("points of the head");
                held.push(self.uses(&mut frame, motion, marks, uses, at, seconds));
            }
            let [jaw, left, up] = [11, 12, 13].map(|k| moment.numbers[k]);
            if uses.is_none() {
                self.look(&mut frame, [left, up]);
            }
            let jaw = (jaw / OPEN).clamp(0.0, 1.0);
            let mut mimic = match pair.acts {
                true => take.face(at),
                false => feeling(motion, jaw, at),
            };
            mimic.jaw = mimic.jaw.max(jaw);
            mimic.blink = mimic.blink.max(blinks(at));
            if let Some(mouth) = &mouth {
                [mimic.jaw, mimic.pucker] = mouth(at * seconds);
            }
            frame.mimic = mimic;
            frames.push(frame);
        }
        if uses.is_none() {
            for side in 0..2 {
                if !(self.carries && !pair.acts && side == 1) {
                    self.keep_off_head(&mut frames, side, &skull, take.repeats);
                }
            }
        }
        let mut props = self.held(&frames, &held, seconds);
        props.extend(self.held_things(&frames, &used, firsts, seconds));
        Clip {
            motion,
            seconds,
            speed,
            seat: None,
            props,
            hits: take.hits.iter().map(|hit| hit * seconds).collect(),
            partner: take
                .partner
                .as_ref()
                .map(|(name, [x, z, turn, later])| Partner {
                    motion: *(Motion::ALL.iter())
                        .find(|motion| motion.key() == name)
                        .expect("a move for the partner"),
                    place: [x * leg, z * leg],
                    turn: *turn,
                    later: later * seconds / take.seconds(),
                }),
            obstacle: (take.things.iter())
                .find(|thing| thing.on == On::Ground)
                .map(|thing| Obstacle {
                    kind: match thing.name.as_str() {
                        "fence" => "fence",
                        "wall" => "wall",
                        _ => "platform",
                    },
                    place: scale(thing.poses[0].0, leg),
                    turn: thing.poses[0].1,
                    size: match thing.name.as_str() {
                        "fence" => [2.4, 1.0, 0.1],
                        "wall" => [3.0, 2.0, 0.78],
                        _ => [1.4, 0.89, 1.0],
                    }
                    .map(|own| own / stand.leg * leg),
                }),
            joins: None,
            frames,
        }
    }

    /// Points of the skin that lie on the ground when somebody falls: not those
    /// of the forearms, the hands, the lower half of the shins and the feet.
    fn body_skin(&self) -> Vec<usize> {
        let rig = self.rig;
        let apart = |joint: usize| {
            let arm = joint::ARMS
                .iter()
                .any(|arm| (arm[1]..=arm[2] + 20).contains(&joint));
            let foot = [0, 1].into_iter();
            arm || (foot.zip(joint::TOES))
                .any(|(side, toe)| joint == toe || joint == joint::LEGS[side][2])
        };
        let own = (0..rig.points.len()).step_by(3).filter(|&point| {
            let most = rig.follows[point].iter().max_by(|a, b| a.1.total_cmp(&b.1));
            // From the jaw up there is only the head.
            let Some(&(joint, _)) = most else {
                return true;
            };
            let shin = joint::LEGS.iter().any(|leg| {
                let middle = (rig.joints[leg[1]][1] + rig.joints[leg[2]][1]) / 2.0;
                joint == leg[1] && rig.points[point][1] < middle
            });
            !apart(joint) && !shin
        });
        own.collect()
    }

    /// Height over the ground of the lowest one of some points.
    fn lowest(&self, frame: &ClipFrame, skin: &[usize]) -> f64 {
        let rig = self.rig;
        let places = frame.places(rig);
        // Only the height is needed: the second row of every turn.
        let rows: Vec<Vec3> = (frame.turns.iter())
            .map(|&turn| turned(conjugate(turn), [0.0, 1.0, 0.0]))
            .collect();
        let height = |joint: usize, point: Vec3| {
            places[joint][1] + dot(rows[joint], sub(point, rig.joints[joint]))
        };
        let own = skin.iter().map(|&point| {
            let head = match rig.share.get(point) {
                _ if rig.follows[point].is_empty() => 1.0,
                Some(&share) => f64::from(share),
                None => 0.0,
            };
            let at = rig.points[point];
            let body = rig.follows[point].iter();
            let body: f64 = body
                .map(|&(joint, share)| f64::from(share) * height(joint, at))
                .sum();
            let on_head = if head > 0.0 {
                head * height(joint::HEAD, at)
            } else {
                0.0
            };
            body * (1.0 - head) + on_head
        });
        own.fold(f64::MAX, f64::min) - self.ground
    }

    /// Hands that hold on to something, lean on the ground, take something from
    /// the hips or hold the same thing: where they were recorded, or together.
    fn lean_hands(
        &self,
        frame: &mut ClipFrame,
        moment: &Moment,
        stand: &Stand,
        leg: f64,
        used: &[Used],
        at: f64,
    ) {
        /// Half of a finger (m).
        const FINGER: f64 = 0.008;
        let middle = scale(add(self.legs[0].joints[0], self.legs[1].joints[0]), 0.5);
        let recorded = [17, 20].map(|k| {
            let [aside, up, ahead] = [0, 1, 2].map(|part| moment.numbers[k + part] * leg);
            [middle[0] + aside, self.ground + up, middle[2] + ahead]
        });
        for (side, own) in recorded.into_iter().enumerate() {
            let wrist = frame.places(self.rig)[joint::ARMS[side][2]];
            let high = (own[1] - self.ground) * self.unit;
            let leans = 1.0 - smoothstep(0.10, 0.25, high);
            let mut to = wrist;
            to[1] += leans * (own[1] - wrist[1]);
            to = lerp(to, own, moment.numbers[23 + side].clamp(0.0, 1.0));
            to = add(to, self.to_hand_over(frame, moment, used, side, at));
            if length(sub(to, wrist)) > 1e-9 {
                self.reach(frame, side, to, None);
            }
            // Fingers do not go into the ground.
            for _ in 0..2 {
                let places = frame.places(self.rig);
                let wrist = joint::ARMS[side][2];
                let low = (wrist..=wrist + 20).map(|joint| places[joint][1]);
                let deep = self.ground + FINGER / self.unit - low.fold(f64::MAX, f64::min);
                if deep <= 0.0 {
                    break;
                }
                self.reach(frame, side, add(places[wrist], [0.0, deep, 0.0]), None);
            }
        }
        // Both hands near each other stay as far from each other as they were.
        let apart = sub(recorded[1], recorded[0]);
        let far = length(apart) / leg * stand.leg;
        let together = 1.0 - smoothstep(0.16, 0.34, far);
        if together > 0.0 {
            // What both hold has the same size for everybody.
            let both = used.iter().any(|own| {
                matches!(own.on, On::Hand(_)) && own.prop != Prop::Cuff && own.share(at, 0.05) > 0.0
            });
            let own = match both {
                true => scale(apart, stand.leg / (leg * self.unit)),
                false => apart,
            };
            let places = frame.places(self.rig);
            let [right, left] = joint::ARMS.map(|arm| places[arm[2]]);
            self.reach(frame, 1, lerp(left, add(right, own), together), None);
        }
        // Fingers around what they hold.
        for own in used {
            let On::Hand(side) = own.on else { continue };
            let share = own.share(at, 0.06);
            if share == 0.0 {
                continue;
            }
            let wrist = joint::ARMS[side][2];
            let hand = moment.turns[ARMS[side] + 3];
            for (k, bend) in own.bends.iter().enumerate() {
                let bend = mixed(STILL, *bend, share);
                let bend = times(times(hand, bend), conjugate(hand));
                let joint = wrist + 1 + 4 * (k / 3) + k % 3;
                frame.turns[joint] = times(bend, frame.turns[joint]);
                if k % 3 == 2 {
                    frame.turns[joint + 1] = frame.turns[joint];
                }
            }
        }
    }

    /// Where a hand has to go for a thing to be in the same place on the hips
    /// and in the hand when it takes it or puts it back.
    fn to_hand_over(
        &self,
        frame: &ClipFrame,
        moment: &Moment,
        used: &[Used],
        side: usize,
        at: f64,
    ) -> Vec3 {
        let mut out = [0.0; 3];
        // The second hand on a thing follows the first one.
        let has = |own: &&Used| own.on == On::Hand(side) && !own.poses.is_empty();
        for own in used.iter().filter(has) {
            let hips = |other: &&Used| other.on == On::Hips && other.prop == own.prop;
            let Some(other) = used.iter().find(hips) else {
                continue;
            };
            let change = if other.when[0] < own.when[0] {
                own.when[0]
            } else {
                own.when[1]
            };
            let share = 1.0 - smoothstep(0.0, 0.2, (at - change).abs());
            if share > 0.0 {
                let there = self.on_hips(frame, other.pose(change).0);
                let wrist = frame.places(self.rig)[joint::ARMS[side][2]];
                let hand = moment.turns[ARMS[side] + 3];
                let here = add(wrist, turned(hand, own.pose(change).0));
                out = add(out, scale(sub(there, here), share));
            }
        }
        out
    }

    /// A place on the hips, seen from between both legs.
    fn on_hips(&self, frame: &ClipFrame, place: Vec3) -> Vec3 {
        let middle = scale(add(self.hip(frame, 0), self.hip(frame, 1)), 0.5);
        add(middle, turned(frame.turns[0], place))
    }

    /// The things of a move for this body: in its hands, and out of its hips.
    fn used(&self, take: &Take, stand: &Stand, leg: f64, hands: &[Hand; 2]) -> Vec<Used> {
        let mut out = Vec::new();
        // What a holster holds moves as far as it.
        let mut shift: Option<Vec3> = None;
        for thing in &take.things {
            let Some(prop) = Prop::ALL.into_iter().find(|prop| prop.key() == thing.name) else {
                continue;
            };
            let mut own = Used {
                prop,
                on: thing.on,
                when: thing.when,
                poses: thing.poses.clone(),
                bends: [STILL; 15],
            };
            match thing.on {
                On::Ground => continue,
                On::Hips => {
                    // Heights go with the legs, and what is around the hips
                    // with the hips.
                    let size = leg * self.unit / stand.leg;
                    for (place, _) in &mut own.poses {
                        *place = scale(*place, size);
                    }
                    let shift = *shift.get_or_insert_with(|| self.out_of_hips(prop, own.poses[0]));
                    for (place, _) in &mut own.poses {
                        *place = scale(add(*place, shift), 1.0 / self.unit);
                    }
                }
                On::Hand(side) => {
                    // At the middle of the time that it is held.
                    let middle = (thing.when[0] + thing.when[1]) / 2.0;
                    let moment = take.at(middle);
                    let fingers = std::array::from_fn(|k| moment.turns[FINGERS[side] + k]);
                    if prop == Prop::Cuff {
                        let size = hands[side].size;
                        own.poses[0].0 = scale(own.poses[0].0, size / self.unit);
                        out.push(own);
                        continue;
                    }
                    let hold = Hold {
                        pose: own.poses[0],
                        fingers,
                    };
                    // The forefinger stays at the trigger.
                    let mut touch = [true; 5];
                    touch[1] = prop != Prop::Pistol;
                    let grip = hands[side].around(prop, &hold, touch);
                    own.bends = bends(&grip, &fingers);
                    own.poses = vec![(scale(grip.pose.0, 1.0 / self.unit), grip.pose.1)];
                }
            }
            out.push(own);
        }
        // The other hand on the same thing.
        let two =
            |own: &Used| own.on == On::Hand(0) && matches!(own.prop, Prop::Bat | Prop::Pistol);
        let more: Vec<Used> = (out.iter().filter(|own| two(own)))
            .filter_map(|own| {
                let middle = (own.when[0] + own.when[1]) / 2.0;
                let moment = take.at(middle);
                let [right, left] = [17, 20]
                    .map(|k| scale([0, 1, 2].map(|part| moment.numbers[k + part]), stand.leg));
                if length(sub(left, right)) > 0.2 {
                    return None;
                }
                let [a, b] = [ARMS[0] + 3, ARMS[1] + 3].map(|k| moment.turns[k]);
                // Seen from the right hand, then from the left one.
                let (place, turn) = own.poses[0];
                let place = add(right, turned(a, scale(place, self.unit)));
                let back = conjugate(b);
                let pose = (turned(back, sub(place, left)), times(back, times(a, turn)));
                let fingers = std::array::from_fn(|k| moment.turns[FINGERS[1] + k]);
                let hold = Hold { pose, fingers };
                let grip = hands[1].around(own.prop, &hold, [true; 5]);
                Some(Used {
                    prop: own.prop,
                    on: On::Hand(1),
                    when: own.when,
                    poses: Vec::new(),
                    bends: bends(&grip, &fingers),
                })
            })
            .collect();
        out.extend(more);
        out
    }

    /// How far (m) a thing has to go from the place where it was recorded for it
    /// to be on the clothes of this body.
    fn out_of_hips(&self, prop: Prop, (place, turn): Pose) -> Vec3 {
        let middle = scale(add(self.legs[0].joints[0], self.legs[1].joints[0]), 0.5);
        let way = normalize([place[0], 0.0, place[2]]);
        let back = conjugate(turn);
        let near: Vec<Vec3> = (self.dressed.iter())
            .map(|&point| scale(sub(point, middle), self.unit))
            .filter(|&point| length(sub(point, place)) < 0.9 && dot(point, way) > 0.0)
            .collect();
        let free = |far: f64| {
            let place = add(place, scale(way, far));
            let own = near.iter();
            let own = own.map(|&point| prop.distance(turned(back, sub(point, place))));
            own.fold(f64::MAX, f64::min) - 0.002
        };
        // From outside until it touches.
        let mut far = 0.25;
        while far > -0.12 {
            let gap = free(far);
            if gap < 0.0005 {
                break;
            }
            far -= gap.min(0.02);
        }
        scale(way, far)
    }

    /// Things in the hands of every frame, seen from the wrists.
    fn held(&self, frames: &[ClipFrame], held: &[InHands], seconds: f64) -> Vec<Held> {
        let count = held.first().map_or(0, Vec::len);
        let own = (0..count).map(|k| {
            let (prop, side, _) = held[0][k];
            let joint = joint::ARMS[side][2];
            let poses = frames.iter().zip(held).map(|(frame, held)| {
                let (_, _, (place, turn)) = held[k];
                let back = conjugate(frame.turns[joint]);
                let place = sub(place, frame.places(self.rig)[joint]);
                (turned(back, place), unit(times(back, turn)))
            });
            Held {
                prop,
                joint,
                from: 0.0,
                to: seconds,
                poses: poses.collect(),
            }
        });
        own.collect()
    }

    /// The same for things of the action moves. `firsts` take the own hands to
    /// recorded ones that hang.
    fn held_things(
        &self,
        frames: &[ClipFrame],
        used: &[Used],
        firsts: [Turn; 2],
        seconds: f64,
    ) -> Vec<Held> {
        let last = (frames.len() - 1) as f64;
        let own = used.iter().filter(|own| !own.poses.is_empty());
        let own = own.map(|own| {
            let joint = match own.on {
                On::Hand(side) => joint::ARMS[side][2],
                _ => 0,
            };
            let poses = frames.iter().enumerate().map(|(number, frame)| {
                let (place, turn) = own.pose(number as f64 / last);
                match own.on {
                    On::Hand(side) => {
                        // The own hand hangs otherwise than the recorded one.
                        let first = conjugate(firsts[side]);
                        (turned(first, place), unit(times(first, turn)))
                    }
                    _ => {
                        let place = sub(self.on_hips(frame, place), frame.hips);
                        (turned(conjugate(frame.turns[0]), place), turn)
                    }
                }
            });
            Held {
                prop: own.prop,
                joint,
                from: own.when[0] * seconds,
                to: own.when[1] * seconds,
                poses: poses.collect(),
            }
        });
        own.collect()
    }

    /// Hips, back and head, with the hips lower by some units.
    fn trunk(&self, moment: &Moment, stand: &Stand, leg: f64, low: f64) -> ClipFrame {
        let mut frame = self.still();
        frame.turns[..=joint::HEAD].copy_from_slice(&moment.turns[..=joint::HEAD]);
        // What was recorded is where the middle of both hips is.
        let [right, left] = self.legs.each_ref().map(|leg| leg.joints[0]);
        let middle = scale(add(right, left), 0.5);
        let [aside, up, ahead] = [0, 1, 2].map(|k| moment.numbers[k] * leg);
        let place = add(middle, [aside, up - stand.hips * leg - low, ahead]);
        let bone = turned(frame.turns[0], sub(middle, self.rig.joints[0]));
        frame.hips = sub(place, bone);
        for (side, clavicle) in CLAVICLES.into_iter().enumerate() {
            frame.turns[clavicle] = moment.turns[ARMS[side]];
        }
        frame
    }

    /// How much higher every foot of a move that does not repeat has to be than
    /// it was recorded, for it to be on the ground when it stands and never in
    /// it, and how high it is at least.
    fn lifts(&self, moments: &[Moment], leg: f64) -> Vec<[[f64; 2]; 2]> {
        let sides = [0, 1].map(|side| {
            let place = |moment: &Moment| {
                [0, 1]
                    .map(|k| (moment.numbers[3 + 3 * side + 2 * k] + moment.numbers[14 + k]) * leg)
            };
            // One that goes to another place does not scrape over the ground.
            let rooms: Vec<f64> = (0..moments.len())
                .map(|k| {
                    let far = |a: usize, b: usize| {
                        let [a, b] = [a, b].map(|k| place(&moments[k]));
                        (a[0] - b[0]).hypot(a[1] - b[1])
                    };
                    let before = far(k.saturating_sub(1), k);
                    let after = far(k, (k + 1).min(moments.len() - 1));
                    let most = before.max(after) * self.unit;
                    0.012 * smoothstep(0.005, 0.03, most) / self.unit
                })
                .collect();
            let needs: Vec<Vec3> = (moments.iter().zip(&rooms))
                .map(|(moment, room)| {
                    let step = self.foot(moment, side, leg, Some([0.0, f64::MIN]));
                    let over = self.over_ground(side, &step) - room;
                    let stands = moment.numbers[9 + side].clamp(0.0, 1.0);
                    [0.0, if over > 0.0 { -stands * over } else { -over }, 0.0]
                })
                .collect();
            let lifts = widened(&needs, false).into_iter().zip(&needs).zip(rooms);
            let lifts = lifts.zip(moments).map(|(((lift, need), room), moment)| {
                // Those that stand do it exactly.
                let stands = moment.numbers[9 + side].clamp(0.0, 1.0);
                [lift[1] + stands * (need[1] - lift[1]), room]
            });
            lifts.collect::<Vec<_>>()
        });
        let [right, left] = sides;
        right.into_iter().zip(left).map(|(a, b)| [a, b]).collect()
    }

    fn foot(&self, moment: &Moment, side: usize, leg: f64, lift: Option<[f64; 2]>) -> Step {
        let own = &self.legs[side];
        let ball = sub(own.joints[3], own.joints[2]);
        // The recorded turns begin with a foot that looks straight ahead.
        let ahead = turn_around(1, -ball[0].atan2(ball[2]));
        let [foot, toes] = [1, 2].map(|k| times(moment.turns[LEGS[side] + k], ahead));
        let middle = scale(add(self.legs[0].joints[0], self.legs[1].joints[0]), 0.5);
        let [aside, up, along] = [3, 4, 5].map(|k| moment.numbers[k + 3 * side] * leg);
        let place = [middle[0] + aside, own.joints[3][1] + up, middle[2] + along];
        let mut step = Step {
            ankle: sub(place, turned(foot, ball)),
            foot,
            toes,
        };
        if let Some([lift, room]) = lift {
            step.ankle[1] += lift;
            self.clear(side, &mut step, room);
            return step;
        }
        self.clear(side, &mut step, 0.0);
        // A foot that stands does not hover either.
        let stands = moment.numbers[9 + side].clamp(0.0, 1.0);
        step.ankle[1] -= stands * self.over_ground(side, &step).max(0.0);
        step
    }

    /// A knee that gets straight does it slowly: a foot that is almost out of
    /// reach comes nearer.
    fn keep_bent(&self, frame: &ClipFrame, side: usize, step: &mut Step, share: f64) {
        const SOFT: f64 = 0.04;
        let long: f64 = self.legs[side].long.iter().sum();
        let hip = self.hip(frame, side);
        let way = sub(step.ankle, hip);
        let far = length(way) / long;
        if far > 1.0 - SOFT {
            let near = 1.0 - SOFT * (-(far - 1.0 + SOFT) / SOFT).exp();
            let far = 1.0 + share * (near.min(0.998) / far - 1.0);
            step.ankle = add(hip, scale(way, far));
        }
    }

    /// Take a hand out of the head in all frames, and slowly in those before and
    /// after.
    fn keep_off_head(&self, frames: &mut [ClipFrame], side: usize, skull: &Skull, repeats: bool) {
        // What is left after the first time is little.
        for _ in 0..4 {
            let bends: Vec<[Vec3; 2]> = (frames.iter())
                .map(|frame| self.off_head(frame, side, skull))
                .collect();
            if bends.iter().flatten().all(|&bend| length(bend) == 0.0) {
                return;
            }
            let [upper, lower] = [0, 1].map(|k| {
                let own: Vec<Vec3> = bends.iter().map(|bends| bends[k]).collect();
                widened(&own, repeats)
            });
            for (frame, bends) in frames.iter_mut().zip(upper.into_iter().zip(lower)) {
                self.bend_arm(frame, side, bends.into());
            }
        }
    }

    /// How a shoulder and an elbow have to turn (around an axis, as long as the
    /// radians) for the fingers to be out of the head: as little as possible.
    fn off_head(&self, frame: &ClipFrame, side: usize, skull: &Skull) -> [Vec3; 2] {
        /// Half of a finger (m).
        const FINGER: f64 = 0.007;
        let [shoulder, elbow, wrist] = joint::ARMS[side];
        let mut own = frame.clone();
        let mut bends = [[0.0; 3]; 2];
        // Another finger may be the deepest one afterwards.
        for _ in 0..8 {
            let places = own.places(self.rig);
            let head = own.turns[joint::HEAD];
            let deepest = (wrist + 1..=wrist + 20)
                .map(|joint| {
                    let seen = turned(conjugate(head), sub(places[joint], places[joint::HEAD]));
                    let seen = add(seen, self.rig.joints[joint::HEAD]);
                    (skull.depth(seen) + FINGER / self.unit, seen, joint)
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((deep, seen, joint)) = deepest.filter(|(deep, ..)| *deep > 1e-6) else {
                break;
            };
            let out = turned(head, normalize(sub(seen, skull.middle)));
            let arms = [shoulder, elbow].map(|joint_of| sub(places[joint], places[joint_of]));
            // The least turns that take the finger there: those of the
            // transposed Jacobian matrix.
            let size = dot(arms[0], arms[0]) + dot(arms[1], arms[1]);
            let mut rows = [[0.0; 3]; 3];
            for (k, row) in rows.iter_mut().enumerate() {
                for (l, value) in row.iter_mut().enumerate() {
                    let same = if k == l { 1.03 * size } else { 0.0 };
                    *value = same - arms[0][k] * arms[0][l] - arms[1][k] * arms[1][l];
                }
            }
            let push = solved(rows, scale(out, deep));
            let more = arms.map(|arm| cross(arm, push));
            self.bend_arm(&mut own, side, more);
            for (bend, more) in bends.iter_mut().zip(more) {
                *bend = add(*bend, more);
            }
        }
        bends
    }

    /// Turn an arm around its shoulder, and what follows the elbow around it too.
    fn bend_arm(&self, frame: &mut ClipFrame, side: usize, [upper, lower]: [Vec3; 2]) {
        let [shoulder, elbow, wrist] = joint::ARMS[side];
        let turn = |[x, y, z]: Vec3| {
            let half = length([x, y, z]) / 2.0;
            let size = if half > 1e-9 {
                half.sin() / half / 2.0
            } else {
                0.5
            };
            [x * size, y * size, z * size, half.cos()]
        };
        let (upper, lower) = (turn(upper), turn(lower));
        frame.turns[shoulder] = unit(times(upper, frame.turns[shoulder]));
        let lower = times(lower, upper);
        for joint in elbow..=wrist + 20 {
            frame.turns[joint] = unit(times(lower, frame.turns[joint]));
        }
    }

    /// How much an arm is up, for which it has to go where the recorded one went.
    /// The turns begin with arms that hang, and those of this body hang clear of
    /// its sides.
    fn is_up(moment: &Moment, stand: &Stand, side: usize) -> f64 {
        let mirror = |[x, y, z]: Vec3| normalize([[x, y, z], [-x, y, z]][side]);
        let [upper, lower] = [0, 1].map(|k| {
            let own = moment.turns[ARMS[side] + 1 + k];
            turned(own, mirror(stand.arm[k]))[1]
        });
        smoothstep(-0.95, -0.7, upper).max(smoothstep(-0.8, -0.3, lower))
    }

    fn arm(&self, frame: &mut ClipFrame, moment: &Moment, stand: &Stand, side: usize, up: f64) {
        let mirror = |[x, y, z]: Vec3| [[x, y, z], [-x, y, z]][side];
        let [upper, lower, fingers, palm] = stand.arm.map(mirror);
        let own = &moment.turns[ARMS[side] + 1..ARMS[side] + 4];
        let rig = joint::ARMS[side].map(|joint| self.rig.joints[joint]);
        let hinge = [1.0, 0.0, 0.0];
        let exact = |from: [Vec3; 2], to: [Vec3; 2]| {
            mixed(
                STILL,
                between(axes(from[0], from[1]), axes(to[0], to[1])),
                up,
            )
        };
        let first = [
            exact([sub(rig[1], rig[0]), hinge], [upper, hinge]),
            exact([sub(rig[2], rig[1]), hinge], [lower, hinge]),
            exact(self.hands[side], [fingers, palm]),
        ];
        let [shoulder, elbow, wrist] = joint::ARMS[side];
        for (k, joint) in [shoulder, elbow, wrist].into_iter().enumerate() {
            frame.turns[joint] = times(own[k], first[k]);
        }
        for finger in 0..5 {
            for k in 0..4 {
                let turn = moment.turns[FINGERS[side] + 3 * finger + k.min(2)];
                frame.turns[wrist + 1 + 4 * finger + k] = times(times(own[2], turn), first[2]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_stay_out_of_the_head() {
        use crate::{BodyGenerator, Clothes, Look, Pose};
        use face_core::{Detail, Expression, FaceGenerator, Gaze, Profile};
        let faces = FaceGenerator::new();
        let bodies = BodyGenerator::new(&faces);
        let look = Look {
            expression: Expression::Neutral,
            gaze: Gaze::Ahead,
            clothes: Clothes::Kit,
            pose: Pose::Standing,
            moment: None,
            turn: 0,
            bust: false,
            detail: Detail::Full,
        };
        for (seed, age) in [(3, 7), (8, 30), (12, 45), (30, 70)] {
            let sex = [Presentation::Feminine, Presentation::Masculine][seed as usize % 2];
            let profile = Profile::citizen(seed, age, sex);
            let (figure, rig) = bodies.rigged(&faces, &profile, look);
            for motion in [
                Motion::Yawn,
                Motion::ScratchHead,
                Motion::Think,
                Motion::Cough,
            ] {
                let body = Body::new(&figure, &rig, &profile, motion);
                let skull = Skull::new(&body);
                for frame in &motion.clip(&figure, &rig, &profile).frames {
                    let places = frame.places(&rig);
                    let head = conjugate(frame.turns[joint::HEAD]);
                    for [.., wrist] in joint::ARMS {
                        for place in &places[wrist + 1..=wrist + 20] {
                            let own = turned(head, sub(*place, places[joint::HEAD]));
                            let deep = skull.depth(add(own, rig.joints[joint::HEAD]));
                            let deep = deep * figure.scale;
                            assert!(deep < 0.003, "{motion:?}: {deep} m in {profile}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_captured_motion_has_its_takes() {
        let all = captures();
        for pair in &all.pairs {
            let name = &pair.name;
            let motion = Motion::ALL.into_iter().find(|motion| motion.key() == name);
            let motion = motion.unwrap_or_else(|| panic!("{name} is no motion"));
            assert!(motion.is_captured(), "{name}");
            assert_eq!(motion.is_action(), pair.acts, "{name}");
            assert!(!pair.takes[1].frames.is_empty(), "{name}");
            for take in pair.takes.iter().filter(|take| !take.frames.is_empty()) {
                assert!((0.5..10.0).contains(&take.seconds()), "{name}");
                assert_eq!(take.repeats, motion.repeats(), "{name}");
                assert!(take.hits.iter().all(|hit| (0.0..1.0).contains(hit)));
                let [first, last] = [&take.frames[0], &take.frames[take.frames.len() - 1]];
                for (a, b) in first.turns.iter().zip(&last.turns) {
                    let same: f64 = (0..4).map(|k| a[k] * b[k]).sum();
                    let same = same.abs() > 1.0 - 1e-6;
                    assert!(same || !take.repeats, "{name} ends in another pose");
                }
                for thing in &take.things {
                    let known = Prop::ALL.iter().any(|prop| prop.key() == thing.name);
                    assert!(known != (thing.on == On::Ground), "{name}: {}", thing.name);
                }
            }
        }
        let captured = Motion::ALL.into_iter().filter(|own| own.is_captured());
        assert_eq!(captured.count(), all.pairs.len());
        for stand in &all.stands {
            assert!((1.0..1.2).contains(&stand.hips), "{}", stand.hips);
            assert!((stand.arm.iter()).all(|&way| (length(way) - 1.0).abs() < 1e-3));
            assert!(dot(stand.arm[2], stand.arm[3]).abs() < 1e-3);
            assert!((0.08..0.11).contains(&stand.hand) && (0.7..0.9).contains(&stand.leg));
        }
    }

    #[test]
    fn joints_turn_as_fast_as_recorded() {
        use crate::{BodyGenerator, Clothes, Look, Pose};
        use face_core::{Detail, Expression, FaceGenerator, Gaze, Profile};
        let faces = FaceGenerator::new();
        let bodies = BodyGenerator::new(&faces);
        let look = Look {
            expression: Expression::Neutral,
            gaze: Gaze::Ahead,
            clothes: Clothes::Street,
            pose: Pose::Standing,
            moment: None,
            turn: 0,
            bust: false,
            detail: Detail::Reduced,
        };
        let apart = |a: Turn, b: Turn| {
            let same: f64 = (0..4).map(|k| a[k] * b[k]).sum();
            2.0 * same.abs().min(1.0).acos().to_degrees()
        };
        let one = |man: usize, seed: u32, age: u8| {
            let presentation = [Presentation::Feminine, Presentation::Masculine][man];
            let profile = Profile::citizen(seed, age, presentation);
            let (figure, rig) = bodies.rigged(&faces, &profile, look);
            for pair in &captures().pairs {
                let motion = Motion::ALL.into_iter().find(|own| own.key() == pair.name);
                let motion = motion.expect("a motion for every capture");
                let take = &pair.takes[man];
                let not_yet = motion.for_adults() && age < 18;
                if take.frames.is_empty() || motion.uses_hands() || not_yet {
                    continue;
                }
                let clip = motion.clip(&figure, &rig, &profile);
                let last = clip.frames.len() - 1;
                let moments = (0..=last).map(|k| take.at(k as f64 / last as f64));
                let moments: Vec<_> = moments.collect();
                for side in 0..2 {
                    let arm = [0, 1, 2].map(|k| (joint::ARMS[side][k], ARMS[side] + 1 + k));
                    let [thigh, _, foot] = joint::LEGS[side];
                    let leg = [(thigh, LEGS[side]), (foot, LEGS[side] + 1)];
                    for (joint, recorded) in arm.into_iter().chain(leg) {
                        for (k, (own, pair)) in
                            clip.frames.windows(2).zip(moments.windows(2)).enumerate()
                        {
                            let ours = apart(own[0].turns[joint], own[1].turns[joint]);
                            let theirs = apart(pair[0].turns[recorded], pair[1].turns[recorded]);
                            assert!(
                                ours < theirs + 25.0,
                                "{motion:?} at {age}: joint {joint} turns {ours}, not {theirs}, at {k}"
                            );
                        }
                    }
                }
            }
        };
        std::thread::scope(|scope| {
            let one = &one;
            let people = [(0, 3, 7), (1, 8, 24), (0, 21, 41), (1, 34, 68), (0, 55, 83)];
            for (man, seed, age) in people {
                scope.spawn(move || one(man, seed, age));
            }
        });
    }

    #[test]
    fn hands_fit_what_they_hold() {
        use crate::{BodyGenerator, Clothes, Look, Pose};
        use face_core::{Detail, Expression, FaceGenerator, Gaze, Profile};
        let faces = FaceGenerator::new();
        let bodies = BodyGenerator::new(&faces);
        let look = Look {
            expression: Expression::Neutral,
            gaze: Gaze::Ahead,
            clothes: Clothes::Street,
            pose: Pose::Standing,
            moment: None,
            turn: 0,
            bust: false,
            detail: Detail::Reduced,
        };
        let all = captures();
        for (seed, age) in [(3, 7), (8, 30), (12, 45), (30, 70)] {
            let sex = seed as usize % 2;
            let sex = 1 - sex;
            let presentation = [Presentation::Feminine, Presentation::Masculine][sex];
            let profile = Profile::citizen(seed, age, presentation);
            let (figure, rig) = bodies.rigged(&faces, &profile, look);
            let body = Body::new(&figure, &rig, &profile, Motion::Text);
            let hands = [0, 1].map(|side| Hand::new(&body, &all.stands[2 + sex], side));
            for (name, hand, holds) in &all.holds {
                let thing = match (name.as_str(), hand) {
                    ("drink", _) => Prop::Cup,
                    ("note", 0) => Prop::Pen,
                    ("note", _) => Prop::Notebook,
                    _ => Prop::Phone,
                };
                let own = &hands[(*hand).min(1)];
                let grip = own.around(thing, &holds[sex], [true; 5]);
                let (deep, far) = own.fit(thing, &grip);
                assert!(deep < 0.002, "{name} in hand {hand} at {age}: {deep} m");
                // The thumb and two fingers hold what one hand has.
                let near = far.iter().filter(|far| **far < 0.002).count();
                assert!(near >= 3, "{name} in hand {hand} at {age}: {far:?} m");
            }
        }
    }
}
