//! Scalp hair grown strand by strand.
//!
//! A few thousand guide strands grow through a combing field with the head,
//! the neck and the shoulders as obstacles; every visible strand interpolates
//! its three nearest guides and adds its own variation.

mod collision;
mod cords;
mod groom;
mod scalp;
mod structures;

use std::f64::consts::TAU;

pub use collision::HEAD_CENTER;
use collision::{CLEARANCE, HeadMap, NECK_AXIS, NeckField, ShoulderField, atan2, reach};
pub use groom::Parting;
pub(crate) use groom::Tie;
use groom::{Comb, GROOMS, Groom, Shape};
use scalp::{Growth, Root};
pub(crate) use scalp::{Scalp, ScalpFields, spaced};
use structures::BraidRow;

use crate::accessories::Cover;
use crate::appearance::{HairPattern, HairStyle};
use crate::facial_hair::smooth;
use crate::math::{
    Vec3, add, cross, dot, length, lerp, lerp3, normalize_or, scale, smoothstep, sub, wide,
};
use crate::mesh::{
    Detail, REDUCED_FRACTION, StrandBuilder, StrandLook, StrandMesh, Taper, surface_point,
};
use crate::outfit::{Bun, Bust};
use crate::random::{RandomStream, hash_unit, value_noise};

/// Finer strands around each one in large pictures of new faces.
const FINER: usize = 2;

const KIND_SCALP: u8 = 0;
const KIND_FLYAWAY: u8 = 1;
const KIND_BABY: u8 = 2;
const KIND_BRAID: u8 = 3;
const KIND_BUN: u8 = 4;
/// Depth of the ear axis (m).
const EAR_Z: f64 = 0.017451;

/// Middle of the crown where men lose hair, on the average head.
const BARE: Vec3 = [0.0, 0.392, -0.034];

/// Millimeters of the scalp field that the hairline is shifted by.
fn threshold(style: &HairStyle, front_weight: f64, back_weight: f64) -> f64 {
    style.hairline * front_weight + style.back * back_weight
}

impl HairStyle {
    /// Personal shape of the hairline: millimeters that it moves back at a
    /// place of the average head. The shader paints the scalp the same way.
    fn hairline_shape(&self, [x, y, z]: Vec3) -> f64 {
        let forehead = smoothstep(0.02, 0.06, z) * smoothstep(0.30, 0.33, y);
        let temple = (-((x.abs() - 0.045) / 0.017).powi(2)).exp();
        let middle = (-(x / 0.012).powi(2)).exp();
        (self.recession * temple - self.peak * middle) * forehead
    }

    /// Strength of [`Self::hairline_shape`] at the temples and in the middle,
    /// and how far down the sideburns come (mm on the average head).
    pub fn hairline_personality(&self) -> [f64; 3] {
        [self.recession, self.peak, self.sideburn]
    }

    fn threshold_at(&self, front: f64) -> f64 {
        threshold(
            self,
            smoothstep(0.15, 0.85, front),
            smoothstep(0.05, 0.75, -front),
        )
    }

    /// Thickness (mm) of the hair volume.
    fn thickness_mm(&self, scalp_mm: f64, front: f64) -> f64 {
        let above = scalp_mm - self.threshold_at(front);
        if above <= 0.0 {
            return 0.0;
        }
        let volume = self.thickness + self.top * smoothstep(18.0, 60.0, above);
        let sides = 1.0 - smoothstep(0.15, 0.85, front);
        let fade = 1.0 - self.fade * sides * (1.0 - smoothstep(8.0, 38.0, above));
        // Real hair lies flat where it starts.
        let ramp = if self.varied { 15.0 } else { 6.0 };
        volume * fade * smoothstep(0.0, ramp, above)
    }

    /// Share of the hair that is left at a place of the average head, 0..1.
    /// The shader thins the painted scalp out the same way.
    pub(super) fn crown(&self, place: Vec3) -> f64 {
        if self.bare_crown <= 0.0 {
            return 1.0;
        }
        let gap = length(sub(place, BARE));
        smoothstep(self.bare_crown - 0.016, self.bare_crown + 0.024, gap)
    }

    /// Thickness (mm) of the hair at a place of this head.
    fn volume_mm(&self, scalp_mm: f64, front: f64, place: Vec3) -> f64 {
        let usual = self.thickness_mm(scalp_mm, front);
        let above = scalp_mm - self.threshold_at(front);
        let shape = GROOMS[self.index].shape;
        if above <= 0.0 || matches!(shape, Shape::Round) {
            return usual;
        }
        let taller = self.volume_scale.clamp(0.8, 1.2);
        match shape {
            Shape::Round => usual,
            Shape::Flat(height) => {
                let [crown, half_width, face, back] = self.extent;
                let offset = sub(place, HEAD_CENTER);
                let radius = length(offset);
                let [x, y, z] = scale(offset, 1.0 / radius);
                let top = (crown + height * taller - HEAD_CENTER[1]) / y.max(0.05);
                // Walls a little outside the head.
                let deep = if z > 0.0 { face } else { back } + 0.004;
                let wall = 1.0 / (x / (half_width + 0.001)).hypot(z / deep).max(1e-6);
                let sides = 1.0 - smoothstep(0.15, 0.85, front);
                let fade = 1.0 - sides * (1.0 - smoothstep(24.0, 46.0, above));
                let flat = (top.min(wall) - radius) * 1000.0 * fade;
                flat.min(2.0 + 1.5 * above).max(usual * 0.6)
            }
            Shape::Strip(half_width, height) => {
                let strip = 1.0 - smoothstep(half_width * 0.75, half_width * 1.35, place[0].abs());
                let lower = 1.0 - 0.45 * smoothstep(0.0, 0.9, -front);
                let tall = height * taller * 1000.0 * strip * lower;
                usual.min(2.5).max(tall * smoothstep(0.0, 16.0, above))
            }
        }
    }

    /// Distance (mm) from the skin to the solid envelope that stands in for
    /// the hair in soft shadows.
    pub(crate) fn envelope_mm(&self, scalp_mm: f64, front: f64, [x, y, z]: Vec3) -> f64 {
        let place = [x, y, z];
        let base = self.volume_mm(scalp_mm, front, place);
        if base <= 0.0 {
            return 0.0;
        }
        match self.pattern {
            HairPattern::SidePart => {
                let above = scalp_mm - self.threshold_at(front);
                let crown = smoothstep(16.0, 58.0, above);
                let part_x = 0.026 + z * 0.045;
                let swept = 1.0 - smoothstep(part_x - 0.004, part_x + 0.008, x);
                let part = 1.0 - (-((x - part_x) / 0.007).powi(2)).exp();
                let crest = (-((x + 0.018) / 0.055).powi(2)).exp();
                let facing = 0.35 + 0.65 * smoothstep(-0.4, 0.65, front);
                (2.5 + crown * (4.0 + 25.0 * swept * crest) * facing)
                    * (0.42 + 0.58 * part)
                    * smoothstep(0.0, 6.0, above)
            }
            HairPattern::CenterPart => {
                let groove = 0.38 + 0.62 * smoothstep(0.001, 0.013, x.abs());
                base * groove * (0.9 + 0.25 * smoothstep(-0.2, 0.8, front))
            }
            HairPattern::Curly => {
                let wave = (x * 420.0 + z * 120.0).sin() * (y * 350.0 - z * 230.0).sin();
                base * (1.0 + 0.2 * wave)
            }
            HairPattern::Plain | HairPattern::Braids | HairPattern::Bun => {
                let wave = (x * 190.0 + z * 120.0).sin() * (y * 110.0 - z * 230.0).sin();
                base * (1.0 + 0.075 * wave)
            }
        }
    }

