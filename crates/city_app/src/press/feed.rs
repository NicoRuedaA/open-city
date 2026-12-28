//! Lo que llega de internet: las noticias, en JSON Feed (<https://www.jsonfeed.org>), y sus fotos.
//!
//! Nada de lo que llega es de fiar: solo se va a direcciones `https`, con un tope de tiempo y de
//! tamaño, y los textos se limpian y se recortan. Cada descarga va en su hilo, así que el juego no
//! espera, y no se guarda nada en el disco.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use city_proto::press::is_safe_url;
use serde_json::Value;
use std::io::Cursor;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

/// Lo que se espera a cada descarga.
const PATIENCE: Duration = Duration::from_secs(12);
const FEED_BYTES: u64 = 2 << 20;
const PHOTO_BYTES: u64 = 6 << 20;
/// Lado de la foto más grande que se acepta y de la que se enseña (px).
const LARGEST_PX: u32 = 6000;
const SHOWN_PX: u32 = 1100;
const PHOTO_MEMORY: u64 = 160 << 20;
/// Noticias que se leen de un periódico, y lo que cabe en la página de cada una, en letras.
const MOST_STORIES: usize = 100;
const LONGEST_TITLE: usize = 120;
const LONGEST_TEXT: usize = 800;
const LONGEST_NAME: usize = 40;
const LONGEST_TAG: usize = 24;
const MOST_TAGS: usize = 4;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Story {
    pub title: String,
    pub text: String,
    /// Quién la cuenta.
    pub by: String,
    pub tags: Vec<String>,
    /// Adónde lleva.
    pub link: Option<String>,
    pub photo: Option<String>,
    /// Foto de quien la cuenta.
    pub face: Option<String>,
}

impl Story {
    /// La foto grande: la de la noticia o, si no tiene, la de quien la cuenta.
    pub fn picture(&self) -> Option<&str> {
        self.photo.as_deref().or(self.face.as_deref())
    }
}

/// Deja el texto en una sola tirada de letras que el periódico sabe escribir, con sus párrafos, y lo
/// corta por una palabra si no cabe.
fn tidy(text: &str, most: usize) -> String {
    let printable = |c: char| !c.is_control() && c < '\u{2190}' && !('\u{200B}'..='\u{200F}').contains(&c) && !('\u{2028}'..='\u{202E}').contains(&c);
    let paragraph = |line: &str| line.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| printable(*c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let whole = text.lines().map(paragraph).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n");
    if whole.chars().count() <= most {
        return whole;
    }
    let cut: String = whole.chars().take(most - 3).collect();
    let end = cut.rfind(char::is_whitespace).filter(|i| *i > cut.len() / 2).unwrap_or(cut.len());
    format!("{}...", cut[..end].trim_end_matches(|c: char| !c.is_alphanumeric()))
}

fn line(text: &str, most: usize) -> String {
    tidy(&text.split_whitespace().collect::<Vec<_>>().join(" "), most)
}

pub fn read_feed(bytes: &[u8]) -> Result<Vec<Story>, String> {
    let feed: Value = serde_json::from_slice(bytes).map_err(|e| format!("no es JSON: {e}"))?;
    if !feed["version"].as_str().is_some_and(|v| v.starts_with("https://jsonfeed.org/version/")) {
        return Err("no es un JSON Feed".into());
    }
    let text = |v: &Value, key: &str| v[key].as_str().unwrap_or_default().to_owned();
    let url = |v: &Value, key: &str| v[key].as_str().filter(|u| is_safe_url(u)).map(str::to_owned);
    let stories: Vec<Story> = feed["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            let author = &item["authors"][0];
            let long = [text(item, "content_text"), text(item, "summary")].into_iter().find(|t| !t.trim().is_empty()).unwrap_or_default();
            Story {
                title: line(&text(item, "title"), LONGEST_TITLE),
                text: tidy(&long, LONGEST_TEXT),
                by: line(&text(author, "name"), LONGEST_NAME),
                tags: item["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|t| line(t, LONGEST_TAG)).filter(|t| !t.is_empty()).take(MOST_TAGS).collect(),
                link: url(item, "external_url").or_else(|| url(item, "url")),
                photo: url(item, "image").or_else(|| url(item, "banner_image")),
                face: url(author, "avatar"),
            }
        })
        .filter(|s| !s.title.is_empty() || !s.text.is_empty())
        .take(MOST_STORIES)
        .collect();
    if stories.is_empty() { Err("no trae ninguna noticia".into()) } else { Ok(stories) }
}

/// Abre una foto o un logotipo y lo deja al tamaño al que se enseña, con sus reducciones a la mitad,
/// a la cuarta parte... para que de lejos no parpadee.
pub fn read_photo(bytes: &[u8]) -> Result<Image, String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height, limits.max_alloc) = (Some(LARGEST_PX), Some(LARGEST_PX), Some(PHOTO_MEMORY));
    reader.limits(limits);
    let mut photo = reader.decode().map_err(|e| e.to_string())?;
    if photo.width().max(photo.height()) > SHOWN_PX {
        photo = photo.resize(SHOWN_PX, SHOWN_PX, image::imageops::FilterType::Triangle);
    }
    let size = Extent3d { width: photo.width(), height: photo.height(), depth_or_array_layers: 1 };
    let levels = size.max_mips(TextureDimension::D2);
    let mut level = photo.into_rgba8();
    let mut data = level.as_raw().clone();
    for _ in 1..levels {
        level = image::imageops::thumbnail(&level, (level.width() / 2).max(1), (level.height() / 2).max(1));
        data.extend_from_slice(&level);
    }
    let mut image = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
    (image.data, image.texture_descriptor.mip_level_count) = (Some(data), levels);
    Ok(image)
}

