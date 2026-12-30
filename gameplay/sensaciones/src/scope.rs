//! Reglas puras de la mira de francotirador: muelles armónicos exactos para iris, zoom,
//! cruz central y *eyebox*, opacidad y visibilidad del cuerpo. Sin Bevy: solo matemáticas
//! y estado, independiente de los FPS.

use glam::Vec2;

const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;

/// Paso máximo por fotograma (s): un tirón grande no desestabiliza los muelles.
pub const MAX_FRAME_DT: f32 = 0.05;
/// Velocidad del fundido de la viñeta (1/s).
pub const FADE_SPEED: f32 = 16.0;
/// Muelle del iris: rigidez y amortiguación al entrar, salir y con arma pesada.
pub const IRIS_SPRING_STIFFNESS: f32 = 165.0;
pub const IRIS_SPRING_DAMPING: f32 = 11.5;
pub const IRIS_HEAVY_DAMPING: f32 = 6.5;
pub const IRIS_EXIT_DAMPING: f32 = 28.0;
/// Muelle del zoom variable.
pub const ZOOM_SPRING_STIFFNESS: f32 = 185.0;
pub const ZOOM_SPRING_DAMPING: f32 = 8.25;
/// Muelle del *eyebox* (paralaje del ojo) y su zona muerta angular.
pub const EYEBOX_SPRING_STIFFNESS: f32 = 240.0;
pub const EYEBOX_SPRING_DAMPING: f32 = 16.0;
pub const EYEBOX_DEADZONE_DEG_PER_SEC: f32 = 35.0;
/// Pausa del retroceso pesado en dos fases.
pub const HEAVY_DWELL_S: f32 = 0.06;
pub const HEAVY_BURST_MULT: f32 = 2.2;

/// Ajustes de mira de un arma (valores por defecto del francotirador).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScopeSpec {
    pub uses_scope: bool,
    pub variable_zoom: bool,
    pub wide_fov_deg: f32,
    pub narrow_fov_deg: f32,
    /// FOV de respaldo si `wide_fov_deg` o `narrow_fov_deg` no son válidos (≤ 1).
    pub ads_fov_deg: f32,
    pub radius_wide: f32,
    pub radius_narrow: f32,
    pub feather: f32,
    pub vignette_strength: f32,
    pub zoom_step: f32,
    pub shadow_sensitivity: f32,
    pub shadow_max_occlusion: f32,
    pub shadow_defocus: f32,
    pub shadow_recoil_kick: f32,
    pub iris_kick: f32,
    pub cross_kick: f32,
    /// (rigidez, amortiguación) del muelle de la cruz roja central.
    pub cross_spring: (f32, f32),
    pub heavy: bool,
    /// Retardo (s) antes de volver a mostrar el cuerpo al salir de la mira.
    pub body_restore_delay: f32,
}

impl Default for ScopeSpec {
    fn default() -> Self {
        Self {
            uses_scope: true,
            variable_zoom: true,
            wide_fov_deg: 60.0,
            narrow_fov_deg: 28.0,
            ads_fov_deg: 60.0,
            radius_wide: 0.23,
            radius_narrow: 0.16,
            feather: 0.20,
            vignette_strength: 1.0,
            zoom_step: 0.12,
            shadow_sensitivity: 1.8e-4,
            shadow_max_occlusion: 0.055,
            shadow_defocus: 0.25,
            shadow_recoil_kick: 0.035,
            iris_kick: 0.12,
            cross_kick: 0.75,
            cross_spring: (240.0, 16.0),
            heavy: false,
            body_restore_delay: 0.0,
        }
    }
}

/// Estado de los muelles y del *eyebox* de la mira entre fotogramas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScopeState {
    pub iris: f32,
    pub iris_velocity: f32,
    pub vignette_opacity: f32,
    pub zoom_target: f32,
    pub zoom_norm: f32,
    pub zoom_velocity: f32,
    pub cross_scale: f32,
    pub cross_scale_velocity: f32,
    pub eyebox_offset: Vec2,
    pub eyebox_velocity: Vec2,
    pub heavy_dwell_timer: f32,
    pub heavy_kick_pending_burst: bool,
    pub pending_burst_impulse: f32,
    pub pending_cross_surge: f32,
    pub body_restore_timer: f32,
    pub last_yaw_rad: f32,
    pub last_pitch_rad: f32,
    pub has_last_look: bool,
    pub kick_count: u32,
}

