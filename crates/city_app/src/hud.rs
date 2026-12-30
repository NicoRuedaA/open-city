//! HUD (MVP GTA punto 7, 2026-12-20): minimapa, vida, dinero, arma y munición.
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
//!   arma (lanzamisiles 1, rifle 30, pistola 12, francotirador 5), recarga automática al
//!   vaciarse o con T. La reserva se compra en la armería; con todas las
//!   armas (`OC_ARMAS=1` y las demos) no se acaba y se ve `/∞`.
//!   La R sigue siendo apuntar, por eso recargar no va en la R.
//!
//! La pausa y los demás menús están en `crate::menu`; guardar y cargar, en `crate::savegame`.
//!
//! La fuente que trae Bevy no tiene acentos ni ñ: [`spanish_font`] pone en su lugar la Fira Mono
//! completa para todos los textos.
//!
//! Depuración declarada: `OC_HUD_DEMO=1` deja vida 72, rifle con 24 balas
//! a los 2 s (capturas); `OC_HUD_DEMO=pause` además abre la pausa a los
//! 4 s; `OC_HUD_DEMO=save-test` guarda un estado A, lo cambia a B, carga
//! y registra si vuelve A (prueba real de guardado/carga en el log).

use crate::driving::VehicleDamage;
use crate::missions::{BestLap, Mission};
use crate::player::{Driving, MainCamera, Notice};
use crate::digits::{spawn_digits, Digits};
use crate::minimap::{spawn_minimap, MapMaterial};
use crate::police::RespawnPoint;
use crate::savegame::{LoadGameRequest, SaveGameRequest};
use crate::traffic::AiCar;
use crate::weapon::{Ammo, Explosion, GripState, WeaponKind, MAX_RESERVE};
use crate::witness::Alert;
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{handling::HandlingStyle, Vehicle, VehicleSpec};
use std::collections::HashMap;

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

/// Juego parado porque hay un menú abierto. Lo decide `crate::menu`.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Paused {
    pub active: bool,
}

/// Condición para los sistemas de juego: no corren en pausa. Sin recurso
/// (bench) no hay pausa y corren siempre.
pub fn not_paused(paused: Option<Res<Paused>>) -> bool {
    paused.is_none_or(|p| !p.active)
}

