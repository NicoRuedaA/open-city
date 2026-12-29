//! Comprobación 8 (documento 05 §2): la ciudad entera. Lo que se mira está en `city_proto::city`
//! (cada fichero por dentro) y `city_sim::layout` (calles, aceras y lo que hay encima); aquí se
//! suman los ficheros a los que se hace referencia, la licencia y los edificios.

use crate::parcel::Loaded;
use crate::{Report, Status};
use city_proto::city::{City, Piece, LICENSES};
use city_proto::relief::{Relief, MAX_STREET_SLOPE};
use city_proto::ManifestSource;
use city_sim::layout::{footprint, inside, Layout};
use city_sim::traffic::LaneGraph;
use city_types::DISTRICT_SIZE_M;
use std::path::Path;

pub fn check(dir: &Path, parcels: &[Loaded], r: &mut Report) {
    let city = match City::read(dir) {
        Ok(c) => c,
        Err(e) => return r.add("ciudad", 8, Status::Error, e),
    };
    let mut problems = problems(&city, parcels);
    if problems.is_empty() && dir.join("territorio").is_dir() {
        match city.clone().whole() {
            Ok(c) => {
                let (bad, notes) = outskirts(&c);
                problems.extend(bad);
                notes.into_iter().for_each(|n| r.add("territorio", 8, Status::Ok, n));
            }
            Err(e) => problems.push(e),
        }
    }
    if problems.is_empty() {
        r.add("ciudad", 8, Status::Ok, format!("«{}»: se puede abrir y no hay nada fuera de sitio", city.file.name));
    }
    problems.into_iter().for_each(|p| r.add("ciudad", 8, Status::Error, p));
}

