//! Tipos del grafo de integridad estructural (documento 03 §5.1).

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct StructuralNodeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum NodeState {
    Intact,
    Damaged,
    Collapsed,
}

impl NodeState {
    /// Estado por vida (documento 03 §5.3). La regla de cascada se aplica en `city_sim`.
    pub fn from_hp(hp: f32, max_hp: f32, damaged_hp_ratio: f32) -> Self {
        if hp <= 0.0 {
            NodeState::Collapsed
        } else if hp <= damaged_hp_ratio * max_hp {
            NodeState::Damaged
        } else {
            NodeState::Intact
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct StructuralNode {
    pub id: StructuralNodeId,
    /// Ej: "struct_012_mesh" en exterior_lod0.glb / interior.glb
    pub gltf_mesh_node: String,
    /// Ej: "struct_012_col" en collision.glb
    pub gltf_collider_node: String,
    pub hp: f32,
    pub max_hp: f32,
    /// Pilar, forjado o muro de carga
    pub is_load_bearing: bool,
    /// Cimentación: no depende de otros nodos
    pub is_ground_anchor: bool,
    /// Nodos que apoyan en este
    pub supports: Vec<StructuralNodeId>,
    pub state: NodeState,
    pub fracture_prefab: Option<String>,
}

/// Nombre glTF `struct_<id>_mesh` / `struct_<id>_col` (documento 04 §5). Relleno con ceros opcional.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructPart {
    Mesh,
    Col,
}

pub fn parse_struct_node_name(name: &str) -> Option<(StructuralNodeId, StructPart)> {
    let rest = name.strip_prefix("struct_")?;
    let (id, part) = if let Some(id) = rest.strip_suffix("_mesh") {
        (id, StructPart::Mesh)
    } else if let Some(id) = rest.strip_suffix("_col") {
        (id, StructPart::Col)
    } else {
        return None;
    };
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((StructuralNodeId(id.parse().ok()?), part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_thresholds() {
        assert_eq!(NodeState::from_hp(100.0, 100.0, 0.5), NodeState::Intact);
        assert_eq!(NodeState::from_hp(50.0, 100.0, 0.5), NodeState::Damaged);
        assert_eq!(NodeState::from_hp(0.0, 100.0, 0.5), NodeState::Collapsed);
        assert_eq!(NodeState::from_hp(-3.0, 100.0, 0.5), NodeState::Collapsed);
    }

    #[test]
    fn struct_names() {
        assert_eq!(parse_struct_node_name("struct_012_mesh"), Some((StructuralNodeId(12), StructPart::Mesh)));
        assert_eq!(parse_struct_node_name("struct_12_col"), Some((StructuralNodeId(12), StructPart::Col)));
        assert_eq!(parse_struct_node_name("struct__col"), None);
        assert_eq!(parse_struct_node_name("struct_-1_col"), None);
        assert_eq!(parse_struct_node_name("static_col_001"), None);
    }
}
