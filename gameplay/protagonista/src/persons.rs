//! Qué es una persona para quien le dispara, le pega o la atropella. Por dónde va y qué hace lo lleva el juego.

use bevy::prelude::*;
use city_types::ParcelId;

pub const HALF_HEIGHT: f32 = 0.85;

/// Velocidad de paseo (m/s). Valor provisional.
pub const WALK_SPEED: f32 = 1.3;

pub const CROUCH_S: f32 = 1.4;

/// Tiempo en pánico tras la última amenaza (s); luego se calma.
pub const PANIC_S: f32 = 12.0;

/// Margen lateral al rodear un vehículo (m) sobre su semiancho.
pub const VEHICLE_CLEARANCE_M: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Witnessing {
    pub event: u64,
    pub pos: [f32; 3],
    pub report_in_s: f32,
}

/// Qué hace el agente al terminar cada ruta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Task {
    /// Pasea: destino al azar (peatones).
    Wander,
    /// Busca alrededor de `center` (policía). `first`: la próxima ruta va directa a la zona.
    Search { center: [f32; 3], radius_m: f32, first: bool },
    /// Se retira a una acera (una sola ruta); al llegar queda inactivo (`done`) para que lo retiren.
    Leave { sent: bool },
    /// Vuelve a `to` (una sola ruta; agentes que suben a su coche); al llegar queda inactivo.
    Return { to: [f32; 3], sent: bool },
}

#[derive(Component, Debug)]
pub struct Pedestrian {
    pub route: Vec<[f32; 3]>,
    pub parcels: Vec<ParcelId>,
    /// Cruces de puerta de la ruta (`DistrictRoute::doors`).
    pub doors: Vec<(usize, ParcelId, u32)>,
    /// Puerta que sujeta abierta y punto de la ruta en el que la suelta.
    pub holding: Option<(ParcelId, u32, usize)>,
    /// Espera ante una puerta que se está abriendo (s).
    pub door_wait_s: f32,
    /// Testigo de un evento: parado mirándolo hasta que avisa (`crate::witness`).
    pub witness: Option<Witnessing>,
    pub task: Task,
    /// Velocidad (m/s).
    pub speed: f32,
    /// Retirada terminada (`Task::Leave`).
    pub done: bool,
    pub next: usize,
    /// Esperando ruta del hilo de navegación.
    pub pending: bool,
    /// Aún no ha aparecido (sin posición).
    pub placed: bool,
    pub rest_s: f32,
    pub seed: u64,
}

impl Pedestrian {
    /// Tiene camino por delante.
    pub fn moving(&self) -> bool {
        !self.pending && self.next < self.route.len()
    }

    /// Agente sin colocar, a la espera de su primera ruta.
    pub fn new(seed: u64, task: Task, speed: f32) -> Self {
        Self {
            route: Vec::new(),
            parcels: Vec::new(),
            doors: Vec::new(),
            holding: None,
            door_wait_s: 0.0,
            witness: None,
            task,
            speed,
            done: false,
            next: 0,
            pending: true,
            placed: false,
            rest_s: 0.0,
            seed,
        }
    }

