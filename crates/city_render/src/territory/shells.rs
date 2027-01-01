//! Las casas del territorio por fuera, juntas por material ([`city_stream::shell`]).

use super::{chance, linear, Buffer, Layer, Layers, Skin, FACADES};
use bevy::prelude::*;
use city_proto::territory::{Faces, House, Planted, Tree, Wall, WallKind};
use city_proto::{FacadeStyle, FacadeTone};
use city_stream::{footing_look, shell, FacadeMesh as Raw, ShellDetail};

/// Acabado compartido de un material del generador: el tono ya va en los vértices.
fn skin(name: &'static str) -> Skin {
    let family = |n: &'static str| FACADES.into_iter().find(|f| *f == n).map(Skin::Facade);
    let shared = match name {
        n if n.starts_with("palma_revoco") => family("palma_revoco"),
        n if n.starts_with("palma_mamposteria") => family("palma_mamposteria"),
        n if n.starts_with("palma_teja") => family("palma_teja"),
        n if n.starts_with("palma_tablas") => family("palma_tablas"),
        n if n.starts_with("palma_persiana") || n == "palma_enrollable" => family("palma_persiana"),
        n if n.starts_with("palma_toldo") => family("palma_toldo"),
        // El octavo rótulo comparte dibujo con el primero.
        "palma_rotulo_7" => family("palma_rotulo_0"),
        n => family(n),
    };
    shared.unwrap_or(Skin::Plain)
}

fn add(out: &mut Layers, raw: &Raw, color: [f32; 4], base: f32) {
    let b: &mut Buffer = out.of(raw.look.map_or(Skin::Plain, |l| skin(l.name)));
    let first = b.pos.len() as u32;
    for (i, p) in raw.positions.iter().enumerate() {
        let uv = raw.uvs.get(i).copied().unwrap_or_default();
        let tan = raw.tangents.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 1.0]);
        b.vertex([p[0], p[1] + base, p[2]], raw.normals[i], uv, tan, color);
    }
    b.idx.extend(raw.indices.iter().map(|i| first + i));
}

/// Las casas dadas, por fuera.
pub fn houses<'a>(list: impl IntoIterator<Item = &'a House>, detail: ShellDetail) -> Layers {
    let mut out = Layers::default();
    for h in list {
        if let Some(l) = &h.look {
            super::landmarks::draw(&mut out, h, l, detail);
            continue;
        }
        let parts: Vec<_> = h.imported([0.0; 2]).collect();
        for (raw, color) in shell(h.seed(), &parts, detail, |v, e| h.volumes[v].faces.get(e) == Some(&Faces::Neighbour)) {
            add(&mut out, &raw, color, h.base);
        }
    }
    out
}

/// Zócalos: en una cuesta, lo que queda entre el piso bajo y la calle. Van aparte de las casas porque siguen
/// ahí cuando la parcela sustituye a la cáscara: sin ellos la casa flota. `ground` es la altura del suelo.
pub fn footings<'a>(list: impl IntoIterator<Item = &'a House>, ground: impl Fn(f32, f32) -> f32) -> Layers {
    let mut out = Layers::default();
    for h in list {
        footing(&mut out, h, &ground);
    }
    out
}