fn problems(city: &City, parcels: &[Loaded]) -> Vec<String> {
    let mut out = city.problems();
    // Con las calles mal escritas no se puede mirar lo que hay encima.
    if !out.is_empty() {
        return out;
    }
    let f = &city.file;
    if !LICENSES.contains(&f.license.as_str()) {
        out.push(format!("city.toml: licencia «{}» no admitida ({})", f.license, LICENSES.join(", ")));
    }
    if f.authors.iter().all(|a| a.trim().is_empty()) || f.provenance.trim().is_empty() {
        out.push("city.toml: hay que decir quién la ha hecho (`authors`) y de dónde sale (`provenance`)".into());
    }
    if let Err(e) = city_proto::cars::read_groups(&city.root.join("coches.toml")) {
        out.push(e);
    }
    let mut needs = |file: String, who: &str| {
        if !city.root.join(&file).is_file() {
            out.push(format!("{who} pide {file}, que no existe"));
        }
    };
    f.map.iter().for_each(|m| needs(m.image.clone(), "city.toml: el minimapa"));
    for zone in &city.zones {
        for piece in zone.pieces() {
            match piece {
                Piece::Model { file, .. } => needs(format!("models/{file}"), "scenery: un `model`"),
                // Sin punto es un rótulo del juego.
                Piece::FanCanopy { sign: Some(sign), .. } | Piece::Station { sign: Some(sign), .. } | Piece::RoofSign { sign, .. } if sign.contains('.') => needs(format!("signs/{sign}"), "scenery: un rótulo"),
                _ => {}
            }
        }
    }
    let mut buildings = Vec::new();
    for p in parcels {
        let (Some(place), ManifestSource::Imported { buildings: volumes, .. }) = (p.placement, &p.manifest.source) else { continue };
        if !city.zones.iter().any(|z| z.coord == place.district) {
            out.push(format!("{} es de un distrito que no está en city.toml", p.folder));
        }
        if let Some(relief) = &city.relief {
            // La casa es plana por debajo: con cuesta, asomaría el suelo dentro o quedaría en el aire.
            let (base, c, half) = (city.parcel_base(&place), place.center_m(), place.size.meters() as f32 / 2.0);
            let steps = || (-4..=4).map(|k| k as f32 / 4.0 * half);
            let off = steps().flat_map(|x| steps().map(move |z| (x, z))).map(|(x, z)| relief.height(c[0] as f32 + x, c[1] as f32 + z) - base).max_by(|a, b| a.abs().total_cmp(&b.abs()));
            if let Some(off) = off.filter(|o| o.abs() > 0.15) {
                out.push(format!("la casa {} está en cuesta: el suelo varía {:.2} m bajo ella; aplana `relief.toml` en su parcela (como mucho, 0,15)", p.folder, off.abs()));
            }
        }
        buildings.extend(volumes.iter().map(|v| (p.folder.as_str(), place.district, footprint(&place, &v.polygon))));
    }
    let layouts = Layout::all(city);
    for (zone, layout) in city.zones.iter().zip(&layouts) {
        let name = format!("d{}_{}.toml", zone.coord.x, zone.coord.z);
        out.extend(layout.problems(zone).into_iter().map(|p| format!("{name}: {p}")));
        for lane in LaneGraph::of(zone).lanes.iter().filter(|l| l.below) {
            // A la vista de los muros: por donde no hay paso, la calle ya va por el suelo.
            let tight = (0..=(lane.length / 0.5) as i32).map(|k| lane.pose_at(k as f32 * 0.5).0).filter_map(|p| Some((city.dip(p[0], p[1])?.room, p))).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((room, p)) = tight.filter(|t| t.0 < 1.1) {
                out.push(format!("{name}: un carril pasa a {room:.2} m del muro, la acera o la barrera del paso inferior en ({:.1}, {:.1}); como poco, 1,1", p[0], p[1]));
            }
        }
        for (folder, _, outline) in buildings.iter().filter(|b| b.1 == zone.coord) {
            // Lo que asoma por el borde del distrito da a otra calle, y 40 cm no se notan.
            if let Some((p, what)) = outline.iter().filter(|p| zone.gap([p.x, p.y]) == 0.0).find_map(|p| layout.blocked(*p, -0.4).map(|w| (p, w))) {
                out.push(format!("la casa {folder} se mete en {what} en ({:.1}, {:.1})", p.x, p.y));
            }
        }
    }
    if let Some(relief) = &city.relief {
        out.extend(slopes(city, relief));
    }
    // Nadie aparece dentro de una casa, ni se compra a través de una pared.
    let spots = [("el comienzo", Some(f.start.at)), ("el coche", f.car.as_ref().map(|c| c.at)), ("el taller", f.shops.garage), ("la armería", f.shops.guns), ("el reparto", f.jobs.delivery), ("el encargo de aguantar", f.jobs.survive)];
    let stores = f.stores.iter().map(|s| (format!("el puesto «{}»", s.name), s.at));
    let doors = f.doors.iter().map(|d| (format!("la puerta de «{}»", d.name), [d.outside.at[0], d.outside.at[2]]));
    for (what, at) in spots.into_iter().filter_map(|(w, at)| Some((w.to_string(), at?))).chain(stores).chain(doors) {
        if layouts.iter().any(|l| l.in_hollow(at.into(), 0.0)) {
            out.push(format!("city.toml: {what} cae en un hueco del suelo"));
        }
        if let Some((folder, ..)) = buildings.iter().find(|b| inside(&b.2, at.into())) {
            out.push(format!("city.toml: {what} está dentro de la casa {folder}"));
        }
        let solid = |p: &&Piece| match p {
            Piece::Building { at: c, size, .. } => (at[0] - c[0]).abs() < size[0] / 2.0 && (at[1] - c[1]).abs() < size[1] / 2.0,
            // Lo que queda por encima de la cabeza (una sala en alto, el dintel de un arco) no estorba.
            Piece::Model { at: c, y, yaw_deg, scale, solid, absolute, .. } => {
                let foot = y + if *absolute { -city.ground(at[0], at[1]) } else { city.ground(c[0], c[1]) - city.ground(at[0], at[1]) };
                solid.iter().any(|s| foot + (s.center[1] - s.size[1] / 2.0) * scale < 2.0 && s.covers(*c, *yaw_deg, *scale, at))
            }
            _ => false,
        };
        if city.zones.iter().flat_map(|z| z.pieces()).any(|p| solid(&p)) {
            out.push(format!("city.toml: {what} está dentro de un edificio"));
        }
    }
    out
}

