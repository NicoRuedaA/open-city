//! Vehículo básico propio (documento 02 §4: no hay crate de vehículos para Avian 0.8).
//!
//! Modelo de «rayos por rueda» (*raycast vehicle*): el chasis es un cuerpo dinámico de Avian3D;
//! cada rueda lanza un rayo hacia abajo y, si toca suelo, aplica en el punto de contacto:
//! suspensión (muelle, amortiguador y barra estabilizadora), tracción trasera, freno y agarre
//! lateral. Todo sale del mismo presupuesto de agarre: lo que gasta el gas le falta a la curva.
//!
//! Las reglas de conducción (derrape con nivel propio, dirección con ayudas y marchas) están en
//! [`handling`]. Aquí se añaden las ayudas que tocan el cuerpo: aire, saltos y choques.
//! Valores y procedencia en docs/CONDUCCION.md.
//!
//! Lo usan el juego y car-editor (coches/README.md).

pub mod handling;

use avian3d::prelude::*;
use bevy::prelude::*;
use handling::{air_drag, tyre_curve, Drift, Gearbox, HandlingStyle, Launch, Motion, Nitro, Steering, ROLLING_PER_S};

pub const CHASSIS_SIZE_M: Vec3 = Vec3::new(1.8, 0.6, 4.2);
pub const MASS_KG: f32 = 1200.0;
pub const WHEEL_RADIUS_M: f32 = 0.35;
pub const SUSPENSION_REST_M: f32 = 0.3;
/// Puntos de anclaje de las ruedas, en el sistema local del chasis (−Z = delante).
pub const WHEEL_ANCHORS: [Vec3; 4] = [
    Vec3::new(-0.8, -0.3, -1.35), // delantera izquierda
    Vec3::new(0.8, -0.3, -1.35),  // delantera derecha
    Vec3::new(-0.8, -0.3, 1.35),  // trasera izquierda
    Vec3::new(0.8, -0.3, 1.35),   // trasera derecha
];
const G: f32 = 9.81;
/// Lo que se hunde la suspensión con el coche parado (m).
pub const SAG_M: f32 = 0.1;
/// Carga máxima de una rueda, en veces su peso en reposo: sin rebotes absurdos.
const MAX_LOAD: f32 = 4.0;
/// Velocidad máxima (m/s): 200 km/h. Provisional arcade: el límite urbano de
/// 50 km/h (RD 1428/2003, art. 50) queda para el tráfico IA.
pub const MAX_SPEED_MS: f32 = 200.0 / 3.6;
/// Velocidad máxima marcha atrás (m/s).
pub const MAX_REVERSE_MS: f32 = 8.0;
/// Agarre de una rueda bloqueada respecto a la que rueda.
const LOCKED_GRIP: f32 = 0.8;
/// Conducción clásica: agarre de una rueda que patina o va bloqueada (doc: de
/// serie, entre 0,83 y 0,94 según el coche).
const SLIDING_GRIP: f32 = 0.88;
/// Clásica: fuerza (rad/s²) con que se endereza al tocar otro coche.
const CAR_UPRIGHT: f32 = 25.0;
/// Clásica: parte del giro de un choque con otro coche que llega a quien conduce.
const CAR_SPIN: f32 = 0.3;
/// Parte del agarre que el gas puede gastar en recta y en curva sin derrapar.
const TRACTION_SHARE: f32 = 0.8;
/// En el aire: gravedad de más (parte de g) y altura desde la que se endereza (m).
const AIR_GRAVITY: f32 = 0.3;
const AIR_ALIGN_M: f32 = 15.0;
/// Tope de las ayudas laterales juntas (m/s²).
const SIDE_MS2: f32 = 30.0;
/// Rapidez (1/s) con la que el morro sigue a la ayuda de esquina.
const CORNER_YAW: f32 = 8.0;
/// Nitro: empujón mínimo por unidad de multiplicador (m/s²) y punta extra.
const NITRO_MIN_MS2: f32 = 3.0;
const NITRO_OVER: f32 = 1.15;
/// Cambio brusco de velocidad (m/s en un paso) que cuenta como choque.
const CRASH_MS: f32 = 3.0;
/// Tiempo con la dirección mermada tras un choque y sin trompo contra un muro (s).
const CRASH_STEER_S: f32 = 1.0;
const WALL_S: f32 = 0.25;

/// Mandos del vehículo: acelerador [−1, 1] (negativo = frenar y luego marcha
/// atrás), dirección [−1, 1] (positivo = izquierda), freno de servicio y
/// freno de mano (derrape).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct VehicleIntent {
    pub throttle: f32,
    pub steer: f32,
    pub brake: bool,
    pub handbrake: bool,
    pub nitro: bool,
    /// Cámara lenta en marcha: el coche responde mejor.
    pub slow: bool,
}

