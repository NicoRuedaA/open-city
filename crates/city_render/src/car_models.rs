//! Coches con modelo propio (`tools/coches/convierte.py`): los que haya en
//! `assets/coches/`, cada uno en su carpeta (docs/COCHES.md, [`city_proto::cars`]).
//! No van en git: donde falten salen los coches de [`crate::car`].
//!
//! Tres niveles de detalle por distancia. Todas las piezas, menos las ruedas,
//! comparten origen: así se abollan juntas (`city_app::dents`).

use crate::car::{car_paint, CarGlass, Leaning, Wheel, LEAN_PIVOT_M};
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

/// Lo que la chapa sobresale por fuera del centro de la rueda (m). Los retrovisores no cuentan: si contaran,
/// en una calle estrecha no pasaría nadie.
const FENDER_M: f32 = 0.13;
/// En un camión, la caja sobresale más.
const TRUCK_FENDER_M: f32 = 0.24;
/// Lo que se le quita a la caja por cada punta (m), para que los golpes entren un poco en la chapa.
const BUMPER_M: f32 = 0.04;

/// Ancho y largo de la caja de choque: los de la malla de cerca de `coche.glb`, de la que solo se lee el índice.
fn read_size(path: &Path, wheels: &[Vec3], radius: f32, drives: Drives) -> Option<Vec3> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0; 20];
    file.read_exact(&mut head).ok()?;
    let mut text = vec![0; u32::from_le_bytes(head[12..16].try_into().ok()?) as usize];
    file.read_exact(&mut text).ok()?;
    box_size(&serde_json::from_slice(&text).ok()?, wheels, radius, drives)
}

fn box_size(gltf: &serde_json::Value, wheels: &[Vec3], radius: f32, drives: Drives) -> Option<Vec3> {
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    // La rueda, la última de las de cerca, va medida desde su propio centro.
    for mesh in gltf["meshes"].as_array()?.iter().take(PIECES.len() - 1) {
        for part in mesh["primitives"].as_array()? {
            let at = &gltf["accessors"][part["attributes"]["POSITION"].as_u64()? as usize];
            let end = |k: &str| Some(Vec3::new(at[k][0].as_f64()? as f32, at[k][1].as_f64()? as f32, at[k][2].as_f64()? as f32));
            (lo, hi) = (lo.min(end("min")?), hi.max(end("max")?));
        }
    }
    let track = wheels.iter().map(|w| w.x.abs()).fold(0.0, f32::max);
    // En una monorrueda, la rueda es lo que más ocupa.
    for w in wheels {
        let r = Vec3::new(0.0, radius, radius);
        (lo, hi) = (lo.min(w - r), hi.max(w + r));
    }
    let widest = match drives {
        Drives::Patinete => f32::MAX,
        Drives::Camion => 2.0 * (track + TRUCK_FENDER_M),
        _ => 2.0 * (track + FENDER_M),
    };
    let size = Vec3::new((hi.x - lo.x).min(widest), hi.y + 0.75, hi.z - lo.z - 2.0 * BUMPER_M);
    (size.min_element() > 0.1).then_some(size)
}

/// Sitio de las ruedas, su radio y (si es patrulla) los focos del puente, de `coche.json`.
type Meta = (Vec<Vec3>, f32, Vec<Vec3>, (Vec<usize>, f32));

fn read_meta(text: &str) -> Option<Meta> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let num = |v: &serde_json::Value| v.as_f64().map(|n| n as f32);
    let vec3 = |w: &serde_json::Value| Some(Vec3::new(num(&w[0])?, num(&w[1])?, num(&w[2])?));
    let wheels = v["wheels"].as_array()?.iter().map(vec3).collect::<Option<Vec<_>>>()?;
    let beacons = v
        .get("beacons")
        .and_then(|b| b.as_array())
        .and_then(|arr| arr.iter().map(vec3).collect::<Option<Vec<_>>>())
        .unwrap_or_default();
    let radius = num(&v["radius"])?;
    let twin = v["twin"].as_array().map(|a| a.iter().filter_map(|i| Some(i.as_u64()? as usize)).collect()).unwrap_or_default();
    Some((wheels, radius, beacons, (twin, num(&v["twin_radius"]).unwrap_or(radius))))
}

