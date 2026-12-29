//! Cámaras: alrededor del coche, persiguiéndolo como en el juego, al volante, desde arriba y libre.

use crate::car::{Current, TestCar};
use crate::models::{Garage, ORIGIN_M};
use crate::panel::Screen;
use crate::vehicle::{Vehicle, VehicleSpec};
use avian3d::prelude::*;
use bevy::camera::{Exposure, Hdr, Viewport};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::ColorGrading;
use std::f32::consts::{PI, TAU};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Orbit,
    Chase,
    Driver,
    Top,
    Free,
}

impl Mode {
    pub const ALL: [(Self, &'static str, &'static str); 5] = [(Self::Orbit, "orbita", "Alrededor"), (Self::Chase, "persecucion", "Persecución"), (Self::Driver, "volante", "Al volante"), (Self::Top, "arriba", "Desde arriba"), (Self::Free, "libre", "Libre")];

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|m| m.0 == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()].0
    }
}

#[derive(Resource, Debug)]
pub struct Rig {
    pub mode: Mode,
    pub yaw: f32,
    pub pitch: f32,
    /// Distancia, en veces la normal para ese coche.
    pub zoom: f32,
    /// Segundos desde que se movió a mano: la de persecución espera antes de volver detrás.
    idle_s: f32,
    distance: f32,
    at: Vec3,
}

impl Default for Rig {
    fn default() -> Self {
        Self { mode: Mode::Orbit, yaw: -2.5, pitch: -0.22, zoom: 1.0, idle_s: 9.0, distance: 0.0, at: Vec3::new(8.0, 4.0, 8.0) }
    }
}

/// Las mismas distancias que en el juego.
const CHASE_M: f32 = 6.0;
const CHASE_PITCH: f32 = -0.13;
const NITRO_M: f32 = 1.4;
/// Brillo del cielo y luz del sol, como en el juego.
const SKY: f32 = 600.0;
pub const SUN: f32 = 15_000.0;
const FOG: Color = Color::srgb(0.63, 0.67, 0.73);

trait AtLeast {
    fn with_y_min(self, y: f32) -> Self;
}

impl AtLeast for Vec3 {
    /// Nunca por debajo de esa altura.
    fn with_y_min(self, y: f32) -> Self {
        self.with_y(self.y.max(y))
    }
}

#[derive(Component)]
pub struct MainCamera;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Rig>().insert_resource(ClearColor(FOG)).add_systems(Startup, setup).add_systems(PostUpdate, (steer, place, fit).chain().before(TransformSystems::Propagate));
    }
}

fn setup(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(bevy::light::GlobalAmbientLight { brightness: 0.0, ..default() });
    commands.spawn((
        DirectionalLight { color: Color::srgb(1.0, 0.93, 0.82), illuminance: SUN, shadow_maps_enabled: true, ..default() },
        bevy::light::CascadeShadowConfigBuilder { maximum_distance: 140.0, first_cascade_far_bound: 9.0, ..default() }.build(),
        Transform::from_xyz(-180.0, 240.0, 150.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(bevy::light::DirectionalLightShadowMap { size: 4096 });
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 0.9, near: 0.05, far: 4000.0, ..default() }),
        Hdr,
        Exposure { ev100: 10.3 },
        // Un poco más de contraste y de color, como en el juego: el revelado de la imagen los apaga.
        grading(),
        Msaa::Sample4,
        // Con esto el humo se funde con el suelo en vez de cortarse.
        bevy::core_pipeline::prepass::DepthPrepass,
        bevy::light::EnvironmentMapLight { diffuse_map: assets.load("materials/polyhaven/cielo_difusa.ktx2"), specular_map: assets.load("materials/polyhaven/cielo_reflejos.ktx2"), intensity: SKY, ..default() },
        DistanceFog { color: FOG, falloff: FogFalloff::Exponential { density: 0.0022 }, ..default() },
        Bloom { intensity: 0.045, low_frequency_boost: 0.35, ..Bloom::NATURAL },
        Transform::default(),
    ));
}

fn grading() -> ColorGrading {
    use bevy::render::view::{ColorGradingGlobal, ColorGradingSection};
    let (contrast, grey) = (1.10f32, 0.18f32);
    let curve = ColorGradingSection { gamma: 1.0 / contrast, gain: grey.powf(1.0 / contrast - 1.0), ..default() };
    ColorGrading { global: ColorGradingGlobal { post_saturation: 1.06, ..default() }, shadows: curve, midtones: curve, highlights: curve }
}

