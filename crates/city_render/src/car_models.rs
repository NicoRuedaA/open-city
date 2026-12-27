//! Coches con modelo propio (`tools/coches/convierte.py`): los que haya en
//! `assets/coches/`, cada uno en su carpeta (docs/COCHES.md, [`city_proto::cars`]).
//! No van en git: donde falten salen los coches de [`crate::car`].
//!
//! Tres niveles de detalle por distancia. Todas las piezas, menos las ruedas,
//! comparten origen: así se abollan juntas (`city_app::dents`).

use crate::car::{car_paint, CarGlass, Wheel};
use crate::facade_materials::repeated_texture;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use city_proto::cars::{Car, Drives, Garage};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Hasta dónde se ve el detalle completo y el medio (m).
const NEAR_M: f32 = 18.0;
const MID_M: f32 = 55.0;

/// Orden de las mallas en `coche.glb` (`PIEZAS` en el conversor).
const PIECES: [&str; 7] = ["pintura", "resto", "calcas", "vidrio", "faros", "pilotos", "rueda"];

/// Coches distintos que se cargan de una vez, los más frecuentes: cada uno ocupa sitio en la gráfica.
const MOST_STREET: usize = 24;
const MOST_POLICE: usize = 12;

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

struct Model {
    meshes: Vec<Handle<Mesh>>,
    paint: Option<Handle<Image>>,
    solid: Handle<StandardMaterial>,
    decal: Handle<StandardMaterial>,
    head: Handle<StandardMaterial>,
    tail: Handle<StandardMaterial>,
    wheels: Vec<Vec3>,
    radius: f32,
    beacons: Vec<Vec3>,
}

/// Coches encontrados en disco, con su modelo.
#[derive(Default)]
pub struct RealCars {
    garage: Garage,
    models: HashMap<String, Model>,
    glass: Handle<StandardMaterial>,
}

/// Sitio de las ruedas, su radio y (si es patrulla) los focos del puente, de `coche.json`.
fn read_meta(text: &str) -> Option<(Vec<Vec3>, f32, Vec<Vec3>)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let num = |v: &serde_json::Value| v.as_f64().map(|n| n as f32);
    let vec3 = |w: &serde_json::Value| Some(Vec3::new(num(&w[0])?, num(&w[1])?, num(&w[2])?));
    let wheels = v["wheels"].as_array()?.iter().map(vec3).collect::<Option<Vec<_>>>()?;
    let beacons = v
        .get("beacons")
        .and_then(|b| b.as_array())
        .and_then(|arr| arr.iter().map(vec3).collect::<Option<Vec<_>>>())
        .unwrap_or_default();
    Some((wheels, num(&v["radius"])?, beacons))
}

#[cfg(test)]
fn read_wheels(text: &str) -> Option<(Vec<Vec3>, f32)> {
    read_meta(text).map(|(w, r, _)| (w, r))
}

