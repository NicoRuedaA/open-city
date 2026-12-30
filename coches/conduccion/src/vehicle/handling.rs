//! Reglas de conducción arcade, sin motor de física: derrape, dirección,
//! neumático y caja de cambios. Son funciones puras para poder probarlas solas.
//!
//! El comportamiento y los valores marcados con «doc» siguen la documentación de
//! conducción de Nico (`nfsmw-research/documentacion-2026-12-23`, capítulos 1 a 5);
//! el código es propio. Ver docs/CONDUCCION.md.
//!
//! Signos: dirección positiva = izquierda; deslizamiento positivo = el coche
//! se va hacia su derecha (el morro apunta a la izquierda de la trayectoria).

use bevy::prelude::Resource;

const KMH: f32 = 1.0 / 3.6;

/// Cómo se conduce. Afecta a todos los coches con conductor.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum HandlingStyle {
    /// Con ayudas para calles estrechas: esquinas, mordida y nitro generoso.
    #[default]
    City,
    /// Como la documentación: solo giran las ruedas y el gas sostiene el derrape.
    Classic,
}

/// Velocidad mínima (m/s) para derrapar (doc: 48 km/h) y para que no se corte.
pub const DRIFT_ENTER_MS: f32 = 48.0 * KMH;
const DRIFT_KEEP_MS: f32 = 6.0;
/// Ángulo (rad) a partir del cual el coche «va cruzado» (doc: 12°).
pub const DRIFT_ANGLE: f32 = 0.2094;
/// Entra rápido y sale despacio (doc; s de 0 a 1 y de 1 a 0).
const DRIFT_IN_S: f32 = 0.13;
const DRIFT_OUT_S: f32 = 0.5;
/// Agarre trasero mínimo derrapando (doc).
const DRIFT_MIN_GRIP: f32 = 0.34;
/// Clásica: cuánto deja de girar al soltar el volante; menos que en la de ciudad, para que el gas sostenga el derrape.
const CLASSIC_CATCH: f32 = 2.0;
/// Clásica: frenada perdonada en derrape con gas, y con el freno de mano sin gas y con él.
const GLIDE_GAS: f32 = 0.85;
const GLIDE_HAND: (f32, f32) = (0.3, 0.5);
/// Freno invisible del giro (doc: 1,7 / 0,4 / 0,2 / 0,18 s en reducirlo a la mitad).
const YAW_DAMPING: [(f32, f32); 6] = [(0.0, 0.0), (15.0, 0.41), (30.0, 1.73), (45.0, 3.47), (60.0, 3.85), (90.0, 0.0)];

/// Ayuda en las esquinas (m/s²) con gas y al entrar frenando.
const CORNER_GAS: f32 = 7.0;
const CORNER_BRAKE: f32 = 22.0;
const SCRUB_MS2: f32 = 8.0;
/// Mordida al dar gas y con nitro: rapidez (1/s) y tope (m/s²).
const BITE_GAS: (f32, f32) = (3.0, 16.0);
const BITE_NITRO: (f32, f32) = (6.0, 28.0);

/// Giro máximo de las ruedas (doc: 45°).
pub const MAX_STEER: f32 = std::f32::consts::FRAC_PI_4;
/// Límite de giro (grados) según la velocidad (km/h) a gas a fondo (doc).
const STEER_LIMIT: [(f32, f32); 6] = [(0.0, 40.0), (50.0, 24.0), (100.0, 14.0), (150.0, 8.5), (200.0, 5.4), (300.0, 3.6)];
/// Cuánto se amplía al mantener el giro (doc, tabla corregida del original).
const STEER_HOLD: [(f32, f32); 6] = [(0.0, 1.0), (0.2, 1.0), (0.4, 1.1), (0.6, 1.2), (0.8, 1.25), (1.0, 1.35)];
/// Conducción clásica: cuánto amplían el giro soltar el gas y frenar, según la
/// velocidad (km/h) (doc). A gas a fondo, nada.
const LIFT_STEER: f32 = 1.45;
const LIFT_STEER_FADE: [(f32, f32); 5] = [(128.0, 1.0), (192.0, 0.56), (256.0, 0.5), (320.0, 0.35), (384.0, 0.3)];
/// Conducción clásica: giro que queda tras un choque según los segundos que han
/// pasado, yendo a [`CRASH_FULL_MS`] o más; más despacio se nota menos (doc).
const CRASH_STEER: [(f32, f32); 4] = [(0.0, 0.2), (0.2, 0.5), (0.5, 0.7), (0.7, 1.0)];
const CRASH_FULL_MS: f32 = 191.5 * KMH;
/// Rapidez de giro (grados/s) según la velocidad (km/h) (doc).
const STEER_RATE: [(f32, f32); 2] = [(130.0, 180.0), (300.0, 70.0)];
/// Agarre lateral según el ángulo del neumático en grados (doc).
const TYRE: [(f32, f32); 6] = [(0.0, 0.0), (1.0, 0.31), (2.0, 0.61), (4.0, 0.86), (8.0, 0.95), (12.0, 1.0)];