/// Ratón: arrastrar gira, la rueda acerca. En la libre, con el botón derecho pulsado, WASD y Q/E mueven.
fn steer(time: Res<Time<Real>>, mut rig: ResMut<Rig>, screen: Res<Screen>, buttons: Res<ButtonInput<MouseButton>>, keys: Res<ButtonInput<KeyCode>>, motion: Res<AccumulatedMouseMotion>, scroll: Res<AccumulatedMouseScroll>, mut dragging: Local<bool>) {
    let dt = time.delta_secs();
    let any = buttons.any_pressed([MouseButton::Left, MouseButton::Right, MouseButton::Middle]);
    if buttons.any_just_pressed([MouseButton::Left, MouseButton::Right, MouseButton::Middle]) {
        *dragging = screen.free;
    }
    *dragging &= any;
    rig.idle_s += dt;
    if *dragging && motion.delta != Vec2::ZERO {
        let limit = if rig.mode == Mode::Free { 1.5 } else { 1.45 };
        rig.yaw -= motion.delta.x * 0.005;
        rig.pitch = (rig.pitch - motion.delta.y * 0.005).clamp(-limit, if rig.mode == Mode::Free { limit } else { 0.6 });
        rig.idle_s = 0.0;
    }
    if screen.free && scroll.delta.y != 0.0 {
        let notch = match scroll.unit {
            bevy::input::mouse::MouseScrollUnit::Line => scroll.delta.y,
            bevy::input::mouse::MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
        };
        rig.zoom = (rig.zoom * (1.0 - notch * 0.1)).clamp(0.25, 8.0);
    }
    if rig.mode == Mode::Free && *dragging && buttons.pressed(MouseButton::Right) {
        let turn = Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch, 0.0);
        let axis = |a: KeyCode, b: KeyCode| keys.pressed(a) as i8 as f32 - keys.pressed(b) as i8 as f32;
        let way = turn * Vec3::new(axis(KeyCode::KeyD, KeyCode::KeyA), 0.0, axis(KeyCode::KeyS, KeyCode::KeyW)) + Vec3::Y * axis(KeyCode::KeyE, KeyCode::KeyQ);
        rig.at += way.normalize_or_zero() * dt * if keys.pressed(KeyCode::ShiftLeft) { 45.0 } else { 12.0 };
        rig.at.y = rig.at.y.max(0.15);
    }
}

