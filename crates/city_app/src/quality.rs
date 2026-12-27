//! Calidad gráfica: Baja, Media o Alta. Se cambia en marcha desde los ajustes.
//!
//! Alta es la imagen completa. Las otras quitan efectos de la cámara y aligeran las sombras del
//! sol; los materiales y el paso diferido son los mismos en las tres. Los interruptores
//! `OC_REFLEJOS`, `OC_CONTACTO`, `OC_DESENFOQUE`, `OC_SSAO` y `OC_TAA` mandan sobre la calidad:
//! con `0` el efecto no se pone nunca. `OC_CALIDAD=baja|media|alta` la fija para comparar.
//!
//! La resolución interna no se toca: el paso final de Bevy 0.20 no amplía una imagen más pequeña
//! (`MainPassResolutionOverride` solo sirve con DLSS).

use crate::look;
use crate::player::MainCamera;
use bevy::anti_alias::{contrast_adaptive_sharpening::ContrastAdaptiveSharpening, fxaa::Fxaa, taa::TemporalAntiAliasing};
use bevy::core_pipeline::prepass::{MotionVectorPrepass, NormalPrepass};
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::pbr::{ContactShadows, ScreenSpaceAmbientOcclusion, ScreenSpaceReflections};
use bevy::post_process::motion_blur::MotionBlur;
use bevy::prelude::*;
use bevy::render::camera::{MipBias, TemporalJitter};
use bevy::render::{render_resource::PipelineCache, Render, RenderApp, RenderSystems};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    Low,
    Medium,
    #[default]
    High,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::Medium, Quality::High];

    /// Como se escribe en el archivo de ajustes y en `OC_CALIDAD`.
    pub fn key(self) -> &'static str {
        ["baja", "media", "alta"][self as usize]
    }

    pub fn from_key(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|q| q.key() == s)
    }

    pub fn label(self) -> &'static str {
        ["Baja", "Media", "Alta"][self as usize]
    }

    pub fn describe(self) -> &'static str {
        match self {
            Quality::Low => "La más fluida: sin reflejos ni efectos, y sombras sencillas.",
            Quality::Medium => "Sin reflejos ni desenfoque, y con sombras algo más cortas.",
            Quality::High => "La imagen completa. Pide una tarjeta gráfica potente.",
        }
    }
}

/// Qué lleva puesto la cámara y cómo son las sombras del sol.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Effects {
    reflections: bool,
    contact: bool,
    blur: bool,
    ssao: bool,
    taa: bool,
    /// Lado del mapa de sombras (px), tramos y alcance (m).
    shadow_map: usize,
    cascades: usize,
    shadow_m: f32,
}

impl Effects {
    /// `on`: si el interruptor de entorno deja poner el efecto.
    fn of(q: Quality, on: impl Fn(&str) -> bool) -> Self {
        let (high, not_low) = (q == Quality::High, q != Quality::Low);
        // Alta: lo que trae Bevy de serie.
        let (shadow_map, cascades, shadow_m) = match q {
            Quality::Low => (1024, 2, 60.0),
            Quality::Medium => (2048, 3, 100.0),
            Quality::High => (2048, 4, 150.0),
        };
        Self {
            reflections: high && on("OC_REFLEJOS"),
            contact: not_low && on("OC_CONTACTO"),
            blur: high && on("OC_DESENFOQUE"),
            ssao: not_low && on("OC_SSAO"),
            taa: not_low && on("OC_TAA"),
            shadow_map,
            cascades,
            shadow_m,
        }
    }
}

/// Pone y quita lo que toca. Vale para la cámara recién creada y para una en marcha.
fn dress(commands: &mut Commands, camera: Entity, fx: Effects) {
    let mut cam = commands.entity(camera);
    if fx.contact {
        cam.insert(look::contact_shadows());
    } else {
        cam.remove::<ContactShadows>();
    }
    if fx.reflections {
        cam.insert(look::reflections());
    } else {
        cam.remove::<ScreenSpaceReflections>();
    }
    if fx.blur {
        cam.insert(look::motion_blur());
    } else {
        cam.remove::<MotionBlur>();
    }
    if fx.ssao {
        cam.insert(look::ambient_occlusion());
    } else {
        cam.remove::<(ScreenSpaceAmbientOcclusion, NormalPrepass)>();
    }
    // Suavizado que promedia varios fotogramas: quita el parpadeo de rejas y ventanas lejanas y el
    // grano de los reflejos. El barato solo mira el fotograma actual.
    if fx.taa {
        cam.remove::<Fxaa>().insert((TemporalAntiAliasing::default(), ContrastAdaptiveSharpening { sharpening_strength: 0.35, ..default() }));
    } else {
        // Sin él, la cámara tampoco debe temblar ni afinar las texturas.
        cam.remove::<(TemporalAntiAliasing, TemporalJitter, MipBias, ContrastAdaptiveSharpening)>().insert(Fxaa::default());
    }
    if !fx.taa && !fx.blur {
        cam.remove::<MotionVectorPrepass>();
    }
}

/// Programas de dibujo que la gráfica tiene a medio preparar. Tras cambiar la calidad se rehacen
/// casi todos, y hasta que acaban faltan trozos de la imagen: el menú la tapa mientras tanto.
#[derive(Resource, Clone, Default)]
pub struct Preparing {
    pending: Arc<AtomicUsize>,
    /// Fotogramas seguidos sin nada pendiente desde el último cambio, y lo que se lleva esperando (s).
    calm: u32,
    waited: f32,
    busy: bool,
}

