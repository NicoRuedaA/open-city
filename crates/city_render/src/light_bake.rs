//! Cálculo previo de la luz que llega a cada rincón: cuánta del cielo y cuánta del sol rebotada en
//! suelos y paredes. No sabe nada del juego: recibe triángulos y devuelve una rejilla que
//! [`crate::skylight`] guarda y pinta.
//!
//! En cada punto de la rejilla se guardan seis valores, uno por cada lado al que puede mirar una
//! superficie (el «cubo de ambiente» de Half-Life 2, el mismo reparto que usa Bevy). El cielo y el sol
//! van aparte, para poder apagarlos por separado al anochecer o al nublarse.

use bevy::math::{IVec3, UVec3, Vec3, Vec3A};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Un triángulo del mundo, con el color con el que rebota la luz.
#[derive(Debug, Clone, Copy)]
pub struct Tri {
    pub p: [Vec3; 3],
    pub albedo: Vec3,
    /// Parte de los rayos que para: 1 un muro, menos una copa de árbol.
    pub cover: f32,
    pub double_sided: bool,
}

#[derive(Debug, Clone, Copy)]
struct Packed {
    v0: Vec3A,
    e1: Vec3A,
    e2: Vec3A,
    normal: Vec3A,
    albedo: Vec3,
    cover: f32,
    double_sided: bool,
}

#[derive(Debug, Clone, Copy)]
struct Node {
    lo: Vec3A,
    hi: Vec3A,
    /// Hoja: primer triángulo. Rama: el hijo derecho (el izquierdo es el siguiente).
    first: u32,
    /// Triángulos de la hoja; 0 en una rama.
    count: u32,
}

/// Árbol de cajas para encontrar deprisa contra qué choca un rayo.
pub struct Scene {
    nodes: Vec<Node>,
    tris: Vec<Packed>,
}

#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub distance: f32,
    pub normal: Vec3A,
    pub albedo: Vec3,
    /// Se ha dado por la cara de atrás de algo macizo.
    pub back: bool,
    /// Ídem, aunque la pieza se pinte por las dos caras: a veces lo dice un edificio macizo.
    pub behind: bool,
}

const LEAF: usize = 4;
const BINS: usize = 12;

impl Scene {
    pub fn new(tris: &[Tri]) -> Self {
        let mut packed: Vec<(Packed, Vec3A, Vec3A)> = tris
            .iter()
            .filter_map(|t| {
                let [a, b, c] = t.p.map(Vec3A::from);
                let n = (b - a).cross(c - a);
                (n.is_finite() && n.length_squared() > 1e-12).then(|| {
                    let tri = Packed { v0: a, e1: b - a, e2: c - a, normal: n.normalize(), albedo: t.albedo, cover: t.cover, double_sided: t.double_sided };
                    (tri, a.min(b).min(c), a.max(b).max(c))
                })
            })
            .collect();
        let mut nodes = Vec::with_capacity(packed.len());
        if !packed.is_empty() {
            let n = packed.len();
            build(&mut packed, 0, n, &mut nodes);
        }
        Self { nodes, tris: packed.into_iter().map(|t| t.0).collect() }
    }

