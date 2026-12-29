//! El modelo de cada coche: `coche.glb`, `coche.json` y sus texturas, como los deja
//! `tools/convierte.py` y como los dibuja el juego (`city_render::car_models`).
//!
//! Tres niveles de detalle por distancia. Todas las piezas, menos las ruedas, comparten origen, a
//! 0,75 m del suelo; el morro mira a −Z.

use crate::cars::{car_dirs, Car, CarFile, Drives, WriteOver};
use crate::convoy::Convoy;
use crate::tuning::{class, stock, tuned, write, Tuning};
use crate::vehicle::VehicleSpec;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfAssetLabel;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use car_files::{model, SOURCE};
pub use car_files::model::{ORIGIN_M, PIECES};
use std::path::{Path, PathBuf};

/// Hasta dónde se ve el detalle completo y el medio (m).
pub const NEAR_M: f32 = 18.0;
pub const MID_M: f32 = 55.0;

/// Nivel de detalle de una pieza: 0 cerca, 1 a media distancia, 2 de lejos.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detail(pub u8);

/// Pieza del coche, con su nombre (de lejos solo hay dos: `pintura` y `resto`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece(pub &'static str);

/// Rueda dibujada: sigue a la suspensión, a la dirección y al avance.
#[derive(Component, Debug)]
pub struct Wheel {
    /// Sitio en el coche, en los ejes del chasis.
    pub at: Vec3,
    pub radius: f32,
    /// Orden en `coche.json`.
    pub index: usize,
    /// Lo girado hasta ahora (rad).
    pub rolled: f32,
}

/// Lo que se sabe del modelo sin cargarlo en la gráfica.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub wheels: Vec<Vec3>,
    pub radius: f32,
    /// Las que llevan la otra malla de rueda, y su radio.
    pub twin: (Vec<usize>, f32),
    pub beacons: Vec<Vec3>,
    /// Chapa y todo lo que no son ruedas.
    bounds: (Vec3, Vec3),
    /// Triángulos de cada malla, en el orden del archivo.
    pub triangles: Vec<usize>,
    /// Archivos de `atlas`, `arm` y (si la lleva) `pintura`.
    pub images: (String, String, Option<String>),
    /// Lo que ocupan en disco sus archivos (bytes).
    pub files: Vec<(String, u64)>,
    /// Como se ha leído: de aquí sale la caja de choque, igual que en el juego.
    read: model::Model,
}

impl Model {
    pub fn read(dir: &Path) -> Result<Self, String> {
        let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().to_string_lossy().into_owned(), e.metadata().ok()?.len()))).collect();
        files.sort();
        Ok(Self::new(model::Model::read(dir)?, files))
    }

    fn new(read: model::Model, files: Vec<(String, u64)>) -> Self {
        let spots = |v: &[[f32; 3]]| v.iter().copied().map(Vec3::from).collect();
        Self {
            wheels: spots(&read.wheels),
            radius: read.radius,
            twin: read.twin.clone(),
            beacons: spots(&read.beacons),
            bounds: (read.bounds.0.into(), read.bounds.1.into()),
            triangles: read.triangles.clone(),
            images: read.images.clone(),
            files,
            read,
        }
    }

    /// Ancho de la caja de choque, alto desde el suelo y largo (m).
    pub fn size(&self, drives: Drives) -> Vec3 {
        Vec3::from(self.read.size(drives)).max(Vec3::splat(0.1))
    }

    /// Medidas de la chapa, con retrovisores (m).
    pub fn outside(&self) -> Vec3 {
        let (lo, hi) = self.bounds;
        Vec3::new(hi.x - lo.x, hi.y + ORIGIN_M, hi.z - lo.z)
    }

    /// Esquinas de todo el dibujo, ruedas incluidas, con el suelo en `-ORIGIN_M`.
    pub fn frame(&self) -> (Vec3, Vec3) {
        let r = Vec3::new(0.0, self.radius, self.radius);
        self.wheels.iter().fold(self.bounds, |(lo, hi), w| (lo.min(w - r), hi.max(w + r)))
    }

    /// Esquinas de todo lo que no son ruedas.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.bounds
    }

    /// Lo más lejos del centro que lleva una rueda (m): si es casi nada, se inclina en las curvas.
    pub fn half_track(&self) -> f32 {
        self.wheels.iter().map(|w| w.x.abs()).fold(0.0, f32::max)
    }

    /// Triángulos que se dibujan a cada nivel de detalle, con todas las ruedas.
    pub fn drawn(&self) -> [usize; 3] {
        let n = PIECES.len();
        let t = |i: usize| self.triangles.get(i).copied().unwrap_or(0);
        let level = |k: usize| {
            let twins = self.twin.0.len();
            (0..n - 1).map(|i| t(k * n + i)).sum::<usize>() + (self.wheels.len() - twins) * t(k * n + n - 1) + twins * t(2 * n + 2 + k)
        };
        [level(0), level(1), t(2 * n) + t(2 * n + 1)]
    }

    /// ¿Gira esta rueda con el volante? Las del eje de delante, si hay más de uno.
    pub fn steers(&self, k: usize) -> bool {
        let front = self.wheels.iter().map(|w| w.z).fold(f32::MAX, f32::min);
        let rear = self.wheels.iter().map(|w| w.z).fold(f32::MIN, f32::max);
        rear - front > 0.5 && self.wheels[k].z < front + 0.3
    }
}

