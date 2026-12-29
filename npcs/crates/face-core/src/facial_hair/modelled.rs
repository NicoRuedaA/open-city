//! Eyebrows modelled hair by hair, moved to the brow of each face.

use std::collections::HashSet;
use std::sync::OnceLock;

use super::{
    BrowSpot, CLEARANCE, FacialHair, Skin, Walker, Zone, brow::Axes, draws, walker::smooth,
};
use crate::appearance::BrowStyle;
use crate::math::{Vec3, add, dot, lerp, scale, smoothstep, sub};
use crate::mesh::{Detail, REDUCED_FRACTION, StrandBuilder, StrandLook, StrandMesh, Taper};
use crate::random::hash_seed;

const DATA: &[u8] = include_bytes!("../../data/brows.bin");
/// Points of a hair after its root.
const POINTS: usize = 4;
/// Cells of the density map across and along the brow, and what they span.
const MAP: [usize; 2] = [16, 32];
const ALONG: [f64; 2] = [-0.25, 1.35];
const ACROSS: [f64; 2] = [-9.0, 9.0];
/// Largest gap (mm) between a hair and the follicle where it grows.
const REACH: f64 = 1.5;
/// Length (mm) of the brow that `t` counts.
const LENGTH: f64 = 43.8;

struct Hair {
    left: bool,
    /// Along the brow (0..1) and across it (mm).
    t: f64,
    d: f64,
    /// From the root (mm): along, across and height over the skin.
    points: [Vec3; POINTS],
}

struct Model {
    density: &'static [u8],
    hairs: Vec<Hair>,
}

fn models() -> &'static [Model] {
    static MODELS: OnceLock<Vec<Model>> = OnceLock::new();
    MODELS.get_or_init(|| {
        let mut data = DATA;
        let mut take = |count: usize| {
            let (taken, rest) = data.split_at(count);
            data = rest;
            taken
        };
        let word = |bytes: &[u8]| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let short = |bytes: &[u8]| f64::from(i16::from_le_bytes([bytes[0], bytes[1]]));
        (0..word(take(4)))
            .map(|_| {
                let count = word(take(4));
                Model {
                    density: take(MAP[0] * MAP[1]),
                    hairs: (0..count)
                        .map(|_| Hair {
                            left: take(1)[0] == 1,
                            t: short(take(2)) / 10_000.0,
                            d: short(take(2)) / 1000.0,
                            points: std::array::from_fn(|_| {
                                std::array::from_fn(|_| short(take(2)) / 1000.0)
                            }),
                        })
                        .collect(),
                }
            })
            .collect()
    })
}

/// Follicles by their place in the brow, right and left.
pub(super) struct Places {
    cells: [Vec<Vec<u32>>; 2],
}

const COLUMNS: usize = 80;
const ROWS: usize = 40;

fn cell(t: f64, d: f64) -> [f64; 2] {
    let share = |value: f64, [low, high]: [f64; 2]| (value - low) / (high - low);
    [
        share(t, ALONG) * COLUMNS as f64,
        share(d, ACROSS) * ROWS as f64,
    ]
}

impl Places {
    /// `x` is the side of every follicle.
    pub fn new(zone: &Zone<BrowSpot>, x: impl Fn(usize) -> f64) -> Self {
        let mut cells = [(); 2].map(|()| vec![Vec::new(); COLUMNS * ROWS]);
        for (index, follicle) in zone.follicles.iter().enumerate() {
            let [column, row] = cell(follicle.spot.t, follicle.spot.d);
            if (0.0..COLUMNS as f64).contains(&column) && (0.0..ROWS as f64).contains(&row) {
                let side = usize::from(x(index) > 0.0);
                cells[side][row as usize * COLUMNS + column as usize].push(index as u32);
            }
        }
        Self { cells }
    }

