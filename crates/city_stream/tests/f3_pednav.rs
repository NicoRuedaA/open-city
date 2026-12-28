//! Navegación peatonal jerárquica (documento 03 §7) sobre parcelas reales, sin ventana.
//! Criterios de la Fase 3 (documento 06 §5): ruta de la acera a la planta 2 del piloto por portal
//! y escalera; tras un `WallBreached` que abre un hueco entre dos regiones, la ruta pasa por él.

use city_proto::ParcelManifest;
use city_sim::nav::{NavAgent, RecastPolyanya};
use city_sim::pednav::{LinkKind, ParcelNav};
use city_stream::navsource::parcel_nav_source;

const CITY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo");
const AGENT: NavAgent = NavAgent { radius: 0.3, height: 1.7, max_climb: 0.2 };

fn portals(m: &ParcelManifest) -> Vec<(u32, [[f32; 3]; 2])> {
    m.portals.iter().filter_map(|p| Some((p.uid, p.nav_offmesh_link?))).collect()
}

fn pilot() -> ParcelNav<RecastPolyanya> {
    let dir = format!("{CITY}/parcels/d0_0_m01_01");
    let m = ParcelManifest::from_toml(&std::fs::read_to_string(format!("{dir}/manifest.toml")).unwrap()).unwrap();
    let col = std::fs::read(format!("{dir}/collision.glb")).unwrap();
    let int = std::fs::read(format!("{dir}/interior.glb")).unwrap();
    let (pieces, links) = parcel_nav_source(&col, &int, &portals(&m), 16.0).unwrap();
    ParcelNav::new(RecastPolyanya::new(AGENT), pieces, links)
}

#[test]
fn pilot_route_from_sidewalk_to_floor_2_uses_portal_and_stairs() {
    let mut nav = pilot();
    assert_eq!(nav.floors(), &[0.0, 3.5, 7.0]);
    let from = [0.0, 0.0, -18.0]; // acera, frente a la puerta
    let to = [4.0, 7.0, 0.0]; // planta 2
    let t = std::time::Instant::now();
    let r = nav.route(from, to).expect("ruta");
    println!("ruta {:.2} m en {:?} ({} regiones generadas)", r.length, t.elapsed(), nav.rebuilds);
    assert!(r.uses(LinkKind::Portal(1)), "pasa por el portal");
    assert!(r.uses(LinkKind::Stair(1)) && r.uses(LinkKind::Stair(2)), "sube las dos escaleras");
    let pts = r.points();
    assert_eq!(pts.first(), Some(&from));
    // Último punto: el destino, con la cota proyectada sobre la malla de detalle de recast
    // (error de altura ≤ 0,15 m; `detail_sample_max_error` de rerecast).
    let last = *pts.last().unwrap();
    assert!((last[0] - to[0]).abs() < 1e-3 && (last[2] - to[2]).abs() < 1e-3 && (last[1] - to[1]).abs() <= 0.15, "{last:?}");
    // La longitud es la suma de los tramos y no baja de la distancia en línea recta.
    let straight = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2) + (to[2] - from[2]).powi(2)).sqrt();
    assert!(r.length >= straight, "{} ≥ {straight}", r.length);
}

#[test]
fn wall_breach_opens_a_shorter_route_through_the_gap() {
    let mut nav = pilot();
    let from = [8.0, 0.0, -14.0]; // acera, delante del muro de fachada
    let to = [8.0, 0.0, -10.0]; // vestíbulo, detrás del mismo muro
    let before = nav.route(from, to).expect("ruta con el muro");
    nav.rebuild_dirty().unwrap();
    let built = nav.rebuilds;
    // WallBreached del muro de fachada de la planta baja (nodo 20, no portante: sin cascada).
    nav.collapse(20);
    let after = nav.route(from, to).expect("ruta con el hueco");
    println!("antes {:.2} m, después {:.2} m; regiones regeneradas {}", before.length, after.length, nav.rebuilds - built);
    assert!(after.length < before.length - 1.0, "más corta: {} < {}", after.length, before.length);
    assert!(!after.uses(LinkKind::Portal(1)), "ya no necesita la puerta");
    // Cruza el plano del muro (z ∈ [−12, −11,8]) lejos de la puerta (|x| > 0,5).
    let pts = after.points();
    let crosses_gap = pts.windows(2).any(|w| {
        let (a, b) = (w[0], w[1]);
        if (a[2] + 11.9) * (b[2] + 11.9) > 0.0 {
            return false;
        }
        let t = (-11.9 - a[2]) / (b[2] - a[2]);
        (a[0] + t * (b[0] - a[0])).abs() > 0.5
    });
    assert!(crosses_gap, "{pts:?}");
    assert!(nav.rebuilds - built <= 2, "solo se regeneran las regiones que corta el muro");
}

