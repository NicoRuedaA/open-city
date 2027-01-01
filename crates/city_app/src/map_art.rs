//! El dibujo del minimapa, pintado al arrancar con los ficheros de la ciudad: calzadas, aceras,
//! parques, vías y tejados vistos desde arriba, con los mismos colores en todas las ciudades.

use bevy::asset::RenderAssetUsages;
use bevy::image::Image;
use bevy::math::Vec2;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use city_proto::city::{City, Finish, Piece, Rect};
use city_proto::{ManifestSource, ParcelManifest};
use city_sim::layout::{footprint, inside, to_segment, Layout, POND_HALF};
use city_types::{district_street_cells, RoadKind, DISTRICT_SIZE_M, MODULE_SIZE_M, SIDEWALK_WIDTH_M};

/// Píxeles por metro.
const SCALE: f32 = 3.0;
/// Lado más largo del dibujo (píxeles): el de una ciudad grande lleva menos por metro.
const MAX_SIDE: f32 = 4096.0;

type Rgb = [u8; 3];
const ROAD: Rgb = [12, 12, 12];
const WALK: Rgb = [146, 146, 146];
const LAWN: Rgb = [58, 104, 44];
const PARK: Rgb = [46, 118, 44];
const WILD: Rgb = [86, 104, 48];
const ROOF: Rgb = [244, 244, 238];
const EDGE: Rgb = [176, 176, 170];
const WATER: Rgb = [74, 132, 168];
const RAIL: Rgb = [104, 84, 66];
const SAND: Rgb = [206, 190, 146];

struct Canvas {
    scale: f32,
    area: Rect,
    size: [usize; 2],
    pixels: Vec<Rgb>,
}

impl Canvas {
    fn new(area: Rect) -> Self {
        let scale = SCALE.min(MAX_SIDE / (area[2] - area[0]).max(area[3] - area[1]));
        let size = [((area[2] - area[0]) * scale) as usize, ((area[3] - area[1]) * scale) as usize];
        Self { scale, area, size, pixels: vec![WILD; size[0] * size[1]] }
    }

    /// El color de un punto, si cae en el dibujo.
    fn at(&self, p: Vec2) -> Option<Rgb> {
        let q = (p - Vec2::new(self.area[0], self.area[1])) * self.scale;
        (q.x >= 0.0 && q.y >= 0.0 && q.x < self.size[0] as f32 && q.y < self.size[1] as f32).then(|| self.pixels[q.y as usize * self.size[0] + q.x as usize])
    }

    /// Pinta los puntos de `around` que cumplen `is_in`.
    fn fill(&mut self, around: Rect, color: Rgb, is_in: impl Fn(Vec2) -> bool) {
        let cell = |v: f32, from: f32, n: usize| (((v - from) * self.scale).max(0.0) as usize).min(n);
        let (x0, x1) = (cell(around[0], self.area[0], self.size[0]), cell(around[2], self.area[0], self.size[0]));
        let (z0, z1) = (cell(around[1], self.area[1], self.size[1]), cell(around[3], self.area[1], self.size[1]));
        for z in z0..z1 {
            for x in x0..x1 {
                let p = Vec2::new(self.area[0] + (x as f32 + 0.5) / self.scale, self.area[1] + (z as f32 + 0.5) / self.scale);
                if is_in(p) {
                    self.pixels[z * self.size[0] + x] = color;
                }
            }
        }
    }

    fn rect(&mut self, r: Rect, color: Rgb) {
        self.fill(r, color, |_| true);
    }

    fn polygon(&mut self, points: &[Vec2], color: Rgb) {
        self.fill(bounds(points, 0.0), color, |p| inside(points, p));
    }

    fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: Rgb) {
        self.fill(bounds(&[a, b], width), color, |p| to_segment(p, a, b) < width / 2.0);
    }

    fn roof(&mut self, points: &[Vec2]) {
        const EDGE_M: f32 = 1.0;
        self.polygon(points, EDGE);
        let sides: Vec<_> = points.iter().zip(points.iter().cycle().skip(1)).collect();
        self.fill(bounds(points, 0.0), ROOF, |p| inside(points, p) && sides.iter().all(|(a, b)| to_segment(p, **a, **b) > EDGE_M));
    }
}

