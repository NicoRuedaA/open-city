//! HUD y menús (MVP GTA punto 7, 2026-12-20): minimapa, vida, arma y
//! munición, pausa con menú y guardado/carga de partida.
//!
//! - **Marcador** (Nico, 2026-12-24, al estilo de los GTA clásicos): hora y
//!   estrellas arriba a la izquierda, dinero y arma con sus balas arriba a la
//!   derecha, chaleco, vida y minimapa redondo (`crate::minimap`) abajo a la
//!   izquierda. Cifras e iconos propios (`crate::digits`, `tools/ui`). Las
//!   medidas son para 1080 de alto y crecen con la ventana (`scale_ui`).
//! - **Hora**: empieza a las 13:45 y corre a un minuto por segundo; con ella
//!   anochece y amanece (`crate::weather`).
//! - **Dinero**: se gana escapando de la policía (`crate::pursuit`) y con los
//!   encargos (`crate::missions`); se gasta en el taller y la armería
//!   (`crate::shop`).
//! - **Chaleco**: 100 puntos que se gastan antes que la vida, menos en las
//!   caídas. Vuelve entero al reaparecer.
//! - **Vida** (no existía): 100 puntos. Daño por explosión cercana (menos
//!   dentro del coche), caída fuerte, atropello de un coche del tráfico y
//!   choque conduciendo (según la salud de la carrocería). Regenera
//!   despacio tras 7 s sin daño; a 0 reapareces en el punto de arranque
//!   con la alerta a 0. Velo rojo al recibir daño y con vida baja.
//! - **Munición** (no existía; era infinita sin cargador): cargador por
//!   arma (lanzamisiles 1, rifle 30, pistola 12), recarga automática al
//!   vaciarse o con T. La reserva se compra en la armería; con todas las
//!   armas (`OC_ARMAS=1` y las demos) no se acaba y se ve `/∞`.
//!   La R sigue siendo apuntar, por eso recargar no va en la R.
//! - **Pausa** (Esc o P): menú con Continuar, Guardar, Cargar y Salir al
//!   escritorio (ratón o flechas + Intro). El juego se congela de verdad:
//!   tiempo virtual y de física parados y sistemas de juego sin correr
//!   (`not_paused`); solo viven el menú, la captura y el streaming.
//! - **Guardado/carga** (F5/F9 o menú): `saves/partida.json` con posición
//!   y orientación (yaw/pitch de cámara), vida, arma y cargadores, nivel
//!   de búsqueda y última posición denunciada. El daño de edificios lo
//!   sigue guardando el `ChunkSave` existente (`saves/chunk_*.ocsv`): el
//!   mismo F5/F9 o el menú disparan los dos guardados. También van la hora,
//!   el dinero y el chaleco (partidas viejas: los del arranque). Si guardas
//!   conduciendo, al cargar apareces a pie junto a tu coche. También se
//!   guarda el último coche que has conducido, con sus golpes y mejoras
//!   ([`SavedCar`]); taxi, autobús y coches quemados, no.
//!
//! La fuente por defecto de Bevy no trae acentos ni ñ (se ven cajitas,
//! comprobado en captura; ya pasaba con avisos antiguos): los textos
//! visibles de este HUD van en ASCII («Plaza Espana», «busqueda»).
//!
//! Depuración declarada: `OC_HUD_DEMO=1` deja vida 72, rifle con 24 balas
//! a los 2 s (capturas); `OC_HUD_DEMO=pause` además abre la pausa a los
//! 4 s; `OC_HUD_DEMO=save-test` guarda un estado A, lo cambia a B, carga
//! y registra si vuelve A (prueba real de guardado/carga en el log).

use crate::blast::Wreck;
use crate::driving::VehicleDamage;
use crate::missions::{BestLap, Mission};
use crate::player::{Driving, MainCamera, Notice};
use crate::digits::{spawn_digits, Digits};
use crate::minimap::{spawn_minimap, MapMaterial};
use crate::police::RespawnPoint;
use crate::roadblock::Punctured;
use crate::shop::{fit, Parts, Tuned, MAX_PART};
use crate::traffic::{park_car, AiCar, CarLook, CarLooks};
use crate::weapon::{Ammo, Explosion, GripState, WeaponKind, MAX_RESERVE};
use crate::witness::Alert;
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{handling::HandlingStyle, Vehicle, VehicleSpec};
use std::collections::HashMap;
use std::path::PathBuf;

pub const MAX_HEALTH: f32 = 100.0;
pub const MAX_ARMOR: f32 = 100.0;
/// Alto de ventana para el que están dadas las medidas (px).
const DESIGN_HEIGHT: f32 = 1080.0;
/// Margen a los bordes de la ventana (px).
const MARGIN: f32 = 34.0;

#[derive(Resource, Debug, Clone, Copy)]
pub struct PlayerHealth {
    pub hp: f32,
    /// Chaleco: se gasta antes que la vida.
    pub armor: f32,
    /// Segundos desde el último daño (para regenerar y el velo rojo).
    pub since_damage_s: f32,
}

impl Default for PlayerHealth {
    fn default() -> Self {
        Self {
            hp: MAX_HEALTH,
            armor: MAX_ARMOR,
            since_damage_s: 99.0,
        }
    }
}

/// Dinero del jugador.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wallet(pub u32);

impl Default for Wallet {
    fn default() -> Self {
        Self(250)
    }
}

/// Hora del juego, en segundos desde medianoche.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Clock(pub f32);

impl Default for Clock {
    fn default() -> Self {
        Self(13.75 * 3600.0)
    }
}

impl Clock {
    /// Como la escribe el marcador: `01:45 pm`.
    fn text(self) -> String {
        let minutes = (self.0 / 60.0) as u32 % (24 * 60);
        let (hour, half) = (minutes / 60, if minutes < 12 * 60 { "am" } else { "pm" });
        format!("{:02}:{:02} {half}", (hour + 11) % 12 + 1, minutes % 60)
    }
}

/// Pausa activa y opción del menú seleccionada.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Paused {
    pub active: bool,
    pub selected: usize,
}

/// Condición para los sistemas de juego: no corren en pausa. Sin recurso
/// (bench) no hay pausa y corren siempre.
pub fn not_paused(paused: Option<Res<Paused>>) -> bool {
    paused.is_none_or(|p| !p.active)
}

pub fn is_paused(paused: &Option<Res<Paused>>) -> bool {
    paused.as_ref().is_some_and(|p| p.active)
}

