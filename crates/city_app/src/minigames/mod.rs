//! Minijuegos. Sus datos están en `minijuegos/` (guía: `minijuegos/LEEME.md`) y aquí está cómo se
//! juegan. De momento hay uno:
//!
//! **Farmear aura.** En el corro del combate de aura (`crate::aura`), E mete a quien juega entre los
//! dos que bailan. Caen notas por cuatro carriles y hay que pulsar su tecla cuando llegan a la raya.
//! El segundo de la canción lo marca la música que está sonando, no los fotogramas: por eso las notas
//! y el oído van a una. Mientras se juega la cámara y el teclado son del minijuego
//! ([`CameraMode::Minigame`]), y se acaba si alguien molesta: un golpe, la policía o un susto.

pub mod highway;
pub mod music;
pub mod rules;

use crate::aura::{center, open, Fighter, Guest, Show};
use crate::hud::{is_paused, not_paused, Paused, PlayerHealth, Wallet};
use crate::menu::{Menu, MenuInputSet, GLOBAL_KEYS};
use crate::player::{CameraMode, Driving, MainCamera, Notice, PlayerVisualRoot};
use crate::rocketbox::{Dance, RocketboxAvatar};
use crate::shop::Counter;
use crate::sound::{Clip, SoundBank};
use crate::witness::Alert;
use avian3d::prelude::LinearVelocity;
use bevy::audio::{AddAudioSource, Volume};
use bevy::input::keyboard::{KeyboardFocusLost, KeyboardInput};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::input::ButtonState;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool, Task};
use city_physics::character::PlayerCharacter;
use city_proto::songs::{read_songs, Level, Rival, Song, LANES};
use city_render::aura::AuraMaterial;
use music::Track;
use rules::{Round, Verdict};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Desde dónde se puede entrar (m al centro del corro).
const NEAR_M: f32 = 6.5;
/// Lo que tarda en oírse la música desde que el juego la da por sonada (s). La tarjeta la pide en
/// trozos de unas 45 milésimas (medido el 2026-12-27) y guarda uno de más: medio trozo de media y
/// otro entero. Si las notas llegan al aro antes de oírse, hay que subirlo; si llegan después, bajarlo.
const HEARD_LATE_S: f32 = 0.07;
const VOLUME: f32 = 0.62;
/// Alto de la cabeza de quien juega (m).
const TALL_M: f32 = 1.8;

/// Más aura sacada en cada nivel, por `canción/nivel`. Va en la partida guardada.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct BestAura(pub BTreeMap<String, u32>);

#[derive(Resource, Default)]
pub struct Minigame {
    pub songs: Vec<Song>,
    pub song: usize,
    pub level: usize,
    pub phase: Phase,
    /// Dónde estaba quien juega antes de entrar.
    back: Vec3,
    /// Con cuánta vida entró: si baja, se acabó.
    hp: f32,
    /// Lo que se lleva en la pantalla de ahora (s).
    since_s: f32,
}

#[derive(Default)]
pub enum Phase {
    #[default]
    Off,
    Choose,
    Play(Box<Playing>),
    Result(End),
}

pub struct Playing {
    pub round: Round,
    /// Segundo de la canción; negativo en la entrada.
    pub clock: f32,
    pub beat_s: f32,
    pub fall_s: f32,
    /// Acierto y fallo recientes de cada tecla, de 1 a 0.
    pub flash: [f32; LANES.len()],
    pub wrong: [f32; LANES.len()],
    pub said: (Option<Verdict>, f32),
    /// La música, mientras se prepara y cuando ya suena.
    making: Option<Task<Track>>,
    sound: Option<Entity>,
    lead_on: Arc<AtomicBool>,
    lead_in_s: f32,
    waited_s: f32,
}

impl Playing {
    /// Segundo de la canción que se está oyendo.
    pub fn heard(&self, sink: &AudioSink) -> f32 {
        sink.position().as_secs_f32() - self.lead_in_s - HEARD_LATE_S
    }
}

/// Cómo ha acabado una partida.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct End {
    pub won: bool,
    pub mine: u32,
    pub theirs: u32,
    pub hits: u32,
    pub notes: usize,
    pub streak: u32,
    pub share: f32,
    pub prize: u32,
    pub record: bool,
}

impl Minigame {
    pub fn is_on(&self) -> bool {
        !matches!(self.phase, Phase::Off)
    }
    pub fn level(&self) -> &Level {
        &self.songs[self.song].levels[self.level]
    }
    fn key(&self, level: usize) -> String {
        let song = &self.songs[self.song];
        format!("{}/{}", song.id, song.levels[level].name)
    }
    fn go(&mut self, phase: Phase) {
        (self.phase, self.since_s) = (phase, 0.0);
    }
}

