//! Importador Rocketbox (Microsoft, MIT): convierte la conversión glTF de los
//! 115 avatares (meshopt + WebP + cuantización + morphs sparse, que Bevy
//! rechaza) en GLB limpio por identidad con LOD0/1/2 y texturas KTX2/BC7.
//! El trabajo pesado lo hace `tools/rocketbox/import.mjs` (gltf-transform +
//! meshoptimizer + sharp) con `toktx`/`ktx` de KTX-Software; aquí se fija la
//! procedencia: hashes de la fuente, licencia MIT que viaja con los assets y
//! manifiesto con presupuestos.
//!
//! `cargo run -p city_tools -- rocketbox [--source <dir con mid.zip/anim.zip>]`
//! regenera las 22 identidades residentes en `assets/rocketbox/`.
//! `--all` genera los 115 en `.cache/rocketbox/assets-all/` (no en el repo).
//! `--mid-url/--anim-url` descargan la fuente si no está en local; en ambos
//! casos el SHA-256 debe coincidir con el fijado.

use crate::{Report, Status};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// SHA-256 fijados de la fuente usada en la prueba de concepto (2026-12-19).
const MID_SHA256: &str = "c54d79d3b184c2a99ca1ba474d08b945950da6f702c3b3b66ebeaa89272a567b";
const ANIM_SHA256: &str = "6207bf7754683273a734db57ea5aa4d6f02e14c464b38b0703fe0f8e12a14abf";
/// KTX-Software fijado (toktx/ktx para UASTC -> BC7). Solo Linux x86_64 se
/// descarga solo; en otra plataforma, instalar KTX-Software y OC_KTX_BIN.
const KTX_VERSION: &str = "4.4.2";
const KTX_TARBALL_SHA256: &str = "a8781bad05f9624edbf910b7f258cd0a4ba7d3e63b49ecc0a0ab440bf6a0a245";

/// Las 22 identidades residentes de la fase 2 (20 civiles + Police_Male_01/07;
/// Police_Male_05/06 fuera por la gorra de capitán blanco). El juego no carga
/// ninguna, salvo que se pida con `OC_PLAYER_IDENTITY`: su gente sale de
/// `npcs/fabrica`, que toma de estas el esqueleto y las animaciones.
pub const RESIDENT_IDS: [&str; 22] = [
    "Female_Adult_03",
    "Male_Adult_04",
    "Female_Adult_01",
    "Male_Adult_03",
    "Female_Adult_07",
    "Male_Adult_08",
    "Female_Adult_11",
    "Male_Adult_15",
    "Female_Adult_14",
    "Male_Adult_20",
    "Female_Adult_02",
    "Male_Adult_01",
    "Female_Adult_05",
    "Male_Adult_06",
    "Female_Adult_09",
    "Male_Adult_09",
    "Female_Adult_13",
    "Male_Adult_13",
    "Female_Adult_17",
    "Male_Adult_17",
    "Police_Male_01",
    "Police_Male_07",
];

/// Presupuesto (fase 1, vigente en fase 2) (plan de personajes): LOD0 ≤ 15k triángulos,
/// LOD1 ≈ 4k, LOD2 ≈ 1,5k, texturas residentes ≤ ~12 MB por identidad
/// (BC7 1K × 7 mapas con mips ≈ 9,8 MB) y ≤ 24 identidades residentes.
const MAX_LOD_TRIS: [u64; 3] = [15_000, 5_000, 2_500];
const MAX_TEXTURE_GPU_BYTES: u64 = 12_000_000;
const MAX_RESIDENT_IDENTITIES: usize = 24;
/// Texturas de toda la gente de `assets/npcs`, protagonista incluido, que sí se
/// carga entera: los ~216 MB del plan.
const MAX_NPCS_GPU_BYTES: u64 = 216_000_000;

