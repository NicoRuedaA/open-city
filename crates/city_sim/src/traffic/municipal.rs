//! Las calles del resto del municipio ([`city_proto::territory::Roads`]) como red de carriles, unidas a
//! las de los distritos dibujados a mano por los finales de calle que diga la ciudad
//! ([`city_proto::city::Exit`]).

use super::*;
use city_proto::territory::{RoadEdge, Roads};
use std::collections::{BTreeMap, HashMap};

/// Hasta dónde se busca con qué seguir en un final de calle de un distrito (m).
const EXIT_REACH_M: f32 = 25.0;
/// Hasta dónde se busca el sentido contrario para dar la vuelta donde acaba una calle de sentido único (m).
const RETURN_M: f32 = 30.0;

fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

fn unit(v: [f32; 2]) -> [f32; 2] {
    let n = v[0].hypot(v[1]).max(1e-6);
    [v[0] / n, v[1] / n]
}

fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

/// Positivo si `b` queda a la derecha de `a` (x este, z sur).
fn cross(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

/// La línea desplazada `off` metros a la derecha de su marcha y con las puntas recortadas. Si el recorte
/// no dejara casi nada, se recorta menos.
fn beside(line: &[[f32; 2]], off: f32, trim: [f32; 2]) -> Vec<[f32; 2]> {
    let mut pts: Vec<[f32; 2]> = Vec::with_capacity(line.len());
    for p in line {
        if pts.last().is_none_or(|q| sub(*p, *q)[0].hypot(sub(*p, *q)[1]) > 0.05) {
            pts.push(*p);
        }
    }
    if pts.len() < 2 {
        return Vec::new();
    }
    let dirs: Vec<[f32; 2]> = pts.windows(2).map(|w| unit(sub(w[1], w[0]))).collect();
    let moved: Vec<[f32; 2]> = pts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (a, b) = (dirs[i.saturating_sub(1)], dirs[i.min(dirs.len() - 1)]);
            let right = [-(a[1] + b[1]), a[0] + b[0]];
            // Bisectriz: en las esquinas se abre para guardar la distancia, sin pasarse.
            let k = (off / (1.0 + dot(a, b)).max(0.6)).clamp(-2.0 * off.abs(), 2.0 * off.abs());
            [p[0] + right[0] * k, p[1] + right[1] * k]
        })
        .collect();
    let mut cum = vec![0.0f32];
    for w in moved.windows(2) {
        let d = sub(w[1], w[0]);
        cum.push(cum[cum.len() - 1] + d[0].hypot(d[1]));
    }
    let long = cum[cum.len() - 1];
    if long < 0.5 {
        return Vec::new();
    }
    let k = (0.65 * long / (trim[0] + trim[1]).max(1e-3)).min(1.0);
    let (from, to) = (trim[0] * k, long - trim[1] * k);
    let at = |s: f32| {
        let i = cum.iter().skip(1).position(|c| *c >= s).unwrap_or(cum.len() - 2);
        let t = ((s - cum[i]) / (cum[i + 1] - cum[i]).max(1e-6)).clamp(0.0, 1.0);
        [moved[i][0] + (moved[i + 1][0] - moved[i][0]) * t, moved[i][1] + (moved[i + 1][1] - moved[i][1]) * t]
    };
    let mut out = vec![at(from)];
    out.extend(moved.iter().zip(&cum).filter(|(_, c)| **c > from + 0.3 && **c < to - 0.3).map(|(p, _)| *p));
    out.push(at(to));
    out
}

/// Punta de un carril en un nudo.
#[derive(Debug, Clone, Copy)]
struct Tip {
    lane: LaneId,
    edge: usize,
    /// Sentido contrario al del tramo.
    back: bool,
    /// Carril, de dentro afuera, y cuántos hay en su sentido.
    k: usize,
    of: usize,
    at: [f32; 2],
    heading: [f32; 2],
}