fn bounds(points: &[Vec2], margin: f32) -> Rect {
    let (lo, hi) = points.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    [lo.x - margin, lo.y - margin, hi.x + margin, hi.y + margin]
}

fn corners([x0, z0, x1, z1]: Rect) -> [Vec2; 4] {
    [Vec2::new(x0, z0), Vec2::new(x1, z0), Vec2::new(x1, z1), Vec2::new(x0, z1)]
}

fn around(at: [f32; 2], w: f32, d: f32) -> Rect {
    [at[0] - w / 2.0, at[1] - d / 2.0, at[0] + w / 2.0, at[1] + d / 2.0]
}

/// El dibujo y lo que cubre.
pub fn paint(city: &City) -> (Image, Rect) {
    let c = draw(city);
    let data = c.pixels.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
    let size = Extent3d { width: c.size[0] as u32, height: c.size[1] as u32, depth_or_array_layers: 1 };
    (Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD), c.area)
}

fn draw(city: &City) -> Canvas {
    // Las calles del borde de la cuadrícula se salen un módulo del distrito.
    let rects = city.zones.iter().map(|z| {
        let [x0, z0, x1, z1] = z.rect();
        let more = if z.is_free() { 0.0 } else { MODULE_SIZE_M };
        [x0, z0, x1 + more, z1 + more]
    });
    let area = rects.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]).unwrap_or([0.0, 0.0, DISTRICT_SIZE_M, DISTRICT_SIZE_M]);
    let mut c = Canvas::new(area);
    for zone in city.zones.iter().filter(|z| !z.is_free()) {
        grid(&mut c, zone.rect());
    }
    for zone in &city.zones {
        if zone.is_free() {
            c.rect(zone.rect(), ROAD);
            let layout = Layout::new(zone);
            layout.blocks.iter().for_each(|b| c.polygon(b, WALK));
            layout.islands().for_each(|i| c.polygon(&i, LAWN));
        }
        // Los tejados, encima de todo lo demás.
        zone.pieces().for_each(|p| ground(&mut c, p));
        zone.pieces().for_each(|p| building(&mut c, p));
    }
    parcels(&mut c, city);
    // Los puentes, por encima del río y de las calles que cruzan.
    for span in &city.spans {
        let road = span.plan.half_width - span.plan.walkway;
        for i in span.sections() {
            c.polygon(&span.quad(i, 0.0).map(Vec2::from), WALK);
            c.polygon(&span.quad(i, road - span.plan.half_width).map(Vec2::from), ROAD);
        }
    }
    c
}

/// Calles, aceras y manzanas que pone el juego.
fn grid(c: &mut Canvas, [x, z, ..]: Rect) {
    let (m, w) = (MODULE_SIZE_M, SIDEWALK_WIDTH_M);
    c.rect([x, z, x + DISTRICT_SIZE_M, z + DISTRICT_SIZE_M], LAWN);
    let cells = district_street_cells();
    for cell in &cells {
        let (x0, z0) = (x + cell.mx as f32 * m, z + cell.mz as f32 * m);
        c.rect([x0, z0, x0 + m, z0 + m], WALK);
        let (along_x, along_z) = (cell.kind != RoadKind::NorthSouth, cell.kind != RoadKind::EastWest);
        if along_x {
            c.rect([x0, z0 + w, x0 + m, z0 + m - w], ROAD);
        }
        if along_z {
            c.rect([x0 + w, z0, x0 + m - w, z0 + m], ROAD);
        }
    }
}

fn ground(c: &mut Canvas, piece: &Piece) {
    match piece {
        Piece::Park { ground, lawns, paths, path_width, .. } => {
            c.rect(*ground, WALK);
            lawns.iter().for_each(|l| c.rect(*l, PARK));
            for w in paths.iter().flat_map(|p| p.windows(2)) {
                c.line(w[0].into(), w[1].into(), *path_width, WALK);
            }
        }
        Piece::Floor { area, finish: Finish::Soil, .. } => c.rect(*area, LAWN),
        Piece::Water { corners, .. } => {
            let rim = city_sim::hollow::outline(corners);
            let (lo, hi) = (rim.iter().copied().reduce(Vec2::min).unwrap_or_default(), rim.iter().copied().reduce(Vec2::max).unwrap_or_default());
            c.fill([lo.x, lo.y, hi.x, hi.y], WATER, |p| inside(&rim, p));
        }
        Piece::RailTrack { from, to } => c.line((*from).into(), (*to).into(), 3.0, RAIL),
        Piece::Monument { at, garden, .. } => {
            let mut oval = |half: Vec2, color| {
                let r = around(*at, half.x * 2.0, half.y * 2.0);
                c.fill(r, color, |p| ((p - Vec2::from(*at)) / half).length_squared() < 1.0);
            };
            if *garden {
                oval(Vec2::new(22.0, 15.5), PARK);
            }
            oval(POND_HALF, WATER);
            oval(Vec2::new(6.6, 4.6), WALK);
        }
        _ => {}
    }
}

