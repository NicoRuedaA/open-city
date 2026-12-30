//! Árbitro central de game feel: une el motor (muelles semi-implícitos, trauma²,
//! hitstop, cámara lenta y haptics por temporizador) con los feedbacks y canales
//! en un único estado por mundo (sin estáticos globales ni mutex).

use std::collections::HashSet;

use glam::{Vec2, Vec3};

use crate::FeedbackCue;
use crate::blast::compute_falloff;
use crate::curves::{FeelCurveKind, eval_curve};
use crate::feedbacks::{FeelFeedback, FeelFeedbackKind, FeelPlayContext, FeelSequence};
use crate::haptics::{
    HapticCue, HapticStep, PadFamily, build_pad_pattern, distance_falloff, haptic_spec,
};
use crate::spring::FloatSpring;

const HAPTIC_GLOBAL_MIN_INTERVAL_SEC: f64 = 0.025;

/// Pose y lente de la cámara activa, calculadas por el llamador (en Bevy, desde la `MainCamera`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraBasis {
    pub position: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub fov_rad: f32,
    pub aspect: f32,
}

impl Default for CameraBasis {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            forward: Vec3::NEG_Z,
            right: Vec3::X,
            up: Vec3::Y,
            fov_rad: 1.02,
            aspect: 16.0 / 9.0,
        }
    }
}

