//! Render (documento 02 §3, regla 7): observa el estado autoritativo sin mutarlo.

pub mod aura;
pub mod breakable;
pub mod car;
pub mod clear_glass;
pub mod car_models;
pub mod batch;
pub mod decal;
pub mod destruction;
pub mod drape;
pub mod facade_materials;
pub mod fountain;
pub mod glass;
pub mod interior;
pub mod lawn;
pub mod light_bake;
pub mod skylight;
pub mod weathered;
pub mod jagged;
pub mod pile;
pub mod roots;
pub mod meshy;
mod model_parts;
pub mod painted;
pub mod plaza;
pub mod polyhaven;
pub mod district;
pub mod roads;
mod rooms;
pub mod scenic;
pub mod rubble;
pub mod reflections;
pub mod reticle;
pub mod speed_blur;
pub mod feel_postfx;
pub mod rifle_scope;
pub(crate) mod shape;
pub mod territory;
pub mod water;
pub mod weather;

use bevy::prelude::*;
use bevy::camera::primitives::Aabb;
use city_stream::{
    CollapseFxSet, Collapsing, LayerShown, NavLinkEnd, ParcelLayerRoot, ParcelOf, PortalPart, PortalPartKind,
    RoomVisible, RoomVolume, StructActive, StructMesh, StructSyncSet, WorldAabb, WorldPoint,
};

/// Las bocanadas de humo, polvo y fuego ([`destruction::Puff`]), sin nada más de la ciudad: también las
/// usa car-editor.
pub struct PuffPlugin {
    /// Altura del suelo bajo un punto. Quien no tiene ciudad dice la suya: preguntar por la ciudad la abre.
    pub ground: fn(Vec3) -> f32,
}

impl Plugin for PuffPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<destruction::FxAssets>().insert_resource(destruction::PuffGround(self.ground));
        // En los tests no hay gráfica: sin ella no se registra el material.
        if app.is_plugin_added::<bevy::pbr::PbrPlugin>() {
            bevy::asset::embedded_asset!(app, "puff.wesl");
            app.add_plugins(MaterialPlugin::<destruction::PuffMaterial>::default());
        }
        app.add_systems(Update, destruction::step_puffs).add_systems(
            Startup,
            (|mut images: ResMut<Assets<Image>>, mut fx: ResMut<destruction::FxAssets>| fx.prepare(&mut images))
                .run_if(resource_exists::<Assets<Image>>),
        );
    }
}

pub struct CityRenderPlugin;

