//! Shape changes on top of the head model: age, fullness, asymmetry, and what
//! sets the faces of men and women apart beyond its measurements.
//!
//! Every change is a soft push of a region of the average head, so all faces
//! share the same places.

use crate::appearance::LidCrease;
use crate::math::{Vec3, add, lerp, lerp3, scale, smoothstep, sub};
use crate::profile::Edition;
use crate::random::{Randomizer, hash_seed};
use crate::{Expression, Presentation, Profile, Trait};

const MM: f64 = 0.001;

/// Soft region around `center`: 1 in the middle, fading over `size` (m).
fn bump(point: Vec3, center: Vec3, size: Vec3) -> f64 {
    let offset = sub(point, center);
    let square: f64 = (0..3).map(|k| (offset[k] / size[k]).powi(2)).sum();
    (-square).exp()
}

/// Region that moves as one piece and fades out near its border.
fn plateau(point: Vec3, center: Vec3, size: Vec3) -> f64 {
    let offset = sub(point, center);
    let square: f64 = (0..3).map(|k| (offset[k] / size[k]).powi(2)).sum();
    1.0 - smoothstep(0.55, 1.0, square.sqrt())
}

fn millimeters(value: Vec3) -> Vec3 {
    scale(value, MM)
}

/// Places on the average head for one half of the face.
struct Side {
    /// Sign of x.
    sign: f64,
    eye: Vec3,
    upper_lid: Vec3,
    lower_lid: Vec3,
    brow: Vec3,
    nostril: Vec3,
    mouth_corner: Vec3,
    cheek_edge: Vec3,
    jaw_edge: Vec3,
    ear: Vec3,
}

impl Side {
    fn new(landmarks: &[Vec3], left: bool) -> Self {
        let middle = |points: &[usize]| {
            let sum = points
                .iter()
                .fold([0.0; 3], |sum, &index| add(sum, landmarks[index]));
            scale(sum, 1.0 / points.len() as f64)
        };
        if left {
            Self {
                sign: 1.0,
                eye: middle(&[42, 45]),
                upper_lid: middle(&[43, 44]),
                lower_lid: middle(&[46, 47]),
                brow: middle(&[23, 24, 25]),
                nostril: landmarks[35],
                mouth_corner: landmarks[54],
                cheek_edge: landmarks[13],
                jaw_edge: landmarks[11],
                ear: add(landmarks[16], millimeters([6.0, 0.0, -12.0])),
            }
        } else {
            Self {
                sign: -1.0,
                eye: middle(&[36, 39]),
                upper_lid: middle(&[37, 38]),
                lower_lid: middle(&[40, 41]),
                brow: middle(&[18, 19, 20]),
                nostril: landmarks[31],
                mouth_corner: landmarks[48],
                cheek_edge: landmarks[3],
                jaw_edge: landmarks[5],
                ear: add(landmarks[0], millimeters([-6.0, 0.0, -12.0])),
            }
        }
    }

    /// Point `outward` mm to the side of `from`, `up` and `forward`.
    fn place(&self, from: Vec3, [outward, up, forward]: Vec3) -> Vec3 {
        add(from, millimeters([outward * self.sign, up, forward]))
    }

    /// Displacement (mm) with x pointing away from the middle of the face.
    fn push(&self, [outward, up, forward]: Vec3) -> Vec3 {
        [outward * self.sign, up, forward]
    }

