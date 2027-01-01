//! Tráfico (documento 03 §7): grafo dirigido de carriles generado desde la rejilla de viales y
//! simulación determinista de vehículos con detección de obstáculos y semáforos.
//!
//! - **Carriles:** uno por sentido en cada tramo de vial, a 2,5 m del eje, conducción por la
//!   derecha; conectores en los cruces (recto, giro a derecha e izquierda) y de cambio de sentido
//!   en los fondos de saco del borde del distrito.
//! - **Un solo sentido y carriles distintos por sentido:** donde se cruzan esas calles, los giros los
//!   reparte [`turns`]; los demás cruces siguen como siempre.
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
//! - **Glorietas** (RD 1428/2003, art. 57.1.c: pasa antes quien ya va por la vía circular): un anillo
//!   de un carril con una salida y una entrada por brazo. Quien llega espera en la línea hasta tener
//!   hueco, y dentro cada uno guarda la distancia con quien se incorpora por delante de él.
//! - **Puentes:** un carril que entra por un extremo del tablero va por encima, y el que lo cruza de lado,
//!   por debajo ([`LaneGraph::runs`]). Desde ahí es como en un paso inferior.
//! - **Pasos inferiores:** los carriles de una calle `below` van por debajo del suelo donde hay techo;
//!   lo que está encima no les estorba, ni al revés ([`TrafficSim::above`], [`TrafficSim::under`]).
//! - **Determinismo:** paso fijo, orden de vehículos fijo, ChaCha8 con semilla; solo +, −, ×, ÷ y √.

mod municipal;

use city_proto::bridge::{Gate, Run, Span};
use city_proto::city::{City, StreetMap, Zone};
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
    /// Único carril por el que se llega a este, si solo hay uno: por él va aún la trasera de
    /// quien acaba de entrar.
    prev: Option<LaneId>,
    /// Tramos (s inicial y final) donde no se para una cola: pasos de peatones.
    pub keep_clear: Vec<[f32; 2]>,
    /// Cuánto puede salirse del eje un coche para rodear algo, a izquierda y a
    /// derecha (m), sin pisar bordillo ni mediana.
    pub room: [f32; 2],
    /// Va por un paso inferior: donde lo hay, por debajo del suelo.
    pub below: bool,
    /// Tramos (s inicial y final) que van bajo techo: en un paso inferior o por debajo de un puente.
    pub roof: Vec<[f32; 2]>,
    /// Tramos que van por encima de otra altura: sobre un paso inferior o por un puente.
    pub over: Vec<[f32; 2]>,
    /// Trozo del anillo de una glorieta: por dónde sigue el anillo.
    pub ring: Option<LaneId>,
    /// Llega a una glorieta: trozo del anillo al que se entra. Quien ya va por él pasa antes.
    pub gives_way: Option<LaneId>,
    /// Llega a un cruce sin semáforo en el que hay trayectos que se cortan.
    unmarked: bool,
    /// De una calle de un solo sentido.
    pub one_way: bool,
    /// De una calle de un solo sentido o con otros carriles en el contrario: lleva flechas en el suelo.
    pub arrows: bool,
    /// Por un cruce de [`turns`]: se aparta también de quien solo le roza.
    wary: bool,
    /// Tiene sitio para que un prioritario adelante a quien se aparta sin rozar el carril de al lado.
    passable: bool,
}

impl Lane {
    fn new(id: u32, kind: LaneKind, waypoints: Vec<[f32; 2]>, speed_limit: f32) -> Self {
        let mut cum = vec![0.0];
        for w in waypoints.windows(2) {
            let d = ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt();
            cum.push(cum.last().unwrap() + d);
        }
        let length = *cum.last().unwrap();
        Self { id: LaneId(id), kind, waypoints, cum, length, next_lanes: Vec::new(), speed_limit, signal: None, from: None, prev: None, keep_clear: Vec::new(), room: if kind == LaneKind::Road { [6.4, 1.4] } else { [3.0, 1.4] }, below: false, roof: Vec::new(), over: Vec::new(), ring: None, gives_way: None, unmarked: false, one_way: false, arrows: false, wary: false, passable: true }
    }

    /// Como [`Self::nearest`], para algo que está bajo el suelo (`under`) o encima de él: lo que queda
    /// al otro lado del techo cuenta como muy lejos.
    pub fn nearest_from(&self, p: [f32; 2], under: bool) -> (f32, f32) {
        const OTHER_LEVEL_M: f32 = 1000.0;
        let (s, d) = self.nearest(p);
        (s, if self.is_roofed(s) == under { d } else { d + OTHER_LEVEL_M })
    }

    /// ¿Va bajo techo a `s` metros del principio?
    pub fn is_roofed(&self, s: f32) -> bool {
        self.roof.iter().any(|[a, b]| (*a..=*b).contains(&s))
    }

    /// ¿Es de la altura de abajo quien va por aquí y está en `p`, aunque se haya apartado del eje?
    pub fn is_lower(&self, p: [f32; 2]) -> bool {
        /// Al sesgo, un coche apartado llega al borde del puente antes o después que su carril.
        const ASIDE_M: f32 = 8.0;
        self.below || (!self.roof.is_empty() && {
            let s = self.nearest(p).0;
            self.roof.iter().any(|[a, b]| (a - ASIDE_M..=b + ASIDE_M).contains(&s))
        })
    }

    /// ¿Va en algún sitio por la altura de abajo?
    pub fn goes_under(&self) -> bool {
        self.below || !self.roof.is_empty()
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

/// Un trozo por el que dos carriles se pisan: del que lo lleva, de `mine[0]` a `mine[1]` metros; de `other`, `theirs`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lap {
    pub other: LaneId,
    pub mine: [f32; 2],
    pub theirs: [f32; 2],
    /// Para qué parejas vale: 0, dos coches corrientes; si no, las que hasta [`WIDTHS_M`] piden más sitio.
    pub width: u8,
}

/// Lo que piden entre los ejes dos vehículos para no tocarse (m), cuando es más que dos coches corrientes ([`PLAIN_M`]):
/// de un coche con un furgón a dos camiones. Cada tamaño de pareja tiene sus trozos: con los de un camión, dos furgones se
/// esperarían donde caben.
const WIDTHS_M: [f32; 5] = [1.95, 2.05, 2.2, 2.35, 2.55];
const PLAIN_M: f32 = 1.9;

impl Lap {
    /// Si este trozo es el que cuenta entre dos vehículos de esas anchuras.
    fn matters(&self, a: f32, b: f32) -> bool {
        let need = (a + b) / 2.0;
        let class = if need <= PLAIN_M { 0 } else { 1 + WIDTHS_M.iter().position(|w| need <= *w).unwrap_or(WIDTHS_M.len() - 1) };
        usize::from(self.width) == class
    }
}

/// Grafo de carriles del distrito.
#[derive(Debug, Clone, Default)]
pub struct LaneGraph {
    pub lanes: Vec<Lane>,
    pub intersections: Vec<Intersection>,
    /// Conectores cuyos recorridos se cruzan dentro del mismo cruce: no pueden
    /// ocuparse a la vez (p. ej. giro a la izquierda desde el carril exterior
    /// frente al recto del interior, con el mismo acceso en verde).
    pub conflicts: Vec<Vec<LaneId>>,
    /// De cada carril, los trozos por los que pisa a otro que no es de su cruce, ni el siguiente, ni el anterior: dos cruces
    /// tan juntos que el giro de uno pasa por encima de la calle corta que los une.
    pub laps: Vec<Vec<Lap>>,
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

/// Carriles que llegan a un nudo o salen de él, con su sitio desde el centro de la calle (0, el de dentro).
type Ends = Vec<(usize, LaneId)>;

/// Final de calle que sigue en otro distrito.
struct OpenEnd {
    node: usize,
    intersection: u16,
    incoming: Ends,
    outgoing: Ends,
}

/// Punta de un carril en un nudo.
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

impl LaneGraph {
    /// Red de tráfico de una ciudad: la de un distrito, o la de varios unidos por sus enlaces
    /// ([`City::networks`]). Los carriles van en el orden de los distritos.
    pub fn network(city: &City, network: usize) -> Self {
        let mut out = Self { lanes: Vec::new(), intersections: Vec::new(), conflicts: Vec::new(), laps: Vec::new(), bus_stops: Vec::new() };
        let mut open: std::collections::BTreeMap<(usize, usize), OpenEnd> = Default::default();
        // Cada enlace, como distrito y nudo de sus dos puntas.
        let links: Vec<[(usize, usize); 2]> = city
            .file
            .links
            .iter()
            .filter_map(|l| {
                let end = |e: &city_proto::city::LinkEnd| {
                    let zone = city.zones.iter().position(|z| [z.coord.x, z.coord.z] == e.district)?;
                    Some((zone, city.zones[zone].streets.as_ref()?.node(&e.node)?))
                };
                Some([end(&l.from)?, end(&l.to)?])
            })
            .collect();
        // Finales de calle que siguen en el resto del municipio.
        let exits: Vec<(usize, usize)> = city
            .extent
            .iter()
            .flat_map(|e| &e.exits)
            .filter_map(|e| {
                let zone = city.zones.iter().position(|z| [z.coord.x, z.coord.z] == e.district)?;
                Some((zone, city.zones[zone].streets.as_ref()?.node(&e.node)?))
            })
            .collect();
        for &zone in &city.networks[network] {
            let mut nodes: Vec<usize> = links.iter().flatten().filter(|(z, _)| *z == zone).map(|(_, n)| *n).collect();
            nodes.extend(exits.iter().filter(|(z, _)| *z == zone).map(|(_, n)| *n));
            let (part, ends) = match &city.zones[zone].streets {
                Some(map) => Self::build(map, &nodes),
                None => (Self::district(city.zones[zone].coord), Vec::new()),
            };
            let (dl, dx) = (out.lanes.len() as u32, out.intersections.len() as u16);
            let moved = |id: LaneId| LaneId(id.0 + dl);
            out.lanes.extend(part.lanes.into_iter().map(|mut l| {
                l.id = moved(l.id);
                if let LaneKind::Connector { intersection } = &mut l.kind {
                    *intersection += dx;
                }
                l.next_lanes.iter_mut().for_each(|n| *n = moved(*n));
                l.signal = l.signal.map(|(ix, ap)| (ix + dx, ap));
                (l.from, l.ring, l.gives_way) = (l.from.map(moved), l.ring.map(moved), l.gives_way.map(moved));
                l
            }));
            out.intersections.extend(part.intersections.into_iter().map(|mut i| {
                i.approaches.iter_mut().for_each(|a| *a = moved(*a));
                i
            }));
            out.bus_stops.extend(part.bus_stops.into_iter().map(|s| BusStop { lane: moved(s.lane), ..s }));
            for e in ends {
                let shift = |v: Ends| v.into_iter().map(|(k, l)| (k, moved(l))).collect();
                open.insert((zone, e.node), OpenEnd { node: e.node, intersection: e.intersection + dx, incoming: shift(e.incoming), outgoing: shift(e.outgoing) });
            }
        }
        for [a, b] in links {
            let (Some(a), Some(b)) = (open.get(&a), open.get(&b)) else { continue };
            for (from, to) in [(a, b), (b, a)] {
                for (k, lane_in) in &from.incoming {
                    let Some((_, lane_out)) = to.outgoing.iter().find(|(o, _)| o == k) else { continue };
                    let (lin, lout) = (out.lane(*lane_in), out.lane(*lane_out));
                    let pts = vec![*lin.waypoints.last().unwrap(), lout.waypoints[0]];
                    let mut lane = Lane::new(out.lanes.len() as u32, LaneKind::Connector { intersection: from.intersection }, pts, lin.speed_limit);
                    (lane.next_lanes, lane.from, lane.below, lane.room) = (vec![*lane_out], Some(*lane_in), lin.below && lout.below, lin.room);
                    let id = lane.id;
                    out.lanes.push(lane);
                    out.lanes[lane_in.0 as usize].next_lanes.push(id);
                }
            }
        }
        if let Some(t) = city.territory.as_ref().filter(|_| network == 0) {
            municipal::join(&mut out, &t.roads, exits.iter().filter_map(|e| open.remove(e)).collect());
        }
        out.free_inner_lanes();
        out.level(city);
        out.settle();
        out
    }

    /// Si, puesto en `s` de `lane`, un vehículo de `length` metros cae en un trozo que pisa a otro carril y en ese ya hay alguien.
    fn taken(&self, lane: LaneId, s: f32, length: f32, others: &[Vehicle]) -> bool {
        /// Lo que se deja libre delante de cada uno (m).
        const AHEAD_M: f32 = 3.0;
        let on = |span: [f32; 2], front: f32, long: f32| front + AHEAD_M > span[0] && front - long < span[1];
        self.laps[lane.0 as usize].iter().filter(|l| on(l.mine, s, length)).any(|l| others.iter().any(|v| v.lane == l.other && on(l.theirs, v.s, v.length)))
    }

    /// Con todos los carriles ya puestos, de dónde viene cada uno y quién estorba a quién.
    fn settle(&mut self) {
        link_back(&mut self.lanes);
        self.conflicts = compute_conflicts(&mut self.lanes);
        self.laps = laps(&self.lanes, &self.conflicts);
    }

    /// Apunta por qué altura va cada carril donde hay dos: en los pasos inferiores, según su calle; en los
    /// puentes, según por dónde entra.
    fn level(&mut self, city: &City) {
        for l in &mut self.lanes {
            // En el territorio son decenas de miles y sus puentes ya dicen qué carriles van por debajo.
            if !l.below && city.in_territory(l.waypoints[0][0], l.waypoints[0][1]) {
                continue;
            }
            let roofed = |s: &f32| {
                let p = l.pose_at(*s).0;
                city.dip(p[0], p[1]).is_some_and(|d| d.ceiling.is_some())
            };
            let mut covered = (0..=l.length.ceil() as i32).map(|s| s as f32).filter(roofed);
            let found = covered.next().map(|first| [first, covered.next_back().unwrap_or(first)]);
            if l.below { &mut l.roof } else { &mut l.over }.extend(found);
        }
        for span in &city.spans {
            for (k, runs) in self.runs(span).into_iter().enumerate() {
                for (run, under) in runs {
                    // Por debajo solo hay sitio en lo que no es rampa.
                    let lane = &self.lanes[k];
                    let open = |s: &f32| {
                        let p = lane.pose_at(*s).0;
                        span.deck(p[0], p[1]).is_some_and(|d| d.underside.is_some())
                    };
                    let steps = (((run.span[1] - run.span[0]) / 0.5).ceil() as usize).max(1);
                    let mut inside = (0..=steps).map(|i| run.span[0] + (run.span[1] - run.span[0]) * i as f32 / steps as f32).filter(open);
                    let Some(first) = inside.next() else { continue };
                    // Un pelo más, por el redondeo de los bordes.
                    let part = [first - 0.05, inside.next_back().unwrap_or(first) + 0.05];
                    if under { &mut self.lanes[k].roof } else { &mut self.lanes[k].over }.push(part);
                }
            }
        }
    }

    /// Trozos de cada carril que caen en la planta de un puente, y si van por debajo. Los que empiezan y
    /// acaban dentro (un cruce debajo del tablero, o el medio de un puente largo) van por donde los
    /// carriles que los unen.
    pub fn runs(&self, span: &Span) -> Vec<Vec<(Run, bool)>> {
        let runs: Vec<Vec<Run>> = self.lanes.iter().map(|l| span.runs(&l.waypoints)).collect();
        let mut known: Vec<Vec<Option<bool>>> = runs.iter().map(|r| r.iter().map(Run::is_under).collect()).collect();
        loop {
            let mut found = false;
            for (k, lane) in self.lanes.iter().enumerate() {
                for next in lane.next_lanes.iter().map(|n| n.0 as usize) {
                    // El final de uno es el principio del otro.
                    let (Some(a), Some(b)) = (runs[k].last(), runs[next].first()) else { continue };
                    if a.gates[1] != Gate::Inside || b.gates[0] != Gate::Inside {
                        continue;
                    }
                    let (last, side) = (runs[k].len() - 1, known[k][runs[k].len() - 1].or(known[next][0]));
                    for (lane, run) in [(k, last), (next, 0)] {
                        if known[lane][run].is_none() && side.is_some() {
                            known[lane][run] = side;
                            found = true;
                        }
                    }
                }
            }
            if !found {
                break;
            }
        }
        runs.into_iter().zip(known).map(|(r, k)| r.into_iter().zip(k).map(|(r, k)| (r, k.unwrap_or(false))).collect()).collect()
    }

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
        link_back(&mut lanes);
        let conflicts = compute_conflicts(&mut lanes);
        let laps = laps(&lanes, &conflicts);
        Self { lanes, intersections, conflicts, laps, bus_stops: Vec::new() }
    }

    /// Red de un distrito: en cuadrícula o con sus calles a mano.
    pub fn of(zone: &Zone) -> Self {
        match &zone.streets {
            Some(map) => Self::build(map, &zone.open).0,
            None => Self::district(zone.coord),
        }
    }

    /// Red de un distrito con calles dibujadas a mano (`ciudades/<id>/streets/`). La calzada y
    /// las marcas de `city_render::plaza::streets` salen también de aquí. Disciplina de carril
    /// donde hay varios por sentido: el exterior sigue recto o gira a la derecha (a la izquierda
    /// solo donde acaba la calle, para el bus); el interior, recto o a la izquierda; los de en medio, recto. En un final
    /// de calle cada carril da la vuelta por el suyo.
    pub fn from_streets(map: &StreetMap) -> Self {
        let mut out = Self::build(map, &[]).0;
        if out.free_inner_lanes() {
            out.settle();
        }
        out
    }

    /// Siguiendo por carriles encerrados (`shut`) desde `start` se llega a `goal`: dan la vuelta.
    fn comes_round(&self, start: LaneId, goal: LaneId, shut: &[bool]) -> bool {
        let (mut seen, mut stack) = (std::collections::BTreeSet::new(), vec![start]);
        while let Some(k) = stack.pop() {
            if k == goal {
                return true;
            }
            let l = self.lane(k);
            if (l.kind != LaneKind::Road || shut[k.0 as usize]) && seen.insert(k) {
                stack.extend(&l.next_lanes);
            }
        }
        false
    }

    /// En una rotonda hecha con calles de un sentido se sale por el carril de fuera, y desde los de dentro se darían
    /// vueltas para siempre. A los carriles de los que no se vuelve al resto de la red se les deja pasar, en cada nudo,
    /// al de su derecha. Donde de todos se vuelve no cambia nada. `true` si ha puesto alguno.
    fn free_inner_lanes(&mut self) -> bool {
        /// Metros de nudo que hacen falta para apartarse un carril, y lo que separa a dos carriles seguidos.
        const SHIFT_M: f32 = 7.0;
        const BESIDE_M: std::ops::RangeInclusive<f32> = 2.0..=4.6;
        let before = self.lanes.len();
        // Con tres carriles, el de más adentro sale cuando el de en medio ya ha salido.
        for _ in 0..4 {
            let mut shut = vec![false; self.lanes.len()];
            self.cut_off().iter().filter(|c| !c.2).for_each(|c| shut[c.0.0 as usize] = true);
            if !shut.contains(&true) {
                break;
            }
            let starts: Vec<usize> = (0..self.lanes.len()).filter(|k| self.lanes[*k].kind == LaneKind::Road && !shut[*k]).collect();
            let mut found = Vec::new();
            for turn in &self.lanes {
                let (LaneKind::Connector { .. }, Some(from), Some(to)) = (turn.kind, turn.from, turn.next_lanes.first()) else { continue };
                if !shut[from.0 as usize] || !shut[to.0 as usize] || !self.comes_round(*to, from, &shut) {
                    continue;
                }
                let ((p, d), (q, e)) = (self.lane(from).pose_at(f32::INFINITY), self.lane(*to).pose_at(0.0));
                if d[0] * e[0] + d[1] * e[1] < 0.6 {
                    continue;
                }
                let beside = starts.iter().copied().find(|k| {
                    let (o, h) = self.lanes[*k].pose_at(0.0);
                    let (dx, dz) = (o[0] - q[0], o[1] - q[1]);
                    h[0] * e[0] + h[1] * e[1] > 0.95 && BESIDE_M.contains(&(dz * e[0] - dx * e[1])) && (dx * e[0] + dz * e[1]).abs() < 1.5
                });
                let Some(beside) = beside else { continue };
                let (o, h) = self.lanes[beside].pose_at(0.0);
                let known = self.lane(from).next_lanes.iter().any(|n| self.lane(*n).next_lanes.first() == Some(&LaneId(beside as u32)));
                if !known && (o[0] - p[0]).hypot(o[1] - p[1]) >= SHIFT_M {
                    let mut lane = Lane::new(0, turn.kind, corner((p, d), (o, h)), turn.speed_limit.min(TURN_LIMIT_MS));
                    (lane.next_lanes, lane.from, lane.wary) = (vec![LaneId(beside as u32)], Some(from), true);
                    lane.below = turn.below && self.lanes[beside].below;
                    found.push(lane);
                }
            }
            if found.is_empty() {
                break;
            }
            for mut lane in found {
                lane.id = LaneId(self.lanes.len() as u32);
                let from = lane.from.unwrap().0 as usize;
                self.lanes[from].next_lanes.push(lane.id);
                self.lanes.push(lane);
            }
        }
        self.lanes.len() > before
    }

