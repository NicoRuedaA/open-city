//! Ayudas del conductor: cámara lenta (C), nitro (Mayús) y salida perfecta.
//! La física está en `city_physics::vehicle`; aquí van el reloj del juego, las
//! barras de carga y las llamas del escape.

use crate::player::{Driving, Notice};
use bevy::prelude::*;
use bevy::time::{Fixed, Real, Virtual};
use city_physics::vehicle::{handling::LAUNCH_REVS, Vehicle, VehicleSpec};
use city_render::destruction::Puff;

/// Velocidad del reloj en cámara lenta y lo que dura una carga (s de reloj real).
const SLOW_RATE: f32 = 0.35;
const SLOW_S: f32 = 5.0;
/// Recarga: entera en 2 s de derrape a tope o en 25 s yendo rápido.
const SLOW_DRIFT_S: f32 = 2.0;
const SLOW_CRUISE_S: f32 = 25.0;
/// Propio: 100 km/h y no 161, porque en este mapa apenas se llega.
const SLOW_CRUISE_MS: f32 = 100.0 / 3.6;

/// Cámara lenta: carga [0, 1], si está en marcha y ritmo actual del reloj.
#[derive(Resource)]
pub struct SlowMotion {
    pub charge: f32,
    pub active: bool,
    pub rate: f32,
    /// Paso normal de la física, para volver a él.
    step_s: Option<f64>,
}

impl Default for SlowMotion {
    fn default() -> Self {
        Self { charge: 1.0, active: false, rate: 1.0, step_s: None }
    }
}

pub struct BoostPlugin;

impl Plugin for BoostPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SlowMotion>()
            .add_systems(Startup, spawn_gauges)
            .add_systems(Update, ((slow_motion, flames, announce).run_if(crate::hud::not_paused), show_gauges).chain());
    }
}

/// Captura automática (`OC_DRIVE_DEMO`): enseña la cámara lenta en el derrape.
fn demo_wants(t: f32) -> bool {
    std::env::var_os("OC_DRIVE_DEMO").is_some() && (9.0..9.7).contains(&t)
}

fn slow_motion(
    real: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    driving: Res<Driving>,
    cars: Query<&Vehicle>,
    mut slow: ResMut<SlowMotion>,
    mut clock: ResMut<Time<Virtual>>,
    mut fixed: ResMut<Time<Fixed>>,
) {
    let dt = real.delta_secs().min(0.1);
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let want = car.is_some() && (keys.pressed(KeyCode::KeyC) || demo_wants(clock.elapsed_secs()));
    // Para empezar pide algo de carga: sin ella parpadearía al agotarse.
    slow.active = want && slow.charge > if slow.active { 0.0 } else { 0.1 };
    if slow.active {
        slow.charge = (slow.charge - dt / SLOW_S).max(0.0);
    } else if let Some(v) = car {
        let cruise = if v.speed_ms > SLOW_CRUISE_MS { 1.0 / SLOW_CRUISE_S } else { 0.0 };
        slow.charge = (slow.charge + (cruise + v.show / SLOW_DRIFT_S) * dt).min(1.0);
    }
    let goal = if slow.active { SLOW_RATE } else { 1.0 };
    if slow.rate == goal {
        return;
    }
    let next = slow.rate + (goal - slow.rate) * (1.0 - (-dt * 12.0).exp());
    slow.rate = if (next - goal).abs() < 0.01 { goal } else { next };
    clock.set_relative_speed(slow.rate);
    // Pasos de física más cortos y no más espaciados: si no, iría a tirones.
    let step = *slow.step_s.get_or_insert(fixed.timestep().as_secs_f64());
    fixed.set_timestep_seconds(step * slow.rate as f64);
}

/// Llamas del escape con el nitro.
fn flames(time: Res<Time>, mut wait: Local<f32>, mut commands: Commands, cars: Query<(&Transform, &avian3d::prelude::LinearVelocity, &Vehicle, &VehicleSpec)>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.02;
    for (t, vel, _, spec) in cars.iter().filter(|c| c.2.nitro_on) {
        for x in [-0.5, 0.5] {
            let at = t.transform_point(Vec3::new(x, 0.32 - spec.rest_y_m, 2.15));
            let mut flame = Puff::new(vel.0 * 0.92 + t.rotation * Vec3::Z * 3.0, 0.16, 0.5, 0.16, [1.0, 0.55, 0.2], 0.9);
            flame.additive = true;
            flame.seed = (time.elapsed_secs() * 1571.0) as u32 ^ (x > 0.0) as u32;
            commands.spawn((flame, Transform::from_translation(at), Visibility::default()));
        }
    }
}

fn announce(driving: Res<Driving>, cars: Query<&Vehicle>, mut on: Local<bool>, mut notice: MessageWriter<Notice>) {
    let launch = driving.0.and_then(|e| cars.get(e).ok()).map_or(0.0, |v| v.launch);
    if launch > 0.0 && !*on {
        notice.write(Notice(if launch > 0.8 { "¡Salida perfecta!" } else { "Buena salida" }.into()));
    }
    *on = launch > 0.0;
}

