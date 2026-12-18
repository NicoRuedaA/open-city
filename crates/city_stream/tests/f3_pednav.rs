//! Navegación peatonal jerárquica (documento 03 §7) sobre parcelas reales, sin ventana.
//! Criterios de la Fase 3 (documento 06 §5): ruta de la acera a la planta 2 del piloto por portal
//! y escalera; tras un `WallBreached` que abre un hueco entre dos regiones, la ruta pasa por él.

use city_proto::ParcelManifest;
use city_sim::nav::{NavAgent, RecastPolyanya};
use city_sim::pednav::{LinkKind, ParcelNav};
use city_stream::navsource::parcel_nav_source;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
const AGENT: NavAgent = NavAgent { radius: 0.3, height: 1.7, max_climb: 0.2 };

fn portals(m: &ParcelManifest) -> Vec<(u32, [[f32; 3]; 2])> {
    m.portals.iter().filter_map(|p| Some((p.uid, p.nav_offmesh_link?))).collect()
}

fn pilot() -> ParcelNav<RecastPolyanya> {
    let dir = format!("{ASSETS}/parcels/d0_0_m01_01");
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
    let dir = format!("{ASSETS}/parcels/d0_0_m03_01");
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

/// Navegación de un edificio cualquiera del distrito (manual o procedural).
fn parcel_nav(folder: &str) -> (city_types::ParcelPlacement, ParcelNav<RecastPolyanya>) {
    let dir = format!("{ASSETS}/parcels/{folder}");
    let m = ParcelManifest::from_toml(&std::fs::read_to_string(format!("{dir}/manifest.toml")).unwrap()).unwrap();
    let (full, col, int) = match city_procgen::expand_manifest(&m).unwrap() {
        Some((full, g)) => (full, g.files[4].clone(), g.files[3].clone()),
        None => (m.clone(), std::fs::read(format!("{dir}/collision.glb")).unwrap(), std::fs::read(format!("{dir}/interior.glb")).unwrap()),
    };
    let placement = full.validate(folder).unwrap();
    let (pieces, links) = parcel_nav_source(&col, &int, &portals(&full), placement.size.meters() / 2.0).unwrap();
    (placement, ParcelNav::new(RecastPolyanya::new(AGENT), pieces, links))
}

fn district() -> city_sim::pednav::DistrictNav<RecastPolyanya> {
    let mut d = city_sim::pednav::DistrictNav::new(city_types::DistrictCoord::new(0, 0), RecastPolyanya { agent: AGENT, cell_size_fraction: 1.0 });
    let mut folders: Vec<String> = std::fs::read_dir(format!("{ASSETS}/parcels")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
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
