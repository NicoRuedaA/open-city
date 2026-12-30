//! Combate de farmear aura, donde diga la ciudad (`show` en `city.toml`): un chaval y un furro frente a frente, haciendo el
//! «six seven» y otros bailes por turnos, con corro alrededor. No es una pelea: nadie toca a nadie.
//!
//! Cada asalto son [`ACTS`], de cuatro en cuatro segundos al compás de la música (120 golpes por
//! minuto). Quien baila gana aura en cada golpe (`+67`, `+670`…), al final bailan los dos a la vez
//! y gana quien más tenga. Las llamaradas son `city_render::aura`; los bailes, `npcs/fabrica/aura.py`;
//! la música, `Clip::AuraBeat` de `crate::sound`.
//!
//! Los dos son gente de la plaza como cualquier otra ([`RocketboxPed`]): las balas, las explosiones,
//! los coches y los cascotes les hacen lo mismo que a los demás, y huyen si se asustan. Mientras uno
//! de los dos no esté en su sitio no hay combate; cuando vuelven los dos empieza otro asalto
//! (decisión 2.40).
//!
//! `OC_AURA=0` quita el combate; `OC_AURA_DESDE=<s>` lo empieza por ese segundo del asalto (capturas).
//! `OC_AURA=impasible`, solo para rodar: hacen el «six seven» a la vez sin parar y no se
//! asustan. A ellos y al corro no les pasa nada. Con `voladores`, a ellos sí: salen por los aires.

use crate::city::{current, on_ground, spot};
use crate::driving::KnockedDown;
use crate::pedestrian::Panic;
use crate::rocketbox::{Dance, RocketboxAvatar, RocketboxPed};
use crate::witness::Alert;
use bevy::audio::Volume;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use city_physics::character::PlayerCharacter;
use city_render::aura::AuraMaterial;
use std::collections::HashMap;

/// Los que combaten, por su carpeta de `assets/npcs`.
pub use gameplay::figures::KID;
pub const FURRY: &str = "Aqua_Paws";
/// De cada uno al centro (m).
const APART_M: f32 = 1.45;
const AUDIENCE_M: f32 = 4.6;
const AUDIENCE: usize = 8;

/// Centro del corro.
pub fn center() -> Vec3 {
    current().file.show.as_ref().map_or(Vec3::ZERO, |s| spot(s.at, 0.01))
}

/// Hacia donde queda abierto el corro: por ahí llega el jugador.
pub(crate) fn open() -> Vec3 {
    current().file.show.as_ref().and_then(|s| Vec3::new(s.open[0], 0.0, s.open[1]).try_normalize()).unwrap_or(Vec3::Z)
}

const BEAT_S: f32 = 0.5;
const ACT_S: f32 = 4.0;
/// Un asalto: qué hace el chaval y qué hace el furro.
const ACTS: [(Dance, Dance); 11] = [
    (Dance::Carga, Dance::Carga),
    (Dance::SixSeven, Dance::Espera),
    (Dance::Espera, Dance::SixSeven),
    (Dance::Remo, Dance::Espera),
    (Dance::Espera, Dance::Olas),
    (Dance::Olas, Dance::Espera),
    (Dance::Espera, Dance::Remo),
    (Dance::Carga, Dance::Carga),
    (Dance::SixSeven, Dance::SixSeven),
    (Dance::SixSeven, Dance::SixSeven),
    // Aquí uno gana y el otro pierde: lo dicen los puntos.
    (Dance::Gana, Dance::Pierde),
];
const ROUND_S: f32 = ACTS.len() as f32 * ACT_S;
/// Lo que dura la música antes de repetirse; cabe justo en dos actos.
const BEAT_LOOP_S: f32 = 8.0;

pub(crate) const GOLD: Color = Color::srgb(1.0, 0.70, 0.10);
pub(crate) const CYAN: Color = Color::srgb(0.10, 0.80, 1.0);

/// Los dos contrincantes. Sirve de índice.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[require(gameplay::persons::Untouchable)]
pub enum Fighter {
    Kid,
    Furry,
}

impl Fighter {
    pub const BOTH: [Fighter; 2] = [Fighter::Kid, Fighter::Furry];

