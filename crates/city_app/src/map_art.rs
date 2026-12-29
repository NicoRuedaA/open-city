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

#[cfg(test)]
mod tests {
    use super::*;
    use city_proto::city::{cities_dir, installed};

    #[test]
    fn every_city_gets_a_map_with_streets_and_roofs() {
        for id in installed() {
            let city = City::load(&cities_dir().join(&id)).unwrap();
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
}