/// Medidas y carácter de un vehículo. El origen es el centro del chasis; −Z, delante.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct VehicleSpec {
    pub size_m: Vec3,
    pub mass_kg: f32,
    pub anchors: [Vec3; 4],
    pub wheel_radius_m: f32,
    /// Altura del centro de masas respecto al del chasis (bajo, para que no vuelque).
    pub mass_y_m: f32,
    /// Altura del origen en reposo sobre el suelo.
    pub rest_y_m: f32,
    pub max_speed_ms: f32,
    /// Empuje máximo en primera (m/s²); cada marcha da menos.
    pub drive_ms2: f32,
    /// Agarre de los neumáticos (veces el peso que aguantan de lado).
    pub grip: f32,
    /// Parte del empuje que va atrás: 1 tracción trasera, 0 delantera.
    pub rear_drive: f32,
    /// Conducción clásica: parte del giro de las ruedas que llega al coche (doc:
    /// entre 0,25 y 0,73). Con menos es más torpe; con 1 acabaría en trompo.
    pub turn_in: f32,
    /// Nitro: por cuánto multiplica el empuje y cuánto dura (s). Sin nitro, 1 y 0.
    pub nitro: (f32, f32),
    /// Largo de la suspensión suelta y lo que se hunde con el coche parado (m): cuanto menos, más dura.
    pub travel_m: f32,
    pub sag_m: f32,
    /// Amortiguación (ζ): 1 no rebota nada.
    pub damping: f32,
    /// Barra estabilizadora, como parte del muelle.
    pub anti_roll: f32,
    /// Frenada máxima y freno motor al soltar el gas (m/s²).
    pub brake_ms2: f32,
    pub engine_brake_ms2: f32,
    /// Presión del aire contra el suelo (1/m): 0,00095 son 0,3 g a 200 km/h.
    pub downforce: f32,
    pub name: &'static str,
}

impl VehicleSpec {
    pub const CAR: Self = Self {
        size_m: CHASSIS_SIZE_M,
        mass_kg: MASS_KG,
        anchors: WHEEL_ANCHORS,
        wheel_radius_m: WHEEL_RADIUS_M,
        mass_y_m: -0.5,
        rest_y_m: 0.85,
        max_speed_ms: MAX_SPEED_MS,
        drive_ms2: 8.5,
        // Como un compacto de serie (doc, capítulo 8: 1,55 a 1,7).
        grip: 1.6,
        rear_drive: 1.0,
        turn_in: 0.45,
        nitro: (1.83, 3.3),
        travel_m: SUSPENSION_REST_M,
        sag_m: SAG_M,
        damping: 0.5,
        anti_roll: 0.5,
        brake_ms2: 12.0,
        engine_brake_ms2: 0.9,
        downforce: 0.00095,
        name: "coche",
    };
    /// Coches de la calle. Pesos, agarres y proporciones de fuerza, en el orden
    /// de los coches de serie del capítulo 8; las puntas, recortadas al mapa.
    pub const COMPACT: Self = Self { mass_kg: 1100.0, drive_ms2: 8.0, grip: 1.55, rear_drive: 0.0, turn_in: 0.35, max_speed_ms: 185.0 / 3.6, name: "utilitario", ..Self::CAR };
    pub const SEDAN: Self = Self { mass_kg: 1550.0, drive_ms2: 8.6, grip: 1.65, max_speed_ms: 205.0 / 3.6, name: "berlina", ..Self::CAR };
    pub const SUV: Self = Self { mass_kg: 2000.0, drive_ms2: 7.4, grip: 1.4, rear_drive: 0.5, turn_in: 0.4, mass_y_m: -0.38, max_speed_ms: 175.0 / 3.6, name: "todoterreno", ..Self::CAR };
    pub const TAXI: Self = Self { mass_kg: 1600.0, drive_ms2: 7.6, grip: 1.5, turn_in: 0.4, max_speed_ms: 185.0 / 3.6, name: "taxi", ..Self::CAR };
    pub const SPORT: Self =
        Self { mass_kg: 1400.0, drive_ms2: 11.5, grip: 1.85, turn_in: 0.45, max_speed_ms: 250.0 / 3.6, nitro: (2.0, 5.0), name: "deportivo", ..Self::CAR };
    /// Autobús de 12,2 m: pesado, lento en salir y con tope de 60 km/h.
    pub const BUS: Self = Self {
        size_m: Vec3::new(2.55, 2.9, 12.2),
        mass_kg: 11_000.0,
        anchors: [Vec3::new(-1.1, -1.22, -3.4), Vec3::new(1.1, -1.22, -3.4), Vec3::new(-1.1, -1.22, 3.4), Vec3::new(1.1, -1.22, 3.4)],
        wheel_radius_m: 0.45,
        mass_y_m: -1.0,
        rest_y_m: 1.87,
        max_speed_ms: 60.0 / 3.6,
        drive_ms2: 2.6,
        grip: 0.8,
        rear_drive: 1.0,
        turn_in: 0.45,
        nitro: (1.0, 0.0),
        name: "autobús",
        ..Self::CAR
    };

