//! Pantalla de inicio, pausa, controles y ajustes.
//!
//! Las pantallas van apiladas ([`Menu`]): abrir una la pone encima y Esc vuelve a la de debajo.
//! Mientras haya alguna abierta el juego está parado de verdad (tiempo virtual y de física, y los
//! sistemas con [`not_paused`](crate::hud::not_paused)) y el ratón queda libre; al cerrar la
//! última se vuelve a capturar. Se manejan con flechas e Intro o con el ratón; siempre hay una
//! opción marcada. El dibujo está en `crate::menu_view`.
//!
//! La pantalla de inicio sale en cuanto se abre la ventana, con la ciudad tapada mientras se
//! monta: el juego corre unos segundos sin hacer caso del teclado hasta que están los edificios y
//! la gente en su sitio, y entonces se para. Solo sale jugando, no en los modos automáticos
//! (`crate::modes`).
//!
//! Depuración: `OC_TITULO=0` entra directo al juego; `OC_PANTALLA=inicio|pausa|controles|ajustes|mcp|ciudades`
//! abre esa pantalla también en los modos automáticos, para capturas.

use crate::city::Card;
use crate::hud::{Clock, Paused};
use crate::quality::Quality;
use crate::savegame::{LoadGameRequest, SaveGameRequest, SaveOutcome};
use crate::settings::{Settings, MOUSE_RANGE};
use crate::shake::CameraShake;
use crate::sound::SoundBank;
use avian3d::prelude::{Physics, PhysicsTime};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::clipboard::Clipboard;
use bevy::prelude::*;
use gameplay::game::MenuOpen;
use gameplay::settings::{McpLevel, McpToken, MCP_PORTS};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use city_crosshair::ReticleColors;
use city_stream::{ActiveChunks, LayerTagged, LoadedParcels, ParcelCatalog, ParcelLayerRoot};
use std::ops::RangeInclusive;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Title,
    Pause,
    Controls,
    Settings,
    /// Ajustes del servidor MCP (`crate::mcp`).
    Mcp,
    /// Elegir ciudad.
    Cities,
}

/// Cada cosa que se puede marcar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// Inicio: cargar la partida guardada.
    Continue,
    NewGame,
    /// Pasear sin más (`crate::tourist`).
    Tourist,
    /// Pausa: seguir jugando.
    Resume,
    Save,
    Load,
    Cities,
    /// Una ciudad instalada: su puesto en [`Menu::cities`].
    City(usize),
    Controls,
    Settings,
    Quit,
    Back,
    Quality,
    Fullscreen,
    Volume,
    Mouse,
    InvertY,
    Shake,
    ActionCamera,
    ActionCameraIntensity,
    CrosshairColor,
    CrosshairOutline,
    CrosshairStyle,
    /// Abre sus ajustes.
    Mcp,
    McpActive,
    McpPort,
    McpLevel,
    /// Enseña que hay una clave, tapada, y la copia.
    McpToken,
    McpRenew,
}

impl Item {
    /// Las de los ajustes se cambian a izquierda y derecha.
    pub fn is_setting(self) -> bool {
        matches!(
            self,
            Item::Quality
                | Item::Fullscreen
                | Item::Volume
                | Item::Mouse
                | Item::InvertY
                | Item::Shake
                | Item::ActionCamera
                | Item::ActionCameraIntensity
                | Item::CrosshairColor
                | Item::CrosshairOutline
                | Item::CrosshairStyle
                | Item::McpActive
                | Item::McpPort
                | Item::McpLevel
        )
    }
}

/// Pantallas abiertas, de abajo arriba, con lo marcado en cada una.
#[derive(Resource, Debug, Default)]
pub struct Menu {
    stack: Vec<(Screen, usize)>,
    /// Hay una partida que continuar.
    pub can_continue: bool,
    /// Ciudades instaladas, con la abierta la primera.
    pub cities: Vec<Card>,
    /// Se está de turista: no hay partida que guardar.
    pub tourist: bool,
    /// La ciudad se está montando detrás de la pantalla de inicio.
    pub warming: bool,
    /// Resultado de guardar o cargar: texto y si ha ido bien.
    pub status: Option<(String, bool)>,
}

