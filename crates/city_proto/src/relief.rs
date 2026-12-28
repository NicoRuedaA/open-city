//! Altura del suelo de una ciudad con cuestas (`ciudades/<id>/relief.toml`).
//!
//! Es la única fuente: la física, el dibujo de las calles y todo lo que se mueve o se coloca
//! preguntan aquí ([`crate::city::City::ground`]). El suelo es una rejilla de cuadros iguales, y
//! cada cuadro son dos triángulos con la misma diagonal que usa el motor de física: de la esquina
//! suroeste a la noreste. Así nada flota ni se hunde entre lo que se ve y lo que se pisa.

use serde::{Deserialize, Serialize};

/// Cuesta máxima por la que se conduce y se anda sin problemas.
pub const MAX_STREET_SLOPE: f32 = 0.20;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relief {
    /// Esquina noroeste (x, z).
    pub at: [f32; 2],
    /// Lado de cada cuadro (m).
    pub cell: f32,
    /// Alturas de las esquinas de los cuadros: una fila por cada z, de norte a sur, y dentro de
    /// ella de oeste a este.
    pub heights: Vec<Vec<f32>>,
}

impl Relief {
    /// Cuántas esquinas hay de oeste a este y de norte a sur.
    pub fn size(&self) -> (usize, usize) {
        (self.heights.first().map_or(0, Vec::len), self.heights.len())
    }

    /// x0, z0, x1, z1.
    pub fn rect(&self) -> [f32; 4] {
        let (w, h) = self.size();
        let far = |from: f32, n: usize| from + n.saturating_sub(1) as f32 * self.cell;
        [self.at[0], self.at[1], far(self.at[0], w), far(self.at[1], h)]
    }

    pub fn contains(&self, x: f32, z: f32) -> bool {
        let [x0, z0, x1, z1] = self.rect();
        (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
    }

    /// Altura más baja y más alta.
    pub fn range(&self) -> (f32, f32) {
        self.heights.iter().flatten().fold((f32::MAX, f32::MIN), |(lo, hi), h| (lo.min(*h), hi.max(*h)))
    }

    /// Cuadro en el que cae el punto y dónde está dentro de él (0 a 1). Fuera, el del borde.
    fn cell_at(&self, x: f32, z: f32) -> (usize, usize, f32, f32) {
        let (w, h) = self.size();
        let split = |v: f32, n: usize| {
            let v = v.clamp(0.0, (n - 1) as f32);
            let i = (v as usize).min(n - 2);
            (i, v - i as f32)
        };
        let (j, u) = split((x - self.at[0]) / self.cell, w);
        let (i, v) = split((z - self.at[1]) / self.cell, h);
        (i, j, u, v)
    }

    /// Altura del suelo. Fuera de la rejilla, la del borde.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let (i, j, u, v) = self.cell_at(x, z);
        let (nw, ne, sw, se) = (self.heights[i][j], self.heights[i][j + 1], self.heights[i + 1][j], self.heights[i + 1][j + 1]);
        if u + v <= 1.0 { nw + (ne - nw) * u + (sw - nw) * v } else { se + (sw - se) * (1.0 - u) + (ne - se) * (1.0 - v) }
    }

    /// Lo que sube el suelo por metro hacia el este y hacia el sur, medido en un par de cuadros:
    /// cambia poco a poco, sin las aristas de los triángulos.
    pub fn slope(&self, x: f32, z: f32) -> [f32; 2] {
        let e = self.cell;
        [(self.height(x + e, z) - self.height(x - e, z)) / (2.0 * e), (self.height(x, z + e) - self.height(x, z - e)) / (2.0 * e)]
    }

    /// Dónde cruza la línea de `a` a `b` los lados de los triángulos: partes de 0 a 1, con las dos puntas.
    /// Entre una y la siguiente, el suelo es recto.
    pub fn crossings(&self, a: [f32; 2], b: [f32; 2]) -> Vec<f32> {
        let at = |p: [f32; 2]| [(p[0] - self.at[0]) / self.cell, (p[1] - self.at[1]) / self.cell];
        let (a, b) = (at(a), at(b));
        let mut out = vec![0.0, 1.0];
        for (from, to) in [(a[0], b[0]), (a[1], b[1]), (a[0] + a[1], b[0] + b[1])] {
            let (lo, hi) = (from.min(to), from.max(to));
            out.extend((lo.floor() as i32 + 1..hi.ceil() as i32).map(|k| (k as f32 - from) / (to - from)));
        }
        out.sort_by(f32::total_cmp);
        out.dedup_by(|a, b| (*a - *b).abs() < 1e-5);
        out
    }