    /// Where the hair is tied.
    pub(crate) fn tie(&self) -> Option<Tie> {
        GROOMS[self.index].tie
    }

    /// Whether some of it hangs from a tie.
    pub fn is_tied(&self) -> bool {
        GROOMS[self.index].tail.is_some()
    }

    /// Radius (m) of the part of the crown without hair.
    pub fn bare_crown(&self) -> f64 {
        self.bare_crown
    }

    /// Softness of the painted hairline (1 is the default).
    pub fn hairline_softness(&self) -> f64 {
        Groom::of(self).hairline_softness
    }

    /// Root density painted on the scalp under the strands.
    pub fn scalp_tint(&self) -> f64 {
        GROOMS[self.index].scalp_tint
    }

    /// Whether it hangs loose over the ears.
    pub(crate) fn covers_ears(&self) -> bool {
        let groom = &GROOMS[self.index];
        let loose = groom.tail.is_none() && groom.bun.is_none();
        let loose = loose && groom.cords.is_none() && groom.braids.is_none();
        self.varied && loose && groom.length[2] > 100.0
    }

    /// Half-width (m) of the strip that is left between clipped sides, or 0.
    pub fn strip(&self) -> f64 {
        match GROOMS[self.index].shape {
            Shape::Strip(half_width, _) if self.varied => half_width,
            _ => 0.0,
        }
    }
}

/// Parting line on the average head: `x = x0 + slope * z`.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub kind: Parting,
    pub x0: f64,
    pub slope: f64,
}

/// Head being styled.
pub(crate) struct Head<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub bust: &'a Bust,
    /// The tie, or the one on the right and the one on the left.
    pub knots: [Option<Bun>; 2],
    pub cover: Option<&'a Cover>,
    /// Height (m) of the highest eyebrow landmark.
    pub brow_top: f64,
}

fn front_at(x: f64, z: f64) -> f64 {
    let dz = z - EAR_Z;
    let length = (x * x + dz * dz).sqrt();
    if length > 1e-9 { dz / length } else { 0.0 }
}

struct Guide {
    points: Vec<[f32; 3]>,
    /// Height above the head and distance from its center, per point.
    heights: Vec<f32>,
    radii: Vec<f32>,
    length: f64,
    /// Length at which the guide meets the face, an ear or the bun.
    cut: f64,
    direction: Vec3,
    radius: f64,
    side: f64,
    /// Whether it goes to a tie, or to which of two.
    group: u8,
    /// Whether it stays behind the ear.
    behind: bool,
}

struct Stylist<'a> {
    growth: &'a Growth,
    style: &'a HairStyle,
    groom: &'a Groom,
    head: &'a Head<'a>,
    map: HeadMap<'a>,
    /// With the ears, and without them for the hair behind them.
    neck: Option<[NeckField; 2]>,
    shoulders: Option<ShoulderField>,
    seed: u32,
    salt: u32,
    whorl: Vec3,
    part_shift: f64,
    rows: Vec<BraidRow>,
    /// Split every strand into finer ones.
    fine: bool,
}

/// How many haircuts there are, and where one is tied.
pub(crate) fn count() -> usize {
    GROOMS.len()
}

pub(crate) fn tie(cut: usize) -> Option<Tie> {
    GROOMS[cut].tie
}

/// Asset id of a haircut from the catalog or from the later ones.
fn cut_name(index: usize) -> &'static str {
    let first = crate::Feature::Hair.assets();
    let later = &crate::Extra::Cut.names()[1..];
    first.iter().chain(later).nth(index).expect("a haircut")
}

/// Grow the scalp hair of one head.
pub(crate) fn grow(
    scalp: &Scalp,
    style: &HairStyle,
    head: &Head,
    seed: u32,
    detail: Detail,
) -> (StrandMesh, Part) {
    let groom = &Groom::of(style);
    let salt = crate::random::hash_seed(cut_name(style.index));
    let stylist = Stylist::new(
        scalp,
        style,
        groom,
        head,
        seed,
        salt,
        detail == Detail::Reduced,
    );
    let reduced = (groom.count as f64 * REDUCED_FRACTION).round() as usize;
    let wanted = if detail == Detail::Reduced {
        reduced
    } else {
        groom.count
    };
    let growth = scalp.growth(style.varied);
    let accepted: Vec<usize> = (0..growth.roots.len())
        .filter(|&slot| {
            let density = stylist.density(&growth.roots[slot]);
            density > 0.0 && hash_unit(seed, slot as u32, salt) < density
        })
        .take(wanted)
        .collect();

    let mut guides: Vec<Option<Guide>> = growth.guides.iter().map(|_| None).collect();
    let mut strands = StrandBuilder::default();
    strands.cover = head.cover;
    for (order, &slot) in accepted.iter().enumerate() {
        for (guide, _) in growth.roots[slot].guides {
            guides[guide].get_or_insert_with(|| stylist.grow_guide(guide));
        }
        stylist.add_strand(&mut strands, &guides, slot, order < reduced, None);
    }
    if stylist.fine && groom.cords.is_none() && groom.braids.is_none() {
        // Few hairs lie over the roots next to a parting or the forehead, and
        // the scalp would show: more of them grow there, as far as others hide
        // where they end.
        let mut taken = vec![false; growth.roots.len()];
        accepted.iter().for_each(|&slot| taken[slot] = true);
        for (slot, root) in growth.roots.iter().enumerate() {
            let draw = |salt: u32| hash_unit(seed, slot as u32, salt);
            let more = stylist.density(root) * stylist.open(root);
            if taken[slot] || draw(salt ^ 0x27d4_eb2f) >= more {
                continue;
            }
            for (guide, _) in root.guides {
                guides[guide].get_or_insert_with(|| stylist.grow_guide(guide));
            }
            let short = lerp(0.016, 0.036, draw(salt ^ 0x1656_67b1));
            stylist.add_strand(&mut strands, &guides, slot, false, Some(short));
        }
    }
    if let Some(cords) = &groom.cords {
        stylist.cords(&mut strands, cords, detail);
    }
    if let Some(tail) = &groom.tail {
        stylist.tails(&mut strands, tail, detail);
    }
    if let (Some(wrap), Some(bun)) = (&groom.bun, &head.knots[0]) {
        stylist.wrap_bun(&mut strands, wrap, bun, detail);
    }
    if let Some(braids) = &groom.braids {
        stylist.braid(&mut strands, braids, detail);
        if style.varied && detail == Detail::Full {
            stylist.pull_to_rows(&mut strands, 0.5);
        }
    }
    if style.varied && detail == Detail::Full {
        stylist.soften_hairline(&mut strands);
    }
    // Tips fade over about 8 mm: a fixed fraction would thin out long hair.
    let longest = groom.length.iter().copied().fold(0.0, f64::max);
    let tip_fade = 1.0 - (8.0 / longest).clamp(0.04, 0.2);
    (
        strands.finish(tip_fade, 0.12 + 0.1 * style.texture),
        stylist.part(),
    )
}