    /// Lids, bags, folds and jowls that come with age (mm).
    fn age(&self, point: Vec3, sag: f64, bags: f64) -> Vec3 {
        let mut moved = [0.0; 3];
        let mut pull = |mask: f64, push: Vec3| moved = add(moved, scale(self.push(push), mask));

        // The skin above the lid folds over it; the lid itself stays on the eye.
        let above = smoothstep(1.5 * MM, 5.0 * MM, point[1] - self.upper_lid[1]);
        let hood = self.place(self.upper_lid, [4.0, 6.5, 0.0]);
        let hood = bump(point, hood, millimeters([13.0, 4.5, 14.0]));
        pull(sag * above * hood, [0.0, -2.8, 0.9]);
        let brow = bump(point, self.brow, millimeters([20.0, 8.0, 20.0]));
        pull(sag * brow, [0.0, -1.6, 0.0]);

        let below = smoothstep(1.5 * MM, 4.5 * MM, self.lower_lid[1] - point[1]);
        let bag = self.place(self.lower_lid, [0.0, -7.0, 0.0]);
        let bag = bump(point, bag, millimeters([11.0, 4.0, 14.0]));
        pull(bags * below * bag, [0.0, -0.3, 1.4]);
        let groove = self.place(self.lower_lid, [-3.0, -13.5, 0.0]);
        let groove = bump(point, groove, millimeters([12.0, 3.6, 16.0]));
        pull(bags * below * groove, [0.0, 0.0, -0.6]);

        let fold = lerp3(self.nostril, self.mouth_corner, 0.45);
        let crest = self.place(fold, [10.0, 0.0, 0.0]);
        let crest = bump(point, crest, millimeters([8.0, 14.0, 16.0]));
        pull(sag * crest, [0.6, -1.6, 1.9]);
        let crease = self.place(fold, [2.5, -1.0, 0.0]);
        let crease = bump(point, crease, millimeters([3.6, 13.0, 14.0]));
        pull(sag * crease, [0.0, 0.0, -1.0]);

        let hollow = self.place(self.mouth_corner, [15.0, 14.0, -8.0]);
        let hollow = bump(point, hollow, millimeters([12.0, 14.0, 18.0]));
        pull(sag * hollow, [-1.6, 0.0, -0.8]);
        let jowl = lerp3(self.jaw_edge, self.mouth_corner, 0.35);
        let jowl = bump(point, jowl, millimeters([15.0, 13.0, 20.0]));
        pull(sag * jowl, [2.0, -3.4, 0.8]);
        let corner = bump(point, self.mouth_corner, millimeters([8.0, 6.0, 12.0]));
        pull(sag * corner, [0.0, -1.3, 0.0]);
        moved
    }

    fn fullness(&self, point: Vec3, full: f64) -> Vec3 {
        let cheek = lerp3(self.cheek_edge, self.mouth_corner, 0.45);
        let cheek = bump(point, cheek, millimeters([24.0, 22.0, 32.0]));
        let edge = bump(point, self.jaw_edge, millimeters([18.0, 20.0, 34.0]));
        let strength = full * if full < 0.0 { 0.65 } else { 1.0 };
        let push = add(
            scale([4.2, -0.4, 2.4], cheek * strength),
            scale([3.4, -1.0, 0.6], edge * strength),
        );
        self.push(push)
    }
}

/// Random differences between both halves (mm).
struct Asymmetry {
    eyes: f64,
    brows: f64,
    corners: [f64; 2],
    nose: [f64; 2],
    mouth: f64,
    chin: f64,
    jaw: f64,
    cheeks: f64,
    ears: f64,
}

impl Asymmetry {
    fn of(seed: u32, amount: f64) -> Self {
        let mut random = Randomizer::new(hash_seed(&format!("{seed}:asymmetry")));
        let mut next = |limit: f64| (random.next_f64() * 2.0 - 1.0) * limit * amount;
        Self {
            eyes: next(2.2),
            brows: next(4.0),
            corners: [next(2.2), next(2.2)],
            nose: [next(4.0), next(1.0)],
            mouth: next(2.8),
            chin: next(4.5),
            jaw: next(4.5),
            cheeks: next(2.6),
            ears: next(5.0),
        }
    }

    fn side(&self, side: &Side, point: Vec3) -> Vec3 {
        let half = side.sign * 0.5;
        let mut moved = [0.0; 3];
        let mut pull = |mask: f64, push: Vec3| moved = add(moved, scale(push, mask));
        // The eyeball moves with its lids.
        let eye = plateau(point, side.eye, millimeters([34.0, 27.0, 60.0]));
        pull(eye, [0.0, self.eyes * half, 0.0]);
        let brow = bump(point, side.brow, millimeters([22.0, 7.0, 24.0]));
        let clear = smoothstep(4.0 * MM, 10.0 * MM, point[1] - side.upper_lid[1]);
        pull(brow * clear, [0.0, self.brows * half, 0.0]);
        let corner = bump(point, side.mouth_corner, millimeters([12.0, 9.0, 18.0]));
        let lift = self.corners[usize::from(side.sign > 0.0)];
        pull(corner, [0.0, lift, 0.0]);
        let jaw = bump(point, side.jaw_edge, millimeters([22.0, 24.0, 36.0]));
        pull(jaw, [self.jaw * 0.5, 0.0, 0.0]);
        let cheek = lerp3(side.cheek_edge, side.nostril, 0.5);
        let cheek = bump(point, cheek, millimeters([20.0, 18.0, 28.0]));
        pull(cheek, [self.cheeks * 0.5, 0.0, self.cheeks * half]);
        let ear = plateau(point, side.ear, millimeters([32.0, 52.0, 46.0]));
        pull(ear, [0.0, self.ears * half, 0.0]);
        moved
    }
}

