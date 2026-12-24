//! HUD y menús (MVP GTA punto 7, 2026-12-20): minimapa, vida, arma y
//! munición, pausa con menú y guardado/carga de partida.
//!
//! - **Minimapa** (abajo a la izquierda, norte arriba, centrado en el
//!   jugador o en el coche conducido, 230 m de lado): suelo de la plaza
//!   según las coordenadas de `city_render::plaza` (parque, explanadas,
//!   les Avingudes en diagonal, monumento), rejilla de calles cada 64 m,
//!   flecha del jugador con su orientación (cámara a pie, morro en coche),
//!   patrullas parpadeando rojo/azul, agentes a pie en naranja y última
//!   posición denunciada en amarillo si hay búsqueda. Las estrellas de
//!   `crate::wanted` siguen arriba a la derecha, ahora sobre panel.
//! - **Vida** (no existía): 100 puntos. Daño por explosión cercana (menos
//!   dentro del coche), caída fuerte, atropello de un coche del tráfico y
//!   choque conduciendo (según la salud de la carrocería). Regenera
//!   despacio tras 7 s sin daño; a 0 reapareces en el punto de arranque
//!   con la alerta a 0. Velo rojo al recibir daño y con vida baja.
//! - **Munición** (no existía; era infinita sin cargador): cargador por
//!   arma (lanzamisiles 1, rifle 30, pistola 12), recarga automática al
//!   vaciarse o con T, reserva infinita declarada en el HUD (`/ inf`).
//!   La R sigue siendo apuntar, por eso recargar no va en la R.
//! - **Pausa** (Esc o P): menú con Continuar, Guardar, Cargar y Salir al
//!   escritorio (ratón o flechas + Intro). El juego se congela de verdad:
//!   tiempo virtual y de física parados y sistemas de juego sin correr
//!   (`not_paused`); solo viven el menú, la captura y el streaming.
//! - **Guardado/carga** (F5/F9 o menú): `saves/partida.json` con posición
//!   y orientación (yaw/pitch de cámara), vida, arma y cargadores, nivel
//!   de búsqueda y última posición denunciada. El daño de edificios lo
//!   sigue guardando el `ChunkSave` existente (`saves/chunk_*.ocsv`): el
//!   mismo F5/F9 o el menú disparan los dos guardados. No hay dinero en
//!   el juego, así que no se guarda economía alguna. Si guardas
//!   conduciendo, al cargar apareces a pie junto a ese punto: el coche
//!   conducido no persiste (declarado).
//!
//! La fuente por defecto de Bevy no trae acentos ni ñ (se ven cajitas,
//! comprobado en captura; ya pasaba con avisos antiguos): los textos
//! visibles de este HUD van en ASCII («Plaza Espana», «busqueda»).
//!
//! Depuración declarada: `OC_HUD_DEMO=1` deja vida 72, rifle con 24 balas
//! a los 2 s (capturas); `OC_HUD_DEMO=pause` además abre la pausa a los
//! 4 s; `OC_HUD_DEMO=save-test` guarda un estado A, lo cambia a B, carga
//! y registra si vuelve A (prueba real de guardado/carga en el log).

use crate::driving::VehicleDamage;
use crate::player::{Driving, MainCamera, Notice};
use crate::police::{Police, PoliceCar, RespawnPoint};
use crate::traffic::AiCar;
use crate::weapon::{Ammo, Explosion, GripState, WeaponKind};
use crate::witness::Alert;
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{handling::HandlingStyle, Vehicle, VehicleSpec};
use std::collections::HashMap;
use std::path::PathBuf;

pub const MAX_HEALTH: f32 = 100.0;
/// Lado del minimapa en píxeles y metros que representa.
const MAP_PX: f32 = 184.0;
const MAP_RANGE_M: f32 = 230.0;
const MAP_SCALE: f32 = MAP_PX / MAP_RANGE_M;

#[derive(Resource, Debug, Clone, Copy)]
pub struct PlayerHealth {
    pub hp: f32,
    /// Segundos desde el último daño (para regenerar y el velo rojo).
    pub since_damage_s: f32,
}