    /// Camión de tamaño corriente; cada modelo pone el suyo ([`Self::fitted`]).
    pub const TRUCK: Self = Self {
        size_m: Vec3::new(2.5, 2.9, 8.5),
        mass_kg: 8500.0,
        mass_y_m: -0.95,
        max_speed_ms: 90.0 / 3.6,
        drive_ms2: 3.2,
        grip: 0.95,
        name: "camión",
        ..Self::BUS
    };
    /// Patinetes y monorruedas, con el peso de quien va encima. Para la física son una caja baja con
    /// cuatro apoyos juntos, que no se cae sola; lo que se inclina en las curvas es solo el dibujo.
    pub const SCOOTER: Self = Self {
        size_m: Vec3::new(0.5, 1.0, 1.1),
        mass_kg: 95.0,
        anchors: [Vec3::new(-0.2, -0.4, -0.4), Vec3::new(0.2, -0.4, -0.4), Vec3::new(-0.2, -0.4, 0.4), Vec3::new(0.2, -0.4, 0.4)],
        wheel_radius_m: 0.15,
        mass_y_m: -0.6,
        rest_y_m: 0.75,
        max_speed_ms: 25.0 / 3.6,
        drive_ms2: 3.5,
        grip: 0.9,
        rear_drive: 1.0,
        turn_in: 0.45,
        nitro: (1.0, 0.0),
        name: "patinete",
        ..Self::CAR
    };

    /// Se va encima: un golpe tira a quien lo lleva.
    pub fn is_scooter(&self) -> bool {
        self.name == Self::SCOOTER.name
    }

    pub fn is_truck(&self) -> bool {
        self.name == Self::TRUCK.name
    }

    /// El mismo vehículo con las medidas de su modelo: ancho, alto (desde el suelo) y largo (m).
    pub fn fitted(self, size: Vec3) -> Self {
        if self.is_truck() {
            // Como el autobús: la caja empieza por encima de los bajos y el peso va abajo.
            let floor = 0.42;
            let tall = (size.y - floor).max(1.0);
            let rest_y_m = floor + tall / 2.0;
            let (side, axle) = (size.x / 2.0 - 0.2, size.z * 0.3);
            let y = self.wheel_radius_m + SUSPENSION_REST_M - 0.1 - rest_y_m;
            return Self {
                size_m: Vec3::new(size.x, tall, size.z),
                mass_kg: 1000.0 * size.z,
                anchors: self.anchors.map(|a| Vec3::new(side * a.x.signum(), y, axle * a.z.signum())),
                mass_y_m: 0.9 - rest_y_m,
                rest_y_m,
                ..self
            };
        }
        if self.is_scooter() {
            let (width, length) = (size.x.clamp(0.45, 1.6), size.z.clamp(0.7, 3.6));
            let (side, axle) = ((width / 2.0 - 0.05).min(0.5), (length * 0.36).clamp(0.3, 0.8));
            return Self {
                size_m: Vec3::new(width, self.size_m.y, length),
                anchors: self.anchors.map(|a| Vec3::new(side * a.x.signum(), a.y, axle * a.z.signum())),
                ..self
            };
        }
        self.sized(size.x, size.z)
    }

    /// El mismo coche con otro ancho y otro largo (m): la caja y las ruedas van con ellos.
    pub fn sized(self, width: f32, length: f32) -> Self {
        let axle = length * WHEEL_ANCHORS[2].z / CHASSIS_SIZE_M.z;
        let side = (width / 2.0 - 0.1).min(WHEEL_ANCHORS[1].x);
        Self {
            size_m: Vec3::new(width, self.size_m.y, length),
            anchors: self.anchors.map(|a| Vec3::new(side * a.x.signum(), a.y, axle * a.z.signum())),
            ..self
        }
    }

    /// Altura del origen en reposo que sale de la suspensión y las ruedas: hay que ponerla al día al cambiarlas.
    pub fn settled(self) -> Self {
        Self { rest_y_m: self.travel_m - self.sag_m + self.wheel_radius_m - self.anchors[0].y, ..self }
    }