/// El municipio de alrededor (`territorio/`): que se lean todas sus teselas, que sus casas se puedan
/// construir y que las calles se junten con las dibujadas a mano. También lo que hay, para contarlo.
fn outskirts(city: &City) -> (Vec<String>, Vec<String>) {
    let (Some(t), Some(extent)) = (&city.territory, &city.extent) else { return (vec!["territorio: vacío".into()], Vec::new()) };
    let mut out = Vec::new();
    let [mut houses, mut open, mut trees, mut props, mut tiles] = [0usize; 5];
    for id in t.tiles() {
        let tile = match t.tile(id) {
            Ok(tile) => tile,
            Err(e) => {
                out.push(format!("tesela {id:?}: {e}"));
                continue;
            }
        };
        if t.relief(id).is_none() {
            out.push(format!("tesela {id:?}: no tiene alturas"));
        }
        tiles += 1;
        houses += tile.houses.len();
        trees += tile.trees.len();
        props += tile.props.len();
        let mut taken = std::collections::HashSet::new();
        for h in &tile.houses {
            open += h.open as usize;
            let bad = h.volumes.iter().any(|v| v.outline.len() < 3 || v.floors == 0 || v.outline.iter().flatten().any(|c| !c.is_finite()));
            if bad || h.volumes.is_empty() || !h.base.is_finite() {
                out.push(format!("tesela {id:?}: la casa {} no tiene una planta con la que construirla", h.reference));
            }
            if h.open && !taken.insert(h.placement(id).id()) {
                out.push(format!("tesela {id:?}: la casa {} tiene el mismo identificador de parcela que otra", h.reference));
            }
        }
    }
    let graph = LaneGraph::network(city, 0);
    for e in &extent.exits {
        let at = city.zones.iter().find(|z| [z.coord.x, z.coord.z] == e.district).and_then(|z| z.streets.as_ref()?.nodes.iter().find(|n| n.id == e.node)).map(|n| n.at);
        let Some(at) = at else {
            out.push(format!("municipio.toml: no hay ningún nudo «{}» en el distrito {:?}", e.node, e.district));
            continue;
        };
        // Una calle que siga de verdad lleva a carriles de fuera de la plaza.
        let out_there = graph.lanes.iter().any(|l| {
            let a = l.waypoints[0];
            (a[0] - at[0]).hypot(a[1] - at[1]) < 45.0 && l.waypoints.last().is_some_and(|p| city.in_territory(p[0], p[1]))
        });
        if !out_there {
            out.push(format!("municipio.toml: la calle que sale de «{}» no sigue en el territorio", e.node));
        }
    }
    let steep = |l: &city_sim::traffic::Lane| (0..(l.length / 4.0) as i32).any(|i| {
        let (p, d) = l.pose_at(i as f32 * 4.0);
        let end = |s: f32| city.ground(p[0] + d[0] * s, p[1] + d[1] * s);
        ((end(1.35) - end(-1.35)).abs() / 2.7) > MAX_STREET_SLOPE
    });
    let steep = graph.lanes.iter().filter(|l| steep(l)).count();
    let dead = graph.lanes.iter().filter(|l| l.next_lanes.is_empty()).count();
    if dead > 0 {
        out.push(format!("territorio: {dead} carriles no llevan a ninguna parte"));
    }
    let notes = vec![
        format!("{tiles} teselas, {houses} casas ({open} en las que se entra), {trees} árboles, {props} piezas de mobiliario"),
        format!("{} carriles en la red de calles; {steep} con algún tramo de más del {:.0} % de cuesta", graph.lanes.len(), MAX_STREET_SLOPE * 100.0),
    ];
    (out, notes)
}

