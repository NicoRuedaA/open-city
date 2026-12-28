//! Con los coches de verdad de `coches/listos`. No escribe nada.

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
