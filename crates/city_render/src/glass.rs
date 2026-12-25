//! Cristales de fachada con algo detrás.
//!
//! Los paños llevan el material normal de siempre, porque el juego los une y
//! los rompe con él. Lo que de verdad se dibuja cambia aquí a este otro, que
//! calcula en cada punto qué se vería dentro (glass.wesl).

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use std::collections::HashSet;

pub type GlassMaterial = ExtendedMaterial<StandardMaterial, Glass>;

/// Nombre del cristal en el generador de fachadas.
pub(crate) const NAME: &str = "palma_cristal";

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct Glass {
    /// Pared del fondo de cada tienda, en el orden de los rótulos.
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub walls: Handle<Image>,
    /// Lo expuesto junto al cristal.
    #[texture(102, dimension = "2d_array")]
    pub goods: Handle<Image>,
    /// Noche, de 0 a 1 (`crate::weather`).
    #[uniform(104)]
    pub night: Vec4,
}

impl MaterialExtension for Glass {
    fn fragment_shader() -> ShaderRef {
        "embedded://city_render/glass.wesl".into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://city_render/glass.wesl".into()
    }
}

/// Materiales normales que hay que cambiar por el cristal.
#[derive(Resource, Default)]
pub struct Panes(pub HashSet<AssetId<StandardMaterial>>);

impl Panes {
    /// Apunta un material creado mientras se monta la plaza.
    pub(crate) fn note(commands: &mut Commands, glass: &Handle<StandardMaterial>) {
        let id = glass.id();
        commands.queue(move |w: &mut World| {
            w.get_resource_or_insert_with(Panes::default).0.insert(id);
        });
    }
}

/// Luna de `size` mirando a +z, con el centro de su base en el origen y la
/// tienda `shop` detrás (1.., el orden de los rótulos).
pub(crate) fn pane_mesh(size: Vec2, shop: u32) -> Mesh {
    let mut mesh = Mesh::from(Rectangle::new(size.x, size.y)).translated_by(Vec3::Y * size.y / 2.0);
    let code = city_stream::pane_code(size.x, size.y, shop);
    if let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        for t in uv {
            *t = [code[0] + t[0] * size.x, code[1] + t[1] * size.y];
        }
    }
    mesh
}

type Fresh = (With<Mesh3d>, Added<MeshMaterial3d<StandardMaterial>>, Or<(With<crate::batch::Joined>, With<crate::plaza::PlazaPiece>)>);

/// Cambia el material de los cristales recién puestos en paredes en pie. Las
/// piezas sueltas de una parcela y los trozos que caen conservan el suyo.
pub fn dress_glass(
    mut commands: Commands,
    assets: Res<AssetServer>,
    panes: Res<Panes>,
    mut materials: ResMut<Assets<GlassMaterial>>,
    mut shared: Local<Option<Handle<GlassMaterial>>>,
    fresh: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Fresh>,
) {
    for (e, mat) in &fresh {
        if !panes.0.contains(&mat.0.id()) {
            continue;
        }
        let glass = shared.get_or_insert_with(|| {
            let load = |name: &str| crate::facade_materials::own_texture(&assets, name, true);
            materials.add(GlassMaterial {
                base: StandardMaterial { perceptual_roughness: 0.05, reflectance: 0.5, ..default() },
                extension: Glass { walls: load("tienda_fondo"), goods: load("tienda_muestra"), night: Vec4::ZERO },
            })
        });
        commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(glass.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_panes_get_the_glass_and_falling_pieces_keep_theirs() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), bevy::image::ImagePlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_asset::<GlassMaterial>()
            .init_asset::<Mesh>()
            .init_resource::<Panes>()
            .add_systems(Update, dress_glass);
        let mut mats = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
        let (pane, wall) = (mats.add(StandardMaterial::default()), mats.add(StandardMaterial::default()));
        app.world_mut().resource_mut::<Panes>().0.insert(pane.id());
        let joined = app.world_mut().spawn((crate::batch::Joined, Mesh3d::default(), MeshMaterial3d(pane.clone()))).id();
        let shop = app.world_mut().spawn((crate::plaza::PlazaPiece, Mesh3d::default(), MeshMaterial3d(pane.clone()))).id();
        let falling = app.world_mut().spawn((Mesh3d::default(), MeshMaterial3d(pane))).id();
        let other = app.world_mut().spawn((crate::batch::Joined, Mesh3d::default(), MeshMaterial3d(wall))).id();
        app.update();
        let glass = |e: Entity| (app.world().get::<MeshMaterial3d<GlassMaterial>>(e).is_some(), app.world().get::<MeshMaterial3d<StandardMaterial>>(e).is_some());
        assert_eq!([joined, shop, falling, other].map(glass), [(true, false), (true, false), (false, true), (false, true)]);
    }
}
