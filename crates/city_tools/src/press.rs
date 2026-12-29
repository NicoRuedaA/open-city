//! Comprobación 11: los periódicos de `prensa` (prensa/LEEME.md). No los descarga: solo mira que la
//! ficha esté bien escrita y que sus imágenes sirvan.

use crate::{Report, Status};
use city_proto::press::{read_papers, Paper};
use std::ops::RangeInclusive;
use std::path::Path;

/// Lo que se le pide a una imagen para que se vea bien sin engordar el repositorio.
struct Wanted {
    /// Ancho (px) y veces que es más ancha que alta.
    width: RangeInclusive<u32>,
    shape: RangeInclusive<f32>,
    see_through: bool,
}

const LOGO: Wanted = Wanted { width: 600..=2400, shape: 2.0..=8.0, see_through: false };
const MASK: Wanted = Wanted { width: 256..=1024, shape: 1.0..=1.0, see_through: true };
const MOST_KB: u64 = 300;

pub fn check(root: &Path, r: &mut Report) {
    let dir = root.join("prensa");
    let papers = read_papers(&dir);
    if papers.is_empty() {
        r.add("prensa", 11, Status::Error, "no hay ningún periódico".into());
    }
    for (path, paper) in papers {
        let id = format!("prensa/{}", path.file_name().unwrap_or_default().to_string_lossy());
        match paper.and_then(|p| check_pictures(&dir, &p).map(|()| p)) {
            Ok(p) => r.add(&id, 11, Status::Ok, format!("«{}», de {}: se descarga de {}", p.name, p.authors.join(" y "), p.feed)),
            Err(e) => r.add(&id, 11, Status::Error, e),
        }
    }
}

/// Apartado de `CREDITS.md` con quién hace cada periódico.
pub fn credits(root: &Path) -> String {
    let papers: Vec<Paper> = read_papers(&root.join("prensa")).into_iter().filter_map(|(_, paper)| paper.ok()).collect();
    if papers.is_empty() {
        return String::new();
    }
    let mut s = String::from(
        "\n## Prensa\n\n\
         Periódicos de los quioscos (`prensa/`). Las noticias se descargan al leerlos y son de quien las \
         publica. El logotipo y la careta son de quien hace el periódico, que los cede para usarlos y \
         distribuirlos con el juego. Letras: Besley y Sofia Sans Extra Condensed, SIL OFL 1.1 \
         (`assets/fonts/OFL-Besley.txt` y `assets/fonts/OFL-SofiaSans.txt`).\n\n",
    );
    for p in papers {
        let pictures: Vec<String> = std::iter::once(&p.logo).chain(&p.mask).map(|name| format!("`{name}`")).collect();
        s.push_str(&format!("- «{}», de {}: {}.\n", p.name, p.authors.join(" y "), pictures.join(" y ")));
    }
    s
}

fn check_pictures(dir: &Path, paper: &Paper) -> Result<(), String> {
    let logo = (&paper.logo, LOGO);
    let mask = paper.mask.iter().map(|name| (name, MASK));
    std::iter::once(logo).chain(mask).try_for_each(|(name, wanted)| check_picture(&dir.join(name), &wanted).map_err(|e| format!("la imagen «{name}» {e}")))
}

fn check_picture(path: &Path, wanted: &Wanted) -> Result<(), String> {
    let kb = std::fs::metadata(path).map_err(|_| "no está".to_owned())?.len().div_ceil(1024);
    if kb > MOST_KB {
        return Err(format!("pesa {kb} KB: como mucho, {MOST_KB}"));
    }
    let picture = image::open(path).map_err(|e| format!("no se puede leer: {e}"))?;
    let (wide, tall) = (picture.width(), picture.height());
    if !wanted.width.contains(&wide) {
        return Err(format!("mide {wide} px de ancho: tienen que ser entre {} y {}", wanted.width.start(), wanted.width.end()));
    }
    if !wanted.shape.contains(&(wide as f32 / tall as f32)) {
        let shape = if wanted.shape.start() == wanted.shape.end() { "cuadrada".into() } else { format!("entre {} y {} veces más ancha que alta", wanted.shape.start(), wanted.shape.end()) };
        return Err(format!("mide {wide} x {tall}: tiene que ser {shape}"));
    }
    if wanted.see_through && !picture.color().has_alpha() {
        return Err("no tiene el fondo transparente".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::DynamicImage;

    #[test]
    fn pictures_have_to_be_there_and_fit() {
        let dir = std::env::temp_dir().join(format!("oc-prensa-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prueba.webp");
        let check = |picture: DynamicImage, wanted| {
            picture.save(&path).unwrap();
            check_picture(&path, &wanted)
        };
        assert!(check(DynamicImage::new_rgb8(1200, 260), LOGO).is_ok());
        assert!(check(DynamicImage::new_rgba8(512, 512), MASK).is_ok());
        assert!(check(DynamicImage::new_rgb8(300, 60), LOGO).unwrap_err().contains("300 px de ancho"));
        assert!(check(DynamicImage::new_rgb8(800, 800), LOGO).unwrap_err().contains("entre 2 y 8 veces"));
        assert!(check(DynamicImage::new_rgba8(512, 400), MASK).unwrap_err().contains("cuadrada"));
        assert!(check(DynamicImage::new_rgb8(512, 512), MASK).unwrap_err().contains("transparente"));
        std::fs::write(&path, "esto no es una imagen").unwrap();
        assert!(check_picture(&path, &LOGO).unwrap_err().contains("no se puede leer"));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(check_picture(&path, &LOGO).unwrap_err().contains("no está"));
    }
}
