//! Dibujo de los menús (`crate::menu`).
//!
//! Cada pantalla se monta entera al abrirse; después solo se cambian textos y colores. Las medidas
//! son para 1080 de alto y crecen con la ventana (`hud::scale_ui`), así que lo que importa es el
//! ancho: todo cabe en 1360, lo que hay en una ventana 4:3.

use crate::hud::{text_node, PANEL_BORDER};
use crate::menu::{Item, Menu, Screen};
use crate::settings::{Settings, MOUSE_RANGE};
use crate::shake::CameraShake;
use crate::sound::SoundBank;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{Pressed, RelativeCursorPosition};
use std::collections::HashMap;

/// Lo que hace el ratón, para `menu::input`.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub enum Clicked {
    /// Se ha puesto encima.
    Hover(Item),
    Press(Item),
    /// Flecha de un ajuste: -1 o 1.
    Step(Item, i32),
    /// Punto de la barra, de 0 a 1.
    Set(Item, f32),
}

pub struct MenuViewPlugin;

impl Plugin for MenuViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (build_screen, read_mouse, paint).chain())
            // Después de que cada marcador decida si se ve.
            .add_systems(PostUpdate, hide_hud.before(bevy::ui::UiSystems::Prepare));
    }
}

/// Raíz de la pantalla abierta.
#[derive(Component)]
pub struct MenuRoot;
/// Velo sobre el juego.
#[derive(Component)]
struct Veil;
/// Fila de una opción.
#[derive(Component)]
pub struct Row(pub Item);
#[derive(Component)]
struct Arrow(Item, i32);
#[derive(Component)]
pub struct Bar(pub Item);
#[derive(Component)]
struct Fill(Item);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Label {
    /// Valor de un ajuste.
    Value(Item),
    /// Cómo está el servidor MCP.
    Server,
    /// Resultado de guardar o cargar, o aviso de carga.
    Status,
    /// Para qué sirve lo marcado.
    Help,
}

const TITLE: Color = Color::srgb(0.97, 0.97, 0.95);
const TEXT: Color = Color::srgb(0.96, 0.96, 0.94);
const SOFT: Color = Color::srgba(1.0, 1.0, 1.0, 0.72);
const GOLD: Color = Color::srgb(1.0, 0.82, 0.2);
const PANEL: Color = Color::srgba(0.05, 0.07, 0.10, 0.94);

/// A pie, al volante y siempre. Salen de las teclas que lee cada sistema.
const ON_FOOT: [(&str, &str); 14] = [
    ("W A S D o flechas", "Andar"),
    ("Ratón", "Mirar"),
    ("Rueda", "Acercar o alejar"),
    ("Mayús", "Correr"),
    ("Espacio", "Saltar"),
    ("E", "Abrir, comprar, leer, aceptar"),
    ("F", "Subir a un vehículo"),
    ("Clic izquierdo", "Dar un puñetazo"),
    ("Clic derecho o R", "Apuntar (de cerca, atracar)"),
    ("Apuntando, clic izq.", "Disparar"),
    ("O / N", "Color y modo de la mira"),
    ("1 / 2 / 3", "Cambiar de arma"),
    ("4", "Manos vacías"),
    ("T", "Recargar"),
];
const DRIVING: [(&str, &str); 9] = [
    ("W / S", "Acelerar / frenar"),
    ("A / D", "Girar"),
    ("Espacio", "Freno de mano"),
    ("Mayús", "Nitro"),
    ("C", "Cámara lenta"),
    ("G", "Tipo de conducción"),
    ("Q", "Cambiar de emisora"),
    ("X", "Siguiente canción"),
    ("F", "Bajar"),
];
/// De turista.
const STROLLING: [(&str, &str); 8] = [
    ("W A S D o flechas", "Andar"),
    ("Ratón", "Mirar"),
    ("Rueda", "Acercar o alejar"),
    ("Mayús", "Correr"),
    ("Espacio", "Saltar"),
    ("E", "Abrir puertas, leer, entrar en el corro"),
    ("V", "Cámara libre, para volar"),
    ("Q / E volando", "Bajar / subir"),
];
/// Teclas de guardar y cargar: de turista no valen.
const SAVING: [&str; 2] = ["F5", "F9"];
const ALWAYS: [(&str, &str); 7] = [
    ("Esc o P", "Pausa"),
    ("F5", "Guardar partida"),
    ("F9", "Cargar partida"),
    ("F11", "Pantalla completa"),
    ("M", "Silenciar"),
    ("+ / −", "Volumen"),
    ("K", "Sacudida de cámara"),
];

