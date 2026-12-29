//! Cloth that falls onto a body: position based dynamics (Müller et al. 2007,
//! "Position Based Dynamics", J. Vis. Commun. Image R. 18) in many small steps
//! (Macklin et al. 2019, "Small Steps in Physics Simulation"), with tethers
//! that keep it from stretching (Kim et al. 2012, "Long Range Attachments").
//! Always in the same order, so that a player always gets the same folds.

use std::sync::OnceLock;

use face_core::table::Table;

use crate::math::{Vec3, add, dot, length, lerp, scale, smoothstep, sub};

/// Time (s) of a step.
const STEP: f64 = 1.0 / 300.0;
/// Lighter than in reality (m/s²): what matters is where the cloth comes to
/// rest, and it gets there with less stretch.
const GRAVITY: f64 = -4.0;
/// Distance (m) up to which the body pushes cloth out of itself.
const REACH: f64 = 0.07;

/// Parts of the body, as bits. Cloth only touches those it is made for: a shirt
/// does not hang over the arms, nor one leg of the trousers over the other leg.
pub mod part {
    pub const TRUNK: u8 = 1;
    pub const RIGHT_ARM: u8 = 2;
    pub const LEFT_ARM: u8 = 4;
    pub const RIGHT_LEG: u8 = 8;
    pub const LEFT_LEG: u8 = 16;
}

/// The surface that cloth lies on.
#[derive(Clone, Default)]
pub struct Support {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    parts: Vec<u8>,
    /// Made when a point is first looked for.
    grid: OnceLock<Grid>,
}

/// The points of a body by the cell that they are in.
#[derive(Clone, Default)]
struct Grid {
    /// The first cell, and how many there are each way.
    first: [i32; 3],
    size: [i32; 3],
    /// Where the points of every cell start, and the end of the last ones.
    starts: Vec<u32>,
    /// In every cell in the order in which they were added.
    points: Vec<(Vec3, u8, u32)>,
}

impl Grid {
    fn new(support: &Support) -> Self {
        let cells: Vec<[i32; 3]> = support.points.iter().map(|&p| Support::cell(p)).collect();
        let Some(&one) = cells.first() else {
            return Self::default();
        };
        let (mut first, mut last) = (one, one);
        for cell in &cells {
            first = [0, 1, 2].map(|axis| first[axis].min(cell[axis]));
            last = [0, 1, 2].map(|axis| last[axis].max(cell[axis]));
        }
        let size = [0, 1, 2].map(|axis| last[axis] - first[axis] + 1);
        let count = size.iter().map(|&side| side as usize).product::<usize>();
        let mut grid = Self {
            first,
            size,
            starts: vec![0; count + 1],
            points: vec![([0.0; 3], 0, 0); cells.len()],
        };
        let places: Vec<usize> = (cells.iter())
            .map(|&cell| grid.place(cell).expect("a cell of the grid"))
            .collect();
        for &place in &places {
            grid.starts[place + 1] += 1;
        }
        for place in 0..count {
            grid.starts[place + 1] += grid.starts[place];
        }
        let mut next = grid.starts.clone();
        for (v, &place) in places.iter().enumerate() {
            grid.points[next[place] as usize] = (support.points[v], support.parts[v], v as u32);
            next[place] += 1;
        }
        grid
    }

    fn place(&self, cell: [i32; 3]) -> Option<usize> {
        let mut place = 0;
        for ((at, first), size) in cell.into_iter().zip(self.first).zip(self.size) {
            if !(0..size).contains(&(at - first)) {
                return None;
            }
            place = place * size as usize + (at - first) as usize;
        }
        Some(place)
    }

    fn cell(&self, cell: [i32; 3]) -> &[(Vec3, u8, u32)] {
        match self.place(cell) {
            Some(place) => {
                &self.points[self.starts[place] as usize..self.starts[place + 1] as usize]
            }
            None => &[],
        }
    }
}

impl Support {
    const CELL: f64 = 0.03;

