//! Suelo de los parques y de la mediana: hierba que clarea junto a los caminos y al pie de los
//! árboles, y briznas sueltas cerca de la cámara.

use super::*;
use crate::lawn::LawnGround;
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use std::sync::Arc;

type P = (f32, f32);

/// Un parque de la ciudad ([`city_proto::city::Piece::Park`]).
pub(super) struct Park {
    /// Borde de lo ajardinado (x0, z0, x1, z1), con la tierra de los setos.
    pub ground: Rect,
    pub lawns: Vec<Rect>,
    /// Paseo embaldosado (x inicial y final): debajo no hace falta suelo.
    pub promenade: Option<[f32; 2]>,
    pub paths: Vec<Vec<Vec2>>,
    pub path_width: f32,
    pub no_grass: Vec<Rect>,
    /// Calvas de tierra: centro y radios.
    pub bald: Vec<[f32; 4]>,
    /// Donde el riego no llega: centro y radio.
    pub dry: Vec<[f32; 3]>,
}

const TOP_Y: f32 = 0.006;
/// Separación entre puntos de la malla del suelo.
const STEP_M: f32 = 0.4;

fn within([x0, z0, x1, z1]: Rect, p: Vec2) -> bool {
    (x0..x1).contains(&p.x) && (z0..z1).contains(&p.y)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Azar suave entre -1 y 1, con manchas de `size` metros.
fn noise(p: Vec2, size: f32, seed: u32) -> f32 {
    let q = p / size;
    let (i, f) = (q.floor(), q - q.floor());
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let at = |dx: f32, dy: f32| Rng::at(i + Vec2::new(dx, dy), seed).next();
    let (a, b) = (at(0.0, 0.0).lerp(at(1.0, 0.0), f.x), at(0.0, 1.0).lerp(at(1.0, 1.0), f.x));
    a.lerp(b, f.y) * 2.0 - 1.0
}

/// Números estables en [0, 1): el parque sale igual en cada partida.
struct Rng(u32);

impl Rng {
    fn at(p: Vec2, seed: u32) -> Self {
        Self((p.x as i32 as u32).wrapping_mul(0x9e37_79b1) ^ (p.y as i32 as u32).wrapping_mul(0x85eb_ca77) ^ seed.wrapping_mul(0xc2b2_ae3d))
    }

    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        let mut x = self.0;
        x = (x ^ (x >> 16)).wrapping_mul(0x21f0_aaad);
        x = (x ^ (x >> 15)).wrapping_mul(0x735a_2d97);
        ((x ^ (x >> 15)) >> 8) as f32 / (1 << 24) as f32
    }

    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

impl Park {
    /// Metros hasta el borde del camino más cercano; negativo si se pisa.
    fn to_path(&self, p: Vec2) -> f32 {
        let legs = self.paths.iter().flat_map(|w| w.windows(2));
        legs.map(|w| city_sim::layout::to_segment(p, w[0], w[1])).fold(f32::MAX, f32::min) - self.path_width / 2.0
    }

    /// Metros que falta para salir del césped; negativo si ya se está fuera.
    fn inside_lawn(&self, p: Vec2) -> f32 {
        self.lawns.iter().map(|[x0, z0, x1, z1]| (p.x - x0).min(x1 - p.x).min(p.y - z0).min(z1 - p.y)).fold(f32::MIN, f32::max)
    }

    /// Cuánta tierra asoma en `p` (0..1).
    fn bareness(&self, p: Vec2, trees: &[P]) -> f32 {
        let n = 0.6 * noise(p, 2.6, 1) + 0.4 * noise(p, 0.9, 2);
        let edge = smooth(0.35, -0.10, self.inside_lawn(p) + 0.25 * n);
        let trodden = 0.62 * smooth(0.75, 0.0, self.to_path(p) + 0.45 * n);
        let shade = trees.iter().map(|t| Vec2::from(*t).distance(p)).fold(f32::MAX, f32::min);
        let shade = 0.85 * smooth(3.4, 1.5, shade + 0.9 * n);
        let bald = self
            .bald
            .iter()
            .map(|[x, z, rx, rz]| smooth(-0.22, 0.30, 1.0 - ((p.x - x) / rx).hypot((p.y - z) / rz) + 0.42 * n))
            .fold(0.0, f32::max);
        let sparse = 0.42 * smooth(0.25, 0.75, noise(p, 5.5, 3) * 0.7 + n * 0.4);
        edge.max(trodden).max(shade).max(bald).max(sparse)
    }

    fn dryness(&self, p: Vec2) -> f32 {
        let n = 0.6 * noise(p, 7.0, 4) + 0.4 * noise(p, 2.2, 5);
        let spot = self.dry.iter().map(|[x, z, r]| smooth(1.1, 0.3, p.distance(Vec2::new(*x, *z)) / r + 0.35 * n)).fold(0.0, f32::max);
        (0.16 + 0.26 * n).max(0.75 * spot).clamp(0.0, 1.0)
    }

    /// Altura de una brizna en `p`, si ahí crece. La máquina no llega al borde.
    fn blade_height(&self, p: Vec2, trees: &[P], r: &mut Rng) -> Option<f32> {
        let border = self.to_path(p);
        if border < 0.0 || self.no_grass.iter().any(|a| within(*a, p)) || r.next() < self.bareness(p, trees) * 1.7 - 0.25 {
            return None;
        }
        Some(0.034 + 0.030 * smooth(0.16, 0.02, border) + 0.010 * noise(p, 1.3, 8))
    }
}

/// Rejilla del suelo del parque con lo gastado de cada punto en el color.
fn ground_mesh(park: &Park, trees: &[P]) -> Mesh {
    let [x0, z0, x1, z1] = park.ground;
    let (nx, nz) = (((x1 - x0) / STEP_M).ceil() as u32, ((z1 - z0) / STEP_M).ceil() as u32);
    let (mut pos, mut col, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for j in 0..=nz {
        for i in 0..=nx {
            let p = Vec2::new(x0 + (x1 - x0) * i as f32 / nx as f32, z0 + (z1 - z0) * j as f32 / nz as f32);
            pos.push([p.x, TOP_Y, p.y]);
            uv.push([p.x, p.y]);
            col.push([park.bareness(p, trees), park.dryness(p), 0.5 + 0.5 * noise(p, 3.1, 6), 1.0]);
            let cell = x0 + (x1 - x0) * (i as f32 + 0.5) / nx as f32;
            if i < nx && j < nz && !park.promenade.is_some_and(|w| (w[0]..w[1]).contains(&cell)) {
                let (a, b) = (j * (nx + 1) + i, (j + 1) * (nx + 1) + i);
                idx.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// Un trozo de césped con briznas, en metros.
const PATCH_M: f32 = 4.0;
/// Briznas por metro cuadrado donde la hierba está entera.
const BLADES_M2: f32 = 170.0;

/// Briznas de un cuadro: cada una es un triángulo que nace en el suelo.
#[derive(Default)]
struct Blades {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
}

impl Blades {
    /// `tall` es la altura media y `dry`, lo pajiza que sale.
    fn push(&mut self, r: &mut Rng, root: Vec3, tall: f32, dry: f32) {
        let a = r.range(0.0, std::f32::consts::TAU);
        let side = Vec3::new(a.cos(), 0.0, a.sin()) * r.range(0.0035, 0.0060);
        let lean = r.range(0.0, std::f32::consts::TAU);
        let lean = Vec3::new(lean.cos(), 0.0, lean.sin()) * r.range(0.2, 0.9);
        let tip = root + (Vec3::Y + lean) * tall * r.range(0.6, 1.25);
        let straw = r.next() < 0.05 + 0.40 * dry;
        let (green, straw_c) = (Vec3::new(0.058, 0.082, 0.020), Vec3::new(0.21, 0.165, 0.080));
        let c = if straw { straw_c } else { green * Vec3::new(1.0 + 0.8 * dry, 1.0 + 0.3 * dry, 1.0) } * r.range(0.75, 1.30);
        let n = (Vec3::Y + lean * 0.25).normalize().to_array();
        for (p, light) in [(root - side, 0.45), (root + side, 0.45), (tip, 1.25)] {
            self.pos.push(p.to_array());
            self.nor.push(n);
            self.col.push((c * light).extend(1.0).to_array());
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
    }
}

/// Pone un cuadro de briznas alrededor de `center`.
fn patch(b: &mut Builder, mesh: Handle<Mesh>, center: Vec3, material: &Handle<StandardMaterial>) {
    let grass = city_proto::data::detail().grass;
    b.commands.spawn((
        PlazaPiece,
        Mesh3d(mesh),
        MeshMaterial3d(material.clone()),
        Transform::from_translation(center),
        NotShadowCaster,
        VisibilityRange { start_margin: 0.0..0.0, end_margin: grass.from..grass.to, use_aabb: false },
    ));
}

/// Se ven por las dos caras, pero siempre con la luz de arriba, como el suelo.
fn blade_material(b: &mut Builder) -> Handle<StandardMaterial> {
    b.materials.add(StandardMaterial { perceptual_roughness: 0.75, reflectance: 0.25, cull_mode: None, ..default() })
}

/// Suelo del parque. Va después de plantar: la tierra asoma al pie de los
/// árboles.
pub(super) fn park(b: &mut Builder, park: Park) {
    let trees: Vec<P> = b.trees.iter().copied().filter(|t| within(park.ground, Vec2::from(*t))).collect();
    let (park, trees) = (Arc::new(park), Arc::new(trees));
    let (plan, feet, holes) = (park.clone(), trees.clone(), b.openings.clone());
    let mesh = b.brew(move |city| {
        let flat = ground_mesh(&plan, &feet);
        match &city.relief {
            Some(relief) => crate::drape::drape(&flat, Transform::default(), relief, &holes),
            None => flat,
        }
    });
    b.commands.spawn((PlazaPiece, LawnGround, Mesh3d(mesh), Transform::default()));

    let material = blade_material(b);
    for [x0, z0, x1, z1] in park.lawns.iter().copied() {
        let (nx, nz) = (((x1 - x0) / PATCH_M).round() as i32, ((z1 - z0) / PATCH_M).round() as i32);
        let size = Vec2::new((x1 - x0) / nx as f32, (z1 - z0) / nz as f32);
        for (i, j) in (0..nx).flat_map(|i| (0..nz).map(move |j| (i, j))) {
            let corner = Vec2::new(x0, z0) + size * Vec2::new(i as f32, j as f32);
            let center = corner + size / 2.0;
            let base = b.city.ground(center.x, center.y);
            // Donde no hay más que camino o tierra no se pone nada.
            let grows = |p: Vec2| park.to_path(p) >= 0.0 && !park.no_grass.iter().any(|a| within(*a, p));
            if !(0..=8).flat_map(|i| (0..=8).map(move |j| Vec2::new(i as f32, j as f32) / 8.0)).any(|k| grows(corner + size * k)) {
                continue;
            }
            let (plan, feet) = (park.clone(), trees.clone());
            let mesh = b.brew(move |city| {
                let mut r = Rng::at(corner, 7);
                let mut blades = Blades::default();
                for _ in 0..(size.x * size.y * BLADES_M2) as usize {
                    let p = corner + size * Vec2::new(r.next(), r.next());
                    if let Some(tall) = plan.blade_height(p, &feet, &mut r) {
                        let at = p - center;
                        blades.push(&mut r, Vec3::new(at.x, city.ground(p.x, p.y) - base, at.y), tall, plan.dryness(p));
                    }
                }
                blades.mesh()
            });
            patch(b, mesh, Vec3::new(center.x, base + TOP_Y, center.y), &material);
        }
    }
}

/// Césped de un tramo de mediana: malla ya recortada y su eje de briznas.
pub(super) fn strip(b: &mut Builder, mesh: Mesh, axis: impl Fn(f32, f32) -> P + Clone + Send + 'static, (x0, x1): (f32, f32), half: f32, y: f32) {
    let (mesh, tf) = b.on_slope(mesh, Transform::default());
    let mesh = b.meshes.add(mesh);
    b.commands.spawn((PlazaPiece, LawnGround, Mesh3d(mesh), tf));
    let material = blade_material(b);
    let n = ((x1 - x0) / PATCH_M).ceil() as i32;
    let step = (x1 - x0) / n as f32;
    for i in 0..n {
        let from = x0 + step * i as f32;
        let center = Vec2::from(axis(from + step / 2.0, 0.0));
        let base = b.city.ground(center.x, center.y);
        let axis = axis.clone();
        let mesh = b.brew(move |city| {
            let mut r = Rng::at(center, 9);
            let mut blades = Blades::default();
            for _ in 0..(step * half * 2.0 * BLADES_M2) as usize {
                let at = Vec2::from(axis(from + step * r.next(), r.range(-half, half)));
                let p = at - center;
                let tall = r.range(0.035, 0.060);
                blades.push(&mut r, Vec3::new(p.x, city.ground(at.x, at.y) - base, p.y), tall, 0.2);
            }
            blades.mesh()
        });
        patch(b, mesh, Vec3::new(center.x, base + y, center.y), &material);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAWNS: [Rect; 2] = [[381.0, 14.0, 401.0, 96.0], [411.0, 14.0, 423.0, 96.0]];

    fn sample() -> Park {
        let paths = vec![vec![Vec2::new(381.0, 50.0), Vec2::new(392.0, 52.5), Vec2::new(406.0, 51.0)]];
        Park { ground: [378.0, 12.6, 424.9, 100.0], lawns: LAWNS.to_vec(), promenade: Some([401.4, 410.6]), paths, path_width: 2.4, no_grass: vec![], bald: vec![[390.5, 81.0, 7.5, 9.0]], dry: vec![] }
    }

    #[test]
    fn grass_wears_out_where_people_step_and_nothing_grows_on_the_paths() {
        let park = sample();
        let trees = [(391.0, 20.0)];
        let path = park.paths[0][1];
        assert!(park.to_path(path) < -1.0);
        let mut r = Rng::at(path, 1);
        assert!((0..50).all(|_| park.blade_height(path, &trees, &mut r).is_none()));
        assert!(park.bareness(Vec2::new(391.6, 20.0), &trees) > 0.7, "tierra al pie del árbol");
        assert!(park.bareness(Vec2::new(390.5, 81.0), &trees) > 0.9, "calva");
        assert!(park.bareness(Vec2::new(379.0, 50.0), &trees) > 0.9, "fuera del césped");
        let (mut green, mut all) = (0, 0);
        for i in 0..40 {
            for j in 0..160 {
                all += 1;
                green += (park.bareness(Vec2::new(381.25 + i as f32 * 0.5, 14.25 + j as f32 * 0.5), &trees) < 0.4) as u32;
            }
        }
        assert!(green * 10 > all * 5, "debe quedar césped: {green}/{all}");
    }

    #[test]
    fn the_ground_looks_up_and_leaves_the_promenade_out() {
        let mesh = ground_mesh(&sample(), &[]);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let idx: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for t in idx.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(pos[i]));
            assert!((b - a).cross(c - a).y > 0.0);
            let x = (a.x + b.x + c.x) / 3.0;
            assert!(!(402.0..410.0).contains(&x));
        }
    }
}
