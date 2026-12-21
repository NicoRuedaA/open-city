//! Sonido sintetizado por código (punto 6): motor según velocidad, derrape,
//! disparos diferenciados por arma, explosiones, ambiente urbano y pasos.
//!
//! No hay ningún archivo de audio ni asset de terceros: cada clip se genera
//! al arrancar como PCM mono a 44,1 kHz con osciladores, ruido filtrado y
//! envolventes deterministas (misma semilla, mismo sonido), y se reproduce
//! con el `AudioPlugin` de Bevy mediante un tipo [`Decodable`] propio. Así
//! no hace falta activar la feature `wav`/`vorbis` ni añadir dependencias.
//! Procedencia y licencia (CC0-1.0, obra propia del proyecto) en
//! `CREDITS.md`. Radio: omitida a propósito; sin música CC0 verificada a
//! mano, una melodía sintetizada de relleno bajaría el listón, no lo subiría.
//!
//! Controles: M silencia/restaura, +/− sube/baja el volumen general.
//! `OC_SOUND=0` desactiva todo el sonido, `OC_MUTE=1` arranca silenciado y
//! `OC_VOLUME=0..1` fija el volumen inicial (útil en bench/capturas).
//!
//! Sin dispositivo de audio (headless/CI) el `AudioPlugin` de Bevy avisa y
//! no crea sinks: los bucles quedan encolados sin sonar y los efectos de un
//! solo uso se despawnean por TTL propio, así que nada se acumula ni rompe.

use crate::player::{Driving, Notice};
use crate::weapon::{Explosion, ShotFired, WeaponKind};
use bevy::audio::{
    AddAudioSource, AudioPlayer, AudioSink, AudioSinkPlayback, ChannelCount, Decodable,
    PlaybackSettings, SampleRate, Source, Volume,
};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{Vehicle, VehicleIntent};
use std::sync::Arc;
use std::time::Duration;

const SAMPLE_RATE: u32 = 44_100;

/// Clip PCM mono sintetizado, registrado como asset de audio de Bevy.
#[derive(Asset, TypePath)]
pub struct SynthClip {
    samples: Arc<[f32]>,
}

pub struct SynthDecoder {
    samples: Arc<[f32]>,
    pos: usize,
}

impl Iterator for SynthDecoder {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let s = self.samples.get(self.pos).copied()?;
        self.pos += 1;
        Some(s)
    }
}

impl Source for SynthDecoder {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.samples.len() - self.pos)
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).expect("mono")
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(SAMPLE_RATE).expect("44,1 kHz")
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(
            self.samples.len() as f32 / SAMPLE_RATE as f32,
        ))
    }
}

