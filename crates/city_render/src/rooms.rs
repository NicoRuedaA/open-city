//! Viste por dentro los edificios generados.
//!
//! `interior.glb` trae paredes, suelos y muebles de color liso y sin
//! coordenadas de textura. Al cargar cada uno se mira de qué color y forma es
//! cada pieza y se le da su material: parqué, baldosa, azulejo, madera o
//! pared pintada. El color se conserva: tiñe la textura y es el que toman los
//! cascotes.

use crate::facade_materials::dressed;
use crate::shape::metres;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use city_stream::{LayerTagged, ParcelLayer, ParcelLayerRoot, PropPart, StructMesh};
use std::collections::HashMap;

/// Qué se hace con una pieza lisa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Finish {
    /// Textura `interior_<nombre>`.
    Dress(&'static str),
    /// Junta pintada a mano, que la textura ya trae.
    Drop,
    /// Cristal de una ventana: se ve la calle.
    Glass,
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.015)
}

/// `c` es el color en pantalla (0..1); `flat`, si es una lámina sin grosor
/// tumbada en el suelo; `prop`, si es de un mueble.
fn finish(c: [f32; 3], size: Vec3, prop: bool) -> Option<Finish> {
    let flat = size.y < 0.08;
    let sheet = size.min_element() < 0.01;
    if !prop && near(c, city_stream::WINDOW_GLASS) {
        return Some(Finish::Glass);
    }
    // Colores de imported.rs: juntas, baldosa de cocina y de baño, azulejo.
    if sheet && (near(c, [0.86, 0.86, 0.82]) || near(c, [0.88, 0.90, 0.87])) {
        return Some(Finish::Drop);
    }
    if sheet && flat && near(c, [0.66, 0.62, 0.56]) {
        return Some(Finish::Dress("hidraulica"));
    }
    if sheet && (near(c, [0.59, 0.66, 0.68]) || near(c, [0.72, 0.79, 0.75])) {
        return Some(Finish::Dress("azulejo"));
    }
    let wood = c[0] > c[1] * 1.2 && c[1] > c[2] * 1.2 && (0.25..0.70).contains(&c[0]);
    if wood {
        return Some(Finish::Dress(match (prop, flat) {
            (true, _) => "veta",
            (false, true) => "parque",
            (false, false) => "tablas",
        }));
    }
    // El zócalo es la pared en más oscuro; lo verdoso o azulado es cristal.
    let light = c.iter().all(|x| *x > 0.42) && c[0] - c[2] < 0.3 && c[0] >= c[1] - 0.01;
    (!prop && light).then_some(Finish::Dress("pared"))
}

/// Coordenadas en metros y tangentes para una malla de caras planas. `at` es
/// su sitio en el edificio: así el dibujo sigue de una pieza a la de al lado.
fn unwrap(mesh: &mut Mesh, at: &Transform) -> bool {
    let (Some(VertexAttributeValues::Float32x3(pos)), Some(VertexAttributeValues::Float32x3(nor))) =
        (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.attribute(Mesh::ATTRIBUTE_NORMAL))
    else {
        return false;
    };
    let (mut uv, mut tan) = (Vec::with_capacity(pos.len()), Vec::with_capacity(pos.len()));
    for (p, n) in pos.iter().zip(nor) {
        let n = Vec3::from_array(*n);
        uv.push(metres(at.transform_point(Vec3::from_array(*p)), n).to_array());
        tan.push(tangent(n));
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tan);
    true
}

/// Hacia dónde crecen la U y la V de `metres` en una cara.
fn tangent(n: Vec3) -> [f32; 4] {
    let m = n.abs();
    let (u, v) = if m.y > m.x && m.y > m.z {
        (Vec3::X, Vec3::Z)
    } else if m.x > m.z {
        (Vec3::Z, Vec3::NEG_Y)
    } else {
        (Vec3::X, Vec3::NEG_Y)
    };
    // El verde del relieve mira hacia arriba en la imagen: contra la V.
    let side = if n.cross(u).dot(-v) < 0.0 { -1.0 } else { 1.0 };
    (u - n * u.dot(n)).normalize_or(u).extend(side).to_array()
}

/// Luna limpia: apenas tiñe y refleja. El color ya va multiplicado por la
/// transparencia.
pub(crate) fn window_glass() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::linear_rgba(0.006, 0.010, 0.009, 0.16),
        alpha_mode: AlphaMode::Premultiplied,
        perceptual_roughness: 0.05,
        ..default()
    }
}