    fn nearest(&self, zone: &Zone<BrowSpot>, left: bool, t: f64, d: f64) -> Option<usize> {
        let [column, row] = cell(t, d).map(|place| place.floor() as i64);
        let gap = |&index: &u32| {
            let spot = &zone.follicles[index as usize].spot;
            ((spot.t - t) * LENGTH).hypot(spot.d - d)
        };
        let around = (row - 2..=row + 2)
            .filter(|row| (0..ROWS as i64).contains(row))
            .flat_map(|row| (column - 2..=column + 2).map(move |column| (row, column)))
            .filter(|(_, column)| (0..COLUMNS as i64).contains(column));
        around
            .flat_map(|(row, column)| {
                &self.cells[usize::from(left)][row as usize * COLUMNS + column as usize]
            })
            .min_by(|a, b| gap(a).total_cmp(&gap(b)))
            .filter(|index| gap(index) < REACH)
            .map(|&index| index as usize)
    }
}

/// How one player wears a modelled brow.
struct Wear {
    length: f64,
    width: f64,
}

impl Wear {
    fn of(style: &BrowStyle) -> Self {
        Self {
            length: style.length,
            width: (style.thickness / 5.2).clamp(0.9, 1.18),
        }
    }

    /// Extra height (mm) of the arch.
    fn arch(style: &BrowStyle, t: f64) -> f64 {
        let u = (t - style.peak) / 0.55;
        style.offset + style.lift * (1.0 - u * u).max(-0.6)
    }
}

/// Density of the hair at a spot, 0..1.
pub(super) fn density_at(style: &BrowStyle, spot: &BrowSpot) -> f64 {
    let wear = Wear::of(style);
    let t = spot.t / wear.length;
    let d = (spot.d - Wear::arch(style, t)) / wear.width;
    let share = |value: f64, [low, high]: [f64; 2], cells: usize| {
        (value - low) / (high - low) * cells as f64 - 0.5
    };
    let (row, column) = (share(d, ACROSS, MAP[0]), share(t, ALONG, MAP[1]));
    let model = &models()[style.model];
    let read = |row: f64, column: f64| {
        let inside = (0.0..MAP[0] as f64).contains(&row) && (0.0..MAP[1] as f64).contains(&column);
        if inside {
            f64::from(model.density[row as usize * MAP[1] + column as usize]) / 255.0
        } else {
            0.0
        }
    };
    let (r, c) = (row.floor(), column.floor());
    let across = |r: f64| lerp(read(r, c), read(r, c + 1.0), column - c);
    lerp(across(r), across(r + 1.0), row - r) * style.density * style.fill.min(1.2)
}

/// Squares of the brows (0.5 mm) where a hair passes.
#[derive(Default)]
struct Covered(HashSet<(bool, i32, i32)>);

impl Covered {
    fn cell(left: bool, along: f64, across: f64) -> (bool, i32, i32) {
        let cell = |value: f64| (value / 0.5).floor() as i32;
        (left, cell(along), cell(across))
    }

    fn add(&mut self, left: bool, along: f64, across: f64) {
        self.0.insert(Self::cell(left, along, across));
    }

    fn has(&self, left: bool, along: f64, across: f64) -> bool {
        self.0.contains(&Self::cell(left, along, across))
    }
}

/// Whether a hair would grow on a scar between two points.
fn on_scar(&[from, to]: &[Vec3; 2], root: Vec3) -> bool {
    let (way, out) = (sub(to, from), sub(root, from));
    let t = (dot(out, way) / dot(way, way)).clamp(0.0, 1.0);
    // Seen from the front: the ends are not exactly on the skin.
    let [x, y, _] = sub(out, scale(way, t));
    x.hypot(y) < 0.0011
}

