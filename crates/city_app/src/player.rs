//! Entrada del jugador, su modelo procedural animado y cámara en tercera
//! persona (documento 06 §1: caminar, correr, interactuar con puertas). El
//! movimiento físico lo resuelve `city_physics::character` (bevy-tnua).
//!
//! Controles a pie: WASD o flechas mover (relativo a la cámara), Mayús
//! correr, Espacio saltar, E puerta cercana, F subir/bajar del vehículo,
//! ratón orbitar (clic captura, Esc libera), rueda zoom de cámara,
//! V cámara libre de depuración. Conduciendo: W/S acelerar/frenar marcha
//! atrás, A/D dirección, Espacio freno, F bajar.

use avian3d::prelude::*;
use bevy::camera::primitives::Aabb;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use city_physics::character::{MoveIntent, PlayerCharacter, FLOAT_HEIGHT_M};
use city_physics::vehicle::{Vehicle, VehicleIntent};
use city_stream::{PortalPart, PortalPartKind, ViewerPos};

/// Distancia máxima para interactuar con una puerta (m). Provisional.
pub const INTERACT_RANGE_M: f32 = 2.0;
/// Distancia de la cámara al personaje (m) y altura del punto de mira sobre su centro.
pub const CAM_DISTANCE_M: f32 = 4.0;
pub const CAM_TARGET_OFFSET_M: f32 = 0.6;
const MOUSE_SENSITIVITY: f32 = 0.003;
/// Distancia de la cámara al vehículo (m) y alcance para subir a él (m). Provisionales.
/// Rapidez con que la cámara vuelve detrás del vehículo (1/s).
pub const CAM_FOLLOW_RATE: f32 = 2.0;
pub const CAM_DISTANCE_VEHICLE_M: f32 = 7.0;
pub const ENTER_VEHICLE_RANGE_M: f32 = 3.0;

/// Vehículo que conduce el jugador (`None` = a pie).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Driving(pub Option<Entity>);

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
            .add_message::<ToggleDoor>()
            .add_message::<Notice>()
            .add_systems(Startup, spawn_notice_text)
            .add_systems(
                Update,
                (
                    attach_player_visual,
                    cursor_grab,
                    toggle_camera_mode,
                    enter_exit_vehicle,
                    player_input,
                    interact,
                    smooth_player_facing,
                    crate::pedestrian::animate,
                    (third_person_camera, fly_camera),
                    update_viewer,
                )
                    .chain(),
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
    if mouse.just_pressed(MouseButton::Left) {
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
    cam: Query<&MainCamera>,
    mut player: Query<&mut MoveIntent, With<PlayerCharacter>>,
    mut vehicles: Query<(Entity, &mut VehicleIntent)>,
) {
    let Ok(mut intent) = player.single_mut() else { return };
    let Ok(cam) = cam.single() else { return };
    let active = *mode == CameraMode::ThirdPerson;
    // Conducción: W/S acelerar/marcha atrás, A/D dirección, Espacio freno.
    for (e, mut v) in &mut vehicles {
        *v = if active && driving.0 == Some(e) {
            let axis = |pos: KeyCode, neg: KeyCode| keys.pressed(pos) as i8 as f32 - keys.pressed(neg) as i8 as f32;
            VehicleIntent {
                throttle: axis(KeyCode::KeyW, KeyCode::KeyS),
                steer: axis(KeyCode::KeyA, KeyCode::KeyD),
                brake: keys.pressed(KeyCode::Space),
            }
        } else {
            VehicleIntent::default()
        };
    }
    if driving.0.is_some() || (!active && std::env::var_os("OC_PLAYER_DEMO").is_none()) {
        *intent = MoveIntent::default();
        return;
    }
    let fwd = Vec3::new(-cam.yaw.sin(), 0.0, -cam.yaw.cos());
    let right = Vec3::new(cam.yaw.cos(), 0.0, -cam.yaw.sin());
    let mut d = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) { d += fwd; }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) { d -= fwd; }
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

