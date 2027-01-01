//! Materiales con textura de las fachadas de detalle.
//!
//! El generador de edificios deja en el `.glb` materiales `palma_*` de color
//! liso. Aquí se cambian, al cargar, por uno con textura compartido por
//! todas las piezas. El color base se conserva: tiñe la textura, que es gris
//! claro, y es el que toman los cascotes.

use bevy::gltf::GltfMaterialName;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Affine2;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::HashMap;

/// Un material por nombre, creado la primera vez que aparece.
#[derive(Resource, Default)]
pub struct FacadeMaterials(HashMap<String, Handle<StandardMaterial>>);

/// Textura KTX2 de `assets/materials/polyhaven/`: se repite y no se emborrona
/// vista de lado.
pub(crate) fn polyhaven_texture(assets: &AssetServer, name: &str, srgb: bool) -> Handle<Image> {
    repeated_texture(assets, format!("materials/polyhaven/{name}.ktx2"), srgb)
}

/// Textura propia de `assets/materials/propios/` (tools/materials/generate_realista.py).
pub(crate) fn own_texture(assets: &AssetServer, name: &str, srgb: bool) -> Handle<Image> {
    repeated_texture(assets, format!("materials/propios/{name}.ktx2"), srgb)
}

/// Textura que se repite, nítida también en escorzo.
pub(crate) fn repeated_texture(assets: &AssetServer, path: String, srgb: bool) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(move |s: &mut ImageLoaderSettings| {
            s.is_srgb = srgb;
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                mag_filter: ImageFilterMode::Linear,
                min_filter: ImageFilterMode::Linear,
                mipmap_filter: ImageFilterMode::Linear,
                anisotropy_clamp: 8,
                ..default()
            });
        })
        .load(path)
}

/// Texturas de interior y metros que cubre cada una (`interior_<nombre>`).
const ROOM_SETS: [(&str, f32); 6] = [("parque", 2.0), ("tablas", 1.2), ("veta", 1.2), ("azulejo", 2.4), ("hidraulica", 1.6), ("pared", 4.0)];

/// Material definitivo de un nombre del generador. `None` si no es suyo.
pub(crate) fn dressed(assets: &AssetServer, name: &str, tint: Color) -> Option<StandardMaterial> {
    let plain = |perceptual_roughness| StandardMaterial { base_color: tint, perceptual_roughness, metallic: 0.0, ..default() };
    // Las coordenadas van en metros; `tile` es lo que mide la textura.
    let textured = |set: &str, tile: f32| {
        let arm = polyhaven_texture(assets, &format!("{set}_arm"), false);
        StandardMaterial {
            base_color_texture: Some(polyhaven_texture(assets, &format!("{set}_albedo"), true)),
            normal_map_texture: Some(polyhaven_texture(assets, &format!("{set}_nor"), false)),
            metallic_roughness_texture: Some(arm.clone()),
            occlusion_texture: Some(arm),
            uv_transform: Affine2::from_scale(Vec2::splat(1.0 / tile)),
            ..plain(1.0)
        }
    };
    let own = |set: &str, tile: f32| {
        let arm = own_texture(assets, &format!("{set}_arm"), false);
        StandardMaterial {
            base_color_texture: Some(own_texture(assets, &format!("{set}_albedo"), true)),
            normal_map_texture: Some(own_texture(assets, &format!("{set}_nor"), false)),
            metallic_roughness_texture: Some(arm.clone()),
            occlusion_texture: Some(arm),
            uv_transform: Affine2::from_scale(Vec2::splat(1.0 / tile)),
            ..plain(1.0)
        }
    };
    // Texturas que ya traen su color, con esta media (lineal): se quita para que el tono sea el que se ve.
    let colored = |m: StandardMaterial, mean: [f32; 3]| {
        let c = tint.to_linear();
        StandardMaterial { base_color: Color::linear_rgb(c.red / mean[0], c.green / mean[1], c.blue / mean[2]), reflectance: 0.3, ..m }
    };
    if let Some(set) = name.strip_prefix("interior_") {
        let tile = ROOM_SETS.iter().find(|s| s.0 == set)?.1;
        // Bajo techo no hay cielo que reflejar.
        let reflectance = if set == "azulejo" { 0.35 } else { 0.15 };
        return Some(StandardMaterial { reflectance, ..own(set, tile) });
    }
    Some(match name {
        "palma_sillar" => textured("sillar", 3.2),
        "palma_mares" => colored(own("mares", 3.2), [0.563, 0.387, 0.196]),
        n if n.starts_with("palma_mamposteria") => colored(own("mamposteria", 3.0), [0.548, 0.416, 0.257]),
        n if n.starts_with("palma_teja") => colored(own("teja", 3.6), [0.299, 0.160, 0.094]),
        "palma_piedra" => textured("revoco", 2.0),
        "palma_madera" => own("veta", 1.2),
        n if n.starts_with("palma_tablas") => own("tablas", 1.2),
        "palma_cristal" => StandardMaterial { reflectance: 0.5, ..plain(0.08) },
        "palma_hierro" => StandardMaterial {
            base_color_texture: Some(polyhaven_texture(assets, "barandilla_albedo", true)),
            alpha_mode: AlphaMode::Mask(0.5),
            double_sided: true,
            cull_mode: None,
            ..plain(0.55)
        },
        // Familias con varios colores: el tono viene en el nombre y en `tint`.
        n if n.starts_with("palma_revoco") => own("fachada", 6.0),
        n if n.starts_with("palma_persiana") || n == "palma_enrollable" => textured("persiana", 1.0),
        n if n.starts_with("palma_toldo") => StandardMaterial { reflectance: 0.3, ..own("lona", 1.6) },
        n if n.starts_with("palma_rotulo_") => StandardMaterial {
            base_color_texture: Some(crate::plaza::sign_texture(assets, n.trim_start_matches("palma_"))),
            ..plain(0.6)
        },
        _ => return None,
    })
}

