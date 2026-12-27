//! La música del minijuego de aura, tocada por el juego con los datos de la canción. Son dos pistas
//! pegadas: la base, que suena siempre, y la melodía, que son las notas que caen y calla cuando se
//! falla ([`Track::lead_on`]).

use crate::sound::{normalize, secs, OnePole, Rng, SAMPLE_RATE};
use bevy::audio::{ChannelCount, Decodable, SampleRate, Source};
use bevy::prelude::*;
use city_proto::songs::{Chord, Level, Song, BEATS_PER_BAR};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Compases de entrada, antes de la primera nota, y de salida.
const LEAD_IN_BARS: usize = 2;
const TAIL_BARS: usize = 1;

/// Lo que suena antes del segundo 0 de la canción.
pub fn lead_in_s(song: &Song) -> f32 {
    (LEAD_IN_BARS * BEATS_PER_BAR) as f32 * song.beat_s()
}

#[derive(Asset, TypePath, Clone)]
pub struct Track {
    base: Arc<[f32]>,
    lead: Arc<[f32]>,
    pub lead_on: Arc<AtomicBool>,
}

pub struct TrackDecoder {
    track: Track,
    level: f32,
    pos: usize,
}

impl Iterator for TrackDecoder {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let base = *self.track.base.get(self.pos)?;
        let want = f32::from(self.track.lead_on.load(Ordering::Relaxed));
        // Entra y sale en un par de centésimas, sin chasquidos.
        self.level += (want - self.level) * 0.0025;
        let out = base + self.track.lead[self.pos] * self.level;
        self.pos += 1;
        Some(out)
    }
}

impl Source for TrackDecoder {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.track.base.len() - self.pos)
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).expect("mono")
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(SAMPLE_RATE).expect("44,1 kHz")
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(self.track.base.len() as f32 / SAMPLE_RATE as f32))
    }
}

impl Decodable for Track {
    type Decoder = TrackDecoder;
    fn decoder(&self) -> TrackDecoder {
        TrackDecoder { track: self.clone(), level: 1.0, pos: 0 }
    }
}

/// Frecuencia a `semis` semitonos de un la de `la` Hz.
fn note(la: f32, semis: i32) -> f32 {
    la * (semis as f32 / 12.0).exp2()
}

/// Lo que toca cada tecla: las notas del acorde, de abajo arriba.
fn lane_note(chord: Chord, lane: usize) -> i32 {
    chord.root + [0, if chord.minor { 3 } else { 4 }, 7, 12][lane]
}

fn saw(phase: f32) -> f32 {
    2.0 * phase.fract() - 1.0
}

/// Suma `voice(segundos)` desde el segundo `at`.
fn add(buf: &mut [f32], at: f32, len: f32, mut voice: impl FnMut(f32) -> f32) {
    let start = secs(at);
    for (i, out) in buf.iter_mut().skip(start).take(secs(len)).enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        *out += voice(t) * (t / 0.002).min(1.0) * ((len - t) / 0.02).clamp(0.0, 1.0);
    }
}

