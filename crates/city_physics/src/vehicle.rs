//! Vehículo básico propio (documento 02 §4: no hay crate de vehículos para Avian 0.8).
//!
//! Modelo de «rayos por rueda» (*raycast vehicle*): el chasis es un cuerpo dinámico de Avian3D;
//! cada rueda lanza un rayo hacia abajo y, si toca suelo, aplica en el punto de contacto:
//! suspensión (muelle + amortiguador), tracción trasera, freno y agarre lateral limitado por
//! fricción (μ·N). La dirección gira el eje de las ruedas delanteras.
//! Todos los valores numéricos son provisionales (docs/DECISIONES_FASE1.md §4).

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
/// Fuerza máxima de tracción total (N): 3 m/s² con la masa del vehículo.
pub const DRIVE_FORCE_N: f32 = MASS_KG * 3.0;
/// Fuerza máxima de frenado total (N): 7 m/s².
pub const BRAKE_FORCE_N: f32 = MASS_KG * 7.0;
/// Velocidad máxima (m/s): 50 km/h, límite genérico en vía urbana (RD 1428/2003, art. 50).
pub const MAX_SPEED_MS: f32 = 13.9;
pub const MAX_STEER_RAD: f32 = 0.55;
/// Coeficiente de rozamiento neumático–asfalto seco (orden de magnitud habitual: 0,7–1,0).
const MU: f32 = 0.9;
/// Rigidez del agarre lateral (1/s): fracción de la velocidad lateral corregida por segundo.
const LATERAL_GRIP_PER_S: f32 = 10.0;
/// Resistencia a la rodadura y al aire, simplificada (N por m/s).
const ROLLING_N_PER_MS: f32 = 60.0;

/// Mandos del vehículo: acelerador [−1, 1] (negativo = marcha atrás), dirección [−1, 1]
/// (positivo = izquierda) y freno.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct VehicleIntent {
    pub throttle: f32,
    pub steer: f32,
    pub brake: bool,
}

#[derive(Component, Debug, Default)]
pub struct Vehicle {
    /// Ruedas con contacto en el último paso (para diagnóstico y tests).
    pub grounded: [bool; 4],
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
            SleepingDisabled,
        ))
        .id()
}

fn vehicle_forces(
    time: Res<Time>,
    spatial: SpatialQuery,
    mut q: Query<(Entity, &mut Vehicle, &VehicleIntent, &GlobalTransform, Forces)>,
) {
    let dt = time.delta_secs().max(1e-4);
    for (e, mut vehicle, intent, gt, mut forces) in &mut q {
        let (_, rot, pos) = gt.to_scale_rotation_translation();
        let up = rot * Vec3::Y;
        let fwd = rot * Vec3::NEG_Z;
        let filter = SpatialQueryFilter::from_excluded_entities([e]);
        let speed = forces.linear_velocity().dot(fwd);
        let steer = intent.steer.clamp(-1.0, 1.0) * MAX_STEER_RAD;
        let throttle = if speed.abs() >= MAX_SPEED_MS && intent.throttle * speed > 0.0 { 0.0 } else { intent.throttle };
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
                f_long += throttle.clamp(-1.0, 1.0) * DRIVE_FORCE_N / 2.0;
            }
            if intent.brake {
                f_long -= v_long.signum() * (BRAKE_FORCE_N / 4.0).min(v_long.abs() * MASS_KG / 4.0 / dt);
            }
            // Lateral: corrige la velocidad lateral de la rueda.
            let f_lat = -v.dot(wheel_side) * LATERAL_GRIP_PER_S * MASS_KG / 4.0;
            // Límite de fricción (círculo de adherencia).
            let mut f = wheel_fwd * f_long + wheel_side * f_lat;
            if f.length() > grip {
                f = f.normalize() * grip;
            }
            forces.apply_force_at_point(f, contact);
        }
    }
}
