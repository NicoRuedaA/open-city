//! Criterio F1 (documento 06 §5): tras destruir un nodo, guardar y recargar, el nodo y los colapsados
//! en cascada siguen `Collapsed`, con malla (LOD0 y LOD1) oculta y colisionador desactivado (Avian3D).
//!
//! La jerarquía de entidades reproduce el árbol de nodos de los `.glb` reales del piloto (nombres e
//! hijos, leídos del bloque JSON del GLB), con una entidad hija por malla como hace el cargador de Bevy.

use avian3d::prelude::ColliderDisabled;
use bevy::prelude::*;
use city_proto::{decode_delta_log, encode_delta_log, ParcelManifest};
use city_sim::{replay_chunk_log, ParcelSim};
use city_stream::*;
use city_types::*;
use std::collections::{BTreeMap, BTreeSet};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo/parcels/d0_0_m01_01");

fn load() -> ParcelSim {
    let m = std::fs::read_to_string(format!("{DIR}/manifest.toml")).unwrap();
    ParcelSim::from_manifest(&ParcelManifest::from_toml(&m).unwrap(), "d0_0_m01_01").unwrap()
}

fn glb_json(file: &str) -> serde_json::Value {
    let b = std::fs::read(format!("{DIR}/{file}")).unwrap();
    assert_eq!(&b[0..4], b"glTF", "{file}: no es GLB (¿falta `git lfs pull`?)");
    let len = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&b[20..20 + len]).unwrap()
}

fn spawn_gltf_tree(world: &mut World, parent: Entity, g: &serde_json::Value, node: usize) {
    let n = &g["nodes"][node];
    let e = world.spawn((Name::new(n["name"].as_str().unwrap().to_string()), Transform::default(), Visibility::Inherited, ChildOf(parent))).id();
    if n.get("mesh").is_some() {
        world.spawn((Name::new("primitive"), Transform::default(), Visibility::Inherited, ChildOf(e)));
    }
    for c in n["children"].as_array().into_iter().flatten() {
        spawn_gltf_tree(world, e, g, c.as_u64().unwrap() as usize);
    }
}

/// Monta las capas de la parcela y la registra como cargada.
fn spawn_parcel(app: &mut App, sim: ParcelSim) {
    let world = app.world_mut();
    let root = world.spawn((ParcelBounds { parcel: sim.id, height_m: 10.5 }, Visibility::Inherited)).id();
    for layer in ParcelLayer::ALL {
        let g = glb_json(layer.file_name());
        let lr = world
            .spawn((ParcelLayerRoot { parcel: sim.id, layer }, LayerReady, Visibility::Inherited, ChildOf(root)))
            .id();
        for n in g["scenes"][0]["nodes"].as_array().unwrap() {
            spawn_gltf_tree(world, lr, &g, n.as_u64().unwrap() as usize);
        }
    }
    world.resource_mut::<LoadedParcels>().0.insert(sim.id, sim);
}

/// Fase 2: el paño que rompe la explosión desaparece en el mismo fotograma;
/// el que cae por falta de apoyo conserva su retardo.
#[test]
fn blasted_node_breaks_in_the_same_frame() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins((CityStreamPlugin, city_physics::CityPhysicsPlugin, city_render::CityRenderPlugin))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(1)))
        .insert_resource(ViewerPos([32.0, 2.0, -10.0]));
    let sim = load();
    let id = sim.id;
    spawn_parcel(&mut app, sim);
    app.update();
    app.update();

    let impact = StructuralNodeId(100);
    {
        let w = app.world_mut();
        let d = WorldDelta::WallBreached { parcel_id: id, node_id: impact, impulse: [0.0; 3] };
        w.resource_mut::<LoadedParcels>().0.get_mut(&id).unwrap().apply(&d, 0.5).unwrap();
        w.resource_mut::<LoadedParcels>().0.get_mut(&id).unwrap().graph.resolve_cascades(None);
        w.resource_mut::<BlastBreaks>().0.insert((id, impact), city_stream::BlastHit::default());
    }
    app.update();

    let w = app.world_mut();
    assert!(w.resource::<BlastBreaks>().0.is_empty(), "la lista se vacía cada fotograma");
    let (mut hit, mut waiting) = (0, 0);
    for (m, active, vis, col) in w.query::<(&StructMesh, &StructActive, &Visibility, Has<Collapsing>)>().iter(w) {
        if m.node == impact {
            assert!(!col && *vis == Visibility::Hidden, "impactado aún en pie: {:?}", m.layer);
            hit += 1;
        } else if !active.0 {
            assert!(col && *vis != Visibility::Hidden, "{:?} cayó sin su retardo", m.node);
            waiting += 1;
        }
    }
    assert!(hit > 0 && waiting > 0, "impactado {hit}, en espera {waiting}");
}

#[test]
fn collapsed_nodes_hidden_in_lod0_lod1_and_colliders_disabled_after_reload() {
    // Partida: romper el forjado de P1 y guardar.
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
    app.insert_resource(ViewerPos([32.0, 2.0, -84.0])); // a 100 m: LOD1
    let sim = parcels.remove(&live.id).unwrap();
    spawn_parcel(&mut app, sim);
    app.update();
    app.update();

    let world = app.world_mut();
    let mut hidden = BTreeMap::<MeshLayer, usize>::new();
    let mut q = world.query::<(&StructMesh, &Visibility)>();
    for (m, vis) in q.iter(world) {
        if collapsed.contains(&m.node) {
            assert_eq!(*vis, Visibility::Hidden, "malla {:?} {:?}", m.node, m.layer);
            *hidden.entry(m.layer).or_default() += 1;
        } else {
            assert_eq!(*vis, Visibility::Inherited, "malla intacta {:?} {:?}", m.node, m.layer);
        }
    }
    // 14 colapsados: 13 en LOD0 y LOD1 + 1 tramo de escalera (130) en interior.
    assert_eq!(hidden.get(&MeshLayer::ExteriorLod0), Some(&13));
    assert_eq!(hidden.get(&MeshLayer::ExteriorLod1), Some(&13));
    assert_eq!(hidden.get(&MeshLayer::Interior), Some(&1));

    let mut q = world.query::<(&StructCollider, Has<ColliderDisabled>)>();
    let mut nodes = BTreeSet::new();
    for (c, disabled) in q.iter(world) {
        assert_eq!(disabled, collapsed.contains(&c.node), "colisionador {:?}", c.node);
        nodes.insert(c.node);
    }
    assert_eq!(nodes.len(), 21, "un colisionador por nodo estructural");

    // Capas: a 100 m se muestra LOD1; LOD0, LOD2, interior y colisión ocultos.
    let mut q = world.query::<(&ParcelLayerRoot, &Visibility)>();
    for (r, vis) in q.iter(world) {
        let want = if r.layer == ParcelLayer::Lod1 { Visibility::Inherited } else { Visibility::Hidden };
        assert_eq!(*vis, want, "capa {:?}", r.layer);
    }
    // Volúmenes de habitación ocultos y enlaces de navegación etiquetados.
    let mut q = world.query::<(&RoomVolume, &Visibility)>();
    assert_eq!(q.iter(world).filter(|(_, v)| **v == Visibility::Hidden).count(), 3);
    let mut q = world.query::<&NavLinkEnd>();
    assert_eq!(q.iter(world).count(), 4);
}
