//! Hands that hold something.
//!
//! How a hand of one of the people who were recorded goes around a thing is
//! known, and was made for `NPC/Cuerpo` of personas-3d by Cdevida, as the places
//! of the things and the turns of the head. Others have other hands: the thing
//! goes out of their palm, and every finger bends until it touches it.

use std::f64::consts::TAU;

use super::captures::{Hold, Stand};
use super::{Body, ClipFrame, EYES, STILL, Turn, axes, between, leaning, mixed, unit};
use crate::data::joint;
use crate::math::{
    Vec3, add, conjugate, cross, dot, length, lerp, normalize, scale, smoothstep, sub, times,
    turn_about, turn_around, turned, twist_around,
};
use crate::{Motion, Prop};

/// The place of something, and its turn.
pub(super) type Pose = (Vec3, Turn);

/// A pose seen from another one.
fn within(outer: Pose, inner: Pose) -> Pose {
    (
        add(outer.0, turned(outer.1, inner.0)),
        times(outer.1, inner.1),
    )
}

/// The skin of a hand, seen from its wrist (m) as one of a recorded hand that
/// hangs.
pub(super) struct Hand {
    /// Takes the own hand to one of a recorded hand that hangs.
    pub first: Turn,
    /// Joints of the fingers, four for each.
    joints: [[Vec3; 4]; 5],
    /// Points of the palm.
    palm: Vec<Vec3>,
    /// Points of every bone of the fingers, seen from its joint.
    fingers: [[Vec<Vec3>; 3]; 5],
    /// How large it is, compared with the recorded one.
    pub size: f64,
}

/// A thing in a hand: its pose, seen as in [`Hand`], and the turns of the
/// fingers.
#[derive(Clone)]
pub(super) struct Grip {
    pub pose: Pose,
    pub fingers: [Turn; 15],
}

impl Hand {
    pub fn new(body: &Body, stand: &Stand, side: usize) -> Self {
        let rig = body.rig;
        let wrist = joint::ARMS[side][2];
        let mirror = |[x, y, z]: Vec3| [[x, y, z], [-x, y, z]][side];
        let [_, _, ahead, palm] = stand.arm.map(mirror);
        let [along, out] = body.hands[side];
        let first = between(axes(along, out), axes(ahead, palm));
        let seen = |point: Vec3, from: Vec3| scale(turned(first, sub(point, from)), body.unit);
        let at = |k: usize| rig.joints[wrist + k];
        let joints: [[Vec3; 4]; 5] =
            std::array::from_fn(|f| std::array::from_fn(|k| seen(at(1 + 4 * f + k), at(0))));
        let mut own = Self {
            first,
            joints,
            palm: Vec::new(),
            fingers: Default::default(),
            size: body.unit * length(sub(at(9), at(0))) / stand.hand,
        };
        for (point, follows) in rig.points.iter().zip(&rig.follows) {
            let most = follows.iter().max_by(|a, b| a.1.total_cmp(&b.1));
            let Some(&(joint, _)) = most.filter(|(joint, _)| (wrist..=wrist + 20).contains(joint))
            else {
                continue;
            };
            if joint == wrist {
                own.palm.push(seen(*point, at(0)));
            } else {
                let (finger, part) = ((joint - wrist - 1) / 4, (joint - wrist - 1) % 4);
                let part = part.min(2);
                let from = at(1 + 4 * finger + part);
                own.fingers[finger][part].push(seen(*point, from));
            }
        }
        own
    }

    /// Where the joints of a finger are once its bones are turned.
    fn chain(&self, finger: usize, turns: &[Turn; 3]) -> [Vec3; 4] {
        let rest = &self.joints[finger];
        let mut places = [rest[0]; 4];
        for k in 0..3 {
            places[k + 1] = add(places[k], turned(turns[k], sub(rest[k + 1], rest[k])));
        }
        places
    }

