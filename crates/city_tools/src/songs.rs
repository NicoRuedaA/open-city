//! Comprobación 10: las canciones de `minijuegos/aura` (minijuegos/LEEME.md).

use crate::{Report, Status};
use city_proto::songs::read_songs;
use std::path::Path;

pub fn check(root: &Path, r: &mut Report) {
    let songs = read_songs(&root.join("minijuegos/aura"));
    if songs.is_empty() {
        r.add("minijuegos/aura", 10, Status::Error, "no hay ninguna canción".into());
    }
    for (path, song) in songs {
        let id = format!("minijuegos/aura/{}", path.file_name().unwrap_or_default().to_string_lossy());
        match song {
            Ok(s) => {
                let levels: Vec<_> = s.levels.iter().map(|l| format!("{} ({} notas)", l.name, l.notes.len())).collect();
                let seconds = s.levels.iter().map(|l| l.bars).max().unwrap_or(0) as f32 * 4.0 * s.beat_s();
                r.add(&id, 10, Status::Ok, format!("«{}» se puede tocar: {seconds:.0} s, {}", s.title, levels.join(", ")));
            }
            Err(e) => r.add(&id, 10, Status::Error, e),
        }
    }
}