    fn tint(self) -> Color {
        [GOLD, CYAN][self as usize]
    }
    /// Alto de la cabeza (m).
    fn tall(self) -> f32 {
        [1.45, 1.85][self as usize]
    }
    pub fn id(self) -> &'static str {
        [KID, FURRY][self as usize]
    }
    pub fn place(self) -> Vec3 {
        // En la línea que ve de lado quien llega por el hueco del corro.
        let along = Vec3::new(open().z, 0.0, -open().x);
        on_ground(center() + along * [-APART_M, APART_M][self as usize], 0.01)
    }
    /// Cómo sale volando al rodar (`OC_AURA=voladores`): dando volteretas hacia quien disparó.
    pub fn flight(self) -> crate::pedestrian::Launched {
        let (vel, turns) = [(Vec3::new(-2.5, 8.6, 1.0), 7.5), (Vec3::new(-2.7, 7.8, 1.3), -6.0)][self as usize];
        crate::pedestrian::Launched { vel, spin: Vec3::Y.cross(vel.with_y(0.0)).normalize() * turns }
    }
    /// Mira al otro, abierto hacia el público para que se vean los gestos.
    pub fn yaw(self) -> f32 {
        let to = (center() - self.place()).normalize() + open() * 0.75;
        to.x.atan2(to.z)
    }
}

/// Quien juega se ha metido en el corro (`crate::minigames`): los bailes y el compás los lleva su
/// partida, y el asalto de siempre espera.
#[derive(Debug, Clone, PartialEq)]
pub struct Guest {
    pub clock: f32,
    pub dances: [Dance; 2],
    pub power: [f32; 2],
    /// Números que saltan sobre quien juega, con su tamaño y cuánto se apartan a un lado (m).
    pub pops: Vec<(String, f32, f32)>,
    /// Encima de su cabeza.
    pub at: Vec3,
}

/// Cómo va el combate.
#[derive(Resource, Debug, Clone, PartialEq, Default)]
pub struct Show {
    /// Segundos de este asalto.
    pub clock: f32,
    pub round: u32,
    pub aura: [u32; 2],
    /// Golpes de música ya contados en este asalto.
    beats: u32,
    /// Fuerza del aura de cada uno.
    power: [f32; 2],
    /// Destello al empezar, al ganar y con los golpes gordos.
    flash: [f32; 2],
    /// Los dos están en su sitio y combatiendo.
    pub on: bool,
    /// Por qué segundo empieza el primer asalto.
    from_s: f32,
    /// Los dos a la vez y sin parar (`OC_AURA=impasible`).
    endless: bool,
    pub guest: Option<Guest>,
}

/// Número al azar, siempre el mismo para el mismo golpe.
fn dice(round: u32, beat: u32, side: usize) -> u32 {
    let mut z = (round as u64) << 40 | (beat as u64) << 8 | side as u64 | 1;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 8) as u32
}

/// Aura de un golpe: casi siempre poca, a veces muchísima.
fn gain(round: u32, beat: u32, side: usize) -> u32 {
    let n = dice(round, beat, side);
    if n % 9 == 0 { 6700 } else { 67 * [1, 2, 5, 10][(n / 9 % 4) as usize] }
}

