//! `city_tools import` (docs/PLAN_IMPORTAR_MAPA.md, fase 1): descarga edificios del Catastro
//! INSPIRE BU (WFS, con caché local), elige una manzana/edificio y escribe una parcela
//! `Imported` (solo `manifest.toml`; la geometría la genera `city_procgen`).
//!
//! Fuentes y licencias: docs/FUENTES_Y_LICENCIAS.md. Aquí no se usa OpenStreetMap (ODbL).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub struct ImportArgs {
    pub bbox: String,
    pub district: String,
    pub seed: u64,
    pub out: PathBuf,
    pub module: String,
    pub reference: Option<String>,
    pub place: Option<String>,
    pub refresh: bool,
    /// Lado de fachada de la parcela: North, East, South o West.
    pub facing: String,
    /// Retranqueo de la fachada desde el borde frontal de la parcela (m).
    pub front_offset: f32,
    /// Clase de tamaño forzada (16, 32 o 64); por defecto, la que cubre la huella.
    pub size: Option<u32>,
}

#[derive(Debug, Clone)]
struct BuildingInfo {
    use_: String,
    year: Option<u32>,
}

#[derive(Debug, Clone)]
struct Part {
    id: String, // p. ej. 0511002DD7801B_part2
    reference: String,
    floors: i32,
    /// Anillos exteriores en (lon, lat).
    rings: Vec<Vec<(f64, f64)>>,
}

const WFS: &str = "https://ovc.catastro.meh.es/INSPIRE/wfsBU.aspx";

