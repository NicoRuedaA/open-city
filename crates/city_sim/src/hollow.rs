//! Huecos del suelo (un río, un foso): recortan las superficies planas que tienen encima.

use city_proto::city::Point;
use glam::Vec2;

/// Trozo más pequeño que se conserva al recortar (m²): menos no lo pisa ni lo ve nadie.
const SPECK_M2: f32 = 1e-4;

/// Parte un polígono simple en triángulos (índices), con la cara hacia arriba.
pub fn triangulate(pts: &[(f32, f32)]) -> Vec<[usize; 3]> {
    type P = (f32, f32);
    let n = pts.len();
    let cross = |a: P, b: P, c: P| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let area: f32 = (0..n).map(|i| pts[i].0 * pts[(i + 1) % n].1 - pts[(i + 1) % n].0 * pts[i].1).sum();
    let mut left: Vec<usize> = (0..n).collect();
    if area < 0.0 {
        left.reverse();
    }
    let mut out = Vec::new();
    while left.len() > 2 {
        let m = left.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (pts[left[(i + m - 1) % m]], pts[left[i]], pts[left[(i + 1) % m]]);
            cross(a, b, c) > 1e-5
                && left.iter().all(|&k| {
                    let p = pts[k];
                    p == a || p == b || p == c || cross(a, b, p) < 0.0 || cross(b, c, p) < 0.0 || cross(c, a, p) < 0.0
                })
        });
        // Sin oreja solo quedan puntos en línea: se quita uno.
        let i = ear.unwrap_or(0);
        if ear.is_some() {
            out.push([left[(i + m - 1) % m], left[(i + 1) % m], left[i]]);
        }
        left.remove(i);
    }
    out
}

pub fn outline(corners: &[Point]) -> Vec<Vec2> {
    corners.iter().map(|p| Vec2::from(*p)).collect()
}

/// El doble del área, con signo.
fn turn(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum()
}

/// Triángulos de un contorno, todos con el mismo giro.
pub fn triangles(p: &[Vec2]) -> Vec<Vec<Vec2>> {
    let flat: Vec<(f32, f32)> = p.iter().map(|q| (q.x, q.y)).collect();
    triangulate(&flat)
        .into_iter()
        .map(|t| {
            let mut t = t.map(|i| p[i]).to_vec();
            if turn(&t) < 0.0 {
                t.reverse();
            }
            t
        })
        .collect()
}

/// Los mismos triángulos, como los piden los recortes del relieve (`city_proto::underpass::carve`): con
/// un cuarto punto en medio de un lado.
pub fn quads(p: &[Vec2]) -> Vec<[Point; 4]> {
    triangles(p).iter().map(|t| [t[0], t[1], t[2], t[2].midpoint(t[0])].map(Into::into)).collect()
}

/// Lados de un contorno: de dónde a dónde, y hacia dónde queda fuera.
pub fn sides(p: &[Vec2]) -> Vec<(Vec2, Vec2, Vec2)> {
    let out = turn(p).signum();
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).filter(|(a, b)| a.distance(*b) > 1e-3).map(|(a, b)| (a, b, -(b - a).normalize().perp() * out)).collect()
}

/// Lo que queda de un convexo a un lado de la recta `a`-`b`: `keep` = 1, el de dentro.
fn clip(p: &[Vec2], a: Vec2, b: Vec2, keep: f32) -> Vec<Vec2> {
    let side = |q: Vec2| (b - a).perp_dot(q - a) * keep;
    let mut out = Vec::with_capacity(p.len() + 1);
    for (i, &q) in p.iter().enumerate() {
        let r = p[(i + 1) % p.len()];
        let (s, t) = (side(q), side(r));
        if s >= 0.0 {
            out.push(q);
        }
        if (s > 0.0 && t < 0.0) || (s < 0.0 && t > 0.0) {
            out.push(q.lerp(r, s / (s - t)));
        }
    }
    out
}

/// Caja que abarca todos los contornos, con un metro de margen.
pub fn bounds(hollows: &[Vec<Vec2>]) -> (Vec2, Vec2) {
    let all = || hollows.iter().flatten().copied();
    (all().reduce(Vec2::min).unwrap_or_default() - 1.0, all().reduce(Vec2::max).unwrap_or_default() + 1.0)
}

/// Los cuatro rectángulos que rodean la caja `lo`-`hi` hasta llenar la de fuera, `[x0, z0, x1, z1]`.
pub fn frame(lo: Vec2, hi: Vec2, [x0, z0, x1, z1]: [f32; 4]) -> [(Vec2, Vec2); 4] {
    [
        (Vec2::new(x0, z0), Vec2::new(x1, lo.y)),
        (Vec2::new(x0, hi.y), Vec2::new(x1, z1)),
        (Vec2::new(x0, lo.y), Vec2::new(lo.x, hi.y)),
        (Vec2::new(hi.x, lo.y), Vec2::new(x1, hi.y)),
    ]
}

fn big_enough(p: &[Vec2]) -> bool {
    p.len() > 2 && turn(p).abs() > 2.0 * SPECK_M2
}

/// `area` menos los huecos, en trozos convexos.
pub fn cut<'a>(area: &[Vec2], hollows: impl IntoIterator<Item = &'a Vec<Vec2>>) -> Vec<Vec<Vec2>> {
    let mut pieces = triangles(area);
    for hole in hollows.into_iter().flat_map(|h| triangles(h)) {
        let edges = [(hole[0], hole[1]), (hole[1], hole[2]), (hole[2], hole[0])];
        let mut next = Vec::with_capacity(pieces.len() + 3);
        for piece in pieces {
            let mut inner = piece.clone();
            let mut outer = Vec::new();
            for (a, b) in edges {
                outer.push(clip(&inner, a, b, -1.0));
                inner = clip(&inner, a, b, 1.0);
                if !big_enough(&inner) {
                    break;
                }
            }
            if big_enough(&inner) {
                next.extend(outer.into_iter().filter(|p| big_enough(p)));
            } else {
                next.push(piece);
            }
        }
        pieces = next;
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::inside;

    fn area(pieces: &[Vec<Vec2>]) -> f32 {
        pieces.iter().map(|p| turn(p).abs() / 2.0).sum()
    }

    /// Un río en ele, cóncavo y que se sale por un lado.
    #[test]
    fn the_cut_leaves_out_exactly_the_hollow() {
        let square = [Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::splat(10.0), Vec2::new(0.0, 10.0)];
        let river = vec![Vec2::new(2.0, 2.0), Vec2::new(4.0, 2.0), Vec2::new(4.0, 6.0), Vec2::new(14.0, 6.0), Vec2::new(14.0, 8.0), Vec2::new(2.0, 8.0)];
        let left = cut(&square, [&river]);
        assert!((area(&left) - (100.0 - 8.0 - 16.0)).abs() < 0.01, "{}", area(&left));
        for i in 0..400 {
            let p = Vec2::new((i % 20) as f32 * 0.5 + 0.23, (i / 20) as f32 * 0.5 + 0.19);
            assert_eq!(left.iter().any(|q| inside(q, p)), !inside(&river, p), "{p}");
        }
        assert_eq!(cut(&square, []).len(), 2, "sin huecos no se parte más");
    }
}
