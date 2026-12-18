//! Criterio F1 (documento 06 §5): tras destruir un nodo, guardar y recargar, el nodo y los colapsados
//! en cascada siguen `Collapsed`, con malla (LOD0 y LOD1) oculta y colisionador desactivado (Avian3D).

use avian3d::prelude::ColliderDisabled;
use bevy::prelude::*;
use city_app::pilot::spawn_pilot_entities;
use city_proto::{decode_delta_log, encode_delta_log, ParcelManifest};
use city_sim::{replay_chunk_log, ParcelSim};
use city_stream::{CityStreamPlugin, LoadedParcels, MeshLayer, StructCollider, StructMesh, ViewerPos};
use city_types::*;
use std::collections::{BTreeMap, BTreeSet};

const PILOT: &str = include_str!("../../../assets/parcels/d0_0_m01_01/manifest.toml");

fn load() -> ParcelSim {
    ParcelSim::from_manifest(&ParcelManifest::from_toml(PILOT).unwrap(), "d0_0_m01_01").unwrap()
}

#[test]
fn collapsed_nodes_hidden_in_lod0_lod1_and_colliders_disabled_after_reload() {
    // Partida: romper forjado P1 y guardar.
    let mut live = load();
    let mut log = ChunkDeltaLog::new(live.placement.owner_chunk());
    let d = WorldDelta::WallBreached { parcel_id: live.id, node_id: StructuralNodeId(100), impulse: [0.0; 3] };
    live.apply(&d, 0.5).unwrap();
    log.push(1, DeltaOrigin::Local, d, live.structural_hash).unwrap();
    let bytes = encode_delta_log(&log).unwrap();

    // Recarga en una App nueva.
    let mut parcels = BTreeMap::from([(live.id, load())]);
    replay_chunk_log(&decode_delta_log(&bytes).unwrap(), &mut parcels, 0.5);
    let collapsed: BTreeSet<StructuralNodeId> = parcels[&live.id].collapsed().into_iter().collect();
    assert_eq!(collapsed.len(), 14);

    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins((CityStreamPlugin, city_physics::CityPhysicsPlugin, city_render::CityRenderPlugin));
    // Observador a 100 m: LOD1 seleccionado; LOD0 oculto por LOD, no por colapso.
    app.insert_resource(ViewerPos([32.0, 2.0, -84.0]));
    let sim = parcels.remove(&live.id).unwrap();
    {
        let world = app.world_mut();
        let mut commands = world.commands();
        spawn_pilot_entities(&mut commands, None, None, &sim);
        world.flush();
    }
    app.world_mut().resource_mut::<LoadedParcels>().0.insert(sim.id, sim);
    app.update();
    app.update();

    let world = app.world_mut();
    let mut seen = 0;
    let mut q = world.query::<(&StructMesh, &Visibility)>();
    for (m, vis) in q.iter(world) {
        if collapsed.contains(&m.node) {
            assert_eq!(*vis, Visibility::Hidden, "malla {:?} {:?}", m.node, m.layer);
            seen += 1;
        } else if m.layer == MeshLayer::ExteriorLod1 {
            assert_eq!(*vis, Visibility::Inherited, "malla intacta {:?} en LOD1", m.node);
        }
    }
    assert_eq!(seen, 14 * 2, "LOD0 y LOD1");
    let mut q = world.query::<(&StructCollider, Has<ColliderDisabled>)>();
    let mut n = 0;
    for (c, disabled) in q.iter(world) {
        assert_eq!(disabled, collapsed.contains(&c.node), "colisionador {:?}", c.node);
        n += 1;
    }
    assert_eq!(n, 21);
}
