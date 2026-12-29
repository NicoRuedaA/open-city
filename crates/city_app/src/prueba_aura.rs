//! `OC_PRUEBA=aura`: entra en el corro con la E, juega una canción entera al minijuego con las teclas
//! de verdad, la pausa a la mitad y sale. Deja `logs/aura.txt` y fotos `logs/aura-*.png`.
//! `OC_PRUEBA_CASOS=0`, `1` o `2` elige nivel; `golpe` comprueba que un golpe acaba con el baile.

use crate::aura::{center, open, Show};
use crate::hud::Wallet;
use crate::minigames::rules::State;
use crate::minigames::music::Track;
use crate::minigames::{BestAura, Minigame, Phase};
use crate::people::PlayerHurt;
use crate::player::{CameraMode, MainCamera};
use crate::rocketbox::RocketboxAvatar;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use city_physics::character::PlayerCharacter;

const TECLAS: [KeyCode; 4] = [KeyCode::KeyA, KeyCode::KeyS, KeyCode::ArrowUp, KeyCode::KeyF];

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "aura"))
}

#[derive(Resource, Default)]
pub struct Prueba {
    paso: u32,
    /// Inicio del paso (s).
    t: f64,
    suelta: Vec<KeyCode>,
    apretadas: [bool; 4],
    fotos: usize,
    /// Cuánto se separa la música del reloj de las notas, en cada segundo de la canción (s).
    desfases: Vec<(f32, f32)>,
    reloj: f32,
    desde: Vec3,
    dinero: u32,
    fallos: u32,
    texto: String,
}