impl<'a> Stylist<'a> {
    fn new(
        scalp: &'a Scalp,
        style: &'a HairStyle,
        groom: &'a Groom,
        head: &'a Head<'a>,
        seed: u32,
        salt: u32,
        reduced: bool,
    ) -> Self {
        let longest = groom.length.iter().copied().fold(0.0, f64::max);
        let jitter = |index| hash_unit(seed, index, salt ^ 0x51_ed27) - 0.5;
        let volume = |[x, y, z]: Vec3| {
            // Height above the average hairline, by azimuth around the ears.
            let azimuth = atan2(x, z - EAR_Z).abs();
            let knots = &scalp.hairline;
            let height = match knots.iter().position(|knot| azimuth <= knot[0]) {
                None => knots[knots.len() - 1][1],
                Some(next) => {
                    let ([a0, h0], [a1, h1]) = (knots[next.max(1) - 1], knots[next.max(1)]);
                    lerp(h0, h1, (azimuth - a0) / (a1 - a0))
                }
            };
            let scalp_mm = (y - height) * 1000.0;
            let place = [x, y, z];
            style.volume_mm(scalp_mm, front_at(x, z), place) * groom.volume_scale / 1000.0
        };
        let falls = groom.gravity > 0.0 || groom.tail.is_some();
        Self {
            map: HeadMap::new(
                &scalp.map,
                head.positions,
                head.normals,
                [groom.hang > 0.0, style.varied],
                volume,
            ),
            neck: falls.then(|| {
                [&scalp.neck, &scalp.bare_neck].map(|neck| NeckField::new(head.positions, neck))
            }),
            shoulders: falls
                .then(|| ShoulderField::new(head.bust, head.positions, &scalp.shoulders)),
            whorl: [
                0.012 + jitter(1) * 0.012,
                0.392 + jitter(2) * 0.008,
                -0.036 + jitter(3) * 0.012,
            ],
            part_shift: jitter(4) * 0.004,
            rows: groom
                .braids
                .as_ref()
                .map_or_else(Vec::new, |braids| BraidRow::layout(braids, seed, salt)),
            fine: style.varied && !reduced && longest > 12.0,
            growth: scalp.growth(style.varied),
            style,
            groom,
            head,
            seed,
            salt,
        }
    }

    fn part(&self) -> Part {
        let kind = self.groom.part;
        let (x0, slope) = match kind {
            Parting::None => (0.0, 0.0),
            Parting::Side => (0.026 + self.part_shift, 0.045),
            Parting::Center => (self.part_shift * 0.5, 0.0),
            Parting::Natural => (0.006 + self.part_shift, 0.0),
        };
        Part { kind, x0, slope }
    }

    /// Signed distance (m) from the parting line.
    fn part_offset(&self, x: f64, z: f64) -> f64 {
        let part = self.part();
        // Drawn with a comb held by hand; the shader bends the scalp alike.
        let bend = if self.style.varied {
            let phase = part.x0 * 9000.0;
            0.000_6 * (z * 85.0 + phase).sin() + 0.000_15 * (z * 260.0 + 1.7 * phase).sin()
        } else {
            0.0
        };
        match part.kind {
            Parting::None => x - self.part_shift * 0.5,
            _ => x - part.x0 - part.slope * z - bend,
        }
    }

    /// Influence of the parting: behind the crown hair falls naturally.
    fn part_weight(&self, y: f64, z: f64) -> f64 {
        if self.groom.part == Parting::None {
            return 0.0;
        }
        smoothstep(0.325, 0.36, y) * smoothstep(-0.05, -0.012, z)
    }

    /// Distance (m) of a root to its parting.
    fn part_distance(&self, [x, _, z]: Vec3) -> f64 {
        if self.groom.part == Parting::None {
            return f64::INFINITY;
        }
        self.part_offset(x, z).abs()
    }

    fn side(&self, [x, _, z]: Vec3) -> f64 {
        if self.part_offset(x, z) < 0.0 {
            -1.0
        } else {
            1.0
        }
    }

    /// Height (mm) of a root above the hairline of this style.
    fn above(&self, root: &Root) -> f64 {
        let region = &root.region;
        let above = root.scalp
            - threshold(self.style, region.hairline_front, region.hairline_back)
            - self.style.hairline_shape(root.position);
        if self.style.varied {
            // Without a seam where the two meet.
            let ear = scalp::beside_ear(root.position, self.style.sideburn);
            let near = (1.0 - (above - ear).abs() / 24.0).max(0.0);
            above.max(ear) + 6.0 * near * near
        } else {
            above
        }
    }

    /// Whether the hair of a root stays behind the ear.
    fn behind_ear(&self, root: &Root) -> bool {
        let [_, y, z] = root.position;
        self.style.varied && (-0.040..0.014).contains(&z) && (0.230..0.303).contains(&y)
    }

    /// Length (mm) of the cut at a root.
    fn length(&self, root: &Root) -> f64 {
        self.cut_length(root, self.groom.length)
    }

    fn cut_length(&self, root: &Root, lengths: [f64; 5]) -> f64 {
        let [top, fringe, side, back, nape] = lengths;
        let region = &root.region;
        let mut length = lerp(side, back, region.back);
        length = lerp(length, nape, region.nape);
        length = lerp(length, top, region.top);
        length = lerp(length, fringe, region.fringe);
        if let Shape::Strip(half_width, _) = self.groom.shape {
            let x = root.position[0].abs();
            length = lerp(
                length,
                side,
                smoothstep(half_width * 0.8, half_width * 1.2, x),
            );
        }
        if let Some(hem) = self.groom.hem {
            let lowest = root.position[1] - hem;
            length = length.min((lowest * 1000.0).max(side * 0.3));
        }
        let mut low = 1.0 - smoothstep(0.0, 40.0, self.above(root));
        if self.style.varied {
            // Fades get short well above the ear.
            low = low.sqrt();
        }
        length
            * lerp(
                1.0,
                self.groom.fade_floor,
                self.style.fade * region.off_front * low,
            )
    }

    /// Chance (0..1) that a root carries a strand.
    fn density(&self, root: &Root) -> f64 {
        let groom = self.groom;
        let [x, y, z] = root.position;
        let above = self.above(root);
        let mut edge = above + (root.noise - 0.5) * 3.2;
        if self.style.varied {
            let wander = value_noise(root.position.map(|value| value * 95.0), self.seed);
            edge += (wander - 0.5) * 6.0;
        }
        let soft = groom.hairline_softness;
        if edge <= -2.5 * soft {
            return 0.0;
        }
        let mut density = smoothstep(-2.5 * soft, 4.5 * soft, edge);
        // A few fine hairs are left on a bare crown.
        density *= lerp(0.03, 1.0, self.crown(root.position));
        let low = 1.0 - smoothstep(0.0, 45.0, above);
        // Clippers leave all hairs, but short: only the classic ones thin out.
        let fewer = if self.style.varied { 0.20 } else { 0.82 };
        density *= 1.0 - fewer * self.style.fade * root.region.off_front * low;
        // Bare line along the parting.
        let mut gap = self.part_distance(root.position);
        if self.style.varied {
            // Never a ruled line: it wanders, and roots grow on it.
            let wander = value_noise(root.position.map(|value| value * 240.0), self.seed ^ 7);
            gap += 0.001_2 * smoothstep(0.20, 0.65, wander);
        }
        match groom.part {
            Parting::None => {}
            Parting::Side => {
                let weight = smoothstep(-0.03, 0.0, z) * smoothstep(0.33, 0.36, y);
                density *= lerp(1.0, smoothstep(0.00035, 0.0013, gap), weight);
            }
            Parting::Center | Parting::Natural => {
                let weight = smoothstep(-0.02, 0.02, z) * smoothstep(0.34, 0.375, y);
                density *= lerp(1.0, smoothstep(0.0003, 0.0012, gap), weight);
            }
        }
        if let Some(braids) = &groom.braids {
            let gap = structures::row_distance(&self.rows, [x, y, z]) / (braids.band_mm / 1000.0);
            density *= lerp(1.0, 0.05, smoothstep(0.6, 1.1, gap));
        }
        density
    }