/// Las cuestas: que haya suelo en toda la ciudad, que por las calles se pueda conducir y que nadie
/// aparezca bajo el agua.
fn slopes(city: &City, relief: &Relief) -> Vec<String> {
    let mut out = Vec::new();
    for zone in &city.zones {
        let name = format!("d{}_{}", zone.coord.x, zone.coord.z);
        let (x, z) = (zone.coord.x as f32 * DISTRICT_SIZE_M, zone.coord.z as f32 * DISTRICT_SIZE_M);
        if !relief.contains(x, z) || !relief.contains(x + DISTRICT_SIZE_M, z + DISTRICT_SIZE_M) {
            out.push(format!("relief.toml: no llega a cubrir el distrito {name}"));
            continue;
        }
        // Una sola queja por distrito, la del sitio peor.
        let steepest = LaneGraph::of(zone)
            .lanes
            .iter()
            .filter(|l| !l.below)
            .flat_map(|l| {
                (0..=(l.length / 2.0) as i32).map(|i| {
                    let (p, d) = l.pose_at(i as f32 * 2.0);
                    // Entre los dos ejes de un coche.
                    let end = |s: f32| relief.height(p[0] + d[0] * s, p[1] + d[1] * s);
                    ((end(1.35) - end(-1.35)).abs() / 2.7, p)
                })
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((slope, p)) = steepest.filter(|s| s.0 > MAX_STREET_SLOPE) {
            out.push(format!("relief.toml: la calle de ({:.1}, {:.1}), en {name}, tiene una cuesta del {:.0} %; como mucho, {:.0} %", p[0], p[1], slope * 100.0, MAX_STREET_SLOPE * 100.0));
        }
    }
    let f = &city.file;
    let spots = [("el comienzo", Some(f.start.at)), ("el coche", f.car.as_ref().map(|c| c.at)), ("el taller", f.shops.garage), ("la armería", f.shops.guns)];
    if let Some(sea) = &f.sea {
        for (what, at) in spots.into_iter().filter_map(|(w, at)| Some((w, at?))) {
            if relief.height(at[0], at[1]) <= sea.level {
                out.push(format!("city.toml: {what} está bajo el agua"));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> City {
        City::read(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../ciudades/ejemplo"))).unwrap()
    }

    fn house() -> Loaded {
        let dir = example().root.join("parcels/d1_0_m02_06");
        let mut p = crate::parcel::load_manifest(&dir, &mut Report::default()).unwrap();
        p.placement = Some(city_procgen::expand_manifest(&p.manifest).unwrap().unwrap().0.validate(&p.folder).unwrap());
        p
    }

    #[test]
    fn the_example_city_is_clean() {
        assert_eq!(problems(&example(), &[house()]), Vec::<String>::new());
    }

    /// Una cuesta suave vale; una calle demasiado empinada o un relieve que no llega, no.
    #[test]
    fn slopes_are_checked() {
        let with = |cell: f32, rise: f32| {
            let mut city = example();
            // Sube hacia el este y hacia el sur, para que la cuesta la note cualquier calle.
            let heights = (0..41).map(|i| (0..41).map(|j| (i + j) as f32 * cell * rise).collect()).collect();
            city.relief = Some(Relief { at: [-600.0, -600.0], cell, heights });
            [problems(&city, &[]).join("\n"), problems(&city, &[house()]).join("\n")]
        };
        // Las calles aguantan la cuesta; la casa, que es plana por debajo, no.
        let [streets, house_too] = with(50.0, 0.1);
        assert_eq!(streets, "");
        assert!(house_too.contains("está en cuesta"), "{house_too}");
        assert_eq!(with(50.0, 0.0), ["", ""]);
        let steep = with(50.0, 0.3)[1].clone();
        assert!(steep.contains("tiene una cuesta del 30 %") || steep.contains("tiene una cuesta del 4"), "{steep}");
        assert!(with(5.0, 0.0)[1].contains("no llega a cubrir el distrito"));
    }

    /// Los descuidos de siempre, cada uno con su explicación.
    #[test]
    fn usual_mistakes_are_explained() {
        let spoil = |f: &dyn Fn(&mut City, &mut Loaded)| {
            let (mut city, mut house) = (example(), house());
            f(&mut city, &mut house);
            problems(&city, &[house]).join("\n")
        };
        assert!(spoil(&|c, _| c.file.license = "GPL".into()).contains("no admitida"));
        assert!(spoil(&|c, _| c.file.license = "ODbL-1.0".into()).is_empty(), "la de OpenStreetMap vale");
        assert!(spoil(&|c, _| c.file.shops.guns = Some([280.0, 120.0])).contains("la armería está dentro de un edificio"));
        assert!(spoil(&|c, _| c.file.stores[0].at = [280.0, 120.0]).contains("el puesto «Frutería» está dentro de un edificio"));
        assert!(spoil(&|c, _| c.file.shops.guns = Some([352.2, 190.0])).contains("la armería está dentro de un edificio"), "en la pata del arco");
        assert!(spoil(&|c, _| c.file.stores[0].towards = c.file.stores[0].at).contains("no mira a ningún lado"));
        assert!(spoil(&|c, _| c.file.start.at = [304.0, 120.0]).contains("el comienzo está dentro de la casa"));
        assert!(spoil(&|c, _| c.zones[1].cars = 0).is_empty(), "sin coches también vale");
        let lost = spoil(&|c, _| {
            for p in c.zones[1].scenery.groups.iter_mut().flat_map(|g| &mut g.pieces) {
                if let Piece::Model { file, .. } = p {
                    *file = "otro.glb".into();
                }
            }
        });
        assert!(lost.contains("models/otro.glb, que no existe"), "{lost}");
        let wide = spoil(&|_, h| {
            if let ManifestSource::Imported { buildings, .. } = &mut h.manifest.source {
                buildings[0].polygon[2][1] = -20.0;
            }
        });
        assert!(wide.contains("se mete en la calzada"), "{wide}");
    }
}