impl Default for PlayerHealth {
    fn default() -> Self {
        Self {
            hp: MAX_HEALTH,
            since_damage_s: 99.0,
        }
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
                    save_load,
                    health_system.after(crate::weapon::ExplosionSet),
                    hud_update,
                    minimap_update,
                    hud_demo,
                )
                    .chain(),
            );
    }
}

// ---------------------------------------------------------------- HUD base

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum HudText {
    Health,
    Weapon,
    Zone,
    MenuSummary,
    MenuStatus,
    MenuShake,
    /// Velocidad y estado del vehículo; oculto a pie.
    Speed,
    /// Controles de lo que se está haciendo.
    Hints,
}

#[derive(Component)]
struct HealthFill;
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

fn panel_node(left: f32, top: f32, width: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        width: Val::Px(width),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(5.0),
        padding: UiRect::all(Val::Px(10.0)),
        border: UiRect::all(Val::Px(1.0)),
        border_radius: BorderRadius::all(Val::Px(8.0)),
        ..default()
    }
}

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

const PANEL_BG: Color = Color::srgba(0.04, 0.06, 0.09, 0.78);
const PANEL_BORDER: Color = Color::srgba(1.0, 1.0, 1.0, 0.22);

fn spawn_hud(mut commands: Commands) {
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
    // Vida + arma, arriba a la izquierda (las estrellas van a la derecha).
    commands
        .spawn((
            panel_node(16.0, 14.0, 250.0),
            BackgroundColor(PANEL_BG),
            BorderColor::all(PANEL_BORDER),
            ZIndex(20),
        ))
        .with_children(|p| {
            p.spawn((
                HudText::Health,
                text_node("Vida 100", 19.0, Color::srgb(0.95, 0.96, 0.94)),
            ));
            p.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(11.0),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)),
            ))
            .with_children(|bar| {
                bar.spawn((
                    HealthFill,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.35, 0.85, 0.4)),
                ));
            });
            p.spawn((
                HudText::Weapon,
                text_node("", 17.0, Color::srgb(1.0, 0.9, 0.55)),
                TextLayout::linebreak(LineBreak::NoWrap),
            ));
            p.spawn(text_node(
                "Esc/P: pausa\nF5 guardar - F9 cargar",
                13.0,
                Color::srgba(1.0, 1.0, 1.0, 0.62),
            ));
        });
    // Abajo a la derecha: velocidad (al conducir) sobre los controles, cada una en su pastilla
    // oscura para que se lean sobre la piedra clara.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                bottom: Val::Px(16.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ZIndex(20),
        ))
        .with_children(|p| {
            for (marker, size, color) in [(HudText::Speed, 22.0, Color::srgb(0.96, 0.96, 0.93)), (HudText::Hints, 15.0, Color::srgba(1.0, 1.0, 1.0, 0.85))] {
                p.spawn((
                    marker,
                    text_node("", size, color),
                    TextLayout::linebreak(LineBreak::NoWrap),
                    Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)), border_radius: BorderRadius::all(Val::Px(7.0)), ..default() },
                    BackgroundColor(PANEL_BG),
                ));
            }
        });
    spawn_minimap(&mut commands);
    spawn_pause_menu(&mut commands);
}

// --------------------------------------------------------------- minimapa

#[derive(Component, Clone, Copy)]
struct MapFeature(usize);
#[derive(Component, Clone, Copy)]
struct MapGrid {
    vertical: bool,
    index: usize,
}
#[derive(Component, Clone, Copy)]
struct MapDot(usize);
#[derive(Component)]
struct MapArrow;
#[derive(Component)]
struct MapObjective;
#[derive(Component)]
struct MapAvenue;