pub fn run(root: &Path, args: &ImportArgs) -> ExitCode {
    match import(root, args) {
        Ok(report) => {
            print!("{report}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("import: {e}");
            ExitCode::FAILURE
        }
    }
}

fn import(root: &Path, args: &ImportArgs) -> Result<String, String> {
    let bbox = parse_bbox(&args.bbox)?;
    let district = parse_pair(&args.district, true)?;
    let module = parse_pair(&args.module, false)?;
    if module.0 > 15 || module.1 > 15 {
        return Err("módulo fuera de rango 0..=15".into());
    }
    if !matches!(args.facing.as_str(), "North" | "East" | "South" | "West") {
        return Err(format!("--facing «{}»: se espera North, East, South o West", args.facing));
    }
    if !(0.0..=12.0).contains(&args.front_offset) {
        return Err("--front-offset fuera de rango 0..=12".into());
    }
    let bu = download(root, "bu", "bu:Building", bbox, args.refresh)?;
    let bupart = download(root, "bupart", "bu:BuildingPart", bbox, args.refresh)?;
    let buildings = parse_buildings(&bu);
    let parts = parse_parts(&bupart);
    if buildings.is_empty() || parts.is_empty() {
        return Err(
            "la respuesta INSPIRE no contiene edificios/partes (¿bbox sin edificación?)".into(),
        );
    }

    let mut included: Vec<(Part, Vec<(f64, f64)>, f64)> = Vec::new(); // parte, anillo, área m²
    let mut discarded: Vec<String> = Vec::new();
    for part in &parts {
        for ring in &part.rings {
            let area = ring_area_m2(ring);
            let (clon, clat) = centroid(ring);
            let why = if args
                .reference
                .as_ref()
                .is_some_and(|r| &part.reference != r)
            {
                Some("otra referencia (filtro --ref)".to_string())
            } else if part.floors < 1 {
                Some(format!(
                    "{} plantas sobre rasante (andén, cubierta o patio)",
                    part.floors
                ))
            } else if !(bbox.0..=bbox.2).contains(&clon) || !(bbox.1..=bbox.3).contains(&clat) {
                Some("centroide fuera del bbox".to_string())
            } else if area < 15.0 {
                Some(format!("huella de {area:.0} m² (< 15 m²)"))
            } else if !buildings.contains_key(&part.reference) {
                Some("sin Building asociado en la respuesta".to_string())
            } else {
                None
            };
            match why {
                Some(w) => discarded.push(format!("{}: {w}", part.id)),
                None => included.push((part.clone(), ring.clone(), area)),
            }
        }
    }
    if included.is_empty() {
        return Err(format!(
            "ningún volumen aprovechable; descartados: {}",
            discarded.join("; ")
        ));
    }
    // Una parcela por ejecución: la manzana (5 primeros dígitos) más cercana al centro del bbox.
    let centre = ((bbox.0 + bbox.2) / 2.0, (bbox.1 + bbox.3) / 2.0);
    let mut by_block: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, (p, _, _)) in included.iter().enumerate() {
        by_block
            .entry(p.reference[..5].to_string())
            .or_default()
            .push(i);
    }
    let block = by_block
        .iter()
        .min_by(|a, b| {
            let dist = |idxs: &Vec<usize>| {
                idxs.iter()
                    .map(|&i| {
                        let c = centroid(&included[i].1);
                        (c.0 - centre.0).powi(2) + (c.1 - centre.1).powi(2)
                    })
                    .fold(f64::MAX, f64::min)
            };
            dist(a.1)
                .partial_cmp(&dist(b.1))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(k, _)| k.clone())
        .unwrap();
    let mut selected = Vec::new();
    for (i, item) in included.into_iter().enumerate() {
        if item.0.reference.starts_with(&block) {
            selected.push(item);
        } else {
            discarded.push(format!(
                "{}: otra manzana ({}); una parcela por ejecución, usa --ref/--bbox",
                item.0.id,
                &item.0.reference[..5]
            ));
            let _ = i;
        }
    }
    selected.sort_by(|a, b| a.0.id.cmp(&b.0.id));

    // Origen: centro del envolvente de lo seleccionado.
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (_, ring, _) in &selected {
        for &(lon, lat) in ring {
            lo = (lo.0.min(lon), lo.1.min(lat));
            hi = (hi.0.max(lon), hi.1.max(lat));
        }
    }
    let origin = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    // Metros locales (este, norte) desde lon/lat: aproximación equirrectangular, error <0,1 %
    // en el tamaño de una manzana.
    let m_lon = 111_320.0 * (origin.1.to_radians()).cos();
    let m_lat = 110_540.0;
    let to_en = |ring: &[(f64, f64)]| -> Vec<[f64; 2]> {
        ring.iter()
            .map(|&(lon, lat)| [(lon - origin.0) * m_lon, (lat - origin.1) * m_lat])
            .collect()
    };
    let en: Vec<Vec<[f64; 2]>> = selected.iter().map(|(_, r, _)| to_en(r)).collect();

    // Giro: la arista más larga del volumen mayor queda horizontal y su cara exterior
    // mira a −Z local (un anexo puede tener una arista más larga que la fachada principal).
    let main = selected
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.2.partial_cmp(&b.1.2).unwrap())
        .map(|(i, _)| i)
        .unwrap_or(0);
    let (u, rotation_deg) = longest_edge_axis(&en[main..main + 1]);
    let v = [-u[1], u[0]];
    let mut local: Vec<Vec<[f32; 2]>> = en
        .iter()
        .map(|ring| {
            let pts: Vec<[f32; 2]> = ring
                .iter()
                .map(|p| {
                    [
                        (p[0] * u[0] + p[1] * u[1]) as f32,
                        (p[0] * v[0] + p[1] * v[1]) as f32,
                    ]
                })
                .collect();
            simplify(&pts, 0.28)
        })
        .collect();

    // Volúmenes cubiertos: las partes catastrales se solapan en planta (volúmenes por
    // franjas de altura). Una parte cuya huella cae dentro de otra de igual o mayor
    // altura no aporta exterior: se descarta y se declara en el informe.
    {
        let area_of = |poly: &[[f32; 2]]| {
            let mut a = 0.0f32;
            for i in 0..poly.len() {
                let (x1, y1) = (poly[i][0], poly[i][1]);
                let (x2, y2) = (poly[(i + 1) % poly.len()][0], poly[(i + 1) % poly.len()][1]);
                a += x1 * y2 - x2 * y1;
            }
            (a / 2.0).abs()
        };
        let inside = |pt: [f32; 2], poly: &[[f32; 2]]| {
            let mut ins = false;
            let mut j = poly.len() - 1;
            for i in 0..poly.len() {
                let (xi, zi) = (poly[i][0], poly[i][1]);
                let (xj, zj) = (poly[j][0], poly[j][1]);
                if (zi > pt[1]) != (zj > pt[1]) && pt[0] < (xj - xi) * (pt[1] - zi) / (zj - zi) + xi {
                    ins = !ins;
                }
                j = i;
            }
            ins
        };
        let mut keep = vec![true; selected.len()];
        for i in 0..selected.len() {
            for j in 0..selected.len() {
                if i == j || selected[j].0.floors < selected[i].0.floors {
                    continue;
                }
                if area_of(&local[j]) <= area_of(&local[i]) {
                    continue;
                }
                // Dentro o sobre el borde (las partes comparten lindes): vértices y
                // puntos medios de arista, con tolerancia de 0,35 m al polígono mayor.
                let near = |pt: [f32; 2], poly: &[[f32; 2]]| {
                    if inside(pt, poly) {
                        return true;
                    }
                    (0..poly.len()).any(|k| {
                        let a = poly[k];
                        let b = poly[(k + 1) % poly.len()];
                        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                        let len2 = (dx * dx + dz * dz).max(1e-6);
                        let t = (((pt[0] - a[0]) * dx + (pt[1] - a[1]) * dz) / len2).clamp(0.0, 1.0);
                        let (ex, ez) = (a[0] + dx * t - pt[0], a[1] + dz * t - pt[1]);
                        ex * ex + ez * ez < 0.35 * 0.35
                    })
                };
                let samples: Vec<[f32; 2]> = local[i]
                    .iter()
                    .enumerate()
                    .flat_map(|(k, pt)| {
                        let next = local[i][(k + 1) % local[i].len()];
                        [*pt, [(pt[0] + next[0]) / 2.0, (pt[1] + next[1]) / 2.0]]
                    })
                    .collect();
                let inside_count = samples.iter().filter(|pt| near(**pt, &local[j])).count();
                if inside_count * 5 >= samples.len() * 4 {
                    keep[i] = false;
                    discarded.push(format!(
                        "{}: volumen cubierto por {} (solape en planta de las partes catastrales)",
                        selected[i].0.id, selected[j].0.id
                    ));
                    break;
                }
            }
        }
        let mut sel2 = Vec::new();
        let mut loc2 = Vec::new();
        for (i, item) in selected.into_iter().enumerate() {
            if keep[i] {
                sel2.push(item);
                loc2.push(local[i].clone());
            }
        }
        selected = sel2;
        local = loc2;
        if selected.is_empty() {
            return Err("todos los volúmenes quedaron cubiertos por otros".into());
        }
    }

    // Clase de tamaño que cubre la manzana y desplazamiento: centrada en x, fachada a
    // --front-offset del borde frontal de la parcela (acera delante, documento 04 §2).
    let (mut lx, mut hx, mut lz, mut hz) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for ring in &local {
        for p in ring {
            lx = lx.min(p[0]);
            hx = hx.max(p[0]);
            lz = lz.min(p[1]);
            hz = hz.max(p[1]);
        }
    }
    let extent = (hx - lx).max(hz - lz);
    let size = if let Some(forced) = args.size {
        if !matches!(forced, 16 | 32 | 64) {
            return Err("--size: se espera 16, 32 o 64".into());
        }
        if extent > forced as f32 {
            return Err(format!(
                "la huella mide {extent:.0} m y no cabe en la clase forzada {forced}"
            ));
        }
        forced
    } else if extent <= 16.0 {
        16
    } else if extent <= 32.0 {
        32
    } else if extent <= 64.0 {
        64
    } else {
        return Err(format!(
            "la manzana mide {extent:.0} m y supera la clase 64: pártela por edificios con --ref o un --bbox menor (plan §2.1)"
        ));
    };
    let shift = [-(lx + hx) / 2.0, -(size as f32) / 2.0 + args.front_offset - lz];
    for ring in &mut local {
        for p in ring {
            p[0] = round2(p[0] + shift[0]);
            p[1] = round2(p[1] + shift[1]);
        }
    }

    let folder = format!(
        "d{}_{}_m{:02}_{:02}",
        district.0, district.1, module.0, module.1
    );
    let place = args
        .place
        .clone()
        .unwrap_or_else(|| format!("Manzana {block} (Catastro INSPIRE)"));
    let mut manifest = String::new();
    manifest.push_str(&format!(
        "# Parcela importada por `city_tools import` (docs/PLAN_IMPORTAR_MAPA.md, fase 1).\n\
         # Huella y plantas: Catastro INSPIRE BU, D. G. del Catastro (atribución, CC BY 4.0).\n\
         # Geometría: city_procgen. Sin datos OpenStreetMap (docs/FUENTES_Y_LICENCIAS.md).\n\
         district = [{}, {}]\nmodule = [{}, {}]\nsize = \"{size}x{size}\"\nfacing = \"{}\"\n\
         authors = [\"Proyecto Open City\", \"Dirección General del Catastro (datos de huella y plantas)\"]\n\
         license = \"CC-BY-4.0\"\n\
         provenance = \"Huella y plantas del Catastro INSPIRE BU (D. G. del Catastro), atribución CC BY 4.0; geometría generada por city_procgen; sin datos OpenStreetMap\"\n\n\
         [source]\nkind = \"imported\"\nseed = {}\ngenerator_version = {}\nplace = \"{}\"\n\
         origin_lon_lat = [{:.6}, {:.6}]\nrotation_deg = {:.2}\n",
        district.0,
        district.1,
        module.0,
        module.1,
        args.facing,
        args.seed,
        city_procgen::imported::IMPORTED_GENERATOR_VERSION,
        escape(&place),
        origin.0,
        origin.1,
        rotation_deg,
    ));
    for ((part, _, _), ring) in selected.iter().zip(&local) {
        let info = &buildings[&part.reference];
        manifest.push_str(&format!(
            "\n[[source.buildings]]\nreference = \"{}\"\nfloors = {}\nuse = \"{}\"\n",
            part.id,
            part.floors,
            escape(&info.use_)
        ));
        if let Some(y) = info.year {
            manifest.push_str(&format!("year = {y}\n"));
        }
        let pts: Vec<String> = ring
            .iter()
            .map(|p| format!("[{:.2}, {:.2}]", p[0], p[1]))
            .collect();
        manifest.push_str(&format!("polygon = [{}]\n", pts.join(", ")));
    }

    // Comprobación inmediata: el manifiesto parsea y el generador produce la parcela.
    let parsed = city_proto::ParcelManifest::from_toml(&manifest).map_err(|e| e.to_string())?;
    let (_, generated) = city_procgen::expand_manifest(&parsed)
        .map_err(|e| e.to_string())?
        .ok_or("la parcela importada no se expandió")?;

    let dir = root.join(&args.out).join(&folder);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("manifest.toml"), &manifest).map_err(|e| e.to_string())?;

    let mut report = format!(
        "Parcela {folder} ({size}x{size}) en {} — manzana {block}, {} volúmenes, {} nodos, altura {:.1} m\nIncluidos:\n",
        dir.display(),
        selected.len(),
        generated.nodes.len(),
        generated.height_m
    );
    for (part, _, area) in &selected {
        let info = &buildings[&part.reference];
        report.push_str(&format!(
            "  {} — {} plantas, uso {}, año {}, huella {:.0} m²\n",
            part.id,
            part.floors,
            info.use_,
            info.year
                .map(|y| y.to_string())
                .unwrap_or_else(|| "—".into()),
            area
        ));
    }
    report.push_str(&format!("Descartados ({}):\n", discarded.len()));
    for d in discarded.iter().take(40) {
        report.push_str(&format!("  {d}\n"));
    }
    if discarded.len() > 40 {
        report.push_str(&format!("  … y {} más\n", discarded.len() - 40));
    }
    Ok(report)
}

