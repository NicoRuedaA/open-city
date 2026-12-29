//! From tens of thousands of hairs to some hundred strips with hairs painted
//! on them.

use face_core::{Mesh, Pigment, Randomizer, StrandMesh, srgb_to_linear};
use glam::{DVec3, Vec3};

use crate::shape::{Shape, Vertex, Weights};

/// Strips next to each other on the picture. The last ones are for thin hair
/// and for a single one.
const COLUMNS: usize = 8;
const THIN: usize = 6;
const SINGLE: usize = 7;

pub struct Strand {
    points: Vec<Vec3>,
    /// Way done (0 to 1) and light that gets to every point.
    along: Vec<f32>,
    seen: Vec<f32>,
    pub half_width: f32,
    pub random: f32,
    kind: f32,
    /// Vertex of the head under the root.
    pub root: u32,
}

impl Strand {
    /// Whether it is one of those of a braid, which are few and thick.
    pub fn is_braid(&self) -> bool {
        (2.5..3.5).contains(&self.kind)
    }

    #[cfg(test)]
    pub fn plain(points: Vec<Vec3>, random: f32) -> Self {
        let last = (points.len() - 1) as f32;
        Self {
            along: (0..points.len()).map(|k| k as f32 / last).collect(),
            seen: vec![1.0; points.len()],
            points,
            half_width: 5e-5,
            random,
            kind: 0.0,
            root: 0,
        }
    }

    pub fn length(&self) -> f32 {
        let pairs = self.points.windows(2);
        pairs.map(|pair| pair[0].distance(pair[1])).sum()
    }

