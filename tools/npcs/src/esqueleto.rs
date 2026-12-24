//! El esqueleto de los modelos del juego (nombres `Bip01`) puesto dentro de una
//! persona del generador, y las animaciones de aquel ajustadas a su talla.
//!
//! Las animaciones guardan el giro de cada hueso. Para que sirvan tal cual, cada
//! hueso nuevo tiene que apuntar hacia el siguiente igual que en el modelo del
//! que vienen: solo cambian el largo y el sitio.

use crate::glb::Glb;
use body_core::Rig;
use glam::{DMat4, DQuat, DVec3};
use std::path::Path;

pub struct Track {
    /// Hueso del esqueleto nuevo.
    pub bone: usize,
    pub times: Vec<f32>,
    pub turns: Vec<DQuat>,
}

pub struct Clip {
    pub name: String,
    pub tracks: Vec<Track>,
    /// Sitio de la pelvis en cada momento.
    pub pelvis_times: Vec<f32>,
    pub pelvis: Vec<DVec3>,
}

/// El modelo que presta esqueleto y animaciones.
pub struct Donor {
    /// Giro y sitio de cada hueso en reposo, en el orden de [`BONES`].
    turns: Vec<DQuat>,
    places: Vec<DVec3>,
    clips: Vec<Clip>,
}

pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub turn: DQuat,
    pub place: DVec3,
}

impl Bone {
    pub fn matrix(&self) -> DMat4 {
        DMat4::from_rotation_translation(self.turn, self.place)
    }
}

pub struct Skeleton {
    pub bones: Vec<Bone>,
    pub clips: Vec<Clip>,
    /// Largo de las piernas comparado con el modelo de origen.
    pub stride: f64,
}

/// Cómo se coloca un hueso.
#[derive(Clone, Copy, PartialEq)]
enum Fit {
    /// Guarda la postura propia de la persona.
    Own,
    /// Apunta a la articulación que se dice.
    Towards(usize),
    /// Igual, pero solo gira sobre la vertical: las suelas siguen planas.
    Level(usize),
}

struct Spec {
    name: String,
    parent: Option<usize>,
    /// Articulación del generador.
    joint: usize,
    fit: Fit,
}

/// Huesos en orden (cada uno después de su padre).
fn specs() -> Vec<Spec> {
    let mut list: Vec<Spec> = Vec::new();
    let mut add = |name: String, parent: &str, joint, fit| {
        let parent = list.iter().position(|spec| spec.name == parent);
        list.push(Spec {
            name,
            parent,
            joint,
            fit,
        });
    };
    add("Pelvis".into(), "", 0, Fit::Own);
    add("Spine".into(), "Pelvis", 1, Fit::Own);
    add("Spine1".into(), "Spine", 2, Fit::Own);
    add("Spine2".into(), "Spine1", 3, Fit::Own);
    add("Neck".into(), "Spine2", 4, Fit::Own);
    add("Head".into(), "Neck", 5, Fit::Own);
    for (side, clavicle, hip) in [("R", 8, 56), ("L", 32, 60)] {
        let name = |part: &str| format!("{side} {part}");
        let leg = |part: &str| {
            if part == "Thigh" {
                "Spine".into()
            } else {
                name(part)
            }
        };
        add(name("Thigh"), &leg("Thigh"), hip, Fit::Towards(hip + 1));
        add(name("Calf"), &name("Thigh"), hip + 1, Fit::Towards(hip + 2));
        add(name("Foot"), &name("Calf"), hip + 2, Fit::Level(hip + 3));
        add(name("Toe0"), &name("Foot"), hip + 3, Fit::Own);
        let [arm, elbow, wrist] = [clavicle + 1, clavicle + 2, clavicle + 3];
        add(name("Clavicle"), "Neck", clavicle, Fit::Towards(arm));
        add(
            name("UpperArm"),
            &name("Clavicle"),
            arm,
            Fit::Towards(elbow),
        );
        add(
            name("Forearm"),
            &name("UpperArm"),
            elbow,
            Fit::Towards(wrist),
        );
        add(
            name("Hand"),
            &name("Forearm"),
            wrist,
            Fit::Towards(wrist + 9),
        );
        for finger in 0..5 {
            let first = wrist + 1 + finger * 4;
            let part = |k: usize| match k {
                0 => name(&format!("Finger{finger}")),
                _ => name(&format!("Finger{finger}{k}")),
            };
            for k in 0..3 {
                let parent = if k == 0 { name("Hand") } else { part(k - 1) };
                add(part(k), &parent, first + k, Fit::Towards(first + k + 1));
            }
        }
    }
    list
}

