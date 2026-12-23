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
    /// Radio de percepción visual de un testigo, con línea de visión (m). Decisión 2.34.
    pub witness_sight_radius_m: Option<f32>,
    /// Radio de percepción auditiva de un testigo para eventos ruidosos, sin línea de visión (m).
    /// Decisión 2.34.
    pub witness_hearing_radius_m: Option<f32>,
}

/// Límites por tamaño de parcela (`[parcel.s16]`, `[parcel.s32]`, `[parcel.s64]`), en proporción
/// al área como el exterior (documento 04 §2.1). Decisión 2.25 (docs/DECISIONES_FASE1.md).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParcelBudgets {
    pub s16: Option<SizeBudgets>,
    pub s32: Option<SizeBudgets>,
    pub s64: Option<SizeBudgets>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeBudgets {
    pub max_structural_nodes: Option<u32>,
    pub interior_max_triangles: Option<u32>,
    pub interior_max_bytes: Option<u64>,
    pub collision_max_triangles: Option<u32>,
    pub collision_max_bytes: Option<u64>,
}

impl ParcelBudgets {
    pub fn for_size(&self, size: crate::ManifestSize) -> Option<&SizeBudgets> {
        match size {
            crate::ManifestSize::S16 => self.s16.as_ref(),
            crate::ManifestSize::S32 => self.s32.as_ref(),
            crate::ManifestSize::S64 => self.s64.as_ref(),
        }
    }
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
        // Decisión 2.25: proporcionales al área (×4 por cada tamaño).
        let s32 = b.parcel.for_size(crate::ManifestSize::S32).unwrap();
        assert_eq!(s32.interior_max_triangles, Some(25_000));
        for (small, big) in [(crate::ManifestSize::S16, crate::ManifestSize::S32), (crate::ManifestSize::S32, crate::ManifestSize::S64)] {
            let (a, c) = (b.parcel.for_size(small).unwrap(), b.parcel.for_size(big).unwrap());
            assert_eq!(a.interior_max_triangles.unwrap() * 4, c.interior_max_triangles.unwrap());
            assert_eq!(a.interior_max_bytes.unwrap() * 4, c.interior_max_bytes.unwrap());
            assert_eq!(a.collision_max_triangles.unwrap() * 4, c.collision_max_triangles.unwrap());
            assert_eq!(a.collision_max_bytes.unwrap() * 4, c.collision_max_bytes.unwrap());
        }
        // Los nodos van aparte: subieron al partir los paños en tramos (aprobado el 2026-12-23).
        let nodes = [crate::ManifestSize::S16, crate::ManifestSize::S32, crate::ManifestSize::S64].map(|s| b.parcel.for_size(s).unwrap().max_structural_nodes.unwrap());
        assert_eq!(nodes, [64, 512, 1280]);
    }
}