impl FacialHair {
    pub(super) fn modelled_brows(
        &self,
        style: &BrowStyle,
        skin: &Skin,
        scar: Option<&[Vec3; 2]>,
    ) -> StrandMesh {
        let wear = Wear::of(style);
        let hairs = &models()[style.model].hairs;
        let salt = hash_seed("modelled brows");
        let (brow_t, brow_d) = (&self.fields.brow_t[..], &self.fields.brow_d[..]);
        let mut strands = StrandBuilder::default();
        let mut covered = Covered::default();
        let reduced = (hairs.len() as f64 * REDUCED_FRACTION).round() as usize;
        let count = match skin.detail {
            Detail::Full => (hairs.len() as f64 * style.fill.max(1.0)) as usize,
            Detail::Reduced => reduced,
        };
        for (slot, hair) in hairs.iter().cycle().take(count).enumerate() {
            let [keep, width, turn, stretch, random, layer]: [f64; 6] =
                draws(skin.seed, slot, salt);
            // Sparse towards the nose, so that both brows stay apart.
            let apart = smoothstep(-0.1, 0.12, hair.t);
            if keep > lerp(0.55, 1.0, style.density) * apart * style.fill.min(1.0) {
                continue;
            }
            // Hairs of a second round grow between the others.
            let beside = if slot < hairs.len() { 0.0 } else { layer - 0.5 };
            let t = (hair.t + 0.03 * beside) * wear.length;
            let d = (hair.d + 1.2 * beside) * wear.width + Wear::arch(style, hair.t);
            let Some(follicle) = self.brow_places.nearest(&self.brow, hair.left, t, d) else {
                continue;
            };
            let follicle = &self.brow.follicles[follicle];
            let mut walker = skin.walker(&self.brow, follicle);
            if scar.is_some_and(|scar| on_scar(scar, walker.point().0)) {
                continue;
            }
            // Walks (mm) along and across the brow.
            let walk = |walker: &mut Walker, along: f64, across: f64| {
                let distance = along.hypot(across);
                if distance < 1e-4 {
                    return true;
                }
                match Axes::at(walker, brow_t, brow_d) {
                    Some(axes) => {
                        walker.head_along(axes.direction(along, across))
                            && walker.step(distance / 1000.0)
                    }
                    None => false,
                }
            };
            walk(
                &mut walker,
                (t - follicle.spot.t) * LENGTH,
                d - follicle.spot.d,
            );
            // Every player has hairs of their own.
            let (sin, cos) = ((turn - 0.5) * 0.24).sin_cos();
            let stretch = 0.88 + 0.24 * stretch;
            let mut path = vec![[0.0; 3]];
            path.extend(hair.points.map(|[along, across, height]| {
                [
                    (along * cos - across * sin) * stretch,
                    (along * sin + across * cos) * stretch,
                    height,
                ]
            }));
            let mut points = Vec::with_capacity(path.len());
            for (index, &[along, across, height]) in path.iter().enumerate() {
                if index > 0 {
                    let [a, b, _] = path[index - 1];
                    if !walk(&mut walker, along - a, across - b) {
                        break;
                    }
                }
                let (point, normal) = walker.point();
                // The hairs of the models stand out a little too much.
                let height = (height * 0.7 / 1000.0).max(CLEARANCE * index.min(1) as f64);
                points.push(add(point, scale(normal, height)));
                let before = path[index.max(1) - 1];
                for step in 0..5 {
                    let share = f64::from(step) / 5.0;
                    let [along, across] = [(along, before[0]), (across, before[1])]
                        .map(|(to, from)| lerp(to, from, share));
                    covered.add(hair.left, t * LENGTH + along, d + across);
                }
            }
            if points.len() < 3 {
                continue;
            }
            smooth(&mut points);
            let inner = 1.0 - smoothstep(0.0, 0.2, hair.t);
            let look = StrandLook {
                root: self.brow.vertex(follicle),
                random,
                kind: super::KIND_TERMINAL,
                half_width: 0.000_036 * (0.75 + 0.5 * width) * lerp(1.0, 0.85, inner),
                taper: Taper::Quadratic(0.85),
                shade: [0.6 + 0.25 * layer, 0.85 + 0.15 * layer],
            };
            strands.add(slot < reduced, &points, look, None);
        }
        if skin.detail == Detail::Full {
            self.fill_brows(style, skin, &covered, scar, &mut strands);
            self.fine_brows(style, skin, scar, &mut strands);
        }
        strands.finish(0.6, 0.19)
    }

    /// Where the hairs of the models part, between the upright ones next to the
    /// nose and the others, bare skin would show through: more grow there.
    fn fill_brows(
        &self,
        style: &BrowStyle,
        skin: &Skin,
        covered: &Covered,
        scar: Option<&[Vec3; 2]>,
        strands: &mut StrandBuilder,
    ) {
        let salt = hash_seed("filled brows");
        let chance = |spot: &BrowSpot| {
            // Never closer to each other above the nose.
            let apart = smoothstep(0.0, 0.1, spot.t);
            apart * smoothstep(0.2, 0.45, density_at(style, spot))
        };
        for (slot, _) in self.brow.accept(skin, salt, chance, |_| true) {
            let follicle = &self.brow.follicles[slot];
            let root = skin.walker(&self.brow, follicle).point().0;
            if scar.is_some_and(|scar| on_scar(scar, root)) {
                continue;
            }
            let left = root[0] > 0.0;
            if covered.has(left, follicle.spot.t * LENGTH, follicle.spot.d) {
                continue;
            }
            let look = Fine {
                length: [0.0028, 0.0055],
                height: [0.000_12, 0.000_45],
                half_width: 0.000_032,
                kind: super::KIND_TERMINAL,
                shade: [0.7, 0.95],
            };
            self.fine_hair(slot, salt, look, style, skin, strands);
        }
    }

