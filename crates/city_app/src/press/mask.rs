//! La careta de quien vende: un cartón curvado con la cara que diga el periódico (`mask` en su
//! `.toml`), sujeto a la cabeza de uno de los vecinos.

use super::stand::SHADE;
use super::Press;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// El vecino que la lleva: sin gafas, sombrero ni melena que asomen por detrás.
const BODY: &str = "Vecino_21";
/// Lado de la careta (m): con los ojos en el centro, tapa la cara y el pelo.
const SIDE: f32 = 0.56;
/// Radio con el que se curva (m) y en cuántas tiras.
const RADIUS: f32 = 0.17;
const STRIPS: u32 = 12;
/// Dónde quedan los ojos, en los ejes del hueso de la cabeza (m): X sube e Y va hacia delante.
const EYES: Vec3 = Vec3::new(0.10, 0.15, 0.0);
/// Lo que se inclina la cabeza de quien está de pie (rad): la careta va derecha.
const NOD: f32 = -0.155;

/// Quien vende con careta. Al cambiar de nivel de detalle se rehace el modelo, y con él la cabeza:
/// entonces hay que volver a ponérsela.
#[derive(Component, Default)]
pub struct Masked {
    worn: Option<Entity>,
}

/// Identidad de quien vende.
pub fn body() -> usize {
    crate::rocketbox::identity_of(BODY).expect("está en el manifiesto de vecinos")
}

/// Cuadrado de lado `side` curvado alrededor de la cabeza. Mira a +Z, con el centro en el origen.
fn curved(side: f32, radius: f32) -> Mesh {
    let (mut points, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..=STRIPS {
        let u = i as f32 / STRIPS as f32;
        let (sin, cos) = ((u - 0.5) * side / radius).sin_cos();
        for v in [0.0, 1.0] {
            points.push([radius * sin, (0.5 - v) * side, radius * (cos - 1.0)]);
            normals.push([sin, 0.0, cos]);
            uvs.push([u, v]);
        }
    }
    let faces = (0..STRIPS).map(|i| i * 2).flat_map(|a| [a, a + 1, a + 2, a + 2, a + 1, a + 3]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(faces))
}

type Look = (Mesh3d, MeshMaterial3d<StandardMaterial>);

/// Pone la careta a quien vende y aún no la lleva: la del primer periódico que tenga.
#[allow(clippy::too_many_arguments)]
pub(super) fn wear(
    mut commands: Commands,
    press: Res<Press>,
    mut vendors: Query<(Entity, &mut Masked)>,
    children: Query<&Children>,
    names: Query<&Name>,
    masks: Query<(), With<Mesh3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut look: Local<Option<Look>>,
) {
    let Some(face) = press.papers.iter().find_map(|p| p.mask.as_ref()) else { return };
    for (vendor, mut masked) in &mut vendors {
        if masked.worn.is_some_and(|mask| masks.contains(mask)) {
            continue;
        }
        let Some(head) = children.iter_descendants(vendor).find(|e| names.get(*e).is_ok_and(|name| name.as_str() == "Bip01 Head")) else { continue };
        let look = look.get_or_insert_with(|| {
            let card = StandardMaterial { base_color: Color::linear_rgb(SHADE, SHADE, SHADE), base_color_texture: Some(face.clone()), alpha_mode: AlphaMode::Mask(0.5), perceptual_roughness: 0.9, double_sided: true, cull_mode: None, ..default() };
            (Mesh3d(meshes.add(curved(SIDE, RADIUS))), MeshMaterial3d(materials.add(card)))
        });
        let upright = Quat::from_mat3(&Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y)) * Quat::from_rotation_x(NOD);
        let place = Transform::from_translation(EYES).with_rotation(upright);
        masked.worn = Some(commands.spawn((Name::new("careta"), look.clone(), place, ChildOf(head))).id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vendor_is_one_of_the_neighbours() {
        assert!(body() < crate::rocketbox::cast().civilians);
    }

    #[test]
    fn the_mask_wraps_the_face_and_looks_ahead() {
        let mesh = curved(SIDE, RADIUS);
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        assert_eq!(points.len(), 2 * (STRIPS as usize + 1));
        assert!(points.iter().all(|p| p[0].abs() <= RADIUS && p[1].abs() <= SIDE / 2.0 && p[2] <= 0.0));
        let mut flat = mesh.clone();
        flat.duplicate_vertices();
        flat.compute_flat_normals();
        let sides = flat.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
        let middle = sides.len() / 2;
        assert!(sides[middle][2] > 0.9, "la cara va hacia fuera");
    }
}
