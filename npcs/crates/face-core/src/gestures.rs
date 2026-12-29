//! What a face can do, as movements from its look at rest, for programs that
//! animate it.

use std::collections::VecDeque;

use crate::face::FaceGenerator;
use crate::math::{Vec3, add, length, narrow, scale, smoothstep, sub, wide};
use crate::model::{Model, smooth_normals};
use crate::{Expression, Muscles, Profile};

const MM: f64 = 0.001;

/// One movement of the face. Several can go on at once, each with a strength
/// from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FaceMove {
    BlinkRight,
    BlinkLeft,
    /// The mouth opens, with the lower teeth and the tongue.
    JawOpen,
    /// Lips as in "oo".
    Pucker,
    BrowsUp,
    Smile,
    Angry,
    Sad,
    Alert,
    Tired,
    /// Eyes half closed, as against the sun.
    Squint,
    WideEyes,
    /// What the lids do as the eyes look up or down. The eyes themselves turn
    /// around their middle.
    LookUp,
    LookDown,
    /// Lips as in "ee".
    Stretch,
    /// The upper lip shows the teeth.
    UpperLipUp,
    /// The lower lip shows the teeth.
    LowerLipDown,
    BrowsDown,
    Frown,
}

impl FaceMove {
    pub const ALL: [Self; 19] = [
        Self::BlinkRight,
        Self::BlinkLeft,
        Self::JawOpen,
        Self::Pucker,
        Self::BrowsUp,
        Self::Smile,
        Self::Angry,
        Self::Sad,
        Self::Alert,
        Self::Tired,
        Self::Squint,
        Self::WideEyes,
        Self::LookUp,
        Self::LookDown,
        Self::Stretch,
        Self::UpperLipUp,
        Self::LowerLipDown,
        Self::BrowsDown,
        Self::Frown,
    ];

    /// Stable textual key; those that ARKit also has are called the same, without
    /// a side for those of both.
    pub const fn key(self) -> &'static str {
        match self {
            Self::BlinkRight => "eyeBlinkRight",
            Self::BlinkLeft => "eyeBlinkLeft",
            Self::JawOpen => "jawOpen",
            Self::Pucker => "mouthPucker",
            Self::BrowsUp => "browsUp",
            Self::Smile => "smile",
            Self::Angry => "angry",
            Self::Sad => "sad",
            Self::Alert => "alert",
            Self::Tired => "tired",
            Self::Squint => "eyeSquint",
            Self::WideEyes => "eyeWide",
            Self::LookUp => "eyeLookUp",
            Self::LookDown => "eyeLookDown",
            Self::Stretch => "mouthStretch",
            Self::UpperLipUp => "mouthUpperUp",
            Self::LowerLipDown => "mouthLowerDown",
            Self::BrowsDown => "browDown",
            Self::Frown => "mouthFrown",
        }
    }

    fn expression(self) -> Option<Expression> {
        let muscles: &[(&str, f64)] = match self {
            Self::Smile => return Some(Expression::Smile),
            Self::Angry => return Some(Expression::Angry),
            Self::Sad => return Some(Expression::Sad),
            Self::Alert => return Some(Expression::Alert),
            Self::Tired => return Some(Expression::Tired),
            Self::Squint => &[("lid_tightener", 1.0), ("cheek_raiser", 0.5)],
            Self::WideEyes => &[("upper_lid_raiser", 1.0)],
            Self::LookUp => &[("eyes_look_up", 1.0)],
            Self::LookDown => &[("eyes_look_down", 1.0)],
            Self::Stretch => &[("lip_stretcher", 1.0)],
            Self::UpperLipUp => &[("upper_lip_raiser", 1.0)],
            Self::LowerLipDown => &[("lower_lip_depressor", 1.0)],
            Self::BrowsDown => &[("brow_lowerer", 1.0)],
            Self::Frown => &[("lip_corner_depressor", 1.0), ("chin_raiser_b", 0.4)],
            _ => return None,
        };
        let all = (muscles.iter()).try_fold(Muscles::default(), |all, &(name, amount)| {
            all.with(name, amount)
        });
        Some(Expression::Own(all.expect("names of muscles")))
    }
}

