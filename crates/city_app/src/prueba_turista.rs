//! `OC_PRUEBA=turista OC_PANTALLA=inicio`: elige el modo turista en el menú y comprueba, con las
//! teclas y clics de verdad, que solo se puede pasear: ni coche, ni armas, ni golpes, ni daño, ni
//! policía, ni guardar. Deja `logs/turista.txt` y fotos `logs/turista-*.png`.

use crate::fists::Punched;
use crate::hud::{GameplayHud, PlayerHealth, Wallet};
use crate::marker::Blip;
use crate::menu::{Item, Menu, Screen};
use crate::people::PlayerHurt;
use crate::player::{CameraMode, Driving, MainCamera, Notice, ToggleDoor};
use crate::savegame::SaveOutcome;
use crate::tourist::Tourist;
use crate::traffic::AiCar;
use crate::wanted::{Crime, CrimeKind};
use crate::weapon::{Aiming, ShotFired};
use crate::witness::Alert;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowEvent};
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::Vehicle;

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "turista"))
}

#[derive(Resource, Default)]
pub struct Prueba {
    paso: u32,
    /// Inicio del paso (s).
    t: f64,
    suelta: Vec<KeyCode>,
    botones: Vec<MouseButton>,
    desde: Vec3,
    dinero: u32,
    /// Golpes, disparos, guardados y puertas pedidas desde que se empezó.
    cuenta: [usize; 4],
    aviso: String,
    fallos: u32,
    texto: String,
}

