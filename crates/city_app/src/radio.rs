//! Radio del coche: al subir está apagada; Q la enciende y cambia de emisora,
//! X pasa de canción y al bajar se apaga. Las emisoras «emiten» según la hora del
//! ordenador, se escuchen o no: al sintonizar, la canción ya va por la mitad.
//!
//! Emisoras: `assets/radio/emisoras.json` (`tools/radio/importa.py`, música CC0)
//! y «Mi música», con lo que haya en `assets/radio/mia/` (mp3, ogg, flac, wav o
//! m4a; no va a git). Las canciones se leen del disco en un hilo aparte: ni
//! saltar a media canción da un tirón, ni un archivo estropeado cierra el juego.
//!
//! `OC_RADIO=<id de emisora>|no` elige la primera emisora.

use crate::driving::VehicleDamage;
use crate::parcel::AssetsRoot;
use crate::player::Driving;
use crate::sound::SoundBank;
use bevy::audio::{AddAudioSource, AudioSink, AudioSinkPlayback, Decodable, Volume};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use city_physics::vehicle::VehicleSpec;
use rodio::source::UniformSourceIterator;
use rodio::{ChannelCount, Decoder, SampleRate, Source};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::Duration;

const RATE: u32 = 44_100;
/// Muestras por bloque (siempre pares: izquierda y derecha) y bloques en espera.
const BLOCK: usize = 4096;
const QUEUE: usize = 16;
/// Volumen de la música frente al motor y los golpes.
const LEVEL: f32 = 0.8;
/// Tiempo que se ve la emisora al cambiar o al empezar otra canción (s).
const SHOWN_S: f32 = 4.5;
/// Por debajo de esta salud el coche está muerto, y la radio también.
const DEAD: f32 = 0.05;
const MINE: &str = "mia";
const COLORS: [Color; 5] = [
    Color::srgb(0.98, 0.42, 0.86),
    Color::srgb(1.0, 0.42, 0.30),
    Color::srgb(0.45, 0.86, 0.72),
    Color::srgb(1.0, 0.80, 0.30),
    Color::srgb(0.50, 0.74, 1.0),
];

#[derive(Debug, Clone, PartialEq)]
struct Song {
    path: PathBuf,
    title: String,
    artist: String,
    /// Duración; en la música propia no se sabe.
    secs: f32,
}

#[derive(Debug, Clone)]
struct Station {
    id: String,
    name: String,
    songs: Arc<[Song]>,
    /// Adelanto sobre la hora, de las canciones que se han pasado (s).
    ahead: f64,
}

/// Lo que suena ahora mismo, contado desde el hilo de audio.
#[derive(Default)]
struct OnAir {
    song: AtomicUsize,
    frames: AtomicU64,
}

#[derive(Resource, Default)]
pub struct Radio {
    stations: Vec<Station>,
    /// Emisora puesta; `None`, apagada.
    tuned: Option<usize>,
    /// Coche en el que está sonando.
    car: Option<Entity>,
    on_air: Arc<OnAir>,
    /// Por dónde iba «Mi música».
    mine_at: (usize, f32),
    shown_s: f32,
    last_song: usize,
}

/// Lo que se pide sin las teclas Q y X. Se quita al atenderlo; a pie no hace nada.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub enum RadioRequest {
    Off,
    /// La de ese identificador. Si ya está puesta, sigue como iba.
    Station(String),
    /// La canción siguiente.
    Skip,
}

/// Lo que se oye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playing<'a> {
    /// Identificador y nombre de la emisora.
    pub station: (&'a str, &'a str),
    pub title: &'a str,
    pub artist: &'a str,
}

impl Radio {
    /// Identificador y nombre de cada emisora, en el orden del dial.
    pub fn stations(&self) -> impl Iterator<Item = (&str, &str)> {
        self.stations.iter().map(|s| (s.id.as_str(), s.name.as_str()))
    }
    /// Coche en el que está, encendida o apagada. En uno destrozado no hay radio.
    pub fn car(&self) -> Option<Entity> {
        self.car
    }
    /// Nada si está apagada o se va a pie.
    pub fn playing(&self) -> Option<Playing<'_>> {
        let s = &self.stations[self.car.and(self.tuned)?];
        let song = s.songs.get(self.on_air.song.load(Ordering::Relaxed))?;
        Some(Playing { station: (&s.id, &s.name), title: &song.title, artist: &song.artist })
    }
    fn next(&mut self) {
        self.tuned = match self.tuned {
            None if !self.stations.is_empty() => Some(0),
            Some(i) if i + 1 < self.stations.len() => Some(i + 1),
            _ => None,
        };
    }
    fn find(&self, id: &str) -> Option<usize> {
        self.stations.iter().position(|s| s.id == id)
    }
}