pub struct RocketboxArgs {
    pub source: Option<PathBuf>,
    pub only: Option<String>,
    pub all: bool,
    pub out: Option<PathBuf>,
    pub mid_url: Option<String>,
    pub anim_url: Option<String>,
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd.output().map_err(|e| format!("{cmd:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{cmd:?} -> {}\n{}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn sha256(path: &Path) -> Result<String, String> {
    for (prog, args) in [("sha256sum", vec![]), ("shasum", vec!["-a", "256"])] {
        if let Ok(s) = run(Command::new(prog).args(&args).arg(path))
            && let Some(h) = s.split_whitespace().next()
        {
            return Ok(h.to_string());
        }
    }
    Err("no hay sha256sum ni shasum en PATH".into())
}

fn check_hash(path: &Path, want: &str, what: &str) -> Result<(), String> {
    let got = sha256(path)?;
    if got != want {
        return Err(format!("{what}: SHA-256 {got}, esperado {want} ({})", path.display()));
    }
    Ok(())
}

fn download(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    run(Command::new("curl").args(["-fsSL", "--max-time", "600", "-o"]).arg(dest).arg(url))?;
    Ok(())
}

/// Localiza mid.zip/anim.zip: --source, descarga por URL a la caché, caché
/// previa o la fuente de la prueba de concepto en /tmp.
fn locate_source(root: &Path, args: &RocketboxArgs) -> Result<PathBuf, String> {
    let cache = root.join(".cache/rocketbox/source");
    if let (Some(mid), Some(anim)) = (&args.mid_url, &args.anim_url) {
        download(mid, &cache.join("mid.zip"))?;
        download(anim, &cache.join("anim.zip"))?;
        return Ok(cache);
    }
    let candidates: Vec<PathBuf> = [
        args.source.clone(),
        Some(cache),
        Some(PathBuf::from("/tmp/rocketbox-poc")),
    ]
    .into_iter()
    .flatten()
    .collect();
    for dir in &candidates {
        if dir.join("mid.zip").exists() && dir.join("anim.zip").exists() {
            return Ok(dir.clone());
        }
    }
    Err(format!(
        "fuente Rocketbox no encontrada (buscado mid.zip+anim.zip en {}); \
         pasa --source <dir> o --mid-url/--anim-url",
        candidates.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join(", ")
    ))
}

/// Directorio con toktx/ktx: OC_KTX_BIN, PATH o descarga fijada a la caché.
fn ktx_bin(root: &Path) -> Result<PathBuf, String> {
    if let Ok(dir) = std::env::var("OC_KTX_BIN") {
        return Ok(PathBuf::from(dir));
    }
    if run(Command::new("toktx").arg("--version")).is_ok() {
        // En PATH: el script los invoca por ruta; se resuelve el directorio.
        if let Ok(p) = run(Command::new("which").arg("toktx"))
            && let Some(dir) = Path::new(p.trim()).parent()
        {
            return Ok(dir.to_path_buf());
        }
    }
    let dir = root.join(format!(".cache/rocketbox/KTX-Software-{KTX_VERSION}-Linux-x86_64/bin"));
    if dir.join("toktx").exists() && dir.join("ktx").exists() {
        return Ok(dir);
    }
    if !(cfg!(target_os = "linux") && cfg!(target_arch = "x86_64")) {
        return Err("instala KTX-Software y pasa OC_KTX_BIN=<dir con toktx/ktx>".into());
    }
    let tarball = root.join(".cache/rocketbox/ktx.tar.bz2");
    let url = format!(
        "https://github.com/KhronosGroup/KTX-Software/releases/download/v{KTX_VERSION}/KTX-Software-{KTX_VERSION}-Linux-x86_64.tar.bz2"
    );
    println!("descargando KTX-Software {KTX_VERSION}…");
    download(&url, &tarball)?;
    check_hash(&tarball, KTX_TARBALL_SHA256, "KTX-Software")?;
    run(Command::new("tar").arg("xjf").arg(&tarball).arg("-C").arg(root.join(".cache/rocketbox")))?;
    Ok(dir)
}

pub fn run_import(root: &Path, args: &RocketboxArgs) -> ExitCode {
    match import(root, args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rocketbox: {e}");
            ExitCode::FAILURE
        }
    }
}

fn import(root: &Path, args: &RocketboxArgs) -> Result<(), String> {
    let source = locate_source(root, args)?;
    check_hash(&source.join("mid.zip"), MID_SHA256, "mid.zip")?;
    check_hash(&source.join("anim.zip"), ANIM_SHA256, "anim.zip")?;
    println!("fuente verificada por hash: {}", source.display());

    let cache = root.join(".cache/rocketbox");
    let mid_dir = cache.join("extracted/mid");
    let anim_dir = cache.join("extracted/anim");
    for (zip, dir) in [("mid.zip", &mid_dir), ("anim.zip", &anim_dir)] {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        run(Command::new("unzip").args(["-oq"]).arg(source.join(zip)).arg("-d").arg(dir))?;
    }
    let n_avatars = std::fs::read_dir(&mid_dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".mid.glb"))
        .count();
    if n_avatars != 115 {
        return Err(format!("mid.zip trae {n_avatars} avatares, esperados 115"));
    }

