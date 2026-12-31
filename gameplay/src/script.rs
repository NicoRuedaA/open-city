//! Guiones: probar sin manos y hacer fotos. No abre ventana.
//!
//! `GP_GUION="ir tiro; aprieta der; espera 1; tecla izq 0.1; estado; foto /tmp/a.png; salir"`
//!
//! Órdenes: `espera <s>`, `ir <sitio>`, `recoloca`, `mira <giro> <altura>` (grados, 0 al norte), `apunta <persona>` o
//! `apunta blanco <metros>`,
//! `pon <identidad> <delante> <al lado>` (a alguien de `assets/npcs`, esté o no en reserva, a unos metros y mirándote),
//! `haz <identidad> <paquete/movimiento>` (de `assets/movimientos/indice.json`; `nada` para dejarlo) y `gesto <identidad> <gesto> <0 a 1>`,
//! `tecla <cuáles> <s>`, `aprieta <cuáles>`, `suelta <cuáles>`, `foto <archivo>`, `estado`, `gente`, `salir`.
//! Las teclas, con su nombre en inglés y unidas con `+` (`KeyW+ShiftLeft`); `izq` y `der` son los botones del ratón.

use crate::range::{Board, Dummy, LastHit};
use crate::scene::GoTo;
use crate::track::spot;
use crate::Reset;
use avian3d::prelude::LinearVelocity;
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::{ButtonState, InputSystems};
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::PrimaryWindow;
use city_physics::character::{CharacterController, PlayerCharacter};
use city_render::breakable::Vida;
use gameplay::driving::{KnockedDown, VehicleDamage};
use gameplay::figures::{identity_of, Figures, RocketboxAvatar};
use gameplay::game::Scripted;
use gameplay::health::PlayerHealth;
use gameplay::moves::{Action, Gesture};
use gameplay::player::{Crouching, Driving, MainCamera};
use gameplay::weapon::{Aiming, Ammo, GripState};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const VARIABLE: &str = "GP_GUION";

/// Sombreadores que la gráfica todavía está preparando: hasta que acaba, no dibuja lo que los usa.
static BUSY: AtomicUsize = AtomicUsize::new(usize::MAX);

pub fn active() -> bool {
    std::env::var_os(VARIABLE).is_some()
}

pub struct ScriptPlugin;

impl Plugin for ScriptPlugin {
    fn build(&self, app: &mut App) {
        let Ok(text) = std::env::var(VARIABLE) else { return };
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.add_systems(bevy::render::Render, |cache: Res<PipelineCache>| BUSY.store(cache.waiting_pipelines().count(), Ordering::Relaxed));
        }
        app.init_resource::<Scripted>().insert_resource(Script { steps: parse(&text), ..default() }).add_systems(PreUpdate, run.before(InputSystems));
    }
}

fn parse(text: &str) -> VecDeque<Vec<String>> {
    text.split(';').map(|s| s.split_whitespace().map(String::from).collect::<Vec<_>>()).filter(|s| !s.is_empty()).collect()
}

#[derive(Resource, Default)]
struct Script {
    steps: VecDeque<Vec<String>>,
    /// Lo que falta para seguir (s) y fotogramas.
    wait: f32,
    frames: u32,
    /// Fotogramas seguidos con la gráfica al día.
    calm: u32,
    started: bool,
    bad: bool,
}

/// El teclado y el ratón, por el mismo camino que los de verdad.
#[derive(SystemParam)]
struct Touch<'w, 's> {
    window: Query<'w, 's, Entity, With<PrimaryWindow>>,
    keys: MessageWriter<'w, KeyboardInput>,
    buttons: MessageWriter<'w, MouseButtonInput>,
}