    /// Smallest distance of every bone of a finger to a thing.
    fn gaps(&self, finger: usize, turns: &[Turn; 3], thing: Prop, pose: Pose) -> [f64; 3] {
        let places = self.chain(finger, turns);
        let back = conjugate(pose.1);
        std::array::from_fn(|k| {
            let own = self.fingers[finger][k].iter().map(|&point| {
                let point = add(places[k], turned(turns[k], point));
                thing.distance(turned(back, sub(point, pose.0)))
            });
            own.fold(f64::MAX, f64::min)
        })
    }

    /// The way out of a thing at a point.
    fn out(thing: Prop, pose: Pose, point: Vec3) -> Vec3 {
        let point = turned(conjugate(pose.1), sub(point, pose.0));
        let slope = [0, 1, 2].map(|k| {
            let mut aside = [point; 2];
            aside[0][k] -= 1e-4;
            aside[1][k] += 1e-4;
            thing.distance(aside[1]) - thing.distance(aside[0])
        });
        turned(pose.1, normalize(slope))
    }

    /// The way that recorded fingers go around a thing, with these ones. Those
    /// of `touch` should reach it.
    pub fn around(&self, thing: Prop, hold: &Hold, touch: [bool; 5]) -> Grip {
        /// How deep skin may go in, which gives way there (m).
        const SOFT: f64 = 0.0007;
        let mut pose = (scale(hold.pose.0, self.size), hold.pose.1);
        let mut best: Option<(f64, Grip)> = None;
        for _ in 0..5 {
            pose.0 = add(pose.0, self.out_of_palm(thing, pose, SOFT));
            let mut fingers = hold.fingers;
            // Of the palm, if there was no way out of it.
            let back = conjugate(pose.1);
            let palm = self.palm.iter().map(|&point| {
                let gap = thing.distance(turned(back, sub(point, pose.0)));
                (gap.min(0.0), point)
            });
            let palm = palm.min_by(|a, b| a.0.total_cmp(&b.0));
            let mut deepest = palm.unwrap_or((0.0, [0.0; 3]));
            for finger in 0..5 {
                let own: [Turn; 3] = std::array::from_fn(|k| fingers[3 * finger + k]);
                let (own, gap) = self.bend(finger, own, thing, pose, touch[finger], SOFT);
                fingers[3 * finger..3 * finger + 3].copy_from_slice(&own);
                if gap < deepest.0 {
                    let middle = scale(add(self.joints[finger][0], self.joints[finger][2]), 0.5);
                    deepest = (gap, middle);
                }
            }
            let grip = Grip { pose, fingers };
            if best.as_ref().is_none_or(|(gap, _)| deepest.0 > *gap) {
                best = Some((deepest.0, grip));
            }
            if deepest.0 > -2.0 * SOFT {
                break;
            }
            // A finger that finds no way around it pushes it out of the hand.
            let way = Self::out(thing, pose, deepest.1);
            pose.0 = sub(pose.0, scale(way, 0.5 * -deepest.0 + 0.001));
        }
        best.expect("a way to hold it").1
    }

