//! Cómo se ha arrancado: jugando o en un modo automático (mediciones, capturas, pruebas, demos).
//!
//! Los modos automáticos se piden con variables `OC_*`. No enseñan la pantalla de inicio, no leen
//! los ajustes de quien juega y no escriben en su carpeta de partidas: así las medidas y las
//! capturas salen siempre igual. Las variables de [`TASTES`] solo cambian gustos y no cuentan.

/// Variables que se pueden usar jugando.
const TASTES: [&str; 32] = [
    "OC_ARMAS", "OC_CALIDAD", "OC_CAMARA_ACCION", "OC_CAMARA_INTENSIDAD", "OC_CIUDAD", "OC_CIUDADES", "OC_CONDUCCION", "OC_CONTACTO", "OC_CONTROL", "OC_DESENFOQUE", "OC_DESGASTE", "OC_FEEL", "OC_FPS", "OC_GENTE",
    "OC_HORA", "OC_LLUVIA", "OC_LUZ", "OC_MUTE", "OC_PANTALLA", "OC_PEDESTRIANS", "OC_PLAYER_IDENTITY", "OC_POLICIA_MODELO", "OC_RADIO",
    "OC_REFLEJOS", "OC_SACUDIDA", "OC_SAVES", "OC_SOUND", "OC_SSAO", "OC_TAA", "OC_TITULO", "OC_TURISTA", "OC_VOLUME",
];

fn is_automatic<'a>(mut names: impl Iterator<Item = &'a str>) -> bool {
    names.any(|n| n.starts_with("OC_") && !TASTES.contains(&n))
}

/// ¿Es un modo automático?
pub fn automatic() -> bool {
    static A: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *A.get_or_init(|| {
        let names: Vec<String> = std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).collect();
        is_automatic(names.iter().map(String::as_str))
    })
}

#[cfg(test)]
mod tests {
    use super::is_automatic;

    #[test]
    fn tests_captures_and_demos_are_automatic_but_tastes_are_not() {
        for v in ["OC_BENCH", "OC_ROCKETBOX_BENCH", "OC_PRUEBA", "OC_RODAJE", "OC_SCREENSHOT", "OC_HUD_DEMO", "OC_DRIVE_DEMO", "OC_ENCARGO", "OC_START", "OC_PERF"] {
            assert!(is_automatic(["PATH", v].into_iter()), "{v}");
        }
        assert!(!is_automatic(["PATH", "HOME", "OC_VOLUME", "OC_SAVES", "OC_LLUVIA", "OC_CAMARA_ACCION", "OC_CAMARA_INTENSIDAD"].into_iter()));
    }
}