    // Licencia MIT de Microsoft: viaja con los assets, sin tocar.
    let license = std::fs::read_to_string(anim_dir.join("LICENSE-ROCKETBOX.md"))
        .map_err(|e| format!("LICENSE-ROCKETBOX.md: {e}"))?;
    if !license.contains("MIT License") || !license.contains("Microsoft") {
        return Err("LICENSE-ROCKETBOX.md no es la MIT de Microsoft esperada".into());
    }

    let out = match (&args.out, args.all) {
        (Some(o), _) => root.join(o),
        (None, true) => cache.join("assets-all"),
        (None, false) => root.join("assets/rocketbox"),
    };
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    std::fs::write(out.join("LICENSE-ROCKETBOX.md"), &license).map_err(|e| e.to_string())?;
    if let Ok(credits) = std::fs::read_to_string(anim_dir.join("CREDITS.md")) {
        std::fs::write(out.join("CREDITS.md"), credits).map_err(|e| e.to_string())?;
    }

    // Dependencias Node fijadas por package-lock.json.
    let tools = root.join("tools/rocketbox");
    if !tools.join("node_modules").exists() {
        println!("instalando dependencias de tools/rocketbox (npm ci)…");
        run(Command::new("npm").arg("ci").arg("--no-audit").arg("--no-fund").current_dir(&tools))?;
    }

    let mut cmd = Command::new("node");
    cmd.arg(tools.join("import.mjs"))
        .arg("--mid").arg(&mid_dir)
        .arg("--anim").arg(&anim_dir)
        .arg("--out").arg(&out)
        .arg("--ktx-bin").arg(ktx_bin(root)?)
        .arg("--tmp").arg(cache.join("tmp-import"));
    if args.all {
        cmd.arg("--all");
    } else if let Some(only) = &args.only {
        cmd.arg("--only").arg(only);
    } else {
        cmd.arg("--only").arg(RESIDENT_IDS.join(","));
    }
    let stdout = run(&mut cmd)?;
    let identities: serde_json::Value =
        serde_json::from_str(&stdout).map_err(|e| format!("manifiesto del importador: {e}"))?;

    let manifest = serde_json::json!({
        "source": {
            "library": "Microsoft Rocketbox (conversión glTF, nivel mid)",
            "license": "MIT (Copyright (c) 2020 Microsoft), ver LICENSE-ROCKETBOX.md",
            "mid_zip_sha256": MID_SHA256,
            "anim_zip_sha256": ANIM_SHA256,
            "avatars_in_source": n_avatars,
        },
        "pipeline": "meshopt descomprimido, des-cuantizado a f32, morphs faciales retirados, clips walk/idle_breathe/stroll por nombre de hueso en sitio (sin root motion: rampa horizontal de pelvis retirada), texturas KTX2/BC7+zstd, LOD1 ~45% LOD2 ~16% (meshoptimizer)",
        "budgets": {
            "lod_max_triangles": MAX_LOD_TRIS,
            "texture_gpu_max_bytes_per_identity": MAX_TEXTURE_GPU_BYTES,
            "max_resident_identities": MAX_RESIDENT_IDENTITIES,
        },
        "identities": identities,
    });
    std::fs::write(
        out.join("manifiesto.json"),
        serde_json::to_string_pretty(&manifest).unwrap() + "\n",
    )
    .map_err(|e| e.to_string())?;

    let list = manifest["identities"].as_array().cloned().unwrap_or_default();
    for id in &list {
        let lods = id["lods"].as_array().cloned().unwrap_or_default();
        let tris: Vec<String> = lods.iter().map(|l| l["tris"].to_string()).collect();
        println!(
            "{}: LOD {} tris, texturas {:.1} MB disco / {:.1} MB GPU",
            id["id"].as_str().unwrap_or("?"),
            tris.join("/"),
            id["texture_bytes"].as_u64().unwrap_or(0) as f64 / 1e6,
            id["texture_gpu_bytes"].as_u64().unwrap_or(0) as f64 / 1e6,
        );
    }
    println!("{} identidades en {}", list.len(), out.display());
    Ok(())
}