    /// `open`: nudos donde la calle sigue en otro distrito. De ahí no se da la vuelta, y se devuelven
    /// sus carriles para unirlos ([`Self::network`]).
    fn build(map: &StreetMap, open: &[usize]) -> (Self, Vec<OpenEnd>) {
        // Nodos: (posición, semaforizado).
        let nodes: Vec<([f32; 2], bool)> = map.nodes.iter().map(|n| (n.at, n.lights)).collect();
        // Calles: nodos en orden con el recorte del carril ante cada nodo (m),
        // distancias de los carriles al eje por sentido y límite (m/s).
        struct Street<'a> {
            nodes: Vec<(usize, f32)>,
            /// En el sentido de la lista de nodos y en el contrario.
            offsets: [&'a [f32]; 2],
            room: [&'a [[f32; 2]]; 2],
            even: bool,
            one_way: bool,
            speed: f32,
            below: bool,
            /// Pasos de la avenida, si va por esta calle: x del centro y media anchura.
            crossings: Option<(&'a [f32], f32)>,
        }
        let streets: Vec<Street> = map
            .streets
            .iter()
            .map(|s| Street {
                nodes: s.through.iter().zip(&s.stop_before).filter_map(|(id, trim)| Some((map.node(id)?, *trim))).collect(),
                offsets: [s.lanes_of(false), s.lanes_of(true)],
                room: [&s.room, if s.lanes_back.is_empty() { &s.room } else { &s.room_back }],
                even: s.is_even(),
                one_way: s.one_way,
                speed: s.speed,
                below: s.below,
                crossings: map.avenue.as_ref().filter(|a| a.street == s.name).map(|a| (a.crossings.as_slice(), a.crossing_half)),
            })
            .collect();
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
                    for (k, &off) in st.offsets[dir].iter().enumerate() {
                        let p0 = [pf[0] + h[0] * trim_from + right[0] * off, pf[1] + h[1] * trim_from + right[1] * off];
                        let p1 = [pt[0] - h[0] * trim_to + right[0] * off, pt[1] - h[1] * trim_to + right[1] * off];
                        let id = lanes.len();
                        let mut lane = Lane::new(id as u32, LaneKind::Road, vec![p0, p1], st.speed);
                        // Con un carril por sentido se puede invadir el contrario para rodear algo.
                        // En una calle de un sentido, hasta los otros carriles; si son distintos en cada
                        // uno, como mucho hasta el último de los contrarios.
                        let left = match (st.offsets[dir].first(), st.offsets[1 - dir].last()) {
                            _ if st.even => off + 2.9,
                            (_, Some(far)) => off + far.min(2.1) + 0.8,
                            (first, None) => off - first.unwrap_or(&off) + 0.8,
                        };
                        let right = if st.one_way { st.offsets[dir].last().unwrap_or(&off) - off + 0.8 } else { 0.8 };
                        lane.room = st.room[dir].get(k).copied().unwrap_or([left, right]);
                        (lane.one_way, lane.arrows) = (st.one_way, !st.even);
                        if !st.even {
                            // Solo el de fuera, si a su izquierda queda bastante hasta el siguiente.
                            let beside = if k > 0 { off - st.offsets[dir][k - 1] } else { st.offsets[1 - dir].first().map_or(f32::INFINITY, |o| off + o) };
                            lane.passable = k + 1 == st.offsets[dir].len() && beside >= PASS_ROOM_M;
                        }
                        lane.below = st.below;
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
        let mut ends = Vec::new();
        for (node, &(pos, signalized)) in nodes.iter().enumerate() {
            // De un nudo de enlace puede salir una calle de un sentido sin que llegue ninguna.
            if incoming[node].is_empty() && (outgoing[node].is_empty() || !open.contains(&node)) {
                continue;
            }
            let ix = intersections.len() as u16;
            if map.nodes[node].arm_of.is_some() {
                // Lo recoge su glorieta.
                continue;
            }
            if open.contains(&node) {
                intersections.push(Intersection { center: pos, approaches: Vec::new(), signalized: false });
                let list = |v: &[End]| v.iter().map(|e| (e.k, LaneId(e.lane as u32))).collect();
                ends.push(OpenEnd { node, intersection: ix, incoming: list(&incoming[node]), outgoing: list(&outgoing[node]) });
                continue;
            }
            if let Some(radius) = map.nodes[node].roundabout {
                intersections.push(Intersection { center: pos, approaches: Vec::new(), signalized: false });
                // Un brazo por calle y lado: los carriles que llegan por él y los que salen.
                let mut arms: std::collections::BTreeMap<(usize, usize), (Vec<usize>, Vec<usize>)> = Default::default();
                let beside = map.nodes.iter().enumerate().filter(|(_, n)| n.arm_of.as_ref() == Some(&map.nodes[node].id)).map(|(i, _)| i);
                for n in std::iter::once(node).chain(beside) {
                    incoming[n].iter().for_each(|e| arms.entry((e.street, e.dir)).or_default().0.push(e.lane));
                    outgoing[n].iter().for_each(|e| arms.entry((e.street, 1 - e.dir)).or_default().1.push(e.lane));
                }
                let (first, mixed) = (lanes.len(), arms.keys().any(|(street, _)| !streets[*street].even));
                add_ring(&mut lanes, ix, pos, radius, arms.into_values().collect());
                lanes[first..].iter_mut().for_each(|l| l.wary = mixed);
                continue;
            }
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
            // Con alguna calle de un sentido o de carriles distintos, los giros los reparte `turns`.
            let mixed = incoming[node].iter().chain(&outgoing[node]).any(|e| !streets[e.street].even);
            let chosen = if mixed { turns(&incoming[node], &outgoing[node], signalized, map.nodes[node].turn_back, &lanes) } else { Vec::new() };
            // Conectores del nodo.
            for e_in in &incoming[node] {
                let multi = streets[e_in.street].offsets[e_in.dir].len() > 1;
                let curb_in = e_in.k + 1 == streets[e_in.street].offsets[e_in.dir].len();
                for e_out in &outgoing[node] {
                    let same_street = e_in.street == e_out.street;
                    let straight = same_street && e_in.dir == e_out.dir;
                    let uturn = if same_street { e_in.dir != e_out.dir } else { mixed && backwards(e_in, e_out) };
                    // Cruz 2D: >0 giro a la derecha (x este, z sur), <0 a la izquierda.
                    let cross = e_in.heading[0] * e_out.heading[1] - e_in.heading[1] * e_out.heading[0];
                    let allowed = if mixed {
                        chosen.contains(&(e_in.lane, e_out.lane))
                    } else if straight {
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
                        e_in.terminal && e_in.k == e_out.k && (only || (signalized && (e_in.k == 0 || map.nodes[node].turn_back)))
                    } else if multi && curb_in {
                        // Exterior: derecha (al carril exterior saliente) o, en
                        // extremo de avenida, izquierda (al interior saliente),
                        // si no puede dar la vuelta por el suyo.
                        (cross > 0.1 && e_out.k + 1 == streets[e_out.street].offsets[e_out.dir].len())
                            || (cross < -0.1 && e_in.terminal && !map.nodes[node].turn_back && e_out.k == 0)
                    } else if multi {
                        // Interior: izquierda al interior saliente. Los de en medio, solo recto.
                        cross < -0.1 && e_in.k == 0 && e_out.k == 0
                    } else if cross > 0.1 {
                        e_out.k + 1 == streets[e_out.street].offsets[e_out.dir].len()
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
                    } else if mixed && !(straight && e_in.k == e_out.k) {
                        let (p, q) = ((p0, e_in.heading), (p1, e_out.heading));
                        let ahead = e_in.heading[0] * e_out.heading[0] + e_in.heading[1] * e_out.heading[1] > AHEAD;
                        (LaneKind::Connector { intersection: ix }, if ahead { 10.0 } else { TURN_LIMIT_MS }, corner(p, q))
                    } else if straight && cross.abs() < BEND {
                        (LaneKind::Connector { intersection: ix }, 10.0, vec![p0, p1])
                    } else {
                        // Bézier con control en el corte de las rectas de entrada/salida.
                        let (d, e) = (e_in.heading, e_out.heading);
                        let den = d[0] * e[1] - d[1] * e[0];
                        let (dx, dz) = (p1[0] - p0[0], p1[1] - p0[1]);
                        // Metros hasta el corte desde cada punta. Si cae detrás de una de las dos (casi
                        // rectas que se desplazan de lado), la curva se iría lejos: por en medio.
                        let (t, u) = ((dx * e[1] - dz * e[0]) / den, (d[0] * dz - d[1] * dx) / den);
                        let c = if den.abs() > 1e-4 && t > 0.0 && u > 0.0 {
                            [p0[0] + d[0] * t, p0[1] + d[1] * t]
                        } else {
                            [(p0[0] + p1[0]) / 2.0, (p0[1] + p1[1]) / 2.0]
                        };
                        (LaneKind::Connector { intersection: ix }, if straight { 10.0 } else { TURN_LIMIT_MS }, bezier(p0, c, p1, 12))
                    };
                    let id = lanes.len();
                    let mut lane = Lane::new(id as u32, kind, pts, speed);
                    lane.below = lanes[e_in.lane].below && lanes[e_out.lane].below;
                    lane.next_lanes = vec![LaneId(e_out.lane as u32)];
                    lane.from = Some(LaneId(e_in.lane as u32));
                    lane.wary = mixed;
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
                let lane = *seg_lane.get(&(street, stop.section, usize::from(stop.backwards), streets[street].offsets[usize::from(stop.backwards)].len().checked_sub(1)?))?;
                let l = &lanes[lane];
                let (a, b) = (l.waypoints[0], l.waypoints[1]);
                let ab = [b[0] - a[0], b[1] - a[1]];
                let t = (((stop.at[0] - a[0]) * ab[0] + (stop.at[1] - a[1]) * ab[1]) / (ab[0] * ab[0] + ab[1] * ab[1])).clamp(0.0, 1.0);
                Some(BusStop { lane: LaneId(lane as u32), s: t * l.length + 6.0 + IDM_S0 })
            })
            .collect();
        link_back(&mut lanes);
        let conflicts = compute_conflicts(&mut lanes);
        let laps = laps(&lanes, &conflicts);
        (Self { lanes, intersections, conflicts, laps, bus_stops }, ends)
    }

    pub fn lane(&self, id: LaneId) -> &Lane {
        &self.lanes[id.0 as usize]
    }

    /// Carriles de tramo que no están unidos con los demás en los dos sentidos, con lo que les falla: si
    /// se llega a ellos desde el resto y si de ellos se vuelve. Vacío si desde cada carril se va a todos.
    pub fn cut_off(&self) -> Vec<(LaneId, bool, bool)> {
        let n = self.lanes.len();
        let mut back: Vec<Vec<usize>> = vec![Vec::new(); n];
        for l in &self.lanes {
            l.next_lanes.iter().for_each(|m| back[m.0 as usize].push(l.id.0 as usize));
        }
        let ahead = |k: usize| self.lanes[k].next_lanes.iter().map(|m| m.0 as usize).collect::<Vec<_>>();
        // Grupos de carriles que se alcanzan unos a otros (Kosaraju): el orden en que se acaban de
        // recorrer hacia delante, y con él, hacia atrás.
        let (mut seen, mut order) = (vec![false; n], Vec::with_capacity(n));
        for start in 0..n {
            let mut stack = if std::mem::replace(&mut seen[start], true) { Vec::new() } else { vec![(start, ahead(start))] };
            while let Some((k, left)) = stack.last_mut() {
                match left.pop() {
                    Some(m) if !std::mem::replace(&mut seen[m], true) => stack.push((m, ahead(m))),
                    Some(_) => {}
                    None => {
                        order.push(*k);
                        stack.pop();
                    }
                }
            }
        }
        let mut group = vec![usize::MAX; n];
        let mut metres: Vec<f32> = Vec::new();
        for start in order.into_iter().rev().filter(|k| self.lanes[*k].kind == LaneKind::Road) {
            if group[start] != usize::MAX {
                continue;
            }
            let g = metres.len();
            metres.push(0.0);
            let mut stack = vec![start];
            while let Some(k) = stack.pop() {
                if group[k] == usize::MAX {
                    group[k] = g;
                    metres[g] += if self.lanes[k].kind == LaneKind::Road { self.lanes[k].length } else { 0.0 };
                    stack.extend(&back[k]);
                }
            }
        }
        // El resto se compara con el grupo más grande.
        let Some(main) = (0..metres.len()).max_by(|a, b| metres[*a].total_cmp(&metres[*b])) else { return Vec::new() };
        let reach = |next: &dyn Fn(usize) -> Vec<usize>| {
            let mut seen = vec![false; n];
            let mut stack: Vec<usize> = (0..n).filter(|k| group[*k] == main).collect();
            while let Some(k) = stack.pop() {
                if !std::mem::replace(&mut seen[k], true) {
                    stack.extend(next(k));
                }
            }
            seen
        };
        let (reached, returns) = (reach(&ahead), reach(&|k| back[k].clone()));
        self.lanes.iter().filter(|l| l.kind == LaneKind::Road).map(|l| (l.id, reached[l.id.0 as usize], returns[l.id.0 as usize])).filter(|(_, a, b)| !(*a && *b)).collect()
    }
}

/// Coseno por encima del cual dos calles siguen una a la otra de frente (unos 30°).
const AHEAD: f32 = 0.866;
/// Desde esta velocidad (m/s, 50 km/h) una calle es una vía rápida.
const FAST_MS: f32 = 14.0;
/// Lo que asoma de la sombra de un puente quien está entrando o saliendo (m).
const LEVEL_EDGE_M: f32 = 3.0;

/// Sale por donde ha venido, aunque sea por otra calle.
fn backwards(a: &End, b: &End) -> bool {
    a.heading[0] * b.heading[0] + a.heading[1] * b.heading[1] < -0.98
}

/// Qué carril de salida puede tomar cada carril de llegada en un nudo con calles de un sentido o de
/// carriles distintos, como parejas de carriles. De cada salida se usan todos sus carriles:
/// - De frente, cada uno al suyo; si a la salida hay más, se abren desde el último, y si hay menos, se
///   juntan en él. Si hay sitio, se puede cambiar al carril de al lado donde solo pasa esa calle y, en
///   los demás cruces, desde los de en medio, que si no nunca podrían girar.
/// - Si se puede seguir de frente, a la izquierda gira el de dentro y a la derecha el de fuera, a
///   cualquier carril. Si no, giran todos los que quepan, cada uno al suyo.
/// - Se da la vuelta en los fondos de saco, y donde no quede otra salida.
fn turns(incoming: &[End], outgoing: &[End], signalized: bool, turn_back: bool, lanes: &[Lane]) -> Vec<(usize, usize)> {
    /// Metros de cruce que hacen falta para cambiar de carril.
    const SHIFT_M: f32 = 12.0;
    // Un grupo por calle y sentido: sus carriles van seguidos, del 0 en adelante.
    let groups = |ends: &[End]| -> Vec<Vec<End>> {
        let mut out: Vec<Vec<End>> = Vec::new();
        for e in ends {
            match out.last_mut() {
                Some(g) if e.k > 0 => g.push(*e),
                _ => out.push(vec![*e]),
            }
        }
        out
    };
    // Lo que se gira, de -2 a 2 y en orden de izquierda a derecha.
    let bend = |a: &End, b: &End| {
        let (cross, dot) = (a.heading[0] * b.heading[1] - a.heading[1] * b.heading[0], a.heading[0] * b.heading[0] + a.heading[1] * b.heading[1]);
        if cross < 0.0 { dot - 1.0 } else { 1.0 - dot }
    };
    // Cada carril al que le toca contando desde la izquierda; el último se abre a los que sobren.
    let fan = |out: &mut Vec<(usize, usize)>, from: &[End], to: &[End]| {
        let (n, m) = (from.len(), to.len());
        out.extend(from.iter().map(|e| (e.lane, to[e.k.min(m - 1)].lane)));
        out.extend(to.iter().skip(n).map(|e| (from[n - 1].lane, e.lane)));
    };
    let mut out = Vec::new();
    let exits = groups(outgoing);
    for from in groups(incoming) {
        let (me, n) = (from[0], from.len());
        let own = |g: &&Vec<End>| g[0].street == me.street && g[0].dir == me.dir;
        let (behind, forth): (Vec<&Vec<End>>, Vec<&Vec<End>>) = exits.iter().partition(|g| if g[0].street == me.street { g[0].dir != me.dir } else { backwards(&me, &g[0]) });
        let straight = forth.iter().copied().find(own).or_else(|| {
            let ahead = |g: &Vec<End>| me.heading[0] * g[0].heading[0] + me.heading[1] * g[0].heading[1];
            forth.iter().copied().filter(|g| ahead(g) > AHEAD).max_by(|a, b| ahead(a).total_cmp(&ahead(b)))
        });
        let middle = straight.map_or(0.0, |g| bend(&me, &g[0]));
        let aside = |g: &&&Vec<End>| straight.is_none_or(|s| s[0].lane != g[0].lane);
        let (lefts, rights): (Vec<&Vec<End>>, Vec<&Vec<End>>) = forth.iter().filter(aside).partition(|g| bend(&me, &g[0]) < middle);
        if let Some(to) = straight {
            let m = to.len();
            // Al que se queda sin carril de frente y puede girar a la derecha le basta con eso.
            let only_turns = m < n && !rights.is_empty();
            fan(&mut out, if only_turns { &from[..n - 1] } else { &from }, to);
            let alone = incoming.iter().chain(outgoing).all(|e| e.street == me.street) && own(&to);
            let (p, q) = (lanes[me.lane].pose_at(f32::INFINITY).0, lanes[to[0].lane].pose_at(0.0).0);
            if (p[0] - q[0]).hypot(p[1] - q[1]) >= SHIFT_M {
                out.extend(from.iter().filter(|e| alone || (e.k > 0 && e.k + 1 < n)).flat_map(|e| to.iter().filter(|o| o.k.abs_diff(e.k) == 1).map(|o| (e.lane, o.lane))));
            }
        }
        for to in &lefts {
            fan(&mut out, if straight.is_some() { &from[..1] } else { &from }, to);
        }
        for to in &rights {
            if straight.is_some() || !lefts.is_empty() {
                out.extend(to.iter().map(|o| (from[n - 1].lane, o.lane)));
                continue;
            }
            // Lo mismo que `fan`, contando desde la derecha.
            let m = to.len();
            out.extend(from.iter().rev().zip(0..).map(|(e, j)| (e.lane, to[(m - 1).saturating_sub(j)].lane)));
            out.extend(to.iter().rev().skip(n).map(|o| (me.lane, o.lane)));
        }
        // Dar la vuelta, con las mismas reglas que en los demás nudos.
        let home: Vec<&Vec<End>> = behind.iter().copied().filter(|g| g[0].street == me.street).collect();
        let stuck = forth.is_empty();
        let only = me.terminal && incoming.iter().all(|e| e.street == me.street);
        for to in &home {
            if stuck || only || (me.terminal && signalized && turn_back) {
                fan(&mut out, &from, to);
            } else if me.terminal && signalized {
                out.push((me.lane, to[0].lane));
            }
        }
        if stuck && home.is_empty() {
            behind.iter().for_each(|to| fan(&mut out, &from, to));
        }
    }
    out
}

/// Curva de un cruce entre dos carriles: por el corte de sus rectas o, si ese punto no queda entre los dos
/// (casi de frente, con un desplazamiento de lado), la más suave.
fn corner((p, d): ([f32; 2], [f32; 2]), (q, e): ([f32; 2], [f32; 2])) -> Vec<[f32; 2]> {
    let den = d[0] * e[1] - d[1] * e[0];
    let gap = [q[0] - p[0], q[1] - p[1]];
    let (t, u) = ((gap[0] * e[1] - gap[1] * e[0]) / den, (d[0] * gap[1] - d[1] * gap[0]) / den);
    if den.abs() > 0.1 && t > 0.5 && u > 0.5 {
        bezier(p, [p[0] + d[0] * t, p[1] + d[1] * t], q, 12)
    } else {
        sweep((p, d), (q, e))
    }
}

/// Velocidad por una glorieta (m/s).
pub const RING_LIMIT_MS: f32 = 6.5;
/// Puntos en los que se parte la vuelta: uno cada 5°.
const RING_POINTS: usize = 72;

/// Curva suave de `a` a `b`, saliendo y llegando en las direcciones dadas. Prueba a abrirla más por un
/// lado o por el otro y se queda con la menos cerrada.
fn sweep(a: ([f32; 2], [f32; 2]), b: ([f32; 2], [f32; 2])) -> Vec<[f32; 2]> {
    const REACHES: [f32; 7] = [0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8];
    let ((p, d), (q, e)) = (a, b);
    let gap = (q[0] - p[0]).hypot(q[1] - p[1]);
    let curve = |r1: f32, r2: f32| -> Vec<[f32; 2]> {
        let (c1, c2) = ([0, 1].map(|k| p[k] + d[k] * gap * r1), [0, 1].map(|k| q[k] - e[k] * gap * r2));
        (0..=12)
            .map(|i| {
                let t = i as f32 / 12.0;
                let u = 1.0 - t;
                let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                [0, 1].map(|k| w[0] * p[k] + w[1] * c1[k] + w[2] * c2[k] + w[3] * q[k])
            })
            .collect()
    };
    REACHES
        .iter()
        .flat_map(|r1| REACHES.iter().map(move |r2| (*r1, *r2)))
        .map(|(r1, r2)| curve(r1, r2))
        .min_by(|x, y| discomfort(x).total_cmp(&discomfort(y)))
        .unwrap_or_default()
}

/// Lo incómoda que es una curva: su largo y, sobre todo, lo cerrada que llega a ser.
fn discomfort(path: &[[f32; 2]]) -> f32 {
    let step = |k: usize| [path[k + 1][0] - path[k][0], path[k + 1][1] - path[k][1]];
    let long = |v: [f32; 2]| v[0].hypot(v[1]).max(1e-3);
    let total: f32 = (0..path.len() - 1).map(|k| long(step(k))).sum();
    let bend = (0..path.len() - 2)
        .map(|k| {
            let (a, b) = (step(k), step(k + 1));
            let turn = if a[0] * b[0] + a[1] * b[1] < 0.0 { 10.0 } else { (a[0] * b[1] - a[1] * b[0]).abs() / (long(a) * long(b)) };
            turn / ((long(a) + long(b)) / 2.0)
        })
        .fold(0.0, f32::max);
    total + 200.0 * bend
}

/// Glorieta: un anillo de un solo sentido (contrario a las agujas del reloj, visto desde arriba) con
/// una salida y una entrada por brazo. `arms`: carriles que llegan y carriles que salen de cada uno.
fn add_ring(lanes: &mut Vec<Lane>, ix: u16, center: [f32; 2], radius: f32, arms: Vec<(Vec<usize>, Vec<usize>)>) {
    // Vuelta partida en trozos iguales girando siempre lo mismo: solo sumas y productos, para que
    // salga igual en todas las plataformas.
    const COS_5: f32 = 0.996_194_7;
    const SIN_5: f32 = 0.087_155_74;
    let mut spokes = vec![[1.0f32, 0.0f32]];
    while spokes.len() < RING_POINTS {
        let [x, z] = spokes[spokes.len() - 1];
        spokes.push([x * COS_5 + z * SIN_5, z * COS_5 - x * SIN_5]);
    }
    let at = |i: usize| {
        let u = spokes[i % RING_POINTS];
        ([center[0] + u[0] * radius, center[1] + u[1] * radius], [u[1], -u[0]])
    };
    type Pose = ([f32; 2], [f32; 2]);
    struct Arm {
        ins: Vec<(LaneId, Pose)>,
        outs: Vec<(LaneId, Pose)>,
        /// Punto de la vuelta que mira hacia el brazo.
        faces: usize,
    }
    let mut arms: Vec<Arm> = arms
        .into_iter()
        .map(|(ins, outs)| {
            let ins: Vec<(LaneId, Pose)> = ins.into_iter().map(|l| (LaneId(l as u32), lanes[l].pose_at(lanes[l].length))).collect();
            let outs: Vec<(LaneId, Pose)> = outs.into_iter().map(|l| (LaneId(l as u32), lanes[l].pose_at(0.0))).collect();
            let mean = [0, 1].map(|k| ins.iter().chain(&outs).map(|(_, (p, _))| p[k] - center[k]).sum::<f32>());
            let towards = |i: usize| spokes[i][0] * mean[0] + spokes[i][1] * mean[1];
            let faces = (0..RING_POINTS).max_by(|a, b| towards(*a).total_cmp(&towards(*b))).unwrap_or(0);
            Arm { ins, outs, faces }
        })
        .collect();
    arms.sort_by_key(|a| a.faces);
    // Una avenida en dos calles de un sentido: la que sale y, justo detrás, la que llega son un solo brazo.
    const TWIN: usize = 8;
    let mut i = 0;
    while arms.len() > 1 && i < arms.len() {
        let next = (i + 1) % arms.len();
        let near = (arms[next].faces + RING_POINTS - arms[i].faces) % RING_POINTS <= TWIN;
        if near && arms[i].ins.is_empty() && arms[next].outs.is_empty() {
            arms[i].ins = std::mem::take(&mut arms[next].ins);
            arms.remove(next);
        }
        i += 1;
    }
    // Se entra un poco después de pasar por delante del brazo y se sale un poco antes de llegar al
    // siguiente. Los dos puntos se eligen a la vez, para que quepan sin cerrar ninguna curva.
    let (n, lap) = (arms.len() * 2, RING_POINTS as i32);
    const REACH: i32 = 16;
    const APART: i32 = 2;
    let mut marks = vec![0i32; n];
    for (i, a) in arms.iter().enumerate() {
        let next = (i + 1) % arms.len();
        let b = &arms[next];
        let (from, to) = (a.faces as i32, b.faces as i32 + if next == 0 { lap } else { 0 });
        let cost = |ends: &[(LaneId, Pose)], m: i32, entry: bool| -> f32 {
            let ring = at(m.rem_euclid(lap) as usize);
            ends.iter().map(|(_, p)| discomfort(&if entry { sweep(*p, ring) } else { sweep(ring, *p) })).fold(0.0, f32::max)
        };
        let entries: Vec<(i32, f32)> = (from + 1..from + REACH).map(|m| (m, cost(&a.ins, m, true))).collect();
        let exits: Vec<(i32, f32)> = (to - REACH + 1..to).map(|m| (m, cost(&b.outs, m, false))).collect();
        let pairs = entries.iter().flat_map(|e| exits.iter().map(move |x| (e.0, x.0, e.1.max(x.1) + 0.1 * (e.1 + x.1)))).filter(|(e, x, _)| x - e >= APART);
        // Dos brazos casi juntos: lo que quede, en orden.
        let (entry, exit, _) = pairs.min_by(|p, q| p.2.total_cmp(&q.2)).unwrap_or((from + 1, from + 1 + APART, 0.0));
        marks[2 * i + 1] = entry;
        marks[2 * next] = if next == 0 { exit - lap } else { exit };
    }
    let mark = |k: usize| at(marks[k].rem_euclid(lap) as usize);
    fn push(lanes: &mut Vec<Lane>, ix: u16, pts: Vec<[f32; 2]>, from: Option<LaneId>, next: LaneId) -> LaneId {
        let id = LaneId(lanes.len() as u32);
        let mut lane = Lane::new(id.0, LaneKind::Connector { intersection: ix }, pts, RING_LIMIT_MS);
        (lane.from, lane.next_lanes) = (from, vec![next]);
        lanes.push(lane);
        id
    }
    // Trozo `k`: de la marca `k` a la siguiente. Los pares pasan por delante de un brazo; los impares
    // van de una entrada a la salida del brazo siguiente.
    let first = lanes.len();
    let part = |k: usize| LaneId((first + k % n) as u32);
    for k in 0..n {
        let to = marks[(k + 1) % n] + if k + 1 == n { lap } else { 0 };
        let pts = (marks[k]..=to).map(|m| at(m.rem_euclid(lap) as usize).0).collect();
        let id = push(lanes, ix, pts, (k % 2 == 0).then(|| part(k + n - 1)), part(k + 1));
        lanes[id.0 as usize].ring = Some(part(k + 1));
    }
    for (i, a) in arms.iter().enumerate() {
        let (before, after) = (part(2 * i + n - 1), part(2 * i + 1));
        for (road, to) in &a.outs {
            let id = push(lanes, ix, sweep(mark(2 * i), *to), Some(before), *road);
            lanes[before.0 as usize].next_lanes.push(id);
        }
        for (road, from) in &a.ins {
            let id = push(lanes, ix, sweep(*from, mark(2 * i + 1)), Some(*road), after);
            let road = &mut lanes[road.0 as usize];
            road.next_lanes.push(id);
            road.gives_way = Some(after);
        }
    }
}

/// Apunta en cada carril el único por el que se llega a él.
fn link_back(lanes: &mut [Lane]) {
    let mut before: Vec<Vec<LaneId>> = vec![Vec::new(); lanes.len()];
    for l in lanes.iter() {
        l.next_lanes.iter().for_each(|n| before[n.0 as usize].push(l.id));
    }
    for (l, b) in lanes.iter_mut().zip(before) {
        l.prev = if let [only] = b[..] { Some(only) } else { None };
    }
}

/// Seno del quiebro a partir del cual una calle dobla en curva al pasar por un nudo. En línea recta
/// se arrimaría a quien entra girando en el carril de al lado.
const BEND: f32 = 0.26;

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

/// Entre los ejes de dos coches que se cruzan de frente dentro de un cruce, como poco (m).
const BRUSH_M: f32 = 2.2;

/// Pares de conectores del mismo cruce cuyos recorridos se cruzan (corte propio
/// de segmentos, lejos de los extremos compartidos o divergentes).
fn compute_conflicts(lanes: &mut [Lane]) -> Vec<Vec<LaneId>> {
    /// Entre los ejes de dos que pasan a la vez por un cruce de [`turns`], como poco (m).
    const WARY_M: f32 = 2.4;
    let brush = |a: &Lane, b: &Lane| {
        let track = |l: &Lane| (0..=l.length.ceil() as i32).map(|s| l.pose_at(s as f32).0).collect::<Vec<_>>();
        let (p, q) = (track(a), track(b));
        (p[0][0] - q[0][0]).hypot(p[0][1] - q[0][1]) < 90.0 && p.iter().any(|p| q.iter().any(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) < WARY_M * WARY_M))
    };
    fn seg_hit(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> Option<[f32; 2]> {
        let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
        let den = r[0] * s[1] - r[1] * s[0];
        if den.abs() < 1e-6 {
            return None;
        }
        let t = ((c[0] - a[0]) * s[1] - (c[1] - a[1]) * s[0]) / den;
        let u = ((c[0] - a[0]) * r[1] - (c[1] - a[1]) * r[0]) / den;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            Some([a[0] + r[0] * t, a[1] + r[1] * t])
        } else {
            None
        }
    }
    let mut out: Vec<Vec<LaneId>> = vec![Vec::new(); lanes.len()];
    let connectors: Vec<&Lane> = lanes.iter().filter(|l| matches!(l.kind, LaneKind::Connector { .. } | LaneKind::UTurn)).collect();
    // Solo pueden tocarse los que pasan por el mismo sitio, o casi: también se estorban sin llegar a cruzarse.
    const M: f32 = if WARY_M > BRUSH_M { WARY_M } else { BRUSH_M } / 2.0 + 0.1;
    let boxes: Vec<[f32; 4]> = connectors
        .iter()
        .map(|l| l.waypoints.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0] - M), b[1].min(p[1] - M), b[2].max(p[0] + M), b[3].max(p[1] + M)]))
        .collect();
    let mut order: Vec<usize> = (0..connectors.len()).collect();
    order.sort_by(|a, b| boxes[*a][0].total_cmp(&boxes[*b][0]));
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (n, &i) in order.iter().enumerate() {
        for &j in order[n + 1..].iter().take_while(|j| boxes[**j][0] <= boxes[i][2]) {
            if boxes[i][1] <= boxes[j][3] && boxes[j][1] <= boxes[i][3] {
                pairs.push((i.min(j), i.max(j)));
            }
        }
    }
    pairs.sort_unstable();
    {
        for (a, b) in pairs.into_iter().map(|(i, j)| (connectors[i], connectors[j])) {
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
            let hit = merge || (a.wary && b.wary && brush(a, b)) || a.waypoints.windows(2).any(|wa| {
                b.waypoints.windows(2).any(|wb| match seg_hit(wa[0], wa[1], wb[0], wb[1]) {
                    Some(p) => ends.iter().all(|e| (p[0] - e[0]).powi(2) + (p[1] - e[1]).powi(2) > 6.25),
                    None => false,
                })
            });
            // Dos que van en contra y se rozan sin llegar a cruzarse: los giros a la izquierda de frente.
            let brush = !hit && a.kind != LaneKind::UTurn && b.kind != LaneKind::UTurn && (1..a.length as i32).any(|s| {
                let (p, d) = a.pose_at(s as f32);
                ends.iter().all(|e| (p[0] - e[0]).hypot(p[1] - e[1]) > 2.5)
                    && (1..b.length as i32).any(|k| {
                        let (q, e) = b.pose_at(k as f32);
                        d[0] * e[0] + d[1] * e[1] < 0.0 && (p[0] - q[0]).hypot(p[1] - q[1]) < BRUSH_M
                    })
            });
            if hit || brush {
                out[a.id.0 as usize].push(b.id);
                out[b.id.0 as usize].push(a.id);
            }
        }
    }
    for i in 0..lanes.len() {
        let l = &lanes[i];
        lanes[i].unmarked = l.kind == LaneKind::Road && l.signal.is_none() && l.gives_way.is_none() && l.next_lanes.iter().any(|n| !out[n.0 as usize].is_empty());
    }
    out
}

