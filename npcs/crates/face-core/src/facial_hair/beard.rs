use std::f64::consts::TAU;

use super::{
    BeardSpot, CLEARANCE, FacialHair, Follicle, KIND_FINE, KIND_STRAY, KIND_TERMINAL, Skin, Zone,
    draws, turn,
    walker::{resample, smooth},
};
use crate::appearance::BeardStyle;
use crate::math::{
    Vec3, add, cross, dot, lerp, lerp3, normalize_or, orthogonal, scale, smoothstep, sub, wide,
};
use crate::mesh::{StrandBuilder, StrandLook, StrandMesh, Taper, surface_point};
use crate::outfit::Bust;
use crate::random::{hash_seed, value_noise};

/// Beards stay this far above the collar (m).
const COLLAR_MARGIN: f64 = 0.005;

#[derive(Clone, Copy)]
pub(super) struct Groom {
    /// Straight stubs instead of combed hair.
    stubble: bool,
    /// Catalog density.
    density: f64,
    /// Fraction of the follicles that carry hair in the core.
    fill: f64,
    segments: usize,
    /// Millimeters on the cheeks, jaw, chin, moustache and neck.
    length: [f64; 5],
    jitter: f64,
    angle_jitter: f64,
    lift: [f64; 2],
    /// Lying height of the beard volume (mm).
    height: f64,
    /// Root half-width (mm).
    width: f64,
    taper: f64,
    clump: f64,
    clump_power: f64,
    frizz: f64,
    /// Amplitude and wavelength (mm).
    wave: Option<[f64; 2]>,
    full: bool,
    goatee: bool,
    outline: Outline,
    /// How far the sideburns come down in front of the ears: height (mm) over
    /// the mouth. `None` leaves them to the haircut.
    sideburns: Option<f64>,
    /// Raises the cheek line and lowers the neckline (mm).
    reach: f64,
    edge_jitter: f64,
    stray: f64,
    fine: f64,
    /// Root tint and stubble darkening of the skin under the hair.
    underlay: f64,
    follicles: f64,
    tip_fade: f64,
    roughness: f64,
    cheek_volume: f64,
    moustache: bool,
    /// Bare patches, 0..1, and their place.
    patchiness: f64,
    patches: u32,
    /// See [`BeardStyle::youth`].
    youth: f64,
}

/// Parts of a beard that the fields for full beards and goatees do not draw.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Outline {
    Usual,
    /// A tuft under the lower lip.
    SoulPatch,
    /// Full, and shorter and thinner towards the ears.
    Faded,
    /// A moustache that comes down beside the mouth.
    Horseshoe,
    /// Moustache, tuft and the edge of the chin.
    Anchor,
}

const FOLLOW: f64 = 0.35;
const LIP_STOP: [f64; 2] = [0.3, 0.6];

const BASE: Groom = Groom {
    stubble: false,
    density: 1.0,
    fill: 0.4,
    segments: 5,
    length: [5.0, 6.0, 7.0, 7.0, 4.5],
    jitter: 0.3,
    angle_jitter: 14.0,
    lift: [24.0, 38.0],
    height: 1.8,
    width: 0.05,
    taper: 0.55,
    clump: 0.25,
    clump_power: 1.4,
    frizz: 0.3,
    wave: None,
    full: true,
    goatee: true,
    outline: Outline::Usual,
    sideburns: None,
    reach: 0.0,
    edge_jitter: 2.6,
    stray: 0.012,
    fine: 0.06,
    underlay: 0.36,
    follicles: 0.25,
    tip_fade: 0.74,
    roughness: 0.22,
    cheek_volume: 0.6,
    moustache: true,
    patchiness: 0.0,
    patches: 0,
    youth: 0.0,
};

/// Hair in front of the ears on a shaved face.
const SIDEBURNS: Groom = Groom {
    full: false,
    goatee: false,
    moustache: false,
    density: 0.85,
    fill: 0.34,
    segments: 3,
    length: [6.0, 6.0, 6.0, 6.0, 6.0],
    angle_jitter: 9.0,
    lift: [16.0, 28.0],
    height: 1.6,
    width: 0.052,
    ..BASE
};