    /// How much a root is in sight, with no hair from others over it.
    fn open(&self, root: &Root) -> f64 {
        let [_, y, z] = root.position;
        let front = root.region.hairline_front * (1.0 - smoothstep(30.0, 65.0, self.above(root)));
        let part = 1.0 - smoothstep(0.010, 0.030, self.part_distance(root.position));
        front.max(part * self.part_weight(y, z))
    }

    /// Hair that stays bound to its own tie: see [`Guide::group`].
    fn group(&self, root: &Root) -> u8 {
        match self.groom.comb {
            Comb::HalfUp => self.gathered(root.position).into(),
            Comb::Bun if self.head.knots[1].is_some() => (self.side(root.position) > 0.0).into(),
            _ => 0,
        }
    }

    fn crown(&self, place: Vec3) -> f64 {
        self.style.crown(place)
    }

    /// Combing direction at a point for a strand on `side` of the parting.
    fn comb(&self, point: Vec3, side: f64, group: u8) -> Vec3 {
        let [x, y, z] = point;
        let front = front_at(x, z);
        let top = smoothstep(0.345, 0.392, y);
        let fringe = smoothstep(0.3, 0.75, front) * smoothstep(0.328, 0.372, y);
        let back = smoothstep(0.05, 0.65, -front);
        // Natural growth swirls out of the crown whorl.
        let offset = sub(point, self.whorl);
        let distance = length(offset) + 1e-6;
        let [gx, gy, gz] = scale(offset, 1.0 / distance);
        let swirl = (-distance / 0.03).exp() * 0.8;
        let growth = [gx + swirl * gz, gy, gz - swirl * gx];
        let front_top = top.max(fringe);
        match self.groom.comb {
            Comb::Growth => growth,
            Comb::Forward => lerp3(growth, [0.1 * side, -0.25, 1.0], front_top * (1.0 - back)),
            Comb::Quiff => lerp3(growth, [0.0, 0.1 + 0.45 * fringe, -1.0], front_top),
            Comb::SidePart => {
                let k = smoothstep(0.33, 0.37, y)
                    * (1.0 - back * 0.6)
                    * (0.35 + 0.65 * self.part_weight(y, z));
                let target = if side < 0.0 {
                    [-1.0, -0.05, 0.22 - 0.3 * back]
                } else {
                    [1.0, -0.55, -0.25]
                };
                lerp3(growth, target, k)
            }
            Comb::CenterPart => {
                let away = side * lerp(0.25, 1.0, self.part_weight(y, z)) * (1.0 - back);
                lerp3(growth, [away, -0.45, -0.18], smoothstep(0.3, 0.37, y))
            }
            Comb::Tousled => lerp3(growth, [0.85, -0.3, 0.42], front_top * (1.0 - back)),
            Comb::HalfUp if group == 1 => match self.knot(side) {
                Some(knot) => sub(knot.base, point),
                None => [0.0, 0.2, -1.0],
            },
            Comb::Crest => {
                let offset = sub(point, HEAD_CENTER);
                let radial = scale(offset, 1.0 / (length(offset) + 1e-9));
                add(radial, [-x * 9.0, 0.25, 0.12 - 0.3 * back])
            }
            Comb::Long | Comb::LongSide | Comb::HalfUp => {
                let away = side * 0.9 * lerp(0.2, 1.0, self.part_weight(y, z)) * (1.0 - back);
                lerp3(
                    growth,
                    [away, -0.35, -0.55 - 0.25 * back],
                    smoothstep(0.3, 0.37, y),
                )
            }
            Comb::Outward => {
                let offset = sub(point, HEAD_CENTER);
                let radial = scale(offset, 1.0 / (length(offset) + 1e-9));
                add(add(radial, scale(growth, 0.35)), [0.0, -0.12, 0.0])
            }
            Comb::Round => {
                let offset = sub(point, HEAD_CENTER);
                let radial = scale(offset, 1.0 / (length(offset) + 1e-9));
                add(radial, [0.0, 0.35 * smoothstep(0.0, 0.7, front), 0.0])
            }
            Comb::Bun => match self.knot(side) {
                Some(bun) => sub(bun.base, point),
                None => [0.0, 0.2, -1.0],
            },
            Comb::Braid => [-x * 1.5, 0.1, -1.0],
        }
    }

    fn root_frame(&self, root: &Root) -> (Vec3, Vec3) {
        let head = self.head;
        surface_point(
            head.positions,
            head.normals,
            root.corners,
            wide(root.weights),
        )
    }

    /// Grow a guide step by step through the combing field.
    fn grow_guide(&self, index: usize) -> Guide {
        let root = &self.growth.roots[self.growth.guides[index]];
        let length_mm = (self.length(root) * (1.0 + self.groom.jitter) * 1.12).max(1.5);
        self.grow_from(root, index as u32, length_mm)
    }