    pub fn add(&mut self, point: Vec3, normal: Vec3, part: u8) {
        self.grid.take();
        self.points.push(point);
        self.normals.push(normal);
        self.parts.push(part);
    }

    fn cell(point: Vec3) -> [i32; 3] {
        point.map(|value| (value / Self::CELL).floor() as i32)
    }

    /// The point next to a place, if there is one within reach that looks more
    /// or less in a direction, when there is one.
    fn nearest(&self, place: Vec3, parts: u8, reach: f64, facing: Option<Vec3>) -> Option<u32> {
        self.nearest_by(place, parts, reach, facing, None)
    }

    /// The same, faster with a point of these parts that is probably near.
    fn nearest_by(
        &self,
        place: Vec3,
        parts: u8,
        reach: f64,
        facing: Option<Vec3>,
        guess: Option<u32>,
    ) -> Option<u32> {
        let grid = self.grid.get_or_init(|| Grid::new(self));
        let cell = Self::cell(place);
        // It has to be found again: of points equally far the first one counts.
        let counts = |&v: &u32| {
            let normal = self.normals.get(v as usize);
            let looks = |normal: &Vec3| facing.is_none_or(|facing| dot(*normal, facing) >= 0.4);
            normal.is_some_and(looks) && self.parts[v as usize] & parts != 0
        };
        let guessed = guess.filter(counts).map_or(f64::INFINITY, |v| {
            let way = sub(self.points[v as usize], place);
            dot(way, way) * (1.0 + 1e-9) + 1e-18
        });
        let mut best = ((reach * reach).min(guessed), None);
        // How far (squared) the cells of a column are at least, a little less
        // because of rounding.
        let apart = |axis: usize, step: i32| {
            let low = f64::from(cell[axis] + step) * Self::CELL;
            let away = (low - place[axis]).max(place[axis] - low - Self::CELL);
            (away - 1e-9).max(0.0).powi(2)
        };
        for ring in 0..=(reach / Self::CELL) as i32 {
            for i in -ring..=ring {
                let far = apart(0, i);
                if far > best.0 {
                    continue;
                }
                for j in -ring..=ring {
                    let far = far + apart(1, j);
                    if far > best.0 {
                        continue;
                    }
                    // Only the two ends of a column inside of the ring.
                    let step = match i.abs().max(j.abs()) == ring {
                        true => 1,
                        false => 2 * ring,
                    };
                    for k in (-ring..=ring).step_by(step as usize) {
                        if far + apart(2, k) > best.0 {
                            continue;
                        }
                        for &(point, own, v) in grid.cell([cell[0] + i, cell[1] + j, cell[2] + k]) {
                            if own & parts == 0 {
                                continue;
                            }
                            let way = sub(point, place);
                            let distance = dot(way, way);
                            if distance >= best.0 {
                                continue;
                            }
                            let away = |facing| dot(self.normals[v as usize], facing) < 0.4;
                            if facing.is_some_and(away) {
                                continue;
                            }
                            best = (distance, Some(v));
                        }
                    }
                }
            }
            // Nothing in the next ring can be nearer than this.
            if best.0 < (f64::from(ring) * Self::CELL).powi(2) {
                break;
            }
        }
        best.1
    }
}

impl Support {
    /// All points of these parts.
    pub fn points_of(&self, parts: u8) -> Vec<Vec3> {
        (self.points.iter().zip(&self.parts))
            .filter(|&(_, own)| own & parts != 0)
            .map(|(&point, _)| point)
            .collect()
    }

    /// The point next to a place, and the way out of the body there.
    pub fn below(&self, place: Vec3, parts: u8) -> Option<(Vec3, Vec3)> {
        let n = self.nearest(place, parts, REACH, None)? as usize;
        Some((self.points[n], self.normals[n]))
    }

