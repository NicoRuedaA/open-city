//! Fase 4 sobre los edificios de las ciudades instaladas: intactos no cae nada, un
//! agujero arriba no los tumba, sin planta baja caen enteros y sin media
//! planta baja no queda nada flotando.

use city_proto::ParcelManifest;
use city_sim::ParcelSim;
use city_types::{NodeState, StructuralNodeId, WorldDelta};

struct Case {
    folder: String,
    sim: ParcelSim,
    /// (id, cajas) de cada pieza.
    pieces: Vec<(u32, Vec<[f32; 7]>)>,
}

fn cases() -> Vec<Case> {
    // Una ciudad puede no tener parcelas: solo modelos.
    let parcels = |city: String| std::fs::read_dir(city_proto::city::cities_dir().join(city).join("parcels")).into_iter().flatten().flatten();
    let mut dirs: Vec<_> = city_proto::city::installed().into_iter().flat_map(parcels).collect();
    dirs.sort_by_key(|d| d.path());
    let mut out = Vec::new();
    for d in dirs {
        let folder = d.file_name().to_string_lossy().into_owned();
        let Ok(text) = std::fs::read_to_string(d.path().join("manifest.toml")) else { continue };
        let m = ParcelManifest::from_toml(&text).unwrap();
        let Some((full, _)) = city_procgen::expand_manifest(&m).unwrap() else { continue };
        let pieces = full.nodes.iter().map(|n| (n.id, n.boxes.clone())).collect();
        out.push(Case { sim: ParcelSim::from_manifest(&full, &folder).unwrap(), folder, pieces });
    }
    assert!(out.len() >= 40, "parcelas generadas: {}", out.len());
    out
}

fn bottom(b: &[f32; 7]) -> f32 {
    b[1] - b[4] / 2.0
}

fn break_nodes(sim: &mut ParcelSim, ids: &[u32]) -> usize {
    for &id in ids {
        let delta = WorldDelta::WallBreached { parcel_id: sim.id, node_id: StructuralNodeId(id), impulse: [0.0; 3] };
        sim.apply(&delta, 0.5).unwrap();
    }
    sim.graph.resolve_cascades(None).len()
}

fn standing(c: &Case) -> Vec<u32> {
    c.pieces
        .iter()
        .filter(|(id, b)| !b.is_empty() && *id != 1)
        .filter(|(id, _)| c.sim.graph.node(StructuralNodeId(*id)).unwrap().state != NodeState::Collapsed)
        .map(|p| p.0)
        .collect()
}

/// Piezas que nacen en el suelo (paños, tabiques, pilares y escalera).
fn ground(c: &Case, keep: impl Fn(&[f32; 7]) -> bool) -> Vec<u32> {
    c.pieces.iter().filter(|(id, b)| *id != 1 && b.iter().any(|b| bottom(b) < 0.3 && b[4] > 0.5 && keep(b))).map(|p| p.0).collect()
}

#[test]
fn intact_buildings_do_not_fall() {
    for mut c in cases() {
        for id in &c.sim.loose_nodes {
            println!("{}: suelta {id:?} {:?}", c.folder, c.pieces.iter().find(|p| p.0 == id.0).unwrap().1);
        }
        assert!(c.sim.loose_nodes.is_empty(), "{}: piezas sueltas {:?}", c.folder, c.sim.loose_nodes);
        assert_eq!(c.sim.graph.resolve_cascades(None), vec![], "{} intacto", c.folder);
    }
}

#[test]
fn small_hole_upstairs_is_local() {
    for mut c in cases() {
        let top = c.pieces.iter().flat_map(|p| &p.1).map(|b| b[1]).fold(0.0, f32::max);
        // Un paño de fachada a media altura.
        let Some(id) = c.pieces.iter().find(|(id, b)| *id != 1 && b.len() == 1 && b[0][4] > 2.0 && b[0][1] > top * 0.5).map(|p| p.0) else { continue };
        let total = standing(&c).len();
        let fallen = break_nodes(&mut c.sim, &[id]);
        assert!(fallen * 8 <= total, "{}: por un agujero cayeron {fallen} de {total}", c.folder);
    }
}

#[test]
fn without_ground_floor_everything_falls() {
    for mut c in cases() {
        let ids = ground(&c, |_| true);
        break_nodes(&mut c.sim, &ids);
        // Solo pueden quedar las losas apoyadas en el terreno.
        let left: Vec<u32> = standing(&c)
            .into_iter()
            .filter(|id| c.pieces.iter().any(|(i, b)| i == id && b.iter().all(|b| bottom(b) > 0.3)))
            .collect();
        assert!(left.is_empty(), "{}: quedan {left:?}", c.folder);
    }
}

#[test]
fn without_half_the_ground_floor_nothing_floats() {
    for mut c in cases() {
        let ids = ground(&c, |b| b[0] > 0.0);
        break_nodes(&mut c.sim, &ids);
        // Cada pieza en pie llega al suelo tocando otras en pie.
        let up = standing(&c);
        println!("{}: quedan {} de {}", c.folder, up.len(), c.pieces.len());
        let boxes = |id: u32| &c.pieces.iter().find(|p| p.0 == id).unwrap().1;
        let touch = |a: &[f32; 7], b: &[f32; 7]| {
            let r = |b: &[f32; 7]| (b[3] * b[3] + b[5] * b[5]).sqrt() / 2.0;
            (a[1] - b[1]).abs() <= (a[4] + b[4]) / 2.0 + 0.1 && (a[0] - b[0]).hypot(a[2] - b[2]) <= r(a) + r(b) + 0.1
        };
        let mut reached: Vec<u32> = up.iter().copied().filter(|&i| boxes(i).iter().any(|b| bottom(b) < 0.3)).collect();
        let mut k = 0;
        while k < reached.len() {
            let i = reached[k];
            for &j in &up {
                if !reached.contains(&j) && boxes(i).iter().any(|a| boxes(j).iter().any(|b| touch(a, b))) {
                    reached.push(j);
                }
            }
            k += 1;
        }
        assert_eq!(reached.len(), up.len(), "{}: hay piezas flotando", c.folder);
    }
}

