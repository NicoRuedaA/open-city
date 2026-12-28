//! Teclado y mando. Los mismos que en el juego: W/S, A/D, Espacio, Mayús, C, G, M y +/−.

use crate::camera::{Mode, Rig};
use crate::car::{Current, Notice, Order, TestCar};
use crate::effects::Loudness;
use crate::meter::Trial;
use crate::panel::Screen;
use crate::vehicle::{handling::HandlingStyle, VehicleIntent};
use bevy::prelude::*;

/// Quien manda en vez del teclado: un ensayo o un guion.
#[derive(Resource, Default)]
pub struct Autopilot(pub Option<VehicleIntent>);

/// Paso del tiempo elegido en el panel.
#[derive(Resource)]
pub struct Clock {
    pub rate: f32,
    pub paused: bool,
    /// Avanzar solo un paso estando en pausa.
    pub step: bool,
    pub slow: bool,
}

impl Default for Clock {
    fn default() -> Self {
        Self { rate: 1.0, paused: false, step: false, slow: false }
    }
}

/// Cámara lenta del juego.
const SLOW_RATE: f32 = 0.35;

pub struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Autopilot>().init_resource::<Clock>().add_systems(PreUpdate, (shortcuts, drive, run_clock).chain().in_set(Hands).after(bevy::input::InputSystems));
    }
}

/// Lo que lee el teclado; un guion va antes.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Hands;

fn shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut screen: ResMut<Screen>,
    mut rig: ResMut<Rig>,
    mut clock: ResMut<Clock>,
    mut style: ResMut<HandlingStyle>,
    mut trial: ResMut<Trial>,
    mut loudness: ResMut<Loudness>,
    mut orders: MessageWriter<Order>,
    mut notice: MessageWriter<Notice>,
) {
    let pad = |b: GamepadButton| pads.iter().any(|p| p.just_pressed(b));
    if screen.typing {
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    if ctrl {
        if keys.just_pressed(KeyCode::KeyS) {
            orders.write(Order::Save);
        }
        return;
    }
    if keys.just_pressed(KeyCode::F1) {
        screen.hidden = !screen.hidden;
    }
    if keys.just_pressed(KeyCode::KeyV) || pad(GamepadButton::Select) {
        let next = rig.mode.next();
        rig.switch(next);
        notice.write(Notice(format!("Cámara: {}", Mode::ALL.iter().find(|m| m.0 == next).map_or("", |m| m.2))));
    }
    for (key, n) in [(KeyCode::PageDown, 1), (KeyCode::PageUp, -1)] {
        if keys.just_pressed(key) {
            orders.write(Order::Step(n));
        }
    }
    for (b, n) in [(GamepadButton::DPadRight, 1), (GamepadButton::DPadLeft, -1)] {
        if pad(b) {
            orders.write(Order::Step(n));
        }
    }
    if keys.just_pressed(KeyCode::KeyR) || pad(GamepadButton::North) {
        orders.write(Order::Upright);
    }
    if keys.just_pressed(KeyCode::Home) || pad(GamepadButton::Start) {
        orders.write(Order::Go(Vec3::ZERO, 0.0));
        orders.write(Order::Repair);
        orders.write(Order::Tidy);
    }
    if keys.just_pressed(KeyCode::KeyG) {
        *style = if *style == HandlingStyle::City { HandlingStyle::Classic } else { HandlingStyle::City };
        notice.write(Notice(format!("Conducción: {}", style_name(*style))));
    }
    if keys.just_pressed(KeyCode::KeyM) {
        loudness.muted = !loudness.muted;
        notice.write(Notice(if loudness.muted { "Sonido: silenciado (M)" } else { "Sonido: activado (M)" }.into()));
    }
    for (pair, step) in [([KeyCode::Equal, KeyCode::NumpadAdd], 0.1), ([KeyCode::Minus, KeyCode::NumpadSubtract], -0.1)] {
        if keys.any_just_pressed(pair) {
            *loudness = Loudness { level: (loudness.level + step).clamp(0.0, 1.0), muted: false };
            notice.write(Notice(format!("Volumen: {:.0} %", loudness.level * 100.0)));
        }
    }
    if keys.just_pressed(KeyCode::KeyP) {
        clock.paused = !clock.paused;
    }
    if keys.just_pressed(KeyCode::Period) && clock.paused {
        clock.step = true;
    }
    if keys.just_pressed(KeyCode::Escape) && trial.running() {
        trial.stop();
        notice.write(Notice("Ensayo cancelado".into()));
    }
}

pub fn style_name(style: HandlingStyle) -> &'static str {
    match style {
        HandlingStyle::City => "de ciudad (con ayudas)",
        HandlingStyle::Classic => "clásica",
    }
}

fn drive(keys: Res<ButtonInput<KeyCode>>, buttons: Res<ButtonInput<MouseButton>>, pads: Query<&Gamepad>, screen: Res<Screen>, rig: Res<Rig>, auto: Res<Autopilot>, current: Res<Current>, mut clock: ResMut<Clock>, mut cars: Query<&mut VehicleIntent, With<TestCar>>) {
    let mut now = VehicleIntent::default();
    // Volando con la cámara libre, las teclas son para ella.
    let flying = rig.mode == Mode::Free && buttons.pressed(MouseButton::Right);
    if let Some(auto) = auto.0 {
        now = auto;
    } else if !screen.typing && !flying && !keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) {
        let axis = |a: [KeyCode; 2], b: [KeyCode; 2]| keys.any_pressed(a) as i8 as f32 - keys.any_pressed(b) as i8 as f32;
        now.throttle = axis([KeyCode::KeyW, KeyCode::ArrowUp], [KeyCode::KeyS, KeyCode::ArrowDown]);
        now.steer = axis([KeyCode::KeyA, KeyCode::ArrowLeft], [KeyCode::KeyD, KeyCode::ArrowRight]);
        now.handbrake = keys.pressed(KeyCode::Space);
        now.nitro = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        now.slow = keys.pressed(KeyCode::KeyC);
        for p in &pads {
            let trigger = |b: GamepadButton| p.get(b).unwrap_or(0.0);
            now.throttle += trigger(GamepadButton::RightTrigger2) - trigger(GamepadButton::LeftTrigger2);
            now.steer -= p.left_stick().x;
            now.handbrake |= p.pressed(GamepadButton::South);
            now.nitro |= p.pressed(GamepadButton::West);
            now.slow |= p.pressed(GamepadButton::East);
        }
        (now.throttle, now.steer) = (now.throttle.clamp(-1.0, 1.0), now.steer.clamp(-1.0, 1.0));
    }
    // Mientras carga, quieto.
    if !current.ready {
        now = VehicleIntent { brake: true, ..default() };
    }
    clock.slow = now.slow;
    for mut intent in &mut cars {
        *intent = now;
    }
}

fn run_clock(mut clock: ResMut<Clock>, mut time: ResMut<Time<Virtual>>, fixed: Res<Time<Fixed>>) {
    let rate = clock.rate * if clock.slow { SLOW_RATE } else { 1.0 };
    if time.relative_speed() != rate {
        time.set_relative_speed(rate);
    }
    let run = !clock.paused || clock.step;
    if run == time.is_paused() {
        if run { time.unpause() } else { time.pause() }
    }
    if clock.step && clock.paused {
        // Un fotograma con un paso justo de física.
        time.advance_by(fixed.timestep());
        clock.step = false;
        time.pause();
    }
}