/// Grooms of the [`crate::Feature::Beard`] values after "none", and then of
/// the [`crate::Extra::BeardCut`] ones.
static GROOMS: [Groom; 11] = [
    // Three-day stubble
    Groom {
        stubble: true,
        density: 0.32,
        fill: 0.52,
        segments: 2,
        length: [0.95, 1.05, 1.2, 1.15, 0.85],
        jitter: 0.35,
        angle_jitter: 18.0,
        lift: [38.0, 68.0],
        height: 0.0,
        width: 0.045,
        taper: 0.22,
        clump: 0.0,
        frizz: 0.0,
        fine: 0.1,
        stray: 0.0,
        underlay: 0.26,
        follicles: 0.72,
        tip_fade: 0.999,
        ..BASE
    },
    // Short boxed beard
    Groom {
        density: 0.72,
        fill: 0.3,
        segments: 3,
        length: [4.2, 5.2, 6.6, 6.8, 4.0],
        angle_jitter: 9.0,
        lift: [20.0, 34.0],
        height: 1.7,
        width: 0.054,
        clump: 0.3,
        reach: 2.0,
        underlay: 0.42,
        follicles: 0.35,
        ..BASE
    },
    // Full beard
    Groom {
        density: 0.95,
        fill: 0.25,
        length: [15.0, 23.0, 32.0, 11.0, 13.0],
        jitter: 0.24,
        lift: [26.0, 42.0],
        height: 8.5,
        cheek_volume: 0.38,
        width: 0.068,
        taper: 0.6,
        clump: 0.5,
        clump_power: 1.2,
        frizz: 1.1,
        wave: Some([0.8, 11.0]),
        reach: 7.0,
        edge_jitter: 3.4,
        stray: 0.015,
        underlay: 0.5,
        tip_fade: 0.84,
        roughness: 0.25,
        ..BASE
    },
    // Goatee and moustache
    Groom {
        density: 0.9,
        full: false,
        fill: 0.55,
        segments: 6,
        length: [8.0, 9.0, 15.0, 10.0, 8.0],
        lift: [22.0, 36.0],
        height: 3.4,
        clump: 0.36,
        frizz: 0.6,
        wave: Some([0.4, 9.0]),
        reach: 2.0,
        underlay: 0.44,
        follicles: 0.3,
        ..BASE
    },
    // Moustache
    Groom {
        density: 0.9,
        full: false,
        goatee: false,
        fill: 0.85,
        segments: 6,
        length: [9.0, 9.0, 9.0, 10.0, 9.0],
        angle_jitter: 10.0,
        lift: [16.0, 28.0],
        height: 2.2,
        clump: 0.5,
        frizz: 0.4,
        underlay: 0.44,
        follicles: 0.3,
        ..BASE
    },
    // Long beard
    Groom {
        density: 1.0,
        fill: 0.26,
        segments: 8,
        length: [18.0, 38.0, 62.0, 15.0, 24.0],
        jitter: 0.3,
        lift: [26.0, 44.0],
        height: 13.0,
        cheek_volume: 0.32,
        width: 0.07,
        taper: 0.6,
        clump: 0.55,
        clump_power: 1.1,
        frizz: 2.4,
        wave: Some([1.4, 16.0]),
        reach: 6.0,
        edge_jitter: 3.6,
        stray: 0.03,
        underlay: 0.5,
        tip_fade: 0.86,
        roughness: 0.27,
        ..BASE
    },
    // Chin strap: along the jaw, without a moustache
    Groom {
        density: 0.85,
        fill: 0.42,
        segments: 3,
        length: [3.0, 4.4, 6.0, 3.0, 3.4],
        goatee: false,
        moustache: false,
        angle_jitter: 9.0,
        lift: [20.0, 34.0],
        height: 1.6,
        width: 0.054,
        reach: -13.0,
        edge_jitter: 1.8,
        underlay: 0.42,
        follicles: 0.35,
        ..BASE
    },
    // Soul patch
    Groom {
        outline: Outline::SoulPatch,
        moustache: false,
        full: false,
        goatee: false,
        density: 0.95,
        fill: 0.5,
        segments: 4,
        length: [7.0, 7.0, 7.5, 7.0, 7.0],
        lift: [18.0, 30.0],
        height: 2.0,
        width: 0.054,
        edge_jitter: 1.6,
        underlay: 0.42,
        ..BASE
    },
    // Faded beard
    Groom {
        outline: Outline::Faded,
        density: 0.9,
        fill: 0.3,
        segments: 4,
        length: [8.0, 11.0, 15.0, 9.0, 5.0],
        jitter: 0.22,
        lift: [22.0, 36.0],
        height: 4.6,
        width: 0.058,
        clump: 0.36,
        reach: 3.0,
        edge_jitter: 1.6,
        underlay: 0.46,
        follicles: 0.35,
        ..BASE
    },
    // Moustache down to the jaw
    Groom {
        outline: Outline::Horseshoe,
        full: false,
        goatee: false,
        density: 0.95,
        fill: 0.8,
        segments: 6,
        length: [11.0, 11.0, 11.0, 13.0, 9.0],
        angle_jitter: 9.0,
        lift: [16.0, 28.0],
        height: 3.0,
        clump: 0.5,
        frizz: 0.4,
        edge_jitter: 1.8,
        underlay: 0.44,
        ..BASE
    },
    // Anchor
    Groom {
        outline: Outline::Anchor,
        full: false,
        goatee: false,
        density: 0.9,
        fill: 0.55,
        segments: 3,
        length: [5.0, 5.0, 6.5, 6.0, 4.0],
        angle_jitter: 9.0,
        lift: [18.0, 30.0],
        height: 1.8,
        width: 0.054,
        edge_jitter: 1.5,
        underlay: 0.42,
        follicles: 0.35,
        ..BASE
    },
];

