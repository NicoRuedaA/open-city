//! `city_tools`: validación de parcelas (documento 05 §2) y generación de créditos (§3).
//!
//! `cargo run -p city_tools -- validate [--root <dir>] [coches, minijuegos, prensa, ciudades o carpetas de parcela…]`
//! `cargo run -p city_tools -- credits [--root <dir>] [--out CREDITS.md]`

mod cars;
mod city;
mod district;
mod import;
mod glb;
mod layers;
mod meshy;
mod parcel;
mod polyhaven;
mod press;
mod quaternius;
mod rocketbox;
mod songs;

use clap::{Parser, Subcommand};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "city_tools", about = "Validación de parcelas y créditos de Open City")]
struct Cli {
    /// Raíz del repositorio.
    #[arg(long, default_value = ".", global = true)]
    root: PathBuf,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Comprobaciones 1–11 del documento 05 §2. Se le dice una ciudad (`ejemplo`), carpetas de
    /// parcela sueltas, `coches`, `minijuegos` o `prensa`; sin nada, todas las ciudades, los coches,
    /// las canciones, los periódicos y los modelos del juego.
    Validate {
        what: Vec<PathBuf>,
        /// Enseña también lo que está bien.
        #[arg(long)]
        all: bool,
    },
    /// Genera CREDITS.md desde los manifest.toml (documento 05 §3).
    Credits {
        #[arg(long, default_value = "CREDITS.md")]
        out: PathBuf,
    },
    /// Importa avatares Rocketbox (MIT) a GLB limpio Bevy + KTX2/BC7.
    /// Sin opciones regenera las 12 identidades de la plaza en
    /// assets/rocketbox/ desde la fuente local verificada por hash.
    Rocketbox {
        /// Directorio con mid.zip y anim.zip de la conversión Rocketbox.
        #[arg(long)]
        source: Option<PathBuf>,
        /// Identidades separadas por comas (por defecto las 12 de la plaza).
        #[arg(long)]
        only: Option<String>,
        /// Los 115 avatares (salida por defecto .cache/rocketbox/assets-all).
        #[arg(long)]
        all: bool,
        /// Directorio de salida.
        #[arg(long)]
        out: Option<PathBuf>,
        /// URL de descarga de mid.zip si no hay fuente local.
        #[arg(long)]
        mid_url: Option<String>,
        /// URL de descarga de anim.zip si no hay fuente local.
        #[arg(long)]
        anim_url: Option<String>,
    },
    /// Importa una manzana real del Catastro INSPIRE BU como parcela Imported
    /// (docs/PLAN_IMPORTAR_MAPA.md). Ejemplo:
    /// `import --bbox 2.65355,39.57615,2.65405,39.57665 --district 1 --seed 1913 --out ciudades/mi_ciudad/parcels/`
    Import {
        /// lon_min,lat_min,lon_max,lat_max
        #[arg(long)]
        bbox: String,
        /// Distrito: `1` o `1,0`.
        #[arg(long)]
        district: String,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Carpeta `parcels` de la ciudad a la que va.
        #[arg(long)]
        out: PathBuf,
        /// Módulo de la parcela dentro del distrito, `mx,mz`.
        #[arg(long, default_value = "1,1")]
        module: String,
        /// Referencia catastral concreta (si el bbox contiene varias).
        #[arg(long = "ref")]
        reference: Option<String>,
        /// Nombre legible del lugar para el manifiesto.
        #[arg(long)]
        place: Option<String>,
        /// Ignora la caché local de la descarga INSPIRE.
        #[arg(long)]
        refresh: bool,
        /// Lado de fachada de la parcela: North, East, South o West.
        #[arg(long, default_value = "North")]
        facing: String,
        /// Retranqueo de la fachada desde el borde frontal de la parcela (m).
        #[arg(long, default_value_t = 6.0)]
        front_offset: f32,
        /// Clase de tamaño forzada (16, 32 o 64).
        #[arg(long)]
        size: Option<u32>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Error,
    /// Conviene mirarlo, pero el juego funciona: no cuenta como error.
    Warning,
    NotApplicable,
}

#[derive(Default)]
pub struct Report {
    rows: Vec<(String, u8, Status, String)>,
    /// Ciudad que se está mirando; se pone delante de cada nombre.
    city: String,
}

impl Report {
    pub fn add(&mut self, scope: &str, check: u8, status: Status, msg: String) {
        let scope = if self.city.is_empty() { scope.to_string() } else { format!("{}: {scope}", self.city) };
        self.rows.push((scope, check, status, msg));
    }
    pub fn errors(&self) -> usize {
        self.rows.iter().filter(|r| r.2 == Status::Error).count()
    }
    fn print(&self, all: bool) {
        let mut rows = self.rows.clone();
        rows.retain(|r| all || matches!(r.2, Status::Error | Status::Warning));
        rows.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
        let mut last = String::new();
        for (scope, check, status, msg) in rows {
            if scope != last {
                println!("\n[{scope}]");
                last = scope.clone();
            }
            let tag = match status {
                Status::Ok => "OK       ",
                Status::Error => "ERROR    ",
                Status::Warning => "AVISO    ",
                Status::NotApplicable => "NO APLICA",
            };
            println!("  {check}. {tag} {msg}");
        }
    }
}

/// Carpetas de las parcelas de una ciudad.
fn parcel_dirs(city: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(city.join("parcels")).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Carpetas de las ciudades que hay en `ciudades/`.
fn cities(root: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root.join("ciudades")).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.join("city.toml").exists()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// Lo que hay que mirar: cada ciudad con sus parcelas, y si se mira entera.
fn targets(root: &Path, what: &[PathBuf]) -> Result<Vec<(PathBuf, Vec<PathBuf>, bool)>, String> {
    let whole = |c: PathBuf| (parcel_dirs(&c), c);
    if what.is_empty() {
        return Ok(cities(root).into_iter().map(whole).map(|(p, c)| (c, p, true)).collect());
    }
    let mut out: Vec<(PathBuf, Vec<PathBuf>, bool)> = Vec::new();
    for w in what {
        let named = root.join("ciudades").join(w);
        if let Some(c) = [named, w.clone()].into_iter().find(|c| c.join("city.toml").exists()) {
            let (p, c) = whole(c);
            out.push((c, p, true));
            continue;
        }
        // ciudades/<ciudad>/parcels/<parcela>
        let dir = w.canonicalize().map_err(|_| format!("«{}» no es una ciudad de ciudades/ (le falta city.toml) ni una carpeta de parcela", w.display()))?;
        let city = dir.ancestors().nth(2).filter(|c| c.join("city.toml").exists()).ok_or_else(|| format!("«{}» no está dentro de la carpeta `parcels` de ninguna ciudad", w.display()))?.to_path_buf();
        match out.iter_mut().find(|o| o.0 == city && !o.2) {
            Some(o) => o.1.push(dir),
            None => out.push((city, vec![dir], false)),
        }
    }
    Ok(out)
}

fn validate(root: &Path, what: &[PathBuf], all: bool) -> ExitCode {
    let mut r = Report::default();
    // `coches`, `minijuegos` y `prensa` no son ninguna ciudad.
    let (extras, towns): (Vec<PathBuf>, Vec<PathBuf>) = what.iter().cloned().partition(|w| ["coches", "minijuegos", "prensa"].iter().any(|name| w.as_os_str() == *name));
    let asked = |name: &str| what.is_empty() || extras.iter().any(|w| w.as_os_str() == name);
    let targets = match targets(root, &towns) {
        Ok(_) if !extras.is_empty() && towns.is_empty() => Vec::new(),
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    // Quien hace una ciudad no tiene que arreglar lo del juego.
    if what.is_empty() {
        match layers::check(root) {
            Ok(errs) if errs.is_empty() => r.add("workspace", 1, Status::Ok, "dependencias entre crates conformes al documento 02 §3".into()),
            Ok(errs) => errs.into_iter().for_each(|e| r.add("workspace", 1, Status::Error, e)),
            Err(e) => r.add("workspace", 1, Status::Error, e),
        }
    }
    let budgets = match std::fs::read_to_string(root.join("crates/city_tools/budgets.toml")).map_err(|e| e.to_string()).and_then(|t| city_proto::Budgets::from_toml(&t).map_err(|e| e.to_string())) {
        Ok(b) => b,
        Err(e) => {
            r.add("workspace", 4, Status::Error, format!("budgets.toml: {e}"));
            r.print(all);
            return ExitCode::FAILURE;
        }
    };
    let mut n_parcels = 0;
    for (dir, parcels, whole) in &targets {
        r.city = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
        n_parcels += parcels.len();
        let loaded = check_parcels(dir, parcels, &budgets, &mut r);
        if *whole {
            city::check(dir, &loaded, &mut r);
            rocketbox::check_uniforms(root, dir, &mut r);
        }
    }
    r.city.clear();
    if asked("coches") {
        cars::check(root, &mut r);
    }
    if asked("minijuegos") {
        songs::check(root, &mut r);
    }
    if asked("prensa") {
        press::check(root, &mut r);
    }
    if what.is_empty() {
        rocketbox::validate(root, &mut r);
        meshy::validate(root, &mut r);
        polyhaven::validate(root, &mut r);
        quaternius::validate(root, &mut r);
    }
    r.print(all);
    let n = r.errors();
    let names: Vec<_> = targets.iter().map(|t| t.0.file_name().unwrap_or_default().to_string_lossy()).collect();
    let looked = if names.is_empty() { extras.iter().map(|w| w.to_string_lossy()).collect::<Vec<_>>().join(", ") } else { format!("{}: {n_parcels} parcelas", names.join(", ")) };
    println!("\n{looked}; {}", if n == 0 { "todo bien".into() } else { format!("{n} errores") });
    if n == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Comprobaciones 2 a 7 de las parcelas de una ciudad.
fn check_parcels(city: &Path, dirs: &[PathBuf], budgets: &city_proto::Budgets, r: &mut Report) -> Vec<parcel::Loaded> {
    let registries = district::load_all(city, r);
    let mut loaded = Vec::new();
    for dir in dirs {
        if let Some(mut p) = parcel::load_manifest(dir, r) {
            parcel::check(dir, &mut p, budgets, r);
            if let Some(pl) = p.placement {
                district::check_parcel(&p.folder, &pl, &registries, r);
            }
            loaded.push(p);
        }
    }
    // 2. Solapes entre parcelas del mismo distrito.
    let mut by_district: BTreeMap<(i32, i32), Vec<(String, city_types::ParcelPlacement)>> = BTreeMap::new();
    for p in &loaded {
        if let Some(pl) = p.placement {
            by_district.entry((pl.district.x, pl.district.z)).or_default().push((p.folder.clone(), pl));
        }
    }
    for list in by_district.values() {
        let placements: Vec<_> = list.iter().map(|(_, pl)| *pl).collect();
        if let Err((i, e)) = city_types::validate_layout(&placements) {
            let other = match e {
                city_types::PlacementError::Overlap { other } => format!(" con {}", list[other].0),
                _ => String::new(),
            };
            r.add(&list[i].0, 2, Status::Error, format!("{e:?}{other}"));
        }
    }
    loaded
}

fn credits(root: &Path, out: &Path) -> ExitCode {
    // Cada ciudad, con sus parcelas.
    let mut towns = Vec::new();
    for dir in cities(root) {
        let read = || -> Result<_, String> {
            let city = city_proto::city::City::read(&dir)?;
            let mut parcels = Vec::new();
            for p in parcel_dirs(&dir) {
                let folder = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let text = std::fs::read_to_string(p.join("manifest.toml")).map_err(|e| format!("{folder}: {e}"))?;
                parcels.push((folder.clone(), city_proto::ParcelManifest::from_toml(&text).map_err(|e| format!("{folder}: {e}"))?));
            }
            Ok((city, parcels))
        };
        match read() {
            Ok(t) => towns.push(t),
            Err(e) => {
                eprintln!("{}: {e}", dir.display());
                return ExitCode::FAILURE;
            }
        }
    }
    let entries: Vec<_> = towns.iter().flat_map(|t| &t.1).collect();
    let mut s = String::from(
        "# Créditos de los assets de Open City\n\n\
         Archivo generado por `cargo run -p city_tools -- credits` a partir de los `manifest.toml` (documento 05 §3). No editar a mano.\n\n\
         ## Índice\n1. Licencias\n2. Ciudades\n\n\
         ## 1. Licencias\n\
         - CC0-1.0: https://creativecommons.org/publicdomain/zero/1.0/legalcode\n\
         - CC-BY-4.0: https://creativecommons.org/licenses/by/4.0/legalcode (atribución, sección 3(a))\n\
         - ODbL-1.0: https://opendatacommons.org/licenses/odbl/1-0/ (datos de OpenStreetMap: citar a sus colaboradores y compartir igual los datos derivados)\n\n\
         ## 2. Ciudades\n",
    );
    for (city, parcels) in &towns {
        let esc = |x: &str| x.replace('|', "\\|");
        let f = &city.file;
        s.push_str(&format!("\n### {} (`{}`)\n{}. Licencia {}. {}.\n\n", f.name, city.id, f.authors.join(", "), f.license, f.provenance.trim_end_matches('.')));
        if parcels.is_empty() {
            continue;
        }
        s.push_str("| Parcela | Autores | Licencia | Procedencia |\n| :--- | :--- | :--- | :--- |\n");
        for (folder, m) in parcels {
            s.push_str(&format!("| `{folder}` | {} | {} | {} |\n", esc(&m.authors.join(", ")), m.license, esc(&m.provenance)));
        }
    }
    if entries.iter().any(|(_, m)| matches!(m.source, city_proto::ManifestSource::Imported { .. })) {
        s.push_str(
            "\n## 3. Datos externos\n\n\
             - Datos de edificios (huella y plantas): Dirección General del Catastro, servicio INSPIRE BU. \
             Atribución conforme a CC BY 4.0 (metadatos) y a las condiciones de reutilización del Catastro; \
             detalle en `docs/FUENTES_Y_LICENCIAS.md`.\n\
             - Términos municipales de Palma, Manacor, Algaida, Montuïri, Sant Joan y Vilafranca de Bonany (`ciudades/*/territorio`): edificios y parcelas, Dirección General \
             del Catastro; relieve, vegetación, calles, costa y ocupación del suelo, obra derivada de MDT02, \
             MDT200, MDSnV2,5, MDSnE2,5, IGR-RT, SIOSE AR y PNOA, CC-BY 4.0 scne.es.\n\
             - OpenStreetMap: © colaboradores de OpenStreetMap, ODbL 1.0. Solo en las ciudades con licencia \
             `ODbL-1.0`; las demás no llevan nada suyo.\n",
        );
    }
    if root.join("assets/meshy/manifiesto.json").exists() {
        s.push_str(
            "\n## Modelos Meshy de Nico\n\n\
             Las marquesinas de setas, los bancos, las farolas, el \
             reloj-barómetro, la estatua ecuestre y la estatua a pie con \
             laurel bajo ella de la Plaça d'Espanya, y \
             el bus EMT articulado, el tren de Sóller y el taxi que circulan \
             por ella, son modelos generados por Nico con Meshy, con plan Pro \
             y permiso comercial confirmado por él el 2026-12-19. No son \
             CC0. Procedencia, presupuestos y manifiesto en \
             `assets/meshy/README.md` y `assets/meshy/manifiesto.json`.\n",
        );
    }
    s.push_str(
        "\n## Props y vehículos procedurales\n\n\
         El resto del mobiliario urbano de la Plaça d'Espanya (papeleras, \
         bolardos, quiosco y edificios de la plaza) \
         y los coches del tráfico salvo el taxi son modelos procedurales \
         propios del proyecto, generados por código (`city_render::plaza`, \
         `city_app::traffic`), licencia CC0-1.0.\n",
    );
    if root.join("coches/tools/espana.csv").exists() {
        s.push_str(
            "\n## Coches con modelo propio\n\n\
             Los 619 son obra de Cdevida (https://github.com/Cdevida), @NecesitaTu \
             en X (https://x.com/NecesitaTu): «Vehículos 3D de España», por \
             Cdevida (https://github.com/Cdevida/vehiculos-3D-espa-a), CC BY 4.0. \
             Se han modificado: aligerados, con tres niveles de detalle y con su \
             ficha de conducción. Los créditos completos están en `coches/docs/CREDITOS.md`, \
             y el autor y la licencia de cada uno, en \
             `coches/listos/<coche>/ficha.toml`. Las marcas son de sus dueños.\n",
        );
    }
    if root.join("assets/materials/hero/manifiesto.json").exists() {
        s.push_str(
            "\n## Materiales héroe de la Plaça d'Espanya (CC0)\n\n\
             Las texturas PBR de las fachadas héroe (marès del Hostal \
             Términus, piedra de la estación de Sóller, celosías del \
             Intermodal y de la torre, crema y persianas verdes del \
             edificio curvo, teja, pavimento oscuro con piezas claras, \
             acera gris, césped, roca y agua del monumento, y los rótulos) \
             son procedurales propias del proyecto, generadas por \
             `tools/materials/generate_hero.py` sin fotos ni assets de \
             terceros, licencia CC0-1.0. Procedencia y hashes en \
             `assets/materials/hero/README.md` y \
             `assets/materials/hero/manifiesto.json`.\n",
        );
    }
    if root.join("assets/materials/propios/manifiesto.json").exists() {
        s.push_str(
            "\n## Materiales realistas propios (CC0)\n\n\
             Escombros (yeso, hormigón, ladrillo, piedra, tierra, teja y \
             tabla), tejados, marès, piedra de Sóller, enfoscado de fachadas, \
             interiores (parqué, baldosa hidráulica, azulejo, madera y pared \
             pintada) y suciedad del suelo: texturas \
             propias del proyecto, calculadas por \
             `tools/materials/generate_realista.py` sin fotos ni material de \
             terceros, licencia CC0-1.0. Hashes en \
             `assets/materials/propios/manifiesto.json`.\n",
        );
    }
    if root.join("assets/npcs/manifiesto.json").exists() {
        s.push_str(
            "\n## Gente de la calle y policía\n\n\
             Vecinos y policías inventados con npc-generator, el \
             generador de personas de Nico \
             (https://github.com/NicoRuedaA/npc-generator), y \
             convertidos por `npcs/fabrica`. Contienen partes modificadas de: \
             «Infinite, 3D Head Scan», de Lee Perry-Smith (CC BY 3.0); \
             fotografías de iris de Thomas Tolkien, Cristian Ibarra Santillan \
             y Matt Ming (CC BY 2.0), Iskra22 y Lizapopova143 (CC BY 4.0); \
             gafas y sombreros de Elvaerwyn y punkduck (CC BY 3.0) y \
             Mindfront (CC BY 4.0); GNM Head y GNM Body de Google \
             (Apache-2.0); y material CC0 de MakeHuman y Poly Haven. Detalle \
             y enlaces en `assets/npcs/CREDITS.md`. Aqua Paws y la \
             ropa y los complementos de algunos vecinos son modelos de Nico \
             hechos con Meshy (plan Pro, no son CC0).\n\n\
             Otras 30 personas y los 901 movimientos de `assets/movimientos` \
             son de «Personas 3D», por Cdevida \
             (https://github.com/Cdevida/personas-3D), @NecesitaTu en X \
             (https://x.com/NecesitaTu), CC BY 4.0. Las personas se han \
             modificado: menos materiales y texturas, dos modelos de lejos y \
             las animaciones del juego (`docs/PERSONAS_3D.md`). Los \
             movimientos están sin modificar; parte son capturas de Microsoft \
             Rocketbox (MIT) y de Carnegie Mellon University \
             (mocap.cs.cmu.edu). Detalle en `assets/movimientos/CREDITOS.md`.\n",
        );
    }
    if root.join("assets/rocketbox/manifiesto.json").exists() {
        s.push_str(
            "\n## Personajes Rocketbox\n\n\
             El jugador, y el esqueleto y las animaciones de todos. Avatares y animaciones de la biblioteca Microsoft Rocketbox, \
             licencia MIT (Copyright (c) 2020 Microsoft); texto íntegro en \
             `assets/rocketbox/LICENSE-ROCKETBOX.md` y procedencia en \
             `assets/rocketbox/README.md`.\n",
        );
    }
    if root.join("assets/quaternius/manifiesto.json").exists() {
        s.push_str(
            "\n## Armas del jugador (Quaternius, CC0)\n\n\
             El rifle y la pistola del jugador son los modelos «Assault Rifle» y \
             «Pistol» del Ultimate Guns Pack de Quaternius \
             (https://poly.pizza/bundle/Ultimate-Guns-Pack-cpgUfI4t2F; fichas \
             https://poly.pizza/m/fpLucho45C y https://poly.pizza/m/J3i9KDQ3kt) y el \
             lanzamisiles es su «Rocket Launcher» suelto \
             (https://poly.pizza/m/GCqUvqleqN), recoloreado a verde oliva. Los tres \
             con licencia CC0-1.0 (dominio público), verificada en cada ficha el \
             2026-12-20; son modelos de 2021/2022, anteriores al cambio de licencia \
             de Quaternius a QAL en 2026, y el CC0 concedido es irrevocable. \
             Atribución no obligatoria. Procedencia, URLs y hashes en \
             `assets/quaternius/README.md` y `assets/quaternius/manifiesto.json`; \
             descarga reproducible con `tools/quaternius/import.py`. La empuñadura \
             delantera del lanzamisiles, el misil en vuelo, el fogonazo, el IK de \
             brazos y las poses de dedos son procedurales propios del proyecto \
             (`city_app::weapon`), licencia CC0-1.0. No se incorporó ningún asset ni \
             código de Handcraft ni de otros repositorios de animación de manos.\n",
        );
    }
    if root.join("assets/quaternius/manifiesto.json").exists() {
        s.push_str(
            "\n## Cocina y baño de los pisos tipo (Quaternius, CC0)\n\n\
             La nevera, el horno, el fregadero, la bañera, el WC, el lavabo, \
             la lavadora y el toallero de los pisos tipo héroe de planta baja \
             del frente de la plaza son modelos del Ultimate House Interior \
             Pack de Quaternius \
             (https://quaternius.com/packs/ultimatehomeinterior.html, licencia \
             CC0 en la ficha del pack), bajados como piezas sueltas de Poly \
             Pizza porque la descarga directa del pack es una carpeta de \
             Google Drive con la cuota excedida el 2026-12-20. Cada ficha de \
             Poly Pizza declara «Public Domain (CC0)», verificado el \
             2026-12-20; son modelos anteriores al cambio de licencia de \
             Quaternius a QAL en 2026 y el CC0 concedido es irrevocable. \
             Atribución no obligatoria. Se normalizaron a metros (la escala \
             de autor es ~1,8x), con nodos hi/lo y recoloreo a porcelana \
             clara y tonos apagados; la encimera corrida, los muebles altos, \
             el azulejo, el mueble del lavabo y el espejo son procedurales \
             propios (`city_render::interior`), licencia CC0-1.0. \
             Procedencia, URLs, hashes y dimensiones en \
             `assets/quaternius/README.md` y `assets/quaternius/manifiesto.json`; \
             descarga reproducible con `tools/quaternius/import.py`.\n",
        );
    }
    if root.join("assets/polyhaven/manifiesto.json").exists() {
        s.push_str(
            "\n## Muebles de la habitación piloto (Poly Haven, CC0)\n\n\
             El sofá, las mesas, el mueble de TV, la TV, la estantería, las \
             sillas, la cama, la mesilla, el sillón y las lámparas de la \
             habitación piloto de la planta baja de `d1_0_m05_14` son modelos \
             de Poly Haven (https://polyhaven.com), licencia CC0 \
             (https://polyhaven.com/license), con autoría por modelo en el \
             manifiesto; atribución no obligatoria. La alfombra y los libros \
             de la estantería son procedurales propios \
             (`city_render::polyhaven`), licencia CC0-1.0. Procedencia, \
             presupuestos y hashes en `assets/polyhaven/README.md` y \
             `assets/polyhaven/manifiesto.json`; importación reproducible con \
             `tools/polyhaven/import.py`.\n",
        );
    }
    if root.join("assets/vegetation/manifiesto.json").exists() {
        s.push_str(
            "\n## Vegetación CC0 de la Plaça d'Espanya\n\n\
             Los ficus son los escaneados «Island Tree 01/02/03» de Poly Haven \
             (https://polyhaven.com/a/island_tree_01, \
             https://polyhaven.com/a/island_tree_02, \
             https://polyhaven.com/a/island_tree_03), licencia CC0-1.0 \
             (https://creativecommons.org/publicdomain/zero/1.0/): troncos y ramas \
             diezmados, con hojas de «Periwinkle Plant», también de Poly Haven. Las palmeras datileras son «Date Palm \
             Tree» de Mint (https://mint.gg/free-3d-models/date-palm-tree), licencia \
             CC0-1.0, con tronco adelgazado y corteza hecha a partir de «Palm Bark» \
             de Poly Haven. Setos, flores, plátanos y tierra usan otras texturas \
             CC0 de Poly Haven (`assets/vegetation/manifiesto-hojas.json`). Procedencia, presupuestos y manifiesto con hashes en \
             `assets/vegetation/README.md` y `assets/vegetation/manifiesto.json`.\n",
        );
    }
    s.push_str(&press::credits(root));
    if root.join("reconstructor/LICENSE").exists() {
        s.push_str(
            "\n## Reconstructor\n\n\
             `reconstructor/` es [City Reconstruction](https://github.com/rubmoyanop/city-reconstruction), \
             de Rubén Moyano, licencia MIT (Copyright (c) 2026 Rubén Moyano); texto íntegro en \
             `reconstructor/LICENSE`. Las fotos y mapas de su guía llevan sus créditos en `reconstructor/docs/`.\n",
        );
    }
    match std::fs::write(root.join(out), s) {
        Ok(()) => {
            println!("{}: {} parcelas", root.join(out).display(), entries.len());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}: {e}", out.display());
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match &cli.cmd {
        Cmd::Validate { what, all } => validate(&cli.root, what, *all),
        Cmd::Credits { out } => credits(&cli.root, out),
        Cmd::Rocketbox { source, only, all, out, mid_url, anim_url } => rocketbox::run_import(
            &cli.root,
            &rocketbox::RocketboxArgs { source: source.clone(), only: only.clone(), all: *all, out: out.clone(), mid_url: mid_url.clone(), anim_url: anim_url.clone() },
        ),
        Cmd::Import { bbox, district, seed, out, module, reference, place, refresh, facing, front_offset, size } => import::run(
            &cli.root,
            &import::ImportArgs { bbox: bbox.clone(), district: district.clone(), seed: *seed, out: out.clone(), module: module.clone(), reference: reference.clone(), place: place.clone(), refresh: *refresh, facing: facing.clone(), front_offset: *front_offset, size: *size },
        ),
    }
}
