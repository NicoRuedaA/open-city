//! Los archivos de la partida: dónde van y cómo se escriben sin estropear la anterior.
//!
//! - **Carpeta**: la de datos de cada usuario ([`folder`]), sin depender de desde dónde se arranca.
//!   `OC_SAVES=<carpeta>` la cambia. Dentro, cada ciudad tiene su partida en `partidas/<ciudad>`
//!   ([`game`]). Las de cuando solo existía Palma estaban sueltas en esa carpeta o en `./saves`:
//!   si Palma no tiene otra, se cargan de ahí; nunca se escribe ni se borra nada en esos sitios.
//! - **Contenido**: `partida.json` (jugador) y un `chunk_<x>_<z>.ocsv` por cada chunk con cambios.
//!   `partida.json` lleva en `chunks` la lista de los suyos: un archivo que no esté en ella es de
//!   otra partida y no se lee. Las partidas de antes no traen la lista y se leen todos.
//! - **Escritura**: primero todo en archivos `.tmp`; solo si se han escrito enteros se cambian por
//!   los buenos, `partida.json` el último.

use bevy::log::warn;
use city_proto::{decode_chunk_save, encode_chunk_save, ChunkSave};
use city_types::ChunkCoord;
use serde_json::{json, Value};
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const PLAYER_FILE: &str = "partida.json";

/// Carpeta de datos del usuario para cada sistema.
fn user_folder(os: &str, env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let dir = |name: &str| env(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    match os {
        "windows" => dir("APPDATA").map(|d| d.join("Open City")),
        "macos" => dir("HOME").map(|d| d.join("Library/Application Support/Open City")),
        // La norma XDG manda ignorar las rutas relativas.
        _ => dir("XDG_DATA_HOME").filter(|d| d.is_absolute()).or_else(|| dir("HOME").map(|d| d.join(".local/share"))).map(|d| d.join("open-city")),
    }
}

static FOLDER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Lo mismo que `OC_SAVES`, para una prueba, que no debe tocar las partidas de nadie. Va antes de usar la
/// carpeta; solo cuenta la primera.
pub fn keep_in(dir: PathBuf) {
    FOLDER.get_or_init(|| dir);
}

/// Carpeta de los ajustes y, dentro, de las partidas.
pub fn folder() -> &'static Path {
    FOLDER.get_or_init(|| {
        if let Some(d) = std::env::var_os("OC_SAVES").filter(|v| !v.is_empty()) {
            PathBuf::from(d)
        } else if crate::modes::automatic() {
            // Una prueba que guarda no debe pisar la partida de quien juega.
            std::env::temp_dir().join(format!("open-city-prueba-{}", std::process::id()))
        } else {
            user_folder(std::env::consts::OS, |k| std::env::var_os(k)).unwrap_or_else(|| PathBuf::from("saves"))
        }
    })
}

/// Carpeta de la partida de la ciudad abierta.
pub fn game() -> PathBuf {
    game_of(folder(), &crate::city::current().id)
}

fn game_of(folder: &Path, city: &str) -> PathBuf {
    folder.join("partidas").join(city)
}

/// La ciudad de las partidas de antes de que hubiera varias.
const FIRST_CITY: &str = "palma";

/// Carpeta de la que se carga: la buena o, si no hay partida en ella, una de las de antes.
pub fn source() -> PathBuf {
    let mut old = Vec::new();
    if crate::city::current().id == FIRST_CITY {
        old.push(folder());
        if std::env::var_os("OC_SAVES").is_none() && !crate::modes::automatic() {
            old.push(Path::new("saves"));
        }
    }
    pick_source(game(), &old)
}

fn pick_source(main: PathBuf, old: &[&Path]) -> PathBuf {
    let has_game = |d: &Path| d.join(PLAYER_FILE).exists();
    match old.iter().find(|d| has_game(d)) {
        Some(d) if !has_game(&main) => d.to_path_buf(),
        _ => main,
    }
}

/// Escribe `path` de forma que, si algo falla a medias, quede el que había.
pub fn write_safely(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = write_tmp(path, bytes)?;
    std::fs::rename(&tmp, path)
}

