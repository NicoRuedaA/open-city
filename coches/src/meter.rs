//! Mediciones: lo que hace el coche ahora mismo y los ensayos, que lo conducen solos para poder comparar
//! un ajuste con otro.

use crate::car::{Current, Notice, Order, TestCar};
use crate::controls::Autopilot;
use crate::models::Garage;
use crate::track::{CIRCLE, HALF_M, STRAIGHT_START};
use crate::vehicle::{Vehicle, VehicleIntent, VehicleSpec};
use avian3d::prelude::*;
use bevy::prelude::*;
use std::collections::{HashMap, VecDeque};

const KMH: f32 = 3.6;
const G: f32 = 9.81;

/// Un instante, para las gráficas.
#[derive(Debug, Default, Clone, Copy)]
pub struct Sample {
    pub kmh: f32,
    /// Aceleración a lo largo y de lado (g).
    pub long: f32,
    pub side: f32,
    pub rpm: f32,
}

/// Muestras por segundo y las que se guardan (15 s).
pub const RATE: f32 = 30.0;
pub const KEPT: usize = 450;

#[derive(Resource, Default)]
pub struct Meter {
    pub samples: VecDeque<Sample>,
    pub now: Sample,
    pub top_kmh: f32,
    /// Último 0–100 a mano (s).
    pub to_100: Option<f32>,
    clock: f32,
    before: Option<Vec3>,
    launch: Option<f32>,
}

#[derive(Debug, Default, Clone, PartialEq, serde::Serialize)]
pub struct Sheet {
    /// Segundos hasta 50, 100 y 200 km/h.
    pub to: [Option<f32>; 3],
    /// Tiempo (s) y velocidad (km/h) a los 400 m.
    pub quarter: Option<(f32, f32)>,
    /// Lo más que ha corrido en la recta.
    pub top_kmh: Option<f32>,
    /// Metros de frenada y desde qué velocidad (km/h).
    pub brake: Option<(f32, f32)>,
    /// Agarre lateral (g), radio (m) y velocidad (km/h) girando a tope.
    pub corner: Option<(f32, f32, f32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Recta: acelerar a fondo y frenar a fondo.
    Straight,
    /// Girar a tope sin perder velocidad.
    Corner,
}

impl Kind {
    pub const ALL: [(Self, &'static str, &'static str); 2] = [(Self::Straight, "recta", "Acelerar y frenar"), (Self::Corner, "curva", "Girar a tope")];
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
enum Phase {
    #[default]
    Settle,
    Run,
    Brake {
        at: Vec3,
        from: f32,
    },
}

#[derive(Resource, Default)]
pub struct Trial {
    /// Los que faltan; el primero es el que se está haciendo.
    queue: VecDeque<Kind>,
    phase: Phase,
    t: f32,
    start: Vec3,
    /// De la curva: tiempo girando y, desde que se asienta, tiempo, ángulo (rad) y distancia (m).
    turned: [f32; 4],
    sheet: Sheet,
    /// Resultados de cada coche: los de ahora y los de antes.
    pub results: HashMap<String, (Sheet, Sheet)>,
}

impl Trial {
    pub fn running(&self) -> bool {
        !self.queue.is_empty()
    }

    pub fn doing(&self) -> Option<Kind> {
        self.queue.front().copied()
    }

    pub fn start(&mut self, kinds: impl IntoIterator<Item = Kind>) {
        self.queue = kinds.into_iter().collect();
        (self.phase, self.t, self.sheet) = (Phase::Settle, 0.0, Sheet::default());
    }

    pub fn stop(&mut self) {
        self.queue.clear();
    }

    /// Guarda la hoja del coche. Lo que no se ha medido ahora se queda como estaba, también lo de antes.
    fn note(&mut self, id: &str) {
        let new = std::mem::take(&mut self.sheet);
        let (old, older) = self.results.remove(id).unwrap_or_default();
        let (straight, corner) = (new.top_kmh.is_some(), new.corner.is_some());
        let pick = |s: &Sheet, c: &Sheet| Sheet { corner: c.corner, ..s.clone() };
        let now = pick(if straight { &new } else { &old }, if corner { &new } else { &old });
        let before = pick(if straight { &old } else { &older }, if corner { &old } else { &older });
        self.results.insert(id.into(), (now, before));
    }
}

pub struct MeterPlugin;

impl Plugin for MeterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Meter>().init_resource::<Trial>().add_systems(FixedUpdate, (measure, trial).chain());
    }
}

