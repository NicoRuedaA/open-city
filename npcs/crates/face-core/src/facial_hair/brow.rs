use super::{
    BrowSpot, CLEARANCE, FacialHair, KIND_FINE, KIND_STRAY, KIND_TERMINAL, Skin, Walker, draws,
    modelled, walker::resample,
};
use crate::appearance::BrowStyle;
use crate::math::{Vec3, add, cross, dot, length, lerp, orthogonal, scale, smoothstep};
use crate::mesh::{StrandBuilder, StrandLook, StrandMesh, Taper};
use crate::random::hash_seed;

const SEGMENTS: usize = 4;
const JITTER: f64 = 0.3;
const ANGLE_JITTER: f64 = 6.0;
const LIFT: [f64; 2] = [6.0, 16.0];
const HEAD_LENGTH: f64 = 4.2;

#[derive(Clone, Copy)]
pub(super) struct Groom {
    /// Fraction of the follicles that carry hair in the core.
    fill: f64,
    /// Body and tail hair length (mm).
    length: f64,
    tail_length: f64,
    /// Lying height range (mm).
    layer: [f64; 2],
    /// Root half-width (mm).
    width: f64,
    fine: f64,
    /// How much hairs turn with the growth field.
    follow: f64,
    edge_jitter: f64,
    /// Root tint of the skin under the hair.
    underlay: f64,
}

const BASE: Groom = Groom {
    fill: 0.74,
    length: 6.2,
    tail_length: 5.2,
    layer: [0.12, 0.6],
    width: 0.034,
    fine: 0.14,
    follow: 0.3,
    edge_jitter: 0.34,
    underlay: 0.2,
};

/// One groom per value of [`crate::Feature::Brows`].
static GROOMS: [Groom; 8] = [
    Groom {
        fill: 0.72,
        width: 0.031,
        fine: 0.2,
        edge_jitter: 0.4,
        underlay: 0.18,
        ..BASE
    },
    BASE,
    Groom {
        fill: 0.72,
        length: 5.8,
        ..BASE
    },
    Groom {
        fill: 0.7,
        length: 7.0,
        width: 0.038,
        layer: [0.15, 0.75],
        underlay: 0.26,
        ..BASE
    },
    Groom {
        tail_length: 4.6,
        ..BASE
    },
    Groom {
        follow: 0.36,
        ..BASE
    },
    Groom { fill: 0.72, ..BASE },
    Groom {
        fill: 0.72,
        width: 0.032,
        ..BASE
    },
];

pub(super) fn groom(style: &BrowStyle) -> Groom {
    GROOMS[style.index]
}

/// Root tint of the skin under the eyebrows.
pub(crate) fn underlay(style: &BrowStyle) -> f64 {
    if style.varied {
        0.24
    } else {
        groom(style).underlay
    }
}

/// Center line (mm), half-thickness (mm) and slope of the brow at `t`.
fn shape(style: &BrowStyle, t: f64) -> (f64, f64, f64) {
    let span = style.peak.max(1.0 - style.peak);
    let u = (t - style.peak) / span;
    let drop = if style.angular { u.abs() } else { u * u };
    let slope = if style.angular { u.signum() } else { 2.0 * u };
    (
        style.arch * (1.0 - drop) - 0.6 + style.offset,
        style.thickness
            * 0.5
            * lerp(1.0, 0.42, smoothstep(0.5, 1.05, t))
            * lerp(0.82, 1.0, smoothstep(-0.05, 0.18, t)),
        -style.arch * slope / span,
    )
}

