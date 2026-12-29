//! Lo que distingue a un quiosco de los demás puestos: periódicos en el mostrador y colgados por
//! delante, y encima del toldo los logotipos y un rótulo de «PRENSA» hecho a cuadritos.
//!
//! Las medidas son del puesto (m): el cliente está hacia -Z y tiene +X a su izquierda.

use super::{fit, Press};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Quiosco en pie: el mostrador mira hacia delante.
#[derive(Component, Debug)]
pub struct Newsstand;

const WHITE: Color = Color::srgb(0.84, 0.81, 0.72);
const INK: Color = Color::srgb(0.07, 0.07, 0.07);
const NAVY: Color = Color::srgb(0.08, 0.13, 0.24);
/// Al sol los colores se aclaran: las imágenes se oscurecen esto para que se reconozcan.
pub(super) const SHADE: f32 = 0.42;
/// Montones del mostrador: dónde están y lo que levantan. A la izquierda queda la caja.
const STACKS: [(f32, f32); 4] = [(0.26, 0.15), (-0.10, 0.09), (-0.46, 0.18), (-0.82, 0.12)];
const COUNTER_Y: f32 = 1.02;
/// Periódicos colgados por delante.
const HUNG: [f32; 5] = [0.88, 0.44, 0.0, -0.44, -0.88];
/// Hueco de los logotipos sobre el toldo, y los que caben.
const SIGN: Vec2 = Vec2::new(2.38, 0.51);
const SIGN_Y: f32 = 2.87;
const MOST_LOGOS: usize = 3;
/// Lado de cada cuadrito del rótulo.
const DOT: f32 = 0.028;
const LETTERS_Y: f32 = 3.28;
const LETTERS: [[&str; 7]; 6] = [
    ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."],
    ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"],
    ["#####", "#....", "#....", "####.", "#....", "#....", "#####"],
    ["#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#"],
    [".####", "#....", "#....", ".###.", "....#", "....#", "####."],
    [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"],
];

/// ¿Está `at` ante el mostrador, a menos de `near` metros?
pub fn reaches(stand: &Transform, at: Vec3, near: f32) -> bool {
    let to = at - stand.translation;
    let flat = to.with_y(0.0);
    flat.length() < near && flat.dot(*stand.forward()) > 0.2 && to.y.abs() < 3.0
}

/// Cajas de un mismo color: centro y tamaño de cada una.
type Boxes = Vec<(Vec3, Vec3)>;

/// Todo lo que no depende de qué periódicos haya.
fn boxes() -> [(Color, Boxes); 3] {
    let (mut white, mut ink, mut navy) = (Vec::new(), Vec::new(), Vec::new());
    for (x, tall) in STACKS {
        let top = COUNTER_Y + tall;
        white.push((Vec3::new(x, COUNTER_Y + tall / 2.0, -0.05), Vec3::new(0.30, tall, 0.42)));
        ink.push((Vec3::new(x + 0.05, top, -0.04), Vec3::new(0.15, 0.006, 0.15)));
        ink.extend((0..4).map(|k| (Vec3::new(x - 0.08, top, 0.02 - 0.04 * k as f32), Vec3::new(0.08, 0.006, 0.012))));
        ink.extend((0..2).map(|k| (Vec3::new(x, top, -0.16 - 0.04 * k as f32), Vec3::new(0.25, 0.006, 0.012))));
    }
    for x in HUNG {
        white.push((Vec3::new(x, 0.58, -0.29), Vec3::new(0.38, 0.56, 0.02)));
        ink.push((Vec3::new(x + 0.06, 0.62, -0.302), Vec3::new(0.21, 0.17, 0.006)));
        ink.extend((0..5).map(|k| (Vec3::new(x - 0.11, 0.69 - 0.035 * k as f32, -0.302), Vec3::new(0.10, 0.012, 0.006))));
        ink.extend((0..4).map(|k| (Vec3::new(x, 0.49 - 0.045 * k as f32, -0.302), Vec3::new(0.33, 0.014, 0.006))));
    }
    ink.push((Vec3::new(0.0, SIGN_Y, -0.05), (SIGN + 0.04).extend(0.07)));
    let wide = (LETTERS.len() * 6 - 1) as f32 * DOT;
    navy.push((Vec3::new(0.0, LETTERS_Y, -0.05), Vec3::new(wide + 0.18, 0.27, 0.07)));
    for (n, letter) in LETTERS.iter().enumerate() {
        for (row, line) in letter.iter().enumerate() {
            for (col, _) in line.chars().enumerate().filter(|(_, c)| *c == '#') {
                let right = ((n * 6 + col) as f32 + 0.5) * DOT;
                white.push((Vec3::new(wide / 2.0 - right, LETTERS_Y + (3.0 - row as f32) * DOT, -0.095), Vec3::new(DOT, DOT, 0.03)));
            }
        }
    }
    [(WHITE, white), (INK, ink), (NAVY, navy)]
}

/// Hueco para el logotipo de un periódico.
struct Spot {
    paper: usize,
    center: Vec3,
    room: Vec2,
    turn: Quat,
}

impl Spot {
    /// Lámina de tamaño `size` centrada en el hueco y levantada `lift` de él.
    fn sheet(&self, size: Vec2, lift: f32) -> Mesh {
        Mesh::from(Rectangle::from_size(size)).transformed_by(Transform::from_translation(self.center + self.turn * Vec3::Z * lift).with_rotation(self.turn))
    }
}

/// Reparte los huecos entre los periódicos que hay: sobre el toldo, uno cada uno, de izquierda a
/// derecha; en los montones y en los colgados se van turnando.
fn spots(papers: usize) -> Vec<Spot> {
    if papers == 0 {
        return Vec::new();
    }
    let standing = Quat::from_rotation_y(PI);
    let lying = Quat::from_rotation_x(FRAC_PI_2) * standing;
    let signs = papers.min(MOST_LOGOS);
    let share = SIGN.x / signs as f32;
    let sign = (0..signs).map(|i| Spot { paper: i, center: Vec3::new(SIGN.x / 2.0 - share * (i as f32 + 0.5), SIGN_Y, -0.087), room: Vec2::new(share, SIGN.y), turn: standing });
    let hung = HUNG.iter().enumerate().map(|(i, x)| Spot { paper: i % papers, center: Vec3::new(*x, 0.79, -0.302), room: Vec2::new(0.33, 0.09), turn: standing });
    let stacks = STACKS.iter().enumerate().map(|(i, (x, tall))| Spot { paper: i % papers, center: Vec3::new(*x, COUNTER_Y + tall + 0.002, 0.10), room: Vec2::new(0.26, 0.07), turn: lying });
    sign.chain(hung).chain(stacks).collect()
}

/// Junta varias piezas en una sola malla.
fn join(pieces: impl IntoIterator<Item = Mesh>) -> Option<Mesh> {
    pieces.into_iter().reduce(|mut whole, piece| {
        whole.merge(&piece).expect("todas las piezas llevan lo mismo");
        whole
    })
}

/// Pone a cada quiosco nuevo sus periódicos y su rótulo.
pub(super) fn dress(mut commands: Commands, press: Res<Press>, stands: Query<Entity, Added<Newsstand>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    if stands.is_empty() {
        return;
    }
    let mut parts = Vec::new();
    let mut add = |mesh: Option<Mesh>, base_color: Color, base_color_texture: Option<Handle<Image>>| {
        let look = StandardMaterial { base_color, base_color_texture, perceptual_roughness: 0.9, ..default() };
        parts.extend(mesh.map(|mesh| (Mesh3d(meshes.add(mesh)), MeshMaterial3d(materials.add(look)))));
    };
    for (color, boxes) in boxes() {
        add(join(boxes.into_iter().map(|(center, size)| Mesh::from(Cuboid::from_size(size)).translated_by(center))), color, None);
    }
    let shade = |color| Color::from(Color::srgb_from_array(color).to_linear() * SHADE).with_alpha(1.0);
    let spots = spots(press.papers.len());
    for (i, paper) in press.papers.iter().enumerate() {
        let mine = || spots.iter().filter(|s| s.paper == i);
        add(join(mine().map(|s| s.sheet(s.room, 0.0))), shade(paper.file.color), None);
        add(join(mine().map(|s| s.sheet(fit(paper.logo.size, s.room), 0.004))), shade([1.0; 3]), Some(paper.logo.image.clone()));
    }
    for stand in &stands {
        commands.entity(stand).with_children(|c| parts.iter().for_each(|part| _ = c.spawn(part.clone())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Esquinas de una malla.
    fn corners(mesh: &Mesh) -> Vec<Vec3> {
        mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from_array(*p)).collect()
    }

    #[test]
    fn everything_stays_in_its_place() {
        let inside = |p: Vec3| p.x.abs() < 1.3 && (0.2..3.5).contains(&p.y) && p.z.abs() < 0.45;
        for (_, boxes) in boxes() {
            assert!(!boxes.is_empty() && boxes.iter().all(|(center, size)| inside(center - size / 2.0) && inside(center + size / 2.0)));
        }
        for papers in [1, 2, 3, 7] {
            assert!(spots(papers).iter().flat_map(|s| corners(&s.sheet(s.room, 0.004))).all(inside), "{papers}");
        }
    }

    #[test]
    fn every_paper_gets_a_place_from_left_to_right() {
        assert!(spots(0).is_empty());
        for papers in 1..=5 {
            let spots = spots(papers);
            assert!((0..papers).all(|i| spots.iter().any(|s| s.paper == i)), "{papers}");
            let sign: Vec<_> = spots.iter().filter(|s| s.center.y == SIGN_Y).collect();
            assert_eq!(sign.len(), papers.min(MOST_LOGOS));
            assert!(sign.is_sorted_by(|a, b| a.center.x > b.center.x && a.paper < b.paper));
        }
    }

    #[test]
    fn logos_are_read_from_the_front() {
        // La lámina se lee de izquierda (u = 0) a derecha, y quien mira tiene +X a su izquierda.
        for spot in spots(1) {
            let sheet = spot.sheet(spot.room, 0.0);
            let Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) = sheet.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!("sin textura") };
            let left = corners(&sheet).into_iter().zip(uvs).filter(|(_, uv)| uv[0] < 0.5).all(|(p, _)| p.x > spot.center.x);
            let normals = sheet.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
            assert!(left && normals.iter().all(|n| n[2] < -0.99 || n[1] > 0.99));
        }
    }

    #[test]
    fn only_the_front_of_the_counter_counts() {
        let stand = Transform::from_xyz(10.0, 0.0, 10.0).looking_to(Vec3::NEG_Z, Vec3::Y);
        assert!(reaches(&stand, Vec3::new(10.5, 1.0, 8.5), 2.6));
        assert!(!reaches(&stand, Vec3::new(10.5, 1.0, 11.5), 2.6), "por detrás");
        assert!(!reaches(&stand, Vec3::new(10.0, 1.0, 6.0), 2.6), "de lejos");
        assert!(!reaches(&stand, Vec3::new(10.0, 9.0, 9.0), 2.6), "desde un balcón");
    }
}
