//! Prueba de destrucción (Nico, 2026-12-19): apuntar y disparar en tercera
//! persona con un lanzamisiles provisional —cilindro en el hombro y esfera
//! de munición— para probar la destrucción estructural existente.
//!
//! Controles a pie: clic derecho mantenido (o tecla R) apuntar con mira,
//! clic izquierdo disparar. La explosión emite [`Explosion`]; `city_app`
//! la convierte en daño a nodos estructurales (`WorldDelta`), con colapso
//! por DAG, escombros, NavMesh regenerada y testigos como ya estaba previsto.
//!
//! FX de la explosión (Nico, 2026-12-20): fogonazo breve, fuego y humo que
//! se disipan en ~2 s, onda de polvo por el suelo, chispas y marca de
//! quemado. Nada de esfera naranja gigante tapando la escena.
//!
//! Depuración declarada: `OC_WEAPON_DEMO=1` apunta a una fachada fija de la
//! plaza, dispara una sola vez a los 5 s y registra el coste de fotograma
//! de la explosión/colapso (con `OC_NO_VSYNC=1` sale al terminar de medir).
//! Sirve para las capturas de secuencia con `OC_SCREENSHOT`/`OC_SHOT_FRAME`.

use crate::player::{CameraMode, Driving, MainCamera, Notice, PlayerVisualRoot};
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use city_physics::character::PlayerCharacter;
use city_render::destruction::{Puff, Scorch};

/// Fachada objetivo de la demo de capturas (frente oeste de la plaza, desde
/// el arranque del jugador). Solo se usa con `OC_WEAPON_DEMO`.
const DEMO_TARGET: Vec3 = Vec3::new(364.3, 2.3, 237.5);

fn demo_enabled() -> bool {
    std::env::var_os("OC_WEAPON_DEMO").is_some()
}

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
struct BlastLight {
    age: f32,
}

/// Chispa incandescente con balística simple.
#[derive(Component)]
struct Spark {
    vel: Vec3,
    age: f32,
}

/// RNG determinista pequeño para el FX (misma explosión, mismo aspecto).
struct FxRng(u32);
impl FxRng {
    fn f32(&mut self) -> f32 {
        let mut x = if self.0 == 0 { 0x9e37_79b9 } else { self.0 };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / (1 << 24) as f32
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
    fn dir(&mut self) -> Vec3 {
        Vec3::new(
            self.range(-1.0, 1.0),
            self.range(-0.35, 1.0),
            self.range(-1.0, 1.0),
        )
        .normalize_or_zero()
    }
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
                    demo_stats,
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
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<CameraMode>,
    driving: Res<Driving>,
    mut aiming: ResMut<Aiming>,
    mut crosshair: Query<&mut Visibility, With<Crosshair>>,
    mut cam: Query<&mut MainCamera>,
    mut launcher: Query<&mut Transform, With<Launcher>>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Launcher>)>,
) {
    let demo = demo_enabled() && time.elapsed_secs() >= 4.0;
    aiming.0 = demo
        || (*mode == CameraMode::ThirdPerson
            && driving.0.is_none()
            && (mouse.pressed(MouseButton::Right) || keys.pressed(KeyCode::KeyR)));
    if let Ok(mut v) = crosshair.single_mut() {
        *v = if aiming.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    // Depuración/capturas: la demo apunta a la fachada objetivo, siempre igual.
    if demo && let (Ok(mut c), Ok(pt)) = (cam.single_mut(), player.single()) {
        let dir = DEMO_TARGET - (pt.translation + Vec3::Y * 1.6);
        c.yaw = (-dir.x).atan2(-dir.z);
        c.pitch = dir.y.atan2(dir.x.hypot(dir.z));
    }
    // El tubo sigue la inclinación de la mira.
    if let (Ok(c), Ok(mut t)) = (cam.single(), launcher.single_mut()) {
        t.rotation = Quat::from_rotation_x(-c.pitch);
    }
}

#[allow(clippy::too_many_arguments)]
fn fire(
    mut demo_fired: Local<bool>,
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
    *cooldown = (*cooldown - time.delta_secs()).max(0.0);
    let demo_fire = demo_enabled() && !*demo_fired && time.elapsed_secs() >= 5.0;
    if demo_fire {
        *demo_fired = true;
    }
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
    let aim_point = if demo_enabled() {
        DEMO_TARGET
    } else {
        Dir3::new(cam_fwd)
            .ok()
            .and_then(|d| spatial.cast_ray(ct.translation, d, 220.0, true, &filter))
            .map_or(ct.translation + cam_fwd * 120.0, |h| {
                ct.translation + cam_fwd * h.distance
            })
    };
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
            spawn_blast_fx(&mut commands, &mut meshes, &mut materials, pos, p.vel);
            // Marca de quemado en el suelo, hacia el tirador desde el impacto
            // (sobre la fachada quedaría flotando si el paño colapsa).
            let back = (-p.vel).with_y(0.0).normalize_or_zero();
            let scorch_xz = pos + back * 1.3;
            let ground_y = Dir3::new(Vec3::NEG_Y)
                .ok()
                .and_then(|d| {
                    spatial.cast_ray(
                        Vec3::new(scorch_xz.x, pos.y + 6.0, scorch_xz.z),
                        d,
                        40.0,
                        true,
                        &SpatialQueryFilter::from_excluded_entities([e]),
                    )
                })
                .map_or(0.0, |h| pos.y + 6.0 - h.distance);
            // Solo si el rayo llega al suelo de verdad: sobre un balcón
            // o escombro quedaba una mancha flotando a media altura.
            if ground_y < 0.6 {
                commands.spawn((
                    Name::new("quemado en el suelo"),
                    Scorch { radius_m: 0.95, seed: ((pos.x * 13.0) as i32).unsigned_abs() ^ ((pos.z * 7.0) as i32).unsigned_abs(), strength: 0.42, color: [0.07, 0.06, 0.05] },
                    Transform::from_xyz(scorch_xz.x, ground_y + 0.03, scorch_xz.z)
                        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                    Visibility::default(),
                ));
            }
            continue;
        }
        if p.age > 8.0 {
            commands.entity(e).despawn();
            continue;
        }
        t.translation = next;
        // Estela de humo blando que se disipa.
        p.trail_in -= dt;
        if p.trail_in <= 0.0 {
            p.trail_in = 0.03;
            let mut puff = Puff::new(
                Vec3::Y * 0.5,
                0.34,
                0.85,
                0.55,
                [0.82, 0.76, 0.68],
                0.30,
            );
            puff.drag = 2.2;
            commands.spawn((puff, Transform::from_translation(from), Visibility::default()));
        }
    }
}

