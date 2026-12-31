//! Movimientos de la biblioteca (`assets/movimientos`) y gestos de la cara.
//!
//! **Nada de esto se usa solo.** Quien quiera que alguien haga algo se lo pone en su
//! [`RocketboxAvatar`](crate::figures::RocketboxAvatar):
//!
//! ```ignore
//! avatar.action = Some(Action::looping("gestos/suplicar"));
//! avatar.face.set(Gesture::Smile, 1.0);
//! ```
//!
//! El paquete se lee la primera vez que se pide algo de él, y cada movimiento se ajusta entonces al
//! cuerpo de quien lo hace (`city_moves`). Hasta que está listo, sigue como estaba. Cuándo usar cada
//! uno está pendiente: `docs/PERSONAS_3D.md`.

use crate::figures::{cast, Figures, RocketboxAvatar};
use bevy::animation::{animated_field, AnimationTargetId};
use bevy::asset::{io::Reader, AssetLoader, LoadContext};
use bevy::gltf::{Gltf, GltfNode};
use bevy::mesh::morph::MorphWeights;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use city_moves::{Pack, Rest, Sex};

/// Algo que alguien está haciendo: el paquete y el nombre, como `gestos/suplicar`. Los nombres están en
/// `assets/movimientos/indice.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub path: String,
    /// Vuelve a empezar al acabar. Si no, se queda en la última postura.
    pub looping: bool,
    /// Por qué segundo va.
    pub at: f32,
}

impl Action {
    pub fn once(path: impl Into<String>) -> Self {
        Self { path: path.into(), looping: false, at: 0.0 }
    }

    pub fn looping(path: impl Into<String>) -> Self {
        Self { looping: true, ..Self::once(path) }
    }
}

/// Lo que sabe hacer una cara. El orden es el de los modelos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Blink,
    Squint,
    WideEyes,
    LookLeft,
    LookRight,
    LookUp,
    LookDown,
    OpenMouth,
    Smile,
    RoundLips,
    WideLips,
    UpperLip,
    LowerLip,
    RaiseBrows,
    LowerBrows,
    Displeasure,
}

impl Gesture {
    pub const ALL: [Gesture; 16] = [
        Gesture::Blink,
        Gesture::Squint,
        Gesture::WideEyes,
        Gesture::LookLeft,
        Gesture::LookRight,
        Gesture::LookUp,
        Gesture::LookDown,
        Gesture::OpenMouth,
        Gesture::Smile,
        Gesture::RoundLips,
        Gesture::WideLips,
        Gesture::UpperLip,
        Gesture::LowerLip,
        Gesture::RaiseBrows,
        Gesture::LowerBrows,
        Gesture::Displeasure,
    ];

    /// Como se llama en los modelos (`npcs/fabrica/src/cara.rs`).
    pub const fn key(self) -> &'static str {
        match self {
            Gesture::Blink => "parpadeo",
            Gesture::Squint => "entornar",
            Gesture::WideEyes => "ojos_abiertos",
            Gesture::LookLeft => "mira_izq",
            Gesture::LookRight => "mira_der",
            Gesture::LookUp => "mira_arriba",
            Gesture::LookDown => "mira_abajo",
            Gesture::OpenMouth => "abrir",
            Gesture::Smile => "sonrisa",
            Gesture::RoundLips => "labios_o",
            Gesture::WideLips => "labios_anchos",
            Gesture::UpperLip => "labio_alto",
            Gesture::LowerLip => "labio_bajo",
            Gesture::RaiseBrows => "cejas_altas",
            Gesture::LowerBrows => "cejas_bajas",
            Gesture::Displeasure => "disgusto",
        }
    }
}

/// La cara de alguien: cuánto de cada gesto se le pide (0 a 1) y cuánto lleva ya. Solo se ve de cerca: los
/// modelos de lejos no tienen gestos.
#[derive(Clone, Debug, Default)]
pub struct Face {
    goal: [f32; Gesture::ALL.len()],
    now: [f32; Gesture::ALL.len()],
}

/// Lo deprisa que cambia la cara: hace la mitad del camino en unos 50 ms.
const FACE_SPEED: f32 = 14.0;
/// Y el cuerpo, al entrar en un movimiento o salir de él.
const ACTION_SPEED: f32 = 9.0;

impl Face {
    pub fn set(&mut self, gesture: Gesture, amount: f32) {
        self.goal[gesture as usize] = amount.clamp(0.0, 1.0);
    }

