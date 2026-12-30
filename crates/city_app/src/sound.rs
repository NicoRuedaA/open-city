//! Sonido sintetizado por código (punto 6): motor según velocidad, derrape,
//! disparos diferenciados por arma, explosiones, ambiente urbano y pasos.
//!
//! Aquí no hay ningún archivo de audio ni asset de terceros: cada clip se genera
//! al arrancar como PCM mono a 44,1 kHz con osciladores, ruido filtrado y
//! envolventes deterministas (misma semilla, mismo sonido), y se reproduce
//! con el `AudioPlugin` de Bevy mediante un tipo [`Decodable`] propio. Así
//! no hace falta activar la feature `wav`/`vorbis` ni añadir dependencias.
//! Procedencia y licencia (CC0-1.0, obra propia del proyecto) en
//! `CREDITS.md`. La radio del coche, con música CC0, va aparte en `radio.rs`.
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
use bevy::audio::{AddAudioSource, AudioPlayer, AudioSink, AudioSinkPlayback, ChannelCount, Decodable, PlaybackSettings, SampleRate, Source, Volume};
use bevy::prelude::*;
use bevy::reflect::TypePath;
use city_physics::character::PlayerCharacter;
use city_physics::vehicle::{Vehicle, VehicleIntent, VehicleSpec};
use city_stream::{Collapsing, RubbleHit};
// Lo que suena de un coche y con qué se hacen los sonidos, compartido con car-editor.
use car_effects::sound::{fade_ends, make_loop, synth_engine, synth_knock, synth_skid, synth_slam, Bump, CarVoice, Crashes};
pub(crate) use car_effects::sound::{normalize, secs, OnePole, Rng, SynthClip, SAMPLE_RATE};
use rodio::source::BltFilter;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Corte por encima del cual no se filtra nada: en juego normal el sonido pasa intacto.
pub const NO_CONCUSSION_HZ: f32 = 20_500.0;

fn default_cutoff() -> Arc<AtomicU32> {
    Arc::new(AtomicU32::new(NO_CONCUSSION_HZ.to_bits()))
}

/// Clip con filtro paso bajo de corte vivo para la conmoción por explosiones cercanas.
/// Comparte un único atómico de corte por banco de sonido: cambiarlo afecta al instante a
/// todos los sonidos del mundo que suenan en ese momento (la radio de música va aparte).
#[derive(Asset, TypePath)]
pub struct MuffledClip {
    pub samples: Arc<[f32]>,
    pub cutoff_bits: Arc<AtomicU32>,
}

/// Filtro paso bajo (`BltFilter` de rodio) cuyo corte se relee en cada muestra desde el
/// átomo compartido. En reposo (`NO_CONCUSSION_HZ`) es bypass literal, sin tocar un solo bit.
pub struct LiveLowPass {
    filter: BltFilter<car_effects::sound::SynthDecoder>,
    cutoff_bits: Arc<AtomicU32>,
    applied_hz: u32,
    bypassing: bool,
}

impl Iterator for LiveLowPass {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let bits = self.cutoff_bits.load(Ordering::Relaxed);
        let hz_f = f32::from_bits(bits).clamp(220.0, NO_CONCUSSION_HZ);
        if hz_f >= NO_CONCUSSION_HZ - 50.0 {
            self.bypassing = true;
            self.applied_hz = NO_CONCUSSION_HZ as u32;
            return self.filter.inner_mut().next();
        }
        let hz = hz_f.round() as u32;
        if self.bypassing || hz != self.applied_hz {
            self.filter.to_low_pass_with_q(hz, std::f32::consts::FRAC_1_SQRT_2);
            self.applied_hz = hz;
            self.bypassing = false;
        }
        self.filter.next()
    }
}

impl Source for LiveLowPass {
    fn current_span_len(&self) -> Option<usize> {
        self.filter.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.filter.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.filter.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.filter.total_duration()
    }
}

impl Decodable for MuffledClip {
    type Decoder = LiveLowPass;

    fn decoder(&self) -> Self::Decoder {
        let base = SynthClip { samples: self.samples.clone() };
        LiveLowPass {
            filter: base.decoder().low_pass_with_q(20_000, std::f32::consts::FRAC_1_SQRT_2),
            cutoff_bits: self.cutoff_bits.clone(),
            applied_hz: NO_CONCUSSION_HZ as u32,
            bypassing: true,
        }
    }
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
        WeaponKind::Sniper => {
            // Estampido más seco y grave que el rifle, con cola larga.
            let n = secs(0.85);
            let mut rng = Rng(0x5A1F_3E01);
            let mut crack_lp = OnePole::new(950.0);
            let mut body_lp = OnePole::new(1_400.0);
            let mut tail_lp = OnePole::new(520.0);
            let mut phase = 0.0f32;
            let mut buf = Vec::with_capacity(n);
            for i in 0..n {
                let t = i as f32 / SAMPLE_RATE as f32;
                let white = rng.next();
                let crack = (white - crack_lp.process(white)) * (-t * 55.0).exp() * 1.2;
                let body = body_lp.process(white) * (-t * 19.0).exp() * 2.4;
                let f = 42.0 + 54.0 * (-t * 26.0).exp();
                phase += std::f32::consts::TAU * f / SAMPLE_RATE as f32;
                let thump = phase.sin() * (-t * 15.0).exp() * 1.3;
                let tail = tail_lp.process(rng.next()) * (-t * 4.2).exp() * 2.8;
                buf.push(crack + body + thump + tail);
            }
            fade_ends(&mut buf);
            normalize(&mut buf, 0.92);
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

/// Crujido de estructura que cede: madera y hierro que se quejan (roce
/// intermitente sobre tonos que bajan) y chasquidos sueltos.
fn synth_creak() -> Vec<f32> {
    let n = secs(1.6);
    let mut rng = Rng(0xC4EA_0001);
    let mut lp = OnePole::new(1_900.0);
    let (mut p1, mut p2, mut stick, mut snap) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (t * 9.0).min(1.0) * (-(t - 0.25).max(0.0) * 1.9).exp();
        // Se agarra y se suelta unas 20-45 veces por segundo.
        stick += (24.0 + 20.0 * (t * 5.0).sin()) / SAMPLE_RATE as f32;
        let grip = (1.0 - stick.fract()).powi(3);
        p1 += std::f32::consts::TAU * (168.0 - 46.0 * t) / SAMPLE_RATE as f32;
        p2 += std::f32::consts::TAU * (397.0 - 90.0 * t) / SAMPLE_RATE as f32;
        if rng.next() > 0.99955 {
            snap = 1.0;
        }
        snap *= 0.9965;
        let white = rng.next();
        let tone = (p1.sin() + 0.55 * p2.sin()) * grip;
        buf.push(lp.process((tone * 0.9 + white * grip * 0.5) * env + white * snap * 0.9 * env));
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.8);
    buf
}

/// Retumbo de derrumbe en bucle: masa grave que rueda, con golpes dentro.
/// El volumen lo lleva `rubble_sounds` según lo que esté cayendo.
fn synth_rumble() -> Vec<f32> {
    let fade = secs(0.4);
    let n = secs(4.0) + fade;
    let mut rng = Rng(0x4B1E_0003);
    let (mut low, mut mid) = (OnePole::new(95.0), OnePole::new(620.0));
    let (mut swell, mut hit) = (OnePole::new(2.5), 0.0f32);
    let mut buf = Vec::with_capacity(n);
    for _ in 0..n {
        let white = rng.next();
        let s = (1.0 + swell.process(rng.next()) * 26.0).clamp(0.45, 1.8);
        if rng.next() > 0.9993 {
            hit = 1.0;
        }
        hit *= 0.9988;
        buf.push(low.process(white) * 5.0 * s + mid.process(white) * (0.35 + hit * 1.1) * s);
    }
    let mut buf = make_loop(buf, fade);
    normalize(&mut buf, 0.85);
    buf
}

/// Cascajo: puñado de piedras pequeñas cayendo a la vez.
fn synth_gravel() -> Vec<f32> {
    let n = secs(0.8);
    let mut rng = Rng(0x64A7_0005);
    let mut lp = OnePole::new(4_200.0);
    let mut grain = 0.0f32;
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        if rng.next() > 0.9935 {
            grain = 0.4 + 0.6 * rng.next().abs();
        }
        grain *= 0.984;
        let white = rng.next();
        buf.push((white - 0.7 * lp.process(white)) * grain * (t * 30.0).min(1.0) * (-t * 3.6).exp());
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.75);
    buf
}

