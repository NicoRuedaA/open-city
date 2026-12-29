//! Triangle meshes handed to the renderer.

use bytemuck::{Pod, Zeroable};

use crate::accessories::Cover;
use crate::math::{Vec3, length, narrow, normalize_or, sub, wide};

/// Surface mesh in meters.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Lashes: half-width (m), per-strand random, lower-lid flag, unused.
    /// Bodies: the material, and as third the distance under the collar (m).
    pub surface: Vec<[f32; 4]>,
    /// Bodies: linear color of the clothes.
    pub colors: Vec<[f32; 3]>,
    /// Bodies of new faces: where each point is before the pose (m), so that
    /// what is drawn on cloth and skin goes with them. Can end before the
    /// others do.
    pub rests: Vec<[f32; 3]>,
    /// Lashes and tear line: head vertex whose ambient occlusion each vertex takes.
    pub roots: Vec<u32>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub(crate) fn push(&mut self, position: Vec3, normal: Vec3, uv: [f64; 2]) {
        self.positions.push(narrow(position));
        self.normals.push(narrow(normal));
        self.uvs.push(uv.map(|value| value as f32));
    }

    /// Add the triangles of another mesh.
    pub fn extend(&mut self, other: &Self) {
        self.append(other.clone());
    }

    pub(crate) fn append(&mut self, other: Self) {
        let base = self.positions.len() as u32;
        self.positions.extend(other.positions);
        self.normals.extend(other.normals);
        self.uvs.extend(other.uvs);
        self.surface.extend(other.surface);
        self.colors.extend(other.colors);
        self.roots.extend(other.roots);
        self.indices
            .extend(other.indices.into_iter().map(|vertex| vertex + base));
    }
}

/// One side of a ribbon: the shader widens it towards the camera.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct StrandVertex {
    pub position: [f32; 3],
    /// Unit direction from root to tip.
    pub tangent: [f32; 3],
    /// Ribbon side (0 or 1), distance along the strand (0..1), extra width of hanging hair.
    pub uv: [f32; 3],
    /// Half-width (m), per-strand random, visibility inside the volume, strand kind.
    pub surface: [f32; 4],
    /// Head vertex under the root.
    pub root: u32,
}

/// Hair strands. The leading strands form the reduced level of detail.
#[derive(Clone, Debug, Default)]
pub struct StrandMesh {
    pub vertices: Vec<StrandVertex>,
    pub indices: Vec<u32>,
    pub strand_count: usize,
    /// Index count of the reduced level of detail.
    pub reduced_indices: usize,
    /// Index count of the strands that cast ambient occlusion.
    pub occluder_indices: usize,
    /// Distance along the strand (0..1) where tips start to fade.
    pub tip_fade: f64,
    pub roughness: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Detail {
    Full,
    /// Under half of the strands, for thumbnails.
    Reduced,
}

/// Fraction of the strands in the reduced level of detail.
pub const REDUCED_FRACTION: f64 = 0.45;

/// Everything about a strand except its curve.
#[derive(Clone, Copy)]
pub(crate) struct StrandLook {
    pub root: u32,
    pub random: f64,
    pub kind: u8,
    pub half_width: f64,
    pub taper: Taper,
    /// Visibility at the root and from 45% of the length on.
    pub shade: [f64; 2],
}

#[derive(Clone, Copy)]
pub(crate) enum Taper {
    /// Fraction of the width lost at the tip.
    Quadratic(f64),
    /// Constant width with a short blunt tip.
    Blunt,
    /// Pointed as well, but only this much of a longer strand, for its colors.
    Start(f64),
}

#[derive(Default)]
struct Tier {
    vertices: Vec<StrandVertex>,
    points: Vec<u32>,
}

/// Collects strands into the reduced tier and the rest.
#[derive(Default)]
pub(crate) struct StrandBuilder<'a> {
    reduced: Tier,
    rest: Tier,
    /// Hat that presses the hair down.
    pub cover: Option<&'a Cover>,
}

impl StrandBuilder<'_> {
    pub fn add(&mut self, reduced: bool, points: &[Vec3], look: StrandLook, boost: Option<&[f32]>) {
        let Some(cover) = self.cover else {
            return self.add_placed(reduced, points, look, boost);
        };
        if points.iter().all(|&point| cover.hides(point)) {
            return;
        }
        let pressed: Vec<Vec3> = points.iter().map(|&point| cover.press(point)).collect();
        self.add_placed(reduced, &pressed, look, boost);
    }

    /// Hair that already goes around the hat.
    pub fn add_placed(
        &mut self,
        reduced: bool,
        points: &[Vec3],
        look: StrandLook,
        boost: Option<&[f32]>,
    ) {
        let tier = if reduced {
            &mut self.reduced
        } else {
            &mut self.rest
        };
        let last = points.len() - 1;
        let mut tangent = [0.0, -1.0, 0.0];
        for (p, &point) in points.iter().enumerate() {
            let along = sub(points[(p + 1).min(last)], points[p.saturating_sub(1)]);
            if length(along) > 1e-12 {
                tangent = normalize_or(along, tangent);
            }
            let mut t = p as f64 / last as f64;
            let half_width = look.half_width
                * match look.taper {
                    Taper::Start(_) => 1.0 - 0.85 * t * t,
                    Taper::Quadratic(taper) => 1.0 - taper * t * t,
                    Taper::Blunt if t > 0.96 => (1.0 - t) / 0.04,
                    Taper::Blunt => 1.0,
                };
            if let Taper::Start(part) = look.taper {
                t *= part;
            }
            let ramp = crate::math::smoothstep(0.0, 0.45, t);
            let visibility = look.shade[0] + (look.shade[1] - look.shade[0]) * ramp;
            let extra = boost.map_or(0.0, |boost| boost[p]);
            for side in [0.0, 1.0] {
                tier.vertices.push(StrandVertex {
                    position: narrow(point),
                    tangent: narrow(tangent),
                    uv: [side, t as f32, extra],
                    surface: [half_width, look.random, visibility, look.kind.into()]
                        .map(|value| value as f32),
                    root: look.root,
                });
            }
        }
        tier.points.push(points.len() as u32);
    }

    pub fn finish(self, tip_fade: f64, roughness: f64) -> StrandMesh {
        let reduced_strands = self.reduced.points.len();
        let occluders = (reduced_strands as f64 / 3.0).round() as usize;
        let mut vertices = self.reduced.vertices;
        vertices.reserve_exact(self.rest.vertices.len());
        vertices.extend(self.rest.vertices);
        let counts = [self.reduced.points, self.rest.points].concat();
        let index_count = |strands: usize| {
            counts[..strands]
                .iter()
                .map(|&points| points as usize * 6 - 6)
                .sum()
        };
        let mut indices = Vec::with_capacity(index_count(counts.len()));
        let mut first = 0;
        for &points in &counts {
            for a in (first..first + points - 1).map(|point| point * 2) {
                indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
            first += points;
        }
        StrandMesh {
            vertices,
            strand_count: counts.len(),
            reduced_indices: index_count(reduced_strands),
            occluder_indices: index_count(occluders),
            indices,
            tip_fade,
            roughness,
        }
    }
}

/// Position and unit normal interpolated inside a triangle.
pub(crate) fn surface_point(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    corners: [u32; 3],
    weights: Vec3,
) -> (Vec3, Vec3) {
    use crate::math::blend;
    let at = |values: &[[f32; 3]]| blend(corners.map(|v| wide(values[v as usize])), weights);
    let normal = at(normals);
    (at(positions), normalize_or(normal, normal))
}
