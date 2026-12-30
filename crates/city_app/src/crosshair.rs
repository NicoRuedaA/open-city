//! Mira CS:GO nativa de open-city.
//!
//! - Se dibuja con un solo `MaterialNode<ReticleMaterial>` (shader WESL SDF en
//!   `city_render::reticle`), sin CEF ni texturas.
//! - Solo se enseña apuntando (`Aiming.0`) y con arma en la mano; en cadera y en
//!   menú/pausa/cámara libre queda oculta.
//! - El hueco se abre con cada disparo (`ShotFired`) y con el movimiento (modo
//!   `Dynamic`), y se cierra rápido al soltar el gatillo.
//! - El hitmarker de cuatro trazos y su tick suenan/brillan en cualquier acierto
//!   confirmado (`BulletHit` o `Punched`), también disparando desde cadera.
//! - `O` cambia de color (8 de `ReticleColors`), `N` cambia de modo; se guardan en
//!   `ajustes.json` (`crosshair_color`, `crosshair_outline`, `crosshair_style`).

use avian3d::prelude::{LinearVelocity, SpatialQuery, SpatialQueryFilter};
use bevy::audio::{AudioPlayer, PlaybackSettings, Volume};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::time::Real;
use bevy::ui::UiSystems;
use bevy::ui_render::ui_material::MaterialNode;
use bevy::window::PrimaryWindow;
use city_crosshair::{
    CrosshairSpread, HitKind, HitMarker, HIT_SOUND_RATE_LIMIT_S, ReticleColors, ReticleFrame,
    ReticleSettings, ReticleState, ReticleStyle, resolve, spread_from_degrees, tick_samples,
};
use city_physics::character::{CharacterController, PlayerCharacter};
use city_render::reticle::{ReticleMaterial, ReticleUniform};

use crate::fists::Punched;
use crate::hud::{is_paused, not_paused};
use crate::menu::Menu;
use crate::pedestrian::Pedestrian;
use crate::player::{CameraMode, MainCamera, Notice};
use crate::rocketbox::RocketboxPed;
use crate::savegame::LoadGameRequest;
use crate::settings::Settings;
use crate::shop::Counter;
use crate::sound::{MuffledClip, OneShotBaseSpeed, SoundBank, SynthClip};
use crate::tourist::Tourist;
use crate::weapon::{Aiming, BulletHit, GripState, ShotFired, WeaponKind};

/// Ganancia del tick de acierto sobre el volumen general (0..1).
pub(crate) const HIT_TICK_GAIN: f32 = 0.55;
/// Sin `SoundBank` (pruebas) el tick suena a este volumen.
pub(crate) const HIT_TICK_DEFAULT_GAIN: f32 = 0.4;
/// Ventana (s) tras un disparo propio en la que un `BulletHit` cuenta como acierto suyo.
const HIT_ATTRIBUTION_S: f64 = 0.35;
/// Alcance (m) en el que un peatón bajo la línea de puntería tiñe la mira de enemigo.
pub(crate) const ENEMY_IN_RANGE_M: f32 = 60.0;

/// Nodo único de la mira en la UI.
#[derive(Component)]
pub struct CrosshairNode;

/// Estado de la mira entre fotogramas (apertura, hitmarker y último fotograma resuelto).
#[derive(Resource)]
pub struct CrosshairState {
    pub spread: CrosshairSpread,
    pub hit: HitMarker,
    pub last_shot_at: f64,
    pub last_frame: ReticleFrame,
    pub style: ReticleStyle,
}

impl Default for CrosshairState {
    fn default() -> Self {
        Self {
            spread: CrosshairSpread::default(),
            hit: HitMarker::default(),
            last_shot_at: f64::NEG_INFINITY,
            last_frame: ReticleFrame::default(),
            style: ReticleStyle::csgo(),
        }
    }
}

/// Clips sintetizados del tick (uno por tipo de acierto) y su límite de frecuencia.
#[derive(Resource)]
pub struct CrosshairHitAudio {
    clips: [Option<Handle<SynthClip>>; 3],
    muffled: [Option<Handle<MuffledClip>>; 3],
    last_tick_at: f64,
}