/// Buscando emisora: soplido de radio con un silbido que barre y chasquidos.
fn synth_tuning() -> Vec<f32> {
    let n = secs(0.6);
    let mut rng = Rng(0x2AD1_0017);
    let (mut lp, mut hp) = (OnePole::new(3_400.0), OnePole::new(500.0));
    let (mut phase, mut wander) = (0.0f32, 0.0f32);
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let white = lp.process(rng.next());
        let hiss = white - hp.process(white);
        wander += (rng.next() - wander) * 0.002;
        phase += (900.0 + 1_500.0 * (t * 9.0).sin() + 2_500.0 * wander) / SAMPLE_RATE as f32;
        let whistle = (phase * std::f32::consts::TAU).sin() * (-((t - 0.22) / 0.10).powi(2)).exp();
        let crackle = if rng.next() > 0.9992 { rng.next() * 2.0 } else { 0.0 };
        buf.push((hiss * (0.7 + 0.3 * (t * 47.0).sin()) + 0.16 * whistle + crackle) * (1.0 - t / 0.6));
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.7);
    buf
}

/// Sirena: dos tonos que suben y bajan sin cortes, con algo de megafonía. Dos
/// vaivenes enteros de 1,6 s, así que el bucle no se nota.
fn synth_siren() -> Vec<f32> {
    let fade = secs(0.05);
    let n = secs(3.2) + fade;
    let mut horn = OnePole::new(3_200.0);
    let mut phase = 0.0f32;
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let sweep = 0.5 - 0.5 * (std::f32::consts::TAU * t / 1.6).cos();
        phase = (phase + (620.0 + 760.0 * sweep.powf(0.8)) / SAMPLE_RATE as f32).fract();
        let w = phase * std::f32::consts::TAU;
        buf.push(horn.process(w.sin() + 0.42 * (2.0 * w).sin() + 0.30 * (3.0 * w).sin() + 0.12 * (5.0 * w).sin()));
    }
    let mut buf = make_loop(buf, fade);
    normalize(&mut buf, 0.6);
    buf
}

/// Lluvia: siseo con gotas sueltas más cerca. 5 s en bucle.
fn synth_rain() -> Vec<f32> {
    let fade = secs(0.5);
    let n = secs(5.0) + fade;
    let mut rng = Rng(0x4A11_0D05);
    let (mut lo, mut hi, mut body) = (OnePole::new(900.0), OnePole::new(7_500.0), OnePole::new(420.0));
    let (mut drop, mut tone, mut phase) = (0.0f32, 0.0f32, 0.0f32);
    let mut buf = Vec::with_capacity(n);
    for _ in 0..n {
        let white = rng.next();
        let hiss = hi.process(white) - lo.process(white);
        if rng.next() > 0.9988 {
            drop = 0.35 + 0.5 * rng.next().abs();
            tone = 1_400.0 + 2_600.0 * rng.next().abs();
        }
        drop *= 0.9955;
        phase = (phase + tone / SAMPLE_RATE as f32).fract();
        buf.push(hiss + 1.1 * body.process(white) + drop * 0.55 * (phase * std::f32::consts::TAU).sin());
    }
    let mut buf = make_loop(buf, fade);
    normalize(&mut buf, 0.6);
    buf
}

/// Reventón de rueda: estallido seco y el aire que se escapa.
fn synth_burst() -> Vec<f32> {
    let n = secs(0.7);
    let mut rng = Rng(0xB0B5_7001);
    let (mut lp, mut hp) = (OnePole::new(1_500.0), OnePole::new(2_200.0));
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let white = rng.next();
        let crack = lp.process(white) * 2.4 * (-t / 0.028).exp();
        let air = (white - hp.process(white)) * 0.5 * (-t / 0.22).exp() * (t / 0.02).min(1.0);
        buf.push(crack + air);
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.85);
    buf
}

/// Dinero: dos campanillas.
fn synth_coins() -> Vec<f32> {
    let n = secs(0.7);
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let bell = |at: f32, f: f32| {
            let u = t - at;
            if u < 0.0 { 0.0 } else { (std::f32::consts::TAU * f * u).sin() * (-u / 0.16).exp() + 0.4 * (std::f32::consts::TAU * f * 2.76 * u).sin() * (-u / 0.06).exp() }
        };
        buf.push(bell(0.0, 1_318.5) + bell(0.09, 1_975.5));
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.6);
    buf
}

/// Brazo que corta el aire.
fn synth_whoosh() -> Vec<f32> {
    let n = secs(0.2);
    let mut rng = Rng(0x3A17_0055);
    let (mut hi, mut lo) = (OnePole::new(1_900.0), OnePole::new(420.0));
    let mut buf: Vec<f32> = (0..n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let white = rng.next();
            (hi.process(white) - lo.process(white)) * (std::f32::consts::PI * u).sin().powi(2)
        })
        .collect();
    fade_ends(&mut buf);
    normalize(&mut buf, 0.55);
    buf
}

/// Puñetazo: golpe seco y grave con un chasquido corto.
fn synth_punch() -> Vec<f32> {
    let n = secs(0.2);
    let mut rng = Rng(0x7C11_0F0F);
    let mut lp = OnePole::new(1_400.0);
    let mut phase = 0.0f32;
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        phase += std::f32::consts::TAU * (62.0 + 130.0 * (-t * 45.0).exp()) / SAMPLE_RATE as f32;
        buf.push(phase.sin() * (-t * 24.0).exp() + 1.7 * lp.process(rng.next()) * (-t * 60.0).exp());
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.85);
    buf
}

/// Claxon: dos notas a la vez.
fn synth_horn() -> Vec<f32> {
    let n = secs(0.6);
    let mut lp = OnePole::new(2_600.0);
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let reed = |f: f32| (1..=9).map(|k| (std::f32::consts::TAU * f * k as f32 * t).sin() / (k as f32).powf(0.8)).sum::<f32>();
        let env = (t / 0.02).min(1.0) * ((0.6 - t) / 0.05).clamp(0.0, 1.0);
        buf.push(lp.process(reed(415.0) + 0.9 * reed(523.0)) * env);
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.6);
    buf
}

/// Sílaba de una voz: silencio de antes y duración (s), consonante (0 a 1), vocal y tono al
/// empezar y al acabar, respecto al suyo.
type Syllable = (f32, f32, f32, char, f32, f32);

