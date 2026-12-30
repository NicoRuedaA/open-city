//! Mide el tráfico de una ciudad entera, sin ventana: choques, atascos, y por qué parte de las calles se pasa.
//!
//!     cargo run --release -p city_sim --example mide_trafico -- <ciudad> [segundos] [semillas] [coches, en tanto por uno]
//!
//! `OC_DETALLE=1` dice en qué carriles iban los que se tocan; `OC_PARADOS=1`, a qué esperan los que acaban parados.
//! `OC_TAMANOS=largos` mezcla coches de 2,3 a 7,4 m y `OC_TAMANOS=camiones`, camiones de hasta 11,2 m y patinetes, como
//! las pruebas de `traffic.rs`.

use city_proto::city::{cities_dir, City};
use city_sim::traffic::{LaneGraph, LaneKind, TrafficSim};
use std::collections::BTreeMap;

const HZ: f32 = 64.0;

fn main() {
    let mut args = std::env::args().skip(1);
    let id = args.next().expect("falta la ciudad");
    let mut number = |or: f32| args.next().and_then(|v| v.parse::<f32>().ok()).unwrap_or(or);
    let (seconds, seeds, times) = (number(180.0), number(4.0) as u64, number(1.0));
    let start = std::time::Instant::now();
    let city = City::load(&cities_dir().join(&id)).unwrap();
    println!("abrir la ciudad: {:.2} s; redes: {}", start.elapsed().as_secs_f32(), city.networks.len());
    for (n, zones) in city.networks.iter().enumerate() {
        let start = std::time::Instant::now();
        let graph = LaneGraph::network(&city, n);
        let cars = (zones.iter().map(|z| city.zones[*z].cars).sum::<usize>() as f32 * times) as usize;
        let road: Vec<usize> = graph.lanes.iter().filter(|l| l.kind == LaneKind::Road).map(|l| l.id.0 as usize).collect();
        let long: f32 = road.iter().map(|l| graph.lanes[*l].length).sum();
        println!("red {n}: {} distritos, {} carriles, {long:.0} m, {cars} coches; hecha en {:.2} s", zones.len(), graph.lanes.len(), start.elapsed().as_secs_f32());
        // De todo carril se llega a todos: hacia delante y hacia atrás desde el primero.
        let mut back = vec![Vec::new(); graph.lanes.len()];
        graph.lanes.iter().for_each(|l| l.next_lanes.iter().for_each(|m| back[m.0 as usize].push(l.id.0 as usize)));
        let reach = |next: &dyn Fn(usize) -> Vec<usize>| {
            let (mut seen, mut stack) = (vec![false; graph.lanes.len()], road.first().copied().into_iter().collect::<Vec<_>>());
            while let Some(l) = stack.pop() {
                if !std::mem::replace(&mut seen[l], true) {
                    stack.extend(next(l));
                }
            }
            road.iter().filter(|l| !seen[**l]).count()
        };
        println!("  sin llegar: {}; sin volver: {}", reach(&|l| graph.lanes[l].next_lanes.iter().map(|m| m.0 as usize).collect()), reach(&|l| back[l].clone()));
        let runs: Vec<_> = (0..seeds).map(|seed| { let g = graph.clone(); std::thread::spawn(move || run(g, cars, seed + 1, seconds)) }).collect();
        let mut used = vec![false; graph.lanes.len()];
        for (seed, r) in runs.into_iter().enumerate() {
            let r = r.join().unwrap();
            println!("  semilla {}: {} coches, choques {} {:?}; {:.0} m por coche en la última mitad (mínimo {:.0}); parados al final más de 60 s: {:?}; {:.3} ms por paso", seed + 1, r.cars, r.hits.len(), r.hits.iter().take(60).collect::<Vec<_>>(), r.mean, r.least, r.stuck, r.ms);
            used.iter_mut().zip(r.used).for_each(|(a, b)| *a |= b);
        }
        println!("  carriles por los que ha pasado alguien: {} de {}", road.iter().filter(|l| used[**l]).count(), road.len());
    }
}

struct Run {
    cars: usize,
    /// Parejas que se han tocado, con el sitio.
    hits: Vec<(u32, u32, [i32; 2])>,
    mean: f32,
    least: f32,
    stuck: Vec<[i32; 2]>,
    used: Vec<bool>,
    ms: f32,
}

