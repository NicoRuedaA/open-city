//! Modelos Meshy de Nico en la Plaça d'Espanya (plan Pro con permiso
//! comercial confirmado por él el 2026-12-19; procedencia y presupuestos en
//! `assets/meshy/README.md` y `manifiesto.json`). Cada GLB trae los nodos
//! `<nombre>-hi` y `<nombre>-lo` (diezmado) —y las dos estatuas también
//! `<nombre>-mid`—, con textura KTX2/BC7 externa; aquí se instancia la
//! escena y se alterna el LOD por distancia a cámara con histéresis, como
//! la multitud Rocketbox pero sin esqueleto.
//!
//! Convención de los modelos: origen en el suelo (y = 0), metros, eje largo
//! en X; en vehículos el frente mira a +X y las puertas quedan a +Z; en
//! marquesina y banco el frente abierto mira a +Z.

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;

/// Instancia Meshy con su distancia de cambio de LOD y los nodos ya
/// localizados dentro de la escena instanciada (aparecen al cargar el GLB).
/// `showing`: 0 = hi, 1 = mid (si el modelo lo trae), 2 = lo.
#[derive(Component)]
pub struct MeshyLod {
    distance: f32,
    showing: u8,
    applied: Option<u8>,
    hi: Option<Entity>,
    mid: Option<Entity>,
    lo: Option<Entity>,
}

/// Instancia `assets/meshy/<name>.glb` con el transform dado. `lod_distance`
/// es la distancia a cámara a partir de la cual se deja la malla `hi` (a
/// `mid` si existe, y a `lo` a 2,5× esa distancia; sin `mid`, a `lo`).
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
                showing: 0,
                applied: None,
                hi: None,
                mid: None,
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

/// Alterna hi/mid/lo según la distancia a la cámara principal. Los nodos
/// de la escena se buscan una vez por nombre cuando el GLB carga.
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
            // Recorrido de la escena instanciada hasta dar con los nodos;
            // con hi y lo localizados la escena ya cargó y `mid` puede no
            // existir (solo las dos estatuas lo traen).
            let mut stack = vec![root];
            while let Some(e) = stack.pop() {
                if let Ok(name) = names.get(e) {
                    if name.as_str().ends_with("-hi") {
                        lod.hi = Some(e);
                    } else if name.as_str().ends_with("-mid") {
                        lod.mid = Some(e);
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
        // Histéresis de 2 m para no parpadear en los umbrales.
        let want = if dist < lod.distance + if lod.showing == 0 { 2.0 } else { -2.0 } {
            0
        } else if lod.mid.is_some()
            && dist < lod.distance * 2.5 + if lod.showing <= 1 { 2.0 } else { -2.0 }
        {
            1
        } else {
            2
        };
        lod.showing = want;
        if lod.applied == Some(want) {
            continue;
        }
        lod.applied = Some(want);
        for (level, node) in [(0, lod.hi), (1, lod.mid), (2, lod.lo)] {
            if let Some(e) = node {
                if let Ok(mut v) = visibility.get_mut(e) {
                    *v = if level == want {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                }
            }
        }
    }
}