    /// Semilla distinta para cada petición de ruta.
    pub fn next_seed(&mut self) -> u64 {
        // SplitMix64 (Steele, Lea y Flood, 2014): semillas distintas por petición.
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Civil en pánico: se agacha si la amenaza está muy cerca y huye
/// alejándose de ella; al agotarse `t` sin nuevas amenazas se calma.
/// Vale para peatones del distrito ([`Pedestrian`] `Wander`) y para la
/// multitud de la plaza ([`RocketboxPed`]).
#[derive(Component, Debug)]
pub struct Panic {
    /// Posición de la amenaza de la que huye.
    pub threat: Vec3,
    /// Tiempo que queda en pánico (s).
    pub t: f32,
    /// Tiempo que queda agachado (s).
    pub crouch_s: f32,
    /// Velocidad a restaurar al calmarse (distrito).
    pub orig_speed: f32,
    /// Aplastado vertical actual (1 = de pie).
    pub squash: f32,
    /// Amenaza para la que ya se pidió ruta de huida (distrito).
    pub flee_sent_for: Option<Vec3>,
    pub repath_in: f32,
    /// Rumbo para rodear un muro (multitud de la plaza).
    pub steer: Option<Vec3>,
    pub steer_in: f32,
    /// No tiene por dónde huir (multitud de la plaza).
    pub cornered: bool,
}

impl Panic {
    /// Encogido en el sitio: con el primer susto o acorralado.
    pub fn crouching(&self) -> bool {
        self.t > 0.0 && (self.crouch_s > 0.0 || self.cornered)
    }

    /// Lo vuelve a poner de pie, por si estaba encogido.
    pub fn stand(&self, t: &mut Transform, feet_origin: bool) {
        t.scale.y = 1.0;
        if !feet_origin {
            t.translation.y += HALF_HEIGHT * (1.0 - self.squash);
        }
    }

    pub fn new(threat: Vec3, crouch: bool, orig_speed: f32) -> Self {
        Self {
            threat,
            t: PANIC_S,
            crouch_s: if crouch { CROUCH_S } else { 0.0 },
            orig_speed: if orig_speed > 2.0 { WALK_SPEED } else { orig_speed },
            squash: 1.0,
            flee_sent_for: None,
            repath_in: 0.0,
            steer: None,
            steer_in: 0.0,
            cornered: false,
        }
    }
}

/// Al primer estallido sale volando a esta velocidad (m/s) y dando vueltas, le llegue como le llegue la onda. Solo al
/// rodar (`OC_AURA=voladores`).
#[derive(Component, Debug)]
pub struct Launched {
    pub vel: Vec3,
    /// Volteretas (rad/s).
    pub spin: Vec3,
}

/// A quien no se le pega ni se le empuja: los del combate de aura.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Untouchable;

/// No le pasa nada. Solo al rodar (`OC_AURA=impasible`): los del combate de aura y su corro.
#[derive(Component, Debug)]
pub struct Stunt;

#[derive(Component, Debug, Default)]
pub struct Police {
    /// Ha llegado a la zona (ha bajado del coche o terminado su primera ruta) o ha visto al jugador.
    pub arrived: bool,
    /// Ve al jugador (última comprobación).
    pub sees_player: bool,
    /// Coche al que pertenece.
    pub car: Option<Entity>,
    /// Última posición asignada alrededor del sospechoso (pies), para no
    /// repedir ruta de navegación cada fotograma.
    pub slot: Option<[f32; 3]>,
    /// Espera antes de repedir ruta a su posición (s).
    pub repath_in: f32,
}

/// Cuerpo de un agente muerto. Ya no es [`Police`]: ni ve, ni detiene, ni cuenta.
#[derive(Component, Debug)]
pub struct DeadOfficer;

/// Peatón de la gente de paseo: recorre una ruta en bucle.
#[derive(Component)]
pub struct RocketboxPed {
    /// Desplazamiento de huida (susto/atropello) respecto a su ruta.
    pub flee: Vec3,
    /// Por dónde ha huido, para volver por el mismo sitio sin cruzar muros.
    pub trail: Vec<Vec3>,
    pub route: usize,
    pub seg: usize,
    pub dist: f32,
    pub speed: f32,
    pub bench: bool,
    pub pause_timer: f32,
    pub pause_yaw: f32,
    pub pauses: bool,
}

impl RocketboxPed {
    /// Quien se queda en el punto `seg` de la ruta mirando hacia `yaw`. Si algo lo asusta huye
    /// como todos, y al calmarse vuelve a su sitio.
    pub fn watching(route: usize, seg: usize, yaw: f32) -> Self {
        Self { flee: Vec3::ZERO, trail: Vec::new(), route, seg, dist: 0.0, speed: 1.2, bench: false, pause_timer: f32::INFINITY, pause_yaw: yaw, pauses: false }
    }

    /// Alguien sin ruta que recorrer.
    /// Para las pruebas.
    pub fn standing() -> Self {
        Self { flee: Vec3::ZERO, trail: Vec::new(), route: 0, seg: 0, dist: 0.0, speed: 1.3, bench: false, pause_timer: 0.0, pause_yaw: 0.0, pauses: false }
    }

    /// Apunta por dónde pasa al huir, cada 3 m.
    pub fn leave_trail(&mut self) {
        if self.trail.last().copied().unwrap_or(Vec3::ZERO).distance(self.flee) > 3.0 {
            self.trail.push(self.flee);
        }
    }
}
