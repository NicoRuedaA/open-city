//! El mobiliario del territorio: farolas, bancos, papeleras, contenedores, señales, bolardos, motos y
//! los coches aparcados que se ven de lejos. Una malla por pieza, compartida por todas las iguales.
//!
//! Origen en el suelo. Lo que mira a un lado mira hacia +x.

use super::{linear, Buffer, Layer, Layers, Skin};
use bevy::prelude::*;
use city_proto::territory::Prop;

const METAL: (f32, f32, f32) = (0.34, 0.36, 0.38);

fn rgb(c: (f32, f32, f32)) -> [f32; 4] {
    linear(c.0, c.1, c.2)
}

/// Pinturas de los coches aparcados.
pub const PAINTS: [(f32, f32, f32); 8] = [(0.86, 0.86, 0.85), (0.60, 0.62, 0.64), (0.10, 0.10, 0.11), (0.30, 0.32, 0.35), (0.55, 0.08, 0.07), (0.12, 0.20, 0.38), (0.72, 0.68, 0.58), (0.20, 0.30, 0.24)];

/// La pintura de [`city_proto::cars::PAINTS`] que más se parece a cada una de [`PAINTS`].
pub const PAINT_OF: [usize; PAINTS.len()] = [0, 2, 3, 6, 4, 1, 5, 7];

/// La farola que es un farol de pared, y a qué altura cuelga.
pub const WALL_LAMP: usize = 1;
pub const WALL_LAMP_M: f32 = 3.3;

/// Cuántas versiones hay de cada pieza.
pub fn variants(kind: Prop) -> usize {
    match kind {
        Prop::Car => PAINTS.len(),
        Prop::Motorbike | Prop::Container => 3,
        Prop::Lamp => 2,
        _ => 1,
    }
}

