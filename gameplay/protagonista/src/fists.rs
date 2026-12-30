//! A puñetazos: el clic izquierdo sin apuntar da un golpe, se lleve el arma que se lleve (se guarda
//! mientras tanto). El tercero seguido tumba. Los puños no matan.
//!
//! Los avatares no traen animación de pelear: los brazos se llevan a su sitio por código, sobre la
//! postura que haya, como con las armas ([`crate::weapon::move_arms`]). Lo mismo sirve para poner
//! las manos en alto (`crate::stickup`).

use crate::driving::KnockedDown;
use crate::persons::{Pedestrian, Stunt};
use crate::player::{CameraMode, Driving, PlayerVisualRoot};
use crate::persons::Police;
use crate::figures::RocketboxAvatar;
use crate::persons::RocketboxPed;
use crate::sound::{Clip, SoundBank};
use crate::crime::{Crime, CrimeKind};
use crate::weapon::{Aiming, GripState, Hands};
use bevy::app::AnimationSystems;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use city_physics::character::PlayerCharacter;
use city_render::breakable::Vida;

/// Lo que dura un puñetazo y cuándo llega (s).
pub const PUNCH_S: f32 = 0.42;
pub const HIT_S: f32 = 0.13;
/// Hasta dónde llega (m), de centro a centro.
pub const REACH_M: f32 = 1.45;
/// A quien esté más cerca que esto se le encara al golpear (m).
const TURN_M: f32 = 2.3;
/// Vida que quita uno, y la que deja como poco.
const DAMAGE: f32 = 14.0;
const LEAVES_HP: f32 = 8.0;
/// Golpes seguidos que tumban, y lo que tarda en olvidarse el anterior (s).
const TO_FLOOR: u32 = 3;
const DAZED_S: f32 = 2.5;
/// Con los puños en alto tras el último golpe (s).
const GUARD_S: f32 = 1.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stance {
    #[default]
    Rest,
    Guard,
    HandsUp,
}

/// Brazos de alguien cuando no los lleva la animación.
#[derive(Component, Debug, Default)]
pub struct Arms {
    pub stance: Stance,
    /// La última que no era descanso: se baja desde ella.
    shown: Stance,
    weight: f32,
    /// Mano que golpea (0 derecha) y desde cuándo (s).
    punch: Option<(usize, f32)>,
    next: usize,
    /// Golpe recibido: el pecho se va hacia atrás y a un lado.
    jolt: Vec2,
}

impl Arms {
    pub fn new(stance: Stance) -> Self {
        Self { stance, shown: stance, ..default() }
    }
    /// Suelta un golpe, si no hay otro a medias.
    pub fn punch(&mut self) -> bool {
        if self.punch.is_some() {
            return false;
        }
        self.punch = Some((self.next, 0.0));
        self.next = 1 - self.next;
        true
    }
    pub fn take_blow(&mut self) {
        let side = if self.jolt.x > 0.0 { -1.0 } else { 1.0 };
        self.jolt = Vec2::new(0.5 * side, 0.32);
    }
    /// Cuánto mandan sobre la animación (0 a 1).
    pub fn weight(&self) -> f32 {
        self.weight
    }
}

