//! Geometría provisional de viales y manzanas a partir de la rejilla de módulos (documento 03 §1.2).
//! Sección: acera 3 m + calzada 10 m + acera 3 m. Sin modelos de arte: cajas planas.
//! Calzada y manzanas a cota 0 (planta baja de las parcelas a cota 0); aceras elevadas.

use crate::breakable::{Breakable, PropBox, PropKind};
use bevy::prelude::*;
use city_types::*;

/// Altura visual provisional de la acera sobre la calzada (no es un parámetro aprobado).
pub const SIDEWALK_VISUAL_HEIGHT_M: f32 = 0.15;

#[derive(Component)]
pub struct RoadPiece;

/// Crea la geometría y devuelve las cajas elevadas (aceras y props) como
/// (centro, tamaño, rotación) para la física.
pub fn spawn_district_roads(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    assets: &AssetServer,
    district: DistrictCoord,
) -> Vec<(Vec3, Vec3, Quat)> {
    // Distrito 1: Plaça d'Espanya importada, con su propio suelo y mobiliario.
    if district == DistrictCoord::new(1, 0) {
        return crate::plaza::spawn_plaza(commands, meshes, materials, assets);
    }
    let mut raised = Vec::new();
    let road_mat = crate::plaza::ktx_mat(materials, assets, "asfalto", 1.0, Color::srgb(0.88, 0.88, 0.89));
    let walk_mat = crate::plaza::ktx_mat(materials, assets, "acera", 1.0, Color::srgb(0.84, 0.83, 0.82));
    crate::weather::Wettable::note(commands, &road_mat);
    crate::weather::Wettable::note(commands, &walk_mat);
    let block_mat = materials.add(StandardMaterial { base_color: Color::srgb(0.32, 0.42, 0.28), perceptual_roughness: 1.0, ..default() });
    let o = district.min_chunk().origin_m();
    let m = MODULE_SIZE_M;
    let w = SIDEWALK_WIDTH_M;
    let h = SIDEWALK_VISUAL_HEIGHT_M;
    let mut piece = |cx: f32, cz: f32, sx: f32, sz: f32, y: f32, mat: &Handle<StandardMaterial>| {
        let (bottom, top) = piece_span(y);
        if y > 0.0 {
            raised.push((Vec3::new(cx, y / 2.0, cz), Vec3::new(sx, y, sz), Quat::IDENTITY));
        }
        commands.spawn((
            RoadPiece,
            Mesh3d(meshes.add(
                crate::district::world_uv(Cuboid::new(sx, top - bottom, sz).into(), Vec3::new(cx, 0.0, cz), 4.0)
                    .with_generated_tangents()
                    .expect("malla con normales y UV"),
            )),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(cx, (top + bottom) / 2.0, cz),
        ));
    };
    let mut lamps = Vec::new();
    // Incluye los viales de linde Este y Sur (decisión 2.33).
    for r in district_street_cells() {
        let x0 = o[0] as f32 + r.mx as f32 * m;
        let z0 = o[1] as f32 + r.mz as f32 * m;
        let (cx, cz) = (x0 + m / 2.0, z0 + m / 2.0);
        piece(cx, cz, m, m, 0.0, &road_mat);
        match r.kind {
            RoadKind::NorthSouth => {
                if r.mz % 2 == 0 {
                    lamps.push((if r.mz % 4 == 0 { x0 + w - 0.45 } else { x0 + m - w + 0.45 }, cz));
                }
                piece(x0 + w / 2.0, cz, w, m, h, &walk_mat);
                piece(x0 + m - w / 2.0, cz, w, m, h, &walk_mat);
            }
            RoadKind::EastWest => {
                if r.mx % 2 == 0 {
                    lamps.push((cx, if r.mx % 4 == 0 { z0 + w - 0.45 } else { z0 + m - w + 0.45 }));
                }
                piece(cx, z0 + w / 2.0, m, w, h, &walk_mat);
                piece(cx, z0 + m - w / 2.0, m, w, h, &walk_mat);
            }
            RoadKind::Intersection => {
                for (dx, dz) in [(0.0, 0.0), (m - w, 0.0), (0.0, m - w), (m - w, m - w)] {
                    piece(x0 + dx + w / 2.0, z0 + dz + w / 2.0, w, w, h, &walk_mat);
                }
            }
        }
    }
    for b in BlockIndex::all() {
        let mm = b.min_module();
        let size = BLOCK_SIZE_MODULES as f32 * m;
        let cx = o[0] as f32 + mm.mx as f32 * m + size / 2.0;
        let cz = o[1] as f32 + mm.mz as f32 * m + size / 2.0;
        piece(cx, cz, size, size, 0.0, &block_mat);
    }
    for (x, z) in lamps {
        street_lamp(commands, assets, Vec3::new(x, h, z));
    }
    raised
}

/// La farola de la plaza, junto al bordillo.
fn street_lamp(commands: &mut Commands, assets: &AssetServer, at: Vec3) {
    let post = PropBox { center: Vec3::Y * 1.2, size: Vec3::new(0.45, 2.4, 0.45), rot: Quat::IDENTITY };
    let root = commands
        .spawn((Name::new("farola de calle"), Transform::from_translation(at), Visibility::default(), Breakable::new(PropKind::Lamp, 7.6, vec![post])))
        .id();
    crate::meshy::spawn_meshy_child(commands, assets, root, "farola", Transform::default(), 30.0);
    crate::weather::hang_light(commands, root, Vec3::Y * 7.1, 1_500_000.0, 32.0);
}

/// Cara superior de las piezas planas (calzada y manzanas), m. Queda por debajo de la cota 0 para
/// no coincidir con la cara superior de la losa de planta baja de las parcelas (cota 0), que
/// provocaba parpadeo por coincidencia de profundidad (*z-fighting*), informado por el usuario
/// el 2026-12-18. Con 3 cm, el error de profundidad (Z inversa, plano cercano 0,1 m) se mantiene
/// por debajo de la separación hasta unos 150 m, distancia a la que la parcela pasa a LOD2.
pub const FLAT_TOP_M: f32 = -0.03;
const FLAT_THICKNESS_M: f32 = 0.02;

/// Cotas inferior y superior de una pieza: plana (`height == 0`) bajo [`FLAT_TOP_M`]; elevada
/// (aceras) de 0 a `height`, igual que su colisionador.
pub fn piece_span(height: f32) -> (f32, f32) {
    if height > 0.0 { (0.0, height) } else { (FLAT_TOP_M - FLAT_THICKNESS_M, FLAT_TOP_M) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_pieces_stay_below_parcel_ground_slab() {
        // Losa de planta baja del piloto: cara superior a cota 0 (exterior_lod0.glb, struct_1_mesh).
        let (_, top) = piece_span(0.0);
        assert!(top <= -0.02, "separación con la losa: {top}");
        assert_eq!(piece_span(SIDEWALK_VISUAL_HEIGHT_M), (0.0, SIDEWALK_VISUAL_HEIGHT_M), "acera = colisionador");
    }
}
