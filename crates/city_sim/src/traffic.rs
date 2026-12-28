//! Tráfico (documento 03 §7): grafo dirigido de carriles generado desde la rejilla de viales y
//! simulación determinista de vehículos con detección de obstáculos y semáforos.
//!
//! - **Carriles:** uno por sentido en cada tramo de vial, a 2,5 m del eje, conducción por la
//!   derecha; conectores en los cruces (recto, giro a derecha e izquierda) y de cambio de sentido
//!   en los fondos de saco del borde del distrito.
//! - **Conducción:** *Intelligent Driver Model* (Treiber, Hennecke y Helbing, 2000, «Congested
//!   traffic states in empirical observations and microscopic simulations», Phys. Rev. E 62).
//! - **Semáforos:** fase protegida por acceso (un solo acceso en verde por cruce), ámbar y todo
//!   rojo hasta que el cruce queda libre. Ningún vehículo entra en el cruce sin hueco a la salida.
//! - **Vehículos prioritarios** (decisión 2.37): con sirena, hasta [`EMERGENCY_LIMIT_MS`] y sin
//!   detenerse en los semáforos, pero solo cruzan con el cruce libre y si nadie que no pueda frenar
//!   se acerca por otro acceso (RD 1428/2003, arts. 67 y 68: «con precaución»). Los demás les ceden
//!   el paso: se detienen ante el cruce mientras uno prioritario lo cruza o espera para cruzarlo a
//!   [`YIELD_RANGE_M`] o menos (art. 69). Con destino, siguen la ruta mínima por el grafo y se
//!   detienen en él.
//! - **Apartarse a la derecha** (decisión 2.38; RD 1428/2003, art. 69: facilitar el paso
//!   «apartándose normalmente a la derecha» o deteniéndose): un vehículo con un prioritario detrás,
//!   a [`YIELD_AHEAD_M`] o menos en su carril, se desplaza [`PULL_OVER_OFFSET_M`] a la derecha y se
//!   detiene; el prioritario se desplaza [`PASS_OFFSET_M`] a la izquierda y lo adelanta sin invadir
//!   el carril contrario. Pasado el prioritario, vuelve al eje del carril.
//! - **Determinismo:** paso fijo, orden de vehículos fijo, ChaCha8 con semilla; solo +, −, ×, ÷ y √.

use city_proto::city::{StreetMap, Zone};
use city_types::{DistrictCoord, ROAD_INDICES, DISTRICT_SIZE_M, MODULE_SIZE_M};
use rand_chacha::rand_core::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LaneId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneKind {
    Road,
    /// Conector dentro del cruce `intersection`.
    Connector { intersection: u16 },
    UTurn,
}

#[derive(Debug, Clone)]
pub struct Lane {
    pub id: LaneId,
    pub kind: LaneKind,
    /// Puntos (x, z) en mundo, cota 0.
    pub waypoints: Vec<[f32; 2]>,
    cum: Vec<f32>,
    pub length: f32,
    pub next_lanes: Vec<LaneId>,
    /// Velocidad máxima (m/s).
    pub speed_limit: f32,
    /// Semáforo al final del carril: (cruce, índice de acceso).
    pub signal: Option<(u16, u8)>,
    /// Carril del que parte (conectores): los conectores con el mismo origen comparten su inicio.
    pub from: Option<LaneId>,
    /// Tramos (s inicial y final) donde no se para una cola: pasos de peatones.
    pub keep_clear: Vec<[f32; 2]>,
    /// Cuánto puede salirse del eje un coche para rodear algo, a izquierda y a
    /// derecha (m), sin pisar bordillo ni mediana.
    pub room: [f32; 2],
}

impl Lane {
    fn new(id: u32, kind: LaneKind, waypoints: Vec<[f32; 2]>, speed_limit: f32) -> Self {
        let mut cum = vec![0.0];
        for w in waypoints.windows(2) {
            let d = ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
            cum.push(cum.last().unwrap() + d);
        }
        let length = *cum.last().unwrap();
        Self { id: LaneId(id), kind, waypoints, cum, length, next_lanes: Vec::new(), speed_limit, signal: None, from: None, keep_clear: Vec::new(), room: if kind == LaneKind::Road { [6.4, 1.4] } else { [3.0, 1.4] } }
    }

    /// Lo más cerca que pasa de `p`: distancia desde el inicio y hasta `p` (m).
    pub fn nearest(&self, p: [f32; 2]) -> (f32, f32) {
        let mut best = (0.0, f32::INFINITY);
        for (k, w) in self.waypoints.windows(2).enumerate() {
            let ab = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let len2 = ab[0] * ab[0] + ab[1] * ab[1];
            let t = if len2 > 0.0 { (((p[0] - w[0][0]) * ab[0] + (p[1] - w[0][1]) * ab[1]) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let q = [w[0][0] + ab[0] * t, w[0][1] + ab[1] * t];
            let d = (p[0] - q[0]).hypot(p[1] - q[1]);
            if d < best.1 {
                best = (self.cum[k] + len2.sqrt() * t, d);
            }
        }
        best
    }

    /// Punto y dirección unitaria a la distancia `s` del inicio (acotada al carril).
    pub fn pose_at(&self, s: f32) -> ([f32; 2], [f32; 2]) {
        let s = s.clamp(0.0, self.length);
        let i = match self.cum.iter().position(|&c| c >= s) {
            Some(0) | None => 1.min(self.waypoints.len() - 1),
            Some(i) => i,
        };
        let (a, b) = (self.waypoints[i - 1], self.waypoints[i]);
        let seg = self.cum[i] - self.cum[i - 1];
        let t = if seg > 0.0 { (s - self.cum[i - 1]) / seg } else { 0.0 };
        let d = [b[0] - a[0], b[1] - a[1]];
        let n = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
        ([a[0] + d[0] * t, a[1] + d[1] * t], [d[0] / n, d[1] / n])
    }
}

/// Separación entre los puntos de [`TrafficSim::road_route`] (m).
pub const ROUTE_STEP_M: f32 = 4.0;

/// Velocidad máxima urbana: 50 km/h (RD 1428/2003, Reglamento General de Circulación, art. 50).
pub const URBAN_LIMIT_MS: f32 = 50.0 / 3.6;
/// Velocidad en giros y cambios de sentido (m/s). Valor provisional.
pub const TURN_LIMIT_MS: f32 = 6.0;
/// Distancia del carril al eje del vial (m): calzada de 10 m, un carril por sentido.
pub const LANE_OFFSET_M: f32 = 2.5;
/// Longitud del vehículo (m).
pub const VEHICLE_LENGTH_M: f32 = 4.5;
pub const VEHICLE_WIDTH_M: f32 = 1.8;

#[derive(Debug, Clone)]
pub struct Intersection {
    pub center: [f32; 2],
    /// Carriles de entrada, uno por acceso, en el orden de las fases.
    pub approaches: Vec<LaneId>,
    /// `false` en esquinas sin semáforo (solo giros que no se cruzan).
    pub signalized: bool,
}

/// Parada de bus sobre un carril: `s` es la posición del frontal al detenerse.
#[derive(Debug, Clone, Copy)]
pub struct BusStop {
    pub lane: LaneId,
    pub s: f32,
}

/// Grafo de carriles del distrito.
#[derive(Debug, Clone)]
pub struct LaneGraph {
    pub lanes: Vec<Lane>,
    pub intersections: Vec<Intersection>,
    /// Conectores cuyos recorridos se cruzan dentro del mismo cruce: no pueden
    /// ocuparse a la vez (p. ej. giro a la izquierda desde el carril exterior
    /// frente al recto del interior, con el mismo acceso en verde).
    pub conflicts: Vec<Vec<LaneId>>,
    /// Paradas de bus en orden de ruta (vacío fuera de la plaza).
    pub bus_stops: Vec<BusStop>,
}

fn bezier(p0: [f32; 2], c: [f32; 2], p1: [f32; 2], n: usize) -> Vec<[f32; 2]> {
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            [u * u * p0[0] + 2.0 * u * t * c[0] + t * t * p1[0], u * u * p0[1] + 2.0 * u * t * c[1] + t * t * p1[1]]
        })
        .collect()
}

impl LaneGraph {
    /// Grafo del distrito: viales en las filas y columnas `ROAD_INDICES` (documento 03 §1.2).
    pub fn district(district: DistrictCoord) -> Self {
        let o = district.min_chunk().origin_m();
        let (ox, oz) = (o[0] as f32, o[1] as f32);
        let m = MODULE_SIZE_M;
        let size = DISTRICT_SIZE_M;
        // Ejes de los viales (coordenada local del distrito) y cruces.
        let axes: Vec<f32> = ROAD_INDICES.iter().map(|&i| i as f32 * m + m / 2.0).collect();
        let half_box = m / 2.0;
        /// Fin del vial en el borde del distrito: margen para el cambio de sentido.
        const END_MARGIN: f32 = 6.0;
        let mut lanes: Vec<Lane> = Vec::new();
        let mut intersections: Vec<Intersection> = Vec::new();
        let mut ix_index = std::collections::BTreeMap::new();
        for (j, &cz) in axes.iter().enumerate() {
            for (i, &cx) in axes.iter().enumerate() {
                ix_index.insert((i, j), intersections.len() as u16);
                intersections.push(Intersection { center: [ox + cx, oz + cz], approaches: Vec::new(), signalized: true });
            }
        }
        // Extremos de cada tramo a lo largo de un eje: entre cruces y hasta el borde del distrito.
        // (inicio, fin, cruce al inicio, cruce al final) en coordenada a lo largo del eje.
        let spans: Vec<(f32, f32, Option<usize>, Option<usize>)> = {
            let mut v = Vec::new();
            let mut prev: (f32, Option<usize>) = (END_MARGIN, None);
            for (k, &c) in axes.iter().enumerate() {
                let start = c - half_box;
                if start > prev.0 + 0.1 {
                    v.push((prev.0, start, prev.1, Some(k)));
                }
                prev = (c + half_box, Some(k));
            }
            if size - END_MARGIN > prev.0 + 0.1 {
                v.push((prev.0, size - END_MARGIN, prev.1, None));
            }
            v
        };
        // Carriles de tramo: por eje (horizontal: z fijo; vertical: x fijo), por tramo, dos sentidos.
        // Registro de extremos: (cruce, brazo) → (carril de entrada, carril de salida).
        #[derive(Clone, Copy)]
        struct Arm {
            incoming: Option<usize>,
            outgoing: Option<usize>,
        }
        let mut arms: std::collections::BTreeMap<(u16, u8), Arm> = std::collections::BTreeMap::new();
        let mut dead_ends: Vec<(usize, usize)> = Vec::new(); // (entrante, saliente) en un borde
        let add = |lanes: &mut Vec<Lane>, pts: Vec<[f32; 2]>| -> usize {
            let id = lanes.len();
            lanes.push(Lane::new(id as u32, LaneKind::Road, pts, URBAN_LIMIT_MS));
            id
        };
        // Brazos: 0 = Oeste (−X), 1 = Este (+X), 2 = Norte (−Z), 3 = Sur (+Z), vistos desde el cruce.
        for (row, &axis) in axes.iter().enumerate() {
            for horizontal in [true, false] {
                for &(a, b, ia, ib) in &spans {
                    let to_world = |t: f32, off: f32| -> [f32; 2] {
                        if horizontal { [ox + t, oz + axis + off] } else { [ox + axis + off, oz + t] }
                    };
                    // Sentido creciente: derecha = +Z (horizontal) o −X (vertical) (derecha = (−dz, dx)).
                    let (off_fwd, off_back) = if horizontal { (LANE_OFFSET_M, -LANE_OFFSET_M) } else { (-LANE_OFFSET_M, LANE_OFFSET_M) };
                    let fwd = add(&mut lanes, vec![to_world(a, off_fwd), to_world(b, off_fwd)]);
                    let back = add(&mut lanes, vec![to_world(b, off_back), to_world(a, off_back)]);
                    let key = |k: usize| if horizontal { ix_index[&(k, row)] } else { ix_index[&(row, k)] };
                    // Brazo del cruce en el extremo inicial (a): el tramo está hacia +eje.
                    let (arm_at_a, arm_at_b) = if horizontal { (1u8, 0u8) } else { (3u8, 2u8) };
                    match ia {
                        Some(k) => {
                            let e = arms.entry((key(k), arm_at_a)).or_insert(Arm { incoming: None, outgoing: None });
                            e.incoming = Some(back);
                            e.outgoing = Some(fwd);
                        }
                        None => dead_ends.push((back, fwd)),
                    }
                    match ib {
                        Some(k) => {
                            let e = arms.entry((key(k), arm_at_b)).or_insert(Arm { incoming: None, outgoing: None });
                            e.incoming = Some(fwd);
                            e.outgoing = Some(back);
                        }
                        None => dead_ends.push((fwd, back)),
                    }
                }
            }
        }
        // Conectores de cruce.
        let arm_dir = |arm: u8| -> [f32; 2] {
            match arm {
                0 => [-1.0, 0.0],
                1 => [1.0, 0.0],
                2 => [0.0, -1.0],
                _ => [0.0, 1.0],
            }
        };
        for (ix, inter) in intersections.iter_mut().enumerate() {
            let ix = ix as u16;
            let present: Vec<(u8, Arm)> = (0..4u8).filter_map(|a| arms.get(&(ix, a)).map(|x| (a, *x))).collect();
            for &(arm_in, a_in) in &present {
                let Some(lin) = a_in.incoming else { continue };
                let approach_idx = inter.approaches.len() as u8;
                inter.approaches.push(LaneId(lin as u32));
                lanes[lin].signal = Some((ix, approach_idx));
                for &(arm_out, a_out) in &present {
                    if arm_out == arm_in {
                        continue; // sin cambio de sentido en los cruces
                    }
                    let Some(lout) = a_out.outgoing else { continue };
                    let p0 = *lanes[lin].waypoints.last().unwrap();
                    let p1 = lanes[lout].waypoints[0];
                    let d_in = arm_dir(arm_in);
                    let d_in = [-d_in[0], -d_in[1]]; // sentido de marcha al entrar
                    let d_out = arm_dir(arm_out);
                    let straight = d_in == d_out;
                    let pts = if straight {
                        vec![p0, p1]
                    } else {
                        // Punto de control: corte de las rectas de entrada y salida.
                        let c = if d_in[0] != 0.0 { [p1[0], p0[1]] } else { [p0[0], p1[1]] };
                        bezier(p0, c, p1, 10)
                    };
                    let id = lanes.len();
                    let mut lane = Lane::new(id as u32, LaneKind::Connector { intersection: ix }, pts, if straight { 10.0 } else { TURN_LIMIT_MS });
                    lane.next_lanes = vec![LaneId(lout as u32)];
                    lane.from = Some(LaneId(lin as u32));
                    lanes.push(lane);
                    lanes[lin].next_lanes.push(LaneId(id as u32));
                }
            }
        }
        // Cambios de sentido en los bordes: semicircunferencia de radio LANE_OFFSET_M.
        for (lin, lout) in dead_ends {
            let p0 = *lanes[lin].waypoints.last().unwrap();
            let p1 = lanes[lout].waypoints[0];
            let (_, dir) = lanes[lin].pose_at(lanes[lin].length);
            let c = [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0];
            let r = [p0[0] - c[0], p0[1] - c[1]];
            // Semicircunferencia hacia delante (dir), de p0 a p1, con 12 tramos: cos/sin de ángulos
            // fijos tabulados (sin funciones trascendentes de la plataforma: k·15°).
            const COS: [f32; 13] = [1.0, 0.965_925_8, 0.866_025_4, 0.707_106_77, 0.5, 0.258_819_04, 0.0, -0.258_819_04, -0.5, -0.707_106_77, -0.866_025_4, -0.965_925_8, -1.0];
            const SIN: [f32; 13] = [0.0, 0.258_819_04, 0.5, 0.707_106_77, 0.866_025_4, 0.965_925_8, 1.0, 0.965_925_8, 0.866_025_4, 0.707_106_77, 0.5, 0.258_819_04, 0.0];
            let pts: Vec<[f32; 2]> = (0..13).map(|k| [c[0] + r[0] * COS[k] + dir[0] * LANE_OFFSET_M * SIN[k], c[1] + r[1] * COS[k] + dir[1] * LANE_OFFSET_M * SIN[k]]).collect();
            let id = lanes.len();
            let mut lane = Lane::new(id as u32, LaneKind::UTurn, pts, TURN_LIMIT_MS);
            lane.next_lanes = vec![LaneId(lout as u32)];
            lane.from = Some(LaneId(lin as u32));
            lanes.push(lane);
            lanes[lin].next_lanes.push(LaneId(id as u32));
        }
        let conflicts = compute_conflicts(&lanes);
        Self { lanes, intersections, conflicts, bus_stops: Vec::new() }
    }

