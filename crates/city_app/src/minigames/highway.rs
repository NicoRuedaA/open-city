//! Lo que se ve del minijuego de aura: la pista de notas (`assets/ui/pista.wesl`), el marcador y los
//! cuadros de elegir nivel y de resultado.

use super::rules::{grade, State, Verdict};
use super::{Minigame, Phase};
use crate::aura::{CYAN, GOLD};
use crate::digits::{spawn_digits, Digits};
use crate::hud::text_node;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use city_proto::songs::{Rival, LANES};

/// Color de quien juega.
pub const VIOLET: Color = Color::srgb(0.76, 0.45, 1.0);
const LANE_TINTS: [Color; LANES.len()] = [Color::srgb(1.0, 0.30, 0.52), GOLD, Color::srgb(0.30, 0.92, 0.48), CYAN];
const PANEL: Color = Color::srgba(0.04, 0.06, 0.09, 0.86);
const PALE: Color = Color::srgb(0.98, 0.95, 0.82);
const GREY: Color = Color::srgb(0.66, 0.68, 0.72);

/// Notas que caben a la vez en la pista.
const NOTES: usize = 48;
const ROAD_PX: Vec2 = Vec2::new(780.0, 610.0);
/// Iguales que en `pista.wesl`.
const HALF: f32 = 0.47;
const FAR: f32 = 0.34;

#[derive(Debug, Clone, ShaderType)]
pub struct RoadLook {
    time: Vec4,
    lanes: [Vec4; LANES.len()],
    colors: [Vec4; LANES.len()],
    notes: [Vec4; NOTES],
}

#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub struct RoadMaterial {
    #[uniform(0)]
    look: RoadLook,
}

impl UiMaterial for RoadMaterial {
    fn fragment_shader() -> ShaderRef {
        "ui/pista.wesl".into()
    }
}

/// Todo lo que pinta el minijuego cuelga de aquí; se rehace al cambiar de pantalla.
#[derive(Component)]
pub(super) struct Screen;
#[derive(Component)]
pub(super) struct Verdicts;
#[derive(Component, Clone, Copy)]
pub(super) enum Figure {
    Mine,
    Theirs,
}
#[derive(Component)]
pub(super) struct Share;
#[derive(Component)]
pub(super) struct Done;
#[derive(Component, Clone, Copy)]
pub(super) enum Label {
    Times,
    Streak,
    Count,
}

pub(super) fn rival_name(rival: Rival) -> &'static str {
    match rival {
        Rival::Kid => "EL CHAVAL",
        Rival::Furry => "AQUA PAWS",
        Rival::Both => "LOS DOS",
    }
}
fn rival_tint(rival: Rival) -> Color {
    if rival == Rival::Kid { GOLD } else { CYAN }
}

/// Cifras con el punto de los miles.
pub(super) fn thousands(n: u32) -> String {
    let digits = n.to_string();
    digits.char_indices().fold(String::new(), |mut out, (i, c)| {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
        out
    })
}

/// Qué pantalla toca: si cambia, se pinta otra.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) enum Shown {
    #[default]
    Nothing,
    Choose(usize, usize),
    Play,
    Result,
}

pub(super) fn draw(mut commands: Commands, game: Res<Minigame>, best: Res<super::BestAura>, assets: Option<Res<AssetServer>>, roads: Option<ResMut<Assets<RoadMaterial>>>, old: Query<Entity, With<Screen>>, mut shown: Local<Shown>) {
    let want = match &game.phase {
        Phase::Off => Shown::Nothing,
        Phase::Choose => Shown::Choose(game.song, game.level),
        Phase::Play(_) => Shown::Play,
        Phase::Result(_) => Shown::Result,
    };
    if *shown == want {
        return;
    }
    let (Some(assets), Some(mut roads)) = (assets, roads) else { return };
    *shown = want;
    old.iter().for_each(|e| commands.entity(e).despawn());
    if want == Shown::Nothing || std::env::var_os("OC_HIDE_HUD").is_some() {
        return;
    }
    let full = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() };
    commands.spawn((Name::new("minijuego: pantalla"), Screen, full, ZIndex(19))).with_children(|root| match &game.phase {
        Phase::Off => {}
        Phase::Choose => choose(root, &game, &best),
        Phase::Play(_) => play(root, &game, &assets, &mut roads),
        Phase::Result(_) => result(root, &game),
    });
}