/// Teclas del minijuego en este fotograma. El resto del juego no las oye.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Pad {
    pub held: [bool; LANES.len()],
    pressed: [bool; LANES.len()],
    released: [bool; LANES.len()],
    /// Arriba o abajo, e izquierda o derecha.
    step: (i32, i32),
    accept: bool,
    leave: bool,
}

fn lane_of(key: KeyCode) -> Option<usize> {
    match key {
        KeyCode::KeyA | KeyCode::ArrowLeft => Some(0),
        KeyCode::KeyS | KeyCode::ArrowDown => Some(1),
        KeyCode::KeyD | KeyCode::ArrowUp => Some(2),
        KeyCode::KeyF | KeyCode::ArrowRight => Some(3),
        _ => None,
    }
}

pub struct MinigamesPlugin;

impl Plugin for MinigamesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Minigame>().init_resource::<Pad>().init_resource::<BestAura>().init_resource::<Counter>();
        if !crate::aura::enabled() {
            return;
        }
        // En las pruebas no hay ni sonido ni gráfica.
        if app.is_plugin_added::<bevy::audio::AudioPlugin>() {
            app.add_audio_source::<Track>();
        }
        if app.is_plugin_added::<bevy::ui_render::UiRenderPlugin>() {
            app.add_plugins(UiMaterialPlugin::<highway::RoadMaterial>::default());
        }
        app.add_systems(Startup, load_songs)
            .add_systems(PreUpdate, grab_keys.after(bevy::input::InputSystems).before(MenuInputSet))
            .add_systems(Update, (offer, choose, play, finish, interrupted, dress, highway::draw, highway::refresh).chain().run_if(not_paused).after(crate::player::player_input))
            .add_systems(Update, frame.after(crate::player::third_person_camera))
            .add_systems(Update, follow_volume);
    }
}

pub fn songs_dir() -> std::path::PathBuf {
    crate::city::assets_dir().join("../minijuegos/aura")
}

fn load_songs(mut game: ResMut<Minigame>) {
    for (path, song) in read_songs(&songs_dir()) {
        match song {
            Ok(song) => game.songs.push(song),
            Err(e) => warn!("la canción {} no se puede tocar: {e}", path.display()),
        }
    }
}

/// Mientras se juega, el teclado y el ratón son del minijuego; quedan fuera la pausa, el volumen y demás.
#[allow(clippy::too_many_arguments)]
fn grab_keys(
    game: Res<Minigame>,
    menu: Option<Res<Menu>>,
    mut typed: MessageReader<KeyboardInput>,
    mut lost: MessageReader<KeyboardFocusLost>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Option<ResMut<ButtonInput<MouseButton>>>,
    motion: Option<ResMut<AccumulatedMouseMotion>>,
    mut pad: ResMut<Pad>,
) {
    let playing = game.is_on() && !menu.is_some_and(|m| m.is_open());
    let mut now = Pad { held: pad.held, ..default() };
    for key in typed.read() {
        let down = key.state == ButtonState::Pressed;
        if let Some(lane) = lane_of(key.key_code)
            && !key.repeat
        {
            if !down {
                now.released[lane] |= now.held[lane];
                now.held[lane] = false;
            } else if playing {
                (now.held[lane], now.pressed[lane]) = (true, true);
            }
        }
        if !down || !playing {
            continue;
        }
        match key.key_code {
            KeyCode::ArrowUp | KeyCode::KeyW => now.step.0 -= 1,
            KeyCode::ArrowDown | KeyCode::KeyS => now.step.0 += 1,
            KeyCode::ArrowLeft | KeyCode::KeyA => now.step.1 -= 1,
            KeyCode::ArrowRight | KeyCode::KeyD => now.step.1 += 1,
            KeyCode::KeyE | KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => now.accept |= !key.repeat,
            KeyCode::Escape => now.leave |= !key.repeat,
            _ => {}
        }
    }
    if lost.read().last().is_some() {
        now.released = std::array::from_fn(|i| now.released[i] || now.held[i]);
        now.held = default();
    }
    pad.set_if_neq(now);
    if !playing {
        return;
    }
    let free = |k: &KeyCode| GLOBAL_KEYS.contains(k) || matches!(k, KeyCode::KeyP | KeyCode::F5 | KeyCode::F9);
    let taken: Vec<KeyCode> = keys.get_pressed().chain(keys.get_just_pressed()).filter(|k| !free(k)).copied().collect();
    taken.into_iter().for_each(|k| keys.reset(k));
    if let Some(mut mouse) = mouse {
        mouse.reset_all();
    }
    if let Some(mut motion) = motion {
        motion.delta = Vec2::ZERO;
    }
}

