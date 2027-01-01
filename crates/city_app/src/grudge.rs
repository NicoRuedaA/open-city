//! Cada persona tiene su carácter ([`temper`]): si le pegas o le quitas el coche, unas huyen, otras
//! te insultan y otras te devuelven los golpes. Quien se enfada te sigue un rato, te saca del coche
//! si te quedas parado y se echa atrás en cuanto ve una pistola.

use crate::driving::KnockedDown;
use crate::fists::{shift, turn_to, Arms, Punched, Stance, HIT_S, REACH_M};
use crate::pedestrian::{capsule_push, vehicle_capsule, Busy, Panic, Pedestrian, Stunt, HALF_HEIGHT, WALK_SPEED};
use crate::people::PlayerHurt;
use crate::player::{Driving, Notice};
use crate::police::Police;
use crate::rocketbox::RocketboxPed;
use crate::sound::{Clip, SoundBank};
use crate::traffic::AiCar;
use crate::voices::{Line, Say};
use crate::weapon::{Aiming, ShotFired};
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{Vehicle, VehicleSpec};

/// Lo que dura el enfado (s) y hasta dónde te sigue (m).
const ANGRY_S: f32 = 18.0;
const GIVES_UP_M: f32 = 20.0;
const RUN_MS: f32 = 3.5;
/// Donde se planta para pegar (m).
const STANCE_M: f32 = 1.05;
/// Hasta esta altura (m) un escalón se sube de una vez, como quien pasea; lo más alto, poco a poco.
const KERB_M: f32 = 0.2;
/// Entre golpe y golpe (s), y la vida que quita cada uno.
const EVERY_S: f32 = 1.15;
const DAMAGE: f32 = 7.0;
/// Coche casi parado (m/s) y lo que tarda en sacarte de él (s).
const SLOW_MS: f32 = 1.8;
const DRAG_OUT_S: f32 = 1.8;
/// Huye de un arma que le apunta desde menos de esto (m), y de un tiro más cerca que esto.
const GUN_M: f32 = 12.0;
const SHOT_M: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Temper {
    Flees,
    Insults,
    Fights,
}

/// El carácter de cada cual, siempre el mismo.
pub fn temper(seed: u64) -> Temper {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    match (z ^ (z >> 27)) % 100 {
        0..35 => Temper::Fights,
        35..65 => Temper::Insults,
        _ => Temper::Flees,
    }
}

/// Le has hecho algo: en cuanto esté de pie y pase `wait_s`, reacciona.
#[derive(Component, Debug)]
pub struct Grudge {
    mood: Temper,
    wait_s: f32,
    /// Ya ha gritado lo suyo y se queda mirando.
    said: bool,
}

impl Grudge {
    pub fn new(mood: Temper, wait_s: f32) -> Self {
        Self { mood, wait_s, said: false }
    }
}

/// Va a por el jugador.
#[derive(Component, Debug)]
pub struct Angry {
    left_s: f32,
    cool_s: f32,
    /// Lo que falta para que llegue su golpe (s).
    lands_in: Option<f32>,
    /// Lo que lleva tirando de la puerta del coche (s).
    pull_s: f32,
    talk_s: f32,
}

impl Default for Angry {
    fn default() -> Self {
        Self { left_s: ANGRY_S, cool_s: 0.5, lands_in: None, pull_s: 0.0, talk_s: 2.5 }
    }
}

pub struct GrudgePlugin;

impl Plugin for GrudgePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Say>()
            .add_message::<Punched>()
            .add_message::<PlayerHurt>()
            .add_message::<Notice>()
            .add_message::<ShotFired>()
            .add_systems(Update, (take_offence, bump, brood, pursue).chain().after(crate::fists::FistsSet).run_if(crate::hud::not_paused).run_if(crate::diag::ia_encendida));
    }
}

/// Deja de estar llevada por otro y sale corriendo de `threat`.
pub fn scare_off(commands: &mut Commands, e: Entity, threat: Vec3) {
    commands.entity(e).remove::<(Busy, Angry, Grudge)>().insert(Panic::new(threat, false, WALK_SPEED));
}