impl Decodable for SynthClip {
    type Decoder = SynthDecoder;
    fn decoder(&self) -> SynthDecoder {
        SynthDecoder {
            samples: self.samples.clone(),
            pos: 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Síntesis. Todo determinista: RNG xorshift con semilla fija por clip.
// ---------------------------------------------------------------------------

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        let mut x = if self.0 == 0 { 0x9e37_79b9 } else { self.0 };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        // Blanco en [-1, 1).
        (x >> 8) as f32 / (1 << 23) as f32 - 1.0
    }
}

/// Filtro paso-bajo de un polo; el paso-alto/banda se hace por resta.
struct OnePole {
    y: f32,
    a: f32,
}
impl OnePole {
    fn new(cutoff_hz: f32) -> Self {
        Self {
            y: 0.0,
            a: 1.0 - (-std::f32::consts::TAU * cutoff_hz / SAMPLE_RATE as f32).exp(),
        }
    }
    fn set_cutoff(&mut self, cutoff_hz: f32) {
        self.a = 1.0 - (-std::f32::consts::TAU * cutoff_hz / SAMPLE_RATE as f32).exp();
    }
    fn process(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
}

fn secs(s: f32) -> usize {
    (s * SAMPLE_RATE as f32) as usize
}

/// Normaliza al pico indicado: mezcla predecible y sin clipping por clip.
fn normalize(buf: &mut [f32], peak: f32) {
    let max = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if max > 1e-6 {
        let g = peak / max;
        for s in buf.iter_mut() {
            *s *= g;
        }
    }
}

/// Fundido de entrada/salida cortísimo para que los one-shots no hagan clic.
fn fade_ends(buf: &mut [f32]) {
    let fin = secs(0.002).min(buf.len() / 2);
    let fout = secs(0.012).min(buf.len() / 2);
    for (i, s) in buf.iter_mut().take(fin).enumerate() {
        *s *= i as f32 / fin as f32;
    }
    for (i, s) in buf.iter_mut().rev().take(fout).enumerate() {
        *s *= i as f32 / fout as f32;
    }
}

/// Convierte un búfer generado con `fade` muestras de más en un bucle sin
/// costura: la cola se funde sobre la cabeza y se descarta.
fn make_loop(mut buf: Vec<f32>, fade: usize) -> Vec<f32> {
    let n = buf.len() - fade;
    for i in 0..fade {
        let w = i as f32 / fade as f32;
        buf[i] = buf[i] * w + buf[n + i] * (1.0 - w);
    }
    buf.truncate(n);
    buf
}

/// Motor al ralentí (el tono lo da la velocidad de reproducción según rpm):
/// armónicos de un fundamental de 70 Hz con modulación de encendido (2
/// pulsos por vuelta) y un poco de ruido de admisión/escape filtrado.
/// 2 s exactos = ciclos enteros de todos los armónicos: bucle limpio.
fn synth_engine() -> Vec<f32> {
    let fade = secs(0.15);
    let n = secs(2.0) + fade;
    let mut rng = Rng(0xE161_0E01);
    let mut noise_lp = OnePole::new(420.0);
    let f0 = 70.0f32;
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let mut s = 0.55 * (std::f32::consts::TAU * (f0 * 0.5) * t).sin();
        for k in 1..=12 {
            let amp = 1.0 / (k as f32).powf(1.25);
            s += amp * (std::f32::consts::TAU * f0 * k as f32 * t).sin();
        }
        // Pulso de encendido y una aspereza lenta, ambos de ciclos enteros.
        let pulse = 0.78 + 0.22 * (std::f32::consts::TAU * 2.0 * f0 * t).sin();
        let rough = 0.92 + 0.08 * (std::f32::consts::TAU * 13.0 * t).sin();
        s = s * pulse * rough + 0.35 * noise_lp.process(rng.next());
        buf.push(s);
    }
    let mut buf = make_loop(buf, fade);
    normalize(&mut buf, 0.72);
    buf
}

/// Ambiente urbano de plaza: rumor grave de tráfico lejano, soplos de
/// coches que pasan (ruido en banda con envolvente gaussiana) y un siseo
/// muy leve. 8 s en bucle, pensado para sonar bajito bajo todo lo demás.
fn synth_ambience() -> Vec<f32> {
    let fade = secs(0.6);
    let n = secs(8.0) + fade;
    let mut rng = Rng(0xA3B1_E5C1);
    let mut rumble_lp = OnePole::new(180.0);
    let mut hiss_lp = OnePole::new(5_000.0);
    let mut whoosh_hi = OnePole::new(1_300.0);
    let mut whoosh_lo = OnePole::new(280.0);
    // (centro s, anchura s, amplitud) de cada paso de coche lejano.
    let whooshes = [(1.4, 0.85, 0.55), (3.9, 1.15, 0.42), (6.3, 0.7, 0.5)];
    let mut brown = 0.0f32;
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let white = rng.next();
        brown = (brown + 0.02 * white) * 0.998;
        let mut s = 2.6 * rumble_lp.process(brown * 3.0) + 0.05 * (white - hiss_lp.process(white));
        let band = whoosh_hi.process(white) - whoosh_lo.process(white);
        for (c, w, amp) in whooshes {
            let g = (-((t - c) / w).powi(2)).exp();
            s += amp * g * band;
        }
        // Respiración lenta del rumor (ciclos enteros en 8 s).
        s *= 0.88 + 0.12 * (std::f32::consts::TAU * 0.25 * t).sin();
        buf.push(s);
    }
    let mut buf = make_loop(buf, fade);
    normalize(&mut buf, 0.6);
    buf
}