impl RealCars {
    /// `root`: carpeta de assets en disco. `city`: la de la ciudad, que puede cambiar los grupos.
    /// Carga las patrullas o los demás; devuelve también lo que no se ha podido usar.
    pub fn load(root: &Path, city: &Path, police: bool, assets: &AssetServer, materials: &mut Assets<StandardMaterial>) -> (Self, Vec<String>) {
        let (garage, mut notes) = Garage::read(&root.join("coches"), Some(city));
        let mut wanted: Vec<_> = garage.cars.iter().filter(|c| c.file.is_police() == police).collect();
        wanted.sort_by_key(|c| std::cmp::Reverse(c.file.frequency));
        let most = if police { MOST_POLICE } else { MOST_STREET };
        if wanted.len() > most {
            notes.push(format!("hay {} coches y se usan los {most} de más `frecuencia`", wanted.len()));
            wanted.truncate(most);
        }
        let mut models = HashMap::new();
        for car in wanted {
            let dir = root.join("coches").join(&car.id);
            let Some((wheels, radius, beacons)) = std::fs::read_to_string(dir.join("coche.json")).ok().and_then(|t| read_meta(&t)) else {
                notes.push(format!("coche «{}»: falta coche.json o está mal", car.id));
                continue;
            };
            if !dir.join("coche.glb").is_file() {
                notes.push(format!("coche «{}»: falta coche.glb", car.id));
                continue;
            }
            if police && beacons.len() < 2 {
                notes.push(format!("coche «{}»: es de policía y no tiene luces (`beacons` en coche.json)", car.id));
                continue;
            }
            // Sin KTX-Software el conversor deja PNG.
            let image = |name: &str, srgb: bool| {
                let file = ["ktx2", "png"].map(|x| format!("{name}.{x}")).into_iter().find(|f| dir.join(f).exists())?;
                Some(repeated_texture(assets, format!("coches/{}/{file}", car.id), srgb))
            };
            let (Some(atlas), Some(arm)) = (image("atlas", true), image("arm", false)) else {
                notes.push(format!("coche «{}»: falta la textura `atlas` o `arm`", car.id));
                continue;
            };
            let solid = StandardMaterial {
                base_color_texture: Some(atlas.clone()),
                metallic_roughness_texture: Some(arm),
                metallic: 1.0,
                perceptual_roughness: 1.0,
                ..default()
            };
            let lamp = |k: f32| StandardMaterial { emissive: LinearRgba::rgb(k, k, k), emissive_texture: Some(atlas.clone()), ..solid.clone() };
            let (head, tail) = (lamp(3.0), lamp(2.0));
            let mesh = |i: usize| assets.load(GltfAssetLabel::Primitive { mesh: i, primitive: 0 }.from_asset(format!("coches/{}/coche.glb", car.id)));
            models.insert(
                car.id.clone(),
                Model {
                    meshes: (0..PIECES.len() * 2 + 2).map(mesh).collect(),
                    paint: image("pintura", true),
                    decal: materials.add(StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), depth_bias: 20.0, ..solid.clone() }),
                    solid: materials.add(solid),
                    head: materials.add(head),
                    tail: materials.add(tail),
                    wheels,
                    radius,
                    beacons,
                },
            );
        }
        // El tono de cada luna va en el color de sus vértices; aclarado, que
        // ahora dentro hay quien conduce.
        let glass = materials.add(StandardMaterial { base_color: Color::WHITE.with_alpha(0.55), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.05, reflectance: 0.75, ..default() });
        (Self { garage, models, glass }, notes)
    }

    /// Faros y pilotos, que brillan de verdad de noche.
    pub fn note_lamps(&self, commands: &mut Commands) {
        let grey = |k: f32| LinearRgba::rgb(k, k, k);
        for m in self.models.values() {
            crate::weather::note_bulb(commands, &m.head, grey(3.0), grey(2600.0));
            crate::weather::note_bulb(commands, &m.tail, grey(2.0), grey(260.0));
        }
    }

    /// Un coche de ese grupo ([`Garage::pick`]) que se pueda dibujar.
    pub fn pick(&self, group: &str, drives: Option<Drives>, seed: usize) -> Option<RealCar> {
        self.garage.pick(group, drives, seed, |c| self.models.contains_key(&c.id)).cloned().map(RealCar)
    }

    /// Los que se han cargado.
    pub fn all(&self) -> impl Iterator<Item = RealCar> {
        self.garage.cars.iter().filter(|c| self.models.contains_key(&c.id)).cloned().map(RealCar)
    }

    /// El de esa carpeta, si se puede dibujar.
    pub fn named(&self, id: &str) -> Option<RealCar> {
        self.garage.get(id).filter(|c| self.models.contains_key(&c.id)).cloned().map(RealCar)
    }

    pub fn beacons(&self, car: &RealCar) -> &[Vec3] {
        self.models.get(car.name()).map_or(&[], |m| m.beacons.as_slice())
    }

    /// Chapa de ese coche en un color; blanco la deja como viene.
    pub fn paint(&self, car: &RealCar, [r, g, b]: [f32; 3], materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        let texture = self.models.get(car.name()).and_then(|m| m.paint.clone());
        materials.add(StandardMaterial { base_color_texture: texture, ..car_paint(r, g, b) })
    }

    /// Cuelga las piezas del coche. No hace nada si no está en disco.
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands, car: &RealCar, paint: &Handle<StandardMaterial>) {
        let Some(m) = self.models.get(car.name()) else { return };
        let n = PIECES.len();
        for (level, range) in [(0, VisibilityRange::abrupt(0.0, NEAR_M)), (n, VisibilityRange::abrupt(NEAR_M, MID_M))] {
            for (i, piece) in PIECES.into_iter().enumerate() {
                let mesh = Mesh3d(m.meshes[level + i].clone());
                let mat = match piece {
                    "pintura" => paint,
                    "calcas" => &m.decal,
                    "vidrio" => &self.glass,
                    "faros" => &m.head,
                    "pilotos" => &m.tail,
                    _ => &m.solid,
                };
                let bundle = (Name::new(piece), mesh, MeshMaterial3d(mat.clone()), range.clone());
                if piece == "rueda" {
                    for at in &m.wheels {
                        // La malla es la rueda derecha; la izquierda, girada.
                        let turn = if at.x < 0.0 { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY };
                        parent.spawn((bundle.clone(), Dentable, Wheel::new(m.radius), Transform::from_translation(*at).with_rotation(turn)));
                    }
                    continue;
                }
                let mut e = parent.spawn((bundle, Dentable, Transform::default()));
                // Las lunas saltan con el fuego y las calcas se queman.
                if matches!(piece, "vidrio" | "calcas") {
                    e.insert(CarGlass);
                }
            }
        }
        for (i, mat) in [paint, &m.solid].into_iter().enumerate() {
            parent.spawn((
                Name::new("lejos"),
                Mesh3d(m.meshes[n * 2 + i].clone()),
                MeshMaterial3d(mat.clone()),
                VisibilityRange::abrupt(MID_M, f32::MAX),
                Dentable,
                Transform::default(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_file_is_read_and_bad_ones_are_ignored() {
        let (w, r) = read_wheels(r#"{"wheels": [[-0.9, -0.4, -1.5], [0.9, -0.4, -1.5]], "radius": 0.33}"#).unwrap();
        assert_eq!(w[1], Vec3::new(0.9, -0.4, -1.5));
        assert!((r - 0.33).abs() < 1e-6);
        assert!(read_wheels("{}").is_none());
        assert!(read_wheels("nada").is_none());
    }
}