#[test]
fn procedural_building_route_to_top_floor() {
    let dir = format!("{CITY}/parcels/d0_0_m03_01");
    let m = ParcelManifest::from_toml(&std::fs::read_to_string(format!("{dir}/manifest.toml")).unwrap()).unwrap();
    let (full, g) = city_procgen::expand_manifest(&m).unwrap().unwrap();
    let (pieces, links) = parcel_nav_source(&g.files[4], &g.files[3], &portals(&full), 16.0).unwrap();
    let mut nav = ParcelNav::new(RecastPolyanya::new(AGENT), pieces, links);
    assert_eq!(nav.floors().len() as u32, g.floors);
    let top = (g.floors - 1) as f32 * 3.5;
    let r = nav.route([0.0, 0.0, -18.0], [3.0, top, -3.0]).expect("ruta a la última planta");
    assert!(r.uses(LinkKind::Portal(1)));
    for k in 1..g.floors {
        assert!(r.uses(LinkKind::Stair(k)), "escalera {k}");
    }
    println!("{} plantas: {:.2} m", g.floors, r.length);
}

/// Las casas de Murcia: desde la calle, por su puerta, se llega a la planta baja y, por la escalera,
/// a la primera. Las casas importadas no tienen más tramos.
#[test]
fn the_houses_of_murcia_are_entered_from_the_street_and_have_an_upstairs() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/murcia/parcels");
    let houses: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|d| d.path()).collect();
    assert!(houses.len() >= 9);
    let bad: Vec<String> = std::thread::scope(|s| {
        let jobs: Vec<_> = houses
            .iter()
            .map(|house| {
                s.spawn(move || {
                    let folder = house.file_name().unwrap().to_string_lossy().into_owned();
                    let m = ParcelManifest::from_toml(&std::fs::read_to_string(house.join("manifest.toml")).unwrap()).unwrap();
                    let (full, g) = city_procgen::expand_manifest(&m).unwrap().unwrap();
                    let placement = full.validate(&folder).unwrap();
                    let doors = portals(&full);
                    let (pieces, links) = parcel_nav_source(&g.files[4], &g.files[3], &doors, placement.size.meters() / 2.0).unwrap();
                    let mut nav = ParcelNav::new(RecastPolyanya::new(AGENT), pieces, links);
                    let street = full.portals.iter().find(|p| p.rooms.len() == 1).unwrap().nav_offmesh_link.unwrap()[0];
                    let floors = nav.floors().to_vec();
                    let mut bad = Vec::new();
                    if floors.len() != 2 {
                        bad.push(format!("{folder}: se pisan {} plantas", floors.len()));
                    }
                    for k in 0..floors.len() {
                        let (mut tried, mut reached) = (0, 0);
                        // Puntos repartidos por la planta, siempre los mismos.
                        for i in 1..=40 {
                            let u = [0.618_034, 0.754_878, 0.569_84].map(|step: f32| (i as f32 * step).fract());
                            let Some(to) = nav.random_point(k, u) else { continue };
                            tried += 1;
                            reached += nav.route(street, to).is_some() as u32;
                        }
                        println!("{folder} planta {k}: {reached} de {tried}; calle {street:?} puertas {doors:?}");
                        if tried == 0 || reached == 0 {
                            bad.push(format!("{folder}: a la planta {k} no se llega ({reached} de {tried})"));
                        }
                    }
                    bad
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Navegación de un edificio cualquiera del distrito (manual o procedural).
fn parcel_nav(folder: &str) -> (city_types::ParcelPlacement, ParcelNav<RecastPolyanya>) {
    let dir = format!("{CITY}/parcels/{folder}");
    let m = ParcelManifest::from_toml(&std::fs::read_to_string(format!("{dir}/manifest.toml")).unwrap()).unwrap();
    let (full, col, int) = match city_procgen::expand_manifest(&m).unwrap() {
        Some((full, g)) => (full, g.files[4].clone(), g.files[3].clone()),
        None => (m.clone(), std::fs::read(format!("{dir}/collision.glb")).unwrap(), std::fs::read(format!("{dir}/interior.glb")).unwrap()),
    };
    let placement = full.validate(folder).unwrap();
    let (pieces, links) = parcel_nav_source(&col, &int, &portals(&full), placement.size.meters() / 2.0).unwrap();
    (placement, ParcelNav::new(RecastPolyanya::new(AGENT), pieces, links))
}

/// El distrito 0. Los edificios de la plaza (`d1_0_*`) no están en la red de aceras: allí la gente
/// va en línea recta.
fn district() -> city_sim::pednav::DistrictNav<RecastPolyanya> {
    let mut d = city_sim::pednav::DistrictNav::new(city_types::DistrictCoord::new(0, 0), RecastPolyanya { agent: AGENT, cell_size_fraction: 1.0 });
    let mut folders: Vec<String> = std::fs::read_dir(format!("{CITY}/parcels")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|f| f.starts_with("d0_0_")).collect();
    folders.sort();
    for f in folders {
        let (pl, nav) = parcel_nav(&f);
        d.add_parcel(&pl, nav);
    }
    d
}

#[test]
fn district_routes_between_buildings_over_sidewalks_and_crossings() {
    use city_types::ParcelId;
    let mut d = district();
    let id = |f: &str| {
        let (dc, mc) = city_types::parse_parcel_folder_name(f).unwrap();
        ParcelId::from_coords(dc, mc)
    };
    let (pilot, next, far) = (id("d0_0_m01_01"), id("d0_0_m03_01"), id("d0_0_m09_09"));
    // Planta 2 del piloto → planta 1 del edificio vecino (misma acera).
    let from = d.frame(pilot).unwrap().to_world([4.0, 7.0, 0.0]);
    let to = d.frame(next).unwrap().to_world([3.0, 3.5, -3.0]);
    let t = std::time::Instant::now();
    let r = d.route(from, to).expect("piloto → vecino");
    println!("vecino: {:.1} m, {} puntos, {:?} (incluye generar la red de aceras)", r.length, r.points.len(), t.elapsed());
    assert_eq!(r.parcels, vec![pilot, next]);
    assert!(r.links.contains(&(pilot, city_sim::pednav::LinkKind::Portal(1))) && r.links.contains(&(next, city_sim::pednav::LinkKind::Portal(1))));
    // Ningún punto de la calle pisa la calzada fuera de los pasos: todos sobre acera (y ≥ 0) o en parcelas.
    assert!(r.points.iter().all(|p| p[1] > -0.2));
    // Al otro lado de dos calles: cruza la calle por un paso de peatones (cota de calzada, y ≈ 0, fuera de parcelas).
    let to_far = d.frame(far).unwrap().to_world([0.0, 0.0, 0.0]);
    let t = std::time::Instant::now();
    let r = d.route(from, to_far).expect("piloto → otra manzana");
    println!("otra manzana: {:.1} m, {:?}", r.length, t.elapsed());
    assert_eq!(r.parcels, vec![pilot, far]);
    let on_crossing = r.points.iter().any(|p| d.locate(*p).is_none() && p[1].abs() < 0.05);
    assert!(on_crossing, "pasa por un paso de peatones");
    // Desde la acera a un interior y viceversa.
    let sidewalk = d.street_point(next).unwrap();
    assert!(d.route(sidewalk, from).is_some() && d.route(from, sidewalk).is_some());
}

/// Hundimiento máximo (m) de una polilínea bajo la superficie de colisión, muestreada cada 5 cm.
fn max_sink(pts: &[[f32; 3]], tris: &[[[f32; 3]; 3]]) -> f32 {
    let mut worst = 0.0f32;
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let flat = ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        let n = (flat / 0.05).ceil().max(1.0) as usize;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
            if let Some(y) = city_sim::pednav::surface_y(tris.iter().copied(), p[0], p[2], p[1]) {
                worst = worst.max(y - p[1]);
            }
        }
    }
    worst
}

/// Escaleras: la ruta sigue la superficie de colisión (sin hundirse en los peldaños) y marca el
/// cruce de la puerta en el tramo exacto del enlace del portal.
#[test]
fn route_points_follow_stairs_and_mark_the_door() {
    let dir = format!("{CITY}/parcels/d0_0_m03_01");
    let m = ParcelManifest::from_toml(&std::fs::read_to_string(format!("{dir}/manifest.toml")).unwrap()).unwrap();
    let (full, g) = city_procgen::expand_manifest(&m).unwrap().unwrap();
    let portal = portals(&full);
    let (pieces, links) = parcel_nav_source(&g.files[4], &g.files[3], &portal, 16.0).unwrap();
    let tris: Vec<[[f32; 3]; 3]> = pieces.iter().flat_map(|p| p.indices.iter().map(|t| t.map(|i| p.vertices[i as usize]))).collect();
    let mut nav = ParcelNav::new(RecastPolyanya::new(AGENT), pieces, links);
    let top = (g.floors - 1) as f32 * 3.5;
    let r = nav.route([0.0, 0.0, -18.0], [3.0, top, -3.0]).expect("ruta a la última planta");
    let straight = r.points();
    let (pts, doors) = nav.route_points(&r);
    let (before, after) = (max_sink(&straight, &tris), max_sink(&pts, &tris));
    println!("hundimiento máximo: recta {before:.3} m → ajustada {after:.3} m; {} → {} puntos", straight.len(), pts.len());
    assert!(after <= 0.05, "hundimiento {after:.3} m");
    assert_eq!(doors.len(), 1, "un cruce de puerta");
    let (i, uid) = doors[0];
    let [a, b] = portal.iter().find(|(u, _)| *u == uid).unwrap().1;
    assert_eq!((pts[i], pts[i + 1]), (a, b), "el cruce es el enlace del portal");
}

/// Destinos al azar sobre la superficie navegable: todas las rutas desde la acera tienen éxito,
/// también las de parcelas con fachada a los lindes Este y Sur (viales de linde, decisión 2.33).
#[test]
fn random_walkable_targets_are_reachable() {
    // SplitMix64 (Steele, Lea y Flood, 2014), sin dependencias.
    struct Rng(u64);
    impl Rng {
        fn next_u32(&mut self) -> u32 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) >> 32) as u32
        }
    }
    let mut d = district();
    let ids: Vec<_> = d.parcel_ids().collect();
    // Parcelas con fachada a un linde: su punto de acera está fuera del distrito (0–256 m).
    let edge = |d: &city_sim::pednav::DistrictNav<RecastPolyanya>, id| {
        let p = d.street_point(id).unwrap();
        !(0.0..=256.0).contains(&p[0]) || !(0.0..=256.0).contains(&p[2])
    };
    assert_eq!(ids.len(), 48);
    assert_eq!(ids.iter().filter(|id| edge(&d, **id)).count(), 12);
    let mut rng = Rng(7);
    let (mut tried, mut ok, mut upper_ok, mut upper_stairs, mut outside) = (0, 0, 0, 0, 0);
    let (mut edge_tried, mut edge_ok) = (0, 0);
    for _ in 0..300 {
        let id = ids[(rng.next_u32() as usize) % ids.len()];
        let region = (rng.next_u32() as usize) % d.floors(id).unwrap().len();
        let mut u = || (rng.next_u32() >> 8) as f32 / (1u32 << 24) as f32;
        let u = [u(), u(), u()];
        let Some(to) = d.random_point(id, region, u) else {
            outside += 1;
            continue;
        };
        let start = ids[(rng.next_u32() as usize) % ids.len()];
        let r = d.route(d.street_point(start).unwrap(), to);
        tried += 1;
        if edge(&d, id) || edge(&d, start) {
            edge_tried += 1;
            edge_ok += r.is_some() as u32;
        }
        if let Some(r) = r {
            ok += 1;
            if region > 0 {
                upper_ok += 1;
                upper_stairs += r.links.iter().any(|(_, l)| matches!(l, LinkKind::Stair(_))) as u32;
            }
        }
    }
    println!("muestras fuera de la huella (descartadas): {outside} de 300");
    println!("con ruta: {ok} de {tried} ({upper_ok} a plantas superiores, {upper_stairs} por escalera); con alguna parcela de linde: {edge_ok} de {edge_tried}");
    assert!(edge_tried > 0);
    assert_eq!(ok, tried, "todas las rutas");
    assert_eq!(upper_ok, upper_stairs, "toda ruta a planta superior sube por escalera");
}

/// Línea de visión de testigos (decisión 2.34): desde dentro de la planta baja del piloto se ve el
/// forjado 100 (techo); desde la acera, la fachada lo tapa; a lo largo de la acera no hay obstáculos.
#[test]
fn line_of_sight_through_buildings() {
    use city_types::ParcelId;
    let d = district();
    let (dc, mc) = city_types::parse_parcel_folder_name("d0_0_m01_01").unwrap();
    let pilot = ParcelId::from_coords(dc, mc);
    let f = d.frame(pilot).unwrap();
    let slab = d.node_center(pilot, 100).expect("centro del forjado 100");
    let inside = f.to_world([4.0, 1.6, 0.0]);
    let street = f.to_world([3.0, 1.6, -18.0]);
    println!("forjado 100 en {slab:?}; dentro {inside:?}; acera {street:?}");
    assert!(d.line_of_sight(inside, slab, Some((pilot, 100))), "desde dentro se ve el techo");
    assert!(!d.line_of_sight(inside, slab, None), "sin ignorar el nodo, él mismo tapa su centro");
    assert!(!d.line_of_sight(street, slab, Some((pilot, 100))), "desde la acera lo tapa la fachada");
    let along = f.to_world([-10.0, 1.6, -18.0]);
    assert!(d.line_of_sight(street, along, None), "a lo largo de la acera");
}