impl Show {
    fn act(&self) -> usize {
        if self.endless {
            return ACTS.len() - 2;
        }
        ((self.clock / ACT_S) as usize).min(ACTS.len() - 1)
    }
    /// Quien va por delante; si empatan, el chaval, que es más pequeño.
    pub fn leader(&self) -> Fighter {
        if self.aura[1] > self.aura[0] { Fighter::Furry } else { Fighter::Kid }
    }
    fn dance(&self, who: Fighter) -> Dance {
        if let Some(guest) = &self.guest {
            return guest.dances[who as usize];
        }
        let (kid, furry) = ACTS[self.act()];
        if self.act() == ACTS.len() - 1 {
            return if who == self.leader() { Dance::Gana } else { Dance::Pierde };
        }
        [kid, furry][who as usize]
    }
    /// Puntúa quien baila de verdad: ni quien carga ni quien espera.
    fn scores(&self, who: Fighter) -> bool {
        matches!(self.dance(who), Dance::SixSeven | Dance::Remo | Dance::Olas)
    }
    /// Pasa `dt` y devuelve los golpes de este fotograma: quién y cuánta aura. `ready`: están los
    /// dos en su sitio, en pie y tranquilos.
    fn advance(&mut self, dt: f32, ready: bool) -> Vec<(Fighter, u32)> {
        for f in &mut self.flash {
            *f = (*f - dt * 1.8).max(0.0);
        }
        if !ready {
            self.on = false;
            // El aura se apaga enseguida.
            self.power = self.power.map(|p| if p < 0.01 { 0.0 } else { p * (-dt * 10.0).exp() });
            return Vec::new();
        }
        if let Some(guest) = &self.guest {
            (self.clock, self.on) = (guest.clock, true);
            for (own, want) in self.power.iter_mut().zip(guest.power) {
                *own += (want - *own) * (1.0 - (-dt * 9.0).exp());
            }
            return Vec::new();
        }
        if !self.on {
            let clock = std::mem::take(&mut self.from_s);
            *self = Self { round: self.round + 1, clock, beats: (clock / BEAT_S) as u32, flash: [1.0; 2], on: true, endless: self.endless, ..default() };
        }
        let act = self.act();
        self.clock += dt;
        if self.clock >= ROUND_S {
            *self = Self { round: self.round + 1, clock: self.clock - ROUND_S, power: self.power, flash: self.flash, on: true, endless: self.endless, ..default() };
        }
        if self.act() == ACTS.len() - 1 && act != self.act() {
            self.flash[self.leader() as usize] = 1.0;
        }
        let mut hits = Vec::new();
        while self.beats < (self.clock / BEAT_S) as u32 {
            self.beats += 1;
            for who in Fighter::BOTH {
                if !self.scores(who) {
                    continue;
                }
                let more = gain(self.round, self.beats, who as usize);
                self.aura[who as usize] += more;
                if more >= 6700 {
                    self.flash[who as usize] = self.flash[who as usize].max(0.55);
                }
                hits.push((who, more));
            }
        }
        let u = (self.clock % ACT_S) / ACT_S;
        let thump = (-(self.clock % BEAT_S) / 0.16).exp();
        for who in Fighter::BOTH {
            let want = match self.dance(who) {
                Dance::Espera => 0.22,
                Dance::Pierde => 0.0,
                Dance::Carga => 0.35 + 0.85 * u,
                Dance::Gana => 1.45,
                _ => 0.95,
            } * (0.88 + 0.24 * thump);
            let own = &mut self.power[who as usize];
            *own += (want - *own) * (1.0 - (-dt * 9.0).exp());
        }
        hits
    }
}

/// Dónde se pone el corro: en arco, con el hueco hacia [`open`].
pub fn audience() -> Vec<Vec3> {
    let back = (-open().x).atan2(-open().z);
    (0..AUDIENCE)
        .map(|k| {
            let turn = back + (k as f32 / (AUDIENCE - 1) as f32 - 0.5) * 230f32.to_radians();
            // Nadie hace un círculo perfecto.
            let r = AUDIENCE_M + [0.0, 0.5, -0.2, 0.3][k % 4];
            on_ground(center() + Vec3::new(turn.sin(), 0.0, turn.cos()) * r, 0.01)
        })
        .collect()
}

pub fn enabled() -> bool {
    current().file.show.is_some() && !std::env::var("OC_AURA").is_ok_and(|v| v == "0")
}

/// Rodando: nada los saca del baile.
pub fn unmoved() -> bool {
    std::env::var("OC_AURA").is_ok_and(|v| v == "impasible" || v == "voladores")
}

/// Rodando: el primer estallido los manda por los aires.
pub fn flying() -> bool {
    std::env::var("OC_AURA").is_ok_and(|v| v == "voladores")
}

/// Trozo de aura: de quién es y si es del suelo, la de detrás o la de delante.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Glow(Fighter, Layer);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Layer {
    Ground,
    Back,
    Front,
}

#[derive(Component)]
struct GlowLight(Fighter);