fn key(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    [
        ("KeyW", KeyW), ("KeyA", KeyA), ("KeyS", KeyS), ("KeyD", KeyD), ("KeyC", KeyC), ("KeyE", KeyE), ("KeyF", KeyF), ("KeyG", KeyG), ("KeyN", KeyN), ("KeyO", KeyO),
        ("KeyR", KeyR), ("KeyT", KeyT), ("KeyV", KeyV), ("Digit1", Digit1), ("Digit2", Digit2), ("Digit3", Digit3), ("Digit4", Digit4), ("Digit5", Digit5),
        ("Space", Space), ("ShiftLeft", ShiftLeft), ("Backspace", Backspace), ("PageUp", PageUp), ("PageDown", PageDown), ("F1", F1), ("F2", F2),
    ]
    .into_iter()
    .find(|k| k.0 == name)
    .map(|k| k.1)
}

impl Touch<'_, '_> {
    fn press(&mut self, names: &str, down: bool) -> Option<()> {
        let window = self.window.single().ok()?;
        let state = if down { ButtonState::Pressed } else { ButtonState::Released };
        for name in names.split('+') {
            match name {
                "izq" => self.buttons.write(MouseButtonInput { button: MouseButton::Left, state, window }),
                "der" => self.buttons.write(MouseButtonInput { button: MouseButton::Right, state, window }),
                _ => {
                    self.keys.write(KeyboardInput { key_code: key(name)?, logical_key: Key::Unidentified(NativeKey::Unidentified), state, text: None, repeat: false, window });
                    continue;
                }
            };
        }
        Some(())
    }
}

/// Alguien puesto por el guion.
#[derive(Component)]
struct Posed;

