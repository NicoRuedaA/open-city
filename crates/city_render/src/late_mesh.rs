//! Piezas cuya malla llega tarde a la gráfica, porque hay un tope de subida por fotograma.
//!
//! El motor apunta para el fotograma siguiente la pieza que entra en cuadro sin material, pero no la que entra sin malla:
//! la da por vista y no la vuelve a mirar hasta que sale de cuadro o cambia algo suyo. Aquí se esperan esas mallas y,
//! cuando llegan, se vuelve a pedir la pieza.

use bevy::prelude::*;
use bevy::render::camera::{DirtySpecializationSystems, DirtySpecializations};
use bevy::render::mesh::RenderMesh;
use bevy::render::render_asset::RenderAssets;
use bevy::render::sync_world::MainEntity;
use bevy::render::{Extract, ExtractSchedule, RenderApp};

pub struct LateMeshPlugin;

impl Plugin for LateMeshPlugin {
    fn build(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render.add_systems(ExtractSchedule, ask_again.after(DirtySpecializationSystems::Clear));
    }
}

/// Vuelve a pedir cada pieza en cuanto su malla está en la gráfica.
fn ask_again(
    mut waiting: Local<Vec<Entity>>,
    fresh: Extract<Query<Entity, Changed<Mesh3d>>>,
    pieces: Extract<Query<&Mesh3d>>,
    ready: Res<RenderAssets<RenderMesh>>,
    mut dirty: ResMut<DirtySpecializations>,
) {
    waiting.retain(|&e| {
        let Ok(mesh) = pieces.get(e) else { return false };
        let here = ready.get(mesh).is_some();
        if here {
            dirty.changed_renderables.insert(MainEntity::from(e));
        }
        !here
    });
    waiting.extend(fresh.iter().filter(|&e| pieces.get(e).is_ok_and(|mesh| ready.get(mesh).is_none())));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::camera::RenderTarget;
    use bevy::core_pipeline::prepass::{DeferredPrepass, DepthPrepass};
    use bevy::pbr::{DefaultOpaqueRendererMethod, SpecializedMaterialPipelineCache};
    use bevy::render::RenderPlugin;
    use bevy::render::render_asset::RenderAssetBytesPerFrame;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
    use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
    use bevy::render::view::{ExtractedView, RenderVisibleEntities};
    use bevy::window::ExitCondition;

    #[derive(Resource, Default)]
    struct Middle(Option<[u8; 4]>);

    /// Un juego sin ventana que dibuja en una imagen, con la cámara mirando hacia −Z.
    fn stage(fixed: bool, deferred: bool) -> (App, Entity, Handle<Image>) {
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() })
                .set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
                .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
                .disable::<bevy::winit::WinitPlugin>()
                .disable::<bevy::log::LogPlugin>()
                .disable::<bevy::audio::AudioPlugin>(),
        );
        if fixed {
            app.add_plugins(LateMeshPlugin);
        }
        if deferred {
            app.insert_resource(DefaultOpaqueRendererMethod::deferred());
        }
        app.init_resource::<Middle>();
        app.finish();
        app.cleanup();
        let mut image = Image::new_fill(Extent3d { width: 64, height: 64, ..default() }, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::all());
        image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC | TextureUsages::RENDER_ATTACHMENT;
        let image = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        let camera = app.world_mut().spawn((Camera3d::default(), Msaa::Off, Camera { clear_color: Color::BLACK.into(), ..default() }, RenderTarget::Image(image.clone().into()), Transform::from_xyz(0.0, 0.0, 4.0))).id();
        if deferred {
            app.world_mut().entity_mut(camera).insert((DepthPrepass, DeferredPrepass));
        }
        (app, camera, image)
    }

    fn red(app: &mut App) -> MeshMaterial3d<StandardMaterial> {
        MeshMaterial3d(app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(500.0, 0.0, 0.0), ..default() }))
    }

    /// Pone un cubo cuya malla tarda `wait` fotogramas en llegar a la gráfica y dice si acaba viéndose.
    fn seen(wait: u32, fixed: bool, deferred: bool) -> bool {
        let (mut app, _, image) = stage(fixed, deferred);
        let material = red(&mut app);
        // Otro del mismo material, a un lado, que sí llega a su hora.
        let on_time = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::from_length(0.2));
        app.world_mut().spawn((Mesh3d(on_time), material.clone(), Transform::from_xyz(1.0, 1.0, 0.0)));
        (0..20).for_each(|_| app.update());

        app.insert_resource(RenderAssetBytesPerFrame::new(0));
        let late = app.world_mut().resource_mut::<Assets<Mesh>>().add(Cuboid::from_length(1.0));
        app.world_mut().spawn((Mesh3d(late), material));
        (0..wait).for_each(|_| app.update());
        app.insert_resource(RenderAssetBytesPerFrame::default());
        (0..5).for_each(|_| app.update());

        app.world_mut().spawn(Screenshot::image(image)).observe(|shot: On<ScreenshotCaptured>, mut middle: ResMut<Middle>| {
            middle.0 = Some(shot.image.get_color_at(32, 32).unwrap().to_srgba().to_u8_array());
        });
        for _ in 0..200 {
            app.update();
            if let Some(c) = app.world().resource::<Middle>().0 {
                return c[0] > 100;
            }
        }
        panic!("no ha llegado la captura");
    }

    /// Piezas a la vista que la gráfica no está dibujando, y cuántas hay a la vista.
    fn undrawn(app: &mut App) -> (usize, usize) {
        let world = app.sub_app_mut(RenderApp).world_mut();
        let mut views = world.query::<(&ExtractedView, &RenderVisibleEntities)>();
        let drawn = world.resource::<SpecializedMaterialPipelineCache>();
        let mut count = (0, 0);
        for (view, seen) in views.iter(world) {
            let (Some(drawn), Some(seen)) = (drawn.get(&view.retained_view_entity), seen.get::<Mesh3d>()) else { continue };
            count.1 += seen.entities_cpu_culling.len();
            count.0 += seen.entities_cpu_culling.iter().filter(|(_, e)| !drawn.contains_key(e)).count();
        }
        count
    }

    /// A 100 km/h por una calle, con el tope puesto. Cada dos segundos aparece delante un distrito, entero y en un solo
    /// fotograma, y lo suyo tarda unos doce en subir. Lo que falta un segundo después, sumando tres distritos.
    fn drive(fixed: bool) -> (usize, usize) {
        const FPS: f32 = 60.0;
        let (mut app, camera, _) = stage(fixed, false);
        let material = red(&mut app);
        (0..20).for_each(|_| app.update());
        app.insert_resource(RenderAssetBytesPerFrame::new(1 << 20));
        let (mut z, mut missing) = (0.0, (0, 0));
        for frame in 0..360 {
            z -= 100.0 / 3.6 / FPS;
            app.world_mut().get_mut::<Transform>(camera).unwrap().translation = Vec3::new(0.0, 1.7, z);
            if frame % 120 == 0 {
                for k in 0..60 {
                    let house = app.world_mut().resource_mut::<Assets<Mesh>>().add(Plane3d::new(Vec3::Z, Vec2::splat(4.0)).mesh().subdivisions(60));
                    let at = Vec3::new(if k % 2 == 0 { -9.0 } else { 9.0 }, 4.0, z - 60.0 - (k / 2) as f32 * 4.0);
                    app.world_mut().spawn((Mesh3d(house), material.clone(), Transform::from_translation(at)));
                }
            }
            app.update();
            if frame % 120 == 60 {
                let (lost, all) = undrawn(&mut app);
                missing = (missing.0 + lost, missing.1 + all);
            }
        }
        missing
    }

    /// Pide una gráfica, o Mesa por procesador: `cargo test -p city_render --lib late_mesh -- --ignored --test-threads 1`.
    #[test]
    #[ignore = "dibuja: pide Vulkan, Metal o DirectX"]
    fn a_piece_shows_however_late_its_mesh() {
        for deferred in [false, true] {
            assert!(seen(0, false, deferred), "sin retraso se ve siempre");
            assert!(!seen(200, false, deferred), "Bevy ya no pierde la pieza: sobra LateMeshPlugin");
            for wait in [0, 1, 2, 30, 200] {
                assert!(seen(wait, true, deferred), "falta con {wait} fotogramas de retraso");
            }
        }
    }

    #[test]
    #[ignore = "dibuja: pide Vulkan, Metal o DirectX"]
    fn nothing_is_missing_after_driving_into_a_district() {
        let (before, now) = (drive(false), drive(true));
        println!("sin dibujar, de las que están a la vista: antes {} de {}, ahora {} de {}", before.0, before.1, now.0, now.1);
        assert!(before.0 > 0, "Bevy ya no pierde piezas: sobra LateMeshPlugin");
        assert!(now.1 > 0 && now.0 == 0, "{now:?}");
    }
}
