//! Cómo suena un coche: motor, ruedas y golpes. Aquí están también las herramientas con las que el juego
//! hace los demás sonidos (`city_app::sound`).
//!
//! No hay ningún archivo de audio: cada sonido se calcula al arrancar, siempre igual, como PCM mono a
//! 44,1 kHz. Obra propia del proyecto (CC0-1.0, `CREDITS.md`).

use bevy::audio::{AudioSink, AudioSinkPlayback, ChannelCount, Decodable, SampleRate, Source, Volume};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use car_driving::vehicle::{Vehicle, VehicleIntent, VehicleSpec};
use std::sync::Arc;
use std::time::Duration;

pub const SAMPLE_RATE: u32 = 44_100;

/// Clip PCM mono sintetizado, registrado como asset de audio de Bevy.
#[derive(Asset, TypePath)]
pub struct SynthClip {
    pub samples: Arc<[f32]>,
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

pub struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> f32 {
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
pub struct OnePole {
    y: f32,
    a: f32,
}
impl OnePole {
    pub fn new(cutoff_hz: f32) -> Self {
        Self {
            y: 0.0,
            a: 1.0 - (-std::f32::consts::TAU * cutoff_hz / SAMPLE_RATE as f32).exp(),
        }
    }
    pub fn set_cutoff(&mut self, cutoff_hz: f32) {
        self.a = 1.0 - (-std::f32::consts::TAU * cutoff_hz / SAMPLE_RATE as f32).exp();
    }
    pub fn process(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
}

pub fn secs(s: f32) -> usize {
    (s * SAMPLE_RATE as f32) as usize
}

/// Normaliza al pico indicado: mezcla predecible y sin clipping por clip.
pub fn normalize(buf: &mut [f32], peak: f32) {
    let max = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    if max > 1e-6 {
        let g = peak / max;
        for s in buf.iter_mut() {
            *s *= g;
        }
    }
}

/// Fundido de entrada/salida cortísimo para que los one-shots no hagan clic.
pub fn fade_ends(buf: &mut [f32]) {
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
pub fn make_loop(mut buf: Vec<f32>, fade: usize) -> Vec<f32> {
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
pub fn synth_engine() -> Vec<f32> {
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

/// Derrape: chirrido de neumático (seno con vibrato ~1,15 kHz) sobre ruido
/// en banda. El volumen lo manda el deslizamiento lateral real del coche.
pub fn synth_skid() -> Vec<f32> {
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

/// Golpe de una pieza grande contra el suelo: sordo, con cascajo detrás.
pub fn synth_slam() -> Vec<f32> {
    let n = secs(0.9);
    let mut rng = Rng(0x51A0_0007);
    let mut lp = OnePole::new(900.0);
    let (mut phase, mut grit) = (0.0f32, 0.0f32);
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let white = rng.next();
        lp.set_cutoff(180.0 + 2_200.0 * (-t * 16.0).exp());
        phase += std::f32::consts::TAU * (38.0 + 42.0 * (-t * 14.0).exp()) / SAMPLE_RATE as f32;
        if t > 0.05 && rng.next() > 0.9975 {
            grit = 1.0;
        }
        grit *= 0.985;
        buf.push(
            lp.process(white) * (-t * 9.0).exp() * 2.4 + phase.sin() * (-t * 7.5).exp() * 0.9
                + white * grit * (-t * 5.0).exp() * 0.28,
        );
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.9);
    buf
}

/// Trozo suelto que golpea: seco y corto. Dos tonos para no repetirse.
pub fn synth_knock(variant: u32) -> Vec<f32> {
    let n = secs(0.22);
    let mut rng = Rng(0x4C0C_0001 + variant * 7919);
    let mut lp = OnePole::new(2_600.0);
    let f = if variant == 0 { 310.0 } else { 235.0 };
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let ring = (std::f32::consts::TAU * f * t).sin() * 0.5 + (std::f32::consts::TAU * f * 2.37 * t).sin() * 0.3;
        // Dos rebotes pequeños tras el primer golpe.
        let env: f32 = [(0.0, 1.0), (0.07, 0.45), (0.12, 0.25)]
            .iter()
            .map(|(at, k)| if t >= *at { k * (-(t - at) * 62.0).exp() } else { 0.0 })
            .sum();
        buf.push((ring + lp.process(rng.next()) * 1.5) * env);
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.8);
    buf
}

// ---------------------------------------------------------------------------
// Lo que suena en cada momento.
// ---------------------------------------------------------------------------

/// Volumen y velocidad (tono) de un sonido en bucle.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Tone {
    pub volume: f32,
    pub speed: f32,
}

impl Tone {
    pub fn put(self, sink: &mut AudioSink) {
        sink.set_volume(Volume::Linear(self.volume));
        sink.set_speed(self.speed);
    }
}

/// Motor y ruedas del coche que se conduce, sin saltos de un momento a otro.
#[derive(Debug, Default)]
pub struct CarVoice {
    rpm: f32,
    engine: f32,
    skid: f32,
}

impl CarVoice {
    /// Motor y derrape ahora. `gain` es el volumen general y `rate` el ritmo del reloj (1, el normal); sin
    /// coche se van apagando.
    pub fn follow(&mut self, dt: f32, gain: f32, rate: f32, car: Option<(&Vehicle, &VehicleIntent, &VehicleSpec)>) -> [Tone; 2] {
        // El motorcillo de un patinete zumba más agudo y mucho más bajo; el de un camión, más grave.
        let (loud, pitch) = match car {
            Some((.., spec)) if spec.is_scooter() => (0.3f32, 1.7f32),
            Some((.., spec)) if spec.is_truck() => (1.2, 0.72),
            _ => (1.0, 1.0),
        };
        let slip = car.map_or(0.0, |(v, ..)| v.slip_ms.abs());
        let (rpm, engine, skid) = match car {
            Some((v, intent, _)) => {
                // Vueltas reales del motor: se oye subir y caer en cada marcha.
                let rpm = 0.08 + 0.78 * v.rpm + 0.1 * intent.throttle.max(0.0) + if v.nitro_on { 0.16 } else { 0.0 };
                let slides = v.skidding || (v.speed_ms.abs() > 4.0 && slip > 2.0);
                let skid = if slides { (0.12 + (slip - 2.0).max(0.0) / 6.0 * 0.38).min(0.5) * gain } else { 0.0 };
                (rpm, (0.13 + 0.21 * rpm) * gain * loud, skid)
            }
            None => (0.0, 0.0, 0.0),
        };
        let smooth = |now: &mut f32, goal: f32, rate: f32| *now += (goal - *now) * (1.0 - (-dt * rate).exp());
        smooth(&mut self.rpm, rpm, 11.0);
        smooth(&mut self.engine, engine, 5.0);
        // Derrape: ataque rápido, caída algo más lenta.
        let quick = if skid > self.skid { 14.0 } else { 6.0 };
        smooth(&mut self.skid, skid, quick);
        [
            // En cámara lenta todo suena más grave.
            Tone { volume: self.engine, speed: pitch * (0.72 + self.rpm * 1.55) * (0.45 + 0.55 * rate) },
            Tone { volume: self.skid, speed: 0.92 + slip * 0.025 },
        ]
    }
}

/// Choque más flojo que se oye (m/s perdidos de golpe).
pub const HIT_MIN_MS: f32 = 1.5;

/// Un choque que le quita al coche `push_ms` m/s: golpe seco, y con fuerza también el sordo.
pub fn hit(push_ms: f32) -> (Tone, Option<Tone>) {
    let k = ((push_ms - HIT_MIN_MS) / 12.0).clamp(0.0, 1.0);
    let dry = Tone { volume: 0.28 + 0.42 * k, speed: 1.05 - 0.35 * k };
    (dry, (push_ms > 3.5).then(|| Tone { volume: 0.25 + 0.65 * k, speed: 1.35 - 0.4 * k }))
}

/// Un choque: qué coche, dónde y cuántos m/s ha perdido de golpe.
#[derive(Message, Debug, Clone, Copy)]
pub struct Bump {
    pub car: Entity,
    pub at: Vec3,
    pub push_ms: f32,
}

/// Entre un golpe y el siguiente (s): un choque dura varios fotogramas y ha de sonar una vez.
const HIT_GAP_S: f32 = 0.25;
/// Dos coches que chocan entre sí avisan los dos: a menos de esto (m) es el mismo golpe.
const SAME_HIT_M: f32 = 6.0;

/// Los choques recién oídos, para que cada uno suene una sola vez.
#[derive(Debug, Default)]
pub struct Crashes {
    recent: Vec<(Bump, f32)>,
    /// Cuántos han sonado.
    pub heard: u32,
}

impl Crashes {
    /// Los que toca oír ahora. Mientras dura uno, solo suena otro si es bastante más fuerte.
    pub fn hear(&mut self, dt: f32, bumps: impl IntoIterator<Item = Bump>) -> Vec<Bump> {
        self.recent.retain_mut(|(_, left)| {
            *left -= dt;
            *left > 0.0
        });
        let mut new: Vec<Bump> = bumps.into_iter().filter(|b| b.push_ms >= HIT_MIN_MS).collect();
        new.sort_by(|a, b| b.push_ms.total_cmp(&a.push_ms));
        new.retain(|b| {
            let same = |r: &Bump| r.car == b.car || r.at.distance(b.at) < SAME_HIT_M;
            if self.recent.iter().any(|(r, _)| same(r) && b.push_ms < r.push_ms * 1.5) {
                return false;
            }
            self.recent.retain(|(r, _)| !same(r));
            self.recent.push((*b, HIT_GAP_S));
            self.heard += 1;
            true
        });
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_crash_is_heard_once_even_between_two_cars() {
        let [a, b, c] = [1, 2, 3].map(|i| Entity::from_raw_u32(i).unwrap());
        let bump = |car, x: f32, push_ms| Bump { car, at: Vec3::X * x, push_ms };
        let mut all = Crashes::default();
        let mut knock = |bumps: &[Bump], frames: u32| (0..frames).map(|_| all.hear(0.016, bumps.iter().copied()).len()).sum::<usize>();
        assert_eq!(knock(&[bump(a, 0.0, 1.0)], 5), 0, "un roce no suena");
        assert_eq!(knock(&[bump(a, 0.0, 4.0)], 5), 1);
        assert_eq!(knock(&[bump(a, 0.0, 9.0)], 3), 1, "otro mucho más fuerte, sí");
        assert_eq!(knock(&[], 30), 0);
        assert_eq!(knock(&[bump(a, 0.0, 6.0), bump(b, 3.0, 5.0)], 4), 1, "dos coches entre sí, un golpe");
        assert_eq!(knock(&[bump(c, 80.0, 5.0)], 4), 1, "lejos, es otro choque");
        assert_eq!(all.heard, 4);
    }

    fn car(set: impl FnOnce(&mut Vehicle)) -> Vehicle {
        let mut v = Vehicle::default();
        set(&mut v);
        v
    }

    fn settle(voice: &mut CarVoice, car: Option<(&Vehicle, &VehicleIntent, &VehicleSpec)>, rate: f32) -> [Tone; 2] {
        (0..240).map(|_| voice.follow(1.0 / 60.0, 0.8, rate, car)).last().unwrap()
    }

    #[test]
    fn the_engine_follows_the_revs_and_the_kind_of_vehicle() {
        let (idle, busy) = (Vehicle::default(), car(|v| v.rpm = 0.9));
        let gas = VehicleIntent { throttle: 1.0, ..default() };
        let heard = |v: &Vehicle, spec: &VehicleSpec, rate: f32| settle(&mut default(), Some((v, &gas, spec)), rate)[0];
        let (low, high) = (heard(&idle, &VehicleSpec::CAR, 1.0), heard(&busy, &VehicleSpec::CAR, 1.0));
        assert!(high.speed > low.speed * 1.5 && high.volume > low.volume, "{low:?} {high:?}");
        assert!(heard(&busy, &VehicleSpec::TRUCK, 1.0).speed < high.speed, "un camión, más grave");
        let scooter = heard(&busy, &VehicleSpec::SCOOTER, 1.0);
        assert!(scooter.speed > high.speed && scooter.volume < high.volume * 0.5, "un patinete, más agudo y más flojo");
        assert!(heard(&busy, &VehicleSpec::CAR, 0.35).speed < high.speed * 0.7, "a cámara lenta, más grave");
    }

    #[test]
    fn tyres_squeal_only_when_they_slide_and_all_fades_without_a_car() {
        let (spec, gas) = (VehicleSpec::CAR, VehicleIntent::default());
        let mut voice = CarVoice::default();
        let grips = car(|v| (v.speed_ms, v.slip_ms) = (20.0, 1.0));
        assert_eq!(settle(&mut voice, Some((&grips, &gas, &spec)), 1.0)[1].volume, 0.0);
        let slides = car(|v| (v.speed_ms, v.slip_ms, v.skidding) = (20.0, 6.0, true));
        assert!(settle(&mut voice, Some((&slides, &gas, &spec)), 1.0)[1].volume > 0.2);
        let [engine, skid] = settle(&mut voice, None, 1.0);
        assert!(engine.volume < 1e-3 && skid.volume < 1e-3, "{engine:?} {skid:?}");
    }

    #[test]
    fn a_harder_crash_sounds_louder_and_deeper() {
        let (tap, crash) = (hit(2.0), hit(12.0));
        assert!(tap.1.is_none(), "un roce no da golpe sordo");
        assert!(crash.0.volume > tap.0.volume && crash.0.speed < tap.0.speed && crash.1.is_some());
        assert!(hit(80.0).0.volume <= 1.0 && hit(80.0).1.unwrap().volume <= 1.0);
    }
}
