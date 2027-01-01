//! Cáscara de un edificio: muros, huecos y cubierta, sin nada dentro ni piezas que romper. Es lo que se
//! ve de las casas del territorio (`city_proto::territory`) mientras su parcela no está cargada.
//!
//! De cerca lleva los mismos paños que el LOD1 de la parcela, así que al cargarla no cambia nada a la
//! vista; de lejos, un muro liso por planta con sus huecos, y más lejos aún, solo el bulto.

use super::*;

/// Cuánto se dibuja.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShellDetail {
    /// Como el LOD1 de la parcela.
    Near,
    /// Muros lisos con sus huecos.
    Mid,
    /// Muros ciegos y cubierta.
    Far,
}

/// Mallas de la cáscara, cada una con su color lineal. `covered(volumen, arista)` dice qué paredes tapa
/// la casa de al lado; las aristas son las de [`ccw_xz`] sobre el polígono de cada volumen.
pub fn shell(seed: u64, buildings: &[ImportedBuilding], detail: ShellDetail, covered: impl Fn(usize, usize) -> bool) -> Vec<(Mesh, [f32; 4])> {
    let polys: Vec<Vec<[f32; 2]>> = buildings.iter().map(|b| ccw_xz(&b.polygon)).collect();
    let mut out = Parts::default();
    for (bi, b) in buildings.iter().enumerate() {
        let mut style = style_of(b, seed);
        if let Some(f) = &b.facade {
            (style.facade, style.shutter) = palma::plain_colors(f.style, f.tone);
        }
        let (poly, edges) = (&polys[bi], edges_of(&polys[bi]));
        let detailed = detailed_edges(b, &edges);
        let heights = floor_heights(b);
        let floors = heights.len() as u32;
        let top: f32 = heights.iter().sum();
        let inside = |p: [f32; 2], above: u32| polys.iter().enumerate().any(|(j, q)| j != bi && buildings[j].floors > above && point_in_poly(p, q));
        for (ei, e) in edges.iter().enumerate() {
            if e.len < 0.05 || covered(bi, ei) {
                continue;
            }
            let n = ((e.len / 3.5).ceil() as usize).max(1);
            let span = |k: usize| (e.len * k as f32 / n as f32, e.len * (k + 1) as f32 / n as f32);
            if detail == ShellDetail::Far {
                if !inside(e.point(e.len / 2.0, 0.45), floors - 1) {
                    wall(&mut out, e, b, style.facade, (0.0, e.len), (0.0, top));
                }
                continue;
            }
            let mut y0 = 0.0;
            for (l, h) in heights.iter().enumerate() {
                let (l, y1) = (l as u32, y0 + h);
                for k in 0..n {
                    let (t0, t1) = span(k);
                    if inside(e.point((t0 + t1) / 2.0, 0.45), l) {
                        continue;
                    }
                    match (&b.facade, detailed[ei]) {
                        (Some(f), Some(d)) => {
                            let panel = palma::Panel {
                                t0,
                                t1,
                                y0,
                                y1,
                                floor: l,
                                floors,
                                miter: end_miters(d.miter, k, n),
                                near: d.near,
                                lined: false,
                                hidden: inside(e.point((t0 + t1) / 2.0, 1.0), l),
                                index: k,
                                count: n,
                                pick: bay_hash(bi, l, t0 + 1.0),
                                style: f.style,
                                tone: f.tone,
                                door: None,
                            };
                            let mut ec = *e;
                            ec.clip = Some((t0, t1));
                            palma::outside(&ec, &panel, &mut out, detail == ShellDetail::Near);
                        }
                        _ => {
                            wall(&mut out, e, b, style.facade, (t0, t1), (y0, y1));
                            // Una nave: una ventana corrida alta en cada tramo.
                            if t1 - t0 > 2.0 && k % 2 == 0 {
                                e.quad(&mut out, GLASS, t0 + 0.5, t1 - 0.5, y1 - 1.3, y1 - 0.5, WALL_T / 2.0 + 0.03);
                            }
                        }
                    }
                }
                y0 = y1;
            }
        }
        roof(&mut out, b, poly, &edges, &detailed, style, top, detail, |ei| covered(bi, ei));
    }
    out.0.into_iter().filter(|(m, ..)| !m.positions.is_empty()).map(|(m, c, _)| (m, c)).collect()
}

