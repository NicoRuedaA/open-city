//! Guardar un modelo como los lee el juego: un esqueleto, sus animaciones y las mallas atadas a él.

use crate::esqueleto::Skeleton;
use crate::glb::Writer;
use crate::malla::{Shape, Vertex};
use glam::{DQuat, DVec3, Vec3};
use serde_json::{Value, json};
use std::path::Path;

/// Lo que mueve un gesto cada punto de una malla, y cuánto cambia hacia dónde mira.
#[derive(Clone, Default)]
pub struct Moved {
    pub places: Vec<Vec3>,
    pub normals: Vec<Vec3>,
}

/// Un trozo de malla de un solo material.
pub struct Piece {
    pub shape: Shape,
    /// Su número en la lista de materiales.
    pub material: usize,
    /// Con relieve hacen falta los ejes de la textura.
    pub relief: bool,
    /// Color de cada punto, además del de la textura.
    pub tints: Vec<[f32; 4]>,
    /// Un movimiento por cada gesto de [`crate::cara::GESTURES`], o ninguno.
    pub gestures: Vec<Moved>,
}

impl Piece {
    pub fn plain(shape: Shape, material: usize, relief: bool) -> Self {
        Self {
            shape,
            material,
            relief,
            tints: vec![],
            gestures: vec![],
        }
    }
}

/// Una malla con sus trozos. Los que no tienen triángulos no se guardan.
pub fn mesh(data: &mut Writer, name: &str, pieces: &[Piece]) -> Value {
    let mut primitives = Vec::new();
    let mut gestures = false;
    for piece in pieces.iter().filter(|piece| piece.shape.triangles() > 0) {
        let all = &piece.shape.vertices;
        let list = |f: &dyn Fn(&Vertex) -> [f32; 3]| all.iter().map(f).collect::<Vec<_>>();
        let position = data.floats(&list(&|v| v.position.to_array()), true, true);
        let normal = data.floats(&list(&|v| v.normal.to_array()), true, false);
        let uv = data.floats(&all.iter().map(|v| v.uv).collect::<Vec<_>>(), true, false);
        let joints = data.joints(&all.iter().map(|v| v.weights.0).collect::<Vec<_>>());
        let weights = data.floats(
            &all.iter().map(|v| v.weights.1).collect::<Vec<_>>(),
            true,
            false,
        );
        let mut attributes = json!({
            "POSITION": position, "NORMAL": normal, "TEXCOORD_0": uv, "JOINTS_0": joints, "WEIGHTS_0": weights,
        });
        if piece.relief {
            let tangents: Vec<_> = all.iter().map(|v| v.tangent).collect();
            attributes["TANGENT"] = json!(data.floats(&tangents, true, false));
        }
        if !piece.tints.is_empty() {
            attributes["COLOR_0"] = json!(data.floats(&piece.tints, true, false));
        }
        let mut primitive = json!({
            "attributes": attributes, "indices": data.indices(&piece.shape.indices), "material": piece.material,
        });
        if !piece.gestures.is_empty() {
            gestures = true;
            let single = |list: &[Vec3]| list.iter().map(|v| v.to_array()).collect::<Vec<_>>();
            let targets = piece.gestures.iter().map(|moved| {
                json!({
                    "POSITION": data.floats(&single(&moved.places), true, true),
                    "NORMAL": data.floats(&single(&moved.normals), true, false),
                })
            });
            primitive["targets"] = targets.collect();
        }
        primitives.push(primitive);
    }
    let mut mesh = json!({"name": name, "primitives": primitives});
    if gestures {
        let names: Vec<&str> = crate::cara::GESTURES.iter().map(|own| own.0).collect();
        mesh["weights"] = json!(vec![0.0; names.len()]);
        mesh["extras"] = json!({"targetNames": names});
    }
    mesh
}

/// Materiales y texturas de un modelo.
#[derive(Default)]
pub struct Looks {
    pub materials: Vec<Value>,
    textures: Vec<Value>,
    images: Vec<Value>,
}

impl Looks {
    fn texture(&mut self, name: String) -> Value {
        self.images.push(
            json!({"name": name, "uri": format!("tex/{name}.ktx2"), "mimeType": "image/ktx2"}),
        );
        self.textures
            .push(json!({"source": self.images.len() - 1, "sampler": 0}));
        json!({"index": self.textures.len() - 1})
    }

    /// Piel o ropa: color, relieve y brillo.
    pub fn solid(&mut self, name: &str, both_sides: bool) -> usize {
        let color = self.texture(format!("{name}_color"));
        let surface = self.texture(format!("{name}_surface"));
        let normal = self.texture(format!("{name}_normal"));
        self.materials.push(json!({
            "name": name,
            "doubleSided": both_sides,
            "pbrMetallicRoughness": {
                "baseColorTexture": color,
                "metallicRoughnessTexture": surface.clone(),
            },
            "normalTexture": normal,
            "occlusionTexture": surface,
        }));
        self.materials.len() - 1
    }