fn parse_bbox(s: &str) -> Result<(f64, f64, f64, f64), String> {
    let v: Vec<f64> = s
        .split(',')
        .map(|x| x.trim().parse())
        .collect::<Result<_, _>>()
        .map_err(|_| "bbox: se espera lon,lat,lon,lat".to_string())?;
    if v.len() != 4 || v[0] >= v[2] || v[1] >= v[3] {
        return Err("bbox: se espera lon_min,lat_min,lon_max,lat_max".into());
    }
    Ok((v[0], v[1], v[2], v[3]))
}

/// `1` -> (1, 0); `1,0` -> (1, 0). Para módulo exige el par.
fn parse_pair(s: &str, single_ok: bool) -> Result<(i32, i32), String> {
    let v: Vec<i32> = s
        .split(',')
        .map(|x| x.trim().parse())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("«{s}»: se espera un entero o un par a,b"))?;
    match v.as_slice() {
        [a] if single_ok => Ok((*a, 0)),
        [a, b] => Ok((*a, *b)),
        _ => Err(format!("«{s}»: se espera un entero o un par a,b")),
    }
}

/// Descarga WFS con caché en `.cache/catastro/` (el servicio no está para volcados).
fn download(
    root: &Path,
    kind: &str,
    type_name: &str,
    bbox: (f64, f64, f64, f64),
    refresh: bool,
) -> Result<String, String> {
    let key = format!(
        "{kind}_{:.5}_{:.5}_{:.5}_{:.5}",
        bbox.0, bbox.1, bbox.2, bbox.3
    )
    .replace('-', "m")
    .replace('.', "p");
    let dir = root.join(".cache/catastro");
    let path = dir.join(format!("{key}.gml"));
    if !refresh && let Ok(text) = std::fs::read_to_string(&path) {
        return Ok(text);
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // WFS 2.0 con EPSG:4326: el bbox va en orden lat,lon.
    let url = format!(
        "{WFS}?service=WFS&version=2.0.0&request=GetFeature&typeNames={type_name}&bbox={},{},{},{},EPSG:4326&srsName=EPSG:4326",
        bbox.1, bbox.0, bbox.3, bbox.2
    );
    let tmp = dir.join(format!("{key}.tmp"));
    let status = std::process::Command::new("curl")
        .args([
            "-fsSL",
            "-m",
            "60",
            "--retry",
            "2",
            "--retry-delay",
            "2",
            "-o",
        ])
        .arg(&tmp)
        .arg(&url)
        .status()
        .map_err(|e| format!("no se pudo ejecutar curl (dependencia de city_tools import): {e}"))?;
    if !status.success() {
        return Err(format!("descarga INSPIRE fallida ({status}): {url}"));
    }
    let text = std::fs::read_to_string(&tmp).map_err(|e| e.to_string())?;
    if !text.contains("FeatureCollection") {
        let snippet: String = text.chars().take(300).collect();
        return Err(format!("respuesta INSPIRE inesperada: {snippet}"));
    }
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(text)
}

/// Texto entre `<tag...>` y `</tag>` dentro de `s` (primera aparición).
fn tag_text<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let i = s.find(&open)? + open.len();
    let gt = s[i..].find('>')? + i;
    if s[i..gt].contains("nil=\"true\"") {
        return None;
    }
    let close = format!("</{tag}>");
    let j = s[gt..].find(&close)? + gt;
    Some(s[gt + 1..j].trim())
}