/// La malla de una pieza.
pub fn prop(kind: Prop, variant: usize) -> Vec<Layer> {
    let mut out = Layers::default();
    match kind {
        Prop::Lamp if variant == WALL_LAMP => {
            // Farol de fundición con su brazo, clavado en la pared que tiene detrás.
            let c = rgb((0.05, 0.055, 0.055));
            let y = WALL_LAMP_M;
            let b = out.of(Skin::Plain);
            b.block(Vec3::new(0.02, y + 0.28, 0.0), Vec3::new(0.04, 0.42, 0.12), 0.0, c);
            b.tube(Vec3::new(0.03, y + 0.42, 0.0), Vec3::new(0.60, y + 0.46, 0.0), 0.020, 0.018, 6, c);
            b.tube(Vec3::new(0.03, y + 0.14, 0.0), Vec3::new(0.36, y + 0.42, 0.0), 0.014, 0.014, 5, c);
            b.tube(Vec3::new(0.60, y + 0.46, 0.0), Vec3::new(0.60, y + 0.36, 0.0), 0.016, 0.016, 5, c);
            b.tube(Vec3::new(0.60, y + 0.36, 0.0), Vec3::new(0.60, y + 0.22, 0.0), 0.04, 0.19, 4, c);
            b.tube(Vec3::new(0.60, y - 0.20, 0.0), Vec3::new(0.60, y - 0.25, 0.0), 0.10, 0.04, 4, c);
            out.of(Skin::Bulb).tube(Vec3::new(0.60, y - 0.20, 0.0), Vec3::new(0.60, y + 0.20, 0.0), 0.09, 0.15, 4, [1.0; 4]);
        }
        Prop::Lamp => {
            let b = out.of(Skin::Plain);
            let c = rgb(METAL);
            b.tube(Vec3::ZERO, Vec3::Y * 0.9, 0.11, 0.09, 8, c);
            b.tube(Vec3::Y * 0.9, Vec3::Y * 7.4, 0.075, 0.05, 8, c);
            b.tube(Vec3::Y * 7.4, Vec3::new(1.5, 7.75, 0.0), 0.045, 0.035, 6, c);
            b.block(Vec3::new(1.75, 7.78, 0.0), Vec3::new(0.72, 0.10, 0.26), 0.0, c);
            // La luz mira al suelo.
            let (x0, x1, z, y) = (1.45, 2.05, 0.10, 7.72);
            out.of(Skin::Bulb).face(&[Vec3::new(x0, y, -z), Vec3::new(x1, y, -z), Vec3::new(x1, y, z), Vec3::new(x0, y, z)], [1.0; 4]);
        }
        Prop::Bench => {
            let (wood, iron) = (linear(0.42, 0.27, 0.16), rgb((0.12, 0.13, 0.13)));
            let b = out.of(Skin::Plain);
            for x in [-0.20, -0.04, 0.12] {
                b.block(Vec3::new(x, 0.44, 0.0), Vec3::new(0.13, 0.04, 1.8), 0.0, wood);
            }
            for y in [0.62, 0.80] {
                b.block(Vec3::new(-0.30, y, 0.0), Vec3::new(0.04, 0.13, 1.8), 0.0, wood);
            }
            for z in [-0.72, 0.72] {
                b.block(Vec3::new(-0.05, 0.21, z), Vec3::new(0.46, 0.42, 0.05), 0.0, iron);
                b.block(Vec3::new(-0.33, 0.62, z), Vec3::new(0.05, 0.5, 0.05), 0.0, iron);
            }
        }
        Prop::Bin => {
            let b = out.of(Skin::Plain);
            b.tube(Vec3::ZERO, Vec3::Y * 0.95, 0.22, 0.24, 10, rgb((0.16, 0.24, 0.20)));
            b.tube(Vec3::Y * 0.95, Vec3::Y * 1.02, 0.26, 0.20, 10, rgb((0.10, 0.12, 0.11)));
        }
        Prop::Container => {
            // Resto, papel y vidrio.
            let c = [(0.30, 0.33, 0.32), (0.16, 0.30, 0.50), (0.14, 0.36, 0.20)][variant % 3];
            let b = out.of(Skin::Plain);
            b.block(Vec3::new(0.0, 0.72, 0.0), Vec3::new(1.25, 1.15, 1.05), 0.0, rgb(c));
            b.block(Vec3::new(0.0, 1.36, 0.0), Vec3::new(1.32, 0.16, 1.12), 0.0, rgb((c.0 * 0.7, c.1 * 0.7, c.2 * 0.7)));
            b.block(Vec3::new(0.0, 0.08, 0.0), Vec3::new(1.0, 0.16, 0.9), 0.0, rgb((0.08, 0.08, 0.08)));
        }
        Prop::CrossingSign => {
            let b = out.of(Skin::Plain);
            b.tube(Vec3::ZERO, Vec3::Y * 2.85, 0.03, 0.03, 6, rgb(METAL));
            plate(b, 2.5, 0.30, 4, (0.05, 0.20, 0.52));
            // El triángulo blanco de la S-13 y su pictograma negro (paso + peatón).
            let (x, y, ink) = (0.055, 2.5, rgb((0.06, 0.06, 0.07)));
            b.face(&[Vec3::new(x, y - 0.17, 0.20), Vec3::new(x, y - 0.17, -0.20), Vec3::new(x, y + 0.18, 0.0)], linear(0.93, 0.93, 0.92));
            let patch = |b: &mut Buffer, y0: f32, y1: f32, z0: f32, z1: f32| {
                b.face(&[Vec3::new(x + 0.004, y + y0, z1), Vec3::new(x + 0.004, y + y0, z0), Vec3::new(x + 0.004, y + y1, z0), Vec3::new(x + 0.004, y + y1, z1)], ink);
            };
            // Bandas del paso de cebra en la base del triángulo.
            for z in [-0.11f32, -0.04, 0.03, 0.10] {
                patch(b, -0.155, -0.130, z - 0.022, z + 0.022);
            }
            // Peatón cruzando: cabeza, torso y piernas.
            patch(b, 0.055, 0.095, -0.018, 0.018);
            patch(b, -0.035, 0.048, -0.022, 0.024);
            // Piernas y brazos en ángulo.
            b.face(&[Vec3::new(x + 0.004, y - 0.125, -0.065), Vec3::new(x + 0.004, y - 0.125, -0.035), Vec3::new(x + 0.004, y - 0.030, 0.008), Vec3::new(x + 0.004, y - 0.030, -0.018)], ink);
            b.face(&[Vec3::new(x + 0.004, y - 0.125, 0.045), Vec3::new(x + 0.004, y - 0.125, 0.072), Vec3::new(x + 0.004, y - 0.030, 0.022), Vec3::new(x + 0.004, y - 0.030, -0.004)], ink);
            b.face(&[Vec3::new(x + 0.004, y - 0.005, -0.065), Vec3::new(x + 0.004, y - 0.022, -0.055), Vec3::new(x + 0.004, y + 0.035, -0.010), Vec3::new(x + 0.004, y + 0.045, -0.020)], ink);
            b.face(&[Vec3::new(x + 0.004, y - 0.008, 0.058), Vec3::new(x + 0.004, y - 0.024, 0.046), Vec3::new(x + 0.004, y + 0.030, 0.012), Vec3::new(x + 0.004, y + 0.044, 0.024)], ink);
        }
        Prop::YieldSign => {
            let b = out.of(Skin::Plain);
            b.tube(Vec3::ZERO, Vec3::Y * 2.85, 0.03, 0.03, 6, rgb(METAL));
            let tri = |x: f32, r: f32| [Vec3::new(x, 2.5 + r * 0.6, r), Vec3::new(x, 2.5 - r, 0.0), Vec3::new(x, 2.5 + r * 0.6, -r)];
            let back = tri(0.04, 0.42);
            b.face(&back, linear(0.70, 0.07, 0.07));
            b.face(&[back[2], back[1], back[0]], rgb(METAL));
            b.face(&tri(0.05, 0.27), linear(0.93, 0.93, 0.92));
        }
        Prop::Bollard => {
            let b = out.of(Skin::Plain);
            b.tube(Vec3::ZERO, Vec3::Y * 0.85, 0.07, 0.06, 8, rgb((0.10, 0.11, 0.11)));
            b.tube(Vec3::Y * 0.85, Vec3::Y * 0.95, 0.075, 0.02, 8, rgb((0.10, 0.11, 0.11)));
        }
        Prop::Motorbike => {
            let c = [(0.12, 0.12, 0.13), (0.62, 0.62, 0.60), (0.42, 0.08, 0.08)][variant % 3];
            let (black, rim, b) = (rgb((0.05, 0.05, 0.05)), linear(0.55, 0.57, 0.60), out.of(Skin::Plain));
            for x in [-0.62f32, 0.66] {
                b.tube(Vec3::new(x, 0.27, -0.065), Vec3::new(x, 0.27, 0.065), 0.27, 0.27, 12, black);
                // Flancos cerrados de la rueda y llantas por ambos lados.
                for s in [-1.0f32, 1.0] {
                    let disc = |r: f32, z: f32, n: usize| -> Vec<Vec3> {
                        (0..n).map(|k| {
                            let a = k as f32 / n as f32 * std::f32::consts::TAU * s;
                            Vec3::new(x + r * a.cos(), 0.27 - r * a.sin(), s * z)
                        }).collect()
                    };
                    b.face(&disc(0.27, 0.066, 12), black);
                    b.face(&disc(0.165, 0.070, 10), rim);
                }
            }
            b.block(Vec3::new(-0.32, 0.62, 0.0), Vec3::new(0.85, 0.30, 0.30), 0.0, rgb(c));
            b.block(Vec3::new(-0.28, 0.81, 0.0), Vec3::new(0.72, 0.09, 0.27), 0.0, black);
            b.block(Vec3::new(0.12, 0.33, 0.0), Vec3::new(0.50, 0.10, 0.32), 0.0, rgb(c));
            b.block(Vec3::new(0.50, 0.70, 0.0), Vec3::new(0.12, 0.72, 0.36), 0.0, rgb(c));
            b.block(Vec3::new(0.60, 0.50, 0.0), Vec3::new(0.18, 0.08, 0.16), 0.0, rgb(c));
            b.block(Vec3::new(0.44, 1.08, 0.0), Vec3::new(0.05, 0.05, 0.66), 0.0, black);
            b.block(Vec3::new(0.56, 0.94, 0.0), Vec3::new(0.06, 0.11, 0.16), 0.0, linear(0.88, 0.88, 0.84));
            b.block(Vec3::new(-0.75, 0.68, 0.0), Vec3::new(0.05, 0.09, 0.16), 0.0, linear(0.45, 0.05, 0.05));
        }
        Prop::Car => car(&mut out, PAINTS[variant % PAINTS.len()]),
    }
    out.finish()
}

