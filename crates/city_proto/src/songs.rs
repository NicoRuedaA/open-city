//! Canciones del minijuego de aura: `minijuegos/aura/*.toml` (cómo se escriben: `minijuegos/LEEME.md`).
//!
//! Las notas van dibujadas en texto, una fila por tecla: `x` es una nota, `=` la alarga y `.` es
//! silencio. Cada compás va entre barras y se parte en 4, 8 o 16 casillas.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SONG_FORMAT: u32 = 1;
/// Las cuatro teclas, de izquierda a derecha.
pub const LANES: [char; 4] = ['A', 'S', 'D', 'F'];
pub const BEATS_PER_BAR: usize = 4;
/// Notas de una canción que ya no hay quien toque: menos de esto entre dos de la misma tecla (s).
const TIGHTEST_S: f32 = 0.11;

/// Contra quién se baila.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rival {
    Kid,
    Furry,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SongFile {
    format: u32,
    title: String,
    authors: Vec<String>,
    license: String,
    provenance: String,
    bpm: f32,
    chords: Vec<String>,
    #[serde(rename = "level")]
    levels: Vec<LevelFile>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelFile {
    name: String,
    rival: Rival,
    rival_share: f32,
    prize: u32,
    fall_s: f32,
    notes: String,
}

/// Nota: tecla, cuándo cae y cuánto se aguanta (0 si es un toque), en golpes desde el principio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Note {
    pub lane: usize,
    pub beat: f32,
    pub len: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    pub name: String,
    pub rival: Rival,
    /// Parte del aura de una partida perfecta que saca el rival.
    pub rival_share: f32,
    /// Dinero por ganar.
    pub prize: u32,
    /// Lo que tarda una nota en bajar la pista (s).
    pub fall_s: f32,
    pub notes: Vec<Note>,
    pub bars: usize,
}

/// Acorde: semitonos desde la y si es menor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chord {
    pub root: i32,
    pub minor: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Song {
    /// Nombre del fichero, sin `.toml`.
    pub id: String,
    pub title: String,
    pub license: String,
    pub bpm: f32,
    pub chords: Vec<Chord>,
    pub levels: Vec<Level>,
}

/// `do`, `rem`, `fa#`, `sol#m`…
fn chord(name: &str) -> Option<Chord> {
    let (name, minor) = match name.strip_suffix('m') {
        Some(rest) => (rest, true),
        None => (name, false),
    };
    let (name, sharp) = match name.strip_suffix('#') {
        Some(rest) => (rest, 1),
        None => (name, 0),
    };
    // Entre fa y sol sostenido, por debajo del la: así el bajo no salta.
    let root = match name {
        "la" => 0,
        "si" => 2,
        "do" => 3,
        "re" => 5,
        "mi" => -5,
        "fa" => -4,
        "sol" => -2,
        _ => return None,
    };
    Some(Chord { root: root + sharp, minor })
}

