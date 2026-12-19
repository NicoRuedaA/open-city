//! Prueba de destrucción (Nico, 2026-12-19): apuntar y disparar en tercera
//! persona con un lanzamisiles provisional —cilindro en el hombro y esfera
//! de munición— para probar la destrucción estructural existente.
//!
//! Controles a pie: clic derecho mantenido (o tecla R) apuntar con mira,
//! clic izquierdo disparar. La explosión emite [`Explosion`]; `city_app`
//! la convierte en daño a nodos estructurales (`WorldDelta`), con colapso
//! por DAG, escombros, NavMesh regenerada y testigos como ya estaba previsto.

use crate::player::{CameraMode, Driving, MainCamera, Notice, PlayerVisualRoot};
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use city_physics::character::PlayerCharacter;

/// Radio de daño de la explosión de prueba (m). Provisional.
pub const BLAST_RADIUS_M: f32 = 5.5;
/// Velocidad inicial del proyectil (m/s) y cadencia (s). Provisionales.
const PROJECTILE_SPEED: f32 = 30.0;
const FIRE_COOLDOWN_S: f32 = 0.8;

/// Modo apuntado activo: cámara al hombro, mira visible, personaje orientado
/// a la mira (lo aplican `player::third_person_camera` y `smooth_player_facing`).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Aiming(pub bool);

/// Explosión en un punto: la aplica `city_app` sobre los nodos estructurales.
#[derive(Message, Debug, Clone, Copy)]
pub struct Explosion {
    pub pos: Vec3,
    pub radius_m: f32,
}

#[derive(Component)]
struct Crosshair;

#[derive(Component)]
struct Launcher;

#[derive(Component)]
struct Projectile {
    vel: Vec3,
    trail_in: f32,
    age: f32,
}

#[derive(Component)]
struct TrailPuff {
    age: f32,
}

#[derive(Component)]
struct BlastFx {
    age: f32,
}

pub struct WeaponPlugin;

impl Plugin for WeaponPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Aiming>()
            .add_message::<Explosion>()
            .add_systems(Startup, spawn_hud)
            .add_systems(
                Update,
                (
                    attach_launcher,
                    update_aiming,
                    fire,
                    step_projectiles,
                    step_fx,
                )
                    .chain(),
            );
    }
}

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Crosshair,
        Text::new("+"),
        TextFont {
            font_size: bevy::text::FontSize::Px(34.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.85, 0.2)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            margin: UiRect {
                left: Val::Px(-10.0),
                top: Val::Px(-22.0),
                ..default()
            },
            ..default()
        },
        Visibility::Hidden,
    ));
    commands.spawn((
        Text::new("Clic derecho/R: apuntar - Clic izquierdo: disparar (prueba de destruccion)"),
        TextFont {
            font_size: bevy::text::FontSize::Px(15.0),
            ..default()
        },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.75)),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(16.0),
            bottom: Val::Px(16.0),
            ..default()
        },
    ));
}

/// Cilindro provisional sobre el hombro derecho del modelo del jugador.
fn attach_launcher(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    visual: Query<Entity, With<PlayerVisualRoot>>,
    existing: Query<(), With<Launcher>>,
) {
    if !existing.is_empty() {
        return;
    }
    let Ok(root) = visual.single() else { return };
    let tube = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.28, 0.16),
        ..default()
    });
    let dark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.08),
        ..default()
    });
    let launcher = commands
        .spawn((
            Name::new("lanzamisiles provisional"),
            Launcher,
            Transform::from_xyz(-0.24, 1.55, -0.35),
            Visibility::default(),
            ChildOf(root),
        ))
        .id();
    // Tubo: cilindro con el eje hacia el frente del modelo (−Z).
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.07, 0.95))),
        MeshMaterial3d(tube),
        Transform::from_xyz(0.0, 0.0, -0.15)
            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ChildOf(launcher),
    ));
    // Boca y culata como anillos cortos más anchos.
    for z in [-0.60, 0.30] {
        commands.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.09, 0.12))),
            MeshMaterial3d(dark.clone()),
            Transform::from_xyz(0.0, 0.0, z)
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
            ChildOf(launcher),
        ));
    }
}

