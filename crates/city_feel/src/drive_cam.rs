//! Cámara de acción de conducción: seguimiento con inercia, FOV por velocidad,
//! aceleración y nitro, frenada que pega la cámara al coche, balanceo en curva y
//! derrape, vibración breve al cambiar de marcha y rumor de velocidad.
//!
//! Es lógica pura (solo `glam` y [`FloatSpring`]): el juego le pasa el estado del
//! coche y los mandos, y aplica la pose/FOV que devuelve. No conoce Bevy ni la
//! geometría de la ciudad (la colisión de cámara la resuelve el llamador).

use glam::Vec3;

use crate::FloatSpring;

/// Tamaño del chasis de referencia (`VehicleSpec::CAR`), para escalar la cámara
/// de coches más grandes (furgonetas, autobuses, camiones).
const CAR_SIZE_M: Vec3 = Vec3::new(1.8, 0.6, 4.2);
/// Distancia base de la cámara al foco, antes de sumar el tamaño del vehículo.
const BASE_DISTANCE_M: f32 = 6.0;
/// FOV base en reposo (grados).
const BASE_FOV_DEG: f32 = 58.0;
/// Rumor de alta velocidad: empieza al 50 % de la velocidad máxima del coche y llega al máximo al 88 %.
pub const SPEED_RUMBLE_START: f32 = 0.50;
pub const SPEED_RUMBLE_FULL: f32 = 0.88;
/// Amplitudes máximas del rumor de velocidad en cámara (rad / m) a intensidad Normal.
const RUMBLE_PITCH_RAD: f32 = 0.0032;
const RUMBLE_ROLL_RAD: f32 = 0.0023;
const RUMBLE_YAW_RAD: f32 = 0.0016;
const RUMBLE_Y_M: f32 = 0.0045;
/// Muelle vertical que absorbe badenes, saltos y aterrizajes (Hz y amortiguación).
const VERTICAL_SPRING_HZ: f32 = 2.6;
const VERTICAL_SPRING_DAMPING: f32 = 0.72;
/// Retraso máximo del foco vertical respecto al coche (m) y salto que se engancha sin muelle.
const MAX_VERTICAL_LAG_M: f32 = 0.85;
const VERTICAL_SNAP_M: f32 = 3.0;
/// Límites de la adaptación parcial a la pendiente del terreno y al cabeceo/balanceo del coche.
const MAX_TILT_PITCH_RAD: f32 = 0.24;
const MAX_TILT_ROLL_RAD: f32 = 0.14;

/// Intensidad de la cámara de acción (Ajustes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DriveCamIntensity {
    /// Movimientos sutiles, para quien prioriza comodidad.
    Soft,
    /// Ajuste de fábrica: cambios claros sin marear.
    #[default]
    Normal,
    /// Más FOV, más acercamiento al frenar y vibraciones más presentes.
    Marked,
}

impl DriveCamIntensity {
    pub const ALL: [Self; 3] = [Self::Soft, Self::Normal, Self::Marked];

    pub fn key(self) -> &'static str {
        match self {
            Self::Soft => "suave",
            Self::Normal => "normal",
            Self::Marked => "marcada",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "suave" | "soft" | "baja" => Some(Self::Soft),
            "normal" | "media" => Some(Self::Normal),
            "marcada" | "marked" | "alta" | "arcade" => Some(Self::Marked),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Soft => "Suave",
            Self::Normal => "Normal",
            Self::Marked => "Marcada",
        }
    }

    /// Multiplicador de amplitudes (no cambia los tiempos).
    pub fn gain(self) -> f32 {
        match self {
            Self::Soft => 0.55,
            Self::Normal => 1.0,
            Self::Marked => 1.45,
        }
    }

    /// Multiplicador del rumor de alta velocidad (Suave ≈ ×0,6; Marcada ≈ ×1,3).
    pub fn rumble_gain(self) -> f32 {
        match self {
            Self::Soft => 0.6,
            Self::Normal => 1.0,
            Self::Marked => 1.3,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Soft => Self::Normal,
            Self::Normal => Self::Marked,
            Self::Marked => Self::Soft,
        }
    }

    pub fn previous(self) -> Self {
        match self {
            Self::Soft => Self::Marked,
            Self::Normal => Self::Soft,
            Self::Marked => Self::Normal,
        }
    }
}

/// Estado del coche y mandos que entran en la cámara en un fotograma.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriveCamInput {
    /// Rumbo del coche (rad), mismo convenio que `MainCamera::yaw`.
    pub heading_yaw: f32,
    /// Velocidad longitudinal con signo (m/s).
    pub speed_ms: f32,
    /// Velocidad máxima del coche (m/s), para normalizar la velocidad.
    pub max_speed_ms: f32,
    /// Aceleración longitudinal real (m/s², positiva acelerando hacia delante).
    pub accel_ms2: f32,
    /// Gas pedido en `-1..1`.
    pub throttle: f32,
    /// Freno de servicio mientras se va hacia delante, en `0..1`.
    pub brake: f32,
    pub handbrake: bool,
    /// Dirección pedida en `-1..1` (positivo = izquierda).
    pub steer: f32,
    /// Ángulo de deslizamiento (rad).
    pub slip_angle_rad: f32,
    /// Nivel de derrape en `0..1`.
    pub drift: f32,
    pub gear: i8,
    /// Vueltas de motor normalizadas en `0..1`.
    pub rpm: f32,
    pub nitro: bool,
    pub grounded: bool,
    /// Altura del centro del chasis en el mundo (m): el muelle vertical absorbe badenes, saltos y aterrizajes.
    pub car_y: f32,
    /// Cabeceo del coche (rad; positivo morro arriba).
    pub car_pitch_rad: f32,
    /// Balanceo del coche (rad; positivo lado derecho arriba).
    pub car_roll_rad: f32,
    /// Pendiente del terreno bajo el coche en el sentido de avance (rad; positivo cuesta arriba).
    pub ground_pitch_rad: f32,
    /// Pendiente lateral del terreno (rad; positivo lado derecho arriba).
    pub ground_roll_rad: f32,
    /// Tamaño del vehículo en metros (para escalar distancia y altura).
    pub size_m: Vec3,
    /// Órbita manual del ratón (rad) respecto a la cámara automática.
    pub orbit_yaw: f32,
    pub orbit_pitch: f32,
    /// Zoom de rueda (`1.0` = normal).
    pub zoom: f32,
    pub intensity: DriveCamIntensity,
    /// Si la sacudida está activada (ajuste `Sacudida` / `K` / `OC_SACUDIDA=0`).
    pub shake_enabled: bool,
    /// Paso de tiempo real del fotograma (s).
    pub dt: f32,
}