impl Menu {
    pub fn screen(&self) -> Option<Screen> {
        self.stack.last().map(|s| s.0)
    }

    pub fn is_open(&self) -> bool {
        !self.stack.is_empty()
    }

    /// Aún no se ha empezado a jugar.
    pub fn in_title(&self) -> bool {
        self.stack.first().is_some_and(|s| s.0 == Screen::Title)
    }

    pub fn items(&self) -> Vec<Item> {
        use Item::*;
        match self.screen() {
            None => vec![],
            Some(Screen::Title) => {
                let optional = [(self.can_continue, Continue), (true, NewGame), (true, Tourist), (self.cities.len() > 1, Cities)];
                optional.into_iter().filter(|o| o.0).map(|o| o.1).chain([Controls, Settings, Quit]).collect()
            }
            Some(Screen::Pause) if self.tourist => vec![Resume, Controls, Settings, Quit],
            Some(Screen::Pause) => vec![Resume, Save, Load, Controls, Settings, Quit],
            Some(Screen::Controls) => vec![Back],
            Some(Screen::Settings) => vec![
                Quality,
                Fullscreen,
                Volume,
                Mouse,
                InvertY,
                Shake,
                ActionCamera,
                ActionCameraIntensity,
                CrosshairColor,
                CrosshairOutline,
                CrosshairStyle,
                Mcp,
                Back,
            ],
            Some(Screen::Mcp) => vec![McpActive, McpPort, McpLevel, McpToken, McpRenew, Back],
            Some(Screen::Cities) => (0..self.cities.len()).map(City).chain([Back]).collect(),
        }
    }

    pub fn selected(&self) -> Option<Item> {
        self.items().get(self.stack.last()?.1).copied()
    }

    pub fn select(&mut self, item: Item) {
        if let (Some(i), Some(top)) = (self.items().iter().position(|x| *x == item), self.stack.last_mut()) {
            top.1 = i;
        }
    }

    /// Mueve la marca; de la última pasa a la primera.
    pub fn step(&mut self, by: isize) {
        let n = self.items().len() as isize;
        if let Some(top) = self.stack.last_mut() {
            top.1 = (top.1 as isize + by).rem_euclid(n) as usize;
        }
    }

    pub fn open(&mut self, screen: Screen) {
        self.status = None;
        self.stack.push((screen, 0));
    }

    /// Vuelve a la pantalla de debajo. De la pausa se vuelve al juego; de la de inicio no se sale.
    pub fn back(&mut self) {
        self.status = None;
        if self.screen() != Some(Screen::Title) {
            self.stack.pop();
        }
    }

    pub fn close(&mut self) {
        self.stack.clear();
        self.status = None;
        self.warming = false;
    }
}

/// Orden dentro del fotograma: lee el teclado antes que nadie.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MenuInputSet;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>()
            .init_resource::<Paused>()
            .init_resource::<MenuOpen>()
            .add_message::<crate::menu_view::Clicked>()
            .add_plugins(crate::menu_view::MenuViewPlugin)
            .add_systems(PreStartup, open_first)
            .add_systems(PreUpdate, (settle_world, input, freeze).chain().in_set(MenuInputSet).after(bevy::input::InputSystems).after(bevy::picking::PickingSystems::Last))
            .add_systems(PostUpdate, outcome);
    }
}

fn open_first(mut menu: ResMut<Menu>) {
    let asked = std::env::var("OC_PANTALLA").ok();
    let skip = std::env::var("OC_TITULO").is_ok_and(|v| v == "0");
    let first = match asked.as_deref() {
        Some("inicio") => &[Screen::Title][..],
        Some("pausa") => &[Screen::Pause],
        Some("controles") => &[Screen::Title, Screen::Controls],
        Some("ajustes") => &[Screen::Title, Screen::Settings],
        Some("mcp") => &[Screen::Title, Screen::Settings, Screen::Mcp],
        Some("ciudades") => &[Screen::Title, Screen::Cities],
        Some(other) => {
            warn!("OC_PANTALLA={other}: no existe; vale inicio, pausa, controles, ajustes, mcp o ciudades");
            &[]
        }
        None if skip || crate::tourist::asked() || crate::modes::automatic() => &[],
        None => &[Screen::Title],
    };
    if !first.is_empty() {
        menu.cities = crate::city::cards();
    }
    for s in first {
        menu.open(*s);
    }
    if menu.is_open() {
        menu.can_continue = crate::savegame::exists();
        menu.warming = true;
    }
}

