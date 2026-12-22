//! Vehículo básico propio (documento 02 §4: no hay crate de vehículos para Avian 0.8).
//!
//! Modelo de «rayos por rueda» (*raycast vehicle*): el chasis es un cuerpo dinámico de Avian3D;
//! cada rueda lanza un rayo hacia abajo y, si toca suelo, aplica en el punto de contacto:
//! suspensión (muelle + amortiguador), tracción trasera, freno y agarre lateral limitado por
//! fricción (μ·N). La dirección gira el eje de las ruedas delanteras.
//!
//! Conducción «con peso» (MVP GTA, 2026-12-20): la dirección se suaviza y se
//! cierra con la velocidad (a 90 km/h no se gira como aparcando), el
//! acelerador en sentido contrario a la marcha frena antes de dar marcha
//! atrás, el freno de mano bloquea el eje trasero y suelta su agarre lateral
//! (derrape), y la tracción decae cerca de la velocidad máxima. Todos los
//! valores numéricos son provisionales (docs/DECISIONES_FASE1.md §4).

use avian3d::prelude::*;
use bevy::prelude::*;

pub const CHASSIS_SIZE_M: Vec3 = Vec3::new(1.8, 0.6, 4.2);
pub const MASS_KG: f32 = 1200.0;
pub const WHEEL_RADIUS_M: f32 = 0.35;
pub const SUSPENSION_REST_M: f32 = 0.3;
/// Puntos de anclaje de las ruedas, en el sistema local del chasis (−Z = delante).
pub const WHEEL_ANCHORS: [Vec3; 4] = [
    Vec3::new(-0.8, -0.3, -1.35), // delantera izquierda
    Vec3::new(0.8, -0.3, -1.35),  // delantera derecha
    Vec3::new(-0.8, -0.3, 1.35),  // trasera izquierda
    Vec3::new(0.8, -0.3, 1.35),   // trasera derecha
];
const G: f32 = 9.81;
/// Muelle: compresión estática de 0,1 m con la carga de una rueda (m·g/4).
const SPRING_N_PER_M: f32 = MASS_KG * G / 4.0 / 0.1;
/// Amortiguador: c = 2·ζ·√(k·m/4) con ζ = 0,5; √(29.430 N/m · 300 kg) ≈ 2.970 kg/s.
const DAMPER_NS_PER_M: f32 = 2.0 * 0.5 * 2970.0;
/// Fuerza máxima de tracción total (N): 4,2 m/s² con la masa del vehículo
/// (salida alegre; decae con la velocidad, ver `vehicle_forces`).
pub const DRIVE_FORCE_N: f32 = MASS_KG * 4.2;
/// Fuerza máxima de frenado total (N): 8 m/s².
pub const BRAKE_FORCE_N: f32 = MASS_KG * 8.0;
/// Velocidad máxima (m/s): 90 km/h. Provisional arcade (MVP GTA): por encima
/// de los 60 km/h de las patrullas para que huir sea posible; el límite
/// urbano de 50 km/h (RD 1428/2003, art. 50) queda para el tráfico IA.
pub const MAX_SPEED_MS: f32 = 25.0;
/// Velocidad máxima marcha atrás (m/s).
pub const MAX_REVERSE_MS: f32 = 8.0;
pub const MAX_STEER_RAD: f32 = 0.55;
/// Ángulo de dirección a velocidad máxima (rad): se cierra con la velocidad.
const MIN_STEER_RAD: f32 = 0.16;
/// Rapidez con que la dirección sigue al mando (1/s): peso al girar.
const STEER_RATE_PER_S: f32 = 4.5;
/// Coeficiente de rozamiento neumático–asfalto seco (orden de magnitud habitual: 0,7–1,0).
const MU: f32 = 0.9;
/// Rigidez del agarre lateral (1/s): fracción de la velocidad lateral corregida por segundo.
const LATERAL_GRIP_PER_S: f32 = 10.0;
/// Resistencia a la rodadura y al aire, simplificada (N por m/s).
const ROLLING_N_PER_MS: f32 = 60.0;

/// Mandos del vehículo: acelerador [−1, 1] (negativo = frenar y luego marcha
/// atrás), dirección [−1, 1] (positivo = izquierda), freno de servicio y
/// freno de mano (derrape).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct VehicleIntent {
    pub throttle: f32,
    pub steer: f32,
    pub brake: bool,
    pub handbrake: bool,
}

#[derive(Component, Debug)]
pub struct Vehicle {
    /// Ruedas con contacto en el último paso (para diagnóstico y tests).
    pub grounded: [bool; 4],
    /// Ángulo de dirección actual (rad), suavizado hacia el mando.
    pub steer_angle: f32,
    /// Velocidad longitudinal (m/s, con signo) del último paso.
    pub speed_ms: f32,
    /// Velocidad lateral (m/s) del último paso: derrape si es alta.
    pub slip_ms: f32,
    /// Potencia disponible [0, 1]: baja con el daño del motor.
    pub power: f32,
}

impl Default for Vehicle {
    fn default() -> Self {
        Self { grounded: [false; 4], steer_angle: 0.0, speed_ms: 0.0, slip_ms: 0.0, power: 1.0 }
    }
}

pub struct VehiclePlugin;

impl Plugin for VehiclePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, vehicle_forces);
    }
}