/// Lo estirado que va el brazo a los `t` s: sale deprisa y vuelve más despacio.
fn reach(t: f32) -> f32 {
    let u = if t < HIT_S { t / HIT_S } else { 1.0 - (t - HIT_S) / (PUNCH_S - HIT_S) };
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Dónde van las manos, desde el punto medio entre los hombros `m`.
fn hands(stance: Stance, punch: Option<(usize, f32)>, m: Vec3) -> Hands {
    [1.0f32, -1.0].map(|x| {
        if stance == Stance::HandsUp {
            return [m + Vec3::new(x * 0.31, 0.44, -0.10), Vec3::new(x * 0.10, 1.0, -0.05), Vec3::new(-x, 0.0, 0.0)];
        }
        // La izquierda, algo adelantada.
        let guard = m + Vec3::new(x * 0.13, -0.02, if x > 0.0 { -0.27 } else { -0.34 });
        let side = if x > 0.0 { 0 } else { 1 };
        let k = punch.filter(|p| p.0 == side).map_or(0.0, |p| reach(p.1));
        let hit = m + Vec3::new(x * 0.02, 0.04, -0.74);
        [guard.lerp(hit, k), Vec3::new(-x * 0.15, 0.75, -0.7).lerp(Vec3::NEG_Z, k), Vec3::new(-x * 0.35, 0.6, 0.5).lerp(Vec3::new(-x, 0.5, 0.0), k)]
    })
}

/// Alguien ha encajado un golpe del jugador.
#[derive(Message, Debug, Clone, Copy)]
pub struct Punched {
    pub who: Entity,
    pub floored: bool,
}

/// Golpes seguidos que lleva encajados, y lo que falta para olvidarlos (s).
#[derive(Component, Debug)]
pub struct Dazed {
    hits: u32,
    left_s: f32,
}

/// El jugador peleando.
#[derive(Resource, Debug, Default)]
pub struct PlayerFists {
    guard_s: f32,
    /// Lo que falta para que llegue el golpe (s).
    lands_in: Option<f32>,
}

/// Los golpes del jugador de este fotograma ya han llegado.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct FistsSet;

pub struct FistsPlugin;

impl Plugin for FistsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayerFists>()
            .add_message::<Punched>()
            .add_message::<Crime>()
            .add_systems(Update, (throw_punch, recover).chain().in_set(FistsSet).after(crate::weapon::ExplosionSet).run_if(crate::game::not_paused))
            .add_systems(PostUpdate, pose.after(AnimationSystems).after(crate::weapon::ArmsSet).before(TransformSystems::Propagate).run_if(crate::game::not_paused));
    }
}

/// Mueve a alguien `by` metros; quien pasea por una ruta fija lo lleva apuntado como desvío.
pub fn shift(t: &mut Transform, crowd: Option<&mut RocketboxPed>, by: Vec3) {
    t.translation += by;
    if let Some(crowd) = crowd {
        crowd.flee += by.with_y(0.0);
        crowd.leave_trail();
    }
}

