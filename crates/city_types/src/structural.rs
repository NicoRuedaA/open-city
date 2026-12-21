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

/// Error de validación del grafo estructural (documento 03 §5.2).
#[derive(Debug, Clone, PartialEq)]
pub enum GraphError {
    DuplicateId(StructuralNodeId),
    UnknownSupport(StructuralNodeId, StructuralNodeId),
    Cycle,
    AnchorSupported(StructuralNodeId),
    Unanchored(StructuralNodeId),
    NonLoadBearingSupports(StructuralNodeId),
    BadMaxHp(StructuralNodeId),
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateId(a) => write!(f, "id de nodo duplicado: {a:?}"),
            Self::UnknownSupport(a, b) => write!(f, "el nodo {a:?} apoya a un nodo inexistente {b:?}"),
            Self::Cycle => write!(f, "regla 1: el grafo `supports` contiene un ciclo"),
            Self::AnchorSupported(a) => write!(f, "regla 2: el anclaje {a:?} tiene `supported_by` no vacío"),
            Self::Unanchored(a) => write!(f, "regla 3: el nodo {a:?} no está apoyado o no es alcanzable desde un anclaje"),
            Self::NonLoadBearingSupports(a) => write!(f, "regla 4: el nodo no portante {a:?} apoya a otros nodos"),
            Self::BadMaxHp(a) => write!(f, "max_hp no válido en {a:?}"),
        }
    }
}

impl std::error::Error for GraphError {}

/// Valida el grafo (documento 03 §5.2, reglas 1–4, más ids únicos, apoyos existentes y `max_hp`
/// positivo y finito). `nodes` en cualquier orden. La regla 5 se comprueba contra los glTF.
pub fn validate_structure(nodes: &[StructuralNode]) -> Result<(), GraphError> {
    use std::collections::{BTreeMap, VecDeque};
    let mut sorted: Vec<&StructuralNode> = nodes.iter().collect();
    sorted.sort_by_key(|n| n.id);
    let mut index = BTreeMap::new();
    for (i, n) in sorted.iter().enumerate() {
        if index.insert(n.id, i).is_some() {
            return Err(GraphError::DuplicateId(n.id));
        }
        if !(n.max_hp.is_finite() && n.max_hp > 0.0) {
            return Err(GraphError::BadMaxHp(n.id));
        }
    }
    let n = sorted.len();
    let mut supports_idx = vec![Vec::new(); n];
    let mut supported_by = vec![Vec::new(); n];
    for (i, node) in sorted.iter().enumerate() {
        let mut s = Vec::with_capacity(node.supports.len());
        for t in &node.supports {
            s.push(*index.get(t).ok_or(GraphError::UnknownSupport(node.id, *t))?);
        }
        s.sort_unstable();
        s.dedup();
        for &j in &s {
            supported_by[j].push(i);
        }
        supports_idx[i] = s;
    }
    // Regla 1: Kahn.
    let mut indeg: Vec<usize> = supported_by.iter().map(Vec::len).collect();
    let mut q: VecDeque<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut seen = 0;
    while let Some(i) = q.pop_front() {
        seen += 1;
        for &j in &supports_idx[i] {
            indeg[j] -= 1;
            if indeg[j] == 0 {
                q.push_back(j);
            }
        }
    }
    if seen != n {
        return Err(GraphError::Cycle);
    }
    // Reglas 2 y 4.
    for (i, node) in sorted.iter().enumerate() {
        if node.is_ground_anchor && !supported_by[i].is_empty() {
            return Err(GraphError::AnchorSupported(node.id));
        }
        if !node.supports.is_empty() && !node.is_load_bearing {
            return Err(GraphError::NonLoadBearingSupports(node.id));
        }
    }
    // Regla 3.
    let mut reach = vec![false; n];
    let mut q: VecDeque<usize> = (0..n).filter(|&i| sorted[i].is_ground_anchor).collect();
    for &i in &q {
        reach[i] = true;
    }
    while let Some(i) = q.pop_front() {
        for &j in &supports_idx[i] {
            if !reach[j] {
                reach[j] = true;
                q.push_back(j);
            }
        }
    }
    for (i, node) in sorted.iter().enumerate() {
        if !node.is_ground_anchor && (supported_by[i].is_empty() || !reach[i]) {
            return Err(GraphError::Unanchored(node.id));
        }
    }
    Ok(())
}

