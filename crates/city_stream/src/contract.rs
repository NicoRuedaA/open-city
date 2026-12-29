//! Vinculación de nodos glTF de una parcela con el contrato de nombres (documento 04 §5).
//!
//! `city_app` instancia cada `.glb` bajo una entidad [`ParcelLayerRoot`] y marca [`LayerReady`] cuando
//! la instancia está completa. [`tag_ready_layers`] recorre los descendientes y añade los componentes
//! del contrato a partir de `Name`. Solo depende de `bevy_ecs` (documento 02 §3, regla 5).

use crate::{MeshLayer, StructCollider, StructMesh};
use bevy_ecs::prelude::*;
pub use city_types::{classify_node_name, ContractNode, PortalPartKind};
use city_types::ParcelId;

/// Archivo `.glb` de la parcela (documento 04 §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParcelLayer {
    Lod0,
    Lod1,
    Lod2,
    Interior,
    Collision,
}

impl ParcelLayer {
    pub const ALL: [ParcelLayer; 5] =
        [ParcelLayer::Lod0, ParcelLayer::Lod1, ParcelLayer::Lod2, ParcelLayer::Interior, ParcelLayer::Collision];

    pub const fn file_name(self) -> &'static str {
        match self {
            ParcelLayer::Lod0 => "exterior_lod0.glb",
            ParcelLayer::Lod1 => "exterior_lod1.glb",
            ParcelLayer::Lod2 => "exterior_lod2.glb",
            ParcelLayer::Interior => "interior.glb",
            ParcelLayer::Collision => "collision.glb",
        }
    }

    const fn mesh_layer(self) -> Option<MeshLayer> {
        match self {
            ParcelLayer::Lod0 => Some(MeshLayer::ExteriorLod0),
            ParcelLayer::Lod1 => Some(MeshLayer::ExteriorLod1),
            ParcelLayer::Interior => Some(MeshLayer::Interior),
            ParcelLayer::Lod2 | ParcelLayer::Collision => None,
        }
    }
}

/// Raíz de la instancia de un `.glb` de parcela.
#[derive(Component, Debug, Clone, Copy)]
pub struct ParcelLayerRoot {
    pub parcel: ParcelId,
    pub layer: ParcelLayer,
}

/// La instancia del `.glb` está completa (la inserta `city_app` al poner su última pieza).
#[derive(Component, Debug, Default)]
pub struct LayerReady;

/// Trozo de una capa que entró repartida en varios. Comparte edificio y capa con la raíz de la capa,
/// que no lo lleva y es la última en estar lista.
#[derive(Component, Debug, Default)]
pub struct LayerPart;

/// Lo que puede entrar en un fotograma: piezas de edificios y tiempo para unir sus fachadas.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Pace {
    pub pieces: usize,
    pub join: std::time::Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self { pieces: 400, join: std::time::Duration::from_micros(1500) }
    }
}

impl Pace {
    /// Con el juego tapado por la pantalla de carga nadie nota los tirones.
    pub const HIDDEN: Self = Self { pieces: 6000, join: std::time::Duration::from_millis(20) };
}

/// Ya etiquetada.
#[derive(Component, Debug, Default)]
pub struct LayerTagged;

/// Parte de portal en la escena (documento 04 §5).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortalPart {
    pub parcel: ParcelId,
    pub uid: u32,
    pub kind: PortalPartKind,
}

/// Mueble suelto de un edificio (`prop_<uid>_mesh` / `prop_<uid>_col`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropPart {
    pub parcel: ParcelId,
    pub uid: u32,
    pub col: bool,
}

/// `room_vol_<planta>_<id>`: caja AABB invisible para la oclusión de Etapa 1 (documento 04 §1).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomVolume {
    pub parcel: ParcelId,
    pub floor: u32,
    pub id: u32,
}

/// `nav_link_<id>_a` / `_b` (documento 03 §7).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavLinkEnd {
    pub parcel: ParcelId,
    pub id: u32,
    pub is_b: bool,
}

/// Etiqueta las capas marcadas con [`LayerReady`].
pub fn tag_ready_layers(
    mut commands: Commands,
    roots: Query<(Entity, &ParcelLayerRoot), (With<LayerReady>, Without<LayerTagged>)>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    for (root, info) in &roots {
        let parcel = info.parcel;
        for e in children.iter_descendants(root) {
            let Some(node) = names.get(e).ok().and_then(|n| classify_node_name(n.as_str())) else { continue };
            match node {
                ContractNode::StructMesh(node) => {
                    if let Some(layer) = info.layer.mesh_layer() {
                        commands.entity(e).insert(StructMesh { parcel, node, layer });
                    }
                }
                ContractNode::StructCol(node) | ContractNode::StructColPart(node) => {
                    // Avian crea el colisionador en las entidades de primitiva (hijas del nodo): se etiquetan todas.
                    commands.entity(e).insert(StructCollider { parcel, node });
                    for d in children.iter_descendants(e) {
                        commands.entity(d).insert(StructCollider { parcel, node });
                    }
                }
                ContractNode::Portal(uid, kind) => {
                    commands.entity(e).insert(PortalPart { parcel, uid, kind });
                    if kind == PortalPartKind::Col {
                        for d in children.iter_descendants(e) {
                            commands.entity(d).insert(PortalPart { parcel, uid, kind });
                        }
                    }
                }
                ContractNode::Room { floor, id } => {
                    commands.entity(e).insert(RoomVolume { parcel, floor, id });
                }
                ContractNode::NavLink { id, is_b } => {
                    commands.entity(e).insert(NavLinkEnd { parcel, id, is_b });
                }
                ContractNode::Prop { uid, col } => {
                    commands.entity(e).insert(PropPart { parcel, uid, col });
                    if col {
                        for d in children.iter_descendants(e) {
                            commands.entity(d).insert(PropPart { parcel, uid, col });
                        }
                    }
                }
                ContractNode::StaticCol(_) | ContractNode::Lod2Proxy => {}
            }
        }
        commands.entity(root).insert(LayerTagged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_types::StructuralNodeId;

    #[test]
    fn classify_names() {
        use ContractNode::*;
        assert_eq!(classify_node_name("struct_012_mesh"), Some(StructMesh(StructuralNodeId(12))));
        assert_eq!(classify_node_name("struct_20_col"), Some(StructCol(StructuralNodeId(20))));
        assert_eq!(classify_node_name("struct_20_col_part2"), Some(StructColPart(StructuralNodeId(20))));
        assert_eq!(classify_node_name("portal_1_leaf"), Some(Portal(1, PortalPartKind::Leaf)));
        assert_eq!(classify_node_name("portal_1_frame"), Some(Portal(1, PortalPartKind::Frame)));
        assert_eq!(classify_node_name("room_vol_01_03"), Some(Room { floor: 1, id: 3 }));
        assert_eq!(classify_node_name("nav_link_2_b"), Some(NavLink { id: 2, is_b: true }));
        assert_eq!(classify_node_name("static_col_001"), Some(StaticCol(1)));
        assert_eq!(classify_node_name("lod2_proxy"), Some(Lod2Proxy));
        assert_eq!(classify_node_name("struct_20_col_partx"), None);
        assert_eq!(classify_node_name("portal_1_door"), None);
        assert_eq!(classify_node_name("Cube.001"), None);
    }
}
