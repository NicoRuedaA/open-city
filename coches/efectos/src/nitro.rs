//! El nitro se ve: dos chorros por el escape y las estelas rojas de los pilotos.

use crate::Driving;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use car_driving::vehicle::{Vehicle, VehicleSpec};
use std::collections::VecDeque;

pub struct NitroPlugin;

impl Plugin for NitroPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Driving>()
            .add_systems(Startup, (spawn_trails, spawn_jets))
            // Con el coche y la cámara ya en su sitio de este fotograma.
            .add_systems(PostUpdate, (trails, jets).before(TransformSystems::Propagate));
    }
}

/// Chorros del escape con el nitro: capas huecas metidas unas en otras. Al sumarse la luz,
/// el centro brilla más y el borde se difumina.
#[derive(Component)]
struct Jet {
    x: f32,
    glow: f32,
}

const JET_RINGS: u32 = 16;
const JET_SIDES: u32 = 14;
const JET_SHELLS: u32 = 6;

/// Radio (m) y luz del chorro a la distancia `s` (0 = boca del escape, 1 = punta) en la capa
/// `k` (0 = la de dentro, 1 = la de fuera). Nace azul y fino, se ensancha y acaba en naranja.
fn jet(s: f32, k: f32) -> (f32, [f32; 3]) {
    let radius = 0.042 * (1.0 - s).sqrt() + 0.040 * (std::f32::consts::PI * s.powf(0.55)).sin().max(0.0);
    let hot = ((s + 0.25 * k - 0.12) / 0.4).clamp(0.0, 1.0);
    let light = (1.0 - s).powf(0.8) * (1.0 - 0.94 * k).powf(1.3) * 1.25;
    let mix = |blue: f32, fire: f32| (blue + (fire - blue) * hot) * light;
    (radius * (0.25 + 0.75 * k), [mix(0.30, 1.90), mix(0.65, 0.62), mix(1.90, 0.10)])
}