    /// Grow a strand of a length (mm) from a root through the combing field.
    fn grow_from(&self, root: &Root, index: u32, length_mm: f64) -> Guide {
        let groom = self.groom;
        let random = |salt: u32| hash_unit(self.seed, index, self.salt ^ salt);
        let (origin, normal) = self.root_frame(root);
        let group = self.group(root);
        let steps = ((length_mm / (length_mm / 22.0).max(8.0)).ceil() as usize).clamp(3, 36);
        let total = length_mm / 1000.0;
        let step = total / steps as f64;
        let side = self.side(root.position);

        let combed = self.comb(origin, side, group);
        let tangent = sub(combed, scale(normal, dot(combed, normal)));
        let tangent = if length(tangent) < 1e-9 {
            [0.0, -1.0, 0.0]
        } else {
            scale(tangent, 1.0 / length(tangent))
        };
        // Hair rises around the whorl, so it stays covered, and lies flat at a parting.
        let top = smoothstep(0.34, 0.39, origin[1]);
        let crown = (-length(sub(origin, self.whorl)) / 0.022).exp() * 30.0;
        let near_part = 1.0 - smoothstep(0.002, 0.009, self.part_distance(root.position));
        let lying = match self.style.varied && groom.curl.is_some() {
            true => 0.10,
            false => 0.65,
        };
        let flat = 1.0 - lying * self.part_weight(root.position[1], root.position[2]) * near_part;
        let lift =
            lerp(groom.lift[1], groom.lift[0], top) + crown + (random(0x1b87_3593) - 0.5) * 12.0;
        let (lift_sin, lift_cos) = (lift * flat).to_radians().sin_cos();
        let layer = lerp(groom.layer[0], groom.layer[1], random(0x68e3_1da4));
        let bump = 1.0 + (random(0x5a17_c2e1) - 0.5) * 2.0 * groom.bumps;
        let ramp = (total * 0.35).min(0.012);

        let from_center = sub(origin, HEAD_CENTER);
        let radius = length(from_center);
        let mut guide = Guide {
            points: vec![crate::math::narrow(origin)],
            heights: vec![0.0],
            radii: vec![radius as f32],
            length: total,
            cut: f64::INFINITY,
            direction: scale(from_center, 1.0 / radius),
            radius,
            side,
            group,
            behind: self.behind_ear(root),
        };
        let behind = guide.behind;
        let mut point = origin;
        let mut heading = add(scale(tangent, lift_cos), scale(normal, lift_sin));
        let mut falling = false;
        for k in 1..=steps {
            let s = k as f64 * step;
            let up = normalize_or(sub(point, HEAD_CENTER), [0.0; 3]);
            let mut flow = self.comb(point, side, group);
            if groom.tangent {
                flow = sub(flow, scale(up, dot(flow, up)));
            }
            let flow = normalize_or(flow, [0.0; 3]);
            // Below the widest level hanging hair falls instead of hugging the jaw.
            falling |= groom.gravity > 0.0 && up[1] < -0.02 && s > 0.02;
            let follow =
                groom.follow * smoothstep(0.0, 0.006, s) * if falling { 0.35 } else { 1.0 };
            heading = lerp3(heading, flow, follow);
            if falling && !behind && groom.hem.is_some() {
                // Hair behind the ears spreads to the front, so that the sides
                // and the back hang as one curtain.
                let (x, z) = (point[0] - NECK_AXIS[0], point[2] - NECK_AXIS[1]);
                let azimuth = atan2(x, z);
                let behind = smoothstep(1.55, 1.95, azimuth.abs())
                    * (1.0 - smoothstep(2.3, 2.9, azimuth.abs()));
                let forward = [-z * azimuth.signum(), 0.0, x * azimuth.signum()];
                let forward = normalize_or(forward, [0.0; 3]);
                heading = sub(heading, scale(forward, 0.3 * behind));
            }
            heading[1] -= groom.gravity
                * if falling {
                    0.55
                } else {
                    0.12 * smoothstep(0.04, 0.12, s)
                };
            heading = normalize_or(heading, [0.0; 3]);
            let previous = point;
            point = add(point, scale(heading, step));

            // Stay at this strand's layer of the hair volume.
            let offset = sub(point, HEAD_CENTER);
            let r = length(offset);
            let lookup = self.map.lookup(offset);
            let surface = self.map.radius(&lookup, reach(s), behind);
            let mut volume = self.map.volume(&lookup) * bump;
            if self.style.varied && !falling {
                // From a parting it gets its volume little by little, instead
                // of in a hump on each side.
                let near = self.part_weight(point[1], point[2]);
                let wide = match groom.part {
                    // A dome of curls, not a hill on each side.
                    _ if groom.curl.is_some() => 0.115,
                    Parting::Center => 0.085,
                    _ => 0.046,
                };
                let away = smoothstep(-0.004, wide, self.part_distance(point));
                volume *= lerp(1.0, lerp(0.30, 1.0, away), near);
                if groom.curl.is_some() && groom.gravity > 0.3 {
                    // Its own weight presses long curls down on the head: they
                    // are widest beside the ears, without corners on top.
                    let corner =
                        smoothstep(0.25, 0.75, up[1]) * smoothstep(0.10, 0.50, up[0].abs());
                    volume *= 1.0 - 0.42 * corner;
                }
                // Combed to the sides it lies down on them by its own weight,
                // most of all where the shorter part of it goes.
                if groom.comb == Comb::SidePart {
                    let (all, most) = if side > 0.0 {
                        (0.72, 0.55)
                    } else {
                        (1.0, 0.48)
                    };
                    volume *= all * (1.0 - most * smoothstep(0.30, 0.78, up[0].abs()));
                }
            }
            let lowest = CLEARANCE + layer * volume * smoothstep(0.0, ramp, s);
            let highest = CLEARANCE + volume * 1.08 + 0.0015;
            let mut height = r - surface;
            if height < lowest {
                height = lowest;
            } else if !falling && height > highest {
                height = lerp(height, highest, 0.7);
            }
            point = add(HEAD_CENTER, scale(offset, (surface + height) / r));
            if let Some(neck) = &self.neck {
                neck[usize::from(behind)].keep_outside(&mut point, 0.0015);
            }
            let mut resting = None;
            if let Some(shoulders) = &self.shoulders
                && point[1] < 0.24
            {
                let top = shoulders.height(point[0], point[2]);
                if top > 0.0 && point[1] < top + 0.003 {
                    point[1] = top + 0.003;
                    resting = Some(shoulders);
                }
            }
            heading = normalize_or(sub(point, previous), [0.0; 3]);
            if let Some(shoulders) = resting {
                heading = slide(shoulders, point, heading);
            }
            guide.points.push(crate::math::narrow(point));
            guide.heights.push(height as f32);
            guide.radii.push(length(sub(point, HEAD_CENTER)) as f32);
            if guide.cut == f64::INFINITY {
                let in_face =
                    point[1] < self.head.brow_top + 0.005 && front_at(point[0], point[2]) > 0.6;
                let tied = groom.comb == Comb::Bun || group == 1;
                let in_bun = tied
                    && self
                        .knot(side)
                        .is_some_and(|bun| length(sub(point, bun.center)) < bun.radius * 0.92);
                // Short cuts are trimmed around the ears.
                let on_ear = groom.hang <= 0.0
                    && s > 0.004
                    && self.map.over_ear(offset)
                    && (!behind
                        || length(sub(point, HEAD_CENTER))
                            > self.map.radius(&lookup, 0.0, false) - 0.004);
                if in_face && groom.blunt {
                    // Cut where it meets the line, not at the last step.
                    let fell = (previous[1] - point[1]).max(1e-6);
                    let over = (previous[1] - self.head.brow_top - 0.005) / fell;
                    guide.cut = (s - step * (1.0 - over.clamp(0.0, 1.0))).max(step);
                } else if in_face {
                    guide.cut = (s - step).max(step);
                } else if in_bun {
                    guide.cut = s;
                } else if on_ear {
                    guide.cut = (s - step).max(step);
                }
            }
        }
        guide
    }