/// F: subir al vehículo más cercano (a pie) o bajar de él. El personaje se desactiva en la física
/// y se oculta mientras conduce; al bajar aparece a la izquierda del vehículo.
fn enter_exit_vehicle(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<CameraMode>,
    mut driving: ResMut<Driving>,
    mut commands: Commands,
    mut player: Query<(Entity, &mut Transform, &mut Visibility), With<PlayerCharacter>>,
    vehicles: Query<(Entity, &Transform), (With<Vehicle>, Without<PlayerCharacter>)>,
    mut cam: Query<&mut MainCamera>,
    mut notice: MessageWriter<Notice>,
) {
    if *mode != CameraMode::ThirdPerson || !keys.just_pressed(KeyCode::KeyF) {
        return;
    }
    let Ok((pe, mut pt, mut vis)) = player.single_mut() else { return };
    match driving.0 {
        None => {
            let nearest = vehicles
                .iter()
                .map(|(e, t)| (e, t.translation.distance(pt.translation)))
                .filter(|(_, d)| *d <= ENTER_VEHICLE_RANGE_M)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((v, _)) = nearest else {
                notice.write(Notice(format!("No hay ningún vehículo a menos de {ENTER_VEHICLE_RANGE_M} m")));
                return;
            };
            driving.0 = Some(v);
            // La cámara se coloca detrás del vehículo al subir.
            if let (Ok(mut c), Ok((_, vt))) = (cam.single_mut(), vehicles.get(v)) {
                let f = vt.rotation * Vec3::NEG_Z;
                c.yaw = (-f.x).atan2(-f.z);
                c.pitch = -0.25;
            }
            *vis = Visibility::Hidden;
            commands.entity(pe).insert((RigidBodyDisabled, ColliderDisabled));
            notice.write(Notice("Conduciendo: W/S acelerar, A/D girar, Espacio frenar, F bajar".into()));
        }
        Some(v) => {
            let Ok((_, vt)) = vehicles.get(v) else { return };
            let left = vt.rotation * Vec3::NEG_X;
            pt.translation = vt.translation + left * 1.8 + Vec3::Y * 0.6;
            *vis = Visibility::Inherited;
            commands.entity(pe).remove::<(RigidBodyDisabled, ColliderDisabled)>();
            driving.0 = None;
            notice.write(Notice("A pie".into()));
        }
    }
}

/// E: abre o cierra la puerta más cercana (marco `portal_<uid>_frame`) dentro de [`INTERACT_RANGE_M`].
fn interact(
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<CameraMode>,
    player: Query<&GlobalTransform, With<PlayerCharacter>>,
    frames: Query<(&PortalPart, &Children)>,
    prims: Query<(&Aabb, &GlobalTransform)>,
    mut out: MessageWriter<ToggleDoor>,
    mut notice: MessageWriter<Notice>,
) {
    if *mode != CameraMode::ThirdPerson || !keys.just_pressed(KeyCode::KeyE) {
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
        TextFont { font_size: bevy::text::FontSize::Px(20.0), ..default() },
        Node { position_type: PositionType::Absolute, left: Val::Px(16.0), bottom: Val::Px(16.0), ..default() },
    ));
}

fn show_notices(time: Res<Time>, mut reader: MessageReader<Notice>, mut q: Query<(&mut Text, &mut NoticeText)>) {
    let Ok((mut text, mut n)) = q.single_mut() else { return };
    let now = time.elapsed_secs();
    if let Some(Notice(msg)) = reader.read().last() {
        info!("{msg}");
        text.0 = msg.clone();
        n.until = now + 3.0;
    } else if n.until > 0.0 && now > n.until {
        text.0.clear();
        n.until = 0.0;
    }
}

