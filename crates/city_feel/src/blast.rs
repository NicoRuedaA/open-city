//! Evaluación de explosión esférica por lotes (port de `eval_sphere_blast_batch` de Astra.Feel)
//! y caída por radios de sonda (port de `SphereBlastSolver.cs`).

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BlastTarget {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BlastImpulse {
    pub ix: f32,
    pub iy: f32,
    pub iz: f32,
    pub falloff_01: f32,
}

/// Impulsos radiales atenuados cuadráticamente (`t²`) dentro de `radius_m`.
pub fn eval_sphere_blast_batch(
    origin: [f32; 3],
    radius_m: f32,
    peak_impulse: f32,
    targets: &[BlastTarget],
    out_impulses: &mut [BlastImpulse],
) -> usize {
    let n = targets.len().min(out_impulses.len());
    if n == 0 || radius_m <= 0.01 {
        return 0;
    }
    let mut affected = 0;
    for (i, t) in targets.iter().take(n).enumerate() {
        let (dx, dy, dz) = (t.x - origin[0], t.y - origin[1], t.z - origin[2]);
        let d = (dx * dx + dy * dy + dz * dz).sqrt();
        if d >= radius_m {
            out_impulses[i] = BlastImpulse::default();
            continue;
        }
        let rem = 1.0 - d / radius_m;
        let falloff = rem * rem;
        let mag = peak_impulse * falloff;
        if d > 1e-4 {
            let inv_d = 1.0 / d;
            out_impulses[i] = BlastImpulse {
                ix: dx * inv_d * mag,
                iy: dy * inv_d * mag,
                iz: dz * inv_d * mag,
                falloff_01: falloff,
            };
        } else {
            out_impulses[i] = BlastImpulse {
                ix: 0.0,
                iy: mag,
                iz: 0.0,
                falloff_01: falloff,
            };
        }
        affected += 1;
    }
    affected
}

/// Caída genérica `t^exponent` (`SphereBlastSolver.ComputeFalloff`, exponente por defecto 1,35).
pub fn compute_falloff(distance_m: f32, radius_m: f32, exponent: f32) -> f32 {
    if radius_m <= 0.01 {
        return 0.0;
    }
    let t = 1.0 - (distance_m / radius_m.max(0.01)).clamp(0.0, 1.0);
    t.powf(exponent.max(0.05))
}

/// Caída cuadrática `t²` para un target a distancia `d` de `origin`.
pub fn radius_falloff(d: f32, radius_m: f32) -> f32 {
    if radius_m <= 0.01 {
        return 0.0;
    }
    let t = (1.0 - (d / radius_m).clamp(0.0, 1.0)).max(0.0);
    t * t
}

/// Tres sondas verticales sobre la base del objetivo (`SphereBlastSolver`: 0,15 / 0,65 / 1,25 m).
pub const fn probe_height_offsets() -> [f32; 3] {
    [0.15, 0.65, 1.25]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blast_batch_matches_astra_test() {
        let targets = [
            BlastTarget {
                x: 2.0,
                y: 0.0,
                z: 0.0,
            },
            BlastTarget {
                x: 25.0,
                y: 0.0,
                z: 0.0,
            },
        ];
        let mut out = [BlastImpulse::default(); 2];
        let affected = eval_sphere_blast_batch([0.0, 0.0, 0.0], 10.0, 500.0, &targets, &mut out);
        assert_eq!(affected, 1);
        assert!(out[0].ix > 200.0, "{:?}", out[0]);
        assert_eq!(out[1].falloff_01, 0.0);
        // Caso degenerado: en el origen salta hacia arriba.
        let mut center = [BlastImpulse::default(); 1];
        eval_sphere_blast_batch(
            [0.0, 0.0, 0.0],
            5.0,
            10.0,
            &[BlastTarget::default()],
            &mut center,
        );
        assert!(center[0].iy > 0.0);
    }
}