/// Lo que se espera como poco y como mucho (s) a que la ciudad esté montada.
const WARM_S: (f32, f32) = (3.0, 15.0);

/// Deja de esperar cuando están los edificios que tocan. La gente y el tráfico salen antes.
fn settle_world(
    mut menu: ResMut<Menu>,
    time: Res<Time<Real>>,
    mut waited: Local<f32>,
    catalog: Option<Res<ParcelCatalog>>,
    active: Option<Res<ActiveChunks>>,
    loaded: Option<Res<LoadedParcels>>,
    untagged: Query<(), (With<ParcelLayerRoot>, Without<LayerTagged>)>,
    apart: Query<&ParcelLayerRoot, Without<city_render::batch::Batches>>,
    mut pace: ResMut<city_stream::Pace>,
    preparing: Option<Res<crate::quality::Preparing>>,
) {
    if !menu.warming {
        // También si el menú se cierra por otro lado: jugando, nunca al ritmo de la pantalla de carga.
        pace.set_if_neq(default());
        return;
    }
    *pace = city_stream::Pace::HIDDEN;
    // Un fotograma larguísimo al arrancar no cuenta como espera.
    *waited += time.delta_secs().min(0.1);
    let (Some(catalog), Some(active), Some(loaded)) = (catalog, active, loaded) else { return };
    let ready = preparing.is_none_or(|p| !p.busy()) && !loaded.0.is_empty() && untagged.is_empty() && !apart.iter().any(|r| matches!(r.layer, city_stream::ParcelLayer::Lod0 | city_stream::ParcelLayer::Lod1)) && catalog.0.iter().all(|(id, e)| !active.0.contains(&e.placement.owner_chunk()) || loaded.0.contains_key(id));
    if (*waited > WARM_S.0 && ready) || *waited > WARM_S.1 {
        info!("ciudad montada tras {:.1} s", *waited);
        menu.warming = false;
    }
}

/// Teclas que valen también con un menú abierto: sonido, sacudida y pantalla completa.
pub(crate) const GLOBAL_KEYS: [KeyCode; 7] = [KeyCode::KeyM, KeyCode::KeyK, KeyCode::F11, KeyCode::Equal, KeyCode::Minus, KeyCode::NumpadAdd, KeyCode::NumpadSubtract];

