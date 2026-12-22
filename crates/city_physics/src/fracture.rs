//! Rotura irregular tipo Voronoi de un panel (fase 5).
//!
//! El panel se reparte en el plano de su cara grande: cada semilla se queda
//! con los puntos que tiene más cerca. Con más semillas junto al impacto
//! salen trozos pequeños allí y grandes lejos. Los trozos encajan entre sí,
//! así que al nacer no se empujan unos a otros.

use bevy::math::{Mat3, Quat, Vec2, Vec3};

/// Plano de la cara grande de una caja: giro que lleva Z a su lado más fino,
/// y sus medidas (ancho, alto, grosor) en ese plano.
pub fn panel_frame(size: Vec3) -> (Quat, Vec3) {
    let (x, z) = match city_stream::thin_axis(size.to_array()) {
        0 => (Vec3::NEG_Z, Vec3::X),
        1 => (Vec3::X, Vec3::Y),
        _ => (Vec3::X, Vec3::Z),
    };
    let y = z.cross(x);
    (Quat::from_mat3(&Mat3::from_cols(x, y, z)), Vec3::new(size.dot(x.abs()), size.dot(y.abs()), size.dot(z.abs())))
}

/// Trozo: contorno convexo (antihorario) relativo a su centro.
#[derive(Debug, Clone)]
pub struct Cell {
    pub center: Vec2,
    pub outline: Vec<Vec2>,
    pub area: f32,
}

/// Semillas en un panel `w` × `h` centrado en el origen. Con impacto, casi
/// la mitad se agrupan a su alrededor.
pub fn seeds(w: f32, h: f32, n: usize, impact: Option<Vec2>, mut rnd: impl FnMut() -> f32) -> Vec<Vec2> {
    let half = Vec2::new(w, h) / 2.0;
    let near = if impact.is_some() { n * 9 / 20 } else { 0 };
    let far = (n - near).max(1);
    // Rejilla desordenada: reparte mejor que el azar puro.
    let nx = ((far as f32 * w / h).sqrt().round() as usize).clamp(1, far);
    let ny = far.div_ceil(nx);
    let mut out = Vec::with_capacity(n);
    for k in 0..far {
        let (i, j) = (k % nx, k / nx);
        let jitter = Vec2::new(rnd(), rnd()) * 0.9 + 0.05;
        out.push((Vec2::new(i as f32, j as f32) + jitter) / Vec2::new(nx as f32, ny as f32) * (half * 2.0) - half);
    }
    if let Some(at) = impact {
        for _ in 0..near {
            let r = 0.9 * rnd() * rnd().sqrt() + 0.04;
            let a = rnd() * std::f32::consts::TAU;
            out.push((at + Vec2::from_angle(a) * r).clamp(-half * 0.98, half * 0.98));
        }
    }
    out
}

pub fn voronoi(w: f32, h: f32, seeds: &[Vec2]) -> Vec<Cell> {
    let half = Vec2::new(w, h) / 2.0;
    let mut cells = Vec::with_capacity(seeds.len());
    for (i, &s) in seeds.iter().enumerate() {
        let mut poly = vec![-half, Vec2::new(half.x, -half.y), half, Vec2::new(-half.x, half.y)];
        for (j, &o) in seeds.iter().enumerate() {
            if i == j || poly.len() < 3 {
                continue;
            }
            // Se queda con el lado de la mediatriz que toca a `s`.
            let n = o - s;
            if n.length_squared() < 1e-8 {
                if j < i {
                    poly.clear();
                }
                continue;
            }
            let limit = n.dot((o + s) / 2.0);
            let mut cut = Vec::with_capacity(poly.len() + 1);
            for k in 0..poly.len() {
                let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
                let (da, db) = (n.dot(a) - limit, n.dot(b) - limit);
                if da <= 0.0 {
                    cut.push(a);
                }
                if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                    cut.push(a + (b - a) * (da / (da - db)));
                }
            }
            poly = cut;
        }
        // Vértices casi repetidos estropean la envolvente convexa.
        poly.dedup_by(|a, b| a.distance_squared(*b) < 1e-4);
        if poly.len() > 2 && poly[0].distance_squared(poly[poly.len() - 1]) < 1e-4 {
            poly.pop();
        }
        if poly.len() < 3 {
            continue;
        }
        let area = (0..poly.len()).map(|k| poly[k].perp_dot(poly[(k + 1) % poly.len()])).sum::<f32>() / 2.0;
        if area < 1e-3 {
            continue;
        }
        let center = poly.iter().sum::<Vec2>() / poly.len() as f32;
        cells.push(Cell { center, outline: poly.iter().map(|p| *p - center).collect(), area });
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rnd() -> impl FnMut() -> f32 {
        let mut x = 7u32;
        move || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 8) as f32 / (1 << 24) as f32
        }
    }

    #[test]
    fn cells_fill_the_panel_and_are_convex() {
        let cells = voronoi(3.5, 3.0, &seeds(3.5, 3.0, 24, Some(Vec2::new(0.8, -0.4)), rnd()));
        let area: f32 = cells.iter().map(|c| c.area).sum();
        assert!((area - 10.5).abs() < 0.05, "los trozos cubren el panel: {area}");
        for c in &cells {
            let n = c.outline.len();
            for k in 0..n {
                let (a, b, d) = (c.outline[k], c.outline[(k + 1) % n], c.outline[(k + 2) % n]);
                assert!((b - a).perp_dot(d - b) > -1e-4, "contorno convexo");
            }
        }
    }

    #[test]
    fn pieces_are_small_near_the_impact_and_large_far_away() {
        let at = Vec2::new(-1.0, 0.0);
        let cells = voronoi(5.0, 3.0, &seeds(5.0, 3.0, 30, Some(at), rnd()));
        let mean = |near: bool| {
            let v: Vec<f32> = cells.iter().filter(|c| (c.center.distance(at) < 0.9) == near).map(|c| c.area).collect();
            v.iter().sum::<f32>() / v.len() as f32
        };
        assert!(mean(true) * 2.5 < mean(false), "cerca {} lejos {}", mean(true), mean(false));
    }
}