/// Número que sale volando.
#[derive(Component)]
struct Pop {
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

/// Cifras ya hechas y sus colores.
#[derive(Resource, Default)]
struct Ink {
    meshes: HashMap<String, Handle<Mesh>>,
    tints: [Handle<StandardMaterial>; 2],
    guest: Handle<StandardMaterial>,
}

pub struct AuraPlugin;

impl Plugin for AuraPlugin {
    fn build(&self, app: &mut App) {
        if !enabled() {
            return;
        }
        let from_s = std::env::var("OC_AURA_DESDE").ok().and_then(|v| v.parse().ok()).map_or(0.0, |v: f32| v.rem_euclid(ROUND_S));
        app.insert_resource(Show { from_s, endless: unmoved(), ..default() })
            .init_resource::<Ink>()
            .add_systems(Startup, (spawn_glow, spawn_board))
            .add_systems(Update, (perform, glow, fly, beat, board).chain().run_if(crate::hud::not_paused));
    }
}

fn spawn_glow(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<AuraMaterial>>>,
    standard: Option<ResMut<Assets<StandardMaterial>>>,
    assets: Option<Res<AssetServer>>,
    mut ink: ResMut<Ink>,
) {
    // En las pruebas no hay gráfica.
    let (Some(mut meshes), Some(mut materials), Some(mut standard), Some(assets)) = (meshes, materials, standard, assets) else { return };
    let digits: Handle<Image> = assets.load("ui/cifras.png");
    let ink_of = |color: Color| StandardMaterial {
        base_color: color,
        base_color_texture: Some(digits.clone()),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    };
    ink.guest = standard.add(ink_of(crate::minigames::highway::VIOLET));
    for who in Fighter::BOTH {
        ink.tints[who as usize] = standard.add(ink_of(who.tint()));
        let tall = who.tall();
        for layer in [Layer::Ground, Layer::Back, Layer::Front] {
            let (mesh, name) = match layer {
                Layer::Ground => (Mesh::from(Plane3d::default().mesh().size(3.4, 3.4)), "ondas"),
                _ => (Mesh::from(Rectangle::new(tall * 1.45, tall * 1.75)), "llamarada"),
            };
            let seed = who as usize as f32 + if layer == Layer::Front { 0.37 } else { 0.0 };
            commands.spawn((
                Name::new(format!("aura: {name}")),
                Glow(who, layer),
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(AuraMaterial { color: who.tint().to_linear().with_alpha(0.0), params: Vec4::new(f32::from(layer == Layer::Ground), 0.0, seed, 0.0) })),
                NotShadowCaster,
                Transform::from_translation(who.place() + Vec3::Y * if layer == Layer::Ground { 0.02 } else { tall * 0.86 }),
                Visibility::Hidden,
            ));
        }
        commands.spawn((
            Name::new("aura: luz"),
            GlowLight(who),
            PointLight { color: who.tint(), intensity: 0.0, range: 9.0, radius: 0.3, shadow_maps_enabled: false, ..default() },
            Transform::from_translation(who.place() + open() * 0.7 + Vec3::Y * 1.3),
        ));
    }
}

