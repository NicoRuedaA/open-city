//! Pieces cut out of the surface of the body: the topology of a garment.

use std::collections::HashMap;

use face_core::table::Table;

use crate::math::{Vec3, lerp};

/// A piece of the surface. It is the same for every body, so it is cut once.
pub struct Piece {
    /// Every vertex lies on an edge of the surface: both ends, and how far
    /// from the first one.
    pub source: Vec<(u32, u32, f64)>,
    /// How far (m) the vertex hangs below that place.
    pub drop: Vec<f64>,
    pub triangles: Vec<[u32; 3]>,
    /// Vertices between which the finer mesh has another one.
    pub middles: Vec<(u32, u32)>,
    pub fine: Vec<[u32; 3]>,
}

/// Edges that belong to one triangle only, in its direction.
pub fn open_edges(triangles: &[[u32; 3]]) -> Vec<(u32, u32)> {
    let mut sides: Table<(u32, u32), i32> = Table::default();
    // Three sides of each, most of them shared by two.
    sides.reserve(triangles.len() * 7 / 4);
    for &[a, b, c] in triangles {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *sides.entry((from.min(to), from.max(to))).or_default() +=
                if from < to { 1 } else { -1 };
        }
    }
    let mut open: Vec<_> = sides
        .into_iter()
        .filter(|&(_, side)| side != 0)
        .map(|((a, b), side)| if side > 0 { (a, b) } else { (b, a) })
        .collect();
    open.sort_unstable();
    open
}