/// «¡Eh!».
const SHOUT: &[Syllable] = &[(0.02, 0.34, 0.15, 'e', 1.5, 1.15)];
const RANT: &[Syllable] = &[(0.02, 0.13, 0.5, 'e', 1.3, 1.4), (0.03, 0.11, 0.2, 'o', 1.35, 1.25), (0.04, 0.15, 0.7, 'a', 1.6, 1.5), (0.06, 0.1, 0.3, 'i', 1.35, 1.3), (0.03, 0.12, 0.6, 'e', 1.3, 1.45), (0.04, 0.3, 0.4, 'a', 1.7, 1.05)];
const PAIN: &[Syllable] = &[(0.01, 0.28, 0.1, 'a', 1.45, 0.85)];
const PLEAD: &[Syllable] = &[(0.02, 0.2, 0.1, 'o', 1.55, 1.7), (0.05, 0.14, 0.5, 'i', 1.6, 1.5), (0.03, 0.14, 0.4, 'a', 1.6, 1.75), (0.03, 0.34, 0.6, 'e', 1.8, 1.2)];
const SCREAM: &[Syllable] = &[(0.01, 0.85, 0.0, 'a', 2.1, 2.5)];

fn voice_s(line: &[Syllable]) -> f32 {
    line.iter().map(|s| s.0 + s.1).sum::<f32>() + 0.05
}

/// Voz inventada: un zumbido como el de la garganta, filtrado por la boca de cada vocal. Se nota que
/// alguien grita, y cómo, pero no dice palabras. Nadie la ha grabado.
fn synth_voice(line: &[Syllable], female: bool) -> Vec<f32> {
    // La boca de una mujer es algo más corta: todo suena más agudo.
    let (base, mouth) = if female { (205.0, 1.16) } else { (118.0, 1.0) };
    let vowel = |v: char| match v {
        'a' => [790.0, 1_300.0, 2_550.0],
        'e' => [500.0, 1_850.0, 2_550.0],
        'i' => [310.0, 2_250.0, 2_950.0],
        'o' => [500.0, 920.0, 2_500.0],
        _ => [340.0, 780.0, 2_400.0],
    };
    let n = secs(voice_s(line));
    let mut buf = vec![0.0f32; n];
    let mut rng = Rng(if female { 0x0F0E_33A1 } else { 0x51D0_7A21 });
    let mut hiss_lp = OnePole::new(2_200.0);
    let (mut phase, mut wobble) = (0.0f32, 0.0f32);
    let mut mem = [[0.0f32; 2]; 3];
    let mut shape = vowel(line[0].3);
    let mut from = 0.0;
    for &(gap, len, consonant, v, start, end) in line {
        from += gap;
        let goal = vowel(v);
        for i in 0..secs(len) {
            let u = i as f32 / secs(len) as f32;
            let at = secs(from) + i;
            if at >= n {
                break;
            }
            wobble += (rng.next() - wobble) * 0.002;
            let pitch = base * (start + (end - start) * u) * (1.0 + 0.6 * wobble + 0.012 * (u * len * 36.0).sin());
            phase = (phase + pitch / SAMPLE_RATE as f32).fract();
            // Se abre despacio y se cierra de golpe.
            let throat = if phase < 0.6 { (std::f32::consts::PI * phase / 0.6).sin() * phase } else { -0.55 * (-(phase - 0.6) * 22.0).exp() };
            let white = rng.next();
            let env = (u / 0.09).min(1.0) * ((1.0 - u) / 0.3).min(1.0);
            let mut out = 0.0;
            for k in 0..3 {
                shape[k] += (goal[k] - shape[k]) * 0.0016;
                let width = [95.0, 120.0, 190.0][k];
                let r = (-std::f32::consts::PI * width / SAMPLE_RATE as f32).exp();
                let turn = std::f32::consts::TAU * shape[k] * mouth / SAMPLE_RATE as f32;
                let y = (throat + 0.05 * white) * (1.0 - r) + 2.0 * r * turn.cos() * mem[k][0] - r * r * mem[k][1];
                mem[k] = [y, mem[k][0]];
                out += y * [1.0, 0.75, 0.4][k];
            }
            let hiss = (white - hiss_lp.process(white)) * consonant * (-u * len * 55.0).exp() * 0.05;
            buf[at] += (out * 9.0).tanh() * env + hiss;
        }
        from += len;
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.75);
    buf
}

/// Base del combate de aura: 16 golpes a 120 por minuto, con bombo grave, palmas y un motivo de
/// dos notas, corta y larga, que va con el «six… seven» del baile. Compuesta aquí, de nadie más.
/// 8 s en bucle: lo que resuena al final sigue sonando al principio.
fn synth_aura_beat() -> Vec<f32> {
    use std::f32::consts::TAU;
    let n = secs(8.0);
    let mut buf = vec![0.0f32; n];
    // Suma `voice(segundos)` desde el instante `at`, dando la vuelta.
    let mut add = |at: f32, len: f32, voice: &mut dyn FnMut(f32) -> f32| {
        let start = secs(at);
        for i in 0..secs(len) {
            let t = i as f32 / SAMPLE_RATE as f32;
            let edges = (t / 0.002).min(1.0) * ((len - t) / 0.02).clamp(0.0, 1.0);
            buf[(start + i) % n] += voice(t) * edges;
        }
    };
    let mut rng = Rng(0x0670_0067);
    // Bajo largo, una nota por compás: la, la, fa, sol.
    let roots = [55.0f32, 55.0, 43.65, 49.0];
    for (bar, root) in roots.into_iter().enumerate() {
        let from = bar as f32 * 2.0;
        for (at, len) in [(0.0, 0.70), (0.75, 0.45), (1.25, 0.65)] {
            // Bombo que cae y se queda en la nota.
            add(from + at, len, &mut |t| {
                let phase = root * t + 3.2 * (1.0 - (-t / 0.035).exp());
                ((TAU * phase).sin() * 1.6).tanh() * (-t / 0.34).exp()
            });
        }
        for beat in [0.5, 1.5] {
            // Palmas: tres casi juntas.
            let (mut low, mut high) = (OnePole::new(900.0), OnePole::new(4_200.0));
            add(from + beat, 0.24, &mut |t| {
                let white = rng.next();
                let burst = [0.0, 0.011, 0.023].iter().filter(|d| t >= **d).map(|d| (-(t - d) / 0.007).exp()).sum::<f32>() + 0.5 * (-t / 0.07).exp();
                (high.process(white) - low.process(white)) * burst * 0.75
            });
        }
        for eighth in 0..8 {
            // Platillo cerrado, con un redoble al acabar cada dos compases.
            let hits: &[f32] = if bar % 2 == 1 && eighth == 7 { &[0.0, 0.0625, 0.125, 0.1875] } else { &[0.0] };
            for late in hits {
                let mut low = OnePole::new(7_000.0);
                add(from + eighth as f32 * 0.25 + late, 0.06, &mut |t| {
                    let white = rng.next();
                    (white - low.process(white)) * (-t / 0.016).exp() * if eighth % 2 == 0 { 0.16 } else { 0.24 }
                });
            }
        }
        // El motivo: «six» arriba, «seven» un poco más, en cada segundo del baile.
        for half in 0..2 {
            let up = [[440.0f32, 523.25], [440.0, 659.25], [349.23, 440.0], [392.0, 493.88]][bar];
            for (k, note) in up.into_iter().enumerate() {
                let mut dark = OnePole::new(2_400.0);
                let len = [0.16, 0.42][k];
                add(from + half as f32 + 0.25 + k as f32 * 0.25, len, &mut |t| {
                    let saw = |f: f32| 2.0 * (f * t).fract() - 1.0;
                    dark.process(saw(note) + 0.8 * saw(note * 1.006) + 0.4 * saw(note * 2.0)) * (-t / (len * 0.55)).exp() * 0.17
                });
            }
        }
    }
    for s in buf.iter_mut() {
        *s = (*s * 0.9).tanh();
    }
    normalize(&mut buf, 0.8);
    buf
}

