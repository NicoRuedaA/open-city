//! Robar. A quien se apunta de cerca levanta las manos, suelta lo que lleva y sale corriendo. Quien
//! cae a golpes, o muere, también deja su dinero en el suelo; se recoge pasando por encima. Los
//! puestos de la ciudad (`[[store]]` en `city.toml`) tienen dependiente: mientras se le apunta va
//! vaciando la caja, y en cuanto puede llama a la policía. Los que además son quioscos están en
//! `crate::press`.

use crate::aura::Fighter;
use crate::driving::KnockedDown;
use crate::fists::{shift, turn_to, Arms, Punched, Stance};
use crate::grudge::{scare_off, Angry, Grudge};
use crate::hud::Wallet;
use crate::marker::Blip;
use crate::pedestrian::{Busy, Fearless, Panic, Pedestrian, Stunt, Task, HALF_HEIGHT, WALK_SPEED};
use crate::player::{Driving, MainCamera, Notice};
use crate::police::Police;
use crate::rocketbox::{civilian_identity, RocketboxAvatar, RocketboxPed};
use crate::sound::SoundBank;
use crate::traffic::unseen;
use crate::voices::{Line, Say};
use crate::wanted::{Crime, CrimeKind};
use crate::weapon::Aiming;
use avian3d::prelude::*;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_render::breakable::{Breakable, PropBox, PropKind, Vida};

/// Desde dónde asusta un arma (m) y lo que hay que apuntar para que se dé cuenta (s).
const REACH_M: f32 = 8.0;
const NOTICE_S: f32 = 0.25;
/// Con las manos arriba, cuándo suelta el dinero y cuándo echa a correr (s).
const GIVES_S: f32 = 1.3;
const RUNS_S: f32 = 2.2;
/// Si se le deja de apuntar antes, lo que tarda en huir (s).
const LET_GO_S: f32 = 1.0;
/// Lo que tarda en volver a llevar dinero encima (s).
const BROKE_S: f32 = 240.0;
/// Se recoge a esta distancia (m) y dura en el suelo este tiempo (s).
const PICK_M: f32 = 1.2;
const CASH_S: f32 = 90.0;
/// Recién caído no se recoge todavía: que se vea (s).
const FRESH_S: f32 = 0.7;
/// Puestos: billetes de cada vez y cada cuánto (s), y lo que tarda en volver a haber dinero (s).
const HANDFUL: u32 = 35;
const HANDFUL_S: f32 = 0.8;
const REFILL_S: f32 = 300.0;

const STORE_TINT: Color = Color::srgb(0.45, 0.85, 0.40);

/// Tiene un arma delante.
#[derive(Component, Debug, Default)]
pub struct HeldUp {
    held_s: f32,
    off_s: f32,
    paid: bool,
}

/// Ya no lleva dinero encima.
#[derive(Component, Debug)]
pub struct Broke(f32);

/// Billetes en el suelo.
#[derive(Component, Debug)]
pub struct Cash {
    pub amount: u32,
    left_s: f32,
}

/// Dependiente de un puesto.
#[derive(Component, Debug)]
pub struct Clerk {
    name: String,
    home: Vec3,
    looking: Vec3,
    till: u32,
    /// Lo que falta para el siguiente puñado de billetes (s).
    next_s: f32,
    taken: u32,
    refill_s: f32,
}

#[derive(Resource)]
struct CashLook(Handle<Mesh>, Handle<StandardMaterial>);

pub struct StickupPlugin;

impl Plugin for StickupPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Say>()
            .add_message::<Punched>()
            .add_message::<Crime>()
            .add_message::<Notice>()
            .add_systems(Startup, (cash_look, open_stores))
            .add_systems(Update, ((aim_at, mugged, tend, lose_cash.run_if(crate::tourist::playing)).chain().after(crate::fists::FistsSet).run_if(crate::diag::ia_encendida), pick_up.run_if(crate::tourist::playing)).run_if(crate::hud::not_paused));
    }
}

