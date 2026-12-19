//! Animación de marcha de los peatones: esqueleto procedural de 14 huesos con
//! skinning en GPU (Bevy `SkinnedMesh`) y curvas de marcha en código.
//!
//! Camino elegido frente a rig + clips CC0 (KayKit/Quaternius): la malla es
//! procedural por semilla con morphs (sexo, edad, peso, músculo) y ropa
//! ajustada por *fitting*; un clip externo exigiría retargeting a un rig que
//! no existe en la malla y pesos pintados para otra topología. Aquí los pesos
//! se derivan de la posición en pose de reposo de cada peatón generado, así
//! conviven con los morphs, y las curvas se sincronizan con la velocidad real
//! (longitud de paso constante: el pie en apoyo no patina). Sin assets ni
//! licencias nuevas. Coste: 14 entidades hueso por peatón y skinning en GPU;
//! la CPU solo evalúa 14 curvas por peatón y fotograma. LOD de animación a
//! distancia (congelar fase lejos) queda como provisional pendiente de
//! aprobación, no implementado: con 40 peatones no hace falta todavía.

use crate::pedestrian_gen::PedestrianParams;
use bevy::prelude::*;

/// Huesos: pelvis, columna, pecho, cabeza, brazo/antebrazo por lado y
/// muslo/pantorrilla/pie por lado. Lado `+x` primero (frente hacia −Z).
pub const JOINTS: usize = 14;
pub const PELVIS: usize = 0;
pub const SPINE: usize = 1;
pub const CHEST: usize = 2;
pub const HEAD: usize = 3;
// +x: 4 brazo, 5 antebrazo, 8 muslo, 9 pantorrilla, 10 pie.
// −x: 6 brazo, 7 antebrazo, 11 muslo, 12 pantorrilla, 13 pie.
pub const PARENTS: [Option<usize>; JOINTS] = [
    None,
    Some(PELVIS),
    Some(SPINE),
    Some(CHEST),
    Some(CHEST),
    Some(4),
    Some(CHEST),
    Some(6),
    Some(PELVIS),
    Some(8),
    Some(9),
    Some(PELVIS),
    Some(11),
    Some(12),
];