    pub fn len(&self) -> usize {
        self.tris.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// Lo primero que encuentra el rayo. `luck` decide si una hoja de árbol lo para.
    pub fn cast(&self, from: Vec3A, dir: Vec3A, far: f32, luck: &mut Rng) -> Option<Hit> {
        let mut best: Option<(f32, usize)> = None;
        self.walk(from, dir, far, |i, d, limit| {
            if self.tris[i].cover >= 1.0 || luck.next() < self.tris[i].cover {
                best = Some((d, i));
                *limit = d;
            }
            false
        });
        best.map(|(distance, i)| {
            let t = &self.tris[i];
            let back = t.normal.dot(dir) > 0.0;
            Hit { distance, normal: if back { -t.normal } else { t.normal }, albedo: t.albedo, back: back && !t.double_sided, behind: back && t.cover >= 1.0 }
        })
    }

    /// ¿Hay algo en medio?
    pub fn blocked(&self, from: Vec3A, dir: Vec3A, far: f32, luck: &mut Rng) -> bool {
        let mut hit = false;
        self.walk(from, dir, far, |i, _, _| {
            hit |= self.tris[i].cover >= 1.0 || luck.next() < self.tris[i].cover;
            hit
        });
        hit
    }

    /// Recorre los triángulos que corta el rayo; `on` puede acortarlo o parar.
    fn walk(&self, from: Vec3A, dir: Vec3A, far: f32, mut on: impl FnMut(usize, f32, &mut f32) -> bool) {
        if self.nodes.is_empty() {
            return;
        }
        let inv = dir.recip();
        let mut limit = far;
        let mut stack = [0u32; 64];
        let mut top = 1;
        while top > 0 {
            top -= 1;
            let at = stack[top] as usize;
            let node = &self.nodes[at];
            let (a, b) = ((node.lo - from) * inv, (node.hi - from) * inv);
            let (near, end) = (a.min(b).max_element().max(0.0), a.max(b).min_element().min(limit));
            // Con `<=` y sin comparar NaN: un rayo que va por el canto de una caja también cuenta.
            if near > end {
                continue;
            }
            if node.count == 0 {
                stack[top] = node.first;
                stack[top + 1] = at as u32 + 1;
                top += 2;
                continue;
            }
            for i in node.first as usize..(node.first + node.count) as usize {
                let t = &self.tris[i];
                let p = dir.cross(t.e2);
                let det = t.e1.dot(p);
                if det.abs() < 1e-9 {
                    continue;
                }
                let k = 1.0 / det;
                let s = from - t.v0;
                let u = s.dot(p) * k;
                let q = s.cross(t.e1);
                let v = dir.dot(q) * k;
                let d = t.e2.dot(q) * k;
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && d > 1e-4 && d < limit && on(i, d, &mut limit) {
                    return;
                }
            }
        }
    }
}

fn build(t: &mut [(Packed, Vec3A, Vec3A)], first: usize, n: usize, nodes: &mut Vec<Node>) {
    let part = &mut t[first..first + n];
    let (lo, hi) = part.iter().fold((Vec3A::MAX, Vec3A::MIN), |(a, b), x| (a.min(x.1), b.max(x.2)));
    let me = nodes.len();
    nodes.push(Node { lo: lo - 1e-4, hi: hi + 1e-4, first: first as u32, count: n as u32 });
    if n <= LEAF {
        return;
    }
    let (clo, chi) = part.iter().fold((Vec3A::MAX, Vec3A::MIN), |(a, b), x| (a.min(x.1 + x.2), b.max(x.1 + x.2)));
    let size = chi - clo;
    let axis = if size.x >= size.y && size.x >= size.z { 0 } else if size.y >= size.z { 1 } else { 2 };
    let cut = if size[axis] < 1e-5 {
        n / 2
    } else {
        // Corte por cajones: el que deja menos superficie por triángulo.
        let bin = |x: &(Packed, Vec3A, Vec3A)| (((x.1[axis] + x.2[axis] - clo[axis]) / size[axis] * BINS as f32) as usize).min(BINS - 1);
        let mut bins = [(Vec3A::MAX, Vec3A::MIN, 0usize); BINS];
        for x in part.iter() {
            let b = &mut bins[bin(x)];
            *b = (b.0.min(x.1), b.1.max(x.2), b.2 + 1);
        }
        let area = |a: Vec3A, b: Vec3A| {
            let s = (b - a).max(Vec3A::ZERO);
            s.x * s.y + s.y * s.z + s.z * s.x
        };
        let join = |r: &[(Vec3A, Vec3A, usize)]| r.iter().fold((Vec3A::MAX, Vec3A::MIN, 0), |a, b| (a.0.min(b.0), a.1.max(b.1), a.2 + b.2));
        let cost = |k: usize| {
            let (l, r) = (join(&bins[..k]), join(&bins[k..]));
            if l.2 == 0 || r.2 == 0 { f32::MAX } else { area(l.0, l.1) * l.2 as f32 + area(r.0, r.1) * r.2 as f32 }
        };
        let k = (1..BINS).min_by(|a, b| cost(*a).total_cmp(&cost(*b))).unwrap_or(1);
        let mut i = 0;
        for j in 0..n {
            if bin(&part[j]) < k {
                part.swap(i, j);
                i += 1;
            }
        }
        if i == 0 || i == n { n / 2 } else { i }
    };
    build(t, first, cut, nodes);
    let right = nodes.len() as u32;
    build(t, first + cut, n - cut, nodes);
    nodes[me].first = right;
    nodes[me].count = 0;
}

/// Azar barato y siempre igual para la misma semilla.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) ^ 0x5EED_1234 | 1)
    }

    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
}

