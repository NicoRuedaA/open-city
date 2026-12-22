//! Piezas simples (cajas, caras) con textura en metros y color por vértice,
//! juntas en una sola malla.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

#[derive(Default)]
pub(crate) struct Shape {
    pub pos: Vec<[f32; 3]>,
    pub nor: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

/// Textura proyectada por la cara que más se ve, en metros.
pub(crate) fn metres(p: Vec3, n: Vec3) -> Vec2 {
    let m = n.abs();
    if m.y > m.x && m.y > m.z {
        p.xz()
    } else if m.x > m.z {
        Vec2::new(p.z, -p.y)
    } else {
        Vec2::new(p.x, -p.y)
    }
}

impl Shape {
    pub fn vertex(&mut self, p: Vec3, n: Vec3, uv: Vec2, c: [f32; 3]) -> u32 {
        self.pos.push(p.to_array());
        self.nor.push(n.to_array());
        self.uv.push(uv.to_array());
        self.col.push([c[0], c[1], c[2], 1.0]);
        self.pos.len() as u32 - 1
    }

    /// Cara de cuatro esquinas, en sentido contrario al reloj vista de frente.
    pub fn quad(&mut self, p: [Vec3; 4], uv: Option<[Vec2; 4]>, c: [f32; 3]) {
        let n = (p[2] - p[0]).cross(p[3] - p[1]).normalize_or(Vec3::Y);
        let i = self.pos.len() as u32;
        for (k, q) in p.iter().enumerate() {
            self.vertex(*q, n, uv.map_or_else(|| metres(*q, n), |u| u[k]), c);
        }
        self.idx.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    pub fn cuboid(&mut self, min: Vec3, max: Vec3, c: [f32; 3]) {
        self.block(Transform::from_translation((min + max) / 2.0), max - min, c);
    }

    /// Caja colocada y girada.
    pub fn block(&mut self, tf: Transform, size: Vec3, c: [f32; 3]) {
        let h = size / 2.0;
        for (n, u) in [(Vec3::X, Vec3::NEG_Z), (Vec3::NEG_X, Vec3::Z), (Vec3::Y, Vec3::X), (Vec3::NEG_Y, Vec3::X), (Vec3::Z, Vec3::X), (Vec3::NEG_Z, Vec3::NEG_X)] {
            let v = n.cross(u);
            let at = |a: f32, b: f32| tf.transform_point((n + u * a + v * b) * h);
            self.quad([at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], None, c);
        }
    }

    pub fn into_mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Color de pantalla a luz lineal, que es lo que esperan los vértices.
pub(crate) fn linear(r: f32, g: f32, b: f32) -> [f32; 3] {
    let c = Color::srgb(r, g, b).to_linear();
    [c.red, c.green, c.blue]
}

/// Número en [0, 1) a partir de una semilla.
pub(crate) fn chance(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    (x % 10_007) as f32 / 10_007.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_faces_look_outwards() {
        let mut s = Shape::default();
        s.cuboid(Vec3::splat(-1.0), Vec3::splat(1.0), [1.0; 3]);
        for (i, t) in s.idx.chunks_exact(3).enumerate() {
            let [a, b, c] = [0, 1, 2].map(|k| Vec3::from_array(s.pos[t[k] as usize]));
            let n = (b - a).cross(c - a);
            assert!(n.dot(a + b + c) > 0.0, "triángulo {i} mira hacia dentro");
            assert!(n.dot(Vec3::from_array(s.nor[t[0] as usize])) > 0.0);
        }
    }
}