fn parse_buildings(gml: &str) -> BTreeMap<String, BuildingInfo> {
    let mut out = BTreeMap::new();
    for chunk in gml.split("<bu-ext2d:Building ").skip(1) {
        let Some(reference) = tag_text(chunk, "bu-core2d:reference") else {
            continue;
        };
        let year = tag_text(chunk, "bu-core2d:beginning")
            .and_then(|t| t.get(..4))
            .and_then(|y| y.parse().ok());
        out.insert(
            reference.to_string(),
            BuildingInfo {
                use_: tag_text(chunk, "bu-ext2d:currentUse")
                    .unwrap_or("")
                    .to_string(),
                year,
            },
        );
    }
    out
}

fn parse_parts(gml: &str) -> Vec<Part> {
    let mut out = Vec::new();
    for chunk in gml.split("<bu-ext2d:BuildingPart ").skip(1) {
        let Some(id) = chunk
            .split("gml:id=\"ES.SDGC.BU.")
            .nth(1)
            .and_then(|s| s.split('"').next())
        else {
            continue;
        };
        let reference = id.split('_').next().unwrap_or(id).to_string();
        let floors = tag_text(chunk, "bu-ext2d:numberOfFloorsAboveGround")
            .and_then(|t| t.parse().ok())
            .unwrap_or(0);
        // Solo anillos exteriores (los interiores son patios).
        let mut rings = Vec::new();
        let mut rest = chunk;
        while let Some(i) = rest.find("<gml:exterior>") {
            rest = &rest[i..];
            let Some(end) = rest.find("</gml:exterior>") else {
                break;
            };
            if let Some(list) = tag_text(&rest[..end], "gml:posList") {
                let v: Vec<f64> = list
                    .split_whitespace()
                    .filter_map(|x| x.parse().ok())
                    .collect();
                let ring: Vec<(f64, f64)> = v.chunks_exact(2).map(|c| (c[1], c[0])).collect(); // lat,lon -> lon,lat
                if ring.len() >= 4 {
                    rings.push(ring);
                }
            }
            rest = &rest[end..];
        }
        if !rings.is_empty() {
            out.push(Part {
                id: id.to_string(),
                reference,
                floors,
                rings,
            });
        }
    }
    out
}

