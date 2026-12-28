//! Comprobación 8 (documento 05 §2): la ciudad entera. Lo que se mira está en `city_proto::city`
//! (cada fichero por dentro) y `city_sim::layout` (calles, aceras y lo que hay encima); aquí se
//! suman los ficheros a los que se hace referencia, la licencia y los edificios.

use crate::parcel::Loaded;
use crate::{Report, Status};
use city_proto::city::{City, Piece};
use city_proto::ManifestSource;
use city_sim::layout::{footprint, inside, Layout};
use std::path::Path;

pub fn check(dir: &Path, parcels: &[Loaded], r: &mut Report) {
    let city = match City::read(dir) {
        Ok(c) => c,
        Err(e) => return r.add("ciudad", 8, Status::Error, e),
    };
    let problems = problems(&city, parcels);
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
    if !matches!(f.license.as_str(), "CC0-1.0" | "CC-BY-4.0") {
        out.push(format!("city.toml: licencia «{}» no admitida (CC0-1.0 o CC-BY-4.0)", f.license));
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
        buildings.extend(volumes.iter().map(|v| (p.folder.as_str(), place.district, footprint(&place, &v.polygon))));
    }
    let layouts = Layout::all(city);
    for (zone, layout) in city.zones.iter().zip(&layouts) {
        let name = format!("d{}_{}.toml", zone.coord.x, zone.coord.z);
        out.extend(layout.problems(zone).into_iter().map(|p| format!("{name}: {p}")));
        for (folder, _, outline) in buildings.iter().filter(|b| b.1 == zone.coord) {
            // Lo que asoma por el borde del distrito da a otra calle, y 40 cm no se notan.
            if let Some((p, what)) = outline.iter().filter(|p| zone.gap([p.x, p.y]) == 0.0).find_map(|p| layout.blocked(*p, -0.4).map(|w| (p, w))) {
                out.push(format!("la casa {folder} se mete en {what} en ({:.1}, {:.1})", p.x, p.y));
            }
        }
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
            Piece::Model { at: c, y, yaw_deg, scale, solid, .. } => solid.iter().any(|s| y + (s.center[1] - s.size[1] / 2.0) * scale < 2.0 && s.covers(*c, *yaw_deg, *scale, at)),
            _ => false,
        };
        if city.zones.iter().flat_map(|z| z.pieces()).any(|p| solid(&p)) {
            out.push(format!("city.toml: {what} está dentro de un edificio"));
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

    /// Los descuidos de siempre, cada uno con su explicación.
    #[test]
    fn usual_mistakes_are_explained() {
        let spoil = |f: &dyn Fn(&mut City, &mut Loaded)| {
            let (mut city, mut house) = (example(), house());
            f(&mut city, &mut house);
            problems(&city, &[house]).join("\n")
        };
        assert!(spoil(&|c, _| c.file.license = "GPL".into()).contains("no admitida"));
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
