//! Ayudas del conductor: cámara lenta (C), nitro (Mayús), salida perfecta y
//! cambio de conducción (G; `OC_CONDUCCION=clasica` arranca con la clásica).
//! La física está en `city_physics::vehicle`; aquí van el reloj del juego, las
//! barras de carga y los bordes borrosos. Las llamas y las estelas, en `car_effects::nitro`.

use crate::player::{Driving, MainCamera, Notice};
use bevy::prelude::*;
use bevy::time::{Fixed, Real, Virtual};
use city_physics::vehicle::{handling::{HandlingStyle, LAUNCH_REVS}, Vehicle, VehicleSpec};
use city_render::speed_blur::SpeedBlur;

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
        app.add_plugins(car_effects::nitro::NitroPlugin)
            .init_resource::<SlowMotion>()
            .init_resource::<HandlingStyle>()
            .add_systems(Startup, (spawn_gauges, starting_style))
            .add_systems(Update, ((switch_style, slow_motion, announce).run_if(crate::game::not_paused), show_gauges).chain())
            // Con el coche y la cámara ya en su sitio de este fotograma.
            .add_systems(PostUpdate, edge_blur.before(TransformSystems::Propagate));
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
    let demo = demo_wants(clock.elapsed_secs());
    // Cada vez pide pulsar C de nuevo: con la tecla aún pulsada, derrapar la
    // rellenaba y se volvía a encender sola.
    slow.active = car.is_some()
        && if slow.active {
            slow.charge > 0.0 && (keys.pressed(KeyCode::KeyC) || demo)
        } else {
            slow.charge > 0.1 && (keys.just_pressed(KeyCode::KeyC) || demo)
        };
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

fn starting_style(mut style: ResMut<HandlingStyle>) {
    if std::env::var("OC_CONDUCCION").is_ok_and(|v| v == "clasica") {
        *style = HandlingStyle::Classic;
    }
}

/// G, al volante: alterna la conducción con ayudas de ciudad y la clásica.
fn switch_style(keys: Res<ButtonInput<KeyCode>>, driving: Res<Driving>, mut style: ResMut<HandlingStyle>, mut notice: MessageWriter<Notice>) {
    if driving.0.is_none() || !keys.just_pressed(KeyCode::KeyG) {
        return;
    }
    let (next, what) = match *style {
        HandlingStyle::City => (HandlingStyle::Classic, "clásica: giran solo las ruedas y el gas mantiene el derrape"),
        HandlingStyle::Classic => (HandlingStyle::City, "de ciudad: ayuda en las esquinas y agarra al dar gas"),
    };
    *style = next;
    notice.write(Notice(format!("Conducción {what} (G)")));
}

// ---------------------------------------------------------------- desenfoque

/// Fuerza del desenfoque: nada en ciudad tranquila, suave a partir de 80 km/h
/// y claro con el nitro.
fn blur_for(speed_ms: f32, nitro: bool) -> f32 {
    let fast = ((speed_ms - 22.0) / 38.0).clamp(0.0, 1.0) * 0.6;
    fast + if nitro { 0.4 } else { 0.0 }
}