/// How a beard is cut; `None` without a beard.
pub(super) fn groom(style: &BeardStyle) -> Option<Groom> {
    let groom = *GROOMS.get(style.index.checked_sub(1)?)?;
    Some(personal(groom, style))
}

/// How sideburns are cut; `None` when they end where the haircut does.
pub(super) fn sideburns(style: &BeardStyle) -> Option<Groom> {
    let groom = Groom {
        sideburns: Some(style.sideburns?),
        ..SIDEBURNS
    };
    let mut groom = personal(groom, style);
    groom.patchiness = 0.0;
    Some(groom)
}

fn personal(mut groom: Groom, style: &BeardStyle) -> Groom {
    // Longer hair also stands further from the skin.
    groom.length = groom.length.map(|length| length * style.length_scale);
    groom.height *= style.length_scale.sqrt();
    groom.patchiness = style.patchiness;
    groom.patches = style.seed;
    groom.youth = style.youth;
    // First beards are short, thin and light.
    let young = |most: f64| lerp(1.0, most, style.youth);
    groom.length = groom.length.map(|length| length * young(0.6));
    groom.fill *= young(0.5);
    groom.width *= young(0.72);
    groom.underlay *= young(0.35);
    groom.follicles *= young(0.5);
    if style.varied {
        // More, finer hairs that thin out towards an uneven edge.
        groom.fill = (groom.fill * if groom.stubble { 1.7 } else { 2.5 }).min(1.0);
        groom.width *= if groom.stubble { 0.72 } else { 0.62 };
        groom.underlay = (groom.underlay * 1.25).min(0.6);
        groom.edge_jitter *= 1.7;
        groom.fine += 0.14;
        if !groom.stubble {
            groom.segments += 2;
            // No two hairs stand alike. Flat on the skin and side by side they
            // would add up to a black line along the cheek.
            groom.lift = [groom.lift[0] * 1.05, (groom.lift[1] * 1.7).min(62.0)];
            groom.angle_jitter = (groom.angle_jitter * 2.0).min(26.0);
            groom.jitter = (groom.jitter * 1.6).min(0.5);
            groom.frizz += 0.35;
            let short = 1.0 - smoothstep(2.0, 7.0, groom.height);
            groom.height *= lerp(1.0, 1.7, short);
            groom.cheek_volume = lerp(groom.cheek_volume, 1.0, 0.45 * short);
        }
    }
    groom
}

/// Root tint and stubble darkening of the skin under the beard.
pub(crate) fn underlay(style: &BeardStyle) -> [f64; 2] {
    groom(style)
        .or_else(|| sideburns(style))
        .map_or([0.0; 2], |groom| [groom.underlay, groom.follicles])
}

