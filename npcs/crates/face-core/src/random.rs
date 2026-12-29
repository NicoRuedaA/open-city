use crate::math::lerp;

/// FNV-1a style hash over UTF-16 code units, matching JavaScript `charCodeAt`.
pub fn hash_seed(text: &str) -> u32 {
    text.encode_utf16().fold(0x811c_9dc5, |hash, unit| {
        (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193)
    })
}

/// Mulberry32 generator. Its output sequence is part of the saved-face contract.
#[derive(Clone, Debug)]
pub struct Randomizer {
    state: u32,
}

impl Randomizer {
    const STEP: u32 = 0x6d2b_79f5;

    pub fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { Self::STEP } else { seed },
        }
    }

    /// Independent stream per feature, so adding one never shifts the others.
    pub(crate) fn for_feature(seed: u32, namespace: &str, key: &str) -> Self {
        Self::new(hash_seed(&format!("{seed}:{namespace}:{key}")))
    }

    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(Self::STEP);
        let mut value = self.state;
        value = (value ^ (value >> 15)).wrapping_mul(value | 1);
        value ^= value.wrapping_add((value ^ (value >> 7)).wrapping_mul(value | 61));
        value ^ (value >> 14)
    }

    /// Uniform value in `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        f64::from(self.next_u32()) / 4_294_967_296.0
    }

    /// Uniform integer in `[0, max_exclusive)`; returns 0 when the range is empty.
    pub fn below(&mut self, max_exclusive: u32) -> u32 {
        (self.next_f64() * f64::from(max_exclusive)) as u32
    }

    pub fn chance(&mut self, probability: f64) -> bool {
        self.next_f64() < probability.clamp(0.0, 1.0)
    }

    pub(crate) fn weighted(&mut self, choices: &[(u32, f64)]) -> u32 {
        let total = choices.iter().fold(0.0, |sum, (_, weight)| sum + weight);
        let mut cursor = self.next_f64() * total;
        for &(value, weight) in choices {
            cursor -= weight;
            if cursor <= 0.0 {
                return value;
            }
        }
        choices.last().map_or(0, |&(value, _)| value)
    }
}

/// 32-bit integer finalizer (lowbias32).
pub(crate) fn mix32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

fn unit(value: u32) -> f64 {
    f64::from(value) / 4_294_967_296.0
}

/// Uniform `[0, 1)` value, independent per argument.
pub(crate) fn hash_unit(seed: u32, index: u32, salt: u32) -> f64 {
    let index = index.wrapping_add(1).wrapping_mul(0x9e37_79b1);
    let salt = salt.wrapping_add(7).wrapping_mul(0x85eb_ca6b);
    unit(mix32(seed ^ mix32(index ^ salt)))
}

/// Cheap per-strand random stream (xorshift32).
pub(crate) struct RandomStream(u32);

impl RandomStream {
    pub fn new(seed: u32, index: u32, salt: u32) -> Self {
        let index = index.wrapping_add(1).wrapping_mul(0x9e37_79b1);
        match mix32(seed ^ mix32(index ^ salt)) {
            0 => Self(0x9e37_79b9),
            state => Self(state),
        }
    }

    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        unit(self.0)
    }
}

/// Counter-based stream for static, seed-independent data.
pub(crate) struct StaticStream(pub u32);

impl StaticStream {
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        unit(mix32(self.0))
    }

    /// Fisher-Yates permutation of `0..count`.
    pub fn shuffled(&mut self, count: usize) -> Vec<usize> {
        let mut order: Vec<usize> = (0..count).collect();
        for index in (1..count).rev() {
            order.swap(index, (self.next() * (index + 1) as f64) as usize);
        }
        order
    }

    /// `expected` points on average, spread evenly over a triangle, as barycentric weights.
    pub fn triangle_points(&mut self, expected: f64) -> impl Iterator<Item = [f64; 3]> + use<> {
        let count = (expected + self.next()) as usize;
        let (first, second) = (self.next(), self.next());
        (0..count).map(move |k| {
            let mut u = (first + k as f64 * 0.754_877_666_246_692_7) % 1.0;
            let mut v = (second + k as f64 * 0.569_840_290_998_053_2) % 1.0;
            if u + v > 1.0 {
                (u, v) = (1.0 - u, 1.0 - v);
            }
            [1.0 - u - v, u, v]
        })
    }
}

/// Smooth aperiodic value noise in `[0, 1]`.
pub(crate) fn value_noise(p: [f64; 3], salt: u32) -> f64 {
    let cell = p.map(f64::floor);
    let [sx, sy, sz] = [0, 1, 2].map(|k| {
        let f = p[k] - cell[k];
        f * f * (3.0 - 2.0 * f)
    });
    let corner = |dx: i32, dy: i32, dz: i32| {
        let key = |axis: usize, offset: i32, factor: u32| {
            (cell[axis] as i32)
                .wrapping_add(offset)
                .cast_unsigned()
                .wrapping_mul(factor)
        };
        unit(mix32(
            key(0, dx, 0x8da6_b343) ^ key(1, dy, 0xd816_3841) ^ key(2, dz, 0xcb1a_b31f) ^ salt,
        ))
    };
    let along = |dy, dz| lerp(corner(0, dy, dz), corner(1, dy, dz), sx);
    lerp(
        lerp(along(0, 0), along(1, 0), sy),
        lerp(along(0, 1), along(1, 1), sy),
        sz,
    )
}

/// Uniform grid over the head for neighbor queries.
pub(crate) struct Grid {
    cell: f64,
    size: [i32; 3],
    cells: Vec<Vec<u32>>,
}

impl Grid {
    const MIN: [f64; 3] = [-0.16, 0.05, -0.2];

    pub fn new(cell: f64) -> Self {
        let size = [0.32, 0.4, 0.4].map(|extent: f64| (extent / cell).ceil() as i32 + 1);
        Self {
            cell,
            size,
            cells: vec![Vec::new(); size.iter().product::<i32>() as usize],
        }
    }

    fn cell_of(&self, p: [f64; 3]) -> [i32; 3] {
        [0, 1, 2].map(|k| {
            (((p[k] - Self::MIN[k]) / self.cell).floor() as i32).clamp(0, self.size[k] - 1)
        })
    }

    fn key(&self, [i, j, k]: [i32; 3]) -> usize {
        ((i * self.size[1] + j) * self.size[2] + k) as usize
    }

    pub fn insert(&mut self, item: u32, p: [f64; 3]) {
        let key = self.key(self.cell_of(p));
        self.cells[key].push(item);
    }

    /// Items within `ring` cells of `p`; only the outermost layer when `only_shell`.
    pub fn near(&self, p: [f64; 3], ring: i32, only_shell: bool) -> impl Iterator<Item = u32> {
        let center = self.cell_of(p);
        let range = move || -ring..=ring;
        range()
            .flat_map(move |i| range().flat_map(move |j| range().map(move |k| [i, j, k])))
            .filter(move |offset| !only_shell || offset.iter().any(|value| value.abs() == ring))
            .map(move |offset| [0, 1, 2].map(|k| center[k] + offset[k]))
            .filter(|cell| (0..3).all(|k| (0..self.size[k]).contains(&cell[k])))
            // Most recent first, so ties resolve like the original's linked cells.
            .flat_map(|cell| self.cells[self.key(cell)].iter().rev().copied())
    }
}