fn building(c: &mut Canvas, piece: &Piece) {
    let r = match piece {
        Piece::Building { at, size, .. } => around(*at, size[0], size[1]),
        Piece::CurvedBuilding { at } | Piece::GlassTower { at } => around(*at, 20.0, 20.0),
        Piece::Pavilion { at: [x, z], .. } => [x - 5.0, z - 18.0, x + 5.0, *z],
        Piece::FanCanopy { at, .. } => around(*at, 26.0, 12.0),
        Piece::Station { at, .. } => around(*at, 14.0, 72.0),
        Piece::Kiosk { at } | Piece::Cabin { at, .. } => around(*at, 4.0, 4.0),
        _ => return,
    };
    c.roof(&corners(r));
}

/// Los edificios en los que se entra.
fn parcels(c: &mut Canvas, city: &City) {
    let Ok(dirs) = std::fs::read_dir(city.root.join("parcels")) else { return };
    for dir in dirs.flatten() {
        let folder = dir.file_name().to_string_lossy().into_owned();
        // Las que estén mal ya las cuenta `parcel::build_catalog`.
        let Some(m) = std::fs::read_to_string(dir.path().join("manifest.toml")).ok().and_then(|t| ParcelManifest::from_toml(&t).ok()) else { continue };
        let Some((district, module)) = city_types::parse_parcel_folder_name(&folder) else { continue };
        let place = city_types::ParcelPlacement { district, module, size: m.size.into(), facing: m.facing };
        let center = place.center_m();
        let center = Vec2::new(center[0] as f32, center[1] as f32);
        match &m.source {
            ManifestSource::Imported { buildings, .. } => {
                buildings.iter().for_each(|b| c.roof(&footprint(&place, &b.polygon)));
            }
            _ => {
                let side = place.size.meters() as f32 - 5.0;
                c.roof(&corners(around(center.into(), side, side)));
            }
        }
    }
}

/// Píxeles por metro y por lado del dibujo de una tesela del territorio.
const CHART_SCALE: f32 = 1.5;
const CHART_PX: usize = (DISTRICT_SIZE_M * CHART_SCALE) as usize;

/// Una tesela del territorio, vista desde arriba.
pub struct Chart(Vec<Rgb>);

/// Pinta una tesela: calzadas, aceras, verde, agua y tejados, con los colores de las ciudades a mano.
pub fn chart(tile: &city_proto::territory::Tile) -> Chart {
    use city_proto::territory::Surface as S;
    let mut c = Chart(vec![if tile.sea { WATER } else { WILD }; CHART_PX * CHART_PX]);
    for patch in &tile.patches {
        let color = match patch.surface {
            S::Road | S::Runway => ROAD,
            S::Sidewalk | S::Flagstone | S::Kerb | S::Yard | S::Lot | S::Gravel => WALK,
            S::Garden | S::Grass => LAWN,
            S::Forest => PARK,
            S::Sand => SAND,
            S::Rail => RAIL,
            S::Pool | S::Sea => WATER,
            S::Field | S::Stubble | S::Pale | S::Scrub | S::Rock => WILD,
            // Las marcas de la calzada no se ven a esta escala.
            S::Paint | S::YellowPaint => continue,
        };
        for t in patch.triangles.chunks_exact(3) {
            c.triangle([t[0], t[1], t[2]].map(|i| Vec2::from(patch.points[i as usize]) * CHART_SCALE), color);
        }
    }
    for v in tile.houses.iter().flat_map(|h| &h.volumes) {
        c.roof(&v.outline.iter().map(|p| Vec2::from(*p) * CHART_SCALE).collect::<Vec<_>>());
    }
    c
}