/// Chapa de una señal de `sides` lados que mira a +x.
fn plate(b: &mut Buffer, y: f32, half: f32, sides: usize, c: (f32, f32, f32)) {
    let at = |x: f32, k: usize| {
        let a = (k as f32 + 0.5) / sides as f32 * std::f32::consts::TAU;
        let r = half / (std::f32::consts::PI / sides as f32).cos();
        Vec3::new(x, y + a.sin() * r, -a.cos() * r)
    };
    let front: Vec<Vec3> = (0..sides).map(|k| at(0.05, k)).collect();
    let back: Vec<Vec3> = (0..sides).rev().map(|k| at(0.035, k)).collect();
    b.face(&front, linear(c.0, c.1, c.2));
    b.face(&back, linear(METAL.0, METAL.1, METAL.2));
}

/// Utilitario de 4,1 m, con el perfil de verdad: capó, luna inclinada, techo y portón.
fn car(out: &mut Layers, paint: (f32, f32, f32)) {
    // (x, alto) del contorno visto de lado, de la trasera al morro.
    const BODY: [(f32, f32); 8] = [(-2.02, 0.32), (-2.05, 0.72), (-1.92, 0.98), (-0.02, 0.98), (0.95, 0.94), (1.80, 0.80), (2.04, 0.60), (2.02, 0.30)];
    const ROOF: [(f32, f32); 4] = [(-1.90, 0.97), (-1.42, 1.42), (0.10, 1.46), (0.98, 0.93)];
    let half = |y: f32| if y > 1.2 { 0.62 } else if y > 0.9 { 0.80 } else { 0.86 };
    let (col, dark, glass) = (linear(paint.0, paint.1, paint.2), linear(0.05, 0.05, 0.055), linear(0.09, 0.12, 0.14));
    let b = out.of(Skin::Plain);
    let skin = |b: &mut Buffer, line: &[(f32, f32)], c: &dyn Fn(usize) -> [f32; 4]| {
        for (k, w) in line.windows(2).enumerate() {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            let (h0, h1) = (half(y0), half(y1));
            b.face(&[Vec3::new(x0, y0, h0), Vec3::new(x1, y1, h1), Vec3::new(x1, y1, -h1), Vec3::new(x0, y0, -h0)], c(k));
        }
    };
    skin(b, &BODY, &|_| col);
    skin(b, &ROOF, &|k| if k == 1 { col } else { glass });
    for s in [-1.0f32, 1.0] {
        let side = |line: &[(f32, f32)]| -> Vec<Vec3> { line.iter().map(|(x, y)| Vec3::new(*x, *y, s * half(*y))).collect() };
        for (line, c) in [(&BODY[..], col), (&ROOF[..], glass)] {
            // Un abanico desde el medio: el contorno es casi convexo.
            let p = side(line);
            let mid = p.iter().sum::<Vec3>() / p.len() as f32;
            for k in 0..p.len() {
                let (a, d) = (p[k], p[(k + 1) % p.len()]);
                b.face(&if s > 0.0 { [mid, d, a] } else { [mid, a, d] }, c);
            }
        }
        // Montante, ruedas y pasos de rueda.
        b.block(Vec3::new(-0.62, 1.18, s * 0.725), Vec3::new(0.09, 0.44, 0.04), 0.0, col);
        for x in [-1.28, 1.28] {
            b.tube(Vec3::new(x, 0.31, s * 0.66), Vec3::new(x, 0.31, s * 0.885), 0.31, 0.31, 14, dark);
            let hub: Vec<Vec3> = (0..8).map(|k| { let a = k as f32 * 0.785 * s; Vec3::new(x + 0.20 * a.cos(), 0.31 - 0.20 * a.sin(), s * 0.89) }).collect();
            b.face(&hub, linear(0.55, 0.56, 0.58));
        }
        b.block(Vec3::new(2.0, 0.66, s * 0.62), Vec3::new(0.10, 0.12, 0.34), 0.0, linear(0.85, 0.86, 0.84));
        b.block(Vec3::new(-2.02, 0.80, s * 0.66), Vec3::new(0.08, 0.18, 0.26), 0.0, linear(0.42, 0.04, 0.04));
    }
    b.block(Vec3::new(0.0, 0.30, 0.0), Vec3::new(3.9, 0.22, 1.60), 0.0, dark);
}