/// Dónde baila quien juega: entre los dos, un paso por delante.
fn stage_spot() -> Vec3 {
    crate::city::on_ground(center() + open() * 0.55, 0.01)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn offer(
    keys: Res<ButtonInput<KeyCode>>,
    mut game: ResMut<Minigame>,
    mut counter: ResMut<Counter>,
    mut mode: ResMut<CameraMode>,
    (show, driving, alert, mission, health): (Res<Show>, Res<Driving>, Option<Res<Alert>>, Option<Res<crate::missions::Mission>>, Option<Res<PlayerHealth>>),
    mut player: Query<(&mut Transform, Option<&mut LinearVelocity>), With<PlayerCharacter>>,
    mut visual: Query<&mut PlayerVisualRoot>,
    mut notice: MessageWriter<Notice>,
    mut said: Local<bool>,
) {
    let Ok((mut at, vel)) = player.single_mut() else { return };
    let calm = !alert.is_some_and(|a| a.0.level > 0) && !mission.is_some_and(|m| m.0.is_some()) && driving.0.is_none();
    let near = (at.translation - center()).with_y(0.0).length() < NEAR_M && (at.translation.y - center().y).abs() < 3.0;
    let can = near && calm && show.on && !game.is_on() && !game.songs.is_empty() && *mode == CameraMode::ThirdPerson && counter.shop.is_none() && !counter.offer;
    if counter.game != can {
        counter.game = can;
    }
    // Se dice al llegar, no cada vez que vuelve a poderse.
    if can && !*said {
        notice.write(Notice("E: meterte en el corro a farmear aura".into()));
    }
    *said = can || *said && near;
    if !can || !keys.just_pressed(KeyCode::KeyE) {
        return;
    }
    (game.back, game.hp) = (at.translation, health.map_or(0.0, |h| h.hp + h.armor));
    game.song = game.song.min(game.songs.len() - 1);
    game.go(Phase::Choose);
    counter.game = false;
    *mode = CameraMode::Minigame;
    at.translation = stage_spot().with_y(at.translation.y);
    if let Some(mut vel) = vel {
        vel.0 = Vec3::ZERO;
    }
    if let Ok(mut looks) = visual.single_mut() {
        looks.face(open());
    }
}

fn choose(time: Res<Time>, mut game: ResMut<Minigame>, pad: Res<Pad>) {
    game.since_s += time.delta_secs();
    if !matches!(game.phase, Phase::Choose) {
        return;
    }
    let (songs, levels) = (game.songs.len() as i32, game.songs[game.song].levels.len() as i32);
    if pad.step.0 != 0 {
        game.level = (game.level as i32 + pad.step.0).rem_euclid(levels) as usize;
    }
    if pad.step.1 != 0 && songs > 1 {
        game.song = (game.song as i32 + pad.step.1).rem_euclid(songs) as usize;
        game.level = game.level.min(game.songs[game.song].levels.len() - 1);
    }
    // La E con la que se entra no elige nivel.
    if pad.accept && game.since_s > 0.15 {
        start(&mut game);
    }
}

fn start(game: &mut Minigame) {
    let song = game.songs[game.song].clone();
    let level = game.level().clone();
    let playing = Playing {
        round: Round::new(&song, &level),
        clock: -music::lead_in_s(&song),
        beat_s: song.beat_s(),
        fall_s: level.fall_s,
        flash: default(),
        wrong: default(),
        said: (None, 1.0),
        lead_in_s: music::lead_in_s(&song),
        making: Some(AsyncComputeTaskPool::get().spawn(async move { music::play(&song, &level) })),
        sound: None,
        lead_on: default(),
        waited_s: 0.0,
    };
    game.go(Phase::Play(Box::new(playing)));
}

/// Cuánto se corrige el reloj de las notas si la música va `off` segundos por delante. La tarjeta de
/// sonido avisa a trompicones: lo poco se corrige despacio, para que las notas no tiemblen, y lo
/// mucho (un tirón del juego) enseguida.
fn catch_up(off: f32, dt: f32) -> f32 {
    off * (dt * 5.0 * (1.0 + (off / 0.03).powi(2))).min(1.0)
}

/// Pone la música y lleva el reloj de la canción. `false` si todavía no ha empezado.
fn keep_time(p: &mut Playing, dt: f32, commands: &mut Commands, bank: Option<&SoundBank>, tracks: Option<&mut Assets<Track>>, sinks: &Query<&AudioSink>) -> bool {
    if let Some(making) = &mut p.making {
        let Some(track) = block_on(poll_once(making)) else { return false };
        p.making = None;
        p.lead_on = track.lead_on.clone();
        if let (Some(bank), Some(tracks)) = (bank.filter(|b| b.is_enabled()), tracks) {
            let settings = PlaybackSettings::ONCE.with_volume(Volume::Linear(VOLUME * bank.gain()));
            p.sound = Some(commands.spawn((Name::new("sonido: canción del minijuego"), AudioPlayer(tracks.add(track)), settings)).id());
        }
        return false;
    }
    let sink = p.sound.and_then(|e| sinks.get(e).ok());
    if let Some(sink) = sink.filter(|s| !s.empty()) {
        let heard = p.heard(sink);
        p.clock += dt;
        let off = heard - p.clock;
        p.clock += catch_up(off, dt);
        return true;
    }
    // Sin tarjeta de sonido se juega igual, a ojo.
    p.waited_s += dt;
    if p.sound.is_some() && p.waited_s < 0.5 && p.clock < 0.0 {
        return false;
    }
    p.clock += dt;
    true
}

/// Qué bailan los tres. `win`: quién ha ganado, si ya ha acabado.
fn dances(rival: Rival, clock: f32, beat_s: f32, win: Option<bool>) -> ([Dance; 2], [f32; 2]) {
    const TURNS: [Dance; 3] = [Dance::SixSeven, Dance::Olas, Dance::Remo];
    let turn = (clock.max(0.0) / (beat_s * 8.0)) as usize;
    let one = |who: Fighter| {
        let plays = match rival {
            Rival::Kid => who == Fighter::Kid,
            Rival::Furry => who == Fighter::Furry,
            Rival::Both => true,
        };
        match win {
            _ if !plays => (Dance::Espera, 0.22),
            Some(true) => (Dance::Pierde, 0.0),
            Some(false) => (Dance::Gana, 1.45),
            None if clock < 0.0 => (Dance::Carga, 0.7),
            None => (TURNS[(turn + who as usize) % 3], 0.95),
        }
    };
    let [a, b] = Fighter::BOTH.map(one);
    ([a.0, b.0], [a.1, b.1])
}

#[allow(clippy::too_many_arguments)]
fn play(
    time: Res<Time>,
    mut commands: Commands,
    mut game: ResMut<Minigame>,
    pad: Res<Pad>,
    mut show: ResMut<Show>,
    bank: Option<Res<SoundBank>>,
    mut tracks: Option<ResMut<Assets<Track>>>,
    sinks: Query<&AudioSink>,
    (mut wallet, mut best): (Option<ResMut<Wallet>>, ResMut<BestAura>),
) {
    let dt = time.delta_secs();
    let game = &mut *game;
    let level = match game.phase {
        Phase::Play(_) => game.level().clone(),
        _ => return,
    };
    let key = game.key(game.level);
    let Phase::Play(p) = &mut game.phase else { return };
    for v in p.flash.iter_mut().chain(&mut p.wrong) {
        *v = (*v - dt * 4.5).max(0.0);
    }
    p.said.1 += dt;
    if !keep_time(p, dt, &mut commands, bank.as_deref(), tracks.as_deref_mut(), &sinks) {
        return;
    }
    let t = p.clock;
    // Cada número salta por el lado de su tecla: seguidos, no se tapan.
    let mut pops = Vec::new();
    for lane in 0..LANES.len() {
        let had = p.round.aura;
        if pad.released[lane] {
            p.round.release(lane, t);
        }
        if !pad.pressed[lane] {
            continue;
        }
        match p.round.press(lane, t) {
            Some(Verdict::Miss) => {
                (p.wrong[lane], p.said) = (1.0, (Some(Verdict::Miss), 0.0));
                p.lead_on.store(false, Ordering::Relaxed);
                if let Some(bank) = &bank {
                    bank.play(&mut commands, Clip::AuraMiss, 0.5, 1.0);
                }
            }
            Some(verdict) => {
                (p.flash[lane], p.said) = (1.0, (Some(verdict), 0.0));
                p.lead_on.store(true, Ordering::Relaxed);
                pops.push((format!("+{}", p.round.aura - had), 0.12 + 0.03 * p.round.times() as f32, (lane as f32 - 1.5) * 0.42));
            }
            None => {}
        }
    }
    if let Some(guest) = &mut show.guest {
        guest.pops.append(&mut pops);
    }
    for (lane, lost) in p.round.advance(t).into_iter().enumerate() {
        if lost {
            (p.wrong[lane], p.said) = (0.6, (Some(Verdict::Miss), 0.0));
            p.lead_on.store(false, Ordering::Relaxed);
        }
    }
    if t < p.round.length_s + p.beat_s {
        return;
    }
    let r = &p.round;
    let (won, mine) = (r.wins(), r.aura);
    let before = best.0.get(&key).copied().unwrap_or(0);
    if mine > before {
        best.0.insert(key, mine);
    }
    let end = End { won, mine, theirs: r.rival(f32::INFINITY), hits: r.hits, notes: r.notes.len(), streak: r.best_streak, share: r.share(), prize: if won { level.prize } else { 0 }, record: mine > before };
    if let Some(wallet) = wallet.as_mut().filter(|_| end.prize > 0) {
        wallet.0 = wallet.0.saturating_add(end.prize);
    }
    if let Some(bank) = &bank {
        if won {
            bank.play_coins(&mut commands);
        }
        bank.play_aura(&mut commands, 0.5);
    }
    // La cola de la canción se deja sonar.
    if let Some(e) = p.sound {
        commands.entity(e).insert(Fading(1.0));
    }
    game.go(Phase::Result(end));
}

/// La música que ya sobra: se va apagando y se quita.
#[derive(Component)]
struct Fading(f32);

/// Sale quien quiere, o repite.
fn finish(mut commands: Commands, mut game: ResMut<Minigame>, pad: Res<Pad>, mut out: Leaving) {
    if !game.is_on() {
        return;
    }
    if pad.leave {
        out.leave(&mut commands, &mut game);
    } else if matches!(game.phase, Phase::Result(_)) && pad.accept && game.since_s > 0.8 {
        start(&mut game);
    }
}

/// Todo lo que hay que dejar como estaba al salir.
#[derive(bevy::ecs::system::SystemParam)]
struct Leaving<'w, 's> {
    mode: ResMut<'w, CameraMode>,
    show: ResMut<'w, Show>,
    player: Query<'w, 's, &'static mut Transform, (With<PlayerCharacter>, Without<MainCamera>)>,
    visual: Query<'w, 's, (&'static mut PlayerVisualRoot, Option<&'static mut RocketboxAvatar>)>,
    cam: Query<'w, 's, &'static mut MainCamera>,
}

impl Leaving<'_, '_> {
    fn stop(&mut self, commands: &mut Commands, game: &mut Minigame) {
        if let Phase::Play(p) = &game.phase
            && let Some(e) = p.sound
        {
            commands.entity(e).insert(Fading(1.0));
        }
        game.go(Phase::Off);
        if *self.mode == CameraMode::Minigame {
            *self.mode = CameraMode::ThirdPerson;
        }
        // Los dos empiezan otro asalto.
        (self.show.guest, self.show.on) = (None, false);
        for (_, avatar) in &mut self.visual {
            if let Some(mut avatar) = avatar {
                avatar.dance = None;
            }
        }
        if let Ok(mut c) = self.cam.single_mut() {
            (c.yaw, c.pitch) = (open().x.atan2(open().z), -0.12);
        }
    }

    /// Por las buenas: vuelve a donde estaba, mirando al corro.
    fn leave(&mut self, commands: &mut Commands, game: &mut Minigame) {
        self.stop(commands, game);
        if let Ok(mut t) = self.player.single_mut() {
            t.translation = game.back.with_y(t.translation.y);
        }
        for (mut looks, _) in &mut self.visual {
            looks.face(center() - game.back);
        }
    }
}

/// Un golpe, la policía, un susto o una partida cargada acaban con el baile.
#[allow(clippy::too_many_arguments)]
fn interrupted(
    mut commands: Commands,
    mut game: ResMut<Minigame>,
    (health, alert, driving): (Option<Res<PlayerHealth>>, Option<Res<Alert>>, Res<Driving>),
    mut loads: MessageReader<crate::savegame::LoadGameRequest>,
    mut notice: MessageWriter<Notice>,
    mut out: Leaving,
) {
    let loaded = loads.read().last().is_some();
    if !game.is_on() {
        return;
    }
    // Una partida cargada o un empujón lo dejan en otro sitio.
    let moved = out.player.single().is_ok_and(|t| (t.translation - stage_spot()).with_y(0.0).length() > 1.5);
    let hurt = health.is_some_and(|h| h.hp + h.armor < game.hp - 0.5);
    let why = if loaded || moved || driving.0.is_some() || *out.mode != CameraMode::Minigame {
        ""
    } else if hurt {
        "Se acabó el baile: te han dado"
    } else if alert.is_some_and(|a| a.0.level > 0) {
        "Se acabó el baile: viene la policía"
    } else if !out.show.on {
        "Se acabó el baile: se han asustado"
    } else {
        return;
    };
    out.stop(&mut commands, &mut game);
    if !why.is_empty() {
        notice.write(Notice(why.into()));
    }
}

/// Trozo del aura de quien juega: del suelo, por detrás o por delante.
#[derive(Component, Clone, Copy, PartialEq)]
enum Halo {
    Ground,
    Back,
    Front,
}

/// Baile y aura de los tres.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn dress(
    time: Res<Time>,
    mut commands: Commands,
    game: Res<Minigame>,
    mut show: ResMut<Show>,
    amb: Option<Res<city_render::weather::Ambience>>,
    mut avatar: Query<&mut RocketboxAvatar, With<PlayerVisualRoot>>,
    cam: Query<&Transform, (With<MainCamera>, Without<Halo>)>,
    (meshes, materials): (Option<ResMut<Assets<Mesh>>>, Option<ResMut<Assets<AuraMaterial>>>),
    mut halos: Query<(Entity, &Halo, &mut Transform, &MeshMaterial3d<AuraMaterial>)>,
    mut power: Local<f32>,
) {
    if !game.is_on() {
        *power = 0.0;
        halos.iter().for_each(|(e, ..)| commands.entity(e).despawn());
        return;
    }
    let song = &game.songs[game.song];
    let rival = game.level().rival;
    // Los clips están hechos a 120 golpes por minuto.
    let pace = 0.5 / song.beat_s();
    let (clock, win, mine, want) = match &game.phase {
        Phase::Play(p) => {
            let tripped = p.said.0 == Some(Verdict::Miss) && p.said.1 < 0.5;
            let turn = (p.clock.max(0.0) / (p.beat_s * 16.0)) as usize;
            let mine = match p.round.streak {
                _ if p.clock < 0.0 => Dance::Carga,
                _ if tripped => Dance::Espera,
                0..10 => [Dance::Olas, Dance::Remo][turn % 2],
                _ => Dance::SixSeven,
            };
            let hit = p.flash.iter().copied().fold(0.0, f32::max);
            (p.clock, None, mine, if tripped { 0.05 } else { 0.25 + 0.3 * p.round.times() as f32 + 0.25 * hit })
        }
        Phase::Result(end) => (game.since_s, Some(end.won), if end.won { Dance::Gana } else { Dance::Pierde }, if end.won { 1.5 } else { 0.0 }),
        _ => (game.since_s, None, Dance::Espera, 0.3),
    };
    let (dances, glow) = if matches!(game.phase, Phase::Choose) { ([Dance::Espera; 2], [0.3; 2]) } else { dances(rival, clock, song.beat_s(), win) };
    let at = stage_spot();
    let pops = show.guest.take().map_or(Vec::new(), |g| g.pops);
    show.guest = Some(Guest { clock: clock * pace, dances, power: glow, pops, at: at + Vec3::Y * (TALL_M + 0.3) + open() * 0.2 });
    if let Ok(mut avatar) = avatar.single_mut() {
        avatar.dance = Some((mine, clock * pace));
    }
    let dt = time.delta_secs();
    *power += (want - *power) * (1.0 - (-dt * 8.0).exp());
    let (Some(mut meshes), Some(mut materials), Ok(cam)) = (meshes, materials, cam.single()) else { return };
    if halos.is_empty() {
        for part in [Halo::Ground, Halo::Back, Halo::Front] {
            let mesh = if part == Halo::Ground { Mesh::from(Plane3d::default().mesh().size(3.4, 3.4)) } else { Mesh::from(Rectangle::new(TALL_M * 1.45, TALL_M * 1.75)) };
            commands.spawn((
                Name::new("minijuego: aura"),
                part,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(AuraMaterial { color: highway::VIOLET.to_linear().with_alpha(0.0), params: Vec4::new(f32::from(part == Halo::Ground), 0.0, 2.0 + 0.37 * f32::from(part == Halo::Front), 0.0) })),
                NotShadowCaster,
                Transform::from_translation(at + Vec3::Y * if part == Halo::Ground { 0.025 } else { TALL_M * 0.86 }),
            ));
        }
    }
    let to = (cam.translation - at).with_y(0.0).normalize_or(open());
    for (_, part, mut t, material) in &mut halos {
        if *part != Halo::Ground {
            t.translation = (at + to * if *part == Halo::Back { -0.32 } else { 0.42 }).with_y(at.y + TALL_M * 0.86);
            t.rotation = Quat::from_rotation_y(to.x.atan2(to.z));
        }
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.color.alpha = *power * if *part == Halo::Front { 0.13 } else { 0.95 };
            m.params.w = amb.as_ref().map_or(0.0, |a| a.night);
        }
    }
}

