//! Estado simulado de una parcela cargada.

use crate::structure::{GraphError, StructuralGraph};
use city_proto::{ManifestError, ParcelManifest};
use city_types::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct ParcelSim {
    pub id: ParcelId,
    pub placement: ParcelPlacement,
    pub graph: StructuralGraph,
    pub structural_hash: u64,
    /// Estado de puertas por `portal_uid`.
    pub doors: BTreeMap<u32, bool>,
    /// Habitaciones que une cada portal (`PortalDef::connects_rooms`; `None` = exterior).
    pub portal_rooms: BTreeMap<u32, [Option<u32>; 2]>,
    pub destroyed_props: BTreeSet<u64>,
    /// Piezas que no tocaban nada al cargar (aviso en el registro).
    pub loose_nodes: Vec<StructuralNodeId>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ParcelLoadError {
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    #[error(transparent)]
    Graph(#[from] GraphError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ApplyError {
    #[error("delta para otra parcela")]
    WrongParcel,
    #[error("nodo estructural inexistente {0:?}")]
    UnknownNode(StructuralNodeId),
    #[error("portal inexistente {0}")]
    UnknownPortal(u32),
}

impl ParcelSim {
    pub fn from_manifest(m: &ParcelManifest, folder_name: &str) -> Result<Self, ParcelLoadError> {
        let placement = m.validate(folder_name)?;
        let mut graph = StructuralGraph::new(m.structural_nodes()?)?;
        let mut loose = Vec::new();
        if m.nodes.iter().any(|n| !n.boxes.is_empty()) {
            let boxes = m.nodes.iter().map(|n| (StructuralNodeId(n.id), n.boxes.clone())).collect();
            loose = graph.enable_stability(&boxes, crate::StabilityConfig::default());
        }
        Ok(Self {
            id: placement.id(),
            placement,
            structural_hash: graph.structural_hash(),
            graph,
            doors: m.portals.iter().map(|p| (p.uid, p.is_open)).collect(),
            // `validate` ya ha rechazado los portales sin habitaciones válidas.
            portal_rooms: m.portals.iter().filter_map(|p| Some((p.uid, p.connects_rooms()?))).collect(),
            destroyed_props: BTreeSet::new(),
            loose_nodes: loose,
        })
    }

    /// Aplica un delta sin resolver cascadas.
    pub fn apply(&mut self, delta: &WorldDelta, damaged_hp_ratio: f32) -> Result<(), ApplyError> {
        if delta.parcel_id() != self.id {
            return Err(ApplyError::WrongParcel);
        }
        match *delta {
            WorldDelta::NodeDamaged { node_id, hp, .. } => {
                self.graph.set_hp(node_id, hp, damaged_hp_ratio).ok_or(ApplyError::UnknownNode(node_id))?;
            }
            WorldDelta::WallBreached { node_id, .. } => {
                self.graph.set_hp(node_id, 0.0, damaged_hp_ratio).ok_or(ApplyError::UnknownNode(node_id))?;
            }
            WorldDelta::PropDestroyed { prop_uid, .. } => {
                self.destroyed_props.insert(prop_uid);
            }
            WorldDelta::DoorStateChanged { portal_uid, is_open, .. } => {
                *self.doors.get_mut(&portal_uid).ok_or(ApplyError::UnknownPortal(portal_uid))? = is_open;
            }
        }
        Ok(())
    }

    pub fn collapsed(&self) -> Vec<StructuralNodeId> {
        self.graph.nodes().iter().filter(|n| n.state == NodeState::Collapsed).map(|n| n.id).collect()
    }
}