/// Derrape: chirrido de neumático (seno con vibrato ~1,15 kHz) sobre ruido
/// en banda. El volumen lo manda el deslizamiento lateral real del coche.
fn synth_skid() -> Vec<f32> {
    let fade = secs(0.25);
    let n = secs(1.5) + fade;
    let mut rng = Rng(0x5C1D_0001);
    let mut bp_hi = OnePole::new(2_800.0);
    let mut bp_lo = OnePole::new(650.0);
    let mut phase = 0.0f32;
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = 1_150.0 + 90.0 * (std::f32::consts::TAU * 9.0 * t).sin();
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let squeal = phase.sin() * (0.72 + 0.28 * (std::f32::consts::TAU * 23.0 * t).sin());
        let white = rng.next();
        let band = bp_hi.process(white) - bp_lo.process(white);
        buf.push(0.55 * squeal + 1.5 * band);
    }
    let mut buf = make_loop(buf, fade);
    normalize(&mut buf, 0.55);
    buf
}

/// Disparo genérico: chasquido (ruido paso-alto), cuerpo, golpe grave con
/// caída de tono y cola de reverberación urbana. Cada arma mueve los
/// parámetros: pistola seca y aguda, rifle más grave y con cola, y el
/// lanzamisiles es un soplo de cohete, no un estampido.
fn synth_shot(kind: WeaponKind) -> Vec<f32> {
    match kind {
        WeaponKind::Pistol => {
            let n = secs(0.38);
            let mut rng = Rng(0x9157_0101);
            let mut crack_lp = OnePole::new(1_900.0);
            let mut tail_lp = OnePole::new(850.0);
            let mut phase = 0.0f32;
            let mut buf = Vec::with_capacity(n);
            for i in 0..n {
                let t = i as f32 / SAMPLE_RATE as f32;
                let white = rng.next();
                let crack = (white - crack_lp.process(white)) * (-t * 95.0).exp();
                let body = tail_lp.process(white) * (-t * 30.0).exp() * 1.6;
                let f = 70.0 + 85.0 * (-t * 40.0).exp();
                phase += std::f32::consts::TAU * f / SAMPLE_RATE as f32;
                let thump = phase.sin() * (-t * 30.0).exp() * 0.8;
                let tail = tail_lp.process(rng.next()) * (-t * 11.0).exp() * 0.55;
                buf.push(crack + body + thump + tail);
            }
            fade_ends(&mut buf);
            normalize(&mut buf, 0.82);
            buf
        }
        WeaponKind::Rifle => {
            let n = secs(0.55);
            let mut rng = Rng(0x21F1_E001);
            let mut crack_lp = OnePole::new(1_250.0);
            let mut body_lp = OnePole::new(1_700.0);
            let mut tail_lp = OnePole::new(700.0);
            let mut phase = 0.0f32;
            let mut buf = Vec::with_capacity(n);
            for i in 0..n {
                let t = i as f32 / SAMPLE_RATE as f32;
                let white = rng.next();
                let crack = (white - crack_lp.process(white)) * (-t * 70.0).exp();
                let body = body_lp.process(white) * (-t * 24.0).exp() * 1.9;
                let f = 52.0 + 62.0 * (-t * 32.0).exp();
                phase += std::f32::consts::TAU * f / SAMPLE_RATE as f32;
                let thump = phase.sin() * (-t * 21.0).exp() * 1.0;
                // Clic mecánico del cerrojo a los 90 ms.
                let click = if (0.09..0.105).contains(&t) {
                    (white - crack_lp.process(white)) * 0.35
                } else {
                    0.0
                };
                let tail = tail_lp.process(rng.next()) * (-t * 6.0).exp() * 2.3;
                buf.push(crack + body + thump + click + tail);
            }
            fade_ends(&mut buf);
            normalize(&mut buf, 0.88);
            buf
        }
        WeaponKind::Launcher => {
            let n = secs(1.0);
            let mut rng = Rng(0x1A09_C401);
            let mut roar_lp = OnePole::new(500.0);
            let mut hiss_lp = OnePole::new(3_200.0);
            let mut phase = 0.0f32;
            let mut buf = Vec::with_capacity(n);
            for i in 0..n {
                let t = i as f32 / SAMPLE_RATE as f32;
                // El rugido abre el filtro al salir el misil y se cierra.
                let cutoff = 500.0 + 2_100.0 * (-((t - 0.16) / 0.22).powi(2)).exp();
                roar_lp.set_cutoff(cutoff);
                let env = (1.0 - (-t * 45.0).exp()) * (-t * 3.4).exp();
                let white = rng.next();
                let roar = roar_lp.process(white) * env * 2.4;
                let hiss = (white - hiss_lp.process(white)) * env * 0.35;
                let f = 40.0 + 28.0 * (-t * 6.0).exp();
                phase += std::f32::consts::TAU * f / SAMPLE_RATE as f32;
                let sub = phase.sin() * (-t * 5.0).exp() * 0.7;
                buf.push(roar + hiss + sub);
            }
            fade_ends(&mut buf);
            normalize(&mut buf, 0.8);
            buf
        }
    }
}