/// Explosión creíble y breve: fogonazo, fuego, humo que sube y se disipa,
/// onda de polvo por el suelo y chispas. Todo con techo de partículas
/// (`city_render::destruction::MAX_PUFFS` lo vigila el polvo de escombros;
/// aquí son ~40 partículas por explosión).
fn spawn_blast_fx(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    pos: Vec3,
    incoming_vel: Vec3,
) {
    let mut rng = FxRng(0xb00b_1e5 ^ (pos.x * 10.0) as u32 ^ ((pos.z * 10.0) as u32) << 8);
    let back = (-incoming_vel).with_y(0.0).normalize_or_zero();
    // Fogonazo: grande pero brevísimo (0,16 s), no una esfera-sol.
    let mut flash = Puff::new(Vec3::ZERO, 1.7, 2.6, 0.16, [1.0, 0.66, 0.30], 0.85);
    flash.drag = 6.0;
    commands.spawn((flash, Transform::from_translation(pos), Visibility::default()));
    let mut core = Puff::new(Vec3::ZERO, 0.9, 1.4, 0.11, [1.0, 0.92, 0.72], 0.95);
    core.drag = 6.0;
    commands.spawn((core, Transform::from_translation(pos), Visibility::default()));
    // Fuego: bocanadas naranjas que salen hacia el tirador y se apagan.
    for _ in 0..9 {
        let vel = (rng.dir() * 0.8 + back * 0.7 + Vec3::Y * 0.35).normalize_or_zero()
            * rng.range(2.5, 5.5);
        let mut puff = Puff::new(
            vel,
            rng.range(0.8, 1.3),
            rng.range(1.4, 2.2),
            rng.range(0.32, 0.5),
            [0.98, rng.range(0.42, 0.58), 0.16],
            0.62,
        );
        puff.drag = 3.2;
        puff.rise = 1.2;
        commands.spawn((
            puff,
            Transform::from_translation(pos + rng.dir() * 0.3),
            Visibility::default(),
        ));
    }
    // Humo (v7): gris claro de polvo de obra, no nubes negras; sube,
    // crece y se disipa en ~1,5 s sin dejar mancha (Nico, 2026-12-20).
    for _ in 0..7 {
        let vel = rng.dir() * rng.range(0.6, 1.6) + Vec3::Y * rng.range(0.8, 1.5);
        let grey = rng.range(0.52, 0.66);
        let mut puff = Puff::new(
            vel,
            rng.range(1.0, 1.6),
            rng.range(3.0, 4.2),
            rng.range(1.1, 1.6),
            [grey, grey * 0.97, grey * 0.93],
            0.22,
        );
        puff.drag = 1.0;
        puff.rise = 0.4;
        commands.spawn((
            puff,
            Transform::from_translation(pos + Vec3::Y * rng.range(0.0, 0.7)),
            Visibility::default(),
        ));
    }
    // Onda de polvo por el suelo, alejándose del punto de impacto.
    for i in 0..14 {
        let a = i as f32 / 14.0 * std::f32::consts::TAU + rng.range(-0.15, 0.15);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let (mut puff, tf) = Puff::dust(
            Vec3::new(pos.x, 0.45, pos.z) + dir * 0.8,
            dir * rng.range(2.6, 4.6) + Vec3::Y * 0.3,
            rng.range(1.4, 2.1),
            [0.78, 0.70, 0.60],
        );
        puff.life = rng.range(1.3, 1.9);
        puff.alpha = 0.36;
        commands.spawn((puff, tf, Visibility::default()));
    }
    // Chispas y cascotes incandescentes.
    let spark_mesh = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let spark_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.55, 0.18),
        emissive: LinearRgba::rgb(4.0, 1.6, 0.35),
        ..default()
    });
    for _ in 0..22 {
        let vel = (rng.dir() + back * 0.8).normalize_or_zero() * rng.range(4.0, 10.0)
            + Vec3::Y * rng.range(1.0, 3.5);
        let s = rng.range(0.035, 0.10);
        commands.spawn((
            Spark { vel, age: 0.0 },
            Mesh3d(spark_mesh.clone()),
            MeshMaterial3d(spark_mat.clone()),
            Transform::from_translation(pos).with_scale(Vec3::splat(s)),
            Visibility::default(),
        ));
    }
    commands.spawn((
        BlastLight { age: 0.0 },
        PointLight {
            color: Color::srgb(1.0, 0.62, 0.28),
            intensity: 650_000.0,
            range: 28.0,
            ..default()
        },
        Transform::from_translation(pos + Vec3::Y * 0.5),
    ));
}