impl Plugin for CityRenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<destruction::FxLimits>();
        app.add_plugins(PuffPlugin { ground: destruction::ground });
        app.init_resource::<pile::Piles>().add_systems(
            Update,
            pile::join_still_debris.run_if(resource_exists::<Assets<Mesh>>.and_then(resource_exists::<Assets<StandardMaterial>>)),
        );
        app.init_resource::<weather::Ambience>();
        app.add_message::<city_stream::RubbleHit>().add_message::<water::Splash>();
        // En los tests no hay gráfica: sin ella no se registra el material.
        if app.is_plugin_added::<bevy::pbr::PbrPlugin>() {
            reflections::replace_engine_shader(app);
            bevy::asset::embedded_asset!(app, "rubble.wesl");
            app.add_plugins(MaterialPlugin::<rubble::RubbleMaterial>::default()).add_systems(
                Startup,
                |assets: Res<AssetServer>, mut materials: ResMut<Assets<rubble::RubbleMaterial>>, mut plain: ResMut<Assets<StandardMaterial>>, mut fx: ResMut<destruction::FxAssets>| {
                    fx.chunk_material = materials.add(rubble::material(&assets));
                    fx.glass_material = plain.add(destruction::broken_glass());
                },
            );
            bevy::asset::embedded_asset!(app, "speed_blur.wesl");
            app.add_plugins(bevy::core_pipeline::fullscreen_material::FullscreenMaterialPlugin::<speed_blur::SpeedBlur>::default());
            bevy::asset::embedded_asset!(app, "feel_postfx.wesl");
            app.add_plugins(bevy::core_pipeline::fullscreen_material::FullscreenMaterialPlugin::<feel_postfx::FeelPostFx>::default());
            bevy::asset::embedded_asset!(app, "rifle_scope.wesl");
            app.add_plugins(bevy::core_pipeline::fullscreen_material::FullscreenMaterialPlugin::<rifle_scope::RifleScope>::default());
            bevy::asset::embedded_asset!(app, "reticle.wesl");
            app.add_plugins(bevy::ui_render::UiMaterialPlugin::<reticle::ReticleMaterial>::default());
            bevy::asset::embedded_asset!(app, "glass.wesl");
            app.add_plugins(MaterialPlugin::<glass::GlassMaterial>::default()).add_systems(Update, glass::dress_glass.after(facade_materials::dress_facades));
            app.add_plugins(MaterialPlugin::<clear_glass::ClearGlass>::default())
                .add_systems(PostUpdate, clear_glass::dress_clear_glass.after(batch::build_batches));
            bevy::asset::embedded_asset!(app, "lawn.wesl");
            app.add_plugins(MaterialPlugin::<lawn::LawnMaterial>::default()).add_systems(Update, lawn::dress_lawn);
            bevy::asset::embedded_asset!(app, "water.wesl");
            app.add_plugins(MaterialPlugin::<water::WaterMaterial>::default())
                .add_systems(Update, (water::dress_pool, water::light_pools, water::splash).chain());
            if !std::env::var("OC_DESGASTE").is_ok_and(|v| v == "0") {
                bevy::asset::embedded_asset!(app, "weathered.wesl");
                app.add_plugins(MaterialPlugin::<weathered::WeatheredMaterial>::default()).add_systems(Update, weathered::dress.after(painted::dress));
            } else {
                app.init_asset::<weathered::WeatheredMaterial>();
            }
            skylight::plugin(app);
            weather::plugin(app);
            fountain::plugin(app);
            model_parts::plugin(app);
            aura::plugin(app);
        }
        app.add_systems(
            Update,
            (
                compute_world_bounds,
                meshy::lod_swap,
                destruction::animate_collapsing,
                destruction::step_crumbs,
                destruction::step_leaves,
                (car::spin_wheels, car::lean),
                destruction::step_shockwaves,
                (destruction::rubble_hits, destruction::debris_dust).chain(),
                destruction::grow_mounds,
                destruction::cleanup_damage_marks,
            ),
        );
        app.add_systems(Update, (scenic::dress, scenic::light_rooms, plaza::show_stand_ins, scenic::roll.run_if(resource_exists::<Assets<StandardMaterial>>)));
        // Antes de unir piezas (PostUpdate, varios fotogramas después de
        // cargar): los grupos se hacen por material.
        app.init_resource::<glass::Panes>().init_resource::<facade_materials::FacadeMaterials>().add_systems(
            Update,
            (facade_materials::dress_facades, district::dress_district, rooms::dress_rooms)
                .run_if(resource_exists::<Assets<StandardMaterial>>.and_then(resource_exists::<AssetServer>)),
        );
        app.add_systems(
            PostUpdate,
            (
                (apply_struct_mesh_visibility, hide_after_collapse).chain(),
                (batch::split_batches, batch::build_batches)
                    .chain()
                    .after(hide_after_collapse)
                    .run_if(resource_exists::<Assets<Mesh>>.and_then(resource_exists::<Assets<StandardMaterial>>)),
                apply_layer_visibility,
                hide_room_volumes,
                destruction::add_debris_visuals,
                destruction::add_mound_visuals,
                destruction::add_scorch_visuals,
                (jagged::add_torn_edges, jagged::add_wall_damage, destruction::add_crack_visuals, destruction::add_leaf_visuals, roots::uproot)
                    .chain()
                    .run_if(resource_exists::<Assets<Mesh>>.and_then(resource_exists::<Assets<StandardMaterial>>)),
                door_materials,
            )
                .after(StructSyncSet)
                .after(CollapseFxSet)
                .before(TransformSystems::Propagate)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );
    }
}

