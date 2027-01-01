//! What does not lie on the body like cloth: shoes, backpacks, belts and caps.

use super::{Around, Fitted, Garment, GarmentKind, Model, Shell, Skin, Ties, bounds, weld};
use crate::cloth::{Support, part};
use crate::data::{GROUND, joint};
use crate::math::smoothstep;
use crate::math::{Transform, Vec3, add, cross, dot, length, lerp, normalize, scale, sub};
use crate::wardrobe::{Layer, Wearer};
use face_core::{Mesh, smooth_normals};

/// Steps of a strap between two of its fixed places.
const STEPS: usize = 6;

/// A band between things.
struct Strap {
    /// Where it goes, on the outermost cloth or wherever it is sewn to.
    path: Vec<Vec3>,
    /// Half of its width (m) at every place.
    half: Vec<f64>,
    /// 1 where it goes with the bag, 0 where it goes with the body.
    stiff: Vec<f64>,
    height: Vec<f64>,
}

impl Wearer<'_> {
    /// Shoes go around the feet, which already stand on their heels.
    pub(crate) fn shoe<'a>(&self, garment: &'a Garment) -> Fitted<'a> {
        let fit = &garment.fit;
        let (mut points, welded, triangles) = weld(&garment.shape);
        let model = self.on_heels(self.anatomy.heel);
        for side in [false, true] {
            let own: Vec<usize> = (0..points.len())
                .filter(|&v| (points[v][0] > 0.0) == side)
                .collect();
            if own.is_empty() {
                continue;
            }
            let foot = model.skin.iter();
            let foot = foot.filter(|skin| skin.left == side && skin.place[1] < 0.085);
            let foot: Vec<Vec3> = foot.map(|skin| skin.point).collect();
            let [ankle, toes] = [
                joint::LEGS[usize::from(side)][2],
                joint::TOES[usize::from(side)],
            ]
            .map(|joint| self.data.joints[joint].map(f64::from));
            let ahead = normalize([toes[0] - ankle[0], 0.0, toes[2] - ankle[2]]);
            let aside = [ahead[2], 0.0, -ahead[0]];
            let along =
                |list: &mut dyn Iterator<Item = Vec3>, way: Vec3| bounds(list.map(|p| dot(p, way)));
            let [heel, tip] = along(&mut foot.iter().copied(), ahead);
            let [low, _] = along(&mut foot.iter().copied(), [0.0, 1.0, 0.0]);
            let [near, far] = along(&mut foot.iter().copied(), aside);
            let shoe: Vec<Vec3> = own.iter().map(|&v| points[v]).collect();
            let [back, front] = bounds(shoe.iter().map(|p| p[2]));
            let [inner, outer] = bounds(shoe.iter().map(|p| p[0]));
            let size = (tip - heel + fit.room + 0.004) / (front - back);
            for v in own {
                let [x, y, z] = points[v];
                let x = (x - (inner + outer) / 2.0) * size * fit.wide;
                let across = add(
                    scale(aside, (near + far) / 2.0 + x),
                    scale(ahead, heel - 0.004 + fit.ahead + (z - back) * size),
                );
                points[v] = add(across, [0.0, low - 0.008 + fit.lift + y * size, 0.0]);
            }
        }
        let mut fitted = Fitted {
            garment,
            places: points.iter().map(|p| [-0.05, p[1] - GROUND]).collect(),
            stiff: vec![0.0; points.len()],
            points: Vec::new(),
            triangles,
            welded,
            more: Vec::new(),
        };
        for &place in &points {
            let left = place[0] > 0.0;
            let on_foot = |skin: &Skin| skin.left == left && skin.place[1] < 0.16;
            let (ties, _) = Self::ties(&model, place, on_foot);
            fitted.points.push(self.carried(&model, &ties, place).0);
        }
        fitted
    }

    /// The average body on its heels.
    fn on_heels(&self, angle: f64) -> Model {
        let turns = vec![[0.0, 0.0, 0.0, 1.0]; self.data.parts.len()];
        let turns = crate::anatomy::pitched(self.data, &self.data.joints, turns, angle);
        self.model_in(&turns, |[along, height]| along < 0.0 && height < 0.25)
    }

    /// A bag that lies on the body, in one piece, with straps around it. `under`
    /// is all that it goes over.
    pub(crate) fn hang_on<'a>(&self, garment: &'a Garment, under: &[&Layer]) -> Fitted<'a> {
        let fit = &garment.fit;
        let back = garment.kind == GarmentKind::Back;
        let (mut points, welded, triangles) = weld(&garment.shape);
        let model = self.model(None, |[along, height]| along < 0.0 && height > 0.6);
        let support = self.outermost(under);
        // It hangs from here: between the shoulder blades, or below the navel.
        let height = if back { 1.24 } else { 0.985 } + fit.lift;
        let ways = if back { -1.0 } else { 1.0 };
        let anchor = Self::seen(&model, |p| [p[0], p[1] - GROUND - height], [0.0, 0.0, ways]);
        let anchor = [0.0, height + GROUND, anchor.point[2]];
        let (ties, _) = Self::ties(&model, anchor, |_| true);
        let (at, _, _) = self.carried(&model, &ties, anchor);
        let turn = |way: Vec3| normalize(self.turned(&model, &ties, way));
        let size = 1.0 / self.anatomy.unit;
        let (up, out) = (turn([0.0, 1.0, 0.0]), turn([0.0, 0.0, ways]));
        let aside = normalize(cross(up, scale(out, ways)));
        let up = cross(scale(out, ways), aside);

        let [low, high] = bounds(points.iter().map(|p| p[1]));
        let [left, right] = bounds(points.iter().map(|p| p[0]));
        let [behind, before] = bounds(points.iter().map(|p| p[2]));
        // The side that lies on the body.
        let flat = if back { before } else { -behind };
        // Where the top of a backpack is over the place that it hangs from.
        let top = if back { 0.17 } else { (high - low) / 2.0 };
        let round = self.around_waist(&support, at, out, aside);
        let place = |[x, y, z]: Vec3| {
            let x = x - (left + right) / 2.0;
            let away = flat + z * ways;
            let (x, away) = if back {
                (x, away)
            } else {
                // Belt bags bend around the belly.
                let angle = x / round;
                let reach = round + away;
                (reach * angle.sin(), reach * angle.cos() - round)
            };
            let off = add(scale(aside, x), scale(up, y - high + top));
            add(at, scale(add(off, scale(out, away)), size))
        };
        points.iter_mut().for_each(|p| *p = place(*p));
        // Out of clothes and body.
        let lacks = |points: &[Vec3]| {
            let mut lacks: Vec<f64> = (points.iter())
                .map(|&p| support.lacks(p, part::TRUNK, fit.room))
                .collect();
            lacks.sort_by(f64::total_cmp);
            // A little may sink in: it is soft.
            lacks[lacks.len() * 97 / 100]
        };
        let near: Vec<Vec3> = {
            let least = points
                .iter()
                .map(|&p| dot(sub(p, at), out))
                .fold(f64::MAX, f64::min);
            let near = points
                .iter()
                .filter(|&&p| dot(sub(p, at), out) < least + 0.05);
            near.copied().collect()
        };
        let mut moved = 0.0;
        for _ in 0..6 {
            let now: Vec<Vec3> = near.iter().map(|&p| add(p, scale(out, moved))).collect();
            moved += lacks(&now).clamp(0.0, 0.05);
        }
        points
            .iter_mut()
            .for_each(|p| *p = add(*p, scale(out, moved)));

        let count = points.len();
        let mut fitted = Fitted {
            garment,
            places: points.iter().map(|_| [-0.05, height]).collect(),
            stiff: vec![1.0; count],
            points,
            triangles,
            welded,
            more: Vec::new(),
        };
        let sewn = |spot: Vec3| add(place(spot), scale(out, moved));
        let straps = if back {
            [-1.0, 1.0]
                .map(|side| self.shoulder_strap(&model, side, [low, high, before], &sewn))
                .into()
        } else {
            vec![self.belt(&model, height, [left, right, low, high, behind], &sewn)]
        };
        let uv = fit.strap.map_or([0.5; 2], |spot| {
            let gap = |p: &[f32; 3]| length(sub(p.map(f64::from), spot));
            let own = garment.shape.positions.iter().zip(&garment.shape.uvs);
            let next = own.min_by(|(a, _), (b, _)| gap(a).total_cmp(&gap(b)));
            next.map_or([0.5; 2], |(_, &uv)| uv)
        });
        for strap in straps {
            fitted.sew(strap, &support, uv, size);
        }
        fitted
    }

    /// A belt around the trousers. It takes the shape of the waist, and what hangs
    /// from it keeps its own.
    pub(crate) fn belted<'a>(&self, garment: &'a Garment, under: &[&Layer]) -> Fitted<'a> {
        const BINS: usize = 48;
        /// How far (m) under the waist of the trousers its middle is, and the room
        /// between both.
        const UNDER: f64 = 0.022;
        const ROOM: f64 = 0.002;
        let (points, welded, triangles) = weld(&garment.shape);
        let size = 1.0 / self.anatomy.unit;
        let height = garment.fit.waist + garment.fit.lift - UNDER;

        // The hips stand upright in their own frame.
        let (turn, shift) = self.hips();
        let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let axes = axes.map(|axis| normalize(turn.direction(axis)));
        let origin = add(turn.point([0.0; 3]), shift);
        let inwards = |p: Vec3| axes.map(|axis| dot(sub(p, origin), axis));
        let outwards =
            |p: Vec3| (0..3).fold(origin, |sum, axis| add(sum, scale(axes[axis], p[axis])));

        // What is around the waist at the height of the belt.
        let mut waist: Vec<Vec3> = Vec::new();
        let near =
            |place: [f64; 2], reach: f64| place[0] < 0.0 && (place[1] - height).abs() < reach;
        for layer in under {
            let own = layer.points.iter().zip(&layer.places);
            waist.extend(
                own.filter(|(_, place)| near(**place, 0.022))
                    .map(|(p, _)| inwards(*p)),
            );
        }
        let skin = self.data.places.iter().enumerate();
        let skin = skin.filter(|(_, place)| near(place.map(f64::from), 0.03));
        waist.extend(skin.map(|(v, _)| inwards(self.points[v])));
        let center = |list: &[Vec3]| {
            [0, 1, 2].map(|axis| {
                let [low, high] = bounds(list.iter().map(|p| p[axis]));
                (low + high) / 2.0
            })
        };
        // The longest piece is the belt itself.
        let pieces = pieces(points.len(), &triangles);
        let wide = |piece: &Vec<usize>| {
            let [low, high] = bounds(piece.iter().map(|&v| points[v][0]));
            high - low
        };
        let long = pieces.iter().map(wide).fold(0.0, f64::max);
        let ring = |piece: &Vec<usize>| wide(piece) > 0.6 * long;
        let strap: Vec<Vec3> = pieces
            .iter()
            .filter(|piece| ring(piece))
            .flatten()
            .map(|&v| points[v])
            .collect();
        let (from, to) = (center(&strap), center(&waist));

        // Distance to the middle, and height, in every direction.
        let turned = |p: Vec3, middle: Vec3| {
            let (x, z) = (p[0] - middle[0], p[2] - middle[2]);
            let turn = (x.atan2(z) / std::f64::consts::TAU).rem_euclid(1.0);
            (turn * BINS as f64, x.hypot(z))
        };
        let around = |list: &[Vec3], middle: Vec3, outer: bool| -> [Vec<f64>; 2] {
            let mut reach = vec![None::<f64>; BINS];
            let mut heights = vec![(0.0, 0.0); BINS];
            for &p in list {
                let (bin, far) = turned(p, middle);
                let k = bin as usize % BINS;
                let own = reach[k].unwrap_or(far);
                reach[k] = Some(if outer { own.max(far) } else { own.min(far) });
                heights[k] = (heights[k].0 + p[1], heights[k].1 + 1.0);
            }
            let known: Vec<usize> = (0..BINS).filter(|&k| reach[k].is_some()).collect();
            let next = |k: usize| {
                let gap = |a: usize| (a + BINS - k) % BINS;
                let best = known.iter().min_by_key(|&&a| gap(a).min(BINS - gap(a)));
                best.copied().unwrap_or(0)
            };
            let far = (0..BINS).map(|k| reach[next(k)].unwrap_or(0.15)).collect();
            let high = (0..BINS).map(|k| heights[next(k)]);
            let high = high
                .map(|(sum, count)| sum / f64::max(count, 1.0))
                .collect();
            [far, high].map(|mut values: Vec<f64>| {
                for _ in 0..3 {
                    let own = values.clone();
                    for k in 0..BINS {
                        let sides = own[(k + 1) % BINS] + own[(k + BINS - 1) % BINS];
                        values[k] = 0.5 * own[k] + 0.25 * sides;
                    }
                }
                values
            })
        };
        let at = |values: &[f64], bin: f64| {
            // The middle of a bin has its value.
            let bin = (bin - 0.5).rem_euclid(BINS as f64);
            let (k, t) = (bin as usize % BINS, bin.fract());
            values[k] + (values[(k + 1) % BINS] - values[k]) * t
        };
        let [inner, _] = around(&strap, from, false);
        let [outer, level] = around(&waist, to, true);
        let way = |bin: f64| {
            let (sin, cos) = (bin / BINS as f64 * std::f64::consts::TAU).sin_cos();
            [sin, 0.0, cos]
        };
        let spot = |bin: f64, off: f64| {
            let flat = scale(way(bin), at(&outer, bin) + ROOM * size + off);
            [to[0] + flat[0], at(&level, bin), to[2] + flat[2]]
        };

        let support = self.outermost(under);
        let mut placed = vec![[0.0; 3]; points.len()];
        for piece in &pieces {
            if ring(piece) {
                for &v in piece {
                    let (bin, far) = turned(points[v], from);
                    let mut place = spot(bin, (far - at(&inner, bin)) * size);
                    place[1] += (points[v][1] - from[1]) * size;
                    placed[v] = outwards(place);
                }
                continue;
            }
            let own: Vec<Vec3> = piece.iter().map(|&v| points[v]).collect();
            let (bin, _) = turned(center(&own), from);
            let flat = scale(way(bin), at(&inner, bin));
            let sewn = [from[0] + flat[0], from[1], from[2] + flat[2]];
            let base = spot(bin, 0.0);
            for &v in piece {
                placed[v] = outwards(add(base, scale(sub(points[v], sewn), size)));
            }
            // Out of the thighs.
            let out = outwards(add(way(bin), inwards(origin)));
            let out = sub(out, origin);
            let mut lacks: Vec<f64> = (piece.iter())
                .map(|&v| support.lacks(placed[v], part::TRUNK, ROOM * size))
                .collect();
            lacks.sort_by(f64::total_cmp);
            let moved = lacks[lacks.len() * 95 / 100].min(0.03 * size);
            for &v in piece {
                placed[v] = add(placed[v], scale(out, moved));
            }
        }
        Fitted {
            garment,
            places: vec![[-0.05, height]; points.len()],
            stiff: vec![1.0; points.len()],
            points: placed,
            triangles,
            welded,
            more: Vec::new(),
        }
    }

    /// A cap where the generator would put its own, which already fits the head and
    /// the hair.
    pub(crate) fn capped<'a>(&self, garment: &'a Garment, own: &Mesh) -> Fitted<'a> {
        let fit = &garment.fit;
        let (mut points, welded, triangles) = weld(&garment.shape);
        let size = 1.0 / self.anatomy.unit;
        let (goal, _, faces) = weld(own);
        let boxes = |list: &[Vec3]| [0, 1, 2].map(|axis| bounds(list.iter().map(|p| p[axis])));
        let (from, to) = (boxes(&points), boxes(&goal));
        let half = |[low, high]: [f64; 2]| (high - low) / 2.0;
        let middle = |all: [[f64; 2]; 3]| all.map(|[low, high]| (low + high) / 2.0);
        let (start, end) = (middle(from), middle(to));

        // How it sits: width, height and depth, up and ahead (m), and its lean.
        let sit = |p: Vec3, by: &[f64; 6]| {
            let off = [0, 1, 2].map(|axis| (p[axis] - start[axis]) * by[axis]);
            let (sin, cos) = by[5].sin_cos();
            [
                end[0] + off[0],
                end[1] + off[1] * cos - off[2] * sin + by[3],
                end[2] + off[1] * sin + off[2] * cos + by[4],
            ]
        };
        let some = |list: &[Vec3], count: usize| -> Vec<Vec3> {
            list.iter()
                .copied()
                .step_by((list.len() / count).max(1))
                .collect()
        };
        let (ours, theirs) = (some(&points, 250), some(&goal, 250));
        let apart = |by: &[f64; 6]| {
            let ours: Vec<Vec3> = ours.iter().map(|&p| sit(p, by)).collect();
            let gaps = |a: &[Vec3], b: &[Vec3]| -> f64 {
                let least = a.iter().map(|&p| {
                    let ways = b.iter().map(|&q| sub(p, q));
                    ways.map(|way| dot(way, way)).fold(f64::INFINITY, f64::min)
                });
                least.sum::<f64>() / a.len() as f64
            };
            gaps(&ours, &theirs) + gaps(&theirs, &ours)
        };
        let wide = half(to[0]) / half(from[0]);
        let mut by = [wide, wide, wide, 0.0, 0.0, 0.0];
        let mut best = apart(&by);
        let mut steps = [0.06, 0.06, 0.06, 0.012 * size, 0.012 * size, 0.12];
        for _ in 0..9 {
            for k in 0..by.len() {
                for step in [steps[k], -steps[k]] {
                    let mut other = by;
                    other[k] += step;
                    let gap = apart(&other);
                    if gap < best {
                        (by, best) = (other, gap);
                    }
                }
            }
            steps = steps.map(|step| step * 0.72);
        }
        by[0] *= fit.wide;
        by[2] *= fit.deep;
        by[3] += fit.lift * size;
        by[4] += fit.ahead * size;
        points.iter_mut().for_each(|p| *p = sit(*p, &by));

        // Over the hair, which gave way to the other one.
        let shell = Shell::new(&goal, &faces);
        let deep = to[2][0] + 1.2 * half(to[0]);
        let head = [end[0], to[1][0] + 0.02 * size, deep];
        let around = Around::new(points.len(), &triangles);
        let ways: Vec<Vec3> = points.iter().map(|&p| normalize(sub(p, head))).collect();
        let needs: Vec<f64> = (points.iter().zip(&ways))
            .map(|(&point, &way)| {
                let far = length(sub(point, head));
                let hit = shell.hit(head, way, [0.04 * size, far + 0.03 * size]);
                hit.map_or(0.0, |hit| (hit + 0.002 * size - far).max(0.0))
            })
            .collect();
        // Both sides of the cloth move together.
        let needs: Vec<f64> = (ways.iter())
            .map(|&way| {
                let beside = ways
                    .iter()
                    .zip(&needs)
                    .filter(|(other, _)| dot(**other, way) > 0.99);
                beside.fold(0.0, |most: f64, (_, &need)| most.max(need))
            })
            .collect();
        let moved = around.smoothed(needs, 3);
        for ((point, way), moved) in points.iter_mut().zip(ways).zip(moved) {
            *point = add(*point, scale(way, moved));
        }
        Fitted {
            garment,
            places: vec![[-0.05, 1.6]; points.len()],
            stiff: vec![1.0; points.len()],
            points,
            triangles,
            welded,
            more: Vec::new(),
        }
    }

    /// The skin of the trunk and what covers it, without all that has something
    /// else over it: a strap could stay between two layers.
    fn outermost(&self, layers: &[&Layer]) -> Support {
        let shells: Vec<Shell> = (layers.iter())
            .map(|layer| Shell::new(&layer.points, &layer.triangles))
            .collect();
        let mut support = Support::default();
        let mut add_free = |own: usize, point: Vec3, out: Vec3| {
            let mut others = shells.iter().enumerate().filter(|&(k, _)| k != own);
            if others.all(|(_, shell)| shell.hit(point, out, [0.0002, 0.08]).is_none()) {
                support.add(point, out, part::TRUNK);
            }
        };
        for (v, &[along, height]) in self.data.places.iter().enumerate() {
            if along < 0.06 && height > 0.7 {
                add_free(usize::MAX, self.points[v], self.normals[v].map(f64::from));
            }
        }
        let skin = self.support(|[along, height]| along < 0.06 && height > 0.7);
        for (own, layer) in layers.iter().enumerate() {
            let normals = smooth_normals(&layer.points, &layer.triangles);
            for ((&point, normal), place) in layer.points.iter().zip(normals).zip(&layer.places) {
                let normal = normal.map(f64::from);
                let out = skin.below(point, !0).map_or(normal, |(_, out)| out);
                if place[0] < 0.06 && place[1] > 0.7 && dot(out, normal) > 0.2 {
                    add_free(own, point, normal);
                }
            }
        }
        support
    }

    /// Radius (m) of the front of the waist.
    fn around_waist(&self, support: &Support, at: Vec3, out: Vec3, aside: Vec3) -> f64 {
        // How far the belly falls back 11 cm to each side.
        const ASIDE: f64 = 0.11;
        let back = [-1.0, 1.0].map(|side| {
            let start = add(add(at, scale(aside, side * ASIDE)), scale(out, 0.05));
            let mut place = start;
            for _ in 0..12 {
                let gap = -support.lacks(place, part::TRUNK, 0.0).min(0.0);
                place = sub(place, scale(out, gap.max(0.002)));
                if support.lacks(place, part::TRUNK, 0.0) > 0.0 {
                    break;
                }
            }
            0.05 - dot(sub(place, start), scale(out, -1.0))
        });
        let fall = (-(back[0] + back[1]) / 2.0).clamp(0.02, 0.09);
        ((ASIDE * ASIDE + fall * fall) / (2.0 * fall)).clamp(0.10, 0.30)
    }

    /// The skin next to the line where two measures are 0 that lies furthest in a
    /// direction.
    fn seen(model: &Model, gaps: impl Fn(Vec3) -> [f64; 2], way: Vec3) -> &Skin {
        let score = |skin: &Skin| {
            let [a, b] = gaps(skin.point);
            dot(skin.point, way) - 6.0 * (a.hypot(b) - 0.012).max(0.0)
        };
        let best = model
            .skin
            .iter()
            .max_by(|a, b| score(a).total_cmp(&score(b)));
        best.expect("a body has skin")
    }

    /// A direction on the average body, in the pose.
    fn turned(&self, model: &Model, ties: &Ties, way: Vec3) -> Vec3 {
        ties.iter().fold([0.0; 3], |sum, &(k, share)| {
            let skin = &model.skin[k as usize];
            let turn: &Transform = &self.pose[self.numbers[skin.v] as usize];
            add(sum, scale(turn.direction(skin.back.direction(way)), share))
        })
    }

    /// From the top of a backpack over a shoulder, down the chest, and under the
    /// arm back to its bottom.
    fn shoulder_strap(
        &self,
        model: &Model,
        side: f64,
        [low, high, before]: Vec3,
        sewn: &dyn Fn(Vec3) -> Vec3,
    ) -> Strap {
        let level = |p: Vec3| p[1] - GROUND;
        let on = |x: f64, height: f64, way: Vec3| {
            Self::seen(model, |p| [p[0] - side * x, level(p) - height], way)
        };
        let over =
            |x: f64, z: f64| Self::seen(model, |p| [p[0] - side * x, p[2] - z], [0.0, 1.0, 0.0]);
        let beside = |height: f64, z: f64| {
            Self::seen(model, |p| [level(p) - height, p[2] - z], [side, 0.0, 0.0])
        };
        let spine = over(0.085, 0.0).point[2];
        let ahead = [0.0, 0.0, 1.0];
        let spots = [
            (on(0.085, 1.385, [0.0, 0.0, -1.0]), 0.030),
            (over(0.090, spine - 0.03), 0.032),
            (over(0.095, spine + 0.03), 0.032),
            (on(0.105, 1.36, ahead), 0.032),
            (on(0.115, 1.28, ahead), 0.030),
            (on(0.125, 1.20, ahead), 0.024),
            (on(0.135, 1.13, ahead), 0.013),
            (beside(1.08, 0.03), 0.013),
            (beside(1.05, -0.03), 0.013),
        ];
        let start = sewn([side * 0.065, high - 0.05, before]);
        let end = sewn([side * 0.12, low + 0.07, before]);
        self.strap(start, &spots, end, 0.013)
    }

    /// From one end of a belt bag around the back to the other.
    fn belt(
        &self,
        model: &Model,
        height: f64,
        [left, right, low, high, behind]: [f64; 5],
        sewn: &dyn Fn(Vec3) -> Vec3,
    ) -> Strap {
        // At the height of its tabs.
        let height = height + (high - low) * 0.22;
        let spots: Vec<(&Skin, f64)> = (0..13)
            .map(|k| {
                let angle = (50.0 + 260.0 * k as f64 / 12.0).to_radians();
                let way = [angle.sin(), 0.0, angle.cos()];
                let across = [way[2], 0.0, -way[0]];
                let gaps = |p: Vec3| [p[1] - GROUND - height, dot(p, across)];
                (Self::seen(model, gaps, way), 0.018)
            })
            .collect();
        let tab = |x: f64| sewn([x, high - (high - low) * 0.22, behind + 0.006]);
        self.strap(tab(right - 0.004), &spots, tab(left + 0.004), 0.018)
    }

    fn strap(&self, start: Vec3, spots: &[(&Skin, f64)], end: Vec3, last: f64) -> Strap {
        let mut fixed = vec![(start, spots[0].1, 1.0, spots[0].0.place[1])];
        fixed.extend(
            spots
                .iter()
                .map(|&(skin, half)| (self.points[skin.v], half, 0.0, skin.place[1])),
        );
        fixed.push((end, last, 1.0, spots[spots.len() - 1].0.place[1]));
        let count = (fixed.len() - 1) * STEPS + 1;
        let at = |k: usize| {
            let (a, t) = (k / STEPS, (k % STEPS) as f64 / STEPS as f64);
            let b = (a + 1).min(fixed.len() - 1);
            (fixed[a], fixed[b], t)
        };
        Strap {
            path: (0..count)
                .map(at)
                .map(|(a, b, t)| lerp(a.0, b.0, t))
                .collect(),
            half: (0..count)
                .map(at)
                .map(|(a, b, t)| a.1 + (b.1 - a.1) * t)
                .collect(),
            stiff: (0..count)
                .map(at)
                .map(|(a, b, t)| a.2 + (b.2 - a.2) * t)
                .collect(),
            height: (0..count)
                .map(at)
                .map(|(a, b, t)| a.3 + (b.3 - a.3) * t)
                .collect(),
        }
    }
}