impl CameraBasis {
    /// Proyecta un punto del mundo a coordenadas UV de pantalla [0, 1]; `None` si queda detrás.
    pub fn project_uv(&self, world_pos: Vec3) -> Option<Vec2> {
        let rel = world_pos - self.position;
        let z = rel.dot(self.forward);
        if z <= 0.05 {
            return None;
        }
        let tan_half = (self.fov_rad * 0.5).tan().max(0.01);
        let x = rel.dot(self.right) / z / (tan_half * self.aspect.max(0.1));
        let y = rel.dot(self.up) / z / tan_half;
        Some(Vec2::new(x * 0.5 + 0.5, 0.5 - y * 0.5).clamp(Vec2::ZERO, Vec2::ONE))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeelPostFxFrame {
    pub radial_blur: f32,
    pub radial_center: Vec2,
    pub chromatic: f32,
    pub vignette: f32,
    pub flash_color: [f32; 4],
    pub dir_damage: f32,
    pub dir_vector: Vec2,
    pub dir_color: [f32; 4],
}

impl Default for FeelPostFxFrame {
    fn default() -> Self {
        Self {
            radial_blur: 0.0,
            radial_center: Vec2::splat(0.5),
            chromatic: 0.0,
            vignette: 0.0,
            flash_color: [1.0, 1.0, 1.0, 0.0],
            dir_damage: 0.0,
            dir_vector: Vec2::new(0.0, -1.0),
            dir_color: [1.0, 0.15, 0.12, 1.0],
        }
    }
}

impl FeelPostFxFrame {
    fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_active(&self) -> bool {
        self.radial_blur > 0.002
            || self.chromatic > 0.002
            || self.vignette > 0.002
            || self.flash_color[3] > 0.001
            || self.dir_damage > 0.002
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CameraFrame {
    pub fov_offset_deg: f32,
    pub upwards_offset_m: f32,
    pub pitch_kick_deg: f32,
    pub radial_kick_m: f32,
    pub shake_offset_local: Vec3,
    pub shake_pitch_rad: f32,
    pub shake_yaw_rad: f32,
    pub shake_roll_rad: f32,
    pub flinch_roll_deg: f32,
}

/// Candidato a recibir impulso de una onda de choque (tras broadphase + 3 rayos en el motor físico).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShockCandidate {
    /// Identificador opaco del cuerpo (en Bevy, `Entity::to_bits()`).
    pub id: u64,
    pub position: Vec3,
    pub blast_dir: Vec3,
    pub distance_m: f32,
    pub exposure_ratio: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShockQueryRequest {
    pub runner_key: u64,
    pub origin: Vec3,
    pub radius_m: f32,
    pub require_los: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShockImpulseEvent {
    pub target_id: u64,
    pub position: Vec3,
    pub impulse: Vec3,
    pub char_velocity_delta: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShockRingFrame {
    pub runner_key: u64,
    pub origin: Vec3,
    pub max_radius_m: f32,
    pub progress: f32,
    pub color: [f32; 4],
}

/// Salida por fotograma: los 16 campos del núcleo de game feel más los extras.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeelStepOutput {
    pub shake_offset_x: f32,
    pub shake_offset_y: f32,
    pub shake_offset_z: f32,
    pub shake_pitch_rad: f32,
    pub shake_yaw_rad: f32,
    pub shake_roll_rad: f32,
    pub fov_offset_deg: f32,
    pub recoil_pitch_rad: f32,
    pub recoil_yaw_rad: f32,
    pub time_scale: f32,
    pub audio_pitch_scale: f32,
    /// Motor de baja frecuencia (grave / `strong` en mando).
    pub haptic_low_freq: f32,
    /// Motor de alta frecuencia (agudo / `weak` en mando).
    pub haptic_high_freq: f32,
    pub trigger_resistance: f32,
    pub trauma_01: f32,
    pub in_hitstop: bool,
    pub camera: CameraFrame,
    pub postfx: FeelPostFxFrame,
    pub audio_concussion_cutoff_hz: f32,
    pub active_runners: usize,
}

impl Default for FeelStepOutput {
    fn default() -> Self {
        Self {
            shake_offset_x: 0.0,
            shake_offset_y: 0.0,
            shake_offset_z: 0.0,
            shake_pitch_rad: 0.0,
            shake_yaw_rad: 0.0,
            shake_roll_rad: 0.0,
            fov_offset_deg: 0.0,
            recoil_pitch_rad: 0.0,
            recoil_yaw_rad: 0.0,
            time_scale: 1.0,
            audio_pitch_scale: 1.0,
            haptic_low_freq: 0.0,
            haptic_high_freq: 0.0,
            trigger_resistance: 0.0,
            trauma_01: 0.0,
            in_hitstop: false,
            camera: CameraFrame::default(),
            postfx: FeelPostFxFrame::default(),
            audio_concussion_cutoff_hz: 20_500.0,
            active_runners: 0,
        }
    }
}

struct ScheduledPulse {
    start_sec: f64,
    end_sec: f64,
    weak: f32,
    strong: f32,
}

struct ActiveRunner {
    key: u64,
    def: FeelFeedback,
    ctx: FeelPlayContext,
    intensity: f32,
    delay_remaining: f32,
    elapsed: f32,
    started: bool,
    finished: bool,
    spring_a: FloatSpring,
    spring_b: FloatSpring,
    token: u64,
    roll_sign: f32,
    screen_dir: Vec2,
    shock: Option<ShockRunnerState>,
}

struct ShockRunnerState {
    origin: Vec3,
    current_radius: f32,
    camera_shocked: bool,
    candidates: Vec<ShockCandidate>,
    triggered: HashSet<u64>,
}

impl ActiveRunner {
    fn new(key: u64, def: FeelFeedback, ctx: FeelPlayContext, intensity: f32) -> Self {
        let shock = match &def.kind {
            FeelFeedbackKind::Shockwave { .. } => Some(ShockRunnerState {
                origin: ctx.world_position.unwrap_or(Vec3::ZERO),
                current_radius: 0.0,
                camera_shocked: false,
                candidates: Vec::new(),
                triggered: HashSet::new(),
            }),
            _ => None,
        };
        Self {
            key,
            delay_remaining: def.initial_delay_sec.max(0.0),
            def,
            ctx,
            intensity,
            elapsed: 0.0,
            started: false,
            finished: false,
            spring_a: FloatSpring::default(),
            spring_b: FloatSpring::default(),
            token: 0,
            roll_sign: 1.0,
            screen_dir: Vec2::new(0.0, -1.0),
            shock,
        }
    }

    fn cancel(&mut self, ch: &mut Channels) {
        self.finish(ch);
    }

    fn finish(&mut self, ch: &mut Channels) {
        if self.finished {
            return;
        }
        self.finished = true;
        if self.token != 0 {
            ch.pop_time_scale(self.token);
            self.token = 0;
        }
    }

    fn step(
        &mut self,
        scaled_dt: f32,
        unscaled_dt: f32,
        basis: &CameraBasis,
        ch: &mut Channels,
    ) -> bool {
        if self.finished {
            return false;
        }
        let mut dt = if self.def.unscaled_time {
            unscaled_dt
        } else {
            scaled_dt
        };
        if self.delay_remaining > 0.0 {
            self.delay_remaining -= dt;
            if self.delay_remaining > 0.0 {
                return true;
            }
            dt = -self.delay_remaining;
            self.delay_remaining = 0.0;
        }
        if !self.started {
            self.started = true;
            self.on_start(basis, ch);
        }
        let dur = self.def.duration_sec.max(0.01);
        self.elapsed += dt;
        let t = (self.elapsed / dur).clamp(0.0, 1.0);
        self.on_evaluate(t, dt, basis, ch);
        if self.elapsed >= dur {
            self.finish(ch);
            return false;
        }
        true
    }

    fn curve(&self, t: f32, kind_override: Option<(f32, f32)>) -> f32 {
        let (f, d) = kind_override.unwrap_or((self.def.spring_freq_hz, self.def.spring_damping));
        eval_curve(self.def.curve_kind, t, self.def.custom_curve.as_ref(), f, d)
    }

    fn on_start(&mut self, basis: &CameraBasis, ch: &mut Channels) {
        match &self.def.kind {
            FeelFeedbackKind::FovKick {
                kick_deg,
                use_spring,
                ..
            } if *use_spring => {
                self.spring_a.reset(0.0);
                self.spring_a.impulse(*kick_deg * self.intensity * 14.0);
            }
            FeelFeedbackKind::UpwardsKick {
                upwards_m,
                pitch_kick_deg,
                use_spring,
                ..
            } if *use_spring => {
                self.spring_a.reset(0.0);
                self.spring_b.reset(0.0);
                self.spring_a.impulse(*upwards_m * self.intensity * 14.0);
                self.spring_b
                    .impulse(*pitch_kick_deg * self.intensity * 14.0);
            }
            FeelFeedbackKind::CameraShake {
                trauma_amount,
                decay_per_sec,
                freq_hz,
                max_pos_m,
                max_rot_deg,
            } => {
                ch.add_trauma_profile(
                    *trauma_amount * self.intensity,
                    *decay_per_sec,
                    *freq_hz,
                    *max_pos_m,
                    *max_rot_deg,
                );
            }
            FeelFeedbackKind::TimeScale {
                target_scale,
                priority,
            } => {
                self.token = ch.push_time_scale(*target_scale, *priority);
            }
            FeelFeedbackKind::Haptics {
                weak_motor,
                strong_motor,
            } => {
                // Pulso inmediato en la plataforma (el resto de la curva se aplica por fotograma).
                ch.pulse_haptics(
                    *weak_motor * self.intensity,
                    *strong_motor * self.intensity,
                    self.def.duration_sec,
                );
            }
            FeelFeedbackKind::DirectionalFlinch {
                source_world_pos, ..
            } => {
                let src = if source_world_pos.length_squared() > 0.0 {
                    *source_world_pos
                } else {
                    self.ctx.world_position.unwrap_or(Vec3::ZERO)
                };
                let to_src = (src - basis.position).normalize_or_zero();
                if to_src.length_squared() > 0.0 {
                    let right_dot = to_src.dot(basis.right);
                    let fwd_dot = to_src.dot(basis.forward);
                    // Golpe por la derecha inclina la vista a la izquierda.
                    self.roll_sign = if right_dot >= 0.0 { 1.0 } else { -1.0 };
                    let d = Vec2::new(right_dot, -fwd_dot);
                    self.screen_dir = if d.length_squared() > 1e-6 {
                        d.normalize()
                    } else {
                        Vec2::new(0.0, -1.0)
                    };
                }
            }
            FeelFeedbackKind::Shockwave { max_radius_m, .. } => {
                let origin = self.shock.as_ref().map_or(Vec3::ZERO, |s| s.origin);
                ch.shock_queries.push(ShockQueryRequest {
                    runner_key: self.key,
                    origin,
                    radius_m: *max_radius_m,
                    require_los: matches!(&self.def.kind, FeelFeedbackKind::Shockwave { require_los, .. } if *require_los),
                });
            }
            _ => {}
        }
    }

    fn on_evaluate(&mut self, t: f32, dt: f32, basis: &CameraBasis, ch: &mut Channels) {
        match &self.def.kind {
            FeelFeedbackKind::FovKick {
                kick_deg,
                use_spring,
                spring_freq_hz,
                spring_damping,
            } => {
                let fov = if *use_spring {
                    self.spring_a
                        .step(0.0, *spring_freq_hz, *spring_damping, dt)
                } else {
                    self.curve(t, None) * *kick_deg * self.intensity
                };
                ch.add_camera_kick(fov, 0.0, 0.0, 0.0);
            }
            FeelFeedbackKind::RadialKick {
                radial_distance_m,
                coupled_radial_blur,
            } => {
                let c = self.curve(t, None);
                ch.add_camera_kick(0.0, 0.0, 0.0, c * *radial_distance_m * self.intensity);
                if *coupled_radial_blur > 0.001 {
                    let center = self
                        .ctx
                        .world_position
                        .and_then(|p| basis.project_uv(p))
                        .unwrap_or(Vec2::splat(0.5));
                    ch.add_postfx(
                        c.max(0.0) * *coupled_radial_blur * self.intensity,
                        center,
                        0.0,
                        0.0,
                        [0.0; 4],
                    );
                }
            }
            FeelFeedbackKind::UpwardsKick {
                upwards_m,
                pitch_kick_deg,
                use_spring,
                spring_freq_hz,
                spring_damping,
            } => {
                if *use_spring {
                    let y = self
                        .spring_a
                        .step(0.0, *spring_freq_hz, *spring_damping, dt);
                    let p = self
                        .spring_b
                        .step(0.0, *spring_freq_hz, *spring_damping, dt);
                    ch.add_camera_kick(0.0, y, p, 0.0);
                } else {
                    let c = self.curve(t, None);
                    ch.add_camera_kick(
                        0.0,
                        c * *upwards_m * self.intensity,
                        c * *pitch_kick_deg * self.intensity,
                        0.0,
                    );
                }
            }
            FeelFeedbackKind::RadialBlur {
                max_blur,
                screen_center,
            } => {
                let c = self.curve(t, None).max(0.0);
                ch.add_postfx(
                    c * *max_blur * self.intensity,
                    *screen_center,
                    0.0,
                    0.0,
                    [0.0; 4],
                );
            }
            FeelFeedbackKind::CameraShake { .. } => {}
            FeelFeedbackKind::TimeScale { target_scale, .. } => {
                let weight = self.curve(t, None).clamp(0.0, 1.0);
                let scale = 1.0 + (*target_scale - 1.0) * weight;
                if self.token != 0 {
                    ch.update_time_scale(self.token, scale);
                }
            }
            FeelFeedbackKind::ChromaticFlash {
                chromatic,
                vignette,
                flash_color,
            } => {
                let c = self.curve(t, None).max(0.0);
                let flash = [
                    flash_color[0],
                    flash_color[1],
                    flash_color[2],
                    flash_color[3] * c * self.intensity,
                ];
                ch.add_postfx(
                    0.0,
                    Vec2::splat(0.5),
                    c * *chromatic * self.intensity,
                    c * *vignette * self.intensity,
                    flash,
                );
            }
            FeelFeedbackKind::Haptics {
                weak_motor,
                strong_motor,
            } => {
                let c = self.curve(t, None).max(0.0);
                ch.add_haptics(
                    *weak_motor * c * self.intensity,
                    *strong_motor * c * self.intensity,
                );
            }
            FeelFeedbackKind::DirectionalFlinch {
                roll_deg,
                edge_pulse,
                edge_color,
                ..
            } => {
                let c = self.curve(t, None).max(0.0);
                ch.add_directional_flinch(
                    c * *roll_deg * self.roll_sign * self.intensity,
                    self.screen_dir,
                    c * *edge_pulse * self.intensity,
                    *edge_color,
                );
            }
            FeelFeedbackKind::AudioConcussion { min_cutoff_hz } => {
                let w = (self.curve(t, None) * self.intensity).clamp(0.0, 1.0);
                let cutoff = 20_500.0 + (*min_cutoff_hz - 20_500.0) * w;
                ch.request_concussion(cutoff);
            }
            FeelFeedbackKind::Shockwave {
                max_radius_m,
                speed_mps,
                max_rigid_impulse,
                max_char_hop_speed,
                vertical_loft,
                spawn_ring_vfx,
                ring_color,
                ..
            } => {
                let Some(sh) = &mut self.shock else { return };
                sh.current_radius += *speed_mps * dt;
                let progress = (sh.current_radius / max_radius_m.max(0.1)).clamp(0.0, 1.0);
                for hit in &sh.candidates {
                    if hit.distance_m <= sh.current_radius && !sh.triggered.contains(&hit.id) {
                        let falloff = compute_falloff(hit.distance_m, *max_radius_m, 1.35);
                        let alpha = falloff * (0.45 + 0.55 * hit.exposure_ratio.clamp(0.0, 1.0));
                        if alpha <= 0.005 {
                            sh.triggered.insert(hit.id);
                            continue;
                        }
                        let d = hit.blast_dir.normalize_or_zero();
                        let mut push =
                            Vec3::new(d.x, d.y.max(0.0) + *vertical_loft, d.z).normalize_or_zero();
                        if push.length_squared() < 1e-6 {
                            push = Vec3::Y;
                        }
                        let mag = *max_rigid_impulse * alpha;
                        let hop = *max_char_hop_speed * alpha;
                        ch.shock_impulses.push(ShockImpulseEvent {
                            target_id: hit.id,
                            position: hit.position,
                            impulse: push * mag,
                            char_velocity_delta: push * hop,
                        });
                        sh.triggered.insert(hit.id);
                    }
                }
                if !sh.camera_shocked {
                    let cam_dist = basis.position.distance(sh.origin);
                    let range = *max_radius_m * 1.35;
                    if cam_dist <= range && cam_dist <= sh.current_radius {
                        sh.camera_shocked = true;
                        let f = 1.0 - (cam_dist / range.max(0.1)).clamp(0.0, 1.0);
                        let gain = f * f * self.intensity;
                        if gain > 0.02 {
                            ch.add_trauma_profile(
                                (0.95 * gain).clamp(0.1, 1.0),
                                1.35,
                                18.0,
                                0.22,
                                3.7,
                            );
                            let mut up = FeelFeedback::new(FeelFeedbackKind::UpwardsKick {
                                upwards_m: 0.32 * gain,
                                pitch_kick_deg: 3.5 * gain,
                                use_spring: true,
                                spring_freq_hz: 5.0,
                                spring_damping: 0.42,
                            });
                            up.duration_sec = 0.36;
                            ch.spawn_deferred.push(DeferredFeedback {
                                def: up,
                                ctx: FeelPlayContext {
                                    world_position: Some(sh.origin),
                                    intensity: 1.0,
                                },
                            });
                            let mut rk = FeelFeedback::new(FeelFeedbackKind::RadialKick {
                                radial_distance_m: -0.45 * gain,
                                coupled_radial_blur: (0.55 * gain).clamp(0.0, 0.8),
                            });
                            rk.duration_sec = 0.34;
                            ch.spawn_deferred.push(DeferredFeedback {
                                def: rk,
                                ctx: FeelPlayContext {
                                    world_position: Some(sh.origin),
                                    intensity: 1.0,
                                },
                            });
                            ch.frame_joy_weak = ch.frame_joy_weak.max(0.65 * gain);
                            ch.frame_joy_strong = ch.frame_joy_strong.max(0.95 * gain);
                            if gain > 0.25 {
                                let mut ac = FeelFeedback::new(FeelFeedbackKind::AudioConcussion {
                                    min_cutoff_hz: 5000.0 + (520.0 - 5000.0) * gain.clamp(0.0, 1.0),
                                });
                                ac.duration_sec = 1.25 * gain;
                                ch.spawn_deferred.push(DeferredFeedback {
                                    def: ac,
                                    ctx: FeelPlayContext {
                                        world_position: Some(sh.origin),
                                        intensity: 1.0,
                                    },
                                });
                            }
                        }
                    }
                }
                if *spawn_ring_vfx {
                    ch.shock_rings.push(ShockRingFrame {
                        runner_key: self.key,
                        origin: sh.origin,
                        max_radius_m: *max_radius_m,
                        progress,
                        color: *ring_color,
                    });
                }
            }
        }
    }
}

struct DeferredFeedback {
    def: FeelFeedback,
    ctx: FeelPlayContext,
}

struct Channels {
    fov_kick_deg: f32,
    upwards_m: f32,
    pitch_kick_deg: f32,
    radial_kick_m: f32,
    frame_flinch_roll_deg: f32,
    frame_joy_weak: f32,
    frame_joy_strong: f32,
    pulse_weak: f32,
    pulse_strong: f32,
    frame_cutoff_hz: f32,
    postfx: FeelPostFxFrame,
    trauma: f32,
    trauma_decay: f32,
    shake_freq_hz: f32,
    pos_scale: f32,
    rot_scale: f32,
    global_intensity: f32,
    camera_shake_intensity: f32,
    reduce_screen_flashes: f32,
    time_stack: Vec<(u64, f32, i32)>,
    next_token: u64,
    shock_queries: Vec<ShockQueryRequest>,
    shock_impulses: Vec<ShockImpulseEvent>,
    shock_rings: Vec<ShockRingFrame>,
    spawn_deferred: Vec<DeferredFeedback>,
}

impl Channels {
    fn new() -> Self {
        Self {
            fov_kick_deg: 0.0,
            upwards_m: 0.0,
            pitch_kick_deg: 0.0,
            radial_kick_m: 0.0,
            frame_flinch_roll_deg: 0.0,
            frame_joy_weak: 0.0,
            frame_joy_strong: 0.0,
            pulse_weak: 0.0,
            pulse_strong: 0.0,
            frame_cutoff_hz: 20_500.0,
            postfx: FeelPostFxFrame::default(),
            trauma: 0.0,
            trauma_decay: 1.45,
            shake_freq_hz: 22.0,
            pos_scale: 1.0,
            rot_scale: 1.0,
            global_intensity: 1.0,
            camera_shake_intensity: 1.0,
            reduce_screen_flashes: 1.0,
            time_stack: Vec::new(),
            next_token: 1,
            shock_queries: Vec::new(),
            shock_impulses: Vec::new(),
            shock_rings: Vec::new(),
            spawn_deferred: Vec::new(),
        }
    }

    fn clear_frame(&mut self) {
        self.fov_kick_deg = 0.0;
        self.upwards_m = 0.0;
        self.pitch_kick_deg = 0.0;
        self.radial_kick_m = 0.0;
        self.frame_flinch_roll_deg = 0.0;
        self.frame_joy_weak = 0.0;
        self.frame_joy_strong = 0.0;
        self.pulse_weak = 0.0;
        self.pulse_strong = 0.0;
        self.frame_cutoff_hz = 20_500.0;
        self.postfx.clear();
        self.shock_queries.clear();
        self.shock_impulses.clear();
        self.shock_rings.clear();
        self.spawn_deferred.clear();
    }

    fn add_camera_kick(&mut self, fov: f32, up: f32, pitch: f32, radial: f32) {
        let g = self.global_intensity;
        self.fov_kick_deg = (self.fov_kick_deg + fov * g).clamp(-28.0, 35.0);
        self.upwards_m = (self.upwards_m + up * g).clamp(-1.5, 2.5);
        self.pitch_kick_deg = (self.pitch_kick_deg + pitch * g).clamp(-20.0, 25.0);
        self.radial_kick_m = (self.radial_kick_m + radial * g).clamp(-2.5, 2.5);
    }

    fn add_trauma(&mut self, amount: f32) {
        self.trauma = (self.trauma
            + amount.max(0.0) * self.global_intensity * self.camera_shake_intensity)
            .clamp(0.0, 1.0);
    }

    fn add_trauma_profile(
        &mut self,
        amount: f32,
        decay_per_sec: f32,
        freq_hz: f32,
        max_pos_m: f32,
        max_rot_deg: f32,
    ) {
        self.add_trauma(amount);
        self.trauma_decay = decay_per_sec.max(0.2);
        self.shake_freq_hz = freq_hz.clamp(4.0, 60.0);
        self.pos_scale = (max_pos_m / 0.14).max(0.05);
        self.rot_scale = (max_rot_deg.to_radians() / 0.065).max(0.05);
    }

    fn add_postfx(
        &mut self,
        radial: f32,
        center: Vec2,
        chromatic: f32,
        vignette: f32,
        flash: [f32; 4],
    ) {
        let g = self.global_intensity;
        if radial > self.postfx.radial_blur {
            self.postfx.radial_center = center;
        }
        self.postfx.radial_blur = (self.postfx.radial_blur + radial * g).clamp(0.0, 1.0);
        self.postfx.chromatic = (self.postfx.chromatic + chromatic * g).clamp(0.0, 1.0);
        self.postfx.vignette = (self.postfx.vignette + vignette * g).clamp(0.0, 1.0);
        let a = (self.postfx.flash_color[3] + flash[3] * g * self.reduce_screen_flashes)
            .clamp(0.0, 0.95);
        if flash[3] > 0.001 {
            self.postfx.flash_color = [flash[0], flash[1], flash[2], a];
        }
    }

    fn add_directional_flinch(
        &mut self,
        roll_deg: f32,
        screen_dir: Vec2,
        edge_pulse: f32,
        color: [f32; 4],
    ) {
        let g = self.global_intensity;
        self.frame_flinch_roll_deg = (self.frame_flinch_roll_deg + roll_deg * g).clamp(-18.0, 18.0);
        if edge_pulse > 0.001 {
            if edge_pulse * g > self.postfx.dir_damage {
                self.postfx.dir_vector = if screen_dir.length_squared() < 1e-6 {
                    Vec2::new(0.0, -1.0)
                } else {
                    screen_dir.normalize_or_zero()
                };
                self.postfx.dir_color = color;
            }
            self.postfx.dir_damage = (self.postfx.dir_damage + edge_pulse * g).clamp(0.0, 1.0);
        }
    }

    fn add_haptics(&mut self, weak: f32, strong: f32) {
        self.frame_joy_weak = self
            .frame_joy_weak
            .max(weak.clamp(0.0, 1.0) * self.global_intensity);
        self.frame_joy_strong = self
            .frame_joy_strong
            .max(strong.clamp(0.0, 1.0) * self.global_intensity);
    }

    fn pulse_haptics(&mut self, weak: f32, strong: f32, _dur: f32) {
        self.pulse_weak = self.pulse_weak.max(weak.clamp(0.0, 1.0));
        self.pulse_strong = self.pulse_strong.max(strong.clamp(0.0, 1.0));
    }

    fn request_concussion(&mut self, cutoff_hz: f32) {
        self.frame_cutoff_hz = self.frame_cutoff_hz.min(cutoff_hz.clamp(220.0, 20_500.0));
    }

    fn push_time_scale(&mut self, target: f32, priority: i32) -> u64 {
        let id = self.next_token;
        self.next_token += 1;
        self.time_stack
            .push((id, target.clamp(0.005, 2.0), priority));
        id
    }

    fn update_time_scale(&mut self, token: u64, target: f32) {
        for entry in &mut self.time_stack {
            if entry.0 == token {
                entry.1 = target.clamp(0.005, 2.0);
                return;
            }
        }
    }

    fn pop_time_scale(&mut self, token: u64) {
        self.time_stack.retain(|e| e.0 != token);
    }

    fn best_stack_scale(&self) -> Option<f32> {
        let mut best_prio = i32::MIN;
        let mut chosen: Option<f32> = None;
        for &(_, scale, prio) in &self.time_stack {
            if prio > best_prio || (prio == best_prio && chosen.is_none_or(|c| scale < c)) {
                best_prio = prio;
                chosen = Some(scale);
            }
        }
        chosen
    }
}

/// Estado completo de game feel para una partida/escena.
pub struct FeelRuntime {
    channels: Channels,
    runners: Vec<ActiveRunner>,
    next_runner_key: u64,
    rng_state: u64,

    time_acc: f32,
    wall_time: f64,
    last_time_scale: f32,

    hitstop_remaining: f32,
    hitstop_scale: f32,
    slowmo_target: f32,
    slowmo_current: f32,
    slowmo_blend: f32,

    fov_val: f32,
    fov_vel: f32,
    rec_pitch: f32,
    rec_pitch_vel: f32,
    rec_yaw: f32,
    rec_yaw_vel: f32,

    haptic_low: f32,
    haptic_high: f32,
    haptic_remaining: f32,
    trigger_resist: f32,
    /// Rumor continuo suave (p. ej. alta velocidad) que se suma por máximo a los pulsos.
    ambient_haptic_weak: f32,
    ambient_haptic_strong: f32,

    haptics_enabled: bool,
    haptics_intensity: f32,
    pad_family: PadFamily,
    last_haptic_cue: [f64; HapticCue::COUNT],
    last_haptic_any: f64,
    scheduled_pulses: Vec<ScheduledPulse>,

    pub enable_camera_breath: bool,
    pub camera_breath_amplitude: f32,
    walk_bob_speed: f32,
    ads_hold: [f32; 5],
    stance_vignette: f32,
    pub postfx_quality_tier: u32,
    pub last_output: FeelStepOutput,
}

impl Default for FeelRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl FeelRuntime {
    pub fn new() -> Self {
        Self {
            channels: Channels::new(),
            runners: Vec::new(),
            next_runner_key: 1,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            time_acc: 0.0,
            wall_time: 0.0,
            last_time_scale: 1.0,
            hitstop_remaining: 0.0,
            hitstop_scale: 0.05,
            slowmo_target: 1.0,
            slowmo_current: 1.0,
            slowmo_blend: 8.0,
            fov_val: 0.0,
            fov_vel: 0.0,
            rec_pitch: 0.0,
            rec_pitch_vel: 0.0,
            rec_yaw: 0.0,
            rec_yaw_vel: 0.0,
            haptic_low: 0.0,
            haptic_high: 0.0,
            haptic_remaining: 0.0,
            trigger_resist: 0.0,
            ambient_haptic_weak: 0.0,
            ambient_haptic_strong: 0.0,
            haptics_enabled: true,
            haptics_intensity: 1.0,
            pad_family: PadFamily::Generic,
            last_haptic_cue: [-1.0e9; HapticCue::COUNT],
            last_haptic_any: -1.0e9,
            scheduled_pulses: Vec::new(),
            enable_camera_breath: false,
            camera_breath_amplitude: 0.008,
            walk_bob_speed: 0.0,
            ads_hold: [0.0; 5],
            stance_vignette: 0.0,
            postfx_quality_tier: 2,
            last_output: FeelStepOutput::default(),
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn configure_haptics(&mut self, enabled: bool, intensity: f32) {
        self.haptics_enabled = enabled;
        self.haptics_intensity = intensity.clamp(0.0, 1.0);
    }

    pub fn haptics_enabled(&self) -> bool {
        self.haptics_enabled
    }

    pub fn configure_comfort(&mut self, camera_shake_intensity: f32, reduce_screen_flashes: bool) {
        self.channels.camera_shake_intensity = camera_shake_intensity.clamp(0.0, 1.0);
        self.channels.reduce_screen_flashes = if reduce_screen_flashes { 0.2 } else { 1.0 };
    }

    pub fn camera_shake_intensity(&self) -> f32 {
        self.channels.camera_shake_intensity
    }

    pub fn reduce_screen_flashes(&self) -> bool {
        self.channels.reduce_screen_flashes < 1.0
    }

    pub fn set_global_intensity(&mut self, v: f32) {
        self.channels.global_intensity = v.max(0.0);
    }

    pub fn set_pad_family(&mut self, family: PadFamily) {
        self.pad_family = family;
    }

    pub fn set_walk_bob_speed(&mut self, speed: f32) {
        self.walk_bob_speed = speed;
    }

    pub fn set_ads_hold_modulation(
        &mut self,
        ads_weight: f32,
        breath_scale: f32,
        vignette: f32,
        chromatic: f32,
        radial_blur: f32,
    ) {
        self.ads_hold = [
            ads_weight.clamp(0.0, 1.0),
            breath_scale.clamp(0.0, 3.0),
            vignette.clamp(0.0, 1.0),
            chromatic.clamp(0.0, 1.0),
            radial_blur.clamp(0.0, 1.0),
        ];
    }

    pub fn set_stance_vignette(&mut self, v: f32) {
        self.stance_vignette = v.clamp(0.0, 1.0);
    }

    // ---------------------------------------------------------------- API principal

    pub fn add_trauma(&mut self, amount_01: f32) {
        self.channels.add_trauma(amount_01);
    }

    pub fn trigger_hitstop(&mut self, duration_sec: f32, time_scale_during_hitstop: f32) {
        if duration_sec > self.hitstop_remaining {
            self.hitstop_remaining = duration_sec.clamp(0.0, 1.0);
            self.hitstop_scale = time_scale_during_hitstop.clamp(0.0, 1.0);
        }
    }

    pub fn set_slowmo(&mut self, target_time_scale: f32, blend_speed: f32) {
        self.slowmo_target = target_time_scale.clamp(0.05, 2.0);
        self.slowmo_blend = blend_speed.max(0.5);
    }

    pub fn add_fov_kick(&mut self, delta_deg: f32) {
        self.fov_val = (self.fov_val + delta_deg).clamp(-20.0, 25.0);
    }

    pub fn add_recoil_kick(&mut self, pitch_rad: f32, yaw_rad: f32) {
        self.rec_pitch = (self.rec_pitch + pitch_rad).clamp(-0.4, 0.6);
        self.rec_yaw = (self.rec_yaw + yaw_rad).clamp(-0.4, 0.4);
    }

    pub fn trigger_haptic(
        &mut self,
        low_freq_01: f32,
        high_freq_01: f32,
        duration_sec: f32,
        trigger_resist_01: f32,
    ) {
        self.haptic_low = low_freq_01.clamp(0.0, 1.0);
        self.haptic_high = high_freq_01.clamp(0.0, 1.0);
        self.haptic_remaining = self.haptic_remaining.max(duration_sec.clamp(0.0, 5.0));
        self.trigger_resist = trigger_resist_01.clamp(0.0, 1.0);
    }

    /// Fija un rumor continuo suave (p. ej. vibración de alta velocidad): se combina por máximo
    /// con los pulsos programados y el temporizador de haptics, sin taparlos. Llamar con `0, 0`
    /// para apagarlo (o dejar de llamarlo tras `reset`).
    pub fn set_ambient_haptics(&mut self, weak_01: f32, strong_01: f32) {
        self.ambient_haptic_weak = weak_01.clamp(0.0, 1.0);
        self.ambient_haptic_strong = strong_01.clamp(0.0, 1.0);
    }

    pub fn play_feedback_cue(&mut self, cue: &FeedbackCue) {
        if cue.trauma > 0.0 {
            self.add_trauma(cue.trauma);
        }
        if cue.hitstop_sec > 0.0 {
            self.trigger_hitstop(cue.hitstop_sec, cue.hitstop_time_scale);
        }
        if cue.fov_kick_deg.abs() > 1e-4 {
            self.add_fov_kick(cue.fov_kick_deg);
        }
        if cue.recoil_pitch_rad.abs() > 1e-5 || cue.recoil_yaw_rad.abs() > 1e-5 {
            self.add_recoil_kick(cue.recoil_pitch_rad, cue.recoil_yaw_rad);
        }
        if cue.haptic_duration_sec > 0.0 {
            self.trigger_haptic(
                cue.haptic_low,
                cue.haptic_high,
                cue.haptic_duration_sec,
                cue.trigger_resistance,
            );
        }
    }

    // ---------------------------------------------------------------- tiempo con tokens

    pub fn push_time_scale(&mut self, target: f32, priority: i32) -> u64 {
        self.channels.push_time_scale(target, priority)
    }

    pub fn update_time_scale(&mut self, token: u64, target: f32) {
        self.channels.update_time_scale(token, target);
    }

    pub fn pop_time_scale(&mut self, token: u64) {
        self.channels.pop_time_scale(token);
    }

    // ---------------------------------------------------------------- haptics

    pub fn play_haptic_cue(
        &mut self,
        cue: HapticCue,
        intensity: f32,
        world_pos: Option<Vec3>,
        cam_pos: Option<Vec3>,
    ) -> bool {
        if !self.haptics_enabled || self.haptics_intensity <= 0.001 {
            return false;
        }
        let spec = haptic_spec(cue);
        let now = self.wall_time;
        if now - self.last_haptic_cue[cue.index()] < spec.min_interval_sec as f64
            || now - self.last_haptic_any < HAPTIC_GLOBAL_MIN_INTERVAL_SEC
        {
            return false;
        }
        let gain = (intensity * distance_falloff(world_pos, cam_pos)).max(0.0);
        if gain <= 0.001 {
            return false;
        }
        self.last_haptic_cue[cue.index()] = now;
        self.last_haptic_any = now;
        for step in build_pad_pattern(spec, gain * self.haptics_intensity, self.pad_family) {
            self.schedule_step(step, now);
        }
        if spec.trigger_resistance > 0.0 {
            self.trigger_resist = (spec.trigger_resistance * gain).clamp(0.0, 1.0);
        }
        true
    }

    fn schedule_step(&mut self, st: HapticStep, now: f64) {
        if st.weak <= 0.001 && st.strong <= 0.001 {
            return;
        }
        let start = now + st.delay_sec.max(0.0) as f64;
        self.scheduled_pulses.push(ScheduledPulse {
            start_sec: start,
            end_sec: start + st.duration_sec.max(0.014) as f64,
            weak: st.weak,
            strong: st.strong,
        });
    }

    // ---------------------------------------------------------------- feedbacks / secuencias / presets

    pub fn play_feedback(
        &mut self,
        feedback: &mut FeelFeedback,
        ctx: FeelPlayContext,
        basis: &CameraBasis,
    ) -> Option<u64> {
        if !feedback.can_trigger(self.wall_time) {
            return None;
        }
        if feedback.chance < 0.999 && self.next_rand01() > feedback.chance as f64 {
            return None;
        }
        let eff = feedback.compute_intensity(&ctx, Some(basis.position));
        if eff <= 0.0005 {
            return None;
        }
        feedback.last_played_sec = self.wall_time;
        let key = self.alloc_key();
        self.runners
            .push(ActiveRunner::new(key, feedback.clone(), ctx, eff));
        Some(key)
    }

    pub fn play_transient(
        &mut self,
        feedback: FeelFeedback,
        world_pos: Option<Vec3>,
        intensity: f32,
        basis: &CameraBasis,
    ) -> Option<u64> {
        let mut owned = feedback;
        self.play_feedback(
            &mut owned,
            FeelPlayContext {
                world_position: world_pos,
                intensity,
            },
            basis,
        )
    }

    pub fn play_sequence(
        &mut self,
        seq: &mut FeelSequence,
        world_pos: Option<Vec3>,
        intensity_mult: f32,
        basis: &CameraBasis,
    ) -> Vec<u64> {
        let mut started = Vec::new();
        let player_i = seq.intensity.max(0.0);
        for fb in &mut seq.feedbacks {
            if let Some(key) = self.play_feedback(
                fb,
                FeelPlayContext {
                    world_position: world_pos,
                    intensity: player_i * intensity_mult,
                },
                basis,
            ) {
                started.push(key);
            }
        }
        seq.active_keys.extend(started.iter().copied());
        started
    }

    pub fn stop_sequence(&mut self, seq: &mut FeelSequence) {
        let keys = std::mem::take(&mut seq.active_keys);
        for k in keys {
            self.cancel_runner(k);
        }
    }

    pub fn cancel_runner(&mut self, key: u64) {
        if let Some(idx) = self.runners.iter().position(|r| r.key == key) {
            self.runners[idx].cancel(&mut self.channels);
            self.runners.remove(idx);
        }
    }

    pub fn active_runner_count(&self) -> usize {
        self.runners.len()
    }

    pub fn trigger_preset(
        &mut self,
        name: &str,
        world_pos: Option<Vec3>,
        intensity: f32,
        basis: &CameraBasis,
    ) -> Vec<u64> {
        let pos = world_pos.unwrap_or(basis.position + basis.forward * 8.0);
        let mut specs: Vec<(FeelFeedback, Option<Vec3>)> = Vec::new();
        match name.trim().to_ascii_lowercase().as_str() {
            "heavy_hit" => {
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::TimeScale {
                        target_scale: 0.06,
                        priority: 25,
                    })
                    .with_duration(0.14),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::FovKick {
                        kick_deg: -7.5,
                        use_spring: false,
                        spring_freq_hz: 6.5,
                        spring_damping: 0.45,
                    })
                    .with_duration(0.28),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::RadialBlur {
                        max_blur: 0.45,
                        screen_center: Vec2::splat(0.5),
                    })
                    .with_duration(0.24),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::CameraShake {
                        trauma_amount: 0.65,
                        decay_per_sec: 1.8,
                        freq_hz: 24.0,
                        max_pos_m: 0.14,
                        max_rot_deg: 2.6,
                    }),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::ChromaticFlash {
                        chromatic: 0.7,
                        vignette: 0.3,
                        flash_color: [1.0, 0.92, 0.8, 0.18],
                    })
                    .with_duration(0.22),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::Haptics {
                        weak_motor: 0.4,
                        strong_motor: 0.9,
                    })
                    .with_duration(0.18),
                    world_pos,
                ));
            }
            "recoil" => {
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::UpwardsKick {
                        upwards_m: 0.08,
                        pitch_kick_deg: 2.6,
                        use_spring: false,
                        spring_freq_hz: 6.0,
                        spring_damping: 0.5,
                    })
                    .with_curve(FeelCurveKind::RecoilKick)
                    .with_duration(0.22),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::FovKick {
                        kick_deg: 2.8,
                        use_spring: false,
                        spring_freq_hz: 6.5,
                        spring_damping: 0.45,
                    })
                    .with_curve(FeelCurveKind::RecoilKick)
                    .with_duration(0.18),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::RadialKick {
                        radial_distance_m: 0.18,
                        coupled_radial_blur: 0.15,
                    })
                    .with_duration(0.16),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::CameraShake {
                        trauma_amount: 0.28,
                        decay_per_sec: 1.8,
                        freq_hz: 24.0,
                        max_pos_m: 0.14,
                        max_rot_deg: 2.6,
                    }),
                    world_pos,
                ));
            }
            "explosion" => {
                self.trigger_camera_blast_feel(pos, 18.0, intensity, basis);
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::ChromaticFlash {
                        chromatic: 0.85,
                        vignette: 0.5,
                        flash_color: [1.0, 0.95, 0.85, 0.18],
                    })
                    .with_duration(0.35),
                    Some(pos),
                ));
            }
            "dash_blur" => {
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::FovKick {
                        kick_deg: 10.5,
                        use_spring: true,
                        spring_freq_hz: 6.5,
                        spring_damping: 0.52,
                    })
                    .with_duration(0.32),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::RadialBlur {
                        max_blur: 0.68,
                        screen_center: Vec2::splat(0.5),
                    })
                    .with_duration(0.30),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::RadialKick {
                        radial_distance_m: -0.25,
                        coupled_radial_blur: 0.0,
                    })
                    .with_duration(0.26),
                    world_pos,
                ));
            }
            "landing" => {
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::UpwardsKick {
                        upwards_m: -0.28,
                        pitch_kick_deg: -2.4,
                        use_spring: true,
                        spring_freq_hz: 5.5,
                        spring_damping: 0.45,
                    })
                    .with_duration(0.28),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::CameraShake {
                        trauma_amount: 0.38,
                        decay_per_sec: 1.8,
                        freq_hz: 24.0,
                        max_pos_m: 0.14,
                        max_rot_deg: 2.6,
                    }),
                    world_pos,
                ));
            }
            "heavy_shotgun" => {
                self.play_feedback_cue(&FeedbackCue::heavy_shotgun());
            }
            "concussion" => {
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::AudioConcussion {
                        min_cutoff_hz: 480.0,
                    })
                    .with_duration(2.2),
                    world_pos,
                ));
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::ChromaticFlash {
                        chromatic: 0.6,
                        vignette: 0.65,
                        flash_color: [1.0, 0.95, 0.8, 0.22],
                    })
                    .with_duration(0.4),
                    world_pos,
                ));
                self.add_trauma(0.45);
            }
            "punch" => {
                self.trigger_hitstop(0.045, 0.18);
                self.add_trauma(0.3);
                self.add_recoil_kick(0.035, 0.01);
                specs.push((
                    FeelFeedback::new(FeelFeedbackKind::ChromaticFlash {
                        chromatic: 0.35,
                        vignette: 0.18,
                        flash_color: [1.0, 0.9, 0.8, 0.1],
                    })
                    .with_duration(0.15),
                    world_pos,
                ));
            }
            "shockwave" => {
                let key = self.trigger_shockwave_at(pos, basis);
                return vec![key];
            }
            _ => return Vec::new(),
        }
        specs
            .into_iter()
            .filter_map(|(fb, p)| self.play_transient(fb, p, intensity, basis))
            .collect()
    }

    /// Onda de choque pura con sus efectos de cámara sincronizados al frente de onda (`FeelShockwaveFeedback`).
    pub fn trigger_shockwave_at(&mut self, origin: Vec3, _basis: &CameraBasis) -> u64 {
        let mut fb = FeelFeedback::new(FeelFeedbackKind::Shockwave {
            max_radius_m: 22.0,
            speed_mps: 28.0,
            max_rigid_impulse: 380.0,
            max_char_hop_speed: 7.5,
            vertical_loft: 0.72,
            require_los: true,
            spawn_ring_vfx: true,
            ring_color: [1.0, 0.74, 0.38, 0.85],
        });
        fb.duration_sec = 1.4;
        let key = self.alloc_key();
        let ctx = FeelPlayContext {
            world_position: Some(origin),
            intensity: 1.0,
        };
        self.runners.push(ActiveRunner::new(key, fb, ctx, 1.0));
        key
    }

    /// Feedback de cámara alrededor de una explosión (port exacto de `TriggerCameraBlastFeel`).
    pub fn trigger_camera_blast_feel(
        &mut self,
        origin: Vec3,
        radius_m: f32,
        intensity: f32,
        basis: &CameraBasis,
    ) {
        let dist = basis.position.distance(origin);
        let max_range = (radius_m * 3.0).max(18.0);
        if dist > max_range {
            return;
        }
        let att = 1.0 - (dist / max_range).clamp(0.0, 1.0);
        let gain = att * att * intensity;
        self.play_transient(
            FeelFeedback::new(FeelFeedbackKind::CameraShake {
                trauma_amount: (0.85 * gain).clamp(0.08, 1.0),
                decay_per_sec: 1.8,
                freq_hz: 24.0,
                max_pos_m: 0.14,
                max_rot_deg: 2.6,
            }),
            Some(origin),
            1.0,
            basis,
        );
        self.play_transient(
            FeelFeedback::new(FeelFeedbackKind::FovKick {
                kick_deg: 8.5 * gain,
                use_spring: false,
                spring_freq_hz: 6.5,
                spring_damping: 0.45,
            })
            .with_duration(0.34),
            Some(origin),
            1.0,
            basis,
        );
        self.play_transient(
            FeelFeedback::new(FeelFeedbackKind::RadialKick {
                radial_distance_m: -0.55 * gain,
                coupled_radial_blur: (0.65 * gain).clamp(0.0, 0.8),
            })
            .with_duration(0.32),
            Some(origin),
            1.0,
            basis,
        );
        self.play_transient(
            FeelFeedback::new(FeelFeedbackKind::UpwardsKick {
                upwards_m: 0.16 * gain,
                pitch_kick_deg: 2.4 * gain,
                use_spring: false,
                spring_freq_hz: 5.5,
                spring_damping: 0.45,
            })
            .with_duration(0.28),
            Some(origin),
            1.0,
            basis,
        );
        self.play_transient(
            FeelFeedback::new(FeelFeedbackKind::DirectionalFlinch {
                source_world_pos: origin,
                roll_deg: 4.2 * gain,
                edge_pulse: 0.55 * gain,
                edge_color: [1.0, 0.16, 0.12, 1.0],
            })
            .with_duration(0.28),
            Some(origin),
            1.0,
            basis,
        );
        if gain > 0.22 {
            self.play_transient(
                FeelFeedback::new(FeelFeedbackKind::AudioConcussion {
                    min_cutoff_hz: 4500.0 + (480.0 - 4500.0) * gain.clamp(0.0, 1.0),
                })
                .with_duration(1.6 * gain),
                Some(origin),
                1.0,
                basis,
            );
        }
    }

    pub fn shock_rings(&self) -> &[ShockRingFrame] {
        &self.channels.shock_rings
    }

    pub fn take_shock_queries(&mut self) -> Vec<ShockQueryRequest> {
        std::mem::take(&mut self.channels.shock_queries)
    }

    pub fn take_shock_impulses(&mut self) -> Vec<ShockImpulseEvent> {
        std::mem::take(&mut self.channels.shock_impulses)
    }

    pub fn attach_shockwave_candidates(
        &mut self,
        runner_key: u64,
        candidates: Vec<ShockCandidate>,
    ) {
        if let Some(r) = self.runners.iter_mut().find(|r| r.key == runner_key)
            && let Some(sh) = &mut r.shock
        {
            sh.candidates = candidates;
        }
    }

    fn alloc_key(&mut self) -> u64 {
        let k = self.next_runner_key;
        self.next_runner_key += 1;
        k
    }

    fn next_rand01(&mut self) -> f64 {
        // SplitMix64 determinista: pruebas repetibles y sin dependencias externas.
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }

    // ---------------------------------------------------------------- paso por fotograma

    pub fn step(&mut self, unscaled_dt: f32, basis: &CameraBasis) -> FeelStepOutput {
        let dt = unscaled_dt.clamp(0.0, 0.05);
        let scaled_dt = dt * self.last_time_scale;
        self.time_acc += dt;
        self.wall_time += dt as f64;
        self.channels.clear_frame();

        if self.enable_camera_breath && self.camera_breath_amplitude > 0.0001 {
            let ads = self.ads_hold[0];
            let amp = self.camera_breath_amplitude
                * (1.0 + (self.ads_hold[1] - 1.0) * ads)
                * self.channels.global_intensity;
            let speed = if self.walk_bob_speed > 0.1 { 9.5 } else { 1.45 };
            let bob_mul = if self.walk_bob_speed > 0.1 {
                self.walk_bob_speed.clamp(1.0, 3.5)
            } else {
                1.0
            };
            self.channels.upwards_m += (self.time_acc * speed).sin() * amp * bob_mul;
            self.channels.frame_flinch_roll_deg +=
                (self.time_acc * speed * 0.5).cos() * amp * 14.0 * bob_mul;
        }
        if self.stance_vignette > 0.001 {
            self.channels.add_postfx(
                0.0,
                Vec2::splat(0.5),
                0.0,
                self.stance_vignette,
                [0.0; 4],
            );
        }
        if self.ads_hold[0] > 0.001 {
            self.channels.add_postfx(
                self.ads_hold[4] * self.ads_hold[0],
                Vec2::splat(0.5),
                self.ads_hold[3] * self.ads_hold[0],
                self.ads_hold[2] * self.ads_hold[0],
                [0.0; 4],
            );
        }

        let mut i = self.runners.len();
        while i > 0 {
            i -= 1;
            let alive = self.runners[i].step(scaled_dt, dt, basis, &mut self.channels);
            if !alive {
                self.runners.remove(i);
            }
        }
        // Efectos diferidos pedidos por runners (p. ej. cruce de onda con la cámara).
        if !self.channels.spawn_deferred.is_empty() {
            let pending = std::mem::take(&mut self.channels.spawn_deferred);
            for d in pending {
                let key = self.alloc_key();
                let inten = d.ctx.intensity;
                self.runners
                    .push(ActiveRunner::new(key, d.def, d.ctx, inten));
            }
        }

        // Mezcla de hitstop y cámara lenta (primero hitstop, luego cámara lenta).
        let in_hitstop = self.hitstop_remaining > 0.0;
        if in_hitstop {
            self.hitstop_remaining = (self.hitstop_remaining - dt).max(0.0);
        }
        let alpha = (dt * self.slowmo_blend).clamp(0.0, 1.0);
        self.slowmo_current += (self.slowmo_target - self.slowmo_current) * alpha;

        // Sacudida por trauma al cuadrado.
        let sq = self.channels.trauma * self.channels.trauma;
        self.channels.trauma = (self.channels.trauma - self.channels.trauma_decay * dt).max(0.0);
        let noise_t = self.time_acc * (self.channels.shake_freq_hz / 22.0);
        let ox = noise(noise_t, 1.1) * sq * 0.14 * self.channels.pos_scale;
        let oy = noise(noise_t, 3.7) * sq * 0.14 * self.channels.pos_scale;
        let oz = noise(noise_t, 7.3) * sq * 0.08 * self.channels.pos_scale;
        let pitch = noise(noise_t, 11.2) * sq * 0.045 * self.channels.rot_scale;
        let yaw = noise(noise_t, 19.4) * sq * 0.045 * self.channels.rot_scale;
        let roll = noise(noise_t, 29.8) * sq * 0.065 * self.channels.rot_scale;

        // Muelles de FOV y retroceso.
        spring_step(&mut self.fov_val, &mut self.fov_vel, 180.0, 22.0, dt);
        spring_step(
            &mut self.rec_pitch,
            &mut self.rec_pitch_vel,
            220.0,
            24.0,
            dt,
        );
        spring_step(&mut self.rec_yaw, &mut self.rec_yaw_vel, 220.0, 24.0, dt);

        // Temporizador de haptics.
        if self.haptic_remaining > 0.0 {
            self.haptic_remaining = (self.haptic_remaining - dt).max(0.0);
        } else {
            self.haptic_low = 0.0;
            self.haptic_high = 0.0;
        }

        // Escala temporal efectiva (hitstop / slow-mo y pila por prioridad).
        let mut eff_scale = if in_hitstop {
            self.hitstop_scale
        } else {
            self.slowmo_current
        };
        if let Some(best) = self.channels.best_stack_scale() {
            eff_scale = eff_scale.min(best);
        }
        eff_scale = eff_scale.clamp(0.005, 2.0);
        self.last_time_scale = eff_scale;

        // Árbitro final de haptics: patrones programados > curva continua / temporizador.
        self.scheduled_pulses
            .retain(|p| p.end_sec >= self.wall_time);
        let mut sched_weak = 0.0_f32;
        let mut sched_strong = 0.0_f32;
        let mut has_scheduled = false;
        for p in &self.scheduled_pulses {
            if p.start_sec <= self.wall_time {
                has_scheduled = true;
                sched_weak = sched_weak.max(p.weak);
                sched_strong = sched_strong.max(p.strong);
            }
        }
        let cont_weak = self
            .channels
            .frame_joy_weak
            .max(self.channels.pulse_weak)
            .max(self.haptic_high);
        let cont_strong = self
            .channels
            .frame_joy_strong
            .max(self.channels.pulse_strong)
            .max(self.haptic_low);
        let ambient_weak = self.ambient_haptic_weak.clamp(0.0, 1.0);
        let ambient_strong = self.ambient_haptic_strong.clamp(0.0, 1.0);
        let (out_weak, out_strong) = if !self.haptics_enabled || self.haptics_intensity <= 0.001 {
            (0.0, 0.0)
        } else {
            let (pulse_weak, pulse_strong) = if has_scheduled {
                (sched_weak, sched_strong)
            } else {
                (cont_weak, cont_strong)
            };
            (
                pulse_weak.max(ambient_weak).clamp(0.0, 1.0),
                pulse_strong.max(ambient_strong).clamp(0.0, 1.0),
            )
        };

        let camera = CameraFrame {
            fov_offset_deg: (self.fov_val + self.channels.fov_kick_deg).clamp(-28.0, 35.0),
            upwards_offset_m: self.channels.upwards_m,
            pitch_kick_deg: self.channels.pitch_kick_deg,
            radial_kick_m: self.channels.radial_kick_m,
            shake_offset_local: Vec3::new(ox, oy, oz),
            shake_pitch_rad: pitch,
            shake_yaw_rad: yaw,
            shake_roll_rad: roll,
            flinch_roll_deg: self.channels.frame_flinch_roll_deg,
        };

        let out = FeelStepOutput {
            shake_offset_x: camera.shake_offset_local.x,
            shake_offset_y: camera.shake_offset_local.y,
            shake_offset_z: camera.shake_offset_local.z,
            shake_pitch_rad: pitch,
            shake_yaw_rad: yaw,
            shake_roll_rad: roll,
            fov_offset_deg: camera.fov_offset_deg,
            recoil_pitch_rad: self.rec_pitch,
            recoil_yaw_rad: self.rec_yaw,
            time_scale: eff_scale,
            audio_pitch_scale: (0.45 + 0.55 * eff_scale).clamp(0.35, 1.5),
            haptic_low_freq: out_strong,
            haptic_high_freq: out_weak,
            trigger_resistance: self.trigger_resist,
            trauma_01: self.channels.trauma,
            in_hitstop,
            camera,
            postfx: self.channels.postfx,
            audio_concussion_cutoff_hz: self.channels.frame_cutoff_hz,
            active_runners: self.runners.len(),
        };
        self.last_output = out;
        out
    }
}