    /// Red de un distrito: en cuadrícula o con sus calles a mano.
    pub fn of(zone: &Zone) -> Self {
        match &zone.streets {
            Some(map) => Self::from_streets(map),
            None => Self::district(zone.coord),
        }
    }

    /// Red de un distrito con calles dibujadas a mano (`ciudades/<id>/streets/`). La calzada y
    /// las marcas de `city_render::plaza::streets` salen también de aquí. Disciplina de carril
    /// donde hay varios por sentido: el exterior sigue recto o gira a la derecha (a la izquierda
    /// solo donde acaba la calle, para el bus); el interior, recto o a la izquierda. En un final
    /// de calle cada carril da la vuelta por el suyo.
    pub fn from_streets(map: &StreetMap) -> Self {
        // Nodos: (posición, semaforizado).
        let nodes: Vec<([f32; 2], bool)> = map.nodes.iter().map(|n| (n.at, n.lights)).collect();
        // Calles: nodos en orden con el recorte del carril ante cada nodo (m),
        // distancias de los carriles al eje por sentido y límite (m/s).
        struct Street<'a> {
            nodes: Vec<(usize, f32)>,
            offsets: &'a [f32],
            room: &'a [[f32; 2]],
            speed: f32,
            /// Pasos de la avenida, si va por esta calle: x del centro y media anchura.
            crossings: Option<(&'a [f32], f32)>,
        }
        let streets: Vec<Street> = map
            .streets
            .iter()
            .map(|s| Street {
                nodes: s.through.iter().zip(&s.stop_before).filter_map(|(id, trim)| Some((map.node(id)?, *trim))).collect(),
                offsets: &s.lanes,
                room: &s.room,
                speed: s.speed,
                crossings: map.avenue.as_ref().filter(|a| a.street == s.name).map(|a| (a.crossings.as_slice(), a.crossing_half)),
            })
            .collect();
        #[derive(Clone, Copy)]
        struct End {
            lane: usize,
            street: usize,
            /// 0 = sentido de la lista de nodos, 1 = contrario.
            dir: usize,
            /// Índice de carril: 0 interior, último exterior (bordillo).
            k: usize,
            /// Dirección de marcha al llegar (entrante) o salir (saliente).
            heading: [f32; 2],
            /// El nodo es extremo de la calle (fondo de saco o fin de avenida).
            terminal: bool,
        }
        let mut lanes: Vec<Lane> = Vec::new();
        let mut incoming: Vec<Vec<End>> = vec![Vec::new(); nodes.len()];
        let mut outgoing: Vec<Vec<End>> = vec![Vec::new(); nodes.len()];
        // Carril de tramo por (calle, tramo, sentido, k), para las paradas de bus.
        let mut seg_lane: std::collections::BTreeMap<(usize, usize, usize, usize), usize> = Default::default();
        for (si, st) in streets.iter().enumerate() {
            for seg in 0..st.nodes.len() - 1 {
                let (na, trim_a) = st.nodes[seg];
                let (nb, trim_b) = st.nodes[seg + 1];
                let (pa, pb) = (nodes[na].0, nodes[nb].0);
                let d = [pb[0] - pa[0], pb[1] - pa[1]];
                let n = (d[0] * d[0] + d[1] * d[1]).sqrt();
                let d = [d[0] / n, d[1] / n];
                for dir in 0..2 {
                    // Sentido 0: na→nb; sentido 1: nb→na. Derecha = (−dz, dx).
                    let (from, to, trim_from, trim_to, h) = if dir == 0 {
                        (na, nb, trim_a, trim_b, d)
                    } else {
                        (nb, na, trim_b, trim_a, [-d[0], -d[1]])
                    };
                    let (pf, pt) = (nodes[from].0, nodes[to].0);
                    let right = [-h[1], h[0]];
                    for (k, &off) in st.offsets.iter().enumerate() {
                        let p0 = [pf[0] + h[0] * trim_from + right[0] * off, pf[1] + h[1] * trim_from + right[1] * off];
                        let p1 = [pt[0] - h[0] * trim_to + right[0] * off, pt[1] - h[1] * trim_to + right[1] * off];
                        let id = lanes.len();
                        let mut lane = Lane::new(id as u32, LaneKind::Road, vec![p0, p1], st.speed);
                        // Con un carril por sentido se puede invadir el contrario para rodear algo.
                        lane.room = st.room.get(k).copied().unwrap_or([off + 2.9, 0.8]);
                        if let Some((crossings, half)) = st.crossings {
                            for x in crossings {
                                let s = (x - p0[0]) / h[0];
                                if s > 0.0 && s < lane.length {
                                    lane.keep_clear.push([s - half - 1.6, s + half]);
                                }
                            }
                        }
                        lanes.push(lane);
                        seg_lane.insert((si, seg, dir, k), id);
                        let term = |node: usize| st.nodes.first().unwrap().0 == node || st.nodes.last().unwrap().0 == node;
                        outgoing[from].push(End { lane: id, street: si, dir, k, heading: h, terminal: term(from) });
                        incoming[to].push(End { lane: id, street: si, dir, k, heading: h, terminal: term(to) });
                    }
                }
            }
        }
        let mut intersections: Vec<Intersection> = Vec::new();
        for (node, &(pos, signalized)) in nodes.iter().enumerate() {
            if incoming[node].is_empty() {
                continue;
            }
            let ix = intersections.len() as u16;
            let mut inter = Intersection { center: pos, approaches: Vec::new(), signalized };
            // Accesos semaforizados: un grupo por (calle, sentido) entrante; los
            // dos carriles de la avenida comparten fase.
            let mut groups: Vec<(usize, usize)> = Vec::new();
            if signalized {
                for e in &incoming[node] {
                    let g = match groups.iter().position(|&x| x == (e.street, e.dir)) {
                        Some(g) => g,
                        None => {
                            groups.push((e.street, e.dir));
                            inter.approaches.push(LaneId(e.lane as u32));
                            groups.len() - 1
                        }
                    };
                    lanes[e.lane].signal = Some((ix, g as u8));
                }
            }
            intersections.push(inter);
            // Conectores del nodo.
            for e_in in &incoming[node] {
                let multi = streets[e_in.street].offsets.len() > 1;
                let curb_in = e_in.k + 1 == streets[e_in.street].offsets.len();
                for e_out in &outgoing[node] {
                    let same_street = e_in.street == e_out.street;
                    let straight = same_street && e_in.dir == e_out.dir;
                    let uturn = same_street && e_in.dir != e_out.dir;
                    // Cruz 2D: >0 giro a la derecha (x este, z sur), <0 a la izquierda.
                    let cross = e_in.heading[0] * e_out.heading[1] - e_in.heading[1] * e_out.heading[0];
                    let allowed = if straight {
                        e_in.k == e_out.k
                    } else if uturn {
                        // Solo en extremos y por el carril interior (radio corto);
                        // el exterior gira a la calle perpendicular o, en los
                        // extremos de la avenida, a la izquierda (bus). En
                        // esquinas sin semáforo no: cruzaría el giro contrario
                        // sin línea de detención que lo serialice.
                        // Donde solo llega esta calle, cada carril vuelve por
                        // el suyo (arcos concéntricos, no se cruzan).
                        let only = incoming[node].iter().all(|e| e.street == e_in.street);
                        e_in.terminal && e_in.k == e_out.k && (only || (signalized && e_in.k == 0))
                    } else if multi && curb_in {
                        // Exterior: derecha (al carril exterior saliente) o, en
                        // extremo de avenida, izquierda (al interior saliente).
                        (cross > 0.1 && e_out.k + 1 == streets[e_out.street].offsets.len())
                            || (cross < -0.1 && e_in.terminal && e_out.k == 0)
                    } else if multi {
                        // Interior: izquierda al interior saliente.
                        cross < -0.1 && e_out.k == 0
                    } else if cross > 0.1 {
                        e_out.k + 1 == streets[e_out.street].offsets.len()
                    } else {
                        e_out.k == 0
                    };
                    if !allowed {
                        continue;
                    }
                    let p0 = *lanes[e_in.lane].waypoints.last().unwrap();
                    let p1 = lanes[e_out.lane].waypoints[0];
                    let (kind, speed, pts) = if uturn {
                        (LaneKind::UTurn, 5.0, uturn_arc(p0, p1, e_in.heading))
                    } else if straight {
                        (LaneKind::Connector { intersection: ix }, 10.0, vec![p0, p1])
                    } else {
                        // Bézier con control en el corte de las rectas de entrada/salida.
                        let (d, e) = (e_in.heading, e_out.heading);
                        let den = d[0] * e[1] - d[1] * e[0];
                        let c = if den.abs() > 1e-4 {
                            let t = ((p1[0] - p0[0]) * e[1] - (p1[1] - p0[1]) * e[0]) / den;
                            [p0[0] + d[0] * t, p0[1] + d[1] * t]
                        } else {
                            [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0]
                        };
                        (LaneKind::Connector { intersection: ix }, TURN_LIMIT_MS, bezier(p0, c, p1, 12))
                    };
                    let id = lanes.len();
                    let mut lane = Lane::new(id as u32, kind, pts, speed);
                    lane.next_lanes = vec![LaneId(e_out.lane as u32)];
                    lane.from = Some(LaneId(e_in.lane as u32));
                    lanes.push(lane);
                    lanes[e_in.lane].next_lanes.push(LaneId(id as u32));
                }
            }
        }
        // Paradas en el carril exterior, en orden de ruta. El frontal se detiene 6 m tras la
        // marquesina para centrar el bus (12 m) en ella, más los 2 m de equilibrio del IDM ante el
        // destino (IDM_S0).
        let bus_stops = map
            .bus_stops
            .iter()
            .filter_map(|stop| {
                let street = map.street(&stop.street)?;
                let lane = *seg_lane.get(&(street, stop.section, usize::from(stop.backwards), streets[street].offsets.len() - 1))?;
                let l = &lanes[lane];
                let (a, b) = (l.waypoints[0], l.waypoints[1]);
                let ab = [b[0] - a[0], b[1] - a[1]];
                let t = (((stop.at[0] - a[0]) * ab[0] + (stop.at[1] - a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1])).clamp(0.0, 1.0);
                Some(BusStop { lane: LaneId(lane as u32), s: t * l.length + 6.0 + IDM_S0 })
            })
            .collect();
        let conflicts = compute_conflicts(&lanes);
        Self { lanes, intersections, conflicts, bus_stops }
    }

