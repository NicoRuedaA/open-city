//! Los puentes del municipio ([`city_proto::decks`]): calzada, aceras, pretiles, pilas y lo que se ve
//! desde abajo. La física pisa las mismas piezas.

use super::{Layer, Layers, Skin};
use bevy::math::Vec3;
use city_proto::decks::{Deck, Sheet};
use city_proto::territory::KERB_M;
use std::collections::HashMap;

/// Alto de los pretiles sobre la acera y su grueso (m).
const PARAPET_M: f32 = 0.95;
const PARAPET_THICK_M: f32 = 0.24;
/// Lo que mide una pila a lo largo del puente (m).
const PIER_M: f32 = 0.9;
const CONCRETE: [f32; 4] = [0.80, 0.79, 0.76, 1.0];

/// Las esquinas de una pieza: las cuatro de abajo y, encima de cada una, las de arriba.
pub type Block = [Vec3; 8];

/// Pretiles y pilas de un puente.
pub fn blocks(deck: &Deck, thickness: f32) -> Vec<Block> {
    let mut out = Vec::new();
    for [a, b] in &deck.parapets {
        let (a, b) = (Vec3::from(*a), Vec3::from(*b));
        let along = (b - a).with_y(0.0).normalize_or_zero();
        if along == Vec3::ZERO {
            continue;
        }
        // El tablero queda a la izquierda.
        let inward = Vec3::new(along.z, 0.0, -along.x) * PARAPET_THICK_M;
        let foot = [a, b, b + inward, a + inward];
        let at = |y: f32| foot.map(|p| p + Vec3::Y * y);
        let (low, high) = (at(-thickness), at(KERB_M + PARAPET_M));
        out.push(std::array::from_fn(|k| if k < 4 { low[k] } else { high[k - 4] }));
    }
    for p in &deck.piers {
        let across = Vec3::new(p.across[0], 0.0, p.across[1]);
        let along = Vec3::new(-across.z, 0.0, across.x) * PIER_M / 2.0;
        let across = across * p.half;
        let foot = [-across - along, across - along, across + along, along - across].map(|d| Vec3::new(p.at[0], 0.0, p.at[1]) + d);
        out.push(std::array::from_fn(|k| foot[k % 4].with_y(if k < 4 { p.from } else { p.to })));
    }
    out
}

/// Lados de la lámina que no comparte con otro de sus triángulos, con ella a la izquierda vista desde arriba.
fn border(sheet: &Sheet) -> Vec<[Vec3; 2]> {
    let mut count: HashMap<[u32; 2], u32> = HashMap::new();
    let sides = |f: &[u32; 3]| [[f[0], f[1]], [f[1], f[2]], [f[2], f[0]]];
    for [a, b] in sheet.faces.iter().flat_map(sides) {
        *count.entry([a.min(b), a.max(b)]).or_default() += 1;
    }
    sheet.faces.iter().flat_map(sides).filter(|[a, b]| count[&[*a.min(b), *a.max(b)]] == 1).map(|s| s.map(|i| Vec3::from(sheet.points[i as usize]))).collect()
}

/// Los cantos de las aceras: del suelo de la calzada a lo alto del bordillo.
fn kerbs(deck: &Deck) -> impl Iterator<Item = [Vec3; 4]> {
    border(&deck.edge).into_iter().map(|[a, b]| [a - Vec3::Y * 0.05, b - Vec3::Y * 0.05, b + Vec3::Y * KERB_M, a + Vec3::Y * KERB_M])
}

/// Lo que se ve de un puente, con el origen en `origin`.
pub fn draw(deck: &Deck, thickness: f32, origin: Vec3, out: &mut Layers) {
    let (road, edge) = if deck.rail { (Skin::Ballast, Skin::Flags) } else { (Skin::Road, Skin::Walk) };
    for (sheet, skin, lift) in [(&deck.road, road, 0.0), (&deck.edge, edge, KERB_M), (&deck.paint, Skin::Paint, 0.015)] {
        let mut nor = vec![Vec3::ZERO; sheet.points.len()];
        for f in &sheet.faces {
            let [a, b, c] = f.map(|i| Vec3::from(sheet.points[i as usize]));
            f.iter().for_each(|i| nor[*i as usize] += (b - a).cross(c - a));
        }
        let buffer = out.of(skin);
        let first = buffer.pos.len() as u32;
        for (p, n) in sheet.points.iter().zip(nor) {
            let n = n.normalize_or(Vec3::Y);
            let along = Vec3::new(n.y, -n.x, 0.0).normalize_or(Vec3::X);
            buffer.vertex((Vec3::from(*p) + Vec3::Y * lift - origin).to_array(), n.to_array(), [p[0], p[2]], [along.x, along.y, along.z, 1.0], [1.0; 4]);
        }
        buffer.idx.extend(sheet.faces.iter().flatten().map(|i| first + i));
    }
    for k in kerbs(deck) {
        out.of(Skin::Kerb).face(&k.map(|p| p - origin), [0.92, 0.92, 0.90, 1.0]);
    }
    let concrete = out.of(Skin::Kerb);
    for sheet in [&deck.road, &deck.edge] {
        for f in &sheet.faces {
            let [a, b, c] = f.map(|i| Vec3::from(sheet.points[i as usize]) - Vec3::Y * thickness - origin);
            concrete.face(&[a, c, b], CONCRETE);
        }
    }
    for b in blocks(deck, thickness) {
        let b = b.map(|p| p - origin);
        let middle = b.iter().sum::<Vec3>() / 8.0;
        for f in [[4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]] {
            let mut p = f.map(|i| b[i]);
            if (p[1] - p[0]).cross(p[2] - p[0]).dot(p[0] - middle) < 0.0 {
                p.reverse();
            }
            concrete.face(&p, CONCRETE);
        }
    }
}

