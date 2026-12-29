//! Con los coches de verdad de `listos`. No escribe nada.

use car_editor::cars::{CarFile, Drives, WriteOver};

fn all() -> Vec<(String, String)> {
    let dir = car_editor::root().join("listos");
    let Ok(list) = std::fs::read_dir(dir) else { return Vec::new() };
    list.flatten().filter_map(|d| Some((d.file_name().into_string().ok()?, std::fs::read_to_string(d.path().join("ficha.toml")).ok()?))).collect()
}

#[test]
fn saving_an_untouched_car_leaves_its_file_byte_for_byte() {
    for (id, text) in all() {
        let file: CarFile = toml::from_str(&text).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(file.problems(), Vec::<String>::new(), "{id}");
        assert_eq!(file.write_over(&text).unwrap(), text, "{id}");
    }
}

#[test]
fn edits_come_back_and_undoing_them_restores_the_file() {
    for (id, text) in all() {
        let old: CarFile = toml::from_str(&text).unwrap();
        let mut new = old.clone();
        new.name = "Otro «nombre» \"raro\"".into();
        new.drives = if old.drives == Drives::Berlina { Drives::Deportivo } else { Drives::Berlina };
        new.frequency = old.frequency + 1;
        new.top_kmh = Some(old.top_kmh.unwrap_or(150) + 1);
        new.paints.push("#123456".into());
        let written = new.write_over(&text).unwrap();
        assert_eq!(toml::from_str::<CarFile>(&written).unwrap(), new, "{id}");
        assert!(written.lines().filter(|l| !text.lines().any(|o| o == *l)).count() <= 7, "{id}: cambia más de la cuenta\n{written}");
        let back = old.write_over(&written).unwrap();
        assert_eq!(toml::from_str::<CarFile>(&back).unwrap(), old, "{id}");
    }
}

/// Los que llevan remolque, orugas o medidas propias: que se lean, que se apoyen dentro de su caja y que pesen lo suyo.
#[test]
fn every_convoy_holds_together() {
    let garage = car_editor::models::Garage::read(&car_editor::root().join("listos"));
    assert_eq!(garage.notes, Vec::<String>::new());
    for car in garage.cars.iter().filter(|c| !c.convoy.is_plain()) {
        let (id, c, spec) = (&car.id, &car.convoy, car.stock());
        assert_eq!(c.links.len(), car.parts.len(), "{id}");
        assert!(c.links.iter().all(|l| (1.0..=120.0).contains(&l.most)), "{id}: tope");
        if car.file.drives == Drives::Camion {
            let (hull, feet) = (c.hull.as_ref().unwrap(), c.feet.as_ref().unwrap());
            assert!(hull.front < feet.front && feet.front < feet.rear && feet.rear < hull.rear, "{id}: apoyos fuera de la caja");
            assert!(spec.mass_kg == c.mass_kg && spec.anchors[1].x > 0.1 && spec.rest_y_m > 0.3, "{id}: {spec:?}");
            // En reposo, las ruedas llegan justo al suelo.
            assert!((spec.settled().rest_y_m - spec.rest_y_m).abs() < 1e-3, "{id}");
        }
        for b in &c.belts {
            let low = b.spots.iter().map(|s| s[1]).fold(f32::MAX, f32::min) + car_editor::models::ORIGIN_M;
            assert!((0.0..0.25).contains(&low), "{id}: la oruga queda a {low} m del suelo");
        }
        let (lo, hi) = car.frame();
        // La dragalina mide 121 m, con su pluma.
        assert!(hi.z - lo.z < 130.0 && lo.y > -1.1, "{id}: {lo} {hi}");
    }
}