    pub fn lane(&self, id: LaneId) -> &Lane {
        &self.lanes[id.0 as usize]
    }
}


/// Semicircunferencia de cambio de sentido de `p0` a `p1` hacia delante (`dir`),
/// con cos/sin tabulados de 15° (determinista entre plataformas).
fn uturn_arc(p0: [f32; 2], p1: [f32; 2], dir: [f32; 2]) -> Vec<[f32; 2]> {
    const COS: [f32; 13] = [1.0, 0.965_925_8, 0.866_025_4, 0.707_106_77, 0.5, 0.258_819_04, 0.0, -0.258_819_04, -0.5, -0.707_106_77, -0.866_025_4, -0.965_925_8, -1.0];
    const SIN: [f32; 13] = [0.0, 0.258_819_04, 0.5, 0.707_106_77, 0.866_025_4, 0.965_925_8, 1.0, 0.965_925_8, 0.866_025_4, 0.707_106_77, 0.5, 0.258_819_04, 0.0];
    let c = [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0];
    let r = [p0[0] - c[0], p0[1] - c[1]];
    let radius = (r[0] * r[0] + r[1] * r[1]).sqrt();
    (0..13).map(|k| [c[0] + r[0] * COS[k] + dir[0] * radius * SIN[k], c[1] + r[1] * COS[k] + dir[1] * radius * SIN[k]]).collect()
}

/// Pares de conectores del mismo cruce cuyos recorridos se cruzan (corte propio
/// de segmentos, lejos de los extremos compartidos o divergentes).
fn compute_conflicts(lanes: &[Lane]) -> Vec<Vec<LaneId>> {
    fn seg_hit(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> Option<[f32; 2]> {
        let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
        let den = r[0] * s[1] - r[1] * s[0];
        if den.abs() < 1e-6 {
            return None;
        }
        let t = ((c[0] - a[0]) * s[1] - (c[1] - a[1]) * s[0]) / den;
        let u = ((c[0] - a[0]) * r[1] - (c[1] - a[1]) * r[0]) / den;
        if (0.02..0.98).contains(&t) && (0.02..0.98).contains(&u) {
            Some([a[0] + r[0] * t, a[1] + r[1] * t])
        } else {
            None
        }
    }
    let mut out: Vec<Vec<LaneId>> = vec![Vec::new(); lanes.len()];
    let connectors: Vec<&Lane> = lanes.iter().filter(|l| matches!(l.kind, LaneKind::Connector { .. } | LaneKind::UTurn)).collect();
    for (i, a) in connectors.iter().enumerate() {
        for b in &connectors[i + 1..] {
            if a.from == b.from {
                continue;
            }
            if let (LaneKind::Connector { intersection: ia }, LaneKind::Connector { intersection: ib }) = (a.kind, b.kind)
                && ia != ib
            {
                continue;
            }
            let ends = [*a.waypoints.first().unwrap(), *a.waypoints.last().unwrap(), *b.waypoints.first().unwrap(), *b.waypoints.last().unwrap()];
            // Dos carriles contiguos que acaban en el mismo: se juntan aunque sus
            // trazados no lleguen a cruzarse.
            let near = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) < 0.01;
            let merge = near(ends[1], ends[3]);
            let hit = merge || a.waypoints.windows(2).any(|wa| {
                b.waypoints.windows(2).any(|wb| match seg_hit(wa[0], wa[1], wb[0], wb[1]) {
                    Some(p) => ends.iter().all(|e| (p[0] - e[0]).powi(2) + (p[1] - e[1]).powi(2) > 6.25),
                    None => false,
                })
            });
            if hit {
                out[a.id.0 as usize].push(b.id);
                out[b.id.0 as usize].push(a.id);
            }
        }
    }
    out
}

/// Estado del semáforo de un acceso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Green,
    Yellow,
    Red,
}

/// Tiempos del ciclo (s). Valores provisionales.
pub const GREEN_S: f32 = 10.0;
pub const YELLOW_S: f32 = 3.0;
pub const ALL_RED_MIN_S: f32 = 1.0;

#[derive(Debug, Clone)]
pub struct SignalState {
    /// Acceso en verde o ámbar; `None` en todo rojo.
    pub active: Option<u8>,
    pub phase: u8,
    pub light: Light,
    pub timer: f32,
}