/// Brow ridge, lips, jaw angle and neck; `amount` is 1 for men, -1 for women.
fn presentation(side: &Side, point: Vec3, amount: f64) -> Vec3 {
    let mut moved = [0.0; 3];
    let mut pull = |mask: f64, push: Vec3| moved = add(moved, scale(side.push(push), mask));
    let ridge = side.place(side.brow, [-6.0, 1.0, 0.0]);
    let clear = smoothstep(0.0, 11.0 * MM, point[1] - side.upper_lid[1])
        * smoothstep(-6.0 * MM, 8.0 * MM, side.sign * point[0]);
    let ridge = bump(point, ridge, millimeters([20.0, 7.5, 24.0])) * clear;
    pull(ridge, [0.0, -0.5 * amount, 1.5 * amount]);
    let angle = side.place(side.jaw_edge, [0.0, 4.0, -8.0]);
    let angle = bump(point, angle, millimeters([18.0, 17.0, 24.0]));
    pull(angle, [2.4 * amount, -1.4 * amount, 0.0]);
    // Softer, higher cheeks.
    let cheek = side.place(side.lower_lid, [9.0, -19.0, 0.0]);
    let cheek = bump(point, cheek, millimeters([15.0, 12.0, 26.0]));
    pull(cheek, [0.4 * -amount, 0.3 * -amount, 1.3 * -amount]);
    moved
}

/// Lower the upper lids of the right and the left eye over the eyeballs (mm).
pub(crate) fn drop_lids(
    drop: [f64; 2],
    landmarks: &[Vec3],
    template: &[Vec3],
    positions: &mut [Vec3],
) {
    if drop == [0.0; 2] {
        return;
    }
    let sides = [false, true].map(|left| Side::new(landmarks, left));
    for (position, &point) in positions.iter_mut().zip(template) {
        for (side, drop) in sides.iter().zip(drop) {
            // The edge moves most; the lower lid and the eyeball stay.
            let height = point[1] - side.upper_lid[1];
            let edge = smoothstep(-3.5 * MM, -0.5 * MM, height)
                * (1.0 - smoothstep(1.0 * MM, 12.0 * MM, height));
            let across = (-((point[0] - side.upper_lid[0]) / (11.0 * MM)).powi(2)).exp();
            let front = smoothstep(-9.0 * MM, -3.0 * MM, point[2] - side.upper_lid[2]);
            let amount = edge * across * front;
            *position = add(
                *position,
                millimeters([0.0, -drop * amount, 0.45 * drop * amount]),
            );
        }
    }
}

/// Move the edge of the lower lids of the right and the left eye up (mm); it
/// slides over the eyeball.
pub(crate) fn move_lower_lids(
    rise: [f64; 2],
    landmarks: &[Vec3],
    template: &[Vec3],
    positions: &mut [Vec3],
) {
    if rise == [0.0; 2] {
        return;
    }
    let sides = [false, true].map(|left| Side::new(landmarks, left));
    for (position, &point) in positions.iter_mut().zip(template) {
        for (side, rise) in sides.iter().zip(rise) {
            let depth = side.lower_lid[1] - point[1];
            let edge = smoothstep(-3.0 * MM, -0.5 * MM, depth)
                * (1.0 - smoothstep(1.0 * MM, 8.0 * MM, depth));
            let across = (-((point[0] - side.lower_lid[0]) / (10.0 * MM)).powi(2)).exp();
            let front = smoothstep(-9.0 * MM, -3.0 * MM, point[2] - side.lower_lid[2]);
            let amount = rise * edge * across * front;
            *position = add(*position, millimeters([0.0, amount, 0.4 * amount]));
        }
    }
}

