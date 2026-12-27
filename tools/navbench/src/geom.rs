//! Geometría del piloto para la prueba de NavMesh: triángulos de `collision.glb` en coordenadas
//! locales de la parcela (Y arriba), más el suelo exterior. Compartido por los dos binarios.

use std::collections::BTreeSet;

pub const PILOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo/parcels/d0_0_m01_01/collision.glb");

/// Nodos que colapsan en cascada al romper el forjado 100 (crates/city_sim/tests/f1_delta_log.rs).
pub const CASCADE_FROM_100: [u32; 14] = [100, 110, 111, 112, 113, 120, 130, 200, 210, 211, 212, 213, 220, 300];

pub struct Tris {
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
    /// Caja (mín., máx.) de cada pieza de colisión, en coordenadas de la parcela.
    pub boxes: Vec<([f32; 3], [f32; 3])>,
}

/// `excluded`: nombres de nodo que no se incluyen (puerta abierta, nodos colapsados).
pub fn load(excluded: &BTreeSet<String>) -> Tris {
    let (doc, buffers, _) = gltf::import(PILOT).expect("collision.glb");
    let mut out = Tris { vertices: vec![], indices: vec![], boxes: vec![] };
    fn walk(n: gltf::Node, parent: glam::Mat4, buffers: &[gltf::buffer::Data], ex: &BTreeSet<String>, out: &mut Tris) {
        let name = n.name().unwrap_or("");
        if ex.contains(name) {
            return;
        }
        let m = parent * glam::Mat4::from_cols_array_2d(&n.transform().matrix());
        if let Some(mesh) = n.mesh() {
            for p in mesh.primitives() {
                let r = p.reader(|b| Some(&buffers[b.index()]));
                let base = out.vertices.len() as u32;
                out.vertices.extend(r.read_positions().unwrap().map(|v| m.transform_point3(v.into()).to_array()));
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for v in &out.vertices[base as usize..] {
                    for k in 0..3 {
                        lo[k] = lo[k].min(v[k]);
                        hi[k] = hi[k].max(v[k]);
                    }
                }
                out.boxes.push((lo, hi));
                let idx: Vec<u32> = r.read_indices().unwrap().into_u32().collect();
                out.indices.extend(idx.chunks(3).map(|t| [base + t[0], base + t[1], base + t[2]]));
            }
        }
        for c in n.children() {
            walk(c, m, buffers, ex, out);
        }
    }
    for n in doc.default_scene().unwrap().nodes() {
        walk(n, glam::Mat4::IDENTITY, &buffers, excluded, &mut out);
    }
    // Suelo: la parcela (32 × 32 m) y 4 m de acera delante de la fachada (−Z), a cota 0.
    let b = out.vertices.len() as u32;
    out.vertices.extend([[-16.0, 0.0, -20.0], [16.0, 0.0, -20.0], [16.0, 0.0, 16.0], [-16.0, 0.0, 16.0]]);
    out.indices.extend([[b, b + 2, b + 1], [b, b + 3, b + 2]]);
    out
}

pub fn excluded(door_open: bool, collapsed: &[u32]) -> BTreeSet<String> {
    let mut s: BTreeSet<String> = collapsed.iter().map(|n| format!("struct_{n}_col")).collect();
    if door_open {
        s.insert("portal_1_col".into());
    }
    s
}

