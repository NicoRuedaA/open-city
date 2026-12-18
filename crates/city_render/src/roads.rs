//! Geometría provisional de viales y manzanas a partir de la rejilla de módulos (documento 03 §1.2).
//! Sección: acera 3 m + calzada 10 m + acera 3 m. Sin modelos de arte: cajas planas.
//! Calzada y manzanas a cota 0 (planta baja de las parcelas a cota 0); aceras elevadas.

use bevy::prelude::*;
use city_types::*;

/// Altura visual provisional de la acera sobre la calzada (no es un parámetro aprobado).
pub const SIDEWALK_VISUAL_HEIGHT_M: f32 = 0.15;

#[derive(Component)]
pub struct RoadPiece;

/// Crea la geometría y devuelve las cajas elevadas (aceras) como (centro, tamaño) para la física.
pub fn spawn_district_roads(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    district: DistrictCoord,
) -> Vec<(Vec3, Vec3)> {
    let mut raised = Vec::new();
    let road_mat = materials.add(StandardMaterial { base_color: Color::srgb(0.18, 0.18, 0.2), perceptual_roughness: 0.9, ..default() });
    let walk_mat = materials.add(StandardMaterial { base_color: Color::srgb(0.6, 0.6, 0.58), perceptual_roughness: 0.95, ..default() });
    let block_mat = materials.add(StandardMaterial { base_color: Color::srgb(0.32, 0.42, 0.28), perceptual_roughness: 1.0, ..default() });
    let o = district.min_chunk().origin_m();
    let m = MODULE_SIZE_M;
    let w = SIDEWALK_WIDTH_M;
    let h = SIDEWALK_VISUAL_HEIGHT_M;
    let mut piece = |cx: f32, cz: f32, sx: f32, sz: f32, y: f32, mat: &Handle<StandardMaterial>| {
        if y > 0.0 {
            raised.push((Vec3::new(cx, y / 2.0, cz), Vec3::new(sx, y, sz)));
        }
        commands.spawn((
            RoadPiece,
            Mesh3d(meshes.add(Cuboid::new(sx, y.max(0.02), sz))),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(cx, y.max(0.02) / 2.0 - 0.02, cz),
        ));
    };
    for r in district_road_modules() {
        let x0 = o[0] as f32 + r.module.mx as f32 * m;
        let z0 = o[1] as f32 + r.module.mz as f32 * m;
        let (cx, cz) = (x0 + m / 2.0, z0 + m / 2.0);
        piece(cx, cz, m, m, 0.0, &road_mat);
        match r.kind {
            RoadKind::NorthSouth => {
                piece(x0 + w / 2.0, cz, w, m, h, &walk_mat);
                piece(x0 + m - w / 2.0, cz, w, m, h, &walk_mat);
            }
            RoadKind::EastWest => {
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
    raised
}