    /// How far a thing has to go for the palm not to be in it: the shortest way,
    /// since the palm can reach through something thin.
    fn out_of_palm(&self, thing: Prop, pose: Pose, soft: f64) -> Vec3 {
        const STEP: f64 = 0.0005;
        let back = conjugate(pose.1);
        let deepest = |shift: Vec3| {
            let own = self.palm.iter().map(|&point| {
                let point = sub(sub(point, pose.0), shift);
                (thing.distance(turned(back, point)), point)
            });
            own.min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let Some((_, point)) = deepest([0.0; 3]).filter(|(gap, _)| *gap < -soft) else {
            return [0.0; 3];
        };
        let count = self.palm.len() as f64;
        let middle = self
            .palm
            .iter()
            .fold([0.0; 3], |sum, &point| add(sum, point));
        let middle = scale(middle, 1.0 / count);
        let axis = |k: usize, side: f64| {
            let mut own = [0.0; 3];
            own[k] = side;
            turned(pose.1, own)
        };
        let ways = [
            Self::out(thing, pose, add(point, pose.0)),
            Self::out(thing, pose, middle),
            axis(0, 1.0),
            axis(0, -1.0),
            axis(1, 1.0),
            axis(1, -1.0),
            axis(2, 1.0),
            axis(2, -1.0),
        ];
        let far = ways.map(|way| {
            let way = scale(way, -STEP);
            let free = |steps: &i32| {
                let own = deepest(scale(way, f64::from(*steps)));
                own.is_none_or(|(gap, _)| gap >= -soft)
            };
            let steps = (1..=60).find(free).unwrap_or(1000);
            (steps, scale(way, f64::from(steps)))
        });
        let near = far.into_iter().min_by_key(|(steps, _)| *steps);
        near.filter(|(steps, _)| *steps < 1000)
            .map_or([0.0; 3], |(_, shift)| shift)
    }

    /// Bend a finger until it touches a thing, if it should, and is not in it.
    /// Tells how far it is from it then.
    fn bend(
        &self,
        finger: usize,
        own: [Turn; 3],
        thing: Prop,
        pose: Pose,
        touch: bool,
        soft: f64,
    ) -> ([Turn; 3], f64) {
        let nearest = |turns: &[Turn; 3]| {
            let gaps = self.gaps(finger, turns, thing, pose);
            gaps.into_iter().fold(f64::MAX, f64::min)
        };
        let places = self.chain(finger, &own);
        let along = normalize(sub(places[3], places[0]));
        let out = Self::out(thing, pose, places[3]);
        let hinge = cross(along, scale(out, -1.0));
        if length(hinge) < 0.05 {
            return (own, nearest(&own));
        }
        let hinge = normalize(hinge);
        let bent = |bends: [f64; 3]| -> [Turn; 3] {
            let mut angle = 0.0;
            std::array::from_fn(|k| {
                angle += bends[k];
                times(turn_about(hinge, angle.to_radians()), own[k])
            })
        };
        let cost = |bends: [f64; 3]| {
            let gaps = self.gaps(finger, &bent(bends), thing, pose);
            let deep = gaps.map(|gap| (-gap - soft).max(0.0) * 1000.0);
            let apart = if touch {
                (gaps.into_iter().fold(f64::MAX, f64::min) * 1000.0 - 0.3).max(0.0)
            } else {
                0.0
            };
            30.0 * deep.map(|deep| deep * deep).iter().sum::<f64>()
                + 3.0 * apart * apart
                + 0.012 * bends.map(|bend| bend * bend).iter().sum::<f64>()
        };
        // From several ways to open the hand: a finger that begins inside of
        // something thin has to find the right side of it.
        let ways = [0.0, -14.0, 14.0, -28.0, 28.0].map(|open| {
            let mut best = [open, open / 2.0, 0.0];
            let mut least = cost(best);
            for step in [12.0, 8.0, 5.0, 3.0, 2.0, 1.0, 0.5, 0.25] {
                for _ in 0..2 {
                    // All of them together, and then each one.
                    for way in [[1.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                        for sign in [-1.0, 1.0] {
                            let next: [f64; 3] =
                                std::array::from_fn(|k| best[k] + sign * step * way[k]);
                            if next.iter().any(|bend| bend.abs() > 45.0) {
                                continue;
                            }
                            let value = cost(next);
                            if value < least {
                                (best, least) = (next, value);
                            }
                        }
                    }
                }
            }
            (least, best)
        });
        let best = ways.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
        let turns = bent(best.expect("one of five").1);
        (turns, nearest(&turns))
    }

    /// How deep (m) a thing is in the skin, and how far the fingers are from it.
    #[cfg(test)]
    pub fn fit(&self, thing: Prop, grip: &Grip) -> (f64, [f64; 5]) {
        let back = conjugate(grip.pose.1);
        let palm = self.palm.iter();
        let palm = palm.map(|&point| thing.distance(turned(back, sub(point, grip.pose.0))));
        let mut deep = -palm.fold(f64::MAX, f64::min);
        let far = std::array::from_fn(|finger| {
            let own = std::array::from_fn(|k| grip.fingers[3 * finger + k]);
            let gaps = self.gaps(finger, &own, thing, grip.pose);
            let gap = gaps.into_iter().fold(f64::MAX, f64::min);
            deep = deep.max(-gap);
            gap
        });
        (deep, far)
    }
}

/// Points of the head in the pose of the rig.
pub(super) struct Marks {
    /// Between the eyes, and on the lower lip.
    pub eyes: Vec3,
    lip: Vec3,
    /// Of the right ear, where it is farthest from the head.
    ear: Vec3,
}

impl Marks {
    /// `landmarks` are those of the face, 68 of them.
    pub fn new(landmarks: &[Vec3], eyes: [Vec3; 2], skin: &[Vec3], unit: f64) -> Self {
        let eyes = scale(add(eyes[0], eyes[1]), 0.5);
        // Beside the jaw, a little behind it.
        let beside = add(landmarks[0], [-0.006 / unit, 0.0, -0.012 / unit]);
        let near = skin.iter().filter(|point| {
            let [_, up, ahead] = sub(**point, beside);
            up.abs() < 0.04 / unit && ahead.abs() < 0.045 / unit && point[0] < eyes[0]
        });
        let ear = near.copied().reduce(|a, b| if b[0] < a[0] { b } else { a });
        Self {
            eyes: [eyes[0], eyes[1], eyes[2]],
            lip: scale(add(landmarks[57], landmarks[66]), 0.5),
            ear: ear.unwrap_or(beside),
        }
    }
}

/// What hands do in a move, with grips that fit them.
pub(super) struct Uses {
    pub hands: [Hand; 2],
    /// For the right hand, the left one, and the left one before it taps.
    pub grips: [Option<Grip>; 3],
}

/// Things that are held in a frame: which one, by which hand, and where.
pub(super) type InHands = Vec<(Prop, usize, Pose)>;

impl Body<'_> {
    /// Both bones of an arm so that the wrist gets to a place, with the elbow
    /// on a side of the line to it, or where it is.
    pub(super) fn reach(
        &self,
        frame: &mut ClipFrame,
        side: usize,
        wrist: Vec3,
        elbow_to: Option<Vec3>,
    ) {
        let [shoulder, elbow, hand] = joint::ARMS[side];
        let places = frame.places(self.rig);
        let [from, bend, end] = [shoulder, elbow, hand].map(|joint| places[joint]);
        let (upper, lower) = (sub(bend, from), sub(end, bend));
        let long = [length(upper), length(lower)];
        let way = sub(wrist, from);
        let least = (long[0] - long[1]).abs() + 0.12 * (long[0] + long[1]);
        let far = length(way).clamp(least, 0.998 * (long[0] + long[1]));
        let way = normalize(way);
        let along = (long[0].powi(2) - long[1].powi(2) + far * far) / (2.0 * far);
        let aside = (long[0].powi(2) - along * along).max(0.0).sqrt();
        let to = elbow_to.unwrap_or(upper);
        let mut to = sub(to, scale(way, dot(to, way)));
        if length(to) < 1e-6 {
            to = cross(way, [1.0, 0.0, 0.0]);
        }
        let new_upper = add(scale(way, along), scale(normalize(to), aside));
        let new_lower = sub(scale(way, far), new_upper);
        if elbow_to.is_some() {
            let [upper, lower] = [new_upper, new_lower].map(normalize);
            let turns = self.aim_arm(side, [upper, lower, lower, [0.0, 0.0, 1.0]]);
            frame.turns[shoulder] = turns[0];
            frame.turns[elbow] = turns[1];
            return;
        }
        for (joint, from, to) in [(shoulder, upper, new_upper), (elbow, lower, new_lower)] {
            let (from, to) = (normalize(from), normalize(to));
            let [x, y, z] = cross(from, to);
            let turn = unit([x, y, z, 1.0 + dot(from, to)]);
            frame.turns[joint] = times(turn, frame.turns[joint]);
        }
    }

    /// The forearm takes a part of the turn of its hand.
    fn share_turn(&self, frame: &mut ClipFrame, side: usize) {
        let [_, elbow, wrist] = joint::ARMS[side];
        let bone = normalize(sub(self.rig.joints[wrist], self.rig.joints[elbow]));
        let own = times(conjugate(frame.turns[elbow]), frame.turns[wrist]);
        let own = mixed(STILL, twist_around(own, bone), 0.4);
        frame.turns[elbow] = times(frame.turns[elbow], own);
    }

    /// Put a hand around a thing that is somewhere. Tells where it really is, if
    /// the arm is too short.
    fn hold(
        &self,
        frame: &mut ClipFrame,
        side: usize,
        hand: &Hand,
        grip: &Grip,
        thing: Pose,
        elbow: Vec3,
    ) -> Pose {
        let turn = times(thing.1, conjugate(grip.pose.1));
        let off = turned(turn, scale(grip.pose.0, 1.0 / self.unit));
        self.reach(frame, side, sub(thing.0, off), Some(elbow));
        self.set_hand(frame, side, hand, turn, &grip.fingers);
        self.share_turn(frame, side);
        let wrist = frame.places(self.rig)[joint::ARMS[side][2]];
        (add(wrist, off), thing.1)
    }

    /// A hand with a turn since a recorded one that hangs, and its fingers.
    pub(super) fn set_hand(
        &self,
        frame: &mut ClipFrame,
        side: usize,
        hand: &Hand,
        turn: Turn,
        fingers: &[Turn; 15],
    ) {
        let wrist = joint::ARMS[side][2];
        frame.turns[wrist] = times(turn, hand.first);
        for finger in 0..5 {
            for k in 0..4 {
                let own = times(fingers[3 * finger + k.min(2)], hand.first);
                frame.turns[wrist + 1 + 4 * finger + k] = times(turn, own);
            }
        }
    }

    /// Head and arms of somebody who uses a phone, a cup or a notebook, at a
    /// moment from 0 to 1 of a move that repeats.
    pub(super) fn uses(
        &self,
        frame: &mut ClipFrame,
        motion: Motion,
        marks: &Marks,
        uses: &Uses,
        at: f64,
        seconds: f64,
    ) -> InHands {
        let time = at * seconds;
        // Waves with a whole number of turns in the move.
        let wave = |speed: f64| ((speed * seconds / TAU).round() * TAU * at).sin();
        let mm = |[x, y, z]: Vec3| [x, y, z].map(|value| value * 0.001 / self.unit);
        let places = frame.places(self.rig);
        let [right, left] = joint::ARMS.map(|arm| places[arm[0]]);
        let across = sub(left, right);
        let facing = (-across[2]).atan2(across[0]);
        let trunk = turn_around(1, facing);

        // Of a picture: when it is taken, and looked at afterwards.
        let shot = time - (0.4 * seconds - 2.5);
        let review = smoothstep(3.0, 3.57, shot) * (1.0 - smoothstep(4.23, 4.88, shot));
        // Of a sip: how far the cup is up.
        let sip = 1.0 - smoothstep(0.4, 1.3, (time - 0.42 * seconds).abs());
        let glance = smoothstep(0.0, 0.5, time - 0.42 * seconds + 2.4)
            * (1.0 - smoothstep(-1.4, -0.65, time - 0.42 * seconds));
        let looks = match motion {
            Motion::Text => Some([-6.0, 33.0, 0.0]),
            Motion::Note => Some([6.0, 33.0, 0.0]),
            Motion::Drink => Some([16.0 * glance, 4.0 - 13.0 * sip, 0.0]),
            Motion::Photo => Some([0.0, 8.0 + 4.0 * review, 0.0]),
            _ => None,
        };
        if let Some(looks) = looks {
            let to = times(trunk, leaning(looks));
            // Some of what was recorded stays, for it to be alive.
            let own = mixed(frame.turns[joint::HEAD], to, 0.85);
            frame.turns[joint::HEAD] = own;
            frame.turns[joint::NECK] = mixed(frame.turns[3], own, 0.45);
            for eye in EYES {
                frame.turns[eye] = own;
            }
        }
        let head = frame.places(self.rig)[joint::HEAD];
        let head = (head, frame.turns[joint::HEAD]);
        let on_head = |point: Vec3| -> Vec3 {
            let own = sub(point, self.rig.joints[joint::HEAD]);
            add(head.0, turned(head.1, own))
        };
        let eyes = on_head(marks.eyes);
        // Short arms hold things nearer.
        let arm: f64 = joint::ARMS[0]
            .windows(2)
            .map(|pair| length(sub(self.rig.joints[pair[1]], self.rig.joints[pair[0]])))
            .sum();
        let near = (arm * self.unit / 0.54).clamp(0.4, 1.12);
        // With -z to the eyes.
        let facing_eyes = |place: Vec3| {
            let ahead = normalize(sub(place, eyes));
            let across = normalize(cross([0.0, 1.0, 0.0], ahead));
            let up = cross(ahead, across);
            let still = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
            (place, between(still, [ahead, up, across]))
        };
        let shake = mm([6.0 * wave(2.0), 4.0 * wave(3.0), 0.0]);
        let [right_hand, left_hand] = &uses.hands;
        let grip = |k: usize| uses.grips[k].as_ref().expect("a grip for every hand");
        let mut held = Vec::new();
        let mut look_at = None;
        let elbow = |side: usize| [[-0.52, -1.0, -0.16], [0.52, -1.0, -0.16]][side];
        match motion {
            Motion::Text => {
                let off = add(scale(mm([-36.0, -334.0, 202.0]), near), shake);
                let phone = facing_eyes(add(eyes, turned(trunk, off)));
                let mut own = grip(0).clone();
                // The thumb goes up and down over the screen.
                let tap = 0.5 + 0.5 * (13.0 * time + 1.6 * wave(3.1)).sin();
                let ends =
                    smoothstep(0.0, 0.3, time) * (1.0 - smoothstep(-0.3, 0.0, time - seconds));
                let thumb = right_hand.chain(0, &std::array::from_fn(|k| own.fingers[k]));
                let up = Hand::out(Prop::Phone, own.pose, thumb[3]);
                let hinge = cross(normalize(sub(thumb[3], thumb[1])), up);
                if length(hinge) > 0.05 {
                    let turn = turn_about(normalize(hinge), (5.0 * tap * ends).to_radians());
                    for k in 1..3 {
                        own.fingers[k] = times(turn, own.fingers[k]);
                    }
                }
                let phone = self.hold(frame, 0, right_hand, &own, phone, turned(trunk, elbow(0)));
                held.push((Prop::Phone, 0, phone));
                look_at = Some(phone.0);
            }
            Motion::Call => {
                let turn = times(
                    turn_around(1, -90f64.to_radians()),
                    turn_around(2, 45f64.to_radians()),
                );
                let turn = times(head.1, turn);
                // The upper end is at the ear.
                let ear = add(on_head(marks.ear), turned(head.1, mm([-4.0, 0.0, 0.0])));
                let phone = (sub(ear, turned(turn, mm([0.0, 59.0, -6.0]))), turn);
                let elbow = turned(trunk, [-0.38, -1.0, -0.12]);
                let phone = self.hold(frame, 0, right_hand, grip(0), phone, elbow);
                held.push((Prop::Phone, 0, phone));
            }
            Motion::Drink => {
                let lip = on_head(marks.lip);
                let turn = times(head.1, turn_around(0, (-30.0 * sip).to_radians()));
                let rim = add(lip, turned(head.1, mm([0.0, 1.0, 2.5])));
                let up = (sub(rim, turned(turn, mm([0.0, 56.0, -36.0]))), turn);
                let low = mm([-100.0, -290.0 + 8.0 * wave(3.0), 300.0]);
                let low = (add(head.0, turned(trunk, scale(low, near))), trunk);
                let cup = (lerp(low.0, up.0, sip), mixed(low.1, up.1, sip));
                let cup = self.hold(frame, 0, right_hand, grip(0), cup, turned(trunk, elbow(0)));
                held.push((Prop::Cup, 0, cup));
                self.look(frame, [6.0 * glance, -8.0 * sip]);
            }
            Motion::Photo => {
                let settle = smoothstep(0.9, 1.42, shot) - smoothstep(1.66, 2.12, shot);
                let off = [
                    9.0 * settle - 4.0 * wave(1.3),
                    -94.0 + 5.0 * settle - 5.0 * review,
                    359.0 * near - 14.0 * review,
                ];
                let phone = facing_eyes(add(eyes, turned(trunk, mm(off))));
                let elbows = [[-1.08, -1.0, 0.03], [0.4, -1.0, 0.03]].map(|way| turned(trunk, way));
                let phone = self.hold(frame, 0, right_hand, grip(0), phone, elbows[0]);
                // The left forefinger comes down to press.
                let press = 1.0 - smoothstep(0.05, 0.2, (shot - 2.5).abs());
                let mut own = grip(1).clone();
                if let Some(before) = &uses.grips[2] {
                    for k in 3..6 {
                        own.fingers[k] = mixed(before.fingers[k], own.fingers[k], press);
                    }
                }
                self.hold(frame, 1, left_hand, &own, phone, elbows[1]);
                held.push((Prop::Phone, 0, phone));
                look_at = Some(phone.0);
            }
            _ => {
                let off = add(scale(mm([22.0, -353.0, 160.0]), near), shake);
                let book = facing_eyes(add(eyes, turned(trunk, off)));
                let book = self.hold(frame, 1, left_hand, grip(1), book, turned(trunk, elbow(1)));
                held.push((Prop::Notebook, 1, book));
                // Three lines, over and over.
                let lines = 3.0 * (seconds / 4.8).round().max(1.0);
                let line = at * lines;
                let (row, part) = (line.floor().rem_euclid(3.0), line.fract());
                let back = smoothstep(0.8, 1.0, part);
                let row = row + ((row + 1.0).rem_euclid(3.0) - row) * back;
                let lift = smoothstep(0.8, 0.875, part) * (1.0 - smoothstep(0.925, 1.0, part));
                let tip = [
                    33.0 - 64.0 * smoothstep(0.0, 0.8, part) + 64.0 * back,
                    21.0 - 16.0 * row + 2.0 * wave(27.0),
                    -9.2 - 8.0 * lift,
                ];
                let lean = (-111.0 + 3.0 * wave(7.0)).to_radians();
                let turn = times(turn_around(1, 6f64.to_radians()), turn_around(0, lean));
                let middle = add(mm(tip), turned(turn, mm([0.0, 77.0, 0.0])));
                let pen = within(book, (middle, turn));
                let pen = self.hold(frame, 0, right_hand, grip(0), pen, turned(trunk, elbow(0)));
                held.push((Prop::Pen, 0, pen));
                look_at = Some(within(pen, (mm([0.0, -77.0, 0.0]), STILL)).0);
            }
        }
        if let Some(point) = look_at {
            let [x, y, z] = turned(conjugate(head.1), sub(point, eyes));
            let way = [x.atan2(z), y.atan2(x.hypot(z))];
            self.look(
                frame,
                way.map(|angle| angle.to_degrees().clamp(-23.0, 23.0)),
            );
        }
        held
    }
}