/// Comprobación 8 de `validate`: manifiestos de Rocketbox y de la gente de
/// `npcs/fabrica`, presupuestos, GLB limpio para Bevy (sin extensiones
/// requeridas, clip walk, imágenes KTX2 BC7 externas) y licencias presentes.
/// Con LFS sin descargar, no aplica.
pub fn validate(root: &Path, report: &mut Report) {
    let credits = |folder: &str, file: &str, words: &[&str]| {
        let text = std::fs::read_to_string(root.join("assets").join(folder).join(file)).unwrap_or_default();
        match words.iter().find(|word| !text.contains(**word)) {
            Some(word) => Err(format!("{file} ausente o sin «{word}»")),
            None => Ok(()),
        }
    };
    let license = credits("rocketbox", "LICENSE-ROCKETBOX.md", &["MIT License", "Microsoft"]);
    let list = check_people(root, "rocketbox", "cargo run -p city_tools -- rocketbox", license, report);
    if list.len() > MAX_RESIDENT_IDENTITIES {
        report.add("rocketbox", 8, Status::Error, format!("{} identidades > {MAX_RESIDENT_IDENTITIES}", list.len()));
    }
    // Las atribuciones que piden los datos del generador (CC BY).
    let license = credits("npcs", "CREDITS.md", &["Lee Perry-Smith", "Elvaerwyn", "Thomas Tolkien", "GNM", "Cdevida"]);
    let list = check_people(root, "npcs", "npcs/fabrica.sh", license, report);
    // Los que están en reserva no se cargan.
    let gpu: u64 = list.iter().filter(|id| id["reserve"] != true).filter_map(|id| id["texture_gpu_bytes"].as_u64()).sum();
    if gpu > MAX_NPCS_GPU_BYTES {
        report.add("npcs", 8, Status::Error, format!("texturas de toda la gente: {gpu} bytes > {MAX_NPCS_GPU_BYTES}"));
    }
    for error in unmet(&root.join("assets/npcs"), &list) {
        report.add("npcs", 8, Status::Error, error);
    }
    check_moves(root, report);
}

/// Quien el juego llama por su nombre: el protagonista, los dos del combate de aura y quien vende el periódico.
const NAMED: [&str; 4] = ["Protagonista", "Chaval_67", "Aqua_Paws", "Vecino_21"];
const CLIPS: [&str; 4] = ["idle_breathe", "walk", "run", "crouch"];
/// Los huesos por los que el juego coge a la gente; los de brazos y piernas, con su lado delante.
const TRUNK: [&str; 6] = ["Pelvis", "Spine", "Spine1", "Spine2", "Neck", "Head"];
const LIMBS: [&str; 8] = ["Clavicle", "UpperArm", "Forearm", "Hand", "Thigh", "Calf", "Foot", "Toe0"];

/// Los uniformes que pide una ciudad y no lleva ningún policía. Solo avisa: la gente se cambia sin
/// tocar las ciudades, y mientras tanto salen los policías de siempre.
pub fn check_uniforms(root: &Path, city: &Path, report: &mut Report) {
    let Ok(city) = city_proto::city::City::read(city) else { return };
    let people = std::fs::read_to_string(root.join("assets/npcs/manifiesto.json")).unwrap_or_default();
    let people: serde_json::Value = serde_json::from_str(&people).unwrap_or_default();
    let list = people["identities"].as_array().cloned().unwrap_or_default();
    for missing in missing_uniforms(&city.file.police, &list) {
        report.add("policía", 8, Status::Warning, missing);
    }
}

fn missing_uniforms(police: &city_proto::city::Police, list: &[serde_json::Value]) -> Vec<String> {
    let worn: std::collections::BTreeSet<&str> = list.iter().filter(|own| own["trade"] == "police").filter_map(|own| own["uniform"].as_str()).collect();
    let asked = [&police.patrol, &police.backup].into_iter().flatten();
    let missing = asked.filter(|name| !worn.contains(name.as_str()));
    let there = worn.iter().copied().collect::<Vec<_>>().join(", ");
    missing.map(|name| format!("ningún policía lleva el uniforme «{name}»: saldrán los de siempre. Hay: {there}")).collect()
}

