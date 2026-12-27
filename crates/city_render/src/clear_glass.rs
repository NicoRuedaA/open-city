//! Cristales por los que se ve: lunas de coche, ventanas, escaparates y trozos
//! rotos.
//!
//! Con la sombra ambiental activa, el motor le da a cada punto la orientación de
//! lo último opaco que hay en ese píxel. En un objeto transparente es la de lo
//! que tiene detrás: la luna de un coche reflejaba el cielo con la silueta del
//! conductor, y un escaparate, con la del suelo. Aquí cada cristal usa la suya.

use bevy::gltf::GltfMaterialName;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError};

pub type ClearGlass = ExtendedMaterial<StandardMaterial, OwnNormals>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct OwnNormals {}

impl MaterialExtension for OwnNormals {
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.retain(|def| *def != "LOAD_PREPASS_NORMALS".into());
        }
        Ok(())
    }
}

/// Transparente y pulido: refleja.
fn is_glass(m: &StandardMaterial) -> bool {
    matches!(m.alpha_mode, AlphaMode::Blend | AlphaMode::Premultiplied) && !m.unlit && m.perceptual_roughness < 0.2
}

type Fresh = (Changed<MeshMaterial3d<StandardMaterial>>, Without<GltfMaterialName>);

/// Cambia el material de los cristales según aparecen. Los de una parcela, al
/// unirse sus piezas (`batch`), que las agrupa por su material de archivo.
#[allow(clippy::type_complexity)]
pub fn dress_clear_glass(
    mut commands: Commands,
    mut made: Local<HashMap<AssetId<StandardMaterial>, Handle<ClearGlass>>>,
    materials: Res<Assets<StandardMaterial>>,
    mut glasses: ResMut<Assets<ClearGlass>>,
    parts: Query<(Entity, &MeshMaterial3d<StandardMaterial>, Has<MeshMaterial3d<ClearGlass>>), Fresh>,
) {
    for (e, mat, dressed) in &parts {
        let Some(base) = materials.get(&mat.0) else { continue };
        if is_glass(base) {
            let glass = made.entry(mat.0.id()).or_insert_with(|| glasses.add(ClearGlass { base: base.clone(), extension: OwnNormals {} })).clone();
            commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(glass));
        } else if dressed {
            // Ya no es cristal: por ejemplo, el de un coche quemado.
            commands.entity(e).remove::<MeshMaterial3d<ClearGlass>>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_polished_transparent_things_become_clear_glass() {
        let mut app = App::new();
        app.init_resource::<Assets<StandardMaterial>>().init_resource::<Assets<ClearGlass>>().add_systems(Update, dress_clear_glass);
        let mut add = |m: StandardMaterial| {
            let h = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(m);
            app.world_mut().spawn(MeshMaterial3d(h)).id()
        };
        let pane = add(crate::rooms::window_glass());
        let shard = add(crate::destruction::broken_glass());
        let dirt = add(StandardMaterial { alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, ..default() });
        let burnt = add(StandardMaterial::from(Color::BLACK));
        app.update();
        let kinds = |app: &App, e| (app.world().get::<MeshMaterial3d<StandardMaterial>>(e).is_some(), app.world().get::<MeshMaterial3d<ClearGlass>>(e).is_some());
        for glass in [pane, shard] {
            assert_eq!(kinds(&app, glass), (false, true));
        }
        assert_eq!(kinds(&app, dirt), (true, false));
        // Al quemarse deja de ser cristal.
        let black = app.world().get::<MeshMaterial3d<StandardMaterial>>(burnt).unwrap().0.clone();
        app.world_mut().entity_mut(pane).insert(MeshMaterial3d(black));
        app.update();
        assert_eq!(kinds(&app, pane), (true, false));
    }
}