/// Longitud de paso (m) a velocidad de paseo para escala 1: con amplitud de
/// muslo de 0,36 rad y pierna de ~0,87 m, la excursión del pie respecto a la
/// cadera es 2·0,87·sin(0,36) ≈ 0,62 m. La fase avanza con la distancia
/// recorrida, no con el tiempo: eso es lo que evita el patinaje. Amplitudes
/// mayores dejaban el pie de apoyo flotando en captura: la pelvis no baja
/// tanto como exige una zancada larga.
pub const STEP_M: f32 = 0.62;
pub const WALK_REF_SPEED: f32 = 1.3;

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Posiciones de los huesos en pose de reposo (espacio de la malla: origen en
/// el suelo, frente −Z), ajustadas a sexo/edad/escala del peatón.
pub fn skeleton(p: &PedestrianParams) -> [Vec3; JOINTS] {
    let s = p.escala;
    let hombro_y = (1.44 - 0.13 * p.sexo - 0.03 * p.edad) * s;
    let cadera_y = (0.96 - 0.07 * p.sexo - 0.02 * p.edad) * s;
    let rodilla_y = (0.50 - 0.04 * p.sexo) * s;
    let mut j = [Vec3::ZERO; JOINTS];
    j[PELVIS] = Vec3::new(0.0, cadera_y + 0.03 * s, 0.0);
    j[SPINE] = Vec3::new(0.0, (1.13 - 0.08 * p.sexo) * s, 0.0);
    j[CHEST] = Vec3::new(0.0, (1.31 - 0.11 * p.sexo - 0.02 * p.edad) * s, 0.0);
    j[HEAD] = Vec3::new(0.0, (1.50 - 0.12 * p.sexo - 0.03 * p.edad) * s, 0.0);
    for (lado, signo) in [(0usize, 1.0f32), (1, -1.0)] {
        let brazo = 4 + lado * 2;
        j[brazo] = Vec3::new(signo * 0.195 * s, hombro_y, 0.01 * s);
        j[brazo + 1] = Vec3::new(signo * 0.24 * s, hombro_y - 0.33 * s, 0.06 * s);
        let muslo = 8 + lado * 3;
        j[muslo] = Vec3::new(signo * 0.095 * s, cadera_y, 0.0);
        j[muslo + 1] = Vec3::new(signo * 0.095 * s, rodilla_y, 0.0);
        j[muslo + 2] = Vec3::new(signo * 0.095 * s, 0.09 * s, 0.01 * s);
    }
    j
}

/// Matrices inversas de pose de reposo para `SkinnedMeshInverseBindposes`.
/// Los huesos cuelgan del mismo padre que la malla con el mismo desplazamiento
/// vertical, así que basta trasladar por la posición de reposo negada.
pub fn inverse_bindposes(p: &PedestrianParams) -> Vec<Mat4> {
    skeleton(p)
        .iter()
        .map(|pos| Mat4::from_translation(-*pos))
        .collect()
}

/// Pesos de hueso por vértice derivados de la posición en pose de reposo.
/// La separación brazo/cadera usa también `z`: tras bajar los brazos, el
/// brazo cuelga por detrás del plano de la cadera (z > 0 con frente −Z),
/// mientras el lateral del pantalón va en z ≈ 0 y el muslo por delante.
/// Tipo de vértice para los pesos: la posición sola no distingue el bajo de
/// la camisa (pelvis) del muslo del pantalón, ni el lateral del pantalón del
/// brazo; la pieza y la zona sí.
pub const KIND_BODY: u8 = 0;
pub const KIND_UPPER: u8 = 1;
pub const KIND_LOWER: u8 = 2;
pub const KIND_SHOES: u8 = 3;
pub const KIND_HAIR: u8 = 4;

pub fn joint_weights(
    positions: &[[f32; 3]],
    kinds: &[u8],
    p: &PedestrianParams,
) -> (Vec<[u16; 4]>, Vec<[f32; 4]>) {
    let s = p.escala.max(0.5);
    let cuello = 1.50 - 0.12 * p.sexo - 0.03 * p.edad;
    let hombro = 1.44 - 0.13 * p.sexo - 0.03 * p.edad;
    let codo = hombro - 0.33;
    let rodilla = 0.50 - 0.04 * p.sexo;
    let mut indices = Vec::with_capacity(positions.len());
    let mut weights = Vec::with_capacity(positions.len());
    for (vi, v) in positions.iter().enumerate() {
        let kind = kinds.get(vi).copied().unwrap_or(KIND_BODY);
        let (x, y, z) = (v[0] / s, v[1] / s, v[2] / s);
        let lado = if x >= 0.0 { 0usize } else { 1 };
        let brazo = 4 + lado * 2;
        let muslo = 8 + lado * 3;
        let mut w = [0.0f32; JOINTS];

        // Torso: núcleos triangulares pelvis→cabeza según altura.
        let centros = [0.99 - 0.07 * p.sexo, 1.13 - 0.08 * p.sexo, 1.31 - 0.11 * p.sexo, cuello + 0.10];
        let huesos_torso = [PELVIS, SPINE, CHEST, HEAD];
        let mut torso = [0.0f32; 4];
        for (i, c) in centros.iter().enumerate() {
            let d = (1.0 - (y - c).abs() / 0.17).max(0.0);
            torso[i] = d * d;
        }
        // La cabeza manda por encima del cuello (pelo incluido).
        let cabeza = smoothstep(cuello - 0.05, cuello + 0.07, y);
        torso[3] = torso[3].max(cabeza * 2.0);

        // Pierna: por debajo de la cadera, con reparto muslo/pantorrilla/pie.
        // En el centro y alto (entrepierna, bajo de camisa) manda la pelvis.
        let centro = if y > 0.70 {
            smoothstep(0.02, 0.085, x.abs())
        } else {
            1.0
        };
        let mut pierna = smoothstep(1.00 - 0.07 * p.sexo, 0.84 - 0.07 * p.sexo, y) * centro;
        if kind == KIND_UPPER || kind == KIND_HAIR {
            pierna = 0.0;
        }
        // El bajo del pantalón no debe seguir la puntera al despegar
        // (parche claro en el tobillo en captura): solo un tercio al pie.
        let pie = smoothstep(0.17, 0.07, y) * if kind == KIND_LOWER { 0.35 } else { 1.0 };
        let pantorrilla = smoothstep(rodilla + 0.09, rodilla - 0.07, y) * (1.0 - pie);
        let muslo_w = (1.0 - pantorrilla - pie).max(0.0);

        // Brazo: lateral, por detrás del plano de la cadera y bajo el hombro.
        let mut brazo_f = smoothstep(0.165, 0.225, x.abs())
            * smoothstep(0.010, 0.070, z)
            * smoothstep(hombro + 0.10, hombro + 0.01, y)
            * smoothstep(0.52, 0.64, y);
        if kind == KIND_LOWER || kind == KIND_SHOES || kind == KIND_HAIR {
            brazo_f = 0.0;
        }
        let antebrazo = smoothstep(codo + 0.10, codo - 0.08, y);

        // El pelo largo cae sobre la espalda: pecho/cabeza, nunca brazo.
        if kind == KIND_HAIR {
            torso[0] = 0.0;
            torso[1] *= 0.3;
        }
        let resto = (1.0 - pierna).max(0.0) * (1.0 - brazo_f).max(0.0);
        let suma_torso: f32 = torso.iter().sum::<f32>().max(1e-6);
        for i in 0..4 {
            w[huesos_torso[i]] += resto * torso[i] / suma_torso;
        }
        let pierna_resto = pierna * (1.0 - brazo_f).max(0.0);
        w[muslo] += pierna_resto * muslo_w;
        w[muslo + 1] += pierna_resto * pantorrilla;
        w[muslo + 2] += pierna_resto * pie;
        w[brazo] += brazo_f * (1.0 - antebrazo);
        w[brazo + 1] += brazo_f * antebrazo;

        if kind == KIND_SHOES {
            // La pieza trae calcetín sobre el zapato: si gira con el pie,
            // asoma tras el bajo del pantalón al despegar (visto en captura).
            // Por encima del tobillo sigue a la pantorrilla.
            w = [0.0; JOINTS];
            let calcetin = smoothstep(0.09, 0.15, y);
            w[muslo + 1] = calcetin;
            w[muslo + 2] = 1.0 - calcetin;
        }
        // Sin hueso asignado el vértice colapsaría al origen (pico en la
        // entrepierna visto en captura): la pelvis es el suelo de seguridad.
        if w.iter().sum::<f32>() < 0.05 {
            w[PELVIS] += 1.0;
        }
        // Top-4 normalizado (formato de skinning de Bevy).
        let mut pares: Vec<(usize, f32)> = w
            .iter()
            .enumerate()
            .filter(|(_, peso)| **peso > 1e-5)
            .map(|(i, peso)| (i, *peso))
            .collect();
        pares.sort_by(|a, b| b.1.total_cmp(&a.1));
        pares.truncate(4);
        let suma: f32 = pares.iter().map(|(_, peso)| peso).sum::<f32>().max(1e-6);
        let mut idx = [0u16; 4];
        let mut pes = [0.0f32; 4];
        for (k, (i, peso)) in pares.iter().enumerate() {
            idx[k] = *i as u16;
            pes[k] = peso / suma;
        }
        indices.push(idx);
        weights.push(pes);
    }
    (indices, weights)
}

fn euler(pitch: f32, yaw: f32, roll: f32) -> Quat {
    Quat::from_euler(EulerRot::XYZ, pitch, yaw, roll)
}

fn gauss(phase: f32, center: f32, width: f32) -> f32 {
    let mut d = (phase - center) % std::f32::consts::TAU;
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    if d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    (-(d / width) * (d / width)).exp()
}

/// Pose de marcha para una fase: desplazamiento (solo pelvis) y rotación local
/// por hueso. `amp` 0 = parado (con respiración según `t`), 1 = paseo a
/// 1,3 m/s, hasta 1,9 = carrera del jugador a 5 m/s; `air` 0..1 mezcla la
/// pose de salto. La fase 0 es el contacto del pie `+x` adelantado. Pitch
/// positivo lleva el extremo inferior hacia delante (−Z).
pub fn gait_pose(phase: f32, amp: f32, escala: f32, t: f32, air: f32) -> [(Vec3, Quat); JOINTS] {
    let amp = amp.clamp(0.0, 1.9);
    let air = air.clamp(0.0, 1.0);
    // Carrera: inclinación adelante y rebote extra; la zancada crece menos
    // que la amplitud para que el pie de apoyo no patine (ver STEP_M).
    let run = smoothstep(1.25, 1.9, amp);
    let (s, c) = phase.sin_cos();
    let mut pose = [(Vec3::ZERO, Quat::IDENTITY); JOINTS];

    // Pelvis: baja en doble apoyo, sube al pasar sobre la pierna de apoyo,
    // se desplaza sobre ella, gira con las piernas y cae del lado oscilante.
    pose[PELVIS].0 = Vec3::new(
        0.020 * s * amp * escala,
        (-0.030 - 0.016 * (2.0 * phase).cos()) * amp * escala
            + 0.035 * run * escala * (2.0 * phase).sin().abs(),
        0.0,
    );
    pose[PELVIS].1 = euler(0.02 * amp - 0.10 * run, 0.10 * c * amp, 0.055 * s * amp);
    pose[SPINE].1 = euler(-0.02 * amp - 0.08 * run, -0.045 * c * amp, -0.02 * s * amp);
    // Pecho en contramarcha con la pelvis y leve inclinación adelante.
    pose[CHEST].1 = euler(-0.055 * amp - 0.14 * run, -0.095 * c * amp, -0.035 * s * amp);
    // Cabeza estabilizada contra el giro del pecho.
    pose[HEAD].1 = euler(0.035 * amp + 0.10 * run, 0.055 * c * amp, -0.02 * s * amp);
    // Idle: respiración y balanceo mínimo cuando apenas hay marcha.
    let idle = (1.0 - amp).clamp(0.0, 1.0) * (1.0 - air);
    if idle > 0.001 {
        let br = (t * 1.7).sin();
        pose[CHEST].1 = pose[CHEST].1 * euler(0.022 * br * idle, 0.0, 0.008 * (t * 0.9).sin() * idle);
        pose[HEAD].1 = pose[HEAD].1 * euler(0.015 * br * idle, 0.05 * (t * 0.45).sin() * idle, 0.0);
        pose[PELVIS].0.y += 0.004 * br * idle * escala;
    }

    for lado in 0..2usize {
        let signo = if lado == 0 { 1.0 } else { -1.0 };
        let fase = if lado == 0 {
            phase
        } else {
            phase + std::f32::consts::PI
        };
        let (sf, cf) = fase.sin_cos();
        // Pierna: muslo sinusoidal; rodilla flexiona en la oscilación (y un
        // poco al cargar); pie plano en apoyo, empuje de puntera al despegar.
        let muslo = 0.36 * cf * amp * (1.0 - 0.18 * run);
        let rodilla = -(0.05 + 0.80 * (-sf).max(0.0).powf(1.3) + 0.10 * gauss(fase, 0.5, 0.45)) * amp
            - 0.02 - 0.55 * run * (-sf).max(0.0);
        let pie = -(muslo + rodilla) * 0.88 - 0.34 * gauss(fase, std::f32::consts::PI, 0.42) * amp
            + 0.08 * gauss(fase, 0.0, 0.4) * amp;
        let hueso_muslo = 8 + lado * 3;
        pose[hueso_muslo].1 = euler(muslo, 0.0, signo * 0.030);
        pose[hueso_muslo + 1].1 = euler(rodilla, 0.0, 0.0);
        pose[hueso_muslo + 2].1 = euler(pie, 0.0, 0.0);
        // Brazo en contramarcha con la pierna de su lado; codo más flexionado
        // cuando el brazo va adelante. Apertura leve constante para no rozar
        // el torso ni la cadera al balancear.
        let brazo = -0.50 * cf * amp * (1.0 - 0.25 * run);
        let codo = 0.05 + (0.14 - 0.12 * cf) * amp + 0.45 * run;
        let hueso_brazo = 4 + lado * 2;
        pose[hueso_brazo].1 = euler(brazo, 0.0, signo * 0.075);
        pose[hueso_brazo + 1].1 = euler(codo, 0.0, 0.0);
    }
    // Salto: una pierna adelantada flexionada, la otra atrás, brazos abiertos
    // y arriba, tronco inclinado. Se mezcla sobre la marcha según `air`.
    if air > 0.001 {
        let mut jump = [(Vec3::ZERO, Quat::IDENTITY); JOINTS];
        jump[PELVIS].1 = euler(-0.12, 0.0, 0.0);
        jump[CHEST].1 = euler(-0.18, 0.0, 0.0);
        jump[HEAD].1 = euler(0.12, 0.0, 0.0);
        // +x adelante, −x atrás.
        jump[8].1 = euler(0.55, 0.0, 0.04);
        jump[9].1 = euler(-0.85, 0.0, 0.0);
        jump[10].1 = euler(0.35, 0.0, 0.0);
        jump[11].1 = euler(-0.45, 0.0, -0.04);
        jump[12].1 = euler(-0.35, 0.0, 0.0);
        jump[13].1 = euler(-0.45, 0.0, 0.0);
        jump[4].1 = euler(-0.55, 0.0, 0.55);
        jump[5].1 = euler(0.45, 0.0, 0.0);
        jump[6].1 = euler(0.35, 0.0, -0.55);
        jump[7].1 = euler(0.55, 0.0, 0.0);
        for i in 0..JOINTS {
            pose[i].0 = pose[i].0.lerp(jump[i].0, air);
            pose[i].1 = pose[i].1.slerp(jump[i].1, air);
        }
    }
    pose
}