/// Un coche con lo guardado y lo que se está cambiando.
#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub file: CarFile,
    pub saved_file: CarFile,
    pub tuning: Tuning,
    pub saved_tuning: Tuning,
    pub model: Model,
    /// Lo que lleva enganchado, sus orugas y las medidas que no da su clase.
    pub convoy: Convoy,
    /// Los modelos de lo enganchado, en el orden de `convoy.links`.
    pub parts: Vec<Model>,
}

impl Entry {
    fn read(dir: &Path) -> Result<(Self, Vec<String>), String> {
        let car = Car::read(dir)?;
        let model = Model::read(dir)?;
        let (convoy, parts) = Convoy::read(dir)?;
        let notes = Tuning::read(dir).1;
        Ok((Self { id: car.id, saved_file: car.file.clone(), file: car.file, saved_tuning: car.tuning.clone(), tuning: car.tuning, model, convoy, parts }, notes))
    }

    /// Como sale sin ajustes.
    pub fn stock(&self) -> VehicleSpec {
        let spec = stock(class(self.file.drives), &self.file, self.model.size(self.file.drives));
        if self.file.drives == Drives::Camion { self.convoy.fit(spec) } else { spec }
    }

    /// Esquinas de todo el dibujo, con lo que arrastra puesto en línea.
    pub fn frame(&self) -> (Vec3, Vec3) {
        let mut at = vec![Vec3::ZERO];
        self.convoy.links.iter().zip(&self.parts).fold(self.model.frame(), |(lo, hi), (l, m)| {
            let here = at[l.to] + l.hitch - l.here;
            at.push(here);
            let (a, b) = m.frame();
            (lo.min(a + here), hi.max(b + here))
        })
    }

    /// Cuánto más lejos cambia el detalle: lo que mide 40 m se ve entero desde lejos.
    pub fn sight(&self) -> f32 {
        let (lo, hi) = self.frame();
        if self.convoy.is_plain() { 1.0 } else { ((hi - lo).max_element() / 7.0).max(1.0) }
    }

    pub fn spec(&self) -> VehicleSpec {
        tuned(self.stock(), &self.tuning)
    }

    /// Sin guardar.
    pub fn changed(&self) -> bool {
        self.tuning != self.saved_tuning || self.file != self.saved_file
    }

    pub fn matches(&self, search: &str) -> bool {
        search.split_whitespace().all(|w| {
            let w = w.to_lowercase();
            self.id.contains(&w) || self.file.name.to_lowercase().contains(&w) || self.file.drives.label().to_lowercase().contains(&w) || self.file.tags.iter().any(|t| t.contains(&w))
        })
    }
}

/// Todos los coches de `listos`.
#[derive(Resource, Default)]
pub struct Garage {
    pub dir: PathBuf,
    pub cars: Vec<Entry>,
    /// Lo que no se ha podido usar.
    pub notes: Vec<String>,
}

impl Garage {
    pub fn read(dir: &Path) -> Self {
        let mut out = Self { dir: dir.into(), ..default() };
        for folder in car_dirs(dir) {
            let id = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
            match Entry::read(&folder) {
                Ok((e, notes)) => {
                    out.cars.push(e);
                    out.notes.extend(notes.into_iter().map(|n| format!("{id}: {n}")));
                }
                Err(e) => out.notes.push(format!("{id}: {e}")),
            }
        }
        out
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.cars.iter().position(|c| c.id == id)
    }