/// Un nodo `Collapsed` queda oculto en todas las capas (LOD0, LOD1, interior). El LOD lo decide la
/// visibilidad de la raíz de capa ([`apply_layer_visibility`]).
/// Visible = nodo no colapsado (si es estructural) y habitación visible (si es contenido interior,
/// oclusión Etapa 1).
pub fn apply_struct_mesh_visibility(
    mut q: Query<
        (Option<&StructActive>, Option<&RoomVisible>, Option<&Collapsing>, &mut Visibility),
        (
            Or<(With<StructMesh>, With<RoomVisible>)>,
            Or<(Changed<StructActive>, Changed<RoomVisible>, Added<Collapsing>)>,
        ),
    >,
) {
    for (active, room, collapsing, mut vis) in &mut q {
        // Un nodo que cruje sigue visible hasta romperse en escombros.
        let show = (active.is_none_or(|a| a.0) || collapsing.is_some())
            && room.is_none_or(|r| r.0);
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

/// Al terminar el crujido (`city_physics` retira `Collapsing` y crea los
/// fragmentos) la malla del nodo se oculta por fin.
pub fn hide_after_collapse(
    mut removed: RemovedComponents<Collapsing>,
    mut q: Query<(&StructActive, &mut Visibility)>,
) {
    for e in removed.read() {
        if let Ok((active, mut vis)) = q.get_mut(e) {
            *vis = if active.0 { Visibility::Inherited } else { Visibility::Hidden };
        }
    }
}

/// Capa de parcela (`.glb`) visible según la selección de LOD/interior. La de colisión nunca es visible.
pub fn apply_layer_visibility(
    mut q: Query<(&LayerShown, &mut Visibility), (With<ParcelLayerRoot>, Changed<LayerShown>)>,
) {
    for (shown, mut vis) in &mut q {
        let want = if shown.0 { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

/// Los volúmenes de habitación son datos de oclusión, no geometría visible (documento 04 §5).
pub fn hide_room_volumes(mut q: Query<&mut Visibility, Added<RoomVolume>>) {
    for mut vis in &mut q {
        *vis = Visibility::Hidden;
    }
}

/// Material provisional de puerta (hoja y marco) para distinguirla de los muros.
pub fn door_materials(
    mut commands: Commands,
    mut material: Local<Option<Handle<StandardMaterial>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    parts: Query<(&PortalPart, &Children), Added<PortalPart>>,
    prims: Query<&MeshMaterial3d<StandardMaterial>, With<Mesh3d>>,
) {
    let Some(materials) = materials.as_deref_mut() else { return };
    for (part, children) in &parts {
        if !matches!(part.kind, PortalPartKind::Leaf | PortalPartKind::Frame) {
            continue;
        }
        let mat = material
            .get_or_insert_with(|| {
                materials.add(StandardMaterial { base_color: Color::srgb(0.45, 0.28, 0.14), perceptual_roughness: 0.8, ..default() })
            })
            .clone();
        for c in children.iter() {
            // Solo si la primitiva no trae material propio (blanco por defecto de glTF):
            // las parcelas importadas ya colorean marco y hoja.
            let own = prims.get(c).ok().and_then(|h| materials.get(&h.0)).is_some_and(|m| m.base_color != Color::WHITE);
            if prims.contains(c) && !own {
                commands.entity(c).insert(MeshMaterial3d(mat.clone()));
            }
        }
    }
}

/// Cajas y puntos en coordenadas de mundo para la oclusión de Etapa 1 (`city_stream::occlusion`).
/// Usa el `Aabb` de las primitivas (lo calcula Bevy al cargar la malla) y su `GlobalTransform`.
pub fn compute_world_bounds(
    mut commands: Commands,
    boxes: Query<(Entity, &Children), (Or<(With<RoomVolume>, With<ParcelOf>)>, Without<WorldAabb>)>,
    points: Query<(Entity, &GlobalTransform), (With<NavLinkEnd>, Changed<GlobalTransform>)>,
    prims: Query<(&Aabb, &GlobalTransform)>,
) {
    for (e, children) in &boxes {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for (aabb, gt) in children.iter().filter_map(|c| prims.get(c).ok()) {
            let (c, h) = (Vec3::from(aabb.center), Vec3::from(aabb.half_extents));
            for i in 0..8 {
                let corner = c + h * Vec3::new([-1., 1.][i & 1], [-1., 1.][(i >> 1) & 1], [-1., 1.][(i >> 2) & 1]);
                let w = gt.transform_point(corner);
                min = min.min(w);
                max = max.max(w);
            }
        }
        if min.x.is_finite() {
            // `try_`: en este mismo fotograma se pueden quitar muebles (`rooms::dress_rooms`). Pasa
            // al rehacer un edificio ya visto, que trae sus mallas medidas desde el principio.
            commands.entity(e).try_insert(WorldAabb { min: min.to_array(), max: max.to_array() });
        }
    }
    for (e, gt) in &points {
        commands.entity(e).try_insert(WorldPoint(gt.translation().to_array()));
    }
}