/// Un trozo de muro liso, con la textura de la fachada si la tiene.
fn wall(out: &mut Parts, e: &Edge, b: &ImportedBuilding, color: [f32; 3], t: (f32, f32), y: (f32, f32)) {
    match &b.facade {
        Some(f) => palma::sheet(e, out, (f.style, f.tone), t, y),
        None => e.quad(out, color, t.0, t.1, y.0, y.1, WALL_T / 2.0),
    }
}

#[allow(clippy::too_many_arguments)]
fn roof(out: &mut Parts, b: &ImportedBuilding, poly: &[[f32; 2]], edges: &[Edge], detailed: &[Option<Detail>], style: Style, top: f32, detail: ShellDetail, covered: impl Fn(usize) -> bool) {
    let (lo, hi) = bbox(poly);
    let huge = (hi[0] - lo[0]) * (hi[1] - lo[1]) > 400.0;
    let look = b.facade.as_ref().map(|f| (f.style, f.tone));
    if let Some(gable) = gable::over(poly, edges, detailed, look, &style, b.floors, top) {
        for c in gable.pieces(&gable.plan, None) {
            gable.tile(out, &c, false);
        }
        for (ei, e) in edges.iter().enumerate() {
            let mut pen = palma::Pen::new(e, out, look);
            let (wall, miter) = (pen.wall(), detailed[ei].map_or((0.0, 0.0), |d| d.miter));
            gable.close(&mut pen, ei, wall, (0.0, e.len), (true, true), miter, detail != ShellDetail::Far && !covered(ei));
        }
        if detail == ShellDetail::Near {
            for (_, parts) in gable.extras() {
                out.join(&parts);
            }
        }
        return;
    }
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let (w, d) = ((hi[0] - lo[0]).max(0.1), (hi[1] - lo[1]).max(0.1));
    if style.tile_roof && !huge && b.floors >= 2 {
        // Los mismos faldones que la parcela, de una pieza por arista.
        let grown = |kx: f32, kz: f32| -> Vec<[f32; 2]> { poly.iter().map(|p| [c[0] + (p[0] - c[0]) * kx, c[1] + (p[1] - c[1]) * kz]).collect() };
        let eave = grown((w + 0.7) / w, (d + 0.7) / d);
        let ridge = grown((w - 11.0).max(w * 0.3) / w, (d - 8.5).max(d * 0.18) / d);
        let n = poly.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let quad = [[eave[i][0], top + 0.16, eave[i][1]], [ridge[i][0], top + 1.55, ridge[i][1]], [ridge[j][0], top + 1.55, ridge[j][1]], [eave[j][0], top + 0.16, eave[j][1]]];
            out.mesh(style.roof).push_face(&quad);
            if detail != ShellDetail::Far {
                let side = [[eave[i][0], top - 0.05, eave[i][1]], [eave[i][0], top + 0.16, eave[i][1]], [eave[j][0], top + 0.16, eave[j][1]], [eave[j][0], top - 0.05, eave[j][1]]];
                out.mesh(TRIM).push_face(&side);
            }
        }
        out.mesh([style.roof[0] * 0.88, style.roof[1] * 0.85, style.roof[2] * 0.85]).push_polygon_top(&ridge, top + 1.55);
        return;
    }
    let low = b.floors < 2 && style.tile_roof && !huge;
    out.mesh(if low { PAVEMENT } else { style.flat_roof }).push_polygon_top(poly, top + if low { 0.14 } else { 0.16 });
    if detail == ShellDetail::Far {
        return;
    }
    let (h, cap) = if low { (0.5, false) } else { (0.85, true) };
    for (ei, e) in edges.iter().enumerate() {
        if e.len < 0.05 {
            continue;
        }
        match (detailed[ei], look) {
            (Some(k), Some(look)) => palma::parapet(e, out, look, (0.0, e.len), top, h, cap && k.near, k.miter, false, !k.near || covered(ei)),
            _ => e.bx(out, style.facade, 0.0, e.len, top, top + h, -0.14, 0.14),
        }
    }
    // El casetón de la escalera.
    let (rw, rd) = (w * 0.34, d * 0.4);
    if cap && rw > 2.0 && rd > 2.0 {
        let r = [[c[0] - rw / 2.0, c[1] - rd / 2.0], [c[0] + rw / 2.0, c[1] - rd / 2.0], [c[0] + rw / 2.0, c[1] + rd / 2.0], [c[0] - rw / 2.0, c[1] + rd / 2.0]];
        if r.iter().all(|p| point_in_poly(*p, poly)) {
            out.mesh(style.facade).push_polygon_prism(&r, top + 0.16, top + 2.36);
            out.mesh(style.flat_roof).push_polygon_prism(&r, top + 2.36, top + 2.5);
        }
    }
}