fn item_label(menu: &Menu, screen: Screen, item: Item) -> String {
    let text = match item {
        Item::Cities => "Elegir localidad",
        Item::City(i) => {
            let name = menu.cities.get(i).map_or("", |c| c.name.as_str());
            return if i == 0 { format!("{name}  (abierta)") } else { name.into() };
        }
        Item::Continue => "Continuar",
        Item::NewGame => "Nueva partida",
        Item::Tourist => "Modo turista",
        Item::Resume => "Continuar",
        Item::Save => "Guardar partida  (F5)",
        Item::Load => "Cargar partida  (F9)",
        Item::Controls => "Controles",
        Item::Settings => "Ajustes",
        Item::Quit if screen == Screen::Title => "Salir",
        Item::Quit => "Salir al escritorio",
        Item::Back => "Volver  (Esc)",
        Item::Quality => "Calidad gráfica",
        Item::Fullscreen => "Pantalla completa  (F11)",
        Item::Volume => "Volumen general  (+/−)",
        Item::Mouse => "Velocidad del ratón",
        Item::InvertY => "Invertir arriba y abajo",
        Item::Shake => "Sacudida de cámara  (K)",
        Item::ActionCamera => "Cámara de acción al conducir",
        Item::ActionCameraIntensity => "Intensidad de la cámara",
        Item::CrosshairColor => "Color de la mira  (O)",
        Item::CrosshairOutline => "Borde oscuro de la mira",
        Item::CrosshairStyle => "Comportamiento de la mira  (N)",
        Item::Mcp => "Servidor MCP, para agentes de IA",
        Item::McpActive => "Servidor encendido",
        Item::McpPort => "Puerto",
        Item::McpLevel => "Qué puede hacer el agente",
        Item::McpToken => "Copiar token",
        Item::McpRenew => "Regenerar token",
    };
    text.into()
}

