//! El cielo de una ciudad (`[sky]` en `city.toml`): por dónde va el sol según el sitio y el día del año.
//! Sin él, la tarde fija de siempre.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sky {
    /// Grados, norte positivo.
    pub latitude: f32,
    /// Grados, este positivo.
    pub longitude: f32,
    /// Mes y día.
    pub date: [u32; 2],
    /// Horas que el reloj va por delante del tiempo universal.
    #[serde(default)]
    pub utc_offset: f32,
    /// Lo que se afina a ojo. Todos multiplican, y 1 es lo calculado.
    #[serde(default)]
    pub tune: Tune,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Tune {
    /// Luz directa del sol.
    pub sun: f32,
    /// Luz que llega del cielo entero: la de las sombras.
    pub ambient: f32,
    /// Luz de luna y de cielo nocturno.
    pub night: f32,
    pub exposure: f32,
    pub haze: f32,
    pub contrast: f32,
    pub saturation: f32,
}

impl Default for Tune {
    fn default() -> Self {
        Self { sun: 1.0, ambient: 1.0, night: 1.0, exposure: 1.0, haze: 1.0, contrast: 1.0, saturation: 1.0 }
    }
}

/// Dónde está el sol.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SunAt {
    /// Grados sobre el horizonte; negativo, ya puesto.
    pub elevation: f32,
    /// Grados desde el norte hacia el este.
    pub azimuth: f32,
}

impl SunAt {
    /// Hacia el sol: x al este, y arriba, z al sur.
    pub fn direction(self) -> [f32; 3] {
        let ((se, ce), (sa, ca)) = (self.elevation.to_radians().sin_cos(), self.azimuth.to_radians().sin_cos());
        [sa * ce, se, -ca * ce]
    }
}