    /// Cuerpo físico completo de un vehículo con estas medidas.
    pub fn body(self) -> impl Bundle {
        (
            Vehicle::default(),
            VehicleIntent::default(),
            self,
            RigidBody::Dynamic,
            Collider::cuboid(self.size_m.x, self.size_m.y, self.size_m.z),
            Mass(self.mass_kg),
            CenterOfMass(Vec3::Y * self.mass_y_m),
            // Amortiguación angular de fondo; el derrape y los choques ponen la suya.
            AngularDamping(0.4),
            CollisionEventsEnabled,
            SleepingDisabled,
        )
    }
}

impl Default for VehicleSpec {
    fn default() -> Self {
        Self::CAR
    }
}

#[derive(Component, Debug)]
#[require(VehicleSpec)]
pub struct Vehicle {
    /// Ruedas con contacto en el último paso (para diagnóstico y tests).
    pub grounded: [bool; 4],
    /// Ángulo de dirección actual (rad), suavizado hacia el mando.
    pub steer_angle: f32,
    /// Velocidad longitudinal (m/s, con signo) del último paso.
    pub speed_ms: f32,
    /// Velocidad lateral (m/s) del último paso: derrape si es alta.
    pub slip_ms: f32,
    /// Potencia disponible [0, 1]: baja con el daño del motor.
    pub power: f32,
    /// Nivel de derrape [0, 1] y si alguna rueda trasera patina (humo, sonido).
    pub drift: f32,
    pub skidding: bool,
    /// Marcha (−1 = atrás) y vueltas del motor [0, 1].
    pub gear: i8,
    pub rpm: f32,
    /// Carga de nitro [0, 1] y si está encendido.
    pub nitro: f32,
    pub nitro_on: bool,
    /// Preparando la salida perfecta y su calidad [0, 1] mientras dura.
    pub revving: bool,
    pub launch: f32,
    /// Derrape de exhibición [0, 1]: recarga la cámara lenta.
    pub show: f32,
    /// Lo que hace cada rueda: delantera izquierda y derecha, trasera izquierda y derecha.
    pub wheels: [WheelState; 4],
    state: DriveState,
}

/// Una rueda en el último paso, para dibujarla y medirla.
#[derive(Debug, Default, Clone, Copy)]
pub struct WheelState {
    /// Dónde toca el suelo.
    pub contact: Vec3,
    /// Largo de la suspensión (m): suelta, `travel_m`; en reposo, `travel_m − sag_m`.
    pub length_m: f32,
    /// Peso que aguanta (N) y fuerza con la que empuja, frena o gira (N).
    pub load_n: f32,
    pub force: Vec3,
    /// Parte del agarre que está gastando: más de 1, patina.
    pub used: f32,
}

/// Memoria de las ayudas entre pasos.
#[derive(Debug, Default, Clone, Copy)]
struct DriveState {
    drift: Drift,
    steering: Steering,
    gearbox: Gearbox,
    nitro: Nitro,
    launch: Launch,
    prev: Option<(Vec3, f32)>,
    crash_s: f32,
    wall_s: f32,
    air_s: f32,
}

impl Default for Vehicle {
    fn default() -> Self {
        Self {
            grounded: [false; 4],
            steer_angle: 0.0,
            speed_ms: 0.0,
            slip_ms: 0.0,
            power: 1.0,
            drift: 0.0,
            skidding: false,
            gear: 1,
            rpm: 0.0,
            nitro: 1.0,
            nitro_on: false,
            revving: false,
            launch: 0.0,
            show: 0.0,
            wheels: default(),
            state: DriveState::default(),
        }
    }
}

/// Agarre del suelo: 1 en seco, menos mojado.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct RoadGrip(pub f32);

impl Default for RoadGrip {
    fn default() -> Self {
        Self(1.0)
    }
}

pub struct VehiclePlugin;

impl Plugin for VehiclePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HandlingStyle>().init_resource::<RoadGrip>().add_systems(FixedUpdate, vehicle_forces);
    }
}

pub fn spawn_vehicle(commands: &mut Commands, transform: Transform) -> Entity {
    commands.spawn((Name::new("vehicle"), VehicleSpec::CAR.body(), transform, Visibility::default())).id()
}

/// ¿Toca de lado algo que no se mueve (un muro, no el suelo)?
fn against_wall(e: Entity, contacts: &Collisions, bodies: &Query<&RigidBody>) -> bool {
    contacts.collisions_with(e).any(|pair| {
        let other = if pair.collider1 == e { pair.body2 } else { pair.body1 };
        other.and_then(|o| bodies.get(o).ok()).is_some_and(|b| *b == RigidBody::Static) && pair.manifolds.iter().any(|m| m.normal.y.abs() < 0.5)
    })
}