/// Lleva el compás: qué baila cada uno, los puntos y los números que saltan.
#[allow(clippy::type_complexity)]
fn perform(
    mut commands: Commands,
    time: Res<Time>,
    mut show: ResMut<Show>,
    bank: Option<Res<crate::sound::SoundBank>>,
    cam: Query<&Transform, (With<crate::player::MainCamera>, Without<Fighter>)>,
    mut fighters: Query<(&Fighter, &Transform, &RocketboxPed, &mut RocketboxAvatar, Has<Panic>, Has<KnockedDown>)>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    mut ink: ResMut<Ink>,
) {
    let before = (show.clock, show.flash);
    let ready = fighters.iter().filter(|(who, t, ped, _, scared, down)| !scared && !down && ped.flee == Vec3::ZERO && t.translation.distance(who.place()) < 0.3).count() == 2;
    let hits = show.advance(time.delta_secs(), ready);
    // A quien derriban se le apaga el aura en el acto.
    for (who, .., down) in &fighters {
        if down {
            (show.power[*who as usize], show.flash[*who as usize]) = (0.0, 0.0);
        }
    }
    let eye = cam.single().map(|t| t.translation).ok();
    let distance = eye.map_or(f32::INFINITY, |eye| eye.distance(center()));
    // El destello se oye al empezar y al ganar.
    if let Some(bank) = bank
        && (0..2).any(|k| show.flash[k] > before.1[k] && show.flash[k] > 0.9)
    {
        bank.play_aura(&mut commands, 0.55 / (1.0 + (distance / 12.0).powi(2)));
    }
    for (who, _, _, mut avatar, ..) in &mut fighters {
        let dance = show.on.then(|| (show.dance(*who), show.clock));
        if avatar.dance != dance {
            avatar.dance = dance;
        }
    }
    if distance > 32.0 || !show.on {
        return;
    }
    let Some(mut meshes) = meshes else { return };
    let mut pop = |text: String, size: f32, who: Option<Fighter>, at: Vec3, vel: Vec3, life: f32| {
        let mesh = ink.meshes.entry(text).or_insert_with_key(|text| meshes.add(crate::digits::flat(text, 1.0))).clone();
        commands.spawn((
            Name::new("aura: número"),
            Pop { vel, age: 0.0, life, size },
            Mesh3d(mesh),
            MeshMaterial3d(who.map_or(&ink.guest, |who| &ink.tints[who as usize]).clone()),
            NotShadowCaster,
            Transform::from_translation(at).with_scale(Vec3::ZERO),
            Visibility::default(),
        ));
    };
    for (who, more) in hits {
        let big = more >= 6700;
        let side = (dice(show.round, show.beats, who as usize + 7) % 100) as f32 / 100.0 - 0.5;
        let at = who.place() + Vec3::Y * (who.tall() + 0.35) + open() * 0.2 + open().cross(Vec3::Y) * side * 0.9;
        pop(format!("+{more}"), if big { 0.42 } else { 0.20 }, Some(who), at, Vec3::Y * if big { 0.55 } else { 0.8 }, if big { 1.6 } else { 0.95 });
    }
    if let Some(guest) = &mut show.guest {
        for (text, size, side) in std::mem::take(&mut guest.pops) {
            // Visto desde fuera del corro, que es donde está la cámara.
            let right = Vec3::Y.cross(open());
            pop(text, size, None, guest.at + right * side, Vec3::Y * 1.1 + right * side * 0.6, 0.65);
        }
    }
    // «Six» con la mano derecha arriba y «seven» con la izquierda.
    for who in Fighter::BOTH.into_iter().filter(|who| show.dance(*who) == Dance::SixSeven) {
        for (moment, text, side) in [(0.22, "6", -1.0), (0.72, "7", 1.0)] {
            let turns = |clock: f32| ((clock - moment) / Dance::SixSeven.clip().1).floor();
            if turns(show.clock) > turns(before.0) && show.clock > before.0 {
                let front = Quat::from_rotation_y(who.yaw());
                let at = who.place() + front * Vec3::new(side * 0.42, 0.0, 0.42) + Vec3::Y * who.tall() * 0.98;
                pop(text.into(), 0.46, Some(who), at, front * Vec3::new(side * 0.35, 0.75, 0.0), 0.85);
            }
        }
    }
}

/// Aura, ondas y luz.
#[allow(clippy::type_complexity)]
fn glow(
    show: Res<Show>,
    amb: Option<Res<city_render::weather::Ambience>>,
    cam: Query<&Transform, (With<crate::player::MainCamera>, Without<Glow>)>,
    mut layers: Query<(&Glow, &mut Transform, &mut Visibility, &MeshMaterial3d<AuraMaterial>)>,
    mut lights: Query<(&GlowLight, &mut PointLight)>,
    materials: Option<ResMut<Assets<AuraMaterial>>>,
) {
    let (Some(mut materials), Ok(cam)) = (materials, cam.single()) else { return };
    let night = amb.map_or(0.0, |a| a.night);
    let seen = cam.translation.distance(center()) < 90.0;
    for (Glow(who, layer), mut t, mut vis, material) in &mut layers {
        let (power, flash) = (show.power[*who as usize], show.flash[*who as usize]);
        let on = seen && (power > 0.02 || flash > 0.0);
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        if !on {
            continue;
        }
        if *layer != Layer::Ground {
            let to = (cam.translation - who.place()).with_y(0.0).normalize_or(open());
            // Una detrás y otra delante: el cuerpo queda dentro.
            let y = t.translation.y;
            t.translation = (who.place() + to * if *layer == Layer::Back { -0.32 } else { 0.42 }).with_y(y);
            t.rotation = Quat::from_rotation_y(to.x.atan2(to.z));
        }
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.color.alpha = (power + flash * 0.8) * match layer {
                Layer::Ground => 0.9,
                Layer::Back => 1.0,
                Layer::Front => 0.15,
            };
            m.params.y = flash;
            m.params.w = night;
        }
    }
    for (GlowLight(who), mut light) in &mut lights {
        let k = show.power[*who as usize] + 2.5 * show.flash[*who as usize];
        // De día apenas se nota; de noche tiñe a los dos y al corro.
        let want = if seen { 95_000.0 * k } else { 0.0 };
        if (light.intensity - want).abs() > 50.0 {
            light.intensity = want;
        }
    }
}

