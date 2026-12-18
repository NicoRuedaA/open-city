//! Grafo de integridad estructural (documento 03 §5).

use city_types::{NodeState, StructuralNode, StructuralNodeId};
use std::collections::{BTreeMap, VecDeque};

pub use city_types::GraphError;

#[derive(Debug, Clone)]
pub struct StructuralGraph {
    /// Ordenados por id.
    nodes: Vec<StructuralNode>,
    index: BTreeMap<StructuralNodeId, usize>,
    /// Índice inverso (no se persiste).
    supported_by: Vec<Vec<usize>>,
    supports_idx: Vec<Vec<usize>>,
    /// Cola de comprobación de estabilidad.
    pending: VecDeque<usize>,
}

impl StructuralGraph {
    /// Construye y valida (documento 03 §5.2, reglas 1–4). La regla 5 se comprueba contra los glTF.
    pub fn new(mut nodes: Vec<StructuralNode>) -> Result<Self, GraphError> {
        city_types::validate_structure(&nodes)?;
        nodes.sort_by_key(|n| n.id);
        let mut index = BTreeMap::new();
        for (i, n) in nodes.iter().enumerate() {
            if index.insert(n.id, i).is_some() {
                return Err(GraphError::DuplicateId(n.id));
            }
            if !(n.max_hp.is_finite() && n.max_hp > 0.0) {
                return Err(GraphError::BadMaxHp(n.id));
            }
        }
        let mut supports_idx = vec![Vec::new(); nodes.len()];
        let mut supported_by = vec![Vec::new(); nodes.len()];
        for (i, n) in nodes.iter().enumerate() {
            let mut s: Vec<usize> = Vec::with_capacity(n.supports.len());
            for t in &n.supports {
                let j = *index.get(t).ok_or(GraphError::UnknownSupport(n.id, *t))?;
                s.push(j);
            }
            s.sort_unstable();
            s.dedup();
            for &j in &s {
                supported_by[j].push(i);
            }
            supports_idx[i] = s;
        }
        let g = Self { nodes, index, supported_by, supports_idx, pending: VecDeque::new() };
        Ok(g)
    }

    /// Huella estructural (documento 03 §5.4).
    pub fn structural_hash(&self) -> u64 {
        city_types::structural_hash(&self.nodes)
    }

    pub fn nodes(&self) -> &[StructuralNode] {
        &self.nodes
    }

    pub fn node(&self, id: StructuralNodeId) -> Option<&StructuralNode> {
        self.index.get(&id).map(|&i| &self.nodes[i])
    }

    pub fn supported_by(&self, id: StructuralNodeId) -> Option<impl Iterator<Item = StructuralNodeId> + '_> {
        let i = *self.index.get(&id)?;
        Some(self.supported_by[i].iter().map(|&j| self.nodes[j].id))
    }

    pub fn pending_checks(&self) -> usize {
        self.pending.len()
    }

    /// Fija hp absoluto (idempotente). `Collapsed` es terminal. Devuelve el nuevo estado.
    pub fn set_hp(&mut self, id: StructuralNodeId, hp: f32, damaged_hp_ratio: f32) -> Option<NodeState> {
        let i = *self.index.get(&id)?;
        let n = &mut self.nodes[i];
        if n.state == NodeState::Collapsed {
            return Some(NodeState::Collapsed);
        }
        n.hp = hp;
        n.state = NodeState::from_hp(hp, n.max_hp, damaged_hp_ratio);
        let state = n.state;
        if state == NodeState::Collapsed {
            self.enqueue_supports(i);
        }
        Some(state)
    }

    fn enqueue_supports(&mut self, i: usize) {
        for k in 0..self.supports_idx[i].len() {
            self.pending.push_back(self.supports_idx[i][k]);
        }
    }

    /// Resuelve colapsos en cascada (documento 03 §5.3). `budget = None`: sin límite (reproducción).
    /// Devuelve los nodos colapsados en esta llamada, en orden determinista.
    pub fn resolve_cascades(&mut self, budget: Option<u32>) -> Vec<StructuralNodeId> {
        let mut out = Vec::new();
        while budget.is_none_or(|b| (out.len() as u32) < b) {
            let Some(i) = self.pending.pop_front() else { break };
            let n = &self.nodes[i];
            if n.state == NodeState::Collapsed || n.is_ground_anchor {
                continue;
            }
            let unsupported = self.supported_by[i].iter().all(|&j| self.nodes[j].state == NodeState::Collapsed);
            if unsupported {
                self.nodes[i].state = NodeState::Collapsed;
                out.push(self.nodes[i].id);
                self.enqueue_supports(i);
            }
        }
        out
    }
}