/// Explosión: chasquido inicial, ruido con el filtro cerrándose y un sub
/// grave que cae de tono. La grande (misil) dura 2,4 s; la pequeña
/// (impacto de bala) es un golpe seco de 0,8 s.
fn synth_explosion(big: bool) -> Vec<f32> {
    let (dur, seed, peak) = if big {
        (2.4, 0xE991_0501, 0.92)
    } else {
        (0.8, 0xE991_0502, 0.8)
    };
    let n = secs(dur);
    let mut rng = Rng(seed);
    let mut crack_lp = OnePole::new(1_600.0);
    let mut boom_lp = OnePole::new(3_000.0);
    let mut phase = 0.0f32;
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let white = rng.next();
        let crack = (white - crack_lp.process(white)) * (-t * 55.0).exp() * 0.8;
        let cutoff = 110.0 + 2_900.0 * (-t * if big { 2.6 } else { 6.0 }).exp();
        boom_lp.set_cutoff(cutoff);
        let decay = if big { 2.1 } else { 5.5 };
        let boom = boom_lp.process(white) * (-t * decay).exp() * 2.6;
        let f = 27.0 + (if big { 72.0 } else { 55.0 }) * (-t * if big { 1.9 } else { 4.5 }).exp();
        phase += std::f32::consts::TAU * f / SAMPLE_RATE as f32;
        let sub = phase.sin() * (-t * if big { 1.55 } else { 4.0 }).exp() * 1.1;
        buf.push(crack + boom + sub);
    }
    fade_ends(&mut buf);
    normalize(&mut buf, peak);
    buf
}

/// Paso sobre pavimento: golpe sordo de ruido grave, dos variantes que se
/// alternan para que no suene a metrónomo.
fn synth_step(variant: u32) -> Vec<f32> {
    let n = secs(0.14);
    let mut rng = Rng(0x57E9_0001 + variant * 7919);
    let mut lp = OnePole::new(if variant == 0 { 520.0 } else { 390.0 });
    let f = if variant == 0 { 98.0 } else { 84.0 };
    let mut phase = 0.0f32;
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let noise = lp.process(rng.next()) * (-t * 48.0).exp() * 2.2;
        phase += std::f32::consts::TAU * f / SAMPLE_RATE as f32;
        let thump = phase.sin() * (-t * 62.0).exp() * 0.55;
        buf.push(noise + thump);
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.5);
    buf
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Clip {
    Engine,
    Ambience,
    Skid,
    Pistol,
    Rifle,
    Launcher,
    ExplosionBig,
    ExplosionSmall,
    StepA,
    StepB,
}