/// Canción y segundo por los que va una emisora a los `t` segundos.
fn schedule(songs: &[Song], t: f64) -> (usize, f32) {
    let total: f64 = songs.iter().map(|s| s.secs as f64).sum();
    if total <= 0.0 {
        return (0, 0.0);
    }
    let mut left = t.rem_euclid(total);
    for (i, s) in songs.iter().enumerate() {
        if left < s.secs as f64 {
            return (i, left as f32);
        }
        left -= s.secs as f64;
    }
    (0, 0.0)
}

/// Adelanto con el que, a la hora `clock`, empieza la canción `song`. Con una
/// centésima de margen, para que un redondeo no deje el final de la anterior.
fn ahead_for(songs: &[Song], song: usize, clock: f64) -> f64 {
    songs[..song].iter().map(|s| s.secs as f64).sum::<f64>() - clock + 0.01
}

fn clock_s() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

// ---------------------------------------------------------------------------
// Emisoras en disco.
// ---------------------------------------------------------------------------

fn read_stations(root: &Path) -> Vec<Station> {
    let parse = || -> Option<Vec<Station>> {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.join("emisoras.json")).ok()?).ok()?;
        let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
        let stations = v.as_array()?.iter().map(|s| Station {
            id: text(&s["id"]),
            name: text(&s["name"]),
            ahead: 0.0,
            songs: s["songs"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| Song { path: root.join(text(&c["file"])), title: text(&c["title"]), artist: text(&c["artist"]), secs: c["secs"].as_f64().unwrap_or(0.0) as f32 })
                .filter(|c| c.path.is_file())
                .collect(),
        });
        Some(stations.filter(|s| !s.songs.is_empty()).collect())
    };
    let mut stations = parse().unwrap_or_default();
    let mut mine = Vec::new();
    own_songs(&root.join(MINE), 3, &mut mine);
    if !mine.is_empty() {
        mine.sort_by(|a, b| a.path.cmp(&b.path));
        stations.push(Station { id: MINE.into(), name: "Mi música".into(), songs: mine.into(), ahead: 0.0 });
    }
    stations
}

/// Canciones de una carpeta y sus subcarpetas. «Artista - Título.mp3».
fn own_songs(dir: &Path, depth: u32, out: &mut Vec<Song>) {
    for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        if path.is_dir() {
            if depth > 0 {
                own_songs(&path, depth - 1, out);
            }
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
        if !["mp3", "ogg", "flac", "wav", "m4a"].contains(&ext.as_str()) {
            continue;
        }
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let (artist, title) = stem.split_once(" - ").map_or(("", stem.as_str()), |(a, t)| (a.trim(), t.trim()));
        out.push(Song { title: title.into(), artist: artist.into(), path: path.clone(), secs: 0.0 });
    }
}

// ---------------------------------------------------------------------------
// Emisión: un hilo lee las canciones, una tras otra, y el audio las consume.
// ---------------------------------------------------------------------------

struct Block {
    song: usize,
    /// Fotograma de la canción en que empieza.
    frame: u64,
    samples: Vec<f32>,
}

#[derive(Asset, TypePath)]
struct Broadcast {
    songs: Arc<[Song]>,
    from: (usize, f32),
    on_air: Arc<OnAir>,
}

struct Receiving {
    rx: Receiver<Block>,
    samples: Vec<f32>,
    at: usize,
    on_air: Arc<OnAir>,
}