impl Groom {
    /// Hair density, 0..1.
    pub fn density_at(&self, style: &BrowStyle, spot: &BrowSpot) -> f64 {
        if style.varied {
            return modelled::density_at(style, spot);
        }
        const CORE: f64 = 0.82;
        let BrowSpot { t, d, noise } = *spot;
        if t < -0.2 || t > style.length + 0.05 {
            return 0.0;
        }
        let along = smoothstep(-0.07, 0.05, t)
            * (1.0 - smoothstep(style.length - 0.2, style.length - 0.03, t));
        let (center, half, _) = shape(style, t);
        let q = (d - center).abs() / half.max(0.4);
        let edge = CORE + (noise - 0.5) * self.edge_jitter;
        // A few stray hairs grow outside the edge.
        let across = 1.0 - smoothstep(edge - 0.32, edge + 0.12, q)
            + 0.07 * (1.0 - smoothstep(1.0, 1.55, q)) * smoothstep(0.3, 0.7, noise);
        let head = lerp(0.7, 1.0, smoothstep(0.0, 0.16, t));
        let tail = lerp(1.0, 0.6, smoothstep(0.62, 1.0, t / style.length));
        (along * across.min(1.0) * head * tail).clamp(0.0, 1.0) * style.density
    }
}

/// Directions along and up the brow on one triangle.
pub(super) struct Axes {
    along: Vec3,
    up: Vec3,
    /// Slope factor from brow coordinates to the surface.
    stretch: f64,
    /// Angle of the vertical in this frame.
    vertical: f64,
}

impl Axes {
    pub fn at(walker: &Walker, brow_t: &[f32], brow_d: &[f32]) -> Option<Self> {
        let along = walker.gradient(brow_t);
        let t_scale = length(along);
        if t_scale <= 1e-6 {
            return None;
        }
        let along = scale(along, 1.0 / t_scale);
        let mut up = orthogonal(walker.gradient(brow_d), along);
        let mut d_scale = length(up);
        if d_scale > 1e-6 {
            up = scale(up, 1.0 / d_scale);
        } else {
            up = cross(walker.normal, along);
            up = scale(up, up[1].signum() / length(up));
            d_scale = 1000.0;
        }
        Some(Self {
            along,
            up,
            stretch: t_scale / d_scale,
            vertical: up[1].atan2(along[1]),
        })
    }

    pub fn direction(&self, along: f64, up: f64) -> Vec3 {
        add(scale(self.along, along), scale(self.up, up))
    }

    /// Head hairs point up, body hairs outwards, tail hairs down along the arch.
    pub fn growth_angle(&self, style: &BrowStyle, t: f64, d: f64) -> f64 {
        let (center, half, slope) = shape(style, t);
        let rise = (slope * self.stretch).atan();
        let a = ((d - center) / half.max(0.4)).clamp(-1.6, 1.6);
        let (head, tail) = ends(style, t, 0.22);
        let body = rise + (24.0 - 15.0 * a).to_radians();
        let tail_angle = rise - (7.0 + 6.0 * a).to_radians();
        let head_angle = self.vertical - (15.0 + 6.0 * a).to_radians();
        lerp(lerp(body, tail_angle, tail), head_angle, head)
    }
}

/// Weights of the inner and the outer end of the brow.
fn ends(style: &BrowStyle, t: f64, head_end: f64) -> (f64, f64) {
    (
        1.0 - smoothstep(0.02, head_end, t),
        smoothstep(style.peak + 0.02, style.peak + 0.26, t),
    )
}

