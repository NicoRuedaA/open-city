//! Parts of street clothes that do not lie on the body: collars that fold over,
//! hoods, cords and skirts.

use face_core::smooth_normals;

use crate::cloth::{Cloth, Fabric, Pattern, Support, part};
use crate::data::joint;
use crate::math::{Vec3, add, dot, length, lerp, normalize, scale, smoothstep, sub};
use crate::piece::Piece;
use crate::shoes::{hull, reach};
use crate::wardrobe::{Layer, Material, Rim, Wearer};

/// Marks collars, hoods and cords, which have no ribs. Must match `mesh.frag`.
pub const PLAIN: f64 = -2.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Collar {
    /// Folds over, with two points at the front: how far (m) each one goes
    /// aside, and down.
    Folded([f64; 2]),
    /// Stands around the neck.
    Standing,
}

impl Collar {
    /// Half of the distance (m) between the ends of an open one.
    pub const GAP: f64 = 0.024;
}

/// A skirt: heights (m) of waist and hem, and how much wider it gets for every
/// meter down.
#[derive(Clone, Copy)]
pub struct Skirt {
    pub waist: f64,
    pub hem: f64,
    pub flare: f64,
}

impl Skirt {
    /// To the middle of the knee.
    pub const KNEE: Self = Self {
        waist: 1.0,
        hem: 0.47,
        flare: 0.17,
    };
    pub const DRESS: Self = Self {
        waist: 1.045,
        ..Self::KNEE
    };
}

/// A smooth line through some points, in even steps of the parameter.
fn curve(points: &[[f64; 2]], count: usize) -> Vec<[f64; 2]> {
    let last = points.len() - 1;
    (0..count)
        .map(|n| {
            let place = n as f64 / (count - 1) as f64 * last as f64;
            let k = (place as usize).min(last - 1);
            let t = place - k as f64;
            let at = |k: usize| points[k.min(last)];
            let (a, b, c, d) = (at(k.max(1) - 1), at(k), at(k + 1), at(k + 2));
            [0, 1].map(|i| {
                0.5 * (2.0 * b[i]
                    + (c[i] - a[i]) * t
                    + (2.0 * a[i] - 5.0 * b[i] + 4.0 * c[i] - d[i]) * t * t
                    + (3.0 * b[i] - a[i] - 3.0 * c[i] + d[i]) * t * t * t)
            })
        })
        .collect()
}

/// Triangles between rows of points.
fn rows(layer: &mut Layer, first: u32, count: u32, across: u32, closed: bool, flip: bool) {
    let columns = if closed { count } else { count - 1 };
    for k in 0..columns {
        for row in 0..across - 1 {
            let [a, b] = [first + k * across + row, first + k * across + row + 1];
            let next = first + (k + 1) % count * across + row;
            let [c, d] = [next, next + 1];
            layer.triangles.extend(if flip {
                [[a, c, b], [b, c, d]]
            } else {
                [[a, b, c], [b, d, c]]
            });
        }
    }
}

/// Room (m) between outlines and the cloth that starts to fall around them.
const ROOM: f64 = 0.012;

/// Height, and corners from above.
type Outline = (f64, Vec<[f64; 2]>);