const DAYS_BEFORE: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
const DAYS_IN: [u32; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

impl Sky {
    /// El sol a esa hora del reloj (0 a 24). Series de Spencer (1971): aciertan a menos de medio grado.
    pub fn sun(&self, hour: f32) -> SunAt {
        let [month, day] = self.date;
        let days = (DAYS_BEFORE[(month.clamp(1, 12) - 1) as usize] + day) as f32 - 1.0 + (hour - self.utc_offset - 12.0) / 24.0;
        let g = std::f32::consts::TAU * days / 365.0;
        let declination = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos() + 0.000907 * (2.0 * g).sin() - 0.002697 * (3.0 * g).cos() + 0.00148 * (3.0 * g).sin();
        // Lo que se adelanta o se atrasa el sol respecto al reloj a lo largo del año (minutos).
        let drift = 229.18 * (0.000075 + 0.001868 * g.cos() - 0.032077 * g.sin() - 0.014615 * (2.0 * g).cos() - 0.040849 * (2.0 * g).sin());
        let solar = hour - self.utc_offset + self.longitude / 15.0 + drift / 60.0;
        let (turn, lat) = ((solar - 12.0) * std::f32::consts::TAU / 24.0, self.latitude.to_radians());
        let up = lat.sin() * declination.sin() + lat.cos() * declination.cos() * turn.cos();
        let east = -declination.cos() * turn.sin();
        let north = lat.cos() * declination.sin() - lat.sin() * declination.cos() * turn.cos();
        SunAt { elevation: up.clamp(-1.0, 1.0).asin().to_degrees(), azimuth: east.atan2(north).to_degrees().rem_euclid(360.0) }
    }

    pub(crate) fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !(-90.0..=90.0).contains(&self.latitude) || !(-180.0..=180.0).contains(&self.longitude) {
            out.push(format!("[sky]: no hay ningún sitio en latitud {} y longitud {}", self.latitude, self.longitude));
        }
        let [month, day] = self.date;
        if !(1..=12).contains(&month) || day < 1 || day > DAYS_IN[(month.clamp(1, 12) - 1) as usize] {
            out.push(format!("[sky]: `date` es [mes, día], y {:?} no existe", self.date));
        }
        if !(-12.0..=14.0).contains(&self.utc_offset) {
            out.push(format!("[sky]: `utc_offset` va de -12 a 14 horas, no {}", self.utc_offset));
        }
        let t = &self.tune;
        for (name, v) in [("sun", t.sun), ("ambient", t.ambient), ("night", t.night), ("exposure", t.exposure), ("haze", t.haze), ("contrast", t.contrast), ("saturation", t.saturation)] {
            if !(0.0..=10.0).contains(&v) {
                out.push(format!("[sky.tune]: `{name}` va de 0 a 10, no {v}"));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(latitude: f32, longitude: f32, date: [u32; 2], utc_offset: f32) -> Sky {
        Sky { latitude, longitude, date, utc_offset, tune: Tune::default() }
    }

    fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
        a.iter().zip(b).map(|(a, b)| a * b).sum::<f32>().clamp(-1.0, 1.0).acos().to_degrees()
    }

    /// La cuenta de Pucela (`web/js/sky.js`): 23 de diciembre, UTC+1.
    fn pucela(lat: f32, lon: f32, hour: f32) -> SunAt {
        let h = (hour - 13.0 + lon / 15.0) / 24.0 * std::f32::consts::TAU;
        let (lat, dec) = (lat.to_radians(), -0.409f32);
        let up = lat.sin() * dec.sin() + lat.cos() * dec.cos() * h.cos();
        let az = (-dec.cos() * h.sin()).atan2(lat.cos() * dec.sin() - lat.sin() * dec.cos() * h.cos());
        SunAt { elevation: up.asin().to_degrees(), azimuth: az.to_degrees().rem_euclid(360.0) }
    }

    #[test]
    fn the_sun_goes_where_it_goes_in_pucela() {
        for (lat, lon) in [(41.652, -4.7286), (41.5867, -3.0686)] {
            let sky = at(lat, lon, [12, 23], 1.0);
            for h in 0..24 {
                let (a, b) = (sky.sun(h as f32), pucela(lat, lon, h as f32));
                let turn = (a.azimuth - b.azimuth + 180.0).rem_euclid(360.0) - 180.0;
                assert!(apart(a.direction(), b.direction()) < 1.0 && (a.elevation - b.elevation).abs() < 1.0, "a las {h}: {a:?} y {b:?}");
                // Con el sol muy bajo tierra, el rumbo gira deprisa y no lo ve nadie: solo mientras alumbra o hay crepúsculo.
                assert!(b.elevation < -18.0 || turn.abs() < 1.0, "rumbo a las {h}: {a:?} y {b:?}");
            }
        }
    }

    #[test]
    fn known_suns() {
        // Mediodía en el trópico el día del solsticio: en lo más alto.
        assert!(at(23.44, 0.0, [6, 21], 0.0).sun(12.03).elevation > 89.0);
        // Equinoccio en el ecuador: sale por el este, a las seis.
        let dawn = at(0.0, 0.0, [3, 20], 0.0).sun(6.12);
        assert!(dawn.elevation.abs() < 1.0 && (dawn.azimuth - 90.0).abs() < 1.0, "{dawn:?}");
        // Al sur del ecuador, el sol del mediodía está al norte.
        let sydney = at(-33.87, 151.2, [6, 21], 10.0).sun(12.0);
        assert!(sydney.azimuth < 5.0 || sydney.azimuth > 355.0, "{sydney:?}");
        assert!(apart(SunAt { elevation: 0.0, azimuth: 180.0 }.direction(), [0.0, 0.0, 1.0]) < 0.1);
    }

    #[test]
    fn nonsense_is_reported() {
        assert!(at(41.0, -4.0, [12, 23], 1.0).problems().is_empty());
        assert_eq!(at(95.0, -4.0, [2, 30], 1.0).problems().len(), 2);
        assert_eq!(at(41.0, -4.0, [13, 1], 20.0).problems().len(), 2);
        let mut dark = at(41.0, -4.0, [1, 1], 1.0);
        dark.tune.exposure = f32::NAN;
        assert_eq!(dark.problems().len(), 1);
    }
}