    pub fn get(&self, gesture: Gesture) -> f32 {
        self.goal[gesture as usize]
    }

    /// La cara de siempre.
    pub fn rest(&mut self) {
        self.goal = [0.0; Gesture::ALL.len()];
    }
}

#[derive(Asset, TypePath)]
pub struct MovePack(Pack);

#[derive(Default, TypePath)]
struct MovePackLoader;

impl AssetLoader for MovePackLoader {
    type Asset = MovePack;
    type Settings = ();
    type Error = BevyError;

    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<MovePack, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(MovePack(Pack::open(bytes)?))
    }

    fn extensions(&self) -> &[&str] {
        &["npc"]
    }
}

/// Un movimiento ajustado a una persona, dentro de su grafo.
#[derive(Clone, Copy)]
pub(crate) struct Ready {
    pub node: AnimationNodeIndex,
    pub seconds: f32,
}

/// Los paquetes abiertos y lo que ya se ha ajustado a alguien.
#[derive(Resource, Default)]
pub struct MoveLibrary {
    packs: HashMap<String, Handle<MovePack>>,
    /// `None`: se intentó y no se puede.
    ready: HashMap<(usize, String), Option<Ready>>,
}

impl MoveLibrary {
    pub(crate) fn find(&self, identity: usize, path: &str) -> Option<Ready> {
        // Sin copiar el nombre en cada fotograma no se puede buscar por la pareja: son pocos.
        self.ready.iter().find(|((own, name), _)| *own == identity && name == path).and_then(|(_, ready)| *ready)
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_asset::<MovePack>().init_asset_loader::<MovePackLoader>().init_resource::<MoveLibrary>();
}

/// El esqueleto de un modelo, y el camino de nombres hasta cada hueso, que es como los busca la animación.
fn skeleton(model: &Gltf, nodes: &Assets<GltfNode>) -> Option<(Rest, Vec<Vec<Name>>)> {
    let root = nodes.get(model.named_nodes.get("Bip01")?)?;
    let mut rest = Rest::default();
    let mut paths: Vec<Vec<Name>> = Vec::new();
    let mut pending: Vec<(&Handle<GltfNode>, Option<usize>)> = root.children.iter().map(|child| (child, None)).collect();
    while let Some((handle, parent)) = pending.pop() {
        let node = nodes.get(handle)?;
        // Solo huesos: ni la malla ni lo que se lleva en la mano.
        if !node.name.starts_with("Bip01 ") {
            continue;
        }
        rest.push(&node.name, parent, node.transform.rotation, node.transform.translation);
        let mut path = parent.map_or_else(|| vec![Name::new("Bip01")], |parent| paths[parent].clone());
        path.push(Name::new(node.name.clone()));
        paths.push(path);
        let number = paths.len() - 1;
        pending.extend(node.children.iter().map(|child| (child, Some(number))));
    }
    (!paths.is_empty()).then_some((rest, paths))
}

fn clip(fitted: city_moves::Fitted, paths: &[Vec<Name>]) -> AnimationClip {
    let mut clip = AnimationClip::default();
    let times = fitted.times;
    let targets = paths.iter().map(|path| AnimationTargetId::from_names(path.iter()));
    for (bone, (target, turns)) in targets.zip(fitted.turns).enumerate() {
        if let Ok(curve) = UnevenSampleAutoCurve::new(times.iter().copied().zip(turns)) {
            clip.add_curve_to_target(target, AnimatableCurve::new(animated_field!(Transform::rotation), curve));
        }
        if bone == 0
            && let Ok(curve) = UnevenSampleAutoCurve::new(times.iter().copied().zip(fitted.hips.iter().copied()))
        {
            clip.add_curve_to_target(target, AnimatableCurve::new(animated_field!(Transform::translation), curve));
        }
    }
    clip
}

/// Prepara lo que alguien quiere hacer y aún no está listo.
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare(
    mut library: ResMut<MoveLibrary>,
    figures: Res<Figures>,
    assets: Res<AssetServer>,
    packs: Res<Assets<MovePack>>,
    models: Res<Assets<Gltf>>,
    nodes: Res<Assets<GltfNode>>,
    mut clips: ResMut<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    avatars: Query<&RocketboxAvatar>,
) {
    for avatar in &avatars {
        let Some(action) = &avatar.action else { continue };
        let key = (avatar.identity, action.path.clone());
        if library.ready.contains_key(&key) {
            continue;
        }
        let Some((graph, model)) = figures.built(avatar.identity) else { continue };
        let Some((file, name)) = action.path.split_once('/') else {
            warn!("«{}» no dice de qué paquete es: tendría que ser como gestos/suplicar", action.path);
            library.ready.insert(key, None);
            continue;
        };
        let pack = library.packs.entry(file.to_owned()).or_insert_with(|| assets.load(format!("movimientos/{file}.npc")));
        if assets.load_state(&*pack).is_failed() {
            library.ready.insert(key, None);
            continue;
        }
        let Some(pack) = packs.get(&*pack) else { continue };
        let sex = if cast().identities[avatar.identity].female { Sex::Female } else { Sex::Male };
        let own = match pack.0.read(name, sex) {
            Ok(own) => own,
            Err(error) => {
                warn!("{}: {error}", action.path);
                library.ready.insert(key, None);
                continue;
            }
        };
        let ready = models.get(model).and_then(|model| skeleton(model, &nodes)).and_then(|(rest, paths)| {
            let clip = clips.add(clip(own.fit(&rest), &paths));
            let mut graph = graphs.get_mut(graph)?;
            let root = graph.root;
            Some(Ready { node: graph.add_clip(clip, 1.0, root), seconds: own.seconds })
        });
        library.ready.insert(key, ready);
        // Uno por fotograma: descomprimir y ajustar varios de golpe se notaría.
        return;
    }
}

/// Lleva `avatar` por su movimiento. Devuelve cuánto queda de lo que hacía antes (0 a 1).
pub(crate) fn act(avatar: &mut RocketboxAvatar, player: &mut AnimationPlayer, library: &MoveLibrary, dt: f32) -> f32 {
    let identity = avatar.identity;
    let now = avatar.action.as_ref().and_then(|action| library.find(identity, &action.path));
    if let (Some(action), Some(now)) = (&mut avatar.action, now) {
        action.at += dt;
        action.at = if action.looping { action.at.rem_euclid(now.seconds) } else { action.at.min(now.seconds) };
        if !avatar.acting.iter().any(|(node, _)| *node == now.node) {
            avatar.acting.push((now.node, 0.0));
        }
    }
    let soon = 1.0 - (-dt * ACTION_SPEED).exp();
    for (node, weight) in &mut avatar.acting {
        let on = now.is_some_and(|now| now.node == *node);
        *weight += (f32::from(on) - *weight) * soon;
        if player.animation_mut(*node).is_none() {
            player.play(*node).repeat();
        }
        if let Some(clip) = player.animation_mut(*node) {
            clip.set_weight(*weight).set_speed(0.0);
            if let (true, Some(action)) = (on, &avatar.action) {
                clip.seek_to(action.at);
            }
        }
    }
    avatar.acting.retain(|(node, weight)| {
        let stays = *weight > 0.002;
        if !stays {
            player.stop(*node);
        }
        stays
    });
    (1.0 - avatar.acting.iter().map(|(_, weight)| weight).sum::<f32>()).max(0.0)
}

/// La cara sigue a lo que se le pide.
pub(crate) fn move_faces(time: Res<Time>, mut avatars: Query<&mut RocketboxAvatar>, mut shapes: Query<&mut MorphWeights>, children: Query<&Children>) {
    let soon = 1.0 - (-time.delta_secs() * FACE_SPEED).exp();
    for mut avatar in &mut avatars {
        // Casi nadie gesticula: sin nada que hacer no se busca su cara.
        let face = &avatar.face;
        if face.goal == face.now || !avatar.configured {
            continue;
        }
        let Some(wrapper) = avatar.wrapper else { continue };
        let face = &mut avatar.face;
        for (now, goal) in face.now.iter_mut().zip(face.goal) {
            *now += (goal - *now) * soon;
            if (goal - *now).abs() < 0.002 {
                *now = goal;
            }
        }
        for child in children.iter_descendants(wrapper) {
            if let Ok(mut shapes) = shapes.get_mut(child) {
                for (shape, now) in shapes.weights_mut().iter_mut().zip(face.now) {
                    *shape = now;
                }
            }
        }
    }
}

/// La escena de alguien es nueva: su cara empieza de cero.
pub(crate) fn forget_face(avatar: &mut RocketboxAvatar) {
    avatar.face.now = [0.0; Gesture::ALL.len()];
    avatar.acting.clear();
}