impl Groom {
    /// Hair density, 0..1: never on the lips or inside the mouth.
    pub fn density_at(&self, spot: &BeardSpot) -> f64 {
        let BeardSpot {
            upper,
            lower,
            dy,
            front,
            lip,
            noise,
            ..
        } = *spot;
        if spot.mouth_sock > 0.2 || lip > 0.4 {
            return 0.0;
        }
        let jitter = (noise - 0.5) * 2.0 * self.edge_jitter;
        let adx = spot.dx.abs();
        let mut full = 0.0;
        if self.full {
            let cheek = 1.0 - smoothstep(-8.5, 1.5, upper - self.reach + 4.5 + jitter);
            let neck = smoothstep(-7.0, 4.0, lower + self.reach - 1.5 + jitter);
            full = cheek
                * neck
                * spot.posterior
                * smoothstep(0.08, 0.42, front + (noise - 0.5) * 0.14)
                * lerp(0.72, 1.0, smoothstep(-16.0, -4.0, self.reach - upper))
                * lerp(0.78, 1.0, smoothstep(0.0, 14.0, lower + self.reach))
                // The lip and the chin come first, and the cheeks years later.
                * lerp(1.0, smoothstep(0.45, 0.85, front), 0.85 * self.youth);
        }
        let mut moustache = smoothstep(5.0, 9.0, dy)
            * (1.0 - smoothstep(19.5, 23.0, dy + adx * 0.14 + jitter * 0.3))
            * (1.0 - smoothstep(22.0, 29.0, adx + (dy - 15.0).max(0.0) * 0.5 + jitter * 0.5));
        if !self.moustache {
            moustache = 0.0;
            // Shaved around the mouth.
            full *= smoothstep(24.0, 32.0, adx.hypot(dy.max(-60.0) * 0.8));
        }
        let mut goatee = 0.0;
        if self.goatee {
            let width = adx + (-dy - 30.0).max(0.0) * 0.5 + jitter * 0.5;
            let chin = (1.0 - smoothstep(11.0, 19.0, width))
                * smoothstep(-51.0, -42.0, dy + jitter * 0.5)
                * (1.0 - smoothstep(-10.0, -6.0, dy));
            let link = (1.0 - smoothstep(2.5, 6.5, (adx - (22.0 + dy * 0.1)).abs() + jitter * 0.3))
                * smoothstep(-33.0, -22.0, dy)
                * (1.0 - smoothstep(4.0, 10.0, dy));
            goatee = chin.max(link);
        }
        // The later outlines, in millimeters from the mouth.
        let tuft = |half: f64, low: f64| {
            (1.0 - smoothstep(half - 1.5, half + 2.0, adx + jitter * 0.3))
                * smoothstep(low - 5.0, low, dy)
                * (1.0 - smoothstep(-10.0, -7.0, dy))
        };
        match self.outline {
            Outline::Usual => {}
            Outline::Faded => full *= lerp(0.12, 1.0, smoothstep(0.10, 0.52, front)),
            Outline::SoulPatch => goatee = tuft(6.5, -21.0),
            Outline::Horseshoe => {
                let link = (1.0
                    - smoothstep(3.2, 6.8, (adx - 24.5 - dy * 0.06).abs() + jitter * 0.3))
                    * smoothstep(-47.0, -39.0, dy)
                    * (1.0 - smoothstep(6.0, 12.0, dy));
                goatee = link;
            }
            Outline::Anchor => {
                let edge = -45.0 + 13.0 * (adx / 27.0).powi(2);
                let strap = (1.0 - smoothstep(3.4, 6.2, (dy - edge).abs() + jitter * 0.3))
                    * (1.0 - smoothstep(25.0, 31.0, adx));
                goatee = strap.max(tuft(3.6, -42.0));
                // Thin, and apart from the rest.
                moustache *= 1.0 - smoothstep(14.5, 17.5, dy + jitter * 0.3);
            }
        }
        let mut sideburn = 0.0;
        if let Some(low) = self.sideburns {
            let strip = smoothstep(0.03, 0.09, front) * (1.0 - smoothstep(0.40, 0.49, front));
            // Shaved under it, unless the beard goes on from there.
            let end = smoothstep(
                low - 2.5,
                low + 2.0,
                dy + jitter * 0.4 - 14.0 * (front - 0.2),
            );
            sideburn = strip * end;
        }
        let facing = smoothstep(0.55, 0.8, front);
        let off_lip = 1.0 - smoothstep(0.14, 0.34, lip);
        let density = full.max(facing * moustache.max(goatee)) * off_lip;
        (density * self.patch(spot)).max(sideburn).clamp(0.0, 1.0)
    }
}