fn vec3(v: [f64; 3]) -> DVec3 {
    DVec3::from(v)
}

impl Donor {
    pub fn load(path: &Path) -> Self {
        let glb = Glb::read(path);
        let nodes = glb.json["nodes"].as_array().unwrap();
        let number = |name: &str| {
            let full = format!("Bip01 {name}");
            nodes
                .iter()
                .position(|node| node["name"] == full.as_str())
                .unwrap_or_else(|| panic!("{}: falta el hueso {full}", path.display()))
        };
        let specs = specs();
        let own: Vec<usize> = specs.iter().map(|spec| number(&spec.name)).collect();
        for (spec, &node) in specs.iter().zip(&own) {
            if let Some(parent) = spec.parent {
                let children = nodes[own[parent]]["children"].as_array().unwrap();
                assert!(
                    children
                        .iter()
                        .any(|child| child.as_u64() == Some(node as u64)),
                    "{} no cuelga de {}",
                    spec.name,
                    specs[parent].name
                );
            }
        }
        // En reposo. Las mallas de origen llevan una escala propia, así que se
        // mira el esqueleto y no a qué están atadas.
        let list = |value: &serde_json::Value| -> Vec<f64> {
            value
                .as_array()
                .map(|v| v.iter().map(|v| v.as_f64().unwrap()).collect())
                .unwrap_or_default()
        };
        let (mut turns, mut places) = (Vec::<DQuat>::new(), Vec::<DVec3>::new());
        for (spec, &node) in specs.iter().zip(&own) {
            let node = &nodes[node];
            let turn = match list(&node["rotation"])[..] {
                [x, y, z, w] => DQuat::from_xyzw(x, y, z, w).normalize(),
                _ => DQuat::IDENTITY,
            };
            let place = match list(&node["translation"])[..] {
                [x, y, z] => DVec3::new(x, y, z),
                _ => DVec3::ZERO,
            };
            let (above, from) = match spec.parent {
                Some(parent) => (turns[parent], places[parent]),
                None => (DQuat::IDENTITY, DVec3::ZERO),
            };
            turns.push((above * turn).normalize());
            places.push(from + above * place);
        }
        let clips = glb.json["animations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|clip| {
                let mut own_clip = Clip {
                    name: clip["name"].as_str().unwrap().into(),
                    tracks: Vec::new(),
                    pelvis_times: Vec::new(),
                    pelvis: Vec::new(),
                };
                for channel in clip["channels"].as_array().unwrap() {
                    let node = channel["target"]["node"].as_u64().unwrap() as usize;
                    let Some(bone) = own.iter().position(|&own| own == node) else {
                        continue;
                    };
                    let sampler = &clip["samplers"][channel["sampler"].as_u64().unwrap() as usize];
                    let times = glb.floats(&sampler["input"]);
                    let values = glb.floats(&sampler["output"]);
                    if channel["target"]["path"] == "rotation" {
                        let turns = values.chunks(4).map(|v| {
                            DQuat::from_xyzw(v[0].into(), v[1].into(), v[2].into(), v[3].into())
                                .normalize()
                        });
                        own_clip.tracks.push(Track {
                            bone,
                            times,
                            turns: turns.collect(),
                        });
                    } else {
                        assert_eq!(bone, 0, "solo se mueve la pelvis");
                        own_clip.pelvis_times = times;
                        let places = values.chunks(3);
                        own_clip.pelvis = places
                            .map(|v| DVec3::new(v[0].into(), v[1].into(), v[2].into()))
                            .collect();
                    }
                }
                own_clip
            });
        let clips = clips.collect();
        Self {
            turns,
            places,
            clips,
        }
    }
}