/// Un chorro de 1 m hacia +Z.
pub fn jet_mesh(jet: fn(f32, f32) -> (f32, [f32; 3]), shells: u32) -> Mesh {
    let (mut pos, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for shell in 0..shells {
        for ring in 0..=JET_RINGS {
            let s = ring as f32 / JET_RINGS as f32;
            let (radius, [r, g, b]) = jet(s, shell as f32 / (shells - 1) as f32);
            for side in 0..JET_SIDES {
                let (y, x) = (side as f32 / JET_SIDES as f32 * std::f32::consts::TAU).sin_cos();
                pos.push([x * radius, y * radius, s]);
                col.push([r, g, b, 1.0]);
                if ring < JET_RINGS {
                    let base = (shell * (JET_RINGS + 1) + ring) * JET_SIDES;
                    let (a, c) = (base + side, base + (side + 1) % JET_SIDES);
                    idx.extend([a, c, a + JET_SIDES, c, c + JET_SIDES, a + JET_SIDES]);
                }
            }
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// Luz que se suma a lo que tiene detrás.
pub fn jet_material() -> StandardMaterial {
    StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, fog_enabled: false, ..default() }
}

fn spawn_jets(mut commands: Commands, meshes: Option<ResMut<Assets<Mesh>>>, materials: Option<ResMut<Assets<StandardMaterial>>>) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    let mesh = meshes.add(jet_mesh(jet, JET_SHELLS));
    let light = materials.add(jet_material());
    for x in [-0.5, 0.5] {
        commands.spawn((
            Name::new("chorro de nitro"),
            Jet { x, glow: 0.0 },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(light.clone()),
            bevy::light::NotShadowCaster,
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

fn jets(time: Res<Time>, driving: Res<Driving>, cars: Query<(&Transform, &Vehicle, &VehicleSpec), Without<Jet>>, mut q: Query<(&mut Jet, &mut Transform, &mut Visibility)>) {
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let goal = if car.is_some_and(|(_, v, _)| v.nitro_on) { 1.0 } else { 0.0 };
    for (mut jet, mut at, mut vis) in &mut q {
        jet.glow += (goal - jet.glow) * (1.0 - (-time.delta_secs() * 14.0).exp());
        let Some((t, _, spec)) = car.filter(|_| jet.glow > 0.02) else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        // La punta tiembla, cada lado a su aire.
        let beat = time.elapsed_secs() * 60.0 + jet.x * 9.0;
        let shake = (beat * 1.9).sin() * 0.5 + (beat * 3.7).sin() * 0.3 + (beat * 0.7).sin() * 0.2;
        let wide = jet.glow * (1.0 + 0.10 * shake);
        *at = Transform {
            translation: t.transform_point(Vec3::new(jet.x, 0.32 - spec.rest_y_m, spec.size_m.z / 2.0 + 0.02)),
            rotation: t.rotation,
            scale: Vec3::new(wide, wide, jet.glow * (1.0 + 0.25 * shake)),
        };
    }
}

/// Puntos de cada estela, su largo (m) y su medio ancho (m). El largo no llega
/// a la cámara, que va a unos 4 m del maletero.
const TRAIL_POINTS: usize = 14;
const TRAIL_M: f32 = 3.6;
const TRAIL_HALF_M: f32 = 0.045;

/// Estelas rojas de los pilotos con el nitro: por dónde han pasado.
#[derive(Component, Default)]
struct Trails {
    past: [VecDeque<Vec3>; 2],
    /// Brillo [0, 1]: aparecen y se apagan poco a poco.
    glow: f32,
}

fn trail_mesh() -> Mesh {
    let n = TRAIL_POINTS * 4;
    let mut idx = Vec::new();
    for side in 0..2u32 {
        for i in 0..TRAIL_POINTS as u32 - 1 {
            let a = (side * TRAIL_POINTS as u32 + i) * 2;
            idx.extend([a, a + 1, a + 2, a + 2, a + 1, a + 3]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; n])
        .with_inserted_indices(Indices::U32(idx))
}

fn spawn_trails(mut commands: Commands, meshes: Option<ResMut<Assets<Mesh>>>, materials: Option<ResMut<Assets<StandardMaterial>>>) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    commands.spawn((
        Name::new("estelas"),
        Trails::default(),
        Mesh3d(meshes.add(trail_mesh())),
        MeshMaterial3d(materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, fog_enabled: false, ..default() })),
        bevy::camera::visibility::NoFrustumCulling,
        bevy::light::NotShadowCaster,
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// Deja solo los últimos `max_m` metros recorridos, del más nuevo al más viejo.
fn trim_trail(past: &mut VecDeque<Vec3>, max_m: f32) {
    let mut run = 0.0;
    let mut keep = past.len();
    for i in 1..past.len() {
        run += past[i].distance(past[i - 1]);
        if run > max_m {
            keep = i + 1;
            break;
        }
    }
    past.truncate(keep.min(TRAIL_POINTS * 4));
}

fn trails(
    time: Res<Time>,
    driving: Res<Driving>,
    cam: Query<&Transform, With<Camera3d>>,
    cars: Query<(&Transform, &Vehicle, &VehicleSpec)>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    mut q: Query<(&mut Trails, &Mesh3d, &mut Visibility)>,
) {
    let (Some(mut meshes), Ok((mut tr, mesh, mut vis)), Ok(cam)) = (meshes, q.single_mut(), cam.single()) else { return };
    let car = driving.0.and_then(|e| cars.get(e).ok());
    let goal = if car.is_some_and(|(_, v, _)| v.nitro_on) { 1.0 } else { 0.0 };
    tr.glow += (goal - tr.glow) * (1.0 - (-time.delta_secs() * 7.0).exp());
    let Some((t, _, spec)) = car.filter(|_| tr.glow > 0.02) else {
        vis.set_if_neq(Visibility::Hidden);
        tr.past = default();
        return;
    };
    vis.set_if_neq(Visibility::Inherited);
    let (mut pos, mut col) = (Vec::with_capacity(TRAIL_POINTS * 4), Vec::with_capacity(TRAIL_POINTS * 4));
    let glow = tr.glow;
    for (past, x) in tr.past.iter_mut().zip([-0.66f32, 0.66]) {
        let lamp = t.transform_point(Vec3::new(x, -0.12, spec.size_m.z / 2.0 - 0.02));
        // Un salto grande es otro coche o una recolocación.
        if past.front().is_some_and(|p| p.distance(lamp) > 8.0) {
            past.clear();
        }
        if past.front().is_none_or(|p| p.distance(lamp) > 0.02) {
            past.push_front(lamp);
        }
        trim_trail(past, TRAIL_M);
        for i in 0..TRAIL_POINTS {
            // Repartidos por lo guardado; sin historia, todos juntos en el piloto.
            let k = i as f32 / (TRAIL_POINTS - 1) as f32;
            let at = k * (past.len() - 1) as f32;
            let (a, b) = (at.floor() as usize, at.ceil() as usize);
            let p = past[a].lerp(past[b], at.fract());
            let along = past[a.saturating_sub(1)] - past[(b + 1).min(past.len() - 1)];
            let side = along.cross(cam.translation - p).normalize_or_zero() * TRAIL_HALF_M * (1.0 - 0.6 * k);
            let fade = (1.0 - k).powi(2) * glow;
            for s in [-side, side] {
                pos.push((p + s).to_array());
                col.push([2.6 * fade, 0.10 * fade, 0.06 * fade, fade]);
            }
        }
    }
    if let Some(mut m) = meshes.get_mut(&mesh.0) {
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nitro_jet_starts_blue_and_ends_in_an_orange_tip() {
        let (near, belly, tip) = (jet(0.0, 0.0), jet(0.35, 0.0), jet(0.9, 0.0));
        assert!(near.1[2] > near.1[0] && tip.1[0] > tip.1[2]);
        assert!(belly.0 > near.0 && belly.0 > tip.0 && jet(1.0, 1.0).0 < 0.01);
        // La capa de fuera es más ancha y alumbra menos.
        assert!(jet(0.3, 1.0).0 > belly.0 && jet(0.3, 1.0).1.iter().sum::<f32>() < jet(0.3, 0.0).1.iter().sum());
    }

    #[test]
    fn trails_never_reach_the_camera() {
        let mut past: VecDeque<Vec3> = (0..40).map(|i| Vec3::Z * i as f32 * 0.5).collect();
        trim_trail(&mut past, TRAIL_M);
        let len = past.back().unwrap().distance(past[0]);
        assert!((TRAIL_M..TRAIL_M + 0.51).contains(&len), "{len}");
    }
}