/// How far every vertex of the head goes, in the order of
/// [`crate::HeadTopology`], and how its normal changes.
#[derive(Clone, Debug)]
pub struct Movement {
    pub kind: FaceMove,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
}

impl FaceGenerator {
    /// What a face with the expression [`Expression::Neutral`] can do. `share`
    /// says how much of the own shape every point keeps, as in
    /// [`crate::Neck::share`]; empty for heads without a body.
    pub fn moves(&self, profile: &Profile, share: &[f32]) -> Vec<Movement> {
        let model = self.model();
        let rest = model.positions(profile, Expression::Neutral);
        let normals = smooth_normals(&rest, self.triangles());
        FaceMove::ALL
            .into_iter()
            .map(|kind| {
                let mut points = match kind.expression() {
                    Some(expression) => model.positions(profile, expression),
                    None => rest.clone(),
                };
                match kind {
                    FaceMove::BlinkRight => self.eyelids().close(0, &mut points),
                    FaceMove::BlinkLeft => self.eyelids().close(1, &mut points),
                    FaceMove::JawOpen => open_jaw(model, self.triangles(), &mut points),
                    FaceMove::Pucker => pucker(model, &mut points),
                    FaceMove::BrowsUp => raise_brows(model, &mut points),
                    _ => {}
                }
                for (v, (point, &still)) in points.iter_mut().zip(&rest).enumerate() {
                    if let Some(&share) = share.get(v) {
                        *point = add(still, scale(sub(*point, still), share.into()));
                    }
                }
                let turned = smooth_normals(&points, self.triangles());
                let sources = &model.head.sources;
                let own = |&source: &u32| {
                    let v = source as usize;
                    (
                        narrow(sub(points[v], rest[v])),
                        narrow(sub(wide(turned[v]), wide(normals[v]))),
                    )
                };
                let (positions, normals) = sources.iter().map(own).unzip();
                Movement {
                    kind,
                    positions,
                    normals,
                }
            })
            .collect()
    }
}

fn template(model: &Model) -> (Vec<Vec3>, Vec<Vec3>) {
    let template: Vec<Vec3> = model.template.iter().map(|&point| wide(point)).collect();
    let landmarks = model.landmarks(&template);
    (template, landmarks)
}