fn button(item: Item) -> impl Bundle {
    (
        Row(item),
        bevy::ui_widgets::Button,
        bevy::ui_widgets::ActivateOnPress,
        Hovered::default(),
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::axes(Val::Px(14.0), Val::Px(11.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(8.0)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
    )
}

fn panel(width: f32) -> impl Bundle {
    (
        Node {
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(10.0),
            padding: UiRect::all(Val::Px(22.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(12.0)),
            ..default()
        },
        BackgroundColor(PANEL),
        BorderColor::all(PANEL_BORDER),
    )
}

/// Monta la pantalla que toque cuando cambia.
fn build_screen(mut commands: Commands, menu: Res<Menu>, mut shown: Local<Option<(Screen, usize)>>, old: Query<Entity, With<MenuRoot>>) {
    let want = menu.screen().map(|s| (s, menu.items().len()));
    if *shown == want {
        return;
    }
    *shown = want;
    for e in &old {
        commands.entity(e).despawn();
    }
    let Some((screen, _)) = want else { return };
    let items = menu.items();
    commands
        .spawn((
            MenuRoot,
            Veil,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(26.0),
                ..default()
            },
            BackgroundColor(veil(&menu, false)),
            // Por encima de todo el marcador y de los avisos.
            GlobalZIndex(50),
        ))
        .with_children(|root| match screen {
            Screen::Title => {
                root.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(12.0), ..default() }).with_children(|p| {
                    p.spawn((text_node("OPEN CITY", 124.0, TITLE), TextShadow { offset: Vec2::splat(4.0), color: Color::srgba(0.0, 0.0, 0.0, 0.6) }));
                    p.spawn((Node { width: Val::Px(220.0), height: Val::Px(5.0), border_radius: BorderRadius::all(Val::Px(3.0)), ..default() }, BackgroundColor(GOLD)));
                    p.spawn((text_node(&crate::city::current().file.name, 24.0, SOFT), TextShadow { offset: Vec2::splat(2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.6) }));
                });
                root.spawn(panel(420.0)).with_children(|p| list(p, &menu, screen, &items));
            }
            Screen::Pause => {
                root.spawn(panel(420.0)).with_children(|p| {
                    p.spawn(text_node("PAUSA", 34.0, TITLE));
                    list(p, &menu, screen, &items);
                });
            }
            Screen::Settings => {
                root.spawn(panel(820.0)).with_children(|p| {
                    p.spawn(text_node("AJUSTES", 34.0, TITLE));
                    list(p, &menu, screen, &items);
                });
            }
            Screen::Mcp => {
                root.spawn(panel(820.0)).with_children(|p| {
                    p.spawn(text_node("SERVIDOR MCP", 34.0, TITLE));
                    p.spawn((Label::Server, text_node("", 20.0, TEXT)));
                    p.spawn(text_node("Solo accesible desde este PC. Requiere token.", 16.0, SOFT));
                    list(p, &menu, screen, &items);
                });
            }
            Screen::Cities => {
                root.spawn(panel(620.0)).with_children(|p| {
                    p.spawn(text_node("ELEGIR LOCALIDAD", 34.0, TITLE));
                    list(p, &menu, screen, &items);
                });
            }
            Screen::Controls => {
                let always: Vec<_> = ALWAYS.into_iter().filter(|(k, _)| !menu.tourist || !SAVING.contains(k)).collect();
                let columns_of = if menu.tourist { vec![("Paseando", &STROLLING[..], 190.0), ("Siempre", &always, 92.0)] } else { vec![("A pie", &ON_FOOT[..], 190.0), ("Al volante", &DRIVING, 92.0), ("Siempre", &always, 92.0)] };
                root.spawn(panel(if menu.tourist { 940.0 } else { 1340.0 })).with_children(|p| {
                    p.spawn(text_node("CONTROLES", 34.0, TITLE));
                    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, column_gap: Val::Px(26.0), margin: UiRect::vertical(Val::Px(8.0)), ..default() }).with_children(|columns| {
                        for (title, keys, key_width) in columns_of {
                            columns.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(9.0), ..default() }).with_children(|c| {
                                c.spawn((text_node(title, 22.0, GOLD), Node { margin: UiRect::bottom(Val::Px(4.0)), ..default() }));
                                for (key, what) in keys {
                                    c.spawn(Node { column_gap: Val::Px(12.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                        r.spawn((
                                            Node { min_width: Val::Px(key_width), padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), border_radius: BorderRadius::all(Val::Px(6.0)), justify_content: JustifyContent::Center, ..default() },
                                            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.12)),
                                        ))
                                        .with_child((text_node(key, 16.0, TEXT), TextLayout::linebreak(LineBreak::NoWrap)));
                                        r.spawn((text_node(what, 17.0, SOFT), TextLayout::linebreak(LineBreak::NoWrap)));
                                    });
                                }
                            });
                        }
                    });
                    list(p, &menu, screen, &items);
                });
            }
        });
}