/// Cámara de frente a los tres, con ellos en la mitad de arriba y un vaivén muy suave.
fn frame(mode: Res<CameraMode>, game: Res<Minigame>, time: Res<Time>, mut cam: Query<&mut Transform, With<MainCamera>>) {
    let Ok(mut cam) = cam.single_mut() else { return };
    if *mode != CameraMode::Minigame || !game.is_on() {
        return;
    }
    let side = open().cross(Vec3::Y) * 0.35 * (time.elapsed_secs() * 0.25).sin();
    let eye = center() + open() * 5.9 + Vec3::Y * 1.75 + side;
    *cam = Transform::from_translation(eye).looking_at(center() + Vec3::Y * 0.62, Vec3::Y);
}

/// Pausa, volumen y final de la música. Corre siempre: en la pausa también tiene que callar.
fn follow_volume(mut commands: Commands, real: Res<Time<Real>>, paused: Option<Res<Paused>>, bank: Option<Res<SoundBank>>, mut sinks: Query<(Entity, Option<&mut AudioSink>, Option<&mut Fading>), With<AudioPlayer<Track>>>) {
    let stop = is_paused(&paused);
    for (e, sink, fading) in &mut sinks {
        let mut level = 1.0;
        if let Some(mut fading) = fading {
            fading.0 -= real.delta_secs() / 0.9;
            level = fading.0;
            if level <= 0.0 {
                commands.entity(e).despawn();
                continue;
            }
        }
        let Some(mut sink) = sink else { continue };
        if sink.is_paused() != stop {
            if stop { sink.pause() } else { sink.play() }
        }
        sink.set_volume(Volume::Linear(VOLUME * level * bank.as_ref().map_or(0.0, |b| b.gain())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rocketbox::RocketboxPed;
    use bevy::input::keyboard::{Key, NativeKey};

    /// El corro con los dos en su sitio y quien juega al lado, a 100 fotogramas por segundo.
    fn plaza() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::aura::AuraPlugin, MinigamesPlugin))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(10)))
            .init_resource::<CameraMode>()
            .init_resource::<Driving>()
            .init_resource::<PlayerHealth>()
            .init_resource::<Wallet>()
            .init_resource::<Alert>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<Key>>()
            .add_message::<KeyboardInput>()
            .add_message::<KeyboardFocusLost>()
            .add_message::<Notice>()
            .add_message::<crate::savegame::LoadGameRequest>()
            .add_systems(PreUpdate, bevy::input::keyboard::keyboard_input_system.in_set(bevy::input::InputSystems));
        for who in Fighter::BOTH {
            app.world_mut().spawn((who, RocketboxPed::standing(), RocketboxAvatar::new(0, 0, 0.0, 0.0), Transform::from_translation(who.place())));
        }
        let me = app.world_mut().spawn((PlayerCharacter, Transform::from_translation(center() + open() * 4.0))).id();
        app.world_mut().spawn((PlayerVisualRoot::default(), RocketboxAvatar::new(0, 0, 0.0, 0.0)));
        app.world_mut().spawn((MainCamera { yaw: 0.0, pitch: 0.0 }, Transform::default()));
        (0..5).for_each(|_| app.update());
        (app, me)
    }

    fn key(app: &mut App, key_code: KeyCode, down: bool) {
        let state = if down { ButtonState::Pressed } else { ButtonState::Released };
        app.world_mut().write_message(KeyboardInput { key_code, logical_key: Key::Unidentified(NativeKey::Unidentified), state, text: None, repeat: false, window: Entity::PLACEHOLDER });
        app.update();
    }
    fn tap(app: &mut App, k: KeyCode) {
        key(app, k, true);
        key(app, k, false);
    }
    fn wait(app: &mut App, s: f32) {
        (0..(s * 100.0) as usize).for_each(|_| app.update());
    }
    fn game(app: &App) -> &Minigame {
        app.world().resource::<Minigame>()
    }
    /// Entra y empieza el primer nivel; espera a que la canción arranque.
    fn begin(app: &mut App) {
        tap(app, KeyCode::KeyE);
        assert!(matches!(game(app).phase, Phase::Choose));
        wait(app, 0.3);
        tap(app, KeyCode::KeyE);
        for _ in 0..2000 {
            app.update();
            if matches!(&game(app).phase, Phase::Play(p) if p.clock > -3.5) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("la canción no arranca");
    }

    #[test]
    fn a_whole_song_is_played_and_paid() {
        let (mut app, me) = plaza();
        let from = app.world().get::<Transform>(me).unwrap().translation;
        let money = app.world().resource::<Wallet>().0;
        begin(&mut app);
        assert_eq!(*app.world().resource::<CameraMode>(), CameraMode::Minigame);
        assert!(app.world().get::<Transform>(me).unwrap().translation.distance(stage_spot()) < 0.6);
        let keys = [KeyCode::ArrowLeft, KeyCode::KeyS, KeyCode::KeyD, KeyCode::KeyF];
        let mut heard = false;
        while let Phase::Play(p) = &game(&app).phase {
            let (t, held) = (p.clock, app.world().resource::<Pad>().held);
            let wants: Vec<bool> = (0..4).map(|lane| p.round.notes.iter().any(|n| n.lane == lane && match n.state {
                rules::State::Waiting => (n.at - 0.02..n.at + 0.1).contains(&t),
                rules::State::Holding => true,
                _ => false,
            })).collect();
            for lane in (0..4).filter(|l| wants[*l] != held[*l]) {
                key(&mut app, keys[lane], wants[lane]);
            }
            app.update();
            let input = app.world().resource::<ButtonInput<KeyCode>>();
            heard |= keys.iter().any(|k| input.pressed(*k) || input.just_pressed(*k));
        }
        assert!(!heard, "las teclas del minijuego llegan al resto del juego");
        let Phase::Result(end) = game(&app).phase else { panic!("no hay resultado") };
        assert!(end.won && end.record && end.hits as usize == end.notes, "{end:?}");
        assert_eq!(app.world().resource::<Wallet>().0, money + end.prize);
        assert_eq!(app.world().resource::<BestAura>().0.values().copied().collect::<Vec<_>>(), [end.mine]);
        // Otra vez, y se deja a medias: no cobra y vuelve a su sitio.
        wait(&mut app, 1.0);
        tap(&mut app, KeyCode::KeyE);
        assert!(matches!(game(&app).phase, Phase::Play(_)));
        tap(&mut app, KeyCode::Escape);
        assert!(!game(&app).is_on());
        assert!(app.world().get::<Transform>(me).unwrap().translation.distance(from) < 0.01);
        assert_eq!(*app.world().resource::<CameraMode>(), CameraMode::ThirdPerson);
        assert_eq!(app.world().resource::<Wallet>().0, money + end.prize);
        assert!(!app.world().resource::<ButtonInput<KeyCode>>().pressed(KeyCode::Escape), "el Esc no abre además la pausa");
        wait(&mut app, 0.1);
        let show = app.world().resource::<Show>();
        assert!(show.on && show.guest.is_none());
    }

    #[test]
    fn trouble_ends_the_dance() {
        let troubles: [fn(&mut World); 4] = [
            |w| w.resource_mut::<PlayerHealth>().hp -= 10.0,
            |w| w.resource_mut::<Alert>().0.level = 1,
            |w| w.query::<&mut RocketboxPed>().iter_mut(w).for_each(|mut p| p.flee = Vec3::X),
            |w| w.query_filtered::<&mut Transform, With<PlayerCharacter>>().single_mut(w).unwrap().translation.x += 30.0,
        ];
        for (i, trouble) in troubles.into_iter().enumerate() {
            let (mut app, _) = plaza();
            begin(&mut app);
            trouble(app.world_mut());
            wait(&mut app, 0.1);
            assert!(!game(&app).is_on(), "caso {i}");
            assert_eq!(*app.world().resource::<CameraMode>(), CameraMode::ThirdPerson);
            assert!(app.world().resource::<Show>().guest.is_none());
        }
    }

    #[test]
    fn it_is_only_offered_on_foot_nearby_and_in_peace() {
        let offered = |change: fn(&mut World, Entity)| {
            let (mut app, me) = plaza();
            assert!(app.world().resource::<Counter>().takes_e(), "de cerca se ofrece");
            change(app.world_mut(), me);
            wait(&mut app, 0.05);
            let said = app.world().resource::<Counter>().game;
            tap(&mut app, KeyCode::KeyE);
            assert_eq!(game(&app).is_on(), said);
            said
        };
        assert!(offered(|_, _| {}));
        assert!(!offered(|w, me| w.get_mut::<Transform>(me).unwrap().translation += open() * 9.0));
        assert!(!offered(|w, _| w.resource_mut::<Alert>().0.level = 2));
        assert!(!offered(|w, me| w.resource_mut::<Driving>().0 = Some(me)));
    }

    #[test]
    fn the_notes_follow_the_music_without_shaking() {
        // Un tirón se recupera en unos fotogramas y un temblor pequeño casi no se nota.
        let settle = |mut off: f32, frames: usize| {
            (0..frames).for_each(|_| off -= catch_up(off, 1.0 / 60.0));
            off
        };
        assert!(settle(0.25, 6) < 0.03 && settle(-0.25, 6) > -0.03);
        assert!(catch_up(0.01, 1.0 / 60.0) < 0.0012);
        assert!([0.0, 0.02, 0.3, -0.3].iter().all(|off| catch_up(*off, 0.1).abs() <= off.abs()), "nunca se pasa");
    }
}
