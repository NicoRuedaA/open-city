//! La ficha de cada coche ([`car_files::cars`]), y cómo se guarda lo que se cambia en ella.

pub use car_files::cars::*;

fn rounded(x: f32) -> f64 {
    (x as f64 * 1000.0).round() / 1000.0
}

fn spot(p: &[f32]) -> toml_edit::Value {
    p.iter().map(|x| rounded(*x)).collect::<toml_edit::Array>().into()
}

/// Escribir una ficha cambiada.
pub trait WriteOver: Sized {
    fn write_over(&self, old: &str) -> Result<String, String>;
}

impl WriteOver for CarFile {
    /// El texto de la ficha con estos datos. Parte del que hay (`old`), para no perder ni sus comentarios
    /// ni su orden: solo se tocan los renglones que cambian.
    fn write_over(&self, old: &str) -> Result<String, String> {
        let before: Self = toml::from_str(old).map_err(|e| format!("ficha.toml: {e}"))?;
        let mut doc: toml_edit::DocumentMut = old.parse().map_err(|e| format!("ficha.toml: {e}"))?;
        // Cambia el valor sin tocar lo que lleve detrás en el mismo renglón.
        fn put(table: &mut toml_edit::Table, key: &str, value: toml_edit::Value) {
            match table.get_mut(key).and_then(|i| i.as_value_mut()) {
                Some(now) => {
                    let look = now.decor().clone();
                    *now = value;
                    *now.decor_mut() = look;
                }
                None => {
                    table.insert(key, toml_edit::value(value));
                }
            }
        }
        let words = |w: &[String]| toml_edit::Value::from(w.iter().map(String::as_str).collect::<toml_edit::Array>());
        let root = doc.as_table_mut();
        for (key, was, now) in [("nombre", &before.name, &self.name), ("autor", &before.author, &self.author), ("licencia", &before.license, &self.license), ("procedencia", &before.provenance, &self.provenance)] {
            if was != now {
                put(root, key, now.as_str().into());
            }
        }
        if before.drives != self.drives {
            put(root, "conduce_como", self.drives.key().into());
        }
        if before.tags != self.tags {
            put(root, "etiquetas", words(&self.tags));
        }
        if before.paints != self.paints {
            put(root, "colores", words(&self.paints));
        }
        if before.frequency != self.frequency {
            put(root, "frecuencia", (self.frequency as i64).into());
        }
        if before.top_kmh != self.top_kmh {
            match self.top_kmh {
                Some(v) => put(root, "punta_kmh", (v as i64).into()),
                None => drop(root.remove("punta_kmh")),
            }
        }
        if let Some(s) = self.seat.as_ref().filter(|s| before.seat.as_ref() != Some(s)) {
            let table = root.entry("conductor").or_insert_with(toml_edit::table).as_table_mut().ok_or("ficha.toml: `conductor` no es una sección")?;
            for (key, value) in [
                ("cadera", spot(&s.hip)),
                ("espalda", rounded(s.recline).into()),
                ("techo", rounded(s.roof).into()),
                ("volante", spot(&s.wheel)),
                ("radio_volante", rounded(s.rim).into()),
                ("subida_volante", spot(&s.rim_up)),
                ("pedales", spot(&s.pedals)),
            ] {
                put(table, key, value);
            }
        }
        if let Some(r) = self.rider.as_ref().filter(|r| before.rider.as_ref() != Some(r)) {
            let table = root.entry("montado").or_insert_with(toml_edit::table).as_table_mut().ok_or("ficha.toml: `montado` no es una sección")?;
            let pair = |p: &[[f32; 3]; 2]| toml_edit::Value::from(p.iter().map(|x| spot(x)).collect::<toml_edit::Array>());
            put(table, "cadera", spot(&r.hip));
            put(table, "pies", pair(&r.feet));
            if let Some(h) = &r.hands {
                put(table, "manos", pair(h));
            }
            if r.sits || table.contains_key("sentado") {
                put(table, "sentado", r.sits.into());
            }
        }
        Ok(doc.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_touches_only_what_changed() {
        let old = "# Mi coche\nnombre = \"Furgo\"\nconduce_como = \"todoterreno\"\netiquetas = []\nautor = \"Ana\"\nlicencia = \"privado\"   # no se reparte\n\n[conductor]\ncadera = [-0.3, -0.1, 0.02]\nespalda = 0.22   # poco\ntecho = 0.6\nvolante = [-0.3, 0.0, -0.4]\nradio_volante = 0.18\nsubida_volante = [0.0, 0.1, 0.0]\npedales = [-0.3, -0.6]\n";
        let mut f: CarFile = toml::from_str(old).unwrap();
        assert_eq!(f.write_over(old).unwrap(), old, "sin cambios, igual");
        f.top_kmh = Some(140);
        f.tags = vec!["furgoneta".into()];
        f.drives = Drives::Camion;
        f.seat.as_mut().unwrap().recline = 0.3;
        let new = f.write_over(old).unwrap();
        assert_eq!(toml::from_str::<CarFile>(&new).unwrap(), f);
        for kept in ["# Mi coche", "# no se reparte", "# poco"] {
            assert!(new.contains(kept), "{new}");
        }
        f.top_kmh = None;
        assert!(!f.write_over(&new).unwrap().contains("punta_kmh"));
    }
}