    /// Pelo: se ve o no se ve, sin medias tintas.
    pub fn strips(&mut self, name: &str) -> usize {
        let color = self.texture(format!("{name}_color"));
        self.materials.push(json!({
            "name": name,
            "alphaMode": "MASK",
            "alphaCutoff": 0.45,
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "metallicFactor": 0, "roughnessFactor": 0.7, "baseColorTexture": color,
            },
        }));
        self.materials.len() - 1
    }

    /// Cristal: con la misma textura que el pelo, pero transparente de verdad.
    pub fn glass(&mut self, name: &str, strips: usize) -> usize {
        let color = self.materials[strips]["pbrMetallicRoughness"]["baseColorTexture"].clone();
        self.materials.push(json!({
            "name": name,
            "alphaMode": "BLEND",
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "metallicFactor": 0, "roughnessFactor": 0.25, "baseColorTexture": color,
            },
        }));
        self.materials.len() - 1
    }
}

/// La primera malla lleva el nombre de la persona; las demás van aparte para poder esconderlas o moverles la cara.
pub fn save(path: &Path, skeleton: &Skeleton, meshes: &[(String, Vec<Piece>)], looks: Looks) {
    let mut data = Writer::default();
    let list: Vec<Value> = (meshes.iter())
        .map(|(name, pieces)| mesh(&mut data, name, pieces))
        .collect();
    let single = |v: DVec3| v.as_vec3().to_array();
    let turned = |q: DQuat| q.as_quat().to_array();
    // Nodo 0, la raíz; 1, la malla; luego los huesos y, al final, las demás mallas.
    let last = skeleton.bones.len() + 2;
    let children: Vec<usize> = ([1, 2].into_iter())
        .chain(last..last + meshes.len() - 1)
        .collect();
    let mut nodes = vec![
        json!({"name": "Bip01", "children": children}),
        json!({"name": meshes[0].0, "mesh": 0, "skin": 0}),
    ];
    for (bone, own) in skeleton.bones.iter().enumerate() {
        let (turn, place) = skeleton.local(bone);
        let children: Vec<usize> = (skeleton.bones.iter().enumerate())
            .filter(|(_, other)| other.parent == Some(bone))
            .map(|(child, _)| child + 2)
            .collect();
        let mut node =
            json!({"name": own.name, "translation": single(place), "rotation": turned(turn)});
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        nodes.push(node);
    }
    for (number, (name, _)) in meshes.iter().enumerate().skip(1) {
        nodes.push(json!({"name": name, "mesh": number, "skin": 0}));
    }
    let inverse: Vec<[f32; 16]> = (skeleton.bones.iter())
        .map(|bone| bone.matrix().inverse().as_mat4().to_cols_array())
        .collect();
    let inverse = data.floats(&inverse, false, false);
    let mut animations = Vec::new();
    for clip in &skeleton.clips {
        let (mut channels, mut samplers) = (Vec::new(), Vec::new());
        let mut add = |node: usize, path: &str, input: usize, output: usize| {
            channels
                .push(json!({"sampler": samplers.len(), "target": {"node": node, "path": path}}));
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
        };
        let mut known: Vec<(Vec<f32>, usize)> = Vec::new();
        let mut input = |data: &mut Writer, times: &Vec<f32>| {
            if let Some((_, number)) = known.iter().find(|(own, _)| own == times) {
                return *number;
            }
            let number = data.floats(&times.iter().map(|&t| [t]).collect::<Vec<_>>(), false, true);
            known.push((times.clone(), number));
            number
        };
        let times = input(&mut data, &clip.pelvis_times);
        let places: Vec<_> = clip.pelvis.iter().map(|&v| single(v)).collect();
        let output = data.floats(&places, false, false);
        add(2, "translation", times, output);
        for track in &clip.tracks {
            let times = input(&mut data, &track.times);
            let turns: Vec<_> = track.turns.iter().map(|&q| turned(q)).collect();
            let output = data.floats(&turns, false, false);
            add(track.bone + 2, "rotation", times, output);
        }
        animations.push(json!({"name": clip.name, "channels": channels, "samplers": samplers}));
    }
    let bones: Vec<usize> = (0..skeleton.bones.len()).map(|bone| bone + 2).collect();
    let json = json!({
        "asset": {"version": "2.0", "generator": "open-city npcs/fabrica"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [0]}],
        "nodes": nodes,
        "meshes": list,
        "skins": [{"inverseBindMatrices": inverse, "joints": bones, "skeleton": 2}],
        "animations": animations,
        "materials": looks.materials,
        "textures": looks.textures,
        "images": looks.images,
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}],
    });
    data.write(json, path);
}