/// Piezas metidas en el hueco o pegadas al muro: la sombra que darían ya la
/// da el muro, y calcularla cuesta otro dibujado por pieza.
pub(crate) fn casts_shadow(name: &str) -> bool {
    !(matches!(name, "palma_cristal" | "palma_madera" | "palma_enrollable") || name.starts_with("palma_rotulo_") || name.starts_with("palma_tablas"))
}

/// Viste las piezas recién cargadas.
pub fn dress_facades(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut shared: ResMut<FacadeMaterials>,
    mut panes: ResMut<crate::glass::Panes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parts: Query<(Entity, &GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
) {
    for (e, name, mut mat) in &mut parts {
        if !name.0.starts_with("palma_") {
            continue;
        }
        if !casts_shadow(&name.0) {
            commands.entity(e).try_insert(NotShadowCaster);
        }
        if let Some(h) = shared.0.get(&name.0) {
            mat.0 = h.clone();
            continue;
        }
        let Some(tint) = materials.get(&mat.0).map(|m| m.base_color) else { continue };
        let Some(new) = dressed(&assets, &name.0, tint) else { continue };
        let h = materials.add(new);
        if name.0 == crate::glass::NAME {
            panes.0.insert(h.id());
        }
        shared.0.insert(name.0.clone(), h.clone());
        mat.0 = h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_parts_share_one_material_and_keep_their_colour() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), bevy::image::ImagePlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_resource::<FacadeMaterials>()
            .init_resource::<crate::glass::Panes>()
            .add_systems(Update, dress_facades);
        let tint = Color::linear_rgb(0.3, 0.2, 0.1);
        let raw = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color: tint, ..default() });
        let mut spawn = |name: &str| app.world_mut().spawn((GltfMaterialName(name.into()), MeshMaterial3d(raw.clone()))).id();
        let [a, b, iron, other] = ["palma_sillar", "palma_sillar", "palma_hierro", "otro"].map(&mut spawn);
        app.update();
        let of = |e: Entity| app.world().get::<MeshMaterial3d<StandardMaterial>>(e).unwrap().0.clone();
        assert_eq!(of(a), of(b));
        assert_ne!(of(a), raw);
        assert_eq!(of(other), raw);
        let mats = app.world().resource::<Assets<StandardMaterial>>();
        let wall = mats.get(&of(a)).unwrap();
        assert_eq!(wall.base_color, tint);
        assert!(wall.normal_map_texture.is_some() && wall.occlusion_texture == wall.metallic_roughness_texture);
        assert!(matches!(mats.get(&of(iron)).unwrap().alpha_mode, AlphaMode::Mask(_)));
    }
}