impl Default for DriveCamInput {
    fn default() -> Self {
        Self {
            heading_yaw: 0.0,
            speed_ms: 0.0,
            max_speed_ms: 56.0,
            accel_ms2: 0.0,
            throttle: 0.0,
            brake: 0.0,
            handbrake: false,
            steer: 0.0,
            slip_angle_rad: 0.0,
            drift: 0.0,
            gear: 1,
            rpm: 0.0,
            nitro: false,
            grounded: true,
            car_y: 0.0,
            car_pitch_rad: 0.0,
            car_roll_rad: 0.0,
            ground_pitch_rad: 0.0,
            ground_roll_rad: 0.0,
            size_m: CAR_SIZE_M,
            orbit_yaw: 0.0,
            orbit_pitch: 0.0,
            zoom: 1.0,
            intensity: DriveCamIntensity::Normal,
            shake_enabled: true,
            dt: 1.0 / 60.0,
        }
    }
}

/// Pose, encuadre y FOV calculados para el fotograma actual.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriveCamFrame {
    /// Orientación absoluta de la cámara (rad, convenio de `MainCamera::yaw`).
    pub yaw: f32,
    /// Inclinación vertical (rad; negativa mira hacia abajo).
    pub pitch: f32,
    /// Balanceo de cámara (rad, alrededor del eje de vista).
    pub roll: f32,
    /// Distancia al foco, ya con zoom aplicado (m).
    pub distance_m: f32,
    /// Altura absoluta del foco en el mundo (m): Y del coche suavizada por el muelle vertical + altura dinámica.
    pub focus_y_m: f32,
    /// Altura del foco sobre el centro del vehículo (m), incluyendo el retraso del muelle vertical.
    pub focus_height_m: f32,
    /// Desplazamiento lateral del foco sobre el eje derecho del coche (m).
    pub lateral_m: f32,
    /// Campo de visión vertical (rad).
    pub fov_rad: f32,
    /// Velocidad normalizada hacia delante (`0..1.25`).
    pub speed_ratio: f32,
    /// Mezcla de frenada (`0..1`): cuánto está pegada la cámara al coche.
    pub brake_blend: f32,
    /// Fuerza del pulso de cambio de marcha (`0` si no hay).
    pub gear_pulse: f32,
    /// Fuerza del rumor de velocidad (`0..1`).
    pub speed_rumble: f32,
}

impl Default for DriveCamFrame {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: -0.135,
            roll: 0.0,
            distance_m: BASE_DISTANCE_M,
            focus_y_m: 0.6,
            focus_height_m: 0.6,
            lateral_m: 0.0,
            fov_rad: BASE_FOV_DEG.to_radians(),
            speed_ratio: 0.0,
            brake_blend: 0.0,
            gear_pulse: 0.0,
            speed_rumble: 0.0,
        }
    }
}

/// Estado con memoria de la cámara de acción (un estado por coche conducido).
#[derive(Debug, Clone)]
pub struct DriveCamera {
    initialized: bool,
    fov: FloatSpring,
    distance: FloatSpring,
    pitch: FloatSpring,
    yaw: FloatSpring,
    roll: FloatSpring,
    lateral: FloatSpring,
    height: FloatSpring,
    vertical: FloatSpring,
    brake: FloatSpring,
    push: FloatSpring,
    nitro: FloatSpring,
    rumble: f32,
    rumble_time: f32,
    prev_gear: i8,
    gear_pulse_age: f32,
    gear_pulse_dur: f32,
    gear_pulse_strength: f32,
    gear_pulse_dir: f32,
}

impl Default for DriveCamera {
    fn default() -> Self {
        Self::new()
    }
}

impl DriveCamera {
    pub fn new() -> Self {
        Self {
            initialized: false,
            fov: FloatSpring::new(BASE_FOV_DEG.to_radians()),
            distance: FloatSpring::new(BASE_DISTANCE_M),
            pitch: FloatSpring::new(-0.135),
            yaw: FloatSpring::new(0.0),
            roll: FloatSpring::new(0.0),
            lateral: FloatSpring::new(0.0),
            height: FloatSpring::new(0.6),
            vertical: FloatSpring::new(0.0),
            brake: FloatSpring::new(0.0),
            push: FloatSpring::new(0.0),
            nitro: FloatSpring::new(0.0),
            rumble: 0.0,
            rumble_time: 0.0,
            prev_gear: 1,
            gear_pulse_age: 0.0,
            gear_pulse_dur: 0.0,
            gear_pulse_strength: 0.0,
            gear_pulse_dir: 0.0,
        }
    }