impl Chart {
    fn triangle(&mut self, [a, b, c]: [Vec2; 3], color: Rgb) {
        let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
        let cell = |v: f32| (v.max(0.0) as usize).min(CHART_PX);
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-6 {
            return;
        }
        for z in cell(lo.y)..cell(hi.y + 1.0) {
            for x in cell(lo.x)..cell(hi.x + 1.0) {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                let side = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a) * area.signum();
                if side(a, b) >= 0.0 && side(b, c) >= 0.0 && side(c, a) >= 0.0 {
                    self.0[z * CHART_PX + x] = color;
                }
            }
        }
    }

    fn roof(&mut self, points: &[Vec2]) {
        let around = bounds(points, 0.0);
        let cell = |v: f32| (v.max(0.0) as usize).min(CHART_PX);
        for z in cell(around[1])..cell(around[3] + 1.0) {
            for x in cell(around[0])..cell(around[2] + 1.0) {
                let p = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                if inside(points, p) {
                    let near = points.iter().zip(points.iter().cycle().skip(1)).any(|(a, b)| to_segment(p, *a, *b) < 1.1);
                    self.0[z * CHART_PX + x] = if near { EDGE } else { ROOF };
                }
            }
        }
    }
}

type TileId = (i32, i32);

/// El dibujo del minimapa en el territorio: las teselas de alrededor, junto a lo dibujado a mano.
#[derive(bevy::prelude::Resource, Default)]
pub struct Atlas {
    by_hand: Option<std::sync::Arc<Canvas>>,
    /// Tesela del centro y qué teselas de alrededor lleva pintadas.
    shown: Option<(TileId, u16)>,
    making: Option<((TileId, u16), bevy::tasks::Task<(Image, Rect)>)>,
}

impl Atlas {
    /// Lo rehace, en otro hilo, si alrededor de `center` hay algo que no lleva.
    pub fn update(&mut self, center: TileId, chart: impl Fn(TileId) -> Option<std::sync::Arc<Chart>>, images: &mut bevy::prelude::Assets<Image>, materials: &mut bevy::prelude::Assets<crate::minimap::MapMaterial>) {
        use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool};
        if let Some((key, task)) = &mut self.making {
            let Some((image, area)) = block_on(poll_once(task)) else { return };
            self.shown = Some(*key);
            self.making = None;
            let Some(id) = materials.ids().next() else {
                // El minimapa aún no está puesto.
                self.shown = None;
                return;
            };
            if let Some(mut m) = materials.get_mut(id) {
                m.show(images.add(image), area);
            }
        }
        let ids: [TileId; 9] = std::array::from_fn(|k| (center.0 + k as i32 % 3 - 1, center.1 + k as i32 / 3 - 1));
        let charts = ids.map(&chart);
        let key = (center, charts.iter().enumerate().fold(0u16, |bits, (k, c)| bits | (c.is_some() as u16) << k));
        // Hasta que no está la del centro no hay nada nuevo que enseñar.
        if self.shown == Some(key) || (self.shown.is_some_and(|(c, bits)| c == center && bits & key.1 == key.1)) {
            return;
        }
        let by_hand = self.by_hand.get_or_insert_with(|| std::sync::Arc::new(draw(crate::city::current()))).clone();
        self.making = Some((key, AsyncComputeTaskPool::get().spawn(async move { compose(ids[0], &charts, &by_hand) })));
    }
}