    /// Escribe en disco lo cambiado de un coche.
    pub fn save(&mut self, i: usize) -> Result<(), String> {
        let car = &mut self.cars[i];
        let dir = self.dir.join(&car.id);
        if car.file != car.saved_file {
            if let Some(p) = car.file.problems().into_iter().next() {
                return Err(p);
            }
            let path = dir.join("ficha.toml");
            let old = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let new = car.file.write_over(&old)?;
            // Se relee antes de escribir: una ficha estropeada dejaría el coche sin salir.
            if toml::from_str::<CarFile>(&new).is_err() {
                return Err("la ficha no ha quedado bien escrita; no se ha guardado".into());
            }
            std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
            car.saved_file = car.file.clone();
        }
        write(&car.tuning, &dir).map_err(|e| format!("conduccion.toml: {e}"))?;
        car.saved_tuning = car.tuning.clone();
        Ok(())
    }

    /// Vuelve a leer el modelo del disco, tras rehacerlo.
    pub fn refresh(&mut self, i: usize) -> Result<(), String> {
        let dir = self.dir.join(&self.cars[i].id);
        let (model, (convoy, parts)) = (Model::read(&dir)?, Convoy::read(&dir)?);
        let car = &mut self.cars[i];
        (car.model, car.convoy, car.parts) = (model, convoy, parts);
        Ok(())
    }
}

/// Lo que ocupa sitio en la gráfica: solo lo del coche que se ve.
pub struct Look {
    pub meshes: Vec<Handle<Mesh>>,
    images: Vec<Handle<Image>>,
    pub paint: Handle<StandardMaterial>,
    solid: Handle<StandardMaterial>,
    decal: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    pub head: Handle<StandardMaterial>,
    pub tail: Handle<StandardMaterial>,
}

/// Brillo de faros y pilotos: apagados y encendidos.
pub const HEAD: (f32, f32) = (3.0, 2600.0);
pub const TAIL: (f32, f32) = (2.0, 260.0);

/// Color de la chapa: brillante con algo de metal.
pub fn car_paint([r, g, b]: [f32; 3]) -> StandardMaterial {
    StandardMaterial { base_color: Color::srgb(r, g, b), metallic: 0.30, perceptual_roughness: 0.20, reflectance: 0.65, ..default() }
}

