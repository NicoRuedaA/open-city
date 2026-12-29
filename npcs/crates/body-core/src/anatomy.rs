//! The naked shape of one player, standing and in a pose.

use face_core::{Measure, Presentation, Profile, Randomizer, hash_seed};

use crate::Pose;
use crate::data::{Data, GROUND, STATURE, Shape, joint};
use crate::math::{
    Transform, Vec3, add, conjugate, dot, length, lerp, normalize, part_of_turn, scale, smoothstep,
    sub, times, turn_about, turn_around, turned,
};
use crate::stance::Stance;
use crate::twist;

/// How much of a longer body is longer bones; the rest is a larger body.
/// Must match `BONES` of `tools/build_body.py`.
const BONES: f64 = 0.5;

/// Angle between a hanging arm and this one.
fn raised(joints: &[Vec3], turns: &[[f32; 4]], shoulder: usize, elbow: usize) -> f64 {
    let turn = Transform::around(turns[shoulder], [0.0; 3], [0.0; 3]);
    let way = turn.direction(sub(joints[elbow], joints[shoulder]));
    (-way[1] / dot(way, way).sqrt()).clamp(-1.0, 1.0).acos()
}

/// Collarbones follow an arm over 70 degrees by about a third (the rhythm of
/// Inman et al. 1944), so that the shoulder does not fold in.
fn raise_shoulders(data: &Data, joints: &[Vec3], mut turns: Vec<[f32; 4]>) -> Vec<[f32; 4]> {
    for ([shoulder, elbow, _], side) in joint::ARMS.into_iter().zip([-1.0, 1.0]) {
        let beyond = raised(joints, &turns, shoulder, elbow) - 70f64.to_radians();
        let turn = turn_around(2, side * (0.3 * beyond).clamp(0.0, 0.35));
        for (own, &joint) in turns.iter_mut().zip(&data.parts) {
            if joint == shoulder - 1 {
                *own = times(turn, own.map(f64::from)).map(|value| value as f32);
            }
        }
    }
    turns
}

/// How the steps of one person differ from those of others.
pub struct Stride {
    /// Longer steps, and wider swings of the arms: 0.1 is a tenth more.
    longer: f64,
    wider: f64,
    /// How far (radians) the trunk leans ahead or back.
    lean: f64,
}

impl Stride {
    /// How much longer the steps of a pose can be, and how far (degrees)
    /// somebody leans.
    fn range(pose: Pose) -> Option<[f64; 2]> {
        match pose {
            Pose::Walking => Some([0.16, 2.0]),
            Pose::Running => Some([0.12, 4.0]),
            Pose::Sprinting => Some([0.10, 4.0]),
            Pose::Jumping => Some([0.12, 5.0]),
            _ => None,
        }
    }

    fn next(random: &mut Randomizer, longest: f64, lean: f64) -> Self {
        let mut around = |range: f64| (random.next_f64() + random.next_f64() - 1.0) * range;
        Self {
            longer: around(longest),
            wider: around(longest * 1.6),
            lean: around(lean).to_radians(),
        }
    }

    /// The moment (s) at which somebody who moves is seen: when their legs are
    /// apart, or in the air. `None` for whoever stands, and for classic faces.
    pub fn moment(data: &Data, pose: Pose, profile: &Profile) -> Option<f64> {
        // Shares of the movement, from the right heel on.
        let middle = match pose {
            Pose::Walking => [0.03, 0.53, 0.94, 0.44],
            Pose::Running => [0.37, 0.87, 0.31, 0.81],
            Pose::Sprinting => [0.36, 0.86, 0.29, 0.79],
            _ => return None,
        };
        profile.variation()?;
        let text = format!("{}:body:{}", profile.seed(), pose.key());
        let mut random = Randomizer::new(hash_seed(&text));
        let middle = middle[random.below(4) as usize];
        let around = (random.next_f64() - 0.5) * 0.07;
        Some((middle + around).rem_euclid(1.0) * data.motions[pose as usize].seconds)
    }

    /// The same steps as in the still pose.
    fn of(pose: Pose, profile: &Profile) -> Self {
        let Some([longest, lean]) = Self::range(pose).filter(|_| profile.has_extras()) else {
            return Self {
                longer: 0.0,
                wider: 0.0,
                lean: 0.0,
            };
        };
        let text = format!("{}:body:step", profile.seed());
        let mut random = Randomizer::new(hash_seed(&text));
        // Which moment it is.
        random.below(3);
        Self::next(&mut random, longest, lean)
    }
}

