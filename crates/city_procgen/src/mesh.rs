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

/// Material con nombre: el juego lo reconoce y le pone textura.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub name: &'static str,
    pub roughness: f32,
    /// Se recorta por la transparencia de la textura y se ve por las dos caras.
    pub masked: bool,
}

/// Malla triangular indexada con normales por vértice.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    /// Coordenadas de textura en metros (u a lo largo, v hacia abajo). Vacío
    /// en las mallas de color liso.
    pub uvs: Vec<[f32; 2]>,
    /// Tangentes glTF (xyz, signo). Vacío en las mallas de color liso.
    pub tangents: Vec<[f32; 4]>,
    pub look: Option<Look>,
}

impl Mesh {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Añade las caras de otra malla del mismo acabado.
    pub fn append(&mut self, other: &Mesh) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        self.tangents.extend_from_slice(&other.tangents);
        self.indices.extend(other.indices.iter().map(|i| i + base));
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

    /// Cara plana convexa con normal calculada (vértices antihorarios vistos desde fuera).
    pub fn push_face(&mut self, verts: &[[f32; 3]]) {
        if verts.len() < 3 {
            return;
        }
        let (a, b, c) = (verts[0], verts[1], verts[2]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = libm::sqrtf(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
        if len < 1e-9 {
            return;
        }
        self.face(verts, [n[0] / len, n[1] / len, n[2] / len]);
    }

    /// Cara plana con textura: un par de coordenadas por vértice y la misma
    /// tangente en todos. No se mezcla con caras sin textura en una malla.
    pub fn push_textured_face(&mut self, verts: &[[f32; 3]], n: [f32; 3], uvs: &[[f32; 2]], tangent: [f32; 4]) {
        debug_assert_eq!(verts.len(), uvs.len());
        debug_assert_eq!(self.uvs.len(), self.positions.len());
        self.face(verts, n);
        self.uvs.extend_from_slice(uvs);
        self.tangents.extend(std::iter::repeat_n(tangent, verts.len()));
    }

    /// Caja orientada: esquina `origin` y tres aristas `axes` (vectores completos, no unitarios).
    /// Las caras miran hacia fuera sea cual sea el sentido de los tres ejes.
    pub fn push_oriented_box(&mut self, origin: [f32; 3], axes: [[f32; 3]; 3]) {
        let corner = |i: usize, j: usize, k: usize| {
            [
                origin[0] + axes[0][0] * i as f32 + axes[1][0] * j as f32 + axes[2][0] * k as f32,
                origin[1] + axes[0][1] * i as f32 + axes[1][1] * j as f32 + axes[2][1] * k as f32,
                origin[2] + axes[0][2] * i as f32 + axes[1][2] * j as f32 + axes[2][2] * k as f32,
            ]
        };
        let c = |bits: usize| corner(bits & 1, (bits >> 1) & 1, (bits >> 2) & 1);
        for quad in [[1, 3, 7, 5], [2, 0, 4, 6], [2, 6, 7, 3], [0, 1, 5, 4], [4, 5, 7, 6], [1, 0, 2, 3]] {
            self.push_outward(quad.map(c), axes);
        }
    }

    /// Cara de una caja, dada la vuelta si los ejes forman un triedro inverso.
    fn push_outward(&mut self, mut quad: [[f32; 3]; 4], [a, b, c]: [[f32; 3]; 3]) {
        let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0]);
        if det < 0.0 {
            quad.reverse();
        }
        self.push_face(&quad);
    }

    /// Solo las dos caras perpendiculares al eje más corto de la caja
    /// orientada (tabiques y zócalos: 4 triángulos en vez de 12; el
    /// canto apenas se ve y la colisión va aparte).
    pub fn push_oriented_box_faces(&mut self, origin: [f32; 3], axes: [[f32; 3]; 3]) {
        let corner = |i: usize, j: usize, k: usize| {
            [
                origin[0] + axes[0][0] * i as f32 + axes[1][0] * j as f32 + axes[2][0] * k as f32,
                origin[1] + axes[0][1] * i as f32 + axes[1][1] * j as f32 + axes[2][1] * k as f32,
                origin[2] + axes[0][2] * i as f32 + axes[1][2] * j as f32 + axes[2][2] * k as f32,
            ]
        };
        let c = |bits: usize| corner(bits & 1, (bits >> 1) & 1, (bits >> 2) & 1);
        let len = |a: [f32; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        let thin = (0..3).min_by(|&a, &b| len(axes[a]).partial_cmp(&len(axes[b])).unwrap()).unwrap();
        let quads: [[usize; 4]; 2] = match thin {
            0 => [[1, 3, 7, 5], [2, 0, 4, 6]],
            1 => [[2, 6, 7, 3], [0, 1, 5, 4]],
            _ => [[4, 5, 7, 6], [1, 0, 2, 3]],
        };
        for quad in quads {
            self.push_outward(quad.map(c), axes);
        }
    }

    /// Prisma vertical sobre un polígono simple en planta (x, z), de `y0` a `y1`.
    /// Triangulación por recorte de orejas; el polígono puede venir en cualquier sentido.
    pub fn push_polygon_prism(&mut self, poly: &[[f32; 2]], y0: f32, y1: f32) {
        let poly = ccw_xz(poly);
        if poly.len() < 3 || y1 - y0 < 1e-4 {
            return;
        }
        for t in triangulate(&poly) {
            self.push_face(&t.map(|i| [poly[i][0], y1, poly[i][1]]).into_iter().rev().collect::<Vec<_>>());
            self.push_face(&t.map(|i| [poly[i][0], y0, poly[i][1]]));
        }
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            self.push_face(&[[a[0], y0, a[1]], [a[0], y1, a[1]], [b[0], y1, b[1]], [b[0], y0, b[1]]]);
        }
    }

