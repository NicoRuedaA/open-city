//! Editar el modelo en Blender y rehacer los archivos del juego con el conversor.

use crate::car::{Current, Notice, Order};
use crate::models::Garage;
use crate::root;
use bevy::prelude::*;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// Conversión en marcha.
#[derive(Resource, Default)]
pub struct Workshop {
    job: Option<(String, Child, std::time::Instant)>,
    /// Cómo acabó la última: coche y mensaje.
    pub last: Option<(String, Result<String, String>)>,
}

/// El `.blend` de un coche, si lo tenemos.
pub fn source(id: &str) -> Option<PathBuf> {
    Some(root().join("modelos").join(id).join("2_aligerado").join(format!("{id}.blend"))).filter(|p| p.is_file())
}

fn log(id: &str) -> PathBuf {
    root().join(".cache/reconvertir").join(format!("{id}.log"))
}

impl Workshop {
    pub fn busy(&self) -> Option<(&str, f32)> {
        self.job.as_ref().map(|(id, _, since)| (id.as_str(), since.elapsed().as_secs_f32()))
    }

    /// Abre el modelo en Blender, que queda por su cuenta.
    pub fn edit(&self, id: &str) -> Result<(), String> {
        let file = source(id).ok_or("no tenemos el .blend de este coche")?;
        spawn(Command::new("blender").arg(file))
    }

    pub fn open_folder(&self, dir: PathBuf) -> Result<(), String> {
        spawn(Command::new("xdg-open").arg(dir))
    }

    pub fn convert(&mut self, id: &str) -> Result<(), String> {
        if self.job.is_some() {
            return Err("ya hay una conversión en marcha".into());
        }
        let log = log(id);
        std::fs::create_dir_all(log.parent().unwrap_or(&log)).map_err(|e| e.to_string())?;
        let out = std::fs::File::create(&log).map_err(|e| e.to_string())?;
        let err = out.try_clone().map_err(|e| e.to_string())?;
        let child = Command::new("bash").arg(root().join("tools/reconvierte.sh")).arg(id).stdin(Stdio::null()).stdout(out).stderr(err).spawn().map_err(|e| e.to_string())?;
        self.job = Some((id.into(), child, std::time::Instant::now()));
        Ok(())
    }
}

/// Lanza un programa y lo recoge al acabar, sin esperarlo.
fn spawn(cmd: &mut Command) -> Result<(), String> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("no se puede abrir {name}: {e}"))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub struct BlenderPlugin;

impl Plugin for BlenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Workshop>().add_systems(Update, collect);
    }
}

fn collect(mut shop: ResMut<Workshop>, mut garage: ResMut<Garage>, current: Res<Current>, mut orders: MessageWriter<Order>, mut notice: MessageWriter<Notice>) {
    // Sin conversión no se toca: marcarlo como cambiado cada fotograma obligaría a repintar de más.
    if shop.job.is_none() {
        return;
    }
    let Some((id, child, _)) = &mut shop.job else { return };
    let Ok(Some(status)) = child.try_wait() else { return };
    let id = id.clone();
    let text = std::fs::read_to_string(log(&id)).unwrap_or_default();
    // El conversor cuenta lo que hace en renglones que empiezan por ##, y los fallos por !!.
    let said = text.lines().rev().find(|l| l.starts_with("##") || l.starts_with("!!")).unwrap_or("").trim_start_matches(['#', '!', ' ']).to_string();
    let result = if status.success() {
        if garage.cars.get(current.index).is_some_and(|c| c.id == id) {
            orders.write(Order::Reload);
        } else if let Some(i) = garage.find(&id) {
            let _ = garage.refresh(i);
        }
        notice.write(Notice(format!("Modelo rehecho: {id}")));
        Ok(said)
    } else {
        notice.write(Notice(format!("No se ha podido rehacer {id}: el coche sigue como estaba")));
        Err(if said.is_empty() { format!("mira {}", log(&id).display()) } else { said })
    };
    shop.last = Some((id, result));
    shop.job = None;
}