impl Groom {
    /// Length at a place compared with that of its region.
    fn trim(&self, spot: &BeardSpot) -> f64 {
        match self.outline {
            Outline::Faded => lerp(0.16, 1.0, smoothstep(0.12, 0.62, spot.front)),
            _ => 1.0,
        }
    }

    /// Share of the hair that is left in uneven growth, mostly on the cheeks
    /// and at the corners of the mouth.
    fn patch(&self, spot: &BeardSpot) -> f64 {
        if self.patchiness <= 0.0 {
            return 1.0;
        }
        let place = [spot.dx, spot.dy, spot.upper * 0.5];
        let noise = |size: f64, salt: u32| {
            value_noise(
                place.map(|value| value / size),
                self.patches.wrapping_add(salt),
            )
        };
        let growth = 0.65 * noise(11.0, 0) + 0.35 * noise(4.5, 0x51f1_5e37);
        let adx = spot.dx.abs();
        let cheek = smoothstep(18.0, 36.0, adx) * smoothstep(-26.0, -8.0, spot.upper);
        let corner = (-((adx - 27.0) / 6.0).powi(2) - ((spot.dy + 4.0) / 9.0).powi(2)).exp();
        let weak = 0.35 + 0.65 * cheek.max(corner);
        let bare = self.patchiness * weak;
        1.0 - bare.min(0.95) * (1.0 - smoothstep(bare * 0.55, 0.3 + bare * 0.55, growth))
            - 0.25 * bare
    }
}

/// How much a point belongs to each beard region, 0..1.
struct Regions {
    moustache: f64,
    chin: f64,
    under_jaw: f64,
    neck: f64,
    jaw: f64,
}

impl Regions {
    fn at(dx: f64, dy: f64, upper: f64, lower: f64, normal_y: f64) -> Self {
        let adx = dx.abs();
        let under_jaw = smoothstep(0.25, 0.65, -normal_y);
        Self {
            moustache: smoothstep(8.0, 12.0, dy) * (1.0 - smoothstep(24.0, 32.0, adx)),
            chin: (1.0 - smoothstep(-12.0, -6.0, dy))
                * (1.0 - smoothstep(18.0, 30.0, adx))
                * (1.0 - smoothstep(0.35, 0.7, -normal_y)),
            under_jaw,
            neck: (1.0 - smoothstep(4.0, 20.0, lower)) * (1.0 - under_jaw),
            jaw: 1.0 - smoothstep(-34.0, -16.0, upper),
        }
    }

    fn length_mm(&self, groom: &Groom) -> f64 {
        let [cheek, jaw, chin, moustache, neck] = groom.length;
        let mut length = lerp(cheek, jaw, self.jaw);
        length = lerp(length, chin, self.chin);
        length = lerp(length, moustache, self.moustache);
        lerp(length, neck, self.neck.max(self.under_jaw * 0.5))
    }

    /// Growth direction at world `x` and `dx` mm from the mouth center.
    fn flow(&self, x: f64, dx: f64) -> Vec3 {
        let side = if x < 0.0 { -1.0 } else { 1.0 };
        let [mut fx, mut fy, mut fz] = [-side * 0.05, -1.0, 0.18];
        fx = lerp(fx, -x * 7.0, self.chin);
        fz = lerp(fz, 0.5, self.chin);
        let outwards = side * (0.3 + 1.1 * smoothstep(1.5, 20.0, dx.abs()));
        fx = lerp(fx, outwards, self.moustache);
        fz = lerp(fz, 0.22, self.moustache);
        fx = lerp(fx, -side * 0.28, self.neck);
        fz = lerp(fz, -0.08, self.neck);
        fx = lerp(fx, -x * 5.0, self.under_jaw);
        fy = lerp(fy, -0.3, self.under_jaw);
        fz = lerp(fz, -1.0, self.under_jaw);
        [fx, fy, fz]
    }
}

/// Per-strand random values; a clump seed grows as the average hair.
#[derive(Clone, Copy)]
struct Draws {
    length: f64,
    lift: f64,
    angle: f64,
    layer: f64,
    lip_stop: f64,
    frizz: f64,
    a1: f64,
    a2: f64,
    wave: f64,
    phase: f64,
}