    /// How much (m) a place lacks to be so far outside of the body.
    pub fn lacks(&self, place: Vec3, parts: u8, thickness: f64) -> f64 {
        let Some(n) = self.nearest(place, parts, REACH, None) else {
            return 0.0;
        };
        let way = sub(place, self.points[n as usize]);
        let deep = thickness - dot(way, self.normals[n as usize]);
        if deep < REACH { deep.max(0.0) } else { 0.0 }
    }

    /// A place, or the next one that is so far (m) outside of the body.
    pub fn outside(&self, mut place: Vec3, parts: u8, thickness: f64) -> Vec3 {
        for _ in 0..3 {
            let Some(n) = self.nearest(place, parts, REACH, None) else {
                break;
            };
            let (skin, normal) = (self.points[n as usize], self.normals[n as usize]);
            let deep = thickness - dot(sub(place, skin), normal);
            if !(1e-6..REACH).contains(&deep) {
                break;
            }
            place = add(place, scale(normal, deep));
        }
        place
    }
}

/// How far (m) cloth moves until it may lie on another point of the body.
const STILL: f64 = 0.001;

/// What cloth is like.
#[derive(Clone, Copy)]
pub struct Fabric {
    /// Distance (m) to the skin.
    pub thickness: f64,
    /// Resistance to folds, 0 to 1.
    pub stiffness: f64,
    pub steps: usize,
}

pub struct Cloth {
    pub points: Vec<Vec3>,
    before: Vec<Vec3>,
    /// 0 for vertices that stay where they are.
    free: Vec<f64>,
    /// Parts of the body that every vertex can lie on.
    touches: Vec<u8>,
    edges: Vec<(u32, u32, f64)>,
    folds: Vec<(u32, u32, f64)>,
    /// The fixed vertex next to every other one, and the way there.
    tethers: Vec<(u32, u32, f64)>,
    /// The point of the body that every vertex was last next to.
    near: Vec<Option<u32>>,
}

/// The way to the next fixed vertex along the edges.
fn tethers(count: usize, edges: &[(u32, u32, f64)], free: &[f64]) -> Vec<(u32, u32, f64)> {
    let mut around: Vec<Vec<(u32, f64)>> = vec![Vec::new(); count];
    for &(a, b, way) in edges {
        around[a as usize].push((b, way));
        around[b as usize].push((a, way));
    }
    let mut best = vec![(u32::MAX, f64::INFINITY); count];
    // Lengths in micrometers have an order.
    let mut queue = std::collections::BinaryHeap::new();
    for v in (0..count).filter(|&v| free[v] == 0.0) {
        best[v] = (v as u32, 0.0);
        queue.push((std::cmp::Reverse(0u64), v as u32));
    }
    while let Some((std::cmp::Reverse(_), v)) = queue.pop() {
        let (from, way) = best[v as usize];
        for &(n, step) in &around[v as usize] {
            if way + step < best[n as usize].1 - 1e-9 {
                best[n as usize] = (from, way + step);
                queue.push((std::cmp::Reverse(((way + step) * 1e6) as u64), n));
            }
        }
    }
    (0..count as u32)
        .zip(best)
        .filter(|&(v, (from, way))| free[v as usize] > 0.0 && way.is_finite() && from != u32::MAX)
        .map(|(v, (from, way))| (v, from, way))
        .collect()
}

/// The same edges in another order that gives exactly the same: those without a
/// vertex in common go together, so that the processor works on several at once
/// instead of waiting for the one before. Edges that move nothing are left out.
fn side_by_side(edges: &[(u32, u32, f64)], free: &[f64]) -> Vec<(u32, u32, f64)> {
    let mut turns = vec![0u32; free.len()];
    let mut order: Vec<(u32, (u32, u32, f64))> = (edges.iter())
        .filter(|&&(a, b, _)| free[a as usize] + free[b as usize] != 0.0)
        .map(|&(a, b, rest)| {
            // Fixed vertices are the same for everyone.
            let moved = [a, b].map(|v| v as usize).into_iter();
            let moved = moved.filter(|&v| free[v] != 0.0);
            let turn = moved.clone().map(|v| turns[v]).max().unwrap_or(0) + 1;
            moved.for_each(|v| turns[v] = turn);
            (turn, (a, b, rest))
        })
        .collect();
    order.sort_by_key(|&(turn, _)| turn);
    order.into_iter().map(|(_, edge)| edge).collect()
}