fn write_tmp(path: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    let tmp = PathBuf::from(name);
    let write = || {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    Ok(tmp)
}

fn chunk_file(c: ChunkCoord) -> String {
    format!("chunk_{}_{}.ocsv", c.x, c.z)
}

/// Archivos de chunk que hay en `dir`.
fn chunk_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("chunk_") && n.ends_with(".ocsv")))
        .collect();
    v.sort();
    v
}

/// Escribe la partida entera en `dir`. `player` es el objeto de `partida.json`. Si devuelve error,
/// la partida anterior sigue intacta (salvo que falle el cambio de nombre a mitad de la lista).
pub fn write(dir: &Path, mut player: Value, mut chunks: Vec<ChunkSave>) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    // Cada guardado sube la revisión (decisión 2.3); es la misma en todos los archivos.
    let last = std::fs::read_to_string(dir.join(PLAYER_FILE)).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()?.get("revision")?.as_u64());
    let revision = last.unwrap_or(0) + 1;
    player["revision"] = json!(revision);
    player["chunks"] = chunks.iter().map(|c| json!([c.log.chunk.x, c.log.chunk.z])).collect();
    let mut files: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    for c in &mut chunks {
        c.log.revision = revision;
        files.push((dir.join(chunk_file(c.log.chunk)), encode_chunk_save(c).map_err(std::io::Error::other)?));
    }
    files.push((dir.join(PLAYER_FILE), player.to_string().into_bytes()));

    let mut ready: Vec<(PathBuf, &PathBuf)> = Vec::new();
    for (path, bytes) in &files {
        match write_tmp(path, bytes) {
            Ok(tmp) => ready.push((tmp, path)),
            Err(e) => {
                for (tmp, _) in ready {
                    let _ = std::fs::remove_file(tmp);
                }
                return Err(e);
            }
        }
    }
    for (tmp, path) in ready {
        std::fs::rename(tmp, path)?;
    }
    // Los de partidas anteriores ya no se leen (no están en la lista); se borran por limpieza.
    for p in chunk_files(dir) {
        if !files.iter().any(|(f, _)| *f == p)
            && let Err(e) = std::fs::remove_file(&p)
        {
            warn!("no se pudo borrar {}: {e}", p.display());
        }
    }
    Ok(())
}

/// Partida leída del disco.
pub struct SavedFiles {
    /// Texto de `partida.json`.
    pub player: String,
    pub chunks: Vec<ChunkSave>,
    /// Archivos de chunk que faltan o no se pueden leer.
    pub damaged: usize,
}

