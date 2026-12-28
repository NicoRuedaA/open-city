//! Periódicos de los quioscos: `prensa/*.toml` (cómo se escriben: `prensa/LEEME.md`).
//!
//! Aquí solo está cómo se llama cada uno, su logotipo y de dónde se descarga. Las noticias no van
//! en el juego: se piden al abrirlo (`city_app::press`).

use crate::cars::paint;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const PAPER_FORMAT: u32 = 1;
/// Lo que cabe en la página, en letras.
const LONGEST_NAME: usize = 24;
const LONGEST_ABOUT: usize = 60;
const LONGEST_URL: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PaperFile {
    format: u32,
    name: String,
    #[serde(default)]
    about: String,
    authors: Vec<String>,
    feed: String,
    logo: String,
    color: String,
    mask: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paper {
    /// Nombre del fichero, sin `.toml`.
    pub id: String,
    pub name: String,
    /// De qué va, en una línea.
    pub about: String,
    pub authors: Vec<String>,
    /// De dónde se descargan las noticias, en JSON Feed (<https://www.jsonfeed.org>).
    pub feed: String,
    /// Fichero de su logotipo, en la misma carpeta que el `.toml`.
    pub logo: String,
    /// Fondo del logotipo.
    pub color: [f32; 3],
    /// Fichero de la careta que lleva quien vende, en la misma carpeta.
    pub mask: Option<String>,
}

/// Dirección segura a la que se puede ir: `https`, con un dominio y sin usuario ni caracteres raros.
pub fn is_safe_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let named = host.split('.').count() > 1 && host.split('.').all(|part| !part.is_empty()) && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    named && host.chars().any(|c| c.is_ascii_alphabetic()) && url.len() <= LONGEST_URL && url.chars().all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '<' | '>' | '\\' | '`' | '^' | '|' | '{' | '}'))
}

/// Nombre suelto de una imagen WebP o JPEG: sin carpetas, para que no se salga de `prensa/`.
fn is_picture_file(name: &str) -> bool {
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    let (stem, kind) = name.rsplit_once('.').unwrap_or_default();
    plain && !stem.is_empty() && matches!(kind, "webp" | "jpg" | "jpeg")
}

impl Paper {
    pub fn from_toml(id: &str, text: &str) -> Result<Self, String> {
        let f: PaperFile = toml::from_str(text).map_err(|e| e.to_string())?;
        if f.format != PAPER_FORMAT {
            return Err(format!("`format = {}`: este juego lee el {PAPER_FORMAT}", f.format));
        }
        if f.name.trim().is_empty() || f.name.chars().count() > LONGEST_NAME {
            return Err(format!("`name` tiene que tener entre 1 y {LONGEST_NAME} letras"));
        }
        if f.about.chars().count() > LONGEST_ABOUT {
            return Err(format!("`about` pasa de {LONGEST_ABOUT} letras"));
        }
        if f.authors.iter().all(|a| a.trim().is_empty()) {
            return Err("falta quién lo hace (`authors`)".into());
        }
        if !is_safe_url(&f.feed) {
            return Err(format!("`feed` tiene que ser una dirección que empiece por https://, y es «{}»", f.feed));
        }
        for (what, name) in [("logo", Some(&f.logo)), ("mask", f.mask.as_ref())] {
            if let Some(name) = name.filter(|name| !is_picture_file(name)) {
                return Err(format!("`{what}` tiene que ser el nombre de una imagen .webp o .jpg de esta misma carpeta, y es «{name}»"));
            }
        }
        let color = paint(&f.color).ok_or_else(|| format!("el color «{}» no existe: vale uno de los de los coches o uno como \"#c41b19\"", f.color))?;
        Ok(Self { id: id.into(), name: f.name, about: f.about, authors: f.authors, feed: f.feed, logo: f.logo, color, mask: f.mask })
    }
}

/// Los periódicos de una carpeta, por orden de nombre de fichero.
pub fn read_papers(dir: &Path) -> Vec<(PathBuf, Result<Paper, String>)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let id = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let paper = std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Paper::from_toml(&id, &t));
            (p, paper)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER: &str = include_str!("../../../prensa/daily-changelog.toml");

    #[test]
    fn the_papers_that_come_with_the_game_are_fine() {
        let papers = read_papers(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prensa"));
        assert!(!papers.is_empty());
        for (path, paper) in papers {
            assert!(paper.is_ok(), "{}: {paper:?}", path.display());
        }
    }

    #[test]
    fn usual_mistakes_are_explained() {
        let spoil = |from: &str, to: &str| {
            assert!(PAPER.contains(from), "{from}");
            Paper::from_toml("prueba", &PAPER.replace(from, to)).unwrap_err()
        };
        assert!(spoil("format = 1", "format = 2").contains("este juego lee el 1"));
        assert!(spoil("Daily Changelog", "").contains("`name`"));
        assert!(spoil("Daily Changelog", "Un nombre que no cabe en ninguna página").contains("`name`"));
        assert!(spoil("[\"MrHydeDev\"]", "[]").contains("`authors`"));
        assert!(spoil("feed = \"https", "feed = \"http").contains("`feed`"));
        for wrong in ["../assets/x.webp", "logo.png", ".webp", "C:\\\\x.webp"] {
            assert!(spoil("daily-changelog.webp", wrong).contains("`logo`"), "{wrong}");
            assert!(spoil("mrhydedev.webp", wrong).contains("`mask`"), "{wrong}");
        }
        assert!(spoil("#c41b19", "fucsia").contains("fucsia"));
        assert!(spoil("about =", "abuot =").contains("abuot"));
    }

    #[test]
    fn only_plain_https_addresses_are_safe() {
        for ok in ["https://changelog.mrhyde.dev", "https://a.es/feed.json?n=1&x=%20#2", "https://x.com/alguien/status/1"] {
            assert!(is_safe_url(ok), "{ok}");
        }
        for bad in ["", "http://a.es", "file:///C:/Windows", "https://", "https:///x", "https://localhost/x", "https://127.0.0.1/x", "https://a.es:22/x", "https://yo@a.es", "https://a.es/ x", "https://a.es/\"&calc", "javascript:alert(1)", "https://a..es"] {
            assert!(!is_safe_url(bad), "{bad}");
        }
    }
}