/// Caja con la que se choca: medio tamaño y centro. `None` si no para a nadie.
pub fn solid(kind: Prop, variant: usize) -> Option<(Vec3, Vec3)> {
    Some(match kind {
        Prop::Lamp if variant == WALL_LAMP => return None,
        Prop::Lamp => (Vec3::new(0.20, 3.0, 0.20), Vec3::Y * 1.5),
        Prop::Bench => (Vec3::new(0.6, 0.85, 1.8), Vec3::Y * 0.42),
        Prop::Bin => (Vec3::new(0.46, 1.0, 0.46), Vec3::Y * 0.5),
        Prop::Container => (Vec3::new(1.3, 1.45, 1.1), Vec3::Y * 0.72),
        Prop::Bollard => (Vec3::new(0.15, 0.95, 0.15), Vec3::Y * 0.47),
        Prop::Motorbike => (Vec3::new(1.8, 1.05, 0.45), Vec3::Y * 0.52),
        Prop::Car => (Vec3::new(4.1, 1.4, 1.75), Vec3::Y * 0.72),
        Prop::CrossingSign | Prop::YieldSign => (Vec3::new(0.10, 2.8, 0.10), Vec3::Y * 1.4),
    })
}

pub const KINDS: [Prop; 9] = [Prop::Lamp, Prop::Bench, Prop::Bin, Prop::Container, Prop::Car, Prop::CrossingSign, Prop::YieldSign, Prop::Bollard, Prop::Motorbike];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn props_are_light_and_stand_on_the_ground() {
        for kind in KINDS {
            for v in 0..variants(kind) {
                let layers = prop(kind, v);
                assert!(!layers.is_empty());
                let triangles: usize = layers.iter().map(|l| l.mesh.indices().unwrap().len() / 3).sum();
                assert!(triangles < 420, "{kind:?}: {triangles}");
                let low = layers.iter().flat_map(|l| l.mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter()).map(|p| p[1]).fold(f32::MAX, f32::min);
                let hung = kind == Prop::Lamp && v == WALL_LAMP;
                assert!((-0.05..0.25).contains(&low) || hung && low > 2.5 || kind == Prop::Bench && low < 0.25, "{kind:?}: {low}");
            }
        }
    }
}