/// A body of its own size, before it takes a pose.
pub struct Anatomy {
    pub points: Vec<Vec3>,
    pub joints: Vec<Vec3>,
    /// Size compared with the average body.
    pub size: f64,
    /// Meters for each unit of the points: the head of the model stays as it
    /// is, so the unit is larger for those who have a larger head.
    pub unit: f64,
    /// Half the thickness (m) of what the left hand carries, if it does.
    pub load: Option<f64>,
    /// How steep (radians) the feet stand on their heels.
    pub heel: f64,
}

/// Size of a head compared with that of the model. Heads grow less than the
/// rest of the body: the length of the face grows by 0.42 % (men, n = 4,082)
/// and 0.41 % (women, n = 1,986) for each 1 % of stature, and at the average
/// stature it is 122.6 mm and 113.1 mm (ANSUR II). In the model it is 116.1 mm
/// and 112.9 mm. Heads that are small (m) in the model already make up for
/// half of it, or some players would look like fashion drawings.
fn head_size(profile: &Profile, own: f64) -> f64 {
    if profile.variation().is_none() {
        return 1.0;
    }
    let (size, stature, usual) = match profile.presentation() {
        Presentation::Masculine => (1.05, 175.6, 0.2215),
        Presentation::Feminine => (1.0, 162.9, 0.2165),
        Presentation::Neutral => (1.025, 169.2, 0.219),
    };
    let height = f64::from(profile.physique().get(Measure::Height));
    let childhood = profile.childhood();
    if childhood > 0.0 {
        // Children have a smaller and lower head, and boys and girls the same.
        let size = 1.025 + (size - 1.025) * profile.maturity();
        let usual = usual * (1.0 - 0.038 * childhood);
        return size
            * profile.head_growth()
            * (height / profile.usual_height()).powf(0.4)
            * (usual / own).clamp(0.8, 1.25).sqrt();
    }
    size * (height / stature).powf(0.4) * (usual / own).clamp(0.8, 1.25).sqrt()
}