/// Mediana de `n` ejecuciones (ms).
pub fn median_ms<T>(n: usize, mut f: impl FnMut() -> T) -> (f64, T) {
    let mut times = Vec::with_capacity(n);
    let mut last = None;
    for _ in 0..n {
        let t = std::time::Instant::now();
        last = Some(f());
        times.push(t.elapsed().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    (times[n / 2], last.unwrap())
}


use glam::{UVec3, Vec3A};
use rerecast::{AreaType, ConfigBuilder, DetailNavmesh, HeightfieldBuilder, PolygonNavmesh, TriMesh};

/// Cotas de suelo de las regiones (plantas) del piloto (m).
pub const FLOORS: [f32; 3] = [0.0, 3.5, 7.0];
/// Personaje: radio y altura (city_physics::character).
pub const AGENT_RADIUS: f32 = 0.3;
pub const AGENT_HEIGHT: f32 = 1.7;

/// NavMesh de una región (planta) con `rerecast`: la altura del campo de alturas se limita a la
/// franja [cota − 0,5, cota + 2,4] m, de modo que solo entra el suelo de esa planta.
pub fn build_region(t: &Tris, floor_y: f32) -> (PolygonNavmesh, DetailNavmesh) {
    let mut tm = TriMesh {
        vertices: t.vertices.iter().map(|v| Vec3A::from_array(*v)).collect(),
        indices: t.indices.iter().map(|i| UVec3::from_array(*i)).collect(),
        area_types: vec![AreaType::NOT_WALKABLE; t.indices.len()],
    };
    let mut aabb = tm.compute_aabb().unwrap();
    aabb.min.y = floor_y - 0.5;
    aabb.max.y = floor_y + 2.4;
    let cfg = ConfigBuilder { agent_radius: AGENT_RADIUS, agent_height: AGENT_HEIGHT, walkable_climb: 0.2, aabb, ..Default::default() }.build();
    tm.mark_walkable_triangles(cfg.walkable_slope_angle);
    let mut hf = HeightfieldBuilder { aabb, cell_size: cfg.cell_size, cell_height: cfg.cell_height }.build().unwrap();
    hf.rasterize_triangles(&tm, cfg.walkable_climb).unwrap();
    hf.filter_low_hanging_walkable_obstacles(cfg.walkable_climb);
    hf.filter_ledge_spans(cfg.walkable_height, cfg.walkable_climb);
    hf.filter_walkable_low_height_spans(cfg.walkable_height);
    let mut chf = hf.into_compact(cfg.walkable_height, cfg.walkable_climb).unwrap();
    chf.erode_walkable_area(cfg.walkable_radius);
    chf.build_distance_field();
    chf.build_regions(cfg.border_size, cfg.min_region_area, cfg.merge_region_area).unwrap();
    let contours = chf.build_contours(cfg.max_simplification_error, cfg.max_edge_len, cfg.contour_flags);
    let poly = contours.into_polygon_mesh(cfg.max_vertices_per_polygon).unwrap();
    let detail = DetailNavmesh::new(&poly, &chf, cfg.detail_sample_dist, cfg.detail_sample_max_error).unwrap();
    (poly, detail)
}

/// Vértices en mundo y polígonos (índices) de una `PolygonNavmesh`.
pub fn polygons(poly: &PolygonNavmesh) -> (Vec<[f32; 3]>, Vec<Vec<usize>>) {
    let v = poly
        .vertices
        .iter()
        .map(|p| {
            [
                poly.aabb.min.x + p.x as f32 * poly.cell_size,
                poly.aabb.min.y + p.y as f32 * poly.cell_height,
                poly.aabb.min.z + p.z as f32 * poly.cell_size,
            ]
        })
        .collect();
    let nv = poly.max_vertices_per_polygon as usize;
    let p = (0..poly.polygon_count())
        .map(|i| poly.polygons[i * nv..(i + 1) * nv].iter().take_while(|&&k| k != PolygonNavmesh::NO_INDEX).map(|&k| k as usize).collect())
        .collect();
    (v, p)
}

/// Consultas dentro de una región: (etiqueta, región, origen, destino, longitud en línea recta).
/// Los extremos de escalera son los `nav_link_*` de `interior.glb`.
pub const QUERIES: [(&str, usize, [f32; 3], [f32; 3]); 4] = [
    ("PB: acera → vestíbulo (por la puerta)", 0, [0.0, 0.0, -18.0], [5.0, 0.0, 5.0]),
    ("PB: vestíbulo → nav_link_1_a", 0, [5.0, 0.0, 5.0], [-8.5, 0.0, 5.5]),
    ("P1: nav_link_1_b → nav_link_2_a (rodea el hueco)", 1, [-2.18, 3.5, 5.5], [-8.5, 3.5, 5.5]),
    ("P2: nav_link_2_b → habitación", 2, [-2.18, 7.0, 5.5], [5.0, 7.0, 5.0]),
];

pub fn path_len(start: [f32; 3], pts: &[[f32; 3]]) -> f32 {
    std::iter::once(start)
        .chain(pts.iter().copied())
        .collect::<Vec<_>>()
        .windows(2)
        .map(|w| ((w[0][0] - w[1][0]).powi(2) + (w[0][2] - w[1][2]).powi(2)).sqrt())
        .sum()
}