impl Skeleton {
    /// `to_game` lleva un punto del generador a metros sobre el suelo del juego.
    pub fn fit(donor: &Donor, rig: &Rig, to_game: &dyn Fn(DVec3) -> DVec3) -> Self {
        let specs = specs();
        let child = |joint: usize| specs.iter().position(|spec| spec.joint == joint);
        let bones: Vec<Bone> = specs
            .iter()
            .enumerate()
            .map(|(k, spec)| {
                let rest = donor.turns[k];
                let [x, y, z, w] = rig.turns[spec.joint].map(f64::from);
                let posed = DQuat::from_xyzw(x, y, z, w).normalize();
                let way = |to: usize| vec3(rig.rest[to]) - vec3(rig.rest[spec.joint]);
                let turn = match spec.fit {
                    Fit::Own => rest,
                    Fit::Towards(to) | Fit::Level(to) => {
                        // La punta de los dedos no tiene hueso: la última
                        // falange apunta como la anterior.
                        let donor_way = match child(to) {
                            Some(next) => donor.places[next] - donor.places[k],
                            None => donor.places[k] - donor.places[spec.parent.unwrap()],
                        };
                        let flat = |v: DVec3| match spec.fit {
                            Fit::Level(_) => DVec3::new(v.x, 0.0, v.z),
                            _ => v,
                        };
                        let from = flat(donor_way).normalize();
                        let swing = DQuat::from_rotation_arc(from, flat(way(to)).normalize());
                        posed * swing * rest
                    }
                };
                Bone {
                    name: format!("Bip01 {}", spec.name),
                    parent: spec.parent,
                    turn,
                    place: to_game(vec3(rig.joints[spec.joint])),
                }
            })
            .collect();
        let leg = |place: &dyn Fn(&str) -> DVec3| {
            let [hip, knee, ankle] = ["R Thigh", "R Calf", "R Foot"].map(place);
            hip.distance(knee) + knee.distance(ankle) + ankle.y
        };
        let find = |name: &str| specs.iter().position(|spec| spec.name == name).unwrap();
        let stride = leg(&|name| bones[find(name)].place) / leg(&|name| donor.places[find(name)]);
        let start = donor.places[0];
        let clips = donor.clips.iter().map(|clip| Clip {
            name: clip.name.clone(),
            tracks: clip
                .tracks
                .iter()
                .map(|track| Track {
                    bone: track.bone,
                    times: track.times.clone(),
                    turns: track.turns.clone(),
                })
                .collect(),
            pelvis_times: clip.pelvis_times.clone(),
            pelvis: clip
                .pelvis
                .iter()
                .map(|&place| bones[0].place + (place - start) * stride)
                .collect(),
        });
        let clips = clips.collect();
        Self {
            bones,
            clips,
            stride,
        }
    }

    /// Hueso que sigue a una articulación del generador, o a la más cercana
    /// hacia arriba que tenga uno.
    pub fn followers(rig: &Rig) -> Vec<usize> {
        let specs = specs();
        (0..rig.parents.len())
            .map(|joint| {
                let mut at = Some(joint);
                while let Some(joint) = at {
                    if let Some(bone) = specs.iter().position(|spec| spec.joint == joint) {
                        return bone;
                    }
                    at = rig.parents[joint];
                }
                0
            })
            .collect()
    }

    pub fn number(&self, name: &str) -> usize {
        let full = format!("Bip01 {name}");
        self.bones
            .iter()
            .position(|bone| bone.name == full)
            .unwrap()
    }

    pub fn local(&self, bone: usize) -> (DQuat, DVec3) {
        let own = &self.bones[bone];
        match own.parent {
            None => (own.turn, own.place),
            Some(parent) => {
                let parent = &self.bones[parent];
                let back = parent.turn.inverse();
                (
                    (back * own.turn).normalize(),
                    back * (own.place - parent.place),
                )
            }
        }
    }

    /// Lo que mueve cada hueso los puntos atados a él, en un momento de una
    /// animación.
    pub fn moved(&self, clip: &Clip, frame: usize) -> Vec<DMat4> {
        let time = clip.pelvis_times[frame];
        let mut locals: Vec<_> = (0..self.bones.len()).map(|bone| self.local(bone)).collect();
        locals[0].1 = clip.pelvis[frame];
        for track in &clip.tracks {
            let after = track
                .times
                .partition_point(|&t| t < time)
                .min(track.times.len() - 1);
            locals[track.bone].0 = track.turns[after];
        }
        let mut globals: Vec<DMat4> = Vec::with_capacity(locals.len());
        for (bone, (turn, place)) in locals.into_iter().enumerate() {
            let own = DMat4::from_rotation_translation(turn, place);
            globals.push(match self.bones[bone].parent {
                Some(parent) => globals[parent] * own,
                None => own,
            });
        }
        globals
            .iter()
            .zip(&self.bones)
            .map(|(now, bone)| *now * bone.matrix().inverse())
            .collect()
    }
}