/// Une dos puntas con una curva.
fn curve(a: ([f32; 2], [f32; 2]), b: ([f32; 2], [f32; 2])) -> Vec<[f32; 2]> {
    let ((p, d), (q, e)) = (a, b);
    let turn = cross(d, e);
    let gap = sub(q, p);
    if turn.abs() < 0.12 && dot(d, e) > 0.0 && cross(d, gap).abs() < 0.6 {
        return vec![p, q];
    }
    // El control, donde se cortan las dos rectas; si se cortan lejos o hacia atrás, a medio camino.
    let long = gap[0].hypot(gap[1]);
    let c = Some(cross(gap, e) / turn).filter(|t| turn.abs() > 0.05 && (0.0..1.5 * long).contains(t)).map(|t| [p[0] + d[0] * t, p[1] + d[1] * t]);
    match c {
        Some(c) => bezier(p, c, q, 8),
        None => {
            // En ese: sale recto y llega recto.
            let (c1, c2) = ([p[0] + d[0] * long * 0.35, p[1] + d[1] * long * 0.35], [q[0] - e[0] * long * 0.35, q[1] - e[1] * long * 0.35]);
            let mid = [(c1[0] + c2[0]) / 2.0, (c1[1] + c2[1]) / 2.0];
            let mut out = bezier(p, c1, mid, 5);
            out.extend(bezier(mid, c2, q, 5).into_iter().skip(1));
            out
        }
    }
}

fn connect(lanes: &mut Vec<Lane>, ix: u16, from: LaneId, to: LaneId) {
    let (a, b) = (&lanes[from.0 as usize], &lanes[to.0 as usize]);
    let (p, d) = a.pose_at(a.length);
    let (q, e) = b.pose_at(0.0);
    let speed = match dot(d, e) {
        c if c > 0.96 => a.speed_limit.min(b.speed_limit),
        c if c > 0.75 => a.speed_limit.min(b.speed_limit).min(8.5),
        _ => TURN_LIMIT_MS,
    };
    let mut lane = Lane::new(lanes.len() as u32, LaneKind::Connector { intersection: ix }, curve((p, d), (q, e)), speed);
    (lane.next_lanes, lane.from, lane.below) = (vec![to], Some(from), a.below && b.below);
    let id = lane.id;
    lanes.push(lane);
    lanes[from.0 as usize].next_lanes.push(id);
}

fn turn_back(lanes: &mut Vec<Lane>, from: LaneId, to: LaneId) {
    let (a, b) = (&lanes[from.0 as usize], &lanes[to.0 as usize]);
    let (p, d) = a.pose_at(a.length);
    let mut lane = Lane::new(lanes.len() as u32, LaneKind::UTurn, uturn_arc(p, b.pose_at(0.0).0, d), 4.0);
    (lane.next_lanes, lane.from) = (vec![to], Some(from));
    let id = lane.id;
    lanes.push(lane);
    lanes[from.0 as usize].next_lanes.push(id);
}

/// Sitio a izquierda y derecha de un carril para rodear algo parado.
fn room(e: &RoadEdge, off: f32, back: bool) -> [f32; 2] {
    let (left, right) = if back { (e.sides[1], e.sides[0]) } else { (e.sides[0], e.sides[1]) };
    [(left + off - 1.1).clamp(0.0, 6.4), (right - off - 1.1).clamp(0.0, 1.4)]
}

/// A cuáles de `outs` se pasa desde `i`.
fn ways(i: &Tip, outs: &[Tip]) -> Vec<LaneId> {
    let others: Vec<&Tip> = outs.iter().filter(|o| o.edge != i.edge).collect();
    let mut go = Vec::new();
    for o in &others {
        let (c, side) = (dot(i.heading, o.heading), cross(i.heading, o.heading));
        let allowed = if c > 0.75 {
            // De frente, cada uno por el suyo; si se estrecha, los que sobran se juntan con el de fuera.
            o.k == i.k.min(o.of - 1)
        } else if c < -0.85 {
            false
        } else if side > 0.0 {
            i.k + 1 == i.of && o.k + 1 == o.of
        } else {
            i.k == 0 && o.k == 0
        };
        if allowed {
            go.push(o.lane);
        }
    }
    if go.is_empty() {
        // Un carril que solo servía para girar donde no hay giro: por donde menos doble.
        let best = others.iter().max_by(|a, b| dot(i.heading, a.heading).total_cmp(&dot(i.heading, b.heading)));
        go.extend(best.filter(|o| dot(i.heading, o.heading) > -0.95).map(|o| o.lane));
    }
    go
}