/// Lo que lleva encima cada cual ($).
fn purse(seed: u64) -> u32 {
    12 + (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as u32 % 64
}

/// Lo que hay en la caja la vez `n` ($).
fn till(home: Vec3, n: u32) -> u32 {
    180 + purse((home.x * 7.0 + home.z * 13.0) as i64 as u64 ^ n as u64) * 3
}

fn cash_look(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(CashLook(
        meshes.add(Cuboid::new(0.22, 0.05, 0.11)),
        materials.add(StandardMaterial { base_color: Color::srgb(0.34, 0.62, 0.30), emissive: LinearRgba::rgb(0.05, 0.16, 0.04), perceptual_roughness: 0.8, ..default() }),
    ));
}

/// Fajos sueltos alrededor de `at` (a ras de suelo).
fn drop_cash(commands: &mut Commands, look: Option<&CashLook>, at: Vec3, amount: u32) {
    let mut e = commands.spawn((Name::new("dinero en el suelo"), Cash { amount, left_s: CASH_S }, Transform::from_translation(at), Visibility::default()));
    let Some(CashLook(mesh, material)) = look else { return };
    e.with_children(|c| {
        for i in 0..(1 + amount / 25).min(4) {
            let a = i as f32 * 2.3 + amount as f32;
            c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::from_xyz(a.cos() * 0.17 * i as f32, 0.04, a.sin() * 0.17 * i as f32).with_rotation(Quat::from_rotation_y(a * 1.7))));
        }
    });
}

/// Mostrador con toldo y su dependiente detrás.
fn open_stores(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let stores = &crate::city::current().file.stores;
    if stores.is_empty() {
        return;
    }
    let mut paint = |r, g, b| materials.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: 0.85, ..default() });
    let (wood, top, red, white, dark) = (paint(0.36, 0.23, 0.14), paint(0.62, 0.50, 0.36), paint(0.70, 0.12, 0.10), paint(0.90, 0.88, 0.82), paint(0.10, 0.11, 0.12));
    let navy = paint(0.08, 0.13, 0.24);
    let goods = [paint(0.86, 0.55, 0.10), paint(0.16, 0.42, 0.66), paint(0.30, 0.56, 0.20), paint(0.80, 0.74, 0.20)];
    for (i, store) in stores.iter().enumerate() {
        let kerb = if crate::city::current().in_territory(store.at[0], store.at[1]) { city_proto::territory::KERB_M } else { 0.0 };
        let (at, to) = (crate::city::spot(store.at, kerb), crate::city::spot(store.towards, kerb));
        let out = (to - at).with_y(0.0).normalize_or(Vec3::NEG_Z);
        let place = Transform::from_translation(at).looking_to(out, Vec3::Y);
        let boxes = [
            (Vec3::new(0.0, 0.48, 0.0), Vec3::new(2.3, 0.96, 0.55), &wood),
            (Vec3::new(0.0, 0.99, 0.0), Vec3::new(2.45, 0.06, 0.70), &top),
            (Vec3::new(-1.16, 1.2, 0.0), Vec3::new(0.06, 2.4, 0.06), &dark),
            (Vec3::new(1.16, 1.2, 0.0), Vec3::new(0.06, 2.4, 0.06), &dark),
        ];
        let solid = boxes.iter().map(|(center, size, _)| PropBox { center: *center, size: *size, rot: Quat::IDENTITY }).collect();
        let mut stall = commands.spawn((Name::new(format!("puesto {}", store.name)), Breakable::new(PropKind::Shelter, 2.5, solid), place, Visibility::default()));
        if store.press {
            stall.insert(crate::press::stand::Newsstand);
        }
        stall.with_children(|c| {
            let mut put = |center: Vec3, size: Vec3, rot: Quat, look: &Handle<StandardMaterial>| {
                c.spawn((Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(look.clone()), Transform::from_translation(center).with_rotation(rot)));
            };
            for (center, size, look) in boxes {
                put(center, size, Quat::IDENTITY, look);
            }
            // La caja y el género; el de los quioscos lo pone `crate::press::stand`.
            put(Vec3::new(0.62, 1.13, 0.05), Vec3::new(0.36, 0.22, 0.34), Quat::IDENTITY, &dark);
            for k in 0..if store.press { 0 } else { 8 } {
                put(Vec3::new(-0.98 + 0.17 * k as f32, 1.08, -0.12 + 0.16 * (k % 2) as f32), Vec3::new(0.13, 0.13, 0.13), Quat::from_rotation_y(k as f32 * 0.7), &goods[(k + i) % 4]);
            }
            // Toldo a rayas, inclinado hacia el cliente.
            for k in 0..9 {
                put(Vec3::new((k as f32 - 4.0) * 0.29, 2.42, -0.12), Vec3::new(0.29, 0.03, 1.5), Quat::from_rotation_x(-0.2), if k % 2 == 1 { &white } else if store.press { &navy } else { &red });
            }
        });
        let home = at - out * 0.72;
        let mut ped = Pedestrian::new(9_000 + i as u64, Task::Wander, WALK_SPEED);
        (ped.placed, ped.pending) = (true, false);
        let who = 40 + i * 3;
        let identity = if store.press { crate::press::mask::body() } else { civilian_identity(who) };
        let mut clerk = commands.spawn((
            Name::new(format!("dependiente {}", store.name)),
            ped,
            Busy,
            Fearless,
            Clerk { name: store.name.clone(), home: crate::city::on_ground(home, HALF_HEIGHT), looking: out, till: till(home, 0), next_s: 0.0, taken: 0, refill_s: 0.0 },
            RocketboxAvatar::new(identity, who as u64, -HALF_HEIGHT, std::f32::consts::PI),
            Transform::from_translation(crate::city::on_ground(home, HALF_HEIGHT)).looking_to(out, Vec3::Y),
            Visibility::default(),
        ));
        if store.press {
            clerk.insert(crate::press::mask::Masked::default());
        }
        // Solo en el minimapa: el puesto ya se ve.
        commands.spawn((Name::new("marca de puesto"), Blip { letter: if store.press { 'P' } else { '$' }, tint: STORE_TINT, guide: false }, Transform::from_translation(at), Visibility::default()));
    }
}

