//! Qué versión de cada edificio se ve y si está puesto lo de dentro (documento 04 §1). Distancias desde la
//! cámara hasta su caja envolvente; los límites, en `data/`.

use city_types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lod {
    Lod0,
    Lod1,
    Lod2,
}

impl Lod {
    const ALL: [Lod; 3] = [Lod::Lod0, Lod::Lod1, Lod::Lod2];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParcelStreamState {
    /// Con cuánto detalle se dibuja la fachada (`data/detalle.toml`).
    pub lod: Lod,
    /// Lo de dentro, puesto (`data/edificios.toml`). No depende de `lod`.
    pub interior: bool,
}

/// Lo que toca a `distance_m`, si antes estaba como `prev`: en los límites se queda como estaba, que si no
/// cambiaría de versión en cada fotograma (son miles de piezas).
///
/// `exterior_collapsed`: algo de la fachada se ha caído, y el bulto no lo enseñaría.
pub fn parcel_stream_state(prev: Option<ParcelStreamState>, distance_m: f32, door_open: bool, exterior_collapsed: bool) -> ParcelStreamState {
    let data = city_proto::data::data();
    let lod = data.detail.buildings.pick(distance_m, prev.map(|p| p.lod as usize));
    ParcelStreamState {
        lod: Lod::ALL[if exterior_collapsed { lod.min(1) } else { lod }],
        interior: data.buildings.indoors(distance_m, door_open, prev.is_some_and(|p| p.interior)),
    }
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

    /// La fachada va por el detalle y lo de dentro por su cuenta, también con la puerta abierta.
    #[test]
    fn the_front_and_the_inside_go_apart() {
        let data = city_proto::data::data();
        let (front, inside) = (data.detail.buildings, &data.buildings);
        let at = |d, door| parcel_stream_state(None, d, door, false);
        assert_eq!(at(front.light + 50.0, false).lod, Lod::Lod2);
        assert_eq!(at(front.light, false).lod, Lod::Lod1);
        assert_eq!(at(front.full - 0.1, false).lod, Lod::Lod0);
        assert!(at(inside.interior.on - 1.0, false).interior && !at(inside.interior.on + 1.0, false).interior);
        assert!(at(inside.open_door.on - 1.0, true).interior && !at(inside.open_door.on + 1.0, true).interior);
        // Que la fachada se quede en otra versión no quita lo de dentro.
        let prev = ParcelStreamState { lod: Lod::Lod1, interior: true };
        assert!(parcel_stream_state(Some(prev), inside.interior.off - 0.1, false, false).interior);
    }

    /// Una fachada rota no se cambia por el bulto, que está entero.
    #[test]
    fn a_broken_front_is_never_the_lump() {
        let far = city_proto::data::detail().buildings.light + 50.0;
        assert_eq!(parcel_stream_state(None, far, false, true).lod, Lod::Lod1);
        assert_eq!(parcel_stream_state(Some(parcel_stream_state(None, far, false, false)), far, false, true).lod, Lod::Lod1);
    }

    #[test]
    fn distance_box() {
        let p = reference_layout(DistrictCoord::new(0, 0))[0]; // (1,1) 32×32 → x,z ∈ [16, 48]
        assert_eq!(distance_to_parcel(&p, [32.0, 1.7, 32.0], 12.0), 0.0);
        assert_eq!(distance_to_parcel(&p, [32.0, 0.0, 8.0], 12.0), 8.0);
        assert_eq!(district_stream_grid(DistrictCoord::new(0, 0)).len(), 16);
    }
}
