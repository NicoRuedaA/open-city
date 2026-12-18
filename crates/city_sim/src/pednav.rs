//! Navegación peatonal jerárquica de una parcela (documento 03 §7).
//!
//! - **Nivel 1:** grafo cuyos nodos son los extremos de los enlaces explícitos (`nav_offmesh_link`
//!   de los portales y pares `nav_link_<id>_a/_b` de las escaleras) más el origen y el destino de
//!   la consulta. Aristas: cada enlace, y cada tramo local entre dos nodos de la misma región con
//!   ruta en su NavMesh. Búsqueda A* (heurística: distancia euclídea, admisible).
//! - **Nivel 2:** una NavMesh por región (planta), con el *backend* de [`crate::nav`].
//! - **Navegación dinámica:** un nodo colapsado marca como sucias solo las regiones cuya franja de
//!   altura corta su geometría; se regeneran en la siguiente consulta. Si el hueco comunica dos
//!   zonas, el tramo local directo aparece como arista nueva.
//! - **Puertas:** la hoja bloquea siempre la NavMesh, abierta o cerrada; el paso es el enlace del
//!   portal, y la ruta marca dónde lo cruza ([`DistrictRoute::doors`]) para que el peatón la abra.
//!   Así el estado de las puertas no regenera NavMesh.
//! - **Alturas:** los tramos de escalera y de calle se ajustan a la superficie de colisión
//!   ([`surface_y`]), para que el peatón no flote ni se hunda en peldaños y bordillos.
//!
//! Alcance de esta versión: una parcela con su exterior (suelo de la parcela y la acera frontal).
//! La red de aceras entre parcelas es el paso siguiente.

use crate::nav::{NavError, NavInput, NavMeshBackend};
use std::collections::{BTreeSet, BinaryHeap};

/// Propietario de una pieza de geometría: determina cuándo deja de bloquear.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PieceOwner {
    /// Suelo exterior y colisión estática: siempre presente.
    Static,
    /// Nodo estructural: desaparece al colapsar.
    Struct(u32),
    /// Hoja de puerta: bloquea siempre; se cruza por el enlace del portal.
    Door(u32),
}

/// Triángulos de una pieza, en coordenadas locales de la parcela (Y arriba).
#[derive(Debug, Clone)]
pub struct NavPiece {
    pub owner: PieceOwner,
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
}