pub fn is_paused(paused: &Option<Res<Paused>>) -> bool {
    paused.as_ref().is_some_and(|p| p.active)
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerHealth>()
            .init_resource::<Paused>()
            .init_resource::<Wallet>()
            .init_resource::<Clock>()
            .init_resource::<BestLap>()
            .init_resource::<crate::minigames::BestAura>()
            .init_resource::<Mission>()
            .add_plugins((crate::digits::DigitsPlugin, crate::minimap::MinimapPlugin))
            .add_message::<Notice>()
            .add_message::<crate::people::PlayerHurt>()
            .add_systems(Startup, spawn_hud)
            .add_systems(
                Update,
                (
                    health_system.after(crate::weapon::ExplosionSet).run_if(crate::tourist::playing),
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
/// Parte del marcador que un turista no tiene: vida, dinero, armas y estrellas.
#[derive(Component)]
pub struct GameplayHud;
/// Dibujo del arma en la mano.
#[derive(Component)]
struct WeaponIcon;
#[derive(Component)]
struct DamageVignette;
/// Fuente del juego: la Fira Mono completa en lugar del recorte que trae
/// Bevy, que no tiene tildes ni eñes. Vale para todos los textos.
pub fn spanish_font(app: &mut App) {
    let font = Font::from_bytes(include_bytes!("../../../assets/fonts/FiraMono-Regular.ttf").to_vec());
    let _ = app.world_mut().resource_mut::<Assets<Font>>().insert(AssetId::default(), font);
}

pub(crate) fn text_node(s: &str, size: f32, color: Color) -> (Text, TextFont, TextColor) {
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
pub(crate) const PANEL_BORDER: Color = Color::srgba(1.0, 1.0, 1.0, 0.22);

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
    commands.spawn((GameplayHud, corner(Node { right: edge, top: edge, row_gap: Val::Px(9.0), align_items: AlignItems::FlexEnd, ..default() }))).with_children(|p| {
        spawn_digits(p, &assets, Figure::Money, 40.0, 10);
        p.spawn((WeaponIcon, icon("ui/pistol.png", 126.0)));
        spawn_digits(p, &assets, Figure::Ammo, 32.0, 8);
    });
    // Abajo a la izquierda: chaleco y vida sobre el mapa.
    commands.spawn(corner(Node { left: edge, bottom: edge, row_gap: Val::Px(8.0), ..default() })).with_children(|p| {
        p.spawn((GameplayHud, Node { align_items: AlignItems::Center, column_gap: Val::Px(5.0), ..default() })).with_children(|row| {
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
        let at = respawn.map_or_else(|| crate::city::spot(crate::city::current().file.start.at, 0.15), |r| r.0);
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
    (driving, slow, style, mode): (Res<Driving>, Option<Res<crate::boost::SlowMotion>>, Option<Res<HandlingStyle>>, Option<Res<crate::player::CameraMode>>),
    tourist: Option<Res<crate::tourist::Tourist>>,
    cars: Query<(&Vehicle, &VehicleDamage, &VehicleSpec, Option<&city_render::car_models::RealCar>)>,
    mut texts: Query<(&HudText, &mut Text, &mut Node)>,
    mut vignette: Query<&mut BackgroundColor, With<DamageVignette>>,
    mut last: Local<HashMap<&'static str, String>>,
) {
    let speed = driving.0.and_then(|e| cars.get(e).ok()).map_or(String::new(), |(v, dmg, spec, real)| {
        let drift = if v.drift > 0.5 && v.slip_ms.abs() > 2.6 { "  ¡derrape!" } else { "" };
        let gear = if v.gear < 0 { "R".to_string() } else { format!("{}ª", v.gear) };
        let style = if style.as_ref().is_some_and(|s| **s == HandlingStyle::Classic) { " | clásica" } else { "" };
        format!("{}{style} | {gear} | estado {:.0}%{drift}", real.map_or(spec.name, |r| &r.0.file.name), dmg.health * 100.0)
    });
    // En cámara lenta la pantalla se queda limpia: solo su barra bajo el coche.
    let clean = driving.0.is_some() && slow.is_some_and(|s| s.active);
    let speed = if clean { String::new() } else { speed };
    // En un minijuego y en el periódico las teclas las dicen ellos.
    let mode = mode.map(|m| *m);
    let hints = if clean || matches!(mode, Some(crate::player::CameraMode::Minigame | crate::player::CameraMode::Reading)) {
        ""
    } else if tourist.is_some() && mode == Some(crate::player::CameraMode::Fly) {
        "W A S D: volar - E/Q: subir y bajar - Mayús: deprisa - V: volver a pie - Esc: pausa"
    } else if tourist.is_some() {
        "W A S D: andar - Mayús: correr - Espacio: saltar - E: abrir - V: cámara libre - Esc: pausa"
    } else if driving.0.is_some() {
        "W/S: acelerar y frenar - A/D: girar - Espacio: freno de mano - Mayús: nitro - C: cámara lenta - G: conducción - Q: emisora - X: canción - F: bajar - Esc: pausa"
    } else {
        "Clic izq.: golpear - Clic der. o R: apuntar (y clic izq.: disparar) - C: agacharse - 1/2/3/4/5: arma o manos vacías - T: recargar - E: abrir o comprar - F: subir - Esc: pausa"
    };
    let wanted: [(&'static str, HudText, String); 2] = [
        ("speed", HudText::Speed, speed),
        ("hints", HudText::Hints, hints.into()),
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
    mut held: Local<Option<(WeaponKind, bool)>>,
) {
    clock.0 = (clock.0 + time.delta_secs() * crate::weather::CLOCK_RATE) % 86_400.0;
    let reloading = ammo.reloading.is_some_and(|(kind, _)| kind == grip.kind);
    let speed = driving.0.filter(|_| !slow.is_some_and(|s| s.active)).and_then(|e| cars.get(e).ok());
    for (figure, mut digits) in &mut figures {
        let (text, color) = match figure {
            Figure::Clock => (clock.text(), Color::WHITE),
            Figure::Money => (format!("${:09}", wallet.0), MONEY_GREEN),
            // En gris mientras recarga.
            Figure::Ammo if grip.unarmed => (String::new(), Color::WHITE),
            Figure::Ammo => (format!("{}/{}", ammo.mag[grip.kind.index()], if ammo.reserve[grip.kind.index()] >= MAX_RESERVE { "∞".into() } else { ammo.reserve[grip.kind.index()].to_string() }), if reloading { Color::srgb(0.5, 0.5, 0.5) } else { Color::WHITE }),
            Figure::Armor => (format!("{:.0}", health.armor), Color::WHITE),
            Figure::Health => (format!("{:.0}", health.hp), HEALTH_RED),
            Figure::Speed => (speed.map_or(String::new(), |v| format!("{:.0} km/h", v.speed_ms.hypot(v.slip_ms) * 3.6)), Color::WHITE),
        };
        Digits::show(&mut digits, &text, color);
    }
    if *held != Some((grip.kind, grip.unarmed))
        && let Ok(mut image) = icon.single_mut()
    {
        *held = Some((grip.kind, grip.unarmed));
        image.color = Color::WHITE.with_alpha(if grip.unarmed { 0.0 } else { 1.0 });
        image.image = assets.load(format!("ui/{}.png", grip.kind.name()));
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
    mut menu: ResMut<crate::menu::Menu>,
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
                menu.open(crate::menu::Screen::Pause);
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
                ammo.mag = [0, 17, 9, 0];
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
                ammo.mag = [1, 30, 12, 0];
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
                    && ammo.mag == [0, 17, 9, 0]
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