/// Petición de guardar/cargar partida (menú de pausa). La escucha este
/// módulo (jugador) y `main` (ChunkSave de edificios).
#[derive(Message, Debug, Clone, Copy)]
pub struct SaveGameRequest;
#[derive(Message, Debug, Clone, Copy)]
pub struct LoadGameRequest;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerHealth>()
            .init_resource::<Paused>()
            .init_resource::<Wallet>()
            .init_resource::<Clock>()
            .init_resource::<MyCar>()
            .init_resource::<BestLap>()
            .init_resource::<Mission>()
            .add_plugins((crate::digits::DigitsPlugin, crate::minimap::MinimapPlugin))
            .init_resource::<crate::shake::CameraShake>()
            .add_message::<Notice>()
            .add_message::<crate::people::PlayerHurt>()
            .add_message::<SaveGameRequest>()
            .add_message::<LoadGameRequest>()
            .add_systems(Startup, spawn_hud)
            .add_systems(
                Update,
                (
                    pause_input,
                    apply_pause,
                    remember_car,
                    save_load,
                    health_system.after(crate::weapon::ExplosionSet),
                    hud_update,
                    scoreboard,
                    scale_ui,
                    hud_demo,
                )
                    .chain(),
            );
    }
}

// ---------------------------------------------------------------- HUD base

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum HudText {
    MenuSummary,
    MenuStatus,
    MenuShake,
    /// Velocidad y estado del vehículo; oculto a pie.
    Speed,
    /// Controles de lo que se está haciendo.
    Hints,
}

/// Cifras del marcador.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Figure {
    Clock,
    Money,
    Ammo,
    Armor,
    Health,
    Speed,
}
/// Dibujo del arma en la mano.
#[derive(Component)]
struct WeaponIcon;
#[derive(Component)]
struct DamageVignette;
#[derive(Component)]
struct PauseMenu;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Resume,
    Save,
    Load,
    Quit,
    Shake,
}
#[derive(Component)]
struct MenuButton(MenuAction);

/// Fuente del juego: la Fira Mono completa en lugar del recorte que trae
/// Bevy, que no tiene tildes ni eñes. Vale para todos los textos.
pub fn spanish_font(app: &mut App) {
    let font = Font::from_bytes(include_bytes!("../../../assets/fonts/FiraMono-Regular.ttf").to_vec());
    let _ = app.world_mut().resource_mut::<Assets<Font>>().insert(AssetId::default(), font);
}

fn text_node(s: &str, size: f32, color: Color) -> (Text, TextFont, TextColor) {
    (
        Text::new(s),
        TextFont {
            font_size: bevy::text::FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

const HEALTH_RED: Color = Color::srgb(0.84, 0.03, 0.03);
const MONEY_GREEN: Color = Color::srgb(0.25, 0.52, 0.19);
const PANEL_BG: Color = Color::srgba(0.04, 0.06, 0.09, 0.78);
const PANEL_BORDER: Color = Color::srgba(1.0, 1.0, 1.0, 0.22);

fn spawn_hud(mut commands: Commands, assets: Res<AssetServer>, mut maps: ResMut<Assets<MapMaterial>>) {
    // Capturas limpias de comparación con foto: `OC_HIDE_HUD=1`.
    if std::env::var_os("OC_HIDE_HUD").is_some() {
        return;
    }
    // Velo rojo de daño, bajo el menú pero sobre el juego.
    commands.spawn((
        DamageVignette,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.55, 0.02, 0.02, 0.0)),
        ZIndex(10),
    ));
    let corner = |node: Node| (Node { position_type: PositionType::Absolute, flex_direction: FlexDirection::Column, ..node }, ZIndex(20));
    let (edge, icon) = (Val::Px(MARGIN), |file: &'static str, size: f32| (ImageNode::new(assets.load(file)), Node { width: Val::Px(size), height: Val::Px(size), ..default() }));
    // Arriba a la izquierda: hora y estrellas de búsqueda.
    commands.spawn(corner(Node { left: edge, top: edge, row_gap: Val::Px(4.0), ..default() })).with_children(|p| {
        spawn_digits(p, &assets, Figure::Clock, 36.0, 8);
        crate::wanted::spawn_stars(p, &assets);
    });
    // Arriba a la derecha: dinero, arma y balas.
    commands.spawn(corner(Node { right: edge, top: edge, row_gap: Val::Px(9.0), align_items: AlignItems::FlexEnd, ..default() })).with_children(|p| {
        spawn_digits(p, &assets, Figure::Money, 40.0, 10);
        p.spawn((WeaponIcon, icon("ui/pistol.png", 126.0)));
        spawn_digits(p, &assets, Figure::Ammo, 32.0, 8);
    });
    // Abajo a la izquierda: chaleco y vida sobre el mapa.
    commands.spawn(corner(Node { left: edge, bottom: edge, row_gap: Val::Px(8.0), ..default() })).with_children(|p| {
        p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(5.0), ..default() }).with_children(|row| {
            row.spawn(icon("ui/escudo.png", 40.0));
            spawn_digits(row, &assets, Figure::Armor, 38.0, 3);
            let (mut heart, node) = icon("ui/corazon.png", 40.0);
            heart.color = HEALTH_RED;
            row.spawn((heart, Node { margin: UiRect::left(Val::Px(8.0)), ..node }));
            spawn_digits(row, &assets, Figure::Health, 38.0, 3);
        });
        spawn_minimap(p, &assets, &mut maps);
    });
    // Abajo a la derecha: velocidad (al conducir) sobre los controles, cada una en su pastilla
    // oscura para que se lean sobre la piedra clara.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(MARGIN),
                bottom: Val::Px(MARGIN),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ZIndex(20),
        ))
        .with_children(|p| {
            spawn_digits(p, &assets, Figure::Speed, 52.0, 8);
            for (marker, size, color) in [(HudText::Speed, 17.0, Color::srgb(0.96, 0.96, 0.93)), (HudText::Hints, 15.0, Color::srgba(1.0, 1.0, 1.0, 0.85))] {
                p.spawn((
                    marker,
                    text_node("", size, color),
                    TextLayout::linebreak(LineBreak::NoWrap),
                    Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)), border_radius: BorderRadius::all(Val::Px(7.0)), ..default() },
                    BackgroundColor(PANEL_BG),
                ));
            }
        });
    spawn_pause_menu(&mut commands);
}

// ------------------------------------------------------------------ pausa

const MENU_ACTIONS: [(MenuAction, &str); 5] = [
    (MenuAction::Resume, "Continuar"),
    (MenuAction::Save, "Guardar partida  (F5)"),
    (MenuAction::Load, "Cargar partida  (F9)"),
    (MenuAction::Shake, ""),
    (MenuAction::Quit, "Salir al escritorio"),
];

