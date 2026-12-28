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

/// Banda de histéresis (m) alrededor de cada umbral de LOD/interior: sin
/// ella, quedarse justo en 60/150 m alterna la capa visible cada fotograma
/// (visibilidad de miles de entidades + re-extracción de render).
pub const LOD_HYSTERESIS_M: f32 = 4.0;

/// Como [`parcel_stream_state`], pero conservando el estado anterior dentro
/// de la banda de histéresis de cada umbral. Las excepciones (portal visto,
/// colapso exterior) siguen mandando sobre la banda.
pub fn parcel_stream_state_hysteresis(
    prev: Option<ParcelStreamState>,
    distance_m: f32,
    sees_open_portal: bool,
    access_portal_open: bool,
    exterior_collapsed: bool,
) -> ParcelStreamState {
    let base = parcel_stream_state(distance_m, sees_open_portal, access_portal_open, exterior_collapsed);
    let Some(prev) = prev else { return base };
    let lod = match prev.lod {
        Lod::Lod0 if distance_m < LOD0_MAX_DISTANCE_M + LOD_HYSTERESIS_M => Lod::Lod0,
        Lod::Lod1
            if !sees_open_portal
                && distance_m >= LOD0_MAX_DISTANCE_M - LOD_HYSTERESIS_M
                && (distance_m <= LOD2_MIN_DISTANCE_M + LOD_HYSTERESIS_M || exterior_collapsed) =>
        {
            Lod::Lod1
        }
        Lod::Lod2 if distance_m > LOD2_MIN_DISTANCE_M - LOD_HYSTERESIS_M && !exterior_collapsed => Lod::Lod2,
        _ => base.lod,
    };
    let interior = if prev.interior {
        lod == Lod::Lod0 && (distance_m < INTERIOR_LOAD_DISTANCE_M + LOD_HYSTERESIS_M || access_portal_open)
    } else {
        base.interior
    };
    ParcelStreamState { lod, collision: base.collision, interior }
}

/// Distancia de un punto (x, z) global a la caja envolvente horizontal de la parcela,
/// con altura `height_m` sobre su base ([`city_proto::city::City::parcel_base`]).
pub fn distance_to_parcel(p: &ParcelPlacement, cam: [f64; 3], height_m: f64) -> f32 {
    let c = p.center_m();
    let h = p.size.meters() as f64 / 2.0;
    let dx = (cam[0] - c[0]).abs() - h;
    let dz = (cam[2] - c[1]).abs() - h;
    let up = cam[1] - city_proto::city::current().parcel_base(p) as f64;
    let dy = if up < 0.0 { -up } else { up - height_m };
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
    fn lod_hysteresis_no_flips_on_threshold() {
        let at = |prev, d| parcel_stream_state_hysteresis(prev, d, false, false, false);
        // En el umbral de 60 m se conserva el LOD anterior en ambos sentidos.
        assert_eq!(at(Some(parcel_stream_state(59.0, false, false, false)), 62.0).lod, Lod::Lod0);
        assert_eq!(at(Some(parcel_stream_state(61.0, false, false, false)), 58.0).lod, Lod::Lod1);
        // Fuera de la banda sí cambia, también saltando dos niveles.
        assert_eq!(at(Some(parcel_stream_state(59.0, false, false, false)), 65.0).lod, Lod::Lod1);
        assert_eq!(at(Some(parcel_stream_state(200.0, false, false, false)), 148.0).lod, Lod::Lod2);
        assert_eq!(at(Some(parcel_stream_state(200.0, false, false, false)), 145.0).lod, Lod::Lod1);
        assert_eq!(at(Some(parcel_stream_state(200.0, false, false, false)), 10.0).lod, Lod::Lod0);
        // La excepción de colapso manda sobre la banda de LOD2.
        let collapsed = parcel_stream_state_hysteresis(Some(parcel_stream_state(200.0, false, false, false)), 200.0, false, false, true);
        assert_eq!(collapsed.lod, Lod::Lod1);
        // Interior: se conserva hasta 34 m si ya estaba cargado.
        let inside = parcel_stream_state(20.0, false, false, false);
        assert!(at(Some(inside), 32.0).interior);
        assert!(!at(Some(inside), 40.0).interior);
        // Sin estado anterior equivale a la selección sin histéresis.
        assert_eq!(at(None, 62.0), parcel_stream_state(62.0, false, false, false));
    }

    #[test]
    fn distance_box() {
        let p = reference_layout(DistrictCoord::new(0, 0))[0]; // (1,1) 32×32 → x,z ∈ [16, 48]
        assert_eq!(distance_to_parcel(&p, [32.0, 1.7, 32.0], 12.0), 0.0);
        assert_eq!(distance_to_parcel(&p, [32.0, 0.0, 8.0], 12.0), 8.0);
        assert_eq!(district_stream_grid(DistrictCoord::new(0, 0)).len(), 16);
    }
}