/// Cuadro centrado, bajo los que bailan.
fn panel(root: &mut ChildSpawnerCommands, fill: impl FnOnce(&mut ChildSpawnerCommands)) {
    root.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(70.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(10.0),
            padding: UiRect::axes(Val::Px(34.0), Val::Px(22.0)),
            border_radius: BorderRadius::all(Val::Px(12.0)),
            ..default()
        },
        BackgroundColor(PANEL),
    ))
    .with_children(fill);
}

fn choose(root: &mut ChildSpawnerCommands, game: &Minigame, best: &super::BestAura) {
    let song = &game.songs[game.song];
    panel(root, |p| {
        p.spawn(text_node("FARMEAR AURA", 38.0, VIOLET));
        let arrows = if game.songs.len() > 1 { ["<  ", "  >"] } else { [""; 2] };
        p.spawn(text_node(&format!("{}«{}»{}", arrows[0], song.title, arrows[1]), 22.0, PALE));
        for (i, level) in song.levels.iter().enumerate() {
            let on = i == game.level;
            let record = best.0.get(&game.key(i)).map_or("sin jugar".into(), |a| format!("récord {}", thousands(*a)));
            let row = (Node { width: Val::Px(700.0), justify_content: JustifyContent::SpaceBetween, padding: UiRect::axes(Val::Px(16.0), Val::Px(9.0)), border_radius: BorderRadius::all(Val::Px(7.0)), ..default() }, BackgroundColor(if on { VIOLET.with_alpha(0.32) } else { Color::NONE }));
            p.spawn(row).with_children(|r| {
                let color = if on { Color::WHITE } else { GREY };
                for (text, wide) in [(level.name.clone(), 150.0), (format!("contra {}", rival_name(level.rival).to_lowercase().replace("aqua paws", "Aqua Paws")), 240.0), (if level.prize > 0 { format!("{} $", level.prize) } else { String::new() }, 90.0), (record, 190.0)] {
                    r.spawn(Node { width: Val::Px(wide), ..default() }).with_child(text_node(&text, 20.0, color));
                }
            });
        }
        p.spawn(text_node("Pulsa cada tecla cuando su nota llegue al aro: A S D F, o las flechas", 17.0, PALE));
        p.spawn(text_node("Arriba y abajo: elegir - E: empezar - Esc: salir", 16.0, GREY));
    });
}