impl Wearer<'_> {
    /// Where the collar of a shirt is sewn on, from its front all around.
    fn neckline(&self, shirt: &Layer) -> Vec<Rim> {
        let sources = shirt.points.iter().zip(&shirt.places);
        let height = sources.map(|(&point, &[along, _])| {
            if along < 0.0 {
                (self.above_collar)(point)
            } else {
                -1.0
            }
        });
        let lines = shirt.rims(height.collect());
        let mut line = (lines.into_iter())
            .max_by(|a, b| a.len().cmp(&b.len()))
            .unwrap_or_default();
        if line.is_empty() {
            return line;
        }
        // From the front towards the left.
        let front =
            (0..line.len()).min_by(|&a, &b| line[a].turn().abs().total_cmp(&line[b].turn().abs()));
        line.rotate_left(front.unwrap_or(0));
        if line[line.len() / 4].turn() < 0.0 {
            line.reverse();
            line.rotate_right(1);
        }
        line
    }

    /// The surface of a cloth, to lay something on it.
    fn on_cloth(cloth: &Layer) -> Support {
        let mut support = Support::default();
        let normals = smooth_normals(&cloth.points, &cloth.triangles);
        for ((&point, normal), &[along, height]) in
            cloth.points.iter().zip(normals).zip(&cloth.places)
        {
            if along < 0.05 && height > 1.0 {
                support.add(point, normal.map(f64::from), part::TRUNK);
            }
        }
        support
    }

    fn plain(&self, like: &Layer) -> Layer {
        Layer {
            color: like.color,
            ..Layer::empty(like.material)
        }
    }

    /// The shirt is open in front if `open` is more than 0.
    pub(crate) fn sewn_collar(&self, shirt: &Layer, kind: Collar, open: f64) -> Layer {
        let line = self.neckline(shirt);
        let mut collar = self.plain(shirt);
        if line.is_empty() {
            return collar;
        }
        let cloth = Self::on_cloth(shirt);
        let count = line.len();
        let step = length(sub(line[1].point, line[0].point));
        let mut across = 0;
        // Its ends meet at the front, or not.
        let gap = match open > 0.0 {
            true => (Collar::GAP * 1.04 / step).round() as usize,
            false => 0,
        };
        let mut frames: Vec<[Vec3; 2]> = (0..count)
            .map(|k| {
                let along = normalize(sub(
                    line[(k + 1) % count].point,
                    line[(k + count - 1) % count].point,
                ));
                let out = line[k].out;
                [along, normalize(sub(out, scale(along, dot(out, along))))]
            })
            .collect();
        if self.varied {
            // Folds of the shirt do not go on in the stiff collar.
            for _ in 0..(0.012 / step).powi(2).clamp(2.0, 40.0) as usize {
                let own = frames.clone();
                for (k, [along, out]) in frames.iter_mut().enumerate() {
                    let (before, after) = (own[(k + count - 1) % count], own[(k + 1) % count]);
                    *along = normalize(lerp(*along, lerp(before[0], after[0], 0.5), 0.5));
                    let even = lerp(*out, lerp(before[1], after[1], 0.5), 0.5);
                    *out = normalize(sub(even, scale(*along, dot(even, *along))));
                }
            }
        }
        // Where the leaf lies on the shirt, before it is on its outside.
        let mut laid: Vec<Vec<Vec3>> = Vec::new();
        const LEAF: [(usize, f64); 5] = [
            (6, 0.0045),
            (7, 0.0045),
            (8, 0.0040),
            (9, 0.0022),
            (10, 0.0022),
        ];
        for k in gap..=count - gap {
            let rim = &line[k % count];
            let [along, out] = frames[k % count];
            let up = {
                let [a, b, c] = out;
                let [x, y, z] = along;
                let up = [b * z - c * y, c * x - a * z, a * y - b * x];
                scale(up, if up[1] < 0.0 { -1.0 } else { 1.0 })
            };
            let neck = normalize(lerp(up, [0.0, 1.0, 0.0], 0.65));
            let flat = normalize([out[0], out[1] * 0.3, out[2]]);
            let end = (k.min(count - k) - gap) as f64 * step;
            let front = smoothstep(0.085, 0.0, end);
            // Away from the ends, where the points swing apart.
            let away = scale(along, if k * 2 < count { 1.0 } else { -1.0 });
            let base = add(rim.point, add(scale(up, -0.004), scale(out, 0.0008)));
            let place = |neck_: f64, up_: f64, out_: f64, swing: f64| {
                let high = add(scale(neck, neck_), scale(up, up_));
                add(add(base, high), add(scale(flat, out_), scale(away, swing)))
            };
            let mut line: Vec<Vec3> = match kind {
                Collar::Folded(points) => {
                    let stand = 0.030 - 0.010 * front;
                    let mut leaf = 0.014 + 0.026 * front.powf(1.4);
                    let mut swing = 0.026 * front * front;
                    // How far each row of the leaf has gone aside.
                    let mut aside = [0.05, 0.15, 0.4, 0.62, 0.82];
                    if self.varied {
                        // Cut like those of shirts: straight edges that meet in
                        // a point.
                        const LONG: f64 = 0.080;
                        let near = (1.0 - end / LONG).max(0.0);
                        swing = points[0] * near;
                        leaf = 0.015 + (points[1] - 0.015) * near.powf(1.12);
                        let top = stand * 1.08;
                        let down = |height: f64| (top - height) / (top + leaf);
                        aside =
                            [stand * 1.08, stand * 0.95, stand * 0.45, 0.0, -leaf * 0.5].map(down);
                    }
                    vec![
                        place(0.0, 0.0, 0.0, 0.0),
                        place(stand * 0.5, 0.0, 0.0012, 0.0),
                        place(stand * 0.95, 0.0, 0.0018, 0.0),
                        place(stand * 1.08, 0.0, 0.0042, swing * aside[0]),
                        place(stand * 0.95, 0.0, 0.0072, swing * aside[1]),
                        place(stand * 0.45, 0.0, 0.0098, swing * aside[2]),
                        place(0.0, 0.0, 0.0098, swing * aside[3]),
                        place(0.0, -leaf * 0.5, 0.0080, swing * aside[4]),
                        place(0.0, -leaf, 0.0062, swing),
                        place(0.0, -leaf - 0.0004, 0.0046, swing),
                        place(0.0, -leaf * 0.5, 0.0052, swing * aside[4]),
                    ]
                }
                Collar::Standing => {
                    let stand = 0.046 - 0.006 * front;
                    vec![
                        place(0.0, -0.004, 0.0022, 0.0),
                        place(stand * 0.3, 0.0, 0.0034, 0.0),
                        place(stand * 0.7, 0.0, 0.0044, 0.0),
                        place(stand * 0.97, 0.0, 0.0050, 0.0),
                        place(stand, 0.0, 0.0038, 0.0),
                        place(stand * 0.97, 0.0, 0.0022, 0.0),
                        place(stand * 0.5, 0.0, 0.0012, 0.0),
                    ]
                }
            };
            if matches!(kind, Collar::Folded(_)) {
                laid.push(line.clone());
                for (row, room) in LEAF {
                    line[row] = cloth.outside(line[row], part::TRUNK, room);
                }
            }
            across = line.len();
            for (row, point) in line.into_iter().enumerate() {
                collar.points.push(point);
                collar.places.push(rim.place);
                // Way from the front, and across it for its seam.
                collar.sides.push(end);
                collar.depths.push(row as f64);
                collar.pieces.push(PLAIN);
            }
        }
        if self.varied && !laid.is_empty() {
            // It is stiff, and lies on the highest folds of the shirt.
            let near = (0.012 / step).round().max(1.0) as usize;
            for (row, _) in LEAF {
                let place = |k: usize| k * across + row;
                let way: Vec<Vec3> = (laid.iter().enumerate())
                    .map(|(k, laid)| sub(collar.points[place(k)], laid[row]))
                    .collect();
                let around =
                    |k: usize, near: usize| k.saturating_sub(near)..(k + near + 1).min(way.len());
                let most: Vec<f64> = (0..way.len())
                    .map(|k| {
                        let ways = way[around(k, near)].iter();
                        ways.map(|&way| length(way)).fold(0.0, f64::max)
                    })
                    .collect();
                for (k, laid) in laid.iter().enumerate() {
                    let ways = way[around(k, 2 * near)].iter();
                    let all = ways.fold([0.0; 3], |sum, &way| add(sum, way));
                    let most = &most[around(k, near)];
                    let far = most.iter().sum::<f64>() / most.len() as f64;
                    if length(all) > 1e-6 {
                        collar.points[place(k)] = add(laid[row], scale(normalize(all), far));
                    }
                }
                // Its edge is cut straight.
                for _ in 0..(0.020 / step).powi(2) as usize {
                    for k in 1..laid.len() - 1 {
                        let beside = [k - 1, k + 1].map(|k| collar.points[place(k)]);
                        let own = &mut collar.points[place(k)];
                        *own = lerp(*own, lerp(beside[0], beside[1], 0.5), 0.5);
                    }
                }
            }
        }
        rows(
            &mut collar,
            0,
            (count - 2 * gap) as u32 + 1,
            across as u32,
            false,
            false,
        );
        collar.outside_out(&line[gap].out);
        collar
    }

    /// A hood that lies on the back, and the cords of it.
    pub(crate) fn hood(&self, sweater: &Layer) -> Layer {
        /// Points across the roll of cloth.
        const ACROSS: usize = 26;
        let line = self.neckline(sweater);
        let mut hood = self.plain(sweater);
        if line.is_empty() {
            return hood;
        }
        let cloth = Self::on_cloth(sweater);
        let count = line.len();
        let mut step = 0.0;
        for k in 0..count {
            let rim = &line[k];
            let (before, after) = (&line[(k + count - 1) % count], &line[(k + 1) % count]);
            let along = normalize(sub(after.point, before.point));
            let out = normalize(sub(rim.out, scale(along, dot(rim.out, along))));
            let turn = rim.turn().abs();
            let back = smoothstep(1.0, 2.9, turn);
            let wave = 0.004 * (3.0 * rim.turn() + 0.6).sin() + 0.003 * (7.0 * rim.turn()).sin();
            // How far it stands out, up, and how deep it hangs.
            let wide = 0.017 + 0.050 * back + wave * back;
            let high = 0.020 + 0.022 * smoothstep(0.4, 2.2, turn) - 0.006 * back;
            let deep = 0.010 + 0.120 * back.powf(1.6);
            let flat = normalize([out[0], out[1] * 0.25, out[2]]);
            let base = add(rim.point, scale(out, -0.001));
            // The valley between the edge of the hood and the rest of it.
            let valley = 0.55 * back;
            let profile = [
                [0.0015, -0.004],
                [0.0025, high * 0.55],
                [0.0045 + wide * 0.10, high],
                [wide * 0.36, high * (1.0 - valley)],
                [wide * 0.52, high * (0.98 - 0.2 * back)],
                [wide * 0.86, high * 0.55],
                [wide, -deep * 0.15],
                [wide * 0.92, -deep * 0.60],
                [wide * 0.62, -deep * 0.95],
                [wide * 0.30, -deep],
                [0.004, -deep * 0.86],
            ];
            for (row, [away, up]) in curve(&profile, ACROSS).into_iter().enumerate() {
                let mut point = add(add(base, scale(flat, away)), [0.0, up, 0.0]);
                if row > 9 {
                    // On the sweater, thinner towards the lower edge.
                    let room = 0.004
                        + (away * 0.55).max(0.0)
                            * smoothstep(1.02, 0.55, row as f64 / ACROSS as f64);
                    point = cloth.outside(point, part::TRUNK, room);
                }
                hood.points.push(point);
                hood.places.push(rim.place);
                hood.sides.push(step);
                hood.depths.push(1.0 + row as f64);
                hood.pieces.push(PLAIN);
            }
            step += length(sub(after.point, rim.point));
        }
        // Soft folds instead of the corners of the neckline.
        for _ in 0..3 {
            let own = hood.points.clone();
            for k in 0..count {
                for row in 1..ACROSS {
                    let at = |k: usize| own[k % count * ACROSS + row];
                    let beside = lerp(at(k + count - 1), at(k + 1), 0.5);
                    hood.points[k * ACROSS + row] = lerp(at(k), beside, 0.5);
                }
            }
        }
        rows(&mut hood, 0, count as u32, ACROSS as u32, true, false);
        hood.outside_out(&line[0].out);
        for side in [-1.0, 1.0] {
            // From an eyelet at the front, over the chest.
            let start = (line.iter())
                .min_by(|a, b| {
                    let off = |rim: &Rim| (rim.turn() - side * 0.42).abs();
                    off(a).total_cmp(&off(b))
                })
                .map_or([0.0; 3], |rim| {
                    add(rim.point, scale(normalize(rim.out), 0.012))
                });
            let mut path = vec![start];
            for k in 1..24 {
                let before = path[k - 1];
                let next = add(before, [0.0005 * side, -0.0075, 0.0]);
                path.push(cloth.outside(next, part::TRUNK, 0.0032));
            }
            hood.cord(&path, 0.0026);
        }
        hood
    }

    /// Outlines of trunk and legs seen from above, every one with all that is
    /// over its height, from a place in the trunk; for the parts of the body
    /// between two heights (m) of the average one.
    fn outlines(&self, middle: Vec3, top: f64, [low, high]: [f64; 2]) -> Vec<Outline> {
        const LEVEL: f64 = 0.01;
        let mut legs: Vec<Vec3> = (self.data.places.iter().zip(self.points.iter()))
            .filter(|([along, height], _)| {
                *along < 0.0 && (low..high).contains(&f64::from(*height))
            })
            .map(|(_, &point)| sub(point, middle))
            .collect();
        legs.sort_by(|a, b| b[1].total_cmp(&a[1]));
        let mut outline: Vec<[f64; 2]> = Vec::new();
        let mut taken = 0;
        (0..90)
            .map(|level| {
                let height = top - level as f64 * LEVEL;
                let more = legs[taken..].iter().take_while(|p| p[1] > height);
                let more: Vec<[f64; 2]> = more.map(|p| [p[0], p[2]]).collect();
                taken += more.len();
                outline.extend(more);
                outline = hull(std::mem::take(&mut outline));
                (height, outline.clone())
            })
            .collect()
    }

    /// Take the lower part of a shirt out of raised legs before it falls.
    pub(crate) fn over_the_legs(&self, points: &mut [Vec3], places: &[[f64; 2]]) {
        let (hips, shift) = self.hips();
        let middle = lerp(
            self.anatomy.joints[joint::SPINE[0]],
            self.anatomy.joints[joint::SPINE[1]],
            0.5,
        );
        let middle = add(hips.point(middle), shift);
        let outlines = self.outlines(middle, 0.15, [0.45, 1.03]);
        for (point, _) in (points.iter_mut().zip(places))
            .filter(|(_, [along, height])| *along < 0.0 && *height < 1.02)
        {
            let own = sub(*point, middle);
            let near = own[0].hypot(own[2]).max(1e-6);
            let way = [own[0] / near, own[2] / near];
            let level = outlines
                .iter()
                .take_while(|(height, _)| *height > own[1])
                .last();
            let far = match level {
                Some((_, outline)) if outline.len() > 2 => reach(outline, way) + ROOM,
                _ => continue,
            };
            if far > near {
                *point = add(middle, [way[0] * far, own[1], way[1] * far]);
            }
        }
    }

    /// Where a skirt starts to fall: laid around both legs as they are, every
    /// line of it as long as it is.
    fn around_the_legs(&self, pattern: &[Vec3], around: usize, cut: Skirt) -> Vec<Vec3> {
        let (hips, shift) = self.hips();
        let posed: Vec<Vec3> = pattern
            .iter()
            .map(|&point| add(hips.point(point), shift))
            .collect();
        let waist = &posed[..around];
        let middle = scale(
            waist.iter().fold([0.0; 3], |sum, &p| add(sum, p)),
            1.0 / around as f64,
        );
        let top = waist
            .iter()
            .map(|p| p[1] - middle[1])
            .fold(f64::MIN, f64::max);
        // To a bit under the knee.
        let outlines = self.outlines(middle, top, [cut.hem - 0.11, cut.waist]);
        let mut start = posed.clone();
        for (k, &first) in posed.iter().enumerate().take(around) {
            let first = sub(first, middle);
            let near = first[0].hypot(first[2]);
            let way = [first[0] / near, first[2] / near];
            let mut path = vec![[near, first[1]]];
            for (height, outline) in outlines.iter().filter(|(height, _)| *height < first[1]) {
                let far = if outline.len() > 2 {
                    reach(outline, way)
                } else {
                    0.0
                };
                let last = path[path.len() - 1][0];
                path.push([last.max(far + ROOM), *height]);
            }
            let (mut step, mut before) = (0, 0.0);
            for row in 1..pattern.len() / around {
                let v = row * around + k;
                let long = length(sub(pattern[v], pattern[v - around]));
                let mut left = long + before;
                while step + 2 < path.len() {
                    let ([a, b], [c, d]) = (path[step], path[step + 1]);
                    let size = (c - a).hypot(d - b);
                    if left <= size {
                        break;
                    }
                    left -= size;
                    step += 1;
                }
                before = left;
                let ([a, b], [c, d]) = (path[step], path[step + 1]);
                let t = left / (c - a).hypot(d - b).max(1e-9);
                let (far, high) = (a + (c - a) * t, b + (d - b) * t);
                start[v] = add(middle, [way[0] * far, high, way[1] * far]);
            }
        }
        start
    }

    /// A tube of cloth that hangs from the waist.
    pub(crate) fn skirt(&self, cut: Skirt, color: [f64; 3], material: Material) -> Layer {
        self.hanging(cut, color, material, None)
    }

    /// An apron over other clothes: the front of a skirt, and a band around the
    /// waist.
    pub(crate) fn apron(&self, color: [f64; 3], clothes: &[&Layer]) -> Layer {
        let cut = Skirt {
            waist: 0.985,
            hem: 0.50,
            flare: 0.05,
        };
        let mut support = self.support(|[along, height]| along < 0.0 && height > 0.3);
        for cloth in clothes {
            let around = smooth_normals(&cloth.points, &cloth.triangles);
            let sources = cloth.points.iter().zip(around).zip(&cloth.places);
            for ((&point, normal), &[along, height]) in sources {
                if along < -0.02 && height > 0.3 {
                    support.add(point, normal.map(f64::from), part::TRUNK);
                }
            }
        }
        let mut apron = self.hanging(cut, color, Material::Skirt, Some(&support));
        // Cut along a line of the coarse mesh, which all rows have.
        let front = |v: u32| apron.pieces[v as usize] < 14.75 / 72.0;
        let band = |v: u32| apron.places[v as usize][1] > cut.waist - 0.041;
        let kept = |triangle: &[u32; 3]| {
            triangle.iter().all(|&v| front(v)) || triangle.iter().all(|&v| band(v))
        };
        let triangles = apron
            .triangles
            .iter()
            .filter(|t| kept(t))
            .copied()
            .collect();
        apron.triangles = triangles;
        apron.smooth_edges();
        apron
    }

    /// Tie the band of an apron over other clothes, the first one outside: it is
    /// round, and gathers their folds under it.
    pub(crate) fn tie(apron: &mut Layer, clothes: &mut [&mut Layer]) {
        const AROUND: usize = 48;
        const BAND: f64 = 0.045;
        let waist = apron.places.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let ring = || {
            let points = apron.points.iter().zip(&apron.places);
            points.filter(|(_, place)| place[1] > waist - 0.012)
        };
        let count = ring().count() as f64;
        let middle = ring().fold([0.0; 3], |sum, (&point, _)| add(sum, point));
        let middle = scale(middle, 1.0 / count);
        // Share of the way around, distance to the middle and height over it.
        let around = |point: Vec3| {
            let [x, y, z] = sub(point, middle);
            (
                (x.atan2(z) / std::f64::consts::TAU).rem_euclid(1.0),
                x.hypot(z),
                y,
            )
        };
        let mut wide = [0.0f64; AROUND];
        for (&point, _) in ring() {
            let (turn, far, _) = around(point);
            let own = &mut wide[(turn * AROUND as f64) as usize % AROUND];
            *own = own.max(far);
        }
        for _ in 0..6 {
            let own = wide;
            for (k, value) in wide.iter_mut().enumerate() {
                let beside = own[(k + 1) % AROUND] + own[(k + AROUND - 1) % AROUND];
                *value = own[k] * 0.5 + beside * 0.25;
            }
        }
        let wide = |turn: f64| {
            let place = (turn * AROUND as f64 - 0.5).rem_euclid(AROUND as f64);
            let k = place as usize % AROUND;
            wide[k] + (wide[(k + 1) % AROUND] - wide[k]) * place.fract()
        };
        let put = |point: &mut Vec3, far: f64, wanted: f64| {
            for axis in [0, 2] {
                point[axis] = middle[axis] + (point[axis] - middle[axis]) * wanted / far;
            }
        };
        for (point, place) in apron.points.iter_mut().zip(&apron.places) {
            let (turn, far, _) = around(*point);
            let share = 1.0 - smoothstep(0.4 * BAND, 1.6 * BAND, waist - place[1]);
            put(point, far, far + (wide(turn) - far) * share);
        }
        for (under, cloth) in clothes.iter_mut().enumerate() {
            for (point, place) in cloth.points.iter_mut().zip(&cloth.places) {
                let (turn, far, over) = around(*point);
                if place[0] >= 0.0 || !(-0.2..0.1).contains(&over) {
                    continue;
                }
                // Below, as far as the band is round; above, the shirt comes
                // out over it little by little.
                let loose = 0.8 * (over - 0.004).max(0.0) + 0.7 * (-over - 0.5 * BAND).max(0.0);
                let limit = wide(turn) - 0.005 - 0.004 * under as f64 + loose;
                if far > limit {
                    put(point, far, limit);
                }
            }
        }
    }

    /// Cloth that hangs from the waist over the body, or over what it wears.
    fn hanging(
        &self,
        cut: Skirt,
        color: [f64; 3],
        material: Material,
        worn: Option<&Support>,
    ) -> Layer {
        const AROUND: usize = 72;
        const STEP: f64 = 0.020;
        use std::f64::consts::TAU;
        let joints = &self.anatomy.joints;
        let spine = joint::SPINE.map(|k| joints[k]);
        let middle = spine[0][2];
        // How far trunk and legs reach on every side, at some height or above.
        let bin = |point: Vec3| {
            let turn = point[0].atan2(point[2] - middle) / TAU;
            (turn.rem_euclid(1.0) * AROUND as f64) as usize % AROUND
        };
        let count = ((cut.waist - cut.hem) / STEP).round() as usize + 1;
        let height = |row: usize| cut.waist - row as f64 * STEP;
        let mut reach = vec![[0.0f64; AROUND]; count];
        // Where those heights are on this body.
        let mut levels = vec![(0.0, 0.0f64); count];
        for (v, place) in self.data.places.iter().enumerate() {
            let [along, high] = place.map(f64::from);
            let near = (cut.hem - 0.012..=cut.waist + 0.012).contains(&high);
            if along > 0.0 || !near || self.numbers[v] == u32::MAX {
                continue;
            }
            let point = self.anatomy.points[self.numbers[v] as usize];
            let row = ((cut.waist - high) / STEP)
                .round()
                .clamp(0.0, count as f64 - 1.0);
            let level = &mut levels[row as usize];
            *level = (level.0 + point[1], level.1 + 1.0);
            let own = &mut reach[row as usize][bin(point)];
            *own = own.max(point[0].hypot(point[2] - middle));
        }
        // As a line, which does not follow the bumps of the body.
        let (top, bottom) = {
            let level = |rows: std::ops::Range<usize>| {
                let own = levels[rows].iter();
                let (sum, points) = own.fold((0.0, 0.0), |s, l| (s.0 + l.0, s.1 + l.1));
                sum / points
            };
            // Three rows at each end, whose middles are the second ones.
            let (high, low) = (level(0..3), level(count - 3..count));
            let step = (high - low) / (count - 3) as f64;
            (high + step, low - step)
        };
        let size = (top - bottom) / (cut.waist - cut.hem);
        for row in 0..count {
            // Few points in a row: the empty places take those beside them.
            for _ in 0..8 {
                let own = reach[row];
                for k in 0..AROUND {
                    if own[k] == 0.0 {
                        reach[row][k] = own[(k + 1) % AROUND].max(own[(k + AROUND - 1) % AROUND]);
                    }
                }
            }
            if row > 0 {
                let above = reach[row - 1];
                for (own, above) in reach[row].iter_mut().zip(above) {
                    *own = own.max(above);
                }
            }
        }
        for row in &mut reach {
            for _ in 0..5 {
                let own = *row;
                for k in 0..AROUND {
                    let beside = own[(k + 1) % AROUND] + own[(k + AROUND - 1) % AROUND];
                    row[k] = (own[k] * 0.5 + beside * 0.25).max(own[k] - 0.002);
                }
            }
        }
        let mut pattern = Vec::with_capacity(AROUND * count);
        for (row, reach) in reach.iter().enumerate() {
            let down = cut.waist - height(row);
            for (k, reach) in reach.iter().enumerate() {
                let turn = (k as f64 + 0.5) / AROUND as f64 * TAU;
                let wave = 0.055 * smoothstep(0.05, 0.45, down) * (7.0 * turn + 0.8).sin();
                let wide = reach
                    + 0.004
                    + 0.005 * smoothstep(0.0, 0.05, down)
                    + cut.flare * down * size * (1.0 + wave * 2.0);
                let level = top - down * size;
                pattern.push([wide * turn.sin(), level, middle + wide * turn.cos()]);
            }
        }
        let mut triangles = Vec::new();
        for row in 0..count as u32 - 1 {
            for k in 0..AROUND as u32 {
                let at = |row: u32, k: u32| row * AROUND as u32 + k % AROUND as u32;
                let [a, b, c, d] = [
                    at(row, k),
                    at(row, k + 1),
                    at(row + 1, k),
                    at(row + 1, k + 1),
                ];
                // Diagonals in both ways, or it would hang askew.
                triangles.extend(if (row + k) % 2 == 0 {
                    [[a, c, b], [b, c, d]]
                } else {
                    [[a, c, d], [a, d, b]]
                });
            }
        }
        let piece = Piece::free(pattern.len(), triangles);

        let mut start = self.around_the_legs(&pattern, AROUND, cut);
        if let Some(worn) = worn {
            for point in &mut start[..AROUND] {
                *point = worn.outside(*point, part::TRUNK, 0.005);
            }
        }
        let free: Vec<f64> = (0..pattern.len())
            .map(|v| if v < AROUND { 0.0 } else { 1.0 })
            .collect();
        let own_support;
        let support = match worn {
            Some(worn) => worn,
            None => {
                own_support = self.support(|[along, _]| along < 0.0);
                &own_support
            }
        };
        let touches = vec![part::TRUNK | part::LEFT_LEG | part::RIGHT_LEG; pattern.len()];
        let fabric = Fabric {
            thickness: 0.006,
            stiffness: 0.35,
            steps: 300,
        };
        let fitted = vec![0.0; pattern.len()];
        let normals = smooth_normals(&start, &piece.triangles);
        let own = Pattern {
            points: &pattern,
            worn: &start,
            fitted: &fitted,
        };
        let mut cloth = Cloth::new(
            &piece.triangles,
            &own,
            start.clone(),
            free.clone(),
            touches.clone(),
        );
        cloth.take_out(&normals, support, fabric.thickness);
        cloth.settle(support, fabric);
        let mut points = piece.refined(&cloth.points);
        if self.fine {
            let half = |a: f64, b: f64| (a + b) / 2.0;
            let finer = Pattern {
                points: &piece.refined(&pattern),
                worn: &piece.refined(&start),
                fitted: &piece.spread(&fitted, half),
            };
            let free = piece.spread(&free, |a, b| if a * b > 0.0 { half(a, b) } else { 0.0 });
            let touches = piece.spread(&touches, |a, b| a | b);
            let mut cloth = Cloth::new(&piece.fine, &finer, points, free, touches);
            cloth.settle(
                support,
                Fabric {
                    steps: 72,
                    ..fabric
                },
            );
            cloth.clear(support, fabric.thickness * 0.75);
            points = cloth.points;
        }
        // From here on heights are those of the standard body.
        let mut rest = piece.refined(&pattern);
        for point in &mut rest {
            point[1] = cut.waist - (top - point[1]) / size;
        }
        Layer {
            points,
            triangles: piece.fine.clone(),
            places: rest.iter().map(|p| [-1.5 - p[0], p[1]]).collect(),
            sides: vec![cut.hem; rest.len()],
            depths: rest.iter().map(|p| cut.waist - p[1]).collect(),
            // Share of the way around to the middle of the back, on both sides.
            pieces: (rest.iter())
                .map(|p| (p[0].atan2(p[2] - middle) / TAU).abs())
                .collect(),
            rests: rest,
            color,
            ..Layer::empty(material)
        }
    }
}