    /// Fallos que impiden usarlo.
    pub fn problems(&self) -> Vec<String> {
        let (w, h) = self.size();
        let mut out = Vec::new();
        if !(self.cell.is_finite() && self.cell > 0.0) {
            out.push("`cell` tiene que ser mayor que 0".into());
        }
        if w < 2 || h < 2 {
            out.push("hacen falta al menos dos filas de dos alturas".into());
        }
        if let Some(i) = self.heights.iter().position(|r| r.len() != w) {
            out.push(format!("la fila {i} tiene {} alturas y la primera, {w}", self.heights[i].len()));
        }
        if self.at.iter().chain(self.heights.iter().flatten()).any(|v| !v.is_finite()) {
            out.push("hay una altura que no es un número".into());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bumpy() -> Relief {
        Relief { at: [-10.0, 20.0], cell: 2.0, heights: vec![vec![0.0, 1.0, 3.0], vec![2.0, 0.5, 1.0]] }
    }

    #[test]
    fn heights_follow_the_two_triangles_of_each_cell() {
        let r = bumpy();
        assert!(r.problems().is_empty());
        assert_eq!(r.rect(), [-10.0, 20.0, -6.0, 22.0]);
        for (x, z, h) in [(-10.0, 20.0, 0.0), (-8.0, 20.0, 1.0), (-10.0, 22.0, 2.0), (-8.0, 22.0, 0.5), (-6.0, 22.0, 1.0)] {
            assert_eq!(r.height(x, z), h, "esquina ({x}, {z})");
        }
        // La diagonal va del suroeste al noreste: en el centro cuentan esas dos esquinas.
        assert_eq!(r.height(-9.0, 21.0), 1.5);
        assert_eq!(r.height(-9.5, 20.5), 0.75);
        assert_eq!(r.height(-8.5, 21.5), 1.0);
        // Fuera sigue la altura del borde.
        assert_eq!(r.height(-99.0, 0.0), 0.0);
        assert_eq!(r.height(99.0, 99.0), 1.0);
    }

    #[test]
    fn a_ramp_has_the_same_slope_everywhere() {
        let r = Relief { at: [0.0, 0.0], cell: 2.0, heights: (0..6).map(|i| (0..6).map(|j| j as f32 * 0.2 - i as f32 * 0.1).collect()).collect() };
        for (x, z) in [(3.0, 3.0), (5.1, 4.7), (7.3, 6.2)] {
            let [e, s] = r.slope(x, z);
            assert!((e - 0.1).abs() < 1e-5 && (s + 0.05).abs() < 1e-5, "{e} {s}");
        }
    }

    #[test]
    fn the_ground_is_straight_between_crossings() {
        let r = Relief { at: [0.0, 0.0], cell: 2.0, heights: (0..6).map(|i| (0..6).map(|j| ((i * 7 + j * 3) as f32).sin()).collect()).collect() };
        for (a, b) in [([1.3, 2.1], [8.7, 6.4]), ([9.0, 1.0], [1.0, 9.0]), ([4.0, 1.0], [4.0, 7.5])] {
            let cuts = r.crossings(a, b);
            assert!(cuts[0] == 0.0 && *cuts.last().unwrap() == 1.0);
            let y = |t: f32| r.height(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            for w in cuts.windows(2) {
                assert!((y((w[0] + w[1]) / 2.0) - (y(w[0]) + y(w[1])) / 2.0).abs() < 1e-3, "{a:?} {b:?} {w:?}");
            }
        }
    }

    #[test]
    fn mistakes_are_explained() {
        let spoil = |f: &dyn Fn(&mut Relief)| {
            let mut r = bumpy();
            f(&mut r);
            r.problems().join("\n")
        };
        assert!(spoil(&|r| r.cell = 0.0).contains("`cell`"));
        assert!(spoil(&|r| r.heights.truncate(1)).contains("dos filas"));
        assert!(spoil(&|r| r.heights[1].push(1.0)).contains("la fila 1 tiene 4"));
        assert!(spoil(&|r| r.heights[1][0] = f32::NAN).contains("no es un número"));
    }
}