/// Los trozos por los que se pisan dos carriles que nadie más mira ([`LaneGraph::laps`]).
fn laps(lanes: &[Lane], conflicts: &[Vec<LaneId>]) -> Vec<Vec<Lap>> {
    /// Entre los ejes de dos coches que no caben a la vez (m), y de dos que van en contra por una calle estrecha.
    const TIGHT_M: f32 = 2.1;
    const FACING_M: f32 = 1.76; // dos coches corrientes se tocan a 1,75
    // Se mira en la casilla de cada punto y en las de al lado: no puede medir menos que lo más lejos que se busca.
    const CELL_M: f32 = 2.6;
    const { assert!(CELL_M > WIDTHS_M[WIDTHS_M.len() - 1]) };
    let cell = |p: [f32; 2]| ((p[0] / CELL_M).floor() as i32, (p[1] / CELL_M).floor() as i32);
    let inside = |spans: &[[f32; 2]], s: f32| spans.iter().any(|[a, b]| (*a..=*b).contains(&s));
    // Un punto por metro de cada carril, por casillas: el carril, a cuántos metros y en qué altura.
    let mut grid: std::collections::HashMap<(i32, i32), Vec<(u32, f32, [f32; 2], [f32; 2], i8)>> = Default::default();
    let points = |l: &Lane| {
        (0..=l.length.ceil() as i32)
            .map(|k| {
                let s = (k as f32).min(l.length);
                let (p, way) = l.pose_at(s);
                (s, p, way, if l.below || inside(&l.roof, s) { -1 } else { inside(&l.over, s) as i8 })
            })
            .collect::<Vec<_>>()
    };
    for l in lanes {
        points(l).into_iter().for_each(|(s, p, way, level)| grid.entry(cell(p)).or_default().push((l.id.0, s, p, way, level)));
    }
    // Los que ya tienen quien los ordene.
    let known = |a: &Lane, b: &Lane| {
        let crossing = |l: &Lane| if let LaneKind::Connector { intersection } = l.kind { Some(intersection) } else { None };
        (a.from.is_some() && a.from == b.from)
            || (crossing(a).is_some() && crossing(a) == crossing(b))
            || conflicts[a.id.0 as usize].contains(&b.id)
    };
    // Uno detrás de otro se ordenan solos donde empalman, pero un cambio de sentido en una calle corta puede volver a pasar
    // pegado a su principio.
    const JOINT_M: f32 = 6.0;
    let joint = |a: &Lane, s: f32, b: &Lane, t: f32| (a.next_lanes.contains(&b.id) && a.length - s + t < JOINT_M) || (b.next_lanes.contains(&a.id) && b.length - t + s < JOINT_M);
    let around = |a: &Lane| {
        let mut found: std::collections::BTreeMap<(u32, u8), Lap> = Default::default();
        for (s, p, way, level) in points(a) {
            let (x, z) = cell(p);
            for (o, t, q, his, high) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (x + i, z + j))).filter_map(|c| grid.get(&c)).flatten() {
                let apart = (p[0] - q[0]).hypot(p[1] - q[1]);
                // Uno por el puente y otro por debajo no se tocan.
                let tight = if way[0] * his[0] + way[1] * his[1] < -0.7 { FACING_M } else { TIGHT_M };
                if *o == a.id.0 || level * high < 0 || apart >= tight.max(WIDTHS_M[WIDTHS_M.len() - 1]) {
                    continue;
                }
                if joint(a, s, &lanes[*o as usize], *t) || (!found.contains_key(&(*o, WIDTHS_M.len() as u8)) && known(a, &lanes[*o as usize])) {
                    continue;
                }
                for (width, _) in std::iter::once(tight).chain(WIDTHS_M.map(|w| w.max(tight))).enumerate().filter(|(_, room)| apart < *room) {
                    let width = width as u8;
                    let lap = found.entry((*o, width)).or_insert(Lap { other: LaneId(*o), mine: [s, s], theirs: [*t, *t], width });
                    lap.mine = [lap.mine[0].min(s), lap.mine[1].max(s)];
                    lap.theirs = [lap.theirs[0].min(*t), lap.theirs[1].max(*t)];
                }
            }
        }
        found.into_values().collect::<Vec<Lap>>()
    };
    // Un municipio son decenas de miles de carriles: se reparten, y salen en el mismo orden.
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let each = lanes.len().div_ceil(hands).max(512);
    std::thread::scope(|s| {
        let parts: Vec<_> = lanes.chunks(each).map(|part| s.spawn(|| part.iter().map(&around).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().expect("un hilo de `laps` ha fallado")).collect()
    })
}

/// Pasos que conserva la vez quien deja de esperar ante un trozo de [`LaneGraph::laps`].
const HELD_TICKS: u64 = 256;

/// Los nudos de la red, para que cada coche mire solo a los que tiene cerca: en una ciudad de más de cien distritos,
/// mirarlos todos cuesta decenas de milisegundos por paso.
#[derive(Debug, Clone, Default)]
struct Knots {
    /// Nudo al que llega cada carril.
    end: Vec<u32>,
    /// Nudo del que sale.
    start: Vec<u32>,
    /// De cada nudo, los que lo tienen a [`Knots::STREETS`] calles o menos, él incluido.
    seen_from: Vec<Vec<u32>>,
}

impl Knots {
    /// Hasta dónde llega lo que puede importarle a un coche: dos carriles por delante, los que cruzan los suyos y la
    /// cola de quien acaba de pasar ([`Vehicle::trail`], cuatro carriles).
    const STREETS: usize = 4;

    fn of(graph: &LaneGraph) -> Self {
        fn root(up: &mut [u32], mut i: u32) -> u32 {
            while up[i as usize] != i {
                up[i as usize] = up[up[i as usize] as usize];
                i = up[i as usize];
            }
            i
        }
        // Dos puntas por carril: 2k, donde empieza, y 2k + 1, donde acaba.
        let mut up: Vec<u32> = (0..graph.lanes.len() as u32 * 2).collect();
        let mut join = |a: u32, b: u32| {
            let (a, b) = (root(&mut up, a), root(&mut up, b));
            up[a.max(b) as usize] = a.min(b);
        };
        let mut first: std::collections::BTreeMap<u16, u32> = Default::default();
        for (k, l) in graph.lanes.iter().enumerate() {
            let k = k as u32;
            l.next_lanes.iter().for_each(|n| join(2 * k + 1, 2 * n.0));
            if l.kind != LaneKind::Road {
                join(2 * k, 2 * k + 1);
            }
            if let LaneKind::Connector { intersection } = l.kind {
                let one = *first.entry(intersection).or_insert(2 * k);
                join(2 * k, one);
            }
            if let Some((ix, _)) = l.signal {
                let one = *first.entry(ix).or_insert(2 * k + 1);
                join(2 * k + 1, one);
            }
            graph.conflicts[k as usize].iter().for_each(|c| join(2 * k, 2 * c.0));
            l.ring.iter().chain(&l.gives_way).for_each(|r| join(2 * k + 1, 2 * r.0));
        }
        let mut number: std::collections::BTreeMap<u32, u32> = Default::default();
        let mut knot = |i: u32| { let r = root(&mut up, i); let n = number.len() as u32; *number.entry(r).or_insert(n) };
        let ends: Vec<[u32; 2]> = (0..graph.lanes.len() as u32).map(|k| [knot(2 * k), knot(2 * k + 1)]).collect();
        let mut beside: Vec<Vec<u32>> = vec![Vec::new(); number.len()];
        for [a, b] in ends.iter().filter(|[a, b]| a != b) {
            beside[*a as usize].push(*b);
            beside[*b as usize].push(*a);
        }
        for (k, l) in graph.laps.iter().enumerate().flat_map(|(k, all)| all.iter().map(move |l| (k, l))) {
            beside[ends[k][0] as usize].push(ends[l.other.0 as usize][0]);
        }
        beside.iter_mut().for_each(|b| { b.sort_unstable(); b.dedup(); });
        let mut seen_from: Vec<Vec<u32>> = vec![Vec::new(); number.len()];
        for k in 0..number.len() as u32 {
            let (mut all, mut rim) = (vec![k], vec![k]);
            for _ in 0..Self::STREETS {
                rim = rim.iter().flat_map(|r| &beside[*r as usize]).copied().filter(|b| !all.contains(b)).collect();
                rim.sort_unstable();
                rim.dedup();
                all.extend(&rim);
            }
            all.iter().for_each(|n| seen_from[*n as usize].push(k));
        }
        Self { end: ends.iter().map(|e| e[1]).collect(), start: ends.iter().map(|e| e[0]).collect(), seen_from }
    }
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
    /// Prioritario en servicio de urgencia (sirena).
    pub emergency: bool,
    /// Desplazamiento lateral respecto al eje del carril, positivo a la derecha (m).
    pub lateral: f32,
    /// Longitud y anchura propias (m): coche 4,5 × 1,8; bus articulado 12 × 2,55.
    pub length: f32,
    pub width: f32,
    /// Velocidad máxima propia (m/s), además del límite del carril.
    pub v_max: f32,
    /// Últimos carriles por los que ha pasado, del más reciente al más antiguo: por ellos va aún la
    /// trasera.
    trail: [LaneId; 4],
}

/// Hueco sin usar de [`Vehicle::trail`].
const NOWHERE: LaneId = LaneId(u32::MAX);

/// Desplazamiento a la derecha de un vehículo que cede el paso (m). Calzada de 10 m (vial de
/// 16 m menos dos aceras de 3 m, `city_types::SIDEWALK_WIDTH_M`): 5 m por sentido con el eje del
/// carril a [`LANE_OFFSET_M`]; 2,5 + 1,4 + 0,9 (semiancho) = 4,8 m, a 0,2 m del bordillo.
pub const PULL_OVER_OFFSET_M: f32 = 1.4;
/// Desplazamiento a la izquierda del prioritario al adelantar (m): ocupa de 0,6 a 2,4 m desde el
/// eje de la calzada; 0,6 m libres con el vehículo apartado (de 3,0 a 4,8 m) y sin invadir el
/// carril contrario (de −3,4 a −1,6 m).
pub const PASS_OFFSET_M: f32 = 1.0;
/// Entre los ejes de dos carriles para que el prioritario adelante así con un camión al lado (m).
const PASS_ROOM_M: f32 = 3.3;
/// Velocidad del desplazamiento lateral (m/s). Detalle técnico.
pub const LATERAL_SPEED_MS: f32 = 1.0;
/// Distancia por detrás a la que un prioritario hace apartarse a un vehículo de su carril (m).
/// Detalle técnico.
pub const YIELD_AHEAD_M: f32 = 50.0;
/// Deceleración del vehículo que se aparta para detenerse (m/s²). Detalle técnico.
const PULL_OVER_DECEL: f32 = 3.0;

/// Metros antes de un cruce sin semáforo a los que se empieza a mirar quién pasa: en una vía rápida, los que hacen
/// falta para frenar con suavidad.
fn yield_range(v: f32) -> f32 {
    if v > FAST_MS { YIELD_RANGE_M.max(v * v / (2.0 * IDM_B) + 10.0) } else { YIELD_RANGE_M }
}

/// A la velocidad `v` aún se puede frenar antes de una línea que está a `to_line` metros.
fn can_stop(v: f32, to_line: f32) -> bool {
    v * v / (2.0 * MAX_BRAKE) <= (to_line - 0.3).max(0.0) + 0.3
}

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
    /// Solo en las redes grandes.
    quarters: Option<municipal::Quarters>,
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
    /// Desde qué paso está cada uno en la línea de un cruce de [`turns`]: pasa antes el que llegó antes.
    arrived: std::collections::BTreeMap<u32, u64>,
    /// Los que esperan, o acaban de esperar, antes de un trozo que pisa a otro carril ([`LaneGraph::laps`]): desde qué paso, el último
    /// en que esperaban, y el último en que esperaban sin salir de su carril: solo esos dejan pasar en el cruce.
    held: std::collections::BTreeMap<u32, [u64; 3]>,
    /// Aparcados en su carril ([`Self::park`]): los demás los rodean.
    parked: std::collections::BTreeSet<u32>,
    /// Obstáculos fijos del último paso.
    fixed: Vec<Obstacle>,
    /// Lo que hay encima de un paso inferior: solo estorba a quien va por la superficie. Se pone antes
    /// de cada paso.
    pub above: Vec<Obstacle>,
    /// Lo que hay dentro de un paso inferior: solo estorba a quien va por debajo.
    pub under: Vec<Obstacle>,
    /// Hasta dónde hay ciudad puesta ([`Self::set_reach`]). `None`, en todas partes.
    reach: Option<([f32; 2], f32)>,
    /// Vehículos apartados ([`Self::rest`]).
    resting: Vec<Vehicle>,
    knots: Knots,
    /// De cada nudo, si alguien va a preguntar por él y los vehículos que pueden importarle a quien va hacia él, por orden.
    /// Solo vale dentro de un paso.
    crowd: Vec<(bool, Vec<u32>)>,
    /// Los nudos que tienen lista en el último paso.
    asked: Vec<u32>,
    /// Si en este paso hay algún prioritario.
    any_rush: bool,
    crowd_ready: bool,
    /// Mirar siempre a todos, para comprobar que da lo mismo.
    #[cfg(test)]
    all_eyes: bool,
}

fn idm(a: f32, v: f32, v0: f32, gap: f32, dv: f32) -> f32 {
    let s_star = IDM_S0 + (v * IDM_T + v * dv / (2.0 * (a * IDM_B).sqrt())).max(0.0);
    let r = v / v0.max(0.1);
    let r2 = r * r;
    let g = gap.max(0.05);
    let q = s_star / g;
    a * (1.0 - r2 * r2 - q * q)
}

/// En una red grande, hasta cuántos metros más allá de lo pedido se busca sitio para un coche.
const WIDE_RING_M: f32 = 130.0;

/// ¿Empieza el carril a menos de `r` metros de `p`?
fn starts_within(l: &Lane, p: [f32; 2], r: f32) -> bool {
    let q = l.waypoints[0];
    (q[0] - p[0]).hypot(q[1] - p[1]) <= r
}

impl TrafficSim {
    /// `count` vehículos repartidos al azar por los carriles de tramo, separados al menos 15 m.
    pub fn new(graph: LaneGraph, count: usize, seed: u64) -> Self {
        Self::among(graph, count, seed, |_| true)
    }