impl Clip {
    const ALL: [Clip; 10] = [
        Clip::Engine,
        Clip::Ambience,
        Clip::Skid,
        Clip::Pistol,
        Clip::Rifle,
        Clip::Launcher,
        Clip::ExplosionBig,
        Clip::ExplosionSmall,
        Clip::StepA,
        Clip::StepB,
    ];
    fn synth(self) -> Vec<f32> {
        match self {
            Clip::Engine => synth_engine(),
            Clip::Ambience => synth_ambience(),
            Clip::Skid => synth_skid(),
            Clip::Pistol => synth_shot(WeaponKind::Pistol),
            Clip::Rifle => synth_shot(WeaponKind::Rifle),
            Clip::Launcher => synth_shot(WeaponKind::Launcher),
            Clip::ExplosionBig => synth_explosion(true),
            Clip::ExplosionSmall => synth_explosion(false),
            Clip::StepA => synth_step(0),
            Clip::StepB => synth_step(1),
        }
    }
    fn duration_s(self) -> f32 {
        match self {
            Clip::Engine => 2.0,
            Clip::Ambience => 8.0,
            Clip::Skid => 1.5,
            Clip::Pistol => 0.38,
            Clip::Rifle => 0.55,
            Clip::Launcher => 1.0,
            Clip::ExplosionBig => 2.4,
            Clip::ExplosionSmall => 0.8,
            Clip::StepA | Clip::StepB => 0.14,
        }
    }
}

#[derive(Resource)]
struct SoundBank {
    clips: Vec<Handle<SynthClip>>,
    master: f32,
    muted: bool,
    enabled: bool,
}

impl SoundBank {
    fn gain(&self) -> f32 {
        if self.enabled && !self.muted {
            self.master
        } else {
            0.0
        }
    }
    fn handle(&self, clip: Clip) -> Handle<SynthClip> {
        self.clips[clip as usize].clone()
    }
}

#[derive(Component)]
struct AmbienceLoop;
#[derive(Component)]
struct EngineLoop;
#[derive(Component)]
struct SkidLoop;
/// Vida máxima de un efecto: sin dispositivo de audio Bevy nunca crea el
/// sink ni despawnea, así que el TTL propio evita acumular entidades.
#[derive(Component)]
struct SoundTtl(f32);

pub struct SoundPlugin {
    /// `false` solo para tests sin salida de audio; en el juego manda
    /// `OC_SOUND=0`.
    pub enabled: bool,
}

impl Default for SoundPlugin {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        let enabled = self.enabled && std::env::var("OC_SOUND").map_or(true, |v| v != "0");
        let master = std::env::var("OC_VOLUME")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .map_or(0.8, |v| v.clamp(0.0, 1.0));
        app.add_audio_source::<SynthClip>()
            .init_resource::<Driving>()
            .add_message::<ShotFired>()
            .add_message::<Explosion>()
            .add_message::<Notice>()
            .insert_resource(SoundBank {
                clips: Vec::new(),
                master,
                muted: std::env::var_os("OC_MUTE").is_some(),
                enabled,
            })
            .add_systems(Startup, spawn_loops)
            .add_systems(
                Update,
                (
                    controls,
                    update_loops,
                    footsteps,
                    shots,
                    explosions.after(crate::weapon::ExplosionSet),
                    expire_ttl,
                )
                    .chain(),
            );
    }
}