impl Anatomy {
    /// The chin and the top of the head have a height (m) of their own in the
    /// model.
    pub fn of(data: &Data, profile: &Profile, [chin, crown]: [f64; 2]) -> Self {
        let physique = profile.physique();
        let woman = match profile.presentation() {
            Presentation::Masculine => 0.0,
            Presentation::Feminine => 1.0,
            Presentation::Neutral => 0.5,
        };
        let weight = physique.offset(Measure::Weight);
        let muscle = physique.offset(Measure::Muscle);
        // The reference is a player of about seventy.
        let old = ((f64::from(profile.age()) - 35.0) / 35.0).max(0.0);
        // Children have a body of their own instead of that of an adult.
        let young = profile.young_body();
        let grown = (1.0 - young).max(0.0);
        let mut amounts = vec![0.0; data.shapes.len()];
        for (share, [base, heavy, lean, muscular, aged]) in [
            (
                1.0 - woman,
                [
                    Shape::Man,
                    Shape::ManHeavy,
                    Shape::ManLean,
                    Shape::ManMuscular,
                    Shape::ManOld,
                ],
            ),
            (
                woman,
                [
                    Shape::Woman,
                    Shape::WomanHeavy,
                    Shape::WomanLean,
                    Shape::WomanMuscular,
                    Shape::WomanOld,
                ],
            ),
        ] {
            amounts[base as usize] = share * (1.0 - young);
            let share = share * grown;
            amounts[heavy as usize] = share * weight.max(0.0);
            amounts[lean as usize] = share * (-weight).max(0.0);
            // Fewer muscles than the average take less away than many add.
            amounts[muscular as usize] = share * if muscle < 0.0 { 0.5 } else { 1.0 } * muscle;
            amounts[aged as usize] = share * old;
        }
        amounts[Shape::Legs as usize] = physique.offset(Measure::Legs);
        amounts[Shape::Shoulders as usize] = physique.offset(Measure::Shoulders);
        amounts[Shape::Waist as usize] = 1.5 * physique.offset(Measure::Waist);
        for shape in [Shape::Legs, Shape::Shoulders, Shape::Waist] {
            amounts[shape as usize] *= 0.6 + 0.4 * grown;
        }
        // Teenagers are taller before they are broader: at 12 their shoulders
        // are 84 % as broad as at 18 (Snyder et al. 1977).
        amounts[Shape::Shoulders as usize] -= 2.2 * young * grown;
        for (k, amount) in amounts[Shape::Own as usize..].iter_mut().enumerate() {
            let text = format!("{}:body:own:{k}", profile.seed());
            let mut random = Randomizer::new(hash_seed(&text));
            let sum: f64 = (0..3).map(|_| random.next_f64()).sum();
            *amount = (sum / 3.0 - 0.5) * 3.0 * (0.6 + 0.4 * grown);
        }

        let wide = |point: &[f32; 3]| point.map(f64::from);
        let mut points: Vec<Vec3> = data.points.iter().map(wide).collect();
        let mut joints: Vec<Vec3> = data.joints.iter().map(wide).collect();
        for (shape, &amount) in amounts.iter().enumerate() {
            if amount != 0.0 {
                data.shapes[shape].apply(&mut points, &mut joints, amount);
            }
        }
        if young > 0.0 {
            let [boy, girl, boy_heavy, girl_heavy] = &data.children;
            // Thin children differ less from the usual ones than heavy ones.
            let weight = weight * if weight < 0.0 { 0.45 } else { 1.0 };
            for (share, usual, heavy) in [(1.0 - woman, boy, boy_heavy), (woman, girl, girl_heavy)]
            {
                if share > 0.0 {
                    usual.apply(&mut points, &mut joints, share * young);
                    heavy.apply(&mut points, &mut joints, share * young * weight);
                }
            }
        }
        // The head keeps its size, so the body makes up for the whole height.
        let top = if profile.is_citizen() {
            // The neck of a child meets its body higher up.
            crown - 0.0075 * profile.childhood()
        } else {
            STATURE + GROUND
        };
        let unit = head_size(profile, crown - chin);
        let height = f64::from(physique.get(Measure::Height)) / 100.0 / unit;
        let neck = f64::from(data.joints[joint::NECK][1]);
        // From the neck to the ground, and what it takes to be that tall.
        let (long, more) = if young > 0.0 {
            let sole = points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
            let long = joints[joint::NECK][1] - sole;
            (long, height - (top - neck) - long)
        } else {
            (neck - GROUND, height - (top - GROUND))
        };
        data.shapes[Shape::Taller as usize].apply(&mut points, &mut joints, more / long * BONES);
        // Every shape grows from its middle; the neck stays below the head.
        let base = data.joints[joint::NECK].map(f64::from);
        let back = sub(base, joints[joint::NECK]);
        for point in points.iter_mut().chain(&mut joints) {
            *point = add(*point, back);
        }
        let sole = points.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
        let size = (base[1] - (top - height)) / (base[1] - sole);
        for point in points.iter_mut().chain(&mut joints) {
            *point = add(base, scale(sub(*point, base), size));
        }
        Self {
            points,
            joints,
            size,
            unit,
            load: None,
            heel: 0.0,
        }
    }

    /// Transform of every point into a pose. The head stays where it is.
    pub fn pose(&self, data: &Data, pose: Pose, profile: &Profile) -> (Vec<Transform>, Vec<Vec3>) {
        let turns = self.still(data, pose, profile);
        let turns = pitched(data, &self.joints, self.carrying(data, turns), self.heel);
        self.posed(data, &turns)
    }

    /// How this person takes a pose.
    fn still(&self, data: &Data, pose: Pose, profile: &Profile) -> Vec<[f32; 4]> {
        let turns = self.at_ease(data, pose, profile);
        let mut turns = raise_shoulders(data, &self.joints, self.with_room(data, &turns));
        if pose == Pose::Standing {
            self.rest_arms(data, profile, &mut turns, Stance::of(profile));
        }
        turns
    }

