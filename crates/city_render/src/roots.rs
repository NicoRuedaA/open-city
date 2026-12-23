//! Lo que deja un árbol arrancado: tierra removida, terrones y raíces rotas en
//! el hoyo, y el cepellón con más raíces al pie del tronco caído.

use crate::breakable::{Breakable, Fallen, PropKind};
use crate::destruction::{FxAssets, MeshBuf, Rng};
use crate::rubble::Surface;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use std::f32::consts::TAU;

const EARTH: [f32; 3] = [0.25, 0.17, 0.11];
const BARK: [f32; 3] = [0.30, 0.22, 0.15];
/// Madera clara de la rotura.
const TORN: [f32; 3] = [0.72, 0.56, 0.36];

/// Raíz que se afina a lo largo de `pts` y acaba astillada.
fn root(buf: &mut MeshBuf, pts: &[Vec3], thick: f32) {
    buf.of = Surface::Plain;
    const SIDES: usize = 5;
    let last = pts.len() - 1;
    let ring = |i: usize| -> Vec<Vec3> {
        let dir = (pts[(i + 1).min(last)] - pts[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let (u, v) = dir.any_orthonormal_pair();
        let r = thick * (1.0 - 0.55 * i as f32 / last as f32);
        (0..SIDES).map(|k| k as f32 * TAU / SIDES as f32).map(|a| pts[i] + (u * a.cos() + v * a.sin()) * r).collect()
    };
    for i in 0..last {
        let (a, b) = (ring(i), ring(i + 1));
        let shade = 0.85 + 0.2 * (i % 2) as f32;
        let c = BARK.map(|x| x * shade);
        for k in 0..SIDES {
            let j = (k + 1) % SIDES;
            buf.tri(&Transform::IDENTITY, [a[k], a[j], b[j]], c);
            buf.tri(&Transform::IDENTITY, [a[k], b[j], b[k]], c);
        }
    }
    let end = ring(last);
    let tip = pts[last] + (pts[last] - pts[last - 1]).normalize_or(Vec3::Y) * thick * 1.6;
    for k in 0..SIDES {
        // Astillas: puntas a distinta altura.
        let point = pts[last].lerp(tip, if k % 2 == 0 { 1.0 } else { 0.25 });
        buf.tri(&Transform::IDENTITY, [end[k], end[(k + 1) % SIDES], point], TORN);
    }
}

fn clods(buf: &mut MeshBuf, rng: &mut Rng, n: usize, place: impl Fn(&mut Rng) -> Vec3) {
    buf.of = Surface::Earth;
    for i in 0..n {
        let size = rng.range(0.07, 0.24);
        let at = place(rng);
        let tf = Transform::from_translation(at).with_rotation(Quat::from_euler(EulerRot::XYZ, rng.f32() * TAU, rng.f32() * TAU, 0.0)).with_scale(Vec3::new(size, size * 0.8, size * 0.9));
        let shade = rng.range(0.7, 1.15);
        buf.add_chunk(i as u8, EARTH.map(|x| x * shade), &tf);
    }
}

/// Hoyo de radio `r`: cerco de tierra levantada, terrones y raíces partidas.
fn pit_mesh(r: f32, seed: u32) -> Mesh {
    let mut rng = Rng(seed | 1);
    let mut buf = MeshBuf::default();
    buf.of = Surface::Earth;
    const RINGS: usize = 7;
    const STEPS: usize = 26;
    let bumps: Vec<f32> = (0..RINGS * STEPS).map(|_| rng.range(-1.0, 1.0)).collect();
    let at = |i: usize, k: usize| {
        let (t, a) = (i as f32 / RINGS as f32, (k % STEPS) as f32 / STEPS as f32 * TAU);
        let bump = if i == 0 { 0.0 } else { bumps[(i - 1) * STEPS + k % STEPS] };
        // Hundido en el centro, lomo a dos tercios y a ras en el borde.
        let ridge = (-((t - 0.62) / 0.2).powi(2)).exp();
        let y = if i == RINGS { 0.012 } else { 0.07 + ridge * (0.20 + 0.08 * bump) + 0.02 * bump };
        let d = r * t * (1.0 + 0.07 * bump);
        Vec3::new(d * a.cos(), y, d * a.sin())
    };
    for i in 0..RINGS {
        for k in 0..STEPS {
            let shade = rng.range(0.78, 1.12) * if i < 3 { 0.75 } else { 1.0 };
            let c = EARTH.map(|x| x * shade);
            let (a, b, d, e) = (at(i, k), at(i, k + 1), at(i + 1, k), at(i + 1, k + 1));
            if i > 0 {
                buf.tri(&Transform::IDENTITY, [a, b, d], c);
            }
            buf.tri(&Transform::IDENTITY, [b, e, d], c);
        }
    }
    clods(&mut buf, &mut rng, 22, |rng| {
        let (a, d) = (rng.f32() * TAU, r * rng.range(0.45, 1.35));
        Vec3::new(d * a.cos(), if d < r * 0.85 { 0.22 } else { 0.05 }, d * a.sin())
    });
    for k in 0..9 {
        let a = (k as f32 + rng.range(-0.3, 0.3)) / 9.0 * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let (reach, up) = (r * rng.range(0.35, 0.75), rng.range(0.18, 0.55));
        let side = Vec3::new(-a.sin(), 0.0, a.cos()) * rng.range(-0.15, 0.15);
        let pts = [out * 0.12 + Vec3::Y * 0.02, out * reach * 0.45 + Vec3::Y * up * 0.45, out * reach * 0.8 + side + Vec3::Y * up * 0.85, out * reach + side * 1.8 + Vec3::Y * up];
        root(&mut buf, &pts, rng.range(0.035, 0.075));
    }
    buf.into_mesh(RenderAssetUsages::default())
}

/// Cepellón: raíces abiertas y tierra pegada al pie del tronco.
fn ball_mesh(r: f32, seed: u32) -> Mesh {
    let mut rng = Rng(seed | 1);
    let mut buf = MeshBuf::default();
    for k in 0..11 {
        let a = (k as f32 + rng.range(-0.3, 0.3)) / 11.0 * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let (reach, down) = (r * rng.range(0.4, 0.8), rng.range(0.10, 0.45));
        let side = Vec3::new(-a.sin(), 0.0, a.cos()) * rng.range(-0.2, 0.2);
        let pts = [Vec3::Y * 0.25 + out * 0.1, out * reach * 0.5 + Vec3::Y * 0.08, out * reach * 0.8 + side - Vec3::Y * down * 0.5, out * reach + side * 1.6 - Vec3::Y * down];
        root(&mut buf, &pts, rng.range(0.04, 0.085));
    }
    clods(&mut buf, &mut rng, 16, |rng| {
        let (a, d) = (rng.f32() * TAU, r * 0.38 * rng.f32().sqrt());
        Vec3::new(d * a.cos(), rng.range(-0.12, 0.1), d * a.sin())
    });
    buf.into_mesh(RenderAssetUsages::default())
}

pub fn uproot(
    mut commands: Commands,
    fx: Res<FxAssets>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    q: Query<(Entity, &Transform, &Breakable), Added<Fallen>>,
) {
    let Some(mut meshes) = meshes else { return };
    for (e, t, b) in q.iter().filter(|x| x.2.kind == PropKind::Tree) {
        let r = (b.height_m * 0.13).clamp(0.8, 1.3);
        let seed = (t.translation.x * 91.0) as i32 as u32 ^ ((t.translation.z * 57.0) as i32 as u32) << 9;
        let mat = MeshMaterial3d(fx.chunk_material.clone());
        commands.spawn((Name::new("hoyo del árbol"), Mesh3d(meshes.add(pit_mesh(r, seed))), mat.clone(), Transform::from_translation(t.translation)));
        commands.spawn((Mesh3d(meshes.add(ball_mesh(r, seed ^ 0x77))), mat, Transform::from_scale(t.scale.recip()), ChildOf(e)));
    }
}