fn measure(time: Res<Time>, mut meter: ResMut<Meter>, current: Res<Current>, cars: Query<(&Vehicle, &Rotation, &LinearVelocity), With<TestCar>>, mut owner: Local<Option<Entity>>) {
    let Some((e, (v, rot, vel))) = current.entity.and_then(|e| Some((e, cars.get(e).ok()?))) else { return };
    let dt = time.delta_secs();
    if *owner != Some(e) {
        *owner = Some(e);
        (meter.before, meter.launch, meter.top_kmh, meter.to_100) = (None, None, 0.0, None);
    }
    let push = meter.before.map_or(Vec3::ZERO, |b| (vel.0 - b) / dt / G);
    meter.before = Some(vel.0);
    let kmh = vel.0.with_y(0.0).length() * KMH;
    // Suavizado: un paso suelto baila mucho. Un salto de sitio no cuenta.
    let k = if push.length() > 40.0 { 0.0 } else { 0.18 };
    let (long, side) = (push.dot(rot.0 * Vec3::NEG_Z), push.dot(rot.0 * Vec3::X));
    meter.now = Sample { kmh, long: meter.now.long + (long - meter.now.long) * k, side: meter.now.side + (side - meter.now.side) * k, rpm: v.rpm };
    meter.top_kmh = meter.top_kmh.max(kmh);
    // 0–100 conduciendo a mano: cuenta desde que arranca.
    if kmh < 1.0 {
        meter.launch = Some(0.0);
    } else if let Some(t) = meter.launch {
        meter.launch = Some(t + dt);
        if kmh >= 100.0 {
            (meter.to_100, meter.launch) = (Some(t + dt), None);
        }
    }
    meter.clock += dt;
    if meter.clock >= 1.0 / RATE {
        meter.clock -= 1.0 / RATE;
        let now = meter.now;
        meter.samples.push_back(now);
        if meter.samples.len() > KEPT {
            meter.samples.pop_front();
        }
    }
}

/// Velocidad a la que se prueba la curva (m/s).
fn corner_speed(spec: &VehicleSpec) -> f32 {
    (60.0 / KMH).min(spec.max_speed_ms * 0.6)
}

/// Lo que tarda en asentarse en la curva y lo que se mide después (s).
const CORNER_S: (f32, f32) = (1.5, 4.0);