    /// A point and the light that gets there.
    pub fn at(&self, along: f32) -> (Vec3, f32) {
        let next = self.along.partition_point(|&own| own < along);
        let next = next.clamp(1, self.points.len() - 1);
        let [a, b] = [self.along[next - 1], self.along[next]];
        let t = ((along - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
        (
            self.points[next - 1].lerp(self.points[next], t),
            self.seen[next - 1] + (self.seen[next] - self.seen[next - 1]) * t,
        )
    }
}

type Place<'a> = &'a dyn Fn(DVec3) -> DVec3;

/// Collect points that come one after the other into strands.
fn gather(
    points: impl Iterator<Item = ([f32; 3], f32, [f32; 4], u32)>,
    place: Place,
) -> Vec<Strand> {
    let mut list: Vec<Strand> = Vec::new();
    let mut last = f32::MAX;
    for (position, along, [half_width, random, seen, kind], root) in points {
        if along <= last {
            list.push(Strand {
                points: Vec::new(),
                along: Vec::new(),
                seen: Vec::new(),
                half_width,
                random,
                kind,
                root,
            });
        }
        last = along;
        if let Some(strand) = list.last_mut() {
            let at = place(DVec3::from(position.map(f64::from)));
            strand.points.push(at.as_vec3());
            strand.along.push(along);
            strand.seen.push(seen);
        }
    }
    list.retain(|strand| strand.points.len() > 1);
    list
}

pub fn strands(mesh: &StrandMesh, place: Place) -> Vec<Strand> {
    // Every point is there twice, one for each side of the ribbon.
    let own = mesh.vertices.iter().filter(|vertex| vertex.uv[0] < 0.5);
    let own = own.map(|v| (v.position, v.uv[1], v.surface, v.root));
    gather(own, place)
}

pub fn lashes(mesh: &Mesh, place: Place) -> Vec<Strand> {
    let own = (0..mesh.positions.len()).filter(|&v| mesh.uvs[v][0] < 0.5);
    let own = own.map(|v| {
        let [half_width, random, ..] = mesh.surface[v];
        let surface = [half_width, random, 1.0, 0.0];
        (mesh.positions[v], mesh.uvs[v][1], surface, mesh.roots[v])
    });
    gather(own, place)
}

/// Color of the hairs, one by one, as in `hair.frag` of the renderer.
pub struct Tones {
    base: [f64; 3],
    grey: [f64; 3],
    share: f64,
    dye: Option<(u8, [f64; 3])>,
}

const MELANIN: f64 = 5.888;

fn absorption(color: [f64; 3]) -> [f64; 3] {
    color.map(|value| (value.clamp(0.002, 0.98).ln() / MELANIN).powi(2))
}

fn step(from: f64, to: f64, value: f64) -> f64 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Tones {
    pub fn new(pigment: &Pigment, dye: Option<(u8, [f64; 3])>) -> Self {
        let linear = |color: [f64; 3]| absorption(color.map(srgb_to_linear));
        Self {
            base: linear(pigment.base),
            grey: linear(pigment.grey),
            share: pigment.grey_fraction,
            dye: dye.map(|(kind, color)| (kind, linear(color))),
        }
    }

    /// Of one color (sRGB) all over.
    pub fn plain(color: [f64; 3]) -> Self {
        let own = absorption(color.map(srgb_to_linear));
        Self {
            base: own,
            grey: own,
            share: 0.0,
            dye: None,
        }
    }

    /// Of a lock: grey and colored hairs mix in it.
    pub fn of_lock(&self, random: f32, along: f32, seen: f32) -> [f32; 3] {
        const HAIRS: usize = 6;
        let mut sum = Vec3::ZERO;
        for k in 0..HAIRS {
            let own = (random + k as f32 * 0.618).fract();
            sum += Vec3::from(self.of(own, along, seen));
        }
        // Some difference is left between locks.
        let own = Vec3::from(self.of(random, along, seen));
        (sum / HAIRS as f32).lerp(own, 0.2).to_array()
    }

    pub fn of(&self, random: f32, along: f32, seen: f32) -> [f32; 3] {
        let (random, t) = (f64::from(random), f64::from(along));
        let own = |by: f64, more: f64| (random * by + more).fract();
        let grey = self.share + (own(7.31, 0.137) - 0.5) * 1.8 * self.share.min(1.0 - self.share);
        let mix = |a: [f64; 3], b: [f64; 3], t: f64| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
        let mut sigma = mix(self.base, self.grey, step(0.0, 1.0, grey));
        if let Some((kind, dye)) = self.dye {
            let much = match kind {
                1 => step(0.42, 0.72, t + 0.16 * (own(9.7, 0.0) - 0.5)),
                2 if random > 0.715 => step(0.03, 0.16, t) * 0.9,
                3 => step(0.12, 0.85, t + 0.22 * (own(9.7, 0.0) - 0.5)),
                _ => 0.0,
            };
            sigma = mix(sigma, dye, much);
        }
        let much = (0.72 + 0.56 * own(3.71, 0.5)) * (1.3 - 0.3 * step(0.0, 0.3, t));
        // What is inside is darker.
        let depth = 1.25 - 0.75 * step(0.1, 0.8, 1.0 - f64::from(seen));
        sigma.map(|value| {
            ((-MELANIN * (value * much).sqrt()).exp() * depth).clamp(0.002, 0.95) as f32
        })
    }
}

/// How the strips of one kind of hair are.
#[derive(Clone, Copy)]
pub struct Cards {
    pub count: usize,
    /// Stretches of the longest ones.
    pub pieces: usize,
    /// Width (m).
    pub width: f32,
    /// Short hair takes up to so many times the strips, and none is wider than
    /// this part of its length.
    pub short: (f32, f32),
    /// Stand for one hair each, a little wider than it is.
    pub single: bool,
}

/// Strips with the color and the root of every vertex.
#[derive(Default)]
pub struct Hair {
    pub shape: Shape,
    pub colors: Vec<[f32; 4]>,
}

impl Hair {
    /// Strips that follow some of the strands, picked evenly.
    pub fn add(
        &mut self,
        strands: &[Strand],
        tones: &Tones,
        center: Vec3,
        cards: Cards,
        weights: &dyn Fn(Vec3) -> Weights,
    ) {
        if strands.is_empty() || cards.count == 0 {
            return;
        }
        // Braids are few and thick: they get strips of their own.
        let (braids, loose): (Vec<_>, Vec<_>) =
            strands.iter().partition(|strand| strand.is_braid());
        let lengths: Vec<f32> = loose.iter().map(|strand| strand.length()).collect();
        let mean = lengths.iter().sum::<f32>() / lengths.len().max(1) as f32;
        // The shortest ones do not come out.
        let least = if cards.single { 0.0 } else { mean * 0.55 };
        let loose: Vec<_> = loose
            .into_iter()
            .zip(lengths)
            .filter(|(_, length)| *length > least)
            .collect();
        let braids = braids.into_iter().map(|strand| (strand, strand.length()));
        let braids: Vec<_> = braids.collect();
        let share = if loose.is_empty() { 1.0 } else { 0.6 };
        // Short hair takes more strips, each narrower and with fewer stretches.
        let more = match cards.single {
            true => 1.0,
            false => (0.05 / mean.max(0.001)).clamp(1.0, cards.short.0),
        };
        for (list, count, wide) in [
            (&loose, (cards.count as f32 * more) as usize, 1.0),
            (&braids, (cards.count as f32 * share) as usize, 0.45),
        ] {
            let every = (list.len() as f32 / count.max(1) as f32).max(1.0);
            let some = (0..count).map(|k| ((k as f32 + 0.5) * every) as usize);
            for at in some.take_while(|&at| at < list.len()) {
                let (strand, length) = list[at];
                self.strip(strand, length, tones, center, (cards, wide), weights);
            }
        }
    }

    fn strip(
        &mut self,
        strand: &Strand,
        length: f32,
        tones: &Tones,
        center: Vec3,
        (cards, wide): (Cards, f32),
        weights: &dyn Fn(Vec3) -> Weights,
    ) {
        let number = (strand.random * 7919.0) as usize;
        let column = if cards.single {
            SINGLE
        } else if number.is_multiple_of(5) {
            THIN
        } else {
            number % THIN
        };
        let width = if cards.single {
            (strand.half_width * 2.0).max(cards.width)
        } else {
            (cards.width * wide * (length / 0.04).clamp(0.45, 1.0)).min(length * cards.short.1)
                * (0.75 + 0.5 * strand.random)
        };
        // Short hair does not need as many.
        let last = ((length / 0.018).ceil() as usize).clamp(2.min(cards.pieces), cards.pieces);
        let points: Vec<_> = (0..=last)
            .map(|k| strand.at(k as f32 / last as f32))
            .collect();
        let base = self.shape.vertices.len() as u32;
        // Strips on top of each other would flicker if they were parallel.
        let tilt = (strand.random * 37.0).fract() * 0.9 - 0.45;
        for (k, &(point, seen)) in points.iter().enumerate() {
            let along = k as f32 / last as f32;
            let way = points[(k + 1).min(last)].0 - points[k.saturating_sub(1)].0;
            let way = way.normalize_or(Vec3::NEG_Y);
            let out = (point - center).normalize_or(Vec3::Z);
            let flat = way.cross(out).normalize_or(Vec3::X);
            let side = (flat + way.cross(flat) * tilt).normalize_or(flat);
            // Light as on a round lock instead of a flat strip.
            let round = (out - way * out.dot(way)).normalize_or(out);
            let color = match cards.single {
                true => tones.of(strand.random, along, seen),
                false => tones.of_lock(strand.random, along, seen),
            };
            let taper = if cards.single {
                1.0
            } else {
                1.0 - 0.35 * along * along
            };
            for edge in [0.0, 1.0] {
                let position = point + side * (edge - 0.5) * width * taper;
                let normal = (round + side * (edge - 0.5) * 0.9 + out * 0.4).normalize_or(out);
                self.shape.vertices.push(Vertex {
                    position,
                    normal,
                    uv: [
                        (column as f32 + 0.04 + 0.92 * edge) / COLUMNS as f32,
                        0.01 + 0.98 * along,
                    ],
                    tangent: [side.x, side.y, side.z, 1.0],
                    source: strand.root,
                    weights: weights(position),
                });
                self.colors.push([color[0], color[1], color[2], 1.0]);
            }
        }
        for k in 0..last as u32 {
            let a = base + k * 2;
            let own = [a, a + 1, a + 2, a + 2, a + 1, a + 3];
            self.shape.indices.extend(own);
        }
    }
}

/// The picture of the strips: grey hairs that the colors of the vertices tint,
/// from the roots at the top to the tips.
pub fn picture(size: usize) -> Vec<[u8; 4]> {
    let mut random = Randomizer::new(20_261_227);
    let mut color = vec![0.0f32; size * size];
    let mut alpha = vec![0.0f32; size * size];
    let wide = size / COLUMNS;
    for column in 0..COLUMNS {
        let count = match column {
            SINGLE => 1,
            THIN => 9,
            _ => 34,
        };
        for _ in 0..count {
            let [a, b, c, d, e] = [0; 5].map(|_| random.next_f64() as f32);
            let single = column == SINGLE;
            let start = if single { 0.5 } else { 0.08 + 0.84 * a };
            let bend = if single { 0.0 } else { (b - 0.5) * 0.24 };
            // Hairs end at different heights, so locks have no straight end.
            let end = if single { 1.0 } else { 0.6 + 0.4 * c.sqrt() };
            let bright = if single { 1.0 } else { 0.62 + 0.5 * d };
            let thick = if single { 0.62 } else { 0.028 + 0.03 * e } * wide as f32;
            for y in 0..size {
                let t = y as f32 / size as f32;
                if t > end {
                    break;
                }
                let gather = 1.0 - 0.45 * t * t;
                let wave = (t * 7.0 + a * 40.0).sin() * 0.012;
                let at =
                    0.5 + (start - 0.5) * gather + bend * t * t + if single { 0.0 } else { wave };
                let at = at * wide as f32;
                let taper = ((end - t) / (0.3 * end)).clamp(0.0, 1.0).sqrt();
                let half = 0.5 * thick * if single { 1.0 - 0.8 * t } else { taper };
                let low = (at - half - 1.0).floor().max(0.0) as usize;
                let high = ((at + half + 1.0).ceil() as usize).min(wide - 1);
                for x in low..=high {
                    let cover = (half + 0.5 - (x as f32 + 0.5 - at).abs()).clamp(0.0, 1.0);
                    let pixel = y * size + column * wide + x;
                    if cover > 0.0 {
                        let share = if alpha[pixel] <= 0.0 { 1.0 } else { cover };
                        color[pixel] += (bright - color[pixel]) * share;
                        alpha[pixel] = alpha[pixel].max(cover);
                    }
                }
            }
        }
    }
    let mut spread: Vec<[f32; 1]> = color.iter().map(|&value| [value]).collect();
    crate::paint::fill(size, &mut spread, &alpha);
    (spread.iter().zip(&alpha))
        .map(|([value], alpha)| {
            let grey = (value.clamp(0.0, 1.0) * 255.0) as u8;
            [grey, grey, grey, (alpha * 255.0) as u8]
        })
        .collect()
}
