//! Game feel unificado sobre el núcleo puro `city_feel`:
//! trauma de cámara al cuadrado, hitstop, cámara lenta con warpeo de tono, muelles de FOV y
//! retroceso, post-FX (desenfoque radial, aberración cromática, viñeta, destello y daño
//! direccional), conmoción auditiva (paso bajo), haptics de mando y ondas de choque.
//!
//! Convive con el resto del juego:
//! - `K` (y los ajustes de sacudida, `OC_SACUDIDA=0`) siguen apagando la sacudida vía
//!   [`crate::shake::CameraShake::enabled`]. `OC_FEEL=0` apaga todo el paquete.
//! - Cámara lenta del coche (`C`), pausa (`Esc`) y las pruebas `OC_PRUEBA` que tocan el reloj
//!   no se pisan: la escala de Feel entra como factor multiplicativo.
//! - En partida normal: `J` recorre presets de prueba (con aviso en pantalla) y `U` suelta una
//!   onda de choque física desde delante del jugador.
//! - `OC_REDUCE_FLASHES=1` reduce los destellos de pantalla (accesibilidad).

use std::collections::HashMap;
use std::time::Duration;

use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemParam;
use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::time::{Fixed, Real, Virtual};
use car_effects::sound::Bump;
use city_feel::{
    CameraBasis, FeedbackCue, FeelCurveKind, FeelFeedback, FeelFeedbackKind, FeelRuntime,
    FeelStepOutput, HapticCue, PRESET_NAMES, ShockCandidate, probe_height_offsets,
    speed_rumble_envelope,
};
use city_physics::vehicle::{Vehicle, VehicleSpec};
use city_render::feel_postfx::FeelPostFx;
use city_stream::RubbleHit;

use crate::boost::SlowMotion;
use crate::fists::Punched;
use crate::people::PlayerHurt;
use crate::player::{Driving, MainCamera, Notice};
use crate::quality::Quality;
use crate::savegame::LoadGameRequest;
use crate::shake::CameraShake;
use crate::weapon::{BulletHit, Explosion, ShotFired, WeaponKind};

/// Recurso Bevy que envuelve el motor puro [`FeelRuntime`] y la última salida calculada.
#[derive(Resource)]
pub struct Feel {
    pub runtime: FeelRuntime,
    pub last: FeelStepOutput,
    pub enabled: bool,
}

impl Default for Feel {
    fn default() -> Self {
        let mut runtime = FeelRuntime::new();
        let reduce_flashes = std::env::var("OC_REDUCE_FLASHES").is_ok_and(|v| v == "1");
        runtime.configure_comfort(1.0, reduce_flashes);
        runtime.configure_haptics(
            std::env::var("OC_FEEL_HAPTICS").map_or(true, |v| v != "0"),
            1.0,
        );
        Self {
            runtime,
            last: FeelStepOutput::default(),
            enabled: std::env::var("OC_FEEL").map_or(true, |v| v != "0"),
        }
    }
}

/// Otros sistemas pueden pedir un preset por nombre sin acoplarse al tipo `Feel`.
#[derive(Message, Clone, Debug)]
pub struct TriggerFeelPreset {
    pub name: String,
    pub pos: Option<Vec3>,
    pub intensity: f32,
}

/// Cue compuesto directo (varios feedbacks en un solo mensaje).
#[derive(Message, Clone, Debug)]
pub struct TriggerFeelCue {
    pub cue: FeedbackCue,
}

/// Dispersión de tiro por retroceso acumulado (`OC_FEEL_BLOOM=0` la apaga).
#[derive(Resource, Clone, Copy, Debug)]
pub struct FeelBloom {
    pub enabled: bool,
    pub deg: f32,
}

impl Default for FeelBloom {
    fn default() -> Self {
        Self {
            enabled: std::env::var("OC_FEEL_BLOOM").map_or(true, |v| v != "0"),
            deg: 0.0,
        }
    }
}

/// Viñeta de agacharse (0 a 1): `sync_stance_vignette` la escribe desde el peso de
/// `player::Crouching` (`weight * CROUCH_VIGNETTE`).
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct StanceVignette(pub f32);

/// Fuerza sutil de la viñeta de agacharse (~8 % de oscurecimiento en esquinas).
pub const CROUCH_VIGNETTE: f32 = 0.08;

/// Fuerza sutil de la viñeta al apuntar (ADS), anulada mientras la mira está activa.
pub const ADS_VIGNETTE_STRENGTH: f32 = 0.14;

/// Gira `dir` un ángulo uniforme en disco dentro de un cono de semiángulo `deg` (determinista por `seed`).
pub fn apply_bloom(dir: Vec3, deg: f32, seed: u64) -> Vec3 {
    let base = dir.normalize_or_zero();
    if base.length_squared() < 0.5 || deg <= 1e-4 {
        return dir;
    }
    let h1 = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .rotate_left(27)
        .wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let h2 = h1.wrapping_mul(0x94D0_49BB_1331_11EB).rotate_left(13) ^ 0xD6E8_FEB8_6659_FD93;
    let u = ((h1 >> 40) as f32) / (1u32 << 24) as f32;
    let v = ((h2 >> 40) as f32) / (1u32 << 24) as f32;
    let r = deg.to_radians() * u.clamp(0.0, 1.0).sqrt();
    let phi = v.clamp(0.0, 1.0) * std::f32::consts::TAU;
    let up = if base.y.abs() < 0.95 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let t1 = base.cross(up).normalize_or_zero();
    let t2 = base.cross(t1).normalize_or_zero();
    let offset = (t1 * phi.cos() + t2 * phi.sin()) * r.tan();
    (base + offset).normalize_or_zero()
}

pub struct FeelPlugin;

impl Plugin for FeelPlugin {
    fn build(&self, app: &mut App) {
        ensure_message::<ShotFired>(app);
        ensure_message::<Explosion>(app);
        ensure_message::<BulletHit>(app);
        ensure_message::<Punched>(app);
        ensure_message::<PlayerHurt>(app);
        ensure_message::<RubbleHit>(app);
        ensure_message::<CollisionStart>(app);
        ensure_message::<GamepadRumbleRequest>(app);
        ensure_message::<LoadGameRequest>(app);
        ensure_message::<Bump>(app);
        app.init_resource::<Feel>()
            .init_resource::<FeelBloom>()
            .init_resource::<StanceVignette>()
            .init_resource::<CombatAudio>()
            .init_resource::<RecentExplosions>()
            .add_message::<TriggerFeelPreset>()
            .add_message::<TriggerFeelCue>()
            .add_systems(
                Update,
                (
                    collect_gameplay_cues,
                    collect_driving_cues,
                    collect_blast_waves,
                    reset_on_load,
                    receive_requests,
                    test_hotkeys,
                    sync_stance_vignette,
                    step_feel,
                    apply_clock,
                    sync_sound_bank,
                )
                    .chain()
                    .after(crate::player::step_crouch)
                    .after(crate::weapon::update_aiming)
                    .after(crate::scope::update_scope)
                    .run_if(crate::hud::not_paused),
            )
            .add_systems(
                PostUpdate,
                (
                    apply_camera.before(TransformSystems::Propagate),
                    sync_postfx,
                    update_tinnitus,
                    apply_haptics,
                    sync_rings,
                )
                    .chain(),
            );
        if app.is_plugin_added::<ForcePlugin>() {
            app.add_systems(
                Update,
                apply_shock_physics
                    .after(step_feel)
                    .run_if(crate::hud::not_paused),
            );
        }
    }
}

fn ensure_message<T: Message>(app: &mut App) {
    if !app.world().contains_resource::<Messages<T>>() {
        app.add_message::<T>();
    }
}

fn quality_tier(q: Option<Quality>) -> u32 {
    match q {
        Some(Quality::Low) => 0,
        Some(Quality::Medium) => 1,
        _ => 2,
    }
}

fn camera_basis(
    cam: &Transform,
    proj: Option<&Projection>,
    window: Option<&Window>,
) -> CameraBasis {
    let aspect = window.map_or(16.0 / 9.0, |w| (w.width() / w.height().max(1.0)).max(0.5));
    let fov = match proj {
        Some(Projection::Perspective(p)) => p.fov,
        _ => 1.02,
    };
    CameraBasis {
        position: cam.translation,
        forward: (cam.rotation * Vec3::NEG_Z).normalize_or_zero(),
        right: (cam.rotation * Vec3::X).normalize_or_zero(),
        up: (cam.rotation * Vec3::Y).normalize_or_zero(),
        fov_rad: fov,
        aspect,
    }
}

// ------------------------------------------------------------------ recolección de cues

#[derive(SystemParam)]
struct CueReaders<'w, 's> {
    shots: MessageReader<'w, 's, ShotFired>,
    booms: MessageReader<'w, 's, Explosion>,
    punches: MessageReader<'w, 's, Punched>,
    bullets: MessageReader<'w, 's, BulletHit>,
    hurts: MessageReader<'w, 's, PlayerHurt>,
    crashes: MessageReader<'w, 's, CollisionStart>,
}