impl Prueba {
    fn anota(&mut self, bien: bool, linea: &str) {
        self.fallos += u32::from(!bien);
        let linea = format!("{} {linea}", if bien { "OK   " } else { "FALLO" });
        info!("TURISTA {linea}");
        self.texto += &linea;
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/turista.txt", &self.texto);
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/turista-{nombre}.png")));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut r: ResMut<Prueba>,
    (menu, tourist, driving, aiming, mode): (Res<Menu>, Option<Res<Tourist>>, Res<Driving>, Res<Aiming>, Res<CameraMode>),
    (health, wallet, alert): (Res<PlayerHealth>, Res<Wallet>, Res<Alert>),
    (mut teclado, mut eventos, mut golpes, mut delitos): (MessageWriter<KeyboardInput>, MessageWriter<WindowEvent>, MessageWriter<PlayerHurt>, MessageWriter<Crime>),
    (mut dados, mut tiros, mut guardados, mut puertas, mut avisos): (MessageReader<Punched>, MessageReader<ShotFired>, MessageReader<SaveOutcome>, MessageReader<ToggleDoor>, MessageReader<Notice>),
    ventana: Query<Entity, With<PrimaryWindow>>,
    mut jugador: Query<&mut Transform, (With<PlayerCharacter>, Without<MainCamera>)>,
    coches: Query<&Transform, (Or<(With<Vehicle>, With<AiCar>)>, Without<PlayerCharacter>, Without<MainCamera>)>,
    sobra: Query<(), Or<(With<Blip>, With<GameplayHud>)>>,
    mut salir: MessageWriter<AppExit>,
) {
    let ahora = real.elapsed_secs_f64();
    let (Ok(window), Ok(mut yo)) = (ventana.single(), jugador.single_mut()) else { return };
    let r = &mut *r;
    for (i, n) in [dados.read().count(), tiros.read().filter(|s| s.from.is_none()).count(), guardados.read().count(), puertas.read().count()].into_iter().enumerate() {
        r.cuenta[i] += n;
    }
    if let Some(n) = avisos.read().last() {
        r.aviso = n.0.clone();
    }
    let mut tecla = |k: KeyCode, state| {
        teclado.write(KeyboardInput { key_code: k, logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified), state, text: None, repeat: false, window });
    };
    let mut boton = |button: MouseButton, state| {
        eventos.write(WindowEvent::MouseButtonInput(MouseButtonInput { button, state, window }));
    };
    let lleva = ahora - r.t;
    // Cada pulsación dura un rato, como con el dedo.
    if lleva > 0.12 {
        r.suelta.drain(..).for_each(|k| tecla(k, ButtonState::Released));
        r.botones.drain(..).for_each(|b| boton(b, ButtonState::Released));
    }
    if menu.warming || ahora < 6.0 {
        r.t = ahora;
        return;
    }
    let mut toca = |r: &mut Prueba, k: KeyCode| {
        tecla(k, ButtonState::Pressed);
        r.suelta.push(k);
    };
    let espera = match r.paso {
        0 | 2 | 12 | 14 | 18 => 0.6,
        6 | 8 => 4.0,
        _ => 1.0,
    };
    if lleva < espera {
        return;
    }
    r.t = ahora;
    r.paso += 1;
    match r.paso - 1 {
        // Al menú: bajar hasta la opción.
        0 => {
            if menu.selected() != Some(Item::Tourist) {
                toca(r, KeyCode::ArrowDown);
                r.paso = 0;
            } else {
                foto(&mut commands, "0-inicio");
            }
        }
        1 => toca(r, KeyCode::Enter),
        2 => {
            r.anota(tourist.is_some() && !menu.is_open(), "Intro en «Modo turista» empieza el paseo");
            r.anota(sobra.is_empty(), "no quedan aros, letras de tiendas ni marcador de vida y dinero");
            (r.dinero, r.cuenta) = (wallet.0, [0; 4]);
            foto(&mut commands, "1-paseo");
        }
        // Pegado a un coche, F.
        3 => match coches.iter().min_by(|a, b| a.translation.distance(yo.translation).total_cmp(&b.translation.distance(yo.translation))) {
            Some(c) => {
                yo.translation = crate::city::on_ground(c.translation + c.rotation * Vec3::X * 1.5, 1.05);
                toca(r, KeyCode::KeyF);
            }
            None => r.anota(false, "no hay ningún coche con el que probar"),
        },
        4 => {
            r.anota(driving.0.is_none(), "con la F no se sube a ningún coche");
            for k in [KeyCode::Digit3, KeyCode::KeyR, KeyCode::KeyT, KeyCode::KeyB, KeyCode::F5, KeyCode::F9] {
                toca(r, k);
            }
            for b in [MouseButton::Right, MouseButton::Left] {
                boton(b, ButtonState::Pressed);
                r.botones.push(b);
            }
        }
        5 => {
            r.anota(!aiming.0 && r.cuenta[1] == 0, "ni apunta ni dispara");
            r.anota(r.cuenta[0] == 0, "no pega puñetazos");
            r.anota(r.cuenta[2] == 0, "F5 y F9 no guardan ni cargan");
            r.desde = yo.translation;
            golpes.write(PlayerHurt { damage: 500.0, cause: "prueba", source: None });
            for kind in [CrimeKind::RunOverPolice, CrimeKind::Robbery] {
                delitos.write(Crime { kind, pos: yo.translation });
            }
        }
        6 => {
            r.anota(health.hp == 100.0 && yo.translation.distance(r.desde) < 3.0, "un golpe mortal no hace nada");
            r.anota(alert.0.level == 0, "la policía no busca a nadie");
            // Desde lo alto.
            yo.translation.y += 25.0;
        }
        7 => {}
        8 => {
            r.anota(health.hp == 100.0 && yo.translation.y < 5.0, "caer desde 25 m no hace daño");
            r.desde = yo.translation;
            // Hacia atrás: delante tiene el coche.
            tecla(KeyCode::KeyS, ButtonState::Pressed);
        }
        9 => {
            r.suelta.push(KeyCode::KeyS);
            let m = (yo.translation - r.desde).with_y(0.0).length();
            r.anota(m > 0.5, &format!("anda: {m:.1} m en un segundo"));
            r.aviso.clear();
            toca(r, KeyCode::KeyE);
        }
        10 => {
            let bien = r.cuenta[3] > 0 || r.aviso.contains("puerta");
            r.anota(bien, &format!("la E sigue siendo para las puertas ({})", r.aviso));
            toca(r, KeyCode::KeyV);
        }
        11 => {
            r.anota(*mode == CameraMode::Fly, "la V suelta la cámara");
            tecla(KeyCode::KeyE, ButtonState::Pressed);
        }
        12 => {}
        13 => {
            r.suelta.push(KeyCode::KeyE);
            foto(&mut commands, "2-camara-libre");
        }
        14 => toca(r, KeyCode::KeyV),
        15 => {
            r.anota(*mode == CameraMode::ThirdPerson, "y la V la devuelve");
            toca(r, KeyCode::Escape);
        }
        16 => {
            r.anota(menu.screen() == Some(Screen::Pause) && !menu.items().contains(&Item::Save) && !menu.items().contains(&Item::Load), "la pausa no ofrece guardar ni cargar");
            foto(&mut commands, "3-pausa");
        }
        17 => toca(r, KeyCode::ArrowDown),
        18 => toca(r, KeyCode::Enter),
        19 => {
            r.anota(menu.screen() == Some(Screen::Controls), "los controles se abren");
            foto(&mut commands, "4-controles");
        }
        20 => {
            r.anota(wallet.0 == r.dinero, "el dinero no se ha movido");
            let n = r.fallos;
            r.anota(n == 0, &format!("RESULTADO: {n} fallos"));
            salir.write(AppExit::Success);
        }
        _ => {}
    }
}