    /// Vuelve al estado inicial (al subir a un coche o cambiar de vehículo).
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn step(&mut self, input: &DriveCamInput) -> DriveCamFrame {
        let dt = input.dt.clamp(0.0, 0.05);
        let gain = input.intensity.gain();
        let speed_abs = input.speed_ms.abs();
        let max_speed = input.max_speed_ms.max(1.0);
        let ratio = (speed_abs / max_speed).clamp(0.0, 1.25);
        let forward_ratio = if input.speed_ms > 0.0 { ratio } else { 0.0 };
        let extra = input.size_m - CAR_SIZE_M;
        let extra_y = extra.y.max(0.0);
        let extra_z = extra.z.max(0.0);

        // Frenada de servicio: solo yendo hacia delante y sin freno de mano.
        let braking = input.speed_ms > 1.5 && !input.handbrake;
        let brake_target = if braking { input.brake.clamp(0.0, 1.0) } else { 0.0 };
        let push_target = {
            let gas = input.throttle.max(0.0).clamp(0.0, 1.0);
            let acc = (input.accel_ms2.max(0.0) / 9.0).clamp(0.0, 1.0);
            (acc * 0.65 + gas * 0.35) * if input.speed_ms >= -0.2 { 1.0 } else { 0.0 }
        };
        let nitro_target = if input.nitro && input.speed_ms >= -0.5 { 1.0 } else { 0.0 };
        let rumble_target = speed_rumble_envelope(input.speed_ms, input.max_speed_ms, input.grounded);

        let first = !self.initialized;
        if first {
            self.brake.reset(brake_target);
            self.push.reset(push_target);
            self.nitro.reset(nitro_target);
            self.rumble = rumble_target;
            self.rumble_time = 0.0;
            self.prev_gear = input.gear;
            self.gear_pulse_dur = 0.0;
            self.gear_pulse_age = 0.0;
            self.gear_pulse_strength = 0.0;
            self.gear_pulse_dir = 0.0;
        } else {
            self.brake.step(brake_target, 6.0, 1.0, dt);
            self.push.step(push_target, 3.0, 0.78, dt);
            self.nitro.step(nitro_target, 3.6, 0.72, dt);
            self.rumble += (rumble_target - self.rumble) * (1.0 - (-dt * 4.0).exp());

            if input.gear != self.prev_gear {
                let up = input.gear > self.prev_gear;
                let valid = input.gear > 0
                    && self.prev_gear > 0
                    && speed_abs > 6.0
                    && input.shake_enabled;
                if valid {
                    let load = 0.55 + 0.45 * input.rpm.clamp(0.0, 1.0);
                    let base = if up { 0.78 } else { 1.0 } * load;
                    self.gear_pulse_strength = base * gain;
                    self.gear_pulse_dir = if up { 1.0 } else { -1.0 };
                    self.gear_pulse_dur = if up { 0.16 } else { 0.20 };
                    self.gear_pulse_age = 0.0;
                }
                self.prev_gear = input.gear;
            }
            if !input.shake_enabled {
                self.gear_pulse_dur = 0.0;
                self.gear_pulse_strength = 0.0;
                self.gear_pulse_age = 0.0;
            }
        }

        // Pulso de cambio de marcha: tirón de FOV/altura y vibración breve que decae.
        let mut pulse = 0.0_f32;
        let mut vib_pitch = 0.0_f32;
        let mut vib_roll = 0.0_f32;
        let mut vib_yaw = 0.0_f32;
        let mut fov_gear = 0.0_f32;
        let mut height_gear = 0.0_f32;
        if self.gear_pulse_dur > 0.0 {
            if self.gear_pulse_age >= self.gear_pulse_dur {
                self.gear_pulse_dur = 0.0;
                self.gear_pulse_strength = 0.0;
            } else {
                let age = self.gear_pulse_age;
                let u = (age / self.gear_pulse_dur).clamp(0.0, 1.0);
                let decay = (1.0 - u).powf(1.8);
                let strength = self.gear_pulse_strength;
                let dir = self.gear_pulse_dir;
                let tau = std::f32::consts::TAU;
                pulse = strength * decay;
                vib_pitch = strength * dir * 0.009 * decay * (tau * 15.0 * age).sin();
                vib_roll = strength * dir * 0.0055 * decay * (tau * 19.0 * age).sin();
                vib_yaw = strength * dir * 0.0045 * decay * (tau * 13.0 * age + 0.6).sin();
                fov_gear = if dir > 0.0 {
                    -1.3 * strength * decay
                } else {
                    0.75 * strength * decay
                };
                height_gear = -0.018 * strength * decay;
                self.gear_pulse_age += dt;
            }
        }

        // Rumor de alta velocidad: capas no periódicas de pitch/roll/yaw y micro-jitter vertical,
        // solo con sacudida activa. La envolvente viene de `speed_rumble_envelope`.
        self.rumble_time += dt;
        let vib_gain = if input.shake_enabled { input.intensity.rumble_gain() } else { 0.0 };
        let rumble = self.rumble.clamp(0.0, 1.0);
        let tau = std::f32::consts::TAU;
        let wt = self.rumble_time;
        let pitch_wave = 0.55 * (tau * 23.0 * wt).sin()
            + 0.30 * (tau * 31.0 * wt + 0.8).sin()
            + 0.15 * (tau * 43.0 * wt + 1.9).sin();
        let roll_wave = 0.50 * (tau * 29.0 * wt + 0.4).sin()
            + 0.32 * (tau * 37.0 * wt + 1.7).sin()
            + 0.18 * (tau * 47.0 * wt).sin();
        let yaw_wave = 0.60 * (tau * 21.0 * wt + 0.3).sin() + 0.40 * (tau * 35.0 * wt + 2.1).sin();
        let y_wave = 0.60 * (tau * 25.0 * wt + 0.5).sin() + 0.40 * (tau * 41.0 * wt + 1.3).sin();
        let mod_w = 0.85 + 0.15 * (tau * 0.7 * wt).sin();
        let speed_vib_pitch = vib_gain * RUMBLE_PITCH_RAD * rumble * mod_w * pitch_wave;
        let speed_vib_roll = vib_gain * RUMBLE_ROLL_RAD * rumble * mod_w * roll_wave;
        let speed_vib_yaw = vib_gain * RUMBLE_YAW_RAD * rumble * mod_w * yaw_wave;
        let speed_vib_y = vib_gain * RUMBLE_Y_M * rumble * mod_w * y_wave;

        let brake_v = self.brake.value.clamp(0.0, 1.0);
        let push_v = self.push.value.clamp(0.0, 1.3);
        let nitro_v = self.nitro.value.clamp(0.0, 1.3);

        let fov_target = (BASE_FOV_DEG
            + gain * (12.0 * forward_ratio.powf(0.85) + 3.6 * push_v + 8.0 * nitro_v - 5.0 * brake_v)
            + fov_gear)
            .clamp(45.0, 96.0)
            .to_radians();

        let base_dist = BASE_DISTANCE_M + extra_z * 0.9;
        let dist_target = (base_dist
            + gain * (0.55 * push_v + 1.05 * nitro_v + 0.30 * forward_ratio)
            - base_dist * (0.22 * brake_v * gain))
            .max(base_dist * 0.55);

        let base_height = 0.60 + extra_y * 0.5;
        let height_target =
            (base_height + gain * (0.04 - 0.14 * brake_v - 0.03 * push_v) + height_gear).max(0.3);

        let ground_pitch = if input.grounded { input.ground_pitch_rad.clamp(-0.35, 0.35) } else { 0.0 };
        let ground_roll = if input.grounded { input.ground_roll_rad.clamp(-0.35, 0.35) } else { 0.0 };
        let car_pitch = input.car_pitch_rad.clamp(-0.5, 0.5);
        let car_roll = input.car_roll_rad.clamp(-0.5, 0.5);
        // Adaptación parcial: la cámara acompaña la cuesta y el cabeceo/balanceo del coche sin volcarse con él.
        let tilt_pitch = (0.28 * ground_pitch + 0.20 * car_pitch).clamp(-MAX_TILT_PITCH_RAD, MAX_TILT_PITCH_RAD);
        let tilt_roll = (0.16 * ground_roll + 0.22 * car_roll).clamp(-MAX_TILT_ROLL_RAD, MAX_TILT_ROLL_RAD);

        let base_pitch = -0.135 - extra_y * 0.08;
        let pitch_target = (base_pitch
            + gain * (0.025 * forward_ratio + 0.018 * push_v - 0.055 * brake_v)
            + input.orbit_pitch
            + tilt_pitch)
            .clamp(-1.15, 0.65);

        let look_bias = (gain
            * (0.055 * input.steer.clamp(-1.0, 1.0) * (0.35 + 0.65 * forward_ratio)
                - input.slip_angle_rad.clamp(-0.7, 0.7)
                    * (0.15 + 0.35 * input.drift.clamp(0.0, 1.0))))
        .clamp(-0.28, 0.28);
        let yaw_target = input.heading_yaw + look_bias + input.orbit_yaw;

        let lean = (input.steer.clamp(-1.0, 1.0) * 0.6
            + (input.slip_angle_rad / 0.6).clamp(-1.0, 1.0) * input.drift.clamp(0.0, 1.0) * 0.9)
            .clamp(-1.0, 1.0);
        let roll_target = ((-gain * 2.4_f32.to_radians() * lean * (0.3 + 0.7 * forward_ratio))
            .clamp(-0.10, 0.10)
            + tilt_roll)
            .clamp(-0.20, 0.20);

        let lat_target = (-gain
            * (0.20 * input.steer.clamp(-1.0, 1.0)
                + (input.slip_angle_rad / 0.6).clamp(-1.0, 1.0)
                    * 0.24
                    * input.drift.clamp(0.0, 1.0))
            * (0.25 + 0.75 * forward_ratio))
        .clamp(-0.55, 0.55);

        let follow_hz = (1.55 + gain * (0.35 + 0.85 * forward_ratio + 2.2 * brake_v)).clamp(1.2, 6.0);
        let fov_hz = if fov_target < self.fov.value { 4.0 } else { 2.6 };
        let dist_hz = if dist_target < self.distance.value { 4.5 } else { 2.2 };

        if first {
            self.fov.reset(fov_target);
            self.distance.reset(dist_target);
            self.pitch.reset(pitch_target);
            self.roll.reset(roll_target);
            self.lateral.reset(lat_target);
            self.height.reset(height_target);
            self.vertical.reset(input.car_y);
            self.yaw.reset(wrap_pi(yaw_target));
            self.initialized = true;
        } else {
            let cur_yaw = self.yaw.value;
            let err = wrap_pi(yaw_target - cur_yaw);
            self.yaw.step(cur_yaw + err, follow_hz, 0.78, dt);
            self.yaw.value = wrap_pi(self.yaw.value);
            self.fov.step(fov_target, fov_hz, 0.76, dt);
            self.distance.step(dist_target, dist_hz, 0.82, dt);
            self.pitch.step(pitch_target, 3.2, 0.80, dt);
            self.roll.step(roll_target, 2.8, 0.78, dt);
            self.lateral.step(lat_target, 2.6, 0.80, dt);
            self.height.step(height_target, 4.0, 0.85, dt);
            // Muelle vertical independiente sobre la Y del coche: absorbe badenes y aterrizajes.
            if (input.car_y - self.vertical.value).abs() > VERTICAL_SNAP_M {
                self.vertical.reset(input.car_y);
            } else {
                self.vertical.step(input.car_y, VERTICAL_SPRING_HZ, VERTICAL_SPRING_DAMPING, dt);
                let lag = (self.vertical.value - input.car_y).clamp(-MAX_VERTICAL_LAG_M, MAX_VERTICAL_LAG_M);
                if (self.vertical.value - (input.car_y + lag)).abs() > 1e-6 {
                    self.vertical.value = input.car_y + lag;
                    self.vertical.velocity = 0.0;
                }
            }
        }

        let zoom = input.zoom.clamp(0.45, 2.0);
        let focus_y = self.vertical.value + self.height.value + speed_vib_y;
        DriveCamFrame {
            yaw: wrap_pi(self.yaw.value + vib_yaw + speed_vib_yaw),
            pitch: (self.pitch.value + vib_pitch + speed_vib_pitch).clamp(-1.25, 0.75),
            roll: (self.roll.value + vib_roll + speed_vib_roll).clamp(-0.22, 0.22),
            distance_m: (self.distance.value * zoom).max(1.2),
            focus_y_m: focus_y,
            focus_height_m: focus_y - input.car_y,
            lateral_m: self.lateral.value,
            fov_rad: self.fov.value.clamp(45_f32.to_radians(), 96_f32.to_radians()),
            speed_ratio: forward_ratio,
            brake_blend: brake_v,
            gear_pulse: pulse,
            speed_rumble: vib_gain * rumble,
        }
    }
}