/// How far the upper lids and the lower lids of the right and the left eye are
/// from the height of the pupils (mm).
fn lids(points: &[Vec3], pupils: [f64; 2]) -> [[f64; 2]; 2] {
    let height = |[a, b]: [usize; 2]| (points[a][1] + points[b][1]) / 2.0;
    [
        [
            (height([37, 38]) - pupils[0]) / MM,
            (height([43, 44]) - pupils[1]) / MM,
        ],
        [
            (pupils[0] - height([40, 41])) / MM,
            (pupils[1] - height([46, 47])) / MM,
        ],
    ]
}

/// Height of the corners of the mouth over the line between the lips (mm).
fn corners(points: &[Vec3]) -> f64 {
    (points[48][1] + points[54][1] - points[62][1] - points[66][1]) / 2.0 / MM
}

/// Open the eyes and raise the corners of the mouth as far as people do.
///
/// The heads of the model look sleepy and sad at rest. Lids are 9.3 mm apart
/// between 20 and 39 and get closer with age (Rana et al. 2023, *Int
/// Ophthalmol* 43); the landmarks lie beside the widest place. Half of what
/// makes a head differ from the others stays. `moved` is what the expression
/// has done to the landmarks, `measure` finds them, and `pupils` are the
/// points of the eyeballs in front of the pupils.
pub(crate) fn settle(
    expression: Expression,
    (age, childhood): (u8, f64),
    moved: &[Vec3],
    measure: impl Fn(&[Vec3]) -> Vec<Vec3>,
    pupils: [usize; 2],
    [landmarks, template]: [&[Vec3]; 2],
    positions: &mut [Vec3],
) {
    let now = measure(positions);
    let rest: Vec<Vec3> = now.iter().zip(moved).map(|(&a, &b)| sub(a, b)).collect();
    let years = ((f64::from(age) - 28.0) / 32.0).clamp(0.0, 1.0);

    // The upper lid covers the edge of the iris, the lower one just meets it.
    const UPPER: f64 = 0.45;
    let heights = pupils.map(|pupil| positions[pupil][1]);
    let [upper, lower] = lids(&rest, heights);
    let own = [0, 1].map(|eye| upper[eye] + lower[eye]);
    let mean = (own[0] + own[1]) / 2.0;
    let usual = (8.9 - 0.8 * years + 0.5 * (mean - 8.0)).clamp(7.4, 10.3);
    // Eyes open as far in a smaller head.
    let usual = usual + 0.8 * childhood.min(1.3);
    let open = own.map(|one| usual + 0.4 * (one - mean));
    // The muscles go as far as they do, but no lid falls over the pupil.
    let held = lids(&now, heights);
    let part = |eye: usize, own: f64, rest: f64, held: f64| {
        let most = 0.62 * open[eye];
        own * open[eye] + ((held - rest) * open[eye] / 8.9).clamp(-most * own, most)
    };
    let mut wanted = [
        [0, 1].map(|eye| part(eye, UPPER, upper[eye], held[0][eye])),
        [0, 1].map(|eye| part(eye, 1.0 - UPPER, lower[eye], held[1][eye])),
    ];
    if let Expression::Own(muscles) = expression {
        // In a blink the upper lid comes all the way down to the lower one.
        for (eye, name) in ["eyes_closed_r", "eyes_closed_l"].into_iter().enumerate() {
            let closed = (2.0 * muscles.get(name) - 1.0).clamp(0.0, 1.0);
            wanted[1][eye] = lerp(wanted[1][eye], 0.45 * open[eye], closed);
            wanted[0][eye] = lerp(wanted[0][eye], -wanted[1][eye] - 0.1, closed);
        }
    }
    for _ in 0..4 {
        let now = lids(&measure(positions), heights);
        let [upper, lower] = [0, 1].map(|lid| [0, 1].map(|eye| now[lid][eye] - wanted[lid][eye]));
        drop_lids(upper, landmarks, template, positions);
        move_lower_lids(lower, landmarks, template, positions);
    }

    let own = (0.4 * (corners(&rest) + 2.5)).clamp(-0.9, 0.9);
    // Lips that close afterwards draw their middle up by about as much.
    let closing = 0.5 * (1.0 - expression.opening());
    let wanted = own + closing + 0.7 - 1.2 * years + corners(&now) - corners(&rest);
    let sides = [false, true].map(|left| Side::new(landmarks, left));
    for _ in 0..3 {
        let missing = wanted - corners(&measure(positions));
        for (position, &point) in positions.iter_mut().zip(template) {
            for side in &sides {
                let near = bump(point, side.mouth_corner, millimeters([15.0, 12.0, 20.0]));
                position[1] += missing * near * MM;
            }
        }
    }
}

