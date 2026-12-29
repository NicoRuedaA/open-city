//! Coches con modelo propio (`coches/tools/convierte.py`): los que haya en
//! `coches/listos/`, cada uno en su carpeta (docs/COCHES.md, [`city_proto::cars`]).
//! No van en git: donde falten salen los coches de [`crate::car`].
//!
//! Tres niveles de detalle por distancia. Todas las piezas, menos las ruedas,
//! comparten origen: así se abollan juntas (`city_app::dents`).

use crate::car::{car_paint, CarGlass, Leaning, Wheel, LEAN_PIVOT_M};
use crate::facade_materials::repeated_texture;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use car_files::model::PIECES;
use car_files::{DIR, SOURCE};
use city_proto::cars::{Car, Drives, Garage};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Hasta dónde se ve el detalle completo y el medio (m).
const NEAR_M: f32 = 18.0;
const MID_M: f32 = 55.0;

/// Qué modelo lleva un coche, con su ficha.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct RealCar(pub Arc<Car>);

impl RealCar {
    /// Nombre de su carpeta.
    pub fn name(&self) -> &str {
        &self.0.id
    }
}

/// Pieza que no se mueve entera con los golpes: la chapa se hunde donde pega y
/// las ruedas se quedan en su sitio.
#[derive(Component)]
pub struct Dentable;

/// Lo que ocupa sitio en la gráfica: solo se carga de los modelos que salen.
struct Look {
    meshes: Vec<Handle<Mesh>>,
    paint: Option<Handle<Image>>,
    solid: Handle<StandardMaterial>,
    decal: Handle<StandardMaterial>,
    head: Handle<StandardMaterial>,
    tail: Handle<StandardMaterial>,
}

struct Model {
    wheels: Vec<Vec3>,
    radius: f32,
    /// Las que llevan la otra malla de rueda (gemelas de un camión, la de atrás de un patinete), y su radio.
    twin: (Vec<usize>, f32),
    beacons: Vec<Vec3>,
    /// Ancho de la caja de choque, alto desde el suelo y largo (m).
    size: Vec3,
    /// Archivos de `atlas`, `arm` y, si la trae, `pintura`.
    images: (String, String, Option<String>),
    look: Option<Look>,
}

/// Coches encontrados en disco, con su modelo.
#[derive(Default)]
pub struct RealCars {
    garage: Garage,
    models: HashMap<String, Model>,
    glass: Handle<StandardMaterial>,
    assets: Option<AssetServer>,
}

impl RealCars {
    /// `root`: carpeta de assets en disco; los coches están al lado, en [`DIR`]. `city`: la de la ciudad, que puede cambiar los grupos.
    /// Busca las patrullas o los demás; devuelve también lo que no se ha podido usar. No los carga
    /// todavía: eso, con [`RealCars::ready`], cuando sale cada uno.
    pub fn load(root: &Path, city: &Path, police: bool, assets: &AssetServer, materials: &mut Assets<StandardMaterial>) -> (Self, Vec<String>) {
        let folder = root.join("..").join(DIR);
        let (garage, mut notes) = Garage::read(&folder, Some(city));
        let mut models = HashMap::new();
        for car in garage.cars.iter().filter(|c| c.file.is_police() == police) {
            let m = match car_files::model::Model::read(&folder.join(&car.id)) {
                Ok(m) => m,
                Err(e) => {
                    notes.push(format!("coche «{}»: {e}", car.id));
                    continue;
                }
            };
            if police && m.beacons.len() < 2 {
                notes.push(format!("coche «{}»: es de policía y no tiene luces (`beacons` en coche.json)", car.id));
                continue;
            }
            let size = Vec3::from(m.size(car.file.drives));
            if size.min_element() <= 0.1 {
                notes.push(format!("coche «{}»: coche.glb está mal", car.id));
                continue;
            }
            let spots = |v: Vec<[f32; 3]>| v.into_iter().map(Vec3::from).collect();
            models.insert(car.id.clone(), Model { wheels: spots(m.wheels), radius: m.radius, twin: m.twin, beacons: spots(m.beacons), size, images: m.images, look: None });
        }
        // El tono de cada luna va en el color de sus vértices; aclarado, que
        // ahora dentro hay quien conduce.
        let glass = materials.add(StandardMaterial { base_color: Color::WHITE.with_alpha(0.55), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.05, reflectance: 0.75, ..default() });
        (Self { garage, models, glass, assets: Some(assets.clone()) }, notes)
    }