fn centroid(ring: &[(f64, f64)]) -> (f64, f64) {
    let n = ring.len() as f64;
    (
        ring.iter().map(|p| p.0).sum::<f64>() / n,
        ring.iter().map(|p| p.1).sum::<f64>() / n,
    )
}

fn ring_area_m2(ring: &[(f64, f64)]) -> f64 {
    let c = centroid(ring);
    let m_lon = 111_320.0 * c.1.to_radians().cos();
    let pts: Vec<(f64, f64)> = ring
        .iter()
        .map(|&(lon, lat)| ((lon - c.0) * m_lon, (lat - c.1) * 110_540.0))
        .collect();
    let mut a = 0.0;
    for i in 0..pts.len() {
        let (x1, y1) = pts[i];
        let (x2, y2) = pts[(i + 1) % pts.len()];
        a += x1 * y2 - x2 * y1;
    }
    (a / 2.0).abs()
}

/// Eje local X: dirección de la arista más larga, orientada para que su cara exterior
/// (la del polígono al que pertenece) quede hacia −Z local.
fn longest_edge_axis(polys: &[Vec<[f64; 2]>]) -> ([f64; 2], f64) {
    let mut best = (0.0f64, [1.0, 0.0], [0.0, -1.0]); // longitud, dirección, exterior
    for poly in polys {
        // Sentido del anillo en (este, norte): área con signo > 0 = antihorario.
        let mut area2 = 0.0;
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            area2 += a[0] * b[1] - b[0] * a[1];
        }
        for i in 0..poly.len() {
            let a = poly[i];
            let b = poly[(i + 1) % poly.len()];
            let d = [b[0] - a[0], b[1] - a[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if len > best.0 {
                let dir = [d[0] / len, d[1] / len];
                // Exterior: a la derecha si el anillo es antihorario en (este, norte).
                let out = if area2 > 0.0 {
                    [dir[1], -dir[0]]
                } else {
                    [-dir[1], dir[0]]
                };
                best = (len, dir, out);
            }
        }
    }
    let mut u = best.1;
    let v = [-u[1], u[0]];
    if best.2[0] * v[0] + best.2[1] * v[1] > 0.0 {
        u = [-u[0], -u[1]];
    }
    (u, u[1].atan2(u[0]).to_degrees())
}

/// Quita ruido de digitalización: puntos casi sobre la cuerda de sus vecinos.
fn simplify(pts: &[[f32; 2]], tol: f32) -> Vec<[f32; 2]> {
    let mut pts: Vec<[f32; 2]> = pts.to_vec();
    if pts.len() > 1
        && (pts[0][0] - pts[pts.len() - 1][0]).abs() < 0.05
        && (pts[0][1] - pts[pts.len() - 1][1]).abs() < 0.05
    {
        pts.pop();
    }
    loop {
        if pts.len() <= 4 {
            break;
        }
        let n = pts.len();
        let mut remove = None;
        for i in 0..n {
            let a = pts[(i + n - 1) % n];
            let b = pts[i];
            let c = pts[(i + 1) % n];
            let (dx, dz) = (c[0] - a[0], c[1] - a[1]);
            let len = (dx * dx + dz * dz).sqrt().max(1e-6);
            let dist = ((b[0] - a[0]) * dz - (b[1] - a[1]) * dx).abs() / len;
            if dist < tol {
                remove = Some(i);
                break;
            }
        }
        match remove {
            Some(i) => {
                pts.remove(i);
            }
            None => break,
        }
    }
    pts
}

fn round2(x: f32) -> f32 {
    (x * 100.0).round() / 100.0
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_inspire_fixture() {
        let bu = r#"<bu-ext2d:Building gml:id="ES.SDGC.BU.0511002DD7801B">
            <bu-core2d:beginning>1913-01-01T00:00:00</bu-core2d:beginning>
            <bu-core2d:reference>0511002DD7801B</bu-core2d:reference>
            <bu-ext2d:currentUse>3_industrial</bu-ext2d:currentUse></bu-ext2d:Building>"#;
        let b = parse_buildings(bu);
        assert_eq!(b["0511002DD7801B"].year, Some(1913));
        let part = r#"<bu-ext2d:BuildingPart gml:id="ES.SDGC.BU.0511002DD7801B_part2">
            <gml:exterior><gml:LinearRing><gml:posList>39.576 2.653 39.577 2.653 39.577 2.654 39.576 2.653</gml:posList></gml:LinearRing></gml:exterior>
            <bu-ext2d:numberOfFloorsAboveGround>2</bu-ext2d:numberOfFloorsAboveGround></bu-ext2d:BuildingPart>"#;
        let p = parse_parts(part);
        assert_eq!(p[0].floors, 2);
        assert_eq!(p[0].rings[0][0], (2.653, 39.576));
    }

    #[test]
    fn simplify_removes_noise() {
        let pts = vec![
            [0.0, 0.0],
            [5.0, 0.05],
            [10.0, 0.0],
            [10.0, 8.0],
            [0.0, 8.0],
            [0.0, 0.0],
        ];
        assert_eq!(simplify(&pts, 0.28).len(), 4);
    }
}