/// Rectángulos del suelo de la plaza (x0, z0, x1, z1, rgba), copiados de
/// las coordenadas de `city_render::plaza::ground`. Norte = -z (arriba).
const FEATURES: &[(f32, f32, f32, f32, (f32, f32, f32, f32))] = &[
    (296.0, 182.0, 448.0, 234.0, (0.62, 0.60, 0.55, 1.0)), // plaza sur
    (338.0, 96.0, 425.5, 176.0, (0.58, 0.57, 0.53, 1.0)),  // explanada pabellones
    (270.0, 62.0, 342.0, 120.0, (0.58, 0.57, 0.53, 1.0)),  // explanada oeste
    (378.0, 12.0, 425.0, 100.0, (0.72, 0.66, 0.52, 1.0)),   // Parc de ses Estacions
    (381.0, 14.0, 401.0, 96.0, (0.30, 0.55, 0.28, 1.0)),   // césped oeste
    (411.0, 14.0, 423.0, 96.0, (0.30, 0.55, 0.28, 1.0)),   // césped este
    (342.0, 30.0, 366.0, 112.0, (0.55, 0.47, 0.38, 1.0)),  // estación de Sóller
    (256.0, 0.0, 270.0, 256.0, (0.16, 0.16, 0.18, 1.0)),   // calle oeste
    (256.0, 0.0, 512.0, 12.0, (0.16, 0.16, 0.18, 1.0)),    // calle norte
    (425.5, 0.0, 433.5, 180.0, (0.16, 0.16, 0.18, 1.0)),   // calle E del parque
    (433.0, 117.0, 480.0, 125.0, (0.16, 0.16, 0.18, 1.0)), // calle E-W
    (370.0, 201.0, 406.0, 223.0, (0.20, 0.45, 0.62, 1.0)), // lámina del monumento
    (380.0, 207.0, 396.0, 217.0, (0.35, 0.52, 0.30, 1.0)), // isla del monumento
    (296.0, 236.0, 452.0, 260.0, (0.52, 0.44, 0.36, 1.0)), // frente sur (parcelas)
    (256.0, 182.0, 296.0, 256.0, (0.40, 0.38, 0.34, 1.0)), // manzanas SO
    (448.0, 198.0, 500.0, 256.0, (0.40, 0.38, 0.34, 1.0)), // manzanas SE
];
const MAX_DOTS: usize = 16;

fn abs_node(left: f32, top: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        width: Val::Px(w),
        height: Val::Px(h),
        ..default()
    }
}

fn spawn_minimap(commands: &mut Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(16.0),
                bottom: Val::Px(16.0),
                width: Val::Px(MAP_PX + 16.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(PANEL_BG),
            BorderColor::all(PANEL_BORDER),
            ZIndex(20),
        ))
        .with_children(|p| {
            // Título con zona y norte.
            p.spawn(Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                width: Val::Percent(100.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    HudText::Zone,
                    text_node("Plaza España", 14.0, Color::srgb(0.95, 0.96, 0.94)),
                ));
                row.spawn(text_node("N", 14.0, Color::srgb(1.0, 0.85, 0.3)));
            });
            p.spawn((
                Node {
                    width: Val::Px(MAP_PX),
                    height: Val::Px(MAP_PX),
                    overflow: Overflow::clip(),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.23, 0.25, 0.24)),
            ))
            .with_children(|map| {
                for (i, f) in FEATURES.iter().enumerate() {
                    map.spawn((
                        MapFeature(i),
                        abs_node(0.0, 0.0, 1.0, 1.0),
                        BackgroundColor(Color::srgba(f.4.0, f.4.1, f.4.2, f.4.3)),
                        UiTransform::default(),
                        Visibility::Hidden,
                    ));
                }
                // Les Avingudes: banda diagonal WNW-ESE (z 166 en x 256,
                // z 186 en x 430, z 196 en x 512; ancho 22 m).
                map.spawn((
                    MapAvenue,
                    abs_node(0.0, 0.0, 300.0 * MAP_SCALE, 17.0 * MAP_SCALE),
                    BackgroundColor(Color::srgb(0.16, 0.16, 0.18)),
                    UiTransform::from_rotation(Rot2::radians((30.0f32 / 256.0).atan())),
                    Visibility::Hidden,
                ));
                for vertical in [true, false] {
                    for index in 0..6 {
                        map.spawn((
                            MapGrid { vertical, index },
                            abs_node(0.0, 0.0, 1.0, 1.0),
                            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.10)),
                            UiTransform::default(),
                            Visibility::Hidden,
                        ));
                    }
                }
                map.spawn((
                    MapObjective,
                    abs_node(0.0, 0.0, 10.0, 10.0),
                    BackgroundColor(Color::srgb(1.0, 0.82, 0.2)),
                    BorderColor::all(Color::srgb(0.1, 0.1, 0.1)),
                    UiTransform::from_rotation(Rot2::radians(std::f32::consts::FRAC_PI_4)),
                    Visibility::Hidden,
                ));
                for i in 0..MAX_DOTS {
                    map.spawn((
                        MapDot(i),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(0.0),
                            top: Val::Px(0.0),
                            width: Val::Px(10.0),
                            height: Val::Px(10.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(5.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.9, 0.15, 0.15)),
                        BorderColor::all(Color::WHITE),
                        UiTransform::default(),
                        Visibility::Hidden,
                    ));
                }
                // Flecha del jugador en el centro: rombo-cabeza + vástago,
                // apunta al norte sin rotar; el contenedor gira al rumbo.
                map.spawn((
                    MapArrow,
                    abs_node(MAP_PX / 2.0 - 11.0, MAP_PX / 2.0 - 11.0, 22.0, 22.0),
                    BackgroundColor(Color::NONE),
                    UiTransform::default(),
                    Visibility::Inherited,
                ))
                .with_children(|a| {
                    a.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(4.0),
                            top: Val::Px(0.0),
                            width: Val::Px(14.0),
                            height: Val::Px(14.0),
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(Color::WHITE),
                        BorderColor::all(Color::srgb(0.05, 0.05, 0.08)),
                        UiTransform::from_rotation(Rot2::radians(std::f32::consts::FRAC_PI_4)),
                    ));
                    a.spawn((abs_node(8.5, 12.0, 5.0, 10.0), BackgroundColor(Color::WHITE)));
                });
            });
        });
}

