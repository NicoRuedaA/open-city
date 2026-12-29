//! Hair as closed locks with a thickness instead of flat strips: each one
//! follows the hairs of the generated haircut that grow around it, in several
//! layers from wide to thin.
//!
//! The shape of a lock, its layers and their sizes come from
//! `NPC/Taller/pelo` of personas-3d by Cdevida (`construye.py`, `melenas.py`
//! and `peinados.py`), where they were made for four people. Here they take
//! their way from the hairs, so they are for every haircut.

use face_core::Randomizer;
use glam::Vec3;

use crate::hair::{Hair, Strand, Tones};
use crate::shape::{Vertex, Weights};

/// Hair that is shorter (m) has no locks.
const SHORT: f32 = 0.035;
/// Neither has hair that goes so many times as far as from its root to its tip:
/// curls would become straight, and an afro would get spikes.
const CURLY: f32 = 1.35;

/// Whether a hair can be a part of a lock.
pub fn has_way(strand: &Strand) -> bool {
    let length = strand.length();
    let straight = strand.at(0.0).0.distance(strand.at(1.0).0);
    !strand.is_braid() && length > SHORT && length < straight * CURLY
}

/// Distance between locks, width and thickness (m).
type Layer = [f32; 3];

/// Of hair of some 6 cm, and of hair that hangs down.
const OF_SHORT: [Layer; 4] = [
    [0.0115, 0.0150, 0.0056],
    [0.0085, 0.0100, 0.0044],
    [0.0075, 0.0056, 0.0030],
    [0.0095, 0.0030, 0.0016],
];
const OF_LONG: [Layer; 4] = [
    [0.0170, 0.0330, 0.0085],
    [0.0135, 0.0200, 0.0065],
    [0.0125, 0.0100, 0.0042],
    [0.0150, 0.0032, 0.0016],
];
/// Which layer has its turn, until there are enough triangles.
const TURNS: [usize; 10] = [0, 1, 0, 2, 1, 3, 0, 1, 2, 0];

/// Where the locks grow.
pub struct Head<'a> {
    pub center: Vec3,
    /// Points of the hat, which presses the hair under it.
    pub hat: &'a [Vec3],
    pub weights: &'a dyn Fn(Vec3) -> Weights,
}

impl Head<'_> {
    /// From 0 far from the hat to 1 next to it.
    fn pressed(&self, point: Vec3) -> f32 {
        let near = |least: f32, own: &Vec3| least.min(own.distance_squared(point));
        1.0 - smooth(0.018, 0.034, self.hat.iter().fold(f32::MAX, near).sqrt())
    }
}

/// How many locks there are, and how fine.
#[derive(Clone, Copy)]
pub struct Locks {
    /// Triangles of all of them.
    pub triangles: usize,
    /// Rings of the longest ones, and how many more there are for every meter.
    pub rings: (usize, f32),
    pub sides: usize,
    /// Fewer locks are wider.
    pub wide: f32,
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The way of a lock, with what it takes from the hairs.
struct Guide {
    points: Vec<Vec3>,
    seen: Vec<f32>,
    length: f32,
    random: f32,
    root: u32,
}

/// Points of every way before the lock is cut into rings.
const STEPS: usize = 16;

impl Guide {
    /// Along the hairs that grow around one and go the same way.
    fn around(own: &Strand, near: f32, all: &[(&Strand, Vec3, Vec3)]) -> Self {
        let (root, tip) = (own.at(0.0).0, own.at(1.0).0);
        let way = tip - root;
        let same = all.iter().filter(|(_, other, end)| {
            let other_way = *end - *other;
            other.distance_squared(root) < near * near
                && other_way.dot(way) > 0.8 * other_way.length() * way.length()
        });
        // Enough of them for a smooth way.
        let same: Vec<_> = same.take(48).map(|(strand, ..)| *strand).collect();
        let mut points = Vec::with_capacity(STEPS + 1);
        let mut seen = Vec::with_capacity(STEPS + 1);
        for step in 0..=STEPS {
            let along = step as f32 / STEPS as f32;
            let (mut point, mut light) = own.at(along);
            for strand in &same {
                let (other, own) = strand.at(along);
                point += other;
                light += own;
            }
            let count = (same.len() + 1) as f32;
            points.push(point / count);
            seen.push(light / count);
        }
        let length = points.windows(2).map(|pair| pair[0].distance(pair[1]));
        Self {
            length: length.sum(),
            points,
            seen,
            random: own.random,
            root: own.root,
        }
    }