/// Los números salen de golpe, suben mirando a la cámara y se encogen.
fn fly(mut commands: Commands, time: Res<Time>, cam: Query<&Transform, (With<crate::player::MainCamera>, Without<Pop>)>, mut pops: Query<(Entity, &mut Pop, &mut Transform)>) {
    let Ok(cam) = cam.single() else { return };
    let dt = time.delta_secs();
    for (e, mut pop, mut t) in &mut pops {
        pop.age += dt;
        let u = pop.age / pop.life;
        if u >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        let vel = pop.vel;
        t.translation += vel * dt * (1.0 - 0.6 * u);
        t.rotation = cam.rotation;
        let bounce = if u < 0.18 { 1.35 * (u / 0.18) } else { 1.0 + 0.35 * (1.0 - ((u - 0.18) / 0.12).min(1.0)) };
        t.scale = Vec3::splat(pop.size * bounce * (1.0 - ((u - 0.7) / 0.3).max(0.0)));
    }
}

/// La base, que suena sola y se oye al acercarse.
#[derive(Component)]
struct BeatLoop;

fn beat(
    mut commands: Commands,
    show: Res<Show>,
    bank: Option<Res<crate::sound::SoundBank>>,
    slow: Option<Res<crate::boost::SlowMotion>>,
    cam: Query<&Transform, With<crate::player::MainCamera>>,
    mut playing: Query<(Entity, Option<&mut AudioSink>), With<BeatLoop>>,
    mut was: Local<(f32, f32)>,
) {
    let (Some(bank), Ok(cam)) = (bank, cam.single()) else { return };
    let d = cam.translation.distance(center());
    let level = if show.on && show.guest.is_none() { 0.34 / (1.0 + (d / 8.0).powi(2)) } else { 0.0 };
    was.1 += (level - was.1) * 0.12;
    // Entra siempre al principio de su vuelta, y así va a compás con los bailes.
    let turn = |clock: f32| (clock / BEAT_LOOP_S).floor();
    let starts = show.clock < was.0 || turn(show.clock) > turn(was.0) || was.0 == 0.0;
    was.0 = show.clock;
    let fresh = show.clock < 0.1;
    if d > 60.0 || level == 0.0 && was.1 < 0.002 || starts && fresh {
        for (e, _) in &playing {
            commands.entity(e).despawn();
        }
    }
    if starts && level > 0.0 && d < 55.0 && bank.gain() > 0.0 && (fresh || playing.is_empty()) {
        if let Some(e) = bank.start_aura_beat(&mut commands, was.1 * bank.gain()) {
            commands.entity(e).insert(BeatLoop);
        }
        return;
    }
    for (_, sink) in &mut playing {
        if let Some(mut sink) = sink {
            sink.set_volume(Volume::Linear(was.1 * bank.gain()));
            sink.set_speed(slow.as_ref().map_or(1.0, |s| 0.45 + 0.55 * s.rate));
        }
    }
}

/// Marcador de arriba: solo de cerca, y nunca encima del de la policía o de un encargo.
#[derive(Component)]
struct Board;
#[derive(Component)]
struct Score(Fighter);
#[derive(Component)]
struct Share;
#[derive(Component)]
struct Caption;

fn spawn_board(mut commands: Commands, assets: Option<Res<AssetServer>>) {
    let Some(assets) = assets.filter(|_| std::env::var_os("OC_HIDE_HUD").is_none()) else { return };
    let label = |text: &str, color: Color, size: f32| (Text::new(text), TextFont { font_size: bevy::text::FontSize::Px(size), ..default() }, TextColor(color));
    commands
        .spawn((
            Board,
            Node { position_type: PositionType::Absolute, top: Val::Px(34.0), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() },
            Visibility::Hidden,
            ZIndex(19),
        ))
        .with_children(|root| {
            root.spawn((
                Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(6.0), padding: UiRect::axes(Val::Px(16.0), Val::Px(9.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.78)),
            ))
            .with_children(|panel| {
                panel.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(14.0), ..default() }).with_children(|row| {
                    row.spawn(label("CHAVAL", GOLD, 18.0));
                    crate::digits::spawn_digits(row, &assets, Score(Fighter::Kid), 28.0, 6);
                    row.spawn((
                        Node { width: Val::Px(260.0), height: Val::Px(14.0), border_radius: BorderRadius::all(Val::Px(3.0)), overflow: Overflow::clip(), ..default() },
                        BackgroundColor(CYAN),
                    ))
                    .with_child((Share, Node { width: Val::Percent(50.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(GOLD)));
                    crate::digits::spawn_digits(row, &assets, Score(Fighter::Furry), 28.0, 6);
                    row.spawn(label("AQUA PAWS", CYAN, 18.0));
                });
                panel.spawn((Caption, label("COMBATE DE AURA", Color::srgb(0.98, 0.95, 0.82), 17.0)));
            });
        });
}