impl Look {
    pub fn load(id: &str, m: &Model, tint: [f32; 3], assets: &AssetServer, materials: &mut Assets<StandardMaterial>) -> Self {
        let image = |file: &str, srgb: bool| {
            assets
                .load_builder()
                .with_settings(move |s: &mut ImageLoaderSettings| {
                    s.is_srgb = srgb;
                    s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                        address_mode_u: ImageAddressMode::Repeat,
                        address_mode_v: ImageAddressMode::Repeat,
                        mag_filter: ImageFilterMode::Linear,
                        min_filter: ImageFilterMode::Linear,
                        mipmap_filter: ImageFilterMode::Linear,
                        anisotropy_clamp: 8,
                        ..default()
                    });
                })
                .load(format!("{SOURCE}://{id}/{file}"))
        };
        let (atlas, arm) = (image(&m.images.0, true), image(&m.images.1, false));
        let paint = m.images.2.as_deref().map(|f| image(f, true));
        let solid = StandardMaterial { base_color_texture: Some(atlas.clone()), metallic_roughness_texture: Some(arm.clone()), metallic: 1.0, perceptual_roughness: 1.0, ..default() };
        let lamp = |k: f32| StandardMaterial { emissive: LinearRgba::rgb(k, k, k), emissive_texture: Some(atlas.clone()), ..solid.clone() };
        let count = PIECES.len() * 2 + if m.twin.0.is_empty() { 2 } else { 4 };
        Self {
            meshes: (0..count).map(|i| assets.load(GltfAssetLabel::Primitive { mesh: i, primitive: 0 }.from_asset(format!("{SOURCE}://{id}/coche.glb")))).collect(),
            images: [Some(atlas.clone()), Some(arm), paint.clone()].into_iter().flatten().collect(),
            paint: materials.add(StandardMaterial { base_color_texture: paint, ..car_paint(tint) }),
            decal: materials.add(StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), depth_bias: 20.0, ..solid.clone() }),
            glass: materials.add(StandardMaterial { base_color: Color::WHITE.with_alpha(0.55), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.05, reflectance: 0.75, ..default() }),
            head: materials.add(lamp(HEAD.0)),
            tail: materials.add(lamp(TAIL.0)),
            solid: materials.add(solid),
        }
    }

    /// `Some(true)` cuando está todo en memoria; `None` si algo ha fallado.
    pub fn loaded(&self, assets: &AssetServer) -> Option<bool> {
        let ids = self.meshes.iter().map(|h| h.id().untyped()).chain(self.images.iter().map(|h| h.id().untyped()));
        let mut all = true;
        for id in ids {
            match assets.get_load_state(id) {
                Some(bevy::asset::LoadState::Failed(_)) => return None,
                Some(bevy::asset::LoadState::Loaded) => {}
                _ => all = false,
            }
        }
        Some(all)
    }

    /// Cuelga las piezas del coche, `up` metros más arriba de lo suyo.
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands, m: &Model, up: f32) {
        let up = Vec3::Y * up;
        let n = PIECES.len();
        for level in 0..2 {
            for (i, piece) in PIECES.into_iter().enumerate() {
                let mat = match piece {
                    "pintura" => &self.paint,
                    "calcas" => &self.decal,
                    "vidrio" => &self.glass,
                    "faros" => &self.head,
                    "pilotos" => &self.tail,
                    _ => &self.solid,
                };
                let bundle = |mesh: usize| (Name::new(piece), Piece(piece), Detail(level as u8), Mesh3d(self.meshes[mesh].clone()), MeshMaterial3d(mat.clone()));
                if piece != "rueda" {
                    parent.spawn((bundle(level * n + i), Transform::from_translation(up)));
                    continue;
                }
                for (k, at) in m.wheels.iter().enumerate() {
                    let twin = m.twin.0.contains(&k);
                    // Las otras ruedas van detrás de las dos mallas de lejos.
                    let mesh = if twin { n * 2 + 2 + level } else { level * n + i };
                    let radius = if twin { m.twin.1 } else { m.radius };
                    parent.spawn((bundle(mesh), Wheel { at: *at + up, radius, index: k, rolled: 0.0 }, Transform::from_translation(*at + up).with_rotation(mirrored(at.x))));
                }
            }
        }
        for (i, (piece, mat)) in [("pintura", &self.paint), ("resto", &self.solid)].into_iter().enumerate() {
            parent.spawn((Name::new("lejos"), Piece(piece), Detail(2), Mesh3d(self.meshes[n * 2 + i].clone()), MeshMaterial3d(mat.clone()), Transform::from_translation(up)));
        }
    }
}

/// La malla es la rueda derecha; la izquierda, girada.
pub fn mirrored(x: f32) -> Quat {
    if x < -0.01 { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY }
}

/// A qué distancia se ve cada nivel, `far` veces la normal; con `only`, uno solo a cualquier distancia.
pub fn range_of(level: Detail, only: Option<u8>, far: f32) -> (VisibilityRange, bool) {
    if let Some(k) = only {
        return (VisibilityRange::abrupt(0.0, f32::MAX), k == level.0);
    }
    let range = match level.0 {
        0 => VisibilityRange::abrupt(0.0, NEAR_M * far),
        1 => VisibilityRange::abrupt(NEAR_M * far, MID_M * far),
        _ => VisibilityRange::abrupt(MID_M * far, f32::MAX),
    };
    (range, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_front_wheels_steer() {
        let model = |wheels: &[[f32; 3]]| Model::new(model::Model { wheels: wheels.to_vec(), radius: 0.3, twin: (vec![], 0.3), beacons: vec![], bounds: ([-0.8; 3], [0.8; 3]), triangles: vec![12, 12], images: default() }, vec![]);
        let car = model(&[[-0.8, -0.4, -1.5], [0.8, -0.4, 1.5]]);
        assert_eq!((car.steers(0), car.steers(1)), (true, false));
        assert!(!model(&[[0.0, 2.25, 0.0]]).steers(0), "una monorrueda no la gira");
    }
}