/// Lados a los que puede mirar una superficie, en el orden en que se guardan.
pub const SIDES: [Vec3A; 6] = [Vec3A::X, Vec3A::NEG_X, Vec3A::Y, Vec3A::NEG_Y, Vec3A::Z, Vec3A::NEG_Z];

type Cube = [Vec3; 6];

/// Puntos de la rejilla, cada `cell` metros desde `origin` (el centro del primero).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub origin: Vec3,
    pub cell: f32,
    pub size: UVec3,
}

impl Grid {
    pub fn len(&self) -> usize {
        (self.size.x * self.size.y * self.size.z) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn at(&self, i: usize) -> Vec3 {
        self.origin + self.cell * self.coord(i).as_vec3()
    }

    fn coord(&self, i: usize) -> UVec3 {
        let i = i as u32;
        UVec3::new(i % self.size.x, i / self.size.x % self.size.y, i / (self.size.x * self.size.y))
    }

    fn index(&self, c: UVec3) -> usize {
        (c.x + self.size.x * (c.y + self.size.y * c.z)) as usize
    }

    fn near(&self, i: usize, step: IVec3) -> Option<usize> {
        let c = self.coord(i).as_ivec3() + step;
        (c.cmpge(IVec3::ZERO).all() && c.cmplt(self.size.as_ivec3()).all()).then(|| self.index(c.as_uvec3()))
    }
}

/// Luz de un rincón: la del cielo (veces su brillo) y la del sol rebotada (por lux de sol).
#[derive(Debug, Clone)]
pub struct Baked {
    pub sky: Vec<Cube>,
    pub sun: Vec<Cube>,
}

pub struct Light<'a> {
    pub to_sun: Vec3,
    pub sun_color: Vec3,
    /// Color del cielo hacia una dirección, con brillo medio cercano a 1.
    pub sky: &'a (dyn Fn(Vec3) -> Vec3 + Sync),
}

/// Hasta dónde llega un rayo (m). Más lejos, cuenta como cielo abierto.
const FAR: f32 = 220.0;
/// Rayos por punto en cada vuelta. En la última, más, para que no quede grano.
const RAYS: [usize; 3] = [64, 64, 160];
/// Con más de esta parte de rayos dando por detrás, el punto está dentro de un muro o bajo tierra.
const BURIED: f32 = 0.25;
/// Lo mismo cuando la pieza se pinta por las dos caras. Un toldo o un porche también se ven por detrás, pero
/// no por todas partes: solo cuentan los rayos que no bajan, y tienen que ser casi todos.
const SHUT_IN: f32 = 0.85;
/// Un sitio cerrado al que no llega ni esto del cielo es el hueco de un edificio: nadie lo ve por dentro, y
/// oscurecería la pared por fuera.
const SEALED: f32 = 0.01;
/// Lo que se mira por delante de una superficie, en pasos de rejilla. Igual en `irradiance.wesl`.
const AHEAD: f32 = 0.75;

