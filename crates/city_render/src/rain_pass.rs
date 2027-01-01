//! La lluvia, otra vez, después del suavizado entre fotogramas. Ese paso mezcla cada imagen con las anteriores, y una
//! gota no está dos veces en el mismo sitio: la borraba, y en calidad alta parecía que no llovía.

use crate::weather::Rain;
use bevy::anti_alias::taa::temporal_anti_alias;
use bevy::core_pipeline::core_3d::Transparent3d;
use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::prelude::*;
use bevy::render::camera::{ExtractedCamera, TemporalJitter};
use bevy::render::render_phase::ViewSortedRenderPhases;
use bevy::render::render_resource::{RenderPassDescriptor, StoreOp};
use bevy::render::renderer::{RenderContext, ViewQuery};
use bevy::render::sync_world::MainEntity;
use bevy::render::view::{ExtractedView, ViewDepthStencilTexture, ViewTarget};
use bevy::render::{Extract, ExtractSchedule, RenderApp};

/// Las mallas de gotas y salpicaduras que se ven.
#[derive(Resource, Default)]
struct Drops(Vec<MainEntity>);

fn note_drops(mut drops: ResMut<Drops>, rain: Extract<Query<(Entity, &ViewVisibility), With<MeshMaterial3d<Rain>>>>) {
    drops.0.clear();
    drops.0.extend(rain.iter().filter(|(_, seen)| seen.get()).map(|(e, _)| MainEntity::from(e)));
}

fn draw_drops(world: &World, view: ViewQuery<(&ExtractedCamera, &ExtractedView, &ViewTarget, &ViewDepthStencilTexture), With<TemporalJitter>>, phases: Res<ViewSortedRenderPhases<Transparent3d>>, drops: Res<Drops>, mut ctx: RenderContext) {
    if drops.0.is_empty() {
        return;
    }
    let entity = view.entity();
    let (camera, extracted, target, depth) = view.into_inner();
    let Some(phase) = phases.get(&extracted.retained_view_entity) else { return };
    let mine: Vec<usize> = phase.items.keys().enumerate().filter(|(_, k)| drops.0.contains(&k.1)).map(|(i, _)| i).collect();
    if mine.is_empty() {
        return;
    }
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("lluvia"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some(viewport) = &camera.viewport {
        pass.set_camera_viewport(viewport);
    }
    for i in mine {
        if let Err(e) = phase.render_range(&mut pass, world, entity, i..=i) {
            error_once!("la lluvia no se dibuja: {e:?}");
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.init_resource::<Drops>().add_systems(ExtractSchedule, note_drops).add_systems(Core3d, draw_drops.in_set(Core3dSystems::EarlyPostProcess).after(temporal_anti_alias));
    }
}
