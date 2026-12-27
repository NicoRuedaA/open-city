//! `OC_PRUEBA=menus OC_PANTALLA=inicio`: recorre los menús en la partida real con pulsaciones y
//! clics de verdad (los mismos mensajes que manda la ventana). Comprueba la navegación, que el
//! juego se para y sigue, que el ratón se suelta y se captura, las tres calidades en marcha, la
//! pantalla completa y que en la pantalla de inicio no se guarda encima. Tamaño con
//! `OC_BENCH_RES`. Deja `logs/menus.txt` y una foto de cada pantalla (`logs/menus-*.png`).

use crate::hud::{Paused, PlayerHealth};
use crate::menu::{Item, Menu, Screen};
use crate::menu_view::{Bar, MenuRoot, Row};
use crate::quality::Quality;
use crate::settings::Settings;
use crate::sound::SoundBank;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use bevy::window::{CursorGrabMode, CursorMoved, CursorOptions, PrimaryWindow, WindowEvent, WindowMode};

pub fn activa() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| std::env::var("OC_PRUEBA").is_ok_and(|v| v == "menus"))
}

#[derive(Clone, Copy)]
enum Paso {
    Tecla(KeyCode),
    /// Clic en el centro de una opción, encontrada donde se ha dibujado.
    Clic(Item),
    /// Clic en este punto (0 a 1) de la barra de un ajuste.
    Barra(Item, f32),
    Foto(&'static str),
    /// Debe estar esta pantalla abierta (`None`: jugando) con esto marcado.
    En(Option<Screen>, Option<Item>),
    Calidad(Quality),
    Completa(bool),
    Volumen(f32),
    /// Espera (s).
    Espera(f32),
    /// Pone la marca donde se diga pulsando flechas.
    Hasta(Item),
}

use Paso::*;
const GUION: &[Paso] = &[
    En(Some(Screen::Title), None),
    Foto("inicio"),
    // F5 aquí no debe guardar: se comprueba al final con el archivo.
    Tecla(KeyCode::F5),
    Tecla(KeyCode::Escape),
    En(Some(Screen::Title), None),
    Hasta(Item::Controls),
    Tecla(KeyCode::Enter),
    En(Some(Screen::Controls), Some(Item::Back)),
    Foto("controles"),
    Tecla(KeyCode::Escape),
    En(Some(Screen::Title), Some(Item::Controls)),
    Clic(Item::Settings),
    En(Some(Screen::Settings), Some(Item::Quality)),
    Foto("ajustes"),
    Hasta(Item::Volume),
    Tecla(KeyCode::ArrowLeft),
    Tecla(KeyCode::ArrowLeft),
    Volumen(0.7),
    Tecla(KeyCode::Minus),
    Volumen(0.6),
    Barra(Item::Volume, 0.9),
    Volumen(0.9),
    Barra(Item::Mouse, 0.5),
    En(Some(Screen::Settings), Some(Item::Mouse)),
    Hasta(Item::Fullscreen),
    Tecla(KeyCode::Enter),
    Espera(1.0),
    Completa(true),
    Tecla(KeyCode::F11),
    Espera(1.0),
    Completa(false),
    Clic(Item::Back),
    En(Some(Screen::Title), Some(Item::Settings)),
    Clic(Item::NewGame),
    En(None, None),
    Espera(1.0),
    Foto("jugando-alta"),
    Tecla(KeyCode::Escape),
    En(Some(Screen::Pause), Some(Item::Resume)),
    Foto("pausa"),
    Hasta(Item::Settings),
    Tecla(KeyCode::Enter),
    Tecla(KeyCode::ArrowLeft),
    Calidad(Quality::Medium),
    Foto("ajustes-media-preparando"),
    Tecla(KeyCode::Escape),
    Tecla(KeyCode::Escape),
    En(None, None),
    Espera(1.5),
    Foto("jugando-media"),
    Tecla(KeyCode::KeyP),
    Hasta(Item::Settings),
    Tecla(KeyCode::Enter),
    Tecla(KeyCode::ArrowLeft),
    Calidad(Quality::Low),
    Foto("ajustes-baja-preparando"),
    Espera(2.0),
    Foto("ajustes-baja"),
    Tecla(KeyCode::Escape),
    Clic(Item::Resume),
    En(None, None),
    Espera(1.5),
    Foto("jugando-baja"),
    Tecla(KeyCode::Escape),
    Hasta(Item::Settings),
    Tecla(KeyCode::Enter),
    Tecla(KeyCode::ArrowRight),
    Tecla(KeyCode::ArrowRight),
    Calidad(Quality::High),
    Tecla(KeyCode::Escape),
    Tecla(KeyCode::Escape),
    En(None, None),
    Espera(1.5),
    Foto("jugando-alta-otra-vez"),
    Tecla(KeyCode::Escape),
    Hasta(Item::Save),
    Tecla(KeyCode::Enter),
    Espera(0.5),
    Foto("guardada"),
    Hasta(Item::Load),
    Tecla(KeyCode::Enter),
    Espera(1.0),
    En(None, None),
    Foto("cargada"),
    Espera(0.5),
];

/// `OC_PRUEBA_CASOS=continuar`, con una partida en `OC_SAVES`: se retoma desde el inicio.
const CONTINUAR: &[Paso] = &[
    En(Some(Screen::Title), Some(Item::Continue)),
    Foto("inicio-con-partida"),
    Tecla(KeyCode::Enter),
    Espera(3.0),
    En(None, None),
    Foto("continuada"),
];

/// `OC_PRUEBA_CASOS=ciudad`, con `OC_SAVES` en una carpeta vacía: elige la otra ciudad. El juego se
/// cierra, se vuelve a abrir en ella y sigue con [`EN_LA_OTRA`].
const CIUDAD: &[Paso] = &[
    Hasta(Item::Cities),
    Tecla(KeyCode::Enter),
    En(Some(Screen::Cities), Some(Item::City(0))),
    Tecla(KeyCode::Enter),
    En(Some(Screen::Title), Some(Item::Cities)),
    Tecla(KeyCode::Enter),
    Foto("ciudades"),
    Clic(Item::City(1)),
    Espera(5.0),
    En(None, None),
];

const EN_LA_OTRA: &[Paso] = &[En(Some(Screen::Title), Some(Item::NewGame)), Foto("otra-ciudad"), Tecla(KeyCode::Enter), En(None, None), Espera(1.0), Foto("otra-ciudad-jugando")];

fn guion() -> &'static [Paso] {
    if std::env::var("OC_PRUEBA_CASOS").is_ok_and(|v| v == "ciudad") {
        return if crate::city::choice_file().exists() && crate::city::current().id != "palma" { EN_LA_OTRA } else { CIUDAD };
    }
    if std::env::var("OC_PRUEBA_CASOS").is_ok_and(|v| v == "continuar") { CONTINUAR } else { GUION }
}