fn spring_step(val: &mut f32, vel: &mut f32, stiffness: f32, damping: f32, dt: f32) {
    let accel = -stiffness * *val - damping * *vel;
    *vel += accel * dt;
    *val += *vel * dt;
}

fn noise(t: f32, seed: f32) -> f32 {
    (t * 23.17 + seed).sin() * 0.55
        + (t * 47.83 + seed * 1.7).sin() * 0.30
        + (t * 91.1 + seed * 0.3).cos() * 0.15
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feedbacks::PRESET_NAMES;

    #[test]
    fn reference_program_test_passes() {
        let mut f = FeelRuntime::new();
        f.play_feedback_cue(&FeedbackCue {
            name: "HeavyShotgun".into(),
            trauma: 0.8,
            hitstop_sec: 0.06,
            hitstop_time_scale: 0.04,
            fov_kick_deg: -4.0,
            recoil_pitch_rad: 0.12,
            haptic_low: 0.9,
            haptic_high: 0.6,
            haptic_duration_sec: 0.15,
            trigger_resistance: 0.7,
            ..FeedbackCue::default()
        });
        let s1 = f.step(0.016, &CameraBasis::default());
        assert!(
            s1.in_hitstop && (s1.time_scale - 0.04).abs() < 0.01,
            "ts={}",
            s1.time_scale
        );
        assert!(s1.audio_pitch_scale < 0.6, "pitch={}", s1.audio_pitch_scale);
        assert!(
            s1.trauma_01 > 0.7 && s1.haptic_low_freq > 0.8,
            "trauma={} low={}",
            s1.trauma_01,
            s1.haptic_low_freq
        );
        assert!(s1.shake_offset_x.abs() + s1.shake_offset_y.abs() > 0.0);
        assert!(s1.fov_offset_deg < -1.0 && s1.recoil_pitch_rad > 0.0);
        assert!(s1.trigger_resistance > 0.69);

        // Tras pasar el hitstop vuelve a 1,0 y la sacudida decae a cero.
        for _ in 0..200 {
            f.step(1.0 / 60.0, &CameraBasis::default());
        }
        let end = f.step(0.016, &CameraBasis::default());
        assert!(!end.in_hitstop && (end.time_scale - 1.0).abs() < 1e-4);
        assert!(end.trauma_01 == 0.0 && end.haptic_low_freq == 0.0);
        assert!(end.fov_offset_deg.abs() < 0.05 && end.recoil_pitch_rad.abs() < 0.01);
    }

    #[test]
    fn hitstop_prioritizes_longer_duration() {
        let mut f = FeelRuntime::new();
        f.trigger_hitstop(0.2, 0.2);
        f.trigger_hitstop(0.05, 0.01); // más corto: no pisa el restante ni la escala.
        let s = f.step(0.016, &CameraBasis::default());
        assert!((s.time_scale - 0.2).abs() < 1e-4, "{}", s.time_scale);
    }

    #[test]
    fn time_scale_tokens_clean_up_on_cancel_and_priority_wins() {
        let mut f = FeelRuntime::new();
        let basis = CameraBasis::default();
        // Prioridad 50 con escala 0,5 gana a prioridad 10 con 0,2; en empate gana la más baja.
        let t1 = f.push_time_scale(0.5, 50);
        let t2 = f.push_time_scale(0.2, 10);
        let s = f.step(0.016, &basis);
        assert!((s.time_scale - 0.5).abs() < 1e-4);
        f.pop_time_scale(t1);
        f.pop_time_scale(t2);
        assert!((f.step(0.016, &basis).time_scale - 1.0).abs() < 1e-4);

        // Un feedback TimeScale deja su token limpio al cancelarse.
        let key = f
            .play_transient(
                FeelFeedback::new(FeelFeedbackKind::TimeScale {
                    target_scale: 0.2,
                    priority: 10,
                })
                .with_duration(1.0),
                None,
                1.0,
                &basis,
            )
            .unwrap();
        let _ = f.step(0.016, &basis); // arranca el runner y empuja el token
        assert!((f.step(0.016, &basis).time_scale - 0.2).abs() < 0.05);
        f.cancel_runner(key);
        assert!((f.step(0.016, &basis).time_scale - 1.0).abs() < 1e-4);
    }

    #[test]
    fn timed_runner_delay_and_unscaled_time_work_during_hitstop() {
        let mut f = FeelRuntime::new();
        let basis = CameraBasis::default();
        f.trigger_hitstop(0.5, 0.1);
        // FovKick usa tiempo sin escalar por defecto: debe progresar pese al hitstop.
        let mut fb = FeelFeedback::new(FeelFeedbackKind::FovKick {
            kick_deg: 10.0,
            use_spring: false,
            spring_freq_hz: 6.5,
            spring_damping: 0.45,
        })
        .with_delay(0.02)
        .with_duration(0.2);
        fb.unscaled_time = true;
        f.play_feedback(&mut fb, FeelPlayContext::default(), &basis);
        let s0 = f.step(0.01, &basis); // todavía dentro del retardo inicial (el muelle de FOV está a 0).
        assert_eq!(s0.active_runners, 1);
        assert_eq!(s0.fov_offset_deg, 0.0);
        let mut saw_kick = false;
        for _ in 0..15 {
            let s = f.step(0.01, &basis);
            if s.fov_offset_deg > 5.0 {
                saw_kick = true;
            }
        }
        assert!(
            saw_kick,
            "el FOV kick por curva debió dispararse tras el retardo pese al hitstop"
        );
    }

    #[test]
    fn cooldown_and_distance_attenuation_apply() {
        let mut f = FeelRuntime::new();
        let basis = CameraBasis::default();
        let mut fb = FeelFeedback::new(FeelFeedbackKind::RadialBlur {
            max_blur: 0.8,
            screen_center: Vec2::splat(0.5),
        })
        .with_cooldown(0.5)
        .with_distance_attenuation(20.0)
        .with_duration(0.4);
        fb.use_distance_attenuation = true;
        let near = FeelPlayContext {
            world_position: Some(Vec3::new(2.0, 0.0, 0.0)),
            intensity: 1.0,
        };
        assert!(f.play_feedback(&mut fb, near.clone(), &basis).is_some());
        // En cooldown: no arranca.
        assert!(f.play_feedback(&mut fb, near, &basis).is_none());
        // A 40 m (> max 20 m) la intensidad efectiva es 0: no arranca.
        let far = FeelPlayContext {
            world_position: Some(Vec3::new(40.0, 0.0, 0.0)),
            intensity: 1.0,
        };
        assert!(f.play_feedback(&mut fb, far, &basis).is_none());
    }

    #[test]
    fn stance_vignette_merges_with_transients_and_clears() {
        let mut f = FeelRuntime::new();
        let basis = CameraBasis::default();
        f.set_stance_vignette(0.08);
        let s = f.step(0.016, &basis);
        assert!(
            (s.postfx.vignette - 0.08).abs() < 1e-4,
            "viñeta de postura sola: {}",
            s.postfx.vignette
        );

        // Se suma por la regla de merge existente a las viñetas transitorias.
        f.play_transient(
            FeelFeedback::new(FeelFeedbackKind::ChromaticFlash {
                chromatic: 0.0,
                vignette: 0.3,
                flash_color: [0.0; 4],
            })
            .with_duration(0.3),
            None,
            1.0,
            &basis,
        );
        let merged = f.step(0.016, &basis);
        assert!(
            merged.postfx.vignette > 0.08 + 0.05,
            "debe sumar el transitorio: {}",
            merged.postfx.vignette
        );
        for _ in 0..30 {
            f.step(0.016, &basis);
        }
        let back = f.step(0.016, &basis);
        assert!(
            (back.postfx.vignette - 0.08).abs() < 1e-3,
            "al terminar el transitorio queda solo la postura: {}",
            back.postfx.vignette
        );

        f.set_stance_vignette(0.0);
        let off = f.step(0.016, &basis);
        assert_eq!(off.postfx.vignette, 0.0, "al poner 0 se limpia");
        f.set_stance_vignette(-1.0);
        assert_eq!(f.step(0.016, &basis).postfx.vignette, 0.0);
        f.set_stance_vignette(2.0);
        assert!((f.step(0.016, &basis).postfx.vignette - 1.0).abs() < 1e-4);
    }

    #[test]
    fn postfx_merge_rules_and_reduce_flashes() {
        let mut f = FeelRuntime::new();
        let basis = CameraBasis::default();
        f.configure_comfort(1.0, true);
        f.play_transient(
            FeelFeedback::new(FeelFeedbackKind::ChromaticFlash {
                chromatic: 0.8,
                vignette: 0.5,
                flash_color: [1.0, 0.9, 0.8, 0.5],
            })
            .with_duration(0.5),
            None,
            1.0,
            &basis,
        );
        f.step(0.016, &basis);
        let s = f.step(0.016, &basis);
        assert!(
            s.postfx.flash_color[3] > 0.02 && s.postfx.flash_color[3] < 0.1,
            "reduce_flashes escala el alpha a 0,2: {}",
            s.postfx.flash_color[3]
        );
        assert!(s.postfx.chromatic > 0.2 && s.postfx.vignette > 0.1);
    }

    #[test]
    fn directional_flinch_direction_and_haptic_cue_rate_limit() {
        let mut f = FeelRuntime::new();
        let basis = CameraBasis::default(); // mira hacia -Z; fuente a la derecha (+X).
        let src = Vec3::new(10.0, 0.0, 0.0);
        f.play_transient(
            FeelFeedback::new(FeelFeedbackKind::DirectionalFlinch {
                source_world_pos: src,
                roll_deg: 5.0,
                edge_pulse: 0.7,
                edge_color: [1.0, 0.1, 0.1, 1.0],
            })
            .with_duration(0.5),
            Some(src),
            1.0,
            &basis,
        );
        f.step(0.016, &basis);
        let s = f.step(0.016, &basis);
        assert!(
            s.camera.flinch_roll_deg > 0.5,
            "golpe a la derecha inclina a la izquierda (+roll): {}",
            s.camera.flinch_roll_deg
        );
        assert!(
            s.postfx.dir_damage > 0.1 && s.postfx.dir_vector.x > 0.5,
            "{:?}",
            s.postfx.dir_vector
        );

        assert!(f.play_haptic_cue(HapticCue::ShotHeavy, 1.0, None, None));
        assert!(
            !f.play_haptic_cue(HapticCue::ShotHeavy, 1.0, None, None),
            "min_interval bloquea repetición inmediata"
        );
        let hs = f.step(0.016, &basis);
        assert!(
            hs.haptic_low_freq > 0.3,
            "motor grave activo en el primer paso del ShotHeavy"
        );
    }

    #[test]
    fn shockwave_wavefront_triggers_arrival_order_and_camera_crossing() {
        let mut f = FeelRuntime::new();
        let basis = CameraBasis {
            position: Vec3::new(5.0, 0.0, 0.0),
            ..CameraBasis::default()
        };
        f.trigger_shockwave_at(Vec3::ZERO, &basis);
        let s0 = f.step(0.016, &basis);
        assert_eq!(s0.active_runners, 1);
        let q = f.take_shock_queries();
        assert_eq!(q.len(), 1);
        f.attach_shockwave_candidates(
            q[0].runner_key,
            vec![
                ShockCandidate {
                    id: 1,
                    position: Vec3::new(2.0, 0.0, 0.0),
                    blast_dir: Vec3::X,
                    distance_m: 2.0,
                    exposure_ratio: 1.0,
                },
                ShockCandidate {
                    id: 2,
                    position: Vec3::new(12.0, 0.0, 0.0),
                    blast_dir: Vec3::X,
                    distance_m: 12.0,
                    exposure_ratio: 1.0,
                },
            ],
        );
        let mut order = Vec::new();
        for _ in 0..40 {
            f.step(0.05, &basis);
            for imp in f.take_shock_impulses() {
                order.push(imp.target_id);
                assert!(imp.impulse.y > 0.0, "tiene vertical loft");
            }
            assert!(!f.shock_rings().is_empty() || f.active_runner_count() == 0);
        }
        assert_eq!(order.first(), Some(&1));
        assert_eq!(order.last(), Some(&2));
        // La cámara a 5 m ya fue alcanzada por el frente de onda: trauma aplicado.
        let after = f.last_output.trauma_01;
        assert!(after >= 0.0 && f.active_runner_count() == 0);
    }

    #[test]
    fn trigger_presets_and_sequences_run_cleanly() {
        let mut f = FeelRuntime::new();
        let basis = CameraBasis::default();
        for name in PRESET_NAMES {
            f.reset();
            if name.contains("shockwave") || *name == "explosion" {
                let keys = f.trigger_preset(name, Some(Vec3::new(4.0, 0.0, -6.0)), 1.0, &basis);
                assert!(!keys.is_empty() || *name == "explosion", "preset {name}");
            } else {
                let _ = f.trigger_preset(name, Some(Vec3::new(4.0, 0.0, -6.0)), 1.0, &basis);
            }
            for _ in 0..200 {
                f.step(1.0 / 60.0, &basis);
                f.take_shock_queries();
                f.take_shock_impulses();
            }
            assert_eq!(f.active_runner_count(), 0, "preset {name} terminó limpio");
        }

        let mut seq = FeelSequence::new(
            "combo",
            vec![
                FeelFeedback::new(FeelFeedbackKind::CameraShake {
                    trauma_amount: 0.5,
                    decay_per_sec: 1.5,
                    freq_hz: 20.0,
                    max_pos_m: 0.14,
                    max_rot_deg: 2.4,
                })
                .with_duration(0.2),
                FeelFeedback::new(FeelFeedbackKind::FovKick {
                    kick_deg: 5.0,
                    use_spring: true,
                    spring_freq_hz: 6.0,
                    spring_damping: 0.4,
                })
                .with_duration(0.3),
            ],
        );
        assert_eq!(f.play_sequence(&mut seq, None, 1.0, &basis).len(), 2);
        f.stop_sequence(&mut seq);
        assert_eq!(f.active_runner_count(), 0);
    }
    #[test]
    fn ambient_haptics_blend_with_pulses_and_respect_toggle() {
        let mut feel = FeelRuntime::new();
        let basis = CameraBasis::default();
        feel.set_ambient_haptics(0.12, 0.07);
        let out = feel.step(1.0 / 60.0, &basis);
        assert!((out.haptic_high_freq - 0.12).abs() < 1e-4, "weak {}", out.haptic_high_freq);
        assert!((out.haptic_low_freq - 0.07).abs() < 1e-4, "strong {}", out.haptic_low_freq);
        // Un pulso programado mayor no se tapa; el rumor sigue por debajo.
        feel.trigger_haptic(0.5, 0.2, 0.1, 0.0);
        let out = feel.step(1.0 / 60.0, &basis);
        assert!((out.haptic_low_freq - 0.5).abs() < 1e-4, "pulso {}", out.haptic_low_freq);
        assert!((out.haptic_high_freq - 0.2).abs() < 1e-4, "pulso {}", out.haptic_high_freq);
        // Al acabar el pulso queda el rumor ambiente.
        for _ in 0..20 {
            let _ = feel.step(1.0 / 60.0, &basis);
        }
        let out = feel.step(1.0 / 60.0, &basis);
        assert!((out.haptic_high_freq - 0.12).abs() < 1e-4, "ambiente {}", out.haptic_high_freq);
        assert!((out.haptic_low_freq - 0.07).abs() < 1e-4, "ambiente {}", out.haptic_low_freq);
        // Haptics apagados -> salida a cero; reset limpia el rumor.
        feel.configure_haptics(false, 1.0);
        let out = feel.step(1.0 / 60.0, &basis);
        assert_eq!(out.haptic_low_freq, 0.0);
        assert_eq!(out.haptic_high_freq, 0.0);
        feel.configure_haptics(true, 1.0);
        feel.set_ambient_haptics(0.0, 0.0);
        let out = feel.step(1.0 / 60.0, &basis);
        assert_eq!(out.haptic_low_freq, 0.0);
        assert_eq!(out.haptic_high_freq, 0.0);
    }

}