fn place(
    time: Res<Time<Real>>,
    mut rig: ResMut<Rig>,
    garage: Res<Garage>,
    current: Res<Current>,
    cars: Query<(&Transform, &VehicleSpec, &Vehicle), (With<TestCar>, Without<MainCamera>)>,
    mut cam: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
    spatial: SpatialQuery,
    bodies: Query<&RigidBody>,
) {
    let Ok((mut t, mut projection)) = cam.single_mut() else { return };
    let Some((car, spec, v)) = current.entity.and_then(|e| cars.get(e).ok()) else { return };
    let dt = time.delta_secs();
    let mut fov = 0.9;
    let turn = Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch, 0.0);
    // El centro y el tamaño de lo que se ve, no de la caja de choque: un patinete es casi todo manillar.
    let (lo, hi) = garage.cars.get(current.index).map_or((-spec.size_m / 2.0, spec.size_m / 2.0), |c| c.frame());
    let middle = car.translation + car.rotation * ((lo + hi) / 2.0 + Vec3::Y * (ORIGIN_M - spec.rest_y_m));
    // Si entre el coche y la cámara hay un muro o una rampa, la cámara se queda delante.
    let filter = SpatialQueryFilter::from_excluded_entities(current.entity);
    let clear = |from: Vec3, to: Vec3| {
        let Ok((dir, far)) = Dir3::new_and_length(to - from) else { return to };
        let hit = spatial.cast_ray_predicate(from, dir, far + 0.3, true, &filter, &|e| bodies.get(e).is_ok_and(|b| b.is_static()));
        hit.map_or(to, |h| from + dir * (h.distance - 0.3).clamp(0.2, far))
    };
    match rig.mode {
        Mode::Orbit => {
            // Lo que haga falta para que quepa entero.
            let want = ((hi - lo).length() * 1.2 + 0.35).max((hi.y - lo.y) * 1.45) * rig.zoom;
            rig.distance = if rig.distance == 0.0 { want } else { rig.distance + (want - rig.distance) * (1.0 - (-dt * 12.0).exp()) };
            t.rotation = turn;
            t.translation = clear(middle, (middle + turn * Vec3::Z * rig.distance).with_y_min(0.12));
            fov = 0.75;
        }
        Mode::Chase => {
            if rig.idle_s > 1.0 {
                let f = car.rotation * Vec3::NEG_Z;
                // Derrapando mira a medio camino entre el morro y hacia donde va.
                let slip = if v.speed_ms > 3.0 { v.slip_ms.atan2(v.speed_ms) } else { 0.0 };
                let want = (-f.x).atan2(-f.z) - slip * 0.5 * v.drift;
                let diff = (want - rig.yaw + PI).rem_euclid(TAU) - PI;
                rig.yaw += diff * (1.0 - (-(2.0 + v.speed_ms.abs() * 0.08) * dt).exp());
                let rate = ((v.speed_ms.abs() - 4.0) / 12.0).clamp(0.0, 1.0) * 1.6;
                let low = CHASE_PITCH - (spec.size_m.y - VehicleSpec::CAR.size_m.y).max(0.0) * 0.08;
                rig.pitch += (low - rig.pitch) * (1.0 - (-rate * dt).exp());
            }
            let extra = spec.size_m - VehicleSpec::CAR.size_m;
            // Lo que arrastra también ha de verse.
            let tail = garage.cars.get(current.index).filter(|c| !c.convoy.is_plain()).map_or(0.0, |c| c.frame().1.z - c.model.frame().1.z);
            let want = (CHASE_M + extra.z * 0.9 + tail + if v.nitro_on { NITRO_M } else { 0.0 }) * rig.zoom;
            rig.distance = if rig.distance == 0.0 { want } else { rig.distance + (want - rig.distance) * (1.0 - (-dt * 3.0).exp()) };
            let turn = Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch, 0.0);
            t.rotation = turn;
            let from = car.translation + Vec3::Y * (extra.y * 0.5 + 0.6);
            t.translation = clear(from, (from + turn * Vec3::Z * rig.distance).with_y_min(0.15));
            // Se abre con la velocidad: se nota lo rápido que se va.
            let fast = (v.speed_ms.abs() - 14.0) / 36.0 + if v.nitro_on { 0.45 } else { 0.0 };
            fov = std::f32::consts::FRAC_PI_3 + 0.28 * fast.clamp(0.0, 1.3);
        }
        Mode::Driver => {
            let file = garage.cars.get(current.index).map(|c| &c.file);
            // Los ojos, unos 70 cm por encima de la cadera.
            let eyes = match file {
                Some(f) if f.seat.is_some() => f.seat.as_ref().map(|s| Vec3::new(s.hip[0], (s.hip[1] + 0.68).min(s.roof - 0.08), s.hip[2] - 0.02)).unwrap_or_default(),
                Some(f) if f.rider.is_some() => f.rider.as_ref().map(|r| Vec3::from(r.hip) + Vec3::Y * 0.75).unwrap_or_default(),
                _ => Vec3::new(-0.36, 0.42, 0.1),
            };
            let model = *car * Transform::from_xyz(0.0, ORIGIN_M - spec.rest_y_m, 0.0);
            t.translation = model.transform_point(eyes);
            // Se puede mirar alrededor; al soltar vuelve al frente.
            if rig.idle_s > 1.5 {
                let back = 1.0 - (-dt * 5.0).exp();
                rig.yaw -= ((rig.yaw + PI).rem_euclid(TAU) - PI) * back;
                rig.pitch -= rig.pitch * back;
            }
            t.rotation = car.rotation * Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch.clamp(-1.2, 1.2), 0.0);
            fov = 1.15;
        }
        Mode::Top => {
            t.translation = car.translation + Vec3::Y * (34.0 * rig.zoom);
            t.look_to(Vec3::NEG_Y, Vec3::NEG_Z);
        }
        Mode::Free => {
            t.translation = rig.at;
            t.rotation = turn;
        }
    }
    if rig.mode != Mode::Free {
        rig.at = t.translation;
    }
    if let Projection::Perspective(p) = &mut *projection {
        p.fov += (fov - p.fov) * (1.0 - (-dt * 10.0).exp());
    }
}

impl Rig {
    pub fn switch(&mut self, mode: Mode) {
        if self.mode == mode {
            return;
        }
        // De mirar fijo a mirar alrededor: se conserva la vista donde se puede.
        (self.idle_s, self.distance) = (9.0, 0.0);
        if mode == Mode::Driver {
            (self.yaw, self.pitch) = (0.0, 0.0);
        } else if self.mode == Mode::Driver || self.mode == Mode::Top {
            (self.yaw, self.pitch) = (-2.5, -0.22);
        }
        self.mode = mode;
    }

    /// Encuadre a mano, para los guiones.
    pub fn aim(&mut self, yaw: f32, pitch: f32, zoom: f32) {
        (self.yaw, self.pitch, self.zoom, self.distance, self.idle_s) = (yaw, pitch, zoom, 0.0, 0.0);
    }

    pub fn stand(&mut self, at: Vec3) {
        self.at = at;
    }
}

/// La imagen ocupa solo el hueco que dejan los paneles.
fn fit(screen: Res<Screen>, window: Query<&Window, With<bevy::window::PrimaryWindow>>, mut cam: Query<&mut Camera, With<MainCamera>>) {
    let (Ok(window), Ok(mut cam)) = (window.single(), cam.single_mut()) else { return };
    let full = UVec2::new(window.physical_width(), window.physical_height());
    let k = window.scale_factor();
    let min = (screen.view.min * k).round().as_uvec2().min(full.saturating_sub(UVec2::ONE));
    let size = (screen.view.size() * k).round().as_uvec2().min(full - min).max(UVec2::ONE);
    let want = Viewport { physical_position: min, physical_size: size, ..default() };
    if cam.viewport.as_ref().is_none_or(|v| v.physical_position != min || v.physical_size != size) {
        cam.viewport = Some(want);
    }
}