/// Junta nueve teselas, la primera la del noroeste. Donde no hay, va lo dibujado a mano.
fn compose(corner: TileId, charts: &[Option<std::sync::Arc<Chart>>; 9], by_hand: &Canvas) -> (Image, Rect) {
    let n = CHART_PX * 3;
    let from = Vec2::new(corner.0 as f32, corner.1 as f32) * DISTRICT_SIZE_M;
    let mut data = Vec::with_capacity(n * n * 4);
    for z in 0..n {
        for x in 0..n {
            let color = match &charts[z / CHART_PX * 3 + x / CHART_PX] {
                Some(c) => c.0[z % CHART_PX * CHART_PX + x % CHART_PX],
                None => by_hand.at(from + Vec2::new(x as f32 + 0.5, z as f32 + 0.5) / CHART_SCALE).unwrap_or(WILD),
            };
            data.extend([color[0], color[1], color[2], 255]);
        }
    }
    let size = Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 };
    let area = [from.x, from.y, from.x + DISTRICT_SIZE_M * 3.0, from.y + DISTRICT_SIZE_M * 3.0];
    (Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD), area)
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::city::{cities_dir, installed};

    #[test]
    fn every_city_gets_a_map_with_streets_and_roofs() {
        for id in installed() {
            let city = City::load(&cities_dir().join(&id)).unwrap();
            // Sin nada dibujado a mano, el mapa lo pintan las teselas (`chart`).
            if city.zones.iter().all(|z| z.is_quiet()) {
                continue;
            }
            // Sin parcelas no hay tejados que pintar: esa trae su propio dibujo.
            if city.file.map.is_some() && !city.root.join("parcels").exists() {
                continue;
            }
            // La que trae su propio dibujo se mira en él: sus casas pueden ser modelos y no parcelas.
            let pixels: Vec<Rgb> = match &city.file.map {
                Some(m) => {
                    let (kind, formats) = (bevy::image::ImageType::Extension("png"), bevy::image::CompressedImageFormats::NONE);
                    let image = Image::from_buffer(&std::fs::read(city.root.join(&m.image)).unwrap(), kind, formats, true, Default::default(), RenderAssetUsages::default()).unwrap();
                    let (w, h) = (image.width() as f32, image.height() as f32);
                    let ratio = (m.area[2] - m.area[0]) / (m.area[3] - m.area[1]);
                    assert!((w / h - ratio).abs() < 0.01, "{id}: el dibujo mide {w} × {h} y su zona, {:?}", m.area);
                    image.data.unwrap().chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect()
                }
                None => draw(&city).pixels,
            };
            let near = |a: &Rgb, b: Rgb| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) < 8);
            let share = |color: Rgb| pixels.iter().filter(|p| near(p, color)).count() as f32 / pixels.len() as f32;
            assert!(share(ROAD) > 0.05 && share(WALK) > 0.05 && share(ROOF) > 0.1, "{id}: {} {} {}", share(ROAD), share(WALK), share(ROOF));
        }
    }

    /// Un cuadrado de calzada y una casa encima salen donde están, y alrededor se ve lo dibujado a mano.
    #[test]
    fn a_tile_is_drawn_in_its_place() {
        use city_proto::territory::{House, Patch, Surface, Tile, Volume};
        let square = |x: f32, z: f32, w: f32| vec![[x, z], [x + w, z], [x + w, z + w], [x, z + w]];
        let house = House {
            reference: "X".into(),
            use_: 1,
            year: 0,
            style: None,
            tone: city_proto::FacadeTone::Crema,
            open: false,
            ruin: false,
            twin: 0,
            module: [0, 0],
            base: 0.0,
            look: None,
            volumes: vec![Volume { floors: 2, outline: square(100.0, 100.0, 20.0), faces: vec![] }],
        };
        let tile = Tile { patches: vec![Patch { surface: Surface::Road, points: square(0.0, 0.0, 200.0), triangles: vec![0, 1, 2, 0, 2, 3] }], houses: vec![house], ..Tile::default() };
        let c = std::sync::Arc::new(chart(&tile));
        let px = |x: f32, z: f32| c.0[(z * CHART_SCALE) as usize * CHART_PX + (x * CHART_SCALE) as usize];
        assert_eq!((px(50.0, 50.0), px(110.0, 110.0), px(230.0, 50.0)), (ROAD, ROOF, WILD));
        let mut hand = Canvas::new([0.0, 0.0, 64.0, 64.0]);
        hand.rect([0.0, 0.0, 64.0, 64.0], WATER);
        let mut charts: [Option<std::sync::Arc<Chart>>; 9] = Default::default();
        charts[4] = Some(c.clone());
        let (image, area) = compose((4, 4), &charts, &hand);
        assert_eq!(area, [1024.0, 1024.0, 1792.0, 1792.0]);
        let data = image.data.unwrap();
        let k = ((256.0 + 110.0) * CHART_SCALE) as usize;
        assert_eq!(data[(k * CHART_PX * 3 + k) * 4..][..3], ROOF);
        let (image, _) = compose((0, 0), &charts, &hand);
        assert_eq!(image.data.unwrap()[..3], WATER);
    }
}