impl Default for ScopeState {
    fn default() -> Self {
        Self {
            iris: 0.0,
            iris_velocity: 0.0,
            vignette_opacity: 0.0,
            zoom_target: 0.0,
            zoom_norm: 0.0,
            zoom_velocity: 0.0,
            cross_scale: 1.0,
            cross_scale_velocity: 0.0,
            eyebox_offset: Vec2::ZERO,
            eyebox_velocity: Vec2::ZERO,
            heavy_dwell_timer: 0.0,
            heavy_kick_pending_burst: false,
            pending_burst_impulse: 0.0,
            pending_cross_surge: 0.0,
            body_restore_timer: 0.0,
            last_yaw_rad: 0.0,
            last_pitch_rad: 0.0,
            has_last_look: false,
            kick_count: 0,
        }
    }
}

impl ScopeState {
    /// Estado inicial (cruz a escala 1, sin viñeta ni iris).
    pub fn initial() -> Self {
        Self::default()
    }

    /// Vuelve al estado inicial (cambio de arma/salida de la vista local).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// El shader debe dibujarse cuando la viñeta o el iris son visibles.
    pub fn is_visible(&self) -> bool {
        self.vignette_opacity > 0.002 || self.iris > 0.002
    }
}

/// Valores que consume `rifle_scope.wesl` para un fotograma.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScopeFrame {
    pub active: bool,
    pub aspect: f32,
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub vignette_opacity: f32,
    pub eyebox: Vec2,
    pub signed_defocus: f32,
    pub iris: f32,
    pub cross_scale: f32,
    pub zoom_norm: f32,
    pub target_fov_deg: f32,
    pub hide_body: bool,
}

impl Default for ScopeFrame {
    fn default() -> Self {
        Self {
            active: false,
            aspect: 16.0 / 9.0,
            inner_radius: 0.23,
            outer_radius: 0.43,
            vignette_opacity: 0.0,
            eyebox: Vec2::ZERO,
            signed_defocus: 0.0,
            iris: 0.0,
            cross_scale: 1.0,
            zoom_norm: 0.0,
            target_fov_deg: 60.0,
            hide_body: false,
        }
    }
}

impl ScopeFrame {
    /// Alias de [`Self::active`]: hay algo de mira que dibujar.
    pub fn visible(&self) -> bool {
        self.active
    }
}

/// Nivel de calidad bajo: menos taps de desenfoque y sin franja cromática.
pub fn use_lite_mode(quality_tier: u32) -> bool {
    quality_tier == 0
}

/// ¿Debe abrirse la mira? Vista local, vivo, sin menú modal, con arma y apuntando.
pub fn should_be_scoped(
    local_view: bool,
    dead: bool,
    downed: bool,
    modal_or_menu_open: bool,
    has_firearm: bool,
    uses_scope: bool,
    aiming: bool,
) -> bool {
    local_view && !dead && !downed && !modal_or_menu_open && has_firearm && uses_scope && aiming
}

/// Avanza un escalón de zoom (+1 acerca, -1 aleja), acotado a [0, 1].
pub fn step_zoom(current_target: f32, direction: f32, spec: &ScopeSpec) -> f32 {
    if !spec.uses_scope || !spec.variable_zoom {
        return 0.0;
    }
    let step = if spec.zoom_step > 0.001 { spec.zoom_step } else { 0.12 };
    (current_target + direction.signum() * step).clamp(0.0, 1.0)
}

/// FOV vertical objetivo (grados) para el zoom actual: lerp amplio → estrecho, acotado 5..130.
pub fn target_fov(spec: &ScopeSpec, current_zoom_norm: f32) -> f32 {
    let wide = spec.wide_fov_deg;
    let narrow = spec.narrow_fov_deg;
    if wide <= 1.0 || narrow <= 1.0 {
        return spec.ads_fov_deg;
    }
    (wide + (narrow - wide) * current_zoom_norm).clamp(5.0, 130.0)
}

/// Escala de sensibilidad óptica: el mismo movimiento del ratón recorre la misma distancia
/// en pantalla a cualquier zoom (tan actual / tan referencia, acotado a 0.05..=1).
pub fn look_sensitivity_scale(current_fov_deg: f32, reference_fov_deg: f32) -> f32 {
    if current_fov_deg <= 1.0 || reference_fov_deg <= 1.0 {
        return 1.0;
    }
    let cur = current_fov_deg.clamp(5.0, 130.0);
    let reference = reference_fov_deg.clamp(5.0, 130.0);
    let ratio = (cur * 0.5).to_radians().tan() / (reference * 0.5).to_radians().tan();
    ratio.clamp(0.05, 1.0)
}

