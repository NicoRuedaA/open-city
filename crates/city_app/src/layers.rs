//! Los edificios entran por partes.
//!
//! Un edificio grande son diez mil piezas en cinco archivos. Bevy las mete
//! todas en el fotograma en que acaba de leerlos, y el juego se paraba hasta
//! 190 ms. Aquí cada capa se reparte en trozos de [`PART`] piezas y en cada
//! fotograma entran los que caben en [`Pace`]. Cada trozo es una capa más
//! ([`ParcelLayerRoot`]), así que lo que viene detrás (etiquetar, pintar,
//! unir fachadas, colisiones) también se reparte. El último trozo va en la
//! raíz de la capa: cuando ella está lista, lo está la capa entera.
//!
//! A la gráfica solo suben las mallas que se van a dibujar sueltas: ni las de
//! choque, que no se ven, ni las de fachada, que se unen por grupos
//! ([`city_render::batch`]).

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::gltf::{GltfAssetLabel, GltfLoaderSettings, GltfMaterialName};
use bevy::prelude::*;
use bevy::world_serialization::WorldAsset;
use city_render::batch::to_gpu;
use city_stream::{classify_node_name, ContractNode, LayerPart, LayerReady, Pace, ParcelLayer, ParcelLayerRoot};

/// Piezas de un trozo.
const PART: usize = 350;

/// Capa a medio poner: su escena y cuántos nodos lleva ya puestos.
#[derive(Component, Debug)]
pub struct LayerFill {
    scene: Handle<WorldAsset>,
    next: usize,
}

pub struct LayersPlugin;

impl Plugin for LayersPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pace>().add_systems(SpawnScene, fill_layers);
    }
}

/// Pide el archivo de una capa, sin mandar nada aún a la gráfica.
pub fn load_layer(assets: &AssetServer, file: String) -> LayerFill {
    let scene = assets
        .load_builder()
        .with_settings(|s: &mut GltfLoaderSettings| s.load_meshes = RenderAssetUsages::MAIN_WORLD)
        .load(GltfAssetLabel::Scene(0).from_asset(file));
    LayerFill { scene, next: 0 }
}

/// Las que dejan ver y pisar el edificio, antes.
fn rank(layer: ParcelLayer) -> u8 {
    match layer {
        ParcelLayer::Lod2 => 0,
        ParcelLayer::Collision => 1,
        ParcelLayer::Lod1 => 2,
        ParcelLayer::Lod0 => 3,
        ParcelLayer::Interior => 4,
    }
}

pub fn fill_layers(
    mut commands: Commands,
    pace: Res<Pace>,
    scenes: Res<Assets<WorldAsset>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut filling: Query<(Entity, &ParcelLayerRoot, &ChildOf, &mut LayerFill)>,
) {
    if filling.is_empty() {
        return;
    }
    let mut list: Vec<_> = filling.iter_mut().filter(|f| scenes.contains(&f.3.scene)).collect();
    list.sort_by_key(|f| rank(f.1.layer));
    let mut left = pace.pieces as isize;
    for (main, info, parcel, mut fill) in list {
        let Some(world) = scenes.get(&fill.scene).map(|s| &s.world) else { continue };
        // La escena tiene una raíz y debajo, en fila, los nodos del archivo.
        let nodes: Vec<Entity> = world.iter_entities().filter(|e| e.contains::<Transform>() && !e.contains::<ChildOf>()).filter_map(|e| e.get::<Children>()).flat_map(|c| c.iter()).collect();
        loop {
            if left <= 0 {
                return;
            }
            let (from, mut size) = (fill.next, 0);
            while fill.next < nodes.len() && size < PART {
                size += tree_size(world, nodes[fill.next]);
                fill.next += 1;
            }
            let last = fill.next == nodes.len();
            let root = if last { main } else { commands.spawn((Name::new(info.layer.file_name()), *info, LayerPart, Transform::default(), Visibility::default(), ChildOf(parcel.parent()))).id() };
            for n in &nodes[from..fill.next] {
                copy(&mut commands, &mut meshes, world, *n, root, info.layer, false);
            }
            let mut root = commands.entity(root);
            root.insert(LayerReady);
            if info.layer == ParcelLayer::Collision {
                root.insert(city_physics::collision_layer_components());
            }
            left -= size.max(1) as isize;
            if last {
                root.remove::<LayerFill>();
                break;
            }
        }
    }
}

fn tree_size(world: &World, e: Entity) -> usize {
    1 + world.get::<Children>(e).map_or(0, |c| c.iter().map(|c| tree_size(world, c)).sum())
}

/// Copia un nodo con lo que lleva debajo. `joined`: su malla se dibujará dentro de un grupo.
fn copy(commands: &mut Commands, meshes: &mut Assets<Mesh>, world: &World, from: Entity, parent: Entity, layer: ParcelLayer, joined: bool) {
    let node = world.entity(from);
    let mut to = commands.spawn((node.get::<Transform>().copied().unwrap_or_default(), Visibility::default(), ChildOf(parent)));
    let name = node.get::<Name>();
    if let Some(n) = name {
        to.insert(n.clone());
    }
    if let Some(mesh) = node.get::<Mesh3d>() {
        to.insert(mesh.clone());
        if let Some(b) = node.get::<Aabb>() {
            to.insert(*b);
        }
        if layer != ParcelLayer::Collision {
            if let Some(m) = node.get::<MeshMaterial3d<StandardMaterial>>() {
                to.insert(m.clone());
            }
            // Por este nombre se le pone luego su textura (`city_render::facade_materials`).
            if let Some(n) = node.get::<GltfMaterialName>() {
                to.insert(n.clone());
            }
            if !joined {
                to_gpu(meshes, mesh);
            }
        }
    }
    let to = to.id();
    let facade = matches!(layer, ParcelLayer::Lod0 | ParcelLayer::Lod1) && name.is_some_and(|n| matches!(classify_node_name(n), Some(ContractNode::StructMesh(_))));
    for c in node.get::<Children>().into_iter().flatten() {
        copy(commands, meshes, world, *c, to, layer, joined || facade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una capa entra por trozos, entera, y cada malla con el nombre de su material, que es por lo que se viste.
    #[test]
    fn a_layer_comes_in_parts_with_its_material_names() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_asset::<WorldAsset>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .add_plugins(LayersPlugin);
        const NODES: usize = 1000;
        let mut world = World::new();
        let top = world.spawn(Transform::default()).id();
        for i in 0..NODES {
            let node = world.spawn((Transform::default(), Name::new(format!("struct_{i}_mesh")), ChildOf(top))).id();
            world.spawn((Mesh3d::default(), MeshMaterial3d::<StandardMaterial>::default(), GltfMaterialName("palma_muro".into()), ChildOf(node)));
        }
        let scene = app.world_mut().resource_mut::<Assets<WorldAsset>>().add(WorldAsset::new(world));
        let info = ParcelLayerRoot { parcel: city_types::ParcelId(1), layer: ParcelLayer::Lod0 };
        let house = app.world_mut().spawn_empty().id();
        let main = app.world_mut().spawn((info, LayerFill { scene, next: 0 }, ChildOf(house))).id();
        app.update();
        assert!(!app.world().entity(main).contains::<LayerReady>(), "no cabe en un fotograma");
        for _ in 0..10 {
            app.update();
        }
        assert!(app.world().entity(main).contains::<LayerReady>());
        let w = app.world_mut();
        assert_eq!(w.query_filtered::<(), (With<Mesh3d>, With<GltfMaterialName>)>().iter(w).count(), NODES);
        assert!(w.query_filtered::<(), With<LayerPart>>().iter(w).count() > 1);
    }
}