fn update_aiming(
    mut frame: Local<u32>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<CameraMode>,
    driving: Res<Driving>,
    mut aiming: ResMut<Aiming>,
    mut crosshair: Query<&mut Visibility, With<Crosshair>>,
    mut cam: Query<&mut MainCamera>,
    mut launcher: Query<&mut Transform, With<Launcher>>,
) {
    *frame += 1;
    let demo = std::env::var_os("OC_WEAPON_DEMO").is_some() && *frame >= 240;
    aiming.0 = *mode == CameraMode::ThirdPerson
        && driving.0.is_none()
        && (mouse.pressed(MouseButton::Right) || keys.pressed(KeyCode::KeyR) || demo);
    if let Ok(mut v) = crosshair.single_mut() {
        *v = if aiming.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    // Depuración/capturas: la demo apunta a la fachada de enfrente.
    if demo && let Ok(mut c) = cam.single_mut() {
        c.pitch = 0.05;
    }
    // El tubo sigue la inclinación de la mira.
    if let (Ok(c), Ok(mut t)) = (cam.single(), launcher.single_mut()) {
        t.rotation = Quat::from_rotation_x(-c.pitch);
    }
}

#[allow(clippy::too_many_arguments)]
fn fire(
    mut frame: Local<u32>,
    mut cooldown: Local<f32>,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    aiming: Res<Aiming>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    spatial: SpatialQuery,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    player: Query<(Entity, &Transform), With<PlayerCharacter>>,
    cam: Query<&Transform, With<MainCamera>>,
    mut notice: MessageWriter<Notice>,
) {
    *frame += 1;
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    let demo_fire = std::env::var_os("OC_WEAPON_DEMO").is_some() && *frame == 300;
    let grabbed = cursor
        .single()
        .is_ok_and(|c| c.grab_mode != CursorGrabMode::None);
    if !aiming.0
        || *cooldown > 0.0
        || !(demo_fire || (grabbed && mouse.just_pressed(MouseButton::Left)))
    {
        return;
    }
    let (Ok((pe, pt)), Ok(ct)) = (player.single(), cam.single()) else {
        return;
    };
    *cooldown = FIRE_COOLDOWN_S;
    // Punto de mira: primer impacto del rayo central de la cámara.
    let cam_fwd = ct.forward().as_vec3();
    let filter = SpatialQueryFilter::from_excluded_entities([pe]);
    let aim_point = Dir3::new(cam_fwd)
        .ok()
        .and_then(|d| spatial.cast_ray(ct.translation, d, 220.0, true, &filter))
        .map_or(ct.translation + cam_fwd * 120.0, |h| {
            ct.translation + cam_fwd * h.distance
        });
    // Origen: boca del tubo, aproximada desde el cuerpo del jugador.
    let right = cam_fwd.cross(Vec3::Y).normalize_or_zero();
    let origin = pt.translation
        + Vec3::Y * 1.45
        + right * 0.38
        + cam_fwd.with_y(0.0).normalize_or_zero() * 0.8;
    let dir = (aim_point - origin).normalize_or_zero();
    commands.spawn((
        Name::new("proyectil de prueba"),
        Projectile {
            vel: dir * PROJECTILE_SPEED,
            trail_in: 0.0,
            age: 0.0,
        },
        Mesh3d(meshes.add(Sphere::new(0.16))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.35, 0.1),
            emissive: LinearRgba::rgb(3.0, 1.2, 0.3),
            ..default()
        })),
        Transform::from_translation(origin),
        Visibility::default(),
    ));
    notice.write(Notice("Fuego".into()));
}