/// Lo que open-city pide a su gente y no se cumple (`AGENTS.md`). Lo que pesa cada uno lo mira
/// [`check_people`].
fn unmet(dir: &Path, list: &[serde_json::Value]) -> Vec<String> {
    let mut errors = Vec::new();
    for name in NAMED {
        if !list.iter().any(|own| own["id"] == name && own["reserve"] != true) {
            errors.push(format!("falta {name}, a quien el juego llama por su nombre"));
        }
    }
    let out = |trade: &[&str]| list.iter().filter(|own| own["reserve"] != true && trade.iter().any(|t| own["trade"] == *t)).count();
    let (police, others) = (out(&["police"]), out(&["player", "show"]));
    let civilians = list.iter().filter(|own| own["reserve"] != true).count() - police - others;
    if police == 0 {
        errors.push("no hay ningún policía".into());
    }
    // Se reparten de once en once (`CIVILIAN_STEP`).
    if civilians == 0 || civilians.is_multiple_of(11) {
        errors.push(format!("{civilians} vecinos: tiene que haber, y no pueden ser múltiplo de 11"));
    }
    let sides = LIMBS.iter().flat_map(|bone| ["L", "R"].map(|side| format!("Bip01 {side} {bone}")));
    let fingers = (0..5).flat_map(|finger| ["", "1", "2"].map(|joint| format!("Finger{finger}{joint}")));
    let fingers = fingers.flat_map(|bone| ["L", "R"].map(|side| format!("Bip01 {side} {bone}")));
    let bones: Vec<String> = TRUNK.iter().map(|bone| format!("Bip01 {bone}")).chain(sides).chain(fingers).collect();
    for own in list {
        let name = own["id"].as_str().unwrap_or("?");
        let plain = |name: &str| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !own["uniform"].is_null() && !own["uniform"].as_str().is_some_and(plain) {
            errors.push(format!("{name}: `uniform` es un nombre en minúsculas y con guiones, como «guardia-civil»"));
        }
        for key in ["walk_speed", "run_speed"] {
            if own[key].as_f64().is_none_or(|speed| speed <= 0.0) {
                errors.push(format!("{name}: sin {key}"));
            }
        }
        for lod in 0..MAX_LOD_TRIS.len() {
            // Lo que falte o no se pueda abrir ya lo dice `check_glb`.
            let Some(json) = read_maybe_lfs(&dir.join(name).join(format!("lod{lod}.glb"))).ok().and_then(|bytes| glb_json(&bytes).ok()) else { continue };
            let has = |list: &str, name: &str| json[list].as_array().into_iter().flatten().any(|own| own["name"] == name);
            errors.extend(CLIPS.iter().filter(|clip| !has("animations", clip)).map(|clip| format!("{name} lod{lod}: sin la animación {clip}")));
            errors.extend(bones.iter().filter(|bone| !has("nodes", bone)).map(|bone| format!("{name} lod{lod}: sin el hueso {bone}")));
        }
    }
    errors
}

/// La descripción que va al principio de un GLB.
fn glb_json(bytes: &[u8]) -> Result<serde_json::Value, String> {
    if bytes.len() < 20 || &bytes[0..4] != b"glTF" {
        return Err("no es GLB".into());
    }
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(bytes.get(20..20 + length).ok_or("GLB cortado")?).map_err(|e| format!("JSON GLB: {e}"))
}

/// La biblioteca de movimientos: cada paquete de su índice, y los créditos que tienen que ir con ella.
fn check_moves(root: &Path, report: &mut Report) {
    let dir = root.join("assets/movimientos");
    let read = |file: &str| std::fs::read_to_string(dir.join(file)).unwrap_or_default();
    let list: Vec<serde_json::Value> = serde_json::from_str(&read("indice.json")).unwrap_or_default();
    // El índice dice «acción» y el archivo es `accion.npc`.
    let plain = |pack: &str| pack.replace('ó', "o").replace('í', "i");
    let packs: std::collections::BTreeSet<String> = list.iter().filter_map(|own| own["etiquetas"]["paquete"].as_str().map(plain)).collect();
    let mut errors: Vec<String> = Vec::new();
    if packs.is_empty() {
        errors.push("indice.json ausente o vacío".into());
    }
    if !["Cdevida", "Microsoft", "Carnegie Mellon"].iter().all(|word| read("CREDITOS.md").contains(word)) {
        errors.push("CREDITOS.md ausente o incompleto".into());
    }
    errors.extend(packs.iter().filter(|pack| !dir.join(format!("{pack}.npc")).exists()).map(|pack| format!("falta {pack}.npc")));
    if errors.is_empty() {
        report.add("movimientos", 8, Status::Ok, format!("{} movimientos en {} paquetes, licencias presentes", list.len(), packs.len()));
    }
    for error in errors {
        report.add("movimientos", 8, Status::Error, error);
    }
}