fn footing(out: &mut Layers, h: &House, ground: impl Fn(f32, f32) -> f32) {
    /// Lo que baja como poco. Donde el suelo queda más hondo, llega hasta él.
    const DEEP_M: f32 = 8.0;
    /// Cada cuánto se mira el suelo a lo largo de una pared, y lo que se mete en él.
    const STEP_M: f32 = 2.0;
    const SUNK_M: f32 = 0.5;
    /// Lo que sale el muro de la línea de la huella.
    const FACE_M: f32 = 0.15;
    let (name, color) = footing_look(h.style.map(|s| (s, h.tone)));
    let b = out.of(skin(name));
    let first = b.pos.len();
    for v in &h.volumes {
        let n = v.outline.len();
        let dir = |i: usize| (Vec2::from(v.outline[(i + 1) % n]) - Vec2::from(v.outline[i % n])).normalize_or(Vec2::X);
        for (i, a) in v.outline.iter().enumerate() {
            if v.faces.get(i) == Some(&Faces::Neighbour) {
                continue;
            }
            let d = dir(i);
            // A ras del muro, y casado con el de al lado en la esquina.
            let miter = |p: Vec2, q: Vec2| (p.perp_dot(q).atan2(p.dot(q)) / 2.0).tan().clamp(-1.0, 1.0) * FACE_M;
            let out = Vec2::new(d.y, -d.x) * FACE_M;
            let (a, c) = (Vec2::from(*a) + out - d * miter(dir(i + n - 1), d), Vec2::from(v.outline[(i + 1) % n]) + out + d * miter(d, dir(i + 1)));
            let steps = (a.distance(c) / STEP_M).ceil().max(1.0) as u32;
            let low = (0..=steps).map(|k| a.lerp(c, k as f32 / steps as f32)).map(|q| ground(q.x, q.y)).fold(f32::MAX, f32::min);
            let deep = DEEP_M.max(h.base - low + SUNK_M);
            let p = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
            // Mismo sentido que las paredes del generador: vista desde fuera.
            b.face(&[p(a, 0.0), p(c, 0.0), p(c, -deep), p(a, -deep)], color);
        }
    }
    // La textura se cuenta desde el piso bajo, como en el muro, para que no se note la junta.
    for p in &mut b.pos[first..] {
        p[1] += h.base;
    }
}

/// Lo que se ve de una tesela desde muy lejos: los bultos de sus casas y, si se le dan, las copas.
pub fn massing(houses_: &[House], trees: &[Planted], ground: impl Fn(f32, f32) -> f32) -> Option<Layer> {
    let mut all = Buffer::default();
    for (skin, b) in houses(houses_, ShellDetail::Far).0 {
        // Sin textura, el revoco se ve como su textura de media; el tono de estas otras ya es el que se ve.
        let k = if matches!(skin, Skin::Plain | Skin::Facade("palma_mares" | "palma_mamposteria" | "palma_teja")) { 1.0 } else { 0.78 };
        let first = all.pos.len() as u32;
        all.pos.extend(b.pos);
        all.nor.extend(b.nor);
        all.uv.extend(b.uv);
        all.tan.extend(b.tan);
        all.col.extend(b.col.iter().map(|c| [c[0] * k, c[1] * k, c[2] * k, 1.0]));
        all.idx.extend(b.idx.iter().map(|i| first + i));
    }
    for t in trees.iter().filter(|t| t.height >= 4.0) {
        let shade = 0.8 + 0.4 * chance(t.seed as u64, 3);
        let (wide, low, c) = match t.kind {
            Tree::Pine => (0.30, 0.42, (0.20, 0.27, 0.14)),
            Tree::Palm => (0.20, 0.72, (0.24, 0.30, 0.16)),
            Tree::Cypress => (0.09, 0.05, (0.13, 0.19, 0.11)),
            Tree::Olive => (0.42, 0.25, (0.34, 0.38, 0.27)),
            Tree::Oak => (0.42, 0.22, (0.17, 0.23, 0.12)),
            Tree::Ficus => (0.40, 0.28, (0.15, 0.24, 0.11)),
            Tree::Plane => (0.36, 0.32, (0.25, 0.33, 0.15)),
        };
        let col = linear(c.0 * shade, c.1 * shade, c.2 * shade);
        let (y, r) = (ground(t.at[0], t.at[1]), t.height * wide);
        let mid = Vec3::new(t.at[0], y + t.height * (low + 1.0) / 2.0, t.at[1]);
        let up = t.height * (1.0 - low) / 2.0;
        let turn = t.seed as f32;
        let ring: Vec<Vec3> = (0..5).map(|k| mid + Vec3::new((turn + k as f32 * 1.2566).cos() * r, 0.0, (turn + k as f32 * 1.2566).sin() * r)).collect();
        for k in 0..5 {
            let (a, b) = (ring[k], ring[(k + 1) % 5]);
            all.face(&[a, mid + Vec3::Y * up, b], col);
            all.face(&[b, mid - Vec3::Y * up, a], col);
        }
    }
    (!all.is_empty()).then(|| Layer { skin: Skin::Plain, mesh: all.mesh() })
}