/// A quién se apunta: el primero que cruza la mira, si no hay una pared en medio.
#[allow(clippy::type_complexity)]
fn aim_at(
    time: Res<Time>,
    mut commands: Commands,
    spatial: SpatialQuery,
    bodies: Query<&RigidBody>,
    (aiming, driving): (Res<Aiming>, Res<Driving>),
    cam: Query<&Transform, With<MainCamera>>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut people: Query<
        (Entity, &mut Transform, Option<&mut Pedestrian>, Option<&mut HeldUp>, Option<&Panic>, Option<&Name>, Has<Clerk>, Has<Broke>),
        (Or<(With<Pedestrian>, With<RocketboxPed>)>, Without<KnockedDown>, Without<Police>, Without<Stunt>, Without<Fighter>, Without<Angry>, Without<PlayerCharacter>, Without<MainCamera>),
    >,
    mut on: Local<(Option<Entity>, f32)>,
    mut say: MessageWriter<Say>,
) {
    let dt = time.delta_secs();
    let (Ok(eye), Ok(at)) = (cam.single(), player.single()) else { return };
    let mut target = None;
    if aiming.0 && driving.0.is_none() {
        let ahead = eye.forward();
        let end = eye.translation + ahead * (eye.translation.distance(at.translation) + REACH_M);
        target = people
            .iter()
            .filter(|(_, t, ped, .., name, _, _)| {
                ped.is_none_or(|p| p.placed) && t.translation.distance(at.translation) < REACH_M && !name.is_some_and(|n| crate::rocketbox::is_police(n))
            })
            // Solo quien queda por delante del jugador, no entre él y la cámara.
            .filter(|(_, t, ..)| (t.translation - at.translation).dot(*ahead) > 0.0)
            .filter_map(|(e, t, ped, ..)| Some((crate::people::hits_body(eye.translation, end, crate::people::body(t, ped.is_none()), 0.45)?.0, e)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(far, _)| {
                // El mostrador no tapa al dependiente: se mira a la altura del pecho.
                let solid = |e: Entity| bodies.get(e).is_ok_and(|b| b.is_static());
                spatial.cast_ray_predicate(eye.translation, ahead, (far - 0.4).max(0.0), true, &SpatialQueryFilter::default(), &solid).is_none()
            })
            .map(|(_, e)| e);
    }
    *on = if target.is_some() && on.0 == target { (target, on.1 + dt) } else { (target, 0.0) };
    for (e, mut t, ped, held, panic, _, clerk, broke) in &mut people {
        let aimed = target == Some(e);
        match held {
            Some(mut h) => {
                h.off_s = if aimed { 0.0 } else { h.off_s + dt };
                if aimed || h.paid {
                    h.held_s += dt;
                }
            }
            // A quien ya no lleva nada se le deja correr.
            None if aimed && on.1 >= NOTICE_S && (clerk || !broke) => {
                if let Some(panic) = panic {
                    panic.stand(&mut t, ped.is_none());
                }
                if let Some(mut ped) = ped {
                    ped.witness = None;
                    ped.speed = WALK_SPEED;
                }
                commands.entity(e).remove::<(Panic, Grudge)>().insert((Busy, HeldUp::default(), Arms::new(Stance::HandsUp)));
                say.write(Say { who: e, line: Line::Mercy });
            }
            None => {}
        }
    }
}

/// Alguien de la calle con un arma delante.
#[allow(clippy::type_complexity)]
fn mugged(
    mut commands: Commands,
    time: Res<Time>,
    look: Option<Res<CashLook>>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut people: Query<(Entity, &mut Transform, &mut HeldUp, &mut Arms, Has<RocketboxPed>), (Without<Clerk>, Without<KnockedDown>, Without<PlayerCharacter>)>,
    (mut say, mut crimes): (MessageWriter<Say>, MessageWriter<Crime>),
) {
    let Ok(at) = player.single() else { return };
    for (e, mut t, mut h, mut arms, crowd) in &mut people {
        let to = (at.translation - t.translation).with_y(0.0);
        turn_to(&mut t, crowd, to, time.delta_secs() * 8.0);
        if !h.paid && h.held_s > GIVES_S {
            h.paid = true;
            let (feet, _) = crate::people::body(&t, crowd);
            drop_cash(&mut commands, look.as_deref(), feet + to.normalize_or(Vec3::X) * 0.7, purse(e.to_bits()));
            commands.entity(e).insert(Broke(BROKE_S));
            say.write(Say { who: e, line: Line::TakeIt });
            crimes.write(Crime { kind: CrimeKind::Mugging, pos: at.translation });
        }
        if h.held_s > RUNS_S || (!h.paid && h.off_s > LET_GO_S) {
            arms.stance = Stance::Rest;
            commands.entity(e).remove::<HeldUp>();
            scare_off(&mut commands, e, at.translation);
        }
    }
}

/// Los dependientes: vacían la caja mientras se les apunta y vuelven a su sitio.
#[allow(clippy::type_complexity)]
fn tend(
    time: Res<Time>,
    mut commands: Commands,
    cam: Query<&Transform, (With<MainCamera>, Without<Clerk>)>,
    player: Query<&Transform, (With<PlayerCharacter>, Without<Clerk>)>,
    mut clerks: Query<(Entity, &mut Transform, &mut Clerk, &Vida, Option<&mut HeldUp>, Option<&mut Arms>), Without<KnockedDown>>,
    mut wallet: ResMut<Wallet>,
    bank: Option<Res<SoundBank>>,
    (mut say, mut crimes, mut notice): (MessageWriter<Say>, MessageWriter<Crime>, MessageWriter<Notice>),
) {
    let dt = time.delta_secs();
    let (Ok(cam), Ok(at)) = (cam.single(), player.single()) else { return };
    for (e, mut t, mut c, vida, held, arms) in &mut clerks {
        if c.till == 0 {
            c.refill_s -= dt;
            if c.refill_s <= 0.0 {
                c.till = till(c.home, time.elapsed_secs() as u32);
            }
        }
        // De vuelta al mostrador si lo han movido.
        let back = c.home - t.translation;
        if back.length() > 0.05 && vida.hp > 0.0 && held.is_none() {
            let by = if back.length() > 6.0 && unseen(cam, t.translation) { back } else { back.clamp_length_max(WALK_SPEED * dt) };
            shift(&mut t, None, by);
            turn_to(&mut t, false, back, dt * 6.0);
            continue;
        }
        let looking = if held.is_some() { at.translation - t.translation } else { c.looking };
        turn_to(&mut t, false, looking, dt * 6.0);
        let Some(h) = held else { continue };
        if h.off_s > 0.0 || c.till == 0 {
            // Cuando se deja de apuntar, o ya no queda nada, respira y llama.
            if h.off_s > LET_GO_S || t.translation.distance(at.translation) > REACH_M {
                if let Some(mut arms) = arms {
                    arms.stance = Stance::Rest;
                }
                commands.entity(e).remove::<HeldUp>();
                if c.taken > 0 {
                    notice.write(Notice(format!("{}: te llevas ${}", c.name, c.taken)));
                    say.write(Say { who: e, line: Line::Police });
                    c.taken = 0;
                }
            }
            continue;
        }
        if h.held_s < GIVES_S {
            c.next_s = 0.0;
            continue;
        }
        if c.taken == 0 {
            say.write(Say { who: e, line: Line::TakeIt });
            crimes.write(Crime { kind: CrimeKind::Robbery, pos: at.translation });
        }
        c.next_s -= dt;
        if c.next_s <= 0.0 {
            c.next_s = HANDFUL_S;
            let some = c.till.min(HANDFUL);
            c.till -= some;
            c.taken += some;
            wallet.0 += some;
            if let Some(bank) = &bank {
                bank.play_coins(&mut commands);
            }
            if c.till == 0 {
                c.refill_s = REFILL_S;
                notice.write(Notice(format!("{}: la caja está vacía. ¡Corre!", c.name)));
            }
        }
    }
}

/// Quien cae a golpes o muere suelta lo que lleva.
#[allow(clippy::type_complexity)]
fn lose_cash(
    time: Res<Time>,
    mut commands: Commands,
    look: Option<Res<CashLook>>,
    mut punched: MessageReader<Punched>,
    fallen: Query<(Entity, &Transform, &Vida, Has<RocketboxPed>), (With<KnockedDown>, Without<Broke>, Without<Police>, Without<Fighter>, Without<Clerk>)>,
    standing: Query<(&Transform, Has<RocketboxPed>), (Without<Broke>, Without<Police>, Without<Fighter>, Without<Clerk>)>,
    held: Query<Entity, (With<HeldUp>, With<KnockedDown>)>,
    mut broke: Query<(Entity, &mut Broke)>,
) {
    for e in &held {
        commands.entity(e).remove::<HeldUp>();
    }
    for (e, mut b) in &mut broke {
        b.0 -= time.delta_secs();
        if b.0 <= 0.0 {
            commands.entity(e).remove::<Broke>();
        }
    }
    let mut out: Vec<(Entity, Vec3)> = Vec::new();
    for p in punched.read().filter(|p| p.floored) {
        if let Ok((t, crowd)) = standing.get(p.who) {
            out.push((p.who, crate::people::body(t, crowd).0));
        }
    }
    for (e, t, vida, crowd) in &fallen {
        if vida.hp <= 0.0 && !out.iter().any(|o| o.0 == e) {
            // Tendido o por los aires: al suelo de debajo.
            let feet = crate::people::body(t, crowd).0;
            out.push((e, t.translation.with_y(feet.y.min(t.translation.y))));
        }
    }
    for (e, at) in out {
        drop_cash(&mut commands, look.as_deref(), at, purse(e.to_bits()));
        commands.entity(e).insert(Broke(BROKE_S));
    }
}

fn pick_up(
    time: Res<Time>,
    mut commands: Commands,
    driving: Res<Driving>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut cash: Query<(Entity, &mut Cash, &Transform)>,
    mut wallet: ResMut<Wallet>,
    bank: Option<Res<SoundBank>>,
    mut notice: MessageWriter<Notice>,
) {
    let Ok(at) = player.single() else { return };
    for (e, mut c, t) in &mut cash {
        c.left_s -= time.delta_secs();
        if c.left_s <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let near = (t.translation - at.translation).with_y(0.0).length() < PICK_M && (at.translation.y - t.translation.y).abs() < 2.0;
        if near && c.left_s < CASH_S - FRESH_S && driving.0.is_none() {
            wallet.0 += c.amount;
            notice.write(Notice(format!("+${}", c.amount)));
            if let Some(bank) = &bank {
                bank.play_coins(&mut commands);
            }
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, bevy::asset::AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()))
            .init_resource::<Driving>()
            .init_resource::<Aiming>()
            .insert_resource(Wallet(0))
            .add_message::<Say>()
            .add_message::<Punched>()
            .add_message::<Crime>()
            .add_message::<Notice>()
            .add_systems(Update, (aim_at, mugged, tend, lose_cash, pick_up).chain());
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(25)));
        app.world_mut().spawn((PlayerCharacter, Transform::from_xyz(0.0, 1.0, 0.0)));
        // La cámara, detrás y mirando hacia −Z a la altura del pecho.
        app.world_mut().spawn((MainCamera { yaw: 0.0, pitch: 0.0 }, Transform::from_xyz(0.0, 1.2, 3.0)));
        app.finish();
        app
    }

    fn person(app: &mut App, at: Vec3) -> Entity {
        let mut ped = Pedestrian::new(1, Task::Wander, 1.3);
        ped.placed = true;
        app.world_mut().spawn((ped, Vida::new(100.0), Transform::from_translation(at))).id()
    }

    fn wait(app: &mut App, s: f32) {
        for _ in 0..(s / 0.025) as usize {
            app.update();
        }
    }

    fn crimes(app: &mut App, kind: CrimeKind) -> usize {
        app.world_mut().resource_mut::<Messages<Crime>>().drain().filter(|c| c.kind == kind).count()
    }

    #[test]
    fn a_gun_in_the_face_gets_the_money_once() {
        let mut app = app();
        let e = person(&mut app, Vec3::new(0.0, 0.85, -4.0));
        app.insert_resource(Aiming(true));
        wait(&mut app, 0.6);
        assert!(app.world().get::<HeldUp>(e).is_some() && app.world().get::<Busy>(e).is_some(), "manos arriba");
        wait(&mut app, 3.0);
        assert!(app.world().get::<Panic>(e).is_some() && app.world().get::<HeldUp>(e).is_none(), "y huye");
        let mut cash = app.world_mut().query::<(&Cash, &Transform)>();
        let (amount, at) = cash.single(app.world()).map(|(c, t)| (c.amount, t.translation)).expect("un solo montón");
        assert_eq!(amount, purse(e.to_bits()));
        let mut player = app.world_mut().query_filtered::<&mut Transform, With<PlayerCharacter>>();
        player.single_mut(app.world_mut()).unwrap().translation = at.with_y(1.0);
        wait(&mut app, FRESH_S);
        assert_eq!(app.world().resource::<Wallet>().0, amount);
    }

    #[test]
    fn lowering_the_gun_lets_them_go_with_their_money() {
        let mut app = app();
        let e = person(&mut app, Vec3::new(0.0, 0.85, -4.0));
        app.insert_resource(Aiming(true));
        wait(&mut app, 0.6);
        app.insert_resource(Aiming(false));
        wait(&mut app, 1.3);
        assert!(app.world().get::<HeldUp>(e).is_none() && app.world().get::<Broke>(e).is_none());
        assert_eq!(crimes(&mut app, CrimeKind::Mugging), 0);
    }

    #[test]
    fn the_till_empties_while_you_aim_and_takes_time_to_refill() {
        let mut app = app();
        let e = person(&mut app, Vec3::new(0.0, 0.85, -4.0));
        let home = Vec3::new(0.0, 0.85, -4.0);
        app.world_mut().entity_mut(e).insert((Busy, Fearless, Clerk { name: "Quiosco".into(), home, looking: Vec3::Z, till: 100, next_s: 0.0, taken: 0, refill_s: 0.0 }));
        app.insert_resource(Aiming(true));
        wait(&mut app, 2.0);
        let some = app.world().resource::<Wallet>().0;
        assert!((HANDFUL..100).contains(&some), "poco a poco: {some}");
        wait(&mut app, 4.0);
        assert_eq!(app.world().resource::<Wallet>().0, 100);
        assert_eq!(app.world().get::<Clerk>(e).unwrap().till, 0);
        app.insert_resource(Aiming(false));
        wait(&mut app, 1.3);
        assert!(app.world().get::<HeldUp>(e).is_none() && app.world().get::<Panic>(e).is_none(), "se queda en su puesto");
        app.insert_resource(Aiming(true));
        wait(&mut app, 4.0);
        assert_eq!(app.world().resource::<Wallet>().0, 100, "la caja sigue vacía");
    }

    #[test]
    fn whoever_is_floored_loses_the_purse() {
        let mut app = app();
        let e = person(&mut app, Vec3::new(3.0, 0.85, 0.0));
        app.world_mut().write_message(Punched { who: e, floored: true });
        app.update();
        app.world_mut().write_message(Punched { who: e, floored: true });
        app.update();
        let mut cash = app.world_mut().query::<&Cash>();
        assert_eq!(cash.iter(app.world()).count(), 1);
        assert!((0..500).map(purse).all(|p| (12..76).contains(&p)));
    }
}