    /// Prisma sin cara superior (fondo + laterales): forjado segmentado,
    /// cuya cara de arriba lleva otro color y se añade con
    /// [`Mesh::push_polygon_top`]. Mitad de triángulos que dos prismas.
    pub fn push_polygon_prism_open(&mut self, poly: &[[f32; 2]], y0: f32, y1: f32) {
        let poly = ccw_xz(poly);
        if poly.len() < 3 || y1 - y0 < 1e-4 {
            return;
        }
        for t in triangulate(&poly) {
            self.push_face(&t.map(|i| [poly[i][0], y0, poly[i][1]]));
        }
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            self.push_face(&[[a[0], y0, a[1]], [a[0], y1, a[1]], [b[0], y1, b[1]], [b[0], y0, b[1]]]);
        }
    }

    /// Solo la cara superior de un prisma en planta.
    pub fn push_polygon_top(&mut self, poly: &[[f32; 2]], y: f32) {
        let poly = ccw_xz(poly);
        if poly.len() < 3 {
            return;
        }
        for t in triangulate(&poly) {
            self.push_face(&t.map(|i| [poly[i][0], y, poly[i][1]]).into_iter().rev().collect::<Vec<_>>());
        }
    }

    /// Solo la cara inferior de un prisma en planta.
    pub fn push_polygon_bottom(&mut self, poly: &[[f32; 2]], y: f32) {
        let poly = ccw_xz(poly);
        if poly.len() < 3 {
            return;
        }
        for t in triangulate(&poly) {
            self.push_face(&t.map(|i| [poly[i][0], y, poly[i][1]]));
        }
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

/// Polígono en sentido antihorario en el plano (x, z) tratado como plano matemático.
pub fn ccw_xz(poly: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let area2: f32 = (0..poly.len()).map(|i| {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        a[0] * b[1] - b[0] * a[1]
    }).sum();
    if area2 >= 0.0 { poly.to_vec() } else { poly.iter().rev().copied().collect() }
}

/// Recorte de orejas sobre polígono simple CCW en (x, z). Devuelve índices.
fn triangulate(poly: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let n = poly.len();
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::new();
    let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n * 4 {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (poly[ia], poly[ib], poly[ic]);
            if cross(a, b, c) <= 1e-9 {
                continue;
            }
            let inside = idx.iter().any(|&j| {
                if j == ia || j == ib || j == ic {
                    return false;
                }
                let p = poly[j];
                cross(a, b, p) > 1e-9 && cross(b, c, p) > 1e-9 && cross(c, a, p) > 1e-9
            });
            if !inside {
                out.push([ia, ib, ic]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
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

    /// Con cualquier orden de ejes, la caja mira hacia fuera y la versión de
    /// dos caras dibuja las grandes (los tabiques salían sin paredes).
    #[test]
    fn oriented_boxes_face_outwards_and_keep_their_big_sides() {
        let (long, thin, tall) = ([3.0, 0.0, 0.0], [0.0, 0.0, 0.12], [0.0, 2.5, 0.0]);
        for axes in [[long, thin, tall], [thin, long, tall], [long, tall, thin], [tall, thin, long], [thin, tall, long], [tall, long, thin]] {
            let mut full = Mesh::default();
            full.push_oriented_box([0.0; 3], axes);
            assert!((signed_volume(&full) - 3.0 * 0.12 * 2.5).abs() < 1e-3, "{axes:?}");
            let mut sides = Mesh::default();
            sides.push_oriented_box_faces([0.0; 3], axes);
            assert_eq!(sides.triangles(), 4);
            for (p, n) in sides.positions.iter().zip(&sides.normals) {
                assert!((n[2] - if p[2] > 0.06 { 1.0 } else { -1.0 }).abs() < 1e-3, "{axes:?}");
            }
        }
    }
}