pub fn bake(scene: &Scene, grid: &Grid, light: &Light, threads: usize) -> Baked {
    let n = grid.len();
    let mut now = Baked { sky: vec![[Vec3::ZERO; 6]; n], sun: vec![[Vec3::ZERO; 6]; n] };
    for (turn, rays) in RAYS.into_iter().enumerate() {
        let next = AtomicUsize::new(0);
        const CHUNK: usize = 512;
        // Cada vuelta usa la luz de la anterior en los puntos donde dan los rayos: un rebote más.
        let before = &now;
        let mut done: Vec<(usize, Vec<Option<(Cube, Cube)>>)> = std::thread::scope(|s| {
            let work: Vec<_> = (0..threads.max(1))
                .map(|_| {
                    s.spawn(|| {
                        let mut out = Vec::new();
                        loop {
                            let first = next.fetch_add(CHUNK, Ordering::Relaxed);
                            if first >= n {
                                return out;
                            }
                            let part = (first..(first + CHUNK).min(n)).map(|i| probe(scene, grid, light, before, i, rays, turn)).collect();
                            out.push((first, part));
                        }
                    })
                })
                .collect();
            work.into_iter().flat_map(|w| w.join().expect("hilo de la luz")).collect()
        });
        done.sort_by_key(|d| d.0);
        now = fill(grid, done.into_iter().flat_map(|d| d.1).collect());
    }
    now
}

/// Direcciones repartidas por igual en la esfera, giradas al azar en cada punto.
fn directions(n: usize, rng: &mut Rng) -> impl Iterator<Item = Vec3A> + use<> {
    let (turn, lift) = (rng.next() * std::f32::consts::TAU, rng.next());
    (0..n).map(move |i| {
        let y = 1.0 - 2.0 * (i as f32 + lift) / n as f32;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let (s, c) = (turn + i as f32 * 2.399_963_2).sin_cos();
        Vec3A::new(c * r, y, s * r)
    })
}

/// Luz de un punto. `None` si está dentro de algo.
fn probe(scene: &Scene, grid: &Grid, light: &Light, before: &Baked, i: usize, rays: usize, turn: usize) -> Option<(Cube, Cube)> {
    let from = Vec3A::from(grid.at(i));
    let mut rng = Rng::new(i as u32 * 3 + turn as u32 + 1);
    let (mut sky, mut sun, mut weight) = ([Vec3::ZERO; 6], [Vec3::ZERO; 6], [0.0f32; 6]);
    let (mut buried, mut shut, mut level) = (0, 0, 0);
    let to_sun = Vec3A::from(light.to_sun.normalize());
    for dir in directions(rays, &mut rng) {
        level += usize::from(dir.y >= 0.0);
        let (from_sky, from_sun) = match scene.cast(from, dir, FAR, &mut rng) {
            None => ((light.sky)(dir.into()), Vec3::ZERO),
            Some(h) => {
                buried += usize::from(h.back);
                shut += usize::from(h.behind && dir.y >= 0.0);
                let at = from + dir * h.distance + h.normal * 0.02;
                let facing = h.normal.dot(to_sun);
                let direct = if facing > 0.0 && !scene.blocked(at, to_sun, FAR, &mut rng) { facing / std::f32::consts::PI } else { 0.0 };
                let (a, b) = (sample(grid, &before.sky, at, h.normal), sample(grid, &before.sun, at, h.normal));
                (h.albedo * a, h.albedo * (light.sun_color * direct + b))
            }
        };
        for (k, side) in SIDES.iter().enumerate() {
            let w = side.dot(dir).max(0.0);
            sky[k] += from_sky * w;
            sun[k] += from_sun * w;
            weight[k] += w;
        }
    }
    if buried as f32 > BURIED * rays as f32 || shut as f32 > SHUT_IN * level as f32 {
        return None;
    }
    for k in 0..6 {
        sky[k] /= weight[k].max(1e-6);
        sun[k] /= weight[k].max(1e-6);
    }
    // Solo al final: en las primeras vueltas aún no han llegado los rebotes.
    if turn + 1 == RAYS.len() && sky.iter().chain(&sun).all(|c| c.max_element() < SEALED) {
        return None;
    }
    Some((sky, sun))
}

