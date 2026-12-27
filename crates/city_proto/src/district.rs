//! Registro de distrito `ciudades/<ciudad>/districts/d<x>_<z>.toml` (documento 05 §5; cotas, documento 03 §1.4).
//! Esquema definido el 2026-12-18 (docs/DECISIONES_FASE1.md, decisión 2.24).

use crate::manifest::ManifestSize;
use city_types::*;
use serde::{Deserialize, Serialize};

/// Lado de la rejilla de cotas: esquinas de 16 × 16 módulos (documento 03 §1.4).
pub const HEIGHT_GRID: usize = 17;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistrictRegistry {
    pub district: [i32; 2],
    /// Cotas (m) en las esquinas de los módulos: `heights[mz][mx]`, 17 × 17.
    pub heights: Vec<Vec<f32>>,
    #[serde(default, rename = "parcel")]
    pub parcels: Vec<RegistryParcel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegistryParcel {
    /// Módulo de mínimos `[mx, mz]`.
    pub module: [u8; 2],
    pub size: ManifestSize,
    pub status: ParcelStatus,
    /// Titular de la reserva (obligatorio en `claimed` y `merged`).
    #[serde(default)]
    pub holder: Option<String>,
    /// Caducidad de la reserva, `AAAA-MM-DD` (obligatoria en `claimed`).
    #[serde(default)]
    pub expires: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParcelStatus {
    Free,
    Claimed,
    Merged,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RegistryError {
    #[error("TOML: {0}")]
    Toml(String),
    #[error("el archivo {file} no corresponde al distrito {district:?}")]
    FileMismatch { file: String, district: [i32; 2] },
    #[error("la rejilla de cotas debe ser de 17 × 17 valores finitos")]
    BadHeights,
    #[error("parcela {0:?}: colocación no válida ({1:?})")]
    Placement([u8; 2], PlacementError),
    #[error("parcela {0:?}: se solapa con {1:?}")]
    Overlap([u8; 2], [u8; 2]),
    #[error("parcela {0:?}: falta el titular")]
    NoHolder([u8; 2]),
    #[error("parcela {0:?}: fecha de caducidad ausente o no válida (AAAA-MM-DD)")]
    BadExpiry([u8; 2]),
}

impl DistrictRegistry {
    pub fn from_toml(s: &str) -> Result<Self, RegistryError> {
        toml::from_str(s).map_err(|e| RegistryError::Toml(e.to_string()))
    }

    /// Nombre de archivo esperado: `d<x>_<z>.toml`.
    pub fn file_name(&self) -> String {
        format!("d{}_{}.toml", self.district[0], self.district[1])
    }

    pub fn find(&self, module: [u8; 2]) -> Option<&RegistryParcel> {
        self.parcels.iter().find(|p| p.module == module)
    }

    /// Valida forma, cotas, colocación (manzana, sin vial), solapes, titular y caducidad.
    pub fn validate(&self, file_name: &str) -> Result<(), RegistryError> {
        if file_name != self.file_name() {
            return Err(RegistryError::FileMismatch { file: file_name.into(), district: self.district });
        }
        if self.heights.len() != HEIGHT_GRID || self.heights.iter().any(|r| r.len() != HEIGHT_GRID || r.iter().any(|h| !h.is_finite())) {
            return Err(RegistryError::BadHeights);
        }
        let mut owner = [[None::<[u8; 2]>; 16]; 16];
        for p in &self.parcels {
            let placement = ParcelPlacement {
                district: DistrictCoord::new(self.district[0], self.district[1]),
                module: ModuleCoord::new(p.module[0], p.module[1]).ok_or(RegistryError::Placement(p.module, PlacementError::OutOfDistrict))?,
                size: p.size.into(),
                // La fachada la declara el manifest; aquí solo se comprueban manzana y viales.
                facing: Facing::North,
            };
            match placement.validate() {
                Ok(()) | Err(PlacementError::NoRoadFrontage) => {}
                Err(e) => return Err(RegistryError::Placement(p.module, e)),
            }
            for m in placement.modules() {
                let cell = &mut owner[m.mz as usize][m.mx as usize];
                if let Some(other) = *cell {
                    return Err(RegistryError::Overlap(p.module, other));
                }
                *cell = Some(p.module);
            }
            if p.status != ParcelStatus::Free && p.holder.as_deref().is_none_or(|h| h.trim().is_empty()) {
                return Err(RegistryError::NoHolder(p.module));
            }
            if p.status == ParcelStatus::Claimed && p.expires.as_deref().and_then(parse_date).is_none() {
                return Err(RegistryError::BadExpiry(p.module));
            }
        }
        Ok(())
    }
}

/// `AAAA-MM-DD` → (año, mes, día), con comprobación de días por mes (calendario gregoriano).
pub fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let mut it = s.split('-');
    let (y, m, d) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() || y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    let (y, m, d): (i32, u32, u32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    ((1..=12).contains(&m) && d >= 1 && d <= days[m as usize - 1]).then_some((y, m, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_registry_is_valid() {
        let s = include_str!("../../../ciudades/ejemplo/districts/d0_0.toml");
        let r = DistrictRegistry::from_toml(s).unwrap();
        r.validate("d0_0.toml").unwrap();
        let pilot = r.find([1, 1]).unwrap();
        assert_eq!((pilot.size, pilot.status), (ManifestSize::S32, ParcelStatus::Merged));
        assert_eq!(r.parcels.len(), 48, "disposición de referencia: 48 parcelas");
    }

    #[test]
    fn rejects_bad_entries() {
        assert_eq!(parse_date("2027-02-29"), None);
        assert_eq!(parse_date("2028-02-29"), Some((2028, 2, 29)));
        let mut r = DistrictRegistry::from_toml(include_str!("../../../ciudades/ejemplo/districts/d0_0.toml")).unwrap();
        assert!(matches!(r.validate("d0_1.toml"), Err(RegistryError::FileMismatch { .. })));
        let mut dup = r.parcels[0].clone();
        dup.module = [r.parcels[0].module[0] + 1, r.parcels[0].module[1]];
        r.parcels.push(dup);
        assert!(matches!(r.validate("d0_0.toml"), Err(RegistryError::Overlap(..))));
    }
}
