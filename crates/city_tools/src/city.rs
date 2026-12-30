//! Comprobación 8 (documento 05 §2): la ciudad entera. Lo que se mira está en `city_proto::city`
//! (cada fichero por dentro) y `city_sim::layout` (calles, aceras y lo que hay encima); aquí se
//! suman los ficheros a los que se hace referencia, la licencia y los edificios.

use crate::parcel::Loaded;
use crate::{Report, Status};
use city_proto::city::{City, Piece, LICENSES};
use city_proto::relief::{Relief, MAX_STREET_SLOPE};
use city_proto::ManifestSource;
use city_sim::layout::{footprint, headroom, inside, to_segment, Layout};
use city_sim::traffic::{LaneGraph, LaneId};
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
        out.extend(layout.problems(zone).into_iter().chain(headroom(city, zone)).map(|p| format!("{name}: {p}")));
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
    out.extend(dead_ends(city));
    if let Some(relief) = &city.relief {
        out.extend(slopes(city, relief));
    }
    // Nadie aparece dentro de una casa, ni se compra a través de una pared.
    let spots = [("el comienzo", Some(f.start.at)), ("el coche", f.car.as_ref().map(|c| c.at)), ("el taller", f.shops.garage), ("la armería", f.shops.guns), ("el reparto", f.jobs.delivery), ("el encargo de aguantar", f.jobs.survive)];
    let stores = f.stores.iter().map(|s| (format!("el puesto «{}»", s.name), s.at));
    let doors = f.doors.iter().map(|d| (format!("la puerta de «{}»", d.name), [d.outside.at[0], d.outside.at[2]]));
    for (what, at) in spots.into_iter().filter_map(|(w, at)| Some((w.to_string(), at?))).chain(stores).chain(doors) {
        if city.deck(at[0], at[1]).is_none() && layouts.iter().any(|l| l.in_hollow(at.into(), 0.0)) {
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

/// Calles de las que no se sale, o a las que no se llega: por cada grupo, una queja.
fn dead_ends(city: &City) -> Vec<String> {
    let mut out = Vec::new();
    for network in 0..city.networks.len() {
        let graph = LaneGraph::network(city, network);
        let mut left = graph.cut_off();
        while let Some(first) = left.first().copied() {
            // Los carriles a los que les pasa lo mismo y que están seguidos.
            let (_, reached, returns) = first;
            let mut group = vec![first.0];
            left.remove(0);
            let mut i = 0;
            while i < group.len() {
                let near = |a: LaneId, b: LaneId| graph.lane(a).next_lanes.iter().any(|c| graph.lane(*c).next_lanes.contains(&b));
                let (more, rest) = left.iter().partition(|(l, r, s)| (*r, *s) == (reached, returns) && (near(group[i], *l) || near(*l, group[i])));
                let more: Vec<(LaneId, bool, bool)> = more;
                group.extend(more.iter().map(|m| m.0));
                left = rest;
                i += 1;
            }
            let mut names: Vec<String> = Vec::new();
            for lane in &group {
                let l = graph.lane(*lane);
                let name = street_at(city, l.pose_at(l.length / 2.0).0);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            let more = if names.len() > 4 { format!(" y {} más", names.len() - 4) } else { String::new() };
            names.truncate(4);
            let (p, _) = graph.lane(group[0]).pose_at(graph.lane(group[0]).length / 2.0);
            let what = match (reached, returns) {
                (true, false) => "se entra, pero de ahí no se puede volver al resto de la ciudad",
                (false, true) => "se sale, pero ahí no se puede llegar desde el resto de la ciudad",
                _ => "ni se llega desde el resto de la ciudad ni se vuelve a él",
            };
            let lanes = if group.len() == 1 { "un carril".to_string() } else { format!("{} carriles", group.len()) };
            out.push(format!("streets: {}{more}, cerca de ({:.1}, {:.1}): {what} ({lanes})", names.join(", "), p[0], p[1]));
        }
    }
    out
}

/// Nombre de la calle que pasa por `p`.
fn street_at(city: &City, p: [f32; 2]) -> String {
    let legs = city.zones.iter().filter_map(|z| z.streets.as_ref()).flat_map(|m| {
        m.streets.iter().flat_map(move |s| s.through.windows(2).filter_map(move |w| Some((s, m.nodes[m.node(&w[0])?].at, m.nodes[m.node(&w[1])?].at))))
    });
    let near = legs.map(|(s, a, b)| (to_segment(p.into(), a.into(), b.into()), s)).min_by(|a, b| a.0.total_cmp(&b.0));
    near.map_or("la cuadrícula".into(), |(_, s)| format!("«{}»", s.name))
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
        // Una sola queja por distrito, la del sitio peor. En los puentes manda la cuesta de su tablero.
        let graph = LaneGraph::of(zone);
        let mut over = vec![Vec::new(); graph.lanes.len()];
        for span in &city.spans {
            for (k, runs) in graph.runs(span).into_iter().enumerate() {
                over[k].extend(runs.into_iter().filter(|(_, under)| !under).map(|(r, _)| r.span));
            }
        }
        let steepest = graph
            .lanes
            .iter()
            .filter(|l| !l.below)
            .flat_map(|l| {
                let over = &over[l.id.0 as usize];
                (0..=(l.length / 2.0) as i32).map(|i| i as f32 * 2.0).filter(|s| !over.iter().any(|[a, b]| (a - 1.4..=b + 1.4).contains(s))).map(|s| {
                    let (p, d) = l.pose_at(s);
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

    /// Un barrio del que no se puede salir, o al que no se llega, se dice con el nombre de sus calles.
    #[test]
    fn one_way_streets_must_lead_somewhere() {
        let with = |change: &dyn Fn(&mut city_proto::city::StreetMap)| {
            let mut city = example();
            change(city.zones[1].streets.as_mut().unwrap());
            problems(&city, &[house()]).join("\n")
        };
        let one_way = |m: &mut city_proto::city::StreetMap, name: &str, back: bool| {
            let i = m.street(name).unwrap();
            m.streets[i].one_way = true;
            if back {
                m.streets[i].through.reverse();
                m.streets[i].stop_before.reverse();
            }
            let name = name.to_string();
            m.bus_stops.retain(|b| b.street != name);
        };
        let trap = with(&|m| one_way(m, "Mayor", false));
        assert!(trap.contains("«Mayor»") && trap.contains("no se puede volver"), "{trap}");
        let source = with(&|m| one_way(m, "Mayor", true));
        assert!(source.contains("«Mayor»") && source.contains("no se puede llegar"), "{source}");
        // Sin el trozo que acaba en fondo de saco, la vuelta a la manzana en un sentido vale.
        let round = with(&|m| {
            one_way(m, "Mayor", false);
            let s = m.street("Mayor").unwrap();
            m.streets[s].through.pop();
            m.streets[s].stop_before.pop();
        });
        assert_eq!(round, "");
    }

    /// La ciudad de los puentes está bien, y lo que no encaja en ella se explica.
    #[test]
    fn bridges_are_checked() {
        let bridges = || City::read(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/ciudades/prueba_puentes"))).unwrap();
        let spoil = |f: &dyn Fn(&mut City)| {
            let mut city = bridges();
            f(&mut city);
            city.spans = city.file.bridges.iter().cloned().map(city_proto::bridge::Span::new).collect();
            problems(&city, &[]).join("\n")
        };
        assert_eq!(spoil(&|_| ()), "");
        let high = |c: &mut City, y: f32| c.file.bridges[1].axis[1..3].iter_mut().for_each(|p| p[2] = y);
        let says = |f: &dyn Fn(&mut City), what: &str| {
            let said = spoil(f);
            assert!(said.contains(what), "«{what}» no está en «{said}»");
        };
        says(&|c| drop(c.file.bridges.remove(0)), "un carril cae en un hueco del suelo");
        says(&|c| high(c, 4.2), "quedan 3.40 m para los coches");
        says(&|c| high(c, 6.0), "cuesta del 23 %");
        says(&|c| { c.file.bridges[1].axis[1][0] = 70.0; c.file.bridges[1].piers.clear() }, "un carril choca con la rampa");
        says(&|c| c.file.bridges[1].piers.push(47.0), "de una pila del puente");
        says(&|c| c.file.bridges[1].walkway = 3.5, "un carril pasa a 0.50 m de la acera");
        says(&|c| c.file.bridges[0].axis[4][2] = 0.2, "queda un escalón");
        // Y lo que se coloca o se pasea por donde no se debe.
        says(&|c| c.zones[0].crowd.routes[1].points = vec![[8.0, 191.0], [184.0, 191.0]], "pasa por la calzada del puente");
        says(&|c| c.zones[0].crowd.routes[2].points[..2].iter_mut().for_each(|p| p[0] = 72.0), "una pila del puente");
        says(&|c| c.zones[0].scenery.groups[1].pieces.push(Piece::Lamp { at: [128.0, 64.0] }), "cae en la calzada del puente");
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