/// Paredes y cubierta de una casa, para que no se atraviese mientras no está cargada su parcela.
pub fn solid(h: &House) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let (mut points, mut faces) = (Vec::new(), Vec::new());
    // Los contrafuertes y las pilas de los edificios con fachada propia también paran.
    let detail = if h.look.is_some() { ShellDetail::Mid } else { ShellDetail::Far };
    for (_, b) in houses(std::iter::once(h), detail).0 {
        let first = points.len() as u32;
        points.extend(b.pos.iter().map(|p| Vec3::from(*p)));
        faces.extend(b.idx.chunks_exact(3).map(|t| [first + t[0], first + t[1], first + t[2]]));
    }
    (points, faces)
}

/// Los zócalos de una tesela, para chocar: en cuesta quedan al aire.
pub fn solid_footings(list: &[House], ground: impl Fn(f32, f32) -> f32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let (mut points, mut faces) = (Vec::new(), Vec::new());
    for (_, b) in footings(list, ground).0 {
        let first = points.len() as u32;
        points.extend(b.pos.iter().map(|p| Vec3::from(*p)));
        faces.extend(b.idx.chunks_exact(3).map(|t| [first + t[0], first + t[1], first + t[2]]));
    }
    (points, faces)
}

/// Grueso de una tapia (m).
pub const WALL_M: f32 = 0.22;

fn thick(w: &Wall) -> f32 {
    match w.kind {
        WallKind::DryStone => 0.45,
        WallKind::Fence => 0.05,
        WallKind::Plaster | WallKind::Ashlar => WALL_M,
        WallKind::Rubble => 0.36,
    }
}

/// Trozos rectos de una tapia que siguen la cuesta, a escalones de 40 cm: centro, tamaño y giro.
pub fn wall_boxes(w: &Wall, ground: impl Fn(f32, f32) -> f32) -> Vec<(Vec3, Vec3, f32)> {
    let (a, b) = (Vec2::from(w.from), Vec2::from(w.to));
    let long = a.distance(b);
    if long < 0.05 {
        return Vec::new();
    }
    let rise = (ground(b.x, b.y) - ground(a.x, a.y)).abs();
    let n = (long / 6.0).max((rise / 0.4).min(long / 1.2)).ceil().max(1.0) as u32;
    let thick = thick(w);
    (0..n)
        .map(|k| {
            let (p, q) = (a.lerp(b, k as f32 / n as f32), a.lerp(b, (k + 1) as f32 / n as f32));
            let (yp, yq) = (ground(p.x, p.y), ground(q.x, q.y));
            // Enterrada lo justo para que no asome el pie.
            let (lo, hi) = (yp.min(yq) - 0.25, yp.max(yq) + w.height);
            let mid = (p + q) / 2.0;
            (Vec3::new(mid.x, (lo + hi) / 2.0, mid.y), Vec3::new(p.distance(q) + 0.02, hi - lo, thick), -(b.y - a.y).atan2(b.x - a.x))
        })
        .collect()
}

