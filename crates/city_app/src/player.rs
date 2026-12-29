//! Entrada del jugador, su modelo procedural animado y cámara en tercera
//! persona (documento 06 §1: caminar, correr, interactuar con puertas). El
//! movimiento físico lo resuelve `city_physics::character` (bevy-tnua).
//!
//! Controles a pie: WASD o flechas mover (relativo a la cámara), Mayús
//! correr, Espacio saltar, E puerta cercana, F subir/bajar del vehículo
//! (también roba el coche del tráfico más cercano, MVP GTA), ratón orbitar
//! (clic captura, Esc libera), rueda zoom de cámara, V cámara libre de
//! depuración. Conduciendo: W acelerar, S frenar y luego marcha atrás,
//! A/D dirección, Espacio freno de mano (derrape), F bajar.

use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use city_feel::{DriveCamInput, DriveCamera, FloatSpring};
use city_physics::character::{MoveIntent, PlayerCharacter, FLOAT_HEIGHT_M, FOLIAGE};
use city_physics::vehicle::{Vehicle, VehicleIntent, VehicleSpec};
use city_stream::{PortalPart, PortalPartKind, ViewerPos};

/// Distancia máxima para interactuar con una puerta (m). Provisional.
pub const INTERACT_RANGE_M: f32 = 2.0;
/// Distancia de la cámara al personaje (m) y altura del punto de mira sobre su centro.
pub const CAM_DISTANCE_M: f32 = 4.0;
pub const CAM_TARGET_OFFSET_M: f32 = 0.6;
/// Rapidez con que la cámara vuelve detrás del vehículo (1/s).
pub const CAM_FOLLOW_RATE: f32 = 2.0;
/// Distancia de la cámara al vehículo (m), más la mitad de lo que pase de un turismo.
pub const CAM_DISTANCE_VEHICLE_M: f32 = 6.0;
/// Al volante: inclinación en marcha (baja, a la altura del techo) y lo que se
/// adelanta el coche con el nitro (m).
const CAM_PITCH_DRIVE: f32 = -0.13;
const CAM_NITRO_M: f32 = 1.4;

/// Muelles de la transición de apuntado de la cámara: FOV, distancia y hombro.
#[derive(Default)]
pub struct AimCameraSprings {
    ready: bool,
    fov: FloatSpring,
    distance: FloatSpring,
    shoulder_x: FloatSpring,
    shoulder_y: FloatSpring,
}

/// Vehículo que conduce el jugador (`None` = a pie).
pub use car_effects::Driving;

#[derive(Component, Debug)]
pub struct MainCamera {
    pub yaw: f32,
    pub pitch: f32,
}

/// Modo de cámara: tercera persona (por defecto) o cámara libre de depuración (tecla V).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    #[default]
    ThirdPerson,
    Fly,
    /// La lleva un minijuego (`crate::minigames`): ni se anda ni se usan las armas.
    Minigame,
    /// Quieta mientras se lee el periódico (`crate::press`): tampoco se anda ni se usan las armas.
    Reading,
}

/// Petición de abrir/cerrar un portal, que `city_app` convierte en `WorldDelta::DoorStateChanged`.
#[derive(Message, Debug, Clone, Copy)]
pub struct ToggleDoor {
    pub parcel: city_types::ParcelId,
    pub uid: u32,
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraMode>()
            .init_resource::<Driving>()
            .init_resource::<crate::respawn::RespawnGrace>()
            .add_message::<ToggleDoor>()
            .add_message::<Notice>()
            .add_message::<crate::drivers::Carjacked>()
            .add_systems(Startup, spawn_notice_text)
            .add_systems(
                Update,
                (
                    attach_player_visual,
                    cursor_grab,
                    toggle_camera_mode,
                    (crate::boarding::enter_exit_vehicle, crate::boarding::leave_wreck, crate::boarding::thrown_off, crate::boarding::right_overturned).chain(),
                    (player_input, wade_through_hedges).chain(),
                    crate::respawn::settle,
                    interact,
                    smooth_player_facing,
                    ((third_person_camera, crate::camera::see_through).chain(), fly_camera),
                    update_viewer,
                )
                    .chain()
                    .run_if(crate::hud::not_paused),
            )
            .add_systems(PostUpdate, show_notices);
    }
}

