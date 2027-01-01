//! Los puentes y pasos elevados del municipio (`territorio/puentes.zst`): tableros por los que pasa una
//! calle por encima de otra. El suelo del territorio es el de abajo; el tablero va encima, y quien
//! pregunta por una altura elige piso como en los pasos inferiores ([`crate::underpass`]).
//!
//! Los calcula `tools/ciudades/municipio/puentes.py`. Lo usan igual la física, el dibujo y el tráfico.

use crate::territory::KERB_M;
use std::collections::HashMap;

/// Triángulos en metros del mundo, mirando hacia arriba.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub points: Vec<[f32; 3]>,
    pub faces: Vec<[u32; 3]>,
}

/// Pila: planta, de dónde a dónde sube, hacia qué lado es ancha y cuánto (media anchura).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pier {
    pub at: [f32; 2],
    pub from: f32,
    pub to: f32,
    pub across: [f32; 2],
    pub half: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Deck {
    /// De tren, y no de coches.
    pub rail: bool,
    pub road: Sheet,
    /// Aceras o arcenes, [`KERB_M`] por encima de la calzada.
    pub edge: Sheet,
    pub paint: Sheet,
    /// Bordes al aire, con el tablero a la izquierda: ahí van los pretiles.
    pub parapets: Vec<[[f32; 3]; 2]>,
    /// Bordes que se apoyan en el suelo, por donde se entra.
    pub mouths: Vec<[[f32; 3]; 2]>,
    pub piers: Vec<Pier>,
}

/// Un punto de un tablero: su altura y lo que sube por metro hacia el este y hacia el sur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub y: f32,
    pub slope: [f32; 2],
}

/// Lado de los cuadros en los que se busca (m).
const CELL_M: f32 = 8.0;
/// Dos alturas más juntas que esto son el mismo tablero (m).
const APART_M: f32 = 2.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decks {
    /// Grueso de los tableros (m).
    pub thickness: f32,
    pub list: Vec<Deck>,
    /// Triángulos que tocan cada cuadro: sus esquinas, ya a la altura a la que se pisa.
    cells: HashMap<(i32, i32), Vec<[[f32; 3]; 3]>>,
}

fn cell(v: f32) -> i32 {
    (v / CELL_M).floor() as i32
}

/// Altura y cuesta del triángulo en el punto, si cae dentro.
fn on(t: &[[f32; 3]; 3], x: f32, z: f32) -> Option<Spot> {
    // Un pelo de más en los bordes, para que entre dos triángulos no quede hueco.
    const SLACK: f32 = -1e-3;
    let [a, b, c] = t;
    let (u, v) = ([b[0] - a[0], b[2] - a[2]], [c[0] - a[0], c[2] - a[2]]);
    let area = u[0] * v[1] - u[1] * v[0];
    let p = [x - a[0], z - a[2]];
    let (s, r) = ((p[0] * v[1] - p[1] * v[0]) / area, (u[0] * p[1] - u[1] * p[0]) / area);
    if !(s >= SLACK && r >= SLACK && s + r <= 1.0 - SLACK) {
        return None;
    }
    let (du, dv) = (b[1] - a[1], c[1] - a[1]);
    Some(Spot { y: a[1] + du * s + dv * r, slope: [(du * v[1] - dv * u[1]) / area, (dv * u[0] - du * v[0]) / area] })
}

impl Decks {
    pub fn new(thickness: f32, list: Vec<Deck>) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<[[f32; 3]; 3]>> = HashMap::new();
        for d in &list {
            for (sheet, lift) in [(&d.road, 0.0), (&d.edge, KERB_M)] {
                for f in &sheet.faces {
                    let t = f.map(|i| { let [x, y, z] = sheet.points[i as usize]; [x, y + lift, z] });
                    let span = |k: usize| t.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[k]), hi.max(p[k])));
                    let ((x0, x1), (z0, z1)) = (span(0), span(2));
                    for i in cell(x0)..=cell(x1) {
                        for j in cell(z0)..=cell(z1) {
                            cells.entry((i, j)).or_default().push(t);
                        }
                    }
                }
            }
        }
        Self { thickness, list, cells }
    }

    fn spots(&self, x: f32, z: f32) -> impl Iterator<Item = Spot> + '_ {
        self.cells.get(&(cell(x), cell(z))).into_iter().flatten().filter_map(move |t| on(t, x, z))
    }

    /// El tablero más alto que hay en el punto.
    pub fn top(&self, x: f32, z: f32) -> Option<Spot> {
        self.spots(x, z).max_by(|a, b| a.y.total_cmp(&b.y))
    }

    /// El siguiente por debajo de uno que está a la altura `y`.
    pub fn next(&self, x: f32, y: f32, z: f32) -> Option<Spot> {
        self.spots(x, z).filter(|s| s.y < y - APART_M).max_by(|a, b| a.y.total_cmp(&b.y))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Tablero llano de 40 × 10 m centrado en el origen, a la altura `y`, que sube `rise` por metro al este.
    pub(crate) fn flat(y: f32, rise: f32) -> Deck {
        let points = [[-20.0f32, -5.0f32], [20.0, -5.0], [20.0, 5.0], [-20.0, 5.0]].map(|[x, z]| [x, y + rise * x, z]).to_vec();
        Deck { road: Sheet { points, faces: vec![[0, 2, 1], [0, 3, 2]] }, ..Default::default() }
    }

    #[test]
    fn a_point_on_a_deck_knows_its_height_and_slope() {
        let d = Decks::new(0.7, vec![flat(6.0, 0.05)]);
        let s = d.top(10.0, 2.0).unwrap();
        assert!((s.y - 6.5).abs() < 1e-4 && (s.slope[0] - 0.05).abs() < 1e-4 && s.slope[1].abs() < 1e-4, "{s:?}");
        // En la diagonal entre los dos triángulos tampoco hay hueco.
        for k in -39..40 {
            let x = k as f32 / 2.0;
            assert!(d.top(x, x / 4.0).is_some(), "hueco en {x}");
        }
        assert!(d.top(0.0, 5.2).is_none() && d.top(20.2, 0.0).is_none());
    }

    #[test]
    fn stacked_decks_are_told_apart() {
        let d = Decks::new(0.7, vec![flat(6.0, 0.0), flat(12.0, 0.0)]);
        assert_eq!(d.top(0.0, 0.0).unwrap().y, 12.0);
        assert_eq!(d.next(0.0, 12.0, 0.0).unwrap().y, 6.0);
        assert!(d.next(0.0, 6.0, 0.0).is_none());
    }
}