/// Line between the closed lips of the average head, from corner to corner.
fn between_lips(landmarks: &[Vec3], x: f64) -> Vec3 {
    let knots = [[48, 48], [61, 67], [62, 66], [63, 65], [54, 54]]
        .map(|[a, b]| crate::math::lerp3(landmarks[a], landmarks[b], 0.5));
    let next = knots.iter().position(|knot| x < knot[0]);
    let next = next.unwrap_or(knots.len() - 1).max(1);
    let [a, b] = [knots[next - 1], knots[next]];
    crate::math::lerp3(a, b, ((x - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0))
}

/// Vertices of parts of the head by the beginning of their names.
fn in_part(model: &Model, name: &str) -> Vec<bool> {
    let mut own = vec![false; model.template.len()];
    let parts = model.head.parts.iter();
    for part in parts.filter(|part| part.name.contains(name)) {
        for &vertex in &part.indices {
            own[model.head.sources[vertex as usize] as usize] = true;
        }
    }
    own
}

/// Which of the lips every vertex goes with, 0 for the upper one and 1 for the
/// lower one: the nearest over the skin. Heights do not tell, since closed lips
/// overlap.
fn of_lower_lip(average: &[Vec3], landmarks: &[Vec3], triangles: &[[u32; 3]]) -> Vec<f64> {
    let half = (landmarks[54][0] - landmarks[48][0]) / 2.0;
    let mut near = vec![Vec::new(); average.len()];
    for &[a, b, c] in triangles {
        for (a, b) in [(a, b), (b, c), (c, a)] {
            let gap = length(sub(average[a as usize], average[b as usize]));
            near[a as usize].push((b as usize, gap));
            near[b as usize].push((a as usize, gap));
        }
    }
    let far = |side: f64| {
        let mut ways = vec![f64::MAX; average.len()];
        let mut queue = VecDeque::new();
        for (v, &[x, y, z]) in average.iter().enumerate() {
            let line = between_lips(landmarks, x);
            let height = (y - line[1]) * side;
            if x.abs() < half && (3.0 * MM..8.0 * MM).contains(&height) && z > line[2] - 2.0 * MM {
                ways[v] = 0.0;
                queue.push_back(v);
            }
        }
        while let Some(v) = queue.pop_front() {
            for &(other, gap) in &near[v] {
                let way = ways[v] + gap;
                if way + 1e-9 < ways[other] {
                    ways[other] = way;
                    queue.push_back(other);
                }
            }
        }
        ways
    };
    let (upper, lower) = (far(1.0), far(-1.0));
    (upper.into_iter().zip(lower))
        .map(|(upper, lower)| {
            let sum = upper + lower;
            if !sum.is_finite() || sum <= 0.0 {
                return 0.5;
            }
            smoothstep(-0.25, 0.25, (upper - lower) / sum)
        })
        .collect()
}

fn open_jaw(model: &Model, triangles: &[[u32; 3]], points: &mut [Vec3]) {
    /// How far the jaw turns (degrees), and slides ahead and down (m).
    const OPEN: f64 = 17.0;
    const SLIDE: [f64; 2] = [0.004, 0.002];
    let (average, landmarks) = template(model);
    let own = model.landmarks(points);
    // The joints of the jaw are in front of the ears.
    let middle = crate::math::lerp3(own[0], own[16], 0.5);
    let joint = [0.0, middle[1] + 0.004, middle[2] + 0.010];
    let behind = (landmarks[0][2] + landmarks[16][2]) / 2.0;
    let chin = landmarks[8][1];
    let half = (landmarks[54][0] - landmarks[48][0]) / 2.0;
    let [lower_teeth, upper_teeth, tongue, eyes] =
        ["lower_teeth", "upper_teeth", "tongue", "eye"].map(|name| in_part(model, name));
    let lower_lip = of_lower_lip(&average, &landmarks, triangles);
    let (sine, cosine) = OPEN.to_radians().sin_cos();
    for (v, point) in points.iter_mut().enumerate() {
        let [x, y, z] = average[v];
        let much = if lower_teeth[v] {
            1.0
        } else if tongue[v] {
            0.9
        } else if upper_teeth[v] || eyes[v] {
            0.0
        } else {
            let line = between_lips(&landmarks, x);
            let height = y - line[1];
            // The lips part in the middle; their corners and the cheeks
            // stretch between both jaws.
            let parted = lower_lip[v];
            let stretched = 1.0 - smoothstep(-24.0 * MM, 21.0 * MM, height);
            let aside = smoothstep(0.5 * half, half, x.abs());
            let deep = smoothstep(22.0 * MM, 50.0 * MM, line[2] - z);
            let much = parted + (stretched - parted) * aside.max(deep);
            much * smoothstep(chin - 48.0 * MM, chin - 6.0 * MM, y)
                * smoothstep(behind - 12.0 * MM, behind + 40.0 * MM, z)
        };
        if much <= 0.0 {
            continue;
        }
        let [_, up, ahead] = sub(*point, joint);
        let turned = [
            point[0] * (1.0 - 0.05 * much * smoothstep(0.02, 0.0, (y - landmarks[62][1]).abs())),
            joint[1] + up * cosine - ahead * sine - SLIDE[1],
            joint[2] + ahead * cosine + up * sine + SLIDE[0],
        ];
        *point = add(*point, scale(sub(turned, *point), much));
    }
}

fn pucker(model: &Model, points: &mut [Vec3]) {
    let (average, landmarks) = template(model);
    let middle = between_lips(&landmarks, 0.0);
    let hard = ["teeth", "tongue", "eye"].map(|name| in_part(model, name));
    for (v, point) in points.iter_mut().enumerate() {
        if hard.iter().any(|part| part[v]) {
            continue;
        }
        let [x, y, z] = sub(average[v], middle);
        let near = (-(x / 0.027).powi(4) - (y / 0.017).powi(2) - (z / 0.028).powi(2)).exp();
        point[0] *= 1.0 - 0.36 * near;
        point[1] += 0.12 * y * near;
        point[2] += 5.5 * MM * near;
    }
}

fn raise_brows(model: &Model, points: &mut [Vec3]) {
    let (average, landmarks) = template(model);
    crate::aging::move_brows([4.6, 5.2], &landmarks, &average, points);
    // The upper lids open a little with them.
    crate::aging::drop_lids([-0.9; 2], &landmarks, &average, points);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Presentation;

    fn length(a: [f32; 3]) -> f32 {
        a.iter().map(|v| v * v).sum::<f32>().sqrt()
    }

    #[test]
    fn faces_blink_and_open_their_mouth() {
        let faces = FaceGenerator::new();
        let topology = faces.topology();
        for (seed, age) in [(2, 9), (5, 30), (17, 45), (40, 80)] {
            let profile = Profile::citizen(seed, age, Presentation::Feminine);
            let rest = faces.model().positions(&profile, Expression::Neutral);
            let moves = faces.moves(&profile, &[]);
            assert_eq!(moves.len(), FaceMove::ALL.len());
            for own in &moves {
                assert_eq!(own.positions.len(), topology.vertex_count);
                let most = own.positions.iter().map(|&p| length(p)).fold(0.0, f32::max);
                // Lids go a shorter way.
                let least = match own.kind {
                    FaceMove::LookUp | FaceMove::LookDown | FaceMove::WideEyes => 0.001,
                    _ => 0.002,
                };
                assert!(
                    (least..0.045).contains(&most),
                    "{:?} moves {most} m",
                    own.kind
                );
                assert!(own.positions.iter().flatten().all(|v| v.is_finite()));
                assert!(own.normals.iter().flatten().all(|v| v.is_finite()));
            }
            let after = |kind: FaceMove| -> Vec<Vec3> {
                let own = moves.iter().find(|own| own.kind == kind).unwrap();
                let mut points = rest.clone();
                for (moved, &source) in own.positions.iter().zip(&topology.sources) {
                    points[source as usize] = add(rest[source as usize], wide(*moved));
                }
                points
            };
            for (side, kind) in [FaceMove::BlinkRight, FaceMove::BlinkLeft]
                .into_iter()
                .enumerate()
            {
                let open = faces.eyelids().gaps(side, &rest);
                let shut = faces.eyelids().gaps(side, &after(kind));
                // The lids never meet around the tear duct.
                let most = shut[shut.len() / 5..].iter().copied().fold(0.0, f64::max);
                assert!(
                    open.iter().copied().fold(0.0, f64::max) > 0.004,
                    "{profile}"
                );
                assert!(most < 0.000_4, "eye {side} stays {most} m open: {profile}");
                let other = faces.eyelids().gaps(1 - side, &after(kind));
                assert_eq!(other, faces.eyelids().gaps(1 - side, &rest));
            }
            // Lids follow the eyes, and the eyes are left where they are.
            let open = |points: &[Vec3]| {
                let gaps = faces.eyelids().gaps(0, points);
                gaps.iter().copied().fold(0.0, f64::max)
            };
            let [up, down, wide_open, squint, still] = [
                FaceMove::LookUp,
                FaceMove::LookDown,
                FaceMove::WideEyes,
                FaceMove::Squint,
                FaceMove::Pucker,
            ]
            .map(|kind| open(&after(kind)));
            assert!(
                down < still && squint < still && still < wide_open && down < up,
                "lids open {up} {down} {wide_open} {squint} of {still} m: {profile}"
            );
            let lips = |points: &[Vec3]| {
                let own = faces.model().landmarks(points);
                own[62][1] - own[66][1]
            };
            let open = lips(&after(FaceMove::JawOpen));
            assert!((0.018..0.05).contains(&open), "{open} m: {profile}");
        }
    }
}