/// ¿Toca de lado a otro cuerpo que se mueve (un coche)?
fn against_car(e: Entity, contacts: &Collisions, bodies: &Query<&RigidBody>) -> bool {
    contacts.collisions_with(e).any(|pair| {
        let other = if pair.collider1 == e { pair.body2 } else { pair.body1 };
        other.and_then(|o| bodies.get(o).ok()).is_some_and(|b| *b != RigidBody::Static)
    })
}

fn vehicle_forces(
    time: Res<Time>,
    spatial: SpatialQuery,
    contacts: Collisions,
    bodies: Query<&RigidBody>,
    style: Res<HandlingStyle>,
    road: Res<RoadGrip>,
    mut q: Query<(Entity, &mut Vehicle, &VehicleIntent, &GlobalTransform, &VehicleSpec, &ComputedMass, Forces)>,
) {
    let dt = time.delta_secs().max(1e-4);
    let classic = *style == HandlingStyle::Classic;
    for (e, mut vehicle, intent, gt, spec, computed, mut forces) in &mut q {
        // Recién convertido en físico, Avian aún no ha aplicado su masa: guarda la del volumen del
        // colisionador (12 kg) y la suspensión, pensada para 1.200 kg, lo lanzaría por los aires.
        if (computed.value() - spec.mass_kg).abs() > 0.01 * spec.mass_kg {
            continue;
        }
        let mass = spec.mass_kg;
        let (_, rot, pos) = gt.to_scale_rotation_translation();
        let (up, fwd, right) = (rot * Vec3::Y, rot * Vec3::NEG_Z, rot * Vec3::X);
        let filter = SpatialQueryFilter::from_excluded_entities([e]);
        let vel = forces.linear_velocity();
        let mut st = vehicle.state;
        // Aparcado o sin conductor lleva el freno puesto: sin ayudas, que una
        // explosión lo lance como a cualquier otro objeto.
        let driven = !intent.brake;

        // Choques: tras un golpe seco la dirección queda floja un momento y,
        // contra un muro, el coche se resiste a darse la vuelta.
        let mut yaw = forces.angular_velocity().dot(up);
        st.crash_s = (st.crash_s - dt).max(0.0);
        st.wall_s = (st.wall_s - dt).max(0.0);
        if let Some((prev_vel, prev_yaw)) = st.prev.filter(|_| driven) {
            let jolt = (vel - prev_vel).with_y(0.0);
            if jolt.length() > CRASH_MS {
                st.crash_s = CRASH_STEER_S;
                if against_wall(e, &contacts, &bodies) {
                    st.wall_s = WALL_S;
                }
            }
            if st.wall_s > 0.0 {
                // De morro cuesta girarlo hasta nueve veces más; de lado, la mitad.
                let nose = (-jolt.normalize_or_zero().dot(fwd) * 0.5 + 0.5).clamp(0.0, 1.0);
                let kept = prev_yaw + (yaw - prev_yaw) / (1.0 + 8.0 * nose);
                *forces.angular_velocity_mut() += up * (kept - yaw);
                yaw = kept;
            }
        }
        // Clásica: contra otro coche el golpe empuja, no levanta el morro ni sube
        // un coche encima del otro (doc: el peso se pone a la altura del golpe).
        if classic && up.y > 0.3 && against_car(e, &contacts, &bodies) {
            // Quien conduce sigue hacia donde iba: el golpe apenas lo gira (propio).
            if let Some((_, prev_yaw)) = st.prev.filter(|_| driven) {
                let kept = prev_yaw + (yaw - prev_yaw) * CAR_SPIN;
                *forces.angular_velocity_mut() += up * (kept - yaw);
                yaw = kept;
            }
            let w = forces.angular_velocity();
            let mut tilt = w - up * w.dot(up);
            let upright = up.cross(Vec3::Y);
            if tilt.dot(upright) <= 0.0 {
                tilt = Vec3::ZERO;
            }
            *forces.angular_velocity_mut() = up * w.dot(up) + tilt;
            forces.apply_angular_acceleration(upright * CAR_UPRIGHT);
            let lv = forces.linear_velocity_mut();
            lv.y = lv.y.min(0.0);
        }
        st.prev = Some((vel, yaw));

        let speed = vel.dot(fwd);
        let side = vel.dot(right);
        let flat = Vec2::new(speed, side).length();
        let raw = intent.throttle.clamp(-1.0, 1.0);
        // En sentido contrario a la marcha frena (S frena antes de dar marcha atrás).
        let braking = raw * speed < -0.5;
        let motion = Motion {
            speed: flat,
            slip: if speed > 2.0 || flat > 5.0 { side.atan2(speed.abs()) } else { 0.0 },
            yaw_rate: yaw,
            throttle: raw,
            steer: intent.steer.clamp(-1.0, 1.0),
            handbrake: intent.handbrake,
            braking,
            slow: intent.slow,
            classic,
        };
        st.drift.update(&motion, dt);
        st.steering.update(&motion, st.drift.level, braking || intent.brake, st.crash_s / CRASH_STEER_S, dt);
        let steer = st.steering.angle;

        // Motor.
        let settled = vehicle.grounded == [true; 4] && !vehicle.skidding;
        // Cruzado, el motor va a la velocidad del coche y no a la del morro.
        let along = if st.drift.level > 0.3 && speed > 0.0 { flat } else { speed };
        st.launch.update(&motion, st.gearbox.rpm, st.gearbox.shifting(), dt);
        st.nitro.update(intent.nitro, &motion, st.gearbox.gear, st.drift.level, spec.nitro.1, intent.slow, dt);
        let pull = if st.launch.revving {
            st.gearbox.rev(raw, dt);
            0.0
        } else {
            st.gearbox.update(along, raw, spec.max_speed_ms, spec.drive_ms2, settled, st.launch.quality > 0.0, dt)
        };
        // La salida perfecta da también el agarre para empujar, no para girar:
        // con ese agarre en curva el coche volcaría.
        // En la clásica el nitro entra por aquí: más motor y ruedas que lo aguantan.
        let nitro = if classic && st.nitro.on { spec.nitro.0 } else { 1.0 };
        let traction = (1.0 + 0.25 * st.launch.quality) * nitro;
        // Con ayudas empuja desde el chasis y no por las ruedas: así se nota igual
        // girando y en marchas largas. Al acercarse a la punta se apaga.
        let boost = if st.nitro.on && !classic {
            let left = ((spec.max_speed_ms * NITRO_OVER - flat) / (spec.max_speed_ms * 0.2)).clamp(0.0, 1.0);
            (pull * (spec.nitro.0 - 1.0)).max(NITRO_MIN_MS2 * spec.nitro.0) * left
        } else {
            0.0
        };
        let over = raw < 0.0 && speed < -MAX_REVERSE_MS;
        // Atascado contra un muro: gas y volante lo despegan sin maniobrar. Mientras
        // gira apenas empuja, y las ruedas no se resisten.
        let stuck = driven
            && flat < 2.5
            && raw.abs() > 0.1
            && motion.steer.abs() > 0.1
            && Dir3::new(if raw > 0.0 { fwd } else { -fwd })
                .is_ok_and(|dir| spatial.cast_ray(pos, dir, spec.size_m.z / 2.0 + 0.7, true, &filter).is_some());
        let drive = if braking || over { 0.0 } else { raw * pull * nitro * vehicle.power.clamp(0.0, 1.0) } * if stuck { 0.15 } else { 1.0 };
        let coasting = raw == 0.0;

        // Suspensión: primero las cuatro ruedas, luego la barra de cada eje.
        let Ok(down) = Dir3::new(-up) else { continue };
        let reach = spec.travel_m + spec.wheel_radius_m;
        let mut contact = [Vec3::ZERO; 4];
        let mut compression = [0.0f32; 4];
        for (i, anchor) in spec.anchors.iter().enumerate() {
            let origin = pos + rot * *anchor;
            let hit = spatial.cast_ray(origin, down, reach, true, &filter);
            vehicle.grounded[i] = hit.is_some();
            if let Some(hit) = hit {
                contact[i] = origin + down.as_vec3() * hit.distance;
                compression[i] = reach - hit.distance;
            }
            vehicle.wheels[i] = WheelState { contact: contact[i], length_m: spec.travel_m - compression[i], ..default() };
        }
        let on_ground = vehicle.grounded.iter().filter(|g| **g).count();

        // En marcha la rueda bloqueada resbala más: el freno de mano cruza el
        // coche sin clavarlo; casi parado, sujeta.
        let locked = LOCKED_GRIP * (1.0 - 0.5 * handling::smoothstep(6.0, 12.0, flat));
        // Cámara lenta: pegado al suelo y con más agarre delante cuanto más se gira.
        // En la clásica aprieta el doble (doc: 2 g y hasta un 75 % más de agarre), con
        // muelles más duros para que la suspensión no se hunda del todo.
        let (pressed, front_bite) = if classic { (2.0, 0.75) } else { (1.0, 0.4) };
        let stiff = if classic && intent.slow { 1.5 } else { 1.0 };
        // Muelle y amortiguador por kg: el muelle, el que se hunde `sag_m` con la carga de una rueda (m·g/4).
        let spring_per_kg = G / 4.0 / spec.sag_m.max(0.01);
        let damper_per_kg = 2.0 * spec.damping * (spring_per_kg / 4.0).sqrt();
        let mut wheel_yaw = 0.0;
        let mut wheels = Vec3::ZERO;
        let mut skidding = st.launch.revving && st.gearbox.rpm > 0.5;
        for i in 0..4 {
            if !vehicle.grounded[i] {
                continue;
            }
            let rear = i >= 2;
            let v = forces.velocity_at_point(contact[i]);
            let spring = spring_per_kg * mass * stiff;
            let load = (spring * compression[i] + spec.anti_roll * spring * (compression[i] - compression[i ^ 1]) - damper_per_kg * mass * v.dot(up))
                .clamp(0.0, MAX_LOAD * stiff * mass * G / 4.0);
            forces.apply_force_at_point(up * load, contact[i]);
            vehicle.wheels[i].load_n = load;

            // Ejes de la rueda (las delanteras giran con la dirección).
            let wheel_fwd = if rear { fwd } else { Quat::from_axis_angle(up, steer) * fwd };
            let wheel_side = wheel_fwd.cross(up).normalize_or_zero();
            let (v_long, v_side) = (v.dot(wheel_fwd), v.dot(wheel_side));
            let axle = if rear { st.drift.rear_grip(&motion) } else if intent.slow { 1.0 + front_bite * motion.steer.abs() } else { 1.0 };
            let budget = spec.grip * road.0 * load * axle * if stuck { 0.3 } else { 1.0 };
            // Clásica: patinando agarra menos. Derrapando, el eje trasero ya lo lleva
            // descontado en `rear_grip`.
            let sliding = if !classic { 1.0 } else if rear { SLIDING_GRIP + (1.0 - SLIDING_GRIP) * st.drift.level } else { SLIDING_GRIP };
            // Fuerza que pararía la rueda en este paso: ningún freno pasa de ahí.
            let stop = |v: f32| v.abs() * mass / 4.0 / dt;

            if intent.handbrake && rear {
                // Rueda bloqueada: resbala contra la dirección en que se mueve.
                let slide = wheel_fwd * v_long + wheel_side * v_side;
                let f = (budget * if classic { sliding } else { locked }).min(stop(slide.length()) * 0.5);
                let f = -slide.normalize_or_zero() * f;
                forces.apply_force_at_point(f, contact[i]);
                wheel_yaw += (contact[i] - pos).cross(f).dot(up);
                wheels += f;
                (vehicle.wheels[i].force, vehicle.wheels[i].used) = (f, if slide.length() > 0.5 { 1.0 } else { 0.0 });
                skidding |= slide.length() > 3.0;
                continue;
            }

            let mut f_long = 0.0;
            let part = if rear { spec.rear_drive } else { 1.0 - spec.rear_drive };
            if part > 0.0 {
                // Fuera del derrape el gas nunca se come todo el agarre.
                let share = TRACTION_SHARE + (1.0 - TRACTION_SHARE) * st.drift.level;
                let ask = drive * part * mass / 2.0;
                let budget = budget * traction;
                skidding |= ask.abs() > budget * 1.05 && flat < 12.0 && spec.drive_ms2 > 5.0;
                f_long += ask.clamp(-budget * share, budget * share);
            }
            let mut brake = 0.0;
            if intent.brake || braking {
                // Reparto con la carga: el eje que más pesa frena más.
                // Girando frena menos: la velocidad se guarda para la salida.
                brake += spec.brake_ms2 * load / G * (1.0 - 0.7 * motion.brake_turn());
            } else if coasting {
                // Casi parado y sin gas se queda quieto, también cuesta abajo.
                brake += if flat < 0.6 { 2.0 } else { spec.engine_brake_ms2 } * mass / 4.0;
            }
            f_long -= v_long.signum() * brake.min(stop(v_long));

            // Lateral: según el ángulo del neumático, sin pasarse de frenada.
            let angle = v_side.atan2(v_long.abs().max(1.5));
            let f_side = -(tyre_curve(angle.abs()) * budget).min(stop(v_side) * 0.5) * v_side.signum();

            let over = (f_long / traction).hypot(f_side) / budget.max(1.0);
            let kept = 1.0 - (1.0 - sliding) * handling::smoothstep(1.0, 1.15, over);
            let f = (wheel_fwd * f_long + wheel_side * f_side) * kept / over.max(1.0);
            skidding |= rear && flat > 6.0 && st.drift.level > 0.3 && v_side.abs() > 2.5;
            forces.apply_force_at_point(f, contact[i]);
            wheel_yaw += (contact[i] - pos).cross(f).dot(up);
            wheels += f;
            (vehicle.wheels[i].force, vehicle.wheels[i].used) = (f, over);
        }
        if classic && driven && !stuck {
            // Cruzado, las ruedas siguen doblando la marcha pero frenan menos.
            let along = vel.with_y(0.0).normalize_or_zero();
            forces.apply_force(along * -wheels.dot(along).min(0.0) * st.drift.glide(&motion));
            forces.apply_torque(up * wheel_yaw * (spec.turn_in - 1.0));
        }

        // Aire: frena más al levantar el pie y aprieta contra el suelo.
        let lift_off = if coasting { 2.0 } else { 1.0 } * if intent.slow { 0.25 } else { 1.0 };
        let drag = ROLLING_PER_S * flat + air_drag(spec.max_speed_ms, spec.drive_ms2) * flat * flat * lift_off;
        forces.apply_force(-vel.with_y(0.0).normalize_or_zero() * drag * mass);
        if on_ground > 0 {
            forces.apply_force(-up * spec.downforce * flat * flat * motion.slip.cos().max(0.4) * mass);
        }

        if driven && on_ground >= 2 {
            forces.apply_force(-vel.with_y(0.0).normalize_or_zero() * motion.scrub() * mass);
        }
        if boost > 0.0 && on_ground >= 2 {
            forces.apply_force(fwd * boost * mass);
        }
        if driven && on_ground >= 3 && !stuck {
            // Por el centro de masas, para que no vuelque, y con el giro a juego.
            let pull = motion.corner_pull(intent.slow);
            let left = up.cross(vel.with_y(0.0)).normalize_or_zero();
            forces.apply_force(left * (pull + motion.bite(st.nitro.on)).clamp(-SIDE_MS2, SIDE_MS2) * mass);
            if pull != 0.0 {
                let want = pull.signum() * (spec.grip * G * 0.8 + pull.abs()) / flat.max(6.0);
                if (want - yaw) * want > 0.0 {
                    forces.apply_angular_acceleration(up * (want - yaw) * CORNER_YAW * (pull.abs() / 14.0).min(1.0) * (1.0 - motion.slip.abs() / 0.8).max(0.0));
                }
            }
        }

        if intent.slow && on_ground > 0 {
            // Cámara lenta: apretado contra el suelo con una o dos veces más su peso.
            forces.apply_force(-up * pressed * G * mass);
        }

        if driven && on_ground >= 2 {
            forces.apply_angular_acceleration(up * (st.drift.hold_angle(&motion) - yaw * st.drift.yaw_damping(&motion)));
            // Caer de un salto no deja el coche botando ni balanceándose.
            if st.air_s > 0.25 {
                let w = forces.angular_velocity();
                let spin = up * w.dot(up);
                *forces.angular_velocity_mut() = spin + (w - spin) * 0.5;
            }
            if stuck {
                let want = motion.steer * raw.signum() * 1.2;
                forces.apply_angular_acceleration(up * (want - yaw) * 14.0);
            }
        }
        if on_ground > 0 {
            st.air_s = 0.0;
        } else if driven {
            // Saltos: cae antes, no da volteretas y busca caer sobre las ruedas.
            st.air_s += dt;
            let ground = spatial.cast_ray(pos, Dir3::NEG_Y, AIR_ALIGN_M, true, &filter);
            // Vuelo largo y ya cayendo: baja aún más deprisa.
            let long = if st.air_s > 1.0 && vel.y < 0.0 && ground.is_some_and(|h| h.distance > 2.0) { (st.air_s - 1.0).min(1.0) } else { 0.0 };
            forces.apply_force(Vec3::NEG_Y * (AIR_GRAVITY + long) * G * mass);
            let w = forces.angular_velocity();
            forces.apply_angular_acceleration(-(w - up * w.dot(up)) * 2.5);
            if up.y > 0.5
                && let Some(hit) = ground
            {
                forces.apply_angular_acceleration(up.cross(hit.normal) * 9.0 * (1.0 - hit.distance / AIR_ALIGN_M));
            }
        }

        vehicle.speed_ms = speed;
        vehicle.slip_ms = side;
        vehicle.steer_angle = steer;
        vehicle.drift = st.drift.level;
        vehicle.skidding = skidding && on_ground > 0;
        vehicle.gear = st.gearbox.gear;
        vehicle.rpm = st.gearbox.rpm;
        vehicle.nitro = if spec.nitro.1 > 0.0 { st.nitro.charge } else { 0.0 };
        vehicle.nitro_on = st.nitro.on;
        vehicle.revving = st.launch.revving;
        vehicle.launch = st.launch.quality;
        vehicle.show = handling::show(&motion, st.drift.level);
        vehicle.state = st;
    }
}