/// Un sentido de un tramo, antes de tener carriles en la red.
struct Run {
    edge: usize,
    back: bool,
    from: usize,
    to: usize,
    /// Carril, de dentro afuera, y por dónde va.
    lanes: Vec<(usize, Vec<[f32; 2]>)>,
    /// Hacia dónde sale y con qué dirección llega.
    heading: [[f32; 2]; 2],
}

/// Si desde `a` (sitio y marcha) se puede dar la vuelta para seguir por `b`.
fn returns(a: ([f32; 2], [f32; 2]), b: ([f32; 2], [f32; 2])) -> bool {
    let gap = sub(b.0, a.0);
    dot(gap, gap) < RETURN_M * RETURN_M && dot(a.1, b.1) < -0.3
}

/// Quita los sentidos únicos que no llevan a ninguna parte: el IGN no dice el sentido de todas las calles, y
/// en unas pocas el supuesto acaba en un sitio del que no se sale. Sin ellos puede quedarse sin salida lo que
/// llegaba, así que se repite. `open`: nudos que siguen en un distrito dibujado a mano.
fn drop_dead_ends(runs: &mut Vec<Run>, roads: &Roads, open: &[bool]) {
    let at = |n: usize| roads.nodes[n].at;
    let cell = |p: [f32; 2]| ((p[0] / RETURN_M).floor() as i32, (p[1] / RETURN_M).floor() as i32);
    loop {
        // Nudos de los que se sale, por cuadros.
        let mut leaving: HashMap<(i32, i32), Vec<(usize, usize, [f32; 2])>> = HashMap::new();
        for r in runs.iter() {
            leaving.entry(cell(at(r.from))).or_default().push((r.from, r.edge, r.heading[0]));
        }
        let before = runs.len();
        runs.retain(|r| {
            let (x, z) = cell(at(r.to));
            open[r.to]
                || (x - 1..=x + 1).flat_map(|x| (z - 1..=z + 1).map(move |z| (x, z))).filter_map(|c| leaving.get(&c)).flatten().any(|(node, edge, heading)| {
                    let here = *node == r.to;
                    (here && (*edge == r.edge || dot(r.heading[1], *heading) > -0.95)) || returns((at(r.to), r.heading[1]), (at(*node), *heading))
                })
        });
        if runs.len() == before {
            return;
        }
    }
}