pub fn spawn_vehicle(commands: &mut Commands, transform: Transform) -> Entity {
    commands
        .spawn((
            Name::new("vehicle"),
            Vehicle::default(),
            VehicleIntent::default(),
            transform,
            Visibility::default(),
            RigidBody::Dynamic,
            Collider::cuboid(CHASSIS_SIZE_M.x, CHASSIS_SIZE_M.y, CHASSIS_SIZE_M.z),
            Mass(MASS_KG),
            // Centro de masas bajo para reducir el vuelco.
            CenterOfMass(Vec3::new(0.0, -0.35, 0.0)),
            // Amortiguación angular: el coche no gira como una peonza al
            // derrapar ni al chocar; la lineal la pone la rodadura.
            AngularDamping(0.6),
            CollisionEventsEnabled,
            SleepingDisabled,
        ))
        .id()
}

fn vehicle_forces(
    time: Res<Time>,
    spatial: SpatialQuery,
    mut q: Query<(Entity, &mut Vehicle, &VehicleIntent, &GlobalTransform, &Mass, &ComputedMass, Forces)>,
) {
    let dt = time.delta_secs().max(1e-4);
    for (e, mut vehicle, intent, gt, mass, computed, mut forces) in &mut q {
        // Recién convertido en físico, Avian aún no ha aplicado su masa: guarda la del volumen del
        // colisionador (12 kg) y la suspensión, pensada para 1.200 kg, lo lanzaría por los aires.
        if (computed.value() - mass.0).abs() > 0.01 * mass.0 {
            continue;
        }
        let (_, rot, pos) = gt.to_scale_rotation_translation();
        let up = rot * Vec3::Y;
        let fwd = rot * Vec3::NEG_Z;
        let filter = SpatialQueryFilter::from_excluded_entities([e]);
        let vel = forces.linear_velocity();
        let speed = vel.dot(fwd);
        vehicle.speed_ms = speed;
        vehicle.slip_ms = vel.dot(rot * Vec3::X);
        // Dirección con peso: suavizada y cerrada con la velocidad.
        let steer_max = MAX_STEER_RAD + (MIN_STEER_RAD - MAX_STEER_RAD) * (speed.abs() / MAX_SPEED_MS).clamp(0.0, 1.0);
        let steer_target = intent.steer.clamp(-1.0, 1.0) * steer_max;
        vehicle.steer_angle += (steer_target - vehicle.steer_angle) * (1.0 - (-STEER_RATE_PER_S * dt).exp());
        let steer = vehicle.steer_angle;
        // Acelerador: en sentido contrario a la marcha frena (S frena antes
        // de dar marcha atrás, como en GTA); la tracción decae cerca del
        // tope de velocidad y con el daño del motor (`power`).
        let raw = intent.throttle.clamp(-1.0, 1.0);
        let braking = raw * speed < -0.5;
        let limit = if raw > 0.0 { MAX_SPEED_MS } else { MAX_REVERSE_MS };
        let taper = (1.0 - (speed.abs() / limit).powi(2)).clamp(0.0, 1.0);
        let throttle = if braking || (raw * speed > 0.0 && speed.abs() >= limit) {
            0.0
        } else {
            raw * (0.35 + 0.65 * taper) * vehicle.power.clamp(0.0, 1.0)
        };
        let Ok(down) = Dir3::new(-up) else { continue };
        for (i, anchor) in WHEEL_ANCHORS.iter().enumerate() {
            let origin = pos + rot * *anchor;
            let reach = SUSPENSION_REST_M + WHEEL_RADIUS_M;
            let Some(hit) = spatial.cast_ray(origin, down, reach, true, &filter) else {
                vehicle.grounded[i] = false;
                continue;
            };
            vehicle.grounded[i] = true;
            let contact = origin + down.as_vec3() * hit.distance;
            let v = forces.velocity_at_point(contact);
            // Suspensión.
            let compression = reach - hit.distance;
            let load = (SPRING_N_PER_M * compression - DAMPER_NS_PER_M * v.dot(up)).max(0.0);
            forces.apply_force_at_point(up * load, contact);
            // Ejes de la rueda (las delanteras giran con la dirección).
            let wheel_fwd = if i < 2 { Quat::from_axis_angle(up, steer) * fwd } else { fwd };
            let wheel_side = wheel_fwd.cross(up).normalize_or_zero();
            let grip = MU * load;
            // Longitudinal: tracción trasera, freno y rodadura.
            let v_long = v.dot(wheel_fwd);
            let mut f_long = -v_long * ROLLING_N_PER_MS / 4.0;
            if i >= 2 {
                f_long += throttle * DRIVE_FORCE_N / 2.0;
            }
            if intent.brake || braking {
                f_long -= v_long.signum() * (BRAKE_FORCE_N / 4.0).min(v_long.abs() * MASS_KG / 4.0 / dt);
            }
            // Freno de mano: bloquea el eje trasero (frena fuerte atrás) y
            // suelta su agarre lateral: la trasera desliza y el coche derrapa.
            let rear = i >= 2;
            if intent.handbrake && rear {
                f_long -= v_long.signum() * (BRAKE_FORCE_N * 0.45).min(v_long.abs() * MASS_KG / 4.0 / dt);
            }
            // Lateral: corrige la velocidad lateral de la rueda.
            let grip_rate = if intent.handbrake && rear { LATERAL_GRIP_PER_S * 0.18 } else { LATERAL_GRIP_PER_S };
            let f_lat = -v.dot(wheel_side) * grip_rate * MASS_KG / 4.0;
            // Límite de fricción (círculo de adherencia).
            let mut f = wheel_fwd * f_long + wheel_side * f_lat;
            if f.length() > grip {
                f = f.normalize() * grip;
            }
            forces.apply_force_at_point(f, contact);
        }
    }
}