/// Points that hang together.
fn pieces(count: usize, triangles: &[[u32; 3]]) -> Vec<Vec<usize>> {
    let around = Around::new(count, triangles);
    let mut seen = vec![false; count];
    let mut all = Vec::new();
    for start in 0..count {
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        let (mut piece, mut next) = (Vec::new(), vec![start]);
        while let Some(v) = next.pop() {
            piece.push(v);
            for &n in &around.0[v] {
                if !std::mem::replace(&mut seen[n as usize], true) {
                    next.push(n as usize);
                }
            }
        }
        all.push(piece);
    }
    all
}

impl Fitted<'_> {
    /// Pull a strap tight over what is under it, and add it.
    fn sew(&mut self, strap: Strap, support: &Support, uv: [f32; 2], size: f64) {
        /// Over the cloth, and how thick it is (m).
        const OVER: f64 = 0.004;
        const THICK: f64 = 0.004;
        let Strap {
            mut path,
            half,
            stiff,
            height,
        } = strap;
        let last = path.len() - 1;
        let parts = part::TRUNK;
        for round in 0..60 {
            let own = path.clone();
            for k in 1..last {
                let middle = scale(add(own[k - 1], own[k + 1]), 0.5);
                path[k] = lerp(own[k], middle, 0.7);
                if round % 2 == 1 {
                    path[k] = support.outside(path[k], parts, OVER * size);
                }
            }
        }
        let first = self.points.len() as u32;
        for k in 0..=last {
            let along = normalize(sub(path[(k + 1).min(last)], path[k.saturating_sub(1)]));
            let out = support
                .below(path[k], parts)
                .map_or([0.0, 0.0, 1.0], |(_, out)| out);
            let out = normalize(sub(out, scale(along, dot(out, along))));
            let across = cross(along, out);
            for (aside, up) in [(-1.0, 0.0), (1.0, 0.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut place = add(path[k], scale(across, aside * half[k] * size));
                if stiff[k] < 0.5 {
                    place = support.outside(place, parts, 0.6 * OVER * size);
                }
                self.points.push(add(place, scale(out, up * THICK * size)));
                self.places.push([-0.05, height[k]]);
                self.stiff.push(smoothstep(0.0, 1.0, stiff[k]));
                self.more.push(uv);
            }
        }
        for k in 0..last as u32 {
            let ring = first + 4 * k;
            for a in 0..4 {
                let b = (a + 1) % 4;
                let [p, q, r, s] = [ring + a, ring + b, ring + 4 + b, ring + 4 + a];
                self.triangles.extend([[p, q, r], [p, r, s]]);
            }
        }
    }
}