fn edge_blur(time: Res<Time>, mut commands: Commands, driving: Res<Driving>, cars: Query<&Vehicle>, mut cam: Query<(Entity, Option<&mut SpeedBlur>), With<MainCamera>>, mut now: Local<f32>) {
    let goal = driving.0.and_then(|e| cars.get(e).ok()).map_or(0.0, |v| blur_for(v.speed_ms.hypot(v.slip_ms), v.nitro_on));
    *now += (goal - *now) * (1.0 - (-time.delta_secs() * 5.0).exp());
    let Ok((e, blur)) = cam.single_mut() else { return };
    match blur {
        Some(_) if *now < 0.01 => {
            commands.entity(e).remove::<SpeedBlur>();
        }
        Some(mut b) => b.params.x = *now,
        None if *now >= 0.01 => {
            commands.entity(e).insert(SpeedBlur { params: Vec4::new(*now, 0.0, 0.0, 0.0) });
        }
        None => {}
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

/// Barra única bajo el coche, lo único que se ve en cámara lenta.
#[derive(Component)]
struct SlowBar;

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
    spawn_slow_bar(&mut commands);
    let root = Node {
        position_type: PositionType::Absolute,
        right: Val::Px(34.0),
        bottom: Val::Px(178.0),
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

fn spawn_slow_bar(commands: &mut Commands) {
    let root = Node {
        position_type: PositionType::Absolute,
        left: Val::Percent(50.0),
        bottom: Val::Percent(14.0),
        width: Val::Px(260.0),
        height: Val::Px(7.0),
        margin: UiRect::left(Val::Px(-130.0)),
        border_radius: BorderRadius::all(Val::Px(4.0)),
        ..default()
    };
    commands.spawn((SlowBar, root, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)), ZIndex(20), Visibility::Hidden)).with_children(|bar| {
        let fill = Node { width: Val::Percent(100.0), height: Val::Percent(100.0), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() };
        bar.spawn((Gauge::Slow, fill, BackgroundColor(Color::WHITE)));
    });
}

fn show_gauges(
    driving: Res<Driving>,
    slow: Res<SlowMotion>,
    cars: Query<(&Vehicle, &VehicleSpec)>,
    mut root: Query<&mut Visibility, With<Gauges>>,
    mut single: Query<&mut Visibility, (With<SlowBar>, Without<Gauges>)>,
    mut rows: Query<(&GaugeRow, &mut Node), Without<Gauge>>,
    mut fills: Query<(&Gauge, &mut Node, &mut BackgroundColor)>,
) {
    let Ok(mut vis) = root.single_mut() else { return };
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    vis.set_if_neq(show(car.is_some() && !slow.active));
    if let Ok(mut bar) = single.single_mut() {
        bar.set_if_neq(show(car.is_some() && slow.active));
    }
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

    #[test]
    fn blur_waits_for_speed() {
        assert_eq!(blur_for(15.0, false), 0.0, "a 54 km/h se ve nítido");
        assert!(blur_for(20.0, true) > 0.3 && blur_for(60.0, true) <= 1.0);
    }

    /// G alterna la conducción, pero solo al volante.
    #[test]
    fn g_switches_the_handling_only_while_driving() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>().init_resource::<HandlingStyle>().add_message::<Notice>().add_systems(Update, switch_style);
        let mut press = |car: Option<Entity>| {
            app.insert_resource(Driving(car));
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.release_all();
            keys.clear();
            keys.press(KeyCode::KeyG);
            app.update();
            *app.world().resource::<HandlingStyle>()
        };
        assert_eq!(press(None), HandlingStyle::City, "a pie no hace nada");
        assert_eq!(press(Some(Entity::PLACEHOLDER)), HandlingStyle::Classic);
        assert_eq!(press(Some(Entity::PLACEHOLDER)), HandlingStyle::City);
    }

    /// La cámara lenta frena el reloj, se agota y devuelve el paso de la física.
    #[test]
    fn slow_motion_drains_and_restores_the_clock() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)))
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<SlowMotion>()
            // Como el juego: «recién pulsada» dura un fotograma.
            .add_systems(Last, |mut keys: ResMut<ButtonInput<KeyCode>>| keys.clear())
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
        for _ in 0..130 {
            app.update();
            assert!(!app.world().resource::<SlowMotion>().active, "derrapar con la C aún pulsada no la vuelve a encender");
        }
        app.world_mut().resource_mut::<SlowMotion>().charge = 0.0;
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release_all();
        (0..130).for_each(|_| app.update());
        assert!(app.world().resource::<SlowMotion>().charge > 0.95, "2 s de derrape la llenan");
    }
}