/// Radio exterior del bisel normalizado a la altura del visor (misma fórmula que el shader).
pub fn scope_bezel_radius_normalized(aspect_ratio: f32, inner_radius: f32) -> f32 {
    let aspect = aspect_ratio.max(0.1);
    let portrait_fit = (aspect / 0.65).min(1.0);
    (inner_radius * portrait_fit).max(0.05 * portrait_fit) * 1.03
}

/// Paso analítico exacto de un oscilador armónico amortiguado:
/// `x'' + d·x' + k·(x - target) = 0` (subcrítico, crítico o sobreamortiguado).
pub fn step_harmonic_spring(
    value: &mut f32,
    velocity: &mut f32,
    target: f32,
    stiffness: f32,
    damping: f32,
    dt: f32,
) {
    if dt <= 0.0 {
        return;
    }
    let k = stiffness.max(1e-4);
    let d = damping.max(0.0);
    let omega = k.sqrt();
    let zeta = d / (2.0 * omega);
    let x0 = *value - target;
    let v0 = *velocity;

    if zeta < 0.9995 {
        let wd = omega * (1.0 - zeta * zeta).sqrt();
        let exp = (-zeta * omega * dt).exp();
        let (sin, cos) = (wd * dt).sin_cos();
        let b = (v0 + zeta * omega * x0) / wd;
        *value = target + exp * (x0 * cos + b * sin);
        *velocity = exp * ((b * wd - zeta * omega * x0) * cos - (x0 * wd + zeta * omega * b) * sin);
    } else if zeta <= 1.0005 {
        let exp = (-omega * dt).exp();
        let b = v0 + omega * x0;
        *value = target + exp * (x0 + b * dt);
        *velocity = exp * (b - omega * (x0 + b * dt));
    } else {
        let root = (zeta * zeta - 1.0).sqrt();
        let r1 = -omega * (zeta - root);
        let r2 = -omega * (zeta + root);
        let c2 = (v0 - r1 * x0) / (r2 - r1);
        let c1 = x0 - c2;
        let e1 = (r1 * dt).exp();
        let e2 = (r2 * dt).exp();
        *value = target + c1 * e1 + c2 * e2;
        *velocity = c1 * r1 * e1 + c2 * r2 * e2;
    }
}

/// Interpolación exponencial independiente de los FPS (equivalente a `FInterpTo`).
pub fn exp_interp_to(current: f32, target: f32, dt: f32, speed: f32) -> f32 {
    if dt <= 0.0 || speed <= 0.0 {
        return current;
    }
    current + (target - current) * (1.0 - (-speed * dt).exp())
}

/// Dispara el retroceso de la mira (una vez por disparo). Soporta el retroceso pesado en
/// dos fases (compresión + rebote) y el resto de armas con pulso amortiguado.
pub fn trigger_shot_kick(state: &mut ScopeState, spec: &ScopeSpec, random_unit_x: f32) {
    if !spec.uses_scope {
        return;
    }
    let kick = spec.iris_kick.max(0.05);
    let cross_kick = spec.cross_kick.max(0.10);

    if spec.heavy {
        let dwell = if HEAVY_DWELL_S > 0.01 { HEAVY_DWELL_S } else { 0.06 };
        let burst_mult = HEAVY_BURST_MULT;
        state.heavy_dwell_timer = dwell;
        state.heavy_kick_pending_burst = true;
        state.pending_burst_impulse = kick * 35.0 * burst_mult;
        state.pending_cross_surge = cross_kick * 16.0;

        state.iris = 1.35;
        state.iris_velocity = 0.0;
        state.cross_scale_velocity += cross_kick * 26.0;
        state.zoom_velocity += kick * 25.0;
    } else {
        state.iris_velocity = (state.iris_velocity + kick * 22.0).clamp(-8.0, 14.0);
        state.zoom_velocity = (state.zoom_velocity + kick * 15.0).clamp(-5.0, 10.0);
        state.cross_scale_velocity = (state.cross_scale_velocity + cross_kick * 18.0).clamp(-6.0, 16.0);
    }

    let recoil_kick_base = if spec.shadow_recoil_kick > 0.0 {
        spec.shadow_recoil_kick
    } else {
        0.035
    };
    let auto_recoil_scale = if spec.heavy { 1.0 } else { 0.35 };
    let kick_x = random_unit_x.clamp(-1.0, 1.0) * 0.4 * recoil_kick_base * kick * auto_recoil_scale;
    let kick_y = recoil_kick_base * kick * if spec.heavy { 1.4 } else { 0.45 };

    state.eyebox_offset = Vec2::new(
        (state.eyebox_offset.x + kick_x).clamp(-0.06, 0.06),
        (state.eyebox_offset.y + kick_y).clamp(-0.04, 0.08),
    );
    let vel_scale = if spec.heavy { 80.0 } else { 45.0 };
    state.eyebox_velocity = Vec2::new(
        (state.eyebox_velocity.x + kick_x * vel_scale).clamp(-2.5, 2.5),
        (state.eyebox_velocity.y + kick_y * vel_scale).clamp(-2.0, 3.0),
    );
    state.kick_count = state.kick_count.wrapping_add(1);
}