impl NavPiece {
    fn y_range(&self) -> (f32, f32) {
        self.vertices.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v[1]), hi.max(v[1])))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkKind {
    /// Portal de acceso (`PortalDef::nav_offmesh_link`), por `uid`.
    Portal(u32),
    /// Escalera u otro enlace `nav_link_<id>`.
    Stair(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NavLink {
    pub kind: LinkKind,
    pub a: [f32; 3],
    pub b: [f32; 3],
}

/// Tramo de una ruta.
#[derive(Debug, Clone, PartialEq)]
pub enum Leg {
    /// Dentro de la región `region` (índice de planta), por la NavMesh. Incluye el punto inicial.
    Local { region: usize, points: Vec<[f32; 3]> },
    /// Por un enlace explícito, de `from` a `to`.
    Link { kind: LinkKind, from: [f32; 3], to: [f32; 3] },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub legs: Vec<Leg>,
    pub length: f32,
}

impl Route {
    /// Todos los puntos, en orden, sin repetir los de unión.
    pub fn points(&self) -> Vec<[f32; 3]> {
        let mut out: Vec<[f32; 3]> = Vec::new();
        let mut push = |p: [f32; 3]| {
            if out.last() != Some(&p) {
                out.push(p);
            }
        };
        for l in &self.legs {
            match l {
                Leg::Local { points, .. } => points.iter().for_each(|p| push(*p)),
                Leg::Link { from, to, .. } => {
                    push(*from);
                    push(*to);
                }
            }
        }
        out
    }

    pub fn uses(&self, kind: LinkKind) -> bool {
        self.legs.iter().any(|l| matches!(l, Leg::Link { kind: k, .. } if *k == kind))
    }
}

/// Paso de muestreo de la superficie en escaleras (m): menor que la huella (0,28 m).
pub const STAIR_SAMPLE_M: f32 = 0.25;
/// Paso de muestreo de la superficie en calles (m).
pub const STREET_SAMPLE_M: f32 = 0.5;
/// Margen vertical de búsqueda de la superficie respecto a la recta del tramo (m).
const SURFACE_SNAP_M: f32 = 0.6;

/// Cota de la superficie más alta bajo `(x, z)` que no supera `near + 0,6 m` ni baja de
/// `near − 0,6 m`. Rayo vertical contra triángulos (coordenadas baricéntricas en planta). Solo
/// cuentan las caras hacia arriba: normal `(b − a) × (c − a)` con componente Y positiva, el mismo
/// criterio con el que rerecast marca los triángulos pisables (`TriMesh::mark_walkable_triangles`).
pub fn surface_y(tris: impl Iterator<Item = [[f32; 3]; 3]>, x: f32, z: f32, near: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for [a, b, c] in tris {
        let ny = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
        if ny <= 0.0 {
            continue;
        }
        let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
        if d.abs() < 1e-9 {
            continue;
        }
        let w1 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
        let w2 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
        let w3 = 1.0 - w1 - w2;
        if w1 < -1e-5 || w2 < -1e-5 || w3 < -1e-5 {
            continue;
        }
        let y = w1 * a[1] + w2 * b[1] + w3 * c[1];
        if y <= near + SURFACE_SNAP_M && y >= near - SURFACE_SNAP_M && best.is_none_or(|b| y > b) {
            best = Some(y);
        }
    }
    best
}

/// Puntos intermedios de `from` → `to` (sin los extremos) cada `step` m en planta, con la cota de
/// la superficie bajo cada uno (o la de la recta si no hay superficie).
fn drape<I: Iterator<Item = [[f32; 3]; 3]>>(from: [f32; 3], to: [f32; 3], step: f32, tris: impl Fn() -> I) -> Vec<[f32; 3]> {
    let flat = ((to[0] - from[0]).powi(2) + (to[2] - from[2]).powi(2)).sqrt();
    let n = (flat / step).ceil() as usize;
    (1..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let p = [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t, from[2] + (to[2] - from[2]) * t];
            [p[0], surface_y(tris(), p[0], p[2], p[1]).unwrap_or(p[1]), p[2]]
        })
        .collect()
}

fn input_tris(input: &NavInput) -> impl Iterator<Item = [[f32; 3]; 3]> + '_ {
    input.indices.iter().map(|t| t.map(|i| input.vertices[i as usize]))
}

/// Distancia vertical bajo la que un punto pertenece a una planta (m).
const REGION_SNAP_M: f32 = 0.5;
/// Franja de altura de cada región respecto a su cota (igual que [`NavMeshBackend::build_region`]).
const SLICE: (f32, f32) = (-0.5, 2.4);

