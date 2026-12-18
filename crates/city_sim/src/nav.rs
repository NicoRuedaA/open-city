//! Navegación local (Nivel 2 del grafo jerárquico, documento 03 §7): una NavMesh por región
//! (planta) detrás de un *trait* intercambiable (documento 02 §4).
//! *Backend* elegido: `rerecast` + `polyanya` (docs/PRUEBA_NAVMESH.md §6).

use glam::{UVec3, Vec3, Vec3A};
use rerecast::{AreaType, ConfigBuilder, DetailNavmesh, HeightfieldBuilder, TriMesh};

/// Geometría de colisión de una parcela en coordenadas locales (Y arriba).
#[derive(Debug, Clone, Default)]
pub struct NavInput {
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
}

/// Dimensiones del agente (m).
#[derive(Debug, Clone, Copy)]
pub struct NavAgent {
    pub radius: f32,
    pub height: f32,
    pub max_climb: f32,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NavError {
    #[error("geometría vacía")]
    Empty,
    #[error("generación de la NavMesh: {0}")]
    Build(String),
}

pub trait NavMeshBackend {
    type Mesh: Send + Sync;
    /// NavMesh de la región cuyo suelo está a `floor_y` (franja [floor_y − 0,5, floor_y + 2,4] m).
    fn build_region(&self, input: &NavInput, floor_y: f32) -> Result<Self::Mesh, NavError>;
    /// Ruta dentro de una región; no incluye `from`. `None` si no hay ruta.
    fn find_path(&self, mesh: &Self::Mesh, from: [f32; 3], to: [f32; 3]) -> Option<Vec<[f32; 3]>>;
    /// Punto de la superficie navegable con distribución uniforme por área; `u` ∈ [0, 1)³.
    /// `None` si la NavMesh está vacía.
    fn sample_point(&self, mesh: &Self::Mesh, u: [f32; 3]) -> Option<[f32; 3]>;
}

/// `rerecast` 0.5.1 + `polyanya` 0.18.0.
#[derive(Debug, Clone, Copy)]
pub struct RecastPolyanya {
    pub agent: NavAgent,
    /// Celdas por radio del agente en planta (`ConfigBuilder::cell_size_fraction`): 3 en interiores
    /// (celda de 0,1 m con r = 0,3 m, valor por defecto de rerecast); 1 en la red de aceras.
    pub cell_size_fraction: f32,
}

impl RecastPolyanya {
    /// Resolución por defecto de rerecast (celda = r / 3).
    pub const fn new(agent: NavAgent) -> Self {
        Self { agent, cell_size_fraction: 3.0 }
    }
}

impl NavMeshBackend for RecastPolyanya {
    type Mesh = polyanya::Mesh;

    fn build_region(&self, input: &NavInput, floor_y: f32) -> Result<Self::Mesh, NavError> {
        let e = |x: &dyn std::fmt::Debug| NavError::Build(format!("{x:?}"));
        let mut tm = TriMesh {
            vertices: input.vertices.iter().map(|v| Vec3A::from_array(*v)).collect(),
            indices: input.indices.iter().map(|i| UVec3::from_array(*i)).collect(),
            area_types: vec![AreaType::NOT_WALKABLE; input.indices.len()],
        };
        let mut aabb = tm.compute_aabb().ok_or(NavError::Empty)?;
        aabb.min.y = floor_y - 0.5;
        aabb.max.y = floor_y + 2.4;
        let cfg = ConfigBuilder {
            agent_radius: self.agent.radius,
            agent_height: self.agent.height,
            walkable_climb: self.agent.max_climb,
            cell_size_fraction: self.cell_size_fraction,
            aabb,
            ..Default::default()
        }
        .build();
        tm.mark_walkable_triangles(cfg.walkable_slope_angle);
        let mut hf = HeightfieldBuilder { aabb, cell_size: cfg.cell_size, cell_height: cfg.cell_height }.build().map_err(|x| e(&x))?;
        hf.rasterize_triangles(&tm, cfg.walkable_climb).map_err(|x| e(&x))?;
        hf.filter_low_hanging_walkable_obstacles(cfg.walkable_climb);
        hf.filter_ledge_spans(cfg.walkable_height, cfg.walkable_climb);
        hf.filter_walkable_low_height_spans(cfg.walkable_height);
        let mut chf = hf.into_compact(cfg.walkable_height, cfg.walkable_climb).map_err(|x| e(&x))?;
        chf.erode_walkable_area(cfg.walkable_radius);
        chf.build_distance_field();
        chf.build_regions(cfg.border_size, cfg.min_region_area, cfg.merge_region_area).map_err(|x| e(&x))?;
        let contours = chf.build_contours(cfg.max_simplification_error, cfg.max_edge_len, cfg.contour_flags);
        let poly = contours.into_polygon_mesh(cfg.max_vertices_per_polygon).map_err(|x| e(&x))?;
        let detail = DetailNavmesh::new(&poly, &chf, cfg.detail_sample_dist, cfg.detail_sample_max_error).map_err(|x| e(&x))?;
        polyanya::Mesh::try_from(polyanya::RecastFullMesh::new(poly, detail)).map_err(|x| e(&x))
    }