/// Luz ya calculada en un punto cualquiera para una superficie que mira hacia `n`. Igual que en
/// `irradiance.wesl`: se mira un poco por delante de la superficie, no dentro del muro.
fn sample(grid: &Grid, light: &[Cube], at: Vec3A, n: Vec3A) -> Vec3 {
    let p = ((Vec3::from(at + n * AHEAD * grid.cell) - grid.origin) / grid.cell).clamp(Vec3::ZERO, (grid.size - UVec3::ONE).as_vec3());
    let (base, f) = (p.floor(), p - p.floor());
    let mut sum = Vec3::ZERO;
    for corner in 0..8u32 {
        let up = UVec3::new(corner & 1, corner >> 1 & 1, corner >> 2);
        let c = (base.as_uvec3() + up).min(grid.size - UVec3::ONE);
        let w = Vec3::select(up.cmpeq(UVec3::ONE), f, 1.0 - f).element_product();
        if w > 0.0 {
            sum += toward(&light[grid.index(c)], n) * w;
        }
    }
    sum
}

/// Mezcla de los tres lados a los que mira `n`.
pub fn toward(cube: &Cube, n: Vec3A) -> Vec3 {
    (0..3).map(|a| cube[a * 2 + usize::from(n[a] < 0.0)] * n[a] * n[a]).sum()
}

/// Los puntos metidos en un muro toman la luz de sus vecinos de fuera, para que la pared no la mezcle
/// con negro.
fn fill(grid: &Grid, probes: Vec<Option<(Cube, Cube)>>) -> Baked {
    let mut probes = probes;
    const STEPS: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];
    let mut todo: Vec<usize> = (0..probes.len()).filter(|i| probes[*i].is_none()).collect();
    while !todo.is_empty() {
        let found: Vec<(usize, (Cube, Cube))> = todo
            .iter()
            .filter_map(|&i| {
                let near: Vec<_> = STEPS.iter().filter_map(|s| grid.near(i, *s).and_then(|j| probes[j])).collect();
                (!near.is_empty()).then(|| {
                    let k = 1.0 / near.len() as f32;
                    let mean = |pick: fn(&(Cube, Cube)) -> &Cube| std::array::from_fn(|side| near.iter().map(|p| pick(p)[side]).sum::<Vec3>() * k);
                    (i, (mean(|p| &p.0), mean(|p| &p.1)))
                })
            })
            .collect();
        if found.is_empty() {
            break;
        }
        for (i, v) in found {
            probes[i] = Some(v);
        }
        todo.retain(|i| probes[*i].is_none());
    }
    let (sky, sun) = probes.into_iter().map(|p| p.unwrap_or(([Vec3::ZERO; 6], [Vec3::ZERO; 6]))).unzip();
    Baked { sky, sun }
}

/// Color en 32 bits con exponente común (`Rgb9e5Ufloat`).
pub fn rgb9e5(c: Vec3) -> u32 {
    let c = c.clamp(Vec3::ZERO, Vec3::splat(65408.0));
    let top = c.max_element();
    if top < 1e-9 {
        return 0;
    }
    let mut e = (top.log2().floor() as i32).max(-16) + 16;
    let mut k = (2.0f32).powi(e - 15 - 9);
    if (top / k).round() >= 512.0 {
        e += 1;
        k *= 2.0;
    }
    let [r, g, b] = (c / k).round().to_array().map(|v| v as u32);
    r | g << 9 | b << 18 | (e as u32) << 27
}