struct Grown {
    points: Vec<Vec3>,
    /// Skin point, skin normal and lying height under each point.
    skin: Vec<(Vec3, Vec3, f64)>,
}

struct Barber<'a> {
    hair: &'a FacialHair,
    zone: &'a Zone<BeardSpot>,
    groom: Groom,
    skin: &'a Skin<'a>,
    bust: &'a Bust,
}

impl Barber<'_> {
    fn swirl(&self, spot: &BeardSpot, regions: &Regions, angle: f64) -> f64 {
        ((spot.noise - 0.5) * 2.0 * (10.0 + 30.0 * regions.neck)
            + (angle - 0.5) * 2.0 * self.groom.angle_jitter)
            .to_radians()
    }

    fn above_collar(&self, point: Vec3) -> bool {
        self.bust.above_collar(point) >= COLLAR_MARGIN
    }

    fn grow(&self, follicle: &Follicle<BeardSpot>, draws: Draws, length_scale: f64) -> Grown {
        let groom = &self.groom;
        let fields = &self.hair.fields;
        let spot = &follicle.spot;
        let mut walker = self.skin.walker(self.zone, follicle);
        let (root, normal) = walker.point();
        let regions = Regions::at(spot.dx, spot.dy, spot.upper, spot.lower, normal[1]);
        let length = regions.length_mm(groom)
            * groom.trim(spot)
            * (1.0 + (draws.length - 0.5) * 2.0 * groom.jitter)
            * length_scale
            / 1000.0;
        let step = length / groom.segments as f64;
        let lift = lerp(groom.lift[0], groom.lift[1], draws.lift).to_radians();
        if !walker.head_along(regions.flow(root[0], spot.dx)) {
            walker.head_along([0.0, -1.0, 0.2]);
        }
        let swirl = self.swirl(spot, &regions, draws.angle);
        walker.head_along(turn(walker.heading, walker.normal, swirl));

        // Hair rises at the lift angle and levels off inside the beard volume.
        let body = regions
            .jaw
            .max(regions.chin)
            .max(regions.under_jaw * 0.9)
            .max(regions.neck * 0.7);
        let regional = lerp(
            lerp(groom.cheek_volume, 1.0, body),
            groom.cheek_volume,
            regions.moustache,
        );
        let volume = (groom.height * draws.layer * regional).max(0.15) / 1000.0;
        let decay = (-step * lift.tan() / volume).exp();
        let frizz = groom.frizz / 1000.0 * (0.5 + draws.frizz);
        let (a1, a2) = (
            (draws.a1 - 0.5) * 2.0 * frizz,
            (draws.a2 - 0.5) * 2.0 * frizz,
        );

        let mut grown = Grown {
            points: vec![root],
            skin: vec![(root, normal, 0.0)],
        };
        let mut remaining = 1.0;
        for p in 1..=groom.segments {
            if !walker.step(step)
                || walker.read(&fields.lip) > draws.lip_stop
                || walker.read(&fields.mouth_sock) > 0.05
            {
                break;
            }
            let u = p as f64 / groom.segments as f64;
            let (point, normal) = walker.point();
            let dx = walker.read(&fields.mouth_dx);
            let regions = Regions::at(
                dx,
                walker.read(&fields.mouth_dy),
                walker.read(&fields.beard_upper),
                walker.read(&fields.beard_lower),
                normal[1],
            );
            let flow = orthogonal(regions.flow(point[0], dx), walker.normal);
            if crate::math::length(flow) > 1e-9 {
                let flow = turn(normalize_or(flow, flow), walker.normal, swirl);
                walker.head_along(lerp3(walker.heading, flow, FOLLOW));
            }
            remaining *= decay;
            let height = (volume * (1.0 - remaining)).max(CLEARANCE);
            let mut across = a1 * u * u + a2 * u * u * u;
            if let Some([amplitude, wavelength]) = groom.wave {
                let phase = p as f64 * step * TAU / (wavelength / 1000.0) + draws.phase * TAU;
                across += amplitude / 1000.0
                    * (0.6 + 0.8 * draws.wave)
                    * smoothstep(0.1, 0.4, u)
                    * phase.sin();
            }
            let side = cross(walker.normal, walker.heading);
            let hair = add(add(point, scale(normal, height)), scale(side, across));
            if !self.above_collar(hair) {
                break;
            }
            grown.points.push(hair);
            grown.skin.push((point, normal, height));
        }
        grown
    }

    /// Average hair of a clump, as an even polyline.
    fn grow_seed(&self, seed: usize) -> Option<Vec<Vec3>> {
        let follicle = &self.hair.beard.follicles[self.hair.clump_seeds[seed]];
        let average = Draws {
            length: 0.5,
            lift: 0.5,
            angle: 0.5,
            layer: 0.7,
            lip_stop: 0.3,
            frizz: 0.5,
            a1: 0.5,
            a2: 0.5,
            wave: 0.5,
            phase: 0.0,
        };
        let mut points = self.grow(follicle, average, 1.0).points;
        (points.len() >= 2).then(|| {
            resample(&mut points, self.groom.segments + 1);
            points
                .iter()
                .map(|&point| wide(crate::math::narrow(point)))
                .collect()
        })
    }

    fn stub(&self, strands: &mut StrandBuilder, slot: usize, reduced: bool, salt: u32) {
        let groom = &self.groom;
        let zone = self.zone;
        let follicle = &zone.follicles[slot];
        let spot = &follicle.spot;
        let [length_draw, lift, angle, fine, width, random]: [f64; 6] =
            draws(self.skin.seed, slot, salt);
        let fine = fine < groom.fine;
        let (root, normal) = self.place(follicle);
        let regions = Regions::at(spot.dx, spot.dy, spot.upper, spot.lower, normal[1]);
        let length = regions.length_mm(groom)
            * (1.0 + (length_draw - 0.5) * 2.0 * groom.jitter)
            * if fine { 0.55 } else { 1.0 }
            / 1000.0;
        let flow = orthogonal(regions.flow(root[0], spot.dx), normal);
        let flow = normalize_or(flow, [0.0, -1.0, 0.0]);
        let flow = turn(flow, normal, self.swirl(spot, &regions, angle));
        let (sin, cos) = lerp(groom.lift[0], groom.lift[1], lift)
            .to_radians()
            .sin_cos();
        let direction = add(scale(flow, cos), scale(normal, sin));
        let points = [0.0, 0.5, 1.0].map(|t| add(root, scale(direction, t * length)));
        let look = StrandLook {
            root: zone.vertex(follicle),
            random,
            kind: if fine { KIND_FINE } else { KIND_TERMINAL },
            half_width: groom.width / 1000.0 * (0.8 + 0.4 * width) * if fine { 0.55 } else { 1.0 },
            taper: Taper::Quadratic(groom.taper),
            shade: [0.6 + 0.3 * lift, 0.85 + 0.15 * lift],
        };
        strands.add(reduced, &points, look, None);
    }

    fn place(&self, follicle: &Follicle<BeardSpot>) -> (Vec3, Vec3) {
        let corners = self.zone.patch.triangles[follicle.triangle];
        surface_point(
            self.skin.positions,
            self.skin.normals,
            corners,
            follicle.weights,
        )
    }
}

