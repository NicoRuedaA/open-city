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

/// Autobús calcinado: ventanas huecas, óxido y hollín en su propia textura
/// (`tools/meshy/quema_bus.py`).
pub fn burnt_bus(assets: &AssetServer) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(assets.load("meshy/tex/bus_quemado.ktx2")),
        alpha_mode: AlphaMode::Mask(0.5),
        perceptual_roughness: 0.9,
        metallic: 0.25,
        cull_mode: None,
        double_sided: true,
        ..default()
    }
}

/// Letrero luminoso y chapa delantera nítidos sobre los de la textura del
/// autobús, que salen con el texto doble. Las medidas son del modelo y los
/// paneles siguen la curva del frontal. `root` es el sitio del modelo.
pub fn bus_front(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, assets: &AssetServer, parent: Entity, root: Transform) {
    // (textura, media anchura, [altura y saliente de cada fila], brillo)
    let panels: [(&str, f32, &[(f32, f32)], f32); 2] = [
        ("rotulo_bus_led", 1.0, &[(1.95, 6.010), (2.05, 6.013), (2.20, 6.004), (2.33, 5.997)], 1.6),
        ("rotulo_bus_frente", 0.60, &[(0.31, 6.035), (0.40, 6.064), (0.50, 6.073), (0.70, 6.091), (0.80, 6.100), (0.87, 6.084)], 0.0),
    ];
    for (name, half, rows, glow) in panels {
        let texture: Handle<Image> = assets.load(format!("materials/polyhaven/{name}.ktx2"));
        let material = materials.add(StandardMaterial {
            base_color_texture: Some(texture.clone()),
            emissive: LinearRgba::rgb(glow, glow, glow),
            emissive_texture: (glow > 0.0).then_some(texture),
            perceptual_roughness: 0.35,
            ..default()
        });
        let mesh = meshes.add(front_panel(half, rows));
        commands.spawn((Name::new(name), Mesh3d(mesh), MeshMaterial3d(material), root, ChildOf(parent)));
    }
}

/// Lo que retrocede el frontal del autobús a `z` metros del centro.
fn front_curve(z: f32) -> f32 {
    const AT: [(f32, f32); 7] = [(0.0, 0.0), (0.2, 0.001), (0.4, 0.008), (0.6, 0.020), (0.8, 0.043), (0.93, 0.10), (1.0, 0.155)];
    let z = z.abs();
    let i = AT.iter().rposition(|p| p.0 <= z).unwrap_or(0).min(AT.len() - 2);
    let (a, b) = (AT[i], AT[i + 1]);
    a.1 + (b.1 - a.1) * (z - a.0) / (b.0 - a.0)
}

/// Lámina que mira a +X, 8 mm por delante del frontal.
fn front_panel(half: f32, rows: &[(f32, f32)]) -> Mesh {
    const COLS: usize = 16;
    let (low, high) = (rows[0].0, rows[rows.len() - 1].0);
    let (mut pos, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for (r, &(y, x)) in rows.iter().enumerate() {
        for c in 0..=COLS {
            // Visto de frente, la izquierda es +Z.
            let u = c as f32 / COLS as f32;
            let z = half * (1.0 - 2.0 * u);
            pos.push([x - front_curve(z) + 0.008, y, z]);
            uv.push([u, (high - y) / (high - low)]);
            if r > 0 && c > 0 {
                let w = COLS as u32 + 1;
                let d = r as u32 * w + c as u32;
                idx.extend([d - w - 1, d - w, d, d - w - 1, d, d - 1]);
            }
        }
    }
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(bevy::mesh::Indices::U32(idx))
        .with_computed_smooth_normals()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_panel_faces_forward() {
        let mesh = front_panel(0.6, &[(0.4, 6.07), (0.9, 6.07)]);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(n)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        assert!(n.iter().all(|n| n[0] > 0.9));
    }
}