#[allow(clippy::type_complexity)]
fn board(
    show: Res<Show>,
    alert: Option<Res<Alert>>,
    (mission, counter): (Option<Res<crate::missions::Mission>>, Option<Res<crate::shop::Counter>>),
    driving: Option<Res<crate::player::Driving>>,
    player: Query<&GlobalTransform, With<PlayerCharacter>>,
    mut root: Query<&mut Visibility, With<Board>>,
    mut scores: Query<(&Score, &mut crate::digits::Digits)>,
    mut share: Query<&mut Node, With<Share>>,
    mut caption: Query<&mut Text, With<Caption>>,
) {
    let Ok(mut vis) = root.single_mut() else { return };
    let busy = alert.is_some_and(|a| a.0.level > 0) || mission.is_some_and(|m| m.0.is_some()) || driving.is_some_and(|d| d.0.is_some());
    let on = show.on && !busy && show.guest.is_none() && player.single().is_ok_and(|t| t.translation().distance(center()) < 16.0);
    vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    for (Score(who), mut digits) in &mut scores {
        crate::digits::Digits::show(&mut digits, &show.aura[*who as usize].to_string(), who.tint());
    }
    if let Ok(mut node) = share.single_mut() {
        let [a, b] = show.aura.map(|v| v as f32 + 500.0);
        let want = Val::Percent((a / (a + b) * 200.0).round() / 2.0);
        if node.width != want {
            node.width = want;
        }
    }
    if let Ok(mut text) = caption.single_mut() {
        let act = show.act();
        let line = if act == ACTS.len() - 1 {
            ["¡GANA EL CHAVAL!", "¡GANA AQUA PAWS!"][show.leader() as usize]
        } else if (8..10).contains(&act) {
            "¡LOS DOS A LA VEZ!"
        } else {
            // Lo lee quien no vio el aviso.
            if counter.is_some_and(|c| c.game) { "COMBATE DE AURA - E: METERSE" } else { "COMBATE DE AURA" }
        };
        if text.0 != line {
            text.0 = line.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(show: &mut Show, seconds: f32) -> Vec<(Fighter, u32)> {
        (0..(seconds * 60.0).round() as u32).flat_map(|_| show.advance(1.0 / 60.0, true)).collect()
    }

    #[test]
    fn dances_fit_the_beat() {
        for dance in Dance::ALL {
            let turns = ACT_S / dance.clip().1;
            assert!((turns - turns.round()).abs() < 1e-6, "{dance:?} no cabe entero en un acto");
        }
        assert_eq!(BEAT_LOOP_S % ACT_S, 0.0);
    }

    #[test]
    fn clips_last_what_the_code_says() {
        let made: serde_json::Value = serde_json::from_str(include_str!("../../../npcs/fabrica/aura.json")).unwrap();
        assert_eq!(made.as_object().unwrap().len(), Dance::ALL.len());
        for dance in Dance::ALL {
            let (name, seconds) = dance.clip();
            let last = made[name]["times"].as_array().unwrap().last().unwrap().as_f64().unwrap() as f32;
            assert!((last - seconds).abs() < 0.01, "{name}: {last} s");
        }
    }

    #[test]
    fn each_round_has_a_winner_and_both_can_win() {
        let mut show = Show::default();
        let mut wins = [0; 2];
        for _ in 0..40 {
            // Medio segundo dentro del último acto.
            run(&mut show, ROUND_S - ACT_S + 0.5);
            let won = show.leader();
            assert_eq!((show.dance(won), show.dance(Fighter::BOTH[1 - won as usize])), (Dance::Gana, Dance::Pierde));
            assert!(show.aura.iter().all(|&a| a > 1000), "{:?}", show.aura);
            wins[won as usize] += 1;
            run(&mut show, ACT_S - 0.5);
        }
        assert!(wins.iter().all(|&w| w >= 8), "siempre gana el mismo: {wins:?}");
    }

    #[test]
    fn only_who_dances_scores() {
        let mut show = Show::default();
        assert!(run(&mut show, ACT_S - 0.1).is_empty(), "cargando no se puntúa");
        let hits = run(&mut show, ACT_S - 0.2);
        assert!(hits.len() >= 7 && hits.iter().all(|(who, more)| *who == Fighter::Kid && more % 67 == 0), "{hits:?}");
    }

    #[test]
    fn a_scare_or_a_fall_stops_the_battle_until_both_are_back() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(AuraPlugin).insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(20)));
        let both = Fighter::BOTH.map(|who| app.world_mut().spawn((who, RocketboxPed::standing(), RocketboxAvatar::new(0, 0, 0.0, 0.0), Transform::from_translation(who.place()))).id());
        let on = |app: &mut App| {
            (0..5).for_each(|_| app.update());
            let show = app.world().resource::<Show>().on;
            assert!(both.iter().all(|&e| app.world().get::<RocketboxAvatar>(e).unwrap().dance.is_some() == show));
            show
        };
        assert!(on(&mut app));
        for who in both {
            let t = *app.world().get::<Transform>(who).unwrap();
            app.world_mut().entity_mut(who).insert(KnockedDown::thrown(&t, Vec3::ZERO, true));
            assert!(!on(&mut app), "combate con uno en el suelo");
            app.world_mut().entity_mut(who).remove::<KnockedDown>();
            app.world_mut().get_mut::<RocketboxPed>(who).unwrap().flee = Vec3::X;
            assert!(!on(&mut app), "todavía no ha vuelto");
            app.world_mut().get_mut::<RocketboxPed>(who).unwrap().flee = Vec3::ZERO;
            assert!(on(&mut app));
        }
    }

    #[test]
    fn audience_leaves_room_and_a_way_in() {
        let places = audience();
        assert_eq!(places.len(), AUDIENCE);
        for (i, at) in places.iter().enumerate() {
            assert!((4.0..5.5).contains(&at.distance(center())));
            // Ni en los setos del monumento.
            assert!(current().id != "palma" || ((at.x - 388.0) / 27.5).powi(2) + ((at.z - 212.0) / 18.5).powi(2) > 1.05, "{at} está en el seto");
            assert!((*at - center()).normalize().dot(open()) < 0.55, "{i} tapa la entrada");
            assert!(places.iter().skip(i + 1).all(|other| other.distance(*at) > 1.2));
            assert!(Fighter::BOTH.iter().all(|who| who.place().distance(*at) > 2.0));
        }
    }

    /// Los del combate de aura reciben lo mismo que cualquiera de la plaza.
    #[test]
    fn aura_fighters_are_hurt_like_anyone_else() {
        use crate::blast::{hit_people, setup_people};
        use crate::driving::KnockedDown;
        use crate::wanted::Crime;
        use crate::weapon::{BulletHit, Explosion};
        use avian3d::prelude::PhysicsPlugins;
        use city_render::breakable::Vida;
        let hurt = |who: Option<Fighter>, zone: f32| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default(), bevy::mesh::MeshPlugin, PhysicsPlugins::default()))
                .init_resource::<crate::config::DestructionConfig>()
                .add_message::<Explosion>()
                .add_message::<BulletHit>()
                .add_message::<Crime>()
                .add_systems(Update, (setup_people, hit_people).chain());
            app.finish();
            let e = app.world_mut().spawn((RocketboxPed::standing(), Transform::default())).id();
            if let Some(who) = who {
                app.world_mut().entity_mut(e).insert(who);
            }
            app.update();
            app.world_mut().write_message(BulletHit { pos: Vec3::Y, dir: Vec3::X, target: Some(e), damage: 10.0, zone });
            app.update();
            app.update();
            let vida = app.world().get::<Vida>(e).unwrap();
            assert!(vida.hp < vida.max);
            (vida.hp, app.world().entity(e).contains::<KnockedDown>())
        };
        for zone in [1.0, 4.0] {
            let usual = hurt(None, zone);
            assert!(Fighter::BOTH.into_iter().all(|who| hurt(Some(who), zone) == usual));
        }
        assert!(hurt(Some(Fighter::Kid), 4.0).1, "con la vida a cero cae");
    }
}
