//! Lo que dice la gente. Suena una voz inventada (`crate::sound`), que grita pero no dice palabras, y
//! lo dicho se lee en un bocadillo sobre la cabeza.

use crate::drivers::Manned;
use crate::pedestrian::{Panic, Pedestrian};
use crate::player::MainCamera;
use crate::rocketbox::{cast, RocketboxAvatar, RocketboxPed};
use crate::sound::{Clip, SoundBank};
use bevy::prelude::*;

/// Lo que dura un bocadillo (s), cuántos caben y desde dónde se leen (m).
const SHOWN_S: f32 = 2.4;
const MOST: usize = 5;
const READ_M: f32 = 28.0;
/// Ancho reservado a cada uno, centrado sobre la cabeza (px).
const WIDTH: f32 = 340.0;
/// Entre grito y grito de la gente que huye (s).
const SCREAM_EVERY_S: f32 = 1.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// Le has quitado el coche.
    Thief,
    /// Le tapas el paso.
    Move,
    Pain,
    Insult,
    Bumped,
    /// Se enfrentaba a ti y se echa atrás.
    GiveUp,
    /// Le apuntas.
    Mercy,
    /// Te da el dinero.
    TakeIt,
    /// El de la tienda, cuando te vas.
    Police,
    Scream,
}

impl Line {
    fn words(self) -> &'static [&'static str] {
        match self {
            Line::Thief => &["¡Eh, mi coche!", "¡Al ladrón!", "¡Que me roban el coche!", "¡Devuélvemelo!"],
            Line::Move => &["¡Quita de ahí!", "¡Venga, hombre!", "¡Que es para hoy!", "¡Muévete!"],
            Line::Pain => &["¡Ay!", "¡Au!", "¡Uf!", "¡Para!"],
            Line::Insult => &["¡Imbécil!", "¡Sinvergüenza!", "¿Pero tú de qué vas?", "¡Te vas a enterar!", "¡Ven aquí si te atreves!", "¡Payaso!"],
            Line::Bumped => &["¡Eh, cuidado!", "¡Mira por dónde vas!", "¿Estás ciego?", "¡Sin empujar!"],
            Line::GiveUp => &["¡Vale, vale, tranquilo!", "¡Que lleva un arma!", "¡Me voy, me voy!"],
            Line::Mercy => &["¡No dispares!", "¡No me hagas nada!", "¡Por favor, no!"],
            Line::TakeIt => &["¡Toma, llévatelo!", "¡Es todo lo que tengo!", "¡Coge lo que quieras!"],
            Line::Police => &["¡Policía! ¡Me han atracado!", "¡Socorro! ¡Un atraco!"],
            Line::Scream => &["¡Aaah!", "¡Socorro!", "¡Ayuda!"],
        }
    }

    fn clip(self, female: bool) -> Clip {
        let both = match self {
            Line::Pain => [Clip::PainMan, Clip::PainWoman],
            Line::Thief | Line::Move | Line::Bumped => [Clip::ShoutMan, Clip::ShoutWoman],
            Line::Insult | Line::Police | Line::GiveUp => [Clip::RantMan, Clip::RantWoman],
            Line::Mercy | Line::TakeIt => [Clip::PleadMan, Clip::PleadWoman],
            Line::Scream => [Clip::ScreamMan, Clip::ScreamWoman],
        };
        both[usize::from(female)]
    }

    /// No se corta lo que está diciendo por algo menos importante.
    fn weight(self) -> u8 {
        match self {
            Line::Scream | Line::Bumped | Line::Move => 0,
            Line::Pain => 1,
            _ => 2,
        }
    }
}

/// `who` (una persona, o un coche con conductor) dice algo.
#[derive(Message, Debug, Clone, Copy)]
pub struct Say {
    pub who: Entity,
    pub line: Line,
}

#[derive(Component, Debug)]
struct Bubble {
    who: Entity,
    left_s: f32,
    weight: u8,
}

pub struct VoicesPlugin;

impl Plugin for VoicesPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Say>()
            .add_systems(Update, (scream, speak).chain().run_if(crate::hud::not_paused))
            .add_systems(PostUpdate, follow.after(TransformSystems::Propagate).before(bevy::ui::UiSystems::Prepare));
    }
}

/// De los que echan a correr cerca, grita alguno de vez en cuando.
#[allow(clippy::type_complexity)]
fn scream(
    time: Res<Time>,
    mut quiet_s: Local<f32>,
    mut turn: Local<u32>,
    cam: Query<&Transform, With<MainCamera>>,
    scared: Query<(Entity, &Transform), (Added<Panic>, Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<MainCamera>)>,
    mut say: MessageWriter<Say>,
) {
    *quiet_s -= time.delta_secs();
    let Ok(cam) = cam.single() else { return };
    if *quiet_s > 0.0 {
        return;
    }
    let near = scared.iter().map(|(e, t)| (t.translation.distance(cam.translation), e)).filter(|(d, _)| *d < READ_M).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, who)) = near {
        *turn += 1;
        *quiet_s = SCREAM_EVERY_S + (*turn % 4) as f32 * 0.35;
        say.write(Say { who, line: Line::Scream });
    }
}