    /// The same at some moments (s) of the movement that the pose is from.
    pub fn moving(
        &self,
        data: &Data,
        pose: Pose,
        profile: &Profile,
        moments: &[f64],
    ) -> Vec<Vec<[f32; 4]>> {
        let motion = &data.motions[pose as usize];
        let frame = |seconds: f64| -> Vec<[f32; 4]> {
            let mut turns = motion.turns(seconds);
            // The head stays, and the neck makes up for the body.
            turns[joint::HEAD..joint::HEAD + 3].fill([0.0, 0.0, 0.0, 1.0]);
            turns[joint::NECK] = part_of_turn(turns[joint::SPINE[3]], 0.5);
            let parts = twist::spread(&data.twists, &data.parents, &self.joints, &turns);
            let own = parts.iter().map(|turn| turn.map(|value| value as f32));
            own.collect()
        };
        let steps = matches!(
            pose,
            Pose::Walking | Pose::Running | Pose::Sprinting | Pose::Jumping
        );
        if !steps {
            // Whoever stands in their own way keeps it: what differs from the
            // pose of everybody differs all the time.
            let still = self.still(data, pose, profile);
            let own: Vec<[f64; 4]> = (still.iter().zip(&data.poses[pose as usize]))
                .map(|(own, all)| times(own.map(f64::from), conjugate(all.map(f64::from))))
                .collect();
            let kept = |frame: Vec<[f32; 4]>| -> Vec<[f32; 4]> {
                (own.iter().zip(frame))
                    .map(|(&own, turn)| times(own, turn.map(f64::from)).map(|value| value as f32))
                    .collect()
            };
            return moments.iter().map(|&at| kept(frame(at))).collect();
        }
        let stride = Stride::of(pose, profile);
        const LOOKS: usize = 12;
        // Thick thighs pass each other with the feet further apart.
        let all = 0..LOOKS * 2;
        let aside = all
            .map(|look| {
                let seconds = motion.seconds * look as f64 / (LOOKS * 2) as f64;
                self.thighs_aside(data, &self.stretched(data, frame(seconds), &stride))
            })
            .fold(0.0, f64::max);
        let step = |seconds: f64| {
            let mut turns = self.stretched(data, frame(seconds), &stride);
            for (own, &joint) in turns.iter_mut().zip(&data.parts) {
                for (chain, sign) in joint::LEGS.into_iter().zip([-1.0, 1.0]) {
                    if chain[..2].contains(&joint) {
                        let turn = times(turn_around(2, sign * aside), own.map(f64::from));
                        *own = turn.map(|value| value as f32);
                    }
                }
            }
            turns
        };
        // The arms are as far from the trunk all the time as it takes at most.
        let [mut above, mut below] = [[0.0f64; 2]; 2];
        for look in 0..LOOKS {
            let before = step(motion.seconds * look as f64 / LOOKS as f64);
            let after = self.with_room(data, &before);
            for (side, [shoulder, elbow, _]) in joint::ARMS.into_iter().enumerate() {
                let swung = |joint: usize| {
                    let [own, all] = [&after, &before].map(|turns| turns[joint].map(f64::from));
                    let [_, _, z, w] = times(own, conjugate(all));
                    2.0 * (z * w.signum()).atan2(w.abs())
                };
                let (upper, whole) = (swung(shoulder), swung(elbow));
                if upper.abs() > above[side].abs() {
                    above[side] = upper;
                }
                below[side] += whole / LOOKS as f64;
            }
        }
        let own = |seconds: f64| {
            let mut turns = step(seconds);
            for (side, [shoulder, elbow, wrist]) in joint::ARMS.into_iter().enumerate() {
                for (own, &joint) in turns.iter_mut().zip(&data.parts) {
                    let angle = match joint {
                        _ if joint == shoulder => above[side],
                        _ if (elbow..=wrist + 20).contains(&joint) => below[side],
                        _ => continue,
                    };
                    let turn = times(turn_around(2, angle), own.map(f64::from));
                    *own = turn.map(|value| value as f32);
                }
            }
            raise_shoulders(data, &self.joints, turns)
        };
        moments.iter().map(|&at| own(at)).collect()
    }

    /// Transform of every point at a moment (s) of a movement.
    pub fn at(
        &self,
        data: &Data,
        pose: Pose,
        profile: &Profile,
        seconds: f64,
    ) -> (Vec<Transform>, Vec<Vec3>) {
        let turns = self.moving(data, pose, profile, &[seconds]).remove(0);
        let turns = pitched(data, &self.joints, self.carrying(data, turns), self.heel);
        self.posed(data, &turns)
    }

    /// Straight and with hanging arms, the same for everybody: what a skeleton
    /// is tied to. Also the turn of every joint, and where the joints are.
    pub fn neutral(&self, data: &Data) -> (Vec<Transform>, Vec<[f32; 4]>, Vec<Vec3>) {
        let turns = &data.poses[Pose::Standing as usize];
        let turns = raise_shoulders(data, &self.joints, self.with_room(data, turns));
        // Without heels in the turns: moves are made for flat feet.
        let turns = self.carrying(data, turns);
        let on_heels = pitched(data, &self.joints, turns.clone(), self.heel);
        let (points, places) = self.posed(data, &on_heels);
        (points, turns, places)
    }

