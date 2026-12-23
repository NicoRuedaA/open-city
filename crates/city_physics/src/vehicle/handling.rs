//! Reglas de conducción arcade, sin motor de física: derrape, dirección,
//! neumático y caja de cambios. Son funciones puras para poder probarlas solas.
//!
//! El comportamiento y los valores marcados con «doc» siguen la documentación de
//! conducción de Nico (`nfsmw-research/documentacion-2026-12-23`, capítulos 1 a 5);
//! el código es propio. Ver docs/CONDUCCION.md.
//!
//! Signos: dirección positiva = izquierda; deslizamiento positivo = el coche
//! se va hacia su derecha (el morro apunta a la izquierda de la trayectoria).


const KMH: f32 = 1.0 / 3.6;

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
/// Freno invisible del giro (doc: 1,7 / 0,4 / 0,2 / 0,18 s en reducirlo a la mitad).
const YAW_DAMPING: [(f32, f32); 6] = [(0.0, 0.0), (15.0, 0.41), (30.0, 1.73), (45.0, 3.47), (60.0, 3.85), (90.0, 0.0)];

/// Giro máximo de las ruedas (doc: 45°).
pub const MAX_STEER: f32 = 0.7854;
/// Límite de giro (grados) según la velocidad (km/h) a gas a fondo (doc).
const STEER_LIMIT: [(f32, f32); 6] = [(0.0, 40.0), (50.0, 24.0), (100.0, 14.0), (150.0, 8.5), (200.0, 5.4), (300.0, 3.6)];
/// Cuánto se amplía al mantener el giro (doc, tabla corregida del original).
const STEER_HOLD: [(f32, f32); 6] = [(0.0, 1.0), (0.2, 1.0), (0.4, 1.1), (0.6, 1.2), (0.8, 1.25), (1.0, 1.35)];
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
}

impl Motion {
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
        let starts = m.speed > DRIFT_ENTER_MS && (m.handbrake || angle > DRIFT_ANGLE);
        // Ya cruzado: lo sostienen el gas (medio gas pide el doble de ángulo) o
        // que siga abriéndose sin contravolante.
        let held = self.level > 0.0
            && m.speed > DRIFT_KEEP_MS
            && (m.handbrake || angle * m.throttle.max(0.0) > DRIFT_ANGLE || (growing && angle > DRIFT_ANGLE && m.counter() < 0.1));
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
        -m.slip.signum() * (m.slip.abs() - 0.66).clamp(0.0, 0.5) * 14.0 * self.level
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
        self.input += (m.steer - self.input).clamp(-rate * dt, rate * dt);
        self.hold += (m.steer.abs() - self.hold) * (1.0 - (-dt / 0.7).exp());

        // Levantar el pie o frenar deja girar más: ayuda a entrar en la curva.
        // (doc: a 100 km/h, frenando, de 14° a 30°).
        let lift = if braking { 2.14 } else { 1.0 + 0.4 * (1.0 - m.throttle.clamp(0.0, 1.0)) };
        let mut limit = (max_steer(m.speed) * lift * table(&STEER_HOLD, self.hold)).min(MAX_STEER);
        // Con contravolante, permiso para llegar hasta el ángulo del derrape.
        if m.counter() > 0.0 {
            limit = limit.max(m.slip.abs().min(MAX_STEER));
        }
        // Derrapando, las ruedas ya buscan solas parte de la trayectoria.
        let caster = -m.slip.clamp(-MAX_STEER, MAX_STEER) * 0.55 * drift;
        let target = (self.input * limit * (1.0 - 0.8 * weak) + caster).clamp(-MAX_STEER, MAX_STEER);
        let rate = table(&STEER_RATE, m.speed / KMH).to_radians() * (1.0 + 0.4 * self.hold);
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
    pub fn update(&mut self, forward: f32, throttle: f32, max_speed: f32, drive: f32, settled: bool, dt: f32) -> f32 {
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
        pull(self.gear, speed, max_speed, drive) * if self.shift_s > 0.0 { 0.25 } else { 1.0 }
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

    #[test]
    fn gearbox_climbs_to_the_top_speed_and_back() {
        let (mut b, mut v, max, drive) = (Gearbox::default(), 0.0f32, 56.0, 8.5);
        let mut gears = vec![1];
        for _ in 0..64 * 60 {
            let a = b.update(v, 1.0, max, drive, true, DT);
            v += (a - ROLLING_PER_S * v - air_drag(max, drive) * v * v) * DT;
            if *gears.last().unwrap() != b.gear { gears.push(b.gear); }
        }
        assert_eq!(gears, [1, 2, 3, 4, 5], "sin dudar entre marchas");
        assert!((v - max).abs() < 1.5, "punta {v}");
        for _ in 0..64 { b.update(3.0, 0.0, max, drive, true, DT); }
        assert_eq!(b.gear, 1);
        b.update(20.0, 1.0, max, drive, false, DT);
        assert_eq!(b.gear, 1, "en el aire o patinando no sube");
    }
}