/// Añade a `out` las calles del municipio y las une a los finales de calle `exits`.
pub(super) fn join(out: &mut LaneGraph, roads: &Roads, exits: Vec<OpenEnd>) {
    let n = roads.nodes.len();
    let (mut ins, mut outs): (Vec<Vec<Tip>>, Vec<Vec<Tip>>) = (vec![Vec::new(); n], vec![Vec::new(); n]);
    let mut runs = Vec::new();
    for (i, e) in roads.edges.iter().enumerate() {
        let reversed: Vec<[f32; 2]> = e.line.iter().rev().copied().collect();
        for (back, offs) in [(false, &e.forth), (true, &e.back)] {
            let (line, trim, from, to) = if back { (&reversed, [e.stop[1], e.stop[0]], e.to, e.from) } else { (&e.line, e.stop, e.from, e.to) };
            let lanes: Vec<_> = offs.iter().map(|off| beside(line, *off, trim)).enumerate().filter(|(_, pts)| pts.len() >= 2).collect();
            let Some((_, pts)) = lanes.first() else { continue };
            let heading = [unit(sub(pts[1], pts[0])), unit(sub(pts[pts.len() - 1], pts[pts.len() - 2]))];
            runs.push(Run { edge: i, back, from: from as usize, to: to as usize, lanes, heading });
        }
    }
    let near_exit = |p: [f32; 2]| {
        exits.iter().any(|e| {
            let gap = sub(p, out.intersections[e.intersection as usize].center);
            dot(gap, gap) < EXIT_REACH_M * EXIT_REACH_M
        })
    };
    let open: Vec<bool> = roads.nodes.iter().map(|n| near_exit(n.at)).collect();
    drop_dead_ends(&mut runs, roads, &open);
    for r in runs {
        let e = &roads.edges[r.edge];
        let offs = if r.back { &e.back } else { &e.forth };
        for (k, pts) in r.lanes {
            let mut lane = Lane::new(out.lanes.len() as u32, LaneKind::Road, pts, e.speed);
            (lane.room, lane.below) = (room(e, offs[k], r.back), e.below);
            let tip = |s: f32| {
                let (at, heading) = lane.pose_at(s);
                Tip { lane: lane.id, edge: r.edge, back: r.back, k, of: offs.len(), at, heading }
            };
            outs[r.from].push(tip(0.0));
            ins[r.to].push(tip(lane.length));
            out.lanes.push(lane);
        }
    }
    let mut taken = vec![false; n];
    for exit in &exits {
        let center = out.intersections[exit.intersection as usize].center;
        let near: Vec<usize> = (0..n).filter(|i| dot(sub(roads.nodes[*i].at, center), sub(roads.nodes[*i].at, center)) < EXIT_REACH_M * EXIT_REACH_M).collect();
        // Lo que se desvía y lo lejos que cae cuentan los dos.
        let cost = |a: ([f32; 2], [f32; 2]), b: ([f32; 2], [f32; 2])| {
            let gap = sub(b.0, a.0);
            let (ahead, turn) = (dot(gap, a.1), dot(a.1, b.1));
            (ahead > -1.0 && turn > -0.3).then(|| ahead + 3.0 * cross(a.1, gap).abs() + 20.0 * (1.0 - turn))
        };
        for (_, id) in &exit.incoming {
            let l = &out.lanes[id.0 as usize];
            let end = l.pose_at(l.length);
            let next = near.iter().flat_map(|i| outs[*i].iter().map(move |t| (*i, t))).filter_map(|(i, t)| Some((cost(end, (t.at, t.heading))?, i, t.lane))).min_by(|a, b| a.0.total_cmp(&b.0));
            match next {
                Some((_, node, lane)) => {
                    taken[node] = true;
                    connect(&mut out.lanes, exit.intersection, *id, lane);
                }
                // La calle de verdad solo viene: se da la vuelta.
                None => {
                    if let Some((_, back)) = exit.outgoing.first() {
                        turn_back(&mut out.lanes, *id, *back);
                    }
                }
            }
        }
        for node in near {
            for t in ins[node].clone() {
                let best = exit.outgoing.iter().filter_map(|(_, o)| Some((cost((t.at, t.heading), out.lanes[o.0 as usize].pose_at(0.0))?, *o))).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, lane)) = best {
                    taken[node] = true;
                    connect(&mut out.lanes, exit.intersection, t.lane, lane);
                }
            }
        }
    }
    for (node, place) in roads.nodes.iter().enumerate() {
        if ins[node].is_empty() {
            continue;
        }
        let ix = out.intersections.len() as u16;
        let mut inter = Intersection { center: place.at, approaches: Vec::new(), signalized: false };
        let mut groups: BTreeMap<(usize, bool), u8> = BTreeMap::new();
        for t in &ins[node] {
            groups.entry((t.edge, t.back)).or_insert(0);
        }
        if place.lights && groups.len() > 1 && !taken[node] {
            inter.signalized = true;
            for (g, slot) in groups.values_mut().enumerate() {
                *slot = g as u8;
            }
            for (edge, back) in groups.keys() {
                inter.approaches.extend(ins[node].iter().find(|t| t.edge == *edge && t.back == *back).map(|t| t.lane));
            }
        }
        out.intersections.push(inter);
        let signalized = out.intersections[ix as usize].signalized;
        for t in &ins[node] {
            if signalized {
                out.lanes[t.lane.0 as usize].signal = Some((ix, groups[&(t.edge, t.back)]));
            }
            if taken[node] && !out.lanes[t.lane.0 as usize].next_lanes.is_empty() {
                continue;
            }
            let go = ways(t, &outs[node]);
            if go.is_empty() {
                // Fondo de saco: vuelve por la misma calle o, si es de sentido único, por la que tenga al lado.
                let own = outs[node].iter().filter(|o| o.edge == t.edge).min_by_key(|o| o.k.abs_diff(t.k));
                let beside = || {
                    let far = |p: [f32; 2]| dot(sub(p, t.at), sub(p, t.at));
                    let near = outs.iter().zip(&roads.nodes).flat_map(|(l, n)| l.iter().filter(|o| returns((place.at, t.heading), (n.at, o.heading))));
                    near.min_by(|a, b| far(a.at).total_cmp(&far(b.at)))
                };
                if let Some(o) = own.or_else(beside) {
                    turn_back(&mut out.lanes, t.lane, o.lane);
                }
            }
            for lane in go {
                connect(&mut out.lanes, ix, t.lane, lane);
            }
        }
    }
}