/// The fold of the upper lids: the skin sinks in along a line above the lashes
/// and rolls over it, so that it casts a shade of its own. The line is that of
/// `lidCrease` in `mesh.frag`.
pub(crate) fn fold_lids(
    lid: &LidCrease,
    landmarks: &[Vec3],
    template: &[Vec3],
    positions: &mut [Vec3],
) {
    if lid.depth <= 0.0 {
        return;
    }
    let sides = [true, false].map(|left| Side::new(landmarks, left));
    for (position, &point) in positions.iter_mut().zip(template) {
        for side in &sides {
            let u = (point[0] * side.sign - 0.01835) / 0.0255;
            let away = (point[1] - 0.305).abs() > 0.018 || point[2] < 0.09;
            if away || !(-0.1..1.3).contains(&u) {
                continue;
            }
            let inside = u.clamp(0.0, 1.0);
            let arch = (inside * (1.0 - inside)).max(1e-5).powf(0.6);
            let edge = 0.2989 + 0.00105 * u + 0.0144 * arch;
            let height = lid.height
                * MM
                * lerp(lid.inner, 1.0, smoothstep(0.0, 0.45, u))
                * lerp(1.0, 0.8, smoothstep(0.6, 1.1, u));
            let along = smoothstep(0.0, 0.22, u) * (1.0 - smoothstep(0.85, 1.2, u));
            // The mesh has a vertex every millimeter or two here.
            let offset = (point[1] - edge - height) / MM;
            let groove = (-(offset / if offset > 0.0 { 1.1 } else { 1.5 }).powi(2)).exp();
            let roll = (-((offset - 2.9) / 1.7).powi(2)).exp();
            let clear = smoothstep(0.4, 1.6, (point[1] - edge) / MM);
            let push = add(
                scale([0.0, 0.05, -0.75], groove * clear),
                scale([0.0, -0.45, 0.4 + 0.5 * lid.hood], roll),
            );
            *position = add(*position, millimeters(scale(push, along * lid.depth)));
        }
    }
}

/// Keep the mouth within `most` times the width of the average one: a wide
/// mouth and an expression that stretches it add up.
pub(crate) fn limit_mouth(
    most: f64,
    own: &[Vec3],
    landmarks: &[Vec3],
    template: &[Vec3],
    positions: &mut [Vec3],
) {
    let width = |points: &[Vec3]| (points[54][0] - points[48][0]).abs();
    let shrink = most * width(landmarks) / width(own).max(1e-6);
    if shrink >= 1.0 {
        return;
    }
    let middle = (own[48][0] + own[54][0]) / 2.0;
    let line = landmarks[62];
    for (position, &[x, y, z]) in positions.iter_mut().zip(template) {
        let near = (1.0 - smoothstep(26.0 * MM, 58.0 * MM, x.abs()))
            * (1.0 - smoothstep(12.0 * MM, 32.0 * MM, (y - line[1]).abs()))
            * smoothstep(-60.0 * MM, -35.0 * MM, z - line[2]);
        position[0] += (position[0] - middle) * (shrink - 1.0) * near;
    }
}

/// Raise the inner and outer halves of the brows (mm); the lids stay.
pub(crate) fn move_brows(
    [inner, outer]: [f64; 2],
    landmarks: &[Vec3],
    template: &[Vec3],
    positions: &mut [Vec3],
) {
    if inner == 0.0 && outer == 0.0 {
        return;
    }
    let sides = [true, false].map(|left| Side::new(landmarks, left));
    let ends = [[22, 25], [21, 18]];
    for (position, &point) in positions.iter_mut().zip(template) {
        let mut rise = 0.0;
        let mut pinch = 0.0;
        for (side, [near, far]) in sides.iter().zip(ends) {
            let clear = smoothstep(-2.0 * MM, 15.0 * MM, point[1] - side.upper_lid[1]);
            let near = bump(point, landmarks[near], millimeters([11.0, 10.0, 24.0])) * clear;
            let far = bump(point, landmarks[far], millimeters([13.0, 10.0, 24.0])) * clear;
            // Between the brows both sides overlap; the skin must not fold.
            let half = smoothstep(-6.0 * MM, 6.0 * MM, side.sign * point[0]);
            let near = near * half;
            rise += inner * near + outer * far;
            // Lowered brows also draw together.
            pinch += side.sign * 0.35 * inner.min(0.0) * near;
        }
        *position = add(*position, millimeters([pinch, rise, 0.0]));
    }
}