pub struct ParcelNav<B: NavMeshBackend> {
    backend: B,
    pieces: Vec<NavPiece>,
    links: Vec<NavLink>,
    /// Cota de cada región (planta), ascendente.
    floors: Vec<f32>,
    meshes: Vec<Option<B::Mesh>>,
    removed: BTreeSet<PieceOwner>,
    /// Regiones regeneradas desde la creación (para pruebas y métricas).
    pub rebuilds: usize,
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn polyline_len(from: [f32; 3], pts: &[[f32; 3]]) -> f32 {
    let mut prev = from;
    let mut s = 0.0;
    for p in pts {
        s += dist(prev, *p);
        prev = *p;
    }
    s
}

/// Coste total f32 ordenable para el montículo (menor primero).
#[derive(PartialEq)]
struct Open(f32, usize);
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Open {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

impl<B: NavMeshBackend> ParcelNav<B> {
    /// Regiones: la cota 0 y las cotas de los extremos de los enlaces de escalera.
    pub fn new(backend: B, pieces: Vec<NavPiece>, links: Vec<NavLink>) -> Self {
        let mut floors = vec![0.0f32];
        for l in &links {
            if let LinkKind::Stair(_) = l.kind {
                floors.extend([l.a[1], l.b[1]]);
            }
        }
        floors.sort_by(f32::total_cmp);
        floors.dedup_by(|a, b| (*a - *b).abs() < 0.05);
        let n = floors.len();
        Self { backend, pieces, links, floors, meshes: (0..n).map(|_| None).collect(), removed: BTreeSet::new(), rebuilds: 0 }
    }

    pub fn floors(&self) -> &[f32] {
        &self.floors
    }

    /// Región (planta) de un punto: la cota más alta que no supera `y + 0,5 m`.
    pub fn region_of(&self, p: [f32; 3]) -> usize {
        self.floors.iter().rposition(|&f| f <= p[1] + REGION_SNAP_M).unwrap_or(0)
    }

    fn mark_dirty(&mut self, owner: PieceOwner) {
        for piece in self.pieces.iter().filter(|p| p.owner == owner) {
            let (lo, hi) = piece.y_range();
            for (i, f) in self.floors.iter().enumerate() {
                if hi >= f + SLICE.0 && lo <= f + SLICE.1 {
                    self.meshes[i] = None;
                }
            }
        }
    }

    /// Nodo estructural colapsado: deja de bloquear y de servir de suelo (`WallBreached` o cascada).
    pub fn collapse(&mut self, node: u32) {
        if self.removed.insert(PieceOwner::Struct(node)) {
            self.mark_dirty(PieceOwner::Struct(node));
        }
    }

    fn mesh(&mut self, region: usize) -> Result<&B::Mesh, NavError> {
        if self.meshes[region].is_none() {
            let mut input = NavInput::default();
            for p in self.pieces.iter().filter(|p| !self.removed.contains(&p.owner)) {
                let base = input.vertices.len() as u32;
                input.vertices.extend_from_slice(&p.vertices);
                input.indices.extend(p.indices.iter().map(|t| [base + t[0], base + t[1], base + t[2]]));
            }
            let m = self.backend.build_region(&input, self.floors[region])?;
            self.meshes[region] = Some(m);
            self.rebuilds += 1;
        }
        Ok(self.meshes[region].as_ref().expect("generada"))
    }

    /// Regenera ahora las regiones sucias (p. ej., en una tarea en segundo plano).
    pub fn rebuild_dirty(&mut self) -> Result<(), NavError> {
        for r in 0..self.floors.len() {
            self.mesh(r)?;
        }
        Ok(())
    }

    /// Ruta de `from` a `to` (coordenadas locales). `None` si no existe.
    pub fn route(&mut self, from: [f32; 3], to: [f32; 3]) -> Option<Route> {
        // Nodos: 0 = origen, 1 = destino, 2.. = extremos de enlaces (2k + 2 = a, 2k + 3 = b).
        let mut pts = vec![from, to];
        for l in &self.links {
            pts.extend([l.a, l.b]);
        }
        let n = pts.len();
        let regions: Vec<usize> = pts.iter().map(|p| self.region_of(*p)).collect();
        let mut best = vec![f32::INFINITY; n];
        let mut prev: Vec<Option<(usize, Leg)>> = vec![None; n];
        let mut closed = vec![false; n];
        let mut open = BinaryHeap::new();
        best[0] = 0.0;
        open.push(Open(dist(from, to), 0));
        while let Some(Open(_, u)) = open.pop() {
            if closed[u] {
                continue;
            }
            closed[u] = true;
            if u == 1 {
                break;
            }
            let mut edges: Vec<(usize, f32, Leg)> = Vec::new();
            // Enlace explícito desde un extremo.
            if u >= 2 {
                let k = (u - 2) / 2;
                let v = if (u - 2) % 2 == 0 { u + 1 } else { u - 1 };
                let l = self.links[k];
                edges.push((v, dist(pts[u], pts[v]), Leg::Link { kind: l.kind, from: pts[u], to: pts[v] }));
            }
            // Tramos locales hacia los nodos de la misma región.
            for v in 1..n {
                if v == u || closed[v] || regions[v] != regions[u] {
                    continue;
                }
                if let Some(p) = self.local_path(pts[u], pts[v]) {
                    let mut points = vec![pts[u]];
                    points.extend(p.iter().copied());
                    edges.push((v, polyline_len(pts[u], &p), Leg::Local { region: regions[u], points }));
                }
            }
            for (v, c, leg) in edges {
                let nb = best[u] + c;
                if nb < best[v] {
                    best[v] = nb;
                    prev[v] = Some((u, leg));
                    open.push(Open(nb + dist(pts[v], to), v));
                }
            }
        }
        if !best[1].is_finite() {
            return None;
        }
        let mut legs = Vec::new();
        let mut cur = 1;
        while let Some((p, leg)) = prev[cur].take() {
            legs.push(leg);
            cur = p;
        }
        legs.reverse();
        Some(Route { legs, length: best[1] })
    }

    /// Puntos de una ruta, sin repetir los de unión, con los tramos de escalera ajustados a la
    /// superficie, y los cruces de puerta: `(índice del punto de inicio del enlace, portal_uid)`.
    pub fn route_points(&self, r: &Route) -> (Vec<[f32; 3]>, Vec<(usize, u32)>) {
        let mut out: Vec<[f32; 3]> = Vec::new();
        let mut doors = Vec::new();
        fn push(out: &mut Vec<[f32; 3]>, p: [f32; 3]) {
            if out.last() != Some(&p) {
                out.push(p);
            }
        }
        for l in &r.legs {
            match l {
                Leg::Local { points, .. } => points.iter().for_each(|p| push(&mut out, *p)),
                Leg::Link { kind, from, to } => {
                    push(&mut out, *from);
                    match kind {
                        LinkKind::Portal(uid) => doors.push((out.len() - 1, *uid)),
                        LinkKind::Stair(_) => {
                            for p in drape(*from, *to, STAIR_SAMPLE_M, || self.solid_tris()) {
                                push(&mut out, p);
                            }
                        }
                    }
                    push(&mut out, *to);
                }
            }
        }
        (out, doors)
    }

    /// Triángulos de las piezas en pie (coordenadas locales).
    fn solid_tris(&self) -> impl Iterator<Item = [[f32; 3]; 3]> + '_ {
        self.pieces
            .iter()
            .filter(|p| !self.removed.contains(&p.owner))
            .flat_map(|p| p.indices.iter().map(move |t| t.map(|i| p.vertices[i as usize])))
    }

    /// El segmento `a → b` (coordenadas locales) corta alguna pieza en pie, sin contar las del
    /// nodo `ignore` (el que se mira). Möller y Trumbore (1997), por las dos caras. Las hojas de
    /// puerta cuentan siempre (ver «Puertas» arriba).
    pub fn segment_blocked(&self, a: [f32; 3], b: [f32; 3], ignore: Option<u32>) -> bool {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let sub = |p: [f32; 3], q: [f32; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        let cross = |p: [f32; 3], q: [f32; 3]| [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
        let dot = |p: [f32; 3], q: [f32; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
        self.pieces
            .iter()
            .filter(|p| !self.removed.contains(&p.owner) && !matches!((p.owner, ignore), (PieceOwner::Struct(n), Some(i)) if n == i))
            .flat_map(|p| p.indices.iter().map(move |t| t.map(|i| p.vertices[i as usize])))
            .any(|[v0, v1, v2]| {
                let (e1, e2) = (sub(v1, v0), sub(v2, v0));
                let h = cross(d, e2);
                let det = dot(e1, h);
                if det.abs() < 1e-9 {
                    return false;
                }
                let s = sub(a, v0);
                let u = dot(s, h) / det;
                if !(0.0..=1.0).contains(&u) {
                    return false;
                }
                let q = cross(s, e1);
                let v = dot(d, q) / det;
                if v < 0.0 || u + v > 1.0 {
                    return false;
                }
                let t = dot(e2, q) / det;
                t > 1e-4 && t < 1.0 - 1e-4
            })
    }

    /// Centro de la caja envolvente de la geometría de colisión del nodo (coordenadas locales).
    pub fn node_center(&self, node: u32) -> Option<[f32; 3]> {
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for v in self.pieces.iter().filter(|p| p.owner == PieceOwner::Struct(node)).flat_map(|p| p.vertices.iter()) {
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
        (lo[0] <= hi[0]).then(|| [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0])
    }

    /// Punto navegable al azar de la región `region` (coordenadas locales); `u` ∈ [0, 1)³.
    pub fn random_point(&mut self, region: usize, u: [f32; 3]) -> Option<[f32; 3]> {
        if region >= self.floors.len() {
            return None;
        }
        self.mesh(region).ok()?;
        self.backend.sample_point(self.meshes[region].as_ref()?, u)
    }

    fn local_path(&mut self, from: [f32; 3], to: [f32; 3]) -> Option<Vec<[f32; 3]>> {
        let r = self.region_of(from);
        self.mesh(r).ok()?;
        let mesh = self.meshes[r].as_ref()?;
        self.backend.find_path(mesh, from, to)
    }
}

// ---------------------------------------------------------------------------------------------
// Red del distrito: aceras + parcelas (Nivel 1 entre parcelas).
// ---------------------------------------------------------------------------------------------

use city_types::{district_street_cells, DistrictCoord, ParcelId, ParcelPlacement, RoadKind, MODULE_SIZE_M, SIDEWALK_WIDTH_M};
use std::collections::BTreeMap;

/// Cota de la cara superior de la acera (m): la de su colisionador (city_render::roads).
pub const SIDEWALK_TOP_M: f32 = 0.15;
/// Distancia del punto de conexión parcela ↔ acera al borde de la parcela: centro de la acera.
pub const SIDEWALK_CENTER_OFFSET_M: f32 = SIDEWALK_WIDTH_M / 2.0;

fn push_box(out: &mut NavInput, min: [f32; 3], max: [f32; 3]) {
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

/// Geometría peatonal de las calles del distrito, en coordenadas de mundo: aceras (cara superior a
/// 0,15 m, documento 03 §1.2: 3 m a cada lado de la calzada) y pasos de peatones en los cruces, de
/// esquina a esquina sobre la calzada (cota 0).
pub fn street_input(district: DistrictCoord) -> NavInput {
    let mut out = NavInput::default();
    for (a, b) in walkway_boxes(district) {
        push_box(&mut out, a, b);
    }
    out
}

/// Punto transitable de la calle (acera o paso de peatones, por arriba) más cercano a `p`, a
/// `margin_m` o más del borde (la malla navegable se recorta con el radio del agente).
pub fn nearest_walkway(district: DistrictCoord, p: [f32; 3], margin_m: f32) -> Option<[f32; 3]> {
    let mut best: Option<([f32; 3], f32)> = None;
    for (a, b) in walkway_boxes(district) {
        let inset = |lo: f32, hi: f32, v: f32| if hi - lo > 2.0 * margin_m { v.clamp(lo + margin_m, hi - margin_m) } else { (lo + hi) / 2.0 };
        let q = [inset(a[0], b[0], p[0]), b[1], inset(a[2], b[2], p[2])];
        let d = (q[0] - p[0]).powi(2) + (q[2] - p[2]).powi(2);
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((q, d));
        }
    }
    best.map(|(q, _)| q)
}

/// Cajas (mín., máx.) transitables de la calle: aceras y pasos de peatones.
fn walkway_boxes(district: DistrictCoord) -> Vec<([f32; 3], [f32; 3])> {
    let mut out = Vec::new();
    let o = district.min_chunk().origin_m();
    let (m, w, h) = (MODULE_SIZE_M, SIDEWALK_WIDTH_M, SIDEWALK_TOP_M);
    // Incluye los viales de linde Este y Sur (decisión 2.33).
    for r in district_street_cells() {
        let x0 = o[0] as f32 + r.mx as f32 * m;
        let z0 = o[1] as f32 + r.mz as f32 * m;
        let mut walk = |a: [f32; 2], b: [f32; 2]| out.push(([x0 + a[0], -0.05, z0 + a[1]], [x0 + b[0], h, z0 + b[1]]));
        match r.kind {
            RoadKind::NorthSouth => {
                walk([0.0, 0.0], [w, m]);
                walk([m - w, 0.0], [m, m]);
            }
            RoadKind::EastWest => {
                walk([0.0, 0.0], [m, w]);
                walk([0.0, m - w], [m, m]);
            }
            RoadKind::Intersection => {
                for (dx, dz) in [(0.0, 0.0), (m - w, 0.0), (0.0, m - w), (m - w, m - w)] {
                    walk([dx, dz], [dx + w, dz + w]);
                }
                let mut cross = |a: [f32; 2], b: [f32; 2]| out.push(([x0 + a[0], -0.05, z0 + a[1]], [x0 + b[0], 0.0, z0 + b[1]]));
                cross([w, 0.0], [m - w, w]);
                cross([w, m - w], [m - w, m]);
                cross([0.0, w], [w, m - w]);
                cross([m - w, w], [m, m - w]);
            }
        }
    }
    out
}

/// Marco de una parcela: centro de la huella, giro según `facing` y semilado (documento 03 §1.3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParcelFrame {
    pub center: [f32; 2],
    /// Giro alrededor de Y (rad), el mismo que aplica el juego a la raíz de la parcela.
    pub yaw: f32,
    pub half: f32,
}

impl ParcelFrame {
    pub fn of(p: &ParcelPlacement) -> Self {
        let c = p.center_m();
        Self { center: [c[0] as f32, c[1] as f32], yaw: p.facing.yaw_degrees().to_radians(), half: p.size.meters() / 2.0 }
    }

    /// Local → mundo: rotación Y (`Quat::from_rotation_y`) y traslación.
    pub fn to_world(&self, p: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.yaw.sin_cos();
        [self.center[0] + p[0] * c + p[2] * s, p[1], self.center[1] - p[0] * s + p[2] * c]
    }

    pub fn to_local(&self, p: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.yaw.sin_cos();
        let (x, z) = (p[0] - self.center[0], p[2] - self.center[1]);
        [x * c - z * s, p[1], x * s + z * c]
    }

    /// El punto (mundo) está sobre la huella de la parcela.
    pub fn contains(&self, p: [f32; 3]) -> bool {
        let l = self.to_local(p);
        l[0].abs() <= self.half && l[2].abs() <= self.half
    }
}

struct DistrictParcel<B: NavMeshBackend> {
    frame: ParcelFrame,
    nav: ParcelNav<B>,
    /// Punto de conexión en coordenadas locales (suelo exterior, frente a la puerta) y su
    /// equivalente en mundo sobre la acera.
    door_local: [f32; 3],
    street: [f32; 3],
}

/// Ruta en coordenadas de mundo.
#[derive(Debug, Clone, PartialEq)]
pub struct DistrictRoute {
    pub points: Vec<[f32; 3]>,
    pub length: f32,
    /// Parcelas recorridas, en orden.
    pub parcels: Vec<ParcelId>,
    /// Enlaces usados (portales y escaleras), en orden.
    pub links: Vec<(ParcelId, LinkKind)>,
    /// Cruces de puerta: el tramo `points[i] → points[i + 1]` atraviesa el portal `uid` de la parcela.
    pub doors: Vec<(usize, ParcelId, u32)>,
}

/// Añade a la ruta los puntos `pts` (sin repetir el actual) y sus cruces de puerta.
fn append(out: &mut DistrictRoute, cur: &mut [f32; 3], pts: &[[f32; 3]], doors: &[(usize, u32)], parcel: Option<ParcelId>) {
    let mut idx = Vec::with_capacity(pts.len());
    for p in pts {
        if *p != *cur {
            out.length += dist(*cur, *p);
            out.points.push(*p);
            *cur = *p;
        }
        idx.push(out.points.len() - 1);
    }
    if let Some(parcel) = parcel {
        out.doors.extend(doors.iter().map(|&(k, uid)| (idx[k], parcel, uid)));
    }
}

pub struct DistrictNav<B: NavMeshBackend> {
    street_backend: B,
    street_input: NavInput,
    street: Option<B::Mesh>,
    parcels: BTreeMap<ParcelId, DistrictParcel<B>>,
}

impl<B: NavMeshBackend> DistrictNav<B> {
    pub fn new(district: DistrictCoord, street_backend: B) -> Self {
        Self { street_backend, street_input: street_input(district), street: None, parcels: BTreeMap::new() }
    }

    /// Añade una parcela. Su punto de conexión con la acera está frente al primer portal de acceso.
    pub fn add_parcel(&mut self, placement: &ParcelPlacement, nav: ParcelNav<B>) {
        let frame = ParcelFrame::of(placement);
        let access = nav.links.iter().find(|l| matches!(l.kind, LinkKind::Portal(_))).map(|l| l.a).unwrap_or([0.0, 0.0, -frame.half]);
        let door_local = [access[0], 0.0, access[2] - SIDEWALK_CENTER_OFFSET_M];
        let mut street = frame.to_world(door_local);
        street[1] = SIDEWALK_TOP_M;
        self.parcels.insert(placement.id(), DistrictParcel { frame, nav, door_local, street });
    }

    pub fn parcel_ids(&self) -> impl Iterator<Item = ParcelId> + '_ {
        self.parcels.keys().copied()
    }

    pub fn frame(&self, id: ParcelId) -> Option<ParcelFrame> {
        self.parcels.get(&id).map(|p| p.frame)
    }

    /// Punto de la acera frente a la puerta de la parcela.
    pub fn street_point(&self, id: ParcelId) -> Option<[f32; 3]> {
        self.parcels.get(&id).map(|p| p.street)
    }

    /// Cotas de las plantas de la parcela.
    pub fn floors(&self, id: ParcelId) -> Option<&[f32]> {
        self.parcels.get(&id).map(|p| p.nav.floors())
    }

    pub fn collapse(&mut self, id: ParcelId, node: u32) {
        if let Some(p) = self.parcels.get_mut(&id) {
            p.nav.collapse(node);
        }
    }

    /// Hay línea de visión entre `a` y `b` (mundo): el segmento no corta la geometría en pie de
    /// ninguna parcela, salvo el nodo `ignore`. Las calles no tapan (aceras de 0,15 m).
    pub fn line_of_sight(&self, a: [f32; 3], b: [f32; 3], ignore: Option<(ParcelId, u32)>) -> bool {
        self.parcels.iter().all(|(id, e)| {
            let (la, lb) = (e.frame.to_local(a), e.frame.to_local(b));
            let h = e.frame.half;
            let outside = |k: usize| la[k].min(lb[k]) > h || la[k].max(lb[k]) < -h;
            if outside(0) || outside(2) {
                return true;
            }
            let ig = ignore.filter(|(p, _)| p == id).map(|(_, n)| n);
            !e.nav.segment_blocked(la, lb, ig)
        })
    }

    /// Centro del nodo estructural en mundo.
    pub fn node_center(&self, id: ParcelId, node: u32) -> Option<[f32; 3]> {
        let p = self.parcels.get(&id)?;
        Some(p.frame.to_world(p.nav.node_center(node)?))
    }

    /// Punto navegable al azar de la planta `region` de la parcela (mundo). `None` si cae fuera de
    /// la huella de la parcela: la NavMesh de la planta baja incluye la franja de acera frontal,
    /// que pertenece a la red de calles.
    pub fn random_point(&mut self, id: ParcelId, region: usize, u: [f32; 3]) -> Option<[f32; 3]> {
        let p = self.parcels.get_mut(&id)?;
        let l = p.nav.random_point(region, u)?;
        (l[0].abs() <= p.frame.half && l[2].abs() <= p.frame.half).then(|| p.frame.to_world(l))
    }

    /// Sustituye la navegación de una parcela (p. ej., al recargar su estado).
    pub fn replace_parcel(&mut self, placement: &ParcelPlacement, nav: ParcelNav<B>) {
        self.add_parcel(placement, nav);
    }

    /// Parcela cuya huella contiene el punto (mundo).
    pub fn locate(&self, p: [f32; 3]) -> Option<ParcelId> {
        self.parcels.iter().find(|(_, e)| e.frame.contains(p)).map(|(id, _)| *id)
    }

    /// Ruta por las aceras, ajustada a la superficie (bordillos y pasos de peatones). Incluye `from`.
    fn street_path(&mut self, from: [f32; 3], to: [f32; 3]) -> Option<Vec<[f32; 3]>> {
        if self.street.is_none() {
            self.street = Some(self.street_backend.build_region(&self.street_input, 0.0).ok()?);
        }
        let corners = self.street_backend.find_path(self.street.as_ref()?, from, to)?;
        let mut out = vec![from];
        let mut prev = from;
        for c in corners {
            out.extend(drape(prev, c, STREET_SAMPLE_M, || input_tris(&self.street_input)));
            out.push(c);
            prev = c;
        }
        Some(out)
    }

    /// Ruta entre dos puntos de mundo: aceras, o el interior de una parcela (por su puerta).
    pub fn route(&mut self, from: [f32; 3], to: [f32; 3]) -> Option<DistrictRoute> {
        let (pa, pb) = (self.locate(from), self.locate(to));
        let mut out = DistrictRoute { points: vec![from], length: 0.0, parcels: Vec::new(), links: Vec::new(), doors: Vec::new() };
        let mut cur = from;
        // Tramo dentro de una parcela, en mundo: puntos, cruces de puerta y enlaces.
        let inside = |e: &mut DistrictParcel<B>, id: ParcelId, a: [f32; 3], b: [f32; 3]| {
            let r = e.nav.route(a, b)?;
            let (pts, doors) = e.nav.route_points(&r);
            let pts: Vec<[f32; 3]> = pts.into_iter().map(|p| e.frame.to_world(p)).collect();
            let links: Vec<(ParcelId, LinkKind)> = r.legs.iter().filter_map(|l| if let Leg::Link { kind, .. } = l { Some((id, *kind)) } else { None }).collect();
            Some((pts, doors, links))
        };
        if let (Some(a), Some(b)) = (pa, pb) {
            if a == b {
                let e = self.parcels.get_mut(&a)?;
                let (f, t) = (e.frame.to_local(from), e.frame.to_local(to));
                let (pts, doors, links) = inside(e, a, f, t)?;
                out.parcels.push(a);
                out.links.extend(links);
                append(&mut out, &mut cur, &pts, &doors, Some(a));
                return Some(out);
            }
        }
        // Tramo de salida: del interior de A a su acera.
        let start_street = match pa {
            Some(a) => {
                let e = self.parcels.get_mut(&a)?;
                let (f, d) = (e.frame.to_local(from), e.door_local);
                let (pts, doors, links) = inside(e, a, f, d)?;
                let street = e.street;
                out.parcels.push(a);
                out.links.extend(links);
                append(&mut out, &mut cur, &pts, &doors, Some(a));
                street
            }
            None => from,
        };
        let (end_street, tail) = match pb {
            Some(b) => {
                let e = self.parcels.get_mut(&b)?;
                let (d, t) = (e.door_local, e.frame.to_local(to));
                let tail = inside(e, b, d, t)?;
                (e.street, Some((b, tail)))
            }
            None => (to, None),
        };
        let mid = self.street_path(start_street, end_street)?;
        append(&mut out, &mut cur, &mid, &[], None);
        if let Some((b, (pts, doors, links))) = tail {
            out.parcels.push(b);
            out.links.extend(links);
            append(&mut out, &mut cur, &pts, &doors, Some(b));
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_types::{Facing, ModuleCoord, ParcelSize};

    /// La fachada local (−Z) mira hacia `Facing::world_dir` en mundo, y `to_local` invierte `to_world`.
    #[test]
    fn frame_facade_points_to_facing() {
        for facing in [Facing::North, Facing::East, Facing::South, Facing::West] {
            let p = ParcelPlacement { district: DistrictCoord::new(0, 0), module: ModuleCoord::new(3, 3).unwrap(), size: ParcelSize::S32, facing };
            let f = ParcelFrame::of(&p);
            let front = f.to_world([0.0, 0.0, -f.half]);
            let d = facing.world_dir();
            assert!((front[0] - f.center[0] - d[0] as f32 * f.half).abs() < 1e-4, "{facing:?} x");
            assert!((front[2] - f.center[1] - d[1] as f32 * f.half).abs() < 1e-4, "{facing:?} z");
            let q = [1.5, 2.0, -7.0];
            let back = f.to_local(f.to_world(q));
            assert!((0..3).all(|i| (back[i] - q[i]).abs() < 1e-4));
        }
    }
}