    /// The left arm away from the leg, and its fingers around a handle.
    fn carrying(&self, data: &Data, mut turns: Vec<[f32; 4]>) -> Vec<[f32; 4]> {
        let Some(load) = self.load else {
            return turns;
        };
        let [shoulder, _, wrist] = joint::ARMS[1];
        let mut turn = |from: usize, to: usize, by: [f64; 4]| {
            for (own, &joint) in turns.iter_mut().zip(&data.parts) {
                if (from..to).contains(&joint) {
                    *own = times(by, own.map(f64::from)).map(|value| value as f32);
                }
            }
        };
        let long = length(sub(self.joints[wrist], self.joints[shoulder]));
        let aside = ((load + 0.01) / long).clamp(0.0, 0.17).asin();
        turn(shoulder, wrist + 21, turn_around(2, aside));
        let places = self.places(data, &turns);
        // First and last knuckle, on the way to the thumb.
        let [first, last] = [wrist + 5, wrist + 17];
        let across = normalize(sub(places[first], places[last]));
        for finger in 0..4 {
            let knuckle = first + 4 * finger;
            for (from, angle) in [(0, 0.45), (1, 0.75), (2, 0.45)] {
                let by = turn_about(scale(across, -1.0), angle);
                for (own, &joint) in turns.iter_mut().zip(&data.parts) {
                    if (knuckle + from..knuckle + 4).contains(&joint) {
                        *own = times(by, own.map(f64::from)).map(|value| value as f32);
                    }
                }
            }
        }
        turns
    }

    pub fn posed(&self, data: &Data, turns: &[[f32; 4]]) -> (Vec<Transform>, Vec<Vec3>) {
        let places = self.places(data, turns);
        let back = sub(self.joints[joint::HEAD], places[joint::HEAD]);
        let parts: Vec<Transform> = data
            .parts
            .iter()
            .zip(turns)
            .map(|(&joint, &turn)| {
                Transform::around(turn, self.joints[joint], add(places[joint], back))
            })
            .collect();
        let mut result: Vec<Transform> = data
            .follows
            .iter()
            .map(|(part, share)| {
                Transform::skin(
                    part.iter()
                        .zip(share)
                        .map(|(&part, &share)| (parts[part as usize], f64::from(share) / 255.0)),
                )
            })
            .collect();
        // The deltoid bulges over a raised arm.
        for [shoulder, elbow, _] in joint::ARMS {
            let raised = raised(&self.joints, turns, shoulder, elbow);
            let bulge = 0.007 * self.size * smoothstep(1.2, 2.4, raised);
            if bulge <= 0.0 {
                continue;
            }
            let side = self.joints[shoulder][0].signum();
            for (point, transform) in self.points.iter().zip(&mut result) {
                let gap = length(sub(*point, self.joints[shoulder])) / (0.075 * self.size);
                let near = (-gap * gap).exp() * bulge;
                transform.0[0][3] += side * 0.6 * near;
                transform.0[1][3] += 0.8 * near;
            }
        }
        (
            result,
            places.iter().map(|&place| add(place, back)).collect(),
        )
    }

    /// Whoever moves is seen at one of three moments of a step, which is longer
    /// or shorter, and leans more or less.
    fn step(&self, data: &Data, pose: Pose, profile: &Profile) -> Vec<[f32; 4]> {
        /// Where the other moments are in the file.
        const WALKING: usize = Pose::ALL.len();
        const RUNNING: usize = WALKING + 2;
        let first = data.poses[pose as usize].clone();
        let others = match pose {
            Pose::Walking => Some(WALKING),
            Pose::Running => Some(RUNNING),
            _ => None,
        };
        let Some([longest, lean]) = Stride::range(pose) else {
            return first;
        };
        if !profile.has_extras() {
            return first;
        }
        let text = format!("{}:body:step", profile.seed());
        let mut random = Randomizer::new(hash_seed(&text));
        let turns = match (others, random.below(3) as usize) {
            (None, _) | (_, 0) => first,
            (Some(others), moment) => data.poses[others + moment - 1].clone(),
        };
        let stride = Stride::next(&mut random, longest, lean);
        self.stretched(data, turns, &stride)
    }