#[allow(clippy::too_many_arguments)]
fn input(
    mut menu: ResMut<Menu>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut motion: ResMut<AccumulatedMouseMotion>,
    mut clicks: MessageReader<crate::menu_view::Clicked>,
    mut settings: ResMut<Settings>,
    (mut bank, mut shake): (Option<ResMut<SoundBank>>, Option<ResMut<CameraShake>>),
    (mut save, mut load, mut exit): (MessageWriter<SaveGameRequest>, MessageWriter<LoadGameRequest>, MessageWriter<AppExit>),
    mut clock: Option<ResMut<Clock>>,
    mut commands: Commands,
    mut clipboard: Option<ResMut<Clipboard>>,
) {
    let pressed = |list: &[KeyCode]| list.iter().any(|k| keys.just_pressed(*k));
    let leave = pressed(&[KeyCode::Escape, KeyCode::KeyP]);
    if !menu.is_open() {
        if leave {
            menu.open(Screen::Pause);
            keys.clear_just_pressed(KeyCode::Escape);
        }
        clicks.clear();
        return;
    }
    let vertical = isize::from(pressed(&[KeyCode::ArrowDown, KeyCode::KeyS, KeyCode::Tab])) - isize::from(pressed(&[KeyCode::ArrowUp, KeyCode::KeyW]));
    let sideways = i32::from(pressed(&[KeyCode::ArrowRight, KeyCode::KeyD])) - i32::from(pressed(&[KeyCode::ArrowLeft, KeyCode::KeyA]));
    let enter = pressed(&[KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]);
    const SHIFTS: [KeyCode; 2] = [KeyCode::ShiftLeft, KeyCode::ShiftRight];
    let far = keys.any_pressed(SHIFTS);

    // Lo que toque el menú no llega al juego: ni al cerrar la pausa con Esc se suelta el ratón,
    // ni un clic en «Continuar» dispara, ni F5 en la pantalla de inicio pisa la partida.
    // Mayús se mantiene pulsada en el puerto: si se soltara aquí, solo valdría el primer paso.
    let port = menu.selected() == Some(Item::McpPort);
    let allowed = |k: &KeyCode| GLOBAL_KEYS.contains(k) || (!menu.in_title() && matches!(k, KeyCode::F5 | KeyCode::F9)) || (port && SHIFTS.contains(k));
    let taken: Vec<KeyCode> = keys.get_pressed().chain(keys.get_just_pressed()).filter(|k| !allowed(k)).copied().collect();
    for k in taken {
        keys.reset(k);
    }
    mouse.reset_all();
    motion.delta = Vec2::ZERO;

    let mut change = |menu: &mut Menu, item: Item, to: Change| {
        menu.status = None;
        let by = if let Change::Step(by) = to { by } else { 0 };
        match item {
            Item::Quality => settings.quality = Quality::ALL[(settings.quality as i32 + by).rem_euclid(3) as usize],
            Item::Fullscreen => settings.fullscreen = !settings.fullscreen,
            Item::InvertY => settings.invert_y = !settings.invert_y,
            Item::Mouse => settings.mouse = slide(settings.mouse, to, 0.1, MOUSE_RANGE),
            Item::Volume => {
                if let Some(bank) = &mut bank {
                    let v = bank.volume().0;
                    bank.set_volume(slide(v, to, 0.05, 0.0..=1.0), false);
                }
            }
            Item::Shake => {
                if let Some(shake) = &mut shake {
                    // Sin aviso: el valor se ve en la fila.
                    let _ = shake.toggle();
                }
            }
            Item::ActionCamera => settings.action_camera = !settings.action_camera,
            Item::ActionCameraIntensity => {
                settings.action_camera_intensity = if by < 0 {
                    settings.action_camera_intensity.previous()
                } else {
                    settings.action_camera_intensity.next()
                };
            }
            Item::CrosshairColor => {
                settings.crosshair_color = if by < 0 {
                    ReticleColors::previous_index(settings.crosshair_color)
                } else {
                    ReticleColors::next_index(settings.crosshair_color)
                };
            }
            Item::CrosshairOutline => settings.crosshair_outline = !settings.crosshair_outline,
            Item::CrosshairStyle => {
                settings.crosshair_style = if by < 0 {
                    settings.crosshair_style.previous()
                } else {
                    settings.crosshair_style.next()
                };
            }
            Item::McpActive => settings.mcp_active = !settings.mcp_active,
            Item::McpPort => settings.mcp_port = (i32::from(settings.mcp_port) + by * if far { 100 } else { 1 }).clamp(i32::from(*MCP_PORTS.start()), i32::from(*MCP_PORTS.end())) as u16,
            // Sin dar la vuelta: del primero no se pasa a administrador por una flecha de más.
            Item::McpLevel => settings.mcp_level = McpLevel::ALL[(settings.mcp_level as i32 + by).clamp(0, McpLevel::ALL.len() as i32 - 1) as usize],
            _ => {}
        }
    };

    let mut activate = None;
    for c in clicks.read() {
        match *c {
            crate::menu_view::Clicked::Hover(item) => menu.select(item),
            crate::menu_view::Clicked::Press(item) => {
                menu.select(item);
                activate = Some(item);
            }
            crate::menu_view::Clicked::Step(item, by) => {
                menu.select(item);
                change(&mut menu, item, Change::Step(by));
            }
            crate::menu_view::Clicked::Set(item, share) => {
                menu.select(item);
                change(&mut menu, item, Change::To(share));
            }
        }
    }
    if vertical != 0 {
        menu.step(vertical);
    }
    if let Some(item) = menu.selected().filter(|i| sideways != 0 && i.is_setting()) {
        change(&mut menu, item, Change::Step(sideways));
    }
    if leave {
        menu.back();
        return;
    }
    if enter {
        activate = menu.selected();
    }
    match activate {
        Some(Item::Continue | Item::Load) => {
            // Se cierra cuando conste que ha cargado (`outcome`).
            load.write(LoadGameRequest);
        }
        Some(item @ (Item::NewGame | Item::Tourist)) => {
            if item == Item::Tourist {
                commands.init_resource::<crate::tourist::Tourist>();
            }
            // La partida guardada se queda como está hasta que se guarde encima.
            if let Some(clock) = &mut clock {
                **clock = Clock::default();
            }
            menu.close();
        }
        Some(Item::Resume) => menu.close(),
        Some(Item::Save) => {
            save.write(SaveGameRequest);
        }
        Some(Item::Cities) => menu.open(Screen::Cities),
        Some(Item::City(i)) => match menu.cities.get(i).cloned() {
            // La primera es la abierta.
            Some(_) if i == 0 => menu.back(),
            // Se abre volviendo a arrancar: así no queda nada de la anterior.
            Some(c) if c.works => match crate::city::choose(&c.id) {
                Ok(()) => {
                    exit.write(AppExit::Success);
                }
                Err(e) => {
                    error!("no se pudo apuntar la ciudad elegida: {e}");
                    menu.status = Some(("No se ha podido cambiar de localidad".into(), false));
                }
            },
            Some(c) => menu.status = Some((c.about, false)),
            None => {}
        },
        Some(Item::Controls) => menu.open(Screen::Controls),
        Some(Item::Settings) => menu.open(Screen::Settings),
        Some(Item::Mcp) => menu.open(Screen::Mcp),
        Some(Item::McpToken) => {
            let copied = settings.mcp_token.map(|t| clipboard.as_mut().is_some_and(|c| c.set_text(t.to_hex()).is_ok()));
            menu.status = Some(match copied {
                None => ("Aún no hay token: se crea al encender el servidor".into(), false),
                Some(true) => ("Token copiado al portapapeles".into(), true),
                Some(false) => ("No se ha podido usar el portapapeles".into(), false),
            });
        }
        Some(Item::McpRenew) => {
            menu.status = Some(match McpToken::random() {
                Some(t) => {
                    settings.mcp_token = Some(t);
                    ("Token nuevo: el de antes ya no vale".into(), true)
                }
                None => ("No se ha podido crear: sigue valiendo el de antes".into(), false),
            });
        }
        Some(Item::Back) => menu.back(),
        Some(Item::Quit) => {
            exit.write(AppExit::Success);
        }
        // Intro en el volumen, el ratón, el puerto o el nivel no hace nada: van con las flechas o la barra.
        Some(item @ (Item::Quality | Item::Fullscreen | Item::InvertY | Item::Shake | Item::ActionCamera | Item::ActionCameraIntensity | Item::CrosshairColor | Item::CrosshairOutline | Item::CrosshairStyle | Item::McpActive)) => {
            change(&mut menu, item, Change::Step(1))
        }
        Some(Item::Volume | Item::Mouse | Item::McpPort | Item::McpLevel) | None => {}
    }
}