impl Iterator for Receiving {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.at >= self.samples.len() {
            self.at = 0;
            // El hilo de audio no espera nunca: si no ha llegado, silencio (un
            // número par de muestras, para no cruzar los altavoces).
            match self.rx.try_recv() {
                Ok(b) => {
                    self.on_air.song.store(b.song, Ordering::Relaxed);
                    self.on_air.frames.store(b.frame, Ordering::Relaxed);
                    self.samples = b.samples;
                }
                Err(_) => self.samples = vec![0.0; 256],
            }
        }
        self.at += 1;
        Some(self.samples[self.at - 1])
    }
}

impl Source for Receiving {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).expect("estéreo")
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).expect("44,1 kHz")
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for Broadcast {
    type Decoder = Receiving;
    fn decoder(&self) -> Receiving {
        let (tx, rx) = sync_channel(QUEUE);
        let (songs, from) = (self.songs.clone(), self.from);
        let thread = std::thread::Builder::new().name("radio".into()).spawn(move || broadcast(&songs, from, &tx));
        if let Err(e) = thread {
            warn!("radio: no arranca: {e}");
        }
        Receiving { rx, samples: Vec::new(), at: 0, on_air: self.on_air.clone() }
    }
}

/// Abre una canción por el segundo `at`, en estéreo de 44,1 kHz.
fn open(path: &Path, at: f32) -> Result<impl Iterator<Item = f32>, Box<dyn std::error::Error>> {
    let mut song = Decoder::try_from(File::open(path)?)?;
    if at > 0.0 && song.try_seek(Duration::from_secs_f32(at)).is_err() {
        // El Ogg no sabe saltar: se lee hasta ahí.
        let skip = (at * song.sample_rate().get() as f32) as usize * song.channels().get() as usize;
        song.by_ref().take(skip).for_each(drop);
    }
    Ok(UniformSourceIterator::new(song, ChannelCount::new(2).expect("estéreo"), SampleRate::new(RATE).expect("44,1 kHz")))
}

/// Emite sin parar hasta que nadie escucha o no queda ninguna canción legible.
fn broadcast(songs: &[Song], (mut song, mut at): (usize, f32), tx: &SyncSender<Block>) {
    let mut silent = 0;
    while silent < songs.len() {
        silent += 1;
        match open(&songs[song].path, at) {
            Ok(mut source) => {
                let mut frame = (at * RATE as f32) as u64;
                loop {
                    let mut samples: Vec<f32> = source.by_ref().take(BLOCK).collect();
                    samples.truncate(samples.len() & !1);
                    if samples.is_empty() {
                        break;
                    }
                    silent = 0;
                    let n = samples.len() as u64 / 2;
                    if tx.send(Block { song, frame, samples }).is_err() {
                        return;
                    }
                    frame += n;
                }
            }
            Err(e) => warn!("radio: no se puede leer {}: {e}", songs[song].path.display()),
        }
        song = (song + 1) % songs.len();
        at = 0.0;
    }
}

// ---------------------------------------------------------------------------
// Juego.
// ---------------------------------------------------------------------------

pub struct RadioPlugin;

impl Plugin for RadioPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Broadcast>()
            .init_resource::<Radio>()
            .add_systems(Startup, (load, spawn_panel).chain())
            .add_systems(Update, (tune, mix, show_panel).chain());
    }
}

fn load(root: Option<Res<AssetsRoot>>, mut radio: ResMut<Radio>) {
    let root = root.map_or_else(|| PathBuf::from("assets"), |r| r.0.clone());
    radio.stations = read_stations(&root.join("radio"));
    if let Ok(id) = std::env::var("OC_RADIO") {
        radio.tuned = radio.find(&id);
    }
}

/// Altavoces del coche.
#[derive(Component)]
struct Speaker {
    /// Entra poco a poco, bajo el ruido de sintonizar.
    fade: f32,
}