fn cursor_grab(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let Ok(mut c) = cursor.single_mut() else { return };
    if mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right) {
        c.grab_mode = CursorGrabMode::Locked;
        c.visible = false;
    }
    if keys.just_pressed(KeyCode::Escape) {
        c.grab_mode = CursorGrabMode::None;
        c.visible = true;
    }
}

fn toggle_camera_mode(keys: Res<ButtonInput<KeyCode>>, mut mode: ResMut<CameraMode>, mut notice: MessageWriter<Notice>) {
    if keys.just_pressed(KeyCode::KeyV) {
        *mode = match *mode {
            CameraMode::ThirdPerson => CameraMode::Fly,
            CameraMode::Fly => CameraMode::ThirdPerson,
            CameraMode::Minigame | CameraMode::Reading => return,
        };
        notice.write(Notice(format!("Cámara: {}", if *mode == CameraMode::Fly { "libre (V para volver)" } else { "tercera persona" })));
    }
}

/// WASD relativo a la orientación de la cámara; Mayús izquierda corre; Espacio salta.
pub fn player_input(
    mut demo_frame: Local<u32>,
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<CameraMode>,
    driving: Res<Driving>,
    slow: Option<Res<crate::boost::SlowMotion>>,
    counter: Option<Res<crate::shop::Counter>>,
    cam: Query<&MainCamera>,
    mut player: Query<&mut MoveIntent, With<PlayerCharacter>>,
    mut vehicles: Query<(Entity, &mut VehicleIntent), Without<crate::pursuit::Pursuer>>,
) {
    let Ok(mut intent) = player.single_mut() else { return };
    let Ok(cam) = cam.single() else { return };
    let active = *mode == CameraMode::ThirdPerson;
    // Conducción: W acelerar, S frenar/marcha atrás, A/D dirección,
    // Espacio freno de mano, Mayús nitro. Sin conductor, freno echado (aparcado).
    for (e, mut v) in &mut vehicles {
        *v = if active && driving.0 == Some(e) {
            let axis = |pos: KeyCode, neg: KeyCode| keys.pressed(pos) as i8 as f32 - keys.pressed(neg) as i8 as f32;
            VehicleIntent {
                throttle: axis(KeyCode::KeyW, KeyCode::KeyS),
                steer: axis(KeyCode::KeyA, KeyCode::KeyD),
                brake: false,
                handbrake: keys.pressed(KeyCode::Space),
                nitro: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
                slow: slow.as_ref().is_some_and(|s| s.active),
            }
        } else {
            VehicleIntent { brake: true, ..default() }
        };
    }
    if driving.0.is_some() || (!active && std::env::var_os("OC_PLAYER_DEMO").is_none()) {
        *intent = MoveIntent::default();
        return;
    }
    let fwd = Vec3::new(-cam.yaw.sin(), 0.0, -cam.yaw.cos());
    let right = Vec3::new(cam.yaw.cos(), 0.0, -cam.yaw.sin());
    let mut d = Vec3::ZERO;
    // En una tienda las flechas eligen en la lista.
    let arrows = !counter.is_some_and(|c| c.shop.is_some());
    if keys.pressed(KeyCode::KeyW) || arrows && keys.pressed(KeyCode::ArrowUp) { d += fwd; }
    if keys.pressed(KeyCode::KeyS) || arrows && keys.pressed(KeyCode::ArrowDown) { d -= fwd; }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) { d += right; }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) { d -= right; }
    *intent = MoveIntent {
        direction: d,
        run: keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight),
        jump: keys.pressed(KeyCode::Space),
    };
    // Depuración/capturas: OC_PLAYER_DEMO=walk|run|jump|turn mueve solo.
    match std::env::var("OC_PLAYER_DEMO").as_deref() {
        Ok("walk") => *intent = MoveIntent { direction: Vec3::NEG_X, run: false, jump: false },
        Ok("run") => *intent = MoveIntent { direction: Vec3::NEG_X, run: true, jump: false },
        Ok("jump") => { *demo_frame += 1; *intent = MoveIntent { direction: Vec3::ZERO, run: false, jump: *demo_frame % 100 < 12 }; }
        Ok("turn") => *intent = MoveIntent { direction: Vec3::Z, run: false, jump: false },
        _ => {}
    }
}