/// Move the vertices of a head to the age and build of the player.
pub(crate) fn reshape(
    profile: &Profile,
    template: &[Vec3],
    landmarks: &[Vec3],
    positions: &mut [Vec3],
) {
    let Some(variation) = profile.variation() else {
        return;
    };
    let years = profile.years_since(24.0, 36.0);
    // After 60 nobody is spared, the cheeks sink in and the lips get thinner.
    let late = ((f64::from(profile.age()) - 60.0) / 20.0).clamp(0.0, 1.25);
    let least = 0.3 + 0.45 * late;
    let sag = years * lerp(least, 1.5 + 0.25 * late, variation.amount(Trait::Sagging));
    let bags = sag * 0.8 + variation.amount(Trait::DarkCircles) * 0.35;
    let full = variation.offset(Trait::Fullness);
    let under_chin = 0.55 * sag + full.max(0.0);
    let sex = match profile.presentation() {
        Presentation::Masculine => 1.0,
        Presentation::Feminine => -1.0,
        Presentation::Neutral => 0.0,
    } * profile.maturity();
    let mut neck_width = 1.0 + 0.055 * sex + 0.05 * full.max(0.0);
    if profile.edition >= Edition::Broad {
        // Half the width of the neck, compared with the average one.
        let half = |points: &[Vec3]| {
            let band = template.iter().zip(points);
            band.filter(|(point, _)| (0.15..0.17).contains(&point[1]))
                .fold(0.0, |most, (_, moved)| moved[0].abs().max(most))
        };
        let own = half(positions) / half(template).max(1e-6);
        neck_width *= (0.95 / own.max(0.5)).max(1.0);
    }
    // The girth of the neck grows more than the head (Snyder et al. 1977), the
    // nose gets longer and cheeks lose their fat.
    let child = profile.childhood();
    neck_width *= 1.0 - 0.14 * child.powf(0.75);
    let full = full + 0.35 * child.min(1.2) - 0.22 * late;
    let short_nose = 1.7 * child.min(1.6);
    let neck_z = landmarks[0][2] - 0.004;
    let uneven = Asymmetry::of(profile.seed(), variation.amount(Trait::Asymmetry));

    let sides = [false, true].map(|left| Side::new(landmarks, left));
    let [chin, nose, mouth] = [8, 30, 66].map(|index| landmarks[index]);
    let throat = add(chin, millimeters([0.0, -9.0, -26.0]));
    for (position, &point) in positions.iter_mut().zip(template) {
        let mut moved = [0.0; 3];
        for side in &sides {
            // Both halves meet softly in the middle.
            let own = smoothstep(-6.0 * MM, 6.0 * MM, point[0] * side.sign);
            if own > 0.0 {
                let push = add(
                    add(side.age(point, sag, bags), side.fullness(point, full)),
                    add(uneven.side(side, point), presentation(side, point, sex)),
                );
                moved = add(moved, scale(push, own));
            }
        }
        let throat = bump(point, throat, millimeters([30.0, 15.0, 26.0]));
        moved = add(moved, scale([0.0, -6.5, 1.5], throat * under_chin));
        let tip = bump(point, nose, millimeters([16.0, 18.0, 24.0]));
        let up = uneven.nose[1] - 1.3 * sag + short_nose;
        moved = add(moved, scale([uneven.nose[0], up, 0.0], tip));
        let lips = bump(point, mouth, millimeters([30.0, 16.0, 30.0]));
        let thinner = -0.22 * late * (point[1] - mouth[1]) / MM;
        moved = add(moved, scale([uneven.mouth, thinner, -0.6 * late], lips));
        let chin = bump(point, chin, millimeters([24.0, 20.0, 34.0]));
        moved = add(moved, scale([uneven.chin, 0.0, 0.0], chin));
        *position = add(*position, millimeters(moved));
        let neck = 1.0 - smoothstep(0.135, 0.195, point[1]);
        let width = lerp(1.0, neck_width, neck);
        position[0] *= width;
        position[2] = neck_z + (position[2] - neck_z) * width;
    }
}