#[cfg(test)]
fn read_wheels(text: &str) -> Option<(Vec<Vec3>, f32)> {
    read_meta(text).map(|(w, r, ..)| (w, r))
}

impl RealCars {
    /// `root`: carpeta de assets en disco. `city`: la de la ciudad, que puede cambiar los grupos.
    /// Busca las patrullas o los demás; devuelve también lo que no se ha podido usar. No los carga
    /// todavía: eso, con [`RealCars::ready`], cuando sale cada uno.
    pub fn load(root: &Path, city: &Path, police: bool, assets: &AssetServer, materials: &mut Assets<StandardMaterial>) -> (Self, Vec<String>) {
        let (garage, mut notes) = Garage::read(&root.join("coches"), Some(city));
        let mut models = HashMap::new();
        for car in garage.cars.iter().filter(|c| c.file.is_police() == police) {
            let dir = root.join("coches").join(&car.id);
            let Some((wheels, radius, beacons, twin)) = std::fs::read_to_string(dir.join("coche.json")).ok().and_then(|t| read_meta(&t)) else {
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
            let Some(size) = read_size(&dir.join("coche.glb"), &wheels, radius, car.file.drives) else {
                notes.push(format!("coche «{}»: coche.glb está mal", car.id));
                continue;
            };
            // Sin KTX-Software el conversor deja PNG.
            let image = |name: &str| ["ktx2", "png"].map(|x| format!("{name}.{x}")).into_iter().find(|f| dir.join(f).exists());
            let (Some(atlas), Some(arm)) = (image("atlas"), image("arm")) else {
                notes.push(format!("coche «{}»: falta la textura `atlas` o `arm`", car.id));
                continue;
            };
            models.insert(car.id.clone(), Model { wheels, radius, twin, beacons, size, images: (atlas, arm, image("pintura")), look: None });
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
        let image = |file: &str, srgb: bool| repeated_texture(assets, format!("coches/{}/{file}", car.name()), srgb);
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
        let mesh = |i: usize| assets.load(GltfAssetLabel::Primitive { mesh: i, primitive: 0 }.from_asset(format!("coches/{}/coche.glb", car.name())));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_box_is_as_long_as_the_car_and_leaves_the_mirrors_out() {
        let part = |lo: [f32; 3], hi: [f32; 3]| serde_json::json!({ "min": lo, "max": hi });
        let gltf = serde_json::json!({
            "accessors": [part([-1.05, -0.6, -3.0], [1.05, 0.7, 2.9]), part([-0.8, -0.6, -2.0], [0.8, 0.7, 3.0])],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }, { "primitives": [{ "attributes": { "POSITION": 1 } }] }],
        });
        let wheels = [Vec3::new(-0.8, -0.4, -1.5), Vec3::new(0.8, -0.4, 1.5)];
        let size = box_size(&gltf, &wheels, 0.3, Drives::Berlina).unwrap();
        assert!((size - Vec3::new(1.86, 1.45, 5.92)).abs().max_element() < 1e-3, "{size}");
        assert!(box_size(&serde_json::json!({}), &[], 0.3, Drives::Berlina).is_none());
        // Una monorrueda abulta lo que su rueda.
        let size = box_size(&gltf, &[Vec3::new(0.0, 2.25, 0.0)], 3.5, Drives::Patinete).unwrap();
        assert!((size - Vec3::new(2.1, 6.5, 6.92)).abs().max_element() < 1e-3, "{size}");
    }

    #[test]
    fn wheel_file_is_read_and_bad_ones_are_ignored() {
        let (w, r) = read_wheels(r#"{"wheels": [[-0.9, -0.4, -1.5], [0.9, -0.4, -1.5]], "radius": 0.33}"#).unwrap();
        assert_eq!(w[1], Vec3::new(0.9, -0.4, -1.5));
        assert!((r - 0.33).abs() < 1e-6);
        let (.., twin) = read_meta(r#"{"wheels": [[0, 0, 0], [0, 0, 1]], "radius": 0.5, "twin": [1], "twin_radius": 0.4}"#).unwrap();
        assert_eq!(twin, (vec![1], 0.4));
        assert!(read_wheels("{}").is_none());
        assert!(read_wheels("nada").is_none());
    }
}