/// Lo vuelve hacia `dir`. La gente de paseo mira a +Z y el resto, a −Z.
pub fn turn_to(t: &mut Transform, crowd: bool, dir: Vec3, part: f32) {
    let dir = if crowd { dir } else { -dir };
    if dir.with_y(0.0).length_squared() > 1e-6 {
        t.rotation = t.rotation.slerp(Quat::from_rotation_y(dir.x.atan2(dir.z)), part.min(1.0));
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn throw_punch(
    time: Res<Time>,
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Query<&CursorOptions, With<PrimaryWindow>>,
    (mode, driving, aiming): (Res<CameraMode>, Res<Driving>, Res<Aiming>),
    mut own: ResMut<PlayerFists>,
    mut grip: ResMut<GripState>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut visual: Query<(Entity, &mut PlayerVisualRoot, Option<&mut Arms>)>,
    mut people: Query<
        (Entity, &mut Transform, &mut Vida, Option<&Pedestrian>, Option<&mut RocketboxPed>, Option<&mut Dazed>, Option<&mut Arms>, (Has<Police>, Option<&Name>)),
        (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<KnockedDown>, Without<Stunt>, Without<crate::persons::Untouchable>, Without<PlayerCharacter>, Without<PlayerVisualRoot>),
    >,
    bank: Option<Res<SoundBank>>,
    (mut punched, mut crimes): (MessageWriter<Punched>, MessageWriter<Crime>),
    (tourist, scripted): (Option<Res<crate::game::Tourist>>, Option<Res<crate::game::Scripted>>),
) {
    let (Ok(at), Ok((root, mut looks, arms))) = (player.single(), visual.single_mut()) else { return };
    let Some(mut arms) = arms else {
        commands.entity(root).insert(Arms::default());
        return;
    };
    let dt = time.delta_secs();
    let free = tourist.is_none() && driving.0.is_none() && !aiming.0 && *mode == CameraMode::ThirdPerson;
    if !free {
        *own = PlayerFists::default();
        arms.punch = None;
    }
    let to = |t: &Transform| (t.translation - at.translation).with_y(0.0);
    // De pie a la misma altura: el origen de unos está en los pies y el de otros, en el centro.
    let level = |t: &Transform| (t.translation.y - at.translation.y).abs() < 1.6;
    let grabbed = cursor.single().is_ok_and(|c| c.grab_mode != CursorGrabMode::None) || scripted.is_some();
    if free && grabbed && mouse.just_pressed(MouseButton::Left) && arms.punch() {
        own.guard_s = GUARD_S;
        own.lands_in = Some(HIT_S);
        let nearest = people.iter().filter(|(_, t, _, p, ..)| p.is_none_or(|p| p.placed) && level(t)).map(|(_, t, ..)| to(t)).filter(|d| d.length() < TURN_M).min_by(|a, b| a.length().total_cmp(&b.length()));
        if let Some(d) = nearest.and_then(Vec3::try_normalize) {
            looks.face(d);
        }
        if let Some(bank) = &bank {
            bank.play(&mut commands, Clip::Whoosh, 0.35, 1.0);
        }
    }
    own.guard_s -= dt;
    arms.stance = if own.guard_s > 0.0 { Stance::Guard } else { Stance::Rest };
    // En un minijuego o leyendo tampoco se lleva el arma en la mano.
    let stowed = matches!(*mode, CameraMode::Minigame | CameraMode::Reading) || arms.weight > 0.25 && !aiming.0;
    if grip.stowed != stowed {
        grip.stowed = stowed;
    }
    let Some(left) = own.lands_in else { return };
    own.lands_in = Some(left - dt).filter(|l| *l > 0.0);
    if own.lands_in.is_some() {
        return;
    }
    let ahead = looks.facing();
    let hit = people
        .iter_mut()
        .filter(|(_, t, _, p, ..)| p.is_none_or(|p| p.placed) && level(t) && to(t).length() < REACH_M && to(t).normalize_or(ahead).dot(ahead) > 0.35)
        .min_by(|a, b| to(&a.1).length().total_cmp(&to(&b.1).length()));
    let Some((who, mut t, mut vida, _, mut crowd, dazed, theirs, (police, name))) = hit else { return };
    let away = to(&t).normalize_or(ahead);
    if vida.hp > LEAVES_HP {
        vida.hp = (vida.hp - DAMAGE).max(LEAVES_HP);
    }
    let hits = dazed.as_ref().map_or(0, |d| d.hits) + 1;
    let floored = hits >= TO_FLOOR || vida.hp <= LEAVES_HP;
    if floored {
        commands.entity(who).remove::<Dazed>().insert(KnockedDown::thrown(&t, away * 2.1 + Vec3::Y * 0.7, crowd.is_some()));
    } else {
        match dazed {
            Some(mut d) => (d.hits, d.left_s) = (hits, DAZED_S),
            None => {
                commands.entity(who).insert(Dazed { hits, left_s: DAZED_S });
            }
        }
        shift(&mut t, crowd.as_deref_mut(), away * 0.14);
        match theirs {
            Some(mut theirs) => theirs.take_blow(),
            None => {
                let mut theirs = Arms::default();
                theirs.take_blow();
                commands.entity(who).insert(theirs);
            }
        }
    }
    if let Some(bank) = &bank {
        bank.play(&mut commands, Clip::Punch, 0.75, 0.94 + 0.05 * hits as f32);
    }
    let officer = police || name.is_some_and(|n| crate::figures::is_police(n));
    crimes.write(Crime { kind: if officer { CrimeKind::AssaultPolice } else { CrimeKind::Brawl }, pos: at.translation });
    punched.write(Punched { who, floored });
}

fn recover(time: Res<Time>, mut commands: Commands, mut people: Query<(Entity, &mut Dazed)>) {
    for (e, mut d) in &mut people {
        d.left_s -= time.delta_secs();
        if d.left_s <= 0.0 {
            commands.entity(e).remove::<Dazed>();
        }
    }
}

#[allow(clippy::type_complexity)]
fn pose(
    time: Res<Time>,
    driving: Res<Driving>,
    mut people: Query<(Entity, &mut Arms, &RocketboxAvatar, Has<KnockedDown>, Has<PlayerVisualRoot>)>,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform, Without<PlayerVisualRoot>>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut arms, avatar, down, player) in &mut people {
        if down || avatar.seated || (player && driving.0.is_some()) {
            (arms.weight, arms.punch, arms.jolt) = (0.0, None, Vec2::ZERO);
            continue;
        }
        if let Some((_, t)) = &mut arms.punch {
            *t += dt;
        }
        if arms.punch.is_some_and(|p| p.1 >= PUNCH_S) {
            arms.punch = None;
        }
        if arms.stance != Stance::Rest {
            arms.shown = arms.stance;
        } else if arms.punch.is_some() {
            arms.shown = Stance::Guard;
        }
        let want = f32::from(arms.stance != Stance::Rest || arms.punch.is_some());
        // Sube deprisa, que el primer golpe ya sale de la guardia.
        let rate = if want > arms.weight { 24.0 } else { 7.0 };
        arms.weight += (want - arms.weight) * (1.0 - (-dt * rate).exp());
        arms.jolt *= (-dt * 8.0).exp();
        if arms.weight < 0.01 && arms.jolt.length_squared() < 1e-4 {
            continue;
        }
        // El hombro del brazo que golpea va por delante.
        let swing = arms.punch.map_or(0.0, |(side, t)| reach(t) * if side == 0 { 0.38 } else { -0.38 });
        let (shown, punch) = (arms.shown, arms.punch);
        let chest = arms.jolt + Vec2::new(swing, 0.0);
        crate::weapon::move_arms(e, avatar.base(), |m| hands(shown, punch, m), (shown == Stance::HandsUp, arms.weight), chest, avatar.paunch(), &children, &names, &parents, &mut transforms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<PlayerFists>()
            .init_resource::<CameraMode>()
            .init_resource::<Driving>()
            .init_resource::<Aiming>()
            .init_resource::<GripState>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_message::<Punched>()
            .add_message::<Crime>()
            .add_systems(Update, throw_punch);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(20)));
        app.world_mut().spawn((CursorOptions { grab_mode: CursorGrabMode::Locked, ..default() }, PrimaryWindow));
        app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(0.0, 1.0, 0.0)));
        app.world_mut().spawn((PlayerVisualRoot::default(), Arms::default()));
        app.update();
        app
    }

    fn person(app: &mut App, at: Vec3) -> Entity {
        let mut ped = Pedestrian::new(1, crate::persons::Task::Wander, 1.3);
        ped.placed = true;
        app.world_mut().spawn((ped, Vida::new(100.0), Transform::from_translation(at))).id()
    }

    /// Un clic y lo que tarda el golpe en acabar.
    fn punch(app: &mut App) {
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
        for _ in 0..12 {
            app.update();
        }
        let mut arms = app.world_mut().query_filtered::<&mut Arms, With<PlayerVisualRoot>>();
        arms.single_mut(app.world_mut()).unwrap().punch = None;
    }

    #[test]
    fn the_third_blow_floors_and_nobody_dies() {
        let mut app = app();
        // Detrás del jugador: se da la vuelta para pegarle.
        let e = person(&mut app, Vec3::new(0.0, 0.85, 1.1));
        punch(&mut app);
        assert!(app.world().get::<Vida>(e).unwrap().hp < 100.0 && app.world().get::<KnockedDown>(e).is_none());
        punch(&mut app);
        punch(&mut app);
        assert!(app.world().get::<KnockedDown>(e).is_some(), "al tercero cae");
        assert!(app.world().get::<Vida>(e).unwrap().hp >= LEAVES_HP);
    }

    #[test]
    fn a_blow_does_not_reach_across_the_street() {
        let mut app = app();
        let e = person(&mut app, Vec3::new(0.0, 0.85, -2.2));
        punch(&mut app);
        assert_eq!(app.world().get::<Vida>(e).unwrap().hp, 100.0);
    }

    #[test]
    fn aiming_or_driving_keeps_the_fists_down() {
        let mut app = app();
        let e = person(&mut app, Vec3::new(0.0, 0.85, -1.0));
        app.insert_resource(Aiming(true));
        punch(&mut app);
        app.insert_resource(Aiming(false));
        app.insert_resource(Driving(Some(e)));
        punch(&mut app);
        assert_eq!(app.world().get::<Vida>(e).unwrap().hp, 100.0);
    }

    #[test]
    fn the_arm_goes_out_and_comes_back() {
        assert!(reach(0.0) == 0.0 && reach(HIT_S) == 1.0 && reach(PUNCH_S) < 1e-5);
        let far = |t| -hands(Stance::Guard, Some((0, t)), Vec3::ZERO)[0][0].z;
        assert!(far(HIT_S) > far(0.0) + 0.4);
        let up = hands(Stance::HandsUp, None, Vec3::Y * 1.4);
        assert!(up.iter().all(|h| h[0].y > 1.7) && up[0][0].x > 0.0 && up[1][0].x < 0.0);
    }
}