impl Preparing {
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Cuenta un fotograma. Hacen falta varios en calma: los programas nuevos se piden uno o dos
    /// fotogramas después del cambio. El tope evita quedarse tapado para siempre.
    fn tick(&mut self, dt: f32) {
        self.waited += dt;
        self.calm = if self.pending.load(Ordering::Relaxed) == 0 { self.calm + 1 } else { 0 };
        self.busy = self.calm < 10 && self.waited < 10.0;
    }

    fn restart(&mut self) {
        (self.calm, self.waited, self.busy) = (0, 0.0, true);
    }
}

fn watch(mut p: ResMut<Preparing>, time: Res<Time<Real>>) {
    if p.busy {
        p.tick(time.delta_secs());
    }
}

pub struct QualityPlugin;

impl Plugin for QualityPlugin {
    fn build(&self, app: &mut App) {
        let preparing = Preparing::default();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.insert_resource(preparing.clone()).add_systems(
                Render,
                (|cache: Res<PipelineCache>, p: Res<Preparing>| p.pending.store(cache.waiting_pipelines().count(), Ordering::Relaxed)).in_set(RenderSystems::Cleanup),
            );
        }
        app.insert_resource(preparing).add_systems(Update, (apply, watch).chain());
    }
}

/// Aplica la calidad de los ajustes al arrancar y cada vez que cambia.
fn apply(
    mut commands: Commands,
    settings: Res<crate::settings::Settings>,
    mut done: Local<Option<Quality>>,
    cam: Query<Entity, With<MainCamera>>,
    sun: Query<Entity, With<DirectionalLight>>,
    mut preparing: ResMut<Preparing>,
) {
    let q = settings.quality;
    let (Ok(cam), false) = (cam.single(), *done == Some(q)) else { return };
    let fx = Effects::of(q, look::on);
    dress(&mut commands, cam, fx);
    commands.insert_resource(DirectionalLightShadowMap { size: fx.shadow_map });
    for e in &sun {
        let cascades: CascadeShadowConfig = CascadeShadowConfigBuilder { num_cascades: fx.cascades, maximum_distance: fx.shadow_m, ..default() }.into();
        commands.entity(e).insert(cascades);
    }
    info!("calidad gráfica: {}", q.label());
    preparing.restart();
    *done = Some(q);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_stays_covered_until_everything_is_ready() {
        let mut p = Preparing::default();
        p.restart();
        p.pending.store(3, Ordering::Relaxed);
        (0..30).for_each(|_| p.tick(0.016));
        assert!(p.busy());
        p.pending.store(0, Ordering::Relaxed);
        (0..10).for_each(|_| p.tick(0.016));
        assert!(!p.busy());
        p.restart();
        p.pending.store(1, Ordering::Relaxed);
        p.tick(11.0);
        assert!(!p.busy(), "tope de espera");
    }

    #[test]
    fn high_is_the_full_image_and_low_has_no_effects() {
        let high = Effects::of(Quality::High, |_| true);
        assert!(high.reflections && high.contact && high.blur && high.ssao && high.taa);
        // Las sombras de Alta son las de serie de Bevy.
        assert_eq!(high.shadow_map, DirectionalLightShadowMap::default().size);
        let ours: CascadeShadowConfig = CascadeShadowConfigBuilder { num_cascades: high.cascades, maximum_distance: high.shadow_m, ..default() }.into();
        assert_eq!(ours.bounds, CascadeShadowConfig::default().bounds);
        let low = Effects::of(Quality::Low, |_| true);
        assert!(!(low.reflections || low.contact || low.blur || low.ssao || low.taa));
        assert!(low.shadow_map < high.shadow_map && low.cascades < high.cascades);
    }

    #[test]
    fn the_environment_switches_win() {
        let fx = Effects::of(Quality::High, |v| v != "OC_SSAO" && v != "OC_REFLEJOS");
        assert!(!fx.ssao && !fx.reflections && fx.contact && fx.taa);
    }

    /// Ida y vuelta en marcha: Baja no deja restos y Alta queda como al arrancar.
    #[test]
    fn switching_down_and_up_leaves_the_same_camera() {
        let mut world = World::new();
        let cam = world.spawn(Camera3d::default()).id();
        let parts = |w: &World| {
            let e = w.entity(cam);
            (
                [e.contains::<ScreenSpaceReflections>(), e.contains::<ScreenSpaceAmbientOcclusion>(), e.contains::<ContactShadows>(), e.contains::<MotionBlur>()],
                [e.contains::<TemporalAntiAliasing>(), e.contains::<TemporalJitter>(), e.contains::<MipBias>(), e.contains::<MotionVectorPrepass>()],
                [e.contains::<NormalPrepass>(), e.contains::<ContrastAdaptiveSharpening>(), e.contains::<Fxaa>()],
            )
        };
        let set = |w: &mut World, q| {
            dress(&mut w.commands(), cam, Effects::of(q, |_| true));
            w.flush();
        };
        set(&mut world, Quality::High);
        let first = parts(&world);
        assert_eq!(first, ([true; 4], [true; 4], [true, true, false]));
        set(&mut world, Quality::Low);
        assert_eq!(parts(&world), ([false; 4], [false; 4], [false, false, true]));
        set(&mut world, Quality::High);
        assert_eq!(parts(&world), first);
    }

    #[test]
    fn keys_go_both_ways() {
        for q in Quality::ALL {
            assert_eq!(Quality::from_key(q.key()), Some(q));
        }
        assert_eq!(Quality::from_key("ultra"), None);
    }
}