/// Quien encaja un golpe y tiene carácter, lo devuelve; los demás ya huyen por el alboroto.
#[allow(clippy::type_complexity)]
fn take_offence(
    mut commands: Commands,
    mut punched: MessageReader<Punched>,
    mut people: Query<(&mut Transform, Option<&mut Pedestrian>, Option<&Panic>, Option<&Name>), (Without<Police>, Without<Stunt>, Without<crate::pedestrian::Fearless>, Without<crate::stickup::Clerk>)>,
    angry: Query<(), With<Angry>>,
    mut say: MessageWriter<Say>,
) {
    for Punched { who, floored } in punched.read() {
        let Ok((mut t, ped, panic, name)) = people.get_mut(*who) else { continue };
        say.write(Say { who: *who, line: Line::Pain });
        if name.is_some_and(|n| crate::rocketbox::is_police(n)) {
            continue;
        }
        if *floored {
            // Tumbado se le pasan las ganas.
            if let Some(panic) = panic {
                panic.stand(&mut t, ped.is_none());
            }
            commands.entity(*who).remove::<(Angry, Panic)>().insert((Busy, Grudge::new(Temper::Flees, 0.0)));
            continue;
        }
        if angry.contains(*who) || temper(who.to_bits()) != Temper::Fights {
            continue;
        }
        if let Some(panic) = panic {
            panic.stand(&mut t, ped.is_none());
        }
        if let Some(mut ped) = ped {
            ped.speed = WALK_SPEED;
            ped.witness = None;
        }
        commands.entity(*who).remove::<Panic>().insert((Busy, Angry::default(), Arms::new(Stance::Guard)));
        say.write(Say { who: *who, line: Line::Insult });
    }
}

/// Al chocar con alguien por la calle, se queja.
#[allow(clippy::type_complexity)]
fn bump(
    time: Res<Time>,
    mut quiet_s: Local<f32>,
    driving: Res<Driving>,
    player: Query<&Transform, With<PlayerCharacter>>,
    people: Query<(Entity, &Transform, Option<&Pedestrian>), (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<Busy>, Without<Panic>, Without<KnockedDown>, Without<Police>, Without<Stunt>, Without<crate::aura::Fighter>, Without<PlayerCharacter>)>,
    mut say: MessageWriter<Say>,
) {
    *quiet_s -= time.delta_secs();
    let Ok(at) = player.single() else { return };
    if *quiet_s > 0.0 || driving.0.is_some() {
        return;
    }
    let near = |t: &Transform| (t.translation - at.translation).with_y(0.0).length() < 0.5 && (t.translation.y - at.translation.y).abs() < 1.6;
    if let Some((who, ..)) = people.iter().find(|(_, t, p)| p.is_none_or(|p| p.placed) && near(t)) {
        *quiet_s = 5.0;
        say.write(Say { who, line: Line::Bumped });
    }
}

