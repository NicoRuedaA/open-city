//! Grafo de integridad estructural (documento 03 §5).

use crate::stability::{PieceBox, Stability, StabilityConfig};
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
    /// Contactos reales, si las piezas declaran su geometría (fase 4). Con
    /// ellos no se usa la regla de la mitad de los apoyos.
    stability: Option<Stability>,
    /// Cajas de cada nodo, en coordenadas de la parcela.
    boxes: BTreeMap<StructuralNodeId, Vec<PieceBox>>,
    /// Ha caído algo desde la última comprobación.
    dirty: bool,
    /// Pasos entre oleadas del derrumbe; 0 = de una vez (recarga, tests).
    wave_ticks: u32,
    cooldown: u32,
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
        // Barrido inicial: todo nodo se comprueba en el primer
        // `resolve_cascades`. Sin esto, un grafo construido con apoyos ya
        // colapsados (recarga de partida) dejaba nodos flotando para
        // siempre porque nadie los encolaba (Nico, 2026-12-20).
        let pending: VecDeque<usize> = (0..nodes.len()).collect();
        let g = Self { nodes, index, supported_by, supports_idx, pending, stability: None, boxes: BTreeMap::new(), dirty: true, wave_ticks: 0, cooldown: 0 };
        Ok(g)
    }

    /// Activa el cálculo por contactos. `boxes`: cajas de cada nodo.
    /// Devuelve los nodos que no tocaban nada.
    pub fn enable_stability(
        &mut self,
        boxes: &BTreeMap<StructuralNodeId, Vec<PieceBox>>,
        cfg: StabilityConfig,
    ) -> Vec<StructuralNodeId> {
        let pieces: Vec<(Vec<PieceBox>, bool)> = self
            .nodes
            .iter()
            .map(|n| (boxes.get(&n.id).cloned().unwrap_or_default(), n.is_ground_anchor))
            .collect();
        let s = Stability::new(&pieces, cfg);
        let loose = s.loose().iter().map(|&i| self.nodes[i].id).collect();
        self.stability = Some(s);
        self.boxes = boxes.clone();
        self.dirty = true;
        loose
    }

    /// Cambia los límites de voladizo y carga de un edificio ya preparado.
    pub fn set_stability(&mut self, cfg: StabilityConfig) {
        if self.stability.as_ref().is_some_and(|s| s.config() != cfg) {
            let boxes = std::mem::take(&mut self.boxes);
            self.enable_stability(&boxes, cfg);
        }
    }

    /// Cajas orientadas de un nodo (vacío si no las declara).
    pub fn boxes(&self, id: StructuralNodeId) -> &[PieceBox] {
        self.boxes.get(&id).map_or(&[], |b| b.as_slice())
    }

    /// Pasos de simulación entre una oleada del derrumbe y la siguiente.
    pub fn set_wave_ticks(&mut self, ticks: u32) {
        self.wave_ticks = ticks;
    }

    /// Una pasada de derrumbe por contactos (o todas, si `wave_ticks` es 0).
    fn resolve_waves(&mut self, stability: &Stability, budget: Option<u32>) -> Vec<StructuralNodeId> {
        let mut out = Vec::new();
        if self.cooldown > 0 {
            self.cooldown -= 1;
            return out;
        }
        while self.dirty {
            let gone: Vec<bool> = self.nodes.iter().map(|n| n.state == NodeState::Collapsed).collect();
            let wave = stability.next_wave(&gone);
            if wave.is_empty() {
                self.dirty = false;
                break;
            }
            for i in wave {
                if budget.is_some_and(|b| out.len() as u32 >= b) {
                    return out;
                }
                self.nodes[i].state = NodeState::Collapsed;
                out.push(self.nodes[i].id);
            }
            if self.wave_ticks > 0 {
                self.cooldown = self.wave_ticks;
                break;
            }
        }
        out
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
            self.dirty = true;
            self.enqueue_supports(i);
        }
        Some(state)
    }

    /// ¿Queda camino de apoyos intactos desde `i` hasta un anclaje?
    fn has_ground_path(&self, i: usize) -> bool {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![i];
        while let Some(j) = stack.pop() {
            if seen[j] || self.nodes[j].state == NodeState::Collapsed {
                continue;
            }
            seen[j] = true;
            if self.nodes[j].is_ground_anchor {
                return true;
            }
            stack.extend_from_slice(&self.supported_by[j]);
        }
        false
    }

    fn enqueue_supports(&mut self, i: usize) {
        for k in 0..self.supports_idx[i].len() {
            self.pending.push_back(self.supports_idx[i][k]);
        }
    }

    /// Resuelve colapsos en cascada (documento 03 §5.3). `budget = None`: sin límite (reproducción).
    /// Devuelve los nodos colapsados en esta llamada, en orden determinista.
    ///
    /// `budget` es `max_collapses_per_tick`, que sigue **sin fijar** en
    /// `budgets.toml`, pendiente de aprobación de Nico (docs/TIRONES.md):
    /// aquí no se decide ningún valor. La progresión visual del derrumbe
    /// (paño a paño por altura) no depende de ese presupuesto: la hace la
    /// presentación con retardos por cota y su propio techo de escombros
    /// por fotograma. Si Nico fija un valor, la cola FIFO ya reparte la
    /// cascada desde el daño hacia arriba (planta baja primero) y ningún
    /// nodo sin apoyo se queda en pie: solo tarda más ticks en caer.
    pub fn resolve_cascades(&mut self, budget: Option<u32>) -> Vec<StructuralNodeId> {
        if let Some(s) = self.stability.take() {
            let out = self.resolve_waves(&s, budget);
            self.stability = Some(s);
            self.pending.clear();
            return out;
        }
        let mut out = Vec::new();
        while budget.is_none_or(|b| (out.len() as u32) < b) {
            let Some(i) = self.pending.pop_front() else { break };
            let n = &self.nodes[i];
            if n.state == NodeState::Collapsed || n.is_ground_anchor {
                continue;
            }
            // Peso y camino al suelo (Nico, 2026-12-20: paños y una pared
            // entera levitando a media altura). Un nodo cae si:
            //  - no tiene apoyos (sin camino posible), o
            //  - ha perdido la mitad o más de sus apoyos (antes hacía falta
            //    mayoría estricta: con 1 de 2 o 2 de 4 perdidos quedaba en
            //    voladizo permanente), o
            //  - ningún apoyo intacto le da camino hasta un anclaje de
            //    suelo (cadena rota aunque el apoyo directo siga en pie,
            //    p. ej. anclaje caído o grafo recargado a medias).
            // Con 1 de 3 perdido aún hace de dintel (escalera); los paños
            // importados ya no dependen de eso: cada tramo se apoya solo
            // en el tramo de debajo (city_procgen v7), así que romper la
            // planta baja tumba la columna entera, sin puente lateral.
            let supporters = &self.supported_by[i];
            let lost = supporters
                .iter()
                .filter(|&&j| self.nodes[j].state == NodeState::Collapsed)
                .count();
            let unsupported = supporters.is_empty()
                || (lost > 0 && lost * 2 >= supporters.len())
                || !self.has_ground_path(i);
            if unsupported {
                self.nodes[i].state = NodeState::Collapsed;
                out.push(self.nodes[i].id);
                self.enqueue_supports(i);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_types::NodeState;

    fn mk(id: u32, anchor: bool, sup: &[u32]) -> StructuralNode {
        StructuralNode {
            id: StructuralNodeId(id),
            gltf_mesh_node: format!("struct_{id}_mesh"),
            gltf_collider_node: format!("struct_{id}_col"),
            hp: 10.0,
            max_hp: 10.0,
            is_load_bearing: true,
            is_ground_anchor: anchor,
            supports: sup.iter().map(|&s| StructuralNodeId(s)).collect(),
            state: NodeState::Intact,
            fracture_prefab: None,
        }
    }

    /// Paño superior (4) apoyado en tres paños de planta baja (1 cimentación
    /// -> 2, 3, 5): con uno caído hace de dintel, con dos cae por peso.
    #[test]
    fn cantilever_collapses_when_majority_of_supports_lost() {
        let mut g = StructuralGraph::new(vec![
            mk(1, true, &[2, 3, 5]),
            mk(2, false, &[4]),
            mk(3, false, &[4]),
            mk(5, false, &[4]),
            mk(4, false, &[]),
        ])
        .unwrap();
        g.set_hp(StructuralNodeId(2), 0.0, 0.5);
        assert!(g.resolve_cascades(None).is_empty(), "un apoyo de tres: dintel");
        g.set_hp(StructuralNodeId(3), 0.0, 0.5);
        assert_eq!(g.resolve_cascades(None), vec![StructuralNodeId(4)], "dos de tres: cae");
    }
    /// Mitad de apoyos perdida = voladizo: cae (antes exigía mayoría
    /// estricta y el paño quedaba levitando con 1 de 2 apoyos).
    #[test]
    fn half_of_supports_lost_collapses() {
        let mut g = StructuralGraph::new(vec![
            mk(1, true, &[2, 3]),
            mk(2, false, &[4]),
            mk(3, false, &[4]),
            mk(4, false, &[]),
        ])
        .unwrap();
        assert!(g.resolve_cascades(None).is_empty(), "intacto: nada cae");
        g.set_hp(StructuralNodeId(2), 0.0, 0.5);
        assert_eq!(g.resolve_cascades(None), vec![StructuralNodeId(4)]);
    }

    /// Grafo recargado con el apoyo ya colapsado: el barrido inicial
    /// tumba lo que quedó sin camino al suelo, sin esperar a otro daño.
    #[test]
    fn pre_collapsed_support_drops_floaters_on_first_resolve() {
        let mut nodes = vec![mk(1, true, &[2]), mk(2, false, &[3]), mk(3, false, &[4]), mk(4, false, &[])];
        nodes[1].state = NodeState::Collapsed;
        nodes[1].hp = 0.0;
        let mut g = StructuralGraph::new(nodes).unwrap();
        assert_eq!(
            g.resolve_cascades(None),
            vec![StructuralNodeId(3), StructuralNodeId(4)],
            "la columna sobre el apoyo caído cae entera"
        );
    }

    /// Anclaje caído: aunque el apoyo directo siga intacto, sin camino
    /// al suelo todo cae.
    #[test]
    fn collapsed_anchor_breaks_ground_path() {
        let mut g = StructuralGraph::new(vec![
            mk(1, true, &[2]),
            mk(2, false, &[3]),
            mk(3, false, &[]),
        ])
        .unwrap();
        assert!(g.resolve_cascades(None).is_empty());
        g.set_hp(StructuralNodeId(1), 0.0, 0.5);
        assert_eq!(
            g.resolve_cascades(None),
            vec![StructuralNodeId(2), StructuralNodeId(3)]
        );
    }

    /// Con presupuesto por tick (si Nico fija `max_collapses_per_tick`),
    /// la cascada se reparte de abajo arriba y ningún nodo sin apoyo se
    /// queda flotando: solo tarda más ticks. Sin presupuesto, cae de una.
    #[test]
    fn budgeted_cascade_spreads_bottom_up_and_leaves_no_floaters() {
        let build = || {
            StructuralGraph::new(vec![
                mk(1, true, &[2]),
                mk(2, false, &[3]),
                mk(3, false, &[4]),
                mk(4, false, &[5]),
                mk(5, false, &[]),
            ])
            .unwrap()
        };
        let mut g = build();
        assert!(g.resolve_cascades(None).is_empty(), "intacto: nada cae");
        g.set_hp(StructuralNodeId(2), 0.0, 0.5);
        assert_eq!(g.resolve_cascades(Some(1)), vec![StructuralNodeId(3)]);
        assert_eq!(g.resolve_cascades(Some(1)), vec![StructuralNodeId(4)]);
        assert_eq!(g.resolve_cascades(Some(1)), vec![StructuralNodeId(5)]);
        assert!(g.resolve_cascades(Some(1)).is_empty(), "sin flotantes al final");

        let mut g = build();
        assert!(g.resolve_cascades(None).is_empty());
        g.set_hp(StructuralNodeId(2), 0.0, 0.5);
        assert_eq!(
            g.resolve_cascades(None),
            vec![StructuralNodeId(3), StructuralNodeId(4), StructuralNodeId(5)],
            "sin presupuesto (estado actual): la columna cae en un tick y \
             la progresión la pone la presentación"
        );
    }
}