/// Las opciones y, debajo, el resultado y la ayuda.
fn list(p: &mut ChildSpawnerCommands, menu: &Menu, screen: Screen, items: &[Item]) {
    for &item in items {
        p.spawn(button(item)).with_children(|row| {
            row.spawn((text_node(&item_label(menu, screen, item), 20.0, TEXT), TextLayout::linebreak(LineBreak::NoWrap)));
            if item.is_setting() {
                row.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() }).with_children(|v| {
                    arrow(v, item, -1);
                    if matches!(item, Item::Volume | Item::Mouse) {
                        v.spawn((
                            Bar(item),
                            bevy::ui_widgets::Button,
                            RelativeCursorPosition::default(),
                            Node { width: Val::Px(170.0), height: Val::Px(16.0), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.16)),
                        ))
                        .with_child((Fill(item), Pickable::IGNORE, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() }, BackgroundColor(GOLD)));
                    }
                    // Ancho fijo: las flechas no se mueven al cambiar el valor.
                    v.spawn(Node { width: Val::Px(if matches!(item, Item::Volume | Item::Mouse) { 74.0 } else { 252.0 }), justify_content: JustifyContent::Center, ..default() })
                        .with_child((Label::Value(item), text_node("", 20.0, TEXT), TextLayout::linebreak(LineBreak::NoWrap)));
                    arrow(v, item, 1);
                });
            } else if matches!(item, Item::Mcp | Item::McpToken) {
                // En la columna de los demás valores, sin flechas.
                row.spawn(Node { width: Val::Px(332.0), justify_content: JustifyContent::Center, ..default() })
                    .with_child((Label::Value(item), text_node("", 20.0, TEXT), TextLayout::linebreak(LineBreak::NoWrap)));
            }
        });
    }
    // Siempre ocupan su línea: el panel no salta al aparecer un mensaje.
    if matches!(screen, Screen::Settings | Screen::Mcp) {
        p.spawn((Label::Help, text_node("", 16.0, SOFT), Node { min_height: Val::Px(22.0), ..default() }));
    } else if screen == Screen::Cities {
        // Dos líneas: las descripciones las escribe quien hace la ciudad.
        p.spawn((Label::Help, text_node("", 16.0, SOFT), Node { min_height: Val::Px(44.0), ..default() }));
    } else if screen != Screen::Controls {
        p.spawn((Label::Status, text_node("", 16.0, TEXT), Node { min_height: Val::Px(20.0), ..default() }));
    }
    let keys = match screen {
        Screen::Settings => "Flechas: elegir y cambiar · Esc: volver · también con el ratón",
        Screen::Mcp => "Flechas: elegir y cambiar · Con Mayús, puerto de 100 en 100 · Esc: volver",
        _ => "Flechas e Intro, o el ratón",
    };
    p.spawn(text_node(keys, 14.0, Color::srgba(1.0, 1.0, 1.0, 0.55)));
}