impl Piece {
    /// The part of the surface where `inside` is positive, with straight edges
    /// along its zero line. The values are distances (m) or close to it.
    pub fn cut(count: usize, triangles: &[[u32; 3]], inside: impl Fn(usize) -> f64) -> Self {
        let mut value: Vec<f64> = (0..count).map(inside).collect();
        let mut source: Vec<(u32, u32, f64)> = (0..count as u32).map(|v| (v, v, 0.0)).collect();
        let mut around: Vec<Vec<u32>> = vec![Vec::new(); count];
        for &[a, b, c] in triangles {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                around[from as usize].push(to);
            }
        }
        // Points close to the line move onto it: no slivers.
        for v in 0..count {
            let crossing = around[v]
                .iter()
                .filter(|&&n| value[v] * value[n as usize] < 0.0)
                .map(|&n| (value[v] / (value[v] - value[n as usize]), n))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((t, n)) = crossing
                && t < 0.35
            {
                source[v] = (v as u32, n, t);
                value[v] = 0.0;
            }
        }
        let mut between: HashMap<(u32, u32), u32> = HashMap::new();
        let mut kept = Vec::new();
        for triangle in triangles {
            let values = triangle.map(|v| value[v as usize]);
            if values.iter().all(|&value| value <= 0.0) {
                continue;
            }
            let mut corners: Vec<u32> = Vec::with_capacity(4);
            for k in 0..3 {
                let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
                let (from, to) = (values[k], values[(k + 1) % 3]);
                if from >= 0.0 {
                    corners.push(a);
                }
                if from * to < 0.0 {
                    let vertex = *between.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        source.push((a, b, from / (from - to)));
                        source.len() as u32 - 1
                    });
                    corners.push(vertex);
                }
            }
            for k in 1..corners.len() - 1 {
                kept.push([corners[0], corners[k], corners[k + 1]]);
            }
        }
        // Only the vertices in use, in their order.
        let mut number = vec![u32::MAX; source.len()];
        for &v in kept.as_flattened() {
            number[v as usize] = 0;
        }
        let used: Vec<usize> = (0..source.len()).filter(|&v| number[v] == 0).collect();
        for (new, &old) in used.iter().enumerate() {
            number[old] = new as u32;
        }
        let mut piece = Self {
            source: used.iter().map(|&v| source[v]).collect(),
            drop: vec![0.0; used.len()],
            triangles: kept
                .iter()
                .map(|triangle| triangle.map(|v| number[v as usize]))
                .collect(),
            middles: Vec::new(),
            fine: Vec::new(),
        };
        piece.refine();
        piece
    }

    /// A piece that is not part of the surface.
    pub fn free(count: usize, triangles: Vec<[u32; 3]>) -> Self {
        let mut piece = Self {
            source: vec![(0, 0, 0.0); count],
            drop: vec![0.0; count],
            triangles,
            middles: Vec::new(),
            fine: Vec::new(),
        };
        piece.refine();
        piece
    }

    /// Lengthen the piece below the open edges that `chosen` accepts.
    pub fn lengthened(
        mut self,
        rows: usize,
        step: f64,
        chosen: impl Fn((u32, u32, f64)) -> bool,
    ) -> Self {
        for _ in 0..rows {
            let lowest = self.drop.iter().fold(0.0, |a: f64, &b| a.max(b));
            let edges: Vec<_> = open_edges(&self.triangles)
                .into_iter()
                .filter(|&(a, b)| {
                    [a, b].iter().all(|&v| {
                        chosen(self.source[v as usize]) && self.drop[v as usize] == lowest
                    })
                })
                .collect();
            let mut below: HashMap<u32, u32> = HashMap::new();
            for &(a, b) in &edges {
                let [a_below, b_below] = [a, b].map(|v| {
                    *below.entry(v).or_insert_with(|| {
                        self.source.push(self.source[v as usize]);
                        self.drop.push(lowest + step);
                        self.source.len() as u32 - 1
                    })
                });
                self.triangles.push([b, a, a_below]);
                self.triangles.push([b, a_below, b_below]);
            }
        }
        self.refine();
        self
    }

    fn refine(&mut self) {
        let count = self.source.len() as u32;
        self.middles.clear();
        let mut middle: HashMap<(u32, u32), u32> = HashMap::new();
        let mut fine = Vec::with_capacity(self.triangles.len() * 4);
        for &[a, b, c] in &self.triangles {
            let [ab, bc, ca] = [(a, b), (b, c), (c, a)].map(|(from, to)| {
                *middle
                    .entry((from.min(to), from.max(to)))
                    .or_insert_with(|| {
                        self.middles.push((from, to));
                        count + self.middles.len() as u32 - 1
                    })
            });
            fine.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
        }
        self.fine = fine;
    }

    /// Values of the vertices from those of the surface.
    pub fn sample<T>(&self, mix: impl Fn(usize, usize, f64) -> T) -> Vec<T> {
        self.source
            .iter()
            .map(|&(a, b, t)| mix(a as usize, b as usize, t))
            .collect()
    }

    /// The vertices of the finer mesh on a smooth surface through the others.
    pub fn refined(&self, points: &[Vec3]) -> Vec<Vec3> {
        // Loop's rules inside; along the open edges, those of a curve.
        let mut sum = vec![([0.0; 3], 0usize); points.len()];
        let mut rim: Table<u32, Vec<u32>> = Table::default();
        for (a, b) in open_edges(&self.triangles) {
            rim.entry(a).or_default().push(b);
            rim.entry(b).or_default().push(a);
        }
        let mut across: Table<(u32, u32), Vec3> = Table::default();
        across.reserve(self.triangles.len() * 7 / 4);
        let mut result = points.to_vec();
        for &[a, b, c] in &self.triangles {
            for (from, to, other) in [(a, b, c), (b, c, a), (c, a, b)] {
                let (total, count) = &mut sum[from as usize];
                *total = crate::math::add(*total, points[to as usize]);
                *count += 1;
                let opposite = across
                    .entry((from.min(to), from.max(to)))
                    .or_insert([0.0; 3]);
                *opposite = crate::math::add(*opposite, points[other as usize]);
            }
        }
        for (v, point) in result.iter_mut().enumerate() {
            let (total, count) = match rim.get(&(v as u32)).map(Vec::as_slice) {
                Some(&[a, b]) => {
                    let mean = lerp(points[a as usize], points[b as usize], 0.5);
                    *point = lerp(*point, mean, 0.25);
                    continue;
                }
                Some(_) => continue,
                None => sum[v],
            };
            let mean = crate::math::scale(total, 1.0 / count as f64);
            *point = lerp(*point, mean, 0.375);
        }
        result.extend(self.middles.iter().map(|&(a, b)| {
            let middle = lerp(points[a as usize], points[b as usize], 0.5);
            let on_rim = rim.get(&a).is_some_and(|ends| ends.contains(&b));
            if on_rim {
                return middle;
            }
            let opposite = crate::math::scale(across[&(a.min(b), a.max(b))], 0.5);
            lerp(middle, opposite, 0.25)
        }));
        result
    }

    /// Any other values of the finer mesh.
    pub fn spread<T: Copy>(&self, values: &[T], middle: impl Fn(T, T) -> T) -> Vec<T> {
        let mut result = values.to_vec();
        result.extend(
            self.middles
                .iter()
                .map(|&(a, b)| middle(values[a as usize], values[b as usize])),
        );
        result
    }
}