#[allow(clippy::too_many_arguments)]
fn tune(
    mut commands: Commands,
    keys: Option<Res<ButtonInput<KeyCode>>>,
    paused: Option<Res<crate::hud::Paused>>,
    driving: Res<Driving>,
    bank: Option<Res<SoundBank>>,
    cars: Query<(&VehicleSpec, Option<&VehicleDamage>)>,
    speakers: Query<Entity, With<Speaker>>,
    mut waves: ResMut<Assets<Broadcast>>,
    mut radio: ResMut<Radio>,
    asked: Option<Res<RadioRequest>>,
) {
    if crate::hud::is_paused(&paused) || radio.stations.is_empty() {
        return;
    }
    if asked.is_some() {
        commands.remove_resource::<RadioRequest>();
    }
    let car = driving.0.and_then(|e| Some((e, cars.get(e).ok()?))).filter(|(_, (_, dmg))| dmg.is_none_or(|d| d.health > DEAD));
    let now = car.map(|c| c.0);
    let entered = now != radio.car;
    let key = |k| now.is_some() && keys.as_ref().is_some_and(|keys| keys.just_pressed(k));
    let pressed = key(KeyCode::KeyQ);
    let asked = asked.as_deref().filter(|_| now.is_some());
    let skipped = (key(KeyCode::KeyX) || asked == Some(&RadioRequest::Skip)) && !entered && !pressed && radio.tuned.is_some();
    let chosen = match asked {
        Some(RadioRequest::Off) => Some(None),
        Some(RadioRequest::Station(id)) => radio.find(id).map(Some),
        _ => None,
    };
    let chosen = chosen.filter(|to| *to != radio.tuned);
    if !entered && !pressed && !skipped && chosen.is_none() {
        return;
    }
    // Se apunta por dónde iba la música propia antes de callarla.
    if radio.car.is_some() && radio.tuned.is_some_and(|i| radio.stations[i].id == MINE) {
        radio.mine_at = (radio.on_air.song.load(Ordering::Relaxed), radio.on_air.frames.load(Ordering::Relaxed) as f32 / RATE as f32);
    }
    for e in &speakers {
        commands.entity(e).despawn();
    }
    radio.car = now;
    let Some((_, _)) = car else {
        radio.shown_s = 0.0;
        return;
    };
    if pressed {
        radio.next();
    }
    if let Some(to) = chosen {
        radio.tuned = to;
    }
    if let Some(i) = radio.tuned.filter(|_| skipped) {
        // La emisora entera se adelanta: al volver a ella sigue desde aquí.
        let song = (radio.on_air.song.load(Ordering::Relaxed) + 1) % radio.stations[i].songs.len();
        radio.mine_at = if radio.stations[i].id == MINE { (song, 0.0) } else { radio.mine_at };
        radio.stations[i].ahead = ahead_for(&radio.stations[i].songs, song, clock_s());
    }
    radio.shown_s = SHOWN_S;
    let Some(i) = radio.tuned else { return };
    if let Some(bank) = &bank {
        bank.play_tuning(&mut commands);
    }
    let station = radio.stations[i].clone();
    let from = if station.id == MINE { radio.mine_at } else { schedule(&station.songs, clock_s() + station.ahead) };
    let on_air = Arc::new(OnAir { song: AtomicUsize::new(from.0), frames: AtomicU64::new((from.1 * RATE as f32) as u64) });
    radio.on_air = on_air.clone();
    radio.last_song = from.0;
    if bank.is_some_and(|b| b.is_enabled()) {
        commands.spawn((
            Name::new("sonido: radio"),
            Speaker { fade: 0.0 },
            AudioPlayer(waves.add(Broadcast { songs: station.songs, from, on_air })),
            PlaybackSettings::ONCE.with_volume(Volume::Linear(0.0)),
        ));
    }
}

/// Volumen general, pausa y cámara lenta.
fn mix(
    time: Res<Time<Real>>,
    paused: Option<Res<crate::hud::Paused>>,
    slow: Option<Res<crate::boost::SlowMotion>>,
    bank: Option<Res<SoundBank>>,
    mut speakers: Query<(&mut Speaker, &mut AudioSink)>,
) {
    for (mut s, mut sink) in &mut speakers {
        if crate::hud::is_paused(&paused) {
            sink.pause();
            continue;
        }
        sink.play();
        s.fade = (s.fade + time.delta_secs() / 0.6).min(1.0);
        sink.set_volume(Volume::Linear(LEVEL * s.fade * s.fade * bank.as_ref().map_or(0.0, |b| b.gain())));
        sink.set_speed(slow.as_ref().map_or(1.0, |s| 0.6 + 0.4 * s.rate));
    }
}