/// Coloca la rejilla como la lee la gráfica: `(x, 2y, 3z)`; en cada tercio de `z`, un eje, y en la mitad
/// de arriba de `y`, su lado negativo.
pub fn pack(grid: &Grid, light: &[Cube]) -> Vec<u8> {
    let s = grid.size;
    let mut out = vec![0u8; (s.x * s.y * 2 * s.z * 3 * 4) as usize];
    for (i, cube) in light.iter().enumerate() {
        let c = grid.coord(i);
        for (side, v) in cube.iter().enumerate() {
            let (axis, neg) = (side as u32 / 2, side as u32 % 2);
            let at = c.x + s.x * ((c.y + neg * s.y) + 2 * s.y * (c.z + axis * s.z));
            out[at as usize * 4..][..4].copy_from_slice(&rgb9e5(*v).to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(a: Vec3, u: Vec3, v: Vec3, albedo: Vec3) -> [Tri; 2] {
        [[a, a + u, a + u + v], [a, a + u + v, a + v]].map(|p| Tri { p, albedo, cover: 1.0, double_sided: true })
    }

    fn floor(half: f32, albedo: Vec3) -> [Tri; 2] {
        quad(Vec3::new(-half, 0.0, -half), Vec3::Z * 2.0 * half, Vec3::X * 2.0 * half, albedo)
    }

    const WHITE: Light = Light { to_sun: Vec3::Y, sun_color: Vec3::ONE, sky: &|_| Vec3::ONE };

    fn mean(v: Vec3) -> f32 {
        v.element_sum() / 3.0
    }

    #[test]
    fn a_ray_finds_the_nearest_thing_among_many() {
        let mut tris = Vec::new();
        for i in 0..400 {
            let at = Vec3::new((i % 20) as f32 * 3.0, 0.0, (i / 20) as f32 * 3.0);
            tris.extend(quad(at + Vec3::Y * (i % 7) as f32, Vec3::Z, Vec3::X, Vec3::splat(0.5)));
        }
        let scene = Scene::new(&tris);
        let mut rng = Rng::new(1);
        for i in 0..400 {
            let at = Vec3A::new((i % 20) as f32 * 3.0 + 0.4, 50.0, (i / 20) as f32 * 3.0 + 0.6);
            let hit = scene.cast(at, Vec3A::NEG_Y, 100.0, &mut rng).expect("hay una losa debajo");
            assert!((hit.distance - (50.0 - (i % 7) as f32)).abs() < 1e-3);
            assert!(scene.cast(at + Vec3A::X * 1.5, Vec3A::NEG_Y, 100.0, &mut rng).is_none());
        }
    }

    #[test]
    fn open_ground_sees_the_whole_sky_and_a_porch_much_less() {
        // Techo de 12 × 12 m a 3 m de alto, abierto por los lados.
        let mut tris = floor(100.0, Vec3::splat(0.3)).to_vec();
        tris.extend(quad(Vec3::new(-6.0, 3.0, -6.0), Vec3::Z * 12.0, Vec3::X * 12.0, Vec3::splat(0.3)));
        let grid = Grid { origin: Vec3::new(-20.0, 1.0, -20.0), cell: 2.0, size: UVec3::new(21, 3, 21) };
        let baked = bake(&Scene::new(&tris), &grid, &WHITE, 4);
        let up = |x: f32, z: f32| mean(sample(&grid, &baked.sky, Vec3A::new(x, 0.02, z), Vec3A::Y));
        assert!((up(-18.0, -18.0) - 1.0).abs() < 0.06, "{}", up(-18.0, -18.0));
        assert!(up(0.0, 0.0) < 0.4 * up(-18.0, -18.0), "{}", up(0.0, 0.0));
        // Y se va aclarando hacia la salida.
        assert!(up(0.0, 0.0) < up(5.0, 0.0) && up(5.0, 0.0) < up(9.0, 0.0));
    }

    #[test]
    fn sun_on_a_red_floor_warms_the_wall_beside_it() {
        let grid = Grid { origin: Vec3::new(-4.0, 1.0, -4.0), cell: 2.0, size: UVec3::new(5, 3, 5) };
        let baked = bake(&Scene::new(&floor(100.0, Vec3::new(0.6, 0.2, 0.1))), &grid, &WHITE, 2);
        let wall = sample(&grid, &baked.sun, Vec3A::new(0.0, 2.0, 0.0), Vec3A::X);
        // Una pared junto a un suelo sin fin ve medio suelo: la mitad de su luz, 1/π · color / 2.
        assert!((wall.x - 0.6 / std::f32::consts::TAU).abs() < 0.02, "{wall}");
        assert!(wall.x > 2.5 * wall.y && wall.y > wall.z);
    }

    #[test]
    fn points_inside_a_wall_take_the_light_from_outside() {
        // Cubo macizo de 8 m, con las caras hacia fuera. Pintado por una cara, por las dos, y con ellas del revés.
        for (double_sided, inwards) in [(false, false), (true, false), (true, true)] {
            let mut tris = floor(60.0, Vec3::splat(0.3)).to_vec();
            for (o, u, v) in [
                (Vec3::new(4.0, 0.0, -4.0), Vec3::Y, Vec3::Z),
                (Vec3::new(-4.0, 0.0, -4.0), Vec3::Z, Vec3::Y),
                (Vec3::new(-4.0, 0.0, 4.0), Vec3::X, Vec3::Y),
                (Vec3::new(-4.0, 0.0, -4.0), Vec3::Y, Vec3::X),
                (Vec3::new(-4.0, 8.0, -4.0), Vec3::Z, Vec3::X),
            ] {
                tris.extend(quad(o, u * 8.0, v * 8.0, Vec3::splat(0.5)).map(|t| Tri { double_sided, p: if inwards { [t.p[0], t.p[2], t.p[1]] } else { t.p }, ..t }));
            }
            let grid = Grid { origin: Vec3::new(-9.0, 1.0, -9.0), cell: 2.0, size: UVec3::new(10, 6, 10) };
            let baked = bake(&Scene::new(&tris), &grid, &WHITE, 4);
            // La cara este, a media altura, ve medio cielo aunque la rejilla de detrás esté enterrada.
            let wall = mean(sample(&grid, &baked.sky, Vec3A::new(4.02, 4.0, 0.0), Vec3A::X));
            assert!(wall > 0.45, "{wall}");
        }
    }

    #[test]
    fn colours_survive_packing() {
        let unpack = |v: u32| {
            let k = (2.0f32).powi((v >> 27) as i32 - 24);
            Vec3::new((v & 511) as f32, (v >> 9 & 511) as f32, (v >> 18 & 511) as f32) * k
        };
        for c in [Vec3::ONE, Vec3::new(0.02, 0.4, 0.013), Vec3::new(511.9, 3.0, 0.0), Vec3::ZERO, Vec3::splat(1e-4)] {
            assert!((unpack(rgb9e5(c)) - c).abs().max_element() <= c.max_element() / 200.0, "{c}");
        }
        let grid = Grid { origin: Vec3::ZERO, cell: 1.0, size: UVec3::new(2, 3, 4) };
        let mut light = vec![[Vec3::ZERO; 6]; grid.len()];
        light[grid.index(UVec3::new(1, 2, 3))][3] = Vec3::ONE;
        let data = pack(&grid, &light);
        assert_eq!(data.len(), 2 * 6 * 12 * 4);
        // −Y: segundo tercio, mitad de arriba.
        let at = 1 + 2 * ((2 + 3) + 6 * (3 + 4));
        assert_eq!(data[at * 4..][..4], rgb9e5(Vec3::ONE).to_le_bytes());
    }
}