pub fn play(song: &Song, level: &Level) -> Track {
    use std::f32::consts::TAU;
    let beat = song.beat_s();
    let bar_s = beat * BEATS_PER_BAR as f32;
    let bars = level.bars + LEAD_IN_BARS + TAIL_BARS;
    let n = secs(bars as f32 * bar_s);
    let (mut base, mut lead) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut rng = Rng(0x0670_0067);
    let chord_at = |bar: usize| song.chords[bar % song.chords.len()];
    let mut clap = |buf: &mut [f32], at: f32| {
        let (mut low, mut high) = (OnePole::new(900.0), OnePole::new(4_200.0));
        add(buf, at, 0.24, |t| {
            let white = rng.next();
            let burst = [0.0, 0.011, 0.023].iter().filter(|d| t >= **d).map(|d| (-(t - d) / 0.007).exp()).sum::<f32>() + 0.5 * (-t / 0.07).exp();
            (high.process(white) - low.process(white)) * burst * 0.62
        });
    };
    let mut rng = Rng(0x6767_0001);
    let mut hat = |buf: &mut [f32], at: f32, loud: f32| {
        let mut low = OnePole::new(7_000.0);
        add(buf, at, 0.06, |t| {
            let white = rng.next();
            (white - low.process(white)) * (-t / 0.016).exp() * loud
        });
    };
    let kick = |buf: &mut [f32], at: f32, len: f32, root: f32| {
        add(buf, at, len, |t| {
            let phase = root * t + 3.2 * (1.0 - (-t / 0.035).exp());
            ((TAU * phase).sin() * 1.6).tanh() * (-t / 0.34).exp() * 0.85
        })
    };
    let pad = |buf: &mut [f32], at: f32, len: f32, chord: Chord, loud: f32| {
        for lane in 0..3 {
            let f = note(220.0, lane_note(chord, lane));
            let mut dark = OnePole::new(700.0);
            add(buf, at, len, |t| dark.process(saw(f * t) + saw(f * 1.004 * t + 0.3)) * loud * (t / 0.12).min(1.0) * ((len - t) / 0.25).clamp(0.0, 1.0));
        }
    };
    // Entrada: el acorde solo y, en el último compás, cuatro palmas para coger el paso.
    for bar in 0..LEAD_IN_BARS {
        pad(&mut base, bar as f32 * bar_s, bar_s, chord_at(0), 0.10);
    }
    for k in 0..BEATS_PER_BAR {
        clap(&mut base, (LEAD_IN_BARS - 1) as f32 * bar_s + k as f32 * beat);
    }
    let from = lead_in_s(song);
    for bar in 0..level.bars {
        let at = from + bar as f32 * bar_s;
        let chord = chord_at(bar);
        let root = note(55.0, chord.root);
        // Los cuatro primeros compases van más vacíos; el último de cada cuatro, con redoble.
        let (calm, last) = (bar < 4, bar % 4 == 3);
        for (on, len) in [(0.0, 1.4), (1.5, 0.9), (2.5, 1.3)] {
            if !calm || on != 1.5 {
                kick(&mut base, at + on * beat, len * beat, root);
            }
        }
        clap(&mut base, at + beat);
        clap(&mut base, at + 3.0 * beat);
        for half in 0..8 {
            let when = at + half as f32 * beat / 2.0;
            if last && half == 7 {
                (0..4).for_each(|k| hat(&mut base, when + k as f32 * beat / 8.0, 0.2));
            } else if !calm || half % 2 == 0 {
                hat(&mut base, when, if half % 2 == 0 { 0.13 } else { 0.2 });
            }
        }
        pad(&mut base, at, bar_s, chord, if calm { 0.07 } else { 0.09 });
    }
    let end = from + level.bars as f32 * bar_s;
    kick(&mut base, end, 1.2, note(55.0, chord_at(0).root));
    clap(&mut base, end);
    pad(&mut base, end, bar_s, chord_at(0), 0.10);
    // La melodía: cada nota que cae, con el sonido del «six seven» de la plaza.
    for (i, n) in level.notes.iter().enumerate() {
        let chord = chord_at(n.beat as usize / BEATS_PER_BAR);
        let f = note(440.0, lane_note(chord, n.lane));
        let next = level.notes[i + 1..].iter().find(|o| o.beat > n.beat).map_or(2.0, |o| o.beat - n.beat) * beat;
        let (len, fade) = if n.len > 0.0 { (n.len * beat, 4.0) } else { (next.clamp(0.14, 0.42), 0.2) };
        let mut dark = OnePole::new(2_600.0);
        add(&mut lead, from + n.beat * beat, len, |t| {
            let bend = 1.0 + if n.len > 0.0 { 0.004 * (TAU * 5.5 * t).sin() * (t / 0.3).min(1.0) } else { 0.0 };
            dark.process(saw(f * bend * t) + 0.8 * saw(f * 1.006 * t) + 0.4 * saw(f * 2.0 * t)) * (-t / fade).exp() * 0.19
        });
    }
    // Las dos al mismo volumen de conjunto: juntas no pasan del tope.
    base.iter_mut().for_each(|s| *s = (*s * 0.9).tanh());
    let peak = base.iter().zip(&lead).fold(1e-6f32, |m, (a, b)| m.max(a.abs() + b.abs()));
    let mix = base.iter().fold(1e-6f32, |m, a| m.max(a.abs())) / peak * 0.9;
    let gain = mix / base.iter().fold(1e-6f32, |m, a| m.max(a.abs()));
    normalize(&mut base, mix);
    lead.iter_mut().for_each(|s| *s *= gain);
    Track { base: base.into(), lead: lead.into(), lead_on: Arc::new(AtomicBool::new(true)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minigames::rules::tests::song;

    fn loud(buf: &[f32]) -> f32 {
        (buf.iter().map(|s| s * s).sum::<f32>() / buf.len() as f32).sqrt()
    }

    #[test]
    fn the_melody_is_where_the_notes_are() {
        let song = song();
        for level in &song.levels {
            let track = play(&song, level);
            assert_eq!(track.base.len(), track.lead.len());
            assert!(track.base.iter().zip(track.lead.iter()).all(|(a, b)| (a + b).abs() <= 1.0));
            let from = lead_in_s(&song);
            let at = |s: f32| secs(from + s);
            assert!(track.lead[..at(0.0) - 1].iter().all(|s| *s == 0.0), "la melodía empieza con la primera nota");
            for n in &level.notes {
                let s = n.beat * song.beat_s();
                assert!(loud(&track.lead[at(s)..at(s + 0.1)]) > 0.03, "nota muda en el golpe {}", n.beat);
            }
        }
    }

    #[test]
    fn failing_silences_the_melody_but_not_the_beat() {
        let song = song();
        let track = play(&song, &song.levels[2]);
        let from = secs(lead_in_s(&song) + 16.0);
        let hear = |on: bool| {
            let track = Track { lead_on: Arc::new(AtomicBool::new(on)), ..track.clone() };
            track.decoder().skip(from).take(secs(4.0)).collect::<Vec<f32>>()
        };
        let (with, without) = (hear(true), hear(false));
        assert!(loud(&without) > 0.05 && without.iter().zip(&track.base[from..]).all(|(a, b)| (a - b).abs() < 1e-3));
        assert!(with.iter().zip(&without).map(|(a, b)| (a - b).powi(2)).sum::<f32>() > 1.0);
    }
}