fn spawn_loops(
    mut commands: Commands,
    mut assets: ResMut<Assets<SynthClip>>,
    mut bank: ResMut<SoundBank>,
) {
    bank.clips = Clip::ALL
        .iter()
        .map(|c| {
            assets.add(SynthClip {
                samples: c.synth().into(),
            })
        })
        .collect();
    if !bank.enabled {
        return;
    }
    let gain = bank.gain();
    commands.spawn((
        Name::new("sonido: ambiente urbano"),
        AmbienceLoop,
        AudioPlayer(bank.handle(Clip::Ambience)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.16 * gain)),
    ));
    commands.spawn((
        Name::new("sonido: motor"),
        EngineLoop,
        AudioPlayer(bank.handle(Clip::Engine)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
    commands.spawn((
        Name::new("sonido: derrape"),
        SkidLoop,
        AudioPlayer(bank.handle(Clip::Skid)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
}

fn play_oneshot(commands: &mut Commands, bank: &SoundBank, clip: Clip, volume: f32, speed: f32) {
    let v = volume * bank.gain();
    if v <= 0.001 {
        return;
    }
    commands.spawn((
        Name::new("sonido: efecto"),
        SoundTtl(clip.duration_s() / speed.max(0.1) + 0.6),
        AudioPlayer(bank.handle(clip)),
        PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(v.min(1.0)))
            .with_speed(speed),
    ));
}

/// M silencia/restaura; +/− volumen general en pasos de 0,1.
fn controls(
    keys: Option<Res<ButtonInput<KeyCode>>>,
    mut bank: ResMut<SoundBank>,
    mut notice: MessageWriter<Notice>,
) {
    let Some(keys) = keys else { return };
    if keys.just_pressed(KeyCode::KeyM) {
        bank.muted = !bank.muted;
        notice.write(Notice(
            if bank.muted {
                "Sonido: silenciado (M)"
            } else {
                "Sonido: activado (M)"
            }
            .into(),
        ));
    }
    let delta = if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
        0.1
    } else if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
        -0.1
    } else {
        0.0
    };
    if delta != 0.0 {
        bank.master = (bank.master + delta).clamp(0.0, 1.0);
        bank.muted = false;
        notice.write(Notice(format!(
            "Volumen: {} % (+/−)",
            (bank.master * 100.0).round() as i32
        )));
    }
}

#[derive(Default)]
struct LoopState {
    rpm: f32,
    engine_vol: f32,
    skid_vol: f32,
    ambience_vol: f32,
}

/// Motor y derrape siguen al coche conducido; el ambiente se agacha un
/// poco al conducir para dejar sitio al motor.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_loops(
    time: Res<Time>,
    paused: Option<Res<crate::hud::Paused>>,
    bank: Res<SoundBank>,
    driving: Res<Driving>,
    vehicles: Query<(&Vehicle, &VehicleIntent)>,
    mut ambience: Query<
        &mut AudioSink,
        (With<AmbienceLoop>, Without<EngineLoop>, Without<SkidLoop>),
    >,
    mut engine: Query<&mut AudioSink, (With<EngineLoop>, Without<AmbienceLoop>, Without<SkidLoop>)>,
    mut skid: Query<&mut AudioSink, (With<SkidLoop>, Without<AmbienceLoop>, Without<EngineLoop>)>,
    mut state: Local<LoopState>,
) {
    // En pausa los bucles se apagan (el reloj virtual va a 0: se usa un
    // dt fijo para que el suavizado llegue a silencio).
    let paused = crate::hud::is_paused(&paused);
    let dt = if paused { 1.0 / 60.0 } else { time.delta_secs().min(0.05) };
    let gain = if paused { 0.0 } else { bank.gain() };
    let car = driving.0.and_then(|e| vehicles.get(e).ok());

    let (rpm_target, engine_target, skid_target) = match car {
        Some((v, intent)) => {
            let speed_norm = (v.speed_ms.abs() / 25.0).clamp(0.0, 1.0);
            let rev = intent.throttle.max(0.0) * (1.0 - speed_norm * 0.55);
            let rpm = 0.16 + 0.58 * speed_norm + 0.24 * rev;
            let engine_vol = (0.13 + 0.21 * rpm) * gain;
            let slip = v.slip_ms.abs();
            let skid_vol = if v.speed_ms.abs() > 4.0 && slip > 2.0 {
                (0.12 + (slip - 2.0) / 6.0 * 0.38).min(0.5) * gain
            } else {
                0.0
            };
            (rpm, engine_vol, skid_vol)
        }
        None => (0.0, 0.0, 0.0),
    };
    let smooth =
        |cur: f32, target: f32, rate: f32| cur + (target - cur) * (1.0 - (-dt * rate).exp());
    state.rpm = smooth(state.rpm, rpm_target, 3.2);
    state.engine_vol = smooth(state.engine_vol, engine_target, 5.0);
    // Derrape: ataque rápido, caída algo más lenta.
    let skid_rate = if skid_target > state.skid_vol {
        14.0
    } else {
        6.0
    };
    state.skid_vol = smooth(state.skid_vol, skid_target, skid_rate);
    let ambience_target = 0.16 * gain * if car.is_some() { 0.55 } else { 1.0 };
    state.ambience_vol = smooth(state.ambience_vol, ambience_target, 2.5);

    if let Ok(mut sink) = ambience.single_mut() {
        sink.set_volume(Volume::Linear(state.ambience_vol));
    }
    if let Ok(mut sink) = engine.single_mut() {
        sink.set_volume(Volume::Linear(state.engine_vol));
        sink.set_speed(0.72 + state.rpm * 1.55);
    }
    if let Ok(mut sink) = skid.single_mut() {
        sink.set_volume(Volume::Linear(state.skid_vol));
        let slip = car.map_or(0.0, |(v, _)| v.slip_ms.abs());
        sink.set_speed(0.92 + slip * 0.025);
    }
}

#[derive(Default)]
struct StepState {
    prev: Option<Vec3>,
    accum_m: f32,
    alternate: bool,
}

/// Pasos por distancia recorrida a pie: la cadencia sale de la velocidad
/// real, así andar y correr suenan distinto sin temporizadores frágiles.
fn footsteps(
    time: Res<Time>,
    bank: Res<SoundBank>,
    driving: Res<Driving>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut commands: Commands,
    mut state: Local<StepState>,
) {
    let Ok(t) = player.single() else { return };
    let pos = t.translation;
    let Some(prev) = state.prev.replace(pos) else {
        return;
    };
    if driving.0.is_some() {
        state.accum_m = 0.0;
        return;
    }
    let delta = pos - prev;
    let dist = delta.with_y(0.0).length();
    let dt = time.delta_secs().max(1e-4);
    let speed = dist / dt;
    // Ni quieto, ni cayendo/saltando, ni teletransportado al bajar del coche.
    if !(0.45..7.5).contains(&speed) || delta.y.abs() > 0.06 {
        if speed < 0.45 {
            state.accum_m = 0.0;
        }
        return;
    }
    state.accum_m += dist;
    let stride_m = 0.55 + speed * 0.18;
    if state.accum_m >= stride_m {
        state.accum_m = 0.0;
        state.alternate = !state.alternate;
        let clip = if state.alternate {
            Clip::StepA
        } else {
            Clip::StepB
        };
        let volume = (0.2 + speed * 0.045).min(0.42);
        let speed_factor = 0.94 + speed * 0.02 + if state.alternate { 0.05 } else { 0.0 };
        play_oneshot(&mut commands, &bank, clip, volume, speed_factor);
    }
}

fn shots(
    mut reader: MessageReader<ShotFired>,
    bank: Res<SoundBank>,
    mut commands: Commands,
    mut counter: Local<u32>,
) {
    for shot in reader.read() {
        *counter = counter.wrapping_add(1);
        // Variación de tono mínima y determinista: ráfagas menos robóticas.
        let jitter = 0.97 + ((*counter * 2654435761) % 7) as f32 * 0.01;
        let (clip, volume) = match shot.kind {
            WeaponKind::Pistol => (Clip::Pistol, 0.72),
            WeaponKind::Rifle => (Clip::Rifle, 0.88),
            WeaponKind::Launcher => (Clip::Launcher, 0.85),
        };
        play_oneshot(&mut commands, &bank, clip, volume, jitter);
    }
}

/// Explosiones con atenuación y retardo por distancia (343 m/s): el misil
/// que revienta al fondo de la plaza se oye llegar, no al instante.
fn explosions(
    time: Res<Time>,
    mut reader: MessageReader<Explosion>,
    bank: Res<SoundBank>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut commands: Commands,
    mut pending: Local<Vec<(f32, Clip, f32)>>,
) {
    let listener = player.single().map_or(Vec3::ZERO, |t| t.translation);
    for boom in reader.read() {
        let dist = boom.pos.distance(listener);
        let big = boom.radius_m > 2.0;
        let base = if big { 0.9 } else { 0.45 };
        let volume = base / (1.0 + dist / 22.0);
        if volume < 0.02 {
            continue;
        }
        let clip = if big {
            Clip::ExplosionBig
        } else {
            Clip::ExplosionSmall
        };
        pending.push(((dist / 343.0).min(1.2), clip, volume));
    }
    let dt = time.delta_secs();
    let mut i = 0;
    while i < pending.len() {
        pending[i].0 -= dt;
        if pending[i].0 <= 0.0 {
            let (_, clip, volume) = pending.remove(i);
            play_oneshot(&mut commands, &bank, clip, volume, 1.0);
        } else {
            i += 1;
        }
    }
}

fn expire_ttl(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut SoundTtl)>) {
    for (e, mut ttl) in &mut q {
        ttl.0 -= time.delta_secs();
        if ttl.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(buf: &[f32]) -> f32 {
        buf.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }
    fn rms(buf: &[f32]) -> f32 {
        (buf.iter().map(|s| s * s).sum::<f32>() / buf.len() as f32).sqrt()
    }

    #[test]
    fn clips_have_sane_levels_without_clipping() {
        for clip in Clip::ALL {
            let buf = clip.synth();
            assert_eq!(buf.len(), secs(clip.duration_s()), "{clip:?}: duración");
            let (p, r) = (peak(&buf), rms(&buf));
            eprintln!("{clip:?}: pico {p:.3} RMS {r:.4}");
            assert!(p <= 0.95, "{clip:?}: pico {p} recorta");
            assert!(p > 0.4, "{clip:?}: pico {p} demasiado bajo");
            assert!(r > 0.015, "{clip:?}: RMS {r}, clip casi mudo");
            assert!(buf.iter().all(|s| s.is_finite()), "{clip:?}: NaN/inf");
        }
    }

    #[test]
    fn loops_have_no_seam_click() {
        for clip in [Clip::Engine, Clip::Ambience, Clip::Skid] {
            let buf = clip.synth();
            let jump = (buf[0] - buf[buf.len() - 1]).abs();
            let max_step = buf
                .windows(2)
                .fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
            assert!(
                jump <= max_step * 1.05,
                "{clip:?}: salto de costura {jump} > paso máximo {max_step}"
            );
        }
    }

    #[test]
    fn weapons_sound_different() {
        let pistol = Clip::Pistol.synth();
        let rifle = Clip::Rifle.synth();
        let launcher = Clip::Launcher.synth();
        // Duraciones y colas distintas: pistola seca, rifle con cola,
        // lanzamisiles soplo largo.
        assert!(pistol.len() < rifle.len() && rifle.len() < launcher.len());
        let tail = |b: &[f32]| rms(&b[b.len() / 2..]);
        eprintln!(
            "colas RMS: pistola {:.4} rifle {:.4} lanzamisiles {:.4}",
            tail(&pistol),
            tail(&rifle),
            tail(&launcher)
        );
        assert!(tail(&rifle) > tail(&pistol) * 1.5);
        assert!(tail(&launcher) > tail(&rifle));
    }

    #[test]
    fn plugin_builds_and_updates_without_audio_device() {
        // Sin salida de audio (enabled=false) y con el AudioPlugin real:
        // construir y actualizar no debe romper, como en headless/CI.
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::audio::AudioPlugin::default(),
        ))
        .add_plugins(SoundPlugin { enabled: false });
        for _ in 0..3 {
            app.update();
        }
        let bank = app.world().resource::<SoundBank>();
        assert_eq!(bank.clips.len(), Clip::ALL.len());
        assert_eq!(bank.gain(), 0.0);
    }
}