    /// Short fine hairs that soften the edges and the head of the brow.
    fn fine_brows(
        &self,
        style: &BrowStyle,
        skin: &Skin,
        scar: Option<&[Vec3; 2]>,
        strands: &mut StrandBuilder,
    ) {
        let salt = hash_seed("fine brows");
        let chance = |spot: &BrowSpot| {
            let around = |t: f64, d: f64| {
                density_at(
                    style,
                    &BrowSpot {
                        t: spot.t + t,
                        d: spot.d + d,
                        noise: spot.noise,
                    },
                )
            };
            // Densest where the hair of the model thins out.
            let near = (around(0.03, 0.0)
                + around(-0.03, 0.0)
                + around(0.0, 1.3)
                + around(0.0, -1.3)
                + around(0.0, 0.0))
                / 5.0;
            let edge = smoothstep(0.02, 0.22, near) * (1.0 - 0.6 * smoothstep(0.35, 0.8, near));
            // Never across the bridge of the nose.
            0.6 * edge * smoothstep(-0.12, 0.04, spot.t) * style.fill.min(1.2)
        };
        for (slot, _) in self.brow.accept(skin, salt, chance, |_| true) {
            let root = skin
                .walker(&self.brow, &self.brow.follicles[slot])
                .point()
                .0;
            if scar.is_some_and(|scar| on_scar(scar, root)) {
                continue;
            }
            let look = Fine {
                length: [0.0018, 0.0042],
                height: [0.000_08, 0.000_3],
                half_width: 0.000_02,
                kind: super::KIND_FINE,
                shade: [0.8, 1.0],
            };
            self.fine_hair(slot, salt, look, style, skin, strands);
        }
    }

    /// One short hair that lies along the brow.
    fn fine_hair(
        &self,
        slot: usize,
        salt: u32,
        look: Fine,
        style: &BrowStyle,
        skin: &Skin,
        strands: &mut StrandBuilder,
    ) {
        const STEPS: usize = 3;
        let (brow_t, brow_d) = (&self.fields.brow_t[..], &self.fields.brow_d[..]);
        let follicle = &self.brow.follicles[slot];
        let BrowSpot { t, d, .. } = follicle.spot;
        let [long, turn, width, random, layer]: [f64; 5] = draws(skin.seed, slot, salt);
        let mut walker = skin.walker(&self.brow, follicle);
        let (root, _) = walker.point();
        let Some(axes) = Axes::at(&walker, brow_t, brow_d) else {
            return;
        };
        let angle = axes.growth_angle(style, t, d) + (turn - 0.5) * 0.7;
        walker.head_along(axes.direction(angle.cos(), angle.sin()));
        let step = lerp(look.length[0], look.length[1], long) / STEPS as f64;
        let mut points = vec![root];
        for index in 1..=STEPS {
            if !walker.step(step) {
                break;
            }
            let (point, normal) = walker.point();
            let height = lerp(look.height[0], look.height[1], layer) * index as f64 / STEPS as f64;
            points.push(add(point, scale(normal, height.max(CLEARANCE))));
        }
        if points.len() <= STEPS {
            return;
        }
        let look = StrandLook {
            root: self.brow.vertex(follicle),
            random,
            kind: look.kind,
            half_width: look.half_width * (0.8 + 0.4 * width),
            taper: Taper::Quadratic(0.85),
            shade: look.shade,
        };
        strands.add(false, &points, look, None);
    }
}

/// Looks of the short hairs between the modelled ones (m).
#[derive(Clone, Copy)]
struct Fine {
    length: [f64; 2],
    height: [f64; 2],
    half_width: f64,
    kind: u8,
    shade: [f64; 2],
}
