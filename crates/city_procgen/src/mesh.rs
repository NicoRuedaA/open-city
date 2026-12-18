//! Geometría: cajas alineadas a ejes y prismas convexos, en coordenadas glTF (Y arriba, fachada −Z).

/// Caja alineada a ejes, `min` < `max` en los tres ejes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Aabb {
    pub fn new(a: [f32; 3], b: [f32; 3]) -> Self {
        Self {
            min: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            max: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        }
    }

    /// Simetría respecto al plano X = 0.
    pub fn mirror_x(self) -> Self {
        Self::new([-self.max[0], self.min[1], self.min[2]], [-self.min[0], self.max[1], self.max[2]])
    }

    fn is_valid(&self) -> bool {
        (0..3).all(|i| self.max[i] - self.min[i] > 1e-4)
    }
}

/// Malla triangular indexada con normales por vértice.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Añade una cara plana convexa (vértices en orden antihorario vistos desde fuera).
    fn face(&mut self, verts: &[[f32; 3]], n: [f32; 3]) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(verts);
        self.normals.extend(std::iter::repeat_n(n, verts.len()));
        for i in 1..verts.len() as u32 - 1 {
            self.indices.extend_from_slice(&[base, base + i, base + i + 1]);
        }
    }

    /// Añade una caja: 24 vértices y 12 triángulos. Las cajas degeneradas se omiten.
    pub fn push_box(&mut self, b: Aabb) {
        if !b.is_valid() {
            return;
        }
        let ([x0, y0, z0], [x1, y1, z1]) = (b.min, b.max);
        self.face(&[[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]], [1.0, 0.0, 0.0]);
        self.face(&[[x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [x0, y0, z0]], [-1.0, 0.0, 0.0]);
        self.face(&[[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]], [0.0, 1.0, 0.0]);
        self.face(&[[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]], [0.0, -1.0, 0.0]);
        self.face(&[[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], [0.0, 0.0, 1.0]);
        self.face(&[[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]], [0.0, 0.0, -1.0]);
    }

    pub fn from_boxes(boxes: &[Aabb]) -> Self {
        let mut m = Self::default();
        for b in boxes {
            m.push_box(*b);
        }
        m
    }

    /// Cuña de escalera: prisma triangular, sección en el plano X-Y con vértices
    /// (`x_low`, 0), (`x_high`, `h`), (`x_high`, 0), extruido de `z0` a `z1`. Admite `x_high` < `x_low`
    /// (tramo simétrico). Convexo: apto como colisionador (documento 04 §3).
    pub fn wedge(x_low: f32, x_high: f32, y0: f32, h: f32, z0: f32, z1: f32) -> Self {
        let mut m = Self::default();
        let s = if x_high > x_low { 1.0 } else { -1.0 };
        let (a, b, c) = ([x_low, y0], [x_high, y0 + h], [x_high, y0]);
        // Caras laterales (triángulos), con el orden de vértices según el sentido del tramo.
        let tri = |z: f32, p: [f32; 2]| [p[0], p[1], z];
        if s > 0.0 {
            m.face(&[tri(z1, a), tri(z1, c), tri(z1, b)], [0.0, 0.0, 1.0]);
            m.face(&[tri(z0, a), tri(z0, b), tri(z0, c)], [0.0, 0.0, -1.0]);
        } else {
            m.face(&[tri(z1, a), tri(z1, b), tri(z1, c)], [0.0, 0.0, 1.0]);
            m.face(&[tri(z0, a), tri(z0, c), tri(z0, b)], [0.0, 0.0, -1.0]);
        }
        // Rampa (normal hacia arriba y hacia atrás del tramo).
        let (dx, dy) = (x_high - x_low, h);
        let len = libm::sqrtf(dx * dx + dy * dy);
        let n = [-s * dy / len, dx.abs() / len, 0.0];
        let ramp = [tri(z0, a), tri(z1, a), tri(z1, b), tri(z0, b)];
        if s > 0.0 { m.face(&ramp, n) } else { m.face(&[ramp[3], ramp[2], ramp[1], ramp[0]], n) }
        // Cara vertical del extremo alto y base.
        let back = [tri(z0, c), tri(z0, b), tri(z1, b), tri(z1, c)];
        if s > 0.0 { m.face(&back, [1.0, 0.0, 0.0]) } else { m.face(&[back[3], back[2], back[1], back[0]], [-1.0, 0.0, 0.0]) }
        let base = [tri(z0, a), tri(z0, c), tri(z1, c), tri(z1, a)];
        if s > 0.0 { m.face(&base, [0.0, -1.0, 0.0]) } else { m.face(&[base[3], base[2], base[1], base[0]], [0.0, -1.0, 0.0]) }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Volumen con signo por divergencia: positivo si todas las caras miran hacia fuera.
    fn signed_volume(m: &Mesh) -> f32 {
        m.indices
            .chunks(3)
            .map(|t| {
                let [a, b, c] = [m.positions[t[0] as usize], m.positions[t[1] as usize], m.positions[t[2] as usize]];
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0
            })
            .sum()
    }

    #[test]
    fn box_and_wedges_are_closed_and_outward() {
        let b = Mesh::from_boxes(&[Aabb::new([0.0, 0.0, 0.0], [2.0, 3.0, 4.0])]);
        assert_eq!(b.triangles(), 12);
        assert!((signed_volume(&b) - 24.0).abs() < 1e-4);
        for (lo, hi) in [(0.0, 5.0), (5.0, 0.0)] {
            let w = Mesh::wedge(lo, hi, 0.0, 3.5, 1.0, 2.0);
            assert!((signed_volume(&w) - 5.0 * 3.5 / 2.0).abs() < 1e-3, "{lo}->{hi}: {}", signed_volume(&w));
        }
    }
}
