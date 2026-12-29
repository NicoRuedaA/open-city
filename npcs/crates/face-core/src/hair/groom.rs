//! How each catalog hairstyle is cut and combed.

use crate::appearance::HairStyle;
use crate::math::lerp;

/// Direction field that strands follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Comb {
    /// Natural growth from the crown whorl.
    Growth,
    Forward,
    SidePart,
    Tousled,
    CenterPart,
    Outward,
    /// Straight away from the head, and a little up.
    Round,
    Long,
    LongSide,
    Quiff,
    Braid,
    /// Towards the ties.
    Bun,
    /// The upper half towards the tie, the rest down.
    HalfUp,
    /// Up, and towards the middle.
    Crest,
}

/// Outline of hair that does not follow the head.
#[derive(Clone, Copy, Debug)]
pub(super) enum Shape {
    Round,
    /// Height (m) over the crown of a flat top with upright sides.
    Flat(f64),
    /// Half-width and height (m) of a strip along the middle.
    Strip(f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cord {
    Loc,
    /// Two strands around each other.
    Twist,
    /// Three-strand plait.
    Plait,
    /// Three thick strands of tied hair, bound over their loose end.
    Tress,
}

/// Closed locks, each from a parting of its own.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cords {
    pub cord: Cord,
    /// Distance (m) between their roots.
    pub spacing: f64,
    /// As in [`Groom::length`].
    pub length: [f64; 5],
    /// Height (m) where long ones end.
    pub hem: Option<f64>,
    pub half_width_mm: f64,
    pub period_mm: f64,
    /// Hairs in each strand of a cord, and their half-width.
    pub fibers: usize,
    pub fiber_mm: f64,
    /// Width at the end, compared with the start.
    pub end: f64,
}

/// Hair that hangs from a tie.
#[derive(Clone, Copy, Debug)]
pub(super) struct Tail {
    /// Loose strands, or hairs in each strand of a plait.
    pub strands: usize,
    pub length_mm: f64,
    pub half_width_mm: f64,
    pub plaited: bool,
    /// How much it goes up before it falls, and how soon it falls.
    pub rises: f64,
    pub falls: f64,
}

/// Where hair is tied together on the average head: to the side, over the
/// ears and behind them (m).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tie {
    pub place: [f64; 3],
    /// Radius of the core (m).
    pub radius: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parting {
    None,
    Side,
    Center,
    /// Slightly off-center.
    Natural,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Braids {
    pub rows: usize,
    /// Angle that the rows span across the head, and where the middle ones
    /// start above the forehead.
    pub spread: f64,
    pub start: f64,
    pub period_mm: f64,
    pub half_width_mm: f64,
    pub fibers: usize,
    pub tail_mm: f64,
    pub band_mm: f64,
    /// Free ends hang each in a way of its own.
    pub loose: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct BunWrap {
    pub strands: usize,
    pub turns: f64,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Groom {
    pub count: usize,
    pub segments: usize,
    /// Millimeters on top, fringe, sides, back and nape.
    pub length: [f64; 5],
    /// Relative length variation.
    pub jitter: f64,
    /// Root angle (degrees) on top and at the sides.
    pub lift: [f64; 2],
    pub comb: Comb,
    /// How tightly strands follow the comb.
    pub follow: f64,
    pub gravity: f64,
    /// Pull of the tips towards the nearest guide.
    pub clump: f64,
    pub clump_power: f64,
    /// Random deviation at the tip (mm).
    pub frizz: f64,
    /// Fraction of stray strands.
    pub flyaway: f64,
    /// Root half-width (mm).
    pub width: f64,
    /// Range of heights inside the hair volume.
    pub layer: [f64; 2],
    /// Remaining length fraction at the bottom of a fade.
    pub fade_floor: f64,
    /// Radius and pitch (mm).
    pub curl: Option<[f64; 2]>,
    /// Amplitude and wavelength (mm).
    pub wave: Option<[f64; 2]>,
    pub part: Parting,
    /// Painted root density under the strands.
    pub scalp_tint: f64,
    /// Fraction of fine short hairs along the hairline.
    pub baby: f64,
    pub bumps: f64,
    pub volume_scale: f64,
    /// Comb along the scalp rather than off it.
    pub tangent: bool,
    /// Extra strand width where hair hangs free of the scalp.
    pub hang: f64,
    pub hairline_softness: f64,
    /// Height on the average head (m) where hanging hair ends.
    pub hem: Option<f64>,
    pub braids: Option<Braids>,
    pub bun: Option<BunWrap>,
    pub shape: Shape,
    pub cords: Option<Cords>,
    pub tail: Option<Tail>,
    /// A tie, or one on each side.
    pub tie: Option<Tie>,
    /// Hair cut by a straight line over the eyes.
    pub blunt: bool,
}

impl Groom {
    /// The catalog cut with the length and untidiness of one player.
    pub fn of(style: &HairStyle) -> Self {
        let mut groom = GROOMS[style.index];
        let HairStyle {
            length_scale,
            mess,
            varied,
            ..
        } = *style;
        // Braids and buns keep their build.
        if groom.is_loose() {
            let [.., back, nape] = groom.length;
            groom.length = groom.length.map(|length| length * length_scale);
            if varied && groom.curl.is_some() && groom.gravity < 0.3 {
                // Curls stand off the neck: longer ones would stick out there.
                groom.length[3] = back * length_scale.min(1.0) * 0.8;
                groom.length[4] = nape * length_scale.min(1.0) * 0.5;
            }
            if length_scale > 1.0 {
                groom.segments = (groom.segments as f64 * length_scale).round() as usize;
            }
        }
        if varied {
            // Nobody's hair starts at a line.
            // Hair combed along it, away from a parting, must not cross the forehead.
            groom.hairline_softness *= match groom.part {
                Parting::None => 3.8,
                _ => 1.8,
            };
            groom.baby += 0.32;
            let longest = groom.length.iter().copied().fold(0.0, f64::max);
            if groom.is_loose() && longest > 12.0 {
                // Real hair falls in uneven locks, not in one smooth shell.
                groom.jitter += 0.12;
                groom.bumps += 0.16;
                groom.flyaway += 0.012;
                groom.clump = (groom.clump * 1.35).min(0.7);
                groom.frizz *= 1.2;
            }
            if matches!(groom.comb, Comb::Bun | Comb::Quiff) && groom.tail.is_some() {
                groom.count = groom.count * 8 / 5;
            } else if matches!(groom.comb, Comb::Bun | Comb::Quiff) {
                // Hair combed back leaves the hairline in full view.
                groom.count = groom.count * 8 / 5;
                groom.length[3] *= 0.75;
                groom.length[4] *= 0.6;
            }
            if let Some(braids) = &mut groom.braids {
                braids.rows = 14;
                braids.spread = 2.17;
                braids.start = 0.97;
                braids.loose = true;
                braids.fibers = 18;
            }
            if groom.hang > 0.0 && groom.curl.is_none() {
                // Layers instead of one straight cut.
                groom.jitter += 0.06;
                // Hanging hair closes in front of the neck and the collar.
                groom.count = groom.count * 7 / 5;
                groom.frizz *= lerp(1.0, 0.55, style.waviness);
                groom.segments += if style.waviness > 0.35 { 6 } else { 3 };
                groom.clump = groom.clump.max(lerp(0.3, 0.6, style.waviness));
                groom.hang *= 1.12;
                let [_, _, side, _, nape] = groom.length;
                if side > nape {
                    const SIDE_ROOTS: f64 = 0.33;
                    groom.hem = Some(SIDE_ROOTS - side / 1000.0);
                }
            }
        }
        if style.frizz > 0.0 && groom.is_loose() {
            groom.frizz *= 1.0 + 3.0 * style.frizz;
            groom.flyaway += 0.05 * style.frizz;
            groom.clump *= 1.0 - 0.6 * style.frizz;
        }
        if mess > 0.0 {
            // Short stubble cannot be untidy.
            let longest = groom.length.iter().copied().fold(0.0, f64::max);
            let mess = mess * (longest / 20.0).min(1.0);
            groom.frizz *= 1.0 + 1.6 * mess;
            groom.flyaway += 0.035 * mess;
            groom.jitter += 0.22 * mess;
            groom.bumps += 0.3 * mess;
            groom.follow *= 1.0 - 0.3 * mess;
            groom.lift = groom.lift.map(|angle| angle + 12.0 * mess);
        }
        groom
    }

    /// Without braids, cords or ties that hold it.
    fn is_loose(&self) -> bool {
        let tied = self.tie.is_some() && self.comb != Comb::HalfUp;
        self.braids.is_none() && self.cords.is_none() && !tied
    }
}

const BASE: Groom = Groom {
    count: 9000,
    segments: 6,
    length: [40.0, 40.0, 30.0, 30.0, 20.0],
    jitter: 0.22,
    lift: [25.0, 12.0],
    comb: Comb::Growth,
    follow: 0.45,
    gravity: 0.0,
    clump: 0.3,
    clump_power: 1.6,
    frizz: 0.6,
    flyaway: 0.012,
    width: 0.055,
    layer: [0.3, 1.0],
    fade_floor: 0.08,
    curl: None,
    wave: None,
    part: Parting::None,
    scalp_tint: 0.92,
    baby: 0.35,
    bumps: 0.12,
    volume_scale: 1.0,
    tangent: true,
    hang: 0.0,
    hairline_softness: 1.0,
    hem: None,
    braids: None,
    bun: None,
    shape: Shape::Round,
    cords: None,
    tail: None,
    tie: None,
    blunt: false,
};

/// The tie of a bun.
const BUN: Tie = Tie {
    place: [0.0, 0.072, -0.062],
    radius: crate::outfit::BUN_RADIUS,
};

/// One groom per value of [`crate::Feature::Hair`], and then one per value of
/// [`crate::Extra::Cut`].
pub(super) static GROOMS: [Groom; 32] = [
    // Buzz cut
    Groom {
        count: 12600,
        segments: 2,
        length: [3.2, 3.0, 2.4, 2.4, 2.0],
        jitter: 0.3,
        lift: [32.0, 26.0],
        follow: 0.7,
        clump: 0.0,
        frizz: 0.05,
        flyaway: 0.0,
        width: 0.04,
        layer: [0.8, 1.0],
        scalp_tint: 0.55,
        baby: 0.2,
        hairline_softness: 2.4,
        ..BASE
    },
    // Textured crop with fade
    Groom {
        count: 12600,
        segments: 5,
        length: [44.0, 38.0, 13.0, 11.0, 6.0],
        jitter: 0.28,
        lift: [42.0, 14.0],
        comb: Comb::Forward,
        follow: 0.4,
        clump: 0.45,
        clump_power: 1.3,
        frizz: 1.6,
        flyaway: 0.02,
        width: 0.05,
        scalp_tint: 0.9,
        bumps: 0.3,
        ..BASE
    },
    // Caesar crop
    Groom {
        count: 11700,
        segments: 4,
        length: [22.0, 20.0, 15.0, 14.0, 10.0],
        jitter: 0.2,
        lift: [24.0, 16.0],
        comb: Comb::Forward,
        follow: 0.6,
        clump: 0.25,
        frizz: 0.5,
        flyaway: 0.008,
        width: 0.05,
        scalp_tint: 0.9,
        fade_floor: 0.25,
        ..BASE
    },
    // Swept side part with faded sides
    Groom {
        count: 9900,
        segments: 8,
        length: [82.0, 88.0, 11.0, 10.0, 5.0],
        jitter: 0.18,
        lift: [46.0, 14.0],
        comb: Comb::SidePart,
        follow: 0.42,
        clump: 0.42,
        frizz: 1.0,
        part: Parting::Side,
        scalp_tint: 0.9,
        fade_floor: 0.07,
        volume_scale: 0.8,
        ..BASE
    },
    // Tousled medium
    Groom {
        count: 8100,
        segments: 10,
        length: [90.0, 78.0, 62.0, 62.0, 26.0],
        jitter: 0.3,
        lift: [30.0, 14.0],
        comb: Comb::Tousled,
        follow: 0.38,
        gravity: 0.55,
        clump: 0.36,
        frizz: 2.2,
        flyaway: 0.015,
        width: 0.065,
        bumps: 0.2,
        volume_scale: 0.75,
        hang: 1.15,
        ..BASE
    },
    // Center-parted bob
    Groom {
        count: 7600,
        segments: 11,
        length: [135.0, 128.0, 112.0, 104.0, 80.0],
        jitter: 0.12,
        lift: [18.0, 8.0],
        comb: Comb::CenterPart,
        follow: 0.4,
        gravity: 0.7,
        clump: 0.16,
        frizz: 1.0,
        width: 0.07,
        part: Parting::Center,
        volume_scale: 0.42,
        hang: 1.15,
        ..BASE
    },
    // Tight curls
    Groom {
        count: 5400,
        segments: 17,
        length: [64.0, 56.0, 50.0, 54.0, 36.0],
        jitter: 0.25,
        lift: [62.0, 50.0],
        comb: Comb::Outward,
        follow: 0.3,
        gravity: 0.05,
        clump: 0.55,
        clump_power: 1.1,
        frizz: 1.8,
        flyaway: 0.025,
        width: 0.06,
        curl: Some([2.4, 6.5]),
        layer: [0.25, 1.0],
        bumps: 0.25,
        volume_scale: 0.85,
        tangent: false,
        hang: 1.3,
        ..BASE
    },
    // Long straight
    Groom {
        count: 7200,
        segments: 13,
        length: [210.0, 195.0, 205.0, 215.0, 180.0],
        jitter: 0.1,
        lift: [16.0, 6.0],
        comb: Comb::Long,
        gravity: 0.8,
        clump: 0.24,
        frizz: 2.0,
        width: 0.072,
        part: Parting::Natural,
        volume_scale: 0.4,
        hang: 1.15,
        ..BASE
    },
    // Long wavy with side part
    Groom {
        count: 7200,
        segments: 14,
        length: [300.0, 280.0, 295.0, 305.0, 250.0],
        jitter: 0.1,
        lift: [20.0, 6.0],
        comb: Comb::LongSide,
        follow: 0.42,
        gravity: 0.8,
        frizz: 2.4,
        flyaway: 0.014,
        width: 0.072,
        wave: Some([7.0, 105.0]),
        part: Parting::Side,
        volume_scale: 0.5,
        hang: 1.15,
        ..BASE
    },
    // High skin fade with quiff
    Groom {
        count: 9900,
        length: [58.0, 66.0, 7.0, 6.0, 3.0],
        jitter: 0.2,
        lift: [58.0, 14.0],
        comb: Comb::Quiff,
        clump: 0.4,
        frizz: 1.0,
        flyaway: 0.015,
        width: 0.052,
        scalp_tint: 0.88,
        fade_floor: 0.03,
        ..BASE
    },
    // Cornrows with hanging braids
    Groom {
        count: 4700,
        segments: 4,
        length: [20.0, 18.0, 18.0, 18.0, 14.0],
        jitter: 0.25,
        lift: [8.0, 6.0],
        comb: Comb::Braid,
        follow: 0.8,
        clump: 0.2,
        frizz: 0.25,
        flyaway: 0.006,
        width: 0.05,
        scalp_tint: 0.5,
        baby: 0.25,
        braids: Some(Braids {
            rows: 10,
            spread: 1.55,
            start: 1.05,
            period_mm: 9.0,
            half_width_mm: 4.2,
            fibers: 8,
            tail_mm: 125.0,
            band_mm: 4.2,
            loose: false,
        }),
        ..BASE
    },
    // Slicked back into a bun
    Groom {
        count: 6300,
        segments: 9,
        length: [150.0, 165.0, 120.0, 80.0, 70.0],
        jitter: 0.05,
        lift: [10.0, 6.0],
        comb: Comb::Bun,
        follow: 0.75,
        frizz: 0.5,
        flyaway: 0.01,
        width: 0.05,
        layer: [0.35, 1.0],
        scalp_tint: 0.85,
        bun: Some(BunWrap {
            strands: 1200,
            turns: 2.2,
        }),
        tie: Some(BUN),
        ..BASE
    },
    // Afro
    Groom {
        count: 9000,
        segments: 18,
        length: [66.0, 58.0, 54.0, 60.0, 34.0],
        jitter: 0.16,
        lift: [82.0, 78.0],
        comb: Comb::Round,
        follow: 0.35,
        clump: 0.4,
        clump_power: 1.0,
        frizz: 2.2,
        flyaway: 0.03,
        width: 0.062,
        baby: 0.1,
        curl: Some([1.5, 4.2]),
        layer: [0.15, 1.0],
        bumps: 0.12,
        volume_scale: 0.95,
        tangent: false,
        hang: 1.3,
        ..BASE
    },
    // Slicked back, medium length
    Groom {
        count: 9000,
        segments: 10,
        length: [105.0, 118.0, 62.0, 48.0, 20.0],
        jitter: 0.14,
        lift: [20.0, 8.0],
        comb: Comb::Quiff,
        follow: 0.62,
        gravity: 0.4,
        clump: 0.45,
        clump_power: 1.2,
        frizz: 0.8,
        flyaway: 0.012,
        width: 0.058,
        ..BASE
    },
    // Mullet
    Groom {
        count: 8600,
        segments: 11,
        length: [52.0, 40.0, 20.0, 78.0, 118.0],
        jitter: 0.26,
        lift: [36.0, 12.0],
        comb: Comb::Forward,
        follow: 0.38,
        gravity: 0.5,
        clump: 0.42,
        frizz: 1.8,
        flyaway: 0.018,
        width: 0.062,
        bumps: 0.22,
        volume_scale: 0.8,
        fade_floor: 0.35,
        hang: 1.0,
        ..BASE
    },
    // Shoulder-length waves
    Groom {
        count: 7400,
        segments: 15,
        length: [190.0, 175.0, 172.0, 176.0, 140.0],
        jitter: 0.18,
        lift: [24.0, 10.0],
        comb: Comb::CenterPart,
        follow: 0.4,
        gravity: 0.7,
        clump: 0.42,
        clump_power: 1.2,
        frizz: 2.4,
        flyaway: 0.018,
        width: 0.072,
        wave: Some([6.0, 58.0]),
        part: Parting::Center,
        bumps: 0.18,
        volume_scale: 0.55,
        hang: 1.15,
        ..BASE
    },
    // Undercut
    Groom {
        count: 9900,
        segments: 9,
        length: [96.0, 108.0, 3.6, 3.4, 3.0],
        jitter: 0.14,
        lift: [34.0, 16.0],
        comb: Comb::Quiff,
        follow: 0.5,
        clump: 0.42,
        frizz: 0.8,
        width: 0.054,
        fade_floor: 0.7,
        ..BASE
    },
    // Blunt fringe
    Groom {
        count: 8200,
        segments: 13,
        length: [215.0, 170.0, 165.0, 165.0, 120.0],
        jitter: 0.06,
        lift: [14.0, 8.0],
        follow: 0.5,
        gravity: 0.65,
        clump: 0.16,
        frizz: 0.8,
        width: 0.07,
        volume_scale: 0.5,
        hang: 1.15,
        blunt: true,
        ..BASE
    },
    // Curtains
    Groom {
        count: 8600,
        segments: 10,
        length: [118.0, 112.0, 62.0, 44.0, 22.0],
        jitter: 0.16,
        lift: [40.0, 12.0],
        comb: Comb::CenterPart,
        follow: 0.4,
        gravity: 0.5,
        clump: 0.34,
        frizz: 1.3,
        width: 0.064,
        part: Parting::Center,
        volume_scale: 0.7,
        hang: 1.0,
        ..BASE
    },
    // Curls with faded sides
    Groom {
        count: 7600,
        segments: 15,
        length: [52.0, 46.0, 9.0, 8.0, 4.0],
        jitter: 0.24,
        lift: [66.0, 30.0],
        comb: Comb::Outward,
        follow: 0.3,
        clump: 0.6,
        clump_power: 1.0,
        frizz: 1.4,
        flyaway: 0.02,
        width: 0.056,
        curl: Some([2.6, 7.5]),
        layer: [0.2, 1.0],
        fade_floor: 0.06,
        scalp_tint: 0.86,
        bumps: 0.28,
        tangent: false,
        hang: 0.6,
        ..BASE
    },
    // Long curls
    Groom {
        count: 6200,
        segments: 26,
        length: [215.0, 195.0, 200.0, 205.0, 150.0],
        jitter: 0.2,
        lift: [44.0, 28.0],
        comb: Comb::Long,
        follow: 0.32,
        gravity: 0.6,
        clump: 0.62,
        clump_power: 0.9,
        frizz: 2.0,
        flyaway: 0.025,
        width: 0.064,
        curl: Some([5.0, 23.0]),
        part: Parting::Natural,
        layer: [0.2, 1.0],
        bumps: 0.22,
        volume_scale: 0.8,
        hang: 1.25,
        ..BASE
    },
    // Cornrows to the nape
    Groom {
        count: 4700,
        segments: 4,
        length: [20.0, 18.0, 18.0, 18.0, 14.0],
        jitter: 0.25,
        lift: [8.0, 6.0],
        comb: Comb::Braid,
        follow: 0.8,
        clump: 0.2,
        frizz: 0.25,
        flyaway: 0.006,
        width: 0.05,
        scalp_tint: 0.5,
        baby: 0.25,
        braids: Some(Braids {
            rows: 14,
            spread: 2.17,
            start: 0.97,
            period_mm: 9.0,
            half_width_mm: 4.0,
            fibers: 18,
            tail_mm: 11.0,
            band_mm: 4.2,
            loose: true,
        }),
        ..BASE
    },
    // High top with a fade
    Groom {
        count: 12600,
        segments: 17,
        length: [92.0, 84.0, 7.0, 6.0, 3.0],
        jitter: 0.08,
        lift: [84.0, 50.0],
        comb: Comb::Round,
        follow: 0.35,
        clump: 0.35,
        clump_power: 1.0,
        frizz: 1.5,
        flyaway: 0.0,
        width: 0.058,
        baby: 0.1,
        curl: Some([1.3, 4.0]),
        layer: [0.1, 1.0],
        fade_floor: 0.12,
        bumps: 0.02,
        scalp_tint: 0.86,
        tangent: false,
        hang: 0.8,
        shape: Shape::Flat(0.011),
        ..BASE
    },
    // Mohawk
    Groom {
        count: 11000,
        segments: 7,
        length: [62.0, 58.0, 2.6, 58.0, 34.0],
        jitter: 0.14,
        lift: [78.0, 40.0],
        comb: Comb::Crest,
        follow: 0.3,
        clump: 0.5,
        clump_power: 1.0,
        frizz: 1.0,
        width: 0.056,
        layer: [0.35, 1.0],
        fade_floor: 0.6,
        scalp_tint: 0.7,
        tangent: false,
        hang: 0.5,
        shape: Shape::Strip(0.024, 0.044),
        ..BASE
    },
    // Short locs
    Groom {
        cords: Some(Cords {
            cord: Cord::Loc,
            spacing: 0.0108,
            length: [80.0, 62.0, 60.0, 66.0, 46.0],
            hem: None,
            half_width_mm: 3.7,
            period_mm: 24.0,
            fibers: 46,
            fiber_mm: 0.16,
            end: 0.8,
        }),
        lift: [44.0, 18.0],
        gravity: 0.7,
        follow: 0.3,
        layer: [0.35, 1.0],
        ..PARTED
    },
    // Long locs
    Groom {
        comb: Comb::Long,
        part: Parting::Natural,
        cords: Some(Cords {
            cord: Cord::Loc,
            spacing: 0.0122,
            length: [420.0, 420.0, 330.0, 330.0, 200.0],
            hem: Some(0.140),
            half_width_mm: 3.8,
            period_mm: 30.0,
            fibers: 46,
            fiber_mm: 0.17,
            end: 0.75,
        }),
        lift: [26.0, 12.0],
        gravity: 0.75,
        layer: [0.25, 1.0],
        ..PARTED
    },
    // Two-strand twists
    Groom {
        cords: Some(Cords {
            cord: Cord::Twist,
            spacing: 0.0106,
            length: [92.0, 74.0, 68.0, 72.0, 48.0],
            hem: None,
            half_width_mm: 3.5,
            period_mm: 11.0,
            fibers: 20,
            fiber_mm: 0.17,
            end: 0.7,
        }),
        lift: [42.0, 18.0],
        gravity: 0.7,
        follow: 0.3,
        layer: [0.35, 1.0],
        ..PARTED
    },
    // Box braids
    Groom {
        comb: Comb::Long,
        part: Parting::Natural,
        cords: Some(Cords {
            cord: Cord::Plait,
            spacing: 0.0125,
            length: [460.0, 460.0, 360.0, 360.0, 230.0],
            hem: Some(0.115),
            half_width_mm: 3.5,
            period_mm: 12.0,
            fibers: 8,
            fiber_mm: 0.26,
            end: 0.7,
        }),
        lift: [22.0, 10.0],
        gravity: 0.8,
        layer: [0.25, 1.0],
        ..PARTED
    },
    // High ponytail
    Groom {
        length: [130.0, 165.0, 160.0, 190.0, 200.0],
        tail: Some(Tail {
            strands: 6000,
            length_mm: 290.0,
            half_width_mm: 28.0,
            plaited: false,
            rises: 0.5,
            falls: 0.24,
        }),
        tie: Some(Tie {
            place: [0.0, 0.088, -0.058],
            radius: 0.0115,
        }),
        ..TIED
    },
    // Low ponytail
    Groom {
        length: [250.0, 280.0, 200.0, 150.0, 110.0],
        segments: 13,
        tail: Some(Tail {
            strands: 5400,
            length_mm: 230.0,
            half_width_mm: 25.0,
            plaited: false,
            rises: -0.3,
            falls: 0.3,
        }),
        tie: Some(Tie {
            place: [0.0, -0.012, -0.085],
            radius: 0.0115,
        }),
        ..TIED
    },
    // Half up
    Groom {
        count: 7400,
        segments: 13,
        length: [205.0, 210.0, 200.0, 210.0, 175.0],
        jitter: 0.12,
        lift: [14.0, 6.0],
        comb: Comb::HalfUp,
        follow: 0.5,
        gravity: 0.75,
        clump: 0.26,
        frizz: 1.8,
        width: 0.07,
        volume_scale: 0.45,
        hang: 1.15,
        tail: Some(Tail {
            strands: 2600,
            length_mm: 175.0,
            half_width_mm: 18.0,
            plaited: false,
            rises: 0.1,
            falls: 0.3,
        }),
        tie: Some(Tie {
            place: [0.0, 0.062, -0.075],
            radius: 0.0095,
        }),
        ..BASE
    },
    // Two braids
    Groom {
        length: [220.0, 235.0, 150.0, 130.0, 110.0],
        segments: 12,
        part: Parting::Center,
        tail: Some(Tail {
            strands: 230,
            length_mm: 250.0,
            half_width_mm: 16.0,
            plaited: true,
            rises: -0.6,
            falls: 0.5,
        }),
        tie: Some(Tie {
            place: [0.052, -0.022, -0.052],
            radius: 0.0100,
        }),
        ..TIED
    },
];

/// Scalp between closed locks: only the roots.
const PARTED: Groom = Groom {
    count: 5200,
    segments: 2,
    length: [2.2, 2.0, 2.0, 2.0, 1.8],
    jitter: 0.3,
    clump: 0.0,
    frizz: 0.05,
    flyaway: 0.0,
    width: 0.036,
    scalp_tint: 0.42,
    baby: 0.2,
    hang: 1.0,
    volume_scale: 1.0,
    ..BASE
};

/// Hair pulled tight to one or two ties.
const TIED: Groom = Groom {
    count: 6600,
    segments: 11,
    jitter: 0.05,
    lift: [10.0, 6.0],
    comb: Comb::Bun,
    follow: 0.75,
    frizz: 0.5,
    flyaway: 0.01,
    width: 0.052,
    layer: [0.35, 1.0],
    scalp_tint: 0.88,
    ..BASE
};