    /// Carga ese modelo, si no lo estaba. Sus faros y pilotos brillan de verdad de noche.
    pub fn ready(&mut self, car: &RealCar, commands: &mut Commands, materials: &mut Assets<StandardMaterial>) {
        let (Some(m), Some(assets)) = (self.models.get_mut(car.name()), &self.assets) else { return };
        if m.look.is_some() {
            return;
        }
        let image = |file: &str, srgb: bool| repeated_texture(assets, format!("{SOURCE}://{}/{file}", car.name()), srgb);
        let (atlas, arm) = (image(&m.images.0, true), image(&m.images.1, false));
        let solid = StandardMaterial {
            base_color_texture: Some(atlas.clone()),
            metallic_roughness_texture: Some(arm),
            metallic: 1.0,
            perceptual_roughness: 1.0,
            ..default()
        };
        let lamp = |k: f32| StandardMaterial { emissive: LinearRgba::rgb(k, k, k), emissive_texture: Some(atlas.clone()), ..solid.clone() };
        let (head, tail) = (materials.add(lamp(3.0)), materials.add(lamp(2.0)));
        let grey = |k: f32| LinearRgba::rgb(k, k, k);
        crate::weather::note_bulb(commands, &head, grey(3.0), grey(2600.0));
        crate::weather::note_bulb(commands, &tail, grey(2.0), grey(260.0));
        let mesh = |i: usize| assets.load(GltfAssetLabel::Primitive { mesh: i, primitive: 0 }.from_asset(format!("{SOURCE}://{}/coche.glb", car.name())));
        m.look = Some(Look {
            meshes: (0..PIECES.len() * 2 + if m.twin.0.is_empty() { 2 } else { 4 }).map(mesh).collect(),
            paint: m.images.2.as_deref().map(|f| image(f, true)),
            decal: materials.add(StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), depth_bias: 20.0, ..solid.clone() }),
            solid: materials.add(solid),
            head,
            tail,
        });
    }

    /// Un coche de ese grupo ([`Garage::pick`]) que se pueda dibujar.
    pub fn pick(&self, group: &str, drives: Option<Drives>, seed: usize) -> Option<RealCar> {
        self.garage.pick(group, drives, seed, |c| self.models.contains_key(&c.id)).cloned().map(RealCar)
    }

    /// Como [`RealCars::pick`], entre los que ya están cargados: cargar otro en marcha da un tirón.
    pub fn pick_loaded(&self, group: &str, drives: Option<Drives>, seed: usize) -> Option<RealCar> {
        self.garage.pick(group, drives, seed, |c| self.models.get(&c.id).is_some_and(|m| m.look.is_some())).cloned().map(RealCar)
    }

    /// Los que se pueden dibujar.
    pub fn all(&self) -> impl Iterator<Item = RealCar> {
        self.garage.cars.iter().filter(|c| self.models.contains_key(&c.id)).cloned().map(RealCar)
    }

    /// El de esa carpeta, si se puede dibujar.
    pub fn named(&self, id: &str) -> Option<RealCar> {
        self.garage.get(id).filter(|c| self.models.contains_key(&c.id)).cloned().map(RealCar)
    }

    /// Ancho, alto desde el suelo y largo de su caja de choque (m).
    pub fn size(&self, car: &RealCar) -> Option<Vec3> {
        self.models.get(car.name()).map(|m| m.size)
    }

    pub fn beacons(&self, car: &RealCar) -> &[Vec3] {
        self.models.get(car.name()).map_or(&[], |m| m.beacons.as_slice())
    }

    /// Chapa de ese coche en un color; blanco la deja como viene.
    pub fn paint(&self, car: &RealCar, [r, g, b]: [f32; 3], materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        let texture = self.models.get(car.name()).and_then(|m| m.look.as_ref()?.paint.clone());
        materials.add(StandardMaterial { base_color_texture: texture, ..car_paint(r, g, b) })
    }

    /// Cuelga las piezas del coche, `up` metros más arriba de lo suyo (el origen, a 0,75 m del suelo).
    /// No hace nada si no está cargado ([`RealCars::ready`]).
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands, car: &RealCar, paint: &Handle<StandardMaterial>, up: f32) {
        let Some((m, look)) = self.models.get(car.name()).and_then(|m| Some((m, m.look.as_ref()?))) else { return };
        if car.0.file.drives == Drives::Patinete {
            let mut whole = parent.spawn((Name::new("patinete"), Leaning::default(), Transform::from_xyz(0.0, up - LEAN_PIVOT_M, 0.0), Visibility::default()));
            whole.with_children(|p| self.pieces(p, m, look, paint, LEAN_PIVOT_M));
        } else {
            self.pieces(parent, m, look, paint, up);
        }
    }

    fn pieces(&self, parent: &mut ChildSpawnerCommands, m: &Model, look: &Look, paint: &Handle<StandardMaterial>, up: f32) {
        let up = Vec3::Y * up;
        let n = PIECES.len();
        for (level, range) in [(0, VisibilityRange::abrupt(0.0, NEAR_M)), (n, VisibilityRange::abrupt(NEAR_M, MID_M))] {
            for (i, piece) in PIECES.into_iter().enumerate() {
                let mesh = Mesh3d(look.meshes[level + i].clone());
                let mat = match piece {
                    "pintura" => paint,
                    "calcas" => &look.decal,
                    "vidrio" => &self.glass,
                    "faros" => &look.head,
                    "pilotos" => &look.tail,
                    _ => &look.solid,
                };
                let bundle = (Name::new(piece), mesh, MeshMaterial3d(mat.clone()), range.clone());
                if piece == "rueda" {
                    for (k, at) in m.wheels.iter().enumerate() {
                        let mut bundle = bundle.clone();
                        let twin = m.twin.0.contains(&k);
                        if twin {
                            // Detrás de las dos de lejos: cerca y media distancia.
                            bundle.1 = Mesh3d(look.meshes[n * 2 + 2 + level / n].clone());
                        }
                        let radius = if twin { m.twin.1 } else { m.radius };
                        // La malla es la rueda derecha; la izquierda, girada.
                        let turn = if at.x < -0.01 { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY };
                        parent.spawn((bundle, Dentable, Wheel::new(radius), Transform::from_translation(*at + up).with_rotation(turn)));
                    }
                    continue;
                }
                let mut e = parent.spawn((bundle, Dentable, Transform::from_translation(up)));
                // Las lunas saltan con el fuego y las calcas se queman.
                if matches!(piece, "vidrio" | "calcas") {
                    e.insert(CarGlass);
                }
            }
        }
        for (i, mat) in [paint, &look.solid].into_iter().enumerate() {
            parent.spawn((
                Name::new("lejos"),
                Mesh3d(look.meshes[n * 2 + i].clone()),
                MeshMaterial3d(mat.clone()),
                VisibilityRange::abrupt(MID_M, f32::MAX),
                Dentable,
                Transform::from_translation(up),
            ));
        }
    }
}