/// Carriles por cuadros, para no recorrer los de todo un municipio cada vez que se busca uno.
#[derive(Debug, Clone)]
pub(super) struct Quarters(HashMap<(i32, i32), Vec<u32>>);

const QUARTER_M: f32 = 48.0;
/// Por debajo de esto (carriles) se miran todos.
const FEW: usize = 6000;

impl Quarters {
    pub fn new(lanes: &[Lane]) -> Option<Self> {
        if lanes.len() < FEW {
            return None;
        }
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for l in lanes {
            let n = (l.length / 12.0).ceil().max(1.0) as i32;
            for i in 0..=n {
                let p = l.pose_at(l.length * i as f32 / n as f32).0;
                let list = cells.entry(Self::cell(p)).or_default();
                if list.last() != Some(&l.id.0) {
                    list.push(l.id.0);
                }
            }
        }
        Some(Self(cells))
    }

    fn cell(p: [f32; 2]) -> (i32, i32) {
        ((p[0] / QUARTER_M).floor() as i32, (p[1] / QUARTER_M).floor() as i32)
    }

    /// Los carriles que pasan a menos de `r` de `p` y alguno más, por orden.
    pub fn around(&self, p: [f32; 2], r: f32) -> Vec<LaneId> {
        let r = r + 8.0;
        let (lo, hi) = (Self::cell([p[0] - r, p[1] - r]), Self::cell([p[0] + r, p[1] + r]));
        let mut out: Vec<LaneId> = (lo.0..=hi.0).flat_map(|x| (lo.1..=hi.1).filter_map(move |z| self.0.get(&(x, z)))).flatten().map(|l| LaneId(*l)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::territory::RoadNode;

    fn edge(from: u32, to: u32, line: Vec<[f32; 2]>, forth: Vec<f32>, back: Vec<f32>) -> RoadEdge {
        RoadEdge { from, to, urban: true, below: false, speed: 11.0, stop: [5.0, 5.0], sides: [4.0, 4.0], forth, back, line }
    }

    /// Cruce en cruz de dos calles de dos sentidos, con las cuatro puntas sin salida.
    fn crossing(lights: bool) -> Roads {
        let ends = [[0.0, 0.0], [-80.0, 0.0], [80.0, 0.0], [0.0, -80.0], [0.0, 80.0]];
        Roads {
            nodes: ends.iter().enumerate().map(|(i, at)| RoadNode { at: *at, lights: lights && i == 0 }).collect(),
            edges: (1..5).map(|i| edge(0, i, vec![[0.0, 0.0], ends[i as usize]], vec![1.8], vec![1.8])).collect(),
        }
    }

    fn graph(roads: &Roads) -> LaneGraph {
        let mut g = LaneGraph { lanes: Vec::new(), intersections: Vec::new(), conflicts: Vec::new(), bus_stops: Vec::new() };
        join(&mut g, roads, Vec::new());
        link_back(&mut g.lanes);
        g.conflicts = compute_conflicts(&mut g.lanes);
        g
    }

    #[test]
    fn a_real_crossing_drives_on_the_right_and_leads_everywhere() {
        let g = graph(&crossing(true));
        let roads: Vec<&Lane> = g.lanes.iter().filter(|l| l.kind == LaneKind::Road).collect();
        assert_eq!(roads.len(), 8);
        // Hacia el este se va por el sur del eje (la z crece hacia el sur).
        let east = roads.iter().find(|l| l.pose_at(1.0).1[0] > 0.9 && l.waypoints[0][0] > 0.0).unwrap();
        assert!((east.waypoints[0][1] - 1.8).abs() < 1e-3);
        for l in &roads {
            let to_middle = l.signal.is_some();
            assert_eq!(l.next_lanes.len(), if to_middle { 3 } else { 1 }, "{:?}", l.waypoints);
            for n in &l.next_lanes {
                let n = g.lane(*n);
                let (a, b) = (l.waypoints[l.waypoints.len() - 1], n.waypoints[0]);
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 1e-3);
            }
        }
        assert_eq!(g.intersections.iter().filter(|i| i.signalized).map(|i| i.approaches.len()).collect::<Vec<_>>(), [4]);
    }

    /// Una autovía que acaba da la vuelta por la otra calzada; un sentido único que no lleva a nada no se usa.
    #[test]
    fn one_way_streets_never_leave_a_car_stuck() {
        let mut roads = crossing(false);
        let node = |at| RoadNode { at, lights: false };
        // Del extremo este salen y llegan dos calzadas separadas 12 m, y del oeste un callejón de sentido único.
        roads.nodes.extend([node([300.0, -6.0]), node([300.0, 6.0]), node([-200.0, 0.0]), node([-260.0, 0.0])]);
        roads.edges.extend([
            edge(2, 6, vec![[80.0, 0.0], [120.0, 6.0], [300.0, 6.0]], vec![0.0], vec![]),
            edge(5, 2, vec![[300.0, -6.0], [120.0, -6.0], [80.0, 0.0]], vec![0.0], vec![]),
            edge(1, 7, vec![[-80.0, 0.0], [-200.0, 0.0]], vec![0.0], vec![]),
            edge(7, 8, vec![[-200.0, 0.0], [-260.0, 0.0]], vec![0.0], vec![]),
        ]);
        let g = graph(&roads);
        assert_eq!(g.lanes.iter().filter(|l| l.kind == LaneKind::Road).count(), 10);
        assert!(g.lanes.iter().all(|l| !l.next_lanes.is_empty()));
        assert!(g.lanes.iter().any(|l| l.kind == LaneKind::UTurn && l.waypoints[0][0] > 290.0));
    }

    #[test]
    fn cars_flow_through_real_crossings_without_hitting() {
        for lights in [false, true] {
            let mut sim = TrafficSim::new(graph(&crossing(lights)), 6, 11);
            let start: Vec<LaneId> = sim.vehicles.iter().map(|v| v.lane).collect();
            for t in 0..6000 {
                sim.step(1.0 / 64.0, &[]);
                assert!(sim.collisions().is_empty(), "con semáforo {lights}, paso {t}");
            }
            assert!(sim.vehicles.iter().zip(start).any(|(v, l)| v.lane != l));
        }
    }

    #[test]
    fn lanes_keep_their_distance_in_bends_and_leave_something_between_close_nodes() {
        let line = [[0.0, 0.0], [30.0, 0.0], [30.0, 30.0]];
        let out = beside(&line, 2.0, [0.0, 0.0]);
        assert!((out[1][0] - 28.0).abs() < 1e-3 && (out[1][1] - 2.0).abs() < 1e-3, "{out:?}");
        let short = beside(&[[0.0, 0.0], [6.0, 0.0]], 1.5, [5.0, 5.0]);
        assert!(short[1][0] - short[0][0] > 2.0, "{short:?}");
    }

    #[test]
    fn the_quarters_find_the_same_lane() {
        let g = graph(&crossing(false));
        let q = Quarters::new(&g.lanes);
        assert!(q.is_none(), "en una red pequeña no hacen falta");
        let mut cells = Quarters(HashMap::new());
        for l in &g.lanes {
            for w in 0..=(l.length / 6.0) as i32 {
                cells.0.entry(Quarters::cell(l.pose_at(w as f32 * 6.0).0)).or_default().push(l.id.0);
            }
        }
        assert!(cells.around([40.0, 3.0], 5.0).iter().any(|l| g.lane(*l).nearest([40.0, 3.0]).1 < 1.3));
    }

    /// Los coches no pasan por dentro de las casas, ni del municipio ni de la plaza.
    #[test]
    fn installed_lanes_keep_out_of_houses() {
        use city_proto::{ManifestSource, ParcelManifest};
        use city_types::ParcelPlacement;
        use glam::Vec2;
        let city = City::load(&city_proto::city::cities_dir().join("palma")).unwrap().whole().unwrap();
        let Some(territory) = city.territory.clone() else { return };
        let side = city_proto::territory::TILE_M;
        let mut houses: HashMap<(i32, i32), Vec<Vec<Vec2>>> = HashMap::new();
        let mut add = |shape: Vec<Vec2>| {
            let (lo, hi) = shape.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            for x in (lo.x / 32.0).floor() as i32..=(hi.x / 32.0).floor() as i32 {
                for z in (lo.y / 32.0).floor() as i32..=(hi.y / 32.0).floor() as i32 {
                    houses.entry((x, z)).or_default().push(shape.clone());
                }
            }
        };
        for id in territory.tiles().collect::<Vec<_>>() {
            let corner = Vec2::new(id.0 as f32, id.1 as f32) * side;
            for v in territory.tile(id).unwrap().houses.iter().flat_map(|h| &h.volumes) {
                add(v.outline.iter().map(|p| corner + Vec2::from(*p)).collect());
            }
        }
        for dir in std::fs::read_dir(city.root.join("parcels")).unwrap().flatten() {
            let folder = dir.file_name().to_string_lossy().into_owned();
            let Some((district, module)) = city_types::parse_parcel_folder_name(&folder).filter(|(d, _)| d.x == 1) else { continue };
            let m = ParcelManifest::from_toml(&std::fs::read_to_string(dir.path().join("manifest.toml")).unwrap()).unwrap();
            let place = ParcelPlacement { district, module, size: m.size.into(), facing: m.facing };
            if let ManifestSource::Imported { buildings, .. } = &m.source {
                buildings.iter().for_each(|b| add(crate::layout::footprint(&place, &b.polygon)));
            }
        }
        let graph = LaneGraph::network(&city, 0);
        let (mut all, mut inside) = (0.0f32, Vec::new());
        for l in &graph.lanes {
            let n = (l.length / 2.0).ceil().max(1.0) as usize;
            let hits: Vec<[f32; 2]> = (0..=n).map(|i| l.pose_at(l.length * i as f32 / n as f32).0).filter(|p| houses.get(&((p[0] / 32.0).floor() as i32, (p[1] / 32.0).floor() as i32)).is_some_and(|near| near.iter().any(|h| crate::layout::inside(h, Vec2::from(*p))))).collect();
            all += l.length;
            if !hits.is_empty() {
                inside.push((hits.len() as f32 * l.length / (n + 1) as f32, l.kind, hits[hits.len() / 2]));
            }
        }
        inside.sort_by(|a, b| b.0.total_cmp(&a.0));
        let through: f32 = inside.iter().map(|l| l.0).sum();
        println!("{} carriles de {} pasan por dentro de una casa: {through:.0} m de {all:.0}", inside.len(), graph.lanes.len());
        for (m, kind, at) in inside.iter().take(60) {
            println!("  {m:.0} m {kind:?} en ({:.0}, {:.0})", at[0], at[1]);
        }
        for (m, kind, at) in inside.iter().filter(|l| (240.0..620.0).contains(&l.2[0]) && (-60.0..320.0).contains(&l.2[1])) {
            println!("  plaza: {m:.0} m {kind:?} en ({:.0}, {:.0})", at[0], at[1]);
        }
        assert!(through < all * 0.001, "{through} m");
    }

    /// Los coches van por la calzada: ni por la acera ni por donde ya no hay suelo.
    #[test]
    fn installed_lanes_run_on_the_road() {
        use city_proto::territory::{tile_at, Tile, TILE_M};
        let city = City::load(&city_proto::city::cities_dir().join("palma")).unwrap().whole().unwrap();
        let Some(territory) = city.territory.clone() else { return };
        let plaza: Vec<_> = city.zones.iter().map(|z| (z.coord.x, z.coord.z)).collect();
        // De cada tesela, los triángulos de lo que levanta del suelo, por cuadros de 8 m.
        type Raised = HashMap<(i32, i32), Vec<[[f32; 2]; 3]>>;
        let raised = |tile: &Tile| -> Raised {
            let mut out = Raised::new();
            for p in tile.patches.iter().filter(|p| p.surface.lift() > 0.05) {
                for t in p.triangles.chunks(3) {
                    let c = [p.points[t[0] as usize], p.points[t[1] as usize], p.points[t[2] as usize]];
                    let lo = |k: usize| c.iter().map(|q| q[k]).fold(f32::MAX, f32::min);
                    let hi = |k: usize| c.iter().map(|q| q[k]).fold(f32::MIN, f32::max);
                    for x in (lo(0) / 8.0) as i32..=(hi(0) / 8.0) as i32 {
                        for z in (lo(1) / 8.0) as i32..=(hi(1) / 8.0) as i32 {
                            out.entry((x, z)).or_default().push(c);
                        }
                    }
                }
            }
            out
        };
        let inside = |t: &[[f32; 2]; 3], p: [f32; 2]| {
            let side = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
            s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
        };
        let graph = LaneGraph::network(&city, 0);
        let mut points: HashMap<(i32, i32), Vec<(usize, [f32; 2])>> = HashMap::new();
        let mut step = Vec::new();
        for (i, l) in graph.lanes.iter().enumerate() {
            let n = (l.length / 2.0).ceil().max(1.0) as usize;
            step.push(l.length / n as f32);
            for k in 0..n {
                let p = l.pose_at(l.length * (k as f32 + 0.5) / n as f32).0;
                points.entry(tile_at(p[0], p[1])).or_default().push((i, p));
            }
        }
        let (mut all, mut nowhere, mut up) = (0.0f32, 0.0f32, HashMap::<usize, (f32, [f32; 2])>::new());
        for (id, list) in &points {
            all += list.iter().map(|(i, _)| step[*i]).sum::<f32>();
            if !territory.has(*id) {
                nowhere += list.iter().map(|(i, _)| step[*i]).sum::<f32>();
                continue;
            }
            if plaza.contains(id) {
                continue;
            }
            let near = raised(&territory.tile(*id).unwrap());
            for (i, p) in list {
                let q = [p[0] - id.0 as f32 * TILE_M, p[1] - id.1 as f32 * TILE_M];
                if near.get(&((q[0] / 8.0) as i32, (q[1] / 8.0) as i32)).is_some_and(|l| l.iter().any(|t| inside(t, q))) {
                    let e = up.entry(*i).or_insert((0.0, *p));
                    e.0 += step[*i];
                }
            }
        }
        let on_kerb: f32 = up.values().map(|v| v.0).sum();
        println!("de {all:.0} m de carril, {on_kerb:.0} van por la acera ({} carriles) y {nowhere:.0} sin suelo", up.len());
        let mut worst: Vec<_> = up.into_iter().collect();
        worst.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
        for (i, (m, p)) in worst.iter().take(25) {
            println!("  {m:.0} m {:?} en ({:.0}, {:.0})", graph.lanes[*i].kind, p[0], p[1]);
        }
        for (i, (m, p)) in worst.iter().filter(|w| (540.0..600.0).contains(&w.1 .1[0]) && (290.0..340.0).contains(&w.1 .1[1])) {
            println!("  aquí: {m:.0} m {:?} en ({:.0}, {:.0})", graph.lanes[*i].kind, p[0], p[1]);
        }
        let turns: f32 = worst.iter().filter(|w| matches!(graph.lanes[w.0].kind, LaneKind::Connector { .. })).map(|w| w.1 .0).sum();
        println!("en los cruces, {turns:.0} m");
        assert!(on_kerb < all * 0.005, "{on_kerb} m por la acera");
    }
}