impl FacialHair {
    pub fn beard(&self, style: &BeardStyle, skin: &Skin, bust: &Bust) -> StrandMesh {
        let mut strands = StrandBuilder::default();
        let mut finish = None;
        if let Some(groom) = groom(style) {
            finish = Some((groom.tip_fade, groom.roughness));
            let barber = Barber {
                hair: self,
                zone: &self.beard,
                groom,
                skin,
                bust,
            };
            // The same follicles whatever the style.
            barber.plant(&mut strands, hash_seed("beard"), style.varied);
        }
        if let Some(mut groom) = sideburns(style) {
            finish = finish.or(Some((groom.tip_fade, groom.roughness)));
            // Leaders of the locks are in the other zone.
            groom.clump = 0.0;
            let barber = Barber {
                hair: self,
                zone: &self.sideburns,
                groom,
                skin,
                bust,
            };
            barber.plant(&mut strands, hash_seed("sideburns"), style.varied);
        }
        match finish {
            Some((tip_fade, roughness)) => strands.finish(tip_fade, roughness),
            None => StrandMesh::default(),
        }
    }
}

impl Barber<'_> {
    fn plant(&self, strands: &mut StrandBuilder, salt: u32, varied: bool) {
        let (barber, groom, skin) = (self, self.groom, self.skin);
        let fill = groom.fill * lerp(0.6, 1.0, groom.density);
        // The lip has the densest hair of the face, and it faces the light.
        let denser = |spot: &BeardSpot| {
            let lip = smoothstep(4.0, 9.0, spot.dy) * smoothstep(0.55, 0.8, spot.front);
            let chin = smoothstep(-46.0, -30.0, spot.dy) * smoothstep(0.6, 0.85, spot.front);
            let grown = smoothstep(1.5, 5.0, groom.length[3]);
            1.0 + grown * lip.max(0.35 * chin)
        };
        let accepted = self.zone.accept(
            skin,
            salt,
            |spot| match varied {
                true => (groom.density_at(spot) * fill * denser(spot)).min(1.0),
                false => groom.density_at(spot) * fill,
            },
            |follicle| barber.above_collar(barber.place(follicle).0),
        );
        let mut seeds: Vec<Option<Option<Vec<Vec3>>>> = vec![None; self.hair.clump_seeds.len()];
        for (slot, reduced) in accepted {
            if groom.stubble {
                barber.stub(strands, slot, reduced, salt);
                continue;
            }
            let follicle = &self.zone.follicles[slot];
            let d: [f64; 16] = draws(skin.seed, slot, salt);
            let [fine, stray, width, clump, random] = [d[11], d[12], d[13], d[14], d[15]];
            let fine = fine < groom.fine;
            let stray = !fine && stray < groom.stray;
            let own = Draws {
                length: d[0],
                lift: d[1],
                angle: d[2],
                layer: lerp(0.35, 1.0, d[3]),
                // Some of a grown moustache hangs over the edge of the lip.
                lip_stop: lerp(LIP_STOP[0], LIP_STOP[1], d[4])
                    + if varied { 0.22 * d[4] } else { 0.0 },
                frizz: d[6],
                a1: d[7],
                a2: d[8],
                wave: d[9],
                phase: d[10],
            };
            let Grown {
                mut points,
                skin: under,
            } = barber.grow(follicle, own, if fine { 0.55 } else { 1.0 });
            if points.len() < 2 {
                points.push(add(points[0], scale(under[0].1, CLEARANCE * 2.0)));
            }
            // Tips lean towards their clump, but never into the skin.
            if groom.clump > 0.0
                && !stray
                && points.len() == groom.segments + 1
                && let Some(seed) = self.hair.clump_of[slot]
                && let Some(leader) = seeds[seed].get_or_insert_with(|| barber.grow_seed(seed))
            {
                let strength = groom.clump * (0.6 + 0.8 * clump) * if fine { 0.4 } else { 1.0 };
                for p in 1..points.len() {
                    let u = p as f64 / groom.segments as f64;
                    let pull = strength * u.powf(groom.clump_power);
                    let mut point = lerp3(points[p], leader[p], pull);
                    let (base, normal, lying) = under[p];
                    let height = dot(sub(point, base), normal);
                    let lowest = CLEARANCE.max(lying * 0.4);
                    if height < lowest {
                        point = add(point, scale(normal, lowest - height));
                    }
                    points[p] = point;
                }
            }
            resample(&mut points, groom.segments + 1);
            if varied {
                smooth(&mut points);
            }
            let (kind, width_scale) = match (fine, stray) {
                (true, _) => (KIND_FINE, 0.55),
                (_, true) => (KIND_STRAY, 0.75),
                _ => (KIND_TERMINAL, 1.0),
            };
            // The lip has the coarsest hair too.
            let coarse = if varied {
                lerp(
                    1.0,
                    1.35,
                    smoothstep(4.0, 9.0, follicle.spot.dy)
                        * smoothstep(0.55, 0.8, follicle.spot.front),
                )
            } else {
                1.0
            };
            let look = StrandLook {
                root: self.zone.vertex(follicle),
                random,
                kind,
                half_width: groom.width / 1000.0 * (0.8 + 0.4 * width) * width_scale * coarse,
                taper: Taper::Quadratic(groom.taper),
                shade: [0.5 + 0.35 * d[3], 0.78 + 0.22 * d[3]],
            };
            strands.add(reduced, &points, look, None);
        }
    }
}