    /// A band of short, fine hairs in front of the hairline, denser on one
    /// side than on the other.
    fn soften_hairline(&self, strands: &mut StrandBuilder) {
        const STEPS: usize = 4;
        let salt = self.salt ^ 0x5bd1_e995;
        for (slot, root) in self.growth.roots.iter().enumerate() {
            let front = root.region.hairline_front;
            let above = self.above(root);
            if front < 0.05 || !(-7.0..5.0).contains(&above) {
                continue;
            }
            let [draw, long, turn, bend, width, shade]: [f64; 6] = {
                let mut random = RandomStream::new(self.seed, slot as u32, salt);
                std::array::from_fn(|_| random.next())
            };
            let patch = value_noise(root.position.map(|value| value * 60.0), self.seed ^ 11);
            let band = smoothstep(-7.0, -0.5, above) * (1.0 - 0.6 * smoothstep(1.0, 5.0, above));
            let share = if self.groom.part == Parting::None {
                0.7
            } else {
                1.0
            };
            if draw > share * front * band * smoothstep(0.2, 0.75, patch) {
                continue;
            }
            let (origin, normal) = self.root_frame(root);
            let flat = |v: Vec3| normalize_or(sub(v, scale(normal, dot(v, normal))), [0.0; 3]);
            // Half with the comb, half as they grow: up and to the sides.
            let combed = flat(self.comb(origin, self.side(root.position), self.group(root)));
            let own = flat([origin[0] * 6.0, 1.0, 0.0]);
            let mut heading = flat(add(combed, own));
            let sideways = cross(normal, heading);
            heading = flat(add(heading, scale(sideways, (turn - 0.5) * 1.8)));
            let sideways = cross(normal, heading);
            let total = lerp(0.004, 0.008, long) * lerp(0.7, 1.0, band);
            let curve = (bend - 0.5) * 0.9;
            let points: [Vec3; STEPS + 1] = std::array::from_fn(|p| {
                let u = p as f64 / STEPS as f64;
                let s = u * total;
                let mut point = add(
                    origin,
                    add(
                        add(scale(heading, s), scale(sideways, s * u * curve)),
                        scale(normal, 0.0002 + s * 0.12),
                    ),
                );
                if p > 0 {
                    self.map.keep_outside(&mut point, reach(s), 0.000_15, false);
                }
                point
            });
            let look = StrandLook {
                root: root.vertex(),
                random: shade,
                kind: KIND_BABY,
                half_width: 0.000_017 * (0.8 + 0.5 * width),
                taper: Taper::Quadratic(0.8),
                shade: [0.8, 1.0],
            };
            strands.add(false, &points, look, None);
        }
    }