fn spawn_pause_menu(commands: &mut Commands) {
    commands
        .spawn((
            PauseMenu,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.62)),
            Visibility::Hidden,
            ZIndex(50),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(400.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(22.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.07, 0.10, 0.94)),
                BorderColor::all(PANEL_BORDER),
            ))
            .with_children(|p| {
                p.spawn(text_node("PAUSA", 34.0, Color::srgb(0.97, 0.97, 0.95)));
                p.spawn((
                    HudText::MenuSummary,
                    text_node("", 15.0, Color::srgba(1.0, 1.0, 1.0, 0.75)),
                ));
                for (action, label) in MENU_ACTIONS {
                    p.spawn((
                        MenuButton(action),
                        bevy::ui_widgets::Button,
                        bevy::ui_widgets::ActivateOnPress,
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(11.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.07)),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.16)),
                    ))
                    .with_children(|b| {
                        let mut text = b.spawn(text_node(label, 20.0, Color::srgb(0.96, 0.96, 0.94)));
                        if action == MenuAction::Shake {
                            text.insert(HudText::MenuShake);
                        }
                    });
                }
                p.spawn((
                    HudText::MenuStatus,
                    text_node("", 14.0, Color::srgb(0.65, 0.9, 0.65)),
                ));
                p.spawn(text_node(
                    "Esc/P continuar - flechas/Intro/ratón",
                    13.0,
                    Color::srgba(1.0, 1.0, 1.0, 0.55),
                ));
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn pause_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut paused: ResMut<Paused>,
    mut buttons: Query<(
        &MenuButton,
        Option<&bevy::picking::hover::Hovered>,
        Option<&bevy::ui::Pressed>,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    mut prev_pressed: Local<Option<MenuAction>>,
    mut save_req: MessageWriter<SaveGameRequest>,
    mut load_req: MessageWriter<LoadGameRequest>,
    mut exit: MessageWriter<AppExit>,
    mut shake: ResMut<crate::shake::CameraShake>,
    mut notice: MessageWriter<Notice>,
) {
    if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP) {
        paused.active = !paused.active;
        if paused.active {
            paused.selected = 0;
        }
        return;
    }
    if !paused.active {
        return;
    }
    let n = MENU_ACTIONS.len();
    if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) {
        paused.selected = (paused.selected + 1) % n;
    }
    if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) {
        paused.selected = (paused.selected + n - 1) % n;
    }
    let mut activate: Option<MenuAction> = None;
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        activate = Some(MENU_ACTIONS[paused.selected].0);
    }
    let mut pressed_now: Option<MenuAction> = None;
    for (button, hovered, pressed, mut bg, mut border) in &mut buttons {
        let i = MENU_ACTIONS
            .iter()
            .position(|(a, _)| *a == button.0)
            .unwrap_or(0);
        if hovered.is_some_and(|h| h.0) {
            paused.selected = i;
        }
        if pressed.is_some() {
            pressed_now = Some(button.0);
            if *prev_pressed != Some(button.0) {
                activate = Some(button.0);
            }
        }
        let selected = paused.selected == i;
        bg.0 = if selected {
            Color::srgba(1.0, 0.82, 0.2, 0.28)
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.07)
        };
        *border = BorderColor::all(if selected {
            Color::srgb(1.0, 0.82, 0.2)
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.16)
        });
    }
    *prev_pressed = pressed_now;
    *prev_pressed = pressed_now;
    match activate {
        Some(MenuAction::Resume) => paused.active = false,
        Some(MenuAction::Save) => {
            save_req.write(SaveGameRequest);
        }
        Some(MenuAction::Load) => {
            load_req.write(LoadGameRequest);
            paused.active = false;
        }
        Some(MenuAction::Shake) => {
            notice.write(shake.toggle());
        }
        Some(MenuAction::Quit) => {
            exit.write(AppExit::Success);
        }
        None => {}
    }
}