/// Entre setos se pasa, pero sin correr.
fn wade_through_hedges(spatial: SpatialQuery, mut player: Query<(&Transform, &mut MoveIntent), With<PlayerCharacter>>) {
    let Ok((t, mut intent)) = player.single_mut() else { return };
    let knees = t.translation - Vec3::Y * (FLOAT_HEIGHT_M - 0.4);
    if intent.run && !spatial.point_intersections(knees, &SpatialQueryFilter::from_mask(FOLIAGE)).is_empty() {
        intent.run = false;
    }
}

/// E: abre o cierra la puerta más cercana (marco `portal_<uid>_frame`) dentro de [`INTERACT_RANGE_M`].
fn interact(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<CameraMode>,
    counter: Option<Res<crate::shop::Counter>>,
    player: Query<&GlobalTransform, With<PlayerCharacter>>,
    frames: Query<(&PortalPart, &Children)>,
    prims: Query<(&Aabb, &GlobalTransform)>,
    mut out: MessageWriter<ToggleDoor>,
    mut notice: MessageWriter<Notice>,
) {
    // En una tienda o ante un encargo, la E es para comprar o aceptar.
    if *mode != CameraMode::ThirdPerson || !keys.just_pressed(KeyCode::KeyE) || counter.is_some_and(|c| c.takes_e()) {
        return;
    }
    let Ok(p) = player.single() else { return };
    match nearest_door(p.translation(), &frames, &prims) {
        Some(part) => {
            out.write(ToggleDoor { parcel: part.parcel, uid: part.uid });
        }
        None => {
            notice.write(Notice(format!("No hay ninguna puerta a menos de {INTERACT_RANGE_M} m")));
        }
    }
}

/// Puerta (marco `portal_<uid>_frame`) más cercana en planta dentro de [`INTERACT_RANGE_M`].
/// El origen del nodo glTF no tiene por qué estar en la puerta: se usa el centro de su geometría.
pub fn nearest_door(
    pos: Vec3,
    frames: &Query<(&PortalPart, &Children)>,
    prims: &Query<(&Aabb, &GlobalTransform)>,
) -> Option<PortalPart> {
    frames
        .iter()
        .filter(|(part, _)| part.kind == PortalPartKind::Frame)
        .filter_map(|(part, children)| {
            let (aabb, gt) = children.iter().find_map(|c| prims.get(c).ok())?;
            let center = gt.transform_point(Vec3::from(aabb.center));
            Some((*part, center.with_y(0.0).distance(pos.with_y(0.0))))
        })
        .filter(|(_, d)| *d <= INTERACT_RANGE_M)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| p)
}

/// Aviso breve en pantalla (acciones del jugador y de depuración).
#[derive(Message, Debug, Clone)]
pub struct Notice(pub String);

#[derive(Component)]
struct NoticeText {
    until: f32,
}