fn play(root: &mut ChildSpawnerCommands, game: &Minigame, assets: &AssetServer, roads: &mut Assets<RoadMaterial>) {
    let level = game.level();
    let road = Node { position_type: PositionType::Absolute, bottom: Val::Px(0.0), width: Val::Px(ROAD_PX.x), height: Val::Px(ROAD_PX.y), ..default() };
    root.spawn((MaterialNode(roads.add(RoadMaterial { look: RoadLook { time: Vec4::ONE, lanes: default(), colors: default(), notes: [Vec4::ZERO; NOTES] } })), road)).with_children(|r| {
        // La letra de cada tecla, bajo su aro.
        let y = 0.955;
        for (i, key) in LANES.iter().enumerate() {
            let x = 0.5 + HALF * (FAR + (1.0 - FAR) * y) * (i as f32 * 0.5 - 0.75);
            r.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(x * ROAD_PX.x - 30.0), top: Val::Px(y * ROAD_PX.y - 16.0), width: Val::Px(60.0), justify_content: JustifyContent::Center, ..default() })
                .with_child(text_node(&key.to_string(), 26.0, LANE_TINTS[i]));
        }
        r.spawn(Node { position_type: PositionType::Absolute, top: Val::Px(ROAD_PX.y * 0.52), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() })
            .with_child((Verdicts, text_node("", 40.0, Color::WHITE), TextShadow::default(), UiTransform::default()));
        r.spawn(Node { position_type: PositionType::Absolute, top: Val::Px(ROAD_PX.y * 0.2), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() })
            .with_child((Label::Count, text_node("", 84.0, Color::WHITE), TextShadow::default()));
    });
    // Racha y multiplicador, a la derecha de la pista.
    root.spawn(Node { position_type: PositionType::Absolute, bottom: Val::Px(250.0), left: Val::Percent(50.0), margin: UiRect::left(Val::Px(400.0)), flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), padding: UiRect::axes(Val::Px(14.0), Val::Px(8.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() })
        .insert(BackgroundColor(PANEL))
        .with_children(|p| {
            p.spawn((Label::Times, text_node("x1", 54.0, VIOLET)));
            p.spawn((Label::Streak, text_node("racha 0", 18.0, PALE)));
        });
    // Quién va ganando.
    root.spawn((Node { position_type: PositionType::Absolute, top: Val::Px(34.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(7.0), padding: UiRect::axes(Val::Px(16.0), Val::Px(9.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() }, BackgroundColor(PANEL)))
        .with_children(|p| {
            p.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(14.0), ..default() }).with_children(|row| {
                row.spawn(text_node("TÚ", 20.0, VIOLET));
                spawn_digits(row, assets, Figure::Mine, 30.0, 6);
                row.spawn((Node { width: Val::Px(280.0), height: Val::Px(15.0), border_radius: BorderRadius::all(Val::Px(3.0)), overflow: Overflow::clip(), ..default() }, BackgroundColor(rival_tint(level.rival))))
                    .with_child((Share, Node { width: Val::Percent(50.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(VIOLET)));
                spawn_digits(row, assets, Figure::Theirs, 30.0, 6);
                row.spawn(text_node(rival_name(level.rival), 20.0, rival_tint(level.rival)));
            });
            // Lo que queda de canción.
            p.spawn((Node { width: Val::Percent(100.0), height: Val::Px(4.0), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14))))
                .with_child((Done, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(PALE)));
        });
    root.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(34.0), bottom: Val::Px(34.0), padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)), border_radius: BorderRadius::all(Val::Px(7.0)), ..default() }, BackgroundColor(PANEL)))
        .with_child(text_node("P: pausa - Esc: dejarlo", 15.0, PALE));
}

fn result(root: &mut ChildSpawnerCommands, game: &Minigame) {
    let Phase::Result(end) = &game.phase else { return };
    let level = game.level();
    let (title, color) = if end.won { ("¡HAS GANADO!", VIOLET) } else { ("TE HAN GANADO EN AURA", rival_tint(level.rival)) };
    panel(root, |p| {
        p.spawn(text_node(title, 40.0, color));
        p.spawn(text_node(grade(end.share), 24.0, PALE));
        p.spawn(text_node(&format!("Tú {} - {} {}", thousands(end.mine), rival_name(level.rival), thousands(end.theirs)), 24.0, Color::WHITE));
        p.spawn(text_node(&format!("Notas {} de {} - Mejor racha {}", end.hits, end.notes, end.streak), 19.0, GREY));
        if end.record {
            p.spawn(text_node("¡Récord nuevo!", 20.0, GOLD));
        }
        if end.prize > 0 {
            p.spawn(text_node(&format!("+{} $", end.prize), 26.0, Color::srgb(0.45, 0.92, 0.45)));
        }
        p.spawn(text_node("E: otra vez - Esc: salir", 16.0, GREY));
    });
}