/// Misiles contra la planta baja de un frente, como en la partida. Devuelve
/// cuántas piezas quedan en pie sobre el total.
fn shell(c: &mut Case, side: f32, shots: usize) -> (usize, usize) {
    let total = standing(c).len();
    let far = c.pieces.iter().filter(|p| p.0 != 1).flat_map(|p| &p.1).map(|b| b[2] * side).fold(0.0, f32::max);
    let half = c.pieces.iter().filter(|p| p.0 != 1).flat_map(|p| &p.1).map(|b| b[0].abs()).fold(0.0, f32::max);
    for k in 0..shots {
        // Reparto fijo: abajo casi siempre, alguno al primer piso.
        let x = half * 0.8 * (2.0 * ((k as f32 * 0.618).fract()) - 1.0);
        let p = [x, if k % 4 == 3 { 5.0 } else { 1.8 }, (far - 0.4) * side];
        let mut hits = Vec::new();
        for (id, boxes) in &c.pieces {
            if *id == 1 {
                continue;
            }
            let d = boxes
                .iter()
                .map(|b| {
                    let (s, co) = b[6].sin_cos();
                    let (dx, dz) = (p[0] - b[0], p[2] - b[2]);
                    let l = [dx * co - dz * s, p[1] - b[1], dx * s + dz * co];
                    let o = |v: f32, s: f32| (v.abs() - s / 2.0).max(0.0);
                    (o(l[0], b[3]).powi(2) + o(l[1], b[4]).powi(2) + o(l[2], b[5]).powi(2)).sqrt()
                })
                .fold(f32::MAX, f32::min);
            if 1100.0 * (1.0 - d / 5.5f32).max(0.0).powi(2) >= 400.0 {
                hits.push(*id);
            }
        }
        break_nodes(&mut c.sim, &hits);
    }
    (standing(c).len(), total)
}

/// Suelos en pie cogidos por un solo borde: todo lo que los toca, por debajo o
/// al lado, queda hacia el mismo sitio.
fn floating_floors(c: &Case) -> Vec<u32> {
    let up = standing(c);
    let boxes = |id: u32| &c.pieces.iter().find(|p| p.0 == id).unwrap().1;
    let flat = |b: &[f32; 7]| b[4] < 0.6 && b[3] > 1.2 && b[5] > 1.2;
    up.iter()
        .copied()
        .filter(|&i| boxes(i).len() == 1 && flat(&boxes(i)[0]) && bottom(&boxes(i)[0]) > 1.0)
        .filter(|&i| {
            let s = &boxes(i)[0];
            let near: Vec<[f32; 2]> = up
                .iter()
                .filter(|&&j| j != i)
                .flat_map(|&j| boxes(j))
                .filter(|b| (b[1] - s[1]).abs() <= (b[4] + s[4]) / 2.0 + 0.1)
                .filter(|b| b[1] < s[1] + 0.5)
                .filter_map(|b| {
                    // Punto de `b` más cercano al centro del suelo.
                    let (sn, co) = b[6].sin_cos();
                    let (dx, dz) = (s[0] - b[0], s[2] - b[2]);
                    let l = [(dx * co - dz * sn).clamp(-b[3] / 2.0, b[3] / 2.0), (dx * sn + dz * co).clamp(-b[5] / 2.0, b[5] / 2.0)];
                    let p = [b[0] + l[0] * co + l[1] * sn - s[0], b[2] - l[0] * sn + l[1] * co - s[2]];
                    (p[0].hypot(p[1]) <= s[3].hypot(s[5]) / 2.0 + 0.1).then_some(p)
                })
                .collect();
            // Abanico más estrecho que los cubre a todos: con dos bordes en
            // esquina ya son 90 grados.
            let mut dir: Vec<f32> = near.iter().map(|p| p[1].atan2(p[0])).collect();
            dir.sort_by(f32::total_cmp);
            let turn = std::f32::consts::TAU;
            let empty = (0..dir.len()).map(|k| (dir[(k + 1) % dir.len()] - dir[k]).rem_euclid(turn)).fold(0.0, f32::max);
            let fan = if dir.len() < 2 { 0.0 } else { turn - empty };
            !near.iter().any(|a| a[0].hypot(a[1]) < 0.6) && fan < 1.2
        })
        .collect()
}

#[test]
fn after_missiles_no_floor_hangs_from_one_edge() {
    let mut bad = Vec::new();
    for shots in [6, 14, 30] {
        for side in [-1.0, 1.0] {
            for mut c in cases().into_iter().filter(|c| c.folder.starts_with("d1_0")) {
                let (left, total) = shell(&mut c, side, shots);
                let f = floating_floors(&c);
                println!("{} {side:+} {shots:2} misiles: quedan {left} de {total}, suelos flotando {}", c.folder, f.len());
                bad.extend(f.into_iter().map(|i| (c.folder.clone(), shots, i)));
            }
        }
    }
    assert!(bad.is_empty(), "{} suelos flotando: {:?}", bad.len(), &bad[..bad.len().min(12)]);
}
