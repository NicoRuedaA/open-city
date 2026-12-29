//! Los árboles del territorio: unas pocas mallas por especie, hechas al arrancar y compartidas por
//! todos. Cada una mide [`TALL_M`]; quien la pone la escala a la altura que midió el vuelo LiDAR.

use super::{chance, linear, Buffer, Layer, Layers, Skin};
use bevy::prelude::*;
use city_proto::territory::{Planted, Tree, TILE_M};
use std::collections::HashMap;
use std::f32::consts::TAU;

/// Alto con el que se construyen las mallas (m).
pub const TALL_M: f32 = 9.0;
/// Formas distintas de cada especie.
pub const SHAPES: usize = 3;

/// Cuánto detalle lleva un árbol según lo lejos que está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    /// Se pasa a su lado.
    Rich,
    /// Se ve desde la calle: un sexto de las láminas, más grandes.
    Light,
    /// Nunca se tiene cerca: va junto a otros en una sola malla ([`groves`]).
    Distant,
}

/// Azar que se va gastando.
struct Dice(u64, u64);

impl Dice {
    fn next(&mut self) -> f32 {
        self.1 += 1;
        chance(self.0, self.1)
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
    fn dir(&mut self) -> Vec3 {
        let (y, a) = (self.range(-1.0, 1.0), self.range(0.0, TAU));
        let r = (1.0 - y * y).sqrt();
        Vec3::new(r * a.cos(), y, r * a.sin())
    }
}

/// Cómo es la copa de una especie.
struct Habit {
    leaves: &'static str,
    tint: (f32, f32, f32),
    bark: (f32, f32, f32),
    /// Alto del tronco hasta la primera rama, en partes del total.
    fork: f32,
    trunk: f32,
    /// Matas de la copa: cuántas, hasta dónde se abren, entre qué alturas, y su medio tamaño.
    clumps: usize,
    reach: f32,
    from: f32,
    to: f32,
    size: Vec3,
    /// Láminas de cada mata y su lado (m).
    cards: usize,
    card: f32,
}

fn habit(kind: Tree) -> Habit {
    let base = Habit { leaves: "seto_verde", tint: (1.0, 1.0, 1.0), bark: (0.62, 0.55, 0.46), fork: 0.36, trunk: 0.24, clumps: 9, reach: 0.24, from: 0.52, to: 0.86, size: Vec3::new(1.30, 1.0, 1.30), cards: 44, card: 0.95 };
    match kind {
        Tree::Plane => Habit { leaves: "platano_hojas_diff", tint: (1.0, 1.0, 0.80), bark: (1.0, 1.0, 1.0), clumps: 13, ..base },
        // Pino carrasco: tronco largo y nubes planas arriba.
        Tree::Pine => Habit { tint: (0.62, 0.74, 0.42), bark: (0.52, 0.42, 0.34), fork: 0.50, trunk: 0.20, clumps: 8, reach: 0.25, from: 0.62, to: 0.93, size: Vec3::new(1.45, 0.62, 1.45), cards: 52, card: 0.80, ..base },
        Tree::Ficus => Habit { tint: (0.58, 0.70, 0.50), fork: 0.28, trunk: 0.30, clumps: 12, reach: 0.27, from: 0.42, to: 0.84, size: Vec3::new(1.45, 1.20, 1.45), cards: 58, ..base },
        Tree::Olive => Habit { leaves: "seto_plata", tint: (0.86, 0.90, 0.80), bark: (0.55, 0.50, 0.43), fork: 0.22, trunk: 0.42, clumps: 9, reach: 0.30, from: 0.42, to: 0.84, size: Vec3::new(1.55, 1.15, 1.55), cards: 46, card: 0.90 },
        Tree::Oak => Habit { tint: (0.52, 0.60, 0.38), bark: (0.42, 0.37, 0.31), fork: 0.22, trunk: 0.34, clumps: 13, reach: 0.31, from: 0.36, to: 0.82, size: Vec3::new(1.55, 1.25, 1.55), cards: 56, ..base },
        Tree::Cypress => Habit { tint: (0.46, 0.56, 0.40), bark: (0.48, 0.40, 0.33), fork: 0.10, trunk: 0.13, clumps: 9, reach: 0.0, from: 0.10, to: 0.94, size: Vec3::new(0.62, 0.95, 0.62), cards: 40, card: 0.62, ..base },
        Tree::Palm => Habit { tint: (0.40, 0.50, 0.24), bark: (0.60, 0.50, 0.40), fork: 0.86, trunk: 0.20, clumps: 0, ..base },
    }
}

/// Una lámina con una ramita de la textura (cuatro por textura), con luz `light`.
#[allow(clippy::too_many_arguments)]
fn card(b: &mut Buffer, root: Vec3, dir: Vec3, side: Vec3, size: f32, normal: Vec3, cell: u32, col: [f32; 4]) {
    let first = b.pos.len() as u32;
    let (u0, v0) = ((cell % 2) as f32 * 0.5, (cell / 2 % 2) as f32 * 0.5);
    for (s, t) in [(-0.5f32, 0.0f32), (0.5, 0.0), (0.5, 1.0), (-0.5, 1.0)] {
        b.vertex((root + side * s * size + dir * t * size).to_array(), normal.to_array(), [u0 + 0.004 + (0.5 + s) * 0.492, v0 + 0.004 + (1.0 - t) * 0.492], [1.0, 0.0, 0.0, 1.0], col);
    }
    b.idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
}

/// Tronco y copa de un árbol.
pub fn tree(kind: Tree, shape: usize, detail: Detail) -> Vec<Layer> {
    grow(kind, shape, detail).into_iter().filter(|(_, b)| !b.is_empty()).map(|(skin, b)| Layer { skin, mesh: b.mesh() }).collect()
}

/// Cómo se planta un árbol a la altura `y`: los bajos son más anchos de lo que les toca, y no hay dos iguales.
pub fn stand(t: &Planted, y: f32) -> Transform {
    let k = t.height / TALL_M;
    let wide = k * (0.90 + 0.25 * ((t.seed as f32 * 0.37).fract())) * (1.0 / k.clamp(0.35, 1.0)).powf(0.25);
    Transform::from_xyz(t.at[0], y, t.at[1]).with_rotation(Quat::from_rotation_y(t.seed as f32 * 0.024_543_7)).with_scale(Vec3::new(wide, k, wide))
}

/// Los árboles lejanos de una tesela, juntos por cuartos: miles de árboles sueltos cuestan más de repasar
/// que de dibujar.
pub fn groves(all: impl Iterator<Item = (Planted, f32)>) -> Vec<Layer> {
    let mut models: HashMap<(u8, usize), [(Skin, Buffer); 2]> = HashMap::new();
    let mut quarters: [Layers; 4] = Default::default();
    for (t, y) in all {
        let shape = t.seed as usize % SHAPES;
        let model = models.entry((t.kind as u8, shape)).or_insert_with(|| grow(t.kind, shape, Detail::Distant));
        let tf = stand(&t, y);
        let quarter = usize::from(t.at[0] > TILE_M / 2.0) + 2 * usize::from(t.at[1] > TILE_M / 2.0);
        for (skin, b) in model.iter().filter(|(_, b)| !b.is_empty()) {
            let out = quarters[quarter].of(*skin);
            let first = out.pos.len() as u32;
            for i in 0..b.pos.len() {
                let normal = tf.rotation * (Vec3::from(b.nor[i]) / tf.scale).normalize_or(Vec3::Y);
                let [x, y, z, w] = b.tan[i];
                let along = tf.rotation * (Vec3::new(x, y, z) * tf.scale).normalize_or(Vec3::X);
                out.vertex(tf.transform_point(b.pos[i].into()).to_array(), normal.to_array(), b.uv[i], [along.x, along.y, along.z, w], b.col[i]);
            }
            out.idx.extend(b.idx.iter().map(|i| first + i));
        }
    }
    quarters.into_iter().flat_map(Layers::finish).collect()
}

fn grow(kind: Tree, shape: usize, detail: Detail) -> [(Skin, Buffer); 2] {
    let rich = detail == Detail::Rich;
    let h = habit(kind);
    let mut d = Dice(kind as u64 * 131 + shape as u64 + 17, 0);
    let (mut bark, mut crown) = (Buffer::default(), Buffer::default());
    let wood = linear(h.bark.0, h.bark.1, h.bark.2);
    let sides = match detail { Detail::Rich => 8, Detail::Light => 4, Detail::Distant => 3 };
    let lean = Vec3::new(d.range(-0.05, 0.05), 0.0, d.range(-0.05, 0.05)) * TALL_M;
    let fork = Vec3::Y * TALL_M * h.fork + lean;
    if kind == Tree::Palm {
        palm(&mut bark, &mut crown, fork, &h, &mut d, detail);
    } else {
        bark.tube(Vec3::Y * -0.25, fork, h.trunk * 1.15, h.trunk * 0.75, sides, wood);
        let middle = Vec3::Y * TALL_M * (h.from + h.to) / 2.0;
        let spread = Vec3::new(TALL_M * h.reach + h.size.x, TALL_M * (h.to - h.from) / 2.0 + h.size.y, TALL_M * h.reach + h.size.z);
        let turn = d.range(0.0, TAU);
        for i in 0..h.clumps {
            let f = i as f32 / (h.clumps - 1).max(1) as f32;
            let (tip, size) = if h.reach == 0.0 {
                // Ciprés: matas apiladas que se afinan.
                let k = 1.0 - 0.75 * f;
                (Vec3::Y * TALL_M * (h.from + (h.to - h.from) * f), Vec3::new(h.size.x * k, h.size.y, h.size.z * k))
            } else {
                let a = turn + i as f32 * 2.399_963;
                let r = TALL_M * h.reach * (1.0 - 0.75 * f * f) * d.range(0.75, 1.12);
                (Vec3::new(a.cos() * r, TALL_M * (h.from + (h.to - h.from) * f), a.sin() * r) + lean, h.size * d.range(0.85, 1.15))
            };
            if h.reach > 0.0 && (rich || detail == Detail::Light && i % 3 == 0) {
                let knee = fork.lerp(tip, 0.5) + Vec3::Y * 0.2;
                bark.tube(fork, knee, h.trunk * 0.55, h.trunk * 0.32, sides.min(6), wood);
                bark.tube(knee, tip, h.trunk * 0.32, 0.03, sides.min(6), wood);
            }
            let (n, side) = match detail {
                Detail::Rich => (h.cards, h.card),
                Detail::Light => ((h.cards / 6).max(4), h.card * 2.1),
                Detail::Distant => (3, h.card * 3.0),
            };
            for _ in 0..n {
                let p = tip + d.dir() * size * d.next().sqrt();
                let out = (p - middle) / spread;
                let (dir, face) = (d.dir(), d.dir());
                let across = dir.cross(face).normalize_or(Vec3::X);
                // Por dentro y por debajo llega menos luz.
                let light = ((0.42 + 0.45 * out.length().min(1.2) + 0.18 * out.y) * d.range(0.85, 1.15)).max(0.15);
                let normal = (out.normalize_or(Vec3::Y) + Vec3::Y * 0.25).normalize();
                let s = side * d.range(0.8, 1.2);
                let tint = linear(h.tint.0, h.tint.1, h.tint.2);
                card(&mut crown, p - dir * s / 2.0, dir, across, s, normal, (d.next() * 4.0) as u32, [tint[0] * light, tint[1] * light, tint[2] * light, 1.0]);
            }
        }
    }
    let leaves = if kind == Tree::Palm { Skin::Plain } else { Skin::Leaves(h.leaves) };
    [(Skin::Bark, bark), (leaves, crown)]
}

/// Palmera: estípite y palmas arqueadas, con sus folíolos en dos tiras en uve.
fn palm(bark: &mut Buffer, crown: &mut Buffer, top: Vec3, h: &Habit, d: &mut Dice, detail: Detail) {
    let wood = linear(h.bark.0, h.bark.1, h.bark.2);
    let knee = top * 0.5 + Vec3::new(d.range(-0.12, 0.12), 0.0, d.range(-0.12, 0.12));
    let sides = match detail { Detail::Rich => 9, Detail::Light => 5, Detail::Distant => 3 };
    bark.tube(Vec3::Y * -0.25, knee, h.trunk * 1.2, h.trunk, sides, wood);
    bark.tube(knee, top, h.trunk, h.trunk * 1.1, sides, wood);
    let (fronds, steps) = match detail { Detail::Rich => (30, 7), Detail::Light => (14, 3), Detail::Distant => (9, 2) };
    for i in 0..fronds {
        let a = i as f32 * 2.399_963;
        // Las de fuera cuelgan y las de dentro suben.
        let rise = 1.15 - 1.75 * i as f32 / fronds as f32;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let long = TALL_M * 0.30 * d.range(0.88, 1.10);
        let rib = |t: f32| top + out * long * t * (1.0 - 0.18 * t) + Vec3::Y * long * (rise * t - 0.95 * t * t);
        let across = Vec3::new(-a.sin(), 0.0, a.cos());
        let shade = d.range(0.75, 1.1) * if rise < -0.2 { 0.8 } else { 1.0 };
        let col = linear(h.tint.0 * shade, h.tint.1 * shade, h.tint.2 * shade);
        let wide = |t: f32| 0.42 * (1.0 - (2.0 * t - 0.8).powi(2) * 0.55).max(0.08);
        for k in 0..steps {
            let (t0, t1) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
            for s in [-1.0f32, 1.0] {
                let edge = |t: f32| rib(t) + across * s * wide(t) + Vec3::Y * wide(t) * 0.35;
                let quad = [rib(t0), rib(t1), edge(t1), edge(t0)];
                // Se ve por las dos caras.
                crown.face(&quad, col);
                crown.face(&[quad[3], quad[2], quad[1], quad[0]], [col[0] * 0.8, col[1] * 0.8, col[2] * 0.8, 1.0]);
            }
        }
    }
}

/// Ancho del tronco a la altura del pecho, en partes de la altura.
pub fn trunk_radius(kind: Tree, height: f32) -> f32 {
    habit(kind).trunk * height / TALL_M
}

pub const KINDS: [Tree; 7] = [Tree::Plane, Tree::Pine, Tree::Palm, Tree::Ficus, Tree::Olive, Tree::Oak, Tree::Cypress];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tree_fits_its_height_and_gets_lighter() {
        for kind in KINDS {
            for shape in 0..SHAPES {
                let (rich, light) = (tree(kind, shape, Detail::Rich), tree(kind, shape, Detail::Light));
                let count = |l: &[Layer]| l.iter().map(|l| l.mesh.indices().unwrap().len() / 3).sum::<usize>();
                assert!(count(&rich) < 2200 && count(&light) < 420 && count(&light) * 3 < count(&rich), "{kind:?}: {} y {}", count(&rich), count(&light));
                let far = tree(kind, shape, Detail::Distant);
                assert!(count(&far) * 3 < count(&light) * 2, "{kind:?}: {} y {}", count(&light), count(&far));
            }
        }
    }

    /// Los árboles juntos quedan donde estarían sueltos, y cada uno en su cuarto.
    #[test]
    fn a_grove_stands_where_its_trees_do() {
        let planted = |x: f32, z: f32| Planted { at: [x, z], height: 9.0, kind: Tree::Pine, seed: 3 };
        let layers = groves([(planted(30.0, 40.0), 5.0), (planted(200.0, 40.0), 7.0)].into_iter());
        assert_eq!(layers.len(), 4, "tronco y copa en dos cuartos");
        for (l, (x, y)) in layers.iter().zip([(30.0, 5.0), (30.0, 5.0), (200.0, 7.0), (200.0, 7.0)]) {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) = l.mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
            assert!(pos.iter().all(|p| (p[0] - x).abs() < 7.0 && (p[2] - 40.0).abs() < 7.0 && p[1] > y - 0.5 && p[1] < y + 12.0), "{:?}", l.skin);
        }
    }
}
