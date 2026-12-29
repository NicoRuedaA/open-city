//! `OC_PRUEBA=prensa`: se pone ante el primer quiosco de la ciudad, abre el periódico, pasa de
//! noticia y lo deja, con las teclas de verdad. Necesita conexión. Deja `logs/prensa.txt` y fotos
//! `logs/prensa-*.png`.

use crate::player::{CameraMode, MainCamera};
use crate::press::stand::Newsstand;
use crate::press::Press;
use bevy::input::keyboard::{Key, KeyboardInput, NativeKey};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use city_physics::character::{PlayerCharacter, FLOAT_HEIGHT_M};

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "prensa"))
}

#[derive(Resource, Default)]
pub struct Prueba {
    paso: usize,
    /// Inicio del paso (s).
    t: f64,
    suelta: Option<KeyCode>,
    fallos: u32,
    texto: String,
}

impl Prueba {
    fn anota(&mut self, bien: bool, linea: &str) {
        self.fallos += u32::from(!bien);
        let linea = format!("{} {linea}", if bien { "OK   " } else { "FALLO" });
        info!("PRENSA {linea}");
        self.texto += &linea;
        self.texto.push('\n');
        let _ = std::fs::create_dir_all("logs");
        let _ = std::fs::write("logs/prensa.txt", &self.texto);
    }
}

fn foto(commands: &mut Commands, nombre: &str) {
    use bevy::render::view::screenshot::{save_to_disk, Screenshot};
    let _ = std::fs::create_dir_all("logs");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/prensa-{nombre}.png")));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn probar(
    mut commands: Commands,
    real: Res<Time<Real>>,
    mut r: ResMut<Prueba>,
    (press, mode): (Res<Press>, Res<CameraMode>),
    mut teclado: MessageWriter<KeyboardInput>,
    ventana: Query<Entity, With<PrimaryWindow>>,
    quioscos: Query<&Transform, (With<Newsstand>, Without<PlayerCharacter>)>,
    mut jugador: Query<&mut Transform, With<PlayerCharacter>>,
    mut camara: Query<&mut MainCamera>,
    mut salir: MessageWriter<AppExit>,
) {
    let ahora = real.elapsed_secs_f64();
    let (Ok(window), Ok(mut yo), Ok(mut cam)) = (ventana.single(), jugador.single_mut(), camara.single_mut()) else { return };
    let mut tecla = |key_code: KeyCode, state| {
        teclado.write(KeyboardInput { key_code, logical_key: Key::Unidentified(NativeKey::Unidentified), state, text: None, repeat: false, window });
    };
    let lleva = ahora - r.t;
    if lleva > 0.12 && let Some(k) = r.suelta.take() {
        tecla(k, ButtonState::Released);
    }
    // Lo que se espera antes de cada paso; el periódico, hasta que llega.
    let listo = match r.paso {
        0 => ahora > 22.0,
        3 => press.is_reading() && lleva > 4.0 || lleva > 16.0,
        _ => lleva > 2.5,
    };
    if !listo {
        return;
    }
    (r.t, r.paso) = (ahora, r.paso + 1);
    let mut toca = |r: &mut Prueba, k: KeyCode| {
        tecla(k, ButtonState::Pressed);
        r.suelta = Some(k);
    };
    match r.paso - 1 {
        0 => match quioscos.iter().next() {
            Some(q) => {
                // Sobre el suelo de allí: en una ciudad con relieve no está a la altura de donde se empieza.
                yo.translation = crate::city::on_ground(q.translation + *q.forward() * 1.9 + *q.right() * 0.3, FLOAT_HEIGHT_M + 0.1);
                // De cara al mostrador, un poco de lado.
                (cam.yaw, cam.pitch) = (q.forward().x.atan2(q.forward().z) + 0.35, -0.10);
            }
            None => {
                r.anota(false, "esta ciudad no tiene quiosco");
                salir.write(AppExit::error());
            }
        },
        1 => foto(&mut commands, "1-quiosco"),
        2 => toca(&mut r, KeyCode::KeyE),
        3 => {
            r.anota(press.is_reading() && *mode == CameraMode::Reading, "la E abre el periódico y las noticias llegan");
            foto(&mut commands, "2-portada");
        }
        n @ (4 | 6 | 8) => {
            toca(&mut r, KeyCode::ArrowRight);
            r.anota(press.is_reading(), &format!("pasa de noticia ({})", n / 2 - 1));
        }
        n @ (5 | 7 | 9) => foto(&mut commands, &format!("{}-noticia", n.div_ceil(2))),
        10 => toca(&mut r, KeyCode::Escape),
        11 => {
            r.anota(!press.is_on() && *mode == CameraMode::ThirdPerson, "Esc lo deja y se vuelve a andar");
            foto(&mut commands, "6-calle");
        }
        12 => {
            let n = r.fallos;
            r.anota(n == 0, &format!("RESULTADO: {n} fallos"));
            salir.write(AppExit::Success);
        }
        _ => {}
    }
}