/// Huella estructural (documento 03 §5.4): XXH64 (semilla 0) sobre id, `max_hp`, portante,
/// anclaje y `supports` ordenados de cada nodo, en orden de id.
pub fn structural_hash(nodes: &[StructuralNode]) -> u64 {
    let mut sorted: Vec<&StructuralNode> = nodes.iter().collect();
    sorted.sort_by_key(|n| n.id);
    let mut buf = Vec::with_capacity(sorted.len() * 16);
    for n in sorted {
        buf.extend_from_slice(&n.id.0.to_le_bytes());
        buf.extend_from_slice(&n.max_hp.to_le_bytes());
        buf.push(n.is_load_bearing as u8);
        buf.push(n.is_ground_anchor as u8);
        buf.extend_from_slice(&(n.supports.len() as u32).to_le_bytes());
        let mut s: Vec<u32> = n.supports.iter().map(|x| x.0).collect();
        s.sort_unstable();
        for x in s {
            buf.extend_from_slice(&x.to_le_bytes());
        }
    }
    xxhash_rust::xxh64::xxh64(&buf, 0)
}

/// Parte de un portal en el glTF (documento 04 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortalPartKind {
    Frame,
    Leaf,
    Col,
}

/// Nodo con nombre del contrato glTF (documento 04 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractNode {
    StructMesh(StructuralNodeId),
    StructCol(StructuralNodeId),
    /// `struct_<id>_col_part<n>` (pieza convexa; docs/DECISIONES_FASE1.md §2.8).
    StructColPart(StructuralNodeId),
    Portal(u32, PortalPartKind),
    Room { floor: u32, id: u32 },
    NavLink { id: u32, is_b: bool },
    StaticCol(u32),
    /// Mueble suelto: `prop_<uid>_mesh` / `prop_<uid>_col`.
    Prop { uid: u32, col: bool },
    Lod2Proxy,
}

fn num(s: &str) -> Option<u32> {
    (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten()
}

/// Clasifica un nombre de nodo glTF según el contrato (documento 04 §5); `None` si no es del contrato.
pub fn classify_node_name(name: &str) -> Option<ContractNode> {
    if let Some((id, part)) = parse_struct_node_name(name) {
        return Some(match part {
            StructPart::Mesh => ContractNode::StructMesh(id),
            StructPart::Col => ContractNode::StructCol(id),
        });
    }
    if let Some(rest) = name.strip_prefix("struct_") {
        let (id, part) = rest.split_once("_col_part")?;
        num(part)?;
        return Some(ContractNode::StructColPart(StructuralNodeId(num(id)?)));
    }
    if let Some(rest) = name.strip_prefix("portal_") {
        let (uid, kind) = rest.split_once('_')?;
        let kind = match kind {
            "frame" => PortalPartKind::Frame,
            "leaf" => PortalPartKind::Leaf,
            "col" => PortalPartKind::Col,
            _ => return None,
        };
        return Some(ContractNode::Portal(num(uid)?, kind));
    }
    if let Some(rest) = name.strip_prefix("room_vol_") {
        let (floor, id) = rest.split_once('_')?;
        return Some(ContractNode::Room { floor: num(floor)?, id: num(id)? });
    }
    if let Some(rest) = name.strip_prefix("nav_link_") {
        let (id, end) = rest.rsplit_once('_')?;
        let is_b = match end {
            "a" => false,
            "b" => true,
            _ => return None,
        };
        return Some(ContractNode::NavLink { id: num(id)?, is_b });
    }
    if let Some(n) = name.strip_prefix("static_col_") {
        return Some(ContractNode::StaticCol(num(n)?));
    }
    if let Some(rest) = name.strip_prefix("prop_") {
        let (uid, part) = rest.split_once('_')?;
        let col = match part {
            "mesh" => false,
            "col" => true,
            _ => return None,
        };
        return Some(ContractNode::Prop { uid: num(uid)?, col });
    }
    (name == "lod2_proxy").then_some(ContractNode::Lod2Proxy)
}
