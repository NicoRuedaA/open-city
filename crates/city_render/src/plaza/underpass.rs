//! Pasos inferiores ([`city_proto::underpass`]): calzada, muros, techo, barrera, rayas y luces. Las
//! piezas son las mismas que usa la física.

use super::*;
use city_proto::underpass::{Part, Tunnel};
use std::collections::BTreeMap;

/// La calzada se dibuja un bordillo por debajo de donde se pisa, como en las calles de arriba
/// (`streets`), y la pintura, encima.
const ROAD_DROP_M: f32 = 0.06;
const PAINT_DROP_M: f32 = 0.052;
/// Metros entre luces.
const LIGHTS_M: f32 = 15.0;

#[derive(Default)]
pub(super) struct Sheet {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Sheet {
    /// Cara de cuatro esquinas que mira hacia el lado contrario a `inside`. La textura va en metros de
    /// mundo: `tile` por vuelta.
    pub(super) fn face(&mut self, mut p: [Vec3; 4], inside: Vec3, tile: f32) {
        let mut n = (p[2] - p[0]).cross(p[3] - p[1]);
        if n.length_squared() < 1e-9 {
            return;
        }
        if n.dot((p[0] + p[2]) / 2.0 - inside) < 0.0 {
            p.reverse();
            n = -n;
        }
        let n = n.normalize();
        let (u, v) = if n.y.abs() > 0.7 { (Vec3::X, Vec3::Z) } else { (Vec3::Y.cross(n).normalize(), Vec3::NEG_Y) };
        let base = self.pos.len() as u32;
        for q in p {
            self.pos.push(q.to_array());
            self.nor.push(n.to_array());
            self.uv.push([q.dot(u) / tile, q.dot(v) / tile]);
        }
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    pub(super) fn spawn(self, b: &mut Builder, name: &str, material: Handle<StandardMaterial>) {
        if self.pos.is_empty() {
            return;
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        mesh.insert_indices(Indices::U32(self.idx));
        let mesh = mesh.with_generated_tangents().expect("malla con normales y UV");
        b.commands.spawn((PlazaPiece, Name::new(name.to_owned()), Mesh3d(b.meshes.add(mesh)), MeshMaterial3d(material), Transform::default()));
    }
}

/// Qué se ve de cada pieza: el mismo material para las que van juntas.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Skin {
    /// Al aire se moja; bajo techo, no.
    Road { dry: bool },
    Walkway,
    Wall,
    Light,
    Barrier,
}

fn skin(part: Part, dry: bool) -> (Skin, f32) {
    match part {
        Part::Floor => (Skin::Road { dry }, 8.0),
        Part::Walkway => (Skin::Walkway, 3.2),
        Part::Wall | Part::RampWall | Part::Front => (Skin::Wall, 4.0),
        Part::Roof => (Skin::Light, 4.0),
        Part::Barrier => (Skin::Barrier, 4.0),
    }
}

pub(super) fn underpasses(b: &mut Builder) {
    let city = b.city;
    let by_hand = city.file.underpasses.len();
    for (n, tunnel) in city.tunnels.iter().enumerate() {
        let surface = |x: f32, z: f32| city.surface(x, z);
        let mut sheets: BTreeMap<Skin, Sheet> = BTreeMap::new();
        for s in tunnel.solids(surface) {
            let c = s.corners.map(Vec3::from);
            let middle = c.iter().sum::<Vec3>() / 8.0;
            let dry = tunnel.dip(middle.x, middle.z).is_some_and(|d| d.ceiling.is_some());
            let (skin, tile) = skin(s.part, dry);
            let sheet = sheets.entry(skin).or_default();
            if s.part == Part::Floor {
                sheet.face([c[4], c[5], c[6], c[7]].map(|p| p - Vec3::Y * ROAD_DROP_M), middle, tile);
                continue;
            }
            for f in [[4, 5, 6, 7], [0, 1, 2, 3], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]] {
                sheet.face(f.map(|i| c[i]), middle, tile);
            }
        }
        // Los carriles que pasan por él, para pintar la raya entre ellos.
        let below = city.zones.iter().filter_map(|z| z.streets.as_ref()).flat_map(|m| &m.streets).find(|s| s.below);
        let lanes: &[f32] = below.map_or(&[], |s| &s.lanes);
        // De un sentido o con carriles distintos en cada uno: sus rayas, vistas desde el eje del paso.
        let own = below.filter(|s| !s.is_even()).map(|s| {
            let ends = city.zones.iter().filter_map(|z| z.streets.as_ref()).find(|m| m.streets.contains(s)).and_then(|m| Some([m.nodes[m.node(s.through.first()?)?].at, m.nodes[m.node(s.through.last()?)?].at]));
            let axis = &tunnel.plan.axis;
            let (from, to) = (axis[0], axis[axis.len() - 1]);
            let with = ends.is_none_or(|[a, b]| (b[0] - a[0]) * (to[0] - from[0]) + (b[1] - a[1]) * (to[1] - from[1]) >= 0.0);
            super::streets::lane_lines(s).into_iter().map(|(off, solid)| (if with { off } else { -off }, solid)).collect::<Vec<_>>()
        });
        // Los del municipio son de un solo sentido, con dos carriles y sin barrera en medio.
        let paint = if n < by_hand { paint(tunnel, lanes, own.as_deref(), true) } else { paint(tunnel, &[0.0, 0.0], None, false) };
        paint.spawn(b, "rayas del paso inferior", b.pal.pintura[0].clone());
        let concrete = tex_mat(b.materials, b.assets, "acera_gris", Vec2::splat(0.5), Color::srgb(0.80, 0.79, 0.77));
        let ceiling = mat(b.materials, 0.72, 0.72, 0.70, 0.9);
        let dry_road = ktx_mat(b.materials, b.assets, "asfalto", 1.0, Color::srgb(0.88, 0.88, 0.89));
        for (skin, sheet) in sheets {
            let (name, material) = match skin {
                Skin::Road { dry: false } => ("rampa", b.pal.asfalto.clone()),
                Skin::Road { dry: true } => ("calzada del paso inferior", dry_road.clone()),
                Skin::Walkway => ("acera de servicio", b.pal.baldosa.clone()),
                Skin::Wall | Skin::Barrier => ("muros del paso inferior", concrete.clone()),
                Skin::Light => ("techo del paso inferior", ceiling.clone()),
            };
            sheet.spawn(b, name, material);
        }
        lights(b, tunnel, tunnel.plan.clearance);
    }
}

/// Franja del suelo entre dos distancias al eje, de `from` a `to` metros de cada tramo.
fn strip(sheet: &mut Sheet, t: &Tunnel, i: usize, [a, b]: [f32; 2], [from, to]: [f32; 2]) {
    let [y0, y1] = [i, i + 1].map(|k| t.plan.axis[k][2] - PAINT_DROP_M);
    let at = |off: f32, s: f32| {
        let (p, q) = (Vec2::from(t.edge(i, off)), Vec2::from(t.edge(i + 1, off)));
        let c = p.lerp(q, s);
        Vec3::new(c.x, y0 + (y1 - y0) * s, c.y)
    };
    let p = [at(a, from), at(b, from), at(b, to), at(a, to)];
    sheet.face(p, p[0] - Vec3::Y, 3.0);
}

/// Bordes de la calzada, línea junto a la barrera y raya discontinua entre los dos carriles.
/// `own`: rayas de una calle con carriles distintos en cada sentido, en vez de las de siempre.
fn paint(t: &Tunnel, lanes: &[f32], own: Option<&[(f32, bool)]>, middle: bool) -> Sheet {
    let mut out = Sheet::default();
    let edge = t.plan.half_width - t.plan.walkway - 0.25;
    for i in t.sections() {
        let ([x0, z0, _], [x1, z1, _]) = (t.plan.axis[i], t.plan.axis[i + 1]);
        let len = (x1 - x0).hypot(z1 - z0);
        if let Some(own) = own {
            for (off, solid) in own.iter().copied().chain([(-edge, true), (edge, true)]) {
                let (step, long) = if solid { (len, len) } else { (5.5, 2.0) };
                let mut s = if solid { 0.0 } else { 1.0 };
                while s + long <= len {
                    strip(&mut out, t, i, [off - 0.06, off + 0.06], [s / len, (s + long) / len]);
                    s += step;
                }
            }
            continue;
        }
        for side in [-1.0f32, 1.0] {
            for off in [edge, 0.75].into_iter().take(1 + middle as usize) {
                strip(&mut out, t, i, [side * off - 0.06, side * off + 0.06], [0.0, 1.0]);
            }
            for w in lanes.windows(2) {
                let off = side * (w[0] + w[1]) / 2.0;
                let mut s = 1.0;
                while s + 2.0 < len {
                    strip(&mut out, t, i, [off - 0.06, off + 0.06], [s / len, (s + 2.0) / len]);
                    s += 5.5;
                }
            }
        }
    }
    out
}

/// Dos filas de luminarias en el techo, siempre encendidas, y la luz que dan.
fn lights(b: &mut Builder, t: &Tunnel, clearance: f32) {
    let glow = b.materials.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(9000.0, 8500.0, 7600.0), ..default() });
    let mut lamps = Sheet::default();
    let mut along = LIGHTS_M / 2.0;
    for i in t.sections().filter(|i| t.is_covered(*i)) {
        let (a, c) = (Vec3::from(t.plan.axis[i]), Vec3::from(t.plan.axis[i + 1]));
        let at = |p: Vec3| Vec3::new(p.x, p.z + clearance, p.y);
        let (a, c) = (at(a), at(c));
        let len = a.distance(c);
        let dir = (c - a) / len;
        let right = dir.cross(Vec3::Y).normalize();
        while along < len {
            let p = a + dir * along;
            for side in [-1.0f32, 1.0] {
                let q = p + right * side * t.plan.half_width * 0.5 - Vec3::Y * 0.02;
                let corners = [dir * -1.1 - right * 0.14, dir * 1.1 - right * 0.14, dir * 1.1 + right * 0.14, dir * -1.1 + right * 0.14].map(|d| q + d);
                lamps.face(corners, q + Vec3::Y, 1.0);
            }
            b.commands.spawn((
                PlazaPiece,
                Name::new("luz del paso inferior"),
                PointLight { color: Color::srgb(1.0, 0.96, 0.88), intensity: 700_000.0, range: 22.0, radius: 0.3, shadow_maps_enabled: false, ..default() },
                Transform::from_translation(p - Vec3::Y * 0.6),
            ));
            along += LIGHTS_M;
        }
        along -= len;
    }
    lamps.spawn(b, "luminarias del paso inferior", glow);
}