fn set_text(text: &mut Mut<Text>, want: String) {
    if text.0 != want {
        text.0 = want;
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn refresh(
    game: Res<Minigame>,
    pad: Res<super::Pad>,
    mut roads: Option<ResMut<Assets<RoadMaterial>>>,
    road: Query<&MaterialNode<RoadMaterial>>,
    mut figures: Query<(&Figure, &mut Digits)>,
    mut bars: Query<(&mut Node, Has<Share>), Or<(With<Share>, With<Done>)>>,
    mut verdict: Query<(&mut Text, &mut TextColor, &mut UiTransform), (With<Verdicts>, Without<Label>)>,
    mut labels: Query<(&Label, &mut Text), Without<Verdicts>>,
) {
    let Phase::Play(p) = &game.phase else { return };
    let round = &p.round;
    if let (Some(roads), Ok(node)) = (&mut roads, road.single())
        && let Some(mut m) = roads.get_mut(&node.0)
    {
        let look = &mut m.look;
        look.time = Vec4::new(p.clock, p.fall_s, p.beat_s, (round.times() - 1) as f32 / (super::rules::MAX_TIMES - 1) as f32);
        for i in 0..LANES.len() {
            look.lanes[i] = Vec4::new(f32::from(pad.held[i]), p.flash[i], p.wrong[i], f32::from(round.holding(i)));
            look.colors[i] = LANE_TINTS[i].to_linear().to_vec4();
        }
        look.notes = [Vec4::ZERO; NOTES];
        let seen = round.notes.iter().filter(|n| {
            let left = n.at - p.clock;
            left < p.fall_s && left + n.len > -0.35 && (n.state != State::Hit)
        });
        for (slot, n) in look.notes.iter_mut().zip(seen) {
            let how = match n.state {
                State::Holding => 2.0,
                State::Missed => 3.0,
                _ => 1.0,
            };
            *slot = Vec4::new(n.lane as f32, n.at - p.clock, n.len, how);
        }
    }
    let (mine, theirs) = (round.aura, round.rival(p.clock));
    for (which, mut digits) in &mut figures {
        let (n, tint) = match which {
            Figure::Mine => (mine, VIOLET),
            Figure::Theirs => (theirs, rival_tint(game.level().rival)),
        };
        Digits::show(&mut digits, &n.to_string(), tint);
    }
    for (mut node, share) in &mut bars {
        let part = if share { (mine as f32 + 500.0) / (mine as f32 + theirs as f32 + 1000.0) } else { (p.clock / round.length_s).clamp(0.0, 1.0) };
        let want = Val::Percent((part * 200.0).round() / 2.0);
        if node.width != want {
            node.width = want;
        }
    }
    if let Ok((mut text, mut color, mut t)) = verdict.single_mut() {
        let (said, age) = p.said;
        let (line, tint) = match said {
            _ if age > 0.6 => ("", Color::WHITE),
            Some(Verdict::Perfect) => ("¡PERFECTO!", PALE),
            Some(Verdict::Good) => ("BIEN", Color::srgb(0.62, 0.85, 1.0)),
            Some(Verdict::Miss) => ("FALLO", Color::srgb(1.0, 0.30, 0.26)),
            None => ("", Color::WHITE),
        };
        set_text(&mut text, line.into());
        color.0 = tint.with_alpha(((0.6 - age) / 0.25).clamp(0.0, 1.0));
        t.scale = Vec2::splat(1.0 + 0.35 * (-age / 0.05).exp());
    }
    for (label, mut text) in &mut labels {
        // Cuenta atrás hasta la primera nota.
        let left = (-p.clock / p.beat_s).ceil() as i32;
        let want = match label {
            Label::Times => format!("x{}", round.times()),
            Label::Streak => format!("racha {}", round.streak),
            Label::Count if left > 4 => String::new(),
            Label::Count if left > 1 => (left - 1).to_string(),
            Label::Count if left == 1 => "¡YA!".into(),
            Label::Count => String::new(),
        };
        set_text(&mut text, want);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn big_numbers_are_split() {
        assert_eq!([0, 67, 6700, 1_234_567].map(super::thousands), ["0", "67", "6.700", "1.234.567"]);
    }
}