impl Default for CrosshairHitAudio {
    fn default() -> Self {
        Self {
            clips: [None, None, None],
            muffled: [None, None, None],
            last_tick_at: f64::NEG_INFINITY,
        }
    }
}

/// Volumen del tick de acierto según `SoundBank` (respeta M, +/- y `OC_SOUND=0`).
pub(crate) fn hit_tick_gain(bank: Option<&SoundBank>) -> f32 {
    bank.map_or(HIT_TICK_DEFAULT_GAIN, |b| {
        let (master, muted) = b.volume();
        if muted || !b.is_enabled() {
            0.0
        } else {
            master * HIT_TICK_GAIN
        }
    })
}

/// Capturas limpias (`OC_HIDE_HUD=1`): la mira también se esconde.
fn hide_hud() -> bool {
    static HIDE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HIDE.get_or_init(|| std::env::var_os("OC_HIDE_HUD").is_some())
}

/// Cadencia (s entre disparos) de cada arma, para escalar la apertura del disparo.
fn shot_interval_s(kind: WeaponKind) -> f32 {
    match kind {
        WeaponKind::Launcher => 0.8,
        WeaponKind::Rifle => 0.14,
        WeaponKind::Pistol => 0.32,
        WeaponKind::Sniper => 1.1,
    }
}

/// Dispersión base del arma (grados) antes del retroceso acumulado.
fn base_spread_deg(kind: WeaponKind) -> f32 {
    match kind {
        WeaponKind::Sniper => 0.04,
        _ => 0.0,
    }
}

fn ensure_message<T: Message>(app: &mut App) {
    if !app.world().contains_resource::<Messages<T>>() {
        app.add_message::<T>();
    }
}

pub struct CrosshairPlugin;

impl Plugin for CrosshairPlugin {
    fn build(&self, app: &mut App) {
        ensure_message::<ShotFired>(app);
        ensure_message::<BulletHit>(app);
        ensure_message::<Punched>(app);
        ensure_message::<Notice>(app);
        ensure_message::<LoadGameRequest>(app);
        app.init_resource::<CrosshairState>()
            .init_resource::<CrosshairHitAudio>()
            .add_systems(Startup, spawn_crosshair)
            .add_systems(Update, cycle_crosshair_options.run_if(not_paused))
            .add_systems(PostUpdate, update_crosshair.before(UiSystems::Layout));
    }
}

/// Crea el nodo de UI (centrado en pantalla, por encima del HUD) con su material.
fn spawn_crosshair(mut commands: Commands, mut materials: Option<ResMut<Assets<ReticleMaterial>>>) {
    let handle = materials
        .as_deref_mut()
        .map(|m| m.add(ReticleMaterial { params: ReticleUniform::default() }))
        .unwrap_or_default();
    let side = 42.0;
    commands.spawn((
        Name::new("mira"),
        CrosshairNode,
        MaterialNode(handle),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            width: Val::Px(side),
            height: Val::Px(side),
            margin: UiRect { left: Val::Px(-side * 0.5), top: Val::Px(-side * 0.5), ..default() },
            ..default()
        },
        GlobalZIndex(100),
        ZIndex(100),
        Visibility::Hidden,
    ));
}

/// `O` recorre la paleta de colores y `N` los modos de apertura, con aviso en pantalla.
fn cycle_crosshair_options(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    settings: Option<ResMut<Settings>>,
    mut notice: MessageWriter<Notice>,
) {
    let (Some(keys), Some(mut settings)) = (keys, settings) else { return };
    if keys.just_pressed(KeyCode::KeyO) {
        settings.crosshair_color = ReticleColors::next_index(settings.crosshair_color);
        notice.write(Notice(format!(
            "Color de mira: {} (O)",
            ReticleColors::name(settings.crosshair_color)
        )));
    }
    if keys.just_pressed(KeyCode::KeyN) {
        settings.crosshair_style = settings.crosshair_style.next();
        notice.write(Notice(format!(
            "Mira: {} (N)",
            settings.crosshair_style.label()
        )));
    }
}