/// Lee la partida de `dir`.
pub fn read(dir: &Path) -> std::io::Result<SavedFiles> {
    let player = std::fs::read_to_string(dir.join(PLAYER_FILE))?;
    let json: Value = serde_json::from_str(&player).unwrap_or(Value::Null);
    let paths = match json.get("chunks").and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(|c| Some(dir.join(chunk_file(ChunkCoord::new(c.get(0)?.as_i64()? as i32, c.get(1)?.as_i64()? as i32))))).collect(),
        None => chunk_files(dir),
    };
    let (mut chunks, mut damaged) = (Vec::new(), 0);
    for path in paths {
        let save = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| decode_chunk_save(&b).map_err(|e| e.to_string()));
        match save {
            Ok(s) => {
                if json.get("revision").and_then(Value::as_u64).is_some_and(|r| r != s.log.revision) {
                    warn!("{} es de otro guardado", path.display());
                }
                chunks.push(s);
            }
            Err(e) => {
                warn!("no se pudo leer {}: {e}", path.display());
                damaged += 1;
            }
        }
    }
    Ok(SavedFiles { player, chunks, damaged })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use city_types::ChunkDeltaLog;

    /// Carpeta vacía para una prueba.
    pub(crate) fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("open-city-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn chunk(x: i32, z: i32) -> ChunkSave {
        ChunkSave { log: ChunkDeltaLog::new(ChunkCoord::new(x, z)), debris: Vec::new() }
    }

    #[test]
    fn each_system_has_its_own_folder() {
        let env = |pairs: &'static [(&str, &str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v));
        assert_eq!(user_folder("linux", env(&[("HOME", "/home/ana")])), Some("/home/ana/.local/share/open-city".into()));
        assert_eq!(user_folder("linux", env(&[("HOME", "/home/ana"), ("XDG_DATA_HOME", "/datos")])), Some("/datos/open-city".into()));
        assert_eq!(user_folder("linux", env(&[("HOME", "/home/ana"), ("XDG_DATA_HOME", "datos")])), Some("/home/ana/.local/share/open-city".into()));
        assert_eq!(user_folder("macos", env(&[("HOME", "/Users/ana")])), Some("/Users/ana/Library/Application Support/Open City".into()));
        assert_eq!(user_folder("windows", env(&[("APPDATA", "C:/Users/ana/AppData/Roaming")])), Some(PathBuf::from("C:/Users/ana/AppData/Roaming").join("Open City")));
        assert_eq!(user_folder("linux", env(&[])), None);
    }

    #[test]
    fn the_old_folders_are_only_used_when_the_new_one_has_no_game() {
        let (new, old, older) = (temp("nueva"), temp("vieja"), temp("masvieja"));
        let pick = |old: &[&Path]| pick_source(new.clone(), old);
        assert_eq!(pick(&[&old, &older]), new);
        std::fs::write(older.join(PLAYER_FILE), "{}").unwrap();
        assert_eq!(pick(&[&old, &older]), older);
        std::fs::write(old.join(PLAYER_FILE), "{}").unwrap();
        assert_eq!(pick(&[&old, &older]), old);
        assert_eq!(pick(&[]), new);
        std::fs::write(new.join(PLAYER_FILE), "{}").unwrap();
        assert_eq!(pick(&[&old, &older]), new);
    }

    #[test]
    fn each_city_has_its_own_game() {
        let d = temp("ciudades");
        let (a, b) = (game_of(&d, "palma"), game_of(&d, "ejemplo"));
        write(&a, json!({ "version": 1, "money": 7 }), vec![chunk(0, 0)]).unwrap();
        assert!(read(&b).is_err());
        write(&b, json!({ "version": 1, "money": 9 }), Vec::new()).unwrap();
        assert!(read(&a).unwrap().player.contains("\"money\":7"));
        assert_eq!(read(&a).unwrap().chunks.len(), 1);
    }

    /// Un archivo de un guardado anterior no puede volver, ni aunque no se pueda borrar.
    #[test]
    fn stale_chunk_files_do_not_come_back() {
        let d = temp("sobrantes");
        write(&d, json!({ "version": 1 }), vec![chunk(0, 0), chunk(5, 2)]).unwrap();
        assert_eq!(read(&d).unwrap().chunks.len(), 2);
        let stale = std::fs::read(d.join("chunk_5_2.ocsv")).unwrap();
        write(&d, json!({ "version": 1 }), vec![chunk(0, 0)]).unwrap();
        assert!(!d.join("chunk_5_2.ocsv").exists());
        std::fs::write(d.join("chunk_5_2.ocsv"), stale).unwrap();
        let s = read(&d).unwrap();
        assert_eq!(s.chunks.iter().map(|c| (c.log.chunk.x, c.log.revision)).collect::<Vec<_>>(), [(0, 2)]);
        assert!(std::fs::read_dir(&d).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".tmp")));
    }

    #[test]
    fn a_failed_save_keeps_the_previous_one() {
        let d = temp("fallo");
        write(&d, json!({ "version": 1, "money": 7 }), vec![chunk(0, 0)]).unwrap();
        // Una carpeta con el nombre del archivo temporal impide escribirlo.
        std::fs::create_dir(d.join("chunk_3_3.ocsv.tmp")).unwrap();
        assert!(write(&d, json!({ "version": 1, "money": 9 }), vec![chunk(0, 0), chunk(3, 3)]).is_err());
        let s = read(&d).unwrap();
        assert!(s.player.contains("\"money\":7"));
        assert_eq!((s.chunks.len(), s.chunks[0].log.revision), (1, 1));
    }

    #[test]
    fn games_from_before_the_list_read_every_chunk_file() {
        let d = temp("antigua");
        std::fs::write(d.join(PLAYER_FILE), r#"{"version":1}"#).unwrap();
        std::fs::write(d.join("chunk_0_0.ocsv"), encode_chunk_save(&chunk(0, 0)).unwrap()).unwrap();
        std::fs::write(d.join("chunk_1_0.ocsv"), b"basura").unwrap();
        let s = read(&d).unwrap();
        assert_eq!((s.chunks.len(), s.damaged), (1, 1));
    }
}
