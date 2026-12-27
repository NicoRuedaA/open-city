//! Reglas del minijuego de aura: qué vale cada nota, la racha y lo que lleva el rival. Sin pantalla
//! ni sonido, para poder probarlas solas.

use city_proto::songs::{Level, Song, LANES};

/// Margen para clavar una nota y para darla por buena (s), antes o después de su momento.
pub const PERFECT_S: f32 = 0.055;
pub const GOOD_S: f32 = 0.125;
/// Aura de una nota clavada, de una buena y de cada trozo de nota larga.
const PERFECT: u32 = 134;
const GOOD: u32 = 67;
const HOLD: u32 = 67;
/// Cada cuánto paga una nota larga, y cuánto antes de su final se puede soltar (s).
const HOLD_EVERY_S: f32 = 0.25;
const LET_GO_S: f32 = 0.15;
/// Notas seguidas para subir de multiplicador, hasta ×4.
pub const STREAK_STEP: u32 = 10;
pub const MAX_TIMES: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Perfect,
    Good,
    Miss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Waiting,
    Holding,
    Hit,
    Missed,
}

/// Nota con sus tiempos en segundos.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beat {
    pub lane: usize,
    pub at: f32,
    pub len: f32,
    pub state: State,
    /// Trozos ya cobrados, si es larga.
    paid: u32,
}

/// Una partida. El segundo 0 es el primer compás de la canción.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Round {
    pub notes: Vec<Beat>,
    pub aura: u32,
    pub streak: u32,
    pub best_streak: u32,
    pub hits: u32,
    pub misses: u32,
    /// Lo que gana quien no falla ninguna: (segundo, aura que lleva).
    perfect: Vec<(f32, u32)>,
    rival_share: f32,
    pub length_s: f32,
}

impl Round {
    pub fn new(song: &Song, level: &Level) -> Self {
        let beat = song.beat_s();
        let notes = level.notes.iter().map(|n| Beat { lane: n.lane, at: n.beat * beat, len: n.len * beat, state: State::Waiting, paid: 0 }).collect();
        let mut round = Self { notes, rival_share: level.rival_share, length_s: (level.bars * city_proto::songs::BEATS_PER_BAR) as f32 * beat, ..Default::default() };
        // El rival saca una parte de lo que sacaría alguien perfecto, así que se juega una así.
        let mut ideal = round.clone();
        let mut t = -1.0;
        while t < round.length_s + 1.0 {
            let due: Vec<usize> = ideal.notes.iter().filter(|n| n.state == State::Waiting && n.at <= t).map(|n| n.lane).collect();
            due.into_iter().for_each(|lane| {
                ideal.press(lane, t);
            });
            ideal.advance(t);
            if round.perfect.last().is_none_or(|p| p.1 != ideal.aura) {
                round.perfect.push((t, ideal.aura));
            }
            t += 0.01;
        }
        round
    }

    pub fn times(&self) -> u32 {
        (1 + self.streak / STREAK_STEP).min(MAX_TIMES)
    }

    /// Lo que llevaría a estas alturas quien no falla ninguna.
    fn ideal(&self, t: f32) -> u32 {
        self.perfect.iter().take_while(|p| p.0 <= t).last().map_or(0, |p| p.1)
    }
    /// Aura del rival: siempre múltiplo de 67.
    pub fn rival(&self, t: f32) -> u32 {
        (self.ideal(t) as f32 * self.rival_share / 67.0) as u32 * 67
    }
    pub fn wins(&self) -> bool {
        self.aura > self.rival(f32::INFINITY)
    }
    /// Parte de las notas acertadas.
    pub fn share(&self) -> f32 {
        self.hits as f32 / self.notes.len().max(1) as f32
    }

    fn miss(&mut self) {
        self.streak = 0;
    }

    /// Se pulsa una tecla en el segundo `t`. `None` si todavía no ha empezado a caer nada.
    pub fn press(&mut self, lane: usize, t: f32) -> Option<Verdict> {
        let near = self.notes.iter_mut().filter(|n| n.lane == lane && n.state == State::Waiting && (n.at - t).abs() <= GOOD_S).min_by(|a, b| (a.at - t).abs().total_cmp(&(b.at - t).abs()));
        let Some(note) = near else {
            // Antes de la primera nota se puede tantear.
            if self.notes.first().is_none_or(|n| t < n.at - GOOD_S) {
                return None;
            }
            self.miss();
            return Some(Verdict::Miss);
        };
        note.state = if note.len > 0.0 { State::Holding } else { State::Hit };
        let clean = (note.at - t).abs() <= PERFECT_S;
        self.aura += if clean { PERFECT } else { GOOD } * self.times();
        self.hits += 1;
        self.streak += 1;
        self.best_streak = self.best_streak.max(self.streak);
        Some(if clean { Verdict::Perfect } else { Verdict::Good })
    }

    /// Soltar pronto una nota larga pierde lo que quedaba, pero no la racha.
    pub fn release(&mut self, lane: usize, t: f32) {
        self.pay(t);
        for n in self.notes.iter_mut().filter(|n| n.lane == lane && n.state == State::Holding) {
            n.state = State::Hit;
            // Lo que falta deja de verse.
            if t < n.at + n.len - LET_GO_S {
                n.len = (t - n.at).max(0.0);
            }
        }
    }

    fn pay(&mut self, t: f32) {
        let times = self.times();
        for n in self.notes.iter_mut().filter(|n| n.state == State::Holding) {
            let due = (((t - n.at).min(n.len) + 1e-3) / HOLD_EVERY_S).max(0.0) as u32;
            self.aura += due.saturating_sub(n.paid) * HOLD * times;
            n.paid = n.paid.max(due);
        }
    }