fn arrow(p: &mut ChildSpawnerCommands, item: Item, by: i32) {
    p.spawn((
        Arrow(item, by),
        bevy::ui_widgets::Button,
        bevy::ui_widgets::ActivateOnPress,
        Hovered::default(),
        Node { width: Val::Px(32.0), height: Val::Px(28.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border_radius: BorderRadius::all(Val::Px(6.0)), ..default() },
        BackgroundColor(Color::NONE),
    ))
    .with_child(text_node(if by < 0 { "‹" } else { "›" }, 24.0, TEXT));
}

/// Pasa a `menu::input` lo que hace el ratón.
#[allow(clippy::type_complexity)]
fn read_mouse(
    mut clicks: MessageWriter<Clicked>,
    mut moved: MessageReader<bevy::window::CursorMoved>,
    hovered: Query<(&Row, &Hovered)>,
    pressed: Query<(Option<&Row>, Option<&Arrow>), Added<Pressed>>,
    held: Query<(&Bar, &RelativeCursorPosition), With<Pressed>>,
) {
    // Solo si el ratón se mueve: quieto encima de una opción no le quita el sitio al teclado.
    if moved.read().count() > 0
        && let Some((row, _)) = hovered.iter().find(|(_, h)| h.0)
    {
        clicks.write(Clicked::Hover(row.0));
    }
    for (row, arrow) in &pressed {
        if let Some(a) = arrow {
            clicks.write(Clicked::Step(a.0, a.1));
        } else if let Some(r) = row {
            clicks.write(Clicked::Press(r.0));
        }
    }
    // Mientras se mantiene pulsada, la barra sigue al ratón.
    for (bar, at) in &held {
        if let Some(at) = at.normalized {
            clicks.write(Clicked::Set(bar.0, (at.x + 0.5).clamp(0.0, 1.0)));
        }
    }
}

/// El velo tapa la ciudad mientras se monta o se cambia la calidad, y luego la deja ver.
fn veil(menu: &Menu, preparing: bool) -> Color {
    let alpha = match menu.screen() {
        _ if menu.warming || preparing => 1.0,
        Some(Screen::Title) => 0.38,
        _ => 0.62,
    };
    Color::srgba(0.02, 0.03, 0.05, alpha)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn paint(
    menu: Res<Menu>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    (bank, shake, preparing, server): (Option<Res<SoundBank>>, Option<Res<CameraShake>>, Option<Res<crate::quality::Preparing>>, Option<Res<crate::mcp::Status>>),
    mut veils: Query<&mut BackgroundColor, With<Veil>>,
    mut rows: Query<(&Row, &mut BackgroundColor, &mut BorderColor), (Without<Veil>, Without<Arrow>)>,
    mut arrows: Query<(&Hovered, &mut BackgroundColor), (With<Arrow>, Without<Veil>)>,
    mut fills: Query<(&Fill, &mut Node)>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor)>,
) {
    if !menu.is_open() {
        return;
    }
    let preparing = preparing.is_some_and(|p| p.busy());
    let (volume, muted) = bank.as_ref().map_or((settings.volume, settings.muted), |b| b.volume());
    for mut v in &mut veils {
        let want = veil(&menu, preparing);
        // Se aclara poco a poco.
        let next = if v.0.alpha() > want.alpha() { v.0.with_alpha((v.0.alpha() - time.delta_secs().min(0.05) * 1.2).max(want.alpha())) } else { want };
        if v.0 != next {
            v.0 = next;
        }
    }
    let selected = menu.selected();
    for (row, mut bg, mut border) in &mut rows {
        let on = selected == Some(row.0);
        bg.set_if_neq(BackgroundColor(if on { GOLD.with_alpha(0.28) } else { Color::srgba(1.0, 1.0, 1.0, 0.07) }));
        border.set_if_neq(BorderColor::all(if on { GOLD } else { Color::srgba(1.0, 1.0, 1.0, 0.16) }));
    }
    for (h, mut bg) in &mut arrows {
        bg.set_if_neq(BackgroundColor(Color::srgba(1.0, 1.0, 1.0, if h.0 { 0.28 } else { 0.10 })));
    }
    for (f, mut node) in &mut fills {
        let share = match f.0 {
            Item::Volume if muted => 0.0,
            Item::Volume => volume,
            _ => (settings.mouse - MOUSE_RANGE.start()) / (MOUSE_RANGE.end() - MOUSE_RANGE.start()),
        };
        let want = Val::Percent(share * 100.0);
        if node.width != want {
            node.width = want;
        }
    }
    let yes = |b: bool| if b { "Sí" } else { "No" }.to_string();
    let server = server.map_or(crate::mcp::Status::Off, |s| *s);
    let (good, bad) = (Color::srgb(0.65, 0.9, 0.65), Color::srgb(1.0, 0.62, 0.5));
    for (label, mut text, mut color) in &mut labels {
        let (want, tint) = match label {
            Label::Value(item) => (
                match item {
                    Item::Quality => settings.quality.label().into(),
                    Item::Fullscreen => yes(settings.fullscreen),
                    Item::Volume if muted => "Mudo".into(),
                    Item::Volume => format!("{:.0} %", volume * 100.0),
                    Item::Mouse => format!("× {:.1}", settings.mouse).replace('.', ","),
                    Item::InvertY => yes(settings.invert_y),
                    Item::Shake => yes(shake.as_ref().map_or(settings.shake, |s| s.enabled)),
                    Item::ActionCamera => yes(settings.action_camera),
                    Item::ActionCameraIntensity => settings.action_camera_intensity.label().into(),
                    Item::CrosshairColor => city_crosshair::ReticleColors::label(settings.crosshair_color).into(),
                    Item::CrosshairOutline => yes(settings.crosshair_outline),
                    Item::CrosshairStyle => settings.crosshair_style.label().into(),
                    Item::Mcp => server.word().into(),
                    Item::McpActive => yes(settings.mcp_active),
                    Item::McpPort => settings.mcp_port.to_string(),
                    Item::McpLevel => settings.mcp_level.label().into(),
                    // Nunca el token: solo si lo hay.
                    Item::McpToken => if settings.mcp_token.is_some() { "••••••••" } else { "sin crear" }.into(),
                    _ => String::new(),
                },
                TEXT,
            ),
            Label::Server => (format!("Servidor MCP: {}", server.text()), match server {
                crate::mcp::Status::Off => SOFT,
                crate::mcp::Status::On(_) => good,
                crate::mcp::Status::Failed(_) => bad,
            }),
            Label::Status if menu.warming => ("Cargando la ciudad…".into(), SOFT),
            Label::Status if menu.status.is_none() && selected == Some(Item::Tourist) => ("Solo pasear: sin policía ni armas".into(), SOFT),
            Label::Status => menu.status.as_ref().map_or((String::new(), TEXT), |(s, ok)| (s.clone(), if *ok { good } else { bad })),
            Label::Help if preparing && !menu.warming => ("Preparando la imagen…".into(), SOFT),
            Label::Help => match (&menu.status, selected) {
                (Some((s, false)), _) => (s.clone(), bad),
                (Some((s, true)), _) if menu.screen() == Some(Screen::Mcp) => (s.clone(), good),
                (_, Some(Item::City(i))) => (menu.cities.get(i).map_or(String::new(), |c| c.about.clone()), SOFT),
                (_, Some(Item::Back)) if menu.screen() == Some(Screen::Cities) => ("Al elegir otra, el juego se cierra y se vuelve a abrir en ella. Cada ciudad tiene su partida.".into(), SOFT),
                _ => (selected.map_or("", |i| help(i, &settings)).into(), SOFT),
            },
        };
        if text.0 != want {
            text.0 = want;
        }
        color.set_if_neq(TextColor(tint));
    }
}

fn help(item: Item, settings: &Settings) -> &'static str {
    match item {
        Item::Quality => settings.quality.describe(),
        Item::Fullscreen => "Ocupa toda la pantalla, sin bordes.",
        Item::Volume => "Todo el sonido del juego. M lo silencia.",
        Item::Mouse => "A pie, apuntando y conduciendo.",
        Item::InvertY => "Mover el ratón hacia delante mira hacia abajo.",
        Item::Shake => "La imagen tiembla con las explosiones.",
        Item::ActionCamera => "Cámara dinámica al conducir: FOV, frenada, derrape y cambios.",
        Item::ActionCameraIntensity => "Cuánto se mueve la cámara de acción: suave, normal o marcada.",
        Item::CrosshairColor => "Color de la cruz al apuntar. O lo cambia.",
        Item::CrosshairOutline => "Borde oscuro alrededor de la cruz para fondos claros.",
        Item::CrosshairStyle => "Dinámica abre al disparar y moverse; fija no se mueve.",
        Item::Mcp => "Deja que un agente de IA de este PC mire la partida y actúe en ella.",
        Item::McpActive => "Al apagarlo se cierra el puerto y nadie puede conectarse.",
        Item::McpPort => "De 1024 a 65535. Cámbialo si está ocupado.",
        Item::McpLevel => settings.mcp_level.describe(),
        Item::McpToken => "La clave que hay que dar al agente. Intro la copia; no se enseña nunca.",
        Item::McpRenew => "Crea otra clave. Los agentes que usen la de antes dejan de entrar.",
        _ => "",
    }
}

/// Esconde el marcador detrás de la pantalla de inicio y de lo que se abre desde ella.
fn hide_hud(menu: Res<Menu>, mut roots: Query<(Entity, &mut Node), (Without<ChildOf>, Without<MenuRoot>)>, mut hidden: Local<HashMap<Entity, Display>>) {
    if menu.in_title() {
        for (e, mut node) in &mut roots {
            if node.display != Display::None {
                hidden.insert(e, node.display);
                node.display = Display::None;
            }
        }
    } else if !hidden.is_empty() {
        for (e, display) in hidden.drain() {
            if let Ok((_, mut node)) = roots.get_mut(e) {
                node.display = display;
            }
        }
    }
}