impl SignalState {
    pub fn light_for(&self, approach: u8) -> Light {
        if self.active == Some(approach) { self.light } else { Light::Red }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vehicle {
    pub id: u32,
    pub lane: LaneId,
    /// Posición del frontal a lo largo del carril (m).
    pub s: f32,
    pub v: f32,
    pub next: Option<LaneId>,
    /// Los dos últimos carriles por los que ha pasado, el más reciente primero: por ahí sigue su trasera.
    pub past: [Option<LaneId>; 2],
    /// Prioritario en servicio de urgencia (sirena).
    pub emergency: bool,
    /// Desplazamiento lateral respecto al eje del carril, positivo a la derecha (m).
    pub lateral: f32,
    /// Longitud y anchura propias (m): coche 4,5 × 1,8; bus articulado 12 × 2,55.
    pub length: f32,
    pub width: f32,
    /// Velocidad máxima propia (m/s), además del límite del carril.
    pub v_max: f32,
}

/// Desplazamiento a la derecha de un vehículo que cede el paso (m). Calzada de 10 m (vial de
/// 16 m menos dos aceras de 3 m, `city_types::SIDEWALK_WIDTH_M`): 5 m por sentido con el eje del
/// carril a [`LANE_OFFSET_M`]; 2,5 + 1,4 + 0,9 (semiancho) = 4,8 m, a 0,2 m del bordillo.
pub const PULL_OVER_OFFSET_M: f32 = 1.4;
/// Desplazamiento a la izquierda del prioritario al adelantar (m): ocupa de 0,6 a 2,4 m desde el
/// eje de la calzada; 0,6 m libres con el vehículo apartado (de 3,0 a 4,8 m) y sin invadir el
/// carril contrario (de −3,4 a −1,6 m).
pub const PASS_OFFSET_M: f32 = 1.0;
/// Velocidad del desplazamiento lateral (m/s). Detalle técnico.
pub const LATERAL_SPEED_MS: f32 = 1.0;
/// Distancia por detrás a la que un prioritario hace apartarse a un vehículo de su carril (m).
/// Detalle técnico.
pub const YIELD_AHEAD_M: f32 = 50.0;
/// Deceleración del vehículo que se aparta para detenerse (m/s²). Detalle técnico.
const PULL_OVER_DECEL: f32 = 3.0;

/// Apartado a la derecha (con margen de 0,1 m).
fn aside(v: &Vehicle) -> bool {
    v.lateral >= PULL_OVER_OFFSET_M - 0.1
}

/// Prioritario desplazado a la izquierda para adelantar.
fn passing(v: &Vehicle) -> bool {
    v.emergency && v.lateral <= -(PASS_OFFSET_M - 0.1)
}

/// Velocidad máxima de un vehículo prioritario en urgencia (m/s): 60 km/h, un 20 % más que el
/// coche del jugador. Provisional, aprobada el 2026-12-18 (decisión 2.37).
pub const EMERGENCY_LIMIT_MS: f32 = 60.0 / 3.6;
/// Distancia a la línea de detención de su acceso a la que un prioritario que va a cruzar obliga a
/// los demás a cederle el paso (m). Detalle técnico.
pub const YIELD_RANGE_M: f32 = 25.0;
/// Aceleración máxima de un prioritario en urgencia (m/s²): la del coche del jugador
/// (`city_physics::vehicle::DRIVE_FORCE_N` = masa × 3 m/s²). Detalle técnico.
pub const EMERGENCY_IDM_A: f32 = 3.0;

/// Destino de un vehículo: punto de un carril y carriles que faltan hasta él (el último es `lane`).
#[derive(Debug, Clone)]
struct Destination {
    lane: LaneId,
    s: f32,
    path: Vec<LaneId>,
}

/// Obstáculo externo (jugador, peatón, vehículo del jugador): círculo en planta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    pub pos: [f32; 2],
    pub radius: f32,
    /// No se va a quitar solo (coche quemado o abandonado): se rodea.
    pub fixed: bool,
}

/// Hasta dónde mira un coche para rodear un obstáculo y hueco que le deja (m).
const DODGE_AHEAD_M: f32 = 26.0;
const DODGE_GAP_M: f32 = 0.3;

/// Parámetros del IDM (Treiber et al., 2000, tabla I, tráfico urbano). Valores provisionales.
pub const IDM_A: f32 = 1.0;
pub const IDM_B: f32 = 1.5;
pub const IDM_S0: f32 = 2.0;
pub const IDM_T: f32 = 1.5;
/// Deceleración máxima de emergencia (m/s²).
pub const MAX_BRAKE: f32 = 9.0;
/// Distancia de anticipación para líderes y obstáculos (m).
const LOOKAHEAD_M: f32 = 60.0;

pub struct TrafficSim {
    pub graph: LaneGraph,
    pub vehicles: Vec<Vehicle>,
    pub signals: Vec<SignalState>,
    rng: ChaCha8Rng,
    pub tick: u64,
    destinations: std::collections::BTreeMap<u32, Destination>,
    next_id: u32,
    /// Buffers de trabajo de `step`, reutilizados entre pasos (64 Hz).
    scratch_acc: Vec<f32>,
    scratch_lateral: Vec<f32>,
    /// Coches rodeando algo y a qué distancia del eje van (m).
    dodges: std::collections::BTreeMap<u32, f32>,
    /// Tiempo que lleva parado cada vehículo (s).
    waiting: std::collections::BTreeMap<u32, f32>,
    /// Aparcados en su carril ([`Self::park`]): los demás los rodean.
    parked: std::collections::BTreeSet<u32>,
    /// Obstáculos fijos del último paso.
    fixed: Vec<Obstacle>,
}

fn idm(a: f32, v: f32, v0: f32, gap: f32, dv: f32) -> f32 {
    let s_star = IDM_S0 + (v * IDM_T + v * dv / (2.0 * (a * IDM_B).sqrt())).max(0.0);
    let r = v / v0.max(0.1);
    let r2 = r * r;
    let g = gap.max(0.05);
    let q = s_star / g;
    a * (1.0 - r2 * r2 - q * q)
}

impl TrafficSim {
    /// `count` vehículos repartidos al azar por los carriles de tramo, separados al menos 15 m.
    pub fn new(graph: LaneGraph, count: usize, seed: u64) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let road: Vec<LaneId> = graph.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.length > 12.0).map(|l| l.id).collect();
        let mut vehicles: Vec<Vehicle> = Vec::new();
        let mut tries = 0;
        while vehicles.len() < count && tries < count * 50 {
            tries += 1;
            let lane = road[(rng.next_u32() as usize) % road.len()];
            let len = graph.lane(lane).length;
            let s = VEHICLE_LENGTH_M + (rng.next_u32() as f32 / u32::MAX as f32) * (len - VEHICLE_LENGTH_M - 3.0).max(0.0);
            if vehicles.iter().any(|v| v.lane == lane && (v.s - s).abs() < 15.0) {
                continue;
            }
            let next = Self::pick(&graph, lane, &mut rng);
            vehicles.push(Vehicle { id: vehicles.len() as u32, lane, s, v: 0.0, next, past: [None; 2], emergency: false, lateral: 0.0, length: VEHICLE_LENGTH_M, width: VEHICLE_WIDTH_M, v_max: f32::INFINITY });
        }
        let signals = graph.intersections.iter().map(|_| SignalState { active: Some(0), phase: 0, light: Light::Green, timer: 0.0 }).collect();
        let next_id = vehicles.len() as u32;
        Self { graph, vehicles, signals, rng, tick: 0, destinations: Default::default(), next_id, scratch_acc: Vec::new(), scratch_lateral: Vec::new(), dodges: Default::default(), parked: Default::default(), waiting: Default::default(), fixed: Vec::new() }
    }

    /// Índice del vehículo `id` en [`Self::vehicles`].
    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.vehicles.iter().position(|v| v.id == id)
    }

    /// Punto de carril de tramo más cercano a `p` (x, z): (carril, s, distancia).
    pub fn nearest_road_point(&self, p: [f32; 2]) -> Option<(LaneId, f32, f32)> {
        let mut best: Option<(LaneId, f32, f32)> = None;
        for l in self.graph.lanes.iter().filter(|l| l.kind == LaneKind::Road) {
            let (s, d) = l.nearest(p);
            if best.is_none_or(|b| d < b.2) {
                best = Some((l.id, s, d));
            }
        }
        best
    }

    /// Añade un vehículo prioritario parado al inicio de un carril de tramo libre: el más cercano
    /// a `near` (x, z) cuya posición esté a `min_dist_m` o más. Devuelve su identificador.
    pub fn spawn_emergency(&mut self, near: [f32; 2], min_dist_m: f32) -> Option<u32> {
        let clear = VEHICLE_LENGTH_M + IDM_S0 + 6.0;
        // Se elige por longitud de ruta hasta `near`, no por distancia en
        // planta: en la plaza el carril mas cercano puede obligar a dar la
        // vuelta entera al perimetro (visto en la persecucion del MVP GTA).
        let dest = self.nearest_road_point(near);
        let mut best: Option<(LaneId, f32)> = None;
        for l in self.graph.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.length > clear + 2.0) {
            let p = l.pose_at(VEHICLE_LENGTH_M).0;
            let d = ((p[0] - near[0]).powi(2) + (p[1] - near[1]).powi(2)).sqrt();
            // Sin vehículos al inicio del carril ni entrando en él desde un cruce.
            if d < min_dist_m || self.entry_room(l.id, LaneId(u32::MAX)) < clear || self.start_blocked(l) {
                continue;
            }
            let route = match dest {
                Some((dl, ds, _)) if dl == l.id && ds >= VEHICLE_LENGTH_M => ds - VEHICLE_LENGTH_M,
                Some((dl, ds, _)) => match self.shortest_path(l.id, VEHICLE_LENGTH_M, dl) {
                    Some(path) => {
                        (l.length - VEHICLE_LENGTH_M)
                            + path[..path.len().saturating_sub(1)]
                                .iter()
                                .map(|id| self.graph.lane(*id).length)
                                .sum::<f32>()
                            + ds
                    }
                    None => continue,
                },
                None => d,
            };
            if best.is_none_or(|b| route < b.1) {
                best = Some((l.id, route));
            }
        }
        let (lane, _) = best?;
        let id = self.next_id;
        self.next_id += 1;
        let next = Self::pick(&self.graph, lane, &mut self.rng);
        self.vehicles.push(Vehicle { id, lane, s: VEHICLE_LENGTH_M, v: 0.0, next, past: [None; 2], emergency: true, lateral: 0.0, length: VEHICLE_LENGTH_M, width: VEHICLE_WIDTH_M, v_max: f32::INFINITY });
        Some(id)
    }

    /// Activa o desactiva la sirena del vehículo `id`.
    pub fn set_emergency(&mut self, id: u32, on: bool) {
        if let Some(i) = self.index_of(id) {
            self.vehicles[i].emergency = on;
        }
    }

    /// Quita el vehículo `id` de la simulación.
    pub fn remove(&mut self, id: u32) {
        self.vehicles.retain(|v| v.id != id);
        self.destinations.remove(&id);
        self.dodges.remove(&id);
        self.waiting.remove(&id);
        self.parked.remove(&id);
    }

    /// Hay algo fijo (un coche quemado) donde aparecería un vehículo.
    fn start_blocked(&self, l: &Lane) -> bool {
        [0.5, 2.5, 4.5, 7.0].iter().any(|s| {
            let p = l.pose_at(*s).0;
            self.fixed.iter().any(|o| (o.pos[0] - p[0]).hypot(o.pos[1] - p[1]) < o.radius + VEHICLE_WIDTH_M / 2.0 + 0.4)
        })
    }

    /// Segundos que lleva parado el vehículo `id`.
    pub fn waiting_s(&self, id: u32) -> f32 {
        self.waiting.get(&id).copied().unwrap_or(0.0)
    }

    /// Lleva el vehículo `id` al inicio del carril libre más apartado de
    /// `away_from` (x, z), a `min_dist_m` como poco. `false` si no hay sitio.
    pub fn relocate(&mut self, id: u32, away_from: [f32; 2], min_dist_m: f32) -> bool {
        let Some(i) = self.index_of(id) else { return false };
        let start = self.vehicles[i].length.max(VEHICLE_LENGTH_M);
        let clear = start + IDM_S0 + 6.0;
        let far = |l: &Lane| {
            let p = l.pose_at(start).0;
            (p[0] - away_from[0]).hypot(p[1] - away_from[1])
        };
        let best = self
            .graph
            .lanes
            .iter()
            .filter(|l| l.kind == LaneKind::Road && l.length > clear + 2.0 && far(l) >= min_dist_m)
            .filter(|l| self.entry_room(l.id, LaneId(u32::MAX)) >= clear && !self.start_blocked(l))
            .max_by(|a, b| far(a).total_cmp(&far(b)))
            .map(|l| l.id);
        let Some(lane) = best else { return false };
        let next = Self::pick(&self.graph, lane, &mut self.rng);
        let v = &mut self.vehicles[i];
        (v.lane, v.s, v.v, v.next, v.past, v.lateral) = (lane, start, 0.0, next, [None; 2], 0.0);
        self.destinations.remove(&id);
        self.dodges.remove(&id);
        self.waiting.remove(&id);
        true
    }

    /// Ruta mínima (Dijkstra; longitud de carril) desde la posición `s` de `from` hasta entrar en
    /// `to`: carriles a recorrer después de `from`, el último `to`.
    fn shortest_path(&self, from: LaneId, s: f32, to: LaneId) -> Option<Vec<LaneId>> {
        use std::cmp::Reverse;
        let n = self.graph.lanes.len();
        let mut dist = vec![f32::INFINITY; n];
        let mut prev = vec![u32::MAX; n];
        let mut heap = std::collections::BinaryHeap::new();
        let lead = (self.graph.lane(from).length - s).max(0.0);
        for nx in &self.graph.lane(from).next_lanes {
            let k = nx.0 as usize;
            if lead < dist[k] {
                dist[k] = lead;
                heap.push(Reverse((lead.to_bits(), nx.0)));
            }
        }
        // Distancias ≥ 0: el orden de los bits de un f32 positivo es el de su valor.
        while let Some(Reverse((bits, u))) = heap.pop() {
            let d = f32::from_bits(bits);
            if d > dist[u as usize] {
                continue;
            }
            if u == to.0 {
                let mut path = vec![to];
                let mut k = u;
                while prev[k as usize] != u32::MAX {
                    k = prev[k as usize];
                    path.push(LaneId(k));
                }
                path.reverse();
                return Some(path);
            }
            let du = d + self.graph.lane(LaneId(u)).length;
            for nx in &self.graph.lane(LaneId(u)).next_lanes {
                let k = nx.0 as usize;
                if du < dist[k] {
                    dist[k] = du;
                    prev[k] = u;
                    heap.push(Reverse((du.to_bits(), nx.0)));
                }
            }
        }
        None
    }

    /// Camino por la calzada para quien no circula en la simulación (una patrulla en plena
    /// persecución): de `from`, mirando hacia `dir`, a lo más cerca posible de `to` por la derecha.
    /// Devuelve puntos cada [`ROUTE_STEP_M`] m, hasta `max_m`. Dar la vuelta cuenta como un rodeo:
    /// solo se elige cuando compensa.
    pub fn road_route(&self, from: [f32; 2], dir: [f32; 2], to: [f32; 2], max_m: f32) -> Option<Vec<[f32; 2]>> {
        use std::cmp::Reverse;
        /// Rodeo (m) equivalente a salir en sentido contrario y holgura (m) para elegir carril.
        const TURN_BACK_M: f32 = 30.0;
        const START_SLACK_M: f32 = 6.0;
        const GOAL_SLACK_M: f32 = 9.0;
        let lanes = &self.graph.lanes;
        let near: Vec<(f32, f32, f32)> = lanes
            .iter()
            .map(|l| {
                let (s, d) = l.nearest(from);
                (s, d, l.nearest(to).1)
            })
            .collect();
        let closest = near.iter().map(|n| n.1).fold(f32::INFINITY, f32::min);
        let closest_goal = lanes.iter().zip(&near).filter(|(l, _)| l.kind == LaneKind::Road).map(|(_, n)| n.2).fold(f32::INFINITY, f32::min);
        let goal = |k: usize| (lanes[k].kind == LaneKind::Road && near[k].2 <= closest_goal + GOAL_SLACK_M).then(|| lanes[k].nearest(to).0);
        let n = lanes.len();
        let mut dist = vec![f32::INFINITY; n];
        let mut prev = vec![u32::MAX; n];
        // Carril del que se sale y por dónde, para los primeros de cada camino.
        let mut origin: Vec<Option<(usize, f32)>> = vec![None; n];
        let mut heap = std::collections::BinaryHeap::new();
        let mut best: Option<(f32, Vec<(usize, f32, f32)>)> = None;
        for (k, l) in lanes.iter().enumerate() {
            let (s, d, _) = near[k];
            if d > closest + START_SLACK_M {
                continue;
            }
            let along = l.pose_at(s).1;
            let cost = d + (1.0 - (along[0] * dir[0] + along[1] * dir[1])) * 0.5 * TURN_BACK_M;
            if let Some(gs) = goal(k).filter(|gs| *gs >= s) {
                let total = cost + gs - s;
                if best.as_ref().is_none_or(|b| total < b.0) {
                    best = Some((total, vec![(k, s, gs)]));
                }
            }
            let lead = cost + l.length - s;
            for nx in &l.next_lanes {
                let m = nx.0 as usize;
                if lead < dist[m] {
                    dist[m] = lead;
                    prev[m] = u32::MAX;
                    origin[m] = Some((k, s));
                    heap.push(Reverse((lead.to_bits(), nx.0)));
                }
            }
        }
        while let Some(Reverse((bits, u))) = heap.pop() {
            let (d, k) = (f32::from_bits(bits), u as usize);
            if d > dist[k] || best.as_ref().is_some_and(|b| d >= b.0) {
                continue;
            }
            if let Some(gs) = goal(k) {
                let total = d + gs;
                if best.as_ref().is_none_or(|b| total < b.0) {
                    let mut path = vec![(k, 0.0, gs)];
                    let mut at = k;
                    while prev[at] != u32::MAX {
                        at = prev[at] as usize;
                        path.push((at, 0.0, lanes[at].length));
                    }
                    if let Some((first, s)) = origin[at] {
                        path.push((first, s, lanes[first].length));
                    }
                    path.reverse();
                    best = Some((total, path));
                }
            }
            let du = d + lanes[k].length;
            for nx in &lanes[k].next_lanes {
                let m = nx.0 as usize;
                if du < dist[m] {
                    dist[m] = du;
                    prev[m] = u;
                    origin[m] = None;
                    heap.push(Reverse((du.to_bits(), nx.0)));
                }
            }
        }
        let (_, path) = best?;
        let (mut out, mut walked, mut next) = (Vec::new(), 0.0, ROUTE_STEP_M);
        for (k, a, b) in path {
            while next <= walked + (b - a) {
                out.push(lanes[k].pose_at(a + next - walked).0);
                if next >= max_m {
                    return Some(out);
                }
                next += ROUTE_STEP_M;
            }
            walked += b - a;
        }
        Some(out)
    }

    /// Fija el destino del vehículo `id`: el punto de carril de tramo más cercano a `target`
    /// (x, z), por la ruta mínima. Devuelve `false` si no hay ruta.
    pub fn set_destination(&mut self, id: u32, target: [f32; 2]) -> bool {
        let Some(i) = self.index_of(id) else { return false };
        let Some((lane, s, _)) = self.nearest_road_point(target) else { return false };
        let me = self.vehicles[i];
        let path = if me.lane == lane && s >= me.s - 0.5 {
            Vec::new()
        } else {
            match self.shortest_path(me.lane, me.s, lane) {
                Some(p) => p,
                None => return false,
            }
        };
        if let Some(first) = path.first() {
            self.vehicles[i].next = Some(*first);
        }
        self.destinations.insert(id, Destination { lane, s, path });
        self.parked.remove(&id);
        true
    }

    /// Aparca el vehículo `id` donde está: su destino pasa a ser su posición actual.
    pub fn park(&mut self, id: u32) {
        if let Some(i) = self.index_of(id) {
            let v = self.vehicles[i];
            self.destinations.insert(id, Destination { lane: v.lane, s: v.s, path: Vec::new() });
            self.parked.insert(id);
        }
    }

    /// Añade un vehículo con dimensiones y velocidad propias (bus, taxi) en un
    /// carril y posición concretos. Devuelve su identificador.
    pub fn add_vehicle(&mut self, lane: LaneId, s: f32, length: f32, width: f32, v_max: f32) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let next = Self::pick(&self.graph, lane, &mut self.rng);
        self.vehicles.push(Vehicle { id, lane, s, v: 0.0, next, past: [None; 2], emergency: false, lateral: 0.0, length, width, v_max });
        id
    }

    /// Da al vehículo `id` sus medidas. Recién puesto: si está al principio de un carril, avanza hasta caber.
    pub fn resize(&mut self, id: u32, length: f32, width: f32) {
        if let Some(i) = self.index_of(id) {
            let v = &mut self.vehicles[i];
            (v.length, v.width, v.s) = (length, width, v.s.max(length));
        }
    }

    /// Velocidad máxima propia del vehículo `id` (m/s).
    pub fn limit(&mut self, id: u32, v_max: f32) {
        if let Some(i) = self.index_of(id) {
            self.vehicles[i].v_max = v_max;
        }
    }

    /// Como [`Self::set_destination`], pero a un punto exacto de un carril
    /// (parada de bus en su carril y sentido, no el más cercano en planta).
    pub fn set_destination_lane(&mut self, id: u32, lane: LaneId, s: f32) -> bool {
        let Some(i) = self.index_of(id) else { return false };
        let me = self.vehicles[i];
        let path = if me.lane == lane && s >= me.s - 0.5 {
            Vec::new()
        } else {
            match self.shortest_path(me.lane, me.s, lane) {
                Some(p) => p,
                None => return false,
            }
        };
        if let Some(first) = path.first() {
            self.vehicles[i].next = Some(*first);
        }
        self.destinations.insert(id, Destination { lane, s, path });
        self.parked.remove(&id);
        true
    }

    /// Quita el destino del vehículo `id` (vuelve a elegir carriles al azar).
    pub fn clear_destination(&mut self, id: u32) {
        self.destinations.remove(&id);
        self.parked.remove(&id);
    }

    /// Distancia que le queda al frontal hasta su destino (m), si tiene destino.
    pub fn to_destination(&self, id: u32) -> Option<f32> {
        let me = self.vehicles.get(self.index_of(id)?)?;
        self.remaining(me)
    }

    fn remaining(&self, me: &Vehicle) -> Option<f32> {
        let d = self.destinations.get(&me.id)?;
        let Some((last, middle)) = d.path.split_last() else {
            return (me.lane == d.lane).then_some(d.s - me.s);
        };
        let mut r = self.graph.lane(me.lane).length - me.s;
        for l in middle {
            r += self.graph.lane(*l).length;
        }
        (*last == d.lane).then_some(r + d.s)
    }

    /// Un prioritario `o` va a cruzar el cruce `ix`: está en él, o en uno de sus accesos y su
    /// destino (si tiene) está al otro lado.
    fn crossing(&self, o: &Vehicle, ix: u16) -> bool {
        if !o.emergency {
            return false;
        }
        let l = self.graph.lane(o.lane);
        match l.kind {
            LaneKind::Connector { intersection } => intersection == ix,
            // En un acceso: solo si es el primero de su carril (si no, no puede cruzar todavía).
            _ => {
                l.signal.is_some_and(|(i, _)| i == ix)
                    && self.destinations.get(&o.id).is_none_or(|d| !d.path.is_empty())
                    && !self.vehicles.iter().any(|x| x.lane == o.lane && x.s > o.s && !aside(x))
            }
        }
    }

    /// Un prioritario puede cruzar `ix` desde su acceso `me.lane`: nadie más en el cruce (salvo
    /// los que salen de su mismo carril), nadie por otro acceso que ya no pueda frenar antes de la
    /// línea, y ningún otro prioritario de menor identificador esperando para cruzar.
    fn clear_to_cross(&self, ix: u16, me: &Vehicle) -> bool {
        self.vehicles.iter().all(|o| {
            if o.id == me.id {
                return true;
            }
            let ol = self.graph.lane(o.lane);
            match ol.kind {
                LaneKind::Connector { intersection } if intersection == ix => ol.from == Some(me.lane),
                LaneKind::Road if o.lane != me.lane && ol.signal.is_some_and(|(i, _)| i == ix) => {
                    let to_line = ol.length - o.s;
                    // Un vehículo parado ante la línea no entra: cede el paso (`must_yield`).
                    let cannot_stop = o.v > 0.5 && to_line < o.v * o.v / (2.0 * MAX_BRAKE) + 2.0;
                    let rival = self.crossing(o, ix) && to_line < YIELD_RANGE_M && o.id < me.id;
                    !cannot_stop && !rival
                }
                _ => true,
            }
        })
    }

    /// Prioritario en marcha hacia un destino (no aparcado en él).
    fn active_emergency(&self, o: &Vehicle) -> bool {
        o.emergency && self.remaining(o).is_none_or(|d| d > 6.0)
    }

    /// `me` debe apartarse: un prioritario en marcha le sigue a [`YIELD_AHEAD_M`] o menos en su
    /// carril de tramo (o sale de un cruce hacia él).
    fn should_pull_over(&self, me: &Vehicle) -> bool {
        if me.emergency || self.graph.lane(me.lane).kind != LaneKind::Road {
            return false;
        }
        self.vehicles.iter().any(|o| {
            if o.id == me.id || !self.active_emergency(o) {
                return false;
            }
            let ol = self.graph.lane(o.lane);
            if o.lane == me.lane {
                // Hasta que la trasera del prioritario le rebasa en 2 m.
                me.s - o.s <= YIELD_AHEAD_M && o.s - o.length <= me.s + 2.0
            } else {
                ol.kind != LaneKind::Road && ol.next_lanes.first() == Some(&me.lane) && ol.length - o.s + me.s <= YIELD_AHEAD_M
            }
        })
    }

    /// `me` (prioritario) debe desplazarse para adelantar: tiene delante, a 30 m o menos, un
    /// vehículo que se aparta.
    fn should_pass(&self, me: &Vehicle) -> bool {
        if !self.active_emergency(me) {
            return false;
        }
        let lane = self.graph.lane(me.lane);
        let reach = 30.0 + me.length;
        self.vehicles.iter().any(|o| {
            o.id != me.id
                && o.lateral > 0.5
                // Hasta que su trasera rebasa en 2 m el frontal del vehículo apartado.
                && ((o.lane == me.lane && o.s >= me.s - me.length - 2.0 && o.s - me.s < reach)
                    || (lane.kind != LaneKind::Road && lane.next_lanes.first() == Some(&o.lane) && lane.length - me.s + o.s < reach))
        })
    }

    /// El vehículo `me` debe ceder el paso en el cruce `ix` a un prioritario de otro acceso.
    fn must_yield(&self, ix: u16, me: &Vehicle) -> bool {
        self.vehicles.iter().any(|o| {
            if o.id == me.id || !self.crossing(o, ix) {
                return false;
            }
            let ol = self.graph.lane(o.lane);
            match ol.kind {
                LaneKind::Road => o.lane != me.lane && ol.length - o.s < YIELD_RANGE_M,
                _ => ol.from != Some(me.lane),
            }
        })
    }

    /// El conector que `me` va a tomar se cruza con uno ya ocupado, o con el que
    /// otro vehículo de un acceso en verde está a punto de tomar con prioridad
    /// (menor identificador): espera en la línea aunque tenga verde. Sin esto,
    /// el giro a la izquierda desde el carril exterior de la avenida chocaría
    /// con el recto del interior, que comparte fase.
    fn conflict_blocked(&self, ix: u16, me: &Vehicle) -> bool {
        let Some(next) = me.next else { return false };
        let conflicts = &self.graph.conflicts[next.0 as usize];
        if conflicts.is_empty() {
            return false;
        }
        self.vehicles.iter().any(|o| {
            if o.id == me.id {
                return false;
            }
            if conflicts.contains(&o.lane) {
                return true;
            }
            let ol = self.graph.lane(o.lane);
            o.id < me.id
                && ol.signal.is_some_and(|(i, ap)| i == ix && self.signals[ix as usize].light_for(ap) != Light::Red)
                && o.next.is_some_and(|n| conflicts.contains(&n))
                && ol.length - o.s < 4.0
        })
    }

    fn pick(graph: &LaneGraph, lane: LaneId, rng: &mut ChaCha8Rng) -> Option<LaneId> {
        let n = &graph.lane(lane).next_lanes;
        if n.is_empty() { None } else { Some(n[(rng.next_u32() as usize) % n.len()]) }
    }

    /// El cruce `ix` tiene algún vehículo dentro (en un conector, o con la trasera aún en él).
    fn box_occupied(&self, ix: u16) -> bool {
        self.vehicles.iter().any(|v| match self.graph.lane(v.lane).kind {
            LaneKind::Connector { intersection } => intersection == ix,
            _ => false,
        })
    }

    /// Hueco libre al inicio de `lane` (m): posición de la trasera del último vehículo, o ∞. Un
    /// vehículo en un conector de otro acceso (`from` distinto) que desemboca en `lane` lo anula.
    fn entry_room(&self, lane: LaneId, from: LaneId) -> f32 {
        let mut room = f32::INFINITY;
        for v in &self.vehicles {
            let vl = self.graph.lane(v.lane);
            if v.lane == lane {
                room = room.min(v.s - v.length);
            } else if vl.kind != LaneKind::Road && vl.next_lanes.first() == Some(&lane) && vl.from != Some(from) {
                room = room.min(-1.0);
            }
        }
        room
    }

    fn update_signals(&mut self, dt: f32) {
        for ix in 0..self.signals.len() {
            if !self.graph.intersections[ix].signalized {
                continue;
            }
            let n = self.graph.intersections[ix].approaches.len() as u8;
            let occupied = self.box_occupied(ix as u16);
            let s = &mut self.signals[ix];
            s.timer += dt;
            match s.light {
                Light::Green if s.timer >= GREEN_S => {
                    s.light = Light::Yellow;
                    s.timer = 0.0;
                }
                Light::Yellow if s.timer >= YELLOW_S => {
                    s.light = Light::Red;
                    s.active = None;
                    s.timer = 0.0;
                }
                Light::Red if s.timer >= ALL_RED_MIN_S && !occupied => {
                    s.phase = (s.phase + 1) % n;
                    s.active = Some(s.phase);
                    s.light = Light::Green;
                    s.timer = 0.0;
                }
                _ => {}
            }
        }
    }

    /// Distancia y velocidad del líder más cercano por delante, en el carril actual y en el
    /// siguiente (y en los conectores hermanos, que comparten su tramo inicial).
    fn leader(&self, me: &Vehicle) -> Option<(f32, f32)> {
        let lane = self.graph.lane(me.lane);
        let mut best: Option<(f32, f32)> = None;
        let mut consider = |gap: f32, v: f32| {
            if best.is_none_or(|(g, _)| gap < g) {
                best = Some((gap, v));
            }
        };
        let shared = |l: &Lane| matches!(l.kind, LaneKind::Connector { .. } | LaneKind::UTurn);
        for o in &self.vehicles {
            // El prioritario que adelanta no tiene por líder a un vehículo apartado.
            if o.id == me.id || (passing(me) && aside(o)) || (o.v < 0.1 && self.parked.contains(&o.id) && !self.parked.contains(&me.id)) {
                continue;
            }
            let ol = self.graph.lane(o.lane);
            if o.lane == me.lane && o.s > me.s {
                consider(o.s - o.length - me.s, o.v);
            } else if lane.next_lanes.contains(&o.lane) && (Some(o.lane) == me.next || o.s < o.length + IDM_S0) {
                // En el siguiente carril, o en un conector hermano mientras comparte el inicio.
                consider(lane.length - me.s + o.s - o.length, o.v);
            } else if shared(lane) && shared(ol) && ol.from == lane.from && o.s > me.s && me.s < me.length + IDM_S0 + 4.0 {
                consider(o.s - o.length - me.s, o.v);
            } else if let Some(n) = me.next {
                // Dos carriles por delante (conector → salida).
                let nl = self.graph.lane(n);
                if nl.next_lanes.first() == Some(&o.lane) && lane.length - me.s + nl.length < LOOKAHEAD_M {
                    consider(lane.length - me.s + nl.length + o.s - o.length, o.v);
                }
            }
        }
        best
    }

    /// Punto a `d` metros por delante del frontal (negativo: por detrás), por su
    /// carril y el siguiente, a `lateral` metros del eje.
    fn path_point(&self, me: &Vehicle, d: f32, lateral: f32) -> Option<[f32; 2]> {
        let lane = self.graph.lane(me.lane);
        let s = me.s + d;
        let (p, h) = if s < 0.0 {
            let (p, h) = lane.pose_at(0.0);
            ([p[0] + h[0] * s, p[1] + h[1] * s], h)
        } else if s <= lane.length {
            lane.pose_at(s)
        } else {
            self.graph.lane(me.next?).pose_at(s - lane.length)
        };
        Some([p[0] - h[1] * lateral, p[1] + h[0] * lateral])
    }

    /// Círculos que ocupa un vehículo en planta.
    fn footprint(&self, v: &Vehicle) -> impl Iterator<Item = [f32; 2]> + '_ {
        let (v, r) = (*v, v.width / 2.0);
        let n = ((v.length / v.width).ceil() as usize).max(2);
        (0..n).map(move |k| self.point_behind(&v, r + (v.length - 2.0 * r) * k as f32 / (n - 1) as f32).0)
    }

    /// Obstáculo externo más cercano en el recorrido de los próximos metros.
    /// Quien rodea algo mira también a los coches del carril que pisa, y estos a él.
    fn obstacle_gap(&self, me: &Vehicle, obstacles: &[Obstacle]) -> Option<f32> {
        let half = me.width / 2.0;
        let mut near: Vec<([f32; 2], f32)> = Vec::new();
        let here = self.path_point(me, 0.0, me.lateral)?;
        let mut add = |p: [f32; 2], r: f32| {
            if (p[0] - here[0]).hypot(p[1] - here[1]) < 32.0 + r {
                near.push((p, (r + half).powi(2)));
            }
        };
        obstacles.iter().for_each(|o| add(o.pos, o.radius));
        if !self.dodges.is_empty() {
            let mine = self.dodges.contains_key(&me.id);
            for o in self.vehicles.iter().filter(|o| o.id != me.id && o.lane != me.lane && Some(o.lane) != me.next && (mine || self.dodges.contains_key(&o.id))) {
                self.footprint(o).for_each(|p| add(p, o.width / 2.0 + 0.1));
            }
        }
        if near.is_empty() {
            return None;
        }
        (0..30).map(|d| d as f32).find_map(|d| {
            let p = self.path_point(me, d, me.lateral)?;
            near.iter().any(|(o, r2)| (p[0] - o[0]).powi(2) + (p[1] - o[1]).powi(2) < *r2).then_some((d - 0.5).max(0.0))
        })
    }

    /// Desplazamiento con el que `me` rodea lo que le corta el paso; `None` si no
    /// tiene nada fijo delante. Sin hueco, se queda como está y espera.
    fn dodge(&self, me: &Vehicle, obstacles: &[Obstacle]) -> Option<f32> {
        let here = self.path_point(me, 0.0, 0.0)?;
        let fixed: Vec<&Obstacle> = obstacles.iter().filter(|o| o.fixed && (o.pos[0] - here[0]).hypot(o.pos[1] - here[1]) < DODGE_AHEAD_M + me.length + 4.0).collect();
        if fixed.is_empty() {
            return None;
        }
        let half = me.width / 2.0 + DODGE_GAP_M;
        let back = me.length + 1.0;
        let samples = (0..=(DODGE_AHEAD_M + back) as usize).map(|k| k as f32 - back);
        // Primer y último punto cortados yendo a `lateral` del eje.
        let blocked = |lateral: f32| {
            let mut span: Option<(f32, f32)> = None;
            for d in samples.clone() {
                let Some(p) = self.path_point(me, d, lateral) else { break };
                if fixed.iter().any(|o| (p[0] - o.pos[0]).hypot(p[1] - o.pos[1]) < o.radius + half) {
                    span = Some((span.map_or(d, |s| s.0), d));
                }
            }
            span
        };
        let (_, last) = blocked(0.0)?;
        let lane = self.graph.lane(me.lane);
        let room = if me.s + last > lane.length { me.next.map_or(lane.room, |n| self.graph.lane(n).room) } else { lane.room };
        // Otros coches que estarán en ese hueco mientras se pasa.
        let others: Vec<([f32; 2], f32)> = self
            .vehicles
            .iter()
            .filter(|o| o.id != me.id && o.lane != me.lane && Some(o.lane) != me.next)
            .flat_map(|o| {
                let ahead = (o.v * 3.5).ceil() as usize;
                let r = o.width / 2.0 + half;
                self.footprint(o).map(move |p| (p, r)).chain((1..=ahead).filter_map(move |d| Some((self.path_point(o, d as f32, o.lateral)?, r))))
            })
            .filter(|(p, _)| (p[0] - here[0]).hypot(p[1] - here[1]) < last.max(0.0) + 14.0)
            .collect();
        let free = |lateral: f32| {
            blocked(lateral).is_none()
                && samples.clone().filter(|d| *d <= last + 5.0).all(|d| {
                    self.path_point(me, d, lateral).is_none_or(|p| !others.iter().any(|(o, r)| (p[0] - o[0]).hypot(p[1] - o[1]) < *r))
                })
        };
        // Primero el que ya llevaba; luego, lo menos posible, y antes por la derecha.
        let current = self.dodges.get(&me.id).copied();
        let steps = (1..=16).flat_map(|k| [0.4 * k as f32, -0.4 * k as f32]).filter(|l| *l <= room[1] && *l >= -room[0]);
        Some(current.into_iter().chain(steps).find(|l| free(*l)).unwrap_or(me.lateral))
    }

    /// Un paso de simulación de `dt` segundos.
    pub fn step(&mut self, dt: f32, obstacles: &[Obstacle]) {
        self.update_signals(dt);
        let mut acc = std::mem::take(&mut self.scratch_acc);
        acc.clear();
        acc.resize(self.vehicles.len(), 0.0);
        let mut lateral = std::mem::take(&mut self.scratch_lateral);
        lateral.clear();
        lateral.resize(self.vehicles.len(), 0.0);
        self.fixed.clear();
        // Los aparcados cuentan como obstáculos fijos para los demás.
        let parked: Vec<Obstacle> = self
            .vehicles
            .iter()
            .filter(|v| self.parked.contains(&v.id) && v.v < 0.1)
            .flat_map(|v| self.footprint(v).map(|pos| Obstacle { pos, radius: v.width / 2.0, fixed: true }))
            .collect();
        let with_parked: Vec<Obstacle>;
        let obstacles = if parked.is_empty() {
            obstacles
        } else {
            with_parked = obstacles.iter().copied().chain(parked).collect();
            &with_parked
        };
        self.fixed.extend(obstacles.iter().filter(|o| o.fixed));
        let dodges = if self.fixed.is_empty() {
            Default::default()
        } else {
            self.vehicles.iter().filter(|me| !self.parked.contains(&me.id)).filter_map(|me| Some((me.id, self.dodge(me, obstacles)?))).collect()
        };
        self.dodges = dodges;
        for (i, me) in self.vehicles.iter().enumerate() {
            let dodge = self.dodges.get(&me.id).copied();
            let pull_over = dodge.is_none() && self.should_pull_over(me);
            lateral[i] = if let Some(l) = dodge {
                l
            } else if pull_over {
                PULL_OVER_OFFSET_M
            } else if self.should_pass(me) {
                -PASS_OFFSET_M
            } else {
                0.0
            };
            // No vuelve hacia el eje con otro vehículo al lado desplazado hacia el lado contrario
            // (centros a menos de una longitud y 1 m).
            if dodge.is_none() && lateral[i].abs() < me.lateral.abs() {
                let c = self.pose(me).0;
                let beside = self.vehicles.iter().any(|o| {
                    let oc = self.pose(o).0;
                    o.id != me.id && o.lateral * me.lateral < 0.0 && (oc[0] - c[0]).powi(2) + (oc[1] - c[1]).powi(2) < (me.length + 1.0).powi(2)
                });
                if beside {
                    lateral[i] = me.lateral;
                }
            }
            let lane = self.graph.lane(me.lane);
            let limit = |l: &Lane| if me.emergency && l.kind == LaneKind::Road { EMERGENCY_LIMIT_MS } else { l.speed_limit };
            let v0 = match me.next {
                Some(n) if lane.length - me.s < 15.0 => limit(lane).min(limit(self.graph.lane(n)).max(TURN_LIMIT_MS)),
                _ => limit(lane),
            };
            let v0 = v0.min(me.v_max);
            let a_max = if me.emergency { EMERGENCY_IDM_A } else { IDM_A };
            let idm = |v0: f32, gap: f32, dv: f32| idm(a_max, me.v, v0, gap, dv);
            let mut a = idm(v0, f32::INFINITY, 0.0);
            if let Some((gap, vl)) = self.leader(me) {
                a = a.min(idm(v0, gap, me.v - vl));
                // Cola parada tras un paso de peatones: si no cabe entero al
                // otro lado, espera antes de pisarlo.
                // Cuenta con que el de delante puede pararse a frenada cómoda.
                let tail = me.s + gap;
                let rest = tail + vl * vl / (2.0 * IDM_B);
                for [from, to] in &lane.keep_clear {
                    let ahead = from - me.s;
                    if tail > *from && rest < to + me.length + IDM_S0 && ahead > -0.2 && me.v * me.v / (2.0 * IDM_B) <= ahead.max(0.0) + 0.5 {
                        a = a.min(idm(v0, ahead.max(0.0) + IDM_S0, me.v));
                    }
                }
            }
            // Un aparcado no se mira a sí mismo.
            if let Some(gap) = self.obstacle_gap(me, obstacles).filter(|_| !self.parked.contains(&me.id)) {
                a = a.min(idm(v0, gap, me.v));
            }
            // Destino: se detiene en él.
            if let Some(to) = self.remaining(me).filter(|d| *d < 2.0 * LOOKAHEAD_M) {
                a = a.min(idm(v0, to.max(0.0), me.v));
            }
            // Línea de detención: semáforo no verde o sin hueco a la salida del cruce.
            if let Some((ix, ap)) = lane.signal {
                let to_line = lane.length - me.s - 0.3;
                let light = self.signals[ix as usize].light_for(ap);
                let exit_full = me.next.and_then(|c| self.graph.lane(c).next_lanes.first().copied()).is_some_and(|out| self.entry_room(out, me.lane) < me.length + IDM_S0 + 1.0);
                let must_stop = if me.emergency {
                    exit_full || (to_line < YIELD_RANGE_M && !self.clear_to_cross(ix, me))
                } else {
                    let yields = to_line < YIELD_RANGE_M && self.must_yield(ix, me);
                    yields
                        || (to_line < YIELD_RANGE_M && self.conflict_blocked(ix, me))
                        || match light {
                            Light::Green => exit_full,
                            // Ámbar: se detiene si puede hacerlo con la deceleración cómoda (IDM_B).
                            Light::Yellow => exit_full || me.v * me.v / (2.0 * IDM_B) <= to_line.max(0.0) + 0.5,
                            Light::Red => true,
                        }
                };
                if must_stop && to_line > -0.2 {
                    a = a.min(idm(v0, to_line.max(0.0), me.v));
                }
            }
            // Se aparta y se detiene.
            if pull_over {
                a = a.min(if me.v > 0.0 { -PULL_OVER_DECEL } else { 0.0 });
            }
            acc[i] = a.clamp(-MAX_BRAKE, a_max);
        }
        let (graph, rng, destinations) = (&self.graph, &mut self.rng, &mut self.destinations);
        for (i, v) in self.vehicles.iter_mut().enumerate() {
            // Rodeando, se desplaza según avanza: nadie se mueve de lado parado.
            let step = if self.dodges.contains_key(&v.id) || v.lateral.abs() > PULL_OVER_OFFSET_M + 0.05 { 0.25 + 0.4 * v.v } else { LATERAL_SPEED_MS } * dt;
            v.lateral += (lateral[i] - v.lateral).clamp(-step, step);
            v.v = (v.v + acc[i] * dt).max(0.0);
            v.s += v.v * dt;
            let wait = self.waiting.entry(v.id).or_default();
            *wait = if v.v < 0.3 { *wait + dt } else { 0.0 };
            while v.s > graph.lane(v.lane).length {
                let Some(n) = v.next else {
                    v.s = graph.lane(v.lane).length;
                    v.v = 0.0;
                    break;
                };
                v.s -= graph.lane(v.lane).length;
                v.past = [Some(v.lane), v.past[0]];
                v.lane = n;
                // Con destino, el siguiente carril de su ruta; si no, al azar.
                let planned = match destinations.get_mut(&v.id) {
                    Some(d) if d.path.first() == Some(&n) => {
                        d.path.remove(0);
                        d.path.first().copied()
                    }
                    _ => None,
                };
                v.next = planned.or_else(|| Self::pick(graph, n, rng));
            }
        }
        self.scratch_acc = acc;
        self.scratch_lateral = lateral;
        self.tick += 1;
    }

    /// Posición (x, z) y dirección de un punto del vehículo a `back` metros detrás del frontal,
    /// siguiendo el carril y los anteriores.
    pub fn point_behind(&self, v: &Vehicle, back: f32) -> ([f32; 2], [f32; 2]) {
        let mut lane = self.graph.lane(v.lane);
        let mut s = v.s - back;
        for id in v.past.into_iter().flatten() {
            if s >= 0.0 {
                break;
            }
            lane = self.graph.lane(id);
            s += lane.length;
        }
        let (p, d) = if s >= 0.0 {
            lane.pose_at(s)
        } else {
            // No se sabe de dónde venía (recién puesto): en línea recta desde el inicio.
            let (p, d) = lane.pose_at(0.0);
            ([p[0] + d[0] * s, p[1] + d[1] * s], d)
        };
        // Desplazamiento lateral: derecha = (−dz, dx).
        ([p[0] - d[1] * v.lateral, p[1] + d[0] * v.lateral], d)
    }

    /// Centro y dirección del vehículo (para el render).
    pub fn pose(&self, v: &Vehicle) -> ([f32; 2], [f32; 2]) {
        let (front, _) = self.point_behind(v, 0.0);
        let (rear, _) = self.point_behind(v, v.length);
        let d = [front[0] - rear[0], front[1] - rear[1]];
        let n = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-6);
        ([(front[0] + rear[0]) / 2.0, (front[1] + rear[1]) / 2.0], [d[0] / n, d[1] / n])
    }

    /// Pares de vehículos que se solapan (3 círculos de radio `ancho/2` a lo largo del vehículo).
    pub fn collisions(&self) -> Vec<(u32, u32)> {
        // Círculos de radio ancho/2 a lo largo de cada vehículo (3 en un coche,
        // 5 en el bus de 12 m), separados como mucho un diámetro.
        let circles: Vec<Vec<[f32; 2]>> = self
            .vehicles
            .iter()
            .map(|v| {
                let r = v.width / 2.0;
                let n = ((v.length / v.width).ceil() as usize).max(2);
                (0..n).map(|k| self.point_behind(v, r + (v.length - 2.0 * r) * k as f32 / (n - 1) as f32).0).collect()
            })
            .collect();
        let mut out = Vec::new();
        for i in 0..circles.len() {
            for j in i + 1..circles.len() {
                let rr = (self.vehicles[i].width + self.vehicles[j].width) / 2.0 - 0.05;
                let hit = circles[i].iter().any(|a| circles[j].iter().any(|b| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) < rr * rr));
                if hit {
                    out.push((self.vehicles[i].id, self.vehicles[j].id));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lane_graph_is_connected_and_consistent() {
        let g = LaneGraph::district(DistrictCoord::new(0, 0));
        assert!(g.lanes.iter().all(|l| !l.next_lanes.is_empty()), "todo carril tiene continuación");
        for l in &g.lanes {
            let end = *l.waypoints.last().unwrap();
            for n in &l.next_lanes {
                let s = g.lane(*n).waypoints[0];
                assert!((end[0] - s[0]).abs() < 1e-3 && (end[1] - s[1]).abs() < 1e-3, "{:?} → {:?}", l.id, n);
            }
        }
        // 4 cruces: (8,8) con 4 accesos.
        assert_eq!(g.intersections.len(), 4);
        assert_eq!(g.intersections.iter().map(|i| i.approaches.len()).max(), Some(4));
    }

    /// Criterio de la Fase 3 (documento 06 §5): 0 colisiones entre vehículos IA en un cruce
    /// semaforizado durante 10.000 *ticks* con semilla fija. Se comprueba todo el distrito, con
    /// flujo real por el cruce de 4 accesos y sin bloqueo.
    #[test]
    fn ten_thousand_ticks_without_collisions() {
        let g = LaneGraph::district(DistrictCoord::new(0, 0));
        let four_way = g.intersections.iter().position(|i| i.approaches.len() == 4).unwrap() as u16;
        let mut sim = TrafficSim::new(g, 60, 42);
        assert_eq!(sim.vehicles.len(), 60);
        let dt = 1.0 / 64.0;
        let mut crossings = 0;
        let mut moved_late = 0.0f32;
        for t in 0..10_000 {
            let before: Vec<LaneId> = sim.vehicles.iter().map(|v| v.lane).collect();
            sim.step(dt, &[]);
            let hits = sim.collisions();
            assert!(hits.is_empty(), "tick {t}: colisiones {hits:?}");
            for (v, b) in sim.vehicles.iter().zip(&before) {
                if v.lane != *b && sim.graph.lane(v.lane).kind == (LaneKind::Connector { intersection: four_way }) {
                    crossings += 1;
                }
                if t >= 9_000 {
                    moved_late += v.v * dt;
                }
            }
        }
        println!("cruces por el de 4 accesos: {crossings}; recorrido en los últimos 1000 ticks: {moved_late:.0} m");
        assert!(crossings >= 20, "flujo por el cruce: {crossings}");
        assert!(moved_late > 60.0 * 10.0, "sin bloqueo: {moved_late} m");
    }

    /// Prioritarios (decisión 2.37): entre 30 vehículos (los del juego), 3 prioritarios con destino
    /// lo alcanzan y se detienen en él; cada uno recibe un destino nuevo al llegar. Sin colisiones,
    /// sin bloqueos (ninguno parado más de 60 s seguidos), cruzan con el semáforo no verde, superan
    /// los 50 km/h y su velocidad media supera a la de los demás. Varias semillas.
    #[test]
    fn emergency_vehicles_reach_destinations_without_collisions() {
        let targets = [[40.0, 200.0], [230.0, 40.0], [136.0, 136.0], [20.0, 20.0], [200.0, 230.0], [128.0, 20.0]];
        let dt = 1.0 / 64.0;
        let (mut arrivals, mut against_light, mut vmax, mut longest_stop) = (0, 0, 0.0f32, 0.0f32);
        let (mut dist_em, mut dist_civ, mut n_civ) = (0.0f32, 0.0f32, 0usize);
        let seeds = [1u64, 2, 3, 42];
        let ticks = 12_000;
        for seed in seeds {
            let mut sim = TrafficSim::new(LaneGraph::district(DistrictCoord::new(0, 0)), 30, seed);
            n_civ += sim.vehicles.len();
            let ids: Vec<u32> = (0..3).map(|k| sim.spawn_emergency([30.0 + 90.0 * k as f32, 30.0], 60.0).expect("aparece")).collect();
            let mut goal: Vec<usize> = (0..3).map(|k| (k + seed as usize) % targets.len()).collect();
            let mut stopped = [0.0f32; 3];
            for (k, id) in ids.iter().enumerate() {
                assert!(sim.set_destination(*id, targets[goal[k]]), "ruta");
            }
            for t in 0..ticks {
                let before: Vec<(u32, LaneId)> = sim.vehicles.iter().map(|v| (v.id, v.lane)).collect();
                let lights: Vec<(LaneId, Light)> = sim
                    .graph
                    .lanes
                    .iter()
                    .filter_map(|l| l.signal.map(|(ix, ap)| (l.id, sim.signals[ix as usize].light_for(ap))))
                    .collect();
                sim.step(dt, &[]);
                let hits = sim.collisions();
                assert!(hits.is_empty(), "semilla {seed}, tick {t}: colisiones {hits:?}");
                for (id, lane) in before {
                    let Some(v) = sim.vehicles.iter().find(|v| v.id == id) else { continue };
                    if v.emergency && v.lane != lane && matches!(sim.graph.lane(v.lane).kind, LaneKind::Connector { .. }) && lights.iter().any(|(l, light)| *l == lane && *light != Light::Green) {
                        against_light += 1;
                    }
                }
                dist_civ += sim.vehicles.iter().filter(|v| !v.emergency).map(|v| v.v * dt).sum::<f32>();
                for (k, id) in ids.iter().enumerate() {
                    let v = sim.vehicles[sim.index_of(*id).unwrap()];
                    vmax = vmax.max(v.v);
                    dist_em += v.v * dt;
                    let to = sim.to_destination(*id).unwrap();
                    assert!(to > -1.0, "semilla {seed}, prioritario {id}: se pasa del destino ({to:.2} m)");
                    if to < 4.0 && v.v < 0.05 {
                        arrivals += 1;
                        stopped[k] = 0.0;
                        goal[k] = (goal[k] + 2) % targets.len();
                        assert!(sim.set_destination(*id, targets[goal[k]]), "ruta");
                    } else if v.v < 0.05 {
                        stopped[k] += dt;
                        longest_stop = longest_stop.max(stopped[k]);
                    } else {
                        stopped[k] = 0.0;
                    }
                }
            }
        }
        let time = seeds.len() as f32 * ticks as f32 * dt;
        // Velocidad media por vehículo: recorrido total / (tiempo × vehículos), en todas las semillas.
        let v_em = dist_em / (time * 3.0);
        let v_civ = dist_civ / (time * n_civ as f32 / seeds.len() as f32);
        println!("llegadas {arrivals}; cruces con el semáforo no verde {against_light}; velocidad máxima {vmax:.2} m/s; parada más larga {longest_stop:.1} s; velocidad media: prioritarios {v_em:.2} m/s, resto {v_civ:.2} m/s");
        // Medido el 2026-12-19: 44 llegadas, parada más larga 6,5 s, 7,58 frente a 2,32 m/s (antes de
        // apartarse los demás: 13 llegadas, 35,2 s, 3,62 frente a 2,93 m/s).
        assert!(arrivals >= 36, "llegadas: {arrivals}");
        assert!(longest_stop < 15.0, "bloqueo: {longest_stop:.1} s parado");
        assert!(against_light > 0, "cruzan sin esperar al verde");
        assert!(vmax > URBAN_LIMIT_MS + 0.5 && vmax <= EMERGENCY_LIMIT_MS + 0.01, "velocidad máxima {vmax}");
        assert!(v_em > 2.0 * v_civ, "más rápidos que el resto: {v_em:.2} frente a {v_civ:.2} m/s");
    }

    /// Robustez con prioritarios: tráfico denso (60 vehículos) y 3 prioritarios, 3 semillas ×
    /// 6.000 *ticks*: sin colisiones ni bloqueos (ninguno parado más de 30 s seguidos).
    #[test]
    fn emergency_vehicles_in_dense_traffic() {
        let targets = [[40.0, 200.0], [230.0, 40.0], [136.0, 136.0], [20.0, 20.0]];
        for seed in [5u64, 6, 7] {
            let mut sim = TrafficSim::new(LaneGraph::district(DistrictCoord::new(0, 0)), 60, seed);
            let ids: Vec<u32> = (0..3).map(|k| sim.spawn_emergency([30.0 + 90.0 * k as f32, 30.0], 60.0).expect("aparece")).collect();
            let mut goal = [0usize, 1, 2];
            let mut stopped = [0.0f32; 3];
            for (k, id) in ids.iter().enumerate() {
                assert!(sim.set_destination(*id, targets[goal[k]]));
            }
            for t in 0..6_000 {
                sim.step(1.0 / 64.0, &[]);
                let hits = sim.collisions();
                assert!(hits.is_empty(), "semilla {seed}, tick {t}: colisiones {hits:?}");
                for (k, id) in ids.iter().enumerate() {
                    let v = sim.vehicles[sim.index_of(*id).unwrap()];
                    if sim.to_destination(*id).is_some_and(|d| d < 4.0) && v.v < 0.05 {
                        stopped[k] = 0.0;
                        goal[k] = (goal[k] + 1) % targets.len();
                        assert!(sim.set_destination(*id, targets[goal[k]]));
                    } else if v.v < 0.05 {
                        stopped[k] += 1.0 / 64.0;
                        assert!(stopped[k] < 30.0, "semilla {seed}, prioritario {id}: bloqueado en el tick {t}");
                    } else {
                        stopped[k] = 0.0;
                    }
                }
            }
        }
    }

    /// Robustez: otras semillas y más densidad (90 vehículos), 5.000 *ticks* cada una.
    #[test]
    fn no_collisions_across_seeds_and_density() {
        for seed in [1, 2, 3, 4, 5, 6] {
            let mut sim = TrafficSim::new(LaneGraph::district(DistrictCoord::new(0, 0)), 90, seed);
            let mut dist = 0.0;
            for t in 0..5_000 {
                sim.step(1.0 / 64.0, &[]);
                let hits = sim.collisions();
                assert!(hits.is_empty(), "semilla {seed}, tick {t}: {hits:?}");
                dist += sim.vehicles.iter().map(|v| v.v / 64.0).sum::<f32>();
            }
            assert!(dist > 90.0 * 50.0, "semilla {seed}: recorrido total {dist} m");
        }
    }

    #[test]
    fn deterministic_with_same_seed_and_stops_for_obstacles() {
        let run = |obs: &[Obstacle]| {
            let mut sim = TrafficSim::new(LaneGraph::district(DistrictCoord::new(0, 0)), 30, 9);
            for _ in 0..2000 {
                sim.step(1.0 / 64.0, obs);
            }
            sim.vehicles.clone()
        };
        assert_eq!(run(&[]), run(&[]));
        // Un obstáculo delante de un vehículo: se detiene sin alcanzarlo.
        let g = LaneGraph::district(DistrictCoord::new(0, 0));
        let mut sim = TrafficSim::new(g, 1, 3);
        let v = sim.vehicles[0];
        let lane = sim.graph.lane(v.lane).clone();
        let target = (v.s + 25.0).min(lane.length - 1.0);
        let (p, _) = lane.pose_at(target);
        let obs = [Obstacle { pos: p, radius: 0.5, fixed: false }];
        for _ in 0..64 * 30 {
            sim.step(1.0 / 64.0, &obs);
        }
        let me = sim.vehicles[0];
        assert_eq!(me.lane, v.lane, "no pasa el obstáculo");
        assert!(me.s < target - 0.5 && me.v < 0.05, "detenido antes: s = {} (obstáculo en {target}), v = {}", me.s, me.v);
    }
    /// Los distritos con calles a mano de las ciudades instaladas.
    fn drawn() -> Vec<(String, Zone)> {
        use city_proto::city::{cities_dir, installed, City};
        let open = |id: String| City::load(&cities_dir().join(&id)).unwrap().zones.into_iter().filter(Zone::is_free).map(move |z| (id.clone(), z));
        let all: Vec<_> = installed().into_iter().flat_map(open).collect();
        assert!(!all.is_empty());
        all
    }

    /// El de la ciudad de ejemplo, que siempre está.
    fn example() -> LaneGraph {
        LaneGraph::of(&drawn().into_iter().find(|d| d.0 == "ejemplo").expect("falta ciudades/ejemplo").1)
    }

    #[test]
    fn drawn_streets_are_connected_right_hand_and_signalized() {
        for (city, zone) in drawn() {
            let (g, map) = (LaneGraph::of(&zone), zone.streets.as_ref().unwrap());
            assert!(g.lanes.iter().all(|l| !l.next_lanes.is_empty()), "{city}: todo carril tiene salida");
            for l in &g.lanes {
                let end = *l.waypoints.last().unwrap();
                for n in &l.next_lanes {
                    let s = g.lane(*n).waypoints[0];
                    assert!((end[0] - s[0]).abs() < 1e-3 && (end[1] - s[1]).abs() < 1e-3, "{city}: {:?} → {:?}", l.id, n);
                }
            }
            // Conectividad: desde cualquier carril se alcanza todo carril de tramo.
            let mut seen = vec![false; g.lanes.len()];
            let mut stack = vec![LaneId(0)];
            while let Some(id) = stack.pop() {
                if !seen[id.0 as usize] {
                    seen[id.0 as usize] = true;
                    stack.extend(g.lane(id).next_lanes.iter().copied());
                }
            }
            assert!(g.lanes.iter().filter(|l| l.kind == LaneKind::Road).all(|l| seen[l.id.0 as usize]), "{city}: todos los tramos alcanzables");
            for n in map.nodes.iter().filter(|n| n.lights) {
                let lit = g.intersections.iter().any(|i| i.signalized && (i.center[0] - n.at[0]).hypot(i.center[1] - n.at[1]) < 0.1);
                assert!(lit, "{city}: semáforo en {:?}", n.at);
            }
            // Conducción por la derecha: la marquesina queda a la derecha de su carril.
            assert_eq!(g.bus_stops.len(), map.bus_stops.len());
            for (stop, drawn) in g.bus_stops.iter().zip(&map.bus_stops) {
                let l = g.lane(stop.lane);
                let (p, d) = l.pose_at(stop.s);
                assert!((drawn.at[1] - p[1]) * d[0] - (drawn.at[0] - p[0]) * d[1] > 0.0, "{city}: parada de {:?} al otro lado", drawn.at);
                assert!(stop.s < l.length, "{city}: parada dentro del carril");
            }
        }
    }

    /// Tráfico y autobús de 12 m parando en las marquesinas: 24.000 ticks sin
    /// colisiones, sin atasco permanente y el autobús completa varias paradas.
    #[test]
    fn drawn_traffic_and_bus_flow_without_collisions() {
        // Con otras semillas el bus puede nacer encima de un coche.
        let runs: Vec<_> = drawn()
            .into_iter()
            .filter(|(_, z)| z.streets.as_ref().is_some_and(|m| !m.bus_stops.is_empty()))
            .flat_map(|(_, z)| [0, 1, 7, 9].map(|seed| (LaneGraph::of(&z), z.cars + 2, seed)))
            .map(|(graph, cars, seed)| std::thread::spawn(move || bus_run(graph, cars, seed)))
            .collect();
        for r in runs {
            r.join().unwrap();
        }
    }

    /// Fila de círculos de un coche de 4,5 m atravesado en `p` con rumbo `yaw`.
    fn wreck(p: [f32; 2], yaw: f32) -> [Obstacle; 3] {
        [-1.35f32, 0.0, 1.35].map(|k| Obstacle { pos: [p[0] + yaw.cos() * k, p[1] + yaw.sin() * k], radius: 0.9, fixed: true })
    }

    /// La trasera de un coche largo sigue la curva: al salir de ella no da un salto.
    #[test]
    fn a_long_car_does_not_jump_out_of_a_bend() {
        let mut sim = TrafficSim::new(example(), 1, 3);
        sim.resize(0, 7.4, 2.05);
        let mut last = sim.pose(&sim.vehicles[0]);
        for t in 0..20_000 {
            sim.step(1.0 / 64.0, &[]);
            let now = sim.pose(&sim.vehicles[0]);
            let moved = (now.0[0] - last.0[0]).hypot(now.0[1] - last.0[1]);
            let turned = (now.1[0] * last.1[0] + now.1[1] * last.1[1]).clamp(-1.0, 1.0).acos();
            assert!(moved < 0.6 && turned < 0.2, "tick {t}: salta {moved:.2} m y gira {turned:.2} rad");
            last = now;
        }
    }

    /// Con coches de todos los largos, del cuadriciclo al furgón de 7,5 m: ni se tocan ni se atascan.
    #[test]
    fn long_and_short_cars_share_the_street() {
        let sizes = [(7.4, 2.05), (2.3, 1.1), (6.1, 2.0), (4.0, 1.7), (5.9, 2.05), (4.4, 1.85)];
        let grid = [(LaneGraph::district(DistrictCoord::new(0, 0)), 36)];
        for (graph, cars) in grid.into_iter().chain(drawn().into_iter().map(|(_, z)| (LaneGraph::of(&z), z.cars))) {
            for seed in [1, 2, 3, 4, 6] {
                let mut sim = TrafficSim::new(graph.clone(), cars, seed);
                for id in 0..sim.vehicles.len() as u32 {
                    let (length, width) = sizes[id as usize % sizes.len()];
                    sim.resize(id, length, width);
                }
                let mut late = 0.0;
                for t in 0..12_000 {
                    sim.step(1.0 / 64.0, &[]);
                    let hits = sim.collisions();
                    assert!(hits.is_empty(), "semilla {seed}, tick {t}: colisiones {hits:?}");
                    if t >= 6_000 {
                        late += sim.vehicles.iter().map(|v| v.v).sum::<f32>() / 64.0 / cars as f32;
                    }
                }
                // Con todos iguales, unos 250 m de media en minuto y medio.
                assert!(late > 120.0, "semilla {seed}: atasco, {late:.0} m de media");
            }
        }
    }

    /// Camiones de hasta 11,2 m y patinetes a 22 km/h entre los coches, en la proporción del juego: nadie se
    /// toca y la calle no se para.
    #[test]
    fn trucks_and_scooters_share_the_street() {
        let trucks = [(11.2, 2.54), (6.3, 2.5), (9.2, 2.54), (5.2, 2.0)];
        for (_, zone) in drawn() {
            for seed in [1, 2, 3, 4, 6, 42] {
                let mut sim = TrafficSim::new(LaneGraph::of(&zone), zone.cars, seed);
                for id in 0..sim.vehicles.len() as u32 {
                    let (size, top) = match id % 10 {
                        3 => (trucks[(id / 10) as usize % trucks.len()], 12.0),
                        7 => ((1.1, 0.5), 6.2),
                        _ => ((4.3, 1.8), f32::INFINITY),
                    };
                    sim.resize(id, size.0, size.1);
                    sim.limit(id, top);
                }
                let mut late = 0.0;
                for t in 0..12_000 {
                    sim.step(1.0 / 64.0, &[]);
                    let hits = sim.collisions();
                    assert!(hits.is_empty(), "semilla {seed}, tick {t}: colisiones {hits:?}");
                    if t >= 6_000 {
                        late += sim.vehicles.iter().map(|v| v.v).sum::<f32>() / 64.0 / zone.cars as f32;
                    }
                }
                assert!(late > 100.0, "semilla {seed}: atasco, {late:.0} m de media");
            }
        }
    }

    /// Un coche quemado en un carril no corta la calle: el tráfico lo rodea,
    /// sin tocarlo ni chocar con los del carril de al lado.
    #[test]
    fn traffic_goes_around_a_wreck() {
        let runs: Vec<_> = [(0usize, 1u64), (1, 7), (2, 9), (3, 0), (4, 1), (5, 7)]
            .into_iter()
            .map(|(lane, seed)| std::thread::spawn(move || (lane, wreck_run(lane, seed))))
            .collect();
        for r in runs {
            let (lane, passed) = r.join().unwrap();
            println!("carril {lane}: pasan {passed}");
            assert!(passed >= 3, "carril {lane}: solo pasan {passed}");
        }
    }

    fn wreck_run(lane: usize, seed: u64) -> usize {
        let mut sim = TrafficSim::new(example(), 18, seed);
        let l = sim.graph.lane(LaneId(lane as u32));
        let (at, len) = (l.length * 0.5, l.length);
        let (p, d) = l.pose_at(at);
        let obs = wreck(p, d[1].atan2(d[0]) + 0.25);
        // Nadie empieza encima del coche quemado.
        sim.vehicles.retain(|v| v.lane.0 as usize != lane || (v.s - at).abs() > 12.0);
        let mut before = std::collections::BTreeSet::new();
        let mut passed = std::collections::BTreeSet::new();
        for t in 0..16_000 {
            sim.step(1.0 / 64.0, &obs);
            let hits = sim.collisions();
            assert!(hits.is_empty(), "carril {lane}, tick {t}: chocan {hits:?}");
            for v in &sim.vehicles {
                if v.lane.0 as usize == lane {
                    if v.s < at - 4.0 {
                        before.insert(v.id);
                    } else if v.s - v.length > at + 3.0 && v.s < len && before.remove(&v.id) {
                        passed.insert((v.id, t));
                    }
                }
                for c in sim.footprint(v) {
                    for o in &obs {
                        let gap = (c[0] - o.pos[0]).hypot(c[1] - o.pos[1]) - o.radius - v.width / 2.0;
                        assert!(gap > -0.1, "carril {lane}, tick {t}: {} toca el coche quemado ({gap:.2} m)", v.id);
                    }
                }
            }
        }
        passed.len()
    }

    /// Una patrulla aparcada en mitad de la calle no deja a las demás detrás.
    #[test]
    fn traffic_goes_around_a_parked_patrol() {
        let mut sim = TrafficSim::new(example(), 16, 7);
        let near = [340.0, 138.5];
        let id = sim.spawn_emergency(near, 40.0).unwrap();
        assert!(sim.set_destination(id, near));
        let mut parked_at = None;
        let mut passed = std::collections::BTreeSet::new();
        for t in 0..16_000 {
            sim.step(1.0 / 64.0, &[]);
            assert!(sim.collisions().is_empty(), "tick {t}: {:?}", sim.collisions());
            let me = sim.vehicles[sim.index_of(id).unwrap()];
            if parked_at.is_none() && me.v < 0.05 && sim.to_destination(id).is_some_and(|d| d < 4.0) {
                sim.park(id);
                parked_at = Some(t);
            }
            if parked_at.is_some() {
                passed.extend(sim.vehicles.iter().filter(|v| v.lane == me.lane && v.s - v.length > me.s + 1.0 && v.lateral.abs() > 0.5).map(|v| v.id));
            }
        }
        assert!(parked_at.is_some() && passed.len() >= 3, "aparca {parked_at:?}, la rodean {passed:?}");
    }

    /// El camino de una patrulla es seguido, va por la calzada, llega, y dar la
    /// vuelta sale más largo que seguir de frente.
    #[test]
    fn road_routes_are_continuous_and_arrive() {
        for graph in drawn().iter().map(|(_, z)| LaneGraph::of(z)).chain([LaneGraph::district(DistrictCoord::new(0, 0))]) {
            let sim = TrafficSim::new(graph, 0, 1);
            let roads: Vec<&Lane> = sim.graph.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.length > 20.0).collect();
            for (i, from) in roads.iter().enumerate().step_by(5) {
                let to = roads[(i * 7 + 3) % roads.len()];
                let (a, dir) = from.pose_at(from.length * 0.4);
                let b = to.pose_at(to.length * 0.6).0;
                let path = sim.road_route(a, dir, b, 5000.0).expect("hay camino");
                let end = path.last().copied().unwrap_or(a);
                assert!((end[0] - b[0]).hypot(end[1] - b[1]) < GOAL_NEAR_M, "llega a {b:?}: {end:?}");
                let mut before = a;
                for p in &path {
                    assert!((p[0] - before[0]).hypot(p[1] - before[1]) < 12.0, "salto de {before:?} a {p:?}");
                    before = *p;
                }
                let short = sim.road_route(a, dir, b, 40.0).unwrap();
                assert!(short.len() as f32 * ROUTE_STEP_M <= 44.0, "se corta a los 40 m");
            }
        }
    }
    /// Se puede acabar en el carril de al lado: nueve metros y el último paso.
    const GOAL_NEAR_M: f32 = 14.0;

    #[test]
    fn stuck_vehicles_can_be_moved_away() {
        let mut sim = TrafficSim::new(example(), 10, 3);
        let id = sim.vehicles[0].id;
        assert!(sim.relocate(id, [340.0, 138.0], 60.0));
        let p = sim.pose(&sim.vehicles[0]).0;
        assert!((p[0] - 340.0).hypot(p[1] - 138.0) > 55.0);
        assert!(sim.collisions().is_empty());
    }

    fn bus_run(g: LaneGraph, cars: usize, seed: u64) {
        let stops = g.bus_stops.clone();
        let mut sim = TrafficSim::new(g, cars, seed);
        let bus = sim.add_vehicle(stops[0].lane, 15.0, 12.0, 2.55, 8.0);
        let mut next_stop = 0usize;
        assert!(sim.set_destination_lane(bus, stops[0].lane, stops[0].s));
        let dt = 1.0 / 64.0;
        let (mut arrivals, mut moved_late, mut on_crossing) = (0, 0.0f32, 0usize);
        for t in 0..24_000 {
            sim.step(dt, &[]);
            for v in sim.vehicles.iter().filter(|v| v.length < 6.0) {
                let zones = &sim.graph.lane(v.lane).keep_clear;
                if v.v < 0.05 && zones.iter().any(|z| v.s > z[0] + 1.6 && v.s - v.length < z[1]) {
                    on_crossing += 1;
                }
            }
            let hits = sim.collisions();
            assert!(hits.is_empty(), "semilla {seed}, tick {t}: colisiones {hits:?} poses {:?}", hits.iter().map(|(a, b)| {
                let pa = sim.pose(&sim.vehicles[sim.index_of(*a).unwrap()]);
                let pb = sim.pose(&sim.vehicles[sim.index_of(*b).unwrap()]);
                (pa, pb, sim.vehicles[sim.index_of(*a).unwrap()].lane, sim.vehicles[sim.index_of(*b).unwrap()].lane)
            }).collect::<Vec<_>>());
            if t >= 23_000 {
                moved_late += sim.vehicles.iter().map(|v| v.v * dt).sum::<f32>();
            }
            let v = sim.vehicles[sim.index_of(bus).unwrap()];
            if sim.to_destination(bus).is_some_and(|d| d < 2.6) && v.v < 0.05 {
                arrivals += 1;
                next_stop = (next_stop + 1) % stops.len();
                assert!(sim.set_destination_lane(bus, stops[next_stop].lane, stops[next_stop].s), "ruta a parada {next_stop}");
            }
        }
        println!("semilla {seed}: paradas del bus: {arrivals}; recorrido últimos 1000 ticks: {moved_late:.0} m");
        println!("coche·tick parado sobre un paso: {on_crossing}");
        assert!(on_crossing < 2_500, "los coches dejan libres los pasos: {on_crossing}");
        assert!(arrivals >= 4, "el bus para en marquesinas: {arrivals}");
        assert!(moved_late > 11.0 * cars as f32, "sin atasco permanente: {moved_late} m");
    }
}