type Fetch = dyn Fn(&str, u64) -> Result<Vec<u8>, String> + Send + Sync;

/// Quien trae las cosas: dirección y tope de tamaño. En las pruebas se cambia por uno de mentira.
#[derive(Resource, Clone)]
pub struct Courier(pub Arc<Fetch>);

impl Default for Courier {
    fn default() -> Self {
        Self(Arc::new(download))
    }
}

fn download(url: &str, most: u64) -> Result<Vec<u8>, String> {
    static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| ureq::Agent::config_builder().https_only(true).max_redirects(3).timeout_global(Some(PATIENCE)).user_agent("open-city").build().into());
    AGENT.get(url).call().and_then(|mut answer| answer.body_mut().with_config().limit(most).read_to_vec()).map_err(|e| e.to_string())
}

/// Algo que está de camino.
pub struct Parcel<T>(Mutex<Receiver<Result<T, String>>>);

impl<T: Send + 'static> Parcel<T> {
    fn send_for(courier: &Courier, url: &str, most: u64, open: fn(&[u8]) -> Result<T, String>) -> Self {
        let (door, parcel) = channel();
        let (fetch, url) = (courier.0.clone(), url.to_owned());
        std::thread::spawn(move || {
            // Si ya no lo espera nadie, da igual.
            let _ = door.send(if is_safe_url(&url) { fetch(&url, most).and_then(|bytes| open(&bytes)) } else { Err("dirección no admitida".into()) });
        });
        Self(Mutex::new(parcel))
    }

    /// Lo que ha llegado; `None` si sigue de camino.
    pub fn arrived(&mut self) -> Option<Result<T, String>> {
        match self.0.get_mut().ok()?.try_recv() {
            Ok(what) => Some(what),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("se ha perdido por el camino".into())),
        }
    }
}

pub fn send_for_stories(courier: &Courier, url: &str) -> Parcel<Vec<Story>> {
    Parcel::send_for(courier, url, FEED_BYTES, read_feed)
}

pub fn send_for_photo(courier: &Courier, url: &str) -> Parcel<Image> {
    Parcel::send_for(courier, url, PHOTO_BYTES, read_photo)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(items: &str) -> Vec<u8> {
        format!(r#"{{"version":"https://jsonfeed.org/version/1.1","title":"Prueba","items":[{items}]}}"#).into_bytes()
    }

    #[test]
    fn a_story_is_read_whole() {
        let stories = read_feed(&feed(
            r#"{"id":"1","url":"https://a.es/1","external_url":"https://b.es/1","title":"Llueve  en\nla plaza","content_text":"Mucho.\n\nY ñoño.","image":"https://a.es/1.webp",
            "authors":[{"name":"@alguien","avatar":"https://a.es/cara.webp"}],"tags":["Añadido","Tiempo"]}"#,
        ))
        .unwrap();
        let want = Story {
            title: "Llueve en la plaza".into(),
            text: "Mucho.\nY ñoño.".into(),
            by: "@alguien".into(),
            tags: vec!["Añadido".into(), "Tiempo".into()],
            link: Some("https://b.es/1".into()),
            photo: Some("https://a.es/1.webp".into()),
            face: Some("https://a.es/cara.webp".into()),
        };
        assert_eq!(stories, [want]);
    }

    #[test]
    fn what_is_missing_or_wrong_is_left_out() {
        let stories = read_feed(&feed(r#"{"title":7},{"title":"Sin nada más","image":"http://a.es/1.png","url":"file:///C:/x","tags":"no","authors":{}},{"summary":"Solo resumen"}"#)).unwrap();
        assert_eq!(stories.len(), 2);
        assert_eq!((&stories[0].link, stories[0].picture(), stories[0].by.as_str()), (&None, None, ""));
        assert_eq!(stories[1].text, "Solo resumen");
        for bad in [&b"<html>"[..], b"{}", br#"{"version":"https://jsonfeed.org/version/1","items":[]}"#] {
            assert!(read_feed(bad).is_err());
        }
    }

    #[test]
    fn long_or_odd_texts_fit_in_the_page() {
        let long = "palabra ".repeat(400);
        let stories = read_feed(&feed(&format!(r#"{{"title":"{long}","content_text":"{long}"}}"#))).unwrap();
        assert!(stories[0].title.chars().count() <= LONGEST_TITLE && stories[0].title.ends_with("palabra..."));
        assert!(stories[0].text.chars().count() <= LONGEST_TEXT);
        assert_eq!(tidy("hola 🎉\u{202E} qué\ttal\u{0007}", 50), "hola qué tal");
        assert_eq!(tidy(&"ñ".repeat(60), 50), format!("{}...", "ñ".repeat(47)));
        assert_eq!(read_feed(&feed(&vec![r#"{"title":"x"}"#; 300].join(","))).unwrap().len(), MOST_STORIES);
    }

    #[test]
    fn photos_are_shrunk_and_rubbish_is_refused() {
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(2200, 1000).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let photo = read_photo(png.get_ref()).unwrap();
        assert_eq!((photo.size(), photo.texture_descriptor.mip_level_count), (UVec2::new(SHOWN_PX, 500), 11));
        assert!(read_photo(b"esto no es una foto").is_err());
    }
}