    /// Igual, solo por los carriles que diga `open`.
    pub fn among(graph: LaneGraph, count: usize, seed: u64, open: impl Fn(&Lane) -> bool) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let road: Vec<LaneId> = graph.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.length > 12.0 && open(l)).map(|l| l.id).collect();
        let mut vehicles: Vec<Vehicle> = Vec::new();
        let mut tries = 0;
        while !road.is_empty() && vehicles.len() < count && tries < count * 50 {
            tries += 1;
            let lane = road[(rng.next_u32() as usize) % road.len()];
            let len = graph.lane(lane).length;
            let s = VEHICLE_LENGTH_M + (rng.next_u32() as f32 / u32::MAX as f32) * (len - VEHICLE_LENGTH_M - 3.0).max(0.0);
            if vehicles.iter().any(|v| v.lane == lane && (v.s - s).abs() < 15.0) || graph.taken(lane, s, VEHICLE_LENGTH_M, &vehicles) {
                continue;
            }
            let next = Self::pick(&graph, lane, &mut rng);
            vehicles.push(Vehicle { id: vehicles.len() as u32, lane, s, v: 0.0, next, emergency: false, lateral: 0.0, length: VEHICLE_LENGTH_M, width: VEHICLE_WIDTH_M, v_max: f32::INFINITY, trail: [NOWHERE; 4] });
        }
        let signals = graph.intersections.iter().map(|_| SignalState { active: Some(0), phase: 0, light: Light::Green, timer: 0.0 }).collect();
        let next_id = vehicles.len() as u32;
        let knots = Knots::of(&graph);
        Self { quarters: municipal::Quarters::new(&graph.lanes), graph, vehicles, signals, rng, tick: 0, destinations: Default::default(), next_id, scratch_acc: Vec::new(), scratch_lateral: Vec::new(), dodges: Default::default(), parked: Default::default(), waiting: Default::default(), arrived: Default::default(), held: Default::default(), fixed: Vec::new(), above: Vec::new(), under: Vec::new(), reach: None, resting: Vec::new(), knots, crowd: Vec::new(), asked: Vec::new(), crowd_ready: false, any_rush: false, #[cfg(test)] all_eyes: false }
    }

    /// Índice del vehículo `id` en [`Self::vehicles`].
    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.vehicles.iter().position(|v| v.id == id)
    }

    /// Punto de carril de tramo más cercano a `p` (x, z): (carril, s, distancia).
    pub fn nearest_road_point(&self, p: [f32; 2]) -> Option<(LaneId, f32, f32)> {
        self.nearest_road_point_from(p, false)
    }

    /// Igual, para un punto que está bajo el suelo (`under`) o encima de él.
    pub fn nearest_road_point_from(&self, p: [f32; 2], under: bool) -> Option<(LaneId, f32, f32)> {
        let closest = |lanes: &mut dyn Iterator<Item = &Lane>| {
            let mut best: Option<(LaneId, f32, f32)> = None;
            for l in lanes.filter(|l| l.kind == LaneKind::Road) {
                let (s, d) = l.nearest_from(p, under);
                if best.is_none_or(|b| d < b.2) {
                    best = Some((l.id, s, d));
                }
            }
            best
        };
        if let Some(q) = &self.quarters {
            for r in [40.0, 160.0, 640.0] {
                let near = q.around(p, r);
                if let Some(b) = closest(&mut near.iter().map(|l| self.graph.lane(*l))).filter(|b| b.2 <= r) {
                    return Some(b);
                }
            }
        }
        closest(&mut self.graph.lanes.iter())
    }

    /// Los carriles entre los que buscar algo a menos de `r` de `p`: todos, si la red es pequeña.
    fn lanes_around(&self, p: [f32; 2], r: f32) -> Vec<LaneId> {
        match &self.quarters {
            Some(q) => q.around(p, r),
            None => self.graph.lanes.iter().map(|l| l.id).collect(),
        }
    }

    /// Añade un vehículo prioritario parado al inicio de un carril de tramo libre: el más cercano
    /// a `near` (x, z) cuya posición esté a `min_dist_m` o más. Devuelve su identificador.
    pub fn spawn_emergency(&mut self, near: [f32; 2], min_dist_m: f32) -> Option<u32> {
        self.spawn_emergency_for(near, false, min_dist_m)
    }

    /// Igual, para llegar a un punto que está bajo el suelo (`under`) o encima de él.
    pub fn spawn_emergency_for(&mut self, near: [f32; 2], under: bool, min_dist_m: f32) -> Option<u32> {
        let clear = VEHICLE_LENGTH_M + IDM_S0 + 6.0;
        // Se elige por longitud de ruta hasta `near`, no por distancia en
        // planta: en la plaza el carril mas cercano puede obligar a dar la
        // vuelta entera al perimetro (visto en la persecucion del MVP GTA).
        let dest = self.nearest_road_point_from(near, under);
        let mut best: Option<(LaneId, f32)> = None;
        // En un municipio entero basta con mirar unos cuantos de alrededor.
        let mut from = self.lanes_around(near, min_dist_m + 160.0);
        if self.quarters.is_some() {
            const TRIES: usize = 24;
            let far = |l: &LaneId| {
                let p = self.graph.lane(*l).waypoints[0];
                (p[0] - near[0]).hypot(p[1] - near[1])
            };
            from.retain(|l| self.graph.lane(*l).kind == LaneKind::Road && far(l) >= min_dist_m);
            from.sort_by(|a, b| far(a).total_cmp(&far(b)));
            from.truncate(TRIES);
        }
        let ahead = dest.map(|(dl, ..)| self.lengths_to(dl, &from));
        for l in from.iter().map(|l| self.graph.lane(*l)).filter(|l| self.is_open(l) && l.length > clear + 2.0) {
            let p = l.pose_at(VEHICLE_LENGTH_M).0;
            let d = ((p[0] - near[0]).powi(2) + (p[1] - near[1]).powi(2)).sqrt();
            // Sin vehículos al inicio del carril ni entrando en él desde un cruce.
            if d < min_dist_m || self.entry_room(l.id, LaneId(u32::MAX)) < clear || self.start_blocked(l) {
                continue;
            }
            let route = match dest {
                Some((dl, ds, _)) if dl == l.id && ds >= VEHICLE_LENGTH_M => ds - VEHICLE_LENGTH_M,
                Some((_, ds, _)) => match ahead.as_ref().map(|a| a[l.id.0 as usize]).filter(|a| a.is_finite()) {
                    Some(between) => (l.length - VEHICLE_LENGTH_M) + between + ds,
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
        self.vehicles.push(Vehicle { id, lane, s: VEHICLE_LENGTH_M, v: 0.0, next, emergency: true, lateral: 0.0, length: VEHICLE_LENGTH_M, width: VEHICLE_WIDTH_M, v_max: f32::INFINITY, trail: [NOWHERE; 4] });
        Some(id)
    }

    /// Activa o desactiva la sirena del vehículo `id`.
    pub fn set_emergency(&mut self, id: u32, on: bool) {
        if let Some(i) = self.index_of(id) {
            self.vehicles[i].emergency = on;
        }
    }

    /// Metros de carril que hay entre el final de cada uno de `from` y la entrada de `to` por el camino
    /// más corto (infinito si no se llega). Se busca hacia atrás desde `to` y se deja al tenerlos todos:
    /// los demás carriles pueden quedarse con un valor a medias.
    fn lengths_to(&self, to: LaneId, from: &[LaneId]) -> Vec<f32> {
        use std::cmp::Reverse;
        let lanes = &self.graph.lanes;
        // Los que entran en cada carril, seguidos en una sola lista: en un municipio son decenas de miles.
        let mut first = vec![0u32; lanes.len() + 1];
        lanes.iter().flat_map(|l| &l.next_lanes).for_each(|n| first[n.0 as usize + 1] += 1);
        for i in 0..lanes.len() {
            first[i + 1] += first[i];
        }
        let mut before = vec![0u32; first[lanes.len()] as usize];
        let mut free = first.clone();
        for l in lanes {
            for n in &l.next_lanes {
                let k = &mut free[n.0 as usize];
                before[*k as usize] = l.id.0;
                *k += 1;
            }
        }
        let into = |l: u32| &before[first[l as usize] as usize..first[l as usize + 1] as usize];
        let mut sought = vec![false; lanes.len()];
        from.iter().for_each(|l| sought[l.0 as usize] = true);
        let mut left = sought.iter().filter(|s| **s).count();
        let mut out = vec![f32::INFINITY; lanes.len()];
        let mut heap = std::collections::BinaryHeap::new();
        // Distancias ≥ 0: el orden de los bits de un f32 positivo es el de su valor.
        for p in into(to.0) {
            out[*p as usize] = 0.0;
            heap.push(Reverse((0.0f32.to_bits(), *p)));
        }
        while left > 0
            && let Some(Reverse((bits, u))) = heap.pop()
        {
            let d = f32::from_bits(bits);
            if d > out[u as usize] {
                continue;
            }
            left -= usize::from(std::mem::take(&mut sought[u as usize]));
            let du = d + lanes[u as usize].length;
            for p in into(u) {
                if du < out[*p as usize] {
                    out[*p as usize] = du;
                    heap.push(Reverse((du.to_bits(), *p)));
                }
            }
        }
        out
    }

    /// Dice hasta dónde hay ciudad puesta: `r` metros alrededor de `p`. Más lejos se puede seguir pasando,
    /// pero no aparece nadie ni se busca sitio.
    pub fn set_reach(&mut self, p: [f32; 2], r: f32) {
        self.reach = Some((p, r));
    }

    /// Carril de tramo que empieza donde hay ciudad puesta.
    fn is_open(&self, l: &Lane) -> bool {
        l.kind == LaneKind::Road && self.reach.is_none_or(|(p, r)| starts_within(l, p, r))
    }

    /// Aparta el vehículo `id` de la calle hasta que lo saque [`Self::bring_back`].
    pub fn rest(&mut self, id: u32) {
        if let Some(i) = self.index_of(id) {
            let v = self.vehicles[i];
            self.remove(id);
            self.resting.push(v);
        }
    }

    /// Pone el vehículo `id`, apartado o en marcha, al principio de un carril libre a menos de `r` metros de
    /// `p`, sacado a suertes entre los que le parezcan bien a `suits` (x, z). `false` si no hay sitio.
    pub fn bring_back(&mut self, id: u32, p: [f32; 2], r: f32, suits: impl Fn([f32; 2]) -> bool) -> bool {
        let Some(v) = self.vehicles.iter().chain(&self.resting).find(|v| v.id == id).copied() else { return false };
        let start = v.length.max(VEHICLE_LENGTH_M);
        let clear = start + IDM_S0 + 6.0;
        let free: Vec<LaneId> = self.lanes_around(p, r).into_iter().map(|l| self.graph.lane(l)).filter(|l| self.is_open(l) && l.length > clear + 2.0 && starts_within(l, p, r) && suits(l.pose_at(start).0)).map(|l| l.id).collect();
        // Con unos pocos intentos basta: si está todo lleno, ya habrá otra ocasión.
        for _ in 0..free.len().min(8) {
            let lane = free[self.rng.next_u32() as usize % free.len()];
            if self.entry_room(lane, LaneId(u32::MAX)) < clear || self.start_blocked(self.graph.lane(lane)) || self.graph.taken(lane, start, v.length, &self.vehicles) {
                continue;
            }
            let next = Self::pick(&self.graph, lane, &mut self.rng);
            self.remove(id);
            self.resting.retain(|o| o.id != id);
            self.vehicles.push(Vehicle { lane, s: start, v: 0.0, next, lateral: 0.0, trail: [NOWHERE; 4], ..v });
            return true;
        }
        false
    }

    /// Quita el vehículo `id` de la simulación.
    pub fn remove(&mut self, id: u32) {
        self.vehicles.retain(|v| v.id != id);
        self.destinations.remove(&id);
        self.dodges.remove(&id);
        self.waiting.remove(&id);
        self.arrived.remove(&id);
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
        let around = self.lanes_around(away_from, min_dist_m + WIDE_RING_M);
        let mut free: Vec<&Lane> = around
            .iter()
            .map(|l| self.graph.lane(*l))
            .filter(|l| self.is_open(l) && l.length > clear + 2.0 && far(l) >= min_dist_m)
            .filter(|l| self.entry_room(l.id, LaneId(u32::MAX)) >= clear && !self.start_blocked(l) && !self.graph.taken(l.id, start, self.vehicles[i].length, &self.vehicles))
            .collect();
        let best = if self.quarters.is_some() {
            // En un municipio, lo más apartado sería la otra punta: cualquiera de los de alrededor.
            free.retain(|l| far(l) < min_dist_m + WIDE_RING_M);
            let k = self.rng.next_u32() as usize;
            (!free.is_empty()).then(|| free[k % free.len()].id)
        } else {
            free.into_iter().max_by(|a, b| far(a).total_cmp(&far(b))).map(|l| l.id)
        };
        let Some(lane) = best else { return false };
        let next = Self::pick(&self.graph, lane, &mut self.rng);
        let v = &mut self.vehicles[i];
        (v.lane, v.s, v.v, v.next, v.lateral, v.trail) = (lane, start, 0.0, next, 0.0, [NOWHERE; 4]);
        self.destinations.remove(&id);
        self.dodges.remove(&id);
        self.waiting.remove(&id);
        self.arrived.remove(&id);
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
        self.road_route_from((from, false), dir, (to, false), max_m)
    }

    /// Igual, diciendo de cada punta si está bajo el suelo.
    pub fn road_route_from(&self, (from, from_under): ([f32; 2], bool), dir: [f32; 2], (to, to_under): ([f32; 2], bool), max_m: f32) -> Option<Vec<[f32; 2]>> {
        use std::cmp::Reverse;
        /// Rodeo (m) equivalente a salir en sentido contrario y holgura (m) para elegir carril.
        const TURN_BACK_M: f32 = 30.0;
        const START_SLACK_M: f32 = 6.0;
        const GOAL_SLACK_M: f32 = 9.0;
        let lanes = &self.graph.lanes;
        let gauge = |l: &Lane| {
            let (s, d) = l.nearest_from(from, from_under);
            (s, d, l.nearest_from(to, to_under).1)
        };
        let near: Vec<(f32, f32, f32)> = if self.quarters.is_some() {
            // Solo hacen falta los de alrededor de las dos puntas.
            let mut near = vec![(0.0, f32::INFINITY, f32::INFINITY); lanes.len()];
            for p in [from, to] {
                let reach = self.nearest_road_point(p).map_or(0.0, |(_, _, d)| d) + GOAL_SLACK_M + 4.0;
                for id in self.lanes_around(p, reach) {
                    near[id.0 as usize] = gauge(self.graph.lane(id));
                }
            }
            near
        } else {
            lanes.iter().map(gauge).collect()
        };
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
        self.set_destination_at(id, target, false)
    }

    /// Igual, a un punto que está bajo el suelo (`under`) o encima de él.
    pub fn set_destination_at(&mut self, id: u32, target: [f32; 2], under: bool) -> bool {
        let Some(i) = self.index_of(id) else { return false };
        let Some((lane, s, _)) = self.nearest_road_point_from(target, under) else { return false };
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

    /// Aparca el vehículo `id` donde está: su destino pasa a ser su posición actual. Si iba en marcha, donde
    /// consiga pararse.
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
        self.vehicles.push(Vehicle { id, lane, s, v: 0.0, next, emergency: false, lateral: 0.0, length, width, v_max, trail: [NOWHERE; 4] });
        id
    }

    /// Da al vehículo `id` sus medidas. Recién puesto: si está al principio de un carril, avanza hasta caber, y si con ellas
    /// toca a alguien, se va al sitio libre más cercano: se repartieron con las de un coche, y un camión no cabe donde sí uno.
    pub fn resize(&mut self, id: u32, length: f32, width: f32) {
        let Some(i) = self.index_of(id) else { return };
        let v = &mut self.vehicles[i];
        (v.length, v.width, v.s) = (length, width, v.s.max(length));
        let v = *v;
        if v.v > 0.0 || v.trail[0] != NOWHERE || !self.touches(&v) {
            return;
        }
        let own = self.graph.lane(v.lane);
        let along = (0..=(own.length - length).max(0.0) as i32).map(|k| length + k as f32).filter(|s| *s < own.length - 3.0);
        let mut along: Vec<f32> = along.collect();
        along.sort_by(|a, b| (a - v.s).abs().total_cmp(&(b - v.s).abs()));
        let mut spot = along.into_iter().map(|s| (v.lane, s)).find(|(lane, s)| !self.touches(&Vehicle { lane: *lane, s: *s, ..v }));
        // La patrulla se eligió por su camino: no cambia de calle.
        if spot.is_none() && !v.emergency {
            let here = self.pose(&v).0;
            let far = |l: &Lane| l.pose_at(length).0.iter().zip(here).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
            let mut roads: Vec<(f32, LaneId)> = self.graph.lanes.iter().filter(|l| self.is_open(l) && l.length > length + 3.0).map(|l| (far(l), l.id)).collect();
            roads.sort_by(|a, b| a.0.total_cmp(&b.0));
            spot = roads.into_iter().map(|(_, l)| (l, length)).find(|(lane, s)| !self.touches(&Vehicle { lane: *lane, s: *s, ..v }));
        }
        let Some((lane, s)) = spot else { return };
        if lane != v.lane {
            self.vehicles[i].next = Self::pick(&self.graph, lane, &mut self.rng);
        }
        (self.vehicles[i].lane, self.vehicles[i].s) = (lane, s);
    }

    /// Toca a otro, o le falta menos de un palmo.
    fn touches(&self, v: &Vehicle) -> bool {
        const ROOM_M: f32 = 0.2;
        let own = self.circles(v);
        self.vehicles.iter().filter(|o| o.id != v.id).any(|o| {
            let (p, reach) = (self.point_behind(o, 0.0).0, o.length + v.length + v.width + o.width);
            let gap = (v.width + o.width) / 2.0 + ROOM_M;
            (p[0] - own[0][0]).hypot(p[1] - own[0][1]) < reach && self.circles(o).iter().any(|b| own.iter().any(|a| (a[0] - b[0]).hypot(a[1] - b[1]) < gap))
        })
    }

    /// Centros de los círculos de radio `ancho/2` que cubren un vehículo (3 en un coche, 5 en el bus de 12 m), separados
    /// como mucho un diámetro.
    fn circles(&self, v: &Vehicle) -> Vec<[f32; 2]> {
        let r = v.width / 2.0;
        let n = ((v.length / v.width).ceil() as usize).max(2);
        (0..n).map(|k| self.point_behind(v, r + (v.length - 2.0 * r) * k as f32 / (n - 1) as f32).0).collect()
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
                    && !self.around(o).any(|x| x.lane == o.lane && x.s > o.s && !aside(x))
            }
        }
    }

    /// Un prioritario puede cruzar `ix` desde su acceso `me.lane`: nadie más en el cruce (salvo
    /// los que salen de su mismo carril), nadie por otro acceso que ya no pueda frenar antes de la
    /// línea, y ningún otro prioritario de menor identificador esperando para cruzar.
    fn clear_to_cross(&self, ix: u16, me: &Vehicle) -> bool {
        self.around(me).all(|o| {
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

    /// Reparte los vehículos por nudos, para [`Self::toward`].
    fn gather(&mut self) {
        let (mut at, mut asked) = (std::mem::take(&mut self.crowd), std::mem::take(&mut self.asked));
        at.resize(self.knots.seen_from.len(), (false, Vec::new()));
        // Solo se vacía lo del paso anterior: lo demás ya lo está.
        for k in asked.drain(..) {
            at[k as usize].0 = false;
            at[k as usize].1.clear();
        }
        // Los nudos por los que se puede preguntar: el de cada uno y el de la salida de su próximo cruce.
        for l in self.vehicles.iter().flat_map(|v| std::iter::once(v.lane).chain(v.next)) {
            let k = self.knots.end[l.0 as usize];
            if !std::mem::replace(&mut at[k as usize].0, true) {
                asked.push(k);
            }
        }
        for (i, v) in self.vehicles.iter().enumerate() {
            for k in &self.knots.seen_from[self.knots.end[v.lane.0 as usize] as usize] {
                let (wanted, all) = &mut at[*k as usize];
                if *wanted {
                    all.push(i as u32);
                }
            }
        }
        (self.crowd, self.asked) = (at, asked);
        self.any_rush = self.vehicles.iter().any(|v| v.emergency);
        self.crowd_ready = true;
        #[cfg(test)]
        if self.all_eyes {
            self.crowd_ready = false;
        }
    }

    /// Los vehículos que pueden importarle a quien va hacia el nudo `knot`, en el orden de [`Self::vehicles`]. Fuera de
    /// un paso, todos.
    fn toward(&self, knot: u32) -> impl Iterator<Item = &Vehicle> {
        let near = if self.crowd_ready { &self.crowd[knot as usize].1[..] } else { &[] };
        let count = if self.crowd_ready { near.len() } else { self.vehicles.len() };
        (0..count).map(move |i| &self.vehicles[near.get(i).map_or(i, |v| *v as usize)])
    }

    /// Los que pueden importarle a `me`.
    fn around(&self, me: &Vehicle) -> impl Iterator<Item = &Vehicle> {
        self.toward(self.knots.end[me.lane.0 as usize])
    }

    /// ¿Puede haber algún prioritario? Casi nunca, y así no se busca coche por coche.
    fn rush(&self) -> bool {
        !self.crowd_ready || self.any_rush
    }

    /// Prioritario en marcha hacia un destino (no aparcado en él).
    fn active_emergency(&self, o: &Vehicle) -> bool {
        o.emergency && self.remaining(o).is_none_or(|d| d > 6.0)
    }

    /// `me` debe apartarse: un prioritario en marcha le sigue a [`YIELD_AHEAD_M`] o menos en su
    /// carril de tramo (o sale de un cruce hacia él).
    fn should_pull_over(&self, me: &Vehicle) -> bool {
        if !self.rush() || me.emergency || self.graph.lane(me.lane).kind != LaneKind::Road || !self.graph.lane(me.lane).passable {
            return false;
        }
        self.around(me).any(|o| {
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
        self.around(me).any(|o| {
            o.id != me.id
                && o.lateral > 0.5
                // Hasta que su trasera rebasa en 2 m el frontal del vehículo apartado.
                && ((o.lane == me.lane && o.s >= me.s - me.length - 2.0 && o.s - me.s < reach)
                    || (lane.kind != LaneKind::Road && lane.next_lanes.first() == Some(&o.lane) && lane.length - me.s + o.s < reach))
        })
    }

    /// El vehículo `me` debe ceder el paso en el cruce `ix` a un prioritario de otro acceso.
    fn must_yield(&self, ix: u16, me: &Vehicle) -> bool {
        self.rush() && self.around(me).any(|o| {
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
        self.around(me).any(|o| {
            if o.id == me.id {
                return false;
            }
            if conflicts.contains(&o.lane) {
                return true;
            }
            // También si la trasera sigue en medio: siempre en los cruces de `turns`, y en los demás si sale a una calle más
            // corta que él, donde puede pararse así.
            let outside = self.graph.lane(o.lane);
            let sticks_out = outside.kind == LaneKind::Road && outside.length < o.length + IDM_S0;
            if (self.graph.lane(next).wary || sticks_out) && conflicts.iter().any(|c| self.past(o, *c).is_some_and(|front| front - o.length < self.graph.lane(*c).length)) && !self.fits_past(me, next, o) {
                return true;
            }
            let ol = self.graph.lane(o.lane);
            if self.graph.lane(next).wary {
                return ol.signal.is_some_and(|(i, ap)| i == ix && self.signals[ix as usize].light_for(ap) != Light::Red)
                    && o.next.is_some_and(|n| conflicts.contains(&n))
                    && self.goes_first(o, me);
            }
            o.id < me.id
                && ol.signal.is_some_and(|(i, ap)| i == ix && self.signals[ix as usize].light_for(ap) != Light::Red)
                && o.next.is_some_and(|n| conflicts.contains(&n))
                && ol.length - o.s < 4.0
        })
    }

    /// Alguien parado tiene la trasera en medio de `next`, y `me` no cabe.
    fn tail_across(&self, me: &Vehicle, next: LaneId) -> bool {
        let conflicts = &self.graph.conflicts[next.0 as usize];
        self.around(me).any(|o| {
            o.id != me.id && o.v < 0.1 && !conflicts.contains(&o.lane)
                && conflicts.iter().any(|c| self.past(o, *c).is_some_and(|front| front - o.length < self.graph.lane(*c).length))
                && !self.fits_past(me, next, o)
        })
    }

    /// `o` lleva un rato parado en la calle siguiente con la trasera asomando al cruce, pero `me` cabe por `next` sin tocarlo.
    /// En una calle de cinco metros, dos que salen uno por cada punta se esperarían así para siempre.
    fn fits_past(&self, me: &Vehicle, next: LaneId, o: &Vehicle) -> bool {
        const STILL_S: f32 = 5.0;
        const STEP_M: f32 = 0.5;
        const ROOM_M: f32 = 0.15;
        if self.graph.lane(o.lane).kind != LaneKind::Road || o.v > 0.1 || self.waiting.get(&o.id).is_none_or(|w| *w < STILL_S) {
            return false;
        }
        let Some(out) = self.graph.lane(next).next_lanes.first().copied() else { return false };
        let (still, gap) = (self.circles(o), (me.width + o.width) / 2.0 + ROOM_M);
        let (turn, mut ghost) = (self.graph.lane(next).length, *me);
        ghost.trail.rotate_right(1);
        (ghost.trail[0], ghost.lane, ghost.s) = (me.lane, next, 0.0);
        // Hasta que sale entero, o hasta donde cabe en la calle siguiente.
        let far = turn + self.graph.lane(out).length.min(me.length);
        (0..=(far / STEP_M) as usize).all(|k| {
            let s = k as f32 * STEP_M;
            if s > turn && ghost.lane == next {
                ghost.trail.rotate_right(1);
                (ghost.trail[0], ghost.lane) = (next, out);
            }
            ghost.s = if ghost.lane == next { s } else { s - turn };
            self.circles(&ghost).iter().all(|a| still.iter().all(|b| (a[0] - b[0]).hypot(a[1] - b[1]) > gap))
        })
    }

    /// Orden de llegada a la línea; quien aún no está en ella va detrás, por cercanía. En milímetros.
    fn turn_of(&self, v: &Vehicle) -> (u64, u32, u32) {
        let to_line = (self.graph.lane(v.lane).length - v.s).max(0.0) * 1000.0;
        (self.arrived.get(&v.id).copied().unwrap_or(u64::MAX), to_line as u32, v.id)
    }

    /// Parado a la derecha para un prioritario, en una calle de un sentido o de carriles distintos, o
    /// ante un cruce con alguna.
    fn stands_aside(&self, o: &Vehicle) -> bool {
        self.held.get(&o.id).is_some_and(|h| h[2] + 1 >= self.tick) || aside(o) && o.v < 0.1 && (self.graph.lane(o.lane).arrows || o.next.is_some_and(|n| self.graph.lane(n).wary))
    }

    /// Quien lleva un rato al final de su calle porque la que iba a tomar está llena, o cortada por la trasera de otro, tira por otra que tenga sitio. Si no,
    /// en una red de calles cortas se acaban esperando unos a otros en corro, y la cola ya no se deshace.
    fn try_another_way(&mut self) {
        /// Lo que se aguanta (s) y cada cuántos pasos se mira.
        const PATIENCE_S: f32 = 15.0;
        const EVERY: u64 = 32;
        if !self.tick.is_multiple_of(EVERY) {
            return;
        }
        let mut turned = Vec::new();
        for (i, me) in self.vehicles.iter().enumerate() {
            let lane = self.graph.lane(me.lane);
            if lane.kind != LaneKind::Road || lane.next_lanes.len() < 2 || lane.length - me.s > 6.0 || self.waiting.get(&me.id).is_none_or(|w| *w < PATIENCE_S) || me.emergency || self.destinations.contains_key(&me.id) || self.parked.contains(&me.id) {
                continue;
            }
            let room = |n: LaneId| self.graph.lane(n).next_lanes.first().map_or(-1.0, |out| self.entry_room(*out, me.lane));
            if me.next.is_none_or(|n| room(n) >= me.length + IDM_S0 + 1.0 && !self.tail_across(me, n)) {
                continue;
            }
            // El que más sitio tenga; a igualdad, por orden: todos repiten la misma partida.
            let best = lane.next_lanes.iter().copied().filter(|n| Some(*n) != me.next).map(|n| (room(n), n)).filter(|(r, n)| *r >= me.length + IDM_S0 + 1.0 && !self.tail_across(me, *n)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.0.cmp(&a.1.0)));
            if let Some((_, n)) = best {
                turned.push((i, n));
            }
        }
        for (i, n) in turned {
            self.vehicles[i].next = Some(n);
        }
    }

    /// ¿Está `v` encima de un trozo que `w` tiene por delante? Entonces `w` no puede ir a ninguna parte hasta que salga.
    fn in_the_way(&self, v: &Vehicle, w: &Vehicle) -> bool {
        const EDGE_M: f32 = 0.5;
        [(Some(w.lane), -w.s), (w.next, self.graph.lane(w.lane).length - w.s)].into_iter().filter_map(|(l, base)| Some((l?, base))).any(|(l, base)| {
            self.graph.laps[l.0 as usize].iter().any(|lap| {
                lap.matters(v.width, w.width)
                    && base + lap.mine[0] - EDGE_M > -0.2
                    && self.past(v, lap.other).is_some_and(|front| front > lap.theirs[0] - EDGE_M && front - v.length < lap.theirs[1] + EDGE_M)
            })
        })
    }

    /// Metros hasta donde `me` tiene que esperar, si por el trozo que va a pisar pasa otro coche o le toca antes.
    /// `leader`, lo que da [`Self::leader`].
    fn lap_ahead(&self, me: &Vehicle, leader: Option<(f32, f32)>) -> Option<f32> {
        /// Lo que se deja libre antes y después del trozo (m).
        const EDGE_M: f32 = 0.5;
        /// Quien lleva parado este tiempo no está llegando: espera por otra cosa (s).
        const STILL_S: f32 = 1.0;
        let mut path = [(Some(me.lane), -me.s), (me.next, 0.0), (None, 0.0)];
        path[1].1 = self.graph.lane(me.lane).length - me.s;
        if let Some(n) = me.next.map(|n| self.graph.lane(n)).filter(|n| n.kind != LaneKind::Road) {
            path[2] = (n.next_lanes.first().copied(), path[1].1 + n.length);
        }
        // Casi siempre no hay ninguno por delante.
        if path.iter().filter_map(|(l, _)| *l).all(|l| self.graph.laps[l.0 as usize].is_empty()) {
            return None;
        }
        let inside = |v: &Vehicle| {
            let mut front = v.s;
            std::iter::once(v.lane).chain(v.trail.into_iter().take_while(|t| *t != NOWHERE)).enumerate().any(|(k, l)| {
                front += if k > 0 { self.graph.lane(l).length } else { 0.0 };
                front - v.length < self.graph.lane(l).length && self.graph.laps[l.0 as usize].iter().any(|lap| lap.matters(v.width, VEHICLE_WIDTH_M) && front > lap.mine[0] - EDGE_M && front - v.length < lap.mine[1] + EDGE_M)
            })
        };
        let stuck_in = inside(me);
        // Parado en rojo: lo que haya pasada la línea no lo va a pisar.
        let at_red = |v: &Vehicle, away: f32| {
            let l = self.graph.lane(v.lane);
            let line = l.length - v.s;
            !v.emergency && v.v < 0.1 && l.signal.is_some_and(|(ix, ap)| self.signals[ix as usize].light_for(ap) == Light::Red) && away > line - 0.5
        };
        let mut wait: Option<f32> = None;
        let mut free: Vec<[f32; 2]> = Vec::new();
        for (lap, base) in path.iter().filter_map(|(l, base)| l.map(|l| (l, *base))).flat_map(|(l, base)| self.graph.laps[l.0 as usize].iter().map(move |lap| (lap, base))) {
            let mine = base + lap.mine[0];
            // Ya está encima, o le queda lejos.
            if mine - EDGE_M < -0.2 || mine > yield_range(me.v) {
                continue;
            }
            let blocked = self.around(me).filter(|o| o.id != me.id && lap.matters(me.width, o.width)).any(|o| {
                let theirs = match self.past(o, lap.other) {
                    Some(front) if front > lap.theirs[0] - EDGE_M => return front - o.length < lap.theirs[1] + EDGE_M,
                    Some(front) => lap.theirs[0] - front,
                    None if o.next == Some(lap.other) => self.graph.lane(o.lane).length - o.s + lap.theirs[0],
                    None => return false,
                };
                if theirs > yield_range(o.v) || !can_stop(me.v, mine - EDGE_M) {
                    return false;
                }
                if !can_stop(o.v, theirs - EDGE_M) {
                    return true;
                }
                // Pasa antes quien lleva más tiempo esperando, el mismo en todos los trozos: con un orden en cada uno se
                // esperarían en corro. Entre dos que llegan, el que está más cerca.
                // Quien está parado por otra cosa no va a pasar todavía.
                if !self.held.contains_key(&o.id) && (aside(o) || self.parked.contains(&o.id) || self.waiting.get(&o.id).is_some_and(|w| *w > STILL_S)) {
                    return false;
                }
                if at_red(o, theirs) {
                    return false;
                }
                // Si uno tiene al otro en medio, pasa el que está en medio: si le cediera el sitio, se esperarían para siempre.
                match (self.in_the_way(me, o), self.in_the_way(o, me)) {
                    (true, false) => return false,
                    (false, true) => return true,
                    _ => {}
                }
                // Y antes que nadie, quien ya está encima de uno: tiene que salir.
                if inside(o) != stuck_in {
                    return !stuck_in;
                }
                // Y después, quien ya ha entrado en su cruce.
                let entered = |v: &Vehicle| self.graph.lane(v.lane).kind != LaneKind::Road;
                if entered(o) != entered(me) {
                    return entered(o);
                }
                match (self.held.get(&o.id), self.held.get(&me.id)) {
                    (Some(a), Some(b)) => (a[0], o.id) < (b[0], me.id),
                    (Some(_), None) => true,
                    (None, Some(_)) => false,
                    (None, None) => (theirs, o.id) < (mine, me.id),
                }
            });
            if blocked {
                wait = Some(wait.map_or(mine - EDGE_M, |w| w.min(mine - EDGE_M)));
            } else if lap.matters(me.width, VEHICLE_WIDTH_M) {
                free.push([mine, base + lap.mine[1]]);
            }
        }
        // Ni entra donde no podría salir: si el de delante está parado y no deja sitio para pasar del trozo entero.
        if let Some(reach) = leader.filter(|(_, v)| *v < 1.5).map(|(gap, _)| gap - IDM_S0) {
            for [from, _] in free.iter().filter(|[_, to]| to + EDGE_M + me.length > reach) {
                if !stuck_in && *from < reach {
                    let line = from - EDGE_M;
                    let w = wait.get_or_insert(line);
                    *w = w.min(line);
                }
            }
        }
        // Que no se pare encima de otro trozo: si no cabe entre los dos, espera antes del primero.
        free.sort_by(|a, b| b[0].total_cmp(&a[0]));
        for [from, to] in free {
            if let Some(w) = wait.as_mut().filter(|w| from < **w && to + EDGE_M > **w - me.length) {
                *w = from - EDGE_M;
            }
        }
        // Ni dentro del cruce, que cortaría el paso a quien tiene que dejarle el sitio: en la línea.
        let line = path[1].1;
        if self.graph.lane(me.lane).kind == LaneKind::Road
            && me.next.is_some_and(|n| self.graph.lane(n).kind != LaneKind::Road)
            && line > 0.2
            && let Some(w) = wait.as_mut().filter(|w| **w > line - 0.3 && **w - me.length < path[2].1)
        {
            *w = line - 0.3;
        }
        wait
    }

    /// En los cruces de [`turns`], a quién le toca de dos que se cortan el paso: al que ya no puede frenar
    /// y, si no, al que llegó antes a la línea. Así nadie espera siempre.
    fn goes_first(&self, o: &Vehicle, me: &Vehicle) -> bool {
        let to_line = |v: &Vehicle| self.graph.lane(v.lane).length - v.s;
        let committed = |v: &Vehicle| !can_stop(v.v, to_line(v));
        match (committed(o), committed(me)) {
            (true, false) => true,
            (false, true) => false,
            _ => self.turn_of(o) < self.turn_of(me),
        }
    }

    fn pick(graph: &LaneGraph, lane: LaneId, rng: &mut ChaCha8Rng) -> Option<LaneId> {
        let n = &graph.lane(lane).next_lanes;
        if n.is_empty() { None } else { Some(n[(rng.next_u32() as usize) % n.len()]) }
    }

    /// Los cruces que tienen algún vehículo dentro (en un conector, o con la trasera aún en él).
    fn boxes_occupied(&self) -> Vec<bool> {
        let mut out = vec![false; self.signals.len()];
        for v in &self.vehicles {
            if let LaneKind::Connector { intersection } = self.graph.lane(v.lane).kind {
                out[intersection as usize] = true;
            }
        }
        out
    }

    /// Hueco libre al inicio de `lane` (m): posición de la trasera del último vehículo, o ∞. Un
    /// vehículo en un conector de otro acceso (`from` distinto) que desemboca en `lane` lo anula.
    fn entry_room(&self, lane: LaneId, from: LaneId) -> f32 {
        let mut room = f32::INFINITY;
        // Entre dos cruces pegados, con el segundo en rojo.
        let out = self.graph.lane(lane);
        let held_up = out.length < 20.0 && out.signal.is_some_and(|(ix, ap)| self.signals[ix as usize].light_for(ap) != Light::Green);
        for v in self.toward(self.knots.start[lane.0 as usize]) {
            let vl = self.graph.lane(v.lane);
            if v.lane == lane {
                room = room.min(v.s - v.length);
            } else if vl.kind != LaneKind::Road && vl.next_lanes.first() == Some(&lane) {
                if vl.from != Some(from) {
                    room = room.min(-1.0);
                } else if held_up {
                    // Va delante por el mismo giro y se va a parar al final: lo que quede detrás de él.
                    room = room.min(out.length - v.length - IDM_S0);
                }
            }
        }
        room
    }

    fn update_signals(&mut self, dt: f32) {
        let occupied = self.boxes_occupied();
        for (ix, &occupied) in occupied.iter().enumerate() {
            if !self.graph.intersections[ix].signalized {
                continue;
            }
            let n = self.graph.intersections[ix].approaches.len() as u8;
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

    /// Un giro: los que salen del mismo carril comparten su principio.
    fn shared(l: &Lane) -> bool {
        matches!(l.kind, LaneKind::Connector { .. } | LaneKind::UTurn)
    }

    /// El giro por el que va `me`, o el que va a tomar, y a qué metro de él está.
    fn own_turn(&self, me: &Vehicle) -> Option<(&Lane, f32)> {
        let lane = self.graph.lane(me.lane);
        if Self::shared(lane) {
            return Some((lane, me.s));
        }
        Some((self.graph.lane(me.next?), me.s - lane.length)).filter(|(n, at)| Self::shared(n) && *at > -yield_range(me.v))
    }

    /// A cuántos metros le estorba a `me` el vehículo `o`, que salió del mismo carril por otro giro: también cuando ya ha
    /// salido del cruce y solo le queda dentro la trasera.
    /// `(path, at)`, lo que da [`Self::own_turn`].
    fn twin(&self, me: &Vehicle, (path, at): (&Lane, f32), o: &Vehicle) -> Option<f32> {
        /// Cada cuánto se mira el cuerpo del otro (m).
        const EVERY_M: f32 = 1.5;
        let ol = self.graph.lane(o.lane);
        let front = if Self::shared(ol) && ol.from == path.from {
            // También desde la calle: dos giros cortos se separan tan poco que quien espera al final de uno estorba en el otro.
            o.s
        } else {
            // Un camión que ya va por la calle siguiente, o por la otra, puede tener aún la trasera en el giro.
            let mut front = o.s;
            let behind = |t: &LaneId| {
                let inside = *t != NOWHERE && front < o.length;
                front += if inside { self.graph.lane(*t).length } else { 0.0 };
                inside.then_some(*t)
            };
            let turn = o.trail.iter().map_while(behind).find(|t| Self::shared(self.graph.lane(*t)) && self.graph.lane(*t).from == path.from);
            turn.filter(|t| *t != path.id)?;
            front
        };
        let near = |back: f32| Some(path.nearest(self.point_behind(o, back).0)).filter(|(_, apart)| *apart < (me.width + o.width) / 2.0 + 0.3).map(|(s, _)| s);
        let spots = (o.length / EVERY_M).ceil().max(2.0);
        let body: Vec<f32> = (0..=spots as i32).filter_map(|k| near(o.length * k as f32 / spots)).collect();
        // El otro giro puede ser más largo: cuenta también el primer punto de este al que llega su cuerpo.
        let first = body.iter().copied().filter(|s| *s > at).fold(f32::INFINITY, f32::min);
        (!body.is_empty() && front > at).then(|| (front - o.length).min(first) - at)
    }

    /// `me` no puede empezar su giro: ahí sigue la trasera de uno que salió por otro.
    fn tail_in_the_way(&self, me: &Vehicle) -> bool {
        let to_line = self.graph.lane(me.lane).length - me.s;
        let Some(turn) = self.own_turn(me) else { return false };
        self.around(me).any(|o| o.id != me.id && self.twin(me, turn, o).is_some_and(|gap| gap < to_line + IDM_S0))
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
        let shared = Self::shared;
        let (turn, passes) = (self.own_turn(me), passing(me));
        // Dos carriles por delante (conector → salida): cuál es y a cuántos metros empieza.
        let beyond = me.next.map(|n| self.graph.lane(n)).and_then(|n| Some((*n.next_lanes.first()?, lane.length - me.s + n.length))).filter(|(_, at)| *at < LOOKAHEAD_M);
        for o in self.around(me) {
            // El prioritario que adelanta no tiene por líder a un vehículo apartado.
            if o.id == me.id || (passes && aside(o)) || (o.v < 0.1 && self.parked.contains(&o.id) && !self.parked.contains(&me.id)) {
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
            } else if let Some(gap) = turn.filter(|_| shared(ol) || o.s < o.length).and_then(|turn| self.twin(me, turn, o)) {
                // Dos que salen del mismo carril hacia dos carriles vecinos: hasta que se separan del todo, o si vuelven a juntarse.
                consider(gap, o.v);
            } else if let Some((_, at)) = beyond.filter(|(l, _)| *l == o.lane) {
                consider(at + o.s - o.length, o.v);
            }
        }
        // En las calles cortas, como en las glorietas: un camión ocupa tres o cuatro carriles seguidos.
        const SHORT_M: f32 = 14.0;
        let short = |l: &Lane| l.kind == LaneKind::Road && l.length < SHORT_M;
        let tight = short(lane) || me.next.map(|n| self.graph.lane(n)).is_some_and(|n| short(n) || n.next_lanes.first().is_some_and(|o| short(self.graph.lane(*o))));
        if tight || lane.ring.is_some() || lane.gives_way.is_some() || me.next.is_some_and(|n| self.graph.lane(n).ring.is_some()) {
            self.ring_leaders(me, consider);
        }
        best
    }

    /// Metros que ha avanzado el frontal de `v` desde el inicio de `lane`, si sigue en él o acaba de
    /// dejarlo.
    fn past(&self, v: &Vehicle, lane: LaneId) -> Option<f32> {
        let mut front = v.s;
        if v.lane == lane {
            return Some(front);
        }
        for t in v.trail.into_iter().take_while(|t| *t != NOWHERE) {
            front += self.graph.lane(t).length;
            if t == lane {
                return Some(front);
            }
        }
        None
    }

    /// Junto a una glorieta los carriles son cortos: mira varios por delante, también las traseras que
    /// asoman de una salida y a quien se incorpora por otro lado antes de que llegue `me`.
    fn ring_leaders(&self, me: &Vehicle, mut consider: impl FnMut(f32, f32)) {
        const AHEAD_M: f32 = 30.0;
        let (mut at, mut here, mut next) = (-me.s, me.lane, me.next);
        while at < AHEAD_M {
            let l = self.graph.lane(here);
            let join = next.filter(|n| self.graph.lane(*n).ring.is_some());
            for o in self.around(me).filter(|o| o.id != me.id && !(passing(me) && self.stands_aside(o))) {
                if let Some(front) = self.past(o, here).filter(|f| at + f > 0.0 && f - o.length < l.length) {
                    consider(at + front - o.length, o.v);
                }
                let ol = self.graph.lane(o.lane);
                if o.lane != here && join.is_some_and(|n| ol.next_lanes == [n]) {
                    let (mine, theirs) = (at + l.length, ol.length - o.s);
                    if theirs < mine || (theirs == mine && o.id < me.id) {
                        consider(mine - theirs - o.length, o.v);
                    }
                }
            }
            at += l.length;
            let Some(n) = next else { break };
            here = n;
            next = if let [only] = self.graph.lane(n).next_lanes[..] { Some(only) } else { None };
        }
    }

    /// `me`, que llega a una glorieta, no tiene hueco para entrar en el trozo de anillo `after`.
    fn ring_busy(&self, me: &Vehicle, after: LaneId) -> bool {
        /// Lo que se aleja de la entrada el de delante antes de dejar sitio (m).
        const CLEAR_M: f32 = 1.5;
        /// Hueco que hace falta con quien viene por el anillo: metros y segundos.
        const NEAR_M: f32 = 6.0;
        const GAP_S: f32 = 2.0;
        // Detrás de una moto o de un patinete también se está a cuatro metros de la línea, pero no se va a pasar antes que él.
        let behind = |o: &Vehicle| self.around(me).any(|q| q.lane == o.lane && q.s > o.s);
        let exit = |l: &LaneId| self.graph.lane(*l).from.is_some_and(|f| self.graph.lane(f).ring.is_some()) && self.graph.lane(*l).ring.is_none();
        let leaving: Vec<LaneId> = me.next.iter().flat_map(|n| &self.graph.conflicts[n.0 as usize]).copied().filter(exit).collect();
        self.around(me).filter(|o| o.id != me.id).any(|o| {
            if self.past(o, after).is_some_and(|front| front - o.length < CLEAR_M) {
                return true;
            }
            // Sale por el brazo de al lado, y su trasera pasa rozando la entrada.
            if leaving.iter().any(|c| self.past(o, *c).is_some_and(|front| front - o.length < self.graph.lane(*c).length + CLEAR_M)) {
                return true;
            }
            let ol = self.graph.lane(o.lane);
            if ol.ring.is_none() {
                // Por el otro carril del mismo brazo: entran de uno en uno.
                let entering = ol.next_lanes == [after] && Some(o.lane) != me.next;
                let first = ol.gives_way == Some(after) && o.lane != me.lane && o.id < me.id && ol.length - o.s < 4.0 && !self.stands_aside(o) && !behind(o);
                return entering || first;
            }
            // Por el anillo, si no va a salir antes de llegar aquí.
            if o.next.is_some_and(|n| self.graph.lane(n).ring.is_none()) {
                return false;
            }
            let (mut to_go, mut l) = (ol.length - o.s, ol);
            let near = NEAR_M + GAP_S * o.v;
            while let Some(n) = l.ring.filter(|n| *n != after && to_go < near) {
                l = self.graph.lane(n);
                to_go += l.length;
            }
            to_go < near
        })
    }

    /// `me`, que llega a un cruce sin semáforo, tiene que esperar: hay alguien en medio, no cabe a la
    /// salida o le toca antes a otro. Pasa primero el que está más cerca, y quien ya no puede frenar.
    fn crossroads_busy(&self, me: &Vehicle, next: LaneId) -> bool {
        /// Lo que se aleja del cruce la trasera del que pasa antes de dejar sitio (m).
        const CLEAR_M: f32 = 1.0;
        let conflicts = &self.graph.conflicts[next.0 as usize];
        let to_line = |v: &Vehicle| self.graph.lane(v.lane).length - v.s;
        let full = |v: &Vehicle, n: LaneId| self.graph.lane(n).next_lanes.first().is_some_and(|out| self.entry_room(*out, v.lane) < v.length + IDM_S0 + 1.0);
        if full(me, next) {
            return true;
        }
        self.around(me).filter(|o| o.id != me.id).any(|o| {
            if conflicts.iter().any(|c| self.past(o, *c).is_some_and(|front| front - o.length < self.graph.lane(*c).length + CLEAR_M)) && !self.fits_past(me, next, o) {
                return true;
            }
            let Some(n) = o.next.filter(|n| conflicts.contains(n)) else { return false };
            let (mine, theirs) = (to_line(me), to_line(o));
            // Quien se ha apartado para un prioritario no va a pasar: esperarle sería esperarse en corro.
            if self.stands_aside(o) {
                return false;
            }
            if self.graph.lane(o.lane).kind != LaneKind::Road || theirs > yield_range(o.v) || self.parked.contains(&o.id) {
                return false;
            }
            if self.graph.lane(next).wary {
                return !can_stop(o.v, theirs) || (self.turn_of(o) < self.turn_of(me) && !full(o, n) && !self.tail_in_the_way(o));
            }
            !can_stop(o.v, theirs) || ((theirs, o.id) < (mine, me.id) && !full(o, n))
        })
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
        let mut held = Vec::new();
        acc.clear();
        acc.resize(self.vehicles.len(), 0.0);
        let mut lateral = std::mem::take(&mut self.scratch_lateral);
        lateral.clear();
        lateral.resize(self.vehicles.len(), 0.0);
        self.fixed.clear();
        // Los aparcados cuentan como obstáculos fijos para los demás.
        let parked = |under: bool| -> Vec<Obstacle> {
            self.vehicles
                .iter()
                .filter(|v| self.parked.contains(&v.id) && v.v < 0.1)
                // Donde hay dos alturas, solo en la suya.
                .filter(|v| {
                    let lane = self.graph.lane(v.lane);
                    if under { !lane.over.iter().any(|[a, b]| (*a..=*b).contains(&v.s)) } else { !lane.is_roofed(v.s) }
                })
                .flat_map(|v| self.footprint(v).map(|pos| Obstacle { pos, radius: v.width / 2.0, fixed: true }))
                .collect()
        };
        let mix = |own: &[Obstacle], parked: Vec<Obstacle>| -> std::borrow::Cow<[Obstacle]> {
            if parked.is_empty() && own.is_empty() { obstacles.into() } else { obstacles.iter().chain(&parked).chain(own).copied().collect() }
        };
        // Por la superficie y por debajo.
        let levels = [mix(&self.above, parked(false)), mix(&self.under, parked(true))];
        let seen = |me: &Vehicle, graph: &LaneGraph| -> &[Obstacle] { &levels[usize::from(graph.lane(me.lane).goes_under())] };
        self.fixed.extend(levels.iter().flat_map(|l| l.iter()).filter(|o| o.fixed));
        let dodges = if self.fixed.is_empty() {
            Default::default()
        } else {
            self.vehicles.iter().filter(|me| !self.parked.contains(&me.id)).filter_map(|me| Some((me.id, self.dodge(me, seen(me, &self.graph))?))).collect()
        };
        self.dodges = dodges;
        self.gather();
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
                    // En las calles de `turns`, contando también con lo largo que es el otro.
                    let reach = if self.graph.lane(me.lane).arrows { me.length.max((me.length + o.length) / 2.0) } else { me.length };
                    o.id != me.id && o.lateral * me.lateral < 0.0 && (oc[0] - c[0]).powi(2) + (oc[1] - c[1]).powi(2) < (reach + 1.0).powi(2)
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
            let leader = self.leader(me);
            if let Some((gap, vl)) = leader {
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
            if let Some(gap) = self.obstacle_gap(me, seen(me, &self.graph)).filter(|_| !self.parked.contains(&me.id)) {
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
                let exit_full = || me.next.and_then(|c| self.graph.lane(c).next_lanes.first().copied()).is_some_and(|out| self.entry_room(out, me.lane) < me.length + IDM_S0 + 1.0);
                // Lo más caro de mirar, lo último.
                let must_stop = if me.emergency {
                    (to_line < YIELD_RANGE_M && !self.clear_to_cross(ix, me)) || exit_full()
                } else if to_line < YIELD_RANGE_M && self.must_yield(ix, me) {
                    true
                } else {
                    match light {
                        Light::Red => true,
                        // Ámbar: se detiene si puede hacerlo con la deceleración cómoda (IDM_B).
                        Light::Yellow if me.v * me.v / (2.0 * IDM_B) <= to_line.max(0.0) + 0.5 => true,
                        _ => (to_line < YIELD_RANGE_M && self.conflict_blocked(ix, me)) || exit_full(),
                    }
                };
                if must_stop && to_line > -0.2 {
                    a = a.min(idm(v0, to_line.max(0.0), me.v));
                }
            }
            // Glorietas y cruces sin semáforo: si ya no puede frenar antes de la línea, sigue.
            let busy = match (lane.gives_way, me.next) {
                (Some(after), _) => self.ring_busy(me, after),
                (None, Some(n)) if lane.unmarked && lane.length - me.s < yield_range(me.v) && !self.graph.conflicts[n.0 as usize].is_empty() => self.crossroads_busy(me, n),
                _ => false,
            };
            if busy {
                let to_line = lane.length - me.s - 0.3;
                if (-0.3..yield_range(me.v)).contains(&to_line) && can_stop(me.v, lane.length - me.s) {
                    a = a.min(idm(v0, to_line.max(0.0), me.v));
                }
            }
            if let Some(gap) = self.lap_ahead(me, leader) {
                a = a.min(idm(v0, gap.max(0.0), me.v));
                held.push((me.id, gap < lane.length - me.s));
            }
            // Se aparta y se detiene.
            if pull_over {
                a = a.min(if me.v > 0.0 { -PULL_OVER_DECEL } else { 0.0 });
            }
            acc[i] = a.clamp(-MAX_BRAKE, a_max);
        }
        self.crowd_ready = false;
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
                v.trail.rotate_right(1);
                v.trail[0] = v.lane;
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
            // Aparcado en marcha, su sitio es hasta donde llegue: con el destino en un carril que ya ha
            // dejado atrás no frenaría.
            if self.parked.contains(&v.id) && let Some(d) = destinations.get_mut(&v.id) {
                (d.lane, d.s) = (v.lane, v.s);
            }
        }
        for v in &self.vehicles {
            let l = self.graph.lane(v.lane);
            if l.kind == LaneKind::Road && l.length - v.s < 4.0 && v.next.is_some_and(|n| self.graph.lane(n).wary) {
                self.arrived.entry(v.id).or_insert(self.tick);
            } else {
                self.arrived.remove(&v.id);
            }
        }
        // Quien ya puede pasar conserva la vez unos segundos: hasta que entra, los demás tienen que saberlo.
        let now = self.tick;
        self.held.retain(|_, h| h[1] + HELD_TICKS >= now);
        for (id, here) in held {
            let h = self.held.entry(id).or_insert([now, now, 0]);
            h[1] = now;
            if here {
                h[2] = now;
            }
        }
        self.try_another_way();
        self.scratch_acc = acc;
        self.scratch_lateral = lateral;
        self.tick += 1;
    }

    /// Posición (x, z) y dirección de un punto del vehículo a `back` metros detrás del frontal,
    /// siguiendo el carril y los anteriores mientras no haya duda de por dónde vino.
    pub fn point_behind(&self, v: &Vehicle, back: f32) -> ([f32; 2], [f32; 2]) {
        let mut lane = self.graph.lane(v.lane);
        let mut s = v.s - back;
        let mut trail = v.trail.into_iter().filter(|t| *t != NOWHERE);
        while s < 0.0 {
            let Some(prev) = trail.next().or(lane.prev) else { break };
            lane = self.graph.lane(prev);
            s += lane.length;
        }
        let (p, d) = if s >= 0.0 {
            lane.pose_at(s)
        } else {
            // Recién puesto, pudo venir por varios carriles: la trasera se extrapola en línea recta desde el inicio.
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
        let circles: Vec<Vec<[f32; 2]>> = self.vehicles.iter().map(|v| self.circles(v)).collect();
        // Uno por un puente y otro por debajo, aunque sea solo con la cola, no se tocan.
        let level = |v: &Vehicle, spots: &[[f32; 2]]| spots.iter().any(|[a, b]| a - LEVEL_EDGE_M < v.s && v.s - v.length - LEVEL_EDGE_M < *b);
        let apart = |a: &Vehicle, b: &Vehicle| {
            let (la, lb) = (self.graph.lane(a.lane), self.graph.lane(b.lane));
            level(a, &la.roof) && level(b, &lb.over) || level(a, &la.over) && level(b, &lb.roof)
        };
        // Solo se comparan los que comparten alguna casilla del plano.
        const CELL_M: f32 = 24.0;
        let mut cells: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
        for (i, spots) in circles.iter().enumerate() {
            let r = self.vehicles[i].width / 2.0;
            let edge = |k: usize| spots.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[k] - r), b.max(p[k] + r)));
            let cell = |v: f32| (v / CELL_M).floor() as i32;
            let ((x0, x1), (z0, z1)) = (edge(0), edge(1));
            (cell(x0)..=cell(x1)).for_each(|x| (cell(z0)..=cell(z1)).for_each(|z| cells.entry((x, z)).or_default().push(i)));
        }
        let mut pairs: Vec<(usize, usize)> = cells.values().flat_map(|c| c.iter().enumerate().flat_map(move |(k, i)| c[k + 1..].iter().map(move |j| (*i, *j)))).collect();
        pairs.sort_unstable();
        pairs.dedup();
        #[cfg(test)]
        if self.all_eyes {
            pairs = (0..circles.len()).flat_map(|i| (i + 1..circles.len()).map(move |j| (i, j))).collect();
        }
        let mut out = Vec::new();
        {
            for (i, j) in pairs {
                let rr = (self.vehicles[i].width + self.vehicles[j].width) / 2.0 - 0.05;
                let hit = circles[i].iter().any(|a| circles[j].iter().any(|b| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) < rr * rr));
                if hit && !apart(&self.vehicles[i], &self.vehicles[j]) {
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

    /// Mirando solo a los de cerca, la simulación sale idéntica, bit a bit, que mirando a todos: con autobuses, con
    /// prioritarios, con coches aparcados que hay que rodear y con distritos dormidos.
    #[test]
    fn looking_only_nearby_changes_nothing() {
        let mut far = 0;
        for root in ["../../ciudades", "../../tools/ciudades"].iter().flat_map(|d| std::fs::read_dir(d).unwrap()).map(|e| e.unwrap().path()).filter(|p| p.join("city.toml").is_file()) {
            let city = City::load(&root).unwrap();
            for n in 0..city.networks.len() {
                let graph = LaneGraph::network(&city, n);
                let cars = city.networks[n].iter().map(|z| city.zones[*z].cars).sum::<usize>().clamp(0, 400);
                let mut two = [false, true].map(|all_eyes| {
                    let mut sim = TrafficSim::new(graph.clone(), cars, 7);
                    sim.all_eyes = all_eyes;
                    for id in 0..sim.vehicles.len() as u32 {
                        match id % 11 {
                            3 => sim.resize(id, 11.2, 2.54),
                            5 => sim.resize(id, 2.3, 1.1),
                            _ => {}
                        }
                    }
                    sim
                });
                // Media vuelta sin nada raro; luego, sirenas y averías.
                for t in 0..64 * 50 {
                    if t == 64 * 12 {
                        for sim in &mut two {
                            let at = sim.vehicles.first().map(|v| sim.pose(v).0);
                            (1..6).for_each(|id| sim.set_emergency(id, true));
                            (20..23).for_each(|id| sim.park(id));
                            if let Some(p) = at { sim.spawn_emergency(p, 40.0); }
                        }
                    }
                    let [a, b] = &mut two;
                    a.step(1.0 / 64.0, &[]);
                    b.step(1.0 / 64.0, &[]);
                    let look = |s: &TrafficSim| s.vehicles.iter().map(|v| (v.id, v.lane, v.next, v.s.to_bits(), v.v.to_bits(), v.lateral.to_bits())).collect::<Vec<_>>();
                    assert!(look(a) == look(b), "{}, red {n}, paso {t}", city.id);
                    if t % 32 == 0 {
                        assert_eq!(a.collisions(), b.collisions(), "{}, red {n}, paso {t}", city.id);
                    }
                }
                far += two[0].vehicles.len();
            }
        }
        assert!(far > 100, "{far} coches");
    }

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
    /// Las redes con calles a mano de las ciudades instaladas, como las usa el juego.
    fn drawn() -> Vec<(City, usize)> {
        use city_proto::city::{cities_dir, installed};
        let open = |id: String| {
            let city = City::load(&cities_dir().join(&id)).unwrap();
            let free: Vec<usize> = (0..city.networks.len()).filter(|n| city.networks[*n].iter().any(|z| city.zones[*z].is_free() && !city.zones[*z].is_quiet())).collect();
            free.into_iter().map(move |n| (city.clone(), n))
        };
        let all: Vec<_> = installed().into_iter().flat_map(open).collect();
        assert!(!all.is_empty());
        all
    }

    fn cars(city: &City, network: usize) -> usize {
        city.networks[network].iter().map(|z| city.zones[*z].cars).sum()
    }

    /// El de la ciudad de ejemplo, que siempre está.
    fn example() -> LaneGraph {
        let (city, network) = drawn().into_iter().find(|d| d.0.id == "ejemplo").expect("falta ciudades/ejemplo");
        LaneGraph::network(&city, network)
    }

    /// Sin enlaces, la red de un distrito es la suya, igual que la que se dibuja.
    #[test]
    fn a_lone_district_is_its_own_network() {
        let (city, network) = drawn().into_iter().find(|d| d.0.id == "ejemplo").unwrap();
        let (a, b) = (LaneGraph::network(&city, network), LaneGraph::of(&city.zones[1]));
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
        let (a, b) = (LaneGraph::network(&city, 0), LaneGraph::of(&city.zones[0]));
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }

    #[test]
    fn drawn_streets_are_connected_right_hand_and_signalized() {
        for (city, network) in drawn() {
            let g = LaneGraph::network(&city, network);
            let maps: Vec<&StreetMap> = city.networks[network].iter().filter_map(|z| city.zones[*z].streets.as_ref()).collect();
            let city = &city.id;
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
            for n in maps.iter().flat_map(|m| &m.nodes).filter(|n| n.lights) {
                let lit = g.intersections.iter().any(|i| i.signalized && (i.center[0] - n.at[0]).hypot(i.center[1] - n.at[1]) < 0.1);
                assert!(lit, "{city}: semáforo en {:?}", n.at);
            }
            // Conducción por la derecha: la marquesina queda a la derecha de su carril.
            let places: Vec<_> = maps.iter().flat_map(|m| &m.bus_stops).collect();
            assert_eq!(g.bus_stops.len(), places.len());
            for (stop, drawn) in g.bus_stops.iter().zip(places) {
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
        let runs: Vec<_> = drawn()
            .into_iter()
            .flat_map(|(c, n)| c.bus_routes(n).into_iter().flat_map(|(_, route)| [0, 1, 7, 9].map(|seed| (LaneGraph::network(&c, n), route.clone(), cars(&c, n) + 2, seed))).collect::<Vec<_>>())
            .map(|(graph, route, cars, seed)| std::thread::spawn(move || bus_run(graph, &route, cars, seed)))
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
        for (graph, cars) in grid.into_iter().chain(drawn().into_iter().map(|(c, n)| (LaneGraph::network(&c, n), cars(&c, n)))) {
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
        for (city, network) in drawn() {
            let (graph, cars) = (LaneGraph::network(&city, network), cars(&city, network));
            for seed in [1, 2, 3, 4, 6, 42] {
                let mut sim = TrafficSim::new(graph.clone(), cars, seed);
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
                        late += sim.vehicles.iter().map(|v| v.v).sum::<f32>() / 64.0 / cars as f32;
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

    /// La dotación baja con la patrulla aún en marcha: se para igual, aunque al frenar cambie de carril.
    #[test]
    fn a_patrol_parked_on_the_move_stops() {
        for k in 0..12 {
            let mut sim = TrafficSim::new(example(), 0, k);
            let id = sim.spawn_emergency([340.0, 138.5], 40.0).unwrap();
            let me = |sim: &TrafficSim| sim.vehicles[sim.index_of(id).unwrap()];
            // Lanzada, y tan cerca del final del carril que no le da tiempo a pararse en él.
            let mut ticks = 0;
            while {
                let v = me(&sim);
                v.v < 5.0 || sim.graph.lane(v.lane).length - v.s > 0.6 * v.v * v.v / (2.0 * MAX_BRAKE)
            } {
                sim.step(1.0 / 64.0, &[]);
                ticks += 1;
                assert!(ticks < 64 * 120, "{k}: no llega lanzada a ningún cruce");
            }
            let (from, v) = (me(&sim), me(&sim).v);
            sim.park(id);
            let mut ran = 0.0;
            for _ in 0..64 * 4 {
                sim.step(1.0 / 64.0, &[]);
                ran += me(&sim).v / 64.0;
            }
            assert_ne!(me(&sim).lane, from.lane, "{k}: el caso es cambiar de carril");
            assert!(me(&sim).v < 0.05 && ran < v * v / (2.0 * MAX_BRAKE) + 0.5, "{k}: aparcada a {v:.1} m/s, a los 4 s va a {:.1} y lleva {ran:.1} m", me(&sim).v);
            assert!(sim.to_destination(id).is_some_and(|d| d.abs() < 0.5), "{k}: ya está donde tiene que estar");
        }
    }

    /// El camino de una patrulla es seguido, va por la calzada, llega, y dar la
    /// vuelta sale más largo que seguir de frente.
    #[test]
    fn road_routes_are_continuous_and_arrive() {
        for graph in drawn().iter().map(|(c, n)| LaneGraph::network(c, *n)).chain([LaneGraph::district(DistrictCoord::new(0, 0))]) {
            let sim = TrafficSim::new(graph, 0, 1);
            let roads: Vec<&Lane> = sim.graph.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.length > 20.0).collect();
            for (i, from) in roads.iter().enumerate().step_by(5) {
                let to = roads[(i * 7 + 3) % roads.len()];
                let (a, dir) = from.pose_at(from.length * 0.4);
                let b = to.pose_at(to.length * 0.6).0;
                let under = |l: &Lane, s: f32| l.is_roofed(s);
                let (from_at, to_at) = ((a, under(from, from.length * 0.4)), (b, under(to, to.length * 0.6)));
                let path = sim.road_route_from(from_at, dir, to_at, 5000.0).expect("hay camino");
                let end = path.last().copied().unwrap_or(a);
                assert!((end[0] - b[0]).hypot(end[1] - b[1]) < GOAL_NEAR_M, "llega a {b:?}: {end:?}");
                let mut before = a;
                for p in &path {
                    assert!((p[0] - before[0]).hypot(p[1] - before[1]) < 12.0, "salto de {before:?} a {p:?}");
                    before = *p;
                }
                let short = sim.road_route_from(from_at, dir, to_at, 40.0).unwrap();
                assert!(short.len() as f32 * ROUTE_STEP_M <= 44.0, "se corta a los 40 m");
            }
        }
    }

    /// Glorieta con una avenida que la cruza y una calle de dos carriles que sale hacia el suroeste.
    fn roundabout() -> LaneGraph {
        let text = r#"
            block = []
            [[node]]
            id = "o"
            at = [-110.0, -9.2]
            [[node]]
            id = "g"
            at = [0.0, 0.0]
            roundabout = 16.0
            [[node]]
            id = "e"
            at = [110.0, -6.0]
            [[node]]
            id = "r"
            at = [-12.2, 25.0]
            arm_of = "g"
            [[node]]
            id = "s"
            at = [-69.5, 68.0]
            [[street]]
            name = "Avenida"
            through = ["o", "g", "e"]
            stop_before = [0.0, 28.0, 0.0]
            lanes = [3.15, 6.7]
            speed = 11.0
            [[street]]
            name = "Rampa"
            through = ["r", "s"]
            stop_before = [0.0, 0.0]
            lanes = [2.45, 5.85]
            speed = 11.0
        "#;
        LaneGraph::from_streets(&toml::from_str(text).unwrap())
    }

    /// Glorieta pequeña, con la entrada y la salida de cada brazo pegadas: quien entra espera a que pase también la trasera del
    /// camión que acaba de salir.
    #[test]
    fn whoever_enters_a_roundabout_minds_the_tail_of_whoever_leaves() {
        let map: StreetMap = toml::from_str(
            r#"
            block = []
            node = [
                { id = "g", at = [0.0, 0.0], roundabout = 11.0 }, { id = "w", at = [-33.5, 18.7] }, { id = "ww", at = [-90.0, 50.0] },
                { id = "n", at = [-28.8, -5.7] }, { id = "nn", at = [-80.0, -18.0] }, { id = "e", at = [60.0, 0.0] },
            ]
            street = [
                { name = "larga", through = ["ww", "w", "g", "e"], stop_before = [0.0, 0.0, 18.0, 0.0], lanes = [1.4], speed = 7.0 },
                { name = "corta", through = ["nn", "n", "g"], stop_before = [0.0, 0.0, 18.0], lanes = [1.4], speed = 5.5, one_way = true },
            ]
            "#,
        )
        .unwrap();
        let graph = LaneGraph::from_streets(&map);
        let mut arms = 0;
        for arm in graph.lanes.iter().filter(|l| l.gives_way.is_some()) {
            let entry = arm.next_lanes[0];
            let Some(exit) = graph.conflicts[entry.0 as usize].iter().copied().find(|c| graph.lane(*c).ring.is_none() && graph.lane(*c).from.is_some_and(|f| graph.lane(f).ring.is_some())) else { continue };
            arms += 1;
            let out = graph.lane(exit).next_lanes[0];
            for (s, waits) in [(3.0, true), (11.0, false)] {
                let mut sim = TrafficSim::new(graph.clone(), 0, 1);
                let id = sim.add_vehicle(arm.id, arm.length - 2.0, 4.3, 1.8, f32::INFINITY);
                sim.add_vehicle(out, s, 9.2, 2.54, 12.0);
                sim.vehicles[1].trail[0] = exit;
                let me = sim.index_of(id).unwrap();
                sim.vehicles[me].next = Some(entry);
                assert_eq!(sim.ring_busy(&sim.vehicles[me], arm.gives_way.unwrap()), waits, "el camión, a {s} m de la salida");
            }
        }
        assert!(arms > 0, "ninguna entrada roza una salida");
    }

    /// El anillo es una vuelta cerrada hacia la izquierda de quien va por él, y desde cada brazo se
    /// llega a todos, también al mismo.
    #[test]
    fn a_roundabout_is_a_one_way_ring() {
        let g = roundabout();
        let ring: Vec<&Lane> = g.lanes.iter().filter(|l| l.ring.is_some()).collect();
        assert_eq!(ring.len(), 6, "una salida y una entrada por brazo");
        let around: f32 = ring.iter().map(|l| l.length).sum();
        assert!((around - 2.0 * std::f32::consts::PI * 16.0).abs() < 0.3, "{around}");
        for l in &ring {
            let (p, d) = l.pose_at(l.length / 2.0);
            assert!((p[0].hypot(p[1]) - 16.0).abs() < 0.1 && p[0] * d[1] - p[1] * d[0] < -15.0, "gira al revés en {p:?}");
        }
        let sim = TrafficSim::new(g.clone(), 0, 1);
        let ins: Vec<&Lane> = g.lanes.iter().filter(|l| l.gives_way.is_some()).collect();
        assert_eq!(ins.len(), 6);
        for from in &ins {
            for to in g.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.gives_way.is_none()) {
                assert!(sim.shortest_path(from.id, 0.0, to.id).is_some(), "de {:?} a {:?}", from.id, to.id);
            }
        }
        // Nadie atraviesa la isleta ni gira en seco.
        for l in g.lanes.iter().filter(|l| l.kind != LaneKind::Road) {
            for w in l.waypoints.windows(3).filter(|_| l.kind != LaneKind::UTurn) {
                let (a, b) = ([w[1][0] - w[0][0], w[1][1] - w[0][1]], [w[2][0] - w[1][0], w[2][1] - w[1][1]]);
                let (la, lb) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
                let turn = (a[0] * b[1] - a[1] * b[0]).abs() / (la * lb) / ((la + lb) / 2.0);
                assert!(turn < 1.0 / 5.0, "curva de {:.1} m de radio en {:?}", 1.0 / turn, w[1]);
                assert!(w[1][0].hypot(w[1][1]) > 14.5, "por la isleta: {:?}", w[1]);
            }
        }
    }

    /// La salida que iba a tomar está tapada: espera un rato y tira por la otra.
    #[test]
    fn who_finds_the_way_full_takes_another() {
        let map: StreetMap = toml::from_str(
            r#"
            block = []
            node = [{ id = "o", at = [0.0, 0.0] }, { id = "a", at = [100.0, 0.0] }, { id = "e", at = [200.0, 0.0] }, { id = "s", at = [100.0, 100.0] }]
            street = [
                { name = "recta", through = ["o", "a", "e"], stop_before = [0.0, 9.0, 0.0], lanes = [1.6], speed = 8.0 },
                { name = "bocacalle", through = ["a", "s"], stop_before = [9.0, 0.0], lanes = [1.6], speed = 8.0 },
            ]
            "#,
        )
        .unwrap();
        let g = LaneGraph::from_streets(&map);
        let road = |from: [f32; 2], to: [f32; 2]| g.lanes.iter().find(|l| l.kind == LaneKind::Road && (l.pose_at(0.0).0[0] - from[0]).hypot(l.pose_at(0.0).0[1] - from[1]) < 12.0 && (l.pose_at(f32::INFINITY).0[0] - to[0]).hypot(l.pose_at(f32::INFINITY).0[1] - to[1]) < 12.0).unwrap().id;
        let (come, straight, side) = (road([0.0, 0.0], [100.0, 0.0]), road([100.0, 0.0], [200.0, 0.0]), road([100.0, 0.0], [100.0, 100.0]));
        let mut sim = TrafficSim::new(g.clone(), 2, 1);
        let ahead = *g.lane(come).next_lanes.iter().find(|n| g.lane(**n).next_lanes.first() == Some(&straight)).unwrap();
        let length = g.lane(come).length;
        (sim.vehicles[0].lane, sim.vehicles[0].s, sim.vehicles[0].next) = (straight, 5.0, None);
        (sim.vehicles[1].lane, sim.vehicles[1].s, sim.vehicles[1].next) = (come, length - 20.0, Some(ahead));
        let mut took = None;
        for t in 0..64 * 40 {
            // El de delante, averiado a la entrada.
            (sim.vehicles[0].lane, sim.vehicles[0].s, sim.vehicles[0].v) = (straight, 5.0, 0.0);
            sim.step(1.0 / 64.0, &[]);
            assert!(sim.collisions().is_empty());
            if took.is_none() && sim.vehicles[1].lane == side {
                took = Some(t / 64);
            }
        }
        assert!(took.is_some_and(|s| (15..35).contains(&s)), "tarda {took:?} s");
    }

    /// Dos que salen del mismo carril por giros distintos, y el de delante se para: el otro lo ve donde está su cuerpo, no donde
    /// diría la cuenta de metros.
    #[test]
    fn whoever_left_by_another_turn_is_not_run_over() {
        let turn = LaneKind::Connector { intersection: 0 };
        // Los carriles, del 0 al último: por el 0 llegan los dos, el 1 es el giro de quien viene y el 2, el de quien se para.
        let check = |what: &str, lanes: &[&[[f32; 2]]], next: &[&[u32]], (length, width): (f32, f32), stopped: (u32, f32, &[u32]), comes: (u32, f32, f32, u32)| {
            let mut lanes: Vec<Lane> = lanes.iter().enumerate().map(|(k, pts)| Lane::new(k as u32, if k == 1 || k == 2 { turn } else { LaneKind::Road }, pts.to_vec(), 12.0)).collect();
            lanes.iter_mut().zip(next).for_each(|(l, n)| l.next_lanes = n.iter().map(|n| LaneId(*n)).collect());
            (lanes[1].from, lanes[2].from) = (Some(LaneId(0)), Some(LaneId(0)));
            let none = vec![Vec::new(); lanes.len()];
            let intersections = vec![Intersection { center: [0.0, 8.0], signalized: false, approaches: Vec::new() }];
            let graph = LaneGraph { conflicts: none, laps: vec![Vec::new(); lanes.len()], lanes, intersections, ..Default::default() };
            let mut sim = TrafficSim::new(graph, 2, 1);
            sim.resize(1, length, width);
            let mut trail = [NOWHERE; 4];
            trail.iter_mut().zip(stopped.2).for_each(|(t, l)| *t = LaneId(*l));
            let still = Vehicle { lane: LaneId(stopped.0), s: stopped.1, v: 0.0, next: sim.graph.lane(LaneId(stopped.0)).next_lanes.first().copied(), trail, ..sim.vehicles[1] };
            (sim.vehicles[0].lane, sim.vehicles[0].s, sim.vehicles[0].v, sim.vehicles[0].next) = (LaneId(comes.0), comes.1, comes.2, Some(LaneId(comes.3)));
            for _ in 0..64 * 30 {
                sim.vehicles[1] = still;
                sim.step(1.0 / 64.0, &[]);
                assert!(sim.collisions().is_empty(), "{what}: choca a {:.1} m de {:?}", sim.vehicles[0].s, sim.vehicles[0].lane);
            }
            assert!(sim.vehicles[0].v < 0.1, "{what}: no espera");
        };
        let truck = (11.2, 2.54);
        check("por un giro más largo", &[&[[0.0, -20.0], [0.0, 0.0]], &[[0.0, 0.0], [0.0, 30.0]], &[[0.0, 0.0], [6.0, 6.0], [6.0, 18.0], [-4.0, 22.0]], &[[-4.0, 22.0], [-14.0, 26.0]], &[[0.0, 30.0], [0.0, 50.0]]], &[&[1, 2], &[4], &[3], &[0], &[0]], truck, (3, 3.0, &[2]), (1, 5.0, 0.0, 4));
        check("ya dos calles más allá", &[&[[0.0, -20.0], [0.0, 0.0]], &[[0.0, 0.0], [0.0, 16.0]], &[[0.0, 0.0], [0.5, 5.0], [3.0, 9.0]], &[[3.0, 9.0], [7.0, 13.0]], &[[0.0, 16.0], [0.0, 50.0]], &[[7.0, 13.0], [27.0, 33.0]]], &[&[1, 2], &[4], &[3], &[5], &[0], &[0]], truck, (5, 1.0, &[3, 2]), (0, 8.0, 0.0, 1));
        check("al final de un giro corto", &[&[[0.0, -80.0], [0.0, 0.0]], &[[0.0, 0.0], [0.5, 4.5], [3.0, 9.0]], &[[0.0, 0.0], [0.0, 9.0]], &[[0.0, 9.0], [0.0, 60.0]], &[[3.0, 9.0], [30.0, 40.0]]], &[&[1, 2], &[4], &[3], &[0], &[0]], (4.5, 1.8), (2, 8.0, &[0]), (0, 10.0, 12.0, 1));
    }

    /// A quien frena para ceder el paso no se le olvida en el último palmo: el otro ya ha arrancado.
    #[test]
    fn whoever_can_still_stop_does_stop() {
        let map = toml::from_str(
            r#"
            block = []
            node = [{ id = "x", at = [0.0, 0.0] }, { id = "w", at = [-50.0, 0.0] }, { id = "e", at = [50.0, 0.0] }, { id = "n", at = [0.0, -50.0] }, { id = "s", at = [0.0, 50.0] }]
            street = [
                { name = "a", through = ["w", "x", "e"], stop_before = [0.0, 5.0, 0.0], lanes = [1.6], speed = 8.0 },
                { name = "b", through = ["n", "x", "s"], stop_before = [0.0, 5.0, 0.0], lanes = [1.6], speed = 8.0 },
            ]
            "#,
        )
        .unwrap();
        let graph = LaneGraph::from_streets(&map);
        let straight = |from: [f32; 2]| {
            let l = graph.lanes.iter().find(|l| l.kind == LaneKind::Road && l.length > 20.0 && l.unmarked && (l.waypoints[0][0] - from[0]).hypot(l.waypoints[0][1] - from[1]) < 3.0).unwrap();
            let d = l.pose_at(l.length).1;
            let ahead = |n: &&LaneId| { let e = graph.lane(**n).pose_at(1e9).1; e[0] * d[0] + e[1] * d[1] > 0.9 };
            (l, *l.next_lanes.iter().find(ahead).unwrap())
        };
        let ((a, across), (b, along)) = (straight([-50.0, 0.0]), straight([0.0, -50.0]));
        assert!(graph.conflicts[across.0 as usize].contains(&along));
        // Uno espera en su línea y le toca; el otro llega a 2,3 m/s con lo justo para parar.
        for gap in [0.34, 0.37, 0.4, 0.45, 0.5] {
            let mut sim = TrafficSim::new(graph.clone(), 0, 1);
            for (lane, next, back, v) in [(a, across, 0.1, 0.0), (b, along, gap, 2.3)] {
                let id = sim.add_vehicle(lane.id, lane.length - back, 4.5, 1.8, f32::INFINITY);
                let i = sim.index_of(id).unwrap();
                (sim.vehicles[i].next, sim.vehicles[i].v) = (Some(next), v);
            }
            for _ in 0..64 * 8 {
                sim.step(1.0 / 64.0, &[]);
                assert!(sim.collisions().is_empty(), "chocan con {gap} m");
            }
        }
    }

    /// Quien sale de un cruce con luz a una calle más corta que él se queda con la trasera dentro: el siguiente la espera.
    #[test]
    fn the_tail_left_inside_a_crossing_is_not_hit() {
        let map = toml::from_str(
            r#"
            block = []
            node = [{ id = "o", at = [-50.0, 0.0] }, { id = "a", at = [0.0, 0.0], lights = true }, { id = "b", at = [12.0, 0.0] }, { id = "e", at = [62.0, 0.0] },
                    { id = "na", at = [-11.0, -50.0] }, { id = "sa", at = [-11.0, 50.0] }, { id = "sb", at = [23.0, 50.0] }]
            street = [
                { name = "larga", through = ["o", "a", "b", "e"], stop_before = [0.0, 4.5, 4.5, 0.0], lanes = [1.6], speed = 8.0 },
                { name = "calle a", through = ["na", "a", "sa"], stop_before = [0.0, 4.5, 0.0], lanes = [1.6], speed = 8.0 },
                { name = "calle b", through = ["b", "sb"], stop_before = [4.5, 0.0], lanes = [1.6], speed = 8.0 },
            ]
            "#,
        )
        .unwrap();
        let graph = LaneGraph::from_streets(&map);
        for seed in 1..=6 {
            let mut sim = TrafficSim::new(graph.clone(), 18, seed);
            for t in 0..64 * 200 {
                sim.step(1.0 / 64.0, &[]);
                assert!(sim.collisions().is_empty(), "semilla {seed}, a los {:.1} s: {:?}", t as f32 / 64.0, sim.collisions());
            }
        }
    }

    /// Dos cruces a doce metros: entre ellos cabe un coche por sentido, con la trasera asomando al cruce de atrás. Dos que
    /// salen uno por cada punta no se esperan el uno al otro para siempre.
    #[test]
    fn two_tails_in_a_very_short_street_do_not_lock_it() {
        let map = toml::from_str(
            r#"
            block = []
            node = [{ id = "o", at = [-60.0, 0.0] }, { id = "a", at = [0.0, 0.0] }, { id = "b", at = [12.0, 0.0] }, { id = "e", at = [72.0, 0.0] },
                    { id = "na", at = [0.0, -60.0] }, { id = "sb", at = [12.0, 60.0] }]
            street = [
                { name = "larga", through = ["o", "a", "b", "e"], stop_before = [0.0, 3.5, 3.5, 0.0], lanes = [1.6], speed = 8.0 },
                { name = "calle a", through = ["na", "a"], stop_before = [0.0, 3.5], lanes = [1.6], speed = 8.0 },
                { name = "calle b", through = ["b", "sb"], stop_before = [3.5, 0.0], lanes = [1.6], speed = 8.0 },
            ]
            "#,
        )
        .unwrap();
        let graph = LaneGraph::from_streets(&map);
        for seed in 1..=12 {
            let mut sim = TrafficSim::new(graph.clone(), 10, seed);
            for t in 0..64 * 240 {
                sim.step(1.0 / 64.0, &[]);
                assert!(sim.collisions().is_empty(), "semilla {seed}, a los {:.1} s: {:?}", t as f32 / 64.0, sim.collisions());
                let worst = sim.vehicles.iter().map(|v| (sim.waiting_s(v.id) as u32, v.id, v.lane, v.s)).max_by_key(|w| w.0).unwrap();
                assert!(worst.0 < 60, "semilla {seed}, a los {:.1} s: {worst:?}", t as f32 / 64.0);
            }
        }
    }

    /// Al darle a un coche las medidas de un camión no se le echa encima de nadie: ni del que va detrás o delante, ni
    /// del que cruza.
    #[test]
    fn a_car_turned_into_a_truck_finds_room() {
        let mut lanes = vec![Lane::new(0, LaneKind::Road, vec![[0.0, -40.0], [0.0, 40.0]], 10.0), Lane::new(1, LaneKind::Road, vec![[-40.0, 0.0], [40.0, 0.0]], 10.0)];
        lanes.iter_mut().for_each(|l| l.next_lanes = vec![l.id]);
        let laps = laps(&lanes, &[Vec::new(), Vec::new()]);
        let graph = LaneGraph { conflicts: vec![Vec::new(); 2], laps, lanes, ..Default::default() };
        let mut crowded = 0;
        for seed in 0..200 {
            let mut sim = TrafficSim::new(graph.clone(), 6, seed);
            let before = sim.vehicles.clone();
            for id in 0..3 {
                sim.resize(id, 11.2, 2.54);
            }
            assert!(sim.collisions().is_empty(), "semilla {seed}: {:?}", sim.vehicles);
            crowded += sim.vehicles.iter().zip(&before).any(|(a, b)| a.lane != b.lane || a.s != b.s.max(a.length)) as u32;
        }
        assert!(crowded > 5, "a casi ninguno le hacía falta: {crowded}");
    }

    /// Quien da la vuelta en una calle corta vuelve a pasar pegado a su principio: el que entra en ella espera a que quite la
    /// trasera de ahí.
    #[test]
    fn a_turn_back_over_its_own_short_street_is_not_run_over() {
        let inside = LaneKind::Connector { intersection: 0 };
        let mut lanes = vec![
            Lane::new(0, LaneKind::Road, vec![[-60.0, 0.0], [0.0, 0.0]], 10.0),
            Lane::new(1, LaneKind::Road, vec![[0.0, 0.0], [10.0, 0.0]], 10.0),
            Lane::new(2, inside, vec![[10.0, 0.0], [12.0, 1.5], [12.0, 4.0], [9.0, 5.0], [5.0, 3.5], [3.0, 1.8], [3.0, -1.5]], 6.0),
            Lane::new(3, LaneKind::Road, vec![[3.0, -1.5], [3.0, -40.0]], 10.0),
            Lane::new(4, LaneKind::Road, vec![[10.0, 0.0], [60.0, 0.0]], 10.0),
        ];
        for (l, next) in [(0, vec![1]), (1, vec![2, 4]), (2, vec![3]), (3, vec![0]), (4, vec![0])] {
            lanes[l].next_lanes = next.into_iter().map(LaneId).collect();
        }
        lanes[2].from = Some(LaneId(1));
        let laps = laps(&lanes, &vec![Vec::new(); 5]);
        let with = |a: usize, b: u32| laps[a].iter().filter(|l| l.other == LaneId(b) && l.width == 0).map(|l| l.mine).collect::<Vec<_>>();
        assert!(with(1, 2).iter().all(|m| m[0] >= 0.0 && m[1] < 7.0) && !with(1, 2).is_empty(), "{:?}", with(1, 2));
        assert!(with(0, 1).is_empty() && with(1, 4).is_empty() && with(2, 3).is_empty(), "donde empalman no hay nada que ordenar");
        let intersections = vec![Intersection { center: [10.0, 2.0], signalized: false, approaches: Vec::new() }];
        let graph = LaneGraph { conflicts: vec![Vec::new(); 5], laps, lanes, intersections, ..Default::default() };
        let mut sim = TrafficSim::new(graph, 2, 1);
        sim.resize(1, 7.4, 2.05);
        let turned = Vehicle { lane: LaneId(3), s: 3.0, v: 0.0, next: Some(LaneId(0)), trail: [LaneId(2), LaneId(1), NOWHERE, NOWHERE], ..sim.vehicles[1] };
        (sim.vehicles[0].lane, sim.vehicles[0].s, sim.vehicles[0].next) = (LaneId(0), 10.0, Some(LaneId(1)));
        for _ in 0..64 * 30 {
            sim.vehicles[1] = turned;
            sim.step(1.0 / 64.0, &[]);
            assert!(sim.collisions().is_empty(), "choca a {:.1} m de {:?}", sim.vehicles[0].s, sim.vehicles[0].lane);
        }
        assert!(sim.vehicles[0].v < 0.1 && sim.vehicles[0].lane == LaneId(0) && sim.vehicles[0].s > 50.0, "espera cerca: {:.1} m de {:?}", sim.vehicles[0].s, sim.vehicles[0].lane);
    }

    /// Dos cruces pegados, uno con semáforo y otro sin él, y tres calles: con mucho tráfico se va despacio, pero no se queda
    /// nadie esperando a quien le espera a él.
    #[test]
    fn two_crossings_side_by_side_do_not_lock_up() {
        let plans = [
            // A 14 m, con los pies cruzados.
            (r#"node = [{ id = "o", at = [-50.0, 0.0] }, { id = "a", at = [0.0, 0.0], lights = true }, { id = "b", at = [14.0, 0.0] }, { id = "e", at = [64.0, 0.0] }, { id = "sa", at = [17.0, 50.0] }, { id = "sb", at = [-3.0, 50.0] }]"#, 4.0, 1.6, 11),
            // A 8,5 m.
            (r#"node = [{ id = "o", at = [-50.0, 0.0] }, { id = "a", at = [0.0, 0.0] }, { id = "b", at = [8.5, 0.0], lights = true }, { id = "e", at = [58.5, 0.0] }, { id = "sa", at = [-19.0, 50.0] }, { id = "sb", at = [27.5, 50.0] }]"#, 2.5, 2.0, 19),
        ];
        for (nodes, trim, lane, cars) in plans {
            let text = format!(
                r#"
                block = []
                {nodes}
                street = [
                    {{ name = "larga", through = ["o", "a", "b", "e"], stop_before = [0.0, {trim:.1}, {trim:.1}, 0.0], lanes = [{lane:.1}], speed = 8.0 }},
                    {{ name = "una", through = ["a", "sa"], stop_before = [{trim:.1}, 0.0], lanes = [{lane:.1}], speed = 8.0 }},
                    {{ name = "otra", through = ["b", "sb"], stop_before = [{trim:.1}, 0.0], lanes = [{lane:.1}], speed = 8.0 }},
                ]
                "#
            );
            let graph = LaneGraph::from_streets(&toml::from_str(&text).unwrap());
            for seed in 1..=3 {
                let mut sim = TrafficSim::new(graph.clone(), cars, seed);
                let mut last_minute = 0.0;
                for t in 0..64 * 200 {
                    sim.step(1.0 / 64.0, &[]);
                    assert!(sim.collisions().is_empty(), "a {trim} m, semilla {seed}, tick {t}: {:?}", sim.collisions());
                    if t >= 64 * 140 {
                        last_minute += sim.vehicles.iter().map(|v| v.v).sum::<f32>() / 64.0 / sim.vehicles.len() as f32;
                    }
                }
                assert!(last_minute > 25.0, "a {trim} m, semilla {seed}: {last_minute:.0} m por coche en el último minuto");
            }
        }
    }

    /// Dos sentidos a 2 m: los coches caben, pero con un camión pasan de uno en uno.
    #[test]
    fn a_truck_does_not_fit_where_two_cars_do() {
        let pair = |apart: f32| {
            let lanes = [Lane::new(0, LaneKind::Road, vec![[0.0, 0.0], [0.0, 20.0]], 10.0), Lane::new(1, LaneKind::Road, vec![[apart, 20.0], [apart, 0.0]], 10.0)];
            let all = laps(&lanes, &[Vec::new(), Vec::new()]);
            move |a: f32, b: f32| all[0].iter().any(|l| l.matters(a, b))
        };
        let (car, van, truck) = (1.8, 2.05, 2.54);
        let (alley, street, wide) = (pair(1.5), pair(2.02), pair(2.8));
        assert!(alley(car, car) && alley(truck, car));
        assert!(!street(car, car) && !street(car, van) && street(van, van) && street(car, truck) && street(truck, truck));
        assert!(!wide(truck, truck));
    }

    /// Dos calles que se cruzan sin nudo: nadie aparece en el cruce si por la otra ya hay alguien encima.
    #[test]
    fn nobody_appears_on_top_of_another() {
        let mut lanes = vec![Lane::new(0, LaneKind::Road, vec![[0.0, -20.0], [0.0, 20.0]], 10.0), Lane::new(1, LaneKind::Road, vec![[-20.0, 0.0], [20.0, 0.0]], 10.0)];
        lanes.iter_mut().for_each(|l| l.next_lanes = vec![l.id]);
        let laps = laps(&lanes, &[Vec::new(), Vec::new()]);
        let graph = LaneGraph { conflicts: vec![Vec::new(); 2], laps, lanes, ..Default::default() };
        for seed in 0..200 {
            let sim = TrafficSim::new(graph.clone(), 3, seed);
            assert!(sim.collisions().is_empty(), "semilla {seed}");
        }
        let there = Vehicle { lane: LaneId(1), s: 21.0, ..TrafficSim::new(graph.clone(), 1, 1).vehicles[0] };
        assert!(graph.taken(LaneId(0), 21.0, 4.5, &[there]) && !graph.taken(LaneId(0), 10.0, 4.5, &[there]) && !graph.taken(LaneId(0), 21.0, 4.5, &[]));
    }

    /// Quien espera por algo de más allá del cruce va a entrar en él: los demás cuentan con él.
    #[test]
    fn waiting_beyond_the_crossing_is_not_standing_aside() {
        let mut sim = TrafficSim::new(example(), 1, 1);
        sim.tick = 100;
        let id = sim.vehicles[0].id;
        sim.held.insert(id, [90, 100, 0]);
        assert!(!sim.stands_aside(&sim.vehicles[0]));
        sim.held.insert(id, [90, 100, 100]);
        assert!(sim.stands_aside(&sim.vehicles[0]));
    }

    /// El paso ancho de un cruce, de 34 m, corta un tramo corto de otra calle que no es de su cruce.
    /// Sin mirar esos trozos se chocaba ahí; con ellos no, y nadie se queda esperando.
    #[test]
    fn a_short_street_under_another_crossing_is_not_run_over() {
        let map: StreetMap = toml::from_str(
            r#"
            block = []
            node = [
                { id = "o", at = [0.0, 0.0] }, { id = "a", at = [100.0, 0.0] }, { id = "e", at = [200.0, 0.0] },
                { id = "n", at = [92.0, 80.0] }, { id = "c", at = [92.0, 7.0] }, { id = "d", at = [104.0, -7.0] }, { id = "s", at = [104.0, -80.0] },
            ]
            street = [
                { name = "larga", through = ["o", "a", "e"], stop_before = [0.0, 17.0, 0.0], lanes = [1.6], speed = 8.0 },
                { name = "atajo", through = ["n", "c", "d", "s"], stop_before = [0.0, 4.0, 4.0, 0.0], lanes = [1.6], speed = 8.0 },
            ]
            "#,
        )
        .unwrap();
        let g = LaneGraph::from_streets(&map);
        assert!(g.laps.iter().any(|l| !l.is_empty()), "la prueba no tiene trozos que se pisen");
        for (k, l) in g.laps.iter().enumerate().flat_map(|(k, all)| all.iter().map(move |l| (k, l))) {
            assert!(g.laps[l.other.0 as usize].iter().any(|m| m.other.0 as usize == k), "el trozo de {k} con {} no va en los dos sentidos", l.other.0);
        }
        for seed in 1..=8 {
            let mut sim = TrafficSim::new(g.clone(), 12, seed);
            let mut late = 0.0;
            for t in 0..20_000 {
                sim.step(1.0 / 64.0, &[]);
                let hits = sim.collisions();
                assert!(hits.is_empty(), "semilla {seed}, tick {t}: colisiones {hits:?}");
                if t >= 10_000 {
                    late += sim.vehicles.iter().map(|v| v.v).sum::<f32>() / 64.0 / 12.0;
                }
            }
            assert!(late > 200.0, "semilla {seed}: atasco, {late:.0} m de media");
        }
    }

    /// Una vuelta a la manzana de un solo sentido que sale de una calle normal: por ella nadie va al
    /// revés, a todo se llega y nadie choca.
    #[test]
    fn one_way_streets_are_driven_one_way() {
        let map: StreetMap = toml::from_str(
            r#"
            block = []
            node = [
                { id = "o", at = [0.0, 0.0] }, { id = "a", at = [60.0, 0.0] }, { id = "b", at = [140.0, 0.0] }, { id = "e", at = [200.0, 0.0] },
                { id = "c", at = [140.0, 80.0] }, { id = "d", at = [60.0, 80.0] },
            ]
            street = [
                { name = "Mayor", through = ["o", "a", "b", "e"], stop_before = [0.0, 9.0, 9.0, 0.0], lanes = [1.8], speed = 9.0 },
                { name = "Vuelta", through = ["b", "c", "d", "a"], stop_before = [8.0, 8.0, 8.0, 8.0], lanes = [0.0], speed = 7.0, one_way = true },
            ]
            "#,
        )
        .unwrap();
        let g = LaneGraph::from_streets(&map);
        assert_eq!(g.lanes.iter().filter(|l| l.kind == LaneKind::Road).count(), 3 * 2 + 3);
        assert!(g.lanes.iter().all(|l| !l.next_lanes.is_empty()));
        // Los tres tramos de la vuelta: hacia el sur, hacia el oeste y hacia el norte.
        let round: Vec<[f32; 2]> = g.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.waypoints.iter().any(|p| p[1] > 40.0)).map(|l| l.pose_at(1.0).1).collect();
        assert_eq!(round, [[0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]]);
        let sim = TrafficSim::new(g.clone(), 0, 1);
        let roads: Vec<&Lane> = g.lanes.iter().filter(|l| l.kind == LaneKind::Road).collect();
        assert!(roads.iter().all(|a| roads.iter().all(|b| sim.shortest_path(a.id, 0.0, b.id).is_some())), "a todo se llega");
        for seed in [1, 2, 3] {
            let mut sim = TrafficSim::new(g.clone(), 7, seed);
            let mut gone = 0.0;
            for t in 0..12_000 {
                sim.step(1.0 / 64.0, &[]);
                assert!(sim.collisions().is_empty(), "semilla {seed}, tick {t}");
                gone += sim.vehicles.iter().map(|v| v.v).sum::<f32>() / 64.0 / 7.0;
            }
            assert!(gone > 250.0, "semilla {seed}: atasco, {gone:.0} m de media");
        }
    }

    /// Un patinete ante la glorieta y un coche justo detrás, también a menos de cuatro metros de la línea: el del otro carril no puede
    /// cederle el paso a ese coche, que no va a pasar antes que el patinete.
    #[test]
    fn nobody_yields_to_the_one_behind_a_scooter() {
        let graph = roundabout();
        let arms: Vec<&Lane> = graph.lanes.iter().filter(|l| l.gives_way.is_some()).collect();
        let (one, other) = arms.iter().flat_map(|a| arms.iter().map(move |b| (*a, *b))).find(|(a, b)| a.id != b.id && a.gives_way == b.gives_way).unwrap();
        let mut sim = TrafficSim::new(graph.clone(), 0, 1);
        sim.add_vehicle(one.id, one.length - 3.9, 4.3, 1.8, f32::INFINITY);
        sim.add_vehicle(other.id, other.length - 2.0, 4.3, 1.8, f32::INFINITY);
        sim.add_vehicle(one.id, one.length - 0.8, 1.1, 0.5, 6.2);
        for _ in 0..64 * 20 {
            sim.step(1.0 / 64.0, &[]);
        }
        assert!(sim.vehicles.iter().all(|v| v.lane != one.id && v.lane != other.id), "se quedan esperando: {:?}", sim.vehicles.iter().map(|v| (v.id, v.lane, v.s)).collect::<Vec<_>>());
    }

    /// Dos carriles a 2,1 m se encuentran caigan donde caigan: un camión y un coche no caben a la vez.
    #[test]
    fn laps_are_found_wherever_the_lanes_lie() {
        for k in 0..60 {
            let z = k as f32 * 0.1 - 992.0;
            let lanes = [Lane::new(0, LaneKind::Road, vec![[z, z], [z + 20.0, z]], 8.0), Lane::new(1, LaneKind::Road, vec![[z, z + 2.1], [z + 20.0, z + 2.1]], 8.0)];
            let all = laps(&lanes, &[Vec::new(), Vec::new()]);
            assert!(all.iter().all(|l| l.iter().any(|l| l.matters(1.8, 2.54))), "en {z}");
        }
    }

    /// Con la glorieta llena nadie choca, pasan coches por todos los brazos y el autobús también.
    #[test]
    fn a_busy_roundabout_flows_without_collisions() {
        let runs: Vec<_> = [(12usize, 1u64), (18, 2), (24, 3), (30, 4)].map(|(cars, seed)| std::thread::spawn(move || (cars, seed, ring_run(cars, seed)))).into_iter().collect();
        for r in runs {
            let (cars, seed, (through, late)) = r.join().unwrap();
            println!("{cars} coches: entran {through}; en los últimos 1000 pasos recorren {late:.0} m");
            assert!(through > 60, "{cars} coches, semilla {seed}: solo entran {through}");
            assert!(late > 11.0 * cars as f32, "{cars} coches, semilla {seed}: atasco, {late:.0} m");
        }
    }

    fn ring_run(cars: usize, seed: u64) -> (usize, f32) {
        let mut sim = TrafficSim::new(roundabout(), cars, seed);
        let bus_lane = sim.graph.lanes.iter().find(|l| l.gives_way.is_some()).unwrap().id;
        sim.vehicles.retain(|v| v.lane != bus_lane || v.s > 22.0);
        sim.add_vehicle(bus_lane, 14.0, 12.0, 2.55, 8.0);
        let (mut through, mut late) = (0, 0.0);
        let mut before: Vec<LaneId> = sim.vehicles.iter().map(|v| v.lane).collect();
        for t in 0..20_000 {
            sim.step(1.0 / 64.0, &[]);
            let hits = sim.collisions();
            assert!(hits.is_empty(), "{cars} coches, semilla {seed}, paso {t}: chocan {:?}", hits.iter().map(|(a, b)| [*a, *b].map(|id| sim.vehicles[sim.index_of(id).unwrap()])).collect::<Vec<_>>());
            for (v, b) in sim.vehicles.iter().zip(&mut before) {
                through += usize::from(sim.graph.lane(*b).gives_way.is_some() && v.lane != *b);
                *b = v.lane;
            }
            if t >= 19_000 {
                late += sim.vehicles.iter().map(|v| v.v / 64.0).sum::<f32>();
            }
        }
        (through, late)
    }

    /// Damero de calles de un sentido, alternas, con calles de dos sentidos sin salida alrededor.
    /// `lanes`: los de cada calle, que se van turnando. `lights`: qué cruces llevan semáforo.
    fn checkerboard(lanes: &[&str], lights: impl Fn(usize, usize) -> bool) -> StreetMap {
        const N: usize = 4;
        const SIDE: f32 = 60.0;
        let id = |r: usize, c: usize| format!("n{r}{c}");
        let mut text = String::from("block = []\n");
        for r in 0..N {
            for c in 0..N {
                text += &format!("[[node]]\nid = \"{}\"\nat = [{}.0, {}.0]\nlights = {}\n", id(r, c), c as f32 * SIDE, r as f32 * SIDE, lights(r, c));
            }
        }
        for (k, at) in [(0, [-50.0, 60.0]), (1, [230.0, 60.0]), (2, [120.0, 230.0])] {
            text += &format!("[[node]]\nid = \"fondo{k}\"\nat = [{:.1}, {:.1}]\n", at[0], at[1]);
        }
        let mut street = |name: String, through: Vec<String>, end: &str, rest: &str| {
            let stops: Vec<&str> = (0..through.len()).map(|i| if i + 1 == through.len() { end } else { "9.0" }).collect();
            text += &format!("[[street]]\nname = \"{name}\"\nthrough = {through:?}\nstop_before = [{}]\nspeed = 10.0\n{rest}\n", stops.join(", "));
        };
        for i in 0..N {
            let along = |back: bool, at: &dyn Fn(usize) -> String| (0..N).map(|k| at(if back { N - 1 - k } else { k })).collect::<Vec<_>>();
            street(format!("fila {i}"), along(i % 2 == 1, &|k| id(i, k)), "9.0", &format!("one_way = true\nlanes = {}", lanes[i % lanes.len()]));
            street(format!("columna {i}"), along(i % 2 == 0, &|k| id(k, i)), "9.0", &format!("one_way = true\nlanes = {}", lanes[(i + 1) % lanes.len()]));
        }
        for (k, from) in [(0, id(1, 0)), (1, id(1, 3)), (2, id(3, 2))] {
            street(format!("sin salida {k}"), vec![from, format!("fondo{k}")], "0.0", "lanes = [2.5]");
        }
        toml::from_str(&text).unwrap()
    }

    /// Coches de todos los largos, un autobús y dos patrullas que van de un sitio a otro. Devuelve los
    /// metros que hace cada coche de media en la segunda mitad y por cuántos carriles ha pasado alguien.
    fn mixed_run(graph: &LaneGraph, cars: usize, seed: u64) -> (f32, usize, f32) {
        let sizes = [(4.5, 1.8), (7.4, 2.05), (2.3, 1.1), (4.5, 1.8), (9.2, 2.54), (4.0, 1.7)];
        let mut sim = TrafficSim::new(graph.clone(), cars, seed);
        for id in 0..sim.vehicles.len() as u32 {
            let (length, width) = sizes[id as usize % sizes.len()];
            sim.resize(id, length, width);
        }
        let roads: Vec<LaneId> = graph.lanes.iter().filter(|l| l.kind == LaneKind::Road).map(|l| l.id).collect();
        let patrols: Vec<u32> = [[0.0, 0.0], [180.0, 180.0]].into_iter().filter_map(|p| sim.spawn_emergency(p, 30.0)).collect();
        let (mut goal, mut arrivals) = (seed as usize, 0);
        let mut used = std::collections::BTreeSet::new();
        let (mut late, mut worst) = (0.0f32, 0.0f32);
        for t in 0..16_000 {
            for id in &patrols {
                // Con holgura: delante puede haber alguien apartado por la otra patrulla.
                let there = sim.to_destination(*id).is_none_or(|d| d < 8.0);
                if there {
                    goal += 7;
                    arrivals += 1;
                    let lane = roads[goal * 13 % roads.len()];
                    assert!(sim.set_destination_lane(*id, lane, graph.lane(lane).length * 0.6), "hay camino a {lane:?}");
                }
            }
            sim.step(1.0 / 64.0, &[]);
            let hits = sim.collisions();
            assert!(hits.is_empty(), "semilla {seed}, paso {t}: chocan {:?}", hits.iter().map(|(a, b)| [*a, *b].map(|id| sim.vehicles[sim.index_of(id).unwrap()])).collect::<Vec<_>>());
            used.extend(sim.vehicles.iter().map(|v| v.lane).filter(|l| graph.lane(*l).kind == LaneKind::Road));
            worst = sim.vehicles.iter().map(|v| sim.waiting_s(v.id)).fold(worst, f32::max);
            if t >= 8_000 {
                late += sim.vehicles.iter().map(|v| v.v).sum::<f32>() / 64.0 / sim.vehicles.len() as f32;
            }
        }
        println!("semilla {seed}: {late:.0} m de media, {} de {} carriles, {arrivals} avisos atendidos, parada más larga {worst:.0} s", used.len(), roads.len());
        (late, used.len(), worst)
    }

    /// Todos los carriles tienen salida y se va de cualquiera a cualquiera.
    fn joined(g: &LaneGraph, what: &str) {
        for l in &g.lanes {
            assert!(!l.next_lanes.is_empty(), "{what}: sin salida en {:?}", l.waypoints);
            let end = *l.waypoints.last().unwrap();
            for n in &l.next_lanes {
                let s = g.lane(*n).waypoints[0];
                assert!((end[0] - s[0]).hypot(end[1] - s[1]) < 1e-3, "{what}: salto de {end:?} a {s:?}");
            }
        }
        let cut: Vec<_> = g.cut_off().into_iter().map(|(l, a, b)| (g.lane(l).waypoints.clone(), a, b)).collect();
        assert!(cut.is_empty(), "{what}: {cut:?}");
    }

    /// Un barrio entero de calles de un sentido, con uno, dos y tres carriles y con y sin semáforos: se
    /// llega a todo, nadie va al revés, nadie choca y nadie se queda atascado.
    #[test]
    fn a_one_way_checkerboard_flows() {
        let (one, two, three) = ("[0.0]", "[-1.7, 1.7]", "[-3.3, 0.0, 3.3]");
        type Lights = fn(usize, usize) -> bool;
        let cases: [(&str, &[&str], Lights, usize); 6] = [
            ("un carril, sin semáforos", &[one], |_, _| false, 16),
            ("un carril, con semáforos", &[one], |_, _| true, 16),
            ("dos carriles, sin semáforos", &[two], |_, _| false, 30),
            ("dos carriles, con semáforos", &[two], |_, _| true, 30),
            ("de uno a tres, unos sí y otros no", &[one, two, three], |r, c| (r + c) % 2 == 0, 26),
            ("tres carriles, con semáforos", &[three], |r, c| r > 0 && c > 0, 40),
        ];
        let runs: Vec<_> = cases
            .into_iter()
            .flat_map(|(what, lanes, lights, cars)| {
                let map = checkerboard(lanes, lights);
                let g = LaneGraph::from_streets(&map);
                joined(&g, what);
                // Por las calles de un sentido, solo hacia donde van.
                for l in g.lanes.iter().filter(|l| l.one_way) {
                    let (p, d) = l.pose_at(l.length / 2.0);
                    let (row, column) = ((p[1] / 60.0).round() as i32, (p[0] / 60.0).round() as i32);
                    let want = if d[0].abs() > 0.5 { [if row % 2 == 0 { 1.0 } else { -1.0 }, 0.0] } else { [0.0, if column % 2 == 1 { 1.0 } else { -1.0 }] };
                    assert_eq!(d, want, "{what}: al revés en {p:?}");
                }
                [1, 2, 3, 4].map(|seed| (what, g.clone(), cars, seed))
            })
            .map(|(what, g, cars, seed)| std::thread::spawn(move || (what, seed, mixed_run(&g, cars, seed))))
            .collect();
        for r in runs {
            let (what, seed, (late, _, worst)) = r.join().unwrap();
            println!("{what}, semilla {seed}: {late:.0} m, {worst:.0} s");
            assert!(late > 120.0 && worst < 100.0, "{what}, semilla {seed}: atasco, {late:.0} m de media y {worst:.0} s parado");
        }
    }

    /// Dos sentidos con distinto número de carriles, cambio de carril en un nudo y calles que se
    /// estrechan y se abren: a todo se llega, y nadie choca.
    #[test]
    fn uneven_streets_flow_and_change_lanes() {
        let map = |lights: bool| -> StreetMap {
            toml::from_str(&format!(
                r#"
                block = []
                node = [
                    {{ id = "o", at = [0.0, 0.0] }}, {{ id = "m", at = [60.0, 0.0] }}, {{ id = "a", at = [120.0, 0.0], lights = {lights} }}, {{ id = "e", at = [200.0, 0.0] }},
                    {{ id = "s", at = [120.0, 90.0] }}, {{ id = "p", at = [60.0, 90.0] }}, {{ id = "q", at = [0.0, 90.0] }},
                ]
                street = [
                    {{ name = "Mayor", through = ["o", "m", "a", "e"], stop_before = [12.0, 8.0, 14.0, 0.0], lanes = [0.2, 3.6], lanes_back = [3.6], speed = 10.0 }},
                    {{ name = "Baja", through = ["a", "s"], stop_before = [14.0, 10.0], lanes = [0.0], one_way = true, speed = 9.0 }},
                    {{ name = "Ancha", through = ["s", "p", "q"], stop_before = [10.0, 8.0, 10.0], lanes = [-3.4, 0.0, 3.4], one_way = true, speed = 9.0 }},
                    {{ name = "Sube", through = ["q", "o"], stop_before = [10.0, 12.0], lanes = [-1.7, 1.7], one_way = true, speed = 9.0 }},
                ]
                "#
            ))
            .unwrap()
        };
        for lights in [false, true] {
            let g = LaneGraph::from_streets(&map(lights));
            joined(&g, "carriles distintos");
            let roads = |east: f32, z: f32| g.lanes.iter().filter(|l| l.kind == LaneKind::Road && l.waypoints[0][0] < 60.0 && (l.pose_at(1.0).0[1] - z).abs() < 5.0 && l.pose_at(1.0).1[0] == east).count();
            assert_eq!((roads(1.0, 0.0), roads(-1.0, 0.0)), (2, 1), "dos hacia el este y uno de vuelta");
            // En los nudos de en medio, los de fuera pasan al de al lado y el de en medio, a los dos.
            let middle: Vec<usize> = g.lanes.iter().filter(|l| l.waypoints[1] == [68.0, 90.0 - 3.4] || l.waypoints[1] == [68.0, 90.0]).map(|l| l.next_lanes.len()).collect();
            assert_eq!(middle, [3, 2], "cambios de carril");
            for seed in 1..5 {
                let (late, _, worst) = mixed_run(&g, 9, seed);
                assert!(late > 150.0 && worst < 60.0, "semáforo {lights}, semilla {seed}: {late:.0} m, {worst:.0} s");
            }
        }
    }

    /// Una rotonda de verdad, de calles de un sentido y dos o tres carriles, con una calle en cada esquina: también se
    /// sale desde los carriles de dentro, y nadie choca ni se queda parado.
    #[test]
    fn the_inner_lanes_of_a_ring_of_streets_have_a_way_out() {
        let ring = |lanes: &str| -> StreetMap {
            // Doce nudos en un círculo de 40 m, contra las agujas del reloj visto desde arriba; en uno de cada tres, una calle.
            let (n, r) = (12, 40.0f32);
            let at = |i: usize, r: f32| { let a = -(i as f32) * std::f32::consts::TAU / n as f32; [r * a.cos(), r * a.sin()] };
            let mut nodes: Vec<String> = (0..n).map(|i| format!("{{ id = \"r{i}\", at = {:?} }}", at(i, r))).collect();
            let mut streets: Vec<String> = vec![format!(
                "{{ name = \"Rotonda\", through = [{}], stop_before = [{}], lanes = {lanes}, one_way = true, speed = 9.0 }}",
                (0..=n).map(|i| format!("\"r{}\"", i % n)).collect::<Vec<_>>().join(", "),
                vec!["5.0"; n + 1].join(", ")
            )];
            for i in (0..n).step_by(3) {
                nodes.push(format!("{{ id = \"f{i}\", at = {:?} }}", at(i, 130.0)));
                streets.push(format!("{{ name = \"Brazo {i}\", through = [\"r{i}\", \"f{i}\"], stop_before = [14.0, 8.0], lanes = [1.8], speed = 10.0 }}"));
            }
            toml::from_str(&format!("block = []\nnode = [{}]\nstreet = [{}]", nodes.join(", "), streets.join(", "))).unwrap()
        };
        for (lanes, cars) in [("[-1.7, 1.7]", 14), ("[-3.4, 0.0, 3.4]", 14)] {
            let map = ring(lanes);
            assert!(LaneGraph::build(&map, &[]).0.cut_off().iter().any(|c| !c.2), "sin esto no se sale");
            let g = LaneGraph::from_streets(&map);
            joined(&g, "rotonda de calles");
            for seed in 1..5 {
                let (late, _, worst) = mixed_run(&g, cars, seed);
                assert!(late > 100.0 && worst < 60.0, "{lanes}, semilla {seed}: {late:.0} m, {worst:.0} s");
            }
        }
    }

    /// Una avenida en dos calles de un sentido que entra en una glorieta es un solo brazo.
    #[test]
    fn a_split_avenue_enters_the_roundabout_as_one_arm() {
        let map: StreetMap = toml::from_str(
            r#"
            block = []
            node = [
                { id = "g", at = [0.0, 0.0], roundabout = 16.0 },
                { id = "llega", at = [6.0, 27.0], arm_of = "g" }, { id = "sale", at = [-6.0, 27.0], arm_of = "g" },
                { id = "sur-llega", at = [6.0, 110.0] }, { id = "sur-sale", at = [-6.0, 110.0] },
                { id = "norte", at = [0.0, -110.0] }, { id = "este", at = [110.0, 0.0] },
            ]
            street = [
                { name = "Sur sube", through = ["sur-llega", "llega"], stop_before = [12.0, 0.0], lanes = [-1.7, 1.7], one_way = true, speed = 11.0 },
                { name = "Sur baja", through = ["sale", "sur-sale"], stop_before = [0.0, 12.0], lanes = [-1.7, 1.7], one_way = true, speed = 11.0 },
                { name = "Vuelta", through = ["sur-sale", "sur-llega"], stop_before = [2.0, 2.0], lanes = [0.0], one_way = true, speed = 6.0 },
                { name = "Norte", through = ["norte", "g"], stop_before = [0.0, 28.0], lanes = [2.5], speed = 11.0 },
                { name = "Este", through = ["g", "este"], stop_before = [28.0, 0.0], lanes = [2.5], speed = 11.0 },
            ]
            "#,
        )
        .unwrap();
        let g = LaneGraph::from_streets(&map);
        joined(&g, "glorieta");
        assert_eq!(g.lanes.iter().filter(|l| l.ring.is_some()).count(), 6, "tres brazos");
        for seed in 1..5 {
            let (late, _, worst) = mixed_run(&g, 11, seed);
            assert!(late > 150.0 && worst < 90.0, "semilla {seed}: {late:.0} m, {worst:.0} s");
        }
    }

    /// Calles de un sentido que siguen en otro distrito, y un autobús que da la vuelta por ellas.
    #[test]
    fn one_way_streets_go_on_in_the_next_district() {
        use city_proto::city::{BusLine, Link, LinkEnd};
        let half = |x: f32, far: f32, side: &str| -> StreetMap {
            // Al oeste se da la vuelta hacia el sur; al este, hacia el norte.
            let (go, back) = if side == "o" { (["fin-s", "fin-n", "n"], ["s", "fin-s"]) } else { (["n", "fin-n", "fin-s"], ["fin-s", "s"]) };
            let (go, back) = if side == "o" { (go.to_vec(), back.to_vec()) } else { (go.to_vec(), back.to_vec()) };
            toml::from_str(&format!(
                r#"
                block = []
                node = [{{ id = "n", at = [{x:.1}, 40.0] }}, {{ id = "s", at = [{x:.1}, 120.0] }}, {{ id = "fin-n", at = [{far:.1}, 40.0] }}, {{ id = "fin-s", at = [{far:.1}, 120.0] }}]
                street = [
                    {{ name = "Norte", through = {go:?}, stop_before = [9.0, 9.0, 1.0], lanes = [-1.7, 1.7], one_way = true, speed = 10.0 }},
                    {{ name = "Sur", through = {back:?}, stop_before = [{}], lanes = [-1.7, 1.7], one_way = true, speed = 10.0 }},
                ]
                bus_stop = [{{ name = "{side}", street = "Sur", section = 0, at = [{:.1}, 114.0] }}]
                "#,
                if side == "o" { "1.0, 9.0" } else { "9.0, 1.0" },
                if side == "o" { 205.0 } else { 370.0 },
            ))
            .unwrap()
        };
        let mut west = half(250.0, 100.0, "o");
        let mut east = half(262.0, 420.0, "e");
        // Junto al enlace no hace falta frenar; en la otra punta, sí.
        east.streets[0].stop_before = vec![1.0, 9.0, 9.0];
        // Un nudo en cada mitad para cambiar de carril.
        for (map, x) in [(&mut west, 175.0), (&mut east, 341.0)] {
            map.nodes.push(city_proto::city::Node { id: "medio".into(), at: [x, 120.0], ..map.nodes[0].clone() });
            map.streets[1].through.insert(1, "medio".into());
            map.streets[1].stop_before.insert(1, 8.0);
        }
        let (mut city, _) = drawn().into_iter().find(|d| d.0.id == "ejemplo").unwrap();
        let mut zones = vec![city.zones[1].clone(), city.zones[1].clone()];
        zones[0].coord = DistrictCoord::new(0, 0);
        (zones[0].streets, zones[1].streets) = (Some(west), Some(east));
        let end = |x: i32, node: &str| LinkEnd { district: [x, 0], node: node.into() };
        city.zones = zones;
        city.networks = vec![vec![0, 1]];
        city.file.links = vec![Link { from: end(0, "n"), to: end(1, "n") }, Link { from: end(0, "s"), to: end(1, "s") }];
        city.file.bus_lines = vec![BusLine { name: "circular".into(), buses: 1, stops: vec!["o".into(), "e".into()] }];
        let bad: Vec<String> = city.problems().into_iter().filter(|p| p.contains("link") || p.contains("línea") || p.contains("calle")).collect();
        assert_eq!(bad, Vec::<String>::new());
        let g = LaneGraph::network(&city, 0);
        joined(&g, "dos distritos");
        assert!(g.lanes.iter().filter(|l| l.kind == LaneKind::Road).all(|l| l.one_way));
        for (_, route) in city.bus_routes(0) {
            for seed in [0, 1, 7] {
                bus_run(g.clone(), &route, 10, seed);
            }
        }
        // Al revés no encaja.
        let streets = &mut city.zones[1].streets.as_mut().unwrap().streets[0];
        streets.through.reverse();
        streets.stop_before.reverse();
        assert!(city.problems().join("\n").contains("uno contra otro"), "{:?}", city.problems());
    }

    /// Un coche quemado en una calle de un sentido con dos carriles: se le rodea por el otro.
    #[test]
    fn traffic_goes_around_a_wreck_on_a_one_way_street() {
        let g = LaneGraph::from_streets(&checkerboard(&["[-1.7, 1.7]"], |_, _| false));
        for (n, seed) in [(0usize, 1u64), (1, 2), (9, 3)] {
            let lane = g.lanes.iter().filter(|l| l.one_way && l.kind == LaneKind::Road).nth(n).unwrap().id;
            let mut sim = TrafficSim::new(g.clone(), 18, seed);
            let (at, (p, d)) = (21.0, g.lane(lane).pose_at(21.0));
            sim.vehicles.retain(|v| v.lane != lane || (v.s - at).abs() > 12.0);
            let obs = wreck(p, d[1].atan2(d[0]) + 0.25);
            let mut passed = std::collections::BTreeSet::new();
            for t in 0..16_000 {
                sim.step(1.0 / 64.0, &obs);
                assert!(sim.collisions().is_empty(), "carril {lane:?}, paso {t}");
                passed.extend(sim.vehicles.iter().filter(|v| v.lane == lane && v.s - v.length > at + 3.0).map(|v| (v.id, v.trail[0], t / 640)));
            }
            assert!(passed.len() >= 3, "carril {lane:?}: solo pasan {passed:?}");
        }
    }

    /// Lo que está encima del techo no para a quien va por debajo, ni al revés.
    #[test]
    fn levels_do_not_see_each_other() {
        let mut graph = roundabout();
        let lane = graph.lanes.iter().find(|l| l.kind == LaneKind::Road && l.length > 70.0).unwrap().id;
        let l = &mut graph.lanes[lane.0 as usize];
        (l.below, l.roof) = (true, vec![[0.0, 60.0]]);
        let (p, near) = (l.pose_at(40.0).0, l.pose_at(75.0).0);
        assert!(l.nearest_from(p, true).1 < 0.1 && l.nearest_from(p, false).1 > 500.0);
        assert!(l.nearest_from(near, false).1 < 0.1, "fuera del techo es la calle de siempre");
        let run = |above: bool| {
            let mut sim = TrafficSim::new(graph.clone(), 0, 1);
            let id = sim.add_vehicle(lane, 6.0, VEHICLE_LENGTH_M, VEHICLE_WIDTH_M, f32::INFINITY);
            let person = Obstacle { pos: p, radius: 0.4, fixed: false };
            for _ in 0..64 * 12 {
                if above { sim.above = vec![person] } else { sim.under = vec![person] }
                sim.step(1.0 / 64.0, &[]);
            }
            let v = sim.vehicles[sim.index_of(id).unwrap()];
            v.lane != lane || v.s > 41.0
        };
        assert!(run(true), "se para por alguien que pasea por encima");
        assert!(!run(false), "atropella a quien está en el túnel");
    }

    /// Se puede acabar en el carril de al lado: nueve metros y el último paso.
    const GOAL_NEAR_M: f32 = 14.0;

    /// La ruta por la que se elige de dónde sale una patrulla es la misma que recorrerá.
    #[test]
    fn lengths_to_a_lane_are_those_of_the_shortest_path() {
        let sim = TrafficSim::new(example(), 0, 1);
        let to = sim.graph.lanes.iter().find(|l| l.kind == LaneKind::Road).unwrap().id;
        let every: Vec<LaneId> = sim.graph.lanes.iter().map(|l| l.id).collect();
        let all = sim.lengths_to(to, &every);
        for l in &sim.graph.lanes {
            assert_eq!(sim.lengths_to(to, &[l.id])[l.id.0 as usize], all[l.id.0 as usize], "pidiendo solo uno sale lo mismo");
            let path = sim.shortest_path(l.id, l.length, to).expect("todo está unido");
            let long: f32 = path[..path.len() - 1].iter().map(|p| sim.graph.lane(*p).length).sum();
            assert!((all[l.id.0 as usize] - long).abs() < 0.01, "{:?}: {} y {long}", l.id, all[l.id.0 as usize]);
        }
    }

    /// Quien se aparta no estorba ni cuenta; al volver sale donde se le pide y hay ciudad puesta.
    #[test]
    fn resting_vehicles_come_back_where_the_city_is() {
        let mut sim = TrafficSim::new(example(), 6, 3);
        let (at, r) = (sim.graph.lanes.iter().find(|l| l.kind == LaneKind::Road && l.length > 30.0).unwrap().waypoints[0], 90.0);
        sim.set_reach(at, r);
        let ids: Vec<u32> = sim.vehicles.iter().map(|v| v.id).collect();
        ids.iter().for_each(|id| sim.rest(*id));
        assert!(sim.vehicles.is_empty());
        for _ in 0..200 {
            sim.step(1.0 / 64.0, &[]);
        }
        for id in &ids {
            for _ in 0..4000 {
                if sim.bring_back(*id, at, 1000.0, |_| true) {
                    break;
                }
                sim.step(1.0 / 64.0, &[]);
            }
            let v = sim.vehicles[sim.index_of(*id).expect("ha vuelto")];
            assert!(starts_within(sim.graph.lane(v.lane), at, r));
        }
        assert_eq!(sim.vehicles.len(), ids.len());
        assert!(sim.collisions().is_empty());
        assert!(!sim.bring_back(999, at, r, |_| true) && !sim.bring_back(ids[0], at, r, |_| false));
    }

    #[test]
    fn stuck_vehicles_can_be_moved_away() {
        let mut sim = TrafficSim::new(example(), 10, 3);
        let id = sim.vehicles[0].id;
        assert!(sim.relocate(id, [340.0, 138.0], 60.0));
        let p = sim.pose(&sim.vehicles[0]).0;
        assert!((p[0] - 340.0).hypot(p[1] - 138.0) > 55.0);
        assert!(sim.collisions().is_empty());
    }

    fn bus_run(g: LaneGraph, route: &[usize], cars: usize, seed: u64) {
        let stops: Vec<BusStop> = route.iter().map(|i| g.bus_stops[*i]).collect();
        let mut sim = TrafficSim::new(g, cars, seed);
        // El autobús ocupa de 3 a 15 m del carril: ahí no empieza ningún coche.
        sim.vehicles.retain(|v| v.lane != stops[0].lane || v.s < 1.0 || v.s - v.length > 17.0);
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
