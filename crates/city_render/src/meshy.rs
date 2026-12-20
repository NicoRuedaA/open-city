//! Modelos Meshy de Nico en la Plaça d'Espanya (plan Pro con permiso
//! comercial confirmado por él el 2026-12-19; procedencia y presupuestos en
//! `assets/meshy/README.md` y `manifiesto.json`). Cada GLB trae dos nodos,
//! `<nombre>-hi` y `<nombre>-lo` (diezmado), con textura KTX2/BC7 externa;
//! aquí se instancia la escena y se alterna el LOD por distancia a cámara
//! con histéresis, como la multitud Rocketbox pero sin esqueleto.
//!
//! Convención de los modelos: origen en el suelo (y = 0), metros, eje largo
//! en X; en vehículos el frente mira a +X y las puertas quedan a +Z; en
//! marquesina y banco el frente abierto mira a +Z.

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;

/// Instancia Meshy con su distancia de cambio hi/lo y los nodos ya
/// localizados dentro de la escena instanciada (aparecen al cargar el GLB).
#[derive(Component)]
pub struct MeshyLod {
    distance: f32,
    showing_hi: bool,
    applied: Option<bool>,
    hi: Option<Entity>,
    lo: Option<Entity>,
}

/// Instancia `assets/meshy/<name>.glb` con el transform dado. `lod_distance`
/// es la distancia a cámara a partir de la cual se muestra la malla `lo`.
pub fn spawn_meshy(
    commands: &mut Commands,
    assets: &AssetServer,
    name: &str,
    transform: Transform,
    lod_distance: f32,
) -> Entity {
    spawn_model(commands, assets, "meshy", name, transform, lod_distance)
}

/// Como `spawn_meshy` para cualquier carpeta de modelos hi/lo con la misma
/// convención (p. ej. `polyhaven`, ver `crate::polyhaven`).
pub fn spawn_model(
    commands: &mut Commands,
    assets: &AssetServer,
    dir: &str,
    name: &str,
    transform: Transform,
    lod_distance: f32,
) -> Entity {
    let scene = assets.load(GltfAssetLabel::Scene(0).from_asset(format!("{dir}/{name}.glb")));
    commands
        .spawn((
            Name::new(format!("{dir} {name}")),
            WorldAssetRoot(scene),
            transform,
            Visibility::default(),
            MeshyLod {
                distance: lod_distance,
                showing_hi: true,
                applied: None,
                hi: None,
                lo: None,
            },
        ))
        .id()
}

/// Como [`spawn_meshy`] pero como hijo de `parent` (vehículos en movimiento:
/// el transform es local al cuerpo cinemático, cuyo frente mira a −Z).
pub fn spawn_meshy_child(
    commands: &mut Commands,
    assets: &AssetServer,
    parent: Entity,
    name: &str,
    transform: Transform,
    lod_distance: f32,
) -> Entity {
    let e = spawn_meshy(commands, assets, name, transform, lod_distance);
    commands.entity(e).insert(ChildOf(parent));
    e
}

/// Alterna hi/lo según la distancia a la cámara principal. Los nodos de la
/// escena se buscan una vez por nombre (`-hi`/`-lo`) cuando el GLB carga.
pub fn lod_swap(
    camera: Query<&GlobalTransform, With<Camera3d>>,
    mut roots: Query<(Entity, &GlobalTransform, &mut MeshyLod)>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut visibility: Query<&mut Visibility>,
) {
    let Ok(cam) = camera.single() else { return };
    let cam_pos = cam.translation();
    for (root, gt, mut lod) in &mut roots {
        if lod.hi.is_none() || lod.lo.is_none() {
            // Recorrido de la escena instanciada hasta dar con los dos nodos.
            let mut stack = vec![root];
            while let Some(e) = stack.pop() {
                if let Ok(name) = names.get(e) {
                    if name.as_str().ends_with("-hi") {
                        lod.hi = Some(e);
                    } else if name.as_str().ends_with("-lo") {
                        lod.lo = Some(e);
                    }
                }
                if let Ok(kids) = children.get(e) {
                    stack.extend(kids.iter());
                }
            }
            if lod.hi.is_none() || lod.lo.is_none() {
                continue; // el GLB aún no ha cargado
            }
        }
        let dist = gt.translation().distance(cam_pos);
        // Histéresis de 2 m para no parpadear en el umbral.
        let want_hi = dist < lod.distance + if lod.showing_hi { 2.0 } else { -2.0 };
        if want_hi != lod.showing_hi {
            lod.showing_hi = want_hi;
        }
        if lod.applied == Some(lod.showing_hi) {
            continue;
        }
        lod.applied = Some(lod.showing_hi);
        let (show, hide) = if lod.showing_hi {
            (lod.hi, lod.lo)
        } else {
            (lod.lo, lod.hi)
        };
        if let Some(e) = show {
            if let Ok(mut v) = visibility.get_mut(e) {
                *v = Visibility::Inherited;
            }
        }
        if let Some(e) = hide {
            if let Ok(mut v) = visibility.get_mut(e) {
                *v = Visibility::Hidden;
            }
        }
    }
}