fn run(graph: LaneGraph, cars: usize, seed: u64, seconds: f32) -> Run {
    let mut used = vec![false; graph.lanes.len()];
    let mut sim = TrafficSim::new(graph, cars, seed);
    let sizes = std::env::var("OC_TAMANOS").unwrap_or_default();
    for id in 0..sim.vehicles.len() as u32 {
        let (long, wide, top) = match (sizes.as_str(), id % 10) {
            ("largos", _) => { let s = [(7.4, 2.05), (2.3, 1.1), (6.1, 2.0), (4.0, 1.7), (5.9, 2.05), (4.4, 1.85)][id as usize % 6]; (s.0, s.1, f32::INFINITY) }
            ("camiones", 3) => { let s = [(11.2, 2.54), (6.3, 2.5), (9.2, 2.54), (5.2, 2.0)][(id / 10) as usize % 4]; (s.0, s.1, 12.0) }
            ("camiones", 7) => (1.1, 0.5, 6.2),
            ("camiones", _) => (4.3, 1.8, f32::INFINITY),
            _ => break,
        };
        sim.resize(id, long, wide);
        sim.limit(id, top);
    }
    let (mut hits, mut gone, mut still) = (BTreeMap::new(), vec![0.0f32; sim.vehicles.len()], vec![0.0f32; sim.vehicles.len()]);
    let start = std::time::Instant::now();
    let steps = (seconds * HZ) as usize;
    for t in 0..steps {
        sim.step(1.0 / HZ, &[]);
        for (a, b) in sim.collisions() {
            let (p, _) = sim.pose(&sim.vehicles[sim.index_of(a).unwrap()]);
            if std::env::var_os("OC_DETALLE").is_some() && !hits.contains_key(&(a, b)) {
                let (u, w) = (&sim.vehicles[sim.index_of(a).unwrap()], &sim.vehicles[sim.index_of(b).unwrap()]);
                let one = |v: &city_sim::traffic::Vehicle| { let l = sim.graph.lane(v.lane); format!("{:?} n{} {:.0}/{:.0} v{:.1} {:?}→{:?}", l.kind, l.id.0, v.s, l.length, v.v, l.waypoints[0].map(|c| c as i32), l.waypoints.last().unwrap().map(|c| c as i32)) };
                println!("DET {:?} | {} | {} | conflicto {}", p.map(|c| c as i32), one(u), one(w), sim.graph.conflicts[u.lane.0 as usize].contains(&w.lane));
            }
            hits.entry((a, b)).or_insert([p[0] as i32, p[1] as i32]);
        }
        for (i, v) in sim.vehicles.iter().enumerate() {
            used[v.lane.0 as usize] = true;
            still[i] = if v.v < 0.1 { still[i] + 1.0 / HZ } else { 0.0 };
            if t >= steps / 2 {
                gone[i] += v.v / HZ;
            }
        }
    }
    if std::env::var_os("OC_PARADOS").is_some() {
        for (v, _) in sim.vehicles.iter().zip(&still).filter(|(_, s)| **s > 60.0) {
            let l = sim.graph.lane(v.lane);
            println!("PAR s{seed} id{} {:?} n{} {:.0}/{:.0} en {:?} sigue {:?}", v.id, l.kind, l.id.0, v.s, l.length, sim.pose(v).0.map(|c| c as i32), v.next.map(|n| (n.0, sim.graph.lane(n).waypoints.last().unwrap().map(|c| c as i32), sim.graph.conflicts[n.0 as usize].iter().map(|c| c.0).collect::<Vec<_>>())));
        }
    }
    let ms = start.elapsed().as_secs_f32() * 1000.0 / steps as f32;
    let stuck = sim.vehicles.iter().zip(&still).filter(|(_, s)| **s > 60.0).map(|(v, _)| sim.pose(v).0.map(|c| c as i32)).collect();
    let n = gone.len().max(1) as f32;
    Run { cars: sim.vehicles.len(), hits: hits.into_iter().map(|((a, b), p)| (a, b, p)).collect(), mean: gone.iter().sum::<f32>() / n, least: gone.iter().copied().fold(f32::MAX, f32::min), stuck, used, ms }
}
