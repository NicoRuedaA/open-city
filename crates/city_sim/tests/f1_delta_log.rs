//! Criterios de aceptación de la Fase 1 sobre `ChunkDeltaLog` (documento 06 §5), nivel de simulación.
//! La comprobación de mallas LOD0/LOD1 y colisionador en ECS está en `city_physics/tests`.

use city_proto::{decode_delta_log, encode_delta_log, ParcelManifest};
use city_sim::*;
use city_types::*;
use std::collections::BTreeMap;

const PILOT: &str = include_str!("../../../ciudades/ejemplo/parcels/d0_0_m01_01/manifest.toml");
const FOLDER: &str = "d0_0_m01_01";
const RATIO: f32 = 0.5; // budgets.toml

fn load_pilot() -> ParcelSim {
    ParcelSim::from_manifest(&ParcelManifest::from_toml(PILOT).unwrap(), FOLDER).unwrap()
}

fn id(n: u32) -> StructuralNodeId {
    StructuralNodeId(n)
}

/// Nodos que deben colapsar al romper el forjado de P1 (100): todo lo que apoya, directa o indirectamente, solo en él.
fn expected_cascade() -> Vec<StructuralNodeId> {
    [110, 111, 112, 113, 120, 130, 200, 210, 211, 212, 213, 220, 300].map(id).to_vec()
}

#[test]
fn pilot_manifest_is_valid() {
    let p = load_pilot();
    assert_eq!(p.graph.nodes().len(), 1 + 3 * 6 + 2); // + 2 tramos de escalera
    assert_eq!(p.placement.owner_chunk(), ChunkCoord::new(0, 0));
}

#[test]
fn destroy_save_reload_keeps_cascade_collapsed() {
    // Partida en curso: romper el forjado 100 y resolver cascadas con presupuesto por tick.
    let mut live = load_pilot();
    let mut log = ChunkDeltaLog::new(live.placement.owner_chunk());
    let delta = WorldDelta::WallBreached { parcel_id: live.id, node_id: id(100), impulse: [0.0, -1.0, 0.0] };
    live.apply(&delta, RATIO).unwrap();
    log.push(1, DeltaOrigin::Local, delta, live.structural_hash).unwrap();
    let mut ticks = 0;
    while live.graph.pending_checks() > 0 {
        live.graph.resolve_cascades(Some(2));
        ticks += 1;
    }
    assert!(ticks > 1, "el presupuesto por tick reparte la cascada");
    let mut expected = expected_cascade();
    expected.push(id(100));
    expected.sort();
    assert_eq!(live.collapsed(), expected);
    // Las cascadas no se registran (documento 03 §6).
    assert_eq!(log.records.len(), 1);

    // Guardar y recargar en una parcela recién cargada.
    let bytes = encode_delta_log(&log).unwrap();
    let reloaded = decode_delta_log(&bytes).unwrap();
    let mut parcels = BTreeMap::from([(live.id, load_pilot())]);
    let report = replay_chunk_log(&reloaded, &mut parcels, RATIO);
    assert!(report.discarded.is_empty() && report.errors.is_empty());
    assert_eq!(report.applied, 1);
    let mut cascade: Vec<_> = report.cascade_collapses.iter().map(|(_, n)| *n).collect();
    cascade.sort();
    assert_eq!(cascade, expected_cascade());
    let p = &parcels[&live.id];
    assert_eq!(p.collapsed(), expected);
    assert_eq!(p.graph.pending_checks(), 0, "todas las cascadas resueltas antes de mostrar la parcela");
}

#[test]
fn log_with_mismatching_structural_hash_is_not_applied() {
    let p = load_pilot();
    let mut log = ChunkDeltaLog::new(p.placement.owner_chunk());
    log.push(1, DeltaOrigin::Local, WorldDelta::WallBreached { parcel_id: p.id, node_id: id(1), impulse: [0.0; 3] }, p.structural_hash ^ 1)
        .unwrap();
    let mut parcels = BTreeMap::from([(p.id, load_pilot())]);
    let report = replay_chunk_log(&decode_delta_log(&encode_delta_log(&log).unwrap()).unwrap(), &mut parcels, RATIO);
    assert_eq!(report.applied, 0);
    assert_eq!(
        report.discarded,
        vec![(p.id, DiscardReason::HashMismatch { stored: p.structural_hash ^ 1, loaded: p.structural_hash }, 1)]
    );
    assert!(parcels[&p.id].collapsed().is_empty());
}

#[test]
fn replay_orders_by_seq_and_is_idempotent_on_hp() {
    let p = load_pilot();
    let pid = p.id;
    let mut log = ChunkDeltaLog::new(p.placement.owner_chunk());
    log.push(5, DeltaOrigin::Local, WorldDelta::NodeDamaged { parcel_id: pid, node_id: id(20), hp: 200.0 }, p.structural_hash).unwrap();
    log.push(6, DeltaOrigin::Local, WorldDelta::NodeDamaged { parcel_id: pid, node_id: id(20), hp: 100.0 }, p.structural_hash).unwrap();
    log.push(7, DeltaOrigin::Local, WorldDelta::DoorStateChanged { parcel_id: pid, portal_uid: 1, is_open: true }, p.structural_hash).unwrap();
    log.records.reverse(); // desordenado en disco: se aplica por seq
    let mut parcels = BTreeMap::from([(pid, load_pilot())]);
    replay_chunk_log(&log, &mut parcels, RATIO);
    let n = parcels[&pid].graph.node(id(20)).unwrap();
    assert_eq!((n.hp, n.state), (100.0, NodeState::Damaged));
    assert!(parcels[&pid].doors[&1]);
}

#[test]
fn graph_validation_rules() {
    let mk = |id: u32, lb: bool, anchor: bool, sup: &[u32]| StructuralNode {
        id: StructuralNodeId(id),
        gltf_mesh_node: format!("struct_{id}_mesh"),
        gltf_collider_node: format!("struct_{id}_col"),
        hp: 10.0,
        max_hp: 10.0,
        is_load_bearing: lb,
        is_ground_anchor: anchor,
        supports: sup.iter().map(|&s| StructuralNodeId(s)).collect(),
        state: NodeState::Intact,
        fracture_prefab: None,
    };
    assert!(StructuralGraph::new(vec![mk(1, true, true, &[2]), mk(2, true, false, &[])]).is_ok());
    assert_eq!(
        StructuralGraph::new(vec![mk(1, true, true, &[2]), mk(2, true, false, &[3]), mk(3, true, false, &[2])]).unwrap_err(),
        GraphError::Cycle
    );
    assert_eq!(
        StructuralGraph::new(vec![mk(1, true, true, &[2]), mk(2, true, true, &[])]).unwrap_err(),
        GraphError::AnchorSupported(StructuralNodeId(2))
    );
    assert_eq!(
        StructuralGraph::new(vec![mk(1, true, true, &[]), mk(2, true, false, &[])]).unwrap_err(),
        GraphError::Unanchored(StructuralNodeId(2))
    );
    assert_eq!(
        StructuralGraph::new(vec![mk(1, true, true, &[2]), mk(2, false, false, &[3]), mk(3, false, false, &[])]).unwrap_err(),
        GraphError::NonLoadBearingSupports(StructuralNodeId(2))
    );
}