impl Layer {
    /// Straighten the edges, where nothing holds the cloth on one side.
    fn smooth_edges(&mut self) {
        let mut sides = std::collections::HashMap::new();
        for &[a, b, c] in &self.triangles {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                *sides.entry((from.min(to), from.max(to))).or_insert(0) += 1;
            }
        }
        let mut beside: std::collections::BTreeMap<u32, Vec<u32>> = Default::default();
        for ((a, b), _) in sides.into_iter().filter(|&(_, count)| count == 1) {
            beside.entry(a).or_default().push(b);
            beside.entry(b).or_default().push(a);
        }
        // Corners stay: the way there and the way on are not the same.
        beside.retain(|&v, others| {
            others.sort_unstable();
            let &mut [a, b] = &mut others[..] else {
                return false;
            };
            let way = |v: u32| {
                let [turn, height] = self.places[v as usize];
                [turn, height, self.pieces[v as usize]]
            };
            let [here, a, b] = [way(v), way(a), way(b)];
            let [to, from] = [sub(here, a), sub(b, here)];
            dot(to, from) > 0.5 * length(to) * length(from)
        });
        for _ in 0..10 {
            let moved: Vec<(u32, Vec3)> = (beside.iter())
                .map(|(&v, others)| {
                    let [a, b] = [others[0], others[1]].map(|v| self.points[v as usize]);
                    let middle = scale(add(a, b), 0.5);
                    (v, scale(add(self.points[v as usize], middle), 0.5))
                })
                .collect();
            for (v, point) in moved {
                self.points[v as usize] = point;
            }
        }
    }

    /// Turn the triangles around if the first ones look inside.
    fn outside_out(&mut self, out: &Vec3) {
        let normals = smooth_normals(&self.points, &self.triangles);
        // The third row is on the outside of collars and hoods.
        let first = normals.get(4).map_or([0.0; 3], |n| n.map(f64::from));
        if dot(first, *out) < 0.0 {
            for triangle in &mut self.triangles {
                triangle.swap(1, 2);
            }
        }
    }

    /// A round cord with a knot at its end.
    fn cord(&mut self, path: &[Vec3], radius: f64) {
        const SIDES: usize = 8;
        let first = self.points.len() as u32;
        let last = path.len() - 1;
        for (k, &point) in path.iter().enumerate() {
            let along = normalize(sub(path[(k + 1).min(last)], path[k.max(1) - 1]));
            let side = normalize(sub([0.0, 0.0, 1.0], scale(along, along[2])));
            let other = {
                let ([a, b, c], [x, y, z]) = (along, side);
                [b * z - c * y, c * x - a * z, a * y - b * x]
            };
            let wide = match last - k {
                0 => 0.2,
                1 | 2 => 1.7,
                _ => 1.0,
            };
            for n in 0..SIDES {
                let (sin, cos) = (n as f64 / SIDES as f64 * std::f64::consts::TAU).sin_cos();
                let out = add(scale(side, cos), scale(other, sin));
                self.points.push(add(point, scale(out, radius * wide)));
                self.places.push([-1.0, 1.4]);
                self.sides.push(k as f64 * 0.0075);
                self.depths.push(-1.0);
                self.pieces.push(PLAIN);
            }
        }
        for k in 0..last as u32 {
            for n in 0..SIDES as u32 {
                let at = |k: u32, n: u32| first + k * SIDES as u32 + n % SIDES as u32;
                let [a, b, c, d] = [at(k, n), at(k, n + 1), at(k + 1, n), at(k + 1, n + 1)];
                self.triangles.extend([[a, c, b], [b, c, d]]);
            }
        }
    }
}