fn wrap_angle(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Avanza los muelles de la mira y devuelve los valores para el shader de este fotograma.
/// `camera_yaw_rad` crece girando a la IZQUIERDA y `camera_pitch_rad` creciendo mirando ARRIBA.
#[allow(clippy::too_many_arguments)]
pub fn step(
    state: &mut ScopeState,
    scoped: bool,
    spec: &ScopeSpec,
    camera_yaw_rad: f32,
    camera_pitch_rad: f32,
    aspect_ratio: f32,
    delta_seconds: f32,
) -> ScopeFrame {
    let dt = delta_seconds.clamp(0.0, MAX_FRAME_DT);

    // Retroceso pesado en dos fases: compresión con el iris cerrado y rebote al soltar.
    if state.heavy_dwell_timer > 0.0 {
        state.heavy_dwell_timer = (state.heavy_dwell_timer - dt).max(0.0);
        state.iris = state.iris.max(1.35);
        state.iris_velocity = 0.0;
        if state.heavy_dwell_timer <= 0.0 && state.heavy_kick_pending_burst {
            state.heavy_kick_pending_burst = false;
            state.iris_velocity -= state.pending_burst_impulse;
            state.cross_scale_velocity += state.pending_cross_surge;
            state.pending_burst_impulse = 0.0;
            state.pending_cross_surge = 0.0;
        }
    }

    // Iris: entrada subamortiguada, salida críticamente amortiguada (sin rebote).
    let iris_target = if scoped { 1.0 } else { 0.0 };
    let damping = if scoped {
        if spec.heavy { IRIS_HEAVY_DAMPING } else { IRIS_SPRING_DAMPING }
    } else {
        IRIS_EXIT_DAMPING
    };
    step_harmonic_spring(
        &mut state.iris,
        &mut state.iris_velocity,
        iris_target,
        IRIS_SPRING_STIFFNESS,
        damping,
        dt,
    );
    if !scoped && state.iris <= 0.001 && state.iris_velocity.abs() < 0.05 {
        state.iris = 0.0;
        state.iris_velocity = 0.0;
    }

    let target_opacity = if scoped || state.iris > 0.01 { 1.0 } else { 0.0 };
    state.vignette_opacity = exp_interp_to(state.vignette_opacity, target_opacity, dt, FADE_SPEED);
    if !scoped && state.iris <= 0.001 && state.vignette_opacity <= 0.002 {
        state.vignette_opacity = 0.0;
    }

    // Zoom variable.
    let target_zoom = if spec.uses_scope && spec.variable_zoom {
        state.zoom_target.clamp(0.0, 1.0)
    } else {
        0.0
    };
    step_harmonic_spring(
        &mut state.zoom_norm,
        &mut state.zoom_velocity,
        target_zoom,
        ZOOM_SPRING_STIFFNESS,
        ZOOM_SPRING_DAMPING,
        dt,
    );

    // Cruz roja central: ~12 % de sobreimpulso, se asienta en ~0.15 s.
    let (cross_stiffness, cross_damping) = spec.cross_spring;
    let cross_stiffness = if cross_stiffness > 1.0 { cross_stiffness } else { 240.0 };
    let cross_damping = if cross_damping > 0.1 { cross_damping } else { 16.0 };
    step_harmonic_spring(
        &mut state.cross_scale,
        &mut state.cross_scale_velocity,
        1.0,
        cross_stiffness,
        cross_damping,
        dt,
    );
    if (state.cross_scale - 1.0).abs() <= 0.001 && state.cross_scale_velocity.abs() <= 0.005 {
        state.cross_scale = 1.0;
        state.cross_scale_velocity = 0.0;
    }

    // Sombra de paralaje del *eyebox* según la velocidad angular de la cámara.
    let mut target_eyebox = Vec2::ZERO;
    if scoped {
        if !state.has_last_look {
            state.last_yaw_rad = camera_yaw_rad;
            state.last_pitch_rad = camera_pitch_rad;
            state.has_last_look = true;
        } else if dt > 0.0001 {
            let d_yaw_deg = wrap_angle(camera_yaw_rad - state.last_yaw_rad).to_degrees();
            let d_pitch_deg = wrap_angle(camera_pitch_rad - state.last_pitch_rad).to_degrees();
            state.last_yaw_rad = camera_yaw_rad;
            state.last_pitch_rad = camera_pitch_rad;

            let yaw_rate = d_yaw_deg / dt;
            let pitch_rate = d_pitch_deg / dt;
            let angular_speed = (yaw_rate * yaw_rate + pitch_rate * pitch_rate).sqrt();
            if angular_speed > EYEBOX_DEADZONE_DEG_PER_SEC {
                let linear_ratio =
                    (angular_speed - EYEBOX_DEADZONE_DEG_PER_SEC) / angular_speed;
                let active_ratio = linear_ratio * linear_ratio;
                let sensitivity = spec.shadow_sensitivity.max(1.8e-4);
                let max_occlusion = spec.shadow_max_occlusion.max(0.055);
                target_eyebox = Vec2::new(
                    (yaw_rate * active_ratio * sensitivity).clamp(-max_occlusion, max_occlusion),
                    (pitch_rate * active_ratio * sensitivity).clamp(-max_occlusion, max_occlusion),
                );
            }
        }
    } else {
        state.has_last_look = false;
    }

    let (mut ex, mut evx) = (state.eyebox_offset.x, state.eyebox_velocity.x);
    let (mut ey, mut evy) = (state.eyebox_offset.y, state.eyebox_velocity.y);
    step_harmonic_spring(
        &mut ex,
        &mut evx,
        target_eyebox.x,
        EYEBOX_SPRING_STIFFNESS,
        EYEBOX_SPRING_DAMPING,
        dt,
    );
    step_harmonic_spring(
        &mut ey,
        &mut evy,
        target_eyebox.y,
        EYEBOX_SPRING_STIFFNESS,
        EYEBOX_SPRING_DAMPING,
        dt,
    );
    state.eyebox_offset = Vec2::new(ex, ey);
    state.eyebox_velocity = Vec2::new(evx, evy);
    if target_eyebox == Vec2::ZERO
        && state.eyebox_offset.x.abs() <= 0.001
        && state.eyebox_offset.y.abs() <= 0.001
        && state.eyebox_velocity.x.abs() <= 0.005
        && state.eyebox_velocity.y.abs() <= 0.005
    {
        state.eyebox_offset = Vec2::ZERO;
        state.eyebox_velocity = Vec2::ZERO;
    }

    // El cuerpo no reaparece hasta que el iris se ha cerrado lo bastante.
    let restore_delay = spec.body_restore_delay.clamp(0.0, 1.0);
    state.body_restore_timer = if scoped {
        0.0
    } else {
        (state.body_restore_timer + dt).min(10.0)
    };
    let hide_body = scoped || state.iris > 0.05 || state.body_restore_timer < restore_delay;

    let has_scope = spec.uses_scope;
    let radius_wide = if has_scope { spec.radius_wide } else { 0.23 };
    let radius_narrow = if has_scope { spec.radius_narrow } else { 0.16 };
    let inner = radius_wide + (radius_narrow - radius_wide) * state.zoom_norm;
    let feather = if has_scope { spec.feather } else { 0.20 };
    let outer = inner + feather.max(0.01);
    let strength = if has_scope { spec.vignette_strength } else { 1.0 };
    let defocus_mult = spec.shadow_defocus;
    let signed_defocus = if scoped {
        defocus_mult
    } else {
        -defocus_mult.max(0.001)
    };
    let target_fov_deg = if has_scope {
        target_fov(spec, state.zoom_norm)
    } else {
        0.0
    };

    ScopeFrame {
        active: state.is_visible(),
        aspect: aspect_ratio.max(0.1),
        inner_radius: inner,
        outer_radius: outer,
        vignette_opacity: (state.vignette_opacity * strength).clamp(0.0, 1.0),
        eyebox: state.eyebox_offset,
        signed_defocus,
        iris: state.iris,
        cross_scale: state.cross_scale,
        zoom_norm: state.zoom_norm,
        target_fov_deg,
        hide_body,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(state: &mut ScopeState, scoped: bool, spec: &ScopeSpec, dt: f32) -> ScopeFrame {
        step(state, scoped, spec, 0.0, 0.0, 16.0 / 9.0, dt)
    }

    #[test]
    fn fov_ramps_from_wide_to_narrow() {
        let spec = ScopeSpec::default();
        assert!((target_fov(&spec, 0.0) - 60.0).abs() < 1e-4);
        assert!((target_fov(&spec, 0.5) - 44.0).abs() < 1e-4);
        assert!((target_fov(&spec, 1.0) - 28.0).abs() < 1e-4);
        let bad = ScopeSpec { wide_fov_deg: 0.0, ads_fov_deg: 55.0, ..spec };
        assert_eq!(target_fov(&bad, 0.5), 55.0);
        let clamp_low = ScopeSpec { wide_fov_deg: 2.0, narrow_fov_deg: 1.5, ..spec };
        assert_eq!(target_fov(&clamp_low, 0.0), 5.0);
        let bad_narrow = ScopeSpec { narrow_fov_deg: 0.5, ads_fov_deg: 55.0, ..spec };
        assert_eq!(target_fov(&bad_narrow, 0.5), 55.0);
        let extreme = ScopeSpec { wide_fov_deg: 200.0, narrow_fov_deg: 140.0, ..spec };
        assert!((target_fov(&extreme, 1.0) - 130.0).abs() < 1e-4);
    }

    #[test]
    fn look_sensitivity_scales_with_zoom_and_clamps() {
        let same = look_sensitivity_scale(60.0, 60.0);
        assert!((same - 1.0).abs() < 1e-4);
        let zoomed = look_sensitivity_scale(28.0, 60.0);
        assert!(zoomed < 0.5 && zoomed > 0.3, "{zoomed}");
        assert_eq!(look_sensitivity_scale(0.0, 60.0), 1.0);
        assert_eq!(look_sensitivity_scale(60.0, 0.0), 1.0);
        assert!(look_sensitivity_scale(5.0, 130.0) >= 0.05);
        assert!(look_sensitivity_scale(130.0, 5.0) <= 1.0);
        // Simétrico y siempre dentro de los límites.
        for (cur, reference) in [(5.0, 130.0), (130.0, 5.0), (28.0, 60.0), (60.0, 28.0)] {
            let s = look_sensitivity_scale(cur, reference);
            assert!((0.05..=1.0).contains(&s), "{cur}/{reference}: {s}");
        }
    }

    #[test]
    fn zoom_step_is_clamped_and_requires_variable_scope() {
        let spec = ScopeSpec::default();
        assert!((step_zoom(0.0, 1.0, &spec) - 0.12).abs() < 1e-5);
        assert!((step_zoom(0.95, 1.0, &spec) - 1.0).abs() < 1e-5);
        assert!((step_zoom(0.05, -1.0, &spec)).abs() < 1e-5);
        assert!((step_zoom(0.5, -3.0, &spec) - 0.38).abs() < 1e-5);
        let fixed = ScopeSpec { variable_zoom: false, ..spec };
        assert_eq!(step_zoom(0.5, 1.0, &fixed), 0.0);
        let unarmed = ScopeSpec { uses_scope: false, ..spec };
        assert_eq!(step_zoom(0.5, 1.0, &unarmed), 0.0);
    }

    #[test]
    fn should_be_scoped_needs_every_condition() {
        assert!(should_be_scoped(true, false, false, false, true, true, true));
        for case in [
            (false, false, false, false, true, true, true),
            (true, true, false, false, true, true, true),
            (true, false, true, false, true, true, true),
            (true, false, false, true, true, true, true),
            (true, false, false, false, false, true, true),
            (true, false, false, false, true, false, true),
            (true, false, false, false, true, true, false),
        ] {
            assert!(!should_be_scoped(
                case.0, case.1, case.2, case.3, case.4, case.5, case.6
            ));
        }
    }

    #[test]
    fn harmonic_spring_matches_closed_forms_for_every_regime() {
        // Subcrítico: sale de 0 hacia 1 y se asienta.
        let (mut x, mut v) = (0.0, 0.0);
        for _ in 0..240 {
            step_harmonic_spring(&mut x, &mut v, 1.0, 165.0, 11.5, 1.0 / 60.0);
        }
        assert!((x - 1.0).abs() < 1e-3, "{x}");
        // Crítico: sin sobreimpulso apreciable.
        let (mut x, mut v) = (0.0, 0.0);
        let (k, w) = (100.0, 10.0);
        for _ in 0..240 {
            step_harmonic_spring(&mut x, &mut v, 1.0, k, 2.0 * w, 1.0 / 60.0);
        }
        assert!((x - 1.0).abs() < 1e-3, "{x}");
        // Sobreamortiguado: converge sin oscilar.
        let (mut x, mut v) = (0.0, 0.0);
        let mut last = x;
        for _ in 0..240 {
            step_harmonic_spring(&mut x, &mut v, 1.0, 64.0, 30.0, 1.0 / 60.0);
            assert!(x >= last - 1e-6, "sin rebote: {last} -> {x}");
            last = x;
        }
        assert!((x - 1.0).abs() < 1e-3, "{x}");
        // dt nulo no cambia nada.
        let (mut x, mut v) = (0.4, 0.2);
        step_harmonic_spring(&mut x, &mut v, 1.0, 10.0, 2.0, 0.0);
        assert_eq!((x, v), (0.4, 0.2));
    }

    #[test]
    fn shot_kick_decays_and_returns_to_rest() {
        let spec = ScopeSpec::default();
        let mut state = ScopeState::initial();
        tick(&mut state, true, &spec, 0.016);
        for _ in 0..120 {
            tick(&mut state, true, &spec, 0.016);
        }
        assert!(state.iris > 0.99 && (state.cross_scale - 1.0).abs() < 1e-3);
        trigger_shot_kick(&mut state, &spec, 0.5);
        assert_eq!(state.kick_count, 1);
        assert!(state.iris_velocity > 0.0 && state.cross_scale_velocity > 0.0);
        assert!(state.eyebox_offset.length() > 0.0);
        let (mut peak_cross, mut peak_iris) = (1.0_f32, state.iris);
        for _ in 0..240 {
            tick(&mut state, true, &spec, 0.016);
            peak_cross = peak_cross.max(state.cross_scale);
            peak_iris = peak_iris.max(state.iris);
        }
        assert!(peak_cross > 1.05, "la cruz se expande: {peak_cross}");
        assert!(peak_iris > 1.0, "el iris se comprime: {peak_iris}");
        assert!((state.cross_scale - 1.0).abs() < 1e-3, "{}", state.cross_scale);
        assert!((state.iris - 1.0).abs() < 1e-3, "{}", state.iris);
        assert!(state.eyebox_offset.length() < 1e-3);
    }

    #[test]
    fn heavy_shot_kick_uses_two_phase_dwell() {
        let spec = ScopeSpec { heavy: true, ..ScopeSpec::default() };
        let mut state = ScopeState::initial();
        tick(&mut state, true, &spec, 0.016);
        trigger_shot_kick(&mut state, &spec, 0.0);
        assert!(state.heavy_kick_pending_burst);
        assert!(state.iris >= 1.35);
        // Tras la pausa, el rebote descarga el impulso pendiente.
        for _ in 0..10 {
            tick(&mut state, true, &spec, 0.016);
        }
        assert!(!state.heavy_kick_pending_burst);
        assert!(state.iris_velocity < 0.0, "rebote hacia fuera: {}", state.iris_velocity);
        for _ in 0..300 {
            tick(&mut state, true, &spec, 0.016);
        }
        assert!((state.iris - 1.0).abs() < 0.01, "{}", state.iris);
    }

    #[test]
    fn eyebox_respects_deadzone_and_clamps() {
        let spec = ScopeSpec::default();
        let mut state = ScopeState::initial();
        let dt = 1.0 / 60.0;
        // Un giro suave por debajo de la zona muerta no mueve el eyebox.
        let mut yaw = 0.0;
        let slow_rate = 20.0_f32.to_radians();
        for _ in 0..10 {
            yaw += slow_rate * dt;
            step(&mut state, true, &spec, yaw, 0.0, 16.0 / 9.0, dt);
        }
        assert!(state.eyebox_offset.length() < 1e-4, "{:?}", state.eyebox_offset);

        // Giro rápido sostenido: se mueve y queda acotado.
        let fast_rate = 300.0_f32.to_radians();
        for _ in 0..20 {
            yaw -= fast_rate * dt;
            step(&mut state, true, &spec, yaw, 0.0, 16.0 / 9.0, dt);
        }
        let offset = state.eyebox_offset;
        assert!(offset.x < -0.001, "girar a la derecha (yaw baja) desplaza el ojo: {offset:?}");
        assert!(offset.x >= -spec.shadow_max_occlusion - 1e-4);
        assert!(offset.y >= -spec.shadow_max_occlusion - 1e-4);
        assert!(offset.y <= spec.shadow_max_occlusion + 1e-4);
    }

    #[test]
    fn springs_are_frame_rate_independent() {
        let spec = ScopeSpec::default();
        let run = |steps: usize, dt: f32| {
            let mut state = ScopeState::initial();
            state.zoom_target = 1.0;
            trigger_shot_kick(&mut state, &spec, 0.3);
            for _ in 0..steps {
                tick(&mut state, true, &spec, dt);
            }
            state
        };
        let a = run(60, 1.0 / 60.0);
        let b = run(240, 1.0 / 240.0);
        assert!((a.iris - b.iris).abs() < 1e-3, "{} vs {}", a.iris, b.iris);
        assert!((a.zoom_norm - b.zoom_norm).abs() < 1e-3, "{} vs {}", a.zoom_norm, b.zoom_norm);
        assert!((a.cross_scale - b.cross_scale).abs() < 1e-2, "{} vs {}", a.cross_scale, b.cross_scale);
        assert!((a.eyebox_offset - b.eyebox_offset).length() < 1e-3);
    }

    #[test]
    fn opacity_fades_and_body_restores_when_unscoping() {
        let spec = ScopeSpec::default();
        let mut state = ScopeState::initial();
        assert!(!state.is_visible());
        let mut frame = tick(&mut state, true, &spec, 1.0 / 60.0);
        for _ in 0..60 {
            frame = tick(&mut state, true, &spec, 1.0 / 60.0);
        }
        assert!(frame.active && frame.vignette_opacity > 0.99 && frame.iris > 0.99);
        assert!(frame.hide_body);
        assert!((frame.vignette_opacity - 1.0).abs() < 0.01);

        let mut frames_until_hidden = 0;
        while state.is_visible() && frames_until_hidden < 600 {
            frame = tick(&mut state, false, &spec, 1.0 / 60.0);
            frames_until_hidden += 1;
            if frames_until_hidden < 10 {
                assert!(frame.hide_body, "sigue oculto mientras el iris cierra");
            }
        }
        assert!(!state.is_visible(), "viñeta e iris acaban a cero");
        assert_eq!(state.iris, 0.0);
        assert_eq!(state.vignette_opacity, 0.0);
        assert!(!frame.active);
        assert!(!frame.hide_body);
        // Se queda a cero y no molesta.
        for _ in 0..60 {
            let f = tick(&mut state, false, &spec, 1.0 / 60.0);
            assert!(!f.active && f.vignette_opacity == 0.0 && !f.hide_body);
        }
    }

    #[test]
    fn active_only_when_opacity_or_iris_is_above_threshold() {
        let spec = ScopeSpec::default();
        let mut state = ScopeState::initial();
        assert!(!state.is_visible());
        state.vignette_opacity = 0.002;
        assert!(!state.is_visible(), "empate en el umbral no es visible");
        state.vignette_opacity = 0.0021;
        assert!(state.is_visible());
        state.vignette_opacity = 0.0;
        state.iris = 0.0021;
        assert!(state.is_visible());
        state.iris = 0.002;
        assert!(!state.is_visible());
        state.iris = 0.0;
        let frames = 30;
        for _ in 0..frames {
            let f = tick(&mut state, true, &spec, 0.016);
            assert!(f.active);
        }
    }

    #[test]
    fn lite_mode_is_for_low_quality_only() {
        assert!(use_lite_mode(0));
        assert!(!use_lite_mode(1));
        assert!(!use_lite_mode(2));
        assert!(!use_lite_mode(3));
    }

    #[test]
    fn bezel_radius_matches_shader_portrait_fit() {
        let landscape = scope_bezel_radius_normalized(16.0 / 9.0, 0.23);
        assert!((landscape - 0.23 * 1.03).abs() < 1e-5);
        let portrait = scope_bezel_radius_normalized(0.5, 0.23);
        assert!(portrait < landscape);
        assert!((portrait - 0.23 * (0.5 / 0.65) * 1.03).abs() < 1e-5);
    }
}