    /// Angle by which each leg has to go aside for thighs in trousers not to
    /// go into each other.
    fn thighs_aside(&self, data: &Data, turns: &[[f32; 4]]) -> f64 {
        /// Both layers of cloth, less what the flesh gives.
        const ROOM: f64 = 0.006;
        const CELL: f64 = 0.015;
        let places = self.places(data, turns);
        let hips = joint::LEGS.map(|[hip, ..]| hip);
        // How far each thigh comes to the middle, over height and depth.
        let mut inner: [std::collections::BTreeMap<[i32; 2], f64>; 2] = Default::default();
        for (k, &point) in self.points[data.active.len()..].iter().enumerate() {
            let [along, height] = data.places[data.share.len() + k];
            if along >= 0.0 || !(0.62..0.77).contains(&height) {
                continue;
            }
            let side = usize::from(point[0] > 0.0);
            let hip = hips[side];
            let way = turned(turns[hip].map(f64::from), sub(point, self.joints[hip]));
            let [x, y, z] = add(places[hip], way);
            let sign = [-1.0, 1.0][side];
            let cell = [y, z].map(|value| (value / CELL).round() as i32);
            let least = inner[side].entry(cell).or_insert(f64::INFINITY);
            *least = least.min(x * sign);
        }
        let [right, left] = &inner;
        (right.iter())
            .filter_map(|(cell, right)| {
                let missing = ROOM - right - left.get(cell)?;
                let down = places[hips[0]][1] - f64::from(cell[0]) * CELL;
                Some((missing / 2.0 / down.max(0.08)).clamp(0.0, 0.12))
            })
            .fold(0.0, f64::max)
    }

    /// Longer or shorter steps.
    fn stretched(&self, data: &Data, turns: Vec<[f32; 4]>, stride: &Stride) -> Vec<[f32; 4]> {
        let &Stride {
            longer,
            wider,
            lean,
        } = stride;
        let mut own = turns.clone();
        for (part, turn) in own.iter_mut().enumerate() {
            let joint = data.parts[part];
            let mut more = |angle: f64| {
                let now = turn.map(f64::from);
                *turn = times(turn_around(0, angle), now).map(|value| value as f32);
            };
            // How far a bone points ahead of straight down.
            let ahead = |from: usize, to: usize| {
                let bone = sub(self.joints[to], self.joints[from]);
                let [_, y, z] = turned(turns[from].map(f64::from), bone);
                z.atan2(-y)
            };
            let leg = (0..2).find_map(|side| {
                let [hip, knee, ankle] = joint::LEGS[side];
                match joint {
                    _ if joint == hip => Some(ahead(hip, knee)),
                    _ if joint == knee => Some(ahead(knee, ankle)),
                    _ if joint == ankle || joint == joint::TOES[side] => {
                        Some(ahead(knee, ankle) * 0.6)
                    }
                    _ => None,
                }
            });
            let arm = joint::ARMS
                .iter()
                .find(|[shoulder, _, wrist]| (*shoulder..=wrist + 20).contains(&joint));
            match (leg, arm) {
                // Around the other way: a positive turn takes a bone back.
                (Some(ahead), _) => more(-ahead * longer),
                (_, Some(&[shoulder, elbow, _])) => {
                    more(-ahead(shoulder, elbow) * wider + lean);
                }
                // The head and its eyes stay upright.
                _ if joint == joint::NECK => more(lean * 0.5),
                _ if !(joint::HEAD..joint::HEAD + 3).contains(&joint) => more(lean),
                _ => {}
            }
        }
        own
    }