/// Lee el dibujo de las notas. Devuelve las notas, por orden, y cuántos compases son.
fn read_notes(text: &str) -> Result<(Vec<Note>, usize), String> {
    let (mut notes, mut bars) = (Vec::new(), 0);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    for block in lines.split(|l| l.is_empty()).filter(|b| !b.is_empty()) {
        let mut wide = None;
        let mut seen = [false; LANES.len()];
        for line in block {
            let mut letters = line.chars();
            let lane = letters.next().and_then(|c| LANES.iter().position(|l| *l == c)).ok_or_else(|| format!("la fila «{line}» no empieza por A, S, D o F"))?;
            if std::mem::replace(&mut seen[lane], true) {
                return Err(format!("la fila {} sale dos veces en el mismo bloque (compás {})", LANES[lane], bars + 1));
            }
            let row = letters.as_str().trim().strip_prefix('|').and_then(|r| r.strip_suffix('|')).ok_or_else(|| format!("la fila «{line}» tiene que empezar y acabar con |"))?;
            let mut open: Option<Note> = None;
            let mut count = 0;
            for (i, bar) in row.split('|').enumerate() {
                count += 1;
                let (cells, at) = (bar.chars().count(), bars + i + 1);
                if !matches!(cells, 4 | 8 | 16) {
                    return Err(format!("compás {at}, fila {}: tiene {cells} casillas y han de ser 4, 8 o 16", LANES[lane]));
                }
                let step = BEATS_PER_BAR as f32 / cells as f32;
                for (k, c) in bar.chars().enumerate() {
                    match (c, &mut open) {
                        ('=', Some(note)) => note.len += step,
                        ('=', None) => return Err(format!("compás {at}, fila {}: hay un = sin ninguna x delante", LANES[lane])),
                        ('x', _) => {
                            notes.extend(open.take());
                            open = Some(Note { lane, beat: ((bars + i) * BEATS_PER_BAR) as f32 + k as f32 * step, len: 0.0 });
                        }
                        ('.', _) => notes.extend(open.take()),
                        _ => return Err(format!("compás {at}, fila {}: «{c}» no vale; solo x, = y .", LANES[lane])),
                    }
                }
            }
            notes.extend(open);
            if *wide.get_or_insert(count) != count {
                return Err(format!("en el bloque que empieza en el compás {}, la fila {} tiene {count} compases y otra tiene {}", bars + 1, LANES[lane], wide.unwrap_or(0)));
            }
        }
        bars += wide.unwrap_or(0);
    }
    notes.sort_by(|a, b| a.beat.total_cmp(&b.beat).then(a.lane.cmp(&b.lane)));
    Ok((notes, bars))
}

impl Song {
    pub fn beat_s(&self) -> f32 {
        60.0 / self.bpm
    }

    pub fn from_toml(id: &str, text: &str) -> Result<Self, String> {
        let file: SongFile = toml::from_str(text).map_err(|e| e.to_string())?;
        let check = |ok: bool, problem: &str| if ok { Ok(()) } else { Err(problem.to_string()) };
        check(file.format == SONG_FORMAT, &format!("es del formato {} y el juego usa el {SONG_FORMAT}", file.format))?;
        check(!file.title.trim().is_empty(), "le falta el título (`title`)")?;
        check(file.authors.iter().any(|a| !a.trim().is_empty()), "hay que decir quién la ha escrito (`authors`)")?;
        check(matches!(file.license.as_str(), "CC0-1.0" | "CC-BY-4.0"), &format!("licencia «{}» no admitida: CC0-1.0 o CC-BY-4.0", file.license))?;
        check(!file.provenance.trim().is_empty(), "hay que decir de dónde sale (`provenance`)")?;
        check((60.0..=200.0).contains(&file.bpm), "`bpm` va de 60 a 200")?;
        check(!file.chords.is_empty(), "hace falta algún acorde (`chords`)")?;
        check(!file.levels.is_empty(), "hace falta algún nivel (`[[level]]`)")?;
        let chords = file.chords.iter().map(|c| chord(c).ok_or_else(|| format!("no conozco el acorde «{c}»: do, re, mi, fa, sol, la, si, con # y m si toca"))).collect::<Result<_, _>>()?;
        let mut levels: Vec<Level> = Vec::new();
        for l in file.levels {
            let wrong = |p: String| format!("nivel «{}»: {p}", l.name);
            if l.name.trim().is_empty() || levels.iter().any(|o| o.name == l.name) {
                return Err(wrong("cada nivel necesita un nombre distinto".into()));
            }
            if !(0.1..=0.95).contains(&l.rival_share) {
                return Err(wrong("`rival_share` va de 0.1 a 0.95".into()));
            }
            if !(0.6..=4.0).contains(&l.fall_s) {
                return Err(wrong("`fall_s` va de 0.6 a 4 segundos".into()));
            }
            if l.prize > 1000 {
                return Err(wrong("`prize` es como mucho 1000".into()));
            }
            let (notes, bars) = read_notes(&l.notes).map_err(wrong)?;
            if notes.len() < 8 || bars > 120 {
                return Err(wrong(format!("tiene {} notas y {bars} compases: hacen falta 8 notas y caben 120 compases", notes.len())));
            }
            let beat_s = 60.0 / file.bpm;
            for (i, n) in notes.iter().enumerate() {
                let bar = n.beat as usize / BEATS_PER_BAR + 1;
                if notes[i + 1..].iter().find(|o| o.lane == n.lane).is_some_and(|o| (o.beat - n.beat - n.len) * beat_s < TIGHTEST_S) {
                    return Err(wrong(format!("compás {bar}: dos notas demasiado juntas en la {}", LANES[n.lane])));
                }
                if notes.iter().filter(|o| o.beat == n.beat).count() > 2 {
                    return Err(wrong(format!("compás {bar}: como mucho dos notas a la vez")));
                }
            }
            levels.push(Level { name: l.name, rival: l.rival, rival_share: l.rival_share, prize: l.prize, fall_s: l.fall_s, notes, bars });
        }
        Ok(Self { id: id.into(), title: file.title, license: file.license, bpm: file.bpm, chords, levels })
    }
}