    /// Interpolate one strand from the guides around its root.
    fn add_strand(
        &self,
        strands: &mut StrandBuilder,
        guides: &[Option<Guide>],
        slot: usize,
        reduced: bool,
        // Length (m) that it is seen for.
        short: Option<f64>,
    ) {
        let groom = self.groom;
        let root = &self.growth.roots[slot];
        let segments = match short {
            Some(_) => groom.segments.min(5),
            None => groom.segments,
        };
        let (origin, _) = self.root_frame(root);
        let mut random = RandomStream::new(self.seed, slot as u32, self.salt);
        let [
            baby_draw,
            flyaway_draw,
            length_draw,
            baby_length,
            cut_draw,
            clump_draw,
            frizz_draw,
            a1,
            a2,
            b1,
            b2,
            curl_radius,
            curl_phase,
            layer_draw,
            width_draw,
            shade_draw,
        ]: [f64; 16] = std::array::from_fn(|_| random.next());

        // Finer, shorter hairs soften the hairline.
        let hairline = 1.0 - smoothstep(0.5, 6.0 * groom.hairline_softness, self.above(root));
        let share = if self.style.varied && groom.part != Parting::None {
            // Single long hairs would draw lines across the forehead.
            (1.7 * hairline).min(1.0)
        } else {
            groom.baby * hairline
        };
        let baby = hairline > 0.35 && baby_draw < share;
        // Strays rooted next to the face would hang across it.
        let by_face = self.style.varied && self.above(root) < 14.0;
        let flyaway = !baby && !by_face && flyaway_draw < groom.flyaway;
        let hang = if baby || flyaway { 0.0 } else { groom.hang };
        let mut wanted =
            self.length(root) / 1000.0 * (1.0 + (length_draw - 0.5) * 2.0 * groom.jitter);
        wanted *= if baby {
            lerp(0.25, 0.6, baby_length)
        } else {
            lerp(1.0, 0.72, hairline)
        };

        // A few strands cross the parting, so it is never a ruled line.
        let parted = self.part_weight(root.position[1], root.position[2]) > 0.25;
        let crossed = parted
            // Near the forehead they would fall across the face.
            && !(self.style.varied && self.above(root) < 40.0)
            && self.part_distance(root.position) < if self.style.varied { 0.004 } else { 0.0025 }
            && hash_unit(self.seed, slot as u32, self.salt ^ 0x2c1b_3c6d) < 0.18;
        let side = self.side(root.position) * if crossed { -1.0 } else { 1.0 };

        if baby && self.style.varied {
            // Wisps that escape the comb.
            wanted = wanted.min(lerp(0.004, 0.015, baby_length));
        }
        if flyaway && self.style.varied {
            // Long strays would cross the face.
            wanted *= 0.6;
        }

        // Cells of about 12 mm with uneven borders.
        let cell = root.position.map(|value| {
            let border = value_noise(root.position.map(|p| p * 150.0), self.seed ^ 5) - 0.5;
            ((value + 0.004 * border) / 0.012).floor() as i32 as u32
        });
        let cell = cell[0]
            .wrapping_mul(0x9e37_79b1)
            .wrapping_add(cell[1].wrapping_mul(0x85eb_ca77))
            .wrapping_add(cell[2].wrapping_mul(0xc2b2_ae3d));
        let lock = |salt: u32| hash_unit(self.seed, cell, self.salt ^ salt);
        if self.style.varied && hang > 0.0 && groom.curl.is_none() {
            // Every lock ends at its own height, and thins out towards it.
            let thinned = hash_unit(self.seed, slot as u32, self.salt ^ 0x3f84_d5b5);
            wanted *= (1.0 - 0.13 * lock(0x19d6_99a5)) * (1.0 - 0.3 * thinned.powi(3));
        }

        // Around a bare crown hair gets short and fine.
        let kept = self.crown(root.position);
        wanted *= lerp(0.45, 1.0, kept);
        let group = self.group(root);
        let behind = self.behind_ear(root);
        let near = root.guides.map(|(guide, weight)| {
            let guide = guides[guide]
                .as_ref()
                .expect("guides grow before their strands");
            (
                guide,
                weight
                    * if (parted && guide.side != side)
                        || guide.group != group
                        || guide.behind != behind
                    {
                        0.02
                    } else {
                        1.0
                    },
            )
        });
        let mut total: f64 = near.iter().map(|(_, weight)| weight).sum();
        let blended = if near[2].1 / total < 0.25 { 2 } else { 3 };
        if blended == 2 {
            total -= near[2].1;
        }
        let near = &near[..blended];
        let mut cut = f64::INFINITY;
        let mut longest = 0f64;
        for (guide, weight) in near {
            if weight / total > 0.2 {
                cut = cut.min(guide.cut);
                longest = longest.max(guide.length);
            }
        }
        // Strands stopped by the face end at uneven lengths.
        if cut < wanted {
            cut *= if groom.blunt {
                0.955 + 0.045 * cut_draw
            } else {
                0.7 + 0.3 * cut_draw
            };
        }
        let whole = wanted.min(cut).min(longest).max(0.0006);
        let total_length = whole.min(short.unwrap_or(whole));

        let from_center = sub(origin, HEAD_CENTER);
        let root_radius = length(from_center);
        let up = scale(from_center, 1.0 / root_radius);
        let turns: Vec<_> = near
            .iter()
            .map(|(guide, _)| rotation(guide.direction, up))
            .collect();
        let leader = (0..blended).find(|&k| {
            let guide = near[k].0;
            (!parted || guide.side == side) && guide.group == group && guide.behind == behind
        });
        let clump = leader.map_or(0.0, |_| {
            let mut clump = groom.clump * (0.7 + 0.6 * clump_draw) * if baby { 0.2 } else { 1.0 };
            if self.style.varied && self.style.fade > 0.0 {
                // Stubble does not hold together.
                clump *= smoothstep(3.0, 13.0, wanted);
            }
            // Single hairs next to the face stay with their lock.
            if by_face && !baby && groom.hang > 0.0 && groom.curl.is_none() {
                clump.max(0.75)
            } else {
                clump
            }
        });

        let mut points = vec![origin];
        let mut heights = vec![0.0];
        for p in 1..=segments {
            let u = p as f64 / segments as f64;
            let s = u * total_length;
            // Directions and radii blend separately, so diverging guides never
            // average into a chord through the head.
            let (mut direction, mut radius, mut height, mut sum) = ([0.0; 3], 0.0, 0.0, 0.0);
            let mut led = ([0.0; 3], 0.0);
            for (k, (guide, weight)) in near.iter().enumerate() {
                let mut w = weight / total;
                let fade_from = guide.length * 0.8;
                if s > fade_from {
                    w *= 1.0 - 0.97 * smoothstep(fade_from, guide.length, s);
                }
                if k == 0 {
                    w += 1e-9;
                }
                let last = guide.points.len() - 2;
                let along = s / guide.length * (last + 1) as f64;
                let segment = (along as usize).min(last);
                let t = along - segment as f64;
                let place = lerp3(
                    wide(guide.points[segment]),
                    wide(guide.points[segment + 1]),
                    t,
                );
                let q = sub(place, HEAD_CENTER);
                let read = |values: &[f32], t: f64| {
                    lerp(values[segment].into(), values[segment + 1].into(), t)
                };
                let r = read(&guide.radii, t);
                if Some(k) == leader {
                    led = (q, r);
                }
                let turned = turns[k].map(|row| dot(row, q));
                direction = add(direction, scale(turned, w));
                radius += w * r * root_radius / guide.radius;
                height += w * read(&guide.heights, t.min(1.0));
                sum += w;
            }
            radius /= sum;
            let pull = if led.1 > 0.0 {
                clump * (s / whole).powf(groom.clump_power)
            } else {
                0.0
            };
            let keep = scale(direction, (1.0 - pull) / (sum * radius));
            let direction = add(
                keep,
                scale(led.0, if pull > 0.0 { pull / led.1 } else { 0.0 }),
            );
            radius += (led.1 - radius) * pull;
            points.push(add(
                HEAD_CENTER,
                scale(direction, radius / length(direction)),
            ));
            heights.push(height / sum);
        }

        // The strand's own deviation: frizz, curl, wave and layer.
        let kind_scale = if flyaway {
            if self.style.varied { 2.8 } else { 5.0 }
        } else if baby {
            if self.style.varied { 2.2 } else { 0.6 }
        } else {
            1.0
        };
        let frizz = groom.frizz / 1000.0 * kind_scale * (0.5 + frizz_draw);
        let (a1, a2) = ((a1 - 0.5) * 2.0 * frizz, (a2 - 0.5) * 2.0 * frizz);
        let (b1, b2) = ((b1 - 0.5) * 1.2 * frizz, (b2 - 0.5) * 1.2 * frizz);
        let clump_id = root.guides[leader.unwrap_or(0)].0 as u32;
        let shared = |salt: u32| hash_unit(self.seed, clump_id, self.salt ^ salt);
        let curl = groom.curl.map(|[radius, pitch]| {
            let phase = (shared(0x4cf5_ad43) + 0.25 * curl_phase) * TAU;
            if self.style.varied && groom.gravity > 0.3 {
                // No two ringlets are as wide or as tight, and neighbours that
                // turn together would show as rows.
                let own = lock(0x5e21_b4c7);
                let wide = lerp(0.55, 1.5, own) * (0.8 + 0.4 * curl_radius);
                let pitch = pitch / 1000.0 * lerp(0.62, 1.5, 0.6 * own + 0.4 * lock(0x1f83_d9ab));
                let phase = phase + lock(0x6a09_e667) * TAU;
                return (radius / 1000.0 * wide, phase, TAU / pitch);
            }
            let pitch = pitch / 1000.0 * (0.8 + 0.4 * shared(0x94d0_49bb));
            (
                radius / 1000.0 * (0.75 + 0.5 * curl_radius),
                phase,
                TAU / pitch,
            )
        });
        let wave = groom.wave.map(|[amplitude, wavelength]| {
            let wavelength = wavelength / 1000.0 * (0.85 + 0.3 * shared(0x6c8e_9cf5));
            let phase = shared(0x1b56_c4e9) * TAU;
            (
                amplitude / 1000.0 * (0.7 + 0.6 * shared(0x62a9_d9ed)),
                phase,
                TAU / wavelength,
            )
        });
        // Broad waves that neighbouring locks share, but not quite.
        let ripple = (self.style.varied && groom.hang > 0.0 && groom.curl.is_none()).then(|| {
            let place = |scale: f64, salt: u32| {
                value_noise(root.position.map(|value| value * scale), self.seed ^ salt)
            };
            // Every thick lock of wavy hair swings on its own, so that they cross.
            let waviness = self.style.waviness;
            let amplitude = lerp(0.0015, 0.012, waviness) * (0.7 + 0.6 * lock(0x7d1e_44a9));
            let wavelength = lerp(0.14, 0.074, waviness) * (0.85 + 0.3 * lock(0x2be3_90c5));
            let own = lerp(0.1, 0.5, waviness);
            let phase = (1.1 * place(30.0, 3) + own * lock(0x35a1_7c0d)) * TAU;
            (amplitude, phase, TAU / wavelength)
        });
        let volume = self.map.volume(&self.map.lookup(from_center));
        let mut layer = (layer_draw - 0.6) * 0.35 * volume;
        if ripple.is_some() {
            // Some locks lie over others.
            layer += (lock(0x51f0_c86b) - 0.3) * 0.6 * volume * self.style.waviness;
        }
        let margin =
            0.006 + (-layer).max(0.0) + curl.map_or(0.0, |(radius, ..)| radius) + frizz * 1.5;
        // Curls that stand out have air between them, but nobody sees the head
        // through them: they close inside, and only their tips are open.
        let closed = self.style.varied && groom.curl.is_some() && groom.gravity < 0.3;
        let mut boost = vec![0f32; segments + 1];
        for p in 1..=segments {
            let u = p as f64 / segments as f64;
            let s = u * total_length;
            let along = sub(points[(p + 1).min(segments)], points[p - 1]);
            let along = normalize_or(along, [0.0; 3]);
            let sideways = cross(along, sub(points[p], HEAD_CENTER));
            let sideways = normalize_or(sideways, [0.0; 3]);
            let up = cross(sideways, along);
            let (u2, u3) = (u * u, u * u * u);
            let mut across = a1 * u2 + a2 * u3;
            let mut rise = b1 * u2 + b2 * u3 + if flyaway { frizz * 0.5 * u2 } else { 0.0 };
            if let Some((radius, phase, rate)) = curl {
                // The weight below stretches long curls: they close downwards.
                let hung = if self.style.varied && groom.gravity > 0.3 {
                    0.72 + 0.5 * u
                } else {
                    1.0
                };
                let (sin, cos) = (phase + s * rate * hung).sin_cos();
                let ramp = smoothstep(0.0, 0.006, s) * hung;
                across += radius * ramp * cos;
                rise += radius * ramp * sin;
            }
            if let Some((amplitude, phase, rate)) = wave {
                across += amplitude * smoothstep(0.03, 0.09, s) * (phase + s * rate).sin();
            }
            if let Some((amplitude, phase, rate)) = ripple {
                let (sin, cos) = (phase + s * rate).sin_cos();
                let grown = amplitude * smoothstep(0.015, 0.09, s);
                across += grown * sin;
                rise += lerp(0.55, 0.85, self.style.waviness) * grown * cos;
            }
            rise += layer * smoothstep(0.0, 0.012, s);
            let mut point = add(points[p], add(scale(sideways, across), scale(up, rise)));

            let free = point[1];
            let height = heights[p];
            if crossed || height < margin || (free < 0.315 && height < 0.02) {
                self.map
                    .keep_outside(&mut point, reach(s), CLEARANCE, behind);
            }
            if let Some(neck) = &self.neck
                && free < 0.28
            {
                neck[usize::from(behind)].keep_outside(&mut point, 0.001);
            }
            if let Some(shoulders) = &self.shoulders
                && point[1] < 0.24
            {
                let top = shoulders.height(point[0], point[2]);
                if top > 0.0 && point[1] < top + 0.003 {
                    point[1] = top + 0.003;
                    self.map.keep_outside(&mut point, 1.0, CLEARANCE, behind);
                }
            }
            // No painted scalp shows behind hanging hair: widen its strands.
            let off_scalp =
                (1.0 - smoothstep(0.27, 0.3, point[1])).max(smoothstep(0.012, 0.025, height));
            boost[p] = if closed && hang > 0.0 {
                2.6 * smoothstep(0.004, 0.016, s) * (1.0 - smoothstep(0.45, 0.95, u))
            } else {
                hang * off_scalp * smoothstep(0.015, 0.035, s)
            } as f32;
            points[p] = point;
        }
        if self.style.varied && groom.curl.is_none() && (baby || flyaway || hang > 0.0) {
            smooth(&mut points);
            if hang > 0.0 && !behind {
                // Straighter strands cut through the edge of the ears.
                for point in &mut points[1..] {
                    if self.map.over_ear(sub(*point, HEAD_CENTER)) {
                        self.map.keep_outside(point, 1.0, CLEARANCE, false);
                    }
                }
            }
        }
        let width_scale = if baby {
            0.55
        } else if flyaway {
            0.6
        } else {
            lerp(1.0, 0.75, hairline)
        } * lerp(0.6, 1.0, kept);
        // Dyed locks: the shader colors the highest values.
        let shade_draw = match self.style.streaked {
            // The ends of tied hair are in the tail.
            _ if groom.tail.is_some() && (group == 1 || groom.comb == Comb::Bun) => {
                0.7 * shade_draw
            }
            true if lock(0x4a7c_15f3) < 0.34 => 0.72 + 0.28 * shade_draw,
            true => 0.7 * shade_draw,
            false if groom.tail.is_some() => 0.72 + 0.28 * shade_draw,
            false => shade_draw,
        };
        let look = StrandLook {
            root: root.vertex(),
            random: shade_draw,
            kind: if baby {
                KIND_BABY
            } else if flyaway {
                KIND_FLYAWAY
            } else {
                KIND_SCALP
            },
            half_width: groom.width / 1000.0 * (0.8 + 0.4 * width_draw) * width_scale,
            taper: match short {
                Some(_) => Taper::Start(total_length / whole),
                None => Taper::Quadratic(0.82),
            },
            shade: [0.5 + 0.3 * layer_draw, 0.62 + 0.38 * layer_draw],
        };
        let boost = (hang > 0.0).then_some(&boost[..]);
        if !self.fine {
            strands.add(reduced, &points, look, boost);
            return;
        }
        // One lock of real hair: thinner strands that start together, part and
        // cross each other again.
        let thin = StrandLook {
            half_width: look.half_width * 0.62,
            ..look
        };
        strands.add(reduced, &points, thin, boost);
        let reach = (total_length * 0.022).clamp(0.000_35, 0.002_2);
        for _ in 0..FINER {
            let [x, y, turn, random_shade, shorter, width]: [f64; 6] =
                std::array::from_fn(|_| random.next());
            // Of the same dye as the lock.
            let random_shade = match self.style.streaked || groom.tail.is_some() {
                true if shade_draw >= 0.72 => 0.72 + 0.28 * random_shade,
                true => 0.7 * random_shade,
                false => random_shade,
            };
            let (x, y) = ((x - 0.5) * 2.0, (y - 0.5) * 2.0);
            let turn = (turn - 0.5) * 5.0;
            // Whole points: the end of the strand is cut, not squeezed.
            let kept = lerp(0.74, 1.0, shorter);
            let mut own = Vec::with_capacity(segments + 1);
            for p in 0..=segments {
                let u = p as f64 / segments as f64 * kept;
                let at = u * segments as f64;
                let k = (at as usize).min(segments - 1);
                let along = sub(points[k + 1], points[k]);
                let place = add(points[k], scale(along, at - k as f64));
                let out = normalize_or(sub(place, HEAD_CENTER), up);
                let sideways = normalize_or(cross(normalize_or(along, up), out), [1.0, 0.0, 0.0]);
                let (sin, cos) = (turn * u).sin_cos();
                let spread = 0.000_25 + reach * smoothstep(0.0, 0.5, u);
                let (a, b) = (x * cos - y * sin, x * sin + y * cos);
                // Not into the skin.
                let b = if heights[k] < 0.004 { b.abs() * 0.5 } else { b };
                own.push(add(
                    place,
                    add(scale(sideways, a * spread), scale(out, b * spread)),
                ));
            }
            let look = StrandLook {
                random: random_shade,
                half_width: thin.half_width * (0.7 + 0.5 * width),
                ..thin
            };
            strands.add(false, &own, look, boost);
        }
    }
}