/// Aplica la pausa al reloj virtual, al de física, al cursor y al menú.
/// Solo en el cambio de estado: al arrancar no toca el cursor.
fn apply_pause(
    paused: Res<Paused>,
    mut prev: Local<bool>,
    mut virtual_time: ResMut<Time<Virtual>>,
    mut physics_time: ResMut<Time<Physics>>,
    mut menu: Query<&mut Visibility, With<PauseMenu>>,
    mut crosshair: Query<&mut Visibility, (With<crate::weapon::Crosshair>, Without<PauseMenu>)>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if *prev == paused.active {
        return;
    }
    *prev = paused.active;
    if paused.active {
        virtual_time.pause();
        physics_time.pause();
    } else {
        virtual_time.unpause();
        physics_time.unpause();
    }
    for mut v in &mut menu {
        *v = if paused.active {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if paused.active {
        for mut v in &mut crosshair {
            *v = Visibility::Hidden;
        }
    }
    if let Ok(mut c) = cursor.single_mut() {
        if paused.active {
            c.grab_mode = CursorGrabMode::None;
            c.visible = true;
        } else {
            c.grab_mode = CursorGrabMode::Locked;
            c.visible = false;
        }
    }
    info!(
        "pausa {}",
        if paused.active {
            "activada: juego congelado"
        } else {
            "desactivada"
        }
    );
}

// ------------------------------------------------------------- vida y HUD

/// Vida que quita caer desde `height_m`: nada hasta 5 m (10 m/s al llegar). Cuenta la altura y no
/// la velocidad porque el controlador pega al personaje al suelo de un tirón al bajar un escalón.
fn fall_damage(height_m: f32) -> f32 {
    ((2.0 * 9.81 * height_m.max(0.0)).sqrt() - 10.0).max(0.0) * 7.0
}

/// Reparte el daño entre el chaleco y la vida: (chaleco, vida). De una caída
/// no protege.
fn split_damage(damage: f32, armor: f32, cause: &str) -> (f32, f32) {
    let vest = if cause == "caída" { 0.0 } else { damage.min(armor) };
    (vest, damage - vest)
}

#[allow(clippy::too_many_arguments)]
fn health_system(
    time: Res<Time>,
    mut health: ResMut<PlayerHealth>,
    (mut explosions, mut hurts): (MessageReader<Explosion>, MessageReader<crate::people::PlayerHurt>),
    mut driving: ResMut<Driving>,
    (respawn, mut grace): (Option<Res<RespawnPoint>>, ResMut<crate::respawn::RespawnGrace>),
    mut alert: ResMut<Alert>,
    mut commands: Commands,
    mut player: Query<
        (
            Entity,
            &mut Transform,
            &mut Visibility,
            Option<&mut LinearVelocity>,
        ),
        With<PlayerCharacter>,
    >,
    cars: Query<&Transform, (With<Vehicle>, Without<PlayerCharacter>)>,
    ai_cars: Query<(Entity, &Transform), (With<AiCar>, Without<PlayerCharacter>)>,
    driven_damage: Query<&VehicleDamage>,
    mut notice: MessageWriter<Notice>,
    (mut prev_vy, mut fall_top): (Local<f32>, Local<f32>),
    mut prev_ai: Local<HashMap<Entity, Vec3>>,
    mut hit_cooldown: Local<f32>,
    mut prev_car_health: Local<f32>,
) {
    let dt = time.delta_secs();
    health.since_damage_s += dt;
    *hit_cooldown = (*hit_cooldown - dt).max(0.0);
    let Ok((pe, mut pt, mut vis, mut vel)) = player.single_mut() else {
        return;
    };
    let center = driving
        .0
        .and_then(|e| cars.get(e).ok())
        .map_or(pt.translation, |t| t.translation);
    let mut damage = 0.0f32;
    let mut cause = "";
    for ex in explosions.read() {
        let eff = ex.radius_m * 1.7;
        let d = center.distance(ex.pos);
        if d < eff {
            let mut dmg = 65.0 * (1.0 - d / eff).powf(1.5);
            if driving.0.is_some() {
                dmg *= 0.35;
            }
            if dmg > damage {
                damage = dmg;
                cause = "explosión";
            }
        }
    }
    for h in hurts.read() {
        if h.damage > damage {
            damage = h.damage;
            cause = h.cause;
        }
    }
    // Caída: velocidad vertical fuerte que se corta de golpe (aterrizaje).
    let vy = vel.as_deref().map_or(0.0, |v| v.y);
    if vy > -0.5 && *prev_vy > -0.5 || driving.0.is_some() {
        *fall_top = pt.translation.y;
    }
    if driving.0.is_none() && *prev_vy < -3.0 && vy > -3.0 {
        let dmg = fall_damage(*fall_top - pt.translation.y).min(60.0);
        if dmg > damage {
            damage = dmg;
            cause = "caída";
        }
    }
    *prev_vy = vy;
    // Atropello: coche del tráfico que te toca en marcha, a pie.
    if driving.0.is_none() && *hit_cooldown <= 0.0 && dt > 0.0 {
        for (e, t) in &ai_cars {
            if let Some(prev) = prev_ai.get(&e) {
                let speed = t.translation.with_y(0.0).distance(prev.with_y(0.0)) / dt;
                let dist = t
                    .translation
                    .with_y(0.0)
                    .distance(pt.translation.with_y(0.0));
                if speed > 3.5 && dist < 1.8 && (t.translation.y - pt.translation.y).abs() < 1.6 {
                    let dmg = ((speed - 2.0) * 4.0).min(45.0);
                    if dmg > damage {
                        damage = dmg;
                        cause = "atropello";
                    }
                }
            }
        }
    }
    prev_ai.clear();
    prev_ai.extend(ai_cars.iter().map(|(e, t)| (e, t.translation)));
    // Choque conduciendo: caída brusca de la salud de la carrocería.
    if let Some(dmg) = driving.0.and_then(|e| driven_damage.get(e).ok()) {
        let drop = *prev_car_health - dmg.health;
        if *prev_car_health > 0.0 && drop > 0.08 {
            let d = (drop * 60.0).min(25.0);
            if d > damage {
                damage = d;
                cause = "choque";
            }
        }
        *prev_car_health = dmg.health;
    } else {
        *prev_car_health = 0.0;
    }
    if damage >= 1.0 {
        let (vest, body) = split_damage(damage, health.armor, cause);
        health.armor -= vest;
        health.hp = (health.hp - body).max(0.0);
        health.since_damage_s = 0.0;
        *hit_cooldown = 1.2;
        let left = if body > 0.0 { format!("Vida {:.0}", health.hp) } else { format!("Chaleco {:.0}", health.armor) };
        notice.write(Notice(format!("{left} (daño por {cause})")));
        info!("daño por {cause}: -{damage:.0}, chaleco {:.0}, vida {:.0}", health.armor, health.hp);
    } else if health.since_damage_s > 7.0 && health.hp > 0.0 && health.hp < MAX_HEALTH {
        health.hp = (health.hp + 5.0 * dt).min(MAX_HEALTH);
    }
    if health.hp <= 0.0 {
        // Muerte: reapareces a pie en el arranque, alerta a 0.
        let at = respawn.map_or(Vec3::new(376.0, 0.15, 240.0), |r| r.0);
        pt.translation = at + Vec3::Y * city_physics::character::FLOAT_HEIGHT_M;
        grace.start();
        if let Some(vel) = vel.as_deref_mut() {
            vel.0 = Vec3::ZERO;
        }
        driving.0 = None;
        *vis = Visibility::Inherited;
        commands
            .entity(pe)
            .remove::<(RigidBodyDisabled, ColliderDisabled)>();
        *health = PlayerHealth::default();
        alert.0.clear();
        notice.write(Notice(
            "Has muerto: reapareces en la plaza, búsqueda terminada".into(),
        ));
        info!("jugador muerto: reaparece en ({:.0}, {:.0})", at.x, at.z);
    }
}

#[allow(clippy::too_many_arguments)]
fn hud_update(
    time: Res<Time>,
    health: Res<PlayerHealth>,
    grip: Res<GripState>,
    ammo: Res<Ammo>,
    alert: Res<Alert>,
    (driving, shake, slow, style): (Res<Driving>, Res<crate::shake::CameraShake>, Option<Res<crate::boost::SlowMotion>>, Option<Res<HandlingStyle>>),
    cars: Query<(&Vehicle, &VehicleDamage, &VehicleSpec)>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut texts: Query<(&HudText, &mut Text, &mut Node)>,
    mut vignette: Query<&mut BackgroundColor, With<DamageVignette>>,
    mut last: Local<HashMap<&'static str, String>>,
) {
    let hp = health.hp.round() as i32;
    let zone = player
        .single()
        .map_or("Plaza España", |t| {
            if t.translation.x >= 256.0 {
                "Plaza España"
            } else {
                "Distrito piloto"
            }
        });
    let summary = format!(
        "{zone} - vida {hp} - {} {} - búsqueda {}/5",
        grip.kind.short_label(),
        ammo.mag[grip.kind.index()],
        alert.0.level
    );
    let speed = driving.0.and_then(|e| cars.get(e).ok()).map_or(String::new(), |(v, dmg, spec)| {
        let drift = if v.drift > 0.5 && v.slip_ms.abs() > 2.6 { "  ¡derrape!" } else { "" };
        let gear = if v.gear < 0 { "R".to_string() } else { format!("{}ª", v.gear) };
        let style = if style.as_ref().is_some_and(|s| **s == HandlingStyle::Classic) { " | clásica" } else { "" };
        format!("{}{style} | {gear} | estado {:.0}%{drift}", spec.name, dmg.health * 100.0)
    });
    // En cámara lenta la pantalla se queda limpia: solo su barra bajo el coche.
    let clean = driving.0.is_some() && slow.is_some_and(|s| s.active);
    let speed = if clean { String::new() } else { speed };
    let hints = if clean {
        ""
    } else if driving.0.is_some() {
        "W/S: acelerar y frenar - A/D: girar - Espacio: freno de mano - Mayús: nitro - C: cámara lenta - G: conducción - Q: emisora - X: canción - F: bajar - Esc: pausa"
    } else {
        "1/2/3: arma - Clic derecho/R: apuntar - Clic izquierdo: disparar - T: recargar - E: abrir, comprar o aceptar - F: subir a un vehículo - Esc: pausa"
    };
    let shake = format!("Sacudida de cámara: {}  (K)", if shake.enabled { "sí" } else { "no" });
    let wanted: [(&'static str, HudText, String); 4] = [
        ("speed", HudText::Speed, speed),
        ("hints", HudText::Hints, hints.into()),
        ("shake", HudText::MenuShake, shake),
        ("summary", HudText::MenuSummary, summary),
    ];
    for (key, marker, value) in wanted {
        if last.get(key) != Some(&value) {
            last.insert(key, value.clone());
            for (m, mut t, mut node) in &mut texts {
                if *m == marker {
                    t.0 = value.clone();
                    // Sin texto no queda la pastilla vacía.
                    node.display = if value.is_empty() { Display::None } else { Display::Flex };
                }
            }
        }
    }
    if let Ok(mut bg) = vignette.single_mut() {
        let recent = (1.0 - health.since_damage_s / 0.9).clamp(0.0, 1.0) * 0.30;
        let low = if health.hp < 30.0 && health.hp > 0.0 {
            0.10 + 0.06 * (time.elapsed_secs() * 4.0).sin()
        } else {
            0.0
        };
        let want_bg = Color::srgba(0.55, 0.02, 0.02, recent.max(low));
        if bg.0 != want_bg { bg.0 = want_bg; }
    }
}

/// Todo lo que se ve crece con la ventana: igual de grande a 1080 que a 1440.
fn scale_ui(windows: Query<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let Ok(window) = windows.single() else { return };
    let want = (window.height() / DESIGN_HEIGHT).clamp(0.5, 3.0);
    if scale.0 != want {
        scale.0 = want;
    }
}

/// Cifras y arma del marcador.
#[allow(clippy::too_many_arguments)]
fn scoreboard(
    time: Res<Time>,
    assets: Res<AssetServer>,
    mut clock: ResMut<Clock>,
    (health, wallet, grip, ammo): (Res<PlayerHealth>, Res<Wallet>, Res<GripState>, Res<Ammo>),
    (driving, slow): (Res<Driving>, Option<Res<crate::boost::SlowMotion>>),
    cars: Query<&Vehicle>,
    mut figures: Query<(&Figure, &mut Digits)>,
    mut icon: Query<&mut ImageNode, With<WeaponIcon>>,
    mut held: Local<Option<WeaponKind>>,
) {
    clock.0 = (clock.0 + time.delta_secs() * crate::weather::CLOCK_RATE) % 86_400.0;
    let reloading = ammo.reloading.is_some_and(|(kind, _)| kind == grip.kind);
    let speed = driving.0.filter(|_| !slow.is_some_and(|s| s.active)).and_then(|e| cars.get(e).ok());
    for (figure, mut digits) in &mut figures {
        let (text, color) = match figure {
            Figure::Clock => (clock.text(), Color::WHITE),
            Figure::Money => (format!("${:09}", wallet.0), MONEY_GREEN),
            // En gris mientras recarga.
            Figure::Ammo => (format!("{}/{}", ammo.mag[grip.kind.index()], if ammo.reserve[grip.kind.index()] >= MAX_RESERVE { "∞".into() } else { ammo.reserve[grip.kind.index()].to_string() }), if reloading { Color::srgb(0.5, 0.5, 0.5) } else { Color::WHITE }),
            Figure::Armor => (format!("{:.0}", health.armor), Color::WHITE),
            Figure::Health => (format!("{:.0}", health.hp), HEALTH_RED),
            Figure::Speed => (speed.map_or(String::new(), |v| format!("{:.0} km/h", v.speed_ms.hypot(v.slip_ms) * 3.6)), Color::WHITE),
        };
        Digits::show(&mut digits, &text, color);
    }
    if *held != Some(grip.kind)
        && let Ok(mut image) = icon.single_mut()
    {
        *held = Some(grip.kind);
        image.image = assets.load(format!("ui/{}.png", grip.kind.name()));
    }
}

// ---------------------------------------------------------- guardar/cargar

/// Estado de partida guardado en `saves/partida.json`. El daño de
/// edificios va aparte en el ChunkSave existente (mismo F5/F9/menú).
#[derive(Debug, Clone, PartialEq)]
pub struct SaveData {
    pub pos: [f32; 3],
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub health: f32,
    pub armor: f32,
    pub money: u32,
    pub clock_s: f32,
    pub weapon: WeaponKind,
    pub ammo: [u32; 3],
    pub reserve: [u32; 3],
    pub owned: [bool; 3],
    pub alert_level: u8,
    pub alert_pos: Option<[f32; 3]>,
    /// Mejor vuelta de la contrarreloj (s).
    pub best_lap_s: Option<f32>,
    pub car: Option<SavedCar>,
}

/// Tu último coche, con sus golpes y sus mejoras.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedCar {
    pub stock: VehicleSpec,
    pub look: CarLook,
    pub parts: Parts,
    pub health: f32,
    pub flat: bool,
    pub pos: [f32; 3],
    /// Hacia dónde mira (x, z).
    pub dir: [f32; 2],
}

impl SavedCar {
    fn to_json(&self) -> serde_json::Value {
        let p = self.parts;
        serde_json::json!({
            "model": self.stock.name, "color": self.look.color, "id": self.look.id,
            "parts": [p.engine, p.tyres, p.armour, p.nitro],
            "health": self.health, "flat": self.flat, "pos": self.pos, "dir": self.dir,
        })
    }

    fn from_json(v: &serde_json::Value) -> Option<Self> {
        let numbers = |k: &str, n: usize| v.get(k)?.as_array().filter(|a| a.len() == n)?.iter().map(|x| x.as_f64().map(|x| x as f32)).collect::<Option<Vec<f32>>>();
        let model = v.get("model")?.as_str()?;
        let stock = [VehicleSpec::COMPACT, VehicleSpec::SEDAN, VehicleSpec::SUV, VehicleSpec::SPORT].into_iter().find(|s| s.name == model)?;
        let (parts, pos, dir) = (numbers("parts", 4)?, numbers("pos", 3)?, numbers("dir", 2)?);
        let level = |i: usize| (parts[i].max(0.0) as u8).min(MAX_PART);
        Some(Self {
            stock,
            look: CarLook { color: v.get("color")?.as_u64()? as usize, id: v.get("id")?.as_u64()? as usize },
            parts: Parts { engine: level(0), tyres: level(1), armour: level(2), nitro: level(3) },
            health: (v.get("health")?.as_f64()? as f32).clamp(0.05, 1.0),
            flat: v.get("flat")?.as_bool()?,
            pos: [pos[0], pos[1], pos[2]],
            dir: [dir[0], dir[1]],
        })
    }
}

/// Último coche conducido: es el que se guarda.
#[derive(Resource, Debug, Default)]
pub struct MyCar(pub Option<Entity>);

fn remember_car(driving: Res<Driving>, mut mine: ResMut<MyCar>) {
    if driving.0.is_some() && mine.0 != driving.0 {
        mine.0 = driving.0;
    }
}

pub fn save_file() -> PathBuf {
    PathBuf::from("saves").join("partida.json")
}

impl SaveData {
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "version": 1,
            "pos": self.pos,
            "cam_yaw": self.cam_yaw,
            "cam_pitch": self.cam_pitch,
            "health": self.health,
            "armor": self.armor,
            "money": self.money,
            "clock_s": self.clock_s,
            "weapon": self.weapon.name(),
            "ammo": self.ammo,
            "reserve": self.reserve,
            "owned": self.owned,
            "alert_level": self.alert_level,
            "alert_pos": self.alert_pos,
            "best_lap_s": self.best_lap_s,
            "car": self.car.as_ref().map(SavedCar::to_json),
        })
        .to_string()
    }

    pub fn from_json(s: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(s).ok()?;
        if v.get("version")?.as_u64()? != 1 {
            return None;
        }
        let arr3 = |k: &str| -> Option<[f32; 3]> {
            let a = v.get(k)?.as_array()?;
            if a.len() != 3 {
                return None;
            }
            Some([
                a[0].as_f64()? as f32,
                a[1].as_f64()? as f32,
                a[2].as_f64()? as f32,
            ])
        };
        let ammo_a = v.get("ammo")?.as_array()?;
        if ammo_a.len() != 3 {
            return None;
        }
        let mut ammo = [0u32; 3];
        for (i, a) in ammo_a.iter().enumerate() {
            ammo[i] = a.as_u64()? as u32;
        }
        // Partidas de antes de la armería: se quedan con todas las armas.
        let list = |k: &str| v.get(k).and_then(|a| a.as_array()).filter(|a| a.len() == 3);
        let reserve = list("reserve").map_or([MAX_RESERVE; 3], |a| std::array::from_fn(|i| a[i].as_u64().unwrap_or(0).min(MAX_RESERVE as u64) as u32));
        let owned = list("owned").map_or([true; 3], |a| std::array::from_fn(|i| a[i].as_bool().unwrap_or(false)));
        Some(Self {
            pos: arr3("pos")?,
            cam_yaw: v.get("cam_yaw")?.as_f64()? as f32,
            cam_pitch: v.get("cam_pitch")?.as_f64()? as f32,
            health: (v.get("health")?.as_f64()? as f32).clamp(1.0, MAX_HEALTH),
            armor: v.get("armor").and_then(|a| a.as_f64()).map_or(MAX_ARMOR, |a| (a as f32).clamp(0.0, MAX_ARMOR)),
            money: v.get("money").and_then(|m| m.as_u64()).map_or(Wallet::default().0, |m| m.min(u32::MAX as u64) as u32),
            clock_s: v.get("clock_s").and_then(|c| c.as_f64()).map_or(Clock::default().0, |c| (c as f32).rem_euclid(86_400.0)),
            weapon: WeaponKind::from_name(v.get("weapon")?.as_str()?)?,
            ammo,
            reserve,
            owned,
            best_lap_s: v.get("best_lap_s").and_then(|b| b.as_f64()).map(|b| b as f32),
            car: v.get("car").and_then(SavedCar::from_json),
            alert_level: (v.get("alert_level")?.as_u64()? as u8).min(5),
            alert_pos: match v.get("alert_pos") {
                Some(serde_json::Value::Null) | None => None,
                Some(_) => Some(arr3("alert_pos")?),
            },
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn save_load(
    keys: Res<ButtonInput<KeyCode>>,
    mut save_req: MessageReader<SaveGameRequest>,
    mut load_req: MessageReader<LoadGameRequest>,
    mut commands: Commands,
    mut driving: ResMut<Driving>,
    (mut health, mut wallet, mut clock): (ResMut<PlayerHealth>, ResMut<Wallet>, ResMut<Clock>),
    mut grip: ResMut<GripState>,
    mut ammo: ResMut<Ammo>,
    mut alert: ResMut<Alert>,
    mut player: Query<
        (
            Entity,
            &mut Transform,
            &mut Visibility,
            Option<&mut LinearVelocity>,
        ),
        With<PlayerCharacter>,
    >,
    cars: Query<(&Transform, &VehicleSpec, Option<&VehicleDamage>, Option<&CarLook>, Option<&Tuned>, Option<&Punctured>), (With<Vehicle>, Without<Wreck>, Without<PlayerCharacter>)>,
    (mut mine, mut best, mut mission, looks, materials): (ResMut<MyCar>, ResMut<BestLap>, ResMut<Mission>, Option<ResMut<CarLooks>>, Option<ResMut<Assets<StandardMaterial>>>),
    mut cam: Query<&mut MainCamera>,
    mut notice: MessageWriter<Notice>,
    mut menu_status: Query<(&HudText, &mut Text)>,
) {
    let do_save = keys.just_pressed(KeyCode::F5) || save_req.read().count() > 0;
    let do_load = keys.just_pressed(KeyCode::F9) || load_req.read().count() > 0;
    if !do_save && !do_load {
        return;
    }
    let mut status = String::new();
    if do_save {
        if let Ok((_, pt, _, _)) = player.single() {
            // Conduciendo se guarda el punto del coche; al cargar, a pie.
            let pos = driving
                .0
                .and_then(|e| cars.get(e).ok())
                .map_or(pt.translation, |c| c.0.translation - c.0.rotation * Vec3::X * 2.0);
            let car = mine.0.and_then(|e| cars.get(e).ok()).and_then(|(t, spec, dmg, look, tuned, flat)| {
                let whole = flat.map_or(*spec, |f| f.whole());
                let (stock, parts) = tuned.map_or((whole, Parts::default()), |t| (t.stock, t.parts));
                let dir = (t.rotation * Vec3::NEG_Z).with_y(0.0).normalize_or(Vec3::NEG_Z);
                Some(SavedCar { stock, look: *look?, parts, health: dmg.map_or(1.0, |d| d.health), flat: flat.is_some(), pos: (t.translation - Vec3::Y * spec.rest_y_m).to_array(), dir: [dir.x, dir.z] })
            });
            let (yaw, pitch) = cam.single().map_or((0.0, -0.2), |c| (c.yaw, c.pitch));
            let data = SaveData {
                pos: [pos.x, pos.y.max(0.15), pos.z],
                cam_yaw: yaw,
                cam_pitch: pitch,
                health: health.hp,
                armor: health.armor,
                money: wallet.0,
                clock_s: clock.0,
                weapon: grip.kind,
                ammo: ammo.mag,
                reserve: ammo.reserve,
                owned: ammo.owned,
                alert_level: alert.0.level,
                alert_pos: alert.0.last_position,
                best_lap_s: best.0,
                car,
            };
            let path = save_file();
            let result = std::fs::create_dir_all(path.parent().unwrap())
                .and_then(|()| std::fs::write(&path, data.to_json()));
            status = match result {
                Ok(()) => format!(
                    "Partida guardada en {}: ({:.0}, {:.0}), vida {:.0}, {} {} balas, búsqueda {}/5",
                    path.display(),
                    pos.x,
                    pos.z,
                    health.hp,
                    grip.kind.short_label(),
                    ammo.mag[grip.kind.index()],
                    alert.0.level
                ),
                Err(e) => format!("No se pudo guardar {}: {e}", path.display()),
            };
        }
    }
    if do_load {
        let path = save_file();
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| SaveData::from_json(&s));
        match data {
            Some(d) => {
                if let Ok((pe, mut pt, mut vis, vel)) = player.single_mut() {
                    // A pie siempre al cargar (el coche no persiste).
                    driving.0 = None;
                    *vis = Visibility::Inherited;
                    commands
                        .entity(pe)
                        .remove::<(RigidBodyDisabled, ColliderDisabled)>();
                    pt.translation = Vec3::new(d.pos[0], d.pos[1] + 0.5, d.pos[2]);
                    pt.rotation = Quat::from_rotation_y(d.cam_yaw);
                    if let Some(mut vel) = vel {
                        vel.0 = Vec3::ZERO;
                    }
                }
                if let Ok(mut c) = cam.single_mut() {
                    c.yaw = d.cam_yaw;
                    c.pitch = d.cam_pitch;
                }
                (health.hp, health.armor) = (d.health, d.armor);
                (wallet.0, clock.0) = (d.money, d.clock_s);
                // Sin regeneracion inmediata al cargar: cuenta desde ahora.
                health.since_damage_s = 0.0;
                grip.kind = d.weapon;
                (ammo.mag, ammo.reserve, ammo.owned) = (d.ammo, d.reserve, d.owned);
                ammo.reloading = None;
                best.0 = d.best_lap_s;
                // Un encargo a medias no se guarda: se pierde sin cobrar.
                if let Some(m) = &mut mission.0 {
                    m.left_s = 0.0;
                }
                if let (Some(c), Some(mut looks), Some(mut materials)) = (&d.car, looks, materials) {
                    if let Some(old) = mine.0.filter(|e| cars.contains(*e)) {
                        commands.entity(old).despawn();
                    }
                    let e = park_car(&mut commands, &mut looks, &mut materials, c.stock, c.look, Vec3::from(c.pos).max(Vec3::new(f32::MIN, 0.02, f32::MIN)), Vec3::new(c.dir[0], 0.0, c.dir[1]).normalize_or(Vec3::NEG_Z));
                    let (mut spec, mut dmg) = (c.stock, VehicleDamage::at(c.health));
                    fit(&mut commands, e, Tuned { stock: c.stock, parts: c.parts }, &mut spec, &mut dmg, c.flat);
                    commands.entity(e).insert((spec, dmg));
                    mine.0 = Some(e);
                }
                alert.0.level = d.alert_level;
                alert.0.last_position = d.alert_pos;
                status = format!(
                    "Partida cargada de {}: ({:.0}, {:.0}), vida {:.0}, {} {} balas, búsqueda {}/5",
                    path.display(),
                    d.pos[0],
                    d.pos[2],
                    d.health,
                    d.weapon.short_label(),
                    d.ammo[d.weapon.index()],
                    d.alert_level
                );
            }
            None => status = format!("No hay partida valida en {}", path.display()),
        }
    }
    if !status.is_empty() {
        info!("{status}");
        notice.write(Notice(status.clone()));
        for (m, mut t) in &mut menu_status {
            if *m == HudText::MenuStatus {
                t.0 = status.clone();
            }
        }
    }
}

// ------------------------------------------------------------------- demo

/// Depuración declarada para capturas y prueba de guardado (cabecera).
#[allow(clippy::too_many_arguments)]
fn hud_demo(
    time: Res<Time>,
    mut stage: Local<u8>,
    mut health: ResMut<PlayerHealth>,
    mut grip: ResMut<GripState>,
    mut ammo: ResMut<Ammo>,
    mut alert: ResMut<Alert>,
    mut paused: ResMut<Paused>,
    mut player: Query<&mut Transform, With<PlayerCharacter>>,
    mut cam: Query<&mut MainCamera>,
    mut save_req: MessageWriter<SaveGameRequest>,
    mut load_req: MessageWriter<LoadGameRequest>,
) {
    let Ok(mode) = std::env::var("OC_HUD_DEMO") else {
        return;
    };
    let t = time.elapsed_secs();
    match mode.as_str() {
        "1" | "pause" => {
            if *stage == 0 && t >= 2.0 {
                *stage = 1;
                (health.hp, health.armor) = (72.0, 45.0);
                health.since_damage_s = 0.0;
                grip.kind = WeaponKind::Rifle;
                ammo.mag[WeaponKind::Rifle.index()] = 24;
                info!("OC_HUD_DEMO: vida 72, rifle 24 balas");
            }
            if mode == "pause" && *stage == 1 && t >= 4.0 {
                *stage = 2;
                paused.active = true;
                info!("OC_HUD_DEMO: pausa abierta para la captura");
            }
        }
        "save-test" => {
            // A: estado guardado. B: estado cambiado. Carga: debe volver A.
            if *stage == 0 && t >= 2.0 {
                *stage = 1;
                if let Ok(mut pt) = player.single_mut() {
                    pt.translation = Vec3::new(388.0, 1.0, 238.0);
                }
                if let Ok(mut c) = cam.single_mut() {
                    c.yaw = 0.5;
                    c.pitch = -0.15;
                }
                health.hp = 64.0;
                grip.kind = WeaponKind::Pistol;
                ammo.mag = [0, 17, 9];
                alert.0.level = 2;
                alert.0.last_position = Some([388.0, 0.0, 238.0]);
                save_req.write(SaveGameRequest);
                info!("OC_SAVE_TEST A guardado: (388,238) vida 64 pistola 9 busqueda 2 yaw 0.5");
            } else if *stage == 1 && t >= 3.5 {
                *stage = 2;
                if let Ok(mut pt) = player.single_mut() {
                    pt.translation = Vec3::new(340.0, 1.0, 150.0);
                }
                if let Ok(mut c) = cam.single_mut() {
                    c.yaw = -1.2;
                }
                health.hp = 31.0;
                grip.kind = WeaponKind::Launcher;
                ammo.mag = [1, 30, 12];
                alert.0.level = 0;
                alert.0.last_position = None;
                info!("OC_SAVE_TEST B cambiado: (340,150) vida 31 lanzamisiles busqueda 0");
            } else if *stage == 2 && t >= 5.0 {
                *stage = 3;
                load_req.write(LoadGameRequest);
            } else if *stage == 3 && t >= 6.5 {
                *stage = 4;
                let pos = player.single().map_or(Vec3::ZERO, |t| t.translation);
                let yaw = cam.single().map_or(0.0, |c| c.yaw);
                let ok = (pos.x - 388.0).abs() < 2.0
                    && (pos.z - 238.0).abs() < 2.0
                    && (health.hp - 64.0).abs() < 1.0
                    && grip.kind == WeaponKind::Pistol
                    && ammo.mag == [0, 17, 9]
                    && alert.0.level == 2
                    && (yaw - 0.5).abs() < 0.01;
                info!(
                    "OC_SAVE_TEST {} tras cargar: ({:.0},{:.0}) vida {:.0} arma {:?} cargadores {:?} busqueda {} yaw {:.2}",
                    if ok { "OK" } else { "FALLO" },
                    pos.x,
                    pos.z,
                    health.hp,
                    grip.kind,
                    ammo.mag,
                    alert.0.level,
                    yaw
                );
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrip() {
        let d = SaveData {
            pos: [388.0, 0.15, 238.0],
            cam_yaw: 0.5,
            cam_pitch: -0.15,
            health: 64.0,
            armor: 35.0,
            money: 1250,
            clock_s: 3600.0,
            weapon: WeaponKind::Pistol,
            ammo: [0, 17, 9],
            reserve: [2, 60, 48],
            owned: [true, false, true],
            alert_level: 2,
            alert_pos: Some([388.0, 0.0, 238.0]),
            best_lap_s: Some(48.5),
            car: Some(SavedCar {
                stock: VehicleSpec::SPORT,
                look: CarLook { color: 4, id: 13 },
                parts: Parts { engine: 2, tyres: 1, armour: 3, nitro: 0 },
                health: 0.5,
                flat: true,
                pos: [360.0, 0.0, 182.0],
                dir: [1.0, 0.0],
            }),
        };
        assert_eq!(SaveData::from_json(&d.to_json()), Some(d));
    }

    #[test]
    fn save_rejects_garbage_and_clamps() {
        assert_eq!(SaveData::from_json("no es json"), None);
        assert_eq!(SaveData::from_json(r#"{"version":2}"#), None);
        let d = SaveData::from_json(
            r#"{"version":1,"pos":[1,2,3],"cam_yaw":0,"cam_pitch":0,"health":999,"weapon":"rifle","ammo":[1,30,12],"alert_level":9,"alert_pos":null}"#,
        )
        .expect("válido");
        assert_eq!(d.health, MAX_HEALTH);
        assert_eq!(d.alert_level, 5);
        assert_eq!(d.alert_pos, None);
        // Partida de antes de que hubiera chaleco, dinero y hora.
        assert_eq!((d.armor, d.money, d.clock_s), (MAX_ARMOR, Wallet::default().0, Clock::default().0));
        // Y de antes de la armería: con todas las armas y sin coche.
        assert_eq!((d.owned, d.reserve, d.best_lap_s, d.car), ([true; 3], [MAX_RESERVE; 3], None, None));
    }

    #[test]
    fn clock_reads_in_twelve_hours() {
        assert_eq!(Clock(0.0).text(), "12:00 am");
        assert_eq!(Clock(6.0 * 3600.0 + 23.0 * 60.0).text(), "06:23 am");
        assert_eq!(Clock(12.0 * 3600.0).text(), "12:00 pm");
        assert_eq!(Clock::default().text(), "01:45 pm");
    }

    #[test]
    fn the_vest_takes_the_hit_first_except_when_falling() {
        assert_eq!(split_damage(30.0, 100.0, "disparo"), (30.0, 0.0));
        assert_eq!(split_damage(30.0, 10.0, "explosión"), (10.0, 20.0));
        assert_eq!(split_damage(30.0, 100.0, "caída"), (0.0, 30.0));
    }

    #[test]
    fn only_real_falls_hurt() {
        assert_eq!(fall_damage(0.8), 0.0, "bajar de un seto");
        assert_eq!(fall_damage(4.0), 0.0);
        assert!((10.0..25.0).contains(&fall_damage(8.0)));
        assert!(fall_damage(20.0) > 60.0);
    }
}
