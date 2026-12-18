//! Navegación peatonal jerárquica de una parcela (documento 03 §7).
//!
//! - **Nivel 1:** grafo cuyos nodos son los extremos de los enlaces explícitos (`nav_offmesh_link`
//!   de los portales y pares `nav_link_<id>_a/_b` de las escaleras) más el origen y el destino de
//!   la consulta. Aristas: cada enlace, y cada tramo local entre dos nodos de la misma región con
//!   ruta en su NavMesh. Búsqueda A* (heurística: distancia euclídea, admisible).
//! - **Nivel 2:** una NavMesh por región (planta), con el *backend* de [`crate::nav`].
//! - **Navegación dinámica:** un nodo colapsado o un cambio de puerta marca como sucias solo las
//!   regiones cuya franja de altura corta su geometría; se regeneran en la siguiente consulta. Si
//!   el hueco comunica dos zonas, el tramo local directo aparece como arista nueva.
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
    /// Hoja de puerta: desaparece al abrirse.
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

    /// Estado de una puerta: abierta, su hoja no bloquea.
    pub fn set_door(&mut self, uid: u32, open: bool) {
        let o = PieceOwner::Door(uid);
        let changed = if open { self.removed.insert(o) } else { self.removed.remove(&o) };
        if changed {
            self.mark_dirty(o);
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

    fn local_path(&mut self, from: [f32; 3], to: [f32; 3]) -> Option<Vec<[f32; 3]>> {
        let r = self.region_of(from);
        self.mesh(r).ok()?;
        let mesh = self.meshes[r].as_ref()?;
        self.backend.find_path(mesh, from, to)
    }
}