/// Las canciones de una carpeta, por nombre de fichero, y lo que está mal en cada una.
pub fn read_songs(dir: &Path) -> Vec<(PathBuf, Result<Song, String>)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let id = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let song = std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Song::from_toml(&id, &t));
            (p, song)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SONG: &str = include_str!("../../../minijuegos/aura/seis_siete.toml");

    #[test]
    fn notes_are_read_from_the_drawing() {
        let (notes, bars) = read_notes("A |x...|..x=|=...|\nF |....|x.......|....|\n\nS |.x..|").unwrap();
        assert_eq!(bars, 4);
        let n = |lane, beat, len| Note { lane, beat, len };
        assert_eq!(notes, [n(0, 0.0, 0.0), n(3, 4.0, 0.0), n(0, 6.0, 2.0), n(1, 13.0, 0.0)]);
    }

    #[test]
    fn mistakes_say_where_they_are() {
        for (text, hint) in [("Q |x...|", "no empieza"), ("A |x..|", "3 casillas"), ("A |x..o|", "«o»"), ("A |....|==..|", "sin ninguna x"), ("A |x...|\nS |x...|x...|", "2 compases"), ("A |x...|\nA |x...|", "dos veces"), ("A x...", "acabar")] {
            let e = read_notes(text).unwrap_err();
            assert!(e.contains(hint), "{text}: {e}");
        }
    }

    #[test]
    fn the_song_of_the_game_is_right_and_gets_harder() {
        let song = Song::from_toml("seis_siete", SONG).unwrap();
        assert_eq!(song.levels.len(), 3);
        for two in song.levels.windows(2) {
            assert!(two[0].notes.len() * 5 < two[1].notes.len() * 4 && two[0].rival_share < two[1].rival_share && two[0].prize < two[1].prize);
            assert_eq!(two[0].bars, two[1].bars);
        }
    }

    #[test]
    fn broken_songs_are_refused() {
        for (from, to, hint) in [("bpm = 120", "bpm = 900", "bpm"), ("\"fa\"", "\"hu\"", "acorde"), ("CC0-1.0", "mía", "licencia"), ("fall_s = 2.0", "fall_s = 0.1", "fall_s"), ("format = 1", "format = 2", "formato"), ("\"Normal\"", "\"Fácil\"", "distinto")] {
            let e = Song::from_toml("x", &SONG.replacen(from, to, 1)).unwrap_err();
            assert!(e.contains(hint), "{to}: {e}");
        }
    }

    #[test]
    fn chords_have_names_in_spanish() {
        assert_eq!(chord("lam"), Some(Chord { root: 0, minor: true }));
        assert_eq!(chord("sol#m"), Some(Chord { root: -1, minor: true }));
        assert_eq!((chord("fa"), chord("h")), (Some(Chord { root: -4, minor: false }), None));
    }
}