impl FacialHair {
    /// `scar` has the ends of one, where no hair grows.
    pub fn brows(&self, style: &BrowStyle, skin: &Skin, scar: Option<&[Vec3; 2]>) -> StrandMesh {
        if style.varied {
            return self.modelled_brows(style, skin, scar);
        }
        let groom = groom(style);
        // The same follicles whatever the style.
        let salt = hash_seed("brows");
        let accepted = self.brow.accept(
            skin,
            salt,
            |spot| groom.density_at(style, spot) * groom.fill,
            |_| true,
        );
        let (brow_t, brow_d) = (&self.fields.brow_t[..], &self.fields.brow_d[..]);
        let mut strands = StrandBuilder::default();
        for (slot, reduced) in accepted {
            let follicle = &self.brow.follicles[slot];
            let BrowSpot { t, d, noise } = follicle.spot;
            let [
                length_draw,
                angle,
                lift,
                layer,
                width,
                fine_draw,
                stray_draw,
                bend,
                random,
            ]: [f64; 9] = draws(skin.seed, slot, salt);
            let mut walker = skin.walker(&self.brow, follicle);
            let (center, half, _) = shape(style, t);
            let edge = (d - center).abs() / half.max(0.4);
            let fine = fine_draw
                < groom.fine
                    + 0.4 * smoothstep(0.7, 1.2, edge)
                    + 0.2 * (1.0 - smoothstep(0.02, 0.14, t));
            let stray = !fine && stray_draw < 0.02;
            let jitter = ((angle - 0.5) * 2.0 * ANGLE_JITTER + (noise - 0.5) * 10.0).to_radians()
                * if stray { 3.5 } else { 1.0 };
            let (head, tail) = ends(style, t, 0.2);
            let length_mm = lerp(
                lerp(groom.length, groom.tail_length, tail),
                HEAD_LENGTH,
                head,
            ) * (1.0 + (length_draw - 0.5) * 2.0 * JITTER)
                * if fine { 0.55 } else { 1.0 }
                * if stray { 1.3 } else { 1.0 };
            let step = length_mm / 1000.0 / SEGMENTS as f64;
            let lift = lerp(LIFT[0], LIFT[1], lift).to_radians() * if stray { 1.8 } else { 1.0 };
            let height = lerp(groom.layer[0], groom.layer[1], layer) / 1000.0
                * if stray { 1.6 } else { 1.0 };
            let decay = (-step * lift.tan() / height).exp();
            // Own bend of the hair, at most two degrees per millimeter.
            let bend = ((bend - 0.5) * 4.0).to_radians() * 1000.0 * step;

            let (root, normal) = walker.point();
            match Axes::at(&walker, brow_t, brow_d) {
                Some(axes) => {
                    let (sin, cos) = (axes.growth_angle(style, t, d) + jitter).sin_cos();
                    walker.head_along(axes.direction(cos, sin));
                }
                None => {
                    walker.head_along([root[0].signum(), 0.3, 0.0]);
                }
            }
            let mut points = vec![root];
            let mut remaining = 1.0;
            for _ in 0..SEGMENTS {
                if !walker.step(step) {
                    break;
                }
                if let Some(axes) = Axes::at(&walker, brow_t, brow_d) {
                    let here = (walker.read(brow_t), walker.read(brow_d));
                    let target = axes.growth_angle(style, here.0, here.1) + jitter;
                    let along = lerp(dot(walker.heading, axes.along), target.cos(), groom.follow);
                    let up = lerp(dot(walker.heading, axes.up), target.sin(), groom.follow);
                    walker.head_along(axes.direction(along - bend * up, up + bend * along));
                }
                let (point, normal) = walker.point();
                remaining *= decay;
                points.push(add(
                    point,
                    scale(normal, (height * (1.0 - remaining)).max(CLEARANCE)),
                ));
            }
            if points.len() < 2 {
                points.push(add(root, scale(normal, CLEARANCE * 2.0)));
            }
            resample(&mut points, SEGMENTS + 1);
            let (kind, width_scale) = match (fine, stray) {
                (true, _) => (KIND_FINE, 0.6),
                (_, true) => (KIND_STRAY, 0.8),
                _ => (KIND_TERMINAL, 1.0),
            };
            let look = StrandLook {
                root: self.brow.vertex(follicle),
                random,
                kind,
                half_width: groom.width / 1000.0 * (0.8 + 0.4 * width) * width_scale,
                taper: Taper::Quadratic(0.86),
                shade: [0.55 + 0.3 * layer, 0.8 + 0.2 * layer],
            };
            strands.add(reduced, &points, look, None);
        }
        strands.finish(0.6, 0.19)
    }
}