    fn at(&self, along: f32) -> (Vec3, f32) {
        let place = along * STEPS as f32;
        let k = (place as usize).min(STEPS - 1);
        let t = place - k as f32;
        (
            self.points[k].lerp(self.points[k + 1], t),
            self.seen[k] + (self.seen[k + 1] - self.seen[k]) * t,
        )
    }
}

/// Add locks along hairs. They take turns from the widest to the thinnest
/// layer, each one spread evenly over the head.
pub fn add(hair: &mut Hair, strands: &[&Strand], tones: &Tones, head: &Head, locks: Locks) {
    if strands.is_empty() {
        return;
    }
    let mut all: Vec<_> = (strands.iter())
        .map(|strand| (*strand, strand.at(0.0).0, strand.at(1.0).0))
        .collect();
    let mut random = Randomizer::new(413);
    // In no order, but always the same one.
    for k in (1..all.len()).rev() {
        all.swap(k, (random.next_f64() * (k + 1) as f64) as usize);
    }
    let mean = strands.iter().map(|own| own.length()).sum::<f32>() / strands.len() as f32;
    let hangs = smooth(0.06, 0.16, mean);
    let layers: [Layer; 4] = std::array::from_fn(|layer| {
        std::array::from_fn(|k| {
            OF_SHORT[layer][k] + (OF_LONG[layer][k] - OF_SHORT[layer][k]) * hangs
        })
    });
    // Always the one that is the farthest from those that are already there, so
    // that they are evenly spread wherever they end.
    let mut waiting = std::array::from_fn::<_, 4, _>(|layer| {
        let [apart, ..] = layers[layer];
        let mut gaps = vec![f32::MAX; all.len()];
        let mut next = layer.min(all.len() - 1);
        let mut own = Vec::new();
        // No layer has more than would take all the triangles.
        while own.len() < locks.triangles / 24 {
            let (strand, root, _) = all[next];
            own.push(strand);
            let mut far = 0.0;
            for (k, (gap, (_, other, _))) in gaps.iter_mut().zip(&all).enumerate() {
                *gap = gap.min(other.distance_squared(root));
                if *gap > far {
                    (far, next) = (*gap, k);
                }
            }
            if far < apart * apart {
                break;
            }
        }
        own.into_iter()
    });
    let mut left = locks.triangles;
    for layer in TURNS.into_iter().cycle() {
        if waiting.iter().all(|own| own.len() == 0) {
            break;
        }
        let Some(strand) = waiting[layer].next() else {
            continue;
        };
        let [_, wide, thick] = layers[layer];
        let guide = Guide::around(strand, wide * 0.5, &all);
        let (most, more) = locks.rings;
        let rings = (5 + (guide.length * more) as usize).min(most);
        let sides = if layer < 2 {
            locks.sides
        } else {
            6.min(locks.sides)
        };
        let count = 2 * sides * (rings - 2);
        if count > left {
            break;
        }
        left -= count;
        let own = Lock {
            rings,
            sides,
            wide: wide * locks.wide / 2.0,
            thick: thick * locks.wide.sqrt() / 2.0,
            over: 0.0016 * layer as f32,
            // Hats with fewer triangles are nearer to the head.
            under: 0.003 * locks.wide * locks.wide,
            sharp: if layer < 2 { 4.0 } else { 2.6 },
        };
        own.draw(hair, &guide, tones, head);
    }
}

struct Lock {
    rings: usize,
    sides: usize,
    /// Half of its width and of its thickness (m).
    wide: f32,
    thick: f32,
    /// How far it is over its hairs (m).
    over: f32,
    /// How far it is under them if there is a hat (m).
    under: f32,
    /// Those with larger numbers get thin later.
    sharp: f32,
}

impl Lock {
    fn draw(&self, hair: &mut Hair, guide: &Guide, tones: &Tones, head: &Head) {
        let center = head.center;
        let base = hair.shape.vertices.len() as u32;
        let last = self.rings - 1;
        let own = guide.random;
        let size = 0.75 + 0.45 * (own * 13.0).fract();
        // Short ones are slender, for them not to look like leaves.
        let most = 0.075 + 0.105 * smooth(0.05, 0.14, guide.length);
        let wide = (self.wide * size).min(guide.length * most);
        let thick = (self.thick * size).min(guide.length * most * 0.5);
        let roll = ((own * 37.0).fract() - 0.5) * 0.5;
        for ring in 0..=last {
            let along = ring as f32 / last as f32;
            let (point, seen) = guide.at(along);
            let step = 0.5 / last as f32;
            let way = guide.at((along + step).min(1.0)).0 - guide.at((along - step).max(0.0)).0;
            let way = way.normalize_or(Vec3::NEG_Y);
            // Away from the head, and from the neck under it.
            let from = Vec3::new(center.x, center.y.min(point.y + 0.02), center.z);
            let out = point - from;
            let out = (out - way * out.dot(way)).normalize_or(Vec3::Z);
            let side = way.cross(out);
            let (sin, cos) = (roll * along.powf(1.3)).sin_cos();
            let (side, front) = (side * cos + out * sin, out * cos - side * sin);
            let end = ring == 0 || ring == last;
            let share = if end {
                0.0
            } else {
                let root = 0.30 + 0.70 * smooth(-0.02, 0.20, along);
                root * (1.0 - along.powf(self.sharp)).max(0.0).powf(0.75) + 0.012
            };
            let (a, h) = (wide * share, thick * share);
            // Under a hat they only have an inner side.
            let free = 1.0 - head.pressed(point);
            let over = self.over * smooth(0.0, 0.3, along) * free - self.under * (1.0 - free);
            let point = point + front * over;
            let color = Vec3::from(tones.of_lock(own, along, seen));
            // Some difference between locks, and dark where they grow.
            let light = (0.85 + 0.30 * (own * 71.0).fract())
                * (0.66 + 0.34 * smooth(0.0, 0.05, along * guide.length));
            let color = (color * light).clamp(Vec3::splat(0.002), Vec3::splat(0.95));
            for k in 0..if end { 1 } else { self.sides } {
                let (sin, cos) = (k as f32 / self.sides as f32 * std::f32::consts::TAU).sin_cos();
                // Its back is flat.
                let up = if sin < 0.0 { 0.45 * sin } else { sin * free };
                let position = point + side * (a * cos) + front * (h * up);
                let normal = if end {
                    front
                } else {
                    (side * (h * cos) + front * (a * sin)).normalize_or(front)
                };
                hair.shape.vertices.push(Vertex {
                    position,
                    normal,
                    // The same hairs go and come back on the inner side.
                    uv: [
                        own * 5.0 + cos * wide / PICTURE[0],
                        own * 3.0 + along * guide.length / PICTURE[1],
                    ],
                    tangent: [side.x, side.y, side.z, 1.0],
                    source: guide.root,
                    weights: (head.weights)(position),
                });
                hair.colors.push([color.x, color.y, color.z, 1.0]);
            }
        }
        let sides = self.sides as u32;
        let first = |ring: u32| base + 1 + (ring - 1) * sides;
        let close = base + 1 + (last as u32 - 1) * sides;
        for k in 0..sides {
            let next = (k + 1) % sides;
            hair.shape
                .indices
                .extend([base, first(1) + k, first(1) + next]);
            for ring in 1..last as u32 - 1 {
                let (a, b) = (first(ring) + k, first(ring) + next);
                let (c, d) = (a + sides, b + sides);
                hair.shape.indices.extend([a, c, b, b, c, d]);
            }
            let end = first(last as u32 - 1);
            hair.shape.indices.extend([end + k, close, end + next]);
        }
    }
}

/// Width and height (m) of what the picture of the locks shows.
const PICTURE: [f32; 2] = [0.045, 0.35];

/// The picture of the locks: grey hairs next to each other that go on over its
/// edges.
pub fn picture(size: usize) -> Vec<[u8; 3]> {
    let mut random = Randomizer::new(20_261_229);
    let mut light = vec![0.70f32; size * size];
    // From wide soft ones to single hairs.
    for (count, half, much) in [(26, 0.030, 0.10), (90, 0.009, 0.13), (420, 0.0022, 0.20)] {
        for _ in 0..count {
            let [at, start, long, own, bend] = [0; 5].map(|_| random.next_f64() as f32);
            let long = 0.35 + 0.65 * long;
            let much = much * (own * 2.0 - 1.0);
            let half = half * size as f32;
            for y in 0..size {
                let t = (y as f32 / size as f32 - start).rem_euclid(1.0) / long;
                if t >= 1.0 {
                    continue;
                }
                let fade = (t * (1.0 - t) * 4.0).min(1.0);
                // Whole waves, for both ends to meet.
                let turn = (y as f32 / size as f32 + bend) * std::f32::consts::TAU;
                let middle = (at + 0.012 * turn.sin()) * size as f32;
                let reach = (half * 2.0).ceil() as i32;
                for x in -reach..=reach {
                    let place = middle.floor() + x as f32;
                    let gap = (place + 0.5 - middle) / half.max(0.5);
                    let share = (-gap * gap).exp() * fade * much;
                    let x = place.rem_euclid(size as f32) as usize % size;
                    light[y * size + x] += share;
                }
            }
        }
    }
    let byte = |value: f32| (value.clamp(0.12, 1.0) * 255.0) as u8;
    light.into_iter().map(|value| [byte(value); 3]).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn locks_are_closed_and_look_outwards() {
        let strands: Vec<Strand> = (0..400)
            .map(|k| {
                let turn = k as f32 * 2.399;
                let root = Vec3::new(turn.sin() * 0.08, 1.7, turn.cos() * 0.08);
                let points = (0..=8).map(|step| {
                    let along = step as f32 / 8.0;
                    root * Vec3::new(1.0 + 0.2 * along, 1.0, 1.0 + 0.2 * along)
                        - Vec3::Y * 0.2 * along
                });
                Strand::plain(points.collect(), (k as f32 * 0.618).fract())
            })
            .collect();
        let strands: Vec<&Strand> = strands.iter().collect();
        let mut hair = Hair::default();
        let locks = Locks {
            triangles: 4_000,
            rings: (10, 16.0),
            sides: 8,
            wide: 1.0,
        };
        let center = Vec3::new(0.0, 1.7, 0.0);
        let one = |_: Vec3| -> Weights { ([5, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]) };
        let tones = Tones::plain([0.2, 0.1, 0.05]);
        let head = Head {
            center,
            hat: &[],
            weights: &one,
        };
        add(&mut hair, &strands, &tones, &head, locks);
        let count = hair.shape.triangles();
        assert!((1_000..=4_000).contains(&count), "{count} triangles");
        // Every side of a triangle is that of another one, the other way round.
        let mut inwards = 0;
        let mut sides: HashMap<(u32, u32), i32> = HashMap::new();
        for triangle in hair.shape.indices.as_chunks::<3>().0 {
            for k in 0..3 {
                let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
                *sides.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
            }
            let [a, b, c] = triangle.map(|v| hair.shape.vertices[v as usize]);
            let own = (b.position - a.position).cross(c.position - a.position);
            let normal = a.normal + b.normal + c.normal;
            inwards += usize::from(own.dot(normal) <= 0.0);
        }
        // Only at their ends, where all sides look to the front.
        assert!(inwards * 20 < count, "{inwards} triangles look inwards");
        assert!(sides.values().all(|&sum| sum == 0));
        // Under a hat nothing is farther out than the hairs.
        let along = |own: &&Strand| [0.0, 0.25, 0.5, 0.75, 1.0].map(|along| own.at(along).0);
        let hat: Vec<Vec3> = strands.iter().flat_map(along).collect();
        let mut under = Hair::default();
        add(
            &mut under,
            &strands,
            &tones,
            &Head { hat: &hat, ..head },
            locks,
        );
        let out = |own: &Vertex| (own.position - center).with_y(0.0).length();
        let far = |hair: &Hair| hair.shape.vertices.iter().map(out).fold(0.0, f32::max);
        assert!(far(&under) < 0.0963, "{} m", far(&under));
        assert!(far(&hair) > far(&under) + 0.002, "{} m", far(&hair));
    }

    #[test]
    fn the_picture_goes_on_over_its_edges() {
        const SIZE: usize = 128;
        let own = picture(SIZE);
        let gap = |a: usize, b: usize| own[a][0].abs_diff(own[b][0]) as usize;
        let edge: usize = (0..SIZE).map(|x| gap(x, (SIZE - 1) * SIZE + x)).sum();
        let inside: usize = (0..SIZE).map(|x| gap(40 * SIZE + x, 41 * SIZE + x)).sum();
        assert!(
            edge < inside * 2 + SIZE,
            "{edge} at the edge, {inside} inside"
        );
    }
}
