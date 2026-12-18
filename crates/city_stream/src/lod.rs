//! Selección de LOD y carga por distancia (documento 04 §1). Distancias desde la cámara
//! hasta la caja envolvente de la parcela.

use city_types::*;

pub const LOD2_MIN_DISTANCE_M: f32 = 150.0;
pub const LOD0_MAX_DISTANCE_M: f32 = 60.0;
pub const INTERIOR_LOAD_DISTANCE_M: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lod {
    Lod0,
    Lod1,
    Lod2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParcelStreamState {
    pub lod: Lod,
    /// `collision.glb` cargado (estado medio o cercano).
    pub collision: bool,
    /// Interior cargado (asíncrono).
    pub interior: bool,
}

/// `exterior_collapsed`: algún nodo del exterior en `Collapsed` (excepción de LOD2 → LOD1).
pub fn parcel_stream_state(
    distance_m: f32,
    sees_open_portal: bool,
    access_portal_open: bool,
    exterior_collapsed: bool,
) -> ParcelStreamState {
    let near = distance_m < LOD0_MAX_DISTANCE_M || sees_open_portal;
    let lod = if near {
        Lod::Lod0
    } else if distance_m <= LOD2_MIN_DISTANCE_M || exterior_collapsed {
        Lod::Lod1
    } else {
        Lod::Lod2
    };
    ParcelStreamState {
        lod,
        collision: distance_m <= LOD2_MIN_DISTANCE_M || near,
        interior: near && (distance_m < INTERIOR_LOAD_DISTANCE_M || access_portal_open),
    }
}

/// Distancia de un punto (x, z) global a la caja envolvente horizontal de la parcela,
/// con altura `height_m` sobre la cota base (Fases 1–2: cota 0).
pub fn distance_to_parcel(p: &ParcelPlacement, cam: [f64; 3], height_m: f64) -> f32 {
    let c = p.center_m();
    let h = p.size.meters() as f64 / 2.0;
    let dx = (cam[0] - c[0]).abs() - h;
    let dz = (cam[2] - c[1]).abs() - h;
    let dy = if cam[1] < 0.0 { -cam[1] } else { cam[1] - height_m };
    let (dx, dy, dz) = (dx.max(0.0), dy.max(0.0), dz.max(0.0));
    (dx * dx + dy * dy + dz * dz).sqrt() as f32
}

/// Rejilla de streaming de la Fase 1: los 4 × 4 chunks del distrito.
pub fn district_stream_grid(d: DistrictCoord) -> Vec<ChunkCoord> {
    d.chunks().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lod_thresholds() {
        assert_eq!(parcel_stream_state(200.0, false, false, false).lod, Lod::Lod2);
        assert_eq!(parcel_stream_state(200.0, false, false, true).lod, Lod::Lod1);
        assert_eq!(parcel_stream_state(150.0, false, false, false).lod, Lod::Lod1);
        assert_eq!(parcel_stream_state(59.9, false, false, false).lod, Lod::Lod0);
        assert_eq!(parcel_stream_state(100.0, true, false, false).lod, Lod::Lod0);
        assert!(!parcel_stream_state(200.0, false, false, false).collision);
        assert!(parcel_stream_state(100.0, false, false, false).collision);
        assert!(parcel_stream_state(29.0, false, false, false).interior);
        assert!(!parcel_stream_state(45.0, false, false, false).interior);
        assert!(parcel_stream_state(45.0, false, true, false).interior);
    }

    #[test]
    fn distance_box() {
        let p = reference_layout(DistrictCoord::new(0, 0))[0]; // (1,1) 32×32 → x,z ∈ [16, 48]
        assert_eq!(distance_to_parcel(&p, [32.0, 1.7, 32.0], 12.0), 0.0);
        assert_eq!(distance_to_parcel(&p, [32.0, 0.0, 8.0], 12.0), 8.0);
        assert_eq!(district_stream_grid(DistrictCoord::new(0, 0)).len(), 16);
    }
}