/// Nota fallada en el minijuego: una cuerda tapada, sin nota.
fn synth_aura_miss() -> Vec<f32> {
    use std::f32::consts::TAU;
    let mut rng = Rng(0x0067_6700);
    let mut dark = OnePole::new(900.0);
    let mut buf: Vec<f32> = (0..secs(0.16))
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let buzz = (TAU * 92.0 * t).sin().signum() * 0.5 + (TAU * 97.5 * t).sin();
            dark.process(buzz + rng.next() * 0.8) * (-t / 0.035).exp() * (t / 0.002).min(1.0) * ((0.16 - t) / 0.02).min(1.0)
        })
        .collect();
    normalize(&mut buf, 0.7);
    buf
}

/// Destello de aura: un soplo que sube y un golpe grave con brillo.
fn synth_aura_flash() -> Vec<f32> {
    use std::f32::consts::TAU;
    let n = secs(1.2);
    let mut rng = Rng(0x6767_6767);
    let (mut low, mut high) = (OnePole::new(500.0), OnePole::new(2_000.0));
    let mut buf = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let white = rng.next();
        high.set_cutoff(1_200.0 + 7_000.0 * (t / 0.16).min(1.0) * (-t / 0.5).exp());
        let air = (high.process(white) - low.process(white)) * (t / 0.05).min(1.0) * (-t / 0.26).exp();
        let boom = (TAU * (46.0 * t + 4.0 * (1.0 - (-t / 0.05).exp()))).sin() * (-t / 0.32).exp();
        let shine: f32 = [1_760.0f32, 2_217.5, 2_637.0, 3_520.0].iter().enumerate().map(|(k, f)| (TAU * f * t).sin() * (-(t - 0.03 * k as f32).max(0.0) / 0.22).exp()).sum();
        buf.push(air * 0.8 + boom * 0.9 + shine * 0.06);
    }
    fade_ends(&mut buf);
    normalize(&mut buf, 0.8);
    buf
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clip {
    Engine,
    Ambience,
    Skid,
    Pistol,
    Rifle,
    Launcher,
    Sniper,
    ExplosionBig,
    ExplosionSmall,
    StepA,
    StepB,
    Creak,
    Rumble,
    Slam,
    KnockA,
    KnockB,
    Gravel,
    Tuning,
    Siren,
    Rain,
    Burst,
    Coins,
    AuraBeat,
    AuraFlash,
    AuraMiss,
    Whoosh,
    Punch,
    Horn,
    // Voces, de hombre y de mujer.
    ShoutMan,
    ShoutWoman,
    RantMan,
    RantWoman,
    PainMan,
    PainWoman,
    PleadMan,
    PleadWoman,
    ScreamMan,
    ScreamWoman,
}

impl Clip {
    const ALL: [Clip; 38] = [
        Clip::Engine,
        Clip::Ambience,
        Clip::Skid,
        Clip::Pistol,
        Clip::Rifle,
        Clip::Launcher,
        Clip::Sniper,
        Clip::ExplosionBig,
        Clip::ExplosionSmall,
        Clip::StepA,
        Clip::StepB,
        Clip::Creak,
        Clip::Rumble,
        Clip::Slam,
        Clip::KnockA,
        Clip::KnockB,
        Clip::Gravel,
        Clip::Tuning,
        Clip::Siren,
        Clip::Rain,
        Clip::Burst,
        Clip::Coins,
        Clip::AuraBeat,
        Clip::AuraFlash,
        Clip::AuraMiss,
        Clip::Whoosh,
        Clip::Punch,
        Clip::Horn,
        Clip::ShoutMan,
        Clip::ShoutWoman,
        Clip::RantMan,
        Clip::RantWoman,
        Clip::PainMan,
        Clip::PainWoman,
        Clip::PleadMan,
        Clip::PleadWoman,
        Clip::ScreamMan,
        Clip::ScreamWoman,
    ];
    fn synth(self) -> Vec<f32> {
        match self {
            Clip::Engine => synth_engine(),
            Clip::Ambience => synth_ambience(),
            Clip::Skid => synth_skid(),
            Clip::Pistol => synth_shot(WeaponKind::Pistol),
            Clip::Rifle => synth_shot(WeaponKind::Rifle),
            Clip::Launcher => synth_shot(WeaponKind::Launcher),
            Clip::Sniper => synth_shot(WeaponKind::Sniper),
            Clip::ExplosionBig => synth_explosion(true),
            Clip::ExplosionSmall => synth_explosion(false),
            Clip::StepA => synth_step(0),
            Clip::StepB => synth_step(1),
            Clip::Creak => synth_creak(),
            Clip::Rumble => synth_rumble(),
            Clip::Slam => synth_slam(),
            Clip::KnockA => synth_knock(0),
            Clip::KnockB => synth_knock(1),
            Clip::Gravel => synth_gravel(),
            Clip::Tuning => synth_tuning(),
            Clip::Siren => synth_siren(),
            Clip::Rain => synth_rain(),
            Clip::Burst => synth_burst(),
            Clip::Coins => synth_coins(),
            Clip::AuraBeat => synth_aura_beat(),
            Clip::AuraFlash => synth_aura_flash(),
            Clip::AuraMiss => synth_aura_miss(),
            Clip::Whoosh => synth_whoosh(),
            Clip::Punch => synth_punch(),
            Clip::Horn => synth_horn(),
            Clip::ShoutMan => synth_voice(SHOUT, false),
            Clip::ShoutWoman => synth_voice(SHOUT, true),
            Clip::RantMan => synth_voice(RANT, false),
            Clip::RantWoman => synth_voice(RANT, true),
            Clip::PainMan => synth_voice(PAIN, false),
            Clip::PainWoman => synth_voice(PAIN, true),
            Clip::PleadMan => synth_voice(PLEAD, false),
            Clip::PleadWoman => synth_voice(PLEAD, true),
            Clip::ScreamMan => synth_voice(SCREAM, false),
            Clip::ScreamWoman => synth_voice(SCREAM, true),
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
            Clip::Sniper => 0.85,
            Clip::ExplosionBig => 2.4,
            Clip::ExplosionSmall => 0.8,
            Clip::StepA | Clip::StepB => 0.14,
            Clip::Creak => 1.6,
            Clip::Rumble => 4.0,
            Clip::Slam => 0.9,
            Clip::KnockA | Clip::KnockB => 0.22,
            Clip::Gravel => 0.8,
            Clip::Tuning => 0.6,
            Clip::Siren => 3.2,
            Clip::Rain => 5.0,
            Clip::Burst | Clip::Coins => 0.7,
            Clip::AuraBeat => 8.0,
            Clip::AuraFlash => 1.2,
            Clip::AuraMiss => 0.16,
            Clip::Whoosh | Clip::Punch => 0.2,
            Clip::Horn => 0.6,
            Clip::ShoutMan | Clip::ShoutWoman => voice_s(SHOUT),
            Clip::RantMan | Clip::RantWoman => voice_s(RANT),
            Clip::PainMan | Clip::PainWoman => voice_s(PAIN),
            Clip::PleadMan | Clip::PleadWoman => voice_s(PLEAD),
            Clip::ScreamMan | Clip::ScreamWoman => voice_s(SCREAM),
        }
    }
}

#[derive(Resource)]
pub struct SoundBank {
    clips: Vec<Handle<SynthClip>>,
    muffled: Vec<Handle<MuffledClip>>,
    cutoff_bits: Arc<AtomicU32>,
    feel_pitch: f32,
    master: f32,
    muted: bool,
    enabled: bool,
}