#[derive(Debug, Clone, Copy)]
enum Change {
    Step(i32),
    /// Punto de la barra, de 0 a 1.
    To(f32),
}

/// Cambia un valor en pasos de `size` dentro de `range`, sin arrastrar decimales.
fn slide(value: f32, change: Change, size: f32, range: RangeInclusive<f32>) -> f32 {
    let (lo, hi) = range.into_inner();
    let steps = match change {
        Change::Step(by) => (value / size).round() + by as f32,
        Change::To(share) => ((lo + share * (hi - lo)) / size).round(),
    };
    ((steps * size * 100.0).round() / 100.0).clamp(lo, hi)
}

/// Para y suelta el tiempo y el ratón cuando se abre o se cierra el menú.
fn freeze(
    menu: Res<Menu>,
    (mut paused, mut open): (ResMut<Paused>, ResMut<MenuOpen>),
    mut was_open: Local<bool>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut physics_time: ResMut<Time<Physics>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let stop = menu.is_open() && !menu.warming;
    if paused.active != stop {
        paused.active = stop;
        if stop {
            virtual_time.pause();
            physics_time.pause();
        } else {
            virtual_time.unpause();
            physics_time.unpause();
        }
        info!("{}", if stop { "menú abierto: juego parado" } else { "juego en marcha" });
    }
    open.0 = menu.is_open();
    if *was_open != menu.is_open() {
        *was_open = menu.is_open();
        if let Ok(mut c) = cursor.single_mut() {
            c.grab_mode = if *was_open { CursorGrabMode::None } else { CursorGrabMode::Locked };
            c.visible = *was_open;
        }
    }
}