/// Comprueba las personas de `assets/<folder>` y devuelve su manifiesto.
fn check_people(root: &Path, folder: &str, maker: &str, license: Result<(), String>, report: &mut Report) -> Vec<serde_json::Value> {
    let dir = root.join("assets").join(folder);
    let text = match std::fs::read_to_string(dir.join("manifiesto.json")) {
        Ok(text) => text,
        Err(_) => {
            report.add(folder, 8, Status::Error, format!("falta assets/{folder}/manifiesto.json ({maker})"));
            return Vec::new();
        }
    };
    let manifest: serde_json::Value = match serde_json::from_str(&text) {
        Ok(m) => m,
        Err(e) => {
            report.add(folder, 8, Status::Error, format!("manifiesto.json: {e}"));
            return Vec::new();
        }
    };
    let mut errors = 0;
    let mut fail = |text: String| {
        errors += 1;
        report.add(folder, 8, Status::Error, text);
    };
    if let Err(e) = license {
        fail(e);
    }
    let identities = manifest["identities"].as_array().cloned().unwrap_or_default();
    let mut lfs_pending = false;
    for id in &identities {
        let name = id["id"].as_str().unwrap_or("?");
        if id["texture_gpu_bytes"].as_u64().unwrap_or(u64::MAX) > MAX_TEXTURE_GPU_BYTES {
            fail(format!("{name}: texturas GPU por encima de presupuesto"));
        }
        for (lod, max) in MAX_LOD_TRIS.iter().enumerate() {
            let tris = id["lods"][lod]["tris"].as_u64().unwrap_or(u64::MAX);
            if tris > *max {
                fail(format!("{name} lod{lod}: {tris} tris > {max}"));
            }
            match check_glb(&dir.join(name).join(format!("lod{lod}.glb"))) {
                Ok(()) => {}
                Err(e) if e == "lfs" => lfs_pending = true,
                Err(e) => fail(format!("{name} lod{lod}: {e}")),
            }
        }
        for tex in id["textures"].as_array().cloned().unwrap_or_default() {
            let file = tex["file"].as_str().unwrap_or("?");
            match check_ktx2(&dir.join(name).join(file)) {
                Ok(()) => {}
                Err(e) if e == "lfs" => lfs_pending = true,
                Err(e) => fail(format!("{name} {file}: {e}")),
            }
        }
    }
    if errors == 0 {
        let count = identities.len();
        if lfs_pending {
            report.add(folder, 8, Status::NotApplicable, format!("{count} identidades en manifiesto; binarios LFS sin descargar"));
        } else {
            report.add(folder, 8, Status::Ok, format!("{count} identidades, LOD/texturas en presupuesto, GLB limpio Bevy, licencias presentes"));
        }
    }
    identities
}

fn read_maybe_lfs(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.starts_with(b"version https://git-lfs.github.com") {
        return Err("lfs".into());
    }
    Ok(bytes)
}