fn step_fx(
    time: Res<Time>,
    mut commands: Commands,
    mut sparks: Query<(Entity, &mut Spark, &mut Transform), Without<BlastLight>>,
    mut lights: Query<(Entity, &mut BlastLight, &mut PointLight)>,
) {
    let dt = time.delta_secs();
    for (e, mut spark, mut t) in &mut sparks {
        spark.age += dt;
        spark.vel.y -= 9.8 * dt;
        t.translation += spark.vel * dt;
        if t.translation.y < 0.05 {
            t.translation.y = 0.05;
            spark.vel.y *= -0.35;
            spark.vel.x *= 0.7;
            spark.vel.z *= 0.7;
        }
        if spark.age > 0.85 {
            commands.entity(e).despawn();
        }
    }
    for (e, mut light, mut point) in &mut lights {
        light.age += dt;
        point.intensity = (650_000.0 * (1.0 - light.age / 0.42)).max(0.0);
        if light.age > 0.42 {
            commands.entity(e).despawn();
        }
    }
}

/// Medición de la demo (`OC_WEAPON_DEMO`): coste de fotograma durante la
/// explosión y el colapso (5–11 s), con recuento de escombros/partículas.
/// Con `OC_NO_VSYNC=1` cierra al terminar: es la vía de bench declarada.
#[allow(clippy::too_many_arguments)]
fn demo_stats(
    time: Res<Time>,
    mut samples: Local<Vec<f32>>,
    mut done: Local<bool>,
    debris: Query<(), With<city_stream::Debris>>,
    puffs: Query<(), With<Puff>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !demo_enabled() || *done {
        return;
    }
    let t = time.elapsed_secs();
    if (5.0..11.0).contains(&t) {
        samples.push(time.delta_secs() * 1000.0);
    }
    if t >= 11.0 && !samples.is_empty() {
        *done = true;
        let mut sorted = samples.clone();
        sorted.sort_by(f32::total_cmp);
        let mean = sorted.iter().sum::<f32>() / sorted.len() as f32;
        let p99 = sorted[((sorted.len() as f32 * 0.99).ceil() as usize).clamp(1, sorted.len()) - 1];
        info!(
            "demo destrucción: {} fotogramas, media {:.2} ms, p99 {:.2} ms, máx {:.2} ms, {} escombros, {} partículas",
            sorted.len(),
            mean,
            p99,
            sorted.last().copied().unwrap_or(0.0),
            debris.iter().count(),
            puffs.iter().count()
        );
        if std::env::var_os("OC_NO_VSYNC").is_some() {
            exit.write(AppExit::Success);
        }
    }
}