#[derive(SystemParam)]
struct Hands<'w, 's> {
    posed: Query<'w, 's, &'static mut RocketboxAvatar, With<Posed>>,
    touch: Touch<'w, 's>,
    trips: MessageWriter<'w, GoTo>,
    resets: MessageWriter<'w, Reset>,
    exit: MessageWriter<'w, AppExit>,
    figures: Res<'w, Figures>,
    cam: Query<'w, 's, (&'static mut MainCamera, &'static GlobalTransform)>,
    people: Query<'w, 's, (&'static Dummy, &'static GlobalTransform, &'static Vida, Has<KnockedDown>)>,
    boards: Query<'w, 's, (&'static Board, &'static GlobalTransform)>,
    driving: Res<'w, Driving>,
    crouch: Res<'w, Crouching>,
    aim: Res<'w, Aiming>,
    grip: Res<'w, GripState>,
    ammo: Res<'w, Ammo>,
    health: Res<'w, PlayerHealth>,
    last: Res<'w, LastHit>,
    player: Query<'w, 's, (&'static Transform, &'static LinearVelocity, &'static CharacterController), With<PlayerCharacter>>,
    cars: Query<'w, 's, (&'static LinearVelocity, &'static VehicleDamage)>,
}

fn run(time: Res<Time<Real>>, mut commands: Commands, mut s: ResMut<Script>, mut h: Hands) {
    s.wait -= time.delta_secs().min(0.1);
    s.frames = s.frames.saturating_sub(1);
    s.calm = if BUSY.load(Ordering::Relaxed) == 0 { s.calm + 1 } else { 0 };
    // No se empieza hasta que hay cuerpos que ver.
    if !s.started && h.figures.ready {
        (s.started, s.wait) = (true, 1.0);
    }
    let photo = s.steps.front().is_some_and(|p| p[0] == "foto");
    if !s.started || s.wait > 0.0 || s.frames > 0 || (photo && s.calm < 4) {
        return;
    }
    let Some(step) = s.steps.pop_front() else {
        println!("guion: fin");
        h.exit.write(if s.bad { AppExit::error() } else { AppExit::Success });
        return;
    };
    let arg = |i: usize| step.get(i).map(String::as_str).unwrap_or("");
    let num = |i: usize| arg(i).parse::<f32>().ok();
    let ok = match arg(0) {
        "espera" => num(1).map(|t| s.wait = t),
        "ir" => spot(arg(1)).map(|p| {
            h.trips.write(GoTo(p));
            s.wait = 0.6;
        }),
        "recoloca" => {
            h.resets.write(Reset);
            Some(s.wait = 0.6)
        }
        "mira" => h.cam.single_mut().ok().zip(num(1)).zip(num(2)).map(|(((mut cam, _), yaw), pitch)| {
            (cam.yaw, cam.pitch) = (-yaw.to_radians(), pitch.to_radians());
            s.frames = 3;
        }),
        // Al pecho de esa persona o al centro del blanco, desde donde está ahora la cámara.
        "apunta" => {
            let name = step[1..].join(" ");
            let at = match name.strip_prefix("blanco ").and_then(|m| m.parse::<f32>().ok()) {
                Some(far) => h.boards.iter().find(|b| b.0 .0 == far).map(|b| b.1.translation()),
                None => h.people.iter().find(|p| p.0.name == name).map(|p| p.1.translation() + Vec3::Y * 1.2),
            };
            at.zip(h.cam.single_mut().ok()).map(|(at, (mut cam, eye))| {
                let to = at - eye.translation();
                (cam.yaw, cam.pitch) = ((-to.x).atan2(-to.z), to.y.atan2(to.with_y(0.0).length()));
                s.frames = 2;
            })
        }
        "pon" => identity_of(arg(1)).zip(h.cam.single().ok()).zip(num(2).zip(num(3))).map(|((who, (cam, eye)), (ahead, aside))| {
            let turn = Quat::from_rotation_y(cam.yaw);
            let at = eye.translation().with_y(0.0) + turn * Vec3::new(aside, 0.0, -ahead);
            commands.spawn((Name::new(arg(1).to_owned()), Posed, RocketboxAvatar::new(who, 0, 0.0, 0.0).plain(), Transform::from_translation(at).with_rotation(turn), Visibility::default()));
            s.frames = 2;
        }),
        "haz" => identity_of(arg(1)).map(|who| {
            for mut avatar in h.posed.iter_mut().filter(|avatar| avatar.identity == who) {
                avatar.action = (arg(2) != "nada").then(|| Action::looping(arg(2)));
            }
        }),
        "gesto" => identity_of(arg(1)).zip(Gesture::ALL.into_iter().find(|gesture| gesture.key() == arg(2))).zip(num(3)).map(|((who, gesture), amount)| {
            for mut avatar in h.posed.iter_mut().filter(|avatar| avatar.identity == who) {
                avatar.face.set(gesture, amount);
            }
        }),
        "tecla" => num(2).and_then(|t| {
            s.steps.push_front(vec!["suelta".into(), arg(1).into()]);
            (s.wait, s.frames) = (t, 2);
            h.touch.press(arg(1), true)
        }),
        "aprieta" | "suelta" => {
            s.frames = 2;
            h.touch.press(arg(1), arg(0) == "aprieta")
        }
        "foto" => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(PathBuf::from(arg(1))));
            Some(s.frames = 4)
        }
        "estado" => h.player.single().ok().map(|p| {
            let car = h.driving.0.and_then(|e| h.cars.get(e).ok());
            println!("estado: {}", crate::panel::state(&h.driving, (&h.crouch, &h.aim, &h.grip, &h.ammo), &h.health, p, car, &h.last).replace('\n', "; "));
        }),
        "gente" => {
            for (who, at, vida, down) in &h.people {
                println!("gente: {} en {:.1}, vida {:.0}{}", who.name, at.translation(), vida.hp, if down { ", en el suelo" } else { "" });
            }
            Some(())
        }
        "salir" => {
            s.steps.clear();
            Some(())
        }
        _ => None,
    };
    if ok.is_none() {
        println!("guion: no se ha podido «{}»", step.join(" "));
        s.bad = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_a_list_of_orders() {
        let steps = parse(" ir tiro;; tecla KeyW+ShiftLeft 0.5 ;salir; ");
        assert_eq!(steps, [vec!["ir", "tiro"], vec!["tecla", "KeyW+ShiftLeft", "0.5"], vec!["salir"]]);
        assert!(key("KeyW").is_some() && key("tecla rara").is_none());
    }
}