impl SoundBank {
    #[cfg(test)]
    pub fn silent() -> Self {
        Self { clips: Vec::new(), muffled: Vec::new(), cutoff_bits: default_cutoff(), feel_pitch: 1.0, master: 1.0, muted: true, enabled: true }
    }

    /// Fija el tono global por cámara lenta/hitstop (1,0 = normal) y el corte de conmoción (Hz).
    pub fn set_feel_audio(&mut self, pitch: f32, cutoff_hz: f32) {
        self.feel_pitch = if pitch.is_finite() { pitch.clamp(0.35, 1.5) } else { 1.0 };
        self.cutoff_bits.store(cutoff_hz.clamp(220.0, NO_CONCUSSION_HZ).to_bits(), Ordering::Relaxed);
    }

    pub fn cutoff_hz(&self) -> f32 {
        f32::from_bits(self.cutoff_bits.load(Ordering::Relaxed))
    }
    /// Tono global actual (cámara lenta/hitstop) para los efectos de un solo uso.
    pub fn feel_pitch(&self) -> f32 {
        self.feel_pitch
    }
    /// Atómico compartido del filtro de conmoción, para clips sintetizados propios.
    pub fn cutoff_handle(&self) -> Arc<AtomicU32> {
        self.cutoff_bits.clone()
    }
    /// Volumen general (0 a 1) y si está silenciado.
    pub fn volume(&self) -> (f32, bool) {
        (self.master, self.muted)
    }
    pub fn set_volume(&mut self, volume: f32, muted: bool) {
        (self.master, self.muted) = (volume.clamp(0.0, 1.0), muted);
    }
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
    pub fn play(&self, commands: &mut Commands, clip: Clip, volume: f32, speed: f32) {
        play_oneshot(commands, self, clip, volume, speed);
    }
    /// Ruido de cambiar de emisora.
    pub fn play_tuning(&self, commands: &mut Commands) {
        play_oneshot(commands, self, Clip::Tuning, 0.22, 1.0);
    }
    /// Reventón de una rueda.
    pub fn play_burst(&self, commands: &mut Commands) {
        play_oneshot(commands, self, Clip::Burst, 0.7, 1.0);
    }
    /// Se cobra o se paga algo.
    pub fn play_coins(&self, commands: &mut Commands) {
        play_oneshot(commands, self, Clip::Coins, 0.4, 1.0);
    }
    /// Destello del combate de aura.
    pub fn play_aura(&self, commands: &mut Commands, volume: f32) {
        play_oneshot(commands, self, Clip::AuraFlash, volume, 1.0);
    }
    /// Base del combate de aura, en bucle desde su principio. Quien la pide la quita.
    pub fn start_aura_beat(&self, commands: &mut Commands, volume: f32) -> Option<Entity> {
        self.enabled.then(|| {
            commands
                .spawn((Name::new("sonido: base del combate"), AudioPlayer(self.handle(Clip::AuraBeat)), PlaybackSettings::LOOP.with_volume(Volume::Linear(volume))))
                .id()
        })
    }
    pub fn gain(&self) -> f32 {
        if self.enabled && !self.muted {
            self.master
        } else {
            0.0
        }
    }
    fn handle(&self, clip: Clip) -> Handle<SynthClip> {
        self.clips[clip as usize].clone()
    }

    fn muffled_handle(&self, clip: Clip) -> Handle<MuffledClip> {
        self.muffled[clip as usize].clone()
    }
}

#[derive(Component)]
struct AmbienceLoop;
#[derive(Component)]
struct EngineLoop;
#[derive(Component)]
struct SkidLoop;
#[derive(Component)]
struct RumbleLoop;
#[derive(Component)]
struct SirenLoop;
#[derive(Component)]
struct RainLoop;
/// Efecto de derrumbe que está sonando: cuenta para el tope.
#[derive(Component)]
struct RubbleVoice;
/// Vida máxima de un efecto: sin dispositivo de audio Bevy nunca crea el
/// sink ni despawnea, así que el TTL propio evita acumular entidades.
#[derive(Component)]
struct SoundTtl(f32);

/// Volumen general de fábrica.
pub const DEFAULT_VOLUME: f32 = 0.8;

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
            .map_or(DEFAULT_VOLUME, |v| v.clamp(0.0, 1.0));
        app.add_audio_source::<SynthClip>()
            .add_audio_source::<MuffledClip>()
            .init_resource::<Driving>()
            .add_message::<ShotFired>()
            .add_message::<Explosion>()
            .add_message::<Notice>()
            .insert_resource(SoundBank {
                clips: Vec::new(),
                muffled: Vec::new(),
                cutoff_bits: default_cutoff(),
                feel_pitch: 1.0,
                master,
                muted: std::env::var_os("OC_MUTE").is_some(),
                enabled,
            })
            .init_resource::<RubbleAudio>()
            .add_message::<RubbleHit>()
            .add_message::<Bump>()
            .add_systems(Startup, spawn_loops)
            .add_systems(
                Update,
                (
                    controls,
                    update_loops,
                    warp_oneshot_pitch,
                    outside_loops,
                    footsteps,
                    shots,
                    crashes,
                    explosions.after(crate::weapon::ExplosionSet),
                    rubble_sounds,
                    expire_ttl,
                )
                    .chain(),
            );
    }
}