/// Envolvente 0..1 del rumor de alta velocidad: 0 por debajo del 50 % de la velocidad
/// máxima del coche, subida suave (smoothstep) y 1 desde el 88 %. En el aire es 0.
pub fn speed_rumble_envelope(speed_ms: f32, max_speed_ms: f32, grounded: bool) -> f32 {
    if !grounded {
        return 0.0;
    }
    let ratio = speed_ms.abs() / max_speed_ms.max(1.0);
    let t = ((ratio - SPEED_RUMBLE_START) / (SPEED_RUMBLE_FULL - SPEED_RUMBLE_START)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn wrap_pi(mut a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    a = (a + std::f32::consts::PI).rem_euclid(tau) - std::f32::consts::PI;
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cruise(intensity: DriveCamIntensity) -> DriveCamInput {
        DriveCamInput {
            heading_yaw: 0.0,
            speed_ms: 35.0,
            max_speed_ms: 56.0,
            throttle: 1.0,
            intensity,
            ..Default::default()
        }
    }

    fn run(cam: &mut DriveCamera, input: &mut DriveCamInput, seconds: f32) -> DriveCamFrame {
        let mut frame = DriveCamFrame::default();
        let steps = (seconds / input.dt).round() as usize;
        for _ in 0..steps {
            frame = cam.step(input);
        }
        frame
    }

    #[test]
    fn intensity_gains_scale_amplitudes_and_cycle_in_order() {
        assert!(DriveCamIntensity::Soft.gain() < DriveCamIntensity::Normal.gain());
        assert!(DriveCamIntensity::Normal.gain() < DriveCamIntensity::Marked.gain());
        assert!((DriveCamIntensity::Soft.rumble_gain() - 0.6).abs() < 1e-6);
        assert!((DriveCamIntensity::Normal.rumble_gain() - 1.0).abs() < 1e-6);
        assert!((DriveCamIntensity::Marked.rumble_gain() - 1.3).abs() < 1e-6);
        assert_eq!(DriveCamIntensity::default(), DriveCamIntensity::Normal);
        assert_eq!(DriveCamIntensity::Normal.next(), DriveCamIntensity::Marked);
        assert_eq!(DriveCamIntensity::Marked.next(), DriveCamIntensity::Soft);
        assert_eq!(DriveCamIntensity::Soft.previous(), DriveCamIntensity::Marked);
        for i in DriveCamIntensity::ALL {
            assert_eq!(DriveCamIntensity::from_key(i.key()), Some(i));
            assert_eq!(DriveCamIntensity::from_key(&i.label().to_lowercase()), Some(i));
        }
        assert_eq!(DriveCamIntensity::from_key("raro"), None);
    }

    #[test]
    fn acceleration_opens_the_fov_and_release_recovers() {
        let mut cam = DriveCamera::new();
        let mut base = DriveCamInput::default();
        let rest = cam.step(&base);
        assert!((rest.fov_rad.to_degrees() - BASE_FOV_DEG).abs() < 0.2);

        let mut fast = cruise(DriveCamIntensity::Normal);
        fast.nitro = true;
        fast.accel_ms2 = 8.0;
        let opened = run(&mut cam, &mut fast, 2.0);
        assert!(opened.fov_rad.to_degrees() > BASE_FOV_DEG + 18.0, "fov {}", opened.fov_rad.to_degrees());
        assert!(opened.distance_m > 7.0, "dist {}", opened.distance_m);
        assert!(opened.speed_ratio > 0.5);

        let mut slow = DriveCamInput { speed_ms: 0.0, throttle: 0.0, ..Default::default() };
        let closed = run(&mut cam, &mut slow, 3.0);
        assert!((closed.fov_rad.to_degrees() - BASE_FOV_DEG).abs() < 0.8, "fov {}", closed.fov_rad.to_degrees());
        assert!((closed.distance_m - BASE_DISTANCE_M).abs() < 0.25, "dist {}", closed.distance_m);
        // No se queda con NaN ni valores fuera de rango.
        assert!(closed.yaw.is_finite() && closed.pitch.is_finite() && closed.roll.is_finite());
        base.throttle = 0.0;
        let _ = cam.step(&base);
    }

    #[test]
    fn braking_tucks_the_camera_but_handbrake_and_reverse_do_not() {
        let setup = |handbrake: bool, speed: f32| DriveCamInput {
            speed_ms: speed,
            max_speed_ms: 56.0,
            throttle: -1.0,
            brake: 1.0,
            handbrake,
            gear: 1,
            ..Default::default()
        };
        let mut cam = DriveCamera::new();
        let mut cruise_in = cruise(DriveCamIntensity::Normal);
        let cruise_f = run(&mut cam, &mut cruise_in, 2.0);
        let mut brake_in = setup(false, 35.0);
        let braked = run(&mut cam, &mut brake_in, 0.6);
        assert!(braked.brake_blend > 0.85, "blend {}", braked.brake_blend);
        assert!(braked.distance_m < cruise_f.distance_m - 0.8, "{} -> {}", cruise_f.distance_m, braked.distance_m);
        assert!(braked.fov_rad < cruise_f.fov_rad, "{} -> {}", cruise_f.fov_rad, braked.fov_rad);
        assert!(braked.pitch < cruise_f.pitch, "{} -> {}", cruise_f.pitch, braked.pitch);
        assert!(braked.focus_height_m < cruise_f.focus_height_m);

        let mut cam2 = DriveCamera::new();
        let _ = cam2.step(&DriveCamInput::default());
        let mut hand = setup(true, 35.0);
        let hand_f = run(&mut cam2, &mut hand, 0.6);
        assert!(hand_f.brake_blend < 0.05, "freno de mano no pega: {}", hand_f.brake_blend);

        let mut cam3 = DriveCamera::new();
        let _ = cam3.step(&DriveCamInput::default());
        let mut rev = setup(false, -4.0);
        let rev_f = run(&mut cam3, &mut rev, 0.6);
        assert!(rev_f.brake_blend < 0.05, "marcha atrás no pega: {}", rev_f.brake_blend);
    }

    #[test]
    fn braking_stiffens_follow_and_marked_tucks_more_than_soft() {
        let tuck = |intensity| {
            let mut cam = DriveCamera::new();
            let mut base = cruise(intensity);
            let _ = cam.step(&base);
            let cruise_f = run(&mut cam, &mut base, 2.0);
            let mut brake = DriveCamInput { speed_ms: 35.0, max_speed_ms: 56.0, throttle: -1.0, brake: 1.0, intensity, ..Default::default() };
            let f = run(&mut cam, &mut brake, 0.8);
            (cruise_f.distance_m - f.distance_m, cruise_f.fov_rad - f.fov_rad)
        };
        let (soft_d, soft_f) = tuck(DriveCamIntensity::Soft);
        let (normal_d, normal_f) = tuck(DriveCamIntensity::Normal);
        let (marked_d, marked_f) = tuck(DriveCamIntensity::Marked);
        assert!(soft_d > 0.2 && normal_d > soft_d && marked_d > normal_d, "{soft_d} {normal_d} {marked_d}");
        assert!(soft_f > 0.005 && normal_f > soft_f && marked_f > normal_f);

        // Al cambiar el rumbo del coche, frenando la cámara alcanza antes el nuevo rumbo.
        let yaw_after_turn = |brake: f32| {
            let mut cam = DriveCamera::new();
            let mut inp = DriveCamInput { heading_yaw: 0.0, speed_ms: 30.0, max_speed_ms: 56.0, throttle: 1.0, brake, ..Default::default() };
            let _ = cam.step(&inp);
            let _ = run(&mut cam, &mut inp, 1.0);
            inp.heading_yaw = 0.8;
            let mut out = DriveCamFrame::default();
            for _ in 0..12 {
                out = cam.step(&inp);
            }
            out.yaw.abs()
        };
        assert!(yaw_after_turn(1.0) > yaw_after_turn(0.0), "frenar pega la cámara al rumbo");
    }

    #[test]
    fn gear_shift_fires_one_short_pulse_and_decays() {
        let mut cam = DriveCamera::new();
        let mut inp = DriveCamInput {
            speed_ms: 30.0,
            max_speed_ms: 56.0,
            throttle: 1.0,
            gear: 3,
            rpm: 0.8,
            ..Default::default()
        };
        let _ = cam.step(&inp);
        let _ = run(&mut cam, &mut inp, 0.3);
        let steady = cam.step(&DriveCamInput { dt: 0.0, ..inp });
        assert_eq!(steady.gear_pulse, 0.0);

        inp.gear = 4;
        let start = cam.step(&inp);
        assert!(start.gear_pulse > 0.2, "pulso {}", start.gear_pulse);
        // La vibración de pitch/roll aparece en los fotogramas siguientes y decae.
        let mut peak_pitch_diff = 0.0_f32;
        let mut peak_roll = 0.0_f32;
        for _ in 0..12 {
            let f = cam.step(&inp);
            peak_pitch_diff = peak_pitch_diff.max((f.pitch - steady.pitch).abs());
            peak_roll = peak_roll.max(f.roll.abs());
        }
        assert!(peak_pitch_diff > 0.001, "pitch vib {peak_pitch_diff}");
        assert!(peak_roll > 0.0005, "roll vib {peak_roll}");
        assert!(start.fov_rad < steady.fov_rad, "el cambio de marcha da un tirón de FOV");

        let mut after = inp;
        after.dt = 1.0 / 60.0;
        let done = run(&mut cam, &mut after, 0.6);
        assert_eq!(done.gear_pulse, 0.0);
        assert!((done.fov_rad - steady.fov_rad).abs() < 0.03, "el FOV vuelve");

        // Mismo cambio repetido no dispara; a baja velocidad tampoco.
        let mut other = DriveCamInput { gear: 2, speed_ms: 2.5, ..Default::default() };
        let _ = cam.step(&other);
        other.gear = 3;
        let low = run(&mut cam, &mut other, 0.1);
        assert_eq!(low.gear_pulse, 0.0);
        // Con la sacudida apagada no hay pulso.
        let mut cam2 = DriveCamera::new();
        let mut no_shake = DriveCamInput { speed_ms: 30.0, max_speed_ms: 56.0, throttle: 1.0, gear: 3, rpm: 0.9, shake_enabled: false, ..Default::default() };
        let _ = cam2.step(&no_shake);
        no_shake.gear = 4;
        let off = run(&mut cam2, &mut no_shake, 0.2);
        assert_eq!(off.gear_pulse, 0.0);
        assert!(off.speed_rumble == 0.0);
    }

    #[test]
    fn drift_and_steering_lean_and_lag_with_bounded_roll() {
        let mut cam = DriveCamera::new();
        let mut inp = DriveCamInput {
            heading_yaw: 0.0,
            speed_ms: 28.0,
            max_speed_ms: 56.0,
            throttle: 0.6,
            steer: 1.0,
            slip_angle_rad: 0.5,
            drift: 1.0,
            gear: 3,
            ..Default::default()
        };
        let f = run(&mut cam, &mut inp, 0.7);
        assert!(f.roll.abs() > 0.005 && f.roll.abs() < 0.12, "roll {}", f.roll);
        assert!(f.lateral_m.abs() > 0.02 && f.lateral_m.abs() <= 0.56, "lat {}", f.lateral_m);
        // La cámara mira algo más allá del rumbo (derrape/dirección) pero sin volverse loca.
        assert!(f.yaw.abs() < 0.4, "yaw {}", f.yaw);
        assert!(f.yaw.is_finite());

        // Al girar el coche deprisa, la cámara se queda atrás (inercia) y luego alcanza.
        let mut cam2 = DriveCamera::new();
        let mut straight = DriveCamInput { heading_yaw: 0.0, speed_ms: 30.0, max_speed_ms: 56.0, throttle: 1.0, ..Default::default() };
        let _ = cam2.step(&straight);
        let _ = run(&mut cam2, &mut straight, 1.0);
        straight.heading_yaw = 1.0;
        let first = cam2.step(&straight);
        assert!(first.yaw < 0.05, "primer fotograma con inercia: {}", first.yaw);
        let settled = run(&mut cam2, &mut straight, 2.0);
        assert!((settled.yaw - 1.0).abs() < 0.05, "alcanza el rumbo: {}", settled.yaw);
    }

    #[test]
    fn orbit_zoom_size_and_fps_independence() {
        let mut cam = DriveCamera::new();
        let mut inp = DriveCamInput { heading_yaw: 0.4, speed_ms: 20.0, max_speed_ms: 56.0, orbit_yaw: 0.2, orbit_pitch: -0.1, zoom: 1.5, ..Default::default() };
        let f = run(&mut cam, &mut inp, 1.0);
        assert!((f.yaw - 0.6).abs() < 0.04, "orbit yaw {}", f.yaw);
        assert!(f.pitch < -0.2, "orbit pitch {}", f.pitch);
        assert!((f.distance_m - BASE_DISTANCE_M * 1.5).abs() < 0.5, "zoom {}", f.distance_m);

        // Un coche grande aleja y sube el foco respecto al compacto.
        let mut big = DriveCamInput { size_m: Vec3::new(2.55, 2.9, 12.2), ..Default::default() };
        let mut small_cam = DriveCamera::new();
        let small = run(&mut small_cam, &mut DriveCamInput::default(), 0.2);
        let mut big_cam = DriveCamera::new();
        let big_f = run(&mut big_cam, &mut big, 0.2);
        assert!(big_f.distance_m > small.distance_m + 5.0);
        assert!(big_f.focus_height_m > small.focus_height_m + 0.8);

        let run_at = |fps: f32| {
            let mut c = DriveCamera::new();
            let dt = 1.0 / fps;
            let mut i = DriveCamInput { heading_yaw: 0.1, speed_ms: 25.0, max_speed_ms: 56.0, throttle: 1.0, accel_ms2: 4.0, steer: 0.4, dt, ..Default::default() };
            for _ in 0..(fps * 1.5) as usize {
                let _ = c.step(&i);
                i.heading_yaw += dt * 0.3;
            }
            c.step(&DriveCamInput { dt: 0.0, ..i })
        };
        let (a, b) = (run_at(30.0), run_at(120.0));
        assert!((a.fov_rad - b.fov_rad).abs() < 0.01, "fov {} vs {}", a.fov_rad, b.fov_rad);
        assert!((a.distance_m - b.distance_m).abs() < 0.05, "dist {} vs {}", a.distance_m, b.distance_m);
        assert!((a.yaw - b.yaw).abs() < 0.02, "yaw {} vs {}", a.yaw, b.yaw);
        assert!(a.roll.is_finite() && b.roll.is_finite());
    }

    #[test]
    fn speed_rumble_needs_speed_ground_and_shake_and_resets_cleanly() {
        let mut cam = DriveCamera::new();
        let mut slow = DriveCamInput { speed_ms: 10.0, ..Default::default() };
        let f = run(&mut cam, &mut slow, 0.5);
        assert_eq!(f.speed_rumble, 0.0);

        let mut fast = DriveCamInput { speed_ms: 50.0, max_speed_ms: 56.0, throttle: 1.0, ..Default::default() };
        let f = run(&mut cam, &mut fast, 1.0);
        assert!(f.speed_rumble > 0.5, "rumble {}", f.speed_rumble);
        fast.grounded = false;
        let f_air = run(&mut cam, &mut fast, 1.5);
        assert!(f_air.speed_rumble < 0.05);
        fast.grounded = true;
        fast.shake_enabled = false;
        let f_off = run(&mut cam, &mut fast, 0.5);
        assert_eq!(f_off.speed_rumble, 0.0);

        cam.reset();
        let f_reset = cam.step(&DriveCamInput { heading_yaw: 0.7, ..Default::default() });
        assert!((f_reset.yaw - 0.7).abs() < 0.02);
        assert_eq!(f_reset.gear_pulse, 0.0);
    }
    #[test]
    fn vertical_spring_absorbs_bumps_and_landings() {
        let mut cam = DriveCamera::new();
        let mut inp = DriveCamInput { speed_ms: 20.0, max_speed_ms: 56.0, throttle: 0.5, ..Default::default() };
        let base = run(&mut cam, &mut inp, 1.0);
        assert!((base.focus_y_m - base.focus_height_m).abs() < 1e-3);

        // Bache: el coche sube 0,6 m de golpe; el foco se queda rezagado y luego alcanza.
        inp.car_y = 0.6;
        let bump = cam.step(&inp);
        assert!(bump.focus_height_m < base.focus_height_m - 0.2, "retraso {}", bump.focus_height_m);
        assert!(bump.focus_y_m < 0.6 + base.focus_height_m);
        let settled = run(&mut cam, &mut inp, 1.6);
        assert!((settled.focus_y_m - (0.6 + base.focus_height_m)).abs() < 0.06, "focus_y {}", settled.focus_y_m);

        // Aterrizaje: baja 0,8 m de golpe; la cámara queda por encima y vuelve con muelle.
        inp.car_y = -0.2;
        let land = cam.step(&inp);
        assert!(land.focus_height_m > settled.focus_height_m + 0.15, "aterrizaje {}", land.focus_height_m);
        let after = run(&mut cam, &mut inp, 1.6);
        assert!((after.focus_y_m - (-0.2 + base.focus_height_m)).abs() < 0.06, "focus_y {}", after.focus_y_m);

        // El retraso nunca supera el tope y un teletransporte grande se engancha sin NaN.
        inp.car_y = 4.0;
        let tele = cam.step(&inp);
        assert!(tele.focus_y_m.is_finite() && (tele.focus_y_m - (4.0 + base.focus_height_m)).abs() < 0.4);
        inp.car_y = 0.0;
        let back = cam.step(&inp);
        assert!(back.focus_y_m.is_finite() && back.focus_height_m.is_finite());
    }

    #[test]
    fn terrain_slope_and_car_tilt_partially_tilt_the_camera() {
        let make = |gp: f32, gr: f32, cp: f32, cr: f32, grounded: bool| DriveCamInput {
            speed_ms: 20.0,
            max_speed_ms: 56.0,
            throttle: 0.5,
            grounded,
            ground_pitch_rad: gp,
            ground_roll_rad: gr,
            car_pitch_rad: cp,
            car_roll_rad: cr,
            ..Default::default()
        };
        let measure = |mut inp: DriveCamInput| {
            let mut cam = DriveCamera::new();
            let _ = cam.step(&inp);
            run(&mut cam, &mut inp, 1.5)
        };
        let flat = measure(make(0.0, 0.0, 0.0, 0.0, true));
        let uphill = measure(make(0.25, 0.0, 0.12, 0.0, true));
        assert!(uphill.pitch > flat.pitch + 0.06, "{} vs {}", uphill.pitch, flat.pitch);
        assert!(uphill.pitch < flat.pitch + 0.25, "adaptación parcial: {}", uphill.pitch - flat.pitch);
        let cross = measure(make(0.0, 0.2, 0.0, 0.08, true));
        assert!(cross.roll > flat.roll + 0.03, "{} vs {}", cross.roll, flat.roll);
        assert!(cross.roll < flat.roll + 0.16, "adaptación parcial: {}", cross.roll - flat.roll);
        // En el aire la pendiente del terreno no cuenta; el cabeceo/balanceo del coche sí (parcial).
        let air = measure(make(0.25, 0.2, 0.12, 0.08, false));
        let car_only = measure(make(0.0, 0.0, 0.12, 0.08, true));
        assert!((air.pitch - car_only.pitch).abs() < 0.03);
        assert!((air.roll - car_only.roll).abs() < 0.03);
    }

    #[test]
    fn speed_rumble_envelope_starts_at_half_of_max_speed() {
        let smooth = |ratio: f32| {
            let t = ((ratio - SPEED_RUMBLE_START) / (SPEED_RUMBLE_FULL - SPEED_RUMBLE_START))
                .clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        // 56 m/s (201,6 km/h): 50 % = 28 m/s; 88 % = 49,28 m/s.
        let max = 56.0;
        assert_eq!(speed_rumble_envelope(max * 0.499, max, true), 0.0);
        assert_eq!(speed_rumble_envelope(max * SPEED_RUMBLE_START, max, true), 0.0);
        let mut prev = 0.0;
        for r in [0.52, 0.55, 0.60, 0.6875, 0.75, 0.80, 0.87, 0.879] {
            let v = speed_rumble_envelope(max * r, max, true);
            assert!((v - smooth(r)).abs() < 1e-5, "ratio {r}: {v} vs {}", smooth(r));
            assert!(v > prev, "progresión monótona en ratio {r}");
            prev = v;
        }
        assert!((speed_rumble_envelope(max * SPEED_RUMBLE_FULL, max, true) - 1.0).abs() < 1e-5);
        assert_eq!(speed_rumble_envelope(max * 1.2, max, true), 1.0);
        assert_eq!(speed_rumble_envelope(max, max, false), 0.0);
        // Coches por velocidad máxima: estándar ~200 km/h (inicio ~100, máximo ~176),
        // utilitario 185 (92), deportivo 250 (125), autobús 60 (30).
        let cars = [
            (200.0, 100.0, 176.0),
            (185.0, 92.5, 162.8),
            (250.0, 125.0, 220.0),
            (60.0, 30.0, 52.8),
        ];
        for (top_kmh, start_kmh, full_kmh) in cars {
            let top = top_kmh / 3.6;
            assert_eq!(
                speed_rumble_envelope((start_kmh - 0.5) / 3.6, top, true),
                0.0,
                "{top_kmh} km/h por debajo del 50 %"
            );
            assert!(
                speed_rumble_envelope((start_kmh + 0.5) / 3.6, top, true) > 0.0,
                "{top_kmh} km/h por encima del 50 %"
            );
            assert!(
                (speed_rumble_envelope(full_kmh / 3.6, top, true) - 1.0).abs() < 1e-4,
                "{top_kmh} km/h al 88 %"
            );
            assert!(
                speed_rumble_envelope((full_kmh - 0.5) / 3.6, top, true) < 1.0,
                "{top_kmh} km/h antes del 88 %"
            );
        }
        // A la misma velocidad, un coche con menos punta vibra más.
        assert!(speed_rumble_envelope(30.0, 40.0, true) > speed_rumble_envelope(30.0, 56.0, true));
        assert!(speed_rumble_envelope(28.0, 51.4, true) > 0.0);
        assert_eq!(speed_rumble_envelope(28.0, 69.4, true), 0.0);
    }

    fn run_window(
        cam: &mut DriveCamera,
        input: &DriveCamInput,
        settle_s: f32,
        sample_s: f32,
    ) -> (f32, f32, f32, f32, f32) {
        let dt = input.dt.max(1e-4);
        for _ in 0..(settle_s / dt).round() as usize {
            let _ = cam.step(input);
        }
        let (mut min_p, mut max_p) = (f32::MAX, f32::MIN);
        let (mut min_r, mut max_r) = (f32::MAX, f32::MIN);
        let (mut min_y, mut max_y) = (f32::MAX, f32::MIN);
        let (mut min_fy, mut max_fy) = (f32::MAX, f32::MIN);
        let mut last = DriveCamFrame::default();
        for _ in 0..(sample_s / dt).round() as usize {
            last = cam.step(input);
            min_p = min_p.min(last.pitch);
            max_p = max_p.max(last.pitch);
            min_r = min_r.min(last.roll);
            max_r = max_r.max(last.roll);
            min_y = min_y.min(last.yaw);
            max_y = max_y.max(last.yaw);
            min_fy = min_fy.min(last.focus_y_m);
            max_fy = max_fy.max(last.focus_y_m);
        }
        (
            (max_p - min_p) * 0.5,
            (max_r - min_r) * 0.5,
            (max_y - min_y) * 0.5,
            (max_fy - min_fy) * 0.5,
            last.speed_rumble,
        )
    }

    #[test]
    fn high_speed_vibration_scales_with_intensity_and_respects_speed_ground_and_shake() {
        let dt = 1.0 / 240.0;
        let make = |speed, intensity, grounded, shake| DriveCamInput {
            speed_ms: speed,
            max_speed_ms: 56.0,
            throttle: 0.5,
            grounded,
            intensity,
            shake_enabled: shake,
            dt,
            ..Default::default()
        };
        let measure = |speed, intensity, grounded, shake| {
            let mut cam = DriveCamera::new();
            run_window(&mut cam, &make(speed, intensity, grounded, shake), 3.0, 1.2)
        };
        // Bajo el 50 % de la velocidad máxima no hay vibración.
        let low = measure(27.0, DriveCamIntensity::Normal, true, true);
        assert!(low.0 < 1e-5 && low.1 < 1e-5 && low.2 < 1e-5 && low.3 < 1e-5, "{low:?}");
        assert_eq!(low.4, 0.0);
        // A alta velocidad (envolvente 1): picos ≈ ±0,18° / ±0,13° / ±0,09° y ±4,5 mm.
        let normal = measure(54.0, DriveCamIntensity::Normal, true, true);
        assert!(normal.0 > 0.0020 && normal.0 <= 0.0033, "pitch {}", normal.0);
        assert!(normal.1 > 0.0014 && normal.1 <= 0.0024, "roll {}", normal.1);
        assert!(normal.2 > 0.0009 && normal.2 <= 0.0017, "yaw {}", normal.2);
        assert!(normal.3 > 0.0020 && normal.3 <= 0.0047, "focus_y {}", normal.3);
        assert!((normal.4 - 1.0).abs() < 0.02, "rumble {}", normal.4);
        // Suave ≈ ×0,6; Marcada ≈ ×1,3 (misma onda y muestreo).
        let soft = measure(54.0, DriveCamIntensity::Soft, true, true);
        let marked = measure(54.0, DriveCamIntensity::Marked, true, true);
        assert!(soft.0 < normal.0 && normal.0 < marked.0, "{} {} {}", soft.0, normal.0, marked.0);
        assert!((soft.0 / normal.0 - 0.6).abs() < 0.01, "{} / {}", soft.0, normal.0);
        assert!((marked.0 / normal.0 - 1.3).abs() < 0.01, "{} / {}", marked.0, normal.0);
        assert!((soft.4 / normal.4 - 0.6).abs() < 0.01);
        assert!((marked.4 / normal.4 - 1.3).abs() < 0.01);
        // Sin sacudida no hay vibración ni rumor en la salida.
        let off = measure(54.0, DriveCamIntensity::Normal, true, false);
        assert!(off.0 < 1e-6 && off.1 < 1e-6 && off.2 < 1e-6 && off.3 < 1e-6, "{off:?}");
        assert_eq!(off.4, 0.0);

        // En el aire se corta; al aterrizar vuelve con suavidad.
        let mut cam = DriveCamera::new();
        let mut inp = make(54.0, DriveCamIntensity::Normal, true, true);
        let _ = run_window(&mut cam, &inp, 2.5, 0.2);
        inp.grounded = false;
        let air = run_window(&mut cam, &inp, 1.5, 0.6);
        assert!(air.0 < 1e-4 && air.1 < 1e-4 && air.2 < 1e-4 && air.3 < 1e-4, "{air:?}");
        assert!(air.4 < 0.01, "rumble en el aire {}", air.4);
        inp.grounded = true;
        let landed = run_window(&mut cam, &inp, 2.5, 1.2);
        assert!(landed.0 > 0.0018, "pitch tras aterrizar {}", landed.0);
        assert!(landed.3 > 0.0018, "focus tras aterrizar {}", landed.3);
        assert!(landed.4 > 0.95, "rumble tras aterrizar {}", landed.4);

        // Un coche con menos punta vibra a una velocidad a la que el estándar aún no.
        let mut bus = DriveCamInput {
            speed_ms: 10.0,
            max_speed_ms: 60.0 / 3.6,
            throttle: 0.5,
            ..Default::default()
        };
        let mut bus_cam = DriveCamera::new();
        let bus_frame = run(&mut bus_cam, &mut bus, 1.5);
        assert!(bus_frame.speed_rumble > 0.1, "autobús {}", bus_frame.speed_rumble);
        let mut car_cam = DriveCamera::new();
        let mut car_input = DriveCamInput {
            speed_ms: 10.0,
            max_speed_ms: 56.0,
            throttle: 0.5,
            ..Default::default()
        };
        let car_frame = run(&mut car_cam, &mut car_input, 1.5);
        assert_eq!(car_frame.speed_rumble, 0.0);
    }

    #[test]
    fn speed_rumble_and_vibration_are_frame_rate_independent() {
        let measure = |fps: f32| {
            let dt = 1.0 / fps;
            let inp = DriveCamInput {
                speed_ms: 54.0,
                max_speed_ms: 56.0,
                throttle: 0.5,
                dt,
                ..Default::default()
            };
            let mut cam = DriveCamera::new();
            let (p, r, _y, fy, rumble) = run_window(&mut cam, &inp, 3.0, 1.2);
            (p, r, fy, rumble)
        };
        let samples = [30.0, 60.0, 120.0, 240.0].map(measure);
        for (i, s) in samples.iter().enumerate() {
            assert!((s.3 - samples[0].3).abs() < 1e-3, "envolvente a {} FPS: {}", [30.0, 60.0, 120.0, 240.0][i], s.3);
            assert!((s.3 - 1.0).abs() < 0.02, "rumble {}", s.3);
            assert!(s.0.is_finite() && s.0 > 0.0005 && s.0 <= 0.0034, "pitch {} FPS: {}", [30.0, 60.0, 120.0, 240.0][i], s.0);
            assert!(s.1.is_finite() && s.1 > 0.0003 && s.1 <= 0.0025, "roll {} FPS: {}", [30.0, 60.0, 120.0, 240.0][i], s.1);
            assert!(s.2.is_finite() && s.2 > 0.0005 && s.2 <= 0.0047, "focus_y {} FPS: {}", [30.0, 60.0, 120.0, 240.0][i], s.2);
        }
    }

}