#[allow(clippy::too_many_arguments)]
fn step_projectiles(
    time: Res<Time>,
    spatial: SpatialQuery,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    player: Query<Entity, With<PlayerCharacter>>,
    mut projectiles: Query<(Entity, &mut Projectile, &mut Transform)>,
    mut explosions: MessageWriter<Explosion>,
) {
    let dt = time.delta_secs();
    for (e, mut p, mut t) in &mut projectiles {
        p.age += dt;
        p.vel.y -= 3.0 * dt; // caída leve: es un cohete, no una bala
        let from = t.translation;
        let step = p.vel * dt;
        let dist = step.length();
        let mut hit: Option<Vec3> = None;
        if dist > 1e-5
            && let Ok(dir) = Dir3::new(step / dist)
        {
            let filter = match player.single() {
                Ok(pe) => SpatialQueryFilter::from_excluded_entities([pe, e]),
                Err(_) => SpatialQueryFilter::from_excluded_entities([e]),
            };
            if let Some(h) = spatial.cast_ray(from, dir, dist, true, &filter) {
                hit = Some(from + (step / dist) * h.distance);
            }
        }
        let next = from + step;
        if hit.is_none() && next.y <= 0.16 {
            hit = Some(next.with_y(0.16));
        }
        if let Some(pos) = hit {
            commands.entity(e).despawn();
            explosions.write(Explosion {
                pos,
                radius_m: BLAST_RADIUS_M,
            });
            spawn_blast_fx(&mut commands, &mut meshes, &mut materials, pos);
            continue;
        }
        if p.age > 8.0 {
            commands.entity(e).despawn();
            continue;
        }
        t.translation = next;
        // Estela simple: esferitas que se apagan.
        p.trail_in -= dt;
        if p.trail_in <= 0.0 {
            p.trail_in = 0.035;
            commands.spawn((
                TrailPuff { age: 0.0 },
                Mesh3d(meshes.add(Sphere::new(0.05))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgba(0.95, 0.8, 0.6, 0.35),
                    emissive: LinearRgba::rgb(1.6, 0.9, 0.4),
                    alpha_mode: AlphaMode::Blend,
                    ..default()
                })),
                Transform::from_translation(from),
                Visibility::default(),
            ));
        }
    }
}

fn spawn_blast_fx(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    pos: Vec3,
) {
    commands.spawn((
        BlastFx { age: 0.0 },
        Mesh3d(meshes.add(Sphere::new(1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.55, 0.15, 0.75),
            emissive: LinearRgba::rgb(5.0, 2.2, 0.6),
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        Transform::from_translation(pos).with_scale(Vec3::splat(0.4)),
        Visibility::default(),
    ));
    commands.spawn((
        BlastFx { age: 0.0 },
        PointLight {
            color: Color::srgb(1.0, 0.6, 0.25),
            intensity: 900_000.0,
            range: 30.0,
            ..default()
        },
        Transform::from_translation(pos + Vec3::Y * 0.5),
    ));
}

fn step_fx(
    time: Res<Time>,
    mut commands: Commands,
    mut puffs: Query<(Entity, &mut TrailPuff, &mut Transform), Without<BlastFx>>,
    mut blasts: Query<(
        Entity,
        &mut BlastFx,
        &mut Transform,
        Option<&mut PointLight>,
    )>,
) {
    let dt = time.delta_secs();
    for (e, mut p, mut t) in &mut puffs {
        p.age += dt;
        t.scale = Vec3::splat(1.0 + p.age * 1.2);
        if p.age > 0.45 {
            commands.entity(e).despawn();
        }
    }
    for (e, mut b, mut t, light) in &mut blasts {
        b.age += dt;
        if let Some(mut l) = light {
            l.intensity = (900_000.0 * (1.0 - b.age / 0.5)).max(0.0);
        } else {
            let s = 0.4 + (BLAST_RADIUS_M - 0.4) * (b.age / 0.35).min(1.0);
            t.scale = Vec3::splat(s);
        }
        if b.age > 0.5 {
            commands.entity(e).despawn();
        }
    }
}