    /// Nobody stands like the next one: the weight rests on one leg, the hips
    /// and the shoulders lean against each other, and arms and feet differ.
    fn at_ease(&self, data: &Data, pose: Pose, profile: &Profile) -> Vec<[f32; 4]> {
        let mut turns = self.step(data, pose, profile);
        let amount = match pose {
            Pose::Standing => 1.0,
            Pose::Waving => 0.8,
            Pose::Talking => 0.6,
            Pose::Celebrating => 0.5,
            Pose::Ready => 0.4,
            Pose::Guarding => 0.35,
            Pose::Walking | Pose::Running | Pose::Sprinting | Pose::Jumping => 0.0,
        };
        let text = format!("{}:body:stance", profile.seed());
        let mut random = Randomizer::new(hash_seed(&text));
        let mut around = |degrees: f64| {
            let share = random.next_f64() + random.next_f64() - 1.0;
            (share * degrees).to_radians()
        };
        let resting = if around(1.0) < 0.0 { 0 } else { 1 };
        // Towards the left hand of the player, which is at positive x.
        let side = if resting == 0 { 1.0 } else { -1.0 };
        let tilt = side * (3.4f64.to_radians() + around(1.4)) * amount;
        let twist = (side * 3f64.to_radians() + around(5.0)) * amount;
        let lean = around(1.6) * amount;
        let mut swing = |joints: &[usize], turn: [f64; 4]| {
            for (own, joint) in turns.iter_mut().zip(&data.parts) {
                if joints.contains(joint) {
                    *own = times(turn, own.map(f64::from)).map(|value| value as f32);
                }
            }
        };
        let leaning = |share: f64| {
            times(
                turn_around(1, twist * share),
                turn_around(2, tilt * share + lean * (1.0 - share)),
            )
        };
        let [hips, low, middle, high] = joint::SPINE;
        swing(&[hips], leaning(1.0));
        swing(&[low], leaning(0.55));
        swing(&[middle], leaning(0.0));
        let [right, left] = joint::ARMS.map(|[shoulder, ..]| shoulder - 1);
        swing(&[high, right, left], leaning(-0.5));
        swing(&[joint::NECK], leaning(-0.25));
        let own = if amount > 0.0 { 1.0 } else { 0.35 };
        for [shoulder, elbow, wrist] in joint::ARMS {
            let chain: Vec<usize> = (shoulder..=wrist + 20).collect();
            swing(&chain, turn_around(0, around(5.0) * own));
            swing(
                &chain[elbow - shoulder..],
                turn_around(0, around(7.0) * own),
            );
        }
        if amount == 0.0 {
            return turns;
        }
        let legs = [0, 1].map(|k| {
            let [hip, knee, ankle] = joint::LEGS[k];
            [hip, knee, ankle, joint::TOES[k]]
        });
        for (leg, side) in legs.iter().zip([-1.0, 1.0]) {
            let open = side * (4f64.to_radians() + around(5.0)) * amount;
            swing(leg, turn_around(1, open));
        }
        // Some stand with their feet further apart; the soles stay flat.
        let apart = (0.5f64.to_radians() + around(3.0)) * amount;
        for ([hip, knee, ..], side) in legs.iter().zip([-1.0, 1.0]) {
            swing(&[*hip, *knee], turn_around(2, side * apart));
        }
        // The resting leg bends until both feet are on the ground again.
        let level = |turns: &[[f32; 4]]| {
            let places = self.places(data, turns);
            let [a, b] = joint::LEGS.map(|[.., ankle]| places[ankle][1]);
            if resting == 0 { a - b } else { b - a }
        };
        let wanted = level(&data.poses[pose as usize]);
        let [hip, knee, ankle] = joint::LEGS[resting];
        let bent = |angle: f64| {
            let mut turns = turns.clone();
            for (own, joint) in turns.iter_mut().zip(&data.parts) {
                let angle = match *joint {
                    joint if joint == hip => -angle,
                    joint if joint == knee => angle * 1.15,
                    joint if joint == ankle => 0.0,
                    _ => continue,
                };
                let turn = times(own.map(f64::from), turn_around(0, angle));
                *own = turn.map(|value| value as f32);
            }
            turns
        };
        let (mut low, mut high) = (0.0, 0.6);
        for _ in 0..12 {
            let angle = (low + high) / 2.0;
            if level(&bent(angle)) < wanted {
                low = angle;
            } else {
                high = angle;
            }
        }
        bent(low)
    }

    /// Places under both feet: the joint that they turn with, and the way from
    /// there.
    pub fn soles(&self, data: &Data) -> Vec<(usize, Vec3)> {
        let ground = (self.points[data.active.len()..].iter())
            .map(|point| point[1])
            .fold(f64::INFINITY, f64::min);
        let feet = joint::LEGS.map(|[.., ankle]| ankle).into_iter();
        feet.zip(joint::TOES)
            .flat_map(|(ankle, toes)| {
                [(ankle, -0.05), (toes, 0.0), (toes, 0.06)].map(|(joint, ahead)| {
                    let down = ground - self.joints[joint][1];
                    (joint, [0.0, down, ahead * self.size])
                })
            })
            .collect()
    }

    /// Where the joints go.
    pub fn places(&self, data: &Data, turns: &[[f32; 4]]) -> Vec<Vec3> {
        let mut places: Vec<Vec3> = Vec::with_capacity(self.joints.len());
        let mut own: Vec<Transform> = Vec::with_capacity(self.joints.len());
        for (k, &rest) in self.joints.iter().enumerate() {
            let place = data.parents[k].map_or(rest, |parent| own[parent].point(rest));
            places.push(place);
            own.push(Transform::around(turns[k], rest, place));
        }
        places
    }