// ------------------------------------------------------------------ barras

#[derive(Component)]
struct Gauges;

/// Relleno y nombre de cada barra.
#[derive(Component, Clone, Copy, PartialEq)]
enum Gauge {
    Revs,
    Nitro,
    Slow,
}

/// Fila de una barra: la del nitro se quita en lo que no lo lleva.
#[derive(Component)]
struct GaugeRow(Gauge);

fn spawn_gauges(mut commands: Commands) {
    if std::env::var_os("OC_HIDE_HUD").is_some() {
        return;
    }
    let root = Node {
        position_type: PositionType::Absolute,
        right: Val::Px(16.0),
        bottom: Val::Px(98.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(5.0),
        padding: UiRect::all(Val::Px(9.0)),
        border_radius: BorderRadius::all(Val::Px(7.0)),
        ..default()
    };
    commands.spawn((Gauges, root, BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.72)), ZIndex(20), Visibility::Hidden)).with_children(|p| {
        for (gauge, name) in [(Gauge::Revs, "Motor"), (Gauge::Nitro, "Nitro (Mayús)"), (Gauge::Slow, "Cámara lenta (C)")] {
            p.spawn((GaugeRow(gauge), Node { align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, column_gap: Val::Px(9.0), ..default() }))
                .with_children(|row| {
                    row.spawn((
                        Text::new(name),
                        TextFont { font_size: bevy::text::FontSize::Px(14.0), ..default() },
                        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.85)),
                    ));
                    let track = Node { width: Val::Px(170.0), height: Val::Px(9.0), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() };
                    row.spawn((track, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)))).with_children(|bar| {
                        let fill = Node { width: Val::Percent(0.0), height: Val::Percent(100.0), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() };
                        bar.spawn((gauge, fill, BackgroundColor(Color::WHITE)));
                    });
                });
        }
    });
}

fn show_gauges(
    driving: Res<Driving>,
    slow: Res<SlowMotion>,
    cars: Query<(&Vehicle, &VehicleSpec)>,
    mut root: Query<&mut Visibility, With<Gauges>>,
    mut rows: Query<(&GaugeRow, &mut Node), Without<Gauge>>,
    mut fills: Query<(&Gauge, &mut Node, &mut BackgroundColor)>,
) {
    let Ok(mut vis) = root.single_mut() else { return };
    let car = driving.0.and_then(|e| cars.get(e).ok());
    vis.set_if_neq(if car.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    let Some((v, spec)) = car else { return };
    for (row, mut node) in &mut rows {
        let display = if row.0 == Gauge::Nitro && spec.nitro.1 <= 0.0 { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
    for (gauge, mut node, mut color) in &mut fills {
        let (value, tint) = match gauge {
            // Verde: el momento de soltar el freno de mano en la salida.
            Gauge::Revs if v.revving && LAUNCH_REVS.contains(&v.rpm) => (v.rpm, Color::srgb(0.25, 0.9, 0.35)),
            Gauge::Revs if v.rpm > LAUNCH_REVS.end => (v.rpm, Color::srgb(0.95, 0.3, 0.2)),
            Gauge::Revs => (v.rpm, Color::srgb(0.93, 0.93, 0.9)),
            Gauge::Nitro => (v.nitro, Color::srgb(0.3, 0.6, 1.0)),
            Gauge::Slow => (slow.charge, Color::srgb(0.95, 0.75, 0.25)),
        };
        // En saltos de medio punto: rehacer la interfaz cada fotograma cuesta.
        let width = Val::Percent((value * 200.0).round() / 2.0);
        if node.width != width {
            node.width = width;
        }
        color.set_if_neq(BackgroundColor(tint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// La cámara lenta frena el reloj, se agota y devuelve el paso de la física.
    #[test]
    fn slow_motion_drains_and_restores_the_clock() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<SlowMotion>()
            .add_systems(Update, slow_motion);
        let car = app.world_mut().spawn(Vehicle::default()).id();
        app.insert_resource(Driving(Some(car)));
        app.update();
        let step = app.world().resource::<Time<Fixed>>().timestep();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyC);
        (0..60).for_each(|_| app.update());
        assert!((app.world().resource::<Time<Virtual>>().relative_speed() - SLOW_RATE).abs() < 0.01);
        assert!(app.world().resource::<Time<Fixed>>().timestep() < step / 2);
        app.world_mut().get_mut::<Vehicle>(car).unwrap().show = 0.0;
        (0..400).for_each(|_| app.update());
        assert!(!app.world().resource::<SlowMotion>().active, "se agota");
        assert_eq!(app.world().resource::<Time<Virtual>>().relative_speed(), 1.0);
        let back = app.world().resource::<Time<Fixed>>().timestep();
        assert!(back.abs_diff(step) < Duration::from_micros(1), "{back:?}");
        app.world_mut().get_mut::<Vehicle>(car).unwrap().show = 1.0;
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release_all();
        (0..130).for_each(|_| app.update());
        assert!(app.world().resource::<SlowMotion>().charge > 0.95, "2 s de derrape la llenan");
    }
}
