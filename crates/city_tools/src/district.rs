//! Registros de distrito (documento 05 §5): comprobación 2 (reserva) y 3 (cotas).

use crate::{Report, Status};
use city_proto::{parse_date, DistrictRegistry, ParcelStatus, HEIGHT_GRID};
use std::collections::BTreeMap;
use std::path::Path;

/// Fecha actual (UTC) como (año, mes, día). Algoritmo «civil_from_days» de H. Hinnant
/// (http://howardhinnant.github.io/date_algorithms.html).
pub fn today() -> (i32, u32, u32) {
    civil(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64)
}

/// Días desde 1970-01-01 → (año, mes, día).
pub fn civil(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
    (y, m, d)
}

/// Carga y valida todos los registros. Clave: coordenadas del distrito.
pub fn load_all(root: &Path, r: &mut Report) -> BTreeMap<(i32, i32), DistrictRegistry> {
    let mut out = BTreeMap::new();
    let Ok(dir) = std::fs::read_dir(root.join("assets/districts")) else { return out };
    let mut files: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect();
    files.sort();
    for path in files {
        let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let scope = format!("assets/districts/{file}");
        let reg = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| DistrictRegistry::from_toml(&t).map_err(|e| e.to_string())) {
            Ok(reg) => reg,
            Err(e) => {
                r.add(&scope, 2, Status::Error, e);
                continue;
            }
        };
        match reg.validate(&file) {
            Ok(()) => r.add(&scope, 2, Status::Ok, format!("{} parcelas registradas", reg.parcels.len())),
            Err(e) => {
                r.add(&scope, 2, Status::Error, e.to_string());
                continue;
            }
        }
        out.insert((reg.district[0], reg.district[1]), reg);
    }
    // 3. Bordes de cotas iguales a los del distrito vecino (Este y Sur; documento 03 §1.4).
    let last = HEIGHT_GRID - 1;
    for ((x, z), reg) in &out {
        let scope = format!("assets/districts/{}", reg.file_name());
        let mut ok = true;
        if let Some(east) = out.get(&(x + 1, *z)) {
            if (0..HEIGHT_GRID).any(|i| reg.heights[i][last] != east.heights[i][0]) {
                r.add(&scope, 3, Status::Error, format!("borde Este distinto del distrito ({}, {z})", x + 1));
                ok = false;
            }
        }
        if let Some(south) = out.get(&(*x, z + 1)) {
            if (0..HEIGHT_GRID).any(|i| reg.heights[last][i] != south.heights[0][i]) {
                r.add(&scope, 3, Status::Error, format!("borde Sur distinto del distrito ({x}, {})", z + 1));
                ok = false;
            }
        }
        if ok {
            r.add(&scope, 3, Status::Ok, "bordes de cotas coherentes con los distritos vecinos registrados".into());
        }
    }
    out
}

/// Comprobación 2 (reserva) y 3 (pendiente en la huella) de una parcela.
pub fn check_parcel(folder: &str, pl: &city_types::ParcelPlacement, regs: &BTreeMap<(i32, i32), DistrictRegistry>, r: &mut Report) {
    let Some(reg) = regs.get(&(pl.district.x, pl.district.z)) else {
        r.add(folder, 2, Status::Error, format!("no existe assets/districts/d{}_{}.toml (documento 05 §5)", pl.district.x, pl.district.z));
        return;
    };
    let module = [pl.module.mx, pl.module.mz];
    match reg.find(module) {
        None => r.add(folder, 2, Status::Error, format!("la parcela no figura en {}", reg.file_name())),
        Some(e) if city_types::ParcelSize::from(e.size) != pl.size => {
            r.add(folder, 2, Status::Error, format!("tamaño distinto del registrado ({:?})", e.size))
        }
        Some(e) => match e.status {
            ParcelStatus::Merged => r.add(folder, 2, Status::Ok, format!("registrada como incorporada (merged), titular {}", e.holder.as_deref().unwrap_or(""))),
            ParcelStatus::Claimed => {
                let exp = e.expires.as_deref().and_then(parse_date);
                if exp.is_some_and(|d| d >= today()) {
                    r.add(folder, 2, Status::Ok, format!("reservada por {} hasta {}", e.holder.as_deref().unwrap_or(""), e.expires.as_deref().unwrap_or("")));
                } else {
                    r.add(folder, 2, Status::Error, "reserva caducada (documento 05 §5: 30 días sin PR)".into());
                }
            }
            ParcelStatus::Free => r.add(folder, 2, Status::Error, "la parcela figura como libre: hay que reservarla (documento 05 §5)".into()),
        },
    }
    // 3. Pendiente dentro de la huella.
    let n = pl.size.modules() as usize;
    let (mx, mz) = (pl.module.mx as usize, pl.module.mz as usize);
    let hs: Vec<f32> = (mz..=mz + n).flat_map(|z| (mx..=mx + n).map(move |x| (z, x))).map(|(z, x)| reg.heights[z][x]).collect();
    let slope = hs.iter().cloned().fold(f32::MIN, f32::max) - hs.iter().cloned().fold(f32::MAX, f32::min);
    if slope == 0.0 {
        r.add(folder, 3, Status::Ok, "huella plana (diferencia de cota 0,0 m)".into());
    } else {
        r.add(folder, 3, Status::Error, format!("diferencia de cota {slope:.2} m en la huella; `max_footprint_slope_m` está pendiente (documento 06 §6.2)"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use city_types::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_805), (2026, 12, 18));
    }

    fn registry(status: &str, extra: &str) -> BTreeMap<(i32, i32), DistrictRegistry> {
        let row = format!("[{}]", vec!["0.0"; 17].join(","));
        let heights = format!("[{}]", vec![row; 17].join(","));
        let t = format!("district = [0, 0]\nheights = {heights}\n[[parcel]]\nmodule = [1, 1]\nsize = \"32x32\"\nstatus = \"{status}\"\n{extra}");
        let reg = DistrictRegistry::from_toml(&t).unwrap();
        reg.validate("d0_0.toml").unwrap();
        BTreeMap::from([((0, 0), reg)])
    }

    fn errors_for(regs: &BTreeMap<(i32, i32), DistrictRegistry>) -> Vec<String> {
        let pl = ParcelPlacement { district: DistrictCoord::new(0, 0), module: ModuleCoord::new(1, 1).unwrap(), size: ParcelSize::S32, facing: Facing::North };
        let mut r = Report::default();
        check_parcel("p", &pl, regs, &mut r);
        r.rows.iter().filter(|x| x.2 == Status::Error).map(|x| x.3.clone()).collect()
    }

    #[test]
    fn reservation_states() {
        assert!(errors_for(&registry("merged", "holder = \"A\"")).is_empty());
        assert!(errors_for(&registry("claimed", "holder = \"A\"\nexpires = \"2999-01-01\"")).is_empty());
        assert!(errors_for(&registry("claimed", "holder = \"A\"\nexpires = \"2000-01-01\"")).iter().any(|e| e.contains("caducada")));
        assert!(errors_for(&registry("free", "")).iter().any(|e| e.contains("libre")));
        assert!(errors_for(&BTreeMap::new()).iter().any(|e| e.contains("no existe")));
    }
}