#[derive(Default)]
struct CueTimers {
    last_player_shot: f64,
    bullet_hit_cd: f64,
    punch_cd: f64,
    crash_cd: f64,
    jitter: u64,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn collect_gameplay_cues(
    real: Res<Time<Real>>,
    mut feel: ResMut<Feel>,
    shake: Option<Res<CameraShake>>,
    driving: Option<Res<Driving>>,
    tourist: Option<Res<crate::tourist::Tourist>>,
    cam: Query<(&Transform, Option<&Projection>), With<MainCamera>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    positions: Query<&Transform, Without<MainCamera>>,
    car_vel: Query<&LinearVelocity, Without<MainCamera>>,
    mut rd: CueReaders,
    mut tm: Local<CueTimers>,
    mut bloom: ResMut<FeelBloom>,
) {
    let now = real.elapsed_secs_f64();
    let basis = cam.single().ok().map_or(CameraBasis::default(), |(t, p)| {
        camera_basis(t, p, windows.single().ok())
    });
    let shake_on = feel.enabled && shake.as_ref().map_or(true, |s| s.enabled);
    let combat_off = tourist.is_some();
    let mut any_player_shot = false;

    let CueReaders {
        shots,
        booms,
        punches,
        bullets,
        hurts,
        crashes,
    } = &mut rd;
    for s in shots.read() {
        if s.from.is_some() || combat_off {
            continue;
        }
        any_player_shot = true;
        let add_bloom = match s.kind {
            WeaponKind::Pistol => 0.42,
            WeaponKind::Rifle => 0.3,
            WeaponKind::Launcher => 0.0,
            WeaponKind::Sniper => 0.25,
        };
        bloom.deg = (bloom.deg + add_bloom).min(1.6);
        tm.jitter = tm.jitter.wrapping_mul(6364136223846793005).wrapping_add(1);
        let spread = (((tm.jitter >> 32) as u32) as f32 / u32::MAX as f32 - 0.5) * 2.0;
        if shake_on {
            match s.kind {
                WeaponKind::Pistol => {
                    feel.runtime.add_trauma(0.18);
                    feel.runtime.add_recoil_kick(0.021, spread * 0.007);
                    feel.runtime.add_fov_kick(-1.2);
                    feel.runtime
                        .play_haptic_cue(HapticCue::ShotLight, 0.9, None, None);
                }
                WeaponKind::Rifle => {
                    feel.runtime.add_trauma(0.11);
                    feel.runtime.add_recoil_kick(0.014, spread * 0.008);
                    feel.runtime.add_fov_kick(-0.6);
                    feel.runtime
                        .play_haptic_cue(HapticCue::ShotLight, 0.75, None, None);
                }
                WeaponKind::Launcher => {
                    feel.runtime.add_trauma(0.55);
                    feel.runtime.add_recoil_kick(0.09, spread * 0.02);
                    feel.runtime.add_fov_kick(-5.5);
                    feel.runtime
                        .play_haptic_cue(HapticCue::ShotHeavy, 1.0, None, None);
                }
                WeaponKind::Sniper => {
                    feel.runtime.add_trauma(0.28);
                    feel.runtime.add_recoil_kick(0.045, spread * 0.012);
                    feel.runtime.add_fov_kick(-3.0);
                    feel.runtime
                        .play_haptic_cue(HapticCue::ShotHeavy, 1.0, None, None);
                }
            }
        }
    }
    if any_player_shot {
        tm.last_player_shot = now;
    }

    for b in booms.read() {
        let dist = basis.position.distance(b.pos);
        if shake_on {
            feel.runtime
                .trigger_camera_blast_feel(b.pos, b.radius_m.max(3.0), 1.0, &basis);
            let hgain: f32 =
                (1.0 - (dist / (b.radius_m * 4.0).max(30.0)).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            feel.runtime.play_haptic_cue(
                HapticCue::Explosion,
                hgain * 1.3,
                Some(b.pos),
                Some(basis.position),
            );
        }
        if dist < 11.0 {
            feel.runtime.trigger_hitstop(0.03, 0.25);
        }
    }

    for p in punches.read() {
        if combat_off || now < tm.punch_cd {
            continue;
        }
        tm.punch_cd = now + 0.09;
        let pos = positions.get(p.who).ok().map(|t| t.translation);
        if let Some(pos) = pos {
            if pos.distance(basis.position) > 30.0 {
                continue;
            }
        }
        if shake_on {
            feel.runtime.trigger_hitstop(
                if p.floored { 0.058 } else { 0.036 },
                if p.floored { 0.1 } else { 0.18 },
            );
            feel.runtime.add_trauma(if p.floored { 0.34 } else { 0.22 });
            feel.runtime
                .add_recoil_kick(if p.floored { 0.03 } else { 0.016 }, 0.0);
            feel.runtime.play_haptic_cue(
                HapticCue::PunchHit,
                if p.floored { 1.1 } else { 0.85 },
                pos,
                Some(basis.position),
            );
        }
    }

    // Impactos de bala propios: hitstop breve limitado (la confirmación visual vive en la mira).
    for b in bullets.read() {
        if combat_off || b.target.is_none() || now - tm.last_player_shot > 0.35 {
            continue;
        }
        if shake_on && now >= tm.bullet_hit_cd {
            tm.bullet_hit_cd = now + 0.08;
            feel.runtime.trigger_hitstop(0.016, 0.35);
            feel.runtime.add_trauma(0.04);
        }
    }

    for h in hurts.read() {
        if !shake_on {
            continue;
        }
        let k = (0.22 + h.damage * 0.012).clamp(0.22, 0.7);
        feel.runtime.add_trauma(k);
        feel.runtime
            .play_haptic_cue(HapticCue::Impact, (k * 1.4).clamp(0.3, 1.0), None, None);
        feel.runtime.play_transient(
            FeelFeedback::new(FeelFeedbackKind::ChromaticFlash {
                chromatic: 0.5,
                vignette: 0.6,
                flash_color: [1.0, 0.1, 0.08, 0.16],
            })
            .with_duration(0.35),
            None,
            1.0,
            &basis,
        );
        feel.runtime.play_transient(
            FeelFeedback::new(FeelFeedbackKind::DirectionalFlinch {
                source_world_pos: h.source.unwrap_or(basis.position - basis.forward * 4.0),
                roll_deg: 3.5,
                edge_pulse: 0.45,
                edge_color: [1.0, 0.12, 0.1, 1.0],
            })
            .with_duration(0.3),
            None,
            1.0,
            &basis,
        );
    }

    for c in crashes.read() {
        if now < tm.crash_cd {
            continue;
        }
        let Some(dv_e) = driving.as_ref().and_then(|d| d.0) else {
            continue;
        };
        if c.collider1 != dv_e && c.collider2 != dv_e {
            continue;
        }
        let Ok(vel) = car_vel.get(dv_e) else { continue };
        let speed = vel.0.length();
        if speed < 5.0 {
            continue;
        }
        tm.crash_cd = now + 0.32;
        if shake_on {
            let p = (speed / 30.0).clamp(0.12, 0.7);
            feel.runtime.add_trauma(p);
            feel.runtime.add_recoil_kick(-p * 0.03, 0.0);
            feel.runtime
                .play_haptic_cue(HapticCue::Impact, (p * 1.6).clamp(0.4, 1.0), None, None);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn receive_requests(
    mut feel: ResMut<Feel>,
    cam: Query<(&Transform, Option<&Projection>), With<MainCamera>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut presets: MessageReader<TriggerFeelPreset>,
    mut cues: MessageReader<TriggerFeelCue>,
) {
    if !feel.enabled {
        presets.read().for_each(drop);
        cues.read().for_each(drop);
        return;
    }
    let basis = cam.single().ok().map_or(CameraBasis::default(), |(t, p)| {
        camera_basis(t, p, windows.single().ok())
    });
    for c in cues.read() {
        feel.runtime.play_feedback_cue(&c.cue);
    }
    for p in presets.read() {
        feel.runtime
            .trigger_preset(&p.name, p.pos, p.intensity, &basis);
    }
}

#[allow(clippy::too_many_arguments)]
fn test_hotkeys(
    mut feel: ResMut<Feel>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    player: Query<
        &Transform,
        (
            With<city_physics::character::PlayerCharacter>,
            Without<MainCamera>,
        ),
    >,
    cam: Query<(&Transform, Option<&Projection>), With<MainCamera>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut notices: Option<MessageWriter<Notice>>,
    mut idx: Local<usize>,
) {
    let Some(keys) = keys else { return };
    if !feel.enabled {
        return;
    }
    let basis = cam.single().ok().map_or(CameraBasis::default(), |(t, p)| {
        camera_basis(t, p, windows.single().ok())
    });
    let flat_fwd = Vec3::new(basis.forward.x, 0.0, basis.forward.z).normalize_or_zero();
    let origin = player
        .single()
        .ok()
        .map(|t| t.translation + flat_fwd * 5.0)
        .unwrap_or(basis.position + flat_fwd * 8.0);
    if keys.just_pressed(KeyCode::KeyJ) {
        let name = PRESET_NAMES[*idx % PRESET_NAMES.len()];
        *idx = (*idx + 1) % PRESET_NAMES.len();
        let shown = name;
        let pos = if name == "dash_blur"
            || name == "recoil"
            || name == "heavy_shotgun"
            || name == "concussion"
            || name == "heavy_hit"
            || name == "landing"
            || name == "punch"
        {
            None
        } else {
            Some(origin)
        };
        feel.runtime.trigger_preset(shown, pos, 1.0, &basis);
        if let Some(w) = &mut notices {
            w.write(Notice(format!("Feel: {shown} (J siguiente, U onda)")));
        }
    }
    if keys.just_pressed(KeyCode::KeyU) {
        feel.runtime.trigger_shockwave_at(origin, &basis);
        if let Some(w) = &mut notices {
            w.write(Notice("Feel: onda de choque (U)".into()));
        }
    }
}

/// Pasa el peso de agachado (`player::Crouching`, 0..1) a la viñeta de postura.
fn sync_stance_vignette(
    crouch: Option<Res<crate::player::Crouching>>,
    mut stance: ResMut<StanceVignette>,
) {
    if let Some(crouch) = crouch {
        stance.0 = crouch.weight * CROUCH_VIGNETTE;
    }
}

#[allow(clippy::too_many_arguments)]
fn step_feel(
    real: Res<Time<Real>>,
    settings: Option<Res<crate::settings::Settings>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    stance: Option<Res<StanceVignette>>,
    grip: Option<Res<crate::weapon::GripState>>,
    scope: Option<Res<crate::scope::ScopeView>>,
    mut feel: ResMut<Feel>,
    mut bloom: ResMut<FeelBloom>,
    cam: Query<(&Transform, Option<&Projection>), With<MainCamera>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
) {
    feel.runtime
        .set_stance_vignette(stance.map_or(0.0, |s| s.0));
    let aim = grip.map(|g| g.aim_weight()).unwrap_or(0.0);
    let scoped = scope.is_some_and(|s| s.active);
    let vig = if scoped { 0.0 } else { ADS_VIGNETTE_STRENGTH };
    feel.runtime
        .set_ads_hold_modulation(aim, 1.0, vig, 0.0, 0.0);
    if !feel.enabled {
        feel.last = FeelStepOutput::default();
        return;
    }
    if let Some(s) = settings {
        feel.runtime.postfx_quality_tier = quality_tier(Some(s.quality));
    }
    let moving = keys.as_ref().is_some_and(|k| {
        k.pressed(KeyCode::KeyW)
            || k.pressed(KeyCode::KeyS)
            || k.pressed(KeyCode::KeyA)
            || k.pressed(KeyCode::KeyD)
    });
    feel.runtime
        .set_walk_bob_speed(if moving { 1.0 } else { 0.0 });
    let basis = cam.single().ok().map_or(CameraBasis::default(), |(t, p)| {
        camera_basis(t, p, windows.single().ok())
    });
    let dt = real.delta_secs().clamp(0.0, 0.05);
    bloom.deg *= (-dt * 6.5).exp();
    if !bloom.enabled {
        bloom.deg = 0.0;
    }
    let out = feel.runtime.step(dt, &basis);
    feel.last = out;
}

// ------------------------------------------------------------------ audio extra, conducción y ondas

#[derive(Resource, Default)]
pub struct CombatAudio {
    ring: Option<Handle<crate::sound::SynthClip>>,
    ring_muffled: Option<Handle<crate::sound::MuffledClip>>,
    tinnitus_cd: f32,
}

/// Ganancia de los sonidos sintetizados de Feel (zumbido de conmoción): respeta M, +/- y OC_SOUND=0.
pub(crate) fn feel_audio_gain(bank: Option<&crate::sound::SoundBank>) -> f32 {
    bank.map_or(0.35, |b| {
        let (master, muted) = b.volume();
        if muted || !b.is_enabled() {
            0.0
        } else {
            master * 0.5
        }
    })
}

#[derive(SystemParam)]
struct TinnitusIo<'w, 's> {
    commands: Commands<'w, 's>,
    assets: Option<ResMut<'w, Assets<crate::sound::SynthClip>>>,
    muffled: Option<ResMut<'w, Assets<crate::sound::MuffledClip>>>,
    bank: Option<Res<'w, crate::sound::SoundBank>>,
    audio: ResMut<'w, CombatAudio>,
}

impl TinnitusIo<'_, '_> {
    fn master_gain(&self) -> f32 {
        feel_audio_gain(self.bank.as_deref())
    }

    fn play_tinnitus(&mut self, strength: f32) {
        let v = (strength * 0.28 * self.master_gain() * 2.0).clamp(0.0, 0.45);
        if v <= 0.001 {
            return;
        }
        let pitch = self.bank.as_deref().map_or(1.0, |b| b.feel_pitch());
        let cutoff = self.bank.as_deref().map(|b| b.cutoff_handle());
        // Zumbido sutil a ~3,3 kHz con fundido de entrada y salida (2,4 s).
        let ring_samples = || -> std::sync::Arc<[f32]> {
            let sr = 44_100.0_f32;
            let dur = 2.4_f32;
            let n = (sr * dur) as usize;
            let samples: Vec<f32> = (0..n)
                .map(|i| {
                    let t = i as f32 / sr;
                    let u = i as f32 / n as f32;
                    let fade_in = (u / 0.03).min(1.0);
                    let env = fade_in * (1.0 - u).powi(2) * (-t * 1.4).exp();
                    ((t * std::f32::consts::TAU * 3300.0).sin()
                        + 0.35 * (t * std::f32::consts::TAU * 3342.0).sin())
                        * env
                        * 0.4
                })
                .collect();
            samples.into()
        };
        // Con SoundBank: pasa por el filtro de conmoción en vivo y el tono global de Feel.
        if let (Some(cutoff), Some(muffled)) = (cutoff, self.muffled.as_deref_mut()) {
            let handle = match self.audio.ring_muffled.clone() {
                Some(h) => h,
                None => {
                    let h = muffled.add(crate::sound::MuffledClip {
                        samples: ring_samples(),
                        cutoff_bits: cutoff,
                    });
                    self.audio.ring_muffled = Some(h.clone());
                    h
                }
            };
            self.commands.spawn((
                Name::new("feel: zumbido de conmoción"),
                bevy::audio::AudioPlayer(handle),
                bevy::audio::PlaybackSettings::DESPAWN
                    .with_volume(bevy::audio::Volume::Linear(v))
                    .with_speed(pitch),
                crate::sound::OneShotBaseSpeed(1.0),
            ));
            return;
        }
        // Sin filtro vivo (pruebas sin SoundBank): SynthClip directo.
        let Some(assets) = self.assets.as_deref_mut() else {
            return;
        };
        let handle = match self.audio.ring.clone() {
            Some(h) => h,
            None => {
                let h = assets.add(crate::sound::SynthClip { samples: ring_samples() });
                self.audio.ring = Some(h.clone());
                h
            }
        };
        self.commands.spawn((
            Name::new("feel: zumbido de conmoción"),
            bevy::audio::AudioPlayer(handle),
            bevy::audio::PlaybackSettings::DESPAWN
                .with_volume(bevy::audio::Volume::Linear(v))
                .with_speed(pitch),
            crate::sound::OneShotBaseSpeed(1.0),
        ));
    }
}

fn update_tinnitus(real: Res<Time<Real>>, feel: Res<Feel>, mut io: TinnitusIo) {
    let dt = real.delta_secs().min(0.05);
    io.audio.tinnitus_cd = (io.audio.tinnitus_cd - dt).max(0.0);
    let cutoff = feel.last.audio_concussion_cutoff_hz;
    if feel.enabled && cutoff < 2600.0 && io.audio.tinnitus_cd <= 0.0 {
        let strength = ((6000.0 - cutoff) / (6000.0 - 480.0)).clamp(0.2, 1.0);
        io.play_tinnitus(strength);
        io.audio.tinnitus_cd = 2.6;
    }
}

#[derive(Default)]
struct DriveTrack {
    prev_nitro: bool,
    prev_slow: bool,
    prev_gear: i8,
    prev_grounded: bool,
    air_s: f32,
    min_vy: f32,
    bump_cd: f64,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn collect_driving_cues(
    real: Res<Time<Real>>,
    mut feel: ResMut<Feel>,
    shake: Option<Res<CameraShake>>,
    settings: Option<Res<crate::settings::Settings>>,
    driving: Option<Res<Driving>>,
    slow: Option<Res<SlowMotion>>,
    cars: Query<(&Vehicle, &LinearVelocity, Option<&VehicleSpec>)>,
    mut bumps: MessageReader<Bump>,
    cam: Query<(&Transform, Option<&Projection>), With<MainCamera>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut track: Local<DriveTrack>,
) {
    let basis = cam.single().ok().map_or(CameraBasis::default(), |(t, p)| {
        camera_basis(t, p, windows.single().ok())
    });
    let shake_on = feel.enabled && shake.as_ref().map_or(true, |s| s.enabled);
    let now = real.elapsed_secs_f64();
    let dt = real.delta_secs().clamp(0.0, 0.05);

    let slow_active = slow.as_ref().is_some_and(|s| s.active);
    if slow_active && !track.prev_slow && shake_on {
        feel.runtime.play_transient(
            FeelFeedback::new(FeelFeedbackKind::FovKick {
                kick_deg: 8.0,
                use_spring: false,
                spring_freq_hz: 6.5,
                spring_damping: 0.45,
            })
            .with_curve(FeelCurveKind::AnticipationDip)
            .with_duration(0.6),
            None,
            1.0,
            &basis,
        );
        feel.runtime.play_transient(
            FeelFeedback::new(FeelFeedbackKind::ChromaticFlash {
                chromatic: 0.3,
                vignette: 0.28,
                flash_color: [0.5, 0.75, 1.0, 0.08],
            })
            .with_duration(0.55),
            None,
            1.0,
            &basis,
        );
        feel.runtime.trigger_haptic(0.1, 0.4, 0.12, 0.0);
    }
    track.prev_slow = slow_active;

    let driven_e = driving.as_ref().and_then(|d| d.0);
    let car = driven_e.and_then(|e| cars.get(e).ok());
    if let Some((v, vel, spec)) = car {
        // Rumor continuo del mando a alta velocidad: empieza al 50 % de la velocidad máxima
        // del coche y sube hasta el 88 %. Solo con cámara de acción, en el suelo y con
        // sacudida activa; se mezcla por máximo con nitro/cambios/aterrizajes.
        let grounded = v.grounded.iter().any(|&g| g);
        let action_on = settings.as_ref().is_none_or(|s| s.action_camera);
        let intensity = settings.as_ref().map_or(1.0, |s| s.action_camera_intensity.rumble_gain());
        let max_speed = spec.map_or(56.0, |s| s.max_speed_ms);
        let rumble = if shake_on && action_on {
            speed_rumble_envelope(v.speed_ms, max_speed, grounded) * intensity
        } else {
            0.0
        };
        feel.runtime.set_ambient_haptics(0.12 * rumble, 0.07 * rumble);
        if shake_on {
            if v.nitro_on && !track.prev_nitro {
                // El FOV sostenido del nitro lo lleva la cámara de acción; aquí queda el golpe de cámara.
                feel.runtime.add_recoil_kick(-0.01, 0.0);
                feel.runtime.add_trauma(0.12);
                feel.runtime.trigger_haptic(0.2, 0.5, 0.14, 0.0);
                feel.runtime.play_transient(
                    FeelFeedback::new(FeelFeedbackKind::RadialBlur {
                        max_blur: 0.3,
                        screen_center: Vec2::splat(0.5),
                    })
                    .with_duration(0.28),
                    None,
                    1.0,
                    &basis,
                );
            }
            // Cambio de marcha: pulso de mando; la vibración de cámara la da `DriveCamera`.
            if v.gear != track.prev_gear && track.prev_gear > 0 && v.gear > 0 && v.speed_ms.abs() > 6.0 {
                let load = 0.55 + 0.45 * v.rpm.clamp(0.0, 1.0);
                let up = v.gear > track.prev_gear;
                let strength = load * if up { 0.72 } else { 0.95 };
                feel.runtime.trigger_haptic(
                    0.16 * strength,
                    0.05 + 0.06 * strength,
                    0.09 + 0.05 * strength,
                    0.0,
                );
            }
            // Vibración suave de neumáticos en derrape rápido (equilibrio bajo, no mareante).
            if v.speed_ms.abs() > 14.0 && v.drift > 0.25 {
                feel.runtime.add_trauma((0.16 * v.drift * dt).min(0.025));
            }
            // Compresión de suspensión al aterrizar tras un salto.
            let airborne = v.grounded.iter().all(|&g| !g);
            if airborne {
                track.air_s += dt;
                track.min_vy = track.min_vy.min(vel.0.y);
            } else {
                if !track.prev_grounded && track.air_s > 0.25 {
                    let impact = (-track.min_vy).clamp(1.5, 12.0);
                    let harsh = ((impact - 3.5) / (12.0 - 3.5)).clamp(0.0, 1.0);
                    if harsh > 0.0 {
                        feel.runtime.play_transient(
                            FeelFeedback::new(FeelFeedbackKind::RadialBlur {
                                max_blur: 0.30 * harsh,
                                screen_center: Vec2::splat(0.5),
                            })
                            .with_duration(0.30),
                            None,
                            1.0,
                            &basis,
                        );
                    }
                    feel.runtime.play_transient(
                        FeelFeedback::new(FeelFeedbackKind::UpwardsKick {
                            upwards_m: -0.022 * impact,
                            pitch_kick_deg: -0.7 * impact,
                            use_spring: false,
                            spring_freq_hz: 5.5,
                            spring_damping: 0.45,
                        })
                        .with_duration(0.32),
                        None,
                        1.0,
                        &basis,
                    );
                    feel.runtime.add_trauma((0.04 * impact).clamp(0.08, 0.42));
                    feel.runtime.play_haptic_cue(
                        HapticCue::Land,
                        (impact / 6.0).clamp(0.4, 1.0),
                        None,
                        None,
                    );
                }
                track.air_s = 0.0;
                track.min_vy = 0.0;
            }
            track.prev_grounded = !airborne;
            track.prev_nitro = v.nitro_on;
            track.prev_gear = v.gear;
        }
    } else {
        feel.runtime.set_ambient_haptics(0.0, 0.0);
        track.prev_nitro = false;
        track.prev_grounded = true;
        track.air_s = 0.0;
        track.min_vy = 0.0;
        track.prev_gear = 0;
    }

    for b in bumps.read() {
        if !shake_on || Some(b.car) != driven_e || b.push_ms < 0.8 || now < track.bump_cd {
            continue;
        }
        track.bump_cd = now + 0.16;
        feel.runtime
            .add_trauma((b.push_ms * 0.025).clamp(0.04, 0.35));
        feel.runtime.add_recoil_kick(-0.004, 0.0);
    }
}

/// Explosiones recientes: sirve para no duplicar el empuje físico de `blast.rs` con una onda.
#[derive(Resource, Default)]
pub struct RecentExplosions {
    pub list: Vec<(Vec3, f32, f64)>,
}

fn collect_blast_waves(
    real: Res<Time<Real>>,
    mut feel: ResMut<Feel>,
    shake: Option<Res<CameraShake>>,
    cam: Query<&Transform, With<MainCamera>>,
    mut booms: MessageReader<Explosion>,
    mut rubble: MessageReader<RubbleHit>,
    mut recent: ResMut<RecentExplosions>,
    mut wave_cd: Local<f64>,
) {
    let now = real.elapsed_secs_f64();
    recent.list.retain(|(_, _, t)| now - *t <= 0.6);
    for b in booms.read() {
        recent.list.push((b.pos, b.radius_m, now));
    }
    let shake_on = feel.enabled && shake.as_ref().map_or(true, |s| s.enabled);
    let basis = cam
        .single()
        .map_or(CameraBasis::default(), |t| camera_basis(t, None, None));

    for h in rubble.read().filter(|h| h.whole) {
        if !shake_on {
            continue;
        }
        let energy = 0.5 * h.mass_kg * h.speed * h.speed;
        let pos = Vec3::from_array(h.pos);
        let dist = basis.position.distance(pos);
        let fall = 1.0 / (1.0 + (dist / 14.0).powi(2));
        if energy > 260_000.0 && dist < 75.0 && now >= *wave_cd {
            // Derrumbe grande: onda de choque cuyo frente alcanza y sacude la cámara al llegar.
            *wave_cd = now + 1.4;
            let gain = (1.0 - (dist / 75.0).clamp(0.0, 1.0)).clamp(0.2, 1.0);
            feel.runtime.play_transient(
                FeelFeedback::new(FeelFeedbackKind::Shockwave {
                    max_radius_m: 16.0,
                    speed_mps: 26.0,
                    max_rigid_impulse: 150.0,
                    max_char_hop_speed: 3.5,
                    vertical_loft: 0.45,
                    require_los: true,
                    spawn_ring_vfx: true,
                    ring_color: [0.85, 0.78, 0.62, 0.5],
                })
                .with_duration(0.85),
                Some(pos),
                gain,
                &basis,
            );
        } else if energy <= 260_000.0 {
            // Piezas menores que caen cerca: sacudida leve inmediata (atenuada por distancia).
            feel.runtime
                .add_trauma((energy / 150_000.0).min(1.0) * 0.07 * fall);
        }
    }
}

fn reset_on_load(
    mut feel: ResMut<Feel>,
    mut bloom: ResMut<FeelBloom>,
    mut audio: ResMut<CombatAudio>,
    mut recent: ResMut<RecentExplosions>,
    mut loads: MessageReader<LoadGameRequest>,
) {
    let mut any = false;
    for _ in loads.read() {
        any = true;
    }
    if any {
        feel.runtime.reset();
        feel.last = FeelStepOutput::default();
        bloom.deg = 0.0;
        audio.tinnitus_cd = 0.0;
        recent.list.clear();
        info!("feel: estado reiniciado por carga de partida");
    }
}

// ------------------------------------------------------------------ reloj y sonido

#[derive(Default)]
struct ClockTrack {
    init: bool,
    external_speed: f32,
    last_written_speed: f32,
    external_step: f64,
    last_written_step: f64,
}

/// Multiplica `relative_speed` y el paso fijo por `time_scale` de Feel sin pisar la cámara
/// lenta de conducción (`boost.rs`) ni los cambios externos de reloj (`prueba_interiores`).
fn apply_clock(
    feel: Res<Feel>,
    mut clock: ResMut<Time<Virtual>>,
    mut fixed: ResMut<Time<Fixed>>,
    mut track: Local<ClockTrack>,
) {
    let factor = if feel.enabled {
        feel.last.time_scale.clamp(0.005, 2.0)
    } else {
        1.0
    };
    let cur_s = clock.relative_speed();
    let cur_step = fixed.timestep().as_secs_f64();
    if !track.init {
        track.external_speed = cur_s;
        track.external_step = cur_step;
        track.last_written_speed = cur_s;
        track.last_written_step = cur_step;
        track.init = true;
    } else {
        if (cur_s - track.last_written_speed).abs() > 1e-4 {
            track.external_speed = cur_s;
        }
        if (cur_step - track.last_written_step).abs() > 1e-7 {
            track.external_step = cur_step;
        }
    }
    let new_s = (track.external_speed * factor).clamp(0.005, 4.0);
    if (new_s - cur_s).abs() > 1e-5 {
        clock.set_relative_speed(new_s);
    }
    track.last_written_speed = new_s;
    // Pasos más cortos en slow-mo para que la física no vaya a tirones (misma idea que boost.rs).
    let new_step = (track.external_step * factor as f64).clamp(0.000_05, 0.05);
    if (new_step - cur_step).abs() > 1e-9 {
        fixed.set_timestep_seconds(new_step);
    }
    track.last_written_step = new_step;
}

fn sync_sound_bank(feel: Res<Feel>, bank: Option<ResMut<crate::sound::SoundBank>>) {
    let Some(mut bank) = bank else { return };
    if feel.enabled {
        bank.set_feel_audio(
            feel.last.audio_pitch_scale,
            feel.last.audio_concussion_cutoff_hz,
        );
    } else {
        bank.set_feel_audio(1.0, crate::sound::NO_CONCUSSION_HZ);
    }
}

// ------------------------------------------------------------------ cámara y post-FX

#[derive(Clone, Copy)]
pub(crate) struct AppliedCamera {
    rot: Quat,
    clean_rot: Quat,
    pos: Vec3,
    clean_pos: Vec3,
    fov: f32,
    clean_fov: f32,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_camera(
    feel: Res<Feel>,
    shake: Option<Res<CameraShake>>,
    paused: Option<Res<crate::hud::Paused>>,
    mut cam: Query<(&mut Transform, &mut Projection, &mut MainCamera), With<MainCamera>>,
    spatial: Option<SpatialQuery>,
    ignore: Query<
        (),
        Or<(
            With<MainCamera>,
            With<city_physics::character::PlayerCharacter>,
            With<crate::pedestrian::Pedestrian>,
        )>,
    >,
    mut last: Local<Option<AppliedCamera>>,
) {
    let Ok((mut t, mut proj, mut mc)) = cam.single_mut() else {
        return;
    };
    let Projection::Perspective(persp) = &mut *proj else {
        return;
    };
    let cur_fov = persp.fov;

    // 1. Quitar el giro/posición/FOV de Feel de ayer si nadie recolocó la cámara.
    let mut clean_rot = t.rotation;
    let mut clean_pos = t.translation;
    let mut clean_fov = cur_fov;
    if let Some(prev) = *last {
        if t.rotation.abs_diff_eq(prev.rot, 1e-4) {
            clean_rot = prev.clean_rot;
        }
        if t.translation.abs_diff_eq(prev.pos, 1e-4) {
            clean_pos = prev.clean_pos;
        }
        if (cur_fov - prev.fov).abs() < 1e-4 {
            clean_fov = prev.clean_fov;
        }
    }
    t.rotation = clean_rot;
    t.translation = clean_pos;
    persp.fov = clean_fov;

    let paused_now = crate::hud::is_paused(&paused);
    if !feel.enabled || paused_now {
        // Mantener MainCamera coherente con la pose limpia que queda puesta.
        mc.yaw = clean_rot.to_euler(EulerRot::YXZ).0;
        *last = None;
        return;
    }

    // 2. Aplicar offsets aditivos del fotograma (sin tocar yaw/pitch de entrada del ratón).
    let c = &feel.last.camera;
    let shake_scale = shake
        .as_ref()
        .map_or(1.0, |s| if s.enabled { 1.0 } else { 0.0 });
    let local_off = Vec3::new(
        c.shake_offset_local.x * shake_scale,
        c.shake_offset_local.y * shake_scale + c.upwards_offset_m,
        c.shake_offset_local.z * shake_scale - c.radial_kick_m,
    );
    let yaw_off = feel.last.recoil_yaw_rad + c.shake_yaw_rad * shake_scale;
    let pitch_off = feel.last.recoil_pitch_rad
        + c.shake_pitch_rad * shake_scale
        + c.pitch_kick_deg.to_radians();
    let roll_off = c.shake_roll_rad * shake_scale + c.flinch_roll_deg.to_radians();

    let new_rot = clean_rot * Quat::from_euler(EulerRot::YXZ, yaw_off, pitch_off, roll_off);
    // Interior seguro: barrer la posición limpia para que el empuje no meta la cámara en una pared.
    let mut world_off = clean_rot * local_off;
    let want_off = world_off.length();
    if let Some(sp) = &spatial
        && want_off > 0.002
        && let Ok(dir) = Dir3::new(world_off / want_off)
    {
        let filter = SpatialQueryFilter::default();
        let cfg = ShapeCastConfig {
            ignore_origin_penetration: true,
            ..ShapeCastConfig::from_max_distance(want_off)
        };
        let free = sp
            .cast_shape_predicate(
                &Collider::sphere(0.12),
                clean_pos,
                Quat::IDENTITY,
                dir,
                &cfg,
                &filter,
                &|e| !ignore.contains(e),
            )
            .map_or(want_off, |h| h.distance.min(want_off));
        world_off = dir.as_vec3() * free;
    }
    let new_pos = clean_pos + world_off;
    let new_fov = (clean_fov.to_degrees() + c.fov_offset_deg)
        .clamp(25.0, 135.0)
        .to_radians();

    t.rotation = new_rot;
    t.translation = new_pos;
    persp.fov = new_fov;
    *last = Some(AppliedCamera {
        rot: new_rot,
        clean_rot,
        pos: new_pos,
        clean_pos,
        fov: new_fov,
        clean_fov,
    });
}

fn sync_postfx(
    feel: Res<Feel>,
    mut commands: Commands,
    cam: Query<(Entity, Option<&FeelPostFx>), With<MainCamera>>,
) {
    let Ok((e, current)) = cam.single() else {
        return;
    };
    let fx = &feel.last.postfx;
    let show = feel.enabled && fx.is_active();
    if !show {
        if current.is_some() {
            commands.entity(e).remove::<FeelPostFx>();
        }
        return;
    }
    let next = FeelPostFx {
        blur: Vec4::new(
            fx.radial_blur,
            fx.radial_center.x,
            fx.radial_center.y,
            fx.chromatic,
        ),
        vignette: Vec4::new(fx.vignette, fx.dir_damage, fx.dir_vector.x, fx.dir_vector.y),
        flash: Vec4::from_array(fx.flash_color),
        dir_color: Vec4::from_array(fx.dir_color),
        quality: Vec4::new(feel.runtime.postfx_quality_tier as f32, 1.0, 0.0, 0.0),
    };
    let changed = current.is_none_or(|c| {
        c.blur != next.blur
            || c.vignette != next.vignette
            || c.flash != next.flash
            || c.dir_color != next.dir_color
            || c.quality != next.quality
    });
    if changed {
        commands.entity(e).insert(next);
    }
}

// ------------------------------------------------------------------ haptics de mando

fn apply_haptics(
    feel: Res<Feel>,
    paused: Option<Res<crate::hud::Paused>>,
    pads: Query<Entity, With<Gamepad>>,
    writer: Option<MessageWriter<GamepadRumbleRequest>>,
    mut was_active: Local<bool>,
) {
    let Some(mut writer) = writer else { return };
    if crate::hud::is_paused(&paused) {
        if *was_active {
            for pad in &pads {
                writer.write(GamepadRumbleRequest::Stop { gamepad: pad });
            }
            *was_active = false;
        }
        return;
    }
    let on =
        feel.enabled && (feel.last.haptic_low_freq > 0.01 || feel.last.haptic_high_freq > 0.01);
    if on {
        let intensity = GamepadRumbleIntensity {
            strong_motor: feel.last.haptic_low_freq.clamp(0.0, 1.0),
            weak_motor: feel.last.haptic_high_freq.clamp(0.0, 1.0),
        };
        for pad in &pads {
            writer.write(GamepadRumbleRequest::Add {
                gamepad: pad,
                intensity,
                duration: Duration::from_millis(70),
            });
        }
        *was_active = true;
    } else if *was_active {
        for pad in &pads {
            writer.write(GamepadRumbleRequest::Stop { gamepad: pad });
        }
        *was_active = false;
    }
}

// ------------------------------------------------------------------ ondas de choque (Avian + anillo visual)

struct ShockRingEntity {
    entity: Entity,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

fn apply_shock_physics(
    spatial: SpatialQuery,
    mut feel: ResMut<Feel>,
    candidates_q: Query<(Entity, &Transform, Option<&RigidBody>), Without<MainCamera>>,
    mut bodies: Query<
        (
            &mut LinearVelocity,
            &Transform,
            Option<&Mass>,
            Option<&RigidBody>,
        ),
        Without<MainCamera>,
    >,
    recent: Res<RecentExplosions>,
) {
    for q in feel.runtime.take_shock_queries() {
        let overlap = spatial.shape_intersections(
            &Collider::sphere(q.radius_m),
            q.origin,
            Quat::IDENTITY,
            &SpatialQueryFilter::default(),
        );
        let mut found: Vec<ShockCandidate> = Vec::new();
        for e in overlap {
            if found.len() >= 192 {
                break;
            }
            let Ok((ce, tr, rb)) = candidates_q.get(e) else {
                continue;
            };
            if rb.is_some_and(|r| *r == RigidBody::Static) {
                continue;
            }
            let base = tr.translation;
            if q.origin.distance(base) > q.radius_m * 1.15 {
                continue;
            }
            let filter = SpatialQueryFilter::default();
            let mut unoccluded = 0u32;
            let mut best_dist = f32::MAX;
            let mut best_pos = base;
            for h in probe_height_offsets() {
                let probe = base + Vec3::Y * h;
                let to_p = probe - q.origin;
                let len = to_p.length();
                if len < 0.02 {
                    unoccluded += 1;
                    best_dist = 0.0;
                    best_pos = q.origin;
                    continue;
                }
                let Ok(dir) = Dir3::new(to_p / len) else {
                    continue;
                };
                let clear = match spatial.cast_ray(q.origin, dir, q.radius_m, true, &filter) {
                    None => true,
                    Some(hit) => hit.entity == ce || hit.distance >= len - 0.15,
                };
                if clear {
                    unoccluded += 1;
                    if len < best_dist {
                        best_dist = len;
                        best_pos = probe;
                    }
                }
            }
            if unoccluded == 0 {
                continue;
            }
            let blast_dir = (best_pos - q.origin).normalize_or_zero();
            found.push(ShockCandidate {
                id: ce.to_bits(),
                position: best_pos,
                blast_dir: if blast_dir.length_squared() > 0.0 {
                    blast_dir
                } else {
                    Vec3::Y
                },
                distance_m: best_dist.clamp(0.0, q.radius_m),
                exposure_ratio: unoccluded as f32 / 3.0,
            });
        }
        feel.runtime
            .attach_shockwave_candidates(q.runner_key, found);
    }

    for imp in feel.runtime.take_shock_impulses() {
        let e = Entity::from_bits(imp.target_id);
        let Ok((mut lv, tr, mass, rb)) = bodies.get_mut(e) else {
            continue;
        };
        if rb.is_some_and(|r| *r == RigidBody::Static) {
            continue;
        }
        // `blast.rs` ya empujó los cuerpos dentro de una explosión reciente: no duplicar fuerza.
        if recent
            .list
            .iter()
            .any(|(p, r, _)| tr.translation.distance(*p) < r * 1.05)
        {
            continue;
        }
        let m = mass.map_or(60.0, |m| m.0.max(1.0));
        // Cuerpos muy pesados (coches) reciben menos velocidad; objetos ligeros, impulso completo.
        let dv = if m <= 120.0 {
            imp.impulse / m
        } else {
            imp.impulse / m * 0.6
        };
        let dv = if dv.length() > 18.0 {
            dv.normalize_or_zero() * 18.0
        } else {
            dv
        };
        lv.0 += dv;
        if lv.0.length() > 35.0 {
            lv.0 = lv.0.normalize_or_zero() * 35.0;
        }
    }
}

fn ring_mesh(inner_r: f32, outer_r: f32) -> Mesh {
    const SEG: usize = 48;
    let mut pos = Vec::with_capacity(SEG * 2);
    let mut norm = Vec::with_capacity(SEG * 2);
    let mut uv = Vec::with_capacity(SEG * 2);
    let mut idx = Vec::with_capacity(SEG * 6);
    for i in 0..SEG {
        let a = i as f32 / SEG as f32 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        pos.push([c * inner_r, 0.0, s * inner_r]);
        pos.push([c * outer_r, 0.0, s * outer_r]);
        norm.push([0.0, 1.0, 0.0]);
        norm.push([0.0, 1.0, 0.0]);
        uv.push([i as f32 / SEG as f32, 0.0]);
        uv.push([i as f32 / SEG as f32, 1.0]);
        let k = (i * 2) as u32;
        let kn = (((i + 1) % SEG) * 2) as u32;
        idx.extend_from_slice(&[k, kn, k + 1, kn, kn + 1, k + 1]);
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, norm);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_indices(Indices::U32(idx));
    m
}

fn sync_rings(
    feel: Res<Feel>,
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut map: Local<HashMap<u64, ShockRingEntity>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    let rings = feel.runtime.shock_rings();
    let mut seen = Vec::with_capacity(rings.len());
    for r in rings {
        seen.push(r.runner_key);
        let width = (r.max_radius_m * 0.045).max(0.22) * (1.0 - 0.35 * r.progress);
        let radius = (r.progress * r.max_radius_m).max(width + 0.05);
        let inner = (radius - width).max(0.05);
        let fade = (1.0 - r.progress) * (1.0 - r.progress);
        let alpha: f32 = (fade * r.color[3] * 0.6).clamp(0.0, 0.85);
        let color = Color::srgba(r.color[0], r.color[1], r.color[2], alpha);
        if let Some(entry) = map.get(&r.runner_key) {
            let m = ring_mesh(inner, radius);
            let _ = meshes.insert(&entry.mesh, m);
            if let Some(mut mat) = materials.get_mut(&entry.material) {
                mat.base_color = color;
            }
        } else {
            let mesh = meshes.add(ring_mesh(inner, radius));
            let mat = materials.add(StandardMaterial {
                base_color: color,
                emissive: LinearRgba::new(
                    r.color[0] * 1.5,
                    r.color[1] * 1.5,
                    r.color[2] * 1.5,
                    1.0,
                ),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                cull_mode: None,
                ..default()
            });
            let e = commands
                .spawn((
                    Name::new("feel: anillo de onda de choque"),
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_translation(r.origin + Vec3::Y * 0.14),
                    NotShadowCaster,
                ))
                .id();
            map.insert(
                r.runner_key,
                ShockRingEntity {
                    entity: e,
                    mesh,
                    material: mat,
                },
            );
        }
    }
    map.retain(|key, entry| {
        let keep = feel.enabled && seen.contains(key);
        if !keep {
            commands.entity(entry.entity).despawn();
        }
        keep
    });
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_feel() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, FeelPlugin));
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(16),
        ));
        app.world_mut().spawn((
            MainCamera {
                yaw: 0.0,
                pitch: 0.0,
            },
            Transform::from_xyz(0.0, 2.0, 5.0),
            Projection::Perspective(bevy::camera::PerspectiveProjection {
                fov: 1.0,
                ..default()
            }),
        ));
        app
    }

    #[test]
    fn camera_returns_clean_after_shake_and_respects_toggle() {
        let mut app = app_with_feel();
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .add_trauma(1.0);
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .add_fov_kick(8.0);
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .add_recoil_kick(0.05, 0.01);
        app.update();
        app.update();
        {
            let e = app
                .world_mut()
                .query_filtered::<Entity, With<MainCamera>>()
                .single(app.world())
                .unwrap();
            let t = app.world().get::<Transform>(e).unwrap();
            assert!(
                t.rotation != Quat::IDENTITY || t.translation != Vec3::new(0.0, 2.0, 5.0),
                "la sacudida aplica offset"
            );
        }
        for _ in 0..300 {
            app.update();
        }
        let e = app
            .world_mut()
            .query_filtered::<Entity, With<MainCamera>>()
            .single(app.world())
            .unwrap();
        let t = app.world().get::<Transform>(e).unwrap();
        assert!(
            t.rotation.abs_diff_eq(Quat::IDENTITY, 1e-4),
            "tras decaer vuelve a la rotación limpia: {:?}",
            t.rotation
        );
        assert!(
            t.translation.abs_diff_eq(Vec3::new(0.0, 2.0, 5.0), 1e-4),
            "posición limpia: {}",
            t.translation
        );
        let fov = match app.world().get::<Projection>(e).unwrap() {
            Projection::Perspective(p) => p.fov,
            _ => 0.0,
        };
        assert!((fov - 1.0).abs() < 1e-4, "FOV limpio: {fov}");

        // Con CameraShake.enabled = false la trauma ya no mueve la cámara.
        app.world_mut().init_resource::<CameraShake>();
        app.world_mut().resource_mut::<CameraShake>().enabled = false;
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .add_trauma(1.0);
        app.update();
        let t = app.world().get::<Transform>(e).unwrap();
        assert!(t.rotation.abs_diff_eq(Quat::IDENTITY, 1e-5));
    }

    #[test]
    fn clock_factor_composes_with_external_slowmo_and_pause() {
        let mut app = app_with_feel();
        app.update();
        // Simular cámara lenta de conducción externa (0,35) y cambios directos de otras pruebas.
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_relative_speed(0.35);
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .trigger_hitstop(0.08, 0.1);
        app.update();
        let r = app.world().resource::<Time<Virtual>>().relative_speed();
        assert!(
            (r - 0.035).abs() < 0.005,
            "0,35 externo × hitstop ≈ 0,035, obtenido {r}"
        );
        for _ in 0..20 {
            app.update();
        }
        let after = app.world().resource::<Time<Virtual>>().relative_speed();
        assert!(
            (after - 0.35).abs() < 1e-3,
            "debe volver al 0,35 externo, obtenido {after}"
        );
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_relative_speed(2.5);
        app.update();
        assert!((app.world().resource::<Time<Virtual>>().relative_speed() - 2.5).abs() < 1e-3);
    }

    #[test]
    fn postfx_component_added_only_while_active_and_disabled_master_restores() {
        let mut app = app_with_feel();
        app.update();
        let e = app
            .world_mut()
            .query_filtered::<Entity, With<MainCamera>>()
            .single(app.world())
            .unwrap();
        assert!(
            app.world().get::<FeelPostFx>(e).is_none(),
            "sin efectos no hay material en la cámara"
        );
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .trigger_preset("heavy_hit", None, 1.0, &CameraBasis::default());
        app.update();
        assert!(
            app.world().get::<FeelPostFx>(e).is_some(),
            "heavy_hit enciende post-FX"
        );
        app.world_mut().resource_mut::<Feel>().enabled = false;
        app.update();
        assert!(
            app.world().get::<FeelPostFx>(e).is_none(),
            "al apagar Feel se quita el material"
        );
        assert!((app.world().resource::<Time<Virtual>>().relative_speed() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn feel_audio_respects_mute_and_volume() {
        let mut app = app_with_feel();
        app.insert_resource(crate::sound::SoundBank::silent());
        app.world_mut()
            .resource_mut::<crate::sound::SoundBank>()
            .set_volume(0.4, false);
        assert!(
            (feel_audio_gain(Some(app.world().resource::<crate::sound::SoundBank>())) - 0.2).abs()
                < 1e-5
        );
        app.world_mut()
            .resource_mut::<crate::sound::SoundBank>()
            .set_volume(0.4, true);
        assert_eq!(
            feel_audio_gain(Some(app.world().resource::<crate::sound::SoundBank>())),
            0.0,
            "M silencia el zumbido de conmoción"
        );
        assert_eq!(feel_audio_gain(None), 0.35);
    }

    #[test]
    fn bloom_cone_is_bounded_and_off_when_zero() {
        let dir = Vec3::new(0.0, 0.2, -1.0).normalize();
        assert_eq!(apply_bloom(dir, 0.0, 123), dir);
        for seed in 0..500u64 {
            let d = apply_bloom(dir, 1.5, seed);
            let angle = d.angle_between(dir).to_degrees();
            assert!(
                angle <= 1.5 + 1e-3,
                "seed {seed}: ángulo {angle} fuera del cono"
            );
        }
        assert_eq!(apply_bloom(dir, 1.5, 42), apply_bloom(dir, 1.5, 42));
    }

    #[test]
    fn bullet_hit_triggers_hitstop_and_hurt_direction_points_right() {
        let mut app = app_with_feel();
        let target = app.world_mut().spawn_empty().id();
        app.world_mut()
            .resource_mut::<Messages<ShotFired>>()
            .write(ShotFired {
                kind: WeaponKind::Pistol,
                from: None,
            });
        app.world_mut()
            .resource_mut::<Messages<BulletHit>>()
            .write(BulletHit {
                pos: Vec3::ZERO,
                dir: Vec3::NEG_Z,
                target: Some(target),
                damage: 25.0,
                zone: 4.0,
            });
        app.update();
        assert!(
            app.world().resource::<Feel>().last.time_scale < 0.5,
            "acierto de bala activa hitstop breve"
        );
        // Daño desde la derecha de la cámara (cámara mira a -Z, derecha = +X).
        app.world_mut()
            .resource_mut::<Messages<PlayerHurt>>()
            .write(PlayerHurt {
                damage: 12.0,
                cause: "prueba",
                source: Some(Vec3::new(10.0, 2.0, 5.0)),
            });
        app.update();
        assert!(
            app.world().resource::<Feel>().last.postfx.dir_vector.x > 0.5,
            "arco apunta a la derecha"
        );
    }

    #[test]
    fn load_game_request_resets_feel_and_clock() {
        let mut app = app_with_feel();
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .trigger_hitstop(0.5, 0.1);
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .add_trauma(0.8);
        app.update();
        assert!(app.world().resource::<Time<Virtual>>().relative_speed() < 0.2);
        app.world_mut()
            .resource_mut::<Messages<LoadGameRequest>>()
            .write(LoadGameRequest);
        app.update();
        assert!((app.world().resource::<Time<Virtual>>().relative_speed() - 1.0).abs() < 1e-3);
        assert_eq!(app.world().resource::<Feel>().last.time_scale, 1.0);
    }

    #[test]
    fn driving_nitro_edge_and_landing_heave_fire() {
        let mut app = app_with_feel();
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .configure_comfort(1.0, false);
        let car = app
            .world_mut()
            .spawn((Vehicle::default(), LinearVelocity(Vec3::ZERO)))
            .id();
        app.world_mut().insert_resource(Driving(Some(car)));
        app.update();

        // Arranque de nitro: abre FOV y da trauma.
        app.world_mut().get_mut::<Vehicle>(car).unwrap().nitro_on = true;
        app.update();
        assert!(
            app.world().resource::<Feel>().last.trauma_01 > 0.05,
            "nitro da un golpe de feel"
        );

        // Salto de 0,35 s con caída a -8 m/s y aterrizaje.
        for _ in 0..22 {
            {
                let mut v = app.world_mut().get_mut::<Vehicle>(car).unwrap();
                v.nitro_on = false;
                v.grounded = [false; 4];
            }
            app.world_mut().get_mut::<LinearVelocity>(car).unwrap().0 = Vec3::new(0.0, -8.0, 0.0);
            app.update();
        }
        {
            let mut v = app.world_mut().get_mut::<Vehicle>(car).unwrap();
            v.grounded = [true, true, false, false];
        }
        app.world_mut().get_mut::<LinearVelocity>(car).unwrap().0 = Vec3::new(0.0, -1.0, 0.0);
        app.update();
        assert!(
            app.world().resource::<Feel>().last.trauma_01 > 0.1,
            "aterrizaje da compresión de trauma"
        );
    }

    #[test]
    fn high_speed_haptics_follow_threshold_ground_and_action_camera() {
        let mut app = app_with_feel();
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .configure_haptics(true, 1.0);
        app.insert_resource(crate::settings::Settings::default());
        let car = app
            .world_mut()
            .spawn((
                Vehicle::default(),
                VehicleSpec {
                    max_speed_ms: 56.0,
                    ..Default::default()
                },
                LinearVelocity(Vec3::ZERO),
            ))
            .id();
        {
            let mut v = app.world_mut().get_mut::<Vehicle>(car).unwrap();
            v.grounded = [true; 4];
            v.speed_ms = 50.0;
        }
        app.world_mut().insert_resource(Driving(Some(car)));
        app.update();
        let high = app.world().resource::<Feel>().last;
        assert!(
            high.haptic_high_freq > 0.05 && high.haptic_low_freq > 0.03,
            "alta velocidad: agudo {} grave {}",
            high.haptic_high_freq,
            high.haptic_low_freq
        );
        assert!((high.haptic_high_freq - 0.12).abs() < 1e-3, "{}", high.haptic_high_freq);
        assert!((high.haptic_low_freq - 0.07).abs() < 1e-3, "{}", high.haptic_low_freq);

        // Por debajo del 50 % de la velocidad máxima: a cero.
        app.world_mut().get_mut::<Vehicle>(car).unwrap().speed_ms = 20.0;
        app.update();
        let low = app.world().resource::<Feel>().last;
        assert!(
            low.haptic_high_freq < 1e-4 && low.haptic_low_freq < 1e-4,
            "bajo el umbral: {} / {}",
            low.haptic_high_freq,
            low.haptic_low_freq
        );

        // En el aire: a cero.
        {
            let mut v = app.world_mut().get_mut::<Vehicle>(car).unwrap();
            v.speed_ms = 50.0;
            v.grounded = [false; 4];
        }
        app.update();
        let air = app.world().resource::<Feel>().last;
        assert!(
            air.haptic_high_freq < 1e-4 && air.haptic_low_freq < 1e-4,
            "en el aire: {} / {}",
            air.haptic_high_freq,
            air.haptic_low_freq
        );

        // Con Cámara de acción = No: a cero.
        {
            let mut v = app.world_mut().get_mut::<Vehicle>(car).unwrap();
            v.grounded = [true; 4];
            v.speed_ms = 50.0;
        }
        app.world_mut().resource_mut::<crate::settings::Settings>().action_camera = false;
        app.update();
        let off = app.world().resource::<Feel>().last;
        assert!(
            off.haptic_high_freq < 1e-4 && off.haptic_low_freq < 1e-4,
            "cámara de acción apagada: {} / {}",
            off.haptic_high_freq,
            off.haptic_low_freq
        );

        // Al reactivarla vuelve el rumor; con los haptics apagados se corta.
        app.world_mut().resource_mut::<crate::settings::Settings>().action_camera = true;
        app.update();
        assert!(
            app.world().resource::<Feel>().last.haptic_high_freq > 0.05,
            "vuelve al reactivar"
        );
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .configure_haptics(false, 1.0);
        app.update();
        let muted = app.world().resource::<Feel>().last;
        assert_eq!(muted.haptic_high_freq, 0.0);
        assert_eq!(muted.haptic_low_freq, 0.0);
    }

    fn camera_entity(app: &mut App) -> Entity {
        app.world_mut()
            .query_filtered::<Entity, With<MainCamera>>()
            .single(app.world())
            .unwrap()
    }

    #[test]
    fn stance_vignette_follows_resource_and_respects_master_toggle() {
        let mut app = app_with_feel();
        let e = camera_entity(&mut app);
        app.world_mut().resource_mut::<StanceVignette>().0 = CROUCH_VIGNETTE;
        app.update();
        app.update();
        let f = app.world().resource::<Feel>();
        assert!(
            (f.last.postfx.vignette - CROUCH_VIGNETTE).abs() < 1e-3,
            "viñeta de agacharse: {}",
            f.last.postfx.vignette
        );
        let fx = app
            .world()
            .get::<FeelPostFx>(e)
            .expect("FeelPostFx presente con viñeta de postura");
        assert!((fx.vignette.x - CROUCH_VIGNETTE).abs() < 1e-3);

        app.world_mut().resource_mut::<StanceVignette>().0 = 0.0;
        app.update();
        assert_eq!(app.world().resource::<Feel>().last.postfx.vignette, 0.0);
        assert!(app.world().get::<FeelPostFx>(e).is_none());

        app.world_mut().resource_mut::<StanceVignette>().0 = CROUCH_VIGNETTE;
        app.world_mut().resource_mut::<Feel>().enabled = false;
        app.update();
        assert_eq!(app.world().resource::<Feel>().last.postfx.vignette, 0.0);
        assert!(app.world().get::<FeelPostFx>(e).is_none());
    }

    #[test]
    fn ads_vignette_follows_aim_and_cancels_when_scoped() {
        let mut app = app_with_feel();
        let e = camera_entity(&mut app);
        app.update();
        assert_eq!(app.world().resource::<Feel>().last.postfx.vignette, 0.0);
        assert!(app.world().get::<FeelPostFx>(e).is_none());

        app.world_mut()
            .insert_resource(crate::weapon::GripState::test_with_aim(1.0));
        app.update();
        let f = app.world().resource::<Feel>();
        assert!(
            (f.last.postfx.vignette - ADS_VIGNETTE_STRENGTH).abs() < 1e-3,
            "viñeta ADS: {}",
            f.last.postfx.vignette
        );
        assert!(app.world().get::<FeelPostFx>(e).is_some());

        let mut scope = crate::scope::ScopeView::default();
        scope.active = true;
        app.world_mut().insert_resource(scope);
        app.update();
        assert_eq!(app.world().resource::<Feel>().last.postfx.vignette, 0.0);
        assert!(app.world().get::<FeelPostFx>(e).is_none());

        app.world_mut().insert_resource(crate::scope::ScopeView::default());
        app.world_mut()
            .insert_resource(crate::weapon::GripState::test_with_aim(0.0));
        app.update();
        assert_eq!(app.world().resource::<Feel>().last.postfx.vignette, 0.0);
        assert!(app.world().get::<FeelPostFx>(e).is_none());
    }

    #[test]
    fn crouch_weight_feeds_stance_vignette() {
        let mut app = app_with_feel();
        let e = camera_entity(&mut app);
        app.insert_resource(crate::player::Crouching {
            on: true,
            weight: 0.5,
        });
        app.update();
        let wx = 0.5 * CROUCH_VIGNETTE;
        let f = app.world().resource::<Feel>();
        assert!(
            (f.last.postfx.vignette - wx).abs() < 1e-3,
            "mitad de agachado: {} vs {wx}",
            f.last.postfx.vignette
        );
        assert!((app.world().resource::<StanceVignette>().0 - wx).abs() < 1e-6);
        assert!(app.world().get::<FeelPostFx>(e).is_some());

        app.world_mut().resource_mut::<crate::player::Crouching>().weight = 1.0;
        app.update();
        let full = app.world().resource::<Feel>().last.postfx.vignette;
        assert!(
            (full - CROUCH_VIGNETTE).abs() < 1e-3,
            "agachado completo: {full}"
        );

        app.world_mut().resource_mut::<crate::player::Crouching>().weight = 0.0;
        app.update();
        assert_eq!(app.world().resource::<Feel>().last.postfx.vignette, 0.0);
        assert!(app.world().get::<FeelPostFx>(e).is_none());
    }

    fn landing_peak_radial_blur(fall_speed: f32) -> (f32, bool) {
        let mut app = app_with_feel();
        app.world_mut()
            .resource_mut::<Feel>()
            .runtime
            .configure_comfort(1.0, false);
        let car = app
            .world_mut()
            .spawn((Vehicle::default(), LinearVelocity(Vec3::ZERO)))
            .id();
        app.world_mut().insert_resource(Driving(Some(car)));
        app.update();
        let cam = camera_entity(&mut app);
        for _ in 0..22 {
            app.world_mut().get_mut::<Vehicle>(car).unwrap().grounded = [false; 4];
            app.world_mut().get_mut::<LinearVelocity>(car).unwrap().0 =
                Vec3::new(0.0, -fall_speed, 0.0);
            app.update();
        }
        app.world_mut().get_mut::<Vehicle>(car).unwrap().grounded = [true, true, false, false];
        app.world_mut().get_mut::<LinearVelocity>(car).unwrap().0 = Vec3::new(0.0, -1.0, 0.0);
        app.update();
        let mut peak = app.world().resource::<Feel>().last.postfx.radial_blur;
        let mut fx_seen = app.world().get::<FeelPostFx>(cam).is_some();
        for _ in 0..4 {
            app.update();
            peak = peak.max(app.world().resource::<Feel>().last.postfx.radial_blur);
            fx_seen |= app.world().get::<FeelPostFx>(cam).is_some();
        }
        (peak, fx_seen)
    }

    #[test]
    fn hard_landing_scales_radial_blur_with_impact() {
        let speeds = [2.0, 5.0, 7.75, 10.0, 12.0];
        let peaks: Vec<f32> = speeds
            .iter()
            .map(|&s| landing_peak_radial_blur(s).0)
            .collect();
        assert_eq!(peaks[0], 0.0, "aterrizaje suave sin blur radial");
        for pair in peaks.windows(2) {
            assert!(
                pair[0] <= pair[1] + 1e-6,
                "monótono con la dureza: {peaks:?}"
            );
        }
        let medium = peaks[2];
        let hard = peaks[4];
        assert!(medium > 0.0, "aterrizaje medio con blur: {medium}");
        assert!(medium < hard, "medio {medium} menor que duro {hard}");
        assert!(
            (hard - 0.30).abs() < 0.05,
            "aterrizaje duro ≈ 0.30: {hard}"
        );
        let (_, hard_fx) = landing_peak_radial_blur(12.0);
        assert!(hard_fx, "FeelPostFx presente en aterrizaje duro");
    }

    #[test]
    fn slow_motion_resource_does_not_conflict() {
        let mut app = app_with_feel();
        app.init_resource::<crate::boost::SlowMotion>();
        app.world_mut()
            .resource_mut::<crate::boost::SlowMotion>()
            .rate = 0.35;
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_relative_speed(0.35);
        app.update();
        assert!(app.world().resource::<Time<Virtual>>().relative_speed() > 0.0);
    }
}