/// Volumen de una voz a `d` m.
fn loudness(d: f32) -> f32 {
    0.75 / (1.0 + (d / 9.0).powi(2))
}

#[allow(clippy::type_complexity)]
fn speak(
    mut commands: Commands,
    mut said: MessageReader<Say>,
    mut turn: Local<usize>,
    cam: Query<&Transform, With<MainCamera>>,
    people: Query<(&Transform, Option<&RocketboxAvatar>, Option<&Manned>), Without<MainCamera>>,
    bubbles: Query<(Entity, &Bubble)>,
    bank: Option<Res<SoundBank>>,
) {
    let Ok(cam) = cam.single() else { return };
    let mut now: Vec<Entity> = Vec::new();
    for Say { who, line } in said.read() {
        let Ok((t, avatar, manned)) = people.get(*who) else { continue };
        let d = t.translation.distance(cam.translation);
        let old = bubbles.iter().find(|(_, b)| b.who == *who);
        if d > READ_M || now.contains(who) || old.is_some_and(|(_, b)| b.left_s > SHOWN_S - 1.2 && b.weight >= line.weight()) || (old.is_none() && bubbles.iter().len() + now.len() >= MOST) {
            continue;
        }
        now.push(*who);
        *turn += 1;
        let identity = avatar.map(|a| a.identity()).or(manned.map(|m| m.identity()));
        let female = identity.is_some_and(|i| cast().identities[i].female);
        if let Some(bank) = &bank {
            // Cada persona tiene siempre su tono.
            let tone = 0.92 + (who.to_bits() % 7) as f32 * 0.028;
            bank.play(&mut commands, line.clip(female), loudness(d), tone);
        }
        if let Some((e, _)) = old {
            commands.entity(e).despawn();
        }
        if std::env::var_os("OC_HIDE_HUD").is_some() {
            continue;
        }
        let words = line.words();
        let text = words[(*turn + who.to_bits() as usize) % words.len()];
        commands
            .spawn((
                Name::new("bocadillo"),
                Bubble { who: *who, left_s: SHOWN_S, weight: line.weight() },
                Node { position_type: PositionType::Absolute, width: Val::Px(WIDTH), justify_content: JustifyContent::Center, ..default() },
                Visibility::Hidden,
                // Debajo de los paneles y del menú.
                GlobalZIndex(-1),
            ))
            .with_children(|b| {
                b.spawn((Node { padding: UiRect::axes(Val::Px(11.0), Val::Px(5.0)), border_radius: BorderRadius::all(Val::Px(12.0)), ..default() }, BackgroundColor(Color::srgba(0.97, 0.97, 0.95, 0.93))))
                    .with_child(crate::hud::text_node(text, 17.0, Color::srgb(0.07, 0.07, 0.08)));
            });
    }
}

/// Lleva cada bocadillo sobre la cabeza de quien habla.
#[allow(clippy::type_complexity)]
fn follow(
    time: Res<Time>,
    mut commands: Commands,
    scale: Option<Res<UiScale>>,
    paused: Option<Res<crate::hud::Paused>>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    people: Query<(&GlobalTransform, Has<RocketboxPed>, Has<Manned>)>,
    mut bubbles: Query<(Entity, &mut Bubble, &mut Node, &mut Visibility)>,
) {
    let Ok((camera, eye)) = cam.single() else { return };
    let paused = crate::hud::is_paused(&paused);
    let scale = scale.map_or(1.0, |s| s.0);
    for (e, mut b, mut node, mut vis) in &mut bubbles {
        if !paused {
            b.left_s -= time.delta_secs();
        }
        let Ok((t, crowd, car)) = people.get(b.who) else {
            commands.entity(e).despawn();
            continue;
        };
        if b.left_s <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let over = if crowd { 2.05 } else if car { 1.35 } else { 1.2 };
        let at = camera.world_to_viewport(eye, t.translation() + Vec3::Y * over).ok().filter(|_| !paused);
        vis.set_if_neq(if at.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(at) = at {
            let at = at / scale;
            (node.left, node.top) = (Val::Px(at.x - WIDTH / 2.0), Val::Px(at.y - 34.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_speaks_at_a_time_and_far_away_nobody_hears() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_message::<Say>().add_systems(Update, speak);
        app.world_mut().spawn((MainCamera { yaw: 0.0, pitch: 0.0 }, Transform::default()));
        let near = app.world_mut().spawn(Transform::from_xyz(0.0, 0.0, -5.0)).id();
        let far = app.world_mut().spawn(Transform::from_xyz(0.0, 0.0, -90.0)).id();
        for who in [near, near, far] {
            app.world_mut().write_message(Say { who, line: Line::Insult });
        }
        app.update();
        let mut q = app.world_mut().query::<&Bubble>();
        assert_eq!(q.iter(app.world()).map(|b| b.who).collect::<Vec<_>>(), [near]);
        assert!(loudness(2.0) > loudness(12.0) && loudness(28.0) < 0.1);
    }
}