/// Heading of hair resting on the shoulders: downhill, to the front or the back.
fn slide(shoulders: &ShoulderField, [x, _, z]: Vec3, heading: Vec3) -> Vec3 {
    let gx = shoulders.height(x + 0.004, z) - shoulders.height(x - 0.004, z);
    let gz = shoulders.height(x, z + 0.004) - shoulders.height(x, z - 0.004);
    let slope = (gx * gx + gz * gz).sqrt();
    let (hx, hz) = if slope > 1e-5 {
        (-gx / slope, -gz / slope)
    } else {
        (0.0, 0.0)
    };
    let outwards = if z < NECK_AXIS[1] { -0.3 } else { 0.3 };
    let heading = [
        lerp(heading[0], hx, 0.25) * 0.3,
        -(slope / 0.008).max(0.4),
        lerp(heading[2], hz, 0.25) * 0.45 + outwards,
    ];
    normalize_or(heading, [0.0; 3])
}

/// Rotation taking the unit vector `a` to `b`, as rows.
fn rotation(a: Vec3, b: Vec3) -> [Vec3; 3] {
    let v = cross(a, b);
    let c = dot(a, b);
    let k = 1.0 / (1.0 + c).max(1e-6);
    let [x, y, z] = v;
    [
        [x * x * k + c, x * y * k - z, x * z * k + y],
        [y * x * k + z, y * y * k + c, y * z * k - x],
        [z * x * k - y, z * y * k + x, z * z * k + c],
    ]
}