/// Mundo (x, z) → píxel del minimapa centrado en `center`.
fn to_map(center: Vec3, x: f32, z: f32) -> Vec2 {
    Vec2::new(
        MAP_PX / 2.0 + (x - center.x) * MAP_SCALE,
        MAP_PX / 2.0 + (z - center.z) * MAP_SCALE,
    )
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn minimap_update(
    time: Res<Time>,
    driving: Res<Driving>,
    alert: Res<Alert>,
    player: Query<&Transform, With<PlayerCharacter>>,
    cam: Query<&MainCamera>,
    cars: Query<&Transform, With<Vehicle>>,
    police_cars: Query<&Transform, With<PoliceCar>>,
    police: Query<&Transform, With<Police>>,
    mut items: Query<(
        Option<&MapFeature>,
        Option<&MapGrid>,
        Option<&MapDot>,
        Option<&MapArrow>,
        Option<&MapObjective>,
        Option<&MapAvenue>,
        &mut Node,
        &mut Visibility,
        &mut BackgroundColor,
        &mut UiTransform,
    )>,
    mut dots: Local<Vec<(Vec3, bool)>>,
) {
    let Ok(pt) = player.single() else { return };
    let car_t = driving.0.and_then(|e| cars.get(e).ok());
    let center = car_t.map_or(pt.translation, |t| t.translation);
    // Rumbo: morro del coche o hacia donde mira la cámara.
    let fwd = if let Some(t) = car_t {
        t.rotation * Vec3::NEG_Z
    } else if let Ok(c) = cam.single() {
        Vec3::new(-c.yaw.sin(), 0.0, -c.yaw.cos())
    } else {
        Vec3::NEG_Z
    };
    let heading = fwd.x.atan2(-fwd.z);
    // Puntos: patrullas primero (grandes, sirena), agentes después.
    dots.clear();
    dots.extend(police_cars.iter().map(|t| (t.translation, true)));
    dots.extend(police.iter().map(|t| (t.translation, false)));
    let siren_blue = (time.elapsed_secs() * 2.5) as u32 % 2 == 0;
    for (feature, grid, dot, arrow, objective, avenue, mut node, mut vis, mut bg, mut tf) in
        &mut items
    {
        if let Some(MapFeature(i)) = feature {
            let f = FEATURES[*i];
            let a = to_map(center, f.0, f.1);
            let b = to_map(center, f.2, f.3);
            let visible = b.x > 0.0 && a.x < MAP_PX && b.y > 0.0 && a.y < MAP_PX;
            let want_vis = if visible { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != want_vis { *vis = want_vis; }
            if node.left != Val::Px(a.x) { node.left = Val::Px(a.x); }
            if node.top != Val::Px(a.y) { node.top = Val::Px(a.y); }
            if node.width != Val::Px((b.x - a.x).max(1.0)) { node.width = Val::Px((b.x - a.x).max(1.0)); }
            if node.height != Val::Px((b.y - a.y).max(1.0)) { node.height = Val::Px((b.y - a.y).max(1.0)); }
        } else if avenue.is_some() {
            // Centro de la banda en (384, 181); rota sobre su centro.
            let c = to_map(center, 384.0, 181.0);
            let visible =
                c.x > -160.0 && c.x < MAP_PX + 160.0 && c.y > -60.0 && c.y < MAP_PX + 60.0;
            let want_vis = if visible { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != want_vis { *vis = want_vis; }
            if node.left != Val::Px(c.x - 150.0 * MAP_SCALE) { node.left = Val::Px(c.x - 150.0 * MAP_SCALE); }
            if node.top != Val::Px(c.y - 8.5 * MAP_SCALE) { node.top = Val::Px(c.y - 8.5 * MAP_SCALE); }
        } else if let Some(g) = grid {
            // Calles cada 64 m: líneas en múltiplos de 64 cerca del centro.
            let base = if g.vertical { center.x } else { center.z };
            let first = ((base - MAP_RANGE_M / 2.0) / 64.0).floor() * 64.0;
            let at = first + g.index as f32 * 64.0;
            let p = if g.vertical {
                to_map(center, at, center.z).x
            } else {
                to_map(center, center.x, at).y
            };
            let visible = (0.0..=MAP_PX).contains(&p);
            let want_vis = if visible { Visibility::Inherited } else { Visibility::Hidden };
            if *vis != want_vis { *vis = want_vis; }
            if g.vertical {
                if node.left != Val::Px(p) { node.left = Val::Px(p); }
                if node.top != Val::Px(0.0) { node.top = Val::Px(0.0); }
                if node.width != Val::Px(1.0) { node.width = Val::Px(1.0); }
                if node.height != Val::Px(MAP_PX) { node.height = Val::Px(MAP_PX); }
            } else {
                if node.left != Val::Px(0.0) { node.left = Val::Px(0.0); }
                if node.top != Val::Px(p) { node.top = Val::Px(p); }
                if node.width != Val::Px(MAP_PX) { node.width = Val::Px(MAP_PX); }
                if node.height != Val::Px(1.0) { node.height = Val::Px(1.0); }
            }
        } else if let Some(MapDot(i)) = dot {
            match dots.get(*i) {
                Some((pos, is_car)) => {
                    let size = if *is_car { 11.0 } else { 8.0 };
                    let p = to_map(center, pos.x, pos.z);
                    // Fuera de rango: pegado al borde, para saber por dónde viene.
                    let p = p.clamp(Vec2::splat(6.0), Vec2::splat(MAP_PX - 6.0));
                    if *vis != Visibility::Inherited { *vis = Visibility::Inherited; }
                    if node.left != Val::Px(p.x - size / 2.0) { node.left = Val::Px(p.x - size / 2.0); }
                    if node.top != Val::Px(p.y - size / 2.0) { node.top = Val::Px(p.y - size / 2.0); }
                    if node.width != Val::Px(size) { node.width = Val::Px(size); }
                    if node.height != Val::Px(size) { node.height = Val::Px(size); }
                    let want_bg = if *is_car {
                        if siren_blue {
                            Color::srgb(0.15, 0.35, 1.0)
                        } else {
                            Color::srgb(0.95, 0.15, 0.15)
                        }
                    } else {
                        Color::srgb(1.0, 0.45, 0.1)
                    };
                    if bg.0 != want_bg { bg.0 = want_bg; }
                }
                None => {
                    if *vis != Visibility::Hidden { *vis = Visibility::Hidden; }
                }
            }
        } else if objective.is_some() {
            match (alert.0.level > 0)
                .then_some(alert.0.last_position)
                .flatten()
                .filter(|pos| Vec2::new(pos[0] - center.x, pos[2] - center.z).length() > 10.0)
            {
                Some(pos) => {
                    let p = to_map(center, pos[0], pos[2])
                        .clamp(Vec2::splat(7.0), Vec2::splat(MAP_PX - 7.0));
                    if *vis != Visibility::Inherited { *vis = Visibility::Inherited; }
                    if node.left != Val::Px(p.x - 5.0) { node.left = Val::Px(p.x - 5.0); }
                    if node.top != Val::Px(p.y - 5.0) { node.top = Val::Px(p.y - 5.0); }
                }
                None => {
                    if *vis != Visibility::Hidden { *vis = Visibility::Hidden; }
                }
            }
        } else if arrow.is_some() {
            let want = Rot2::radians(heading);
            if tf.rotation != want { tf.rotation = want; }
        }
    }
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
        health.hp = (health.hp - damage).max(0.0);
        health.since_damage_s = 0.0;
        *hit_cooldown = 1.2;
        notice.write(Notice(format!("Vida {:.0} (daño por {cause})", health.hp)));
        info!("daño por {cause}: -{damage:.0}, vida {:.0}", health.hp);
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
        health.hp = MAX_HEALTH;
        health.since_damage_s = 99.0;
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
    mut texts: Query<(&HudText, &mut Text, &mut Node), Without<HealthFill>>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), With<HealthFill>>,
    mut vignette: Query<&mut BackgroundColor, (With<DamageVignette>, Without<HealthFill>)>,
    mut last: Local<HashMap<&'static str, String>>,
) {
    let hp = health.hp.round() as i32;
    let weapon = match ammo.reloading {
        Some((kind, _)) if kind == grip.kind => {
            format!("{}  cargando", grip.kind.short_label())
        }
        _ => format!(
            "{}  {} / ∞",
            grip.kind.short_label(),
            ammo.mag[grip.kind.index()]
        ),
    };
    let zone = player
        .single()
        .map_or("Plaza España", |t| {
            if t.translation.x >= 256.0 {
                "Plaza España"
            } else {
                "Distrito piloto"
            }
        })
        .to_string();
    let summary = format!(
        "Vida {hp} - {} {} - búsqueda {}/5",
        grip.kind.short_label(),
        ammo.mag[grip.kind.index()],
        alert.0.level
    );
    let speed = driving.0.and_then(|e| cars.get(e).ok()).map_or(String::new(), |(v, dmg, spec)| {
        let drift = if v.drift > 0.5 && v.slip_ms.abs() > 2.6 { "  ¡derrape!" } else { "" };
        let gear = if v.gear < 0 { "R".to_string() } else { format!("{}ª", v.gear) };
        let speed = v.speed_ms.hypot(v.slip_ms) * 3.6;
        let style = if style.as_ref().is_some_and(|s| **s == HandlingStyle::Classic) { " | clásica" } else { "" };
        format!("{}{style} | {speed:.0} km/h | {gear} | estado {:.0}%{drift}", spec.name, dmg.health * 100.0)
    });
    // En cámara lenta la pantalla se queda limpia: solo su barra bajo el coche.
    let clean = driving.0.is_some() && slow.is_some_and(|s| s.active);
    let speed = if clean { String::new() } else { speed };
    let hints = if clean {
        ""
    } else if driving.0.is_some() {
        "W/S: acelerar y frenar - A/D: girar - Espacio: freno de mano - Mayús: nitro - C: cámara lenta - G: conducción - Q: emisora - X: canción - F: bajar"
    } else {
        "1/2/3: arma - Clic derecho/R: apuntar - Clic izquierdo: disparar - T: recargar - F: subir a un vehículo"
    };
    let shake = format!("Sacudida de cámara: {}  (K)", if shake.enabled { "sí" } else { "no" });
    let wanted: [(&'static str, HudText, String); 7] = [
        ("speed", HudText::Speed, speed),
        ("hints", HudText::Hints, hints.into()),
        ("shake", HudText::MenuShake, shake),
        ("health", HudText::Health, format!("Vida {hp}")),
        ("weapon", HudText::Weapon, weapon),
        ("zone", HudText::Zone, zone),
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
    if let Ok((mut node, mut bg)) = fill.single_mut() {
        if node.width != Val::Percent((health.hp / MAX_HEALTH * 100.0).clamp(0.0, 100.0)) { node.width = Val::Percent((health.hp / MAX_HEALTH * 100.0).clamp(0.0, 100.0)); }
        let want_bg = if health.hp > 50.0 {
            Color::srgb(0.35, 0.85, 0.4)
        } else if health.hp > 25.0 {
            Color::srgb(0.95, 0.75, 0.25)
        } else {
            Color::srgb(0.9, 0.25, 0.2)
        };
        if bg.0 != want_bg { bg.0 = want_bg; }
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

// ---------------------------------------------------------- guardar/cargar

/// Estado de partida guardado en `saves/partida.json`. El daño de
/// edificios va aparte en el ChunkSave existente (mismo F5/F9/menú).
#[derive(Debug, Clone, PartialEq)]
pub struct SaveData {
    pub pos: [f32; 3],
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub health: f32,
    pub weapon: WeaponKind,
    pub ammo: [u32; 3],
    pub alert_level: u8,
    pub alert_pos: Option<[f32; 3]>,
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
            "weapon": self.weapon.name(),
            "ammo": self.ammo,
            "alert_level": self.alert_level,
            "alert_pos": self.alert_pos,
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
        Some(Self {
            pos: arr3("pos")?,
            cam_yaw: v.get("cam_yaw")?.as_f64()? as f32,
            cam_pitch: v.get("cam_pitch")?.as_f64()? as f32,
            health: (v.get("health")?.as_f64()? as f32).clamp(1.0, MAX_HEALTH),
            weapon: WeaponKind::from_name(v.get("weapon")?.as_str()?)?,
            ammo,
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
    mut health: ResMut<PlayerHealth>,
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
    cars: Query<&Transform, (With<Vehicle>, Without<PlayerCharacter>)>,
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
                .map_or(pt.translation, |t| t.translation);
            let (yaw, pitch) = cam.single().map_or((0.0, -0.2), |c| (c.yaw, c.pitch));
            let data = SaveData {
                pos: [pos.x, pos.y.max(0.15), pos.z],
                cam_yaw: yaw,
                cam_pitch: pitch,
                health: health.hp,
                weapon: grip.kind,
                ammo: ammo.mag,
                alert_level: alert.0.level,
                alert_pos: alert.0.last_position,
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
                health.hp = d.health;
                // Sin regeneracion inmediata al cargar: cuenta desde ahora.
                health.since_damage_s = 0.0;
                grip.kind = d.weapon;
                ammo.mag = d.ammo;
                ammo.reloading = None;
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
                health.hp = 72.0;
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
            weapon: WeaponKind::Pistol,
            ammo: [0, 17, 9],
            alert_level: 2,
            alert_pos: Some([388.0, 0.0, 238.0]),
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
    }

    #[test]
    fn only_real_falls_hurt() {
        assert_eq!(fall_damage(0.8), 0.0, "bajar de un seto");
        assert_eq!(fall_damage(4.0), 0.0);
        assert!((10.0..25.0).contains(&fall_damage(8.0)));
        assert!(fall_damage(20.0) > 60.0);
    }

    #[test]
    fn minimap_projection_north_up() {
        let center = Vec3::new(388.0, 0.0, 212.0);
        let c = to_map(center, 388.0, 212.0);
        assert_eq!(c, Vec2::splat(MAP_PX / 2.0));
        // Norte (-z) arriba, este (+x) a la derecha.
        assert!(to_map(center, 388.0, 112.0).y < c.y);
        assert!(to_map(center, 488.0, 212.0).x > c.x);
        assert!((to_map(center, 488.0, 212.0).x - c.x - 100.0 * MAP_SCALE).abs() < 0.01);
    }
}