/// Valor de una tabla en `x`, en línea recta entre sus puntos.
fn table(t: &[(f32, f32)], x: f32) -> f32 {
    let i = t.partition_point(|p| p.0 <= x);
    if i == 0 {
        return t[0].1;
    }
    if i == t.len() {
        return t[i - 1].1;
    }
    let (a, b) = (t[i - 1], t[i]);
    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Fracción del agarre lateral que da un neumático según su ángulo (rad).
/// Pasarse de ángulo no se castiga: el límite lo pone el reparto de fuerza.
pub fn tyre_curve(angle: f32) -> f32 {
    table(&TYRE, angle.abs().to_degrees())
}

/// Nivel de derrape [0, 1].
#[derive(Debug, Default, Clone, Copy)]
pub struct Drift {
    pub level: f32,
    /// Ángulo del paso anterior (rad), para saber si se sigue abriendo.
    angle: f32,
}

/// Lo que hace el coche en este paso, visto por las reglas.
#[derive(Debug, Default, Clone, Copy)]
pub struct Motion {
    /// Velocidad en planta (m/s) y ángulo de deslizamiento (rad).
    pub speed: f32,
    pub slip: f32,
    /// Giro sobre sí mismo (rad/s, positivo = izquierda).
    pub yaw_rate: f32,
    pub throttle: f32,
    pub steer: f32,
    pub handbrake: bool,
    /// Pisando el freno en marcha.
    pub braking: bool,
    /// Cámara lenta: ruedas al instante y hasta 60° (doc).
    pub slow: bool,
    /// Conducción clásica: sin las ayudas propias de la de ciudad.
    pub classic: bool,
}

impl Motion {
    /// Entrar en la curva frenando y girando a la vez [0, 1]: cruza el coche
    /// igual que el freno de mano.
    pub fn brake_turn(&self) -> f32 {
        if self.braking && !self.classic { smoothstep(0.3, 0.8, self.steer.abs()) * smoothstep(20.0 * KMH, 40.0 * KMH, self.speed) } else { 0.0 }
    }

    /// Ayuda en las esquinas (m/s²): tira del coche hacia el lado al que se
    /// gira, más si además se frena. Las ruedas solas no doblan una esquina de
    /// calles de 10 m; en el juego de referencia el giro equivale a 2,5 g.
    /// Contravolanteando no actúa.
    pub fn corner_pull(&self, slow: bool) -> f32 {
        if self.classic || self.steer * self.slip < -0.02 {
            return 0.0;
        }
        let entry = if self.handbrake { 1.0 } else { self.brake_turn() };
        let g = CORNER_GAS + (CORNER_BRAKE - CORNER_GAS) * entry;
        let window = smoothstep(25.0 * KMH, 55.0 * KMH, self.speed) * table(&[(120.0, 1.0), (200.0, 0.7)], self.speed / KMH);
        self.steer * g * window * if slow { 1.3 } else { 1.0 }
    }

    /// Mordida (m/s²): con gas y sin freno, la marcha se dobla hacia donde
    /// apunta el morro sin perder velocidad. Sin ella el coche cruzado seguía
    /// recto hasta la fachada. El nitro la hace casi inmediata.
    pub fn bite(&self, nitro: bool) -> f32 {
        if self.classic || self.handbrake || self.braking || self.throttle <= 0.0 {
            return 0.0;
        }
        let (rate, most) = if nitro { BITE_NITRO } else { BITE_GAS };
        // Contravolanteando se quiere alargar el derrape: muerde menos.
        let ease = 1.0 - 0.7 * self.counter();
        let window = smoothstep(10.0 * KMH, 30.0 * KMH, self.speed);
        self.slip.signum() * (self.speed * self.slip.abs() * rate).min(most) * self.throttle * ease * window
    }

    /// Frenada (m/s²) al ir cruzado con el freno de mano y el volante suelto:
    /// las ruedas de lado arañan el suelo. Sin ella patinaba 70 m.
    pub fn scrub(&self) -> f32 {
        if self.classic || !self.handbrake {
            return 0.0;
        }
        SCRUB_MS2 * smoothstep(0.1, 0.4, self.slip.abs()) * (1.0 - self.steer.abs()) * smoothstep(3.0 * KMH, 20.0 * KMH, self.speed)
    }

    /// Clásica: cuánto amplían el giro soltar el gas, frenar o el freno de mano.
    fn classic_lift(&self, braking: bool) -> f32 {
        let pedals = 0.5 * (1.0 - self.throttle.clamp(0.0, 1.0)) + 0.25 * (braking as u8 + self.handbrake as u8) as f32;
        1.0 + LIFT_STEER * pedals * table(&LIFT_STEER_FADE, self.speed / KMH)
    }

    /// Clásica: parte del giro que queda tras un choque. `weak`: 1 recién dado, 0 pasado.
    fn classic_crash(&self, weak: f32) -> f32 {
        if weak <= 0.0 {
            return 1.0;
        }
        let kept = table(&CRASH_STEER, 1.0 - weak);
        kept + (1.0 - kept) * (1.0 - self.speed / CRASH_FULL_MS).max(0.0)
    }

    /// Contravolante [0, 1]: girar hacia donde se desliza el coche.
    pub fn counter(&self) -> f32 {
        (-self.steer * self.slip.signum()).max(0.0)
    }
}

impl Drift {
    pub fn update(&mut self, m: &Motion, dt: f32) {
        let angle = m.slip.abs();
        let growing = angle - self.angle > 0.15 * dt;
        self.angle = angle;
        let starts = m.speed > DRIFT_ENTER_MS && (m.handbrake || m.brake_turn() > 0.5 || angle > DRIFT_ANGLE);
        // Ya cruzado: lo sostienen el gas (medio gas pide el doble de ángulo) o
        // que siga abriéndose sin contravolante.
        let held = self.level > 0.0
            && m.speed > DRIFT_KEEP_MS
            && (m.handbrake || m.brake_turn() > 0.5 || angle * m.throttle.max(0.0) > DRIFT_ANGLE || (growing && angle > DRIFT_ANGLE && m.counter() < 0.1));
        let entering = self.level <= 0.0 && starts;
        let step = if entering || held { dt / DRIFT_IN_S } else { -dt / DRIFT_OUT_S };
        self.level = (self.level + step).clamp(0.0, 1.0);
    }

    /// Multiplicador del agarre trasero. Baja con el ángulo, con el giro y con
    /// el contravolante, que así alarga el derrape en vez de cortarlo. Fuera del
    /// derrape sube si el coche se tuerce: esa es la ayuda de estabilidad.
    pub fn rear_grip(&self, m: &Motion) -> f32 {
        let stable = 1.0 + 0.35 * smoothstep(0.03, DRIFT_ANGLE, m.slip.abs());
        // Ajuste a la tabla del capítulo 1: 72 % a 15°, 62 % a 30° y 52 % a 45°
        // girando a 30°/s; un cuarto de contravolante ya da el mínimo.
        let loose = (1.1 - 0.38 * m.slip.abs() - 0.535 * m.yaw_rate.abs()) * (1.0 - 4.2 * m.counter()).max(0.0);
        // A poca velocidad el eje trasero agarra un 15 % menos: giros cerrados.
        let slow = 0.85 + 0.15 * ((m.speed - 48.0 * KMH) / (32.0 * KMH)).clamp(0.0, 1.0);
        (stable + (loose.max(DRIFT_MIN_GRIP) - stable) * self.level) * slow
    }

    /// Clásica: parte de la frenada de las ruedas cruzadas que se perdona [0, 1].
    /// El juego de referencia perdona un 15 % y sus coches tienen motor de sobra;
    /// aquí es más (propio) para salir de la curva lanzado, no parado.
    pub fn glide(&self, m: &Motion) -> f32 {
        if !m.classic || m.braking {
            return 0.0;
        }
        let gas = m.throttle.max(0.0);
        let most = if m.handbrake { GLIDE_HAND.0 + (GLIDE_HAND.1 - GLIDE_HAND.0) * gas } else { GLIDE_GAS * gas };
        self.level * most * smoothstep(0.1, 0.35, m.slip.abs())
    }

    /// Freno invisible del giro (1/s): solo si el deslizamiento crece; con
    /// poco ángulo no se nota y pasados 30° sujeta el coche.
    pub fn yaw_damping(&self, m: &Motion) -> f32 {
        if m.yaw_rate * m.slip <= 0.0 {
            return 0.0;
        }
        self.level * table(&YAW_DAMPING, m.slip.abs().to_degrees())
    }
}

impl Drift {
    /// Ayuda propia: pasados unos 38° tira del morro hacia la trayectoria
    /// (rad/s²), para que con teclado el derrape no acabe siempre en trompo.
    pub fn hold_angle(&self, m: &Motion) -> f32 {
        let hold = -m.slip.signum() * (m.slip.abs() - 0.66).clamp(0.0, 0.5) * 14.0 * self.level;
        // Al soltar el volante el coche deja de girar: sale de la esquina hacia
        // donde apunta en vez de seguir dando la vuelta.
        let catch = if m.steer.abs() < 0.2 && m.yaw_rate * m.slip > 0.0 { -m.yaw_rate * if m.classic { CLASSIC_CATCH } else { 4.5 } } else { 0.0 };
        hold + catch
    }
}

/// Nitro: más empuje mientras quede carga.
#[derive(Debug, Clone, Copy)]
pub struct Nitro {
    pub charge: f32,
    pub on: bool,
    /// Pausa (s) antes de volver a recargar.
    pause_s: f32,
}

impl Default for Nitro {
    fn default() -> Self {
        Self { charge: 1.0, on: false, pause_s: 0.0 }
    }
}

impl Nitro {
    /// `seconds`: lo que dura una carga. `frozen`: con la cámara lenta no recarga.
    pub fn update(&mut self, want: bool, m: &Motion, gear: i8, drift: f32, seconds: f32, frozen: bool, dt: f32) {
        // Pide gas, marcha adelante y 16 km/h; ya encendido aguanta hasta 8 (doc).
        let floor = if self.on { 8.0 } else { 16.0 } * KMH;
        self.on = want && seconds > 0.0 && m.throttle > 0.0 && gear > 0 && m.speed > floor && self.charge > if self.on { 0.0 } else { 0.05 };
        if self.on {
            self.charge = (self.charge - dt / seconds).max(0.0);
            self.pause_s = 1.0;
            return;
        }
        self.pause_s = (self.pause_s - dt).max(0.0);
        if frozen || self.pause_s > 0.0 {
            return;
        }
        // Propio: recarga en marcha a cualquier velocidad (doc: solo desde 80 km/h),
        // porque un coche tocado o en callejuelas se quedaba sin nitro para siempre.
        let kmh = m.speed / KMH;
        if m.classic {
            // Solo yendo rápido y sin premio por derrapar (doc).
            if kmh >= 80.0 {
                self.charge = (self.charge + dt / table(&[(80.0, 50.0), (161.0, 30.0)], kmh)).min(1.0);
            }
            return;
        }
        let cruise = if kmh < 5.0 { 0.0 } else { 1.0 / table(&[(20.0, 40.0), (80.0, 25.0), (161.0, 15.0)], kmh) };
        // Y derrapando se llena en 5 s: la ciudad es pequeña.
        let sliding = if m.slip.abs() > DRIFT_ANGLE { drift } else { 0.0 };
        self.charge = (self.charge + (cruise + sliding / 5.0) * dt).min(1.0);
    }
}

/// Derrape de exhibición [0, 1]: a más de 56 km/h y más de 30° (doc).
pub fn show(m: &Motion, drift: f32) -> f32 {
    if m.speed > 56.0 * KMH && m.slip.abs() > std::f32::consts::FRAC_PI_6 { drift } else { 0.0 }
}

/// Franja de vueltas de la salida perfecta: por encima del punto de más
/// fuerza y sin llegar al corte.
pub const LAUNCH_REVS: std::ops::Range<f32> = 0.68..0.92;
/// Duración (s) y velocidad a la que acaba (doc: 4,5 s o 97 km/h).
const LAUNCH_S: f32 = 4.5;
const LAUNCH_TOP_MS: f32 = 97.0 * KMH;

/// Salida perfecta: parado, freno de mano y gas; se suelta el freno en la franja.
#[derive(Debug, Default, Clone, Copy)]
pub struct Launch {
    /// Preparándola: el motor sube de vueltas sin mover el coche.
    pub revving: bool,
    /// Calidad [0, 1] mientras dura; 0, sin efecto.
    pub quality: f32,
    left_s: f32,
}

impl Launch {
    pub fn update(&mut self, m: &Motion, rpm: f32, shifting: bool, dt: f32) {
        if self.revving && !m.handbrake && m.throttle > 0.5 && LAUNCH_REVS.contains(&rpm) {
            // Cuanto más arriba en la franja, mejor.
            self.quality = 0.4 + 0.6 * (rpm - LAUNCH_REVS.start) / (LAUNCH_REVS.end - LAUNCH_REVS.start);
            self.left_s = LAUNCH_S;
        }
        self.revving = m.handbrake && m.throttle > 0.0 && m.speed < 1.0;
        if !shifting {
            self.left_s -= dt;
        }
        if self.left_s <= 0.0 || m.throttle < 0.1 || m.handbrake || m.speed > LAUNCH_TOP_MS {
            self.quality = 0.0;
        }
    }
}

/// Dirección con ayudas: el jugador pide un giro y esto decide cuánto y a qué ritmo.
#[derive(Debug, Default, Clone, Copy)]
pub struct Steering {
    /// Mando suavizado (el teclado solo sabe decir todo o nada).
    input: f32,
    /// Cuánto tiempo se lleva manteniendo el giro [0, 1].
    hold: f32,
    /// Ángulo de las ruedas (rad).
    pub angle: f32,
}

/// Giro máximo (rad) a una velocidad (m/s), a gas a fondo.
pub fn max_steer(speed: f32) -> f32 {
    table(&STEER_LIMIT, speed / KMH).to_radians()
}

impl Steering {
    /// `weak` [0, 1]: dirección mermada tras un choque.
    pub fn update(&mut self, m: &Motion, drift: f32, braking: bool, weak: f32, dt: f32) {
        // Soltar el mando o cambiar de lado responde antes que empezar a girar.
        let back = m.steer.abs() < self.input.abs() || m.steer * self.input < 0.0;
        let rate = if back { 7.5 } else { 4.5 };
        // En la clásica la tecla llega entera: solo limita lo que tardan las ruedas.
        self.input = if m.classic { m.steer } else { self.input + (m.steer - self.input).clamp(-rate * dt, rate * dt) };
        self.hold += (m.steer.abs() - self.hold) * (1.0 - (-dt / 0.7).exp());

        // Levantar el pie o frenar deja girar más: ayuda a entrar en la curva.
        // (doc: a 100 km/h, frenando, de 14° a 30°).
        let lift = if m.classic { m.classic_lift(braking) } else if braking { 2.14 } else { 1.0 + 0.4 * (1.0 - m.throttle.clamp(0.0, 1.0)) };
        let cap = if m.slow { std::f32::consts::FRAC_PI_3 } else { MAX_STEER };
        let mut limit = (max_steer(m.speed) * lift * table(&STEER_HOLD, self.hold)).min(cap);
        let mut crash = 1.0 - 0.8 * weak;
        if m.classic {
            // El contravolante se libra del castigo: por eso va antes.
            limit *= m.classic_crash(weak);
            crash = 1.0;
        }
        // Con contravolante, permiso para llegar hasta el ángulo del derrape.
        if m.counter() > 0.0 {
            limit = limit.max(m.slip.abs().min(MAX_STEER));
        }
        // Derrapando, las ruedas ya buscan solas parte de la trayectoria.
        let caster = if m.classic { 0.0 } else { -m.slip.clamp(-MAX_STEER, MAX_STEER) * 0.55 * drift };
        let target = (self.input * limit * crash + caster).clamp(-cap, cap);
        let rate = table(&STEER_RATE, m.speed / KMH).to_radians() * (1.0 + 0.4 * self.hold) * if m.slow { 6.0 } else { 1.0 };
        self.angle += (target - self.angle).clamp(-rate * dt, rate * dt);
    }
}

/// Punta de cada marcha respecto a la velocidad máxima del vehículo.
const GEAR_TOPS: [f32; 5] = [0.26, 0.43, 0.62, 0.81, 1.04];
const SHIFT_UP_S: f32 = 0.24;
/// Bajar es cuatro veces más rápido que subir (doc).
const SHIFT_DOWN_S: f32 = 0.06;
/// Rozamiento de rodadura (1/s).
pub const ROLLING_PER_S: f32 = 0.012;

/// Caja automática de cinco marchas (−1 = marcha atrás).
#[derive(Debug, Clone, Copy)]
pub struct Gearbox {
    pub gear: i8,
    /// Vueltas del motor [0, 1], suavizadas (sonido y marcador).
    pub rpm: f32,
    shift_s: f32,
}

impl Default for Gearbox {
    fn default() -> Self {
        Self { gear: 1, rpm: 0.12, shift_s: 0.0 }
    }
}

/// Fuerza relativa del motor a cada nivel de vueltas; se corta en la zona roja.
fn torque(rpm: f32) -> f32 {
    if rpm > 1.05 { 0.0 } else { (1.0 - 1.25 * (rpm - 0.62).powi(2)).max(0.3) }
}

/// Aceleración (m/s²) que da una marcha a una velocidad.
fn pull(gear: i8, speed: f32, max_speed: f32, drive: f32) -> f32 {
    let top = GEAR_TOPS[(gear.clamp(1, 5) - 1) as usize];
    // Por debajo de un tercio de vueltas patina el embrague.
    drive * (GEAR_TOPS[0] / top).powf(0.8) * torque((speed / (max_speed * top)).max(0.33))
}

/// Resistencia del aire (1/m) que deja al vehículo justo en su velocidad máxima.
pub fn air_drag(max_speed: f32, drive: f32) -> f32 {
    ((pull(5, max_speed, max_speed, drive) - ROLLING_PER_S * max_speed) / max_speed.powi(2)).max(0.0)
}

impl Gearbox {
    /// Cambia si toca y devuelve la aceleración (m/s²) a gas a fondo.
    /// `settled`: cuatro ruedas en el suelo y sin patinar; solo así sube.
    /// `launch`: con la salida perfecta empuja como en su mejor punto.
    pub fn update(&mut self, forward: f32, throttle: f32, max_speed: f32, drive: f32, settled: bool, launch: bool, dt: f32) -> f32 {
        self.shift_s = (self.shift_s - dt).max(0.0);
        let speed = forward.abs();
        if throttle < 0.0 && forward < 1.0 {
            self.gear = -1;
        } else if self.gear < 0 && (throttle > 0.0 || forward > 1.0) {
            self.gear = 1;
        }
        if self.gear < 0 {
            self.spin(speed / 8.0, throttle.abs(), dt);
            return drive * 0.6;
        }
        let revs = |g: i8| speed / (max_speed * GEAR_TOPS[(g - 1) as usize]);
        if self.shift_s <= 0.0 {
            let now = pull(self.gear, speed, max_speed, drive);
            if self.gear < 5 && settled && throttle > 0.0 && (revs(self.gear) > 0.97 || pull(self.gear + 1, speed, max_speed, drive) > now) {
                self.gear += 1;
                self.shift_s = SHIFT_UP_S;
            } else {
                // Al reducir puede saltarse varias marchas.
                let wanted = if throttle > 0.0 { 0.72 } else { 0.5 };
                let from = self.gear;
                while self.gear > 1 && revs(self.gear - 1) < wanted {
                    self.gear -= 1;
                }
                if self.gear != from {
                    self.shift_s = SHIFT_DOWN_S;
                }
            }
        }
        self.spin(revs(self.gear), throttle, dt);
        let push = pull(self.gear, speed, max_speed, drive);
        let best = drive * (GEAR_TOPS[0] / GEAR_TOPS[(self.gear - 1) as usize]).powf(0.8);
        let force = if launch { best } else { push };
        force * if self.shifting() { 0.25 } else { 1.0 }
    }

    pub fn shifting(&self) -> bool {
        self.shift_s > 0.0
    }

    /// Parado con el freno de mano: el gas sube las vueltas en algo más de un
    /// segundo hasta el corte, donde rebotan.
    pub fn rev(&mut self, throttle: f32, dt: f32) {
        self.gear = 1;
        self.rpm += dt * if throttle > 0.0 { 0.62 * throttle } else { -0.8 };
        if self.rpm > 1.0 {
            self.rpm = 0.93;
        }
    }

    fn spin(&mut self, revs: f32, throttle: f32, dt: f32) {
        let want = revs.max(0.12 + 0.25 * throttle.clamp(0.0, 1.0)).min(1.0);
        self.rpm += (want - self.rpm) * (1.0 - (-14.0 * dt).exp());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 64.0;

    fn sliding(degrees: f32) -> Motion {
        Motion { speed: 25.0, slip: degrees.to_radians(), throttle: 1.0, ..Default::default() }
    }

    #[test]
    fn drift_enters_fast_and_fades_slowly() {
        let mut d = Drift::default();
        let slow = Motion { speed: 8.0, handbrake: true, ..Default::default() };
        d.update(&slow, DT);
        assert_eq!(d.level, 0.0, "despacio no se derrapa");
        let pull = Motion { speed: 20.0, handbrake: true, ..Default::default() };
        let steps_in = (0..).take_while(|_| { d.update(&pull, DT); d.level < 1.0 }).count();
        let steps_out = (0..).take_while(|_| { d.update(&Motion { speed: 20.0, ..Default::default() }, DT); d.level > 0.0 }).count();
        assert!(steps_in <= 10 && steps_out >= 30, "{steps_in} {steps_out}");
    }

    #[test]
    fn throttle_holds_the_drift_and_lifting_ends_it() {
        let mut d = Drift { level: 1.0, ..Default::default() };
        for _ in 0..64 { d.update(&sliding(20.0), DT); }
        assert_eq!(d.level, 1.0);
        // Sin gas se apaga en medio segundo, el tiempo de enderezarse.
        for i in 0..40 { d.update(&Motion { throttle: 0.0, ..sliding(20.0 - i as f32 * 0.5) }, DT); }
        assert_eq!(d.level, 0.0);
    }

    #[test]
    fn countersteering_loosens_the_rear() {
        let d = Drift { level: 1.0, ..Default::default() };
        let free = d.rear_grip(&sliding(25.0));
        let counter = d.rear_grip(&Motion { steer: -1.0, ..sliding(25.0) });
        let table = |deg: f32, counter: f32| d.rear_grip(&Motion { yaw_rate: 0.5236, steer: -counter, ..sliding(deg) });
        for (deg, none, tenth) in [(15.0, 0.72, 0.42), (30.0, 0.62, 0.36), (45.0, 0.52, 0.34)] {
            assert!((table(deg, 0.0) - none).abs() < 0.02 && (table(deg, 0.1) - tenth).abs() < 0.02, "tabla del capítulo 1 a {deg}°");
            assert!((table(deg, 0.25) - 0.34).abs() < 0.001);
        }
        assert!(counter < free && counter >= DRIFT_MIN_GRIP, "{counter} {free}");
        assert!(Drift::default().rear_grip(&sliding(8.0)) > 1.0, "sin derrape, más estable");
    }

    #[test]
    fn steering_narrows_with_speed_but_allows_countersteer() {
        assert!(max_steer(0.0) > 0.69 && max_steer(55.6) < 0.1);
        let mut s = Steering::default();
        let m = Motion { steer: -1.0, speed: 35.0, ..sliding(35.0) };
        for _ in 0..64 { s.update(&m, 0.0, false, 0.0, DT); }
        assert!(s.angle < -0.6, "contravolante hasta el ángulo del derrape: {}", s.angle);
    }

    /// La clásica: los números de la documentación y las ayudas para parecerse al juego de referencia.
    #[test]
    fn classic_handling_follows_the_book() {
        let classic = |kmh: f32, m: Motion| Motion { speed: kmh * KMH, classic: true, ..m };
        let m = classic(90.0, Motion { steer: 1.0, handbrake: true, ..sliding(45.0) });
        let d = Drift { level: 1.0, ..Default::default() };
        assert_eq!((m.corner_pull(false), m.scrub()), (0.0, 0.0));
        // El derrape perdona la frenada con gas; menos con el freno de mano, y nada al frenar o en la de ciudad.
        let gas = Motion { throttle: 1.0, handbrake: false, ..m };
        assert!((d.glide(&gas) - GLIDE_GAS).abs() < 0.01 && d.glide(&m) < d.glide(&gas));
        assert_eq!((d.glide(&Motion { braking: true, ..gas }), d.glide(&Motion { classic: false, ..gas })), (0.0, 0.0));
        assert_eq!(classic(90.0, sliding(30.0)).bite(true), 0.0);
        assert_eq!(classic(60.0, Motion { braking: true, steer: 1.0, ..Default::default() }).brake_turn(), 0.0);

        // Giro tras un choque: 79 % a 50 km/h, 58 % a 100 y 20 % a 200.
        for (kmh, left) in [(50.0, 0.79), (100.0, 0.58), (200.0, 0.2)] {
            assert!((classic(kmh, Motion::default()).classic_crash(1.0) - left).abs() < 0.01, "{kmh} km/h");
        }
        assert_eq!(classic(200.0, Motion::default()).classic_crash(0.0), 1.0);

        // Soltar el gas gira un 72 % más; frenar, el doble; a 200 km/h, bastante menos.
        let lift = |kmh: f32, throttle: f32, braking: bool| classic(kmh, Motion { throttle, ..Default::default() }).classic_lift(braking);
        assert_eq!(lift(50.0, 1.0, false), 1.0);
        assert!((lift(50.0, 0.0, false) - 1.725).abs() < 0.01 && (lift(50.0, -1.0, true) - 2.09).abs() < 0.01);
        assert!((1.5..1.65).contains(&lift(200.0, -1.0, true)));

        // Con teclado, giro completo a 100 km/h en menos de 0,1 s; la otra tarda más.
        let time = |classic: bool| {
            let m = Motion { steer: 1.0, speed: 100.0 * KMH, throttle: 1.0, classic, ..Default::default() };
            let mut s = Steering::default();
            (1..).take_while(|_| { s.update(&m, 0.0, false, 0.0, DT); s.angle < max_steer(m.speed) * 0.99 }).count() as f32 * DT
        };
        assert!(time(true) < 0.1 && time(false) > 0.15, "{} {}", time(true), time(false));

        // Nitro: nada por debajo de 80 km/h ni derrapando; 50 s a 80 y 30 s a 161.
        let filled = |kmh: f32| {
            let mut n = Nitro { charge: 0.0, ..Default::default() };
            for _ in 0..64 * 10 { n.update(false, &classic(kmh, sliding(40.0)), 3, 1.0, 4.0, false, DT); }
            n.charge
        };
        assert_eq!(filled(70.0), 0.0);
        assert!((filled(80.0) - 0.2).abs() < 0.01 && (filled(161.0) - 0.333).abs() < 0.01);
    }

    #[test]
    fn nitro_burns_waits_and_recharges_with_speed_or_drift() {
        let mut n = Nitro::default();
        let at = |speed: f32| Motion { speed, throttle: 1.0, ..Default::default() };
        n.update(true, &at(3.0), 1, 0.0, 4.0, false, DT);
        assert!(!n.on, "por debajo de 16 km/h no entra");
        for _ in 0..64 * 5 { n.update(true, &at(20.0), 2, 0.0, 4.0, false, DT); }
        assert!(n.charge < 0.06 && !n.on, "se agota: {}", n.charge);
        for _ in 0..64 * 5 { n.update(false, &at(0.0), 2, 0.0, 4.0, false, DT); }
        assert!(n.charge < 0.06, "parado no recarga");
        for _ in 0..64 * 5 { n.update(false, &at(10.0), 2, 0.0, 4.0, false, DT); }
        assert!((0.1..0.3).contains(&n.charge), "despacio, poco a poco: {}", n.charge);
        for _ in 0..64 * 5 { n.update(false, &sliding(40.0), 2, 1.0, 4.0, false, DT); }
        assert!(n.charge > 0.5, "derrapando sí: {}", n.charge);
        let before = n.charge;
        for _ in 0..64 { n.update(false, &sliding(40.0), 2, 1.0, 4.0, true, DT); }
        assert_eq!(n.charge, before, "con cámara lenta no");
    }

    #[test]
    fn a_perfect_launch_needs_the_right_revs() {
        let try_at = |rpm: f32| {
            let mut l = Launch::default();
            l.update(&Motion { throttle: 1.0, handbrake: true, ..Default::default() }, rpm, false, DT);
            assert!(l.revving);
            l.update(&Motion { throttle: 1.0, ..Default::default() }, rpm, false, DT);
            l.quality
        };
        assert_eq!((try_at(0.5), try_at(0.97)), (0.0, 0.0), "corto o pasado de vueltas");
        assert!(try_at(0.7) > 0.3 && try_at(0.9) > try_at(0.7));
    }

    #[test]
    fn gearbox_climbs_to_the_top_speed_and_back() {
        let (mut b, mut v, max, drive) = (Gearbox::default(), 0.0f32, 56.0, 8.5);
        let mut gears = vec![1];
        for _ in 0..64 * 60 {
            let a = b.update(v, 1.0, max, drive, true, false, DT);
            v += (a - ROLLING_PER_S * v - air_drag(max, drive) * v * v) * DT;
            if *gears.last().unwrap() != b.gear { gears.push(b.gear); }
        }
        assert_eq!(gears, [1, 2, 3, 4, 5], "sin dudar entre marchas");
        assert!((v - max).abs() < 1.5, "punta {v}");
        for _ in 0..64 { b.update(3.0, 0.0, max, drive, true, false, DT); }
        assert_eq!(b.gear, 1);
        b.update(20.0, 1.0, max, drive, false, false, DT);
        assert_eq!(b.gear, 1, "en el aire o patinando no sube");
    }
}