/// Lo que se pisa de un puente: por arriba, los cantos y por abajo.
pub fn floor(deck: &Deck, thickness: f32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let (mut points, mut faces) = (Vec::new(), Vec::new());
    for (sheet, lift) in [(&deck.road, 0.0), (&deck.edge, KERB_M)] {
        for (y, turned) in [(lift, false), (-thickness, true)] {
            let first = points.len() as u32;
            points.extend(sheet.points.iter().map(|p| Vec3::from(*p) + Vec3::Y * y));
            faces.extend(sheet.faces.iter().map(|[a, b, c]| if turned { [a, c, b] } else { [a, b, c] }.map(|i| first + i)));
        }
    }
    for k in kerbs(deck) {
        let first = points.len() as u32;
        points.extend(k);
        faces.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    }
    (points, faces)
}

/// Lado de los trozos en los que se juntan los puentes para dibujarlos (m).
const CHUNK_M: f32 = 512.0;

/// Todos los puentes, juntos por zonas: el origen de cada una y sus mallas.
pub fn chunks(decks: &city_proto::decks::Decks) -> Vec<(Vec3, Vec<Layer>)> {
    let mut out: std::collections::BTreeMap<(i32, i32), Layers> = Default::default();
    for d in &decks.list {
        let Some(p) = d.road.points.first() else { continue };
        let at = [p[0], p[2]].map(|v| (v / CHUNK_M).floor() as i32);
        draw(d, decks.thickness, Vec3::new(at[0] as f32, 0.0, at[1] as f32) * CHUNK_M, out.entry((at[0], at[1])).or_default());
    }
    out.into_iter().map(|((x, z), l)| (Vec3::new(x as f32, 0.0, z as f32) * CHUNK_M, l.finish())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::decks::Pier;

    /// Calzada de 20 × 6 m con una acera de 2 m al sur, a 6 m de altura.
    fn deck() -> Deck {
        let sheet = |z0: f32, z1: f32| Sheet { points: vec![[0.0, 6.0, z0], [20.0, 6.0, z0], [20.0, 6.0, z1], [0.0, 6.0, z1]], faces: vec![[0, 2, 1], [0, 3, 2]] };
        Deck {
            road: sheet(0.0, 6.0),
            edge: sheet(6.0, 8.0),
            parapets: vec![[[0.0, 6.0, 8.0], [20.0, 6.0, 8.0]], [[20.0, 6.0, 0.0], [0.0, 6.0, 0.0]]],
            piers: vec![Pier { at: [10.0, 4.0], from: 0.0, to: 5.3, across: [0.0, 1.0], half: 3.0 }],
            ..Default::default()
        }
    }

    #[test]
    fn parapets_stand_inside_the_deck() {
        let all = blocks(&deck(), 0.7);
        assert_eq!(all.len(), 3);
        for b in &all[..2] {
            assert!(b.iter().all(|p| (-0.001..=8.001).contains(&p.z)), "{b:?}");
        }
        let pier = &all[2];
        assert!(pier.iter().all(|p| (p.z - 4.0).abs() <= 3.001 && (p.x - 10.0).abs() <= 0.5));
    }

    /// La calzada mira arriba, el techo de lo de abajo mira abajo y el bordillo mira a la calzada.
    #[test]
    fn a_deck_is_solid_from_above_and_from_below() {
        let (points, faces) = floor(&deck(), 0.7);
        let (mut up, mut down, mut kerb) = (0.0, 0.0, false);
        for f in faces {
            let [a, b, c] = f.map(|i| points[i as usize]);
            let n = (b - a).cross(c - a) / 2.0;
            if n.y > 0.1 { up += n.y } else if n.y < -0.1 { down -= n.y }
            kerb |= n.z < -0.1 && (a.z - 6.0).abs() < 0.01;
        }
        assert!((up - 160.0).abs() < 0.1 && (down - 160.0).abs() < 0.1 && kerb, "{up} {down} {kerb}");
    }
}