/// Órbita con el ratón alrededor del personaje. La cámara se acerca si una pared se interpone
/// (consulta de rayo de Avian).
fn third_person_camera(
    mode: Res<CameraMode>,
    motion: Res<AccumulatedMouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    mut zoom: Local<f32>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    spatial: SpatialQuery,
    driving: Res<Driving>,
    player: Query<(Entity, &Transform), (With<PlayerCharacter>, Without<MainCamera>)>,
    vehicles: Query<&Transform, (With<Vehicle>, Without<MainCamera>)>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
    time: Res<Time>,
) {
    if *mode != CameraMode::ThirdPerson {
        return;
    }
    let Ok((pe, pt)) = player.single() else { return };
    // Conduciendo: la cámara vuelve detrás del vehículo cuando no se mueve el ratón.
    if let Some(vt) = driving.0.and_then(|v| vehicles.get(v).ok())
        && motion.delta == Vec2::ZERO
        && let Ok((mut c, _)) = cam.single_mut()
    {
        let f = vt.rotation * Vec3::NEG_Z;
        let target = (-f.x).atan2(-f.z);
        let diff = (target - c.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        c.yaw += diff * (1.0 - (-CAM_FOLLOW_RATE * time.delta_secs()).exp());
    }
    if *zoom == 0.0 {
        *zoom = 1.0;
    }
    for ev in wheel.read() {
        *zoom = (*zoom * (1.0 - ev.y * 0.08)).clamp(0.45, 2.0);
    }
    let (target_e, target_pos, distance) = match driving.0.and_then(|v| Some((v, vehicles.get(v).ok()?))) {
        Some((v, vt)) => (v, vt.translation, CAM_DISTANCE_VEHICLE_M * *zoom),
        None => (pe, pt.translation, CAM_DISTANCE_M * *zoom),
    };
    let Ok((mut c, mut t)) = cam.single_mut() else { return };
    if cursor.single().is_ok_and(|c| c.grab_mode != CursorGrabMode::None) {
        c.yaw -= motion.delta.x * MOUSE_SENSITIVITY;
        c.pitch = (c.pitch - motion.delta.y * MOUSE_SENSITIVITY).clamp(-1.2, 0.9);
    }
    let target = target_pos + Vec3::Y * CAM_TARGET_OFFSET_M;
    let rot = Quat::from_euler(EulerRot::YXZ, c.yaw, c.pitch, 0.0);
    let back = rot * Vec3::Z;
    let filter = SpatialQueryFilter::from_excluded_entities([pe, target_e]);
    let dist = Dir3::new(back)
        .ok()
        .and_then(|dir| spatial.cast_ray(target, dir, distance, true, &filter))
        .map_or(distance, |hit| (hit.distance - 0.2).max(0.3));
    *t = Transform::from_translation(target + back * dist).with_rotation(rot);
}

/// Cámara libre de depuración: WASD, Q/E bajar/subir, ratón para mirar, Mayús acelera.
fn fly_camera(
    mode: Res<CameraMode>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    mut cam: Query<(&mut MainCamera, &mut Transform)>,
) {
    if *mode != CameraMode::Fly {
        return;
    }
    let Ok((mut c, mut t)) = cam.single_mut() else { return };
    c.yaw -= motion.delta.x * MOUSE_SENSITIVITY;
    c.pitch = (c.pitch - motion.delta.y * MOUSE_SENSITIVITY).clamp(-1.5, 1.5);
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

/// Semilla del aspecto del jugador (elegible con `OC_PLAYER_SEED`).
pub const PLAYER_SEED: u64 = 110;

/// Raíz visual del jugador: cuelga del cuerpo físico y gira suavizada hacia
/// la dirección de marcha (el cuerpo de Tnua gira de golpe; el modelo no).
#[derive(Component, Debug)]
pub struct PlayerVisualRoot {
    yaw: f32,
    placed: bool,
}

/// Sustituye la cápsula provisional del jugador por el modelo procedural de
/// peatón (misma generación y marcha que los peatones, semilla fija), con
/// idle, andar, correr y pose de salto vía `pedestrian::animate`. Si los
/// assets no cargan, se queda la cápsula.
#[allow(clippy::too_many_arguments)]
fn attach_player_visual(
    mut commands: Commands,
    mut tried: Local<bool>,
    root: Option<Res<crate::parcel::AssetsRoot>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    images: Option<ResMut<Assets<Image>>>,
    bindposes: Option<ResMut<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>>,
    player: Query<Entity, (With<PlayerCharacter>, Without<crate::pedestrian::PedestrianAnim>)>,
) {
    if *tried {
        return;
    }
    let Ok(pe) = player.single() else { return };
    let (Some(root), Some(mut meshes), Some(mut materials), Some(mut images), Some(mut bindposes)) =
        (root, meshes, materials, images, bindposes)
    else {
        return;
    };
    *tried = true;
    let library = match crate::pedestrian_gen::PedestrianLibrary::load(&root.0) {
        Ok(l) => l,
        Err(e) => {
            warn!("modelo del jugador no disponible ({e}); se queda la cápsula");
            return;
        }
    };
    let seed = std::env::var("OC_PLAYER_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(PLAYER_SEED);
    let params = library.params(seed);
    let atlas = Image::from_buffer(
        library.atlas_png(),
        bevy::image::ImageType::Extension("png"),
        bevy::image::CompressedImageFormats::NONE,
        true,
        bevy::image::ImageSampler::Default,
        bevy::asset::RenderAssetUsages::default(),
    )
    .ok()
    .map(|img| images.add(img));
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: atlas,
        perceptual_roughness: 0.92,
        reflectance: 0.28,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let mesh = meshes.add(library.mesh(&params));
    // Origen del modelo en los pies; el cuerpo físico va a FLOAT_HEIGHT_M
    // sobre el suelo, así que la raíz visual baja esa altura.
    let visual_root = commands
        .spawn((
            Name::new("jugador visual"),
            PlayerVisualRoot { yaw: 0.0, placed: false },
            Transform::from_xyz(0.0, -FLOAT_HEIGHT_M, 0.0),
            ChildOf(pe),
        ))
        .id();
    let bind = crate::pedestrian_anim::skeleton(&params);
    let mut joints: Vec<Entity> = Vec::with_capacity(bind.len());
    for (i, pos) in bind.iter().enumerate() {
        let local = match crate::pedestrian_anim::PARENTS[i] {
            Some(parent) => *pos - bind[parent],
            None => *pos,
        };
        let joint = commands
            .spawn((Name::new(format!("hueso jugador {i}")), Transform::from_translation(local)))
            .id();
        match crate::pedestrian_anim::PARENTS[i] {
            Some(parent) => {
                commands.entity(joints[parent]).add_child(joint);
            }
            None => {
                commands.entity(visual_root).add_child(joint);
            }
        }
        joints.push(joint);
    }
    let inverse = bindposes.add(bevy::mesh::skinning::SkinnedMeshInverseBindposes::from(
        crate::pedestrian_anim::inverse_bindposes(&params),
    ));
    commands.entity(visual_root).with_child((
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::default(),
        bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: inverse, joints: joints.clone() },
        bevy::camera::visibility::NoFrustumCulling,
    ));
    commands.entity(pe).insert(crate::pedestrian::PedestrianAnim {
        joints,
        bind,
        escala: params.escala,
        phase: 0.0,
        amp: 0.0,
        // Los huesos cuelgan de la raíz visual (ya bajada), no del cuerpo.
        root_offset_y: 0.0,
        air: 0.0,
        ground_y: f32::NAN,
        prev: Vec3::ZERO,
        placed_once: false,
    });
    // Fuera la cápsula provisional.
    commands.entity(pe).remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>();
}

/// Gira el modelo hacia la dirección de marcha con suavizado angular, para
/// que los cambios de dirección no sean un corte seco. Compensa el giro del
/// cuerpo físico (Tnua) para que el yaw visual sea el absoluto deseado.
fn smooth_player_facing(
    time: Res<Time>,
    driving: Res<Driving>,
    player: Query<(&Transform, &MoveIntent), With<PlayerCharacter>>,
    mut visual: Query<(&mut PlayerVisualRoot, &mut Transform), Without<PlayerCharacter>>,
) {
    let Ok((pt, intent)) = player.single() else { return };
    let Ok((mut root, mut vt)) = visual.single_mut() else { return };
    let dir = Vec3::new(intent.direction.x, 0.0, intent.direction.z);
    if driving.0.is_none() && dir.length_squared() > 1e-6 {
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