fn spawn_loops(
    mut commands: Commands,
    mut assets: ResMut<Assets<SynthClip>>,
    mut muffled: ResMut<Assets<MuffledClip>>,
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
    // Comparten el mismo PCM (`Arc<[f32]>`) y el único atómico de corte por conmoción.
    let cutoff_bits = bank.cutoff_bits.clone();
    bank.muffled = bank
        .clips
        .iter()
        .map(|h| {
            let pcm = assets.get(h).map(|c| c.samples.clone()).unwrap_or_else(|| Arc::from(&[][..]));
            muffled.add(MuffledClip { samples: pcm, cutoff_bits: cutoff_bits.clone() })
        })
        .collect();
    if !bank.enabled {
        return;
    }
    let gain = bank.gain();
    commands.spawn((
        Name::new("sonido: ambiente urbano"),
        AmbienceLoop,
        AudioPlayer(bank.muffled_handle(Clip::Ambience)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.16 * gain)),
    ));
    commands.spawn((
        Name::new("sonido: motor"),
        EngineLoop,
        AudioPlayer(bank.muffled_handle(Clip::Engine)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
    commands.spawn((
        Name::new("sonido: retumbo de derrumbe"),
        RumbleLoop,
        AudioPlayer(bank.muffled_handle(Clip::Rumble)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
    commands.spawn((
        Name::new("sonido: derrape"),
        SkidLoop,
        AudioPlayer(bank.muffled_handle(Clip::Skid)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
    commands.spawn((
        Name::new("sonido: sirena"),
        SirenLoop,
        AudioPlayer(bank.muffled_handle(Clip::Siren)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
    commands.spawn((
        Name::new("sonido: lluvia"),
        RainLoop,
        AudioPlayer(bank.muffled_handle(Clip::Rain)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
}

/// Volumen de una sirena a `d` m.
fn siren_level(d: f32) -> f32 {
    0.22 / (1.0 + (d / 26.0).powi(2))
}

/// La sirena se oye según lo cerca que esté la patrulla más próxima, y la lluvia
/// según lo que llueva.
#[allow(clippy::type_complexity)]
fn outside_loops(
    time: Res<Time>,
    paused: Option<Res<crate::hud::Paused>>,
    bank: Res<SoundBank>,
    weather: Option<Res<city_render::weather::Ambience>>,
    slow: Option<Res<crate::boost::SlowMotion>>,
    cam: Query<&Transform, With<crate::player::MainCamera>>,
    patrols: Query<(&Transform, Option<&crate::police::PoliceCar>), Or<(With<crate::police::PoliceCar>, With<crate::roadblock::Barricade>)>>,
    mut siren: Query<&mut AudioSink, (With<SirenLoop>, Without<RainLoop>)>,
    mut rain: Query<&mut AudioSink, (With<RainLoop>, Without<SirenLoop>)>,
    mut now: Local<(f32, f32)>,
) {
    let paused = crate::hud::is_paused(&paused);
    let dt = if paused { 1.0 / 60.0 } else { time.delta_secs().min(0.05) };
    let gain = if paused { 0.0 } else { bank.gain() };
    let near = cam.single().map_or(f32::INFINITY, |c| {
        patrols
            .iter()
            .filter(|(_, p)| p.is_some_and(|p| p.crew > 0 && matches!(p.state, crate::police::CarState::Responding | crate::police::CarState::Deployed)))
            .map(|(t, _)| t.translation.distance(c.translation))
            .fold(f32::INFINITY, f32::min)
    });
    let k = 1.0 - (-dt * 4.0).exp();
    let want = (siren_level(near) * gain, weather.map_or(0.0, |w| w.rain * if w.under_roof { 0.10 } else { 0.30 }) * gain);
    now.0 += (want.0 - now.0) * k;
    now.1 += (want.1 - now.1) * k;
    if let Ok(mut sink) = siren.single_mut() {
        sink.set_volume(Volume::Linear(now.0));
        sink.set_speed(slow.as_ref().map_or(1.0, |s| 0.45 + 0.55 * s.rate) * bank.feel_pitch);
    }
    if let Ok(mut sink) = rain.single_mut() {
        sink.set_volume(Volume::Linear(now.1));
    }
}

/// Velocidad base de un efecto de un solo uso para que el tono de hitstop/cámara lenta
/// se aplique también a los que ya suenan (y vuelvan al tono normal al acabar el efecto).
#[derive(Component)]
pub struct OneShotBaseSpeed(pub f32);

/// Actualiza en vivo el tono de los efectos que siguen sonando: un sonido largo empezado
/// durante un hitstop ya no se queda grave después de volver el reloj a 1,0.
fn warp_oneshot_pitch(bank: Res<SoundBank>, mut q: Query<(&OneShotBaseSpeed, &mut AudioSink)>) {
    for (base, sink) in &mut q {
        let want = (base.0 * bank.feel_pitch).max(0.05);
        sink.set_speed(want);
    }
}

fn play_oneshot(commands: &mut Commands, bank: &SoundBank, clip: Clip, volume: f32, speed: f32) -> Option<Entity> {
    let v = volume * bank.gain();
    if v <= 0.001 {
        return None;
    }
    let speed = speed * bank.feel_pitch;
    let mut e = commands.spawn((
        Name::new("sonido: efecto"),
        OneShotBaseSpeed(speed / bank.feel_pitch.max(0.05)),
        SoundTtl(clip.duration_s() / speed.max(0.1) + 0.6),
        PlaybackSettings::DESPAWN
            .with_volume(Volume::Linear(v.min(1.0)))
            .with_speed(speed),
    ));
    if bank.muffled.is_empty() {
        e.insert(AudioPlayer(bank.handle(clip)));
    } else {
        e.insert(AudioPlayer(bank.muffled_handle(clip)));
    }
    Some(e.id())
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

/// Motor y derrape siguen al coche conducido; el ambiente se agacha un
/// poco al conducir para dejar sitio al motor.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_loops(
    time: Res<Time>,
    paused: Option<Res<crate::hud::Paused>>,
    bank: Res<SoundBank>,
    driving: Res<Driving>,
    slow: Option<Res<crate::boost::SlowMotion>>,
    vehicles: Query<(&Vehicle, &VehicleIntent, &VehicleSpec)>,
    mut ambience: Query<
        &mut AudioSink,
        (With<AmbienceLoop>, Without<EngineLoop>, Without<SkidLoop>),
    >,
    mut engine: Query<&mut AudioSink, (With<EngineLoop>, Without<AmbienceLoop>, Without<SkidLoop>)>,
    mut skid: Query<&mut AudioSink, (With<SkidLoop>, Without<AmbienceLoop>, Without<EngineLoop>)>,
    (mut voice, mut ambience_vol): (Local<CarVoice>, Local<f32>),
) {
    // En pausa los bucles se apagan (el reloj virtual va a 0: se usa un
    // dt fijo para que el suavizado llegue a silencio).
    let paused = crate::hud::is_paused(&paused);
    let dt = if paused { 1.0 / 60.0 } else { time.delta_secs().min(0.05) };
    let gain = if paused { 0.0 } else { bank.gain() };
    let car = driving.0.and_then(|e| vehicles.get(e).ok());

    let [engine_now, skid_now] = voice.follow(dt, gain, slow.as_ref().map_or(1.0, |s| s.rate), car);
    let ambience_target = 0.16 * gain * if car.is_some() { 0.55 } else { 1.0 };
    *ambience_vol += (ambience_target - *ambience_vol) * (1.0 - (-dt * 2.5).exp());

    if let Ok(mut sink) = ambience.single_mut() {
        sink.set_volume(Volume::Linear(*ambience_vol));
    }
    if let Ok(mut sink) = engine.single_mut() {
        let mut tone = engine_now;
        tone.speed *= bank.feel_pitch;
        tone.put(&mut sink);
    }
    if let Ok(mut sink) = skid.single_mut() {
        let mut tone = skid_now;
        tone.speed *= bank.feel_pitch;
        tone.put(&mut sink);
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
    player: Query<&Transform, With<PlayerCharacter>>,
    mut commands: Commands,
    mut counter: Local<u32>,
) {
    let ear = player.single().map_or(Vec3::ZERO, |t| t.translation);
    for shot in reader.read() {
        *counter = counter.wrapping_add(1);
        // Variación de tono mínima y determinista: ráfagas menos robóticas.
        let jitter = 0.97 + ((*counter * 2654435761) % 7) as f32 * 0.01;
        let (clip, volume) = match shot.kind {
            WeaponKind::Pistol => (Clip::Pistol, 0.72),
            WeaponKind::Rifle => (Clip::Rifle, 0.88),
            WeaponKind::Launcher => (Clip::Launcher, 0.85),
            WeaponKind::Sniper => (Clip::Sniper, 0.95),
        };
        let near = shot.from.map_or(1.0, |p| 0.85 / (1.0 + (p.distance(ear) / 22.0).powi(2)));
        play_oneshot(&mut commands, &bank, clip, volume * near, jitter);
    }
}

/// Volumen de un choque a `d` m.
fn crash_level(d: f32) -> f32 {
    1.0 / (1.0 + (d / 20.0).powi(2))
}

/// Los choques de los coches, con el mismo golpe que en car-editor. El propio se oye entero.
fn crashes(
    time: Res<Time<Real>>,
    bank: Res<SoundBank>,
    driving: Res<Driving>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut bumps: MessageReader<Bump>,
    mut commands: Commands,
    mut crashes: Local<Crashes>,
) {
    let ear = player.single().map_or(Vec3::ZERO, |t| t.translation);
    for bump in crashes.hear(time.delta_secs(), bumps.read().copied()) {
        let near = if driving.0 == Some(bump.car) { 1.0 } else { crash_level(bump.at.distance(ear)) };
        let (dry, dull) = car_effects::sound::hit(bump.push_ms);
        let which = if crashes.heard.is_multiple_of(2) { Clip::KnockA } else { Clip::KnockB };
        for (clip, tone) in std::iter::once((which, dry)).chain(dull.map(|t| (Clip::Slam, t))) {
            // De lejos no merece la pena.
            if tone.volume * near > 0.012 {
                play_oneshot(&mut commands, &bank, clip, tone.volume * near, tone.speed);
            }
        }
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

/// Ajustes del sonido de derrumbe.
#[derive(Resource, Debug, Clone)]
pub struct RubbleAudio {
    /// Golpes y crujidos sonando a la vez, como mucho.
    pub max_voices: usize,
    /// Golpes nuevos por fotograma, como mucho.
    pub per_frame: usize,
    /// Los golpes a menos de esto (m) en un fotograma suenan como uno.
    pub group_m: f32,
    /// Distancia (m) a la que un golpe suena a la mitad.
    pub half_m: f32,
    /// Volumen del retumbo con mucho material cayendo.
    pub rumble: f32,
}

impl Default for RubbleAudio {
    fn default() -> Self {
        Self { max_voices: 18, per_frame: 4, group_m: 4.0, half_m: 20.0, rumble: 0.75 }
    }
}

/// Golpes juntados en un punto.
#[derive(Debug, Clone, Copy)]
struct Knock {
    pos: Vec3,
    /// Energía sumada (J).
    energy: f32,
    /// Masa del trozo más pesado (kg).
    mass: f32,
}

/// Junta los golpes cercanos y deja primero los más fuertes.
fn group_hits<'a>(hits: impl Iterator<Item = &'a RubbleHit>, group_m: f32) -> Vec<Knock> {
    let mut cells: std::collections::BTreeMap<[i32; 3], Knock> = Default::default();
    for h in hits {
        let pos = Vec3::from_array(h.pos);
        let energy = 0.5 * h.mass_kg * h.speed * h.speed;
        let k = cells.entry((pos / group_m).floor().as_ivec3().to_array()).or_insert(Knock { pos, energy: 0.0, mass: 0.0 });
        k.energy += energy;
        if h.mass_kg > k.mass {
            (k.mass, k.pos) = (h.mass_kg, pos);
        }
    }
    let mut out: Vec<Knock> = cells.into_values().collect();
    out.sort_by(|a, b| b.energy.total_cmp(&a.energy));
    out
}

/// Sonido, volumen y tono de un golpe a `dist` metros: más fuerte con más
/// energía, más grave con más masa y más flojo de lejos.
fn knock_sound(k: &Knock, dist: f32, half_m: f32, roll: f32) -> (Clip, f32, f32) {
    let clip = if k.mass > 250.0 {
        Clip::Slam
    } else if k.mass < 12.0 {
        Clip::Gravel
    } else if roll < 0.5 {
        Clip::KnockA
    } else {
        Clip::KnockB
    };
    // 50 J apenas se oye; 100 kJ (un forjado) va a tope.
    let loud = ((k.energy.max(1.0).log10() - 1.4) / 3.6).clamp(0.04, 1.0);
    let base: f32 = if clip == Clip::Slam { 900.0 } else { 60.0 };
    let pitch = (base / k.mass.max(1.0)).powf(0.16).clamp(0.62, 1.5) * (0.94 + 0.12 * roll);
    (clip, loud * 0.85 / (1.0 + (dist / half_m).powi(2)), pitch)
}

/// Retumbo (0..1) para una potencia de caída, en W (energía por segundo).
fn rumble_level(watts: f32) -> f32 {
    ((watts.max(1.0).log10() - 3.6) / 2.4).clamp(0.0, 1.0)
}

#[derive(Default)]
struct RubbleState {
    pending: Vec<(f32, Clip, f32, f32)>,
    watts: f32,
    level: f32,
    creak_in: f32,
    count: u32,
    /// Para la escena de prueba: reloj, golpes y crujidos desde la última línea.
    log: (f32, u32, u32),
}

/// Capas del derrumbe: crujido de lo que cede, retumbo mientras cae y golpes
/// contra el suelo, con el retraso del sonido por distancia.
#[allow(clippy::too_many_arguments)]
fn rubble_sounds(
    time: Res<Time>,
    paused: Option<Res<crate::hud::Paused>>,
    cfg: Res<RubbleAudio>,
    bank: Res<SoundBank>,
    mut hits: MessageReader<RubbleHit>,
    giving: Query<&Collapsing, Added<Collapsing>>,
    voices: Query<(), With<RubbleVoice>>,
    player: Query<&Transform, With<PlayerCharacter>>,
    mut rumble: Query<&mut AudioSink, With<RumbleLoop>>,
    mut commands: Commands,
    test: Option<Res<crate::diag::EscenaPrueba>>,
    mut st: Local<RubbleState>,
) {
    let st = &mut *st;
    let dt = time.delta_secs();
    let ear = player.single().map_or(Vec3::ZERO, |t| t.translation);
    let mut roll = || {
        st.count = st.count.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (st.count >> 8) as f32 / (1 << 24) as f32
    };
    let near = |d: f32| 1.0 / (1.0 + (d / cfg.half_m).powi(2));
    // Crujido: la pieza más cercana de las que empiezan a ceder solas.
    st.creak_in -= dt;
    let creak = giving.iter().filter(|c| !c.blast).map(|c| Vec3::from_array(c.pivot_world).distance(ear)).min_by(f32::total_cmp);
    if let Some(d) = creak
        && st.creak_in <= 0.0
    {
        st.log.2 += 1;
        st.creak_in = 0.35 + 0.3 * roll();
        st.pending.push((d / 343.0, Clip::Creak, 0.6 * near(d), 0.72 + 0.5 * roll()));
    }
    let groups = group_hits(hits.read(), cfg.group_m);
    let heard: f32 = groups.iter().map(|k| k.energy * near(k.pos.distance(ear))).sum();
    for k in groups.iter().take(cfg.per_frame) {
        let d = k.pos.distance(ear);
        let (clip, volume, pitch) = knock_sound(k, d, cfg.half_m, roll());
        if volume > 0.012 {
            st.log.1 += 1;
            st.pending.push(((d / 343.0).min(1.2), clip, volume, pitch));
        }
    }
    // Retumbo: sube enseguida y se apaga en un par de segundos.
    if dt > 0.0 {
        st.watts += (heard / dt - st.watts) * (1.0 - (-dt * 5.0).exp());
    }
    let want = rumble_level(st.watts);
    let rate = if want > st.level { 9.0 } else { 1.3 };
    st.level += (want - st.level) * (1.0 - (-dt * rate).exp());
    if let Ok(mut sink) = rumble.single_mut() {
        let on = if crate::hud::is_paused(&paused) { 0.0 } else { bank.gain() };
        sink.set_volume(Volume::Linear(st.level * cfg.rumble * on));
        sink.set_speed(0.85 + 0.25 * st.level);
    }
    st.log.0 += dt;
    if test.is_some() && st.log.0 > 0.25 {
        if st.level > 0.02 || st.log.1 + st.log.2 > 0 {
            info!("sonido: retumbo {:.2}, golpes {}, crujidos {}, voces {}", st.level * cfg.rumble, st.log.1, st.log.2, voices.iter().count());
        }
        st.log = (0.0, 0, 0);
    }
    let mut free = cfg.max_voices.saturating_sub(voices.iter().count());
    st.pending.retain_mut(|(wait, clip, volume, pitch)| {
        *wait -= dt;
        if *wait > 0.0 {
            return true;
        }
        if free > 0
            && let Some(e) = play_oneshot(&mut commands, &bank, *clip, *volume, *pitch)
        {
            free -= 1;
            commands.entity(e).insert(RubbleVoice);
        }
        false
    });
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

    /// `OC_SONIDOS=<carpeta>`: deja ahí cada sonido (f32, mono, 44,1 kHz) para montar el tráiler.
    #[test]
    #[ignore = "solo escribe ficheros: lo llama tools/trailer/rueda.py --sonidos"]
    fn manual_export_clips() {
        let to = std::path::PathBuf::from(std::env::var("OC_SONIDOS").expect("OC_SONIDOS"));
        std::fs::create_dir_all(&to).unwrap();
        for clip in Clip::ALL {
            let raw: Vec<u8> = clip.synth().iter().flat_map(|s| s.to_le_bytes()).collect();
            std::fs::write(to.join(format!("{clip:?}.f32")), raw).unwrap();
        }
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
        for clip in [Clip::Engine, Clip::Ambience, Clip::Skid, Clip::Rumble, Clip::AuraBeat] {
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

    fn hit(x: f32, mass_kg: f32, speed: f32) -> RubbleHit {
        RubbleHit { pos: [x, 0.5, 0.5], speed, mass_kg, color: [0.5; 3], whole: false }
    }

    #[test]
    fn knocks_follow_mass_speed_and_distance() {
        let k = |mass: f32, speed: f32| Knock { pos: Vec3::ZERO, energy: 0.5 * mass * speed * speed, mass };
        let s = |k: Knock, d: f32| knock_sound(&k, d, 20.0, 0.3);
        assert_eq!(s(k(3000.0, 9.0), 5.0).0, Clip::Slam);
        assert_eq!(s(k(60.0, 6.0), 5.0).0, Clip::KnockA);
        assert_eq!(s(k(5.0, 6.0), 5.0).0, Clip::Gravel);
        assert!(s(k(60.0, 9.0), 5.0).1 > s(k(60.0, 3.0), 5.0).1, "más rápido, más fuerte");
        assert!(s(k(60.0, 9.0), 5.0).1 > s(k(60.0, 9.0), 60.0).1 * 4.0, "más lejos, más flojo");
        assert!(s(k(200.0, 5.0), 5.0).2 < s(k(15.0, 5.0), 5.0).2, "más masa, más grave");
    }

    #[test]
    fn close_hits_sound_as_one() {
        let hits = [hit(0.5, 20.0, 5.0), hit(1.5, 300.0, 8.0), hit(30.0, 20.0, 5.0)];
        let g = group_hits(hits.iter(), 4.0);
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].mass, 300.0, "manda el más fuerte");
        assert!(g[0].energy > 0.5 * 300.0 * 64.0);
    }

    #[test]
    fn rumble_needs_a_real_collapse() {
        assert_eq!(rumble_level(500.0), 0.0);
        assert!(rumble_level(2.0e5) > 0.6);
    }

    #[test]
    fn simultaneous_rubble_voices_are_capped() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), bevy::audio::AudioPlugin::default()))
            .add_plugins(SoundPlugin { enabled: true });
        app.world_mut().resource_mut::<SoundBank>().muted = false;
        app.world_mut().resource_mut::<SoundBank>().master = 0.8;
        app.update();
        for frame in 0..40 {
            for i in 0..60 {
                app.world_mut().write_message(hit((i * 5 + frame) as f32 * 0.3, 80.0, 7.0));
            }
            app.update();
        }
        let n = app.world_mut().query_filtered::<(), With<RubbleVoice>>().iter(app.world()).count();
        let max = app.world().resource::<RubbleAudio>().max_voices;
        assert!(n > 0 && n <= max, "{n} voces, tope {max}");
    }

    /// El choque propio suena una vez; el de otro coche, según lo lejos que esté.
    #[test]
    fn a_car_crash_sounds_once_and_fades_with_distance() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), bevy::audio::AudioPlugin::default()))
            .add_plugins(SoundPlugin { enabled: true });
        app.world_mut().resource_mut::<SoundBank>().set_volume(0.8, false);
        app.update();
        let (mine, other) = (app.world_mut().spawn_empty().id(), app.world_mut().spawn_empty().id());
        app.world_mut().resource_mut::<Driving>().0 = Some(mine);
        let mut crash = |car: Entity, x: f32| {
            let old: Vec<Entity> = app.world_mut().query_filtered::<Entity, With<SoundTtl>>().iter(app.world()).collect();
            for e in old {
                app.world_mut().despawn(e);
            }
            for _ in 0..3 {
                app.world_mut().write_message(Bump { car, at: Vec3::X * x, push_ms: 10.0 });
                app.update();
            }
            let mut q = app.world_mut().query_filtered::<&PlaybackSettings, With<SoundTtl>>();
            q.iter(app.world()).map(|p| p.volume.to_linear()).collect::<Vec<_>>()
        };
        let own = crash(mine, 500.0);
        assert_eq!(own.len(), 2, "golpe seco y sordo, una vez: {own:?}");
        let near = crash(other, 20.0);
        assert!(near.len() == 2 && near[0] < own[0] * 0.6, "{near:?}");
        assert!(crash(other, 900.0).is_empty(), "a 900 m no se oye");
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

#[cfg(test)]
mod feel_audio_tests {
    use super::*;

    #[test]
    fn muffled_clip_is_bit_transparent_at_rest_and_filters_during_concussion() {
        let cutoff_bits = default_cutoff();
        // Tono agudo de 7 kHz a 44,1 kHz (0,5 s).
        let n = (SAMPLE_RATE as f32 * 0.5) as usize;
        let samples: Arc<[f32]> = (0..n)
            .map(|i| (i as f32 * std::f32::consts::TAU * 7000.0 / SAMPLE_RATE as f32).sin() * 0.5)
            .collect();
        let clip = MuffledClip { samples: samples.clone(), cutoff_bits: cutoff_bits.clone() };

        let mut rest = clip.decoder();
        let first: Vec<f32> = rest.by_ref().take(n).collect();
        assert_eq!(first.len(), n);
        let max_diff = first.iter().zip(samples.iter()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(max_diff < 1e-6, "en reposo pasa intacto, diff máx {max_diff}");

        // Con corte a 400 Hz el tono de 7 kHz queda muy atenuado tras el transitorio inicial.
        cutoff_bits.store(400.0_f32.to_bits(), Ordering::Relaxed);
        let mut low = clip.decoder();
        let tail: Vec<f32> = low.by_ref().skip(n / 4).take(n / 4).collect();
        let rms = (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt();
        let input_rms = (samples[n / 4..n / 2].iter().map(|x| x * x).sum::<f32>() / (n / 4) as f32).sqrt();
        assert!(rms < input_rms * 0.15, "7 kHz con corte a 400 Hz cae fuerte: rms {rms} vs entrada {input_rms}");
    }

    #[test]
    fn bank_exposes_live_pitch_and_shared_cutoff_handle() {
        let mut bank = SoundBank::silent();
        bank.set_feel_audio(0.65, 900.0);
        assert!((bank.feel_pitch() - 0.65).abs() < 1e-6);
        let handle = bank.cutoff_handle();
        assert_eq!(f32::from_bits(handle.load(Ordering::Relaxed)), 900.0);
        assert!((bank.cutoff_hz() - 900.0).abs() < 1e-3);
        bank.set_feel_audio(1.0, NO_CONCUSSION_HZ);
        assert_eq!(f32::from_bits(handle.load(Ordering::Relaxed)), bank.cutoff_hz());
    }
}