/// Las tapias de una tesela.
pub fn walls(list: &[Wall], ground: impl Fn(f32, f32) -> f32) -> Layers {
    let mut out = Layers::default();
    for (i, w) in list.iter().enumerate() {
        let shade = 0.90 + 0.16 * chance(i as u64, 5);
        // La misma piedra que las casas de pueblo.
        let mut stone = |tone: FacadeTone, y: (f32, f32), thick: f32, shade: f32| {
            let (name, [r, g, b, a]) = footing_look(Some((FacadeStyle::Pueblo, tone)));
            sloped(out.of(skin(name)), w, &ground, y, thick, [r * shade, g * shade, b * shade, a]);
        };
        match w.kind {
            WallKind::Plaster => {
                sloped(out.of(Skin::Facade("palma_revoco")), w, &ground, (-0.4, w.height), thick(w), linear(0.90 * shade, 0.85 * shade, 0.76 * shade));
                sloped(out.of(Skin::Plain), w, &ground, (w.height, w.height + 0.07), thick(w) + 0.10, linear(0.80, 0.74, 0.63));
            }
            WallKind::Rubble => {
                let tone = if chance(i as u64, 6) < 0.6 { FacadeTone::Mamposteria } else { FacadeTone::MamposteriaGris };
                stone(tone, (-0.4, w.height), thick(w), shade);
                stone(FacadeTone::Sillar, (w.height, w.height + 0.09), thick(w) + 0.06, shade * 0.94);
            }
            WallKind::Ashlar => stone(FacadeTone::Sillar, (-0.4, w.height), thick(w), shade),
            WallKind::DryStone => sloped(out.of(Skin::Rock), w, &ground, (-0.4, w.height), thick(w), [0.95 * shade, 0.90 * shade, 0.80 * shade, 1.0]),
            WallKind::Fence => {
                for (center, size, yaw) in wall_boxes(w, &ground) {
                    fence(&mut out, center, size, yaw, w.height);
                }
            }
        }
    }
    out
}

/// Tapia que sube con la cuesta, de `y.0` a `y.1` sobre el suelo, en tramos de 5 m.
fn sloped(b: &mut Buffer, w: &Wall, ground: impl Fn(f32, f32) -> f32, y: (f32, f32), thick: f32, col: [f32; 4]) {
    let (from, to) = (Vec2::from(w.from), Vec2::from(w.to));
    let long = from.distance(to);
    if long < 0.05 {
        return;
    }
    let side = (to - from).perp() / long * thick / 2.0;
    let n = (long / 5.0).ceil() as u32;
    // Los cuatro cantos en cada corte: izquierda abajo y arriba, derecha arriba y abajo.
    let cut = |k: u32| {
        let p = from.lerp(to, k as f32 / n as f32);
        let g = ground(p.x, p.y);
        [(-1.0, y.0), (-1.0, y.1), (1.0, y.1), (1.0, y.0)].map(|(s, h)| Vec3::new(p.x + side.x * s, g + h, p.y + side.y * s))
    };
    for k in 0..n {
        let (p, q) = (cut(k), cut(k + 1));
        for i in 0..3 {
            b.face(&[p[i + 1], q[i + 1], q[i], p[i]], col);
        }
        if k == 0 {
            b.face(&[p[3], p[2], p[1], p[0]], col);
        }
        if k + 1 == n {
            b.face(&[q[0], q[1], q[2], q[3]], col);
        }
    }
}