/// Un material por textura, color y brillo propio, común a todos los edificios.
type Shared = HashMap<(&'static str, [u32; 3], u32), Handle<StandardMaterial>>;

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn dress_rooms(
    mut commands: Commands,
    mut shared: Local<Shared>,
    mut pane: Local<Option<Handle<StandardMaterial>>>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    roots: Query<(Entity, &ParcelLayerRoot), Added<LayerTagged>>,
    kids: Query<&Children>,
    nodes: Query<(&Transform, Has<PropPart>), Or<(With<StructMesh>, With<PropPart>)>>,
    mut prims: Query<(&Mesh3d, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (root, layer) in &roots {
        if layer.layer != ParcelLayer::Interior {
            continue;
        }
        for node in kids.iter_descendants(root) {
            let (Ok((at, prop)), Ok(parts)) = (nodes.get(node), kids.get(node)) else { continue };
            for part in parts {
                let Ok((mesh, mut mat)) = prims.get_mut(*part) else { continue };
                let Some(old) = materials.get(&mat.0) else { continue };
                let (tint, glow) = (old.base_color, old.emissive);
                let c = tint.to_srgba();
                let Some(VertexAttributeValues::Float32x3(pos)) = meshes.get(&mesh.0).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)) else { continue };
                let (lo, hi) = pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(Vec3::from_array(*p)), b.max(Vec3::from_array(*p))));
                let set = match finish([c.red, c.green, c.blue], hi - lo, prop) {
                    Some(Finish::Dress(set)) => set,
                    // Nunca la única malla de una pieza: quien la busca la espera.
                    Some(Finish::Drop) if parts.len() > 1 => {
                        commands.entity(*part).despawn();
                        continue;
                    }
                    Some(Finish::Glass) => {
                        mat.0 = pane.get_or_insert_with(|| materials.add(window_glass())).clone();
                        // `try_`: al cargar una partida, un mueble con el suelo caído se quita en este mismo fotograma.
                        commands.entity(*part).try_insert(bevy::light::NotShadowCaster);
                        continue;
                    }
                    _ => continue,
                };
                if !meshes.get_mut(&mesh.0).is_some_and(|mut m| unwrap(&mut m, at)) {
                    continue;
                }
                let key = (set, [c.red, c.green, c.blue].map(f32::to_bits), glow.red.to_bits());
                mat.0 = shared
                    .entry(key)
                    .or_insert_with(|| {
                        let base = dressed(&assets, &format!("interior_{set}"), tint).expect("textura conocida");
                        // La luz de relleno también lleva el dibujo; si no, lo borra.
                        materials.add(StandardMaterial { emissive: glow, emissive_texture: base.base_color_texture.clone(), ..base })
                    })
                    .clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_piece_gets_the_material_it_is_made_of() {
        let name = |c, size, prop| match finish(c, size, prop) {
            Some(Finish::Dress(n)) => n,
            Some(Finish::Drop) => "fuera",
            Some(Finish::Glass) => "cristal",
            None => "liso",
        };
        let (floor, wall) = (Vec3::new(4.0, 0.06, 4.0), Vec3::new(0.02, 3.4, 3.3));
        assert_eq!(name([0.57, 0.41, 0.26], floor, false), "parque");
        assert_eq!(name([0.47, 0.31, 0.19], wall, false), "tablas");
        assert_eq!(name([0.47, 0.31, 0.19], wall, true), "veta");
        assert_eq!(name([0.94, 0.89, 0.78], wall, false), "pared");
        assert_eq!(name([0.66, 0.60, 0.48], wall, false), "pared");
        assert_eq!(name([0.66, 0.62, 0.56], Vec3::new(4.0, 0.0, 2.4), false), "hidraulica");
        assert_eq!(name([0.72, 0.79, 0.75], Vec3::new(0.0, 0.7, 4.0), false), "azulejo");
        assert_eq!(name([0.86, 0.86, 0.82], Vec3::new(4.0, 0.0, 0.015), false), "fuera");
        // Las paredes no van rectas con los ejes: la luna no sale sin grosor.
        assert_eq!(name(city_stream::WINDOW_GLASS, Vec3::new(0.2, 1.5, 1.0), false), "cristal");
        // Loza, hierros y cristales de puerta se quedan como estaban.
        assert_eq!(name([0.93, 0.92, 0.89], Vec3::ONE, true), "liso");
        assert_eq!(name([0.14, 0.14, 0.15], Vec3::ONE, false), "liso");
        assert_eq!(name([0.47, 0.54, 0.52], wall, false), "liso");
    }

    /// Al cargar una partida, el mueble cuyo suelo ya no está se quita mientras se le pone el cristal.
    #[test]
    fn furniture_removed_while_it_is_dressed_does_not_stop_the_game() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), bevy::image::ImagePlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .add_systems(Update, (|mut c: Commands, q: Query<Entity, With<PropPart>>| q.iter().for_each(|e| c.entity(e).despawn()), dress_rooms).chain_ignore_deferred());
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::new(0.2, 1.5, 1.0));
        let c = city_stream::WINDOW_GLASS;
        let mat = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::from(Color::srgb(c[0], c[1], c[2])));
        let parcel = city_types::ParcelId(1);
        let w = app.world_mut();
        let root = w.spawn((ParcelLayerRoot { parcel, layer: ParcelLayer::Interior }, LayerTagged)).id();
        let prop = w.spawn((PropPart { parcel, uid: 1, col: false }, Transform::default(), ChildOf(root))).id();
        w.spawn((Mesh3d(mesh), MeshMaterial3d(mat), ChildOf(prop)));
        app.update();
        assert!(app.world().get_entity(prop).is_err());
    }

    #[test]
    fn relief_points_up_the_image_on_every_face() {
        for n in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
            let t = Vec4::from_array(tangent(n));
            let up = n.cross(t.truncate()) * t.w;
            assert!(n.dot(t.truncate()).abs() < 1e-6);
            // Moverse por la tangente sube la U; por `up`, baja la V.
            let (o, du, dv) = (metres(Vec3::ZERO, n), metres(t.truncate(), n), metres(up, n));
            assert!((du - o).distance(Vec2::X) < 1e-5, "{n}");
            assert!((dv - o).distance(Vec2::NEG_Y) < 1e-5, "{n}");
        }
    }
}
