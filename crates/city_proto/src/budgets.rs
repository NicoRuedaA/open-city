//! `crates/city_tools/budgets.toml` (documentos 04 §2.2 y 06 §6.2).
//! Un límite ausente significa «pendiente de aprobación»: no se inventa un valor por defecto.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budgets {
    pub simulation: SimulationBudgets,
    #[serde(default)]
    pub parcel: ParcelBudgets,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulationBudgets {
    /// Documento 03 §5.3. Aprobado: 0,5 (2026-12-18).
    pub damaged_hp_ratio: f32,
    /// Presupuesto máximo de colapsos por tick (documento 03 §5.3). Pendiente.
    pub max_collapses_per_tick: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParcelBudgets {
    pub max_structural_nodes: Option<u32>,
    pub interior_max_triangles: Option<u32>,
    pub interior_max_bytes: Option<u64>,
    pub collision_max_triangles: Option<u32>,
    pub collision_max_bytes: Option<u64>,
}

impl Budgets {
    pub fn from_toml(s: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_budgets_parse() {
        let s = include_str!("../../city_tools/budgets.toml");
        let b = Budgets::from_toml(s).unwrap();
        assert_eq!(b.simulation.damaged_hp_ratio, 0.5);
    }
}