    /// Hanging arms go around the trunk: the elbow beside the waist, the wrist
    /// beside the hips.
    fn with_room(&self, data: &Data, turns: &[[f32; 4]]) -> Vec<[f32; 4]> {
        const STEP: f64 = 0.0175;
        // Room for shirt and sleeve between trunk and arm.
        const CLOTH: f64 = 0.026;
        const WRIST: f64 = 0.060;
        let mut turns = turns.to_vec();
        let head = data.share.len();
        // Half the width of the trunk between two heights.
        let width = |low: f32, high: f32| {
            (self.points[data.active.len()..].iter().enumerate())
                .filter(|(k, _)| {
                    let [along, height] = data.places[head + k];
                    along < 0.0 && (low..high).contains(&height)
                })
                .map(|(_, point)| point[0].abs())
                .fold(0.0, f64::max)
        };
        let waist = width(1.02, 1.14).max(width(1.14, 1.24) - 0.012);
        let hips = width(0.80, 0.98);
        // Half the thickness of the arm above the elbow.
        let [upper, elbow, _] = joint::ARMS[1].map(|k| self.joints[k]);
        let way = sub(elbow, upper);
        let arm: Vec<f64> = (self.points[data.active.len()..].iter().enumerate())
            .filter(|&(k, point)| {
                point[0] > 0.0 && (0.14..0.20).contains(&data.places[head + k][0])
            })
            .map(|(_, &point)| {
                let t = dot(sub(point, upper), way) / dot(way, way);
                length(sub(point, lerp(upper, elbow, t)))
            })
            .collect();
        let arm = arm.iter().sum::<f64>() / arm.len().max(1) as f64;
        let beside = waist + arm + CLOTH;
        // Turns an arm below one of its joints sideways.
        let swing = |turns: &mut [[f32; 4]], from: usize, angle: f64| {
            for (part, own) in turns.iter_mut().enumerate() {
                let mut at = Some(data.parts[part]);
                while let Some(k) = at.filter(|&k| k != from) {
                    at = data.parents[k];
                }
                if at.is_some() {
                    let turn = times(turn_around(2, angle), own.map(f64::from));
                    *own = turn.map(|value| value as f32);
                }
            }
        };
        for (chain, sign) in joint::ARMS.into_iter().zip([-1.0, 1.0]) {
            let [shoulder, elbow, wrist] = chain;
            let out = |turns: &[[f32; 4]], k: usize| {
                let places = self.places(data, turns);
                (places[k][0] - places[joint::SPINE[0]][0]) * sign
            };
            let places = self.places(data, &turns);
            let low = places[wrist][1] < places[joint::SPINE[1]][1];
            let ahead = (places[wrist][2] - places[joint::SPINE[0]][2]).abs() > 0.2;
            if !low || ahead {
                continue;
            }
            for _ in 0..18 {
                if out(&turns, elbow) > beside {
                    break;
                }
                swing(&mut turns, shoulder, sign * STEP);
            }
            // The forearm hangs down again, as far as the hips let it.
            for _ in 0..14 {
                let more = out(&turns, wrist) - (hips + WRIST);
                if more.abs() < 0.005 {
                    break;
                }
                swing(&mut turns, elbow, -sign * STEP * more.signum());
            }
            for _ in 0..12 {
                if out(&turns, wrist) > hips + WRIST - 0.006 {
                    break;
                }
                swing(&mut turns, shoulder, sign * STEP);
            }
        }
        turns
    }
}

/// Feet that stand on heels: they turn around the ankle and the toes stay flat.
pub fn pitched<T: Copy + Into<f64>>(
    data: &Data,
    joints: &[[T; 3]],
    mut turns: Vec<[f32; 4]>,
    angle: f64,
) -> Vec<[f32; 4]> {
    if angle == 0.0 {
        return turns;
    }
    for side in 0..2 {
        let ankle = joint::LEGS[side][2];
        let [from, to] = [ankle, joint::TOES[side]].map(|joint| joints[joint].map(Into::into));
        let ahead = normalize([to[0] - from[0], 0.0, to[2] - from[2]]);
        let by = turn_about([ahead[2], 0.0, -ahead[0]], angle);
        for (own, &joint) in turns.iter_mut().zip(&data.parts) {
            if joint == ankle {
                *own = times(own.map(f64::from), by).map(|value| value as f32);
            }
        }
    }
    turns
}