fn check_glb(path: &Path) -> Result<(), String> {
    let bytes = read_maybe_lfs(path)?;
    let json = glb_json(&bytes)?;
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    if json.get("extensionsRequired").is_some() {
        return Err(format!("extensionsRequired presente: {}", json["extensionsRequired"]));
    }
    let anims: Vec<&str> = json["animations"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x["name"].as_str()).collect())
        .unwrap_or_default();
    if !anims.contains(&"walk") {
        return Err(format!("sin clip walk (hay {anims:?})"));
    }
    // Clips en sitio: la pelvis no puede traer desplazamiento horizontal
    // neto (root motion); el avance lo hace el sistema de movimiento.
    // Quedan el balanceo vertical y desviaciones < 15 cm dentro del ciclo.
    for anim in json["animations"].as_array().cloned().unwrap_or_default() {
        for ch in anim["channels"].as_array().cloned().unwrap_or_default() {
            let node = ch["target"]["node"].as_u64().unwrap_or(u64::MAX) as usize;
            let is_pelvis = json["nodes"][node]["name"] == "Bip01 Pelvis";
            if is_pelvis && ch["target"]["path"] == "translation" {
                let sampler = ch["sampler"].as_u64().unwrap_or(u64::MAX) as usize;
                let out = anim["samplers"][sampler]["output"].as_u64().unwrap_or(u64::MAX) as usize;
                // Los accessors de animación no traen min/max: se lee el
                // chunk BIN (f32 VEC3, con stride si lo hay).
                let acc = &json["accessors"][out];
                let view = &json["bufferViews"][acc["bufferView"].as_u64().unwrap_or(u64::MAX) as usize];
                let bin_off = 20 + json_len + 8;
                let base = bin_off
                    + view["byteOffset"].as_u64().unwrap_or(0) as usize
                    + acc["byteOffset"].as_u64().unwrap_or(0) as usize;
                let stride = view["byteStride"].as_u64().unwrap_or(12) as usize;
                let count = acc["count"].as_u64().unwrap_or(0) as usize;
                let mut lo = [f32::MAX; 3];
                let mut hi = [f32::MIN; 3];
                for i in 0..count {
                    for c in 0..3 {
                        let at = base + i * stride + c * 4;
                        let v = f32::from_le_bytes(
                            bytes[at..at + 4].try_into().map_err(|_| "GLB truncado")?,
                        );
                        lo[c] = lo[c].min(v);
                        hi[c] = hi[c].max(v);
                    }
                }
                for c in [0usize, 2] {
                    let range = f64::from(hi[c] - lo[c]);
                    if range > 0.15 {
                        return Err(format!(
                            "clip {} con root motion: pelvis eje {c} recorre {range:.2} m",
                            anim["name"].as_str().unwrap_or("?")
                        ));
                    }
                }
            }
        }
    }
    for mesh in json["meshes"].as_array().cloned().unwrap_or_default() {
        for prim in mesh["primitives"].as_array().cloned().unwrap_or_default() {
            // Los gestos de la cara: Bevy no lee los que solo guardan los puntos que se mueven (`sparse`).
            let targets = prim["targets"].as_array().into_iter().flatten().filter_map(|target| target.as_object());
            if targets.flat_map(|target| target.values()).any(|at| at.as_u64().is_none_or(|at| !json["accessors"][at as usize]["sparse"].is_null())) {
                return Err("gestos en formato sparse, que Bevy rechaza".into());
            }
        }
    }
    for img in json["images"].as_array().cloned().unwrap_or_default() {
        if img["mimeType"] != "image/ktx2" || img.get("uri").is_none() {
            return Err(format!("imagen no KTX2 externa: {img}"));
        }
    }
    Ok(())
}

fn check_ktx2(path: &Path) -> Result<(), String> {
    let bytes = read_maybe_lfs(path)?;
    const MAGIC: &[u8] = b"\xabKTX 20\xbb\r\n\x1a\n";
    if bytes.len() < 32 || &bytes[0..12] != MAGIC {
        return Err("no es KTX2".into());
    }
    // vkFormat en el offset 12: 145 = BC7_UNORM_BLOCK, 146 = BC7_SRGB_BLOCK.
    let vk = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    if vk != 145 && vk != 146 {
        return Err(format!("vkFormat {vk}, esperado BC7 (145/146)"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lo que no lleve ningún policía se avisa por su nombre; un militar no lo es.
    #[test]
    fn a_city_is_told_which_uniforms_nobody_wears() {
        let own = |trade: &str, uniform: Option<&str>| serde_json::json!({"trade": trade, "uniform": uniform});
        let list = [own("police", Some("verde")), own("police", None), own("military", Some("caqui"))];
        let ask = |patrol: Option<&str>, backup: Option<&str>| missing_uniforms(&city_proto::city::Police { patrol: patrol.map(Into::into), backup: backup.map(Into::into) }, &list);
        assert!(ask(None, None).is_empty() && ask(Some("verde"), None).is_empty());
        let missing = ask(Some("verde"), Some("caqui"));
        assert!(missing.len() == 1 && missing[0].contains("«caqui»") && missing[0].ends_with("Hay: verde"), "{missing:?}");
    }
}