/// Bring the ends of edges to their distance.
fn pull(points: &mut [Vec3], free: &[f64], edges: &[(u32, u32, f64)], strength: f64) {
    for &(a, b, rest) in edges {
        let (a, b) = (a as usize, b as usize);
        let way = sub(points[b], points[a]);
        let now = length(way);
        if now < 1e-9 {
            continue;
        }
        let move_ = scale(way, (now - rest) / now * strength / (free[a] + free[b]));
        points[a] = add(points[a], scale(move_, free[a]));
        points[b] = sub(points[b], scale(move_, free[b]));
    }
}

/// Where a vertex lies on the body.
#[derive(Clone, Copy)]
struct Contact {
    vertex: u32,
    skin: Vec3,
    normal: Vec3,
    /// How much of its speed it loses there.
    rub: f64,
}

/// Cloth as it was cut.
pub struct Pattern<'a> {
    pub points: &'a [Vec3],
    /// The pattern on the body in its pose, and how much (0 to 1) every vertex
    /// is cut to fit that one: a shirt made for spread arms would gather
    /// around the neck when they hang.
    pub worn: &'a [Vec3],
    pub fitted: &'a [f64],
}

impl Cloth {
    /// `points` is where the cloth starts.
    pub fn new(
        triangles: &[[u32; 3]],
        pattern: &Pattern,
        points: Vec<Vec3>,
        free: Vec<f64>,
        touches: Vec<u8>,
    ) -> Self {
        let mut sides: Table<(u32, u32), u32> = Table::default();
        sides.reserve(triangles.len() * 7 / 4);
        let (mut edges, mut folds) = (Vec::new(), Vec::new());
        let apart = |a: u32, b: u32| {
            let (a, b) = (a as usize, b as usize);
            let own = length(sub(pattern.points[a], pattern.points[b]));
            let worn = length(sub(pattern.worn[a], pattern.worn[b]));
            own + (worn - own) * (pattern.fitted[a] + pattern.fitted[b]) / 2.0
        };
        for &[a, b, c] in triangles {
            for (from, to, other) in [(a, b, c), (b, c, a), (c, a, b)] {
                let key = (from.min(to), from.max(to));
                if let Some(opposite) = sides.insert(key, other) {
                    folds.push((opposite, other, apart(opposite, other)));
                } else {
                    edges.push((key.0, key.1, apart(key.0, key.1)));
                }
            }
        }
        Self {
            before: points.clone(),
            near: vec![None; points.len()],
            tethers: tethers(points.len(), &edges, &free),
            points,
            free,
            touches,
            edges,
            folds,
        }
    }

    /// Take cloth that starts inside the body out of it, where the body looks
    /// the same way as the cloth, whose normals these are.
    pub fn take_out(&mut self, normals: &[[f32; 3]], body: &Support, thickness: f64) {
        const DEEP: f64 = 0.12;
        for _ in 0..3 {
            for v in (0..self.points.len()).filter(|&v| self.free[v] > 0.0) {
                let facing = Some(normals[v].map(f64::from));
                let (place, parts) = (self.points[v], self.touches[v]);
                self.near[v] = body.nearest_by(place, parts, DEEP, facing, self.near[v]);
                let Some(n) = self.near[v] else {
                    continue;
                };
                let (skin, normal) = (body.points[n as usize], body.normals[n as usize]);
                let deep = thickness - dot(sub(self.points[v], skin), normal);
                if deep > 0.0 {
                    self.points[v] = add(self.points[v], scale(normal, deep));
                }
            }
        }
        self.before = self.points.clone();
    }

