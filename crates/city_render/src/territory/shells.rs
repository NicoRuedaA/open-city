//! Las casas del territorio por fuera, juntas por material ([`city_stream::shell`]).

use super::{chance, linear, Buffer, Layer, Layers, Skin, FACADES};
use bevy::prelude::*;
use city_proto::territory::{Faces, House, Planted, Tree, Wall, WallKind};
use city_stream::{shell, FacadeMesh as Raw, ShellDetail};

/// Acabado compartido de un material del generador: el tono ya va en los vértices.
fn skin(raw: &Raw) -> Skin {
    let Some(look) = raw.look else { return Skin::Plain };
    let family = |n: &'static str| FACADES.into_iter().find(|f| *f == n).map(Skin::Facade);
    let shared = match look.name {
        n if n.starts_with("palma_revoco") => family("palma_revoco"),
        n if n.starts_with("palma_persiana") || n == "palma_enrollable" => family("palma_persiana"),
        n if n.starts_with("palma_toldo") => family("palma_toldo"),
        // El octavo rótulo comparte dibujo con el primero.
        "palma_rotulo_7" => family("palma_rotulo_0"),
        n => family(n),
    };
    shared.unwrap_or(Skin::Plain)
}

fn add(out: &mut Layers, raw: &Raw, color: [f32; 4], base: f32) {
    let b: &mut Buffer = out.of(skin(raw));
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
        if detail != ShellDetail::Far {
            footing(&mut out, h);
        }
    }
    out
}

/// Zócalo: en una cuesta, lo que queda entre el piso bajo y la calle.
fn footing(out: &mut Layers, h: &House) {
    const DEEP_M: f32 = 4.0;
    let b = out.of(Skin::Facade("palma_sillar"));
    for v in &h.volumes {
        for (i, a) in v.outline.iter().enumerate() {
            if v.faces.get(i) == Some(&Faces::Neighbour) {
                continue;
            }
            let c = v.outline[(i + 1) % v.outline.len()];
            let p = |q: [f32; 2], y: f32| Vec3::new(q[0], h.base + y, q[1]);
            // Mismo sentido que las paredes del generador: vista desde fuera.
            b.face(&[p(*a, 0.02), p(c, 0.02), p(c, -DEEP_M), p(*a, -DEEP_M)], linear(0.76, 0.72, 0.65));
        }
    }
}

/// Lo que se ve de una tesela desde muy lejos: los bultos de sus casas y, si se le dan, las copas.
pub fn massing(houses_: &[House], trees: &[Planted], ground: impl Fn(f32, f32) -> f32) -> Option<Layer> {
    let mut all = Buffer::default();
    for (skin, b) in houses(houses_, ShellDetail::Far).0 {
        // Sin textura, el revoco se ve como su textura de media.
        let k = if skin == Skin::Plain { 1.0 } else { 0.78 };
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
    // El zócalo también para: en cuesta queda al aire.
    let mut low = Layers::default();
    footing(&mut low, h);
    for (_, b) in low.0 {
        let first = points.len() as u32;
        points.extend(b.pos.iter().map(|p| Vec3::from(*p)));
        faces.extend(b.idx.chunks_exact(3).map(|t| [first + t[0], first + t[1], first + t[2]]));
    }
    (points, faces)
}

/// Grueso de una tapia (m).
pub const WALL_M: f32 = 0.22;

/// Trozos rectos de una tapia que siguen la cuesta: centro, tamaño y giro.
pub fn wall_boxes(w: &Wall, ground: impl Fn(f32, f32) -> f32) -> Vec<(Vec3, Vec3, f32)> {
    let (a, b) = (Vec2::from(w.from), Vec2::from(w.to));
    let long = a.distance(b);
    if long < 0.05 {
        return Vec::new();
    }
    let n = (long / 6.0).ceil().max(1.0) as u32;
    let thick = if w.kind == WallKind::DryStone { 0.45 } else if w.kind == WallKind::Fence { 0.05 } else { WALL_M };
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
        for (center, size, yaw) in wall_boxes(w, &ground) {
            match w.kind {
                WallKind::Plaster => {
                    out.of(Skin::Facade("palma_revoco")).block(center, size, yaw, linear(0.90 * shade, 0.85 * shade, 0.76 * shade));
                    let cap = Vec3::new(size.x, 0.07, size.z + 0.10);
                    out.of(Skin::Plain).block(center + Vec3::Y * (size.y / 2.0 + 0.03), cap, yaw, linear(0.80, 0.74, 0.63));
                }
                WallKind::DryStone => out.of(Skin::Rock).block(center, size, yaw, [0.95 * shade, 0.90 * shade, 0.80 * shade, 1.0]),
                WallKind::Fence => fence(&mut out, center, size, yaw, w.height),
            }
        }
    }
    out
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
            let layers = houses([&house()], detail);
            let (lo, hi) = layers.0.values().flat_map(|b| &b.pos).fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
            assert!(lo <= 21.6 && (32.0..38.0).contains(&hi), "{detail:?}: de {lo} a {hi}");
            for (skin, b) in &layers.0 {
                assert!([b.nor.len(), b.uv.len(), b.tan.len(), b.col.len()].iter().all(|n| *n == b.pos.len()), "{skin:?}");
            }
        }
    }

    /// De frente, las paredes paran: miran hacia fuera también las del zócalo.
    #[test]
    fn footings_look_outwards() {
        let mut out = Layers::default();
        footing(&mut out, &house());
        let b = &out.0[&Skin::Facade("palma_sillar")];
        for (p, n) in b.pos.iter().zip(&b.nor) {
            assert!((p[0] - 56.0) * n[0] + (p[2] - 66.0) * n[2] > 0.0, "{p:?} {n:?}");
        }
    }

    #[test]
    fn walls_follow_the_slope() {
        let w = Wall { kind: WallKind::Plaster, height: 2.0, from: [0.0, 0.0], to: [18.0, 0.0] };
        let boxes = wall_boxes(&w, |x, _| x * 0.1);
        assert_eq!(boxes.len(), 3);
        for (c, s, _) in &boxes {
            assert!(c.y + s.y / 2.0 >= (c.x + s.x / 2.0) * 0.1 + 1.99 && c.y - s.y / 2.0 <= (c.x - s.x / 2.0) * 0.1);
        }
    }
}