    /// Lleva la partida hasta `t` y dice qué teclas han dejado escapar una nota.
    pub fn advance(&mut self, t: f32) -> [bool; LANES.len()] {
        self.pay(t);
        let mut lost = [false; LANES.len()];
        for n in &mut self.notes {
            match n.state {
                State::Waiting if t > n.at + GOOD_S => {
                    n.state = State::Missed;
                    lost[n.lane] = true;
                    self.misses += 1;
                }
                State::Holding if t >= n.at + n.len => n.state = State::Hit,
                _ => {}
            }
        }
        if lost.contains(&true) {
            self.miss();
        }
        lost
    }

    pub fn holding(&self, lane: usize) -> bool {
        self.notes.iter().any(|n| n.lane == lane && n.state == State::Holding)
    }
}

/// Lo que se dice al acabar.
pub fn grade(share: f32) -> &'static str {
    match share {
        s if s >= 1.0 => "AURA INFINITA",
        s if s >= 0.9 => "MUCHÍSIMA AURA",
        s if s >= 0.7 => "MUCHA AURA",
        s if s >= 0.45 => "ALGO DE AURA",
        _ => "AURA BAJO CERO",
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn song() -> Song {
        Song::from_toml("seis_siete", include_str!("../../../../minijuegos/aura/seis_siete.toml")).unwrap()
    }

    /// Toca la canción entera con `late` segundos de retraso y dejándose una de cada `skip`.
    fn play(level: usize, late: f32, skip: usize) -> Round {
        let song = song();
        let mut r = Round::new(&song, &song.levels[level]);
        let plan = r.notes.clone();
        for frame in 0..(r.length_s as usize + 2) * 60 {
            let t = frame as f32 / 60.0 - 1.0;
            // Cada cosa, en el primer fotograma en que ya ha pasado.
            let now = |at: f32| ((at + 1.0) * 60.0).ceil() as usize == frame;
            for (i, n) in plan.iter().enumerate() {
                if n.len > 0.0 && now(n.at + n.len + late) {
                    r.release(n.lane, t);
                }
                if now(n.at + late) && i % skip != skip - 1 {
                    r.press(n.lane, t);
                }
            }
            r.advance(t);
        }
        r
    }

    #[test]
    fn playing_well_wins_every_level_and_idling_loses() {
        for level in 0..3 {
            let good = play(level, 0.0, usize::MAX);
            assert_eq!((good.hits as usize, good.misses, good.best_streak as usize), (good.notes.len(), 0, good.notes.len()));
            assert!(good.wins() && good.times() == MAX_TIMES);
            let ideal = good.ideal(f32::INFINITY);
            assert!(good.aura > ideal * 97 / 100 && good.aura <= ideal, "{} de {ideal}", good.aura);
            assert_eq!(good.aura % 67, 0);
            let lazy = play(level, 0.0, 1);
            assert_eq!((lazy.aura, lazy.misses as usize, lazy.wins()), (0, lazy.notes.len(), false));
        }
    }

    #[test]
    fn easy_forgives_and_hard_does_not() {
        // Lo peor es fallar cada poco, que no deja crecer la racha. Una de cada seis vale para el
        // fácil, una de cada veinte para el normal y una de cada cuarenta para el difícil.
        assert_eq!([6, 20, 40].map(|skip| play(0, 0.03, skip).wins()), [true, true, true]);
        assert_eq!([6, 20, 40].map(|skip| play(1, 0.03, skip).wins()), [false, true, true]);
        assert_eq!([6, 20, 40].map(|skip| play(2, 0.03, skip).wins()), [false, false, true]);
    }

    #[test]
    fn timing_decides_the_verdict() {
        let song = song();
        let fresh = Round::new(&song, &song.levels[0]);
        let n = fresh.notes[0];
        let hit = |late: f32| fresh.clone().press(n.lane, n.at + late);
        assert_eq!((hit(0.0), hit(-0.05), hit(0.09)), (Some(Verdict::Perfect), Some(Verdict::Perfect), Some(Verdict::Good)));
        assert_eq!((hit(0.2), hit(-0.3)), (Some(Verdict::Miss), None));
        let mut r = fresh.clone();
        assert_eq!(r.press((n.lane + 1) % 4, n.at), Some(Verdict::Miss), "la tecla de al lado no vale");
        // Una misma nota no se cobra dos veces.
        r.press(n.lane, n.at);
        assert_eq!((r.press(n.lane, n.at + 0.01), r.hits), (Some(Verdict::Miss), 1));
    }

    #[test]
    fn a_miss_breaks_the_streak_but_letting_go_does_not() {
        let song = song();
        let mut r = Round::new(&song, &song.levels[0]);
        r.streak = 25;
        assert_eq!(r.times(), 3);
        let long = *r.notes.iter().find(|n| n.len > 0.5).unwrap();
        r.notes.retain(|n| n.at >= long.at);
        r.press(long.lane, long.at);
        r.advance(long.at + long.len / 2.0);
        assert!(r.holding(long.lane) && r.aura > 134 * 3);
        r.release(long.lane, long.at + long.len / 2.0);
        assert_eq!((r.holding(long.lane), r.streak), (false, 26));
        let had = r.aura;
        r.advance(long.at + long.len);
        assert_eq!(r.aura, had, "lo soltado no se cobra");
        r.advance(1e3);
        assert_eq!((r.streak, r.best_streak), (0, 26));
    }

    #[test]
    fn the_rival_only_goes_up_in_sixty_sevens() {
        let song = song();
        for level in &song.levels {
            let r = Round::new(&song, level);
            let curve: Vec<u32> = (0..60).map(|s| r.rival(s as f32)).collect();
            assert!(curve.is_sorted() && curve[0] == 0 && curve[55] > 2000 && curve.iter().all(|a| a % 67 == 0), "{curve:?}");
        }
    }
}