/// Recién levantado o recién salido del coche: decide qué hace.
#[allow(clippy::type_complexity)]
fn brood(
    time: Res<Time>,
    mut commands: Commands,
    driving: Res<Driving>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Grudge>)>,
    cars: Query<&Transform, (With<Vehicle>, Without<Grudge>)>,
    mut people: Query<(Entity, &mut Transform, &mut Grudge, Has<RocketboxPed>), Without<KnockedDown>>,
    mut say: MessageWriter<Say>,
) {
    let Some(at) = driving.0.and_then(|e| cars.get(e).ok()).or_else(|| player.single().ok()).map(|t| t.translation) else { return };
    for (e, mut t, mut g, crowd) in &mut people {
        g.wait_s -= time.delta_secs();
        let to = (at - t.translation).with_y(0.0);
        if g.mood != Temper::Flees {
            turn_to(&mut t, crowd, to, time.delta_secs() * 9.0);
        }
        if g.wait_s > 0.0 {
            continue;
        }
        match g.mood {
            Temper::Flees => scare_off(&mut commands, e, at),
            Temper::Insults if !g.said => {
                (g.said, g.wait_s) = (true, 3.0);
                say.write(Say { who: e, line: Line::Insult });
            }
            Temper::Insults => {
                commands.entity(e).remove::<(Grudge, Busy)>();
            }
            Temper::Fights => {
                commands.entity(e).remove::<Grudge>().insert((Angry::default(), Arms::new(Stance::Guard)));
                say.write(Say { who: e, line: Line::Insult });
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn pursue(
    time: Res<Time>,
    mut commands: Commands,
    spatial: SpatialQuery,
    bodies: Query<&RigidBody>,
    mut driving: ResMut<Driving>,
    aiming: Res<Aiming>,
    mut player: Query<(Entity, &mut Transform, &mut Visibility), (With<PlayerCharacter>, Without<Angry>)>,
    cars: Query<(Entity, &Transform, &Collider, Option<&LinearVelocity>, Option<&VehicleSpec>), (Or<(With<Vehicle>, With<AiCar>)>, Without<Angry>, Without<PlayerCharacter>)>,
    mut people: Query<(Entity, &mut Transform, &mut Angry, &mut Arms, Option<&mut RocketboxPed>, Has<KnockedDown>)>,
    mut shots: MessageReader<ShotFired>,
    bank: Option<Res<SoundBank>>,
    (mut say, mut hurt, mut notice): (MessageWriter<Say>, MessageWriter<PlayerHurt>, MessageWriter<Notice>),
) {
    let fired = shots.read().count() > 0;
    let dt = time.delta_secs().min(0.05);
    let Ok((pe, mut pt, mut seen)) = player.single_mut() else { return };
    if people.is_empty() {
        return;
    }
    let solid = |e: Entity| bodies.get(e).is_ok_and(|b| b.is_static());
    let capsules: Vec<_> = cars
        .iter()
        .filter_map(|(_, t, c, ..)| c.shape_scaled().as_cuboid().map(|c| vehicle_capsule(t, c.half_extents.z * 2.0, c.half_extents.x * 2.0)))
        .collect();
    for (e, mut t, mut mad, mut arms, mut crowd, down) in &mut people {
        if down {
            continue;
        }
        mad.left_s -= dt;
        mad.cool_s -= dt;
        mad.talk_s -= dt;
        let ride = driving.0.and_then(|c| cars.get(c).ok());
        let target = ride.map_or(pt.translation, |(_, c, ..)| c.translation);
        let to = (target - t.translation).with_y(0.0);
        let speed = ride.and_then(|r| r.3).map_or(0.0, |v| v.length());
        // Una pistola quita las ganas de pelea.
        if (aiming.0 && to.length() < GUN_M) || (fired && to.length() < SHOT_M) {
            arms.stance = Stance::Rest;
            scare_off(&mut commands, e, target);
            say.write(Say { who: e, line: Line::GiveUp });
            continue;
        }
        if mad.left_s <= 0.0 || to.length() > GIVES_UP_M || (ride.is_some() && speed > 7.0) {
            arms.stance = Stance::Rest;
            commands.entity(e).remove::<(Angry, Busy)>();
            say.write(Say { who: e, line: Line::Insult });
            continue;
        }
        if mad.talk_s <= 0.0 {
            mad.talk_s = 4.5;
            say.write(Say { who: e, line: Line::Insult });
        }
        arms.stance = Stance::Guard;
        turn_to(&mut t, crowd.is_some(), to, dt * 10.0);
        // Hasta la chapa si vas en coche; si no, hasta tenerte a mano.
        let gap = ride.map_or(to.length() - STANCE_M, |(_, c, col, ..)| col.distance_to_point(c.translation, c.rotation, t.translation, true) - 0.55);
        let mut by = Vec3::ZERO;
        if gap > 0.05
            && let Ok(way) = Dir3::new(to)
        {
            let chest = t.translation + Vec3::Y * if crowd.is_some() { 1.0 } else { 0.15 };
            let free = |d: Dir3| spatial.cast_ray_predicate(chest, d, 0.6, true, &SpatialQueryFilter::default(), &solid).is_none();
            // Con algo delante, lo rodea por donde pueda.
            let turns = [0.0f32, 45.0, -45.0, 80.0, -80.0].map(|a| Dir3::new(Quat::from_rotation_y(a.to_radians()) * *way).unwrap_or(way));
            if let Some(way) = turns.into_iter().find(|d| free(*d)) {
                let next = t.translation + *way * gap.min(RUN_MS * dt);
                by = capsule_push(next, &capsules) - t.translation;
            }
        }
        // También parado: si no, quien se planta en un escalón se queda a medio subir.
        let feet = if crowd.is_some() { 0.0 } else { HALF_HEIGHT };
        if let Some(h) = spatial.cast_ray_predicate(t.translation + by + Vec3::Y * (0.6 - feet), Dir3::NEG_Y, 1.6, true, &SpatialQueryFilter::default(), &solid) {
            let step = 0.6 - h.distance;
            by.y = if step.abs() < KERB_M { step } else { step.clamp(-3.0 * dt, 3.0 * dt) };
        }
        shift(&mut t, crowd.as_deref_mut(), by);
        if let Some(left) = mad.lands_in {
            mad.lands_in = Some(left - dt).filter(|l| *l > 0.0);
            if mad.lands_in.is_none() {
                if let Some(bank) = &bank {
                    bank.play(&mut commands, Clip::Punch, 0.7, if ride.is_some() { 0.7 } else { 0.92 });
                }
                if ride.is_none() && to.length() < REACH_M && (pt.translation.y - t.translation.y).abs() < 1.6 {
                    hurt.write(PlayerHurt { damage: DAMAGE, cause: "puñetazo", source: Some(t.translation) });
                }
            }
        }
        let close = gap < 0.25;
        if close && mad.cool_s <= 0.0 && speed < SLOW_MS && arms.punch() {
            mad.cool_s = EVERY_S + (e.to_bits() % 5) as f32 * 0.12;
            mad.lands_in = Some(HIT_S);
        }
        // Parado en el coche: abre la puerta y te saca.
        mad.pull_s = if ride.is_some() && gap < 0.4 && speed < SLOW_MS { mad.pull_s + dt } else { 0.0 };
        if mad.pull_s > DRAG_OUT_S
            && let Some((car, ct, _, _, Some(spec))) = ride
        {
            mad.pull_s = 0.0;
            crate::boarding::dragged_out(&spatial, &mut commands, (pe, &mut pt, &mut seen), (car, ct, spec), &mut driving);
            notice.write(Notice("¡Te ha sacado del coche!".into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_all_sorts_of_people() {
        let count = |want| (0..600).filter(|s| temper(*s) == want).count();
        assert!(count(Temper::Fights) > 120 && count(Temper::Insults) > 100 && count(Temper::Flees) > 120);
        assert!((0..50).all(|s| temper(s) == temper(s)));
    }

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()))
            .init_resource::<Driving>()
            .init_resource::<Aiming>()
            .add_message::<Say>()
            .add_message::<Punched>()
            .add_message::<PlayerHurt>()
            .add_message::<Notice>()
            .add_message::<ShotFired>()
            .add_systems(Update, (take_offence, brood, pursue).chain());
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(25)));
        app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(0.0, 1.0, 0.0), Visibility::default()));
        app.finish();
        app
    }

    fn person(app: &mut App, mood: Temper) -> Entity {
        let mut ped = Pedestrian::new(1, crate::pedestrian::Task::Wander, 1.3);
        ped.placed = true;
        app.world_mut().spawn((ped, Busy, Grudge::new(mood, 0.1), Transform::from_xyz(4.0, 0.85, 0.0))).id()
    }

    fn wait(app: &mut App, s: f32) {
        for _ in 0..(s / 0.025) as usize {
            app.update();
        }
    }

    #[test]
    fn the_hot_tempered_come_for_you_until_they_see_a_gun() {
        let mut app = app();
        let e = person(&mut app, Temper::Fights);
        // Los mensajes duran dos fotogramas: se cuentan según llegan.
        let mut blows = 0;
        for _ in 0..120 {
            app.update();
            blows += app.world_mut().resource_mut::<Messages<PlayerHurt>>().drain().count();
        }
        assert!(app.world().get::<Transform>(e).unwrap().translation.x < 1.4, "se acerca");
        assert!(blows > 0, "y pega");
        app.insert_resource(Aiming(true));
        wait(&mut app, 0.1);
        assert!(app.world().get::<Angry>(e).is_none() && app.world().get::<Panic>(e).is_some());
    }

    /// Quien se para recién pisado un bordillo, o al pie de un escalón más alto, no se queda a medio subir.
    #[test]
    fn whoever_stops_on_a_kerb_has_climbed_it() {
        for (high, near) in [(0.15, 1.08), (0.15, 1.25), (0.4, 1.12)] {
            let mut app = app();
            for (x, top) in [(near - 5.0, high), (near + 5.0, 0.0)] {
                app.world_mut().spawn((RigidBody::Static, Collider::cuboid(10.0, 1.0, 10.0), Transform::from_xyz(x, top - 0.5, 0.0)));
            }
            let e = person(&mut app, Temper::Fights);
            wait(&mut app, 3.0);
            let at = app.world().get::<Transform>(e).unwrap().translation;
            assert!(at.x < near, "pisa el escalón: {at}");
            assert!((at.y - high - HALF_HEIGHT).abs() < 0.02, "a {:.3} m del suelo en un escalón de {high}", at.y - high - HALF_HEIGHT);
        }
    }

    #[test]
    fn others_shout_or_run() {
        let mut app = app();
        let (shouts, runs) = (person(&mut app, Temper::Insults), person(&mut app, Temper::Flees));
        wait(&mut app, 0.4);
        assert!(app.world().get::<Panic>(runs).is_some());
        assert!(app.world().get::<Busy>(shouts).is_some(), "se queda plantado gritando");
        wait(&mut app, 4.0);
        assert!(app.world().get::<Busy>(shouts).is_none() && app.world().get::<Angry>(shouts).is_none(), "y sigue su camino");
    }
}