    /// Take the last vertices out of the body that a fold pushed into it.
    pub fn clear(&mut self, body: &Support, thickness: f64) {
        let mut close: Vec<usize> = (0..self.points.len())
            .filter(|&v| self.free[v] > 0.0)
            .collect();
        for _ in 0..4 {
            // Most of it is far enough outside, and moves no more.
            close.retain(|&v| {
                let (place, parts) = (self.points[v], self.touches[v]);
                self.near[v] = body.nearest_by(place, parts, REACH, None, self.near[v]);
                let Some(n) = self.near[v] else {
                    return false;
                };
                let (skin, normal) = (body.points[n as usize], body.normals[n as usize]);
                let deep = thickness - dot(sub(self.points[v], skin), normal);
                if deep > 1e-6 && deep < REACH {
                    self.points[v] = add(self.points[v], scale(normal, deep));
                    return true;
                }
                false
            });
        }
    }

    /// Let it fall and come to rest.
    pub fn settle(&mut self, body: &Support, fabric: Fabric) {
        let count = self.points.len();
        let falling: Vec<usize> = (0..count).filter(|&v| self.free[v] != 0.0).collect();
        // Where every point was when its place on the body was looked up.
        let mut looked = vec![[f64::INFINITY; 3]; count];
        let mut contacts: Vec<Contact> = Vec::with_capacity(count);
        let edges = side_by_side(&self.edges, &self.free);
        let folds = side_by_side(&self.folds, &self.free);
        for step in 0..fabric.steps {
            // It comes to rest in the last third.
            let damping = if step * 3 > fabric.steps * 2 {
                0.95
            } else {
                0.992
            };
            for &v in &falling {
                let now = self.points[v];
                let speed = scale(sub(now, self.before[v]), damping);
                self.points[v] = add(now, speed);
                self.points[v][1] += GRAVITY * STEP * STEP;
                self.before[v] = now;
            }
            if step % 12 == 0 {
                for &v in falling.iter().filter(|&&v| self.free[v] > 0.0) {
                    let way = sub(self.points[v], looked[v]);
                    if dot(way, way) < STILL * STILL {
                        continue;
                    }
                    looked[v] = self.points[v];
                    let (place, parts) = (self.points[v], self.touches[v]);
                    self.near[v] = body.nearest_by(place, parts, REACH, None, self.near[v]);
                }
                contacts.clear();
                contacts.extend(self.near.iter().enumerate().filter_map(|(v, near)| {
                    let point = (*near)?;
                    let normal = body.normals[point as usize];
                    // It rubs on the body, and most on arms: sleeves stay on
                    // raised ones.
                    let arms = part::LEFT_ARM | part::RIGHT_ARM;
                    let arm = body.parts[point as usize] & arms != 0;
                    Some(Contact {
                        vertex: v as u32,
                        skin: body.points[point as usize],
                        normal,
                        // Shirts rest on the shoulders.
                        rub: match arm {
                            true => 0.8,
                            false => 0.15 + 0.6 * smoothstep(0.55, 0.85, normal[1]),
                        },
                    })
                }));
            }
            for &(v, from, longest) in &self.tethers {
                let way = sub(self.points[v as usize], self.points[from as usize]);
                let now = length(way);
                if now > longest * 1.02 {
                    let kept = scale(way, longest * 1.02 / now);
                    self.points[v as usize] = add(self.points[from as usize], kept);
                }
            }
            pull(&mut self.points, &self.free, &edges, 0.95);
            pull(&mut self.points, &self.free, &folds, fabric.stiffness);
            for contact in &contacts {
                let v = contact.vertex as usize;
                let deep =
                    fabric.thickness - dot(sub(self.points[v], contact.skin), contact.normal);
                if deep > 0.0 && deep < REACH {
                    self.points[v] = add(self.points[v], scale(contact.normal, deep));
                    self.before[v] = lerp(self.before[v], self.points[v], contact.rub);
                }
            }
        }
    }
}
