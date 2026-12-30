//! Dónde guarda la tarjeta gráfica lo que prepara para dibujar el juego.
//!
//! La primera vez que aparece cada material, el controlador prepara el programa que lo dibuja; mientras tanto
//! esa pieza no se ve. Lo hecho lo guarda en disco para la vez siguiente. El de NVIDIA en Linux usa una sola
//! carpeta para todos los programas, con un tope de 1 GB, y cuando se llena deja de guardar: el juego lo
//! preparaba todo otra vez en cada arranque. Por eso lleva la suya. En los demás sistemas no se toca nada.

use std::path::{Path, PathBuf};

const VARIABLE: &str = "__GL_SHADER_DISK_CACHE_PATH";
/// Al pasar de aquí se empieza de cero: casi todo es de versiones anteriores del juego.
const FULL_BYTES: u64 = 512 << 20;

/// Va lo primero de todo: el controlador lee la variable al arrancar.
pub fn own_folder() {
    if !cfg!(target_os = "linux") || std::env::var_os(VARIABLE).is_some() {
        return;
    }
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    let Some(base) = base.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache"))) else { return };
    let dir = base.join("open-city/grafica");
    if size(&dir) > FULL_BYTES {
        let _ = std::fs::remove_dir_all(&dir);
    }
    if std::fs::create_dir_all(&dir).is_ok() {
        // SAFETY: es la primera línea de `main`: aún no hay otro hilo que pueda estar leyendo las variables.
        unsafe { std::env::set_var(VARIABLE, &dir) };
    }
}

fn size(dir: &Path) -> u64 {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    files.filter_map(|f| f.metadata().ok().map(|m| if m.is_dir() { size(&f.path()) } else { m.len() })).sum()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_size_counts_what_is_inside_folders() {
        let dir = std::env::temp_dir().join(format!("grafica-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("uno"), [0; 10]).unwrap();
        std::fs::write(dir.join("a/b/dos"), [0; 5]).unwrap();
        assert_eq!((super::size(&dir), super::size(&dir.join("no"))), (15, 0));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