impl Prueba {
    fn anota(&mut self, bien: bool, linea: String) {
        self.fallos += u32::from(!bien);
        let linea = format!("{} {linea}", if bien { "OK   " } else { "FALLO" });
        info!("AURA {linea}");
        self.texto += &linea;
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/aura.txt", &self.texto);
    }
    fn sigue(&mut self, ahora: f64) {
        (self.paso, self.t) = (self.paso + 1, ahora);
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/aura-{nombre}.png")));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut r: ResMut<Prueba>,
    (game, show, mode, wallet, best): (Res<Minigame>, Res<Show>, Res<CameraMode>, Res<Wallet>, Res<BestAura>),
    mut teclado: MessageWriter<KeyboardInput>,
    mut golpes: MessageWriter<PlayerHurt>,
    ventana: Query<Entity, With<PrimaryWindow>>,
    mut jugador: Query<&mut Transform, (With<PlayerCharacter>, Without<MainCamera>)>,
    mut cam: Query<&mut MainCamera>,
    avatares: Query<&RocketboxAvatar, With<crate::player::PlayerVisualRoot>>,
    sonidos: Query<&AudioSink, With<AudioPlayer<Track>>>,
    mut salir: MessageWriter<AppExit>,
) {
    let ahora = real.elapsed_secs_f64();
    let (Ok(window), Ok(mut yo), Ok(mut mc)) = (ventana.single(), jugador.single_mut(), cam.single_mut()) else { return };
    let mut tecla = |k: KeyCode, state| {
        teclado.write(KeyboardInput { key_code: k, logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified), state, text: None, repeat: false, window });
    };
    let r = &mut *r;
    for k in std::mem::take(&mut r.suelta) {
        tecla(k, ButtonState::Released);
    }
    if ahora < 12.0 {
        return;
    }
    let caso = std::env::var("OC_PRUEBA_CASOS").unwrap_or_default();
    let nivel: usize = caso.parse().unwrap_or(1);
    let lleva = ahora - r.t;
    let mut toca = |r: &mut Prueba, k: KeyCode| {
        tecla(k, ButtonState::Pressed);
        r.suelta.push(k);
    };
    match r.paso {
        0 => {
            yo.translation = (center() + open() * 4.5).with_y(yo.translation.y);
            (mc.yaw, mc.pitch) = (open().x.atan2(open().z), -0.12);
            r.dinero = wallet.0;
            r.sigue(ahora);
        }
        1 if lleva > 2.5 => {
            r.anota(show.on, "los dos están bailando".into());
            foto(&mut commands, "0-llegar");
            r.sigue(ahora);
        }
        2 if lleva > 0.3 => {
            r.desde = yo.translation;
            toca(r, KeyCode::KeyE);
            r.sigue(ahora);
        }
        3 if lleva > 0.8 => {
            // Se elige bajando desde donde esté.
            if game.level != nivel {
                toca(r, KeyCode::ArrowDown);
                r.t = ahora - 0.6;
                return;
            }
            r.anota(matches!(game.phase, Phase::Choose) && *mode == CameraMode::Minigame, "la E abre el minijuego y las flechas eligen nivel".into());
            r.sigue(ahora);
        }
        4 if lleva > 0.8 => {
            foto(&mut commands, "1-elegir");
            r.sigue(ahora);
        }
        5 if lleva > 0.4 => {
            toca(r, KeyCode::Enter);
            r.sigue(ahora);
        }
        6 => {
            let Phase::Play(p) = &game.phase else {
                if lleva > 1.0 {
                    let bien = matches!(game.phase, Phase::Result(_));
                    r.anota(bien, "la canción llega hasta el final".into());
                    if let Phase::Result(end) = &game.phase {
                        r.anota(end.won && end.hits as usize * 20 > end.notes * 19, format!("{end:?}"));
                        r.anota(end.record && best.0.values().any(|a| *a == end.mine), format!("récord apuntado: {:?}", best.0));
                        r.anota(wallet.0 == r.dinero + end.prize && end.prize > 0, format!("cobra {} $", end.prize));
                    }
                    // La tarjeta avisa cada 45 ms y las fotos dan un tirón: se mira cómo va el 98 % de las veces.
                    let _ = std::fs::write("logs/aura-desfase.txt", r.desfases.iter().map(|(t, d)| format!("{t:.3} {:.1}\n", d * 1000.0)).collect::<String>());
                    let mut d: Vec<f32> = r.desfases.iter().map(|(_, d)| d.abs()).collect();
                    d.sort_by(f32::total_cmp);
                    let (n, casi) = (d.len(), d.get(d.len() * 98 / 100).copied().unwrap_or(1.0));
                    r.anota(n > 100 && casi < 0.07, format!("notas y música van a una: se separan menos de {:.0} ms en {n} medidas", casi * 1000.0));
                    r.sigue(ahora);
                }
                return;
            };
            if p.clock > 0.5
                && let Ok(sink) = sonidos.single()
            {
                let d = p.heard(sink) - p.clock;
                r.desfases.push((p.clock, d));
            }
            // Toca cada nota en el fotograma en que llega; las dos teclas de una pareja, a la vez.
            for (lane, k) in TECLAS.into_iter().enumerate() {
                let aguanta = p.round.notes.iter().any(|n| n.lane == lane && n.state == State::Holding && p.clock < n.at + n.len);
                if r.apretadas[lane] && !aguanta {
                    r.apretadas[lane] = false;
                    tecla(k, ButtonState::Released);
                } else if !r.apretadas[lane] && p.round.notes.iter().any(|n| n.lane == lane && n.state == State::Waiting && (n.at - 0.008..n.at + 0.1).contains(&p.clock)) {
                    r.apretadas[lane] = true;
                    tecla(k, ButtonState::Pressed);
                }
            }
            if let Some(t) = [-1.2, 5.3, 15.55, 27.1, 38.6].get(r.fotos)
                && p.clock > *t
            {
                foto(&mut commands, &format!("2-juego-{}", r.fotos));
                r.fotos += 1;
                if r.fotos == 3 {
                    let baila = avatares.single().is_ok_and(|a| a.dance.is_some());
                    r.anota(baila, "el protagonista baila".into());
                    if caso == "golpe" {
                        golpes.write(PlayerHurt { damage: 6.0, cause: "prueba", source: None });
                        (r.paso, r.t) = (20, ahora);
                    } else {
                        // A la mitad, pausa.
                        r.reloj = p.clock;
                        tecla(KeyCode::KeyP, ButtonState::Pressed);
                        r.suelta.push(KeyCode::KeyP);
                        (r.paso, r.t) = (10, ahora);
                    }
                }
            }
        }
        7 if lleva > 0.8 => {
            foto(&mut commands, "3-final");
            r.sigue(ahora);
        }
        8 if lleva > 0.4 => {
            toca(r, KeyCode::Escape);
            r.sigue(ahora);
        }
        9 if lleva > 1.2 => {
            let bien = !game.is_on() && *mode == CameraMode::ThirdPerson && (yo.translation - r.desde).with_y(0.0).length() < 0.5;
            r.anota(bien, "al salir vuelve a donde estaba".into());
            r.anota(show.on && show.guest.is_none() && avatares.single().is_ok_and(|a| a.dance.is_none()), "y los dos siguen con su combate".into());
            foto(&mut commands, "4-salir");
            (r.paso, r.t) = (30, ahora);
        }
        10 if lleva > 1.5 => {
            let Phase::Play(p) = &game.phase else { return };
            let parado = p.clock - r.reloj;
            let callada = sonidos.single().is_ok_and(|s| s.is_paused());
            r.anota(parado < 0.1 && callada, format!("en la pausa se paran las notas ({:.0} ms) y la música ({callada})", parado * 1000.0));
            toca(r, KeyCode::KeyP);
            (r.paso, r.t) = (6, ahora);
        }
        20 if lleva > 1.2 => {
            r.anota(!game.is_on() && *mode == CameraMode::ThirdPerson, "un golpe acaba con el baile".into());
            foto(&mut commands, "5-golpe");
            (r.paso, r.t) = (30, ahora);
        }
        30 if lleva > 1.0 => {
            let n = r.fallos;
            r.anota(n == 0, format!("RESULTADO: {n} fallos"));
            r.sigue(ahora);
            salir.write(AppExit::Success);
        }
        _ => {}
    }
}