/// Tras guardar o cargar: el resultado se ve en el menú y, si ha cargado, se vuelve al juego.
fn outcome(mut menu: ResMut<Menu>, mut done: MessageReader<SaveOutcome>) {
    for o in done.read() {
        if !menu.is_open() {
            continue;
        }
        if o.loaded && o.ok {
            menu.close();
        } else {
            menu.status = Some((o.text.clone(), o.ok));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(s: Screen) -> Menu {
        let card = |id: &str| Card { id: id.into(), name: id.into(), about: String::new(), works: true };
        let mut m = Menu { cities: vec![card("una"), card("otra")], ..default() };
        m.open(s);
        m
    }

    #[test]
    fn going_in_and_back_keeps_the_place() {
        let mut m = open(Screen::Pause);
        m.select(Item::Settings);
        m.open(Screen::Settings);
        assert_eq!((m.screen(), m.selected()), (Some(Screen::Settings), Some(Item::Quality)));
        m.back();
        assert_eq!((m.screen(), m.selected()), (Some(Screen::Pause), Some(Item::Settings)));
        m.back();
        assert!(!m.is_open());
    }

    #[test]
    fn the_title_cannot_be_left_with_escape() {
        let mut m = open(Screen::Title);
        m.back();
        assert_eq!(m.screen(), Some(Screen::Title));
        m.open(Screen::Controls);
        assert!(m.in_title());
        m.back();
        assert_eq!(m.screen(), Some(Screen::Title));
    }

    #[test]
    fn there_is_always_something_selected_and_it_wraps() {
        for s in [Screen::Title, Screen::Pause, Screen::Controls, Screen::Settings, Screen::Mcp, Screen::Cities] {
            let mut m = open(s);
            let n = m.items().len();
            let first = m.selected().expect("algo marcado");
            m.step(-1);
            assert_eq!(m.selected(), m.items().last().copied());
            m.step(1);
            assert_eq!(m.selected(), Some(first));
            for _ in 0..n {
                m.step(1);
                assert!(m.selected().is_some());
            }
            assert_eq!(m.selected(), Some(first));
        }
    }

    #[test]
    fn continue_needs_a_saved_game() {
        let mut m = open(Screen::Title);
        assert_eq!(m.items()[0], Item::NewGame);
        assert!(!m.items().contains(&Item::Continue));
        m.can_continue = true;
        assert_eq!(m.selected(), Some(Item::Continue));
    }

    #[test]
    fn a_tourist_has_nothing_to_save() {
        let mut m = open(Screen::Title);
        assert!(m.items().contains(&Item::Tourist));
        m.close();
        m.tourist = true;
        m.open(Screen::Pause);
        assert_eq!(m.items(), [Item::Resume, Item::Controls, Item::Settings, Item::Quit]);
    }

    #[test]
    fn cities_are_offered_only_when_there_is_a_choice() {
        let mut m = open(Screen::Title);
        assert!(m.items().contains(&Item::Cities));
        m.open(Screen::Cities);
        assert_eq!(m.items(), [Item::City(0), Item::City(1), Item::Back]);
        m.back();
        m.cities.truncate(1);
        assert!(!m.items().contains(&Item::Cities));
    }

    #[test]
    fn sliders_move_in_clean_steps_and_stop_at_the_ends() {
        let step = |v, by, size, range| slide(v, Change::Step(by), size, range);
        assert_eq!(step(0.8, 1, 0.05, 0.0..=1.0), 0.85);
        assert_eq!(step(0.98, 1, 0.05, 0.0..=1.0), 1.0);
        assert_eq!(step(0.0, -1, 0.05, 0.0..=1.0), 0.0);
        assert_eq!(step(3.0, 1, 0.1, MOUSE_RANGE), 3.0);
        assert_eq!((0..12).fold(1.0, |v, _| step(v, -1, 0.1, MOUSE_RANGE)), 0.2);
        // Con el ratón, sobre la barra.
        assert_eq!(slide(0.8, Change::To(0.0), 0.1, MOUSE_RANGE), 0.2);
        assert_eq!(slide(0.8, Change::To(0.52), 0.05, 0.0..=1.0), 0.5);
        assert_eq!(slide(0.8, Change::To(1.0), 0.1, MOUSE_RANGE), 3.0);
    }

    /// Las teclas de verdad, por el sistema entero.
    #[test]
    fn keyboard_drives_the_screens_and_the_game_does_not_hear_it() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Menu>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Settings>()
            .add_message::<crate::menu_view::Clicked>()
            .add_message::<SaveGameRequest>()
            .add_message::<LoadGameRequest>()
            .add_systems(Update, input);
        fn tap(app: &mut App, k: KeyCode) {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(k);
            app.update();
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset(k);
        }
        let screen = |app: &App| app.world().resource::<Menu>().screen();
        tap(&mut app, KeyCode::Escape);
        assert_eq!(screen(&app), Some(Screen::Pause));
        tap(&mut app, KeyCode::ArrowUp);
        tap(&mut app, KeyCode::ArrowUp);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(screen(&app), Some(Screen::Settings));
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(app.world().resource::<Settings>().quality, Quality::Medium);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        assert!(app.world().resource::<Settings>().fullscreen);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyW);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.update();
        assert!(!app.world().resource::<ButtonInput<KeyCode>>().pressed(KeyCode::KeyW));
        assert!(!app.world().resource::<ButtonInput<MouseButton>>().pressed(MouseButton::Left));
        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::Escape);
        assert_eq!(screen(&app), None);
        // En la pausa, F5 llega al guardado; en la pantalla de inicio, no.
        for (first, heard) in [(Screen::Pause, true), (Screen::Title, false)] {
            app.world_mut().resource_mut::<Menu>().close();
            app.world_mut().resource_mut::<Menu>().open(first);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F5);
            app.update();
            assert_eq!(app.world().resource::<ButtonInput<KeyCode>>().just_pressed(KeyCode::F5), heard);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset(KeyCode::F5);
        }
    }

    #[test]
    fn keyboard_changes_action_camera_settings() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Menu>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Settings>()
            .add_message::<crate::menu_view::Clicked>()
            .add_message::<SaveGameRequest>()
            .add_message::<LoadGameRequest>()
            .add_systems(Update, input);
        fn tap(app: &mut App, k: KeyCode) {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(k);
            app.update();
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset(k);
        }
        app.world_mut().resource_mut::<Menu>().open(Screen::Settings);
        for _ in 0..6 {
            tap(&mut app, KeyCode::ArrowDown);
        }
        assert_eq!(app.world().resource::<Menu>().selected(), Some(Item::ActionCamera));
        assert!(app.world().resource::<Settings>().action_camera);
        tap(&mut app, KeyCode::Enter);
        assert!(!app.world().resource::<Settings>().action_camera);
        tap(&mut app, KeyCode::ArrowLeft);
        assert!(app.world().resource::<Settings>().action_camera);
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(app.world().resource::<Menu>().selected(), Some(Item::ActionCameraIntensity));
        assert_eq!(app.world().resource::<Settings>().action_camera_intensity, city_feel::DriveCamIntensity::Normal);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(app.world().resource::<Settings>().action_camera_intensity, city_feel::DriveCamIntensity::Marked);
        tap(&mut app, KeyCode::ArrowLeft);
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(app.world().resource::<Settings>().action_camera_intensity, city_feel::DriveCamIntensity::Soft);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(app.world().resource::<Settings>().action_camera_intensity, city_feel::DriveCamIntensity::Normal);
    }

    #[test]
    fn keyboard_changes_the_mcp_settings() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Menu>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Settings>()
            .add_message::<crate::menu_view::Clicked>()
            .add_message::<SaveGameRequest>()
            .add_message::<LoadGameRequest>()
            .add_systems(Update, input);
        fn tap(app: &mut App, k: KeyCode) {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(k);
            app.update();
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset(k);
        }
        let now = |app: &App| *app.world().resource::<Settings>();
        let said = |app: &App| app.world().resource::<Menu>().status.clone();
        app.world_mut().resource_mut::<Menu>().open(Screen::Settings);
        app.world_mut().resource_mut::<Menu>().select(Item::Mcp);
        tap(&mut app, KeyCode::Enter);
        assert_eq!((app.world().resource::<Menu>().screen(), app.world().resource::<Menu>().selected()), (Some(Screen::Mcp), Some(Item::McpActive)));
        tap(&mut app, KeyCode::Enter);
        assert!(now(&app).mcp_active);
        // El puerto: de uno en uno o, con Mayús mantenida, de cien en cien, sin salirse.
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(now(&app).mcp_port, 38474);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ShiftLeft);
        tap(&mut app, KeyCode::ArrowLeft);
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(now(&app).mcp_port, 38274);
        app.world_mut().resource_mut::<Settings>().mcp_port = 1030;
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(now(&app).mcp_port, 1024);
        app.world_mut().resource_mut::<Settings>().mcp_port = 65500;
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(now(&app).mcp_port, 65535);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset(KeyCode::ShiftLeft);
        // El nivel no da la vuelta.
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(now(&app).mcp_level, McpLevel::Read);
        (0..5).for_each(|_| tap(&mut app, KeyCode::ArrowRight));
        assert_eq!(now(&app).mcp_level, McpLevel::Admin);
        // Copiar sin token lo explica; crear otro lo cambia y nunca lo enseña.
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        assert!(said(&app).is_some_and(|s| !s.1));
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        let token = now(&app).mcp_token.expect("token nuevo");
        assert!(said(&app).is_some_and(|s| s.1 && !s.0.contains(&token.to_hex())));
        tap(&mut app, KeyCode::Enter);
        assert_ne!(now(&app).mcp_token, Some(token));
        tap(&mut app, KeyCode::Escape);
        assert_eq!(app.world().resource::<Menu>().selected(), Some(Item::Mcp));
    }

    #[test]
    fn keyboard_changes_crosshair_settings() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Menu>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<Settings>()
            .add_message::<crate::menu_view::Clicked>()
            .add_message::<SaveGameRequest>()
            .add_message::<LoadGameRequest>()
            .add_systems(Update, input);
        fn tap(app: &mut App, k: KeyCode) {
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(k);
            app.update();
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset(k);
        }
        app.world_mut().resource_mut::<Menu>().open(Screen::Settings);
        // Calidad, Pantalla, Volumen, Ratón, Invertir, Sacudida, Cámara, Intensidad → Color de la mira.
        for _ in 0..8 {
            tap(&mut app, KeyCode::ArrowDown);
        }
        assert_eq!(app.world().resource::<Menu>().selected(), Some(Item::CrosshairColor));
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(app.world().resource::<Settings>().crosshair_color, 1);
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(app.world().resource::<Settings>().crosshair_color, 0);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        assert!(!app.world().resource::<Settings>().crosshair_outline);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::ArrowRight);
        assert_eq!(
            app.world().resource::<Settings>().crosshair_style,
            city_crosshair::ReticleBehaviour::ClassicStatic
        );
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(
            app.world().resource::<Settings>().crosshair_style,
            city_crosshair::ReticleBehaviour::Dynamic
        );
    }
}