#[derive(Component)]
struct Panel;
/// Nombre de una emisora en el panel; `None`, «apagada».
#[derive(Component)]
struct StationLabel(Option<usize>);
#[derive(Component)]
struct SongLabel;

fn label(text: &str, size: f32) -> impl Bundle {
    (Text::new(text), TextFont { font_size: bevy::text::FontSize::Px(size), ..default() }, TextColor(Color::WHITE))
}

fn spawn_panel(mut commands: Commands, radio: Res<Radio>) {
    if std::env::var_os("OC_HIDE_HUD").is_some() || radio.stations.is_empty() {
        return;
    }
    let root = Node {
        position_type: PositionType::Absolute,
        top: Val::Px(20.0),
        left: Val::Px(0.0),
        right: Val::Px(0.0),
        justify_content: JustifyContent::Center,
        ..default()
    };
    let card = Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(6.0),
        padding: UiRect::axes(Val::Px(18.0), Val::Px(11.0)),
        border_radius: BorderRadius::all(Val::Px(8.0)),
        ..default()
    };
    commands.spawn((Panel, root, ZIndex(21), Visibility::Hidden)).with_children(|p| {
        p.spawn((card, BackgroundColor(Color::srgba(0.04, 0.06, 0.09, 0.78)))).with_children(|p| {
            p.spawn(Node { column_gap: Val::Px(20.0), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                for (i, s) in radio.stations.iter().enumerate() {
                    row.spawn((StationLabel(Some(i)), label(&s.name, 17.0)));
                }
                row.spawn((StationLabel(None), label("Apagada", 17.0)));
            });
            p.spawn((SongLabel, label("", 14.0)));
        });
    });
}