#[allow(clippy::too_many_arguments)]
fn trigger_hit(
    kind: HitKind,
    now: f64,
    state: &mut CrosshairState,
    audio: &mut CrosshairHitAudio,
    clips: Option<&mut Assets<SynthClip>>,
    muffled_clips: Option<&mut Assets<MuffledClip>>,
    bank: Option<&SoundBank>,
    commands: &mut Commands,
) {
    state.hit.trigger(kind);
    if now - audio.last_tick_at < f64::from(HIT_SOUND_RATE_LIMIT_S) {
        return;
    }
    let gain = hit_tick_gain(bank);
    if gain <= 0.001 {
        return;
    }
    let idx = kind.index();
    let pitch = bank.map_or(1.0, |b| b.feel_pitch());
    let cutoff = bank.map(|b| b.cutoff_handle());
    let volume = Volume::Linear(gain.clamp(0.0, 1.0));
    // Con SoundBank: filtro de conmoción en vivo y tono global de Feel (hitstop/cámara lenta).
    if let (Some(cutoff), Some(muffled)) = (cutoff, muffled_clips) {
        let handle = match &audio.muffled[idx] {
            Some(h) => h.clone(),
            None => {
                let h = muffled.add(MuffledClip { samples: tick_samples(kind).into(), cutoff_bits: cutoff });
                audio.muffled[idx] = Some(h.clone());
                h
            }
        };
        audio.last_tick_at = now;
        commands.spawn((
            Name::new("mira: tick de acierto"),
            AudioPlayer(handle),
            PlaybackSettings::DESPAWN.with_volume(volume).with_speed(pitch),
            OneShotBaseSpeed(1.0),
        ));
        return;
    }
    let Some(clips) = clips else { return };
    let handle = match &audio.clips[idx] {
        Some(h) => h.clone(),
        None => {
            let h = clips.add(SynthClip { samples: tick_samples(kind).into() });
            audio.clips[idx] = Some(h.clone());
            h
        }
    };
    audio.last_tick_at = now;
    commands.spawn((
        Name::new("mira: tick de acierto"),
        AudioPlayer(handle),
        PlaybackSettings::DESPAWN.with_volume(volume).with_speed(pitch),
        OneShotBaseSpeed(1.0),
    ));
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_rgba(c: [f32; 4]) -> Vec4 {
    Vec4::new(srgb_to_linear(c[0]), srgb_to_linear(c[1]), srgb_to_linear(c[2]), c[3])
}

/// Vuelca el fotograma resuelto al uniforme del shader (colores sRGB -> lineal).
fn reticle_uniform(frame: &ReticleFrame) -> ReticleUniform {
    ReticleUniform {
        geometry: Vec4::new(
            frame.shape.glyph_index() as f32,
            frame.gap,
            frame.arm_length,
            frame.thickness,
        ),
        geometry2: Vec4::new(frame.dot_radius, frame.radius, frame.star_points as f32, frame.star_inner),
        metrics: Vec4::new(
            frame.outline_width,
            frame.extent,
            frame.base_alpha,
            1.0 / frame.scale.max(0.01),
        ),
        fill: linear_rgba(frame.fill),
        outline_color: linear_rgba(frame.outline),
        hit_a: Vec4::new(frame.hit_marker, frame.hit_inner, frame.hit_length, frame.hit_thickness),
        hit_b: Vec4::new(frame.hit_kick, 0.0, 0.0, 0.0),
        hit_color: linear_rgba(frame.hit_color),
    }
}

/// Recursos y consultas del mundo que lee la mira cada fotograma.
#[derive(SystemParam)]
struct CrosshairEnv<'w, 's> {
    real: Res<'w, Time<Real>>,
    settings: Option<Res<'w, Settings>>,
    aiming: Option<Res<'w, Aiming>>,
    grip: Option<Res<'w, GripState>>,
    scope: Option<Res<'w, crate::scope::ScopeView>>,
    menu: Option<Res<'w, Menu>>,
    paused: Option<Res<'w, crate::hud::Paused>>,
    camera_mode: Option<Res<'w, CameraMode>>,
    tourist: Option<Res<'w, Tourist>>,
    counter: Option<Res<'w, Counter>>,
    players: Query<'w, 's, (Entity, Option<&'static LinearVelocity>, Option<&'static CharacterController>), With<PlayerCharacter>>,
    people: Query<'w, 's, (&'static Transform, Option<&'static Pedestrian>), Or<(With<Pedestrian>, With<RocketboxPed>)>>,
    cam: Query<'w, 's, &'static Transform, With<MainCamera>>,
    spatial: Option<SpatialQuery<'w, 's>>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
}

/// Mensajes que escucha la mira.
#[derive(SystemParam)]
struct CrosshairEvents<'w, 's> {
    shots: MessageReader<'w, 's, ShotFired>,
    bullets: MessageReader<'w, 's, BulletHit>,
    punches: MessageReader<'w, 's, Punched>,
    loads: MessageReader<'w, 's, LoadGameRequest>,
}

/// Sonido y nodo/material que actualiza la mira.
#[derive(SystemParam)]
struct CrosshairOut<'w, 's> {
    clips: Option<ResMut<'w, Assets<SynthClip>>>,
    muffled_clips: Option<ResMut<'w, Assets<MuffledClip>>>,
    bank: Option<Res<'w, SoundBank>>,
    nodes: Query<'w, 's, (&'static mut Visibility, &'static mut Node, &'static mut MaterialNode<ReticleMaterial>), With<CrosshairNode>>,
    materials: Option<ResMut<'w, Assets<ReticleMaterial>>>,
}

fn update_crosshair(
    mut commands: Commands,
    env: CrosshairEnv,
    events: CrosshairEvents,
    out: CrosshairOut,
    mut state: ResMut<CrosshairState>,
    mut audio: ResMut<CrosshairHitAudio>,
) {
    let CrosshairEnv {
        real,
        settings,
        aiming,
        grip,
        scope,
        menu,
        paused,
        camera_mode,
        tourist,
        counter,
        players,
        people,
        cam,
        spatial,
        windows,
    } = env;
    let CrosshairEvents { mut shots, mut bullets, mut punches, mut loads } = events;
    let CrosshairOut { mut clips, mut muffled_clips, bank, mut nodes, mut materials } = out;
    let now = real.elapsed_secs_f64();
    let dt = real.delta_secs().clamp(0.0, 0.05);
    for _ in loads.read() {
        state.spread.reset();
        state.hit.clear();
        state.last_shot_at = f64::NEG_INFINITY;
        audio.last_tick_at = f64::NEG_INFINITY;
    }

    // Tapada por pausa/menú, captura limpia o una cámara que no es la del jugador.
    let suppressed = is_paused(&paused)
        || menu.as_ref().is_some_and(|m| m.is_open())
        || hide_hud()
        || camera_mode
            .as_ref()
            .is_some_and(|m| matches!(**m, CameraMode::Fly | CameraMode::Minigame));
    let combat_off = tourist.is_some();

    state.spread.step(dt);
    state.hit.step(dt);

    for s in shots.read() {
        if s.from.is_some() || combat_off {
            continue;
        }
        state.last_shot_at = now;
        state.spread.on_shot(shot_interval_s(s.kind));
    }

    if suppressed {
        // No dejar mensajes viejos para el primer fotograma tras reanudar.
        for _ in bullets.read() {}
        for _ in punches.read() {}
    } else {
        for b in bullets.read() {
            if combat_off || now - state.last_shot_at > HIT_ATTRIBUTION_S {
                continue;
            }
            // Solo personas: paredes, fachadas, coches y escombros no confirman acierto.
            let Some(target) = b.target else { continue };
            if !people.contains(target) {
                continue;
            }
            let kind = if b.zone > 2.0 { HitKind::Headshot } else { HitKind::Normal };
            trigger_hit(
                kind,
                now,
                &mut state,
                &mut audio,
                clips.as_deref_mut(),
                muffled_clips.as_deref_mut(),
                bank.as_deref(),
                &mut commands,
            );
        }
        for p in punches.read() {
            if combat_off {
                continue;
            }
            let kind = if p.floored { HitKind::Heavy } else { HitKind::Normal };
            trigger_hit(
                kind,
                now,
                &mut state,
                &mut audio,
                clips.as_deref_mut(),
                muffled_clips.as_deref_mut(),
                bank.as_deref(),
                &mut commands,
            );
        }
    }

    let (player_entity, speed, airborne) = players.single().ok().map_or((None, 0.0, false), |(e, vel, ctrl)| {
        let s = vel.map_or(0.0, |v| v.0.x.hypot(v.0.z));
        let air = ctrl.is_some_and(|c| c.is_airborne().ok() == Some(true));
        (Some(e), s, air)
    });

    // Colores de objetivo: algo con lo que interactuar (E) o una
    // persona bajo la línea de puntería. Sin bloqueo automático: `locked` queda para
    // cuando el juego tenga fijado de objetivos.
    let interactable = counter.as_ref().is_some_and(|c| c.takes_e());
    let mut enemy_in_range = false;
    if !suppressed && let Ok(camera) = cam.single() {
        let from = camera.translation;
        let dir = camera.forward().as_vec3().normalize_or_zero();
        if dir.length_squared() > 0.5 {
            let reach = ENEMY_IN_RANGE_M;
            // El muro más cercano tapa a quien esté detrás (si hay física en el mundo).
            let wall = match (spatial.as_ref(), player_entity) {
                (Some(spatial), Some(pe)) => Dir3::new(dir)
                    .ok()
                    .and_then(|d| spatial.cast_ray(from, d, reach, true, &SpatialQueryFilter::from_excluded_entities([pe])))
                    .map_or(reach, |h| h.distance.min(reach)),
                _ => reach,
            };
            if wall > 0.5 {
                let to = from + dir * wall;
                enemy_in_range = people.iter().any(|(t, ped)| {
                    if ped.is_some_and(|p| !p.placed) {
                        return false;
                    }
                    let (feet, head) = crate::people::body(t, ped.is_none());
                    crate::people::hits_body(from, to, (feet, head), crate::people::BODY_RADIUS_M).is_some()
                });
            }
        }
    }

    let reticle_settings = settings.as_ref().map_or_else(ReticleSettings::default, |s| ReticleSettings {
        behaviour: s.crosshair_style,
        outline: s.crosshair_outline,
        fill_color: Some(ReticleColors::from_index(s.crosshair_color)),
    });
    let (width, height) = windows
        .single()
        .ok()
        .map_or((1920.0, 1080.0), |w| (w.width().max(1.0), w.height().max(1.0)));
    let hit_strength = if suppressed { 0.0 } else { state.hit.strength() };
    let base_spread_px = grip.as_ref().map_or(0.0, |g| spread_from_degrees(base_spread_deg(g.kind), width, height, 75.0));
    let reticle_state = ReticleState {
        armed: grip.as_ref().is_none_or(|g| !g.unarmed),
        aiming: aiming.as_ref().is_some_and(|a| a.0),
        suppressed,
        scoped: scope.as_ref().is_some_and(|s| s.active || s.frame.active),
        interactable,
        enemy_in_range,
        locked: false,
        fire_bloom_px: state.spread.bloom_px + base_spread_px,
        movement_speed_ms: speed,
        airborne,
        hit_marker: hit_strength,
        hit_kind: state.hit.active_kind(),
    };
    let frame = resolve(&reticle_state, &state.style, &reticle_settings, width, height, 75.0);
    state.last_frame = frame;

    let show = frame.shown() && !suppressed;
    let uniform = reticle_uniform(&frame);
    let half_px = (frame.extent * frame.scale).max(1.0);
    let side = half_px * 2.0;
    for (mut vis, mut node, mat_node) in &mut nodes {
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        let side_val = Val::Px(side);
        if node.width != side_val {
            node.width = side_val;
            node.height = side_val;
        }
        let neg = Val::Px(-half_px);
        if node.margin.left != neg {
            node.margin.left = neg;
            node.margin.top = neg;
        }
        if let Some(materials) = materials.as_deref_mut()
            && let Some(mut mat) = materials.get_mut(&mat_node.0)
            && mat.params != uniform
        {
            mat.params = uniform;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_crosshair::ReticleBehaviour;
    use std::time::Duration;

    fn app_with_crosshair() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, CrosshairPlugin));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)));
        app.insert_resource(Aiming(false));
        app
    }

    fn node_visibility(app: &mut App) -> Visibility {
        let mut q = app.world_mut().query_filtered::<&Visibility, With<CrosshairNode>>();
        *q.single(app.world()).unwrap()
    }

    fn spawn_person(app: &mut App) -> Entity {
        use crate::pedestrian::{Pedestrian, Task};
        let mut ped = Pedestrian::new(1, Task::Leave { sent: true }, 0.0);
        ped.pending = false;
        ped.placed = false;
        app.world_mut().spawn((ped, Transform::default())).id()
    }

    fn fire_bullet_at(app: &mut App, target: Option<Entity>, zone: f32) {
        app.world_mut().resource_mut::<Messages<ShotFired>>().write(ShotFired {
            kind: WeaponKind::Pistol,
            from: None,
        });
        app.world_mut().resource_mut::<Messages<BulletHit>>().write(BulletHit {
            pos: Vec3::ZERO,
            dir: Vec3::NEG_Z,
            target,
            damage: 25.0,
            zone,
        });
    }

    #[test]
    fn hidden_on_hip_shown_on_ads_and_hidden_when_paused() {
        let mut app = app_with_crosshair();
        app.update();
        {
            let state = app.world().resource::<CrosshairState>();
            assert!(!state.last_frame.visible, "en cadera no se ve");
            assert_eq!(node_visibility(&mut app), Visibility::Hidden);
        }
        app.world_mut().resource_mut::<Aiming>().0 = true;
        app.update();
        {
            let state = app.world().resource::<CrosshairState>();
            assert!(state.last_frame.visible, "apuntando se ve");
            assert_eq!(state.last_frame.base_alpha, 1.0);
            assert!((state.last_frame.gap - ReticleStyle::csgo().gap).abs() < 1e-4);
            assert_eq!(node_visibility(&mut app), Visibility::Inherited);
        }
        app.insert_resource(crate::hud::Paused { active: true });
        app.update();
        {
            let state = app.world().resource::<CrosshairState>();
            assert!(!state.last_frame.visible, "pausa tapa la mira");
            assert_eq!(node_visibility(&mut app), Visibility::Hidden);
        }
    }

    #[test]
    fn shot_opens_gap_and_release_recovers() {
        let mut app = app_with_crosshair();
        app.world_mut().resource_mut::<Aiming>().0 = true;
        app.update();
        let base = ReticleStyle::csgo().gap;

        app.world_mut().resource_mut::<Messages<ShotFired>>().write(ShotFired {
            kind: WeaponKind::Rifle,
            from: None,
        });
        app.update();
        let open_gap = app.world().resource::<CrosshairState>().last_frame.gap;
        assert!(open_gap > base + 2.5, "el disparo abre la mira ({open_gap:.2})");
        assert!(app.world().resource::<CrosshairState>().spread.bloom_px > 2.5);

        for _ in 0..70 {
            app.update();
        }
        let state = app.world().resource::<CrosshairState>();
        assert_eq!(state.spread.bloom_px, 0.0, "al soltar vuelve a la base");
        assert!((state.last_frame.gap - base).abs() < 1e-4);
    }

    #[test]
    fn hit_marker_shows_on_hip_without_crosshair_and_fades() {
        let mut app = app_with_crosshair();
        let person = spawn_person(&mut app);
        app.update();
        fire_bullet_at(&mut app, Some(person), 4.0);
        app.update();
        {
            let state = app.world().resource::<CrosshairState>();
            assert_eq!(state.hit.active_kind(), HitKind::Headshot);
            assert!(state.last_frame.hit_marker > 0.8);
            assert!(!state.last_frame.visible, "en cadera la cruz no se ve");
            assert_eq!(state.last_frame.base_alpha, 0.0);
            assert!(state.last_frame.shown(), "pero el hitmarker sí se dibuja");
            assert_eq!(node_visibility(&mut app), Visibility::Inherited);
        }
        for _ in 0..20 {
            app.update();
        }
        let state = app.world().resource::<CrosshairState>();
        assert_eq!(state.hit.strength(), 0.0, "el hitmarker se apaga");
        assert_eq!(node_visibility(&mut app), Visibility::Hidden);
    }

    #[test]
    fn wall_or_prop_hits_do_not_confirm_a_hit() {
        let mut app = app_with_crosshair();
        let wall = app.world_mut().spawn_empty().id();
        app.update();
        fire_bullet_at(&mut app, Some(wall), 1.0);
        app.update();
        {
            let state = app.world().resource::<CrosshairState>();
            assert_eq!(state.hit.strength(), 0.0, "disparar a una pared no da hitmarker");
            assert_eq!(state.last_frame.hit_marker, 0.0);
            assert_eq!(node_visibility(&mut app), Visibility::Hidden);
        }
        // Un impacto en el suelo (sin objetivo) tampoco.
        fire_bullet_at(&mut app, None, 1.0);
        app.update();
        assert_eq!(app.world().resource::<CrosshairState>().hit.strength(), 0.0);
        // Y un acierto de verdad en el mismo fotograma sí.
        let person = spawn_person(&mut app);
        fire_bullet_at(&mut app, Some(person), 1.0);
        app.update();
        let state = app.world().resource::<CrosshairState>();
        assert_eq!(state.hit.active_kind(), HitKind::Normal);
        assert!(state.last_frame.hit_marker > 0.8);
    }

    #[test]
    fn punch_triggers_heavy_or_normal_hit() {
        let mut app = app_with_crosshair();
        app.update();
        app.world_mut().resource_mut::<Messages<Punched>>().write(Punched {
            who: Entity::PLACEHOLDER,
            floored: true,
        });
        app.update();
        {
            let state = app.world().resource::<CrosshairState>();
            assert_eq!(state.hit.active_kind(), HitKind::Heavy);
            assert!(state.last_frame.hit_marker > 0.8);
            assert_eq!(node_visibility(&mut app), Visibility::Inherited);
        }
    }

    #[test]
    fn hit_tick_gain_respects_mute_and_volume() {
        let mut app = app_with_crosshair();
        app.insert_resource(SoundBank::silent());
        app.world_mut().resource_mut::<SoundBank>().set_volume(0.4, false);
        assert!(
            (hit_tick_gain(Some(app.world().resource::<SoundBank>())) - 0.4 * HIT_TICK_GAIN).abs()
                < 1e-5
        );
        app.world_mut().resource_mut::<SoundBank>().set_volume(0.4, true);
        assert_eq!(hit_tick_gain(Some(app.world().resource::<SoundBank>())), 0.0);
        assert_eq!(hit_tick_gain(None), HIT_TICK_DEFAULT_GAIN);
    }

    #[test]
    fn hotkeys_cycle_colour_and_behaviour_and_update_settings() {
        let mut app = app_with_crosshair();
        app.insert_resource(Settings::default());
        app.insert_resource(ButtonInput::<KeyCode>::default());
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyO);
        app.update();
        assert_eq!(app.world().resource::<Settings>().crosshair_color, 1);
        assert_eq!(app.world().resource::<Settings>().crosshair_style, ReticleBehaviour::Dynamic);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::KeyO);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyN);
        app.update();
        assert_eq!(
            app.world().resource::<Settings>().crosshair_style,
            ReticleBehaviour::ClassicStatic
        );
    }

    #[test]
    fn target_colours_for_interactable_and_enemy_in_range() {
        use crate::pedestrian::{Pedestrian, Task};
        let mut app = app_with_crosshair();
        app.world_mut().resource_mut::<Aiming>().0 = true;
        app.insert_resource(crate::shop::Counter::default());
        app.update();
        let style = ReticleStyle::csgo();
        assert_eq!(app.world().resource::<CrosshairState>().last_frame.fill, style.fill_color);

        // Algo con lo que interactuar (E): puerta, tienda, encargo o minijuego.
        app.world_mut().resource_mut::<crate::shop::Counter>().door = true;
        app.update();
        assert_eq!(app.world().resource::<CrosshairState>().last_frame.fill, style.interactable_color);
        app.world_mut().resource_mut::<crate::shop::Counter>().door = false;

        // Una persona delante de la cámara: color de enemigo en rango.
        let mut ped = Pedestrian::new(9, Task::Leave { sent: true }, 0.0);
        ped.pending = false;
        ped.placed = true;
        let person = app
            .world_mut()
            .spawn((ped, Transform::from_xyz(0.0, 1.6, -10.0)))
            .id();
        app.world_mut()
            .spawn((MainCamera { yaw: 0.0, pitch: 0.0 }, Transform::from_xyz(0.0, 1.6, 0.0)));
        app.update();
        assert_eq!(app.world().resource::<CrosshairState>().last_frame.fill, style.enemy_color);

        // Apartada del punto de mira: vuelve el color normal.
        app.world_mut().get_mut::<Transform>(person).unwrap().translation.x = 8.0;
        app.update();
        assert_eq!(app.world().resource::<CrosshairState>().last_frame.fill, style.fill_color);

        // Un peatón sin colocar (aún en el origen) no tiñe la mira.
        app.world_mut().get_mut::<Transform>(person).unwrap().translation = Vec3::new(0.0, 1.6, -10.0);
        app.world_mut().get_mut::<Pedestrian>(person).unwrap().placed = false;
        app.update();
        assert_eq!(app.world().resource::<CrosshairState>().last_frame.fill, style.fill_color);
    }

    #[test]
    fn settings_colour_changes_resolved_frame() {
        let mut app = app_with_crosshair();
        let settings = Settings { crosshair_color: 2, crosshair_outline: false, ..default() };
        app.insert_resource(settings);
        app.world_mut().resource_mut::<Aiming>().0 = true;
        app.update();
        let state = app.world().resource::<CrosshairState>();
        assert_eq!(state.last_frame.fill, ReticleColors::rgba(2));
        assert_eq!(state.last_frame.outline_width, 0.0);
    }

    #[test]
    fn scope_hides_the_crosshair() {
        let mut app = app_with_crosshair();
        app.world_mut().resource_mut::<Aiming>().0 = true;
        app.insert_resource(crate::scope::ScopeView::default());
        app.update();
        assert!(app.world().resource::<CrosshairState>().last_frame.visible);
        // Apuntando por el visor (activo o aún cerrando) la mira CS no se dibuja.
        for (active, frame_active) in [(true, false), (false, true)] {
            let mut scope = *app.world().resource::<crate::scope::ScopeView>();
            scope.active = active;
            scope.frame.active = frame_active;
            app.insert_resource(scope);
            app.update();
            let state = app.world().resource::<CrosshairState>();
            assert!(!state.last_frame.visible, "el visor tapa la mira CS");
            assert_eq!(node_visibility(&mut app), Visibility::Hidden);
        }
        // Al cerrar del todo y sin mirar vuelve la mira.
        app.insert_resource(crate::scope::ScopeView::default());
        app.update();
        assert!(app.world().resource::<CrosshairState>().last_frame.visible);
    }

    #[test]
    fn sniper_has_a_small_base_spread_and_slow_interval() {
        assert_eq!(shot_interval_s(WeaponKind::Sniper), 1.1);
        assert_eq!(base_spread_deg(WeaponKind::Sniper), 0.04);
        assert_eq!(base_spread_deg(WeaponKind::Rifle), 0.0);
        let mut app = app_with_crosshair();
        let mut grip = GripState::default();
        grip.kind = WeaponKind::Sniper;
        app.insert_resource(grip);
        app.world_mut().resource_mut::<Aiming>().0 = true;
        app.update();
        let base_gap = ReticleStyle::csgo().gap;
        assert!(
            app.world().resource::<CrosshairState>().last_frame.gap > base_gap,
            "la dispersión base abre un poco"
        );
        // Disparar el francotirador no abre como una ráfaga de rifle.
        app.world_mut().resource_mut::<Messages<ShotFired>>().write(ShotFired { kind: WeaponKind::Sniper, from: None });
        app.update();
        assert!(
            app.world().resource::<CrosshairState>().last_frame.gap
                < base_gap + city_crosshair::MAX_SPREAD_GAP
        );
    }
}
