//! Toldos de lona a rayas: tela combada entre brazos, faldón con ondas y su
//! herraje.

use super::furniture::Shape;
use super::*;

/// Ancho aproximado de cada raya.
const STRIPE_M: f32 = 0.30;
/// Separación aproximada entre brazos.
const ARM_M: f32 = 2.2;
const CREAM: Color = Color::srgb(0.90, 0.86, 0.76);
pub(super) const RED: Color = Color::srgb(0.60, 0.13, 0.12);
pub(super) const GREEN: Color = Color::srgb(0.13, 0.36, 0.25);

/// Lona de los toldos y las sombrillas; las coordenadas van en metros.
pub(super) fn canvas(assets: &AssetServer, tint: Color) -> StandardMaterial {
    StandardMaterial {
        // La lona deja pasar parte del sol: por debajo no es negra.
        diffuse_transmission: 0.35,
        double_sided: true,
        cull_mode: None,
        ..crate::facade_materials::dressed(assets, "palma_toldo", tint).expect("la lona es del generador")
    }
}

/// Hundimiento de la tela: nada en el muro ni en la barra, y menos en los
/// brazos. `u` en metros desde un extremo, `t` de 0 (muro) a 1 (barra).
fn sag(u: f32, width: f32, t: f32) -> f32 {
    let arms = (width / ARM_M).round().max(1.0);
    let between = (u / width * arms * std::f32::consts::PI).sin().abs();
    (t * std::f32::consts::PI).sin() * (0.018 + 0.050 * between)
}

/// Tela en su plano: x a lo ancho, z del muro a la barra. `down` es hacia
/// dónde cuelga el faldón.
fn cloth_mesh(width: f32, depth: f32, down: Vec3, color: Color) -> Mesh {
    const ACROSS: usize = 6;
    const ALONG: usize = 8;
    let stripes = ((width / STRIPE_M / 2.0).round() as usize) * 2 + 1;
    let wide = width / stripes as f32;
    let (mut pos, mut uv, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for s in 0..stripes {
        let c = if s % 2 == 0 { color } else { CREAM }.to_linear().to_f32_array();
        let mut sheet = |rows: usize, at: &dyn Fn(f32, f32) -> (Vec3, f32)| {
            let base = pos.len() as u32;
            for j in 0..=rows {
                for i in 0..=ACROSS {
                    let u = (s as f32 + i as f32 / ACROSS as f32) * wide;
                    let (p, v) = at(u, j as f32 / rows as f32);
                    pos.push(p.to_array());
                    uv.push([u, v]);
                    col.push(c);
                    if i < ACROSS && j < rows {
                        let row = ACROSS as u32 + 1;
                        let a = base + j as u32 * row + i as u32;
                        idx.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
                    }
                }
            }
        };
        sheet(ALONG, &|u, t| (Vec3::new(u - width / 2.0, -sag(u, width, t), (t - 0.5) * depth), t * depth));
        sheet(1, &|u, t| {
            // Cada raya acaba en una onda.
            let f = (u / wide - s as f32) * 2.0 - 1.0;
            let drop = 0.15 + 0.08 * (1.0 - f * f).max(0.0).sqrt();
            (Vec3::new(u - width / 2.0, 0.0, depth / 2.0) + down * drop * t, depth + drop * t)
        });
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
        .with_computed_smooth_normals()
        .with_generated_tangents()
        .expect("malla con normales y UV")
}

/// Cajón del muro, barra delantera y brazos, en el plano de la tela.
fn frame_mesh(width: f32, depth: f32, down: Vec3) -> Mesh {
    let mut s = Shape::default();
    let (w, d) = (width / 2.0, depth / 2.0);
    s.cuboid(Vec3::new(0.0, 0.02, -d + 0.02), Vec3::new(width + 0.06, 0.13, 0.13), Quat::IDENTITY);
    s.tube(&[Vec3::new(-w, -0.02, d - 0.02), Vec3::new(w, -0.02, d - 0.02)], 0.022, 8);
    let arms = (width / ARM_M).round().max(1.0) as usize;
    for i in 0..=arms {
        let x = (-w + width * i as f32 / arms as f32).clamp(-w + 0.06, w - 0.06);
        let bar = Vec3::new(x, -0.03, d - 0.02);
        s.tube(&[Vec3::new(x, -0.05, -d + 0.03), bar], 0.012, 6);
        s.tube(&[Vec3::new(x, -0.05, -d + 0.03) + down * 0.45, Vec3::new(x, -0.05, d * 0.25)], 0.010, 6);
    }
    s.mesh()
}

impl Builder<'_, '_, '_> {
    /// Toldo de `size` (ancho, vuelo) con el centro en `at` y caído `tilt`
    /// radianes hacia +z. La cámara no lo atraviesa y una explosión lo suelta.
    pub(super) fn awning(&mut self, at: Vec3, size: Vec2, tilt: f32, color: Color) -> Entity {
        let rot = Quat::from_rotation_x(tilt);
        let down = rot.inverse() * Vec3::NEG_Y;
        self.prop(PropKind::Awning, at, size.x, |b| {
            let tf = Transform::from_translation(at).with_rotation(rot);
            let (lona, iron) = (b.pal.lona.clone(), b.pal.iron.clone());
            b.piece(cloth_mesh(size.x, size.y, down, color), &lona, tf);
            b.piece(frame_mesh(size.x, size.y, down), &iron, tf);
            b.collider_rot(at, Vec3::new(size.x, 0.06, size.y), rot);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cloth_hangs_between_its_arms_and_faces_the_sky() {
        let (w, d, tilt) = (8.6, 2.0, 0.32);
        let rot = Quat::from_rotation_x(tilt);
        let mesh = cloth_mesh(w, d, rot.inverse() * Vec3::NEG_Y, RED);
        let get = |a| match mesh.attribute(a) {
            Some(bevy::mesh::VertexAttributeValues::Float32x3(v)) => v.iter().map(|p| Vec3::from(*p)).collect::<Vec<_>>(),
            _ => panic!(),
        };
        let (pos, nor) = (get(Mesh::ATTRIBUTE_POSITION), get(Mesh::ATTRIBUTE_NORMAL));
        assert!(pos.iter().all(|p| p.x.abs() <= w / 2.0 + 1e-4 && p.y <= 1e-4));
        assert!(pos.iter().zip(&nor).filter(|(p, _)| p.z.abs() < 0.8).all(|(_, n)| (rot * *n).y > 0.8));
        // El faldón deja pasar a una persona.
        let low = pos.iter().map(|p| (rot * *p).y).fold(f32::MAX, f32::min);
        assert!(3.15 + low > 2.4, "{low}");
        assert!(sag(1.0, w, 0.5) > 0.04 && sag(0.0, w, 0.5) < 0.03 && sag(1.0, w, 0.0) < 1e-6);
    }
}