fn show_panel(
    time: Res<Time<Real>>,
    paused: Option<Res<crate::hud::Paused>>,
    mut radio: ResMut<Radio>,
    mut panel: Query<&mut Visibility, With<Panel>>,
    mut names: Query<(&StationLabel, &mut TextColor)>,
    mut song: Query<&mut Text, With<SongLabel>>,
) {
    let now = radio.on_air.song.load(Ordering::Relaxed);
    if radio.car.is_some() && radio.tuned.is_some() && now != radio.last_song {
        radio.last_song = now;
        radio.shown_s = SHOWN_S;
    }
    let show = radio.shown_s > 0.0 && radio.car.is_some() && !crate::hud::is_paused(&paused);
    if show {
        radio.shown_s -= time.delta_secs();
    }
    let Ok(mut vis) = panel.single_mut() else { return };
    vis.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
    if !show {
        return;
    }
    for (l, mut c) in &mut names {
        let on = l.0 == radio.tuned;
        c.set_if_neq(TextColor(match l.0 {
            Some(i) if on => COLORS[i % COLORS.len()],
            _ if on => Color::WHITE,
            _ => Color::srgba(1.0, 1.0, 1.0, 0.38),
        }));
    }
    let line = radio.tuned.and_then(|i| radio.stations[i].songs.get(now)).map_or("Q: encender la radio".to_string(), |s| {
        if s.artist.is_empty() { s.title.clone() } else { format!("{} - {}", s.title, s.artist) }
    });
    if let Ok(mut t) = song.single_mut() {
        t.set_if_neq(Text(line));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(path: &Path, secs: f32) -> Song {
        Song { path: path.into(), title: "t".into(), artist: "a".into(), secs }
    }

    /// WAV mono de 22 kHz con un tono: otra frecuencia y otros canales que los de la radio.
    fn tone(dir: &Path, name: &str, secs: f32) -> PathBuf {
        let n = (secs * 22_050.0) as u32;
        let mut b = Vec::new();
        b.extend(b"RIFF");
        b.extend((36 + n * 2).to_le_bytes());
        b.extend(b"WAVEfmt ");
        b.extend(16u32.to_le_bytes());
        for v in [1u16, 1] {
            b.extend(v.to_le_bytes());
        }
        for v in [22_050u32, 44_100] {
            b.extend(v.to_le_bytes());
        }
        for v in [2u16, 16] {
            b.extend(v.to_le_bytes());
        }
        b.extend(b"data");
        b.extend((n * 2).to_le_bytes());
        for i in 0..n {
            b.extend((((i as f32 * 0.1).sin() * 12_000.0) as i16).to_le_bytes());
        }
        let p = dir.join(name);
        std::fs::write(&p, b).unwrap();
        p
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("oc-radio-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn stations_keep_broadcasting_while_nobody_listens() {
        let p = Path::new("x");
        let songs = [song(p, 100.0), song(p, 50.0)];
        assert_eq!(schedule(&songs, 30.0), (0, 30.0));
        assert_eq!(schedule(&songs, 120.0), (1, 20.0));
        assert_eq!(schedule(&songs, 150.0 * 7.0 + 99.0), (0, 99.0));
        assert_eq!(schedule(&[], 5.0), (0, 0.0));
    }

    #[test]
    fn skipping_never_lands_on_the_end_of_the_previous_song() {
        let songs = [song(Path::new("x"), 203.08), song(Path::new("y"), 191.79), song(Path::new("z"), 153.69)];
        for i in 0..3_000 {
            let clock = 1.79e9 + i as f64 * 0.377;
            let (now, at) = schedule(&songs, clock + ahead_for(&songs, i % 3, clock));
            assert!(now == i % 3 && at < 0.02, "{i}: {now} {at}");
        }
    }

    #[test]
    fn a_broken_song_is_skipped_and_the_next_one_plays() {
        let dir = temp("rota");
        let bad = dir.join("rota.mp3");
        std::fs::write(&bad, b"esto no es una cancion").unwrap();
        let songs = [song(&bad, 0.0), song(&dir.join("no-existe.ogg"), 0.0), song(&tone(&dir, "bien.wav", 1.0), 1.0)];
        let (tx, rx) = sync_channel(QUEUE);
        let t = std::thread::spawn(move || broadcast(&songs, (0, 0.0), &tx));
        let b = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!((b.song, b.frame), (2, 0));
        assert!(b.samples.iter().any(|s| s.abs() > 0.2));
        // Nadie escucha: el hilo acaba solo.
        drop(rx);
        t.join().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_broken_songs_end_the_broadcast() {
        let (tx, rx) = sync_channel(QUEUE);
        broadcast(&[song(Path::new("nada.ogg"), 0.0)], (0, 0.0), &tx);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn tuning_midway_starts_midway_and_songs_follow_each_other() {
        let dir = temp("orden");
        let songs: Arc<[Song]> = [song(&tone(&dir, "a.wav", 2.0), 2.0), song(&tone(&dir, "b.wav", 1.0), 1.0)].into();
        let (tx, rx) = sync_channel(QUEUE);
        let s = songs.clone();
        let t = std::thread::spawn(move || broadcast(&s, (0, 1.5), &tx));
        let mut frames = [0u64; 2];
        let mut order = Vec::new();
        while order.len() < 3 {
            let b = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            if order.last() != Some(&b.song) {
                order.push(b.song);
            }
            if order.len() < 3 {
                frames[b.song] += b.samples.len() as u64 / 2;
            }
        }
        assert_eq!(order, [0, 1, 0]);
        // Medio segundo de la primera y la segunda entera, ya a 44,1 kHz.
        assert!((frames[0] as f32 / RATE as f32 - 0.5).abs() < 0.03, "{frames:?}");
        assert!((frames[1] as f32 / RATE as f32 - 1.0).abs() < 0.03, "{frames:?}");
        drop(rx);
        t.join().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn own_music_becomes_a_station_with_artist_and_title() {
        let dir = temp("mia");
        std::fs::create_dir_all(dir.join("mia/disco")).unwrap();
        for f in ["mia/Grupo - Canción #1.mp3", "mia/disco/suelta.OGG", "mia/LEEME.txt"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let s = read_stations(&dir);
        assert_eq!(s.len(), 1);
        let names: Vec<_> = s[0].songs.iter().map(|c| (c.artist.as_str(), c.title.as_str())).collect();
        assert_eq!(names, [("Grupo", "Canción #1"), ("", "suelta")]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_dial_goes_round_through_off() {
        let st = |id: &str| Station { id: id.into(), name: id.into(), songs: [].into(), ahead: 0.0 };
        let mut r = Radio { stations: vec![st("nit"), st("ferro")], tuned: Some(0), ..default() };
        r.next();
        assert_eq!(r.tuned, Some(1));
        r.next();
        assert_eq!(r.tuned, None);
        r.next();
        assert_eq!(r.tuned, Some(0));
    }

    #[test]
    fn getting_in_changing_station_swapping_cars_and_getting_out() {
        let st = |id: &str| Station { id: id.into(), name: id.into(), songs: [song(Path::new("x"), 60.0), song(Path::new("y"), 60.0)].into(), ahead: 0.0 };
        let mut app = App::new();
        app.init_resource::<Assets<Broadcast>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Driving>()
            .insert_resource(SoundBank::silent())
            .insert_resource(Radio { stations: vec![st("nit"), st("ferro"), st(MINE)], ..default() })
            .add_systems(Update, tune);
        let sport = app.world_mut().spawn(VehicleSpec::SPORT).id();
        let suv = app.world_mut().spawn(VehicleSpec::SUV).id();
        let mut press = |car: Option<Entity>, key: Option<KeyCode>| {
            app.world_mut().resource_mut::<Driving>().0 = car;
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            if let Some(k) = key {
                keys.press(k);
            }
            app.update();
            let speakers = app.world_mut().query::<&Speaker>().iter(app.world()).count();
            let r = app.world().resource::<Radio>();
            (r.tuned.map(|i| r.stations[i].id.clone()), speakers, r.on_air.clone())
        };
        let mut step = |car, q: bool| press(car, q.then_some(KeyCode::KeyQ));
        let state = |s: (Option<String>, usize, Arc<OnAir>)| (s.0.unwrap_or("-".into()), s.1);
        // A pie, Q no hace nada.
        assert_eq!(state(step(None, true)), ("-".into(), 0));
        // Al subir a un coche la radio está apagada: no suena hasta pulsar Q.
        assert_eq!(state(step(Some(sport), false)), ("-".into(), 0));
        assert_eq!(step(None, false).1, 0);
        assert_eq!(state(step(Some(suv), false)), ("-".into(), 0));
        // Q enciende la primera emisora y pasa a la siguiente, sin dejar dos sonando.
        assert_eq!(state(step(Some(suv), true)), ("nit".into(), 1));
        assert_eq!(state(step(Some(suv), true)), ("ferro".into(), 1));
        let mine = step(Some(suv), true);
        mine.2.song.store(1, Ordering::Relaxed);
        mine.2.frames.store(20 * RATE as u64, Ordering::Relaxed);
        assert_eq!(state(mine), (MINE.into(), 1));
        // La elegida se conserva en otro coche y «Mi música» sigue por donde iba.
        assert_eq!(step(None, false).1, 0);
        let again = step(Some(sport), false);
        assert_eq!((again.2.song.load(Ordering::Relaxed), again.2.frames.load(Ordering::Relaxed)), (1, 20 * RATE as u64));
        assert_eq!(state(again), (MINE.into(), 1));
        // Después de la última, apagada.
        assert_eq!(state(step(Some(sport), true)), ("-".into(), 0));
        // X: siguiente canción desde el principio, en la misma emisora, y se
        // conserva al bajar y volver a subir. Con la radio apagada, nada.
        let x = Some(KeyCode::KeyX);
        assert_eq!(state(press(Some(sport), x)), ("-".into(), 0));
        let at = |s: &(Option<String>, usize, Arc<OnAir>)| (s.2.song.load(Ordering::Relaxed), s.2.frames.load(Ordering::Relaxed) / RATE as u64);
        let before = press(Some(sport), Some(KeyCode::KeyQ));
        let other = (at(&before).0 + 1) % 2;
        let after = press(Some(sport), x);
        assert_eq!(at(&after), (other, 0));
        assert_eq!(state(after), ("nit".into(), 1));
        press(None, None);
        assert_eq!(at(&press(Some(suv), None)), (other, 0));
        // También en la música propia.
        press(Some(suv), Some(KeyCode::KeyQ));
        press(Some(suv), Some(KeyCode::KeyQ)).2.song.store(1, Ordering::Relaxed);
        let mine = press(Some(suv), x);
        assert_eq!(at(&mine), (0, 0));
        assert_eq!(state(mine), (MINE.into(), 1));
    }

    /// Lo que pide `crate::mcp`: con las reglas de las teclas Q y X, y sin cortar lo que ya suena.
    #[test]
    fn an_agent_tunes_like_the_keys() {
        use crate::mcp::{commands::{Code, Step}, schema::Args, tools};
        use serde_json::{json, Value};
        let st = |id: &str| Station { id: id.into(), name: id.to_uppercase(), songs: [song(Path::new("x"), 60.0), song(Path::new("y"), 60.0)].into(), ahead: 0.0 };
        let mut app = App::new();
        app.init_resource::<Assets<Broadcast>>()
            .init_resource::<Driving>()
            .insert_resource(SoundBank::silent())
            .insert_resource(Radio { stations: vec![st("nit"), st("ferro")], ..default() })
            .add_systems(Update, tune);
        app.world_mut().spawn((city_physics::character::PlayerCharacter, Transform::default()));
        let sport = app.world_mut().spawn((VehicleSpec::SPORT, Transform::default())).id();
        let broken = app.world_mut().spawn((VehicleSpec::SUV, Transform::default(), VehicleDamage::at(0.0))).id();
        let ask = |app: &mut App, args: Value| -> Result<Value, Code> {
            let tool = tools::find("set_radio").unwrap();
            let args = Args::check(tool.params, args).unwrap();
            let mut poll = match tool.start(app.world_mut(), &args).map_err(|e| e.code)? {
                Step::Done(s) => return Ok(s.data),
                Step::Wait(poll) => poll,
            };
            loop {
                app.update();
                if let Some(end) = poll(app.world_mut()) {
                    return end.map(|s| s.data).map_err(|e| e.code);
                }
            }
        };
        let speakers = |app: &mut App| app.world_mut().query_filtered::<Entity, With<Speaker>>().iter(app.world()).collect::<Vec<_>>();
        assert_eq!(ask(&mut app, json!({ "station": "nit" })), Err(Code::Conflict), "a pie");
        app.insert_resource(Driving(Some(sport)));
        // Recién subido y apagada.
        assert_eq!(ask(&mut app, json!({ "next_song": true })), Err(Code::Conflict));
        let s = ask(&mut app, json!({ "station": "ferro" })).unwrap();
        assert_eq!((&s["on"], &s["station"], &s["song"]["artist"], &s["stations"][0]["name"]), (&json!(true), &json!("ferro"), &json!("a"), &json!("NIT")));
        let first = speakers(&mut app);
        assert_eq!(first.len(), 1);
        ask(&mut app, json!({ "station": "ferro" })).unwrap();
        assert_eq!(speakers(&mut app), first, "la misma no vuelve a empezar");
        let song = |app: &App| app.world().resource::<Radio>().on_air.song.load(Ordering::Relaxed);
        let before = song(&app);
        ask(&mut app, json!({ "next_song": true })).unwrap();
        assert_ne!(song(&app), before);
        assert_eq!(ask(&mut app, json!({ "station": "clásica" })), Err(Code::NotFound));
        for bad in [json!({}), json!({ "station": "nit", "next_song": true })] {
            assert_eq!(ask(&mut app, bad), Err(Code::InvalidParams));
        }
        assert_eq!(ask(&mut app, json!({ "station": "off" })).unwrap()["on"], false);
        assert!(speakers(&mut app).is_empty());
        app.insert_resource(Driving(Some(broken)));
        assert_eq!(ask(&mut app, json!({ "station": "nit" })), Err(Code::Conflict), "destrozado no hay radio");
        assert!(!app.world().contains_resource::<RadioRequest>());
    }

    #[test]
    fn every_shipped_song_can_be_read_to_its_end() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/radio");
        for s in read_stations(&root).iter().filter(|s| s.id != MINE) {
            assert!(s.songs.len() >= 4, "{}", s.name);
            for c in s.songs.iter() {
                assert!(c.secs > 40.0 && !c.title.is_empty() && !c.artist.is_empty(), "{c:?}");
                // Los últimos segundos suenan y no sobra nada detrás.
                let left = open(&c.path, c.secs - 6.0).unwrap().count() as f32 / (2 * RATE) as f32;
                assert!((left - 6.0).abs() < 0.3, "{}: quedan {left} s", c.title);
            }
        }
    }
}