/// Material y color de lo que baja del piso bajo a la calle en una cuesta.
pub fn footing_look(facade: Option<(FacadeStyle, FacadeTone)>) -> (&'static str, [f32; 4]) {
    palma::stone(facade)
}

/// Alto del último techo, sin contar la cubierta.
pub fn height_of(b: &ImportedBuilding) -> f32 {
    floor_heights(b).iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::{DetailedFacade, FacadeStyle, FacadeTone};

    fn house(style: Option<FacadeStyle>, floors: u32) -> ImportedBuilding {
        ImportedBuilding {
            reference: "1234567DD7813S_part1".into(),
            floors,
            use_: "1_residential".into(),
            year: Some(1960),
            polygon: vec![[-6.0, -5.0], [6.0, -5.0], [6.0, 5.0], [-6.0, 5.0]],
            facade: style.map(|style| DetailedFacade { style, tone: FacadeTone::Crema, edges: vec![0] }),
        }
    }

    fn triangles(parts: &[(Mesh, [f32; 4])]) -> usize {
        parts.iter().map(|(m, _)| m.triangles()).sum()
    }

    #[test]
    fn each_step_away_is_lighter_and_as_tall() {
        let tall = [Some(FacadeStyle::Palma), Some(FacadeStyle::Balcones), Some(FacadeStyle::Moderna), Some(FacadeStyle::Pueblo), None];
        for (style, floors) in tall.map(|s| (s, 5)).into_iter().chain([(Some(FacadeStyle::Pueblo), 2), (Some(FacadeStyle::Pueblo), 1)]) {
            let b = [house(style, floors)];
            let [near, mid, far] = [ShellDetail::Near, ShellDetail::Mid, ShellDetail::Far].map(|d| shell(1, &b, d, |_, _| false));
            assert!(triangles(&near) >= triangles(&mid) && triangles(&mid) > triangles(&far) && triangles(&far) > 0, "{style:?}");
            for parts in [&near, &mid, &far] {
                let high = parts.iter().flat_map(|(m, _)| &m.positions).map(|p| p[1]).fold(f32::MIN, f32::max);
                assert!((height_of(&b[0])..height_of(&b[0]) + 3.2).contains(&high), "{style:?}: {high}");
                assert!(parts.iter().flat_map(|(m, _)| &m.positions).flatten().all(|v| v.is_finite()));
            }
        }
    }

    /// La pared que tapa el vecino no se dibuja, y los muros miran hacia fuera.
    #[test]
    fn walls_look_outwards_and_covered_ones_are_left_out() {
        let b = [house(Some(FacadeStyle::Moderna), 3)];
        let (all, some) = (shell(1, &b, ShellDetail::Far, |_, _| false), shell(1, &b, ShellDetail::Far, |_, e| e == 1));
        assert_eq!(triangles(&all) - triangles(&some), 2);
        for (m, _) in &all {
            for t in m.indices.chunks_exact(3) {
                let p: Vec<[f32; 3]> = t.iter().map(|i| m.positions[*i as usize]).collect();
                let n = m.normals[t[0] as usize];
                let mid = [(p[0][0] + p[1][0] + p[2][0]) / 3.0, (p[0][2] + p[1][2] + p[2][2]) / 3.0];
                assert!(n[1] > 0.5 || n[0] * mid[0] + n[2] * mid[1] > 0.0, "{n:?} en {mid:?}");
            }
        }
    }
}
