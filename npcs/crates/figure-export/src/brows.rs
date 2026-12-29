//! Brows painted on the picture of the skin, hair by hair. Strips as thin as
//! these hairs are narrower than a pixel, and engines would draw them as dots.

use face_render::Atlas;
use glam::{Vec2, Vec3};

use crate::hair::{Strand, Tones};
use crate::shape::Shape;

/// Stretches of a hair.
const PIECES: usize = 6;

/// A triangle of the skin and its place on the picture (pixels).
struct Tile {
    corners: [Vec3; 3],
    places: [Vec2; 3],
    middle: Vec3,
    reach: f32,
    /// Pixels in a meter.
    scale: f32,
}

impl Tile {
    fn new(corners: [Vec3; 3], places: [Vec2; 3]) -> Option<Self> {
        let [a, b, c] = corners;
        let [p, q, r] = places;
        let area = (b - a).cross(c - a).length();
        let middle = (a + b + c) / 3.0;
        (area > 1e-12).then(|| Self {
            corners,
            places,
            middle,
            reach: corners
                .map(|own| own.distance(middle))
                .into_iter()
                .fold(0.0, f32::max),
            scale: ((q - p).perp_dot(r - p).abs() / area).sqrt(),
        })
    }

    /// How far a point is, and the shares of the corners in the nearest one.
    fn nearest(&self, point: Vec3) -> (f32, [f32; 3]) {
        let [a, b, c] = self.corners;
        let (e1, e2, to) = (b - a, c - a, point - a);
        let [d11, d12, d22] = [e1.dot(e1), e1.dot(e2), e2.dot(e2)];
        let [d1, d2] = [to.dot(e1), to.dot(e2)];
        let size = d11 * d22 - d12 * d12;
        let v = (d22 * d1 - d12 * d2) / size;
        let w = (d11 * d2 - d12 * d1) / size;
        let shares = if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            [1.0 - v - w, v, w]
        } else {
            // On one of the sides.
            let side = |from: Vec3, to: Vec3| {
                let way = to - from;
                ((point - from).dot(way) / way.length_squared()).clamp(0.0, 1.0)
            };
            let (s, t, u) = (side(a, b), side(b, c), side(c, a));
            let sides = [[1.0 - s, s, 0.0], [0.0, 1.0 - t, t], [u, 0.0, 1.0 - u]];
            let far = |own: &[f32; 3]| self.mix(own).distance_squared(point);
            (sides.into_iter())
                .min_by(|a, b| far(a).total_cmp(&far(b)))
                .unwrap_or([1.0, 0.0, 0.0])
        };
        (self.mix(&shares).distance(point), shares)
    }

    fn mix(&self, &[u, v, w]: &[f32; 3]) -> Vec3 {
        let [a, b, c] = self.corners;
        a * u + b * v + c * w
    }
}

/// Paint hairs on the skin that they lie on. The picture has `size` pixels on
/// each side.
pub fn paint(atlas: &mut Atlas, size: usize, skin: &Shape, hairs: &[Strand], tones: &Tones) {
    let ends = || {
        hairs
            .iter()
            .flat_map(|hair| [0.0, 1.0].map(|at| hair.at(at).0))
    };
    let low = ends().fold(Vec3::MAX, Vec3::min) - 0.006;
    let high = ends().fold(Vec3::MIN, Vec3::max) + 0.006;
    let tiles: Vec<Tile> = (skin.indices.as_chunks::<3>().0.iter())
        .map(|t| t.map(|v| &skin.vertices[v as usize]))
        .filter(|t| {
            let [a, b, c] = t.map(|vertex| vertex.position);
            a.min(b).min(c).cmple(high).all() && a.max(b).max(c).cmpge(low).all()
        })
        .filter_map(|t| {
            let place = |uv: [f32; 2]| Vec2::from(uv) * size as f32;
            Tile::new(t.map(|v| v.position), t.map(|v| place(v.uv)))
        })
        .collect();
    let on_skin = |point: Vec3| {
        let mut best = (f32::MAX, Vec2::ZERO, 0.0);
        for tile in &tiles {
            if tile.middle.distance(point) - tile.reach >= best.0 {
                continue;
            }
            let (far, [u, v, w]) = tile.nearest(point);
            if far < best.0 {
                let [a, b, c] = tile.places;
                best = (far, a * u + b * v + c * w, tile.scale);
            }
        }
        best
    };
    let mut cover = vec![0.0f32; size * size];
    let mut touched = Vec::new();
    for hair in hairs {
        let points: [_; PIECES + 1] = std::array::from_fn(|k| {
            let along = k as f32 / PIECES as f32;
            let (point, seen) = hair.at(along);
            (on_skin(point), along, seen)
        });
        for pair in points.windows(2) {
            let [((far, from, scale), along, _), ((_, to, _), ..)] = [pair[0], pair[1]];
            let way = to - from;
            // Not across a seam of the picture, nor far from the skin.
            if far > 0.006 || way.length() > 0.01 * scale {
                continue;
            }
            let half = hair.half_width * scale * (1.0 - 0.6 * along * along);
            // Narrower than a pixel is one pixel that covers less.
            let wide = half.max(0.5);
            let much = (half / wide).min(1.0);
            let near = Vec2::splat(wide + 0.5);
            let last = Vec2::splat(size as f32 - 1.0);
            let start = (from.min(to) - near).clamp(Vec2::ZERO, last).as_uvec2();
            let end = (from.max(to) + near).clamp(Vec2::ZERO, last).as_uvec2();
            for y in start.y..=end.y {
                for x in start.x..=end.x {
                    let to = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - from;
                    let on = (to.dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
                    let own = (wide + 0.5 - to.distance(way * on)).clamp(0.0, 1.0) * much;
                    let pixel = y as usize * size + x as usize;
                    if own > 0.0 {
                        if cover[pixel] == 0.0 {
                            touched.push(pixel);
                        }
                        cover[pixel] = cover[pixel].max(own);
                    }
                }
            }
        }
        let color = Vec3::from(tones.of(hair.random, 0.4, points[PIECES / 2].2));
        for pixel in touched.drain(..) {
            let own = &mut atlas.color[pixel];
            let mixed = Vec3::new(own[0], own[1], own[2]).lerp(color, 0.94 * cover[pixel]);
            own[..3].copy_from_slice(&mixed.to_array());
            cover[pixel] = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_find_their_place_on_a_tile() {
        let corners = [Vec3::ZERO, Vec3::X * 0.01, Vec3::Y * 0.01];
        let places = [Vec2::ZERO, Vec2::X * 80.0, Vec2::Y * 80.0];
        let tile = Tile::new(corners, places).unwrap();
        assert!((tile.scale - 8_000.0).abs() < 1.0);
        let (far, shares) = tile.nearest(Vec3::new(0.0025, 0.0025, 0.001));
        assert!((far - 0.001).abs() < 1e-6);
        assert!((shares[1] - 0.25).abs() < 1e-4 && (shares[2] - 0.25).abs() < 1e-4);
        // Beyond a side, it is the nearest point of that side.
        let (far, shares) = tile.nearest(Vec3::new(0.005, -0.002, 0.0));
        assert!((far - 0.002).abs() < 1e-6 && (shares[1] - 0.5).abs() < 1e-4);
        assert!(Tile::new([Vec3::ONE; 3], places).is_none());
    }
}