/// Valla metálica: postes, dos largueros y barrotes.
fn fence(out: &mut Layers, center: Vec3, size: Vec3, yaw: f32, height: f32) {
    let col = linear(0.20, 0.24, 0.22);
    let along = Quat::from_rotation_y(yaw) * Vec3::X;
    let top = center.y + size.y / 2.0;
    let b = out.of(Skin::Plain);
    for y in [top - 0.06, top - height + 0.14] {
        b.block(center.with_y(y), Vec3::new(size.x, 0.05, 0.04), yaw, col);
    }
    let n = (size.x / 2.0).ceil().max(1.0);
    for k in 0..n as u32 {
        let at = center + along * size.x * ((k as f32 + 0.5) / n - 0.5);
        b.block(at, Vec3::new(0.06, size.y, 0.06), yaw, col);
    }
    let bars = (size.x / 0.24) as u32;
    for k in 0..bars {
        let at = center + along * size.x * ((k as f32 + 0.5) / bars as f32 - 0.5);
        b.block(at.with_y(top - height / 2.0), Vec3::new(0.018, height - 0.1, 0.018), yaw, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::territory::Volume;
    use city_proto::{FacadeStyle, FacadeTone};

    fn house() -> House {
        House {
            reference: "1234567DD7813S".into(),
            use_: 0,
            year: 1965,
            style: Some(FacadeStyle::Balcones),
            tone: FacadeTone::Ocre,
            open: true,
            ruin: false,
            twin: 0,
            module: [3, 4],
            base: 21.5,
            look: None,
            volumes: vec![Volume { floors: 4, outline: vec![[50.0, 60.0], [62.0, 60.0], [62.0, 72.0], [50.0, 72.0]], faces: vec![Faces::Street, Faces::Neighbour, Faces::Open, Faces::Neighbour] }],
        }
    }

    #[test]
    fn houses_stand_on_their_base() {
        for detail in [ShellDetail::Near, ShellDetail::Mid, ShellDetail::Far] {
            let mut layers = houses([&house()], detail);
            footing(&mut layers, &house(), |_, _| 21.35);
            let (lo, hi) = layers.0.values().flat_map(|b| &b.pos).fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
            assert!(lo <= 21.6 && (32.0..38.0).contains(&hi), "{detail:?}: de {lo} a {hi}");
            for (skin, b) in &layers.0 {
                assert!([b.nor.len(), b.uv.len(), b.tan.len(), b.col.len()].iter().all(|n| *n == b.pos.len()), "{skin:?}");
            }
        }
    }

    /// De frente, las paredes paran: miran hacia fuera también las del zócalo, que llega justo al piso bajo.
    #[test]
    fn footings_look_outwards() {
        for (style, skin) in [(FacadeStyle::Balcones, "palma_sillar"), (FacadeStyle::Pueblo, "palma_mamposteria")] {
            let h = House { style: Some(style), ..house() };
            let out = footings([&h], |_, _| h.base - 0.15);
            let b = &out.0[&Skin::Facade(skin)];
            for (p, n) in b.pos.iter().zip(&b.nor) {
                assert!((p[0] - 56.0) * n[0] + (p[2] - 66.0) * n[2] > 0.0, "{p:?} {n:?}");
                assert!(p[1] <= h.base + 1e-3);
            }
        }
    }

    /// Con la calle a 20 m por debajo del piso, el zócalo llega hasta ella; por el lado llano se queda como estaba.
    #[test]
    fn footings_reach_the_ground() {
        let h = house();
        let out = footings([&h], |x, _| if x > 61.0 { h.base - 20.0 } else { h.base - 0.15 });
        let low = |near: f32| out.0.values().flat_map(|b| &b.pos).filter(|p| (p[0] - near).abs() < 0.3).fold(f32::MAX, |m, p| m.min(p[1]));
        assert!(low(62.0) < h.base - 20.0, "{}", low(62.0));
        let flat = footings([&h], |_, _| h.base - 0.15);
        let lowest = flat.0.values().flat_map(|b| &b.pos).fold(f32::MAX, |m, p| m.min(p[1]));
        assert!((lowest - (h.base - 8.0)).abs() < 1e-3, "{lowest}");
    }

    #[test]
    fn walls_follow_the_slope() {
        let w = Wall { kind: WallKind::Plaster, height: 2.0, from: [0.0, 0.0], to: [18.0, 0.0] };
        let boxes = wall_boxes(&w, |x, _| x * 0.1);
        assert_eq!(boxes.len(), 5);
        for (c, s, _) in &boxes {
            assert!(c.y + s.y / 2.0 >= (c.x + s.x / 2.0) * 0.1 + 1.99 && c.y - s.y / 2.0 <= (c.x - s.x / 2.0) * 0.1);
        }
        // Lo que se ve va seguido, sin escalones, y mira hacia fuera.
        let mut b = Buffer::default();
        sloped(&mut b, &w, |x, _| x * 0.1, (-0.4, 2.0), 0.4, [1.0; 4]);
        for (p, n) in b.pos.iter().zip(&b.nor) {
            let h = p[1] - p[0] * 0.1;
            assert!((h + 0.4).abs() < 1e-3 || (h - 2.0).abs() < 1e-3, "{p:?}");
            assert!(n[1] > 0.9 || n[2] * p[2] > 0.0 || (n[0] * (p[0] - 9.0) > 0.0 && n[0].abs() > 0.9), "{p:?} {n:?}");
        }
    }
}