fn trial(
    time: Res<Time>,
    garage: Res<Garage>,
    current: Res<Current>,
    mut trial: ResMut<Trial>,
    mut auto: ResMut<Autopilot>,
    mut orders: MessageWriter<Order>,
    mut notice: MessageWriter<Notice>,
    cars: Query<(&Vehicle, &VehicleSpec, &Position, &LinearVelocity, &AngularVelocity), With<TestCar>>,
    mut ours: Local<bool>,
) {
    let Some(kind) = trial.doing() else {
        if std::mem::take(&mut *ours) {
            auto.0 = None;
        }
        return;
    };
    let Some((v, spec, pos, vel, spin)) = current.entity.filter(|_| current.ready).and_then(|e| cars.get(e).ok()) else { return };
    *ours = true;
    let dt = time.delta_secs();
    let was = trial.t;
    trial.t += dt;
    let speed = vel.0.with_y(0.0).length();
    let mut intent = VehicleIntent::default();
    let mut done = false;
    match trial.phase {
        Phase::Settle => {
            if was == 0.0 {
                let at = if kind == Kind::Straight { STRAIGHT_START } else { CIRCLE + Vec3::new(20.0, 0.0, 30.0) };
                orders.write(Order::Go(at, 0.0));
            }
            intent.brake = true;
            if trial.t > 1.5 {
                (trial.phase, trial.t, trial.start, trial.turned) = (Phase::Run, 0.0, pos.0, [0.0; 4]);
            }
        }
        Phase::Run if kind == Kind::Straight => {
            intent.throttle = 1.0;
            // Mantiene el eje: con poco volante, para no frenarlo.
            intent.steer = (pos.0.x * 0.02 + vel.0.x * 0.05).clamp(-0.2, 0.2);
            let t = trial.t;
            for (i, goal) in [50.0, 100.0, 200.0].into_iter().enumerate() {
                if trial.sheet.to[i].is_none() && speed * KMH >= goal {
                    trial.sheet.to[i] = Some(t);
                }
            }
            if trial.start.z - pos.0.z >= 400.0 && trial.sheet.quarter.is_none() {
                trial.sheet.quarter = Some((t, speed * KMH));
            }
            trial.sheet.top_kmh = Some(trial.sheet.top_kmh.unwrap_or(0.0).max(speed * KMH));
            // Sitio para parar, con margen: a la mitad de lo que dan los frenos o el agarre.
            let need = speed * speed / (2.0 * (spec.brake_ms2.min(spec.grip * G) * 0.5).max(2.0)) + 15.0;
            let left = pos.0.z + HALF_M - 10.0;
            // Lento y ya sin subir de velocidad: no hace falta llegar al final.
            let flat = speed > spec.max_speed_ms * 0.985 && t > 12.0;
            if left < need || flat || t > 70.0 {
                trial.phase = Phase::Brake { at: pos.0, from: speed };
            }
        }
        Phase::Brake { mut at, mut from } => {
            intent.brake = true;
            // Se cuenta desde 100 km/h, o desde lo que llevara si no llega.
            if from * KMH > 100.0 && speed * KMH <= 100.0 {
                (at, from) = (pos.0, speed);
                trial.phase = Phase::Brake { at, from };
            }
            if speed < 0.3 {
                // Justo al pasar de 100 iba un pelo por debajo: se lleva a 100, que la distancia va con el cuadrado.
                let (d, v) = (at.distance(pos.0), from * KMH);
                trial.sheet.brake = Some(if (95.0..100.0).contains(&v) { (d * (100.0 / v).powi(2), 100.0) } else { (d, v) });
                done = true;
            }
        }
        Phase::Run => {
            let goal = corner_speed(spec);
            intent.throttle = ((goal - speed) * 0.6 + 0.12).clamp(0.0, 1.0);
            if trial.turned[0] > 0.0 || speed > goal * 0.97 || trial.t > 12.0 {
                intent.steer = 1.0;
                trial.turned[0] += dt;
                if trial.turned[0] > CORNER_S.0 {
                    trial.turned[1] += dt;
                    trial.turned[2] += spin.0.y.abs() * dt;
                    trial.turned[3] += speed * dt;
                }
                let [_, t, angle, path] = trial.turned;
                if t > CORNER_S.1 {
                    let (rate, v) = (angle / t, path / t);
                    trial.sheet.corner = Some((rate * v / G, if angle > 0.05 { path / angle } else { f32::INFINITY }, v * KMH));
                    done = true;
                }
            }
        }
    }
    // Volcado o fuera: no tiene sentido seguir.
    if (v.grounded == [false; 4] && trial.t > 8.0 && speed < 0.5) || pos.0.abs().max_element() > HALF_M + 5.0 {
        notice.write(Notice("El coche no ha podido terminar el ensayo".into()));
        done = true;
    }
    auto.0 = Some(intent);
    if done {
        trial.queue.pop_front();
        (trial.phase, trial.t) = (Phase::Settle, 0.0);
        if !trial.running() {
            trial.note(&garage.cars[current.index].id);
            auto.0 = None;
            notice.write(Notice("Ensayo terminado".into()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_trial_only_moves_what_it_measured() {
        let mut t = Trial::default();
        let mut run = |top: Option<f32>, g: Option<f32>| {
            t.sheet = Sheet { top_kmh: top, corner: g.map(|g| (g, 10.0, 50.0)), ..default() };
            t.note("x");
            t.results["x"].clone()
        };
        run(Some(100.0), None);
        let (now, before) = run(None, Some(1.0));
        assert_eq!((now.top_kmh, now.corner.map(|c| c.0), before), (Some(100.0), Some(1.0), Sheet::default()));
        let (now, before) = run(Some(120.0), None);
        assert_eq!((now.top_kmh, now.corner.map(|c| c.0)), (Some(120.0), Some(1.0)));
        assert_eq!((before.top_kmh, before.corner), (Some(100.0), None));
    }
}
