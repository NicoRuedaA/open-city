//! Criterio F2 (documento 06 §5), disparo MANUAL: `CREDITS.md` contiene una
//! entrada por cada parcela CC-BY-4.0. Marcado `#[ignore]`: se lanza con
//! `tools/tests-manuales.sh`, nunca automáticamente.

#[test]
#[ignore = "manual: tools/tests-manuales.sh"]
fn manual_f2_credits_incluye_toda_parcela_cc_by() {
    let root = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
    let out = std::env::temp_dir().join(format!("open_city_credits_{}.md", std::process::id()));
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_city_tools"))
        .args([
            "--root",
            root.to_str().unwrap(),
            "credits",
            "--out",
            out.to_str().unwrap(),
        ])
        .status()
        .expect("ejecutar city_tools credits");
    assert!(status.success(), "city_tools credits falló");
    let credits = std::fs::read_to_string(&out).unwrap();
    std::fs::remove_file(&out).ok();

    let mut parcels = 0;
    let mut cc_by = 0;
    for entry in std::fs::read_dir(root.join("ciudades/ejemplo/parcels"))
        .unwrap()
        .flatten()
    {
        let manifest = entry.path().join("manifest.toml");
        let Ok(text) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        parcels += 1;
        let folder = entry.file_name().to_string_lossy().into_owned();
        assert!(
            credits.contains(&format!("`{folder}`")),
            "falta {folder} en CREDITS.md"
        );
        if text.contains("license = \"CC-BY-4.0\"") {
            cc_by += 1;
        }
    }
    println!("parcelas: {parcels}; CC-BY-4.0: {cc_by} (todas en CREDITS.md)");
    assert!(parcels > 0);
}