fn spawn_notice_text(mut commands: Commands) {
    commands.spawn((
        NoticeText { until: 0.0 },
        Text::new(""),
        TextFont { font_size: bevy::text::FontSize::Px(19.0), ..default() },
        // Sobre la vida y el minimapa, con panel para leerse sobre la calle.
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(34.0),
            bottom: Val::Px(342.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            border_radius: BorderRadius::all(Val::Px(7.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.78)),
        ZIndex(20),
        Visibility::Hidden,
    ));
}

fn show_notices(time: Res<Time>, mut reader: MessageReader<Notice>, mut q: Query<(&mut Text, &mut NoticeText, &mut Visibility)>) {
    let Ok((mut text, mut n, mut vis)) = q.single_mut() else { return };
    let now = time.elapsed_secs();
    if let Some(Notice(msg)) = reader.read().last() {
        info!("{msg}");
        text.0 = msg.clone();
        n.until = now + 3.0;
        *vis = Visibility::Inherited;
    } else if n.until > 0.0 && now > n.until {
        text.0.clear();
        n.until = 0.0;
        *vis = Visibility::Hidden;
    }
}

/// Estado de la cámara mientras se conduce (un estado por jugador).
pub struct DriveRig {
    camera: DriveCamera,
    was_driving: bool,
    action_active: bool,
    orbit_yaw: f32,
    orbit_pitch: f32,
    orbit_idle: f32,
    reach: Option<f32>,
    prev_speed_ms: f32,
}

impl Default for DriveRig {
    fn default() -> Self {
        Self {
            camera: DriveCamera::new(),
            was_driving: false,
            action_active: false,
            orbit_yaw: 0.0,
            orbit_pitch: 0.0,
            orbit_idle: 0.0,
            reach: None,
            prev_speed_ms: 0.0,
        }
    }
}

impl DriveRig {
    fn reset(&mut self) {
        self.camera.reset();
        self.orbit_yaw = 0.0;
        self.orbit_pitch = 0.0;
        self.orbit_idle = 0.0;
        self.reach = None;
    }
}

/// Datos del coche y de Feel que necesita la cámara (agrupados para no pasar
/// demasiados parámetros al sistema de Bevy).
#[derive(bevy::ecs::system::SystemParam)]
pub struct DriveAux<'w, 's> {
    vehicles: Query<'w, 's, (&'static Transform, &'static VehicleSpec, &'static Vehicle), Without<MainCamera>>,
    intents: Query<'w, 's, &'static VehicleIntent, Without<MainCamera>>,
    feel: Option<Res<'w, crate::feel::Feel>>,
    real: Option<Res<'w, Time<Real>>>,
}

/// Órbita con el ratón alrededor del personaje. Si algo se
/// interpone, decide `camera::Obstacles`.
///
/// Al conducir usa una cámara de acción (seguimiento con inercia, FOV por
/// velocidad/aceleración/nitro, frenada que pega la cámara al coche, derrape y
/// vibración al cambiar de marcha); se puede apagar en Ajustes y vuelve la
/// cámara de conducción clásica.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn third_person_camera(
    (mode, settings): (Res<CameraMode>, Res<crate::settings::Settings>),
    motion: Res<AccumulatedMouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    mut zoom: Local<f32>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    obstacles: crate::camera::Obstacles,
    mut reach: Local<Option<f32>>,
    driving: Res<Driving>,
    aiming: Res<crate::weapon::Aiming>,
    grip: Res<crate::weapon::GripState>,
    player: Query<(Entity, &Transform), (With<PlayerCharacter>, Without<MainCamera>)>,
    aux: DriveAux,
    mut cam: Query<(&mut MainCamera, &mut Transform, &mut Projection)>,
    time: Res<Time>,
    mut springs: Local<AimCameraSprings>,
    mut rig: Local<DriveRig>,
) {
    if *mode != CameraMode::ThirdPerson {
        return;
    }
    let Ok((pe, pt)) = player.single() else { return };
    if *zoom == 0.0 {
        *zoom = 1.0;
    }
    for ev in wheel.read() {
        *zoom = (*zoom * (1.0 - ev.y * 0.08)).clamp(0.45, 2.0);
    }

    if let Some(target_e) = driving.0 {
        let Some((vt, spec, v)) = aux.vehicles.get(target_e).ok() else { return };
        let Ok((mut c, mut t, mut proj)) = cam.single_mut() else { return };
        let dt_real = aux.real.as_ref().map_or_else(|| time.delta_secs(), |r| r.delta_secs()).clamp(0.0, 0.05);
        let use_action = settings.action_camera && aux.feel.as_ref().is_none_or(|f| f.enabled);
        if !rig.was_driving || rig.action_active != use_action {
            rig.was_driving = true;
            rig.action_active = use_action;
            rig.reset();
            rig.prev_speed_ms = v.speed_ms;
            springs.ready = false;
        }

        if use_action {
            // Órbita manual: el ratón suma offset y, tras un instante quieto, vuelve solo detrás.
            let grabbed = cursor.single().is_ok_and(|c| c.grab_mode != CursorGrabMode::None);
            if grabbed && motion.delta != Vec2::ZERO {
                let turn = settings.look(motion.delta);
                rig.orbit_yaw = (rig.orbit_yaw - turn.x).clamp(-2.6, 2.6);
                rig.orbit_pitch = (rig.orbit_pitch - turn.y).clamp(-0.85, 0.65);
                rig.orbit_idle = 0.0;
            } else {
                rig.orbit_idle += dt_real;
                if rig.orbit_idle > 0.85 {
                    let k = 1.0 - (-dt_real * 3.2).exp();
                    rig.orbit_yaw += -rig.orbit_yaw * k;
                    rig.orbit_pitch += -rig.orbit_pitch * k;
                }
            }
            let f = vt.rotation * Vec3::NEG_Z;
            let heading_yaw = (-f.x).atan2(-f.z);
            let car_right = vt.rotation * Vec3::X;
            let car_up = vt.rotation * Vec3::Y;
            let car_pitch = f.y.atan2(f.x.hypot(f.z));
            let car_roll = car_right.y.atan2(car_up.y);
            let grounded = v.grounded.iter().any(|&g| g);
            let (ground_pitch, ground_roll) = if grounded {
                let n = crate::city::up(vt.translation);
                let fwd_h = Vec3::new(-heading_yaw.sin(), 0.0, -heading_yaw.cos());
                let right_h = Vec3::new(heading_yaw.cos(), 0.0, -heading_yaw.sin());
                let ny = n.y.max(0.25);
                ((-n.dot(fwd_h)).atan2(ny), (-n.dot(right_h)).atan2(ny))
            } else {
                (0.0, 0.0)
            };
            let intent = aux.intents.get(target_e).ok();
            let (throttle, steer) = intent.map_or((0.0, 0.0), |i| (i.throttle.clamp(-1.0, 1.0), i.steer.clamp(-1.0, 1.0)));
            let handbrake = intent.is_some_and(|i| i.handbrake);
            let brake_pressed = intent.is_some_and(|i| i.brake) || throttle < 0.0;
            let brake = if v.speed_ms > 1.5 && !handbrake && brake_pressed {
                if intent.is_some_and(|i| i.brake) { 1.0 } else { (-throttle).clamp(0.0, 1.0) }
            } else {
                0.0
            };
            let accel = ((v.speed_ms - rig.prev_speed_ms) / dt_real.max(0.001)).clamp(-15.0, 15.0);
            rig.prev_speed_ms = v.speed_ms;
            let slip = if v.speed_ms > 2.0 { v.slip_ms.atan2(v.speed_ms) } else { 0.0 };
            let input = DriveCamInput {
                heading_yaw,
                speed_ms: v.speed_ms,
                max_speed_ms: spec.max_speed_ms,
                accel_ms2: accel,
                throttle,
                brake,
                handbrake,
                steer,
                slip_angle_rad: slip,
                drift: v.drift,
                gear: v.gear,
                rpm: v.rpm,
                nitro: v.nitro_on,
                grounded,
                car_y: vt.translation.y,
                car_pitch_rad: car_pitch,
                car_roll_rad: car_roll,
                ground_pitch_rad: ground_pitch,
                ground_roll_rad: ground_roll,
                size_m: spec.size_m,
                orbit_yaw: rig.orbit_yaw,
                orbit_pitch: rig.orbit_pitch,
                zoom: *zoom,
                intensity: settings.action_camera_intensity,
                shake_enabled: settings.shake,
                dt: dt_real,
            };
            let frame = rig.camera.step(&input);
            c.yaw = frame.yaw;
            c.pitch = frame.pitch;
            let right = Vec3::new(heading_yaw.cos(), 0.0, -heading_yaw.sin());
            let focus = Vec3::new(vt.translation.x, frame.focus_y_m, vt.translation.z) + right * frame.lateral_m;
            let rot = Quat::from_euler(EulerRot::YXZ, frame.yaw, frame.pitch, frame.roll);
            let filter = SpatialQueryFilter::from_excluded_entities([pe, target_e]).with_mask(!FOLIAGE);
            let at = obstacles.place(focus, focus, rot, frame.distance_m, dt_real, &mut rig.reach, &filter);
            *t = Transform::from_translation(at).with_rotation(rot);
            if let Projection::Perspective(p) = &mut *proj {
                p.fov = frame.fov_rad;
            }
            return;
        }

        // Cámara de conducción clásica (Ajustes: Cámara de acción = No, u OC_FEEL=0).
        if motion.delta == Vec2::ZERO {
            let f = vt.rotation * Vec3::NEG_Z;
            // Derrapando mira a medio camino entre el morro y hacia donde va.
            let slip = if v.speed_ms > 3.0 { v.slip_ms.atan2(v.speed_ms) } else { 0.0 };
            let target = (-f.x).atan2(-f.z) - slip * 0.5 * v.drift;
            let diff = (target - c.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            c.yaw += diff * (1.0 - (-(CAM_FOLLOW_RATE + v.speed_ms.abs() * 0.08) * time.delta_secs()).exp());
            // En marcha baja poco a poco hasta ir casi a ras del techo.
            let low = CAM_PITCH_DRIVE - (spec.size_m.y - VehicleSpec::CAR.size_m.y).max(0.0) * 0.08;
            let rate = ((v.speed_ms.abs() - 4.0) / 12.0).clamp(0.0, 1.0) * 1.6;
            c.pitch += (low - c.pitch) * (1.0 - (-rate * time.delta_secs()).exp());
        }
        if cursor.single().is_ok_and(|c| c.grab_mode != CursorGrabMode::None) {
            let turn = settings.look(motion.delta);
            c.yaw -= turn.x;
            c.pitch = (c.pitch - turn.y).clamp(-1.2, 0.9);
        }
        let extra = spec.size_m - VehicleSpec::CAR.size_m;
        let target_pos = vt.translation + Vec3::Y * extra.y * 0.5;
        let distance = (CAM_DISTANCE_VEHICLE_M + extra.z * 0.9 + if v.nitro_on { CAM_NITRO_M } else { 0.0 }) * *zoom;
        let fast = (v.speed_ms.abs() - 14.0) / 36.0 + if v.nitro_on { 0.45 } else { 0.0 };
        let want_fov = std::f32::consts::FRAC_PI_3 + 0.28 * fast.clamp(0.0, 1.3);
        let cur_fov = if let Projection::Perspective(p) = &*proj { p.fov } else { 1.0 };
        if !springs.ready {
            springs.ready = true;
            springs.fov.set(cur_fov);
            springs.distance.set(distance);
            springs.shoulder_x.set(0.0);
            springs.shoulder_y.set(0.0);
        }
        let dt = time.delta_secs();
        let (hz, damping) = (crate::weapon::AIM_SPRING_HZ, crate::weapon::AIM_SPRING_DAMPING);
        let fov_now = springs.fov.step(want_fov, hz, damping, dt);
        if let Projection::Perspective(p) = &mut *proj {
            p.fov = fov_now;
        }
        let dist_now = springs.distance.step(distance, hz, damping, dt);
        let _ = springs.shoulder_x.step(0.0, hz, damping, dt);
        let _ = springs.shoulder_y.step(0.0, hz, damping, dt);
        let rot = Quat::from_euler(EulerRot::YXZ, c.yaw, c.pitch, 0.0);
        let head = target_pos + Vec3::Y * CAM_TARGET_OFFSET_M;
        let filter = SpatialQueryFilter::from_excluded_entities([pe, target_e]).with_mask(!FOLIAGE);
        let at = obstacles.place(head, head, rot, dist_now, dt, &mut rig.reach, &filter);
        *t = Transform::from_translation(at).with_rotation(rot);
        return;
    } else if rig.was_driving {
        rig.was_driving = false;
        rig.action_active = false;
        rig.reset();
        springs.ready = false;
    }

    // A pie: apuntado con el lanzamisiles la cámara se aleja y se abre.
    let launcher_aim = aiming.0 && grip.kind == crate::weapon::WeaponKind::Launcher;
    let target_e = pe;
    let target_pos = pt.translation;
    let distance = if launcher_aim {
        3.05
    } else if aiming.0 {
        2.2
    } else {
        CAM_DISTANCE_M * *zoom
    };
    let Ok((mut c, mut t, mut proj)) = cam.single_mut() else { return };
    if cursor.single().is_ok_and(|c| c.grab_mode != CursorGrabMode::None) {
        let turn = settings.look(motion.delta);
        c.yaw -= turn.x;
        c.pitch = (c.pitch - turn.y).clamp(-1.2, 0.9);
    }
    // Apuntado: cámara al hombro derecho y FOV más cerrado. La transición
    // (FOV, distancia y hombro) la mueve un muelle amortiguado de `city_feel`:
    // se pasa un poco del objetivo al entrar y al salir, y se asienta.
    let want_fov = if launcher_aim {
        0.90
    } else if aiming.0 {
        0.80
    } else {
        std::f32::consts::FRAC_PI_3
    };
    let shoulder_want = if launcher_aim {
        Vec3::new(0.85, 0.12, 0.0)
    } else if aiming.0 {
        Vec3::new(0.75, 0.35, 0.0)
    } else {
        Vec3::ZERO
    };
    let cur_fov = if let Projection::Perspective(p) = &*proj { p.fov } else { 1.0 };
    if !springs.ready {
        springs.ready = true;
        springs.fov.set(cur_fov);
        springs.distance.set(distance);
        springs.shoulder_x.set(shoulder_want.x);
        springs.shoulder_y.set(shoulder_want.y);
    }
    let dt = time.delta_secs();
    let (hz, damping) = (crate::weapon::AIM_SPRING_HZ, crate::weapon::AIM_SPRING_DAMPING);
    let fov_now = springs.fov.step(want_fov, hz, damping, dt);
    if let Projection::Perspective(p) = &mut *proj {
        p.fov = fov_now;
    }
    let dist_now = springs.distance.step(distance, hz, damping, dt);
    let sx = springs.shoulder_x.step(shoulder_want.x, hz, damping, dt);
    let sy = springs.shoulder_y.step(shoulder_want.y, hz, damping, dt);
    let rot = Quat::from_euler(EulerRot::YXZ, c.yaw, c.pitch, 0.0);
    let shoulder = rot * Vec3::new(sx, sy, 0.0);
    let head = target_pos + Vec3::Y * CAM_TARGET_OFFSET_M;
    let filter = SpatialQueryFilter::from_excluded_entities([pe, target_e]).with_mask(!FOLIAGE);
    let at = obstacles.place(head, head + shoulder, rot, dist_now, dt, &mut reach, &filter);
    *t = Transform::from_translation(at).with_rotation(rot);
}

/// Cámara libre de depuración: WASD, Q/E bajar/subir, ratón para mirar, Mayús acelera.
fn fly_camera(
    mode: Res<CameraMode>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    settings: Res<crate::settings::Settings>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
) {
    if *mode != CameraMode::Fly {
        return;
    }
    // Captura con encuadre fijo (`OC_CAM`): el ratón real del escritorio
    // no debe girar la cámara mientras se fotografía la plaza.
    if std::env::var("OC_CAM").is_ok_and(|v| !v.starts_with("follow:")) {
        return;
    }
    let Ok((mut c, mut t)) = cam.single_mut() else { return };
    let turn = settings.look(motion.delta);
    c.yaw -= turn.x;
    c.pitch = (c.pitch - turn.y).clamp(-1.5, 1.5);
    t.rotation = Quat::from_euler(EulerRot::YXZ, c.yaw, c.pitch, 0.0);
    let speed = if keys.pressed(KeyCode::ShiftLeft) { 40.0 } else { 10.0 };
    let (fwd, right) = (t.forward().as_vec3(), t.right().as_vec3());
    let mut v = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) { v += fwd; }
    if keys.pressed(KeyCode::KeyS) { v -= fwd; }
    if keys.pressed(KeyCode::KeyD) { v += right; }
    if keys.pressed(KeyCode::KeyA) { v -= right; }
    if keys.pressed(KeyCode::KeyE) { v += Vec3::Y; }
    if keys.pressed(KeyCode::KeyQ) { v -= Vec3::Y; }
    t.translation += v.normalize_or_zero() * speed * time.delta_secs();
}

/// El observador para LOD/streaming es la cámara (documento 04 §1).
fn update_viewer(cam: Query<&Transform, With<MainCamera>>, mut viewer: ResMut<ViewerPos>) {
    if let Ok(t) = cam.single() {
        viewer.0 = [t.translation.x as f64, t.translation.y as f64, t.translation.z as f64];
    }
}

/// Raíz visual del jugador: cuelga del cuerpo físico y gira suavizada hacia
/// la dirección de marcha (el cuerpo de Tnua gira de golpe; el modelo no).
#[derive(Component, Debug, Default)]
pub struct PlayerVisualRoot {
    yaw: f32,
    placed: bool,
}

impl PlayerVisualRoot {
    /// Hacia dónde mira.
    pub fn facing(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z
    }
    /// Se vuelve de golpe hacia `dir`.
    pub fn face(&mut self, dir: Vec3) {
        (self.yaw, self.placed) = ((-dir.x).atan2(-dir.z), true);
    }
}

/// Personaje del jugador: el `Protagonista` de `npcs/fabrica`, u otro con
/// `OC_PLAYER_IDENTITY=<Id>`, sin
/// tinte ni escala. La animación idle/andar/correr/salto la pone
/// `rocketbox::drive_animation` según la velocidad real; la cápsula
/// provisional se retira cuando la escena carga. Al conducir se oculta
/// con el cuerpo, como antes.
fn attach_player_visual(
    mut commands: Commands,
    mut tried: Local<bool>,
    player: Query<Entity, With<PlayerCharacter>>,
    existing: Query<(), With<PlayerVisualRoot>>,
) {
    if *tried || !existing.is_empty() {
        return;
    }
    let Ok(pe) = player.single() else { return };
    *tried = true;
    // Origen del modelo en los pies; el cuerpo físico va a FLOAT_HEIGHT_M
    // sobre el suelo, así que la raíz visual baja esa altura. El modelo
    // mira a +Z y el frente visual es -Z: yaw_offset = pi.
    commands.spawn((
        Name::new("jugador visual"),
        PlayerVisualRoot::default(),
        Transform::from_xyz(0.0, -FLOAT_HEIGHT_M, 0.0),
        Visibility::default(),
        crate::rocketbox::RocketboxAvatar::new(
            crate::rocketbox::player_identity(),
            0,
            0.0,
            std::f32::consts::PI,
        )
        .plain()
        .with_capsule_entity(pe),
        ChildOf(pe),
    ));
}

/// Gira el modelo hacia la dirección de marcha con suavizado angular, para
/// que los cambios de dirección no sean un corte seco. Compensa el giro del
/// cuerpo físico (Tnua) para que el yaw visual sea el absoluto deseado.
pub(crate) fn smooth_player_facing(
    time: Res<Time>,
    driving: Res<Driving>,
    aiming: Res<crate::weapon::Aiming>,
    cam: Query<&MainCamera>,
    player: Query<(&Transform, &MoveIntent), With<PlayerCharacter>>,
    mut visual: Query<(&mut PlayerVisualRoot, &mut Transform), Without<PlayerCharacter>>,
) {
    let Ok((pt, intent)) = player.single() else { return };
    let Ok((mut root, mut vt)) = visual.single_mut() else { return };
    let dir = Vec3::new(intent.direction.x, 0.0, intent.direction.z);
    if driving.0.is_none() && aiming.0 {
        // Apuntando, el personaje mira a la mira aunque no se mueva.
        // Depuración de agarres: OC_GRIP_DEMO lo deja mirando al norte
        // para fotografiar las manos de frente.
        if std::env::var_os("OC_GRIP_DEMO").is_some() {
            root.yaw = 0.0;
            root.placed = true;
        } else if let Ok(c) = cam.single() {
            root.yaw = c.yaw;
            root.placed = true;
        }
    } else if driving.0.is_none() && dir.length_squared() > 1e-6 {
        // Frente del modelo −Z: yaw tal que Ry(yaw)·(−Z) = dir normalizada.
        let target = (-dir.x).atan2(-dir.z);
        if !root.placed {
            root.yaw = target;
            root.placed = true;
        } else {
            let diff = (target - root.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            root.yaw += diff * (1.0 - (-time.delta_secs() * 10.0).exp());
        }
    }
    let body_yaw = pt.rotation.to_euler(EulerRot::YXZ).0;
    vt.rotation = Quat::from_rotation_y(root.yaw - body_yaw);
}