    fn find_path(&self, mesh: &Self::Mesh, from: [f32; 3], to: [f32; 3]) -> Option<Vec<[f32; 3]>> {
        mesh.path_3d(Vec3::from_array(from), Vec3::from_array(to)).map(|p| p.into_iter().map(|v| v.to_array()).collect())
    }

    fn sample_point(&self, mesh: &Self::Mesh, u: [f32; 3]) -> Option<[f32; 3]> {
        // Triángulos en abanico de cada polígono (convexo), ponderados por área.
        let mut tris: Vec<(usize, [usize; 3], f32)> = Vec::new();
        for (li, layer) in mesh.layers.iter().enumerate() {
            for poly in &layer.polygons {
                let v = &poly.vertices;
                for k in 1..v.len().saturating_sub(1) {
                    let idx = [v[0] as usize, v[k] as usize, v[k + 1] as usize];
                    if idx.iter().any(|&i| i >= layer.vertices.len()) {
                        continue;
                    }
                    let [a, b, c] = idx.map(|i| layer.vertices[i].coords);
                    let area = (b - a).perp_dot(c - a).abs() / 2.0;
                    if area > 0.0 {
                        tris.push((li, idx, area));
                    }
                }
            }
        }
        let total: f32 = tris.iter().map(|t| t.2).sum();
        let mut pick = u[0].clamp(0.0, 1.0) * total;
        let &(li, idx, _) = tris.iter().find(|t| {
            pick -= t.2;
            pick <= 0.0
        }).or(tris.last())?;
        let layer = &mesh.layers[li];
        // Punto uniforme en el triángulo (Osada et al., 2002): s = √r₁.
        let s = u[1].clamp(0.0, 1.0).sqrt();
        let w = [1.0 - s, s * (1.0 - u[2].clamp(0.0, 1.0)), s * u[2].clamp(0.0, 1.0)];
        let p = idx.iter().zip(w).fold(glam::Vec2::ZERO, |acc, (&i, wi)| acc + layer.vertices[i].coords * wi) + layer.offset;
        let h = layer.heights()?;
        let y: f32 = idx.iter().zip(w).map(|(&i, wi)| h[i] * wi).sum();
        Some([p.x, y, p.y])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(out: &mut NavInput, min: [f32; 3], max: [f32; 3]) {
        // Caja cerrada (12 triángulos).
        let b = out.vertices.len() as u32;
        for i in 0..8u32 {
            out.vertices.push([
                if i & 1 == 0 { min[0] } else { max[0] },
                if i & 2 == 0 { min[1] } else { max[1] },
                if i & 4 == 0 { min[2] } else { max[2] },
            ]);
        }
        for t in [[0, 2, 1], [1, 2, 3], [4, 5, 6], [5, 7, 6], [0, 1, 4], [1, 5, 4], [2, 6, 3], [3, 6, 7], [0, 4, 2], [2, 4, 6], [1, 3, 5], [3, 7, 5]] {
            out.indices.push([b + t[0], b + t[1], b + t[2]]);
        }
    }

    #[test]
    fn path_goes_around_a_wall_through_its_gap() {
        // Suelo de 20 × 20 m y un muro en z = 0 con un hueco de 1,2 m en x ∈ [4,0; 5,2].
        let mut input = NavInput::default();
        quad(&mut input, [-10.0, -0.2, -10.0], [10.0, 0.0, 10.0]);
        quad(&mut input, [-10.0, 0.0, -0.1], [4.0, 3.0, 0.1]);
        quad(&mut input, [5.2, 0.0, -0.1], [10.0, 3.0, 0.1]);
        let nav = RecastPolyanya::new(NavAgent { radius: 0.3, height: 1.7, max_climb: 0.2 });
        let mesh = nav.build_region(&input, 0.0).unwrap();
        let from = [-5.0, 0.0, -5.0];
        let to = [-5.0, 0.0, 5.0];
        let path = nav.find_path(&mesh, from, to).expect("ruta por el hueco");
        let len: f32 = std::iter::once(from)
            .chain(path.iter().copied())
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| Vec3::from_array(w[0]).distance(Vec3::from_array(w[1])))
            .sum();
        // Recta 10 m; por el hueco (x ≈ 4,3): 2·√(9,3² + 5²) ≈ 21,1 m.
        assert!(len > 20.0 && len < 22.5, "longitud {len}");
        assert!(path.iter().any(|p| p[0] > 3.5 && p[2].abs() < 0.5), "pasa por el hueco: {path:?}");
    }
}