#[derive(Resource, Default)]
pub struct Menus {
    i: usize,
    /// Segundos reales en que se puede dar el paso siguiente.
    listo: f64,
    suelta: Option<KeyCode>,
    clic: bool,
    texto: String,
    fallos: usize,
    /// Hora virtual al parar el juego: no debe moverse.
    parado: Option<f32>,
}

impl Menus {
    fn anota(&mut self, bien: bool, linea: String) {
        let linea = format!("{} {linea}", if bien { "OK   " } else { "FALLO" });
        info!("MENUS {linea}");
        self.fallos += usize::from(!bien);
        self.texto += &linea;
        self.texto.push('\n');
    }
}

fn pulsa(eventos: &mut MessageWriter<WindowEvent>, movido: &mut MessageWriter<CursorMoved>, at: Vec2, window: Entity) {
    let m = CursorMoved { window, position: at, delta: None };
    movido.write(m.clone());
    eventos.write(WindowEvent::CursorMoved(m));
    eventos.write(WindowEvent::MouseButtonInput(MouseButtonInput { button: MouseButton::Left, state: ButtonState::Pressed, window }));
}

#[allow(clippy::too_many_arguments)]
pub fn probar(
    mut r: ResMut<Menus>,
    mut commands: Commands,
    real: Res<Time<Real>>,
    virt: Res<Time<Virtual>>,
    (menu, paused, settings, bank): (Res<Menu>, Res<Paused>, Res<Settings>, Res<SoundBank>),
    mut ventanas: Query<(Entity, &mut Window, &CursorOptions), With<PrimaryWindow>>,
    (mut teclado, mut eventos, mut movido): (MessageWriter<KeyboardInput>, MessageWriter<WindowEvent>, MessageWriter<CursorMoved>),
    rows: Query<(&Row, &UiGlobalTransform)>,
    bars: Query<(&Bar, &ComputedNode, &UiGlobalTransform)>,
    roots: Query<&Node, (Without<ChildOf>, Without<MenuRoot>)>,
    mut vida: ResMut<PlayerHealth>,
    mut salir: MessageWriter<AppExit>,
) {
    let r = &mut *r;
    *vida = PlayerHealth::default();
    let ahora = real.elapsed_secs_f64();
    let Ok((id, mut ventana, cursor)) = ventanas.single_mut() else { return };
    let mut tecla = |k: KeyCode, state| {
        teclado.write(KeyboardInput { key_code: k, logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified), state, text: None, repeat: false, window: id });
    };
    if let Some(k) = r.suelta.take() {
        tecla(k, ButtonState::Released);
    }
    if std::mem::take(&mut r.clic) {
        eventos.write(WindowEvent::MouseButtonInput(MouseButtonInput { button: MouseButton::Left, state: ButtonState::Released, window: id }));
    }
    if menu.warming || ahora < r.listo {
        return;
    }
    let Some(&paso) = guion().get(r.i) else {
        if r.i == guion().len() {
            r.i += 1;
            let n = r.fallos;
            r.anota(n == 0, format!("RESULTADO: {n} fallos"));
            let _ = std::fs::create_dir_all("logs");
            let _ = std::fs::write("logs/menus.txt", &r.texto);
            salir.write(AppExit::Success);
        }
        return;
    };
    r.i += 1;
    r.listo = ahora + 0.25;
    match paso {
        Tecla(k) => {
            tecla(k, ButtonState::Pressed);
            r.suelta = Some(k);
        }
        Clic(item) => {
            let Some((_, at)) = rows.iter().find(|(x, _)| x.0 == item) else { return r.anota(false, format!("no está {item:?} para el clic")) };
            pulsa(&mut eventos, &mut movido, at.translation / ventana.scale_factor(), id);
            r.clic = true;
        }
        Barra(item, share) => {
            let Some((_, node, at)) = bars.iter().find(|(x, ..)| x.0 == item) else { return r.anota(false, format!("no está la barra de {item:?}")) };
            let at = (at.translation + Vec2::X * node.size().x * (share - 0.5)) / ventana.scale_factor();
            ventana.set_cursor_position(Some(at));
            pulsa(&mut eventos, &mut movido, at, id);
            r.clic = true;
        }
        Foto(nombre) => {
            use bevy::render::view::screenshot::{save_to_disk, Screenshot};
            let _ = std::fs::create_dir_all("logs");
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("logs/menus-{nombre}.png")));
            r.listo = ahora + 0.6;
        }
        En(pantalla, item) => {
            let bien = menu.screen() == pantalla && (item.is_none() || menu.selected() == item);
            r.anota(bien, format!("pantalla {:?}, marcado {:?}", menu.screen(), menu.selected()));
            let abierto = pantalla.is_some();
            let quieto = r.parado.is_none_or(|t| t == virt.elapsed_secs());
            r.anota(paused.active == abierto && virt.is_paused() == abierto && (!abierto || quieto), format!("juego {}", if virt.is_paused() { "parado" } else { "en marcha" }));
            r.parado = abierto.then(|| virt.elapsed_secs());
            r.anota(cursor.visible == abierto && (cursor.grab_mode == CursorGrabMode::None) == abierto, format!("ratón visible: {}", cursor.visible));
            // El marcador solo se esconde en la pantalla de inicio.
            let marcador = roots.iter().any(|n| n.display != Display::None);
            r.anota(marcador != menu.in_title(), format!("marcador a la vista: {marcador}"));
        }
        Calidad(q) => r.anota(settings.quality == q, format!("calidad {:?}", settings.quality)),
        Completa(si) => {
            let modo = !matches!(ventana.mode, WindowMode::Windowed);
            r.anota(modo == si && settings.fullscreen == si, format!("pantalla completa: {modo}, {} × {}", ventana.physical_width(), ventana.physical_height()));
        }
        Volumen(x) => r.anota((bank.volume().0 - x).abs() < 0.001 && settings.volume == bank.volume().0, format!("volumen {:?}", bank.volume())),
        Espera(s) => r.listo = ahora + s as f64,
        Hasta(item) => {
            if menu.selected() != Some(item) {
                tecla(KeyCode::ArrowDown, ButtonState::Pressed);
                r.suelta = Some(KeyCode::ArrowDown);
                r.i -= 1;
                r.listo = ahora + 0.08;
            }
        }
    }
    // Una opción que no existe dejaría esto dando vueltas.
    if ahora > 100.0 {
        r.anota(false, format!("atascado en el paso {}", r.i));
        r.i = guion().len();
    }
}
