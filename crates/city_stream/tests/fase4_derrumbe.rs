//! Fase 4 sobre los edificios reales del mapa: intactos no cae nada, un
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
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/parcels");
    let mut dirs: Vec<_> = std::fs::read_dir(root).unwrap().flatten().collect();
    dirs.sort_by_key(|d| d.file_name());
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
