//! Qué es un coche para quien lo roba, lo revienta o choca con él. Por dónde circula lo lleva el juego.

use avian3d::prelude::Mass;
use bevy::prelude::*;
use city_physics::vehicle::VehicleSpec;
use city_sim::traffic::TrafficSim;
use crate::figures::civilian_identity;

/// Fase de un coche de policía.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarState {
    /// En camino con la dotación a bordo (o persiguiendo al coche del jugador).
    Responding,
    /// Aparcado; la dotación busca a pie.
    Deployed,
    /// Esperando a que la dotación vuelva; después se va (`leave`) o vuelve a ponerse en camino.
    Recalling { leave: bool },
    /// Se va, sin sirena; desaparece fuera de la vista del jugador.
    Leaving,
}

#[derive(Component, Debug)]
pub struct PoliceCar {
    /// Vehículo de la simulación de tráfico.
    pub vehicle: u32,
    /// Simulación en la que circula: 0 distrito, 1 plaza.
    pub sim: usize,
    pub state: CarState,
    /// Agentes vivos de la dotación, a bordo o fuera. Sin nadie, el coche se queda donde está.
    pub crew: u32,
    /// Agentes que han bajado y aún no han vuelto.
    pub crew_out: Vec<Entity>,
    /// Ya no circula en el tráfico: es un coche físico (`crate::pursuit`).
    pub physical: bool,
    /// Destino fijado (x, z).
    pub target: Option<[f32; 2]>,
    /// Segundos esperando a que vuelva la dotación o, sin nadie vivo, desde la última baja.
    pub recall_s: f32,
}

impl PoliceCar {
    /// Recién salida hacia `target` (x, z) con la dotación completa.
    pub fn sent(vehicle: u32, sim: usize, target: [f32; 2]) -> Self {
        Self { vehicle, sim, state: CarState::Responding, crew: AGENTS_PER_CAR, crew_out: Vec::new(), physical: false, target: Some(target), recall_s: 0.0 }
    }
    /// Fuera de servicio: sin dotación, el coche se queda donde está y al rato sale el relevo.
    pub fn put_out(&mut self) {
        self.crew = 0;
        self.recall_s = 0.0;
    }
}

/// Una simulación por red de calles ([`crate::ground::net`]).
#[derive(Resource)]
pub struct Traffic(pub Vec<TrafficSim>);

/// Vehículo de una simulación que representa la entidad.
#[derive(Component)]
pub struct AiCar {
    pub sim: usize,
    pub id: usize,
    /// Cota del origen de la entidad (centro del colisionador).
    pub y: f32,
    /// Se puede robar con F (MVP GTA): coches y taxi sí; bus y patrullas no.
    pub stealable: bool,
}

/// Lejos y a la espalda de la cámara (o muy lejos): se puede quitar o mover
/// algo sin que se note.
pub fn unseen(cam: &Transform, p: Vec3) -> bool {
    let to = p - cam.translation;
    let d = to.length();
    d > 130.0 || (d > 18.0 && cam.forward().dot(to / d.max(0.1)) < 0.3)
}

/// Coche del tren, con su desplazamiento por la vía respecto al centro del convoy.
#[derive(Component)]
pub struct TrainCar {
    pub offset: f32,
    /// Vencido hacia un lado al quemarse (0 a 1).
    pub lean: f32,
}

/// Pieza de un control: patrulla cruzada o banda de pinchos.
#[derive(Component)]
pub struct Barricade;

/// Le han quitado el coche a su conductor.
#[derive(Message, Debug, Clone, Copy)]
pub struct Carjacked {
    pub car: Entity,
}

/// Modelo de quien va sentado en `car`.
#[derive(Component, Debug)]
pub struct AtWheel {
    pub car: Entity,
}

/// Lleva a alguien al volante; la semilla dice quién es.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Manned(pub u64);

impl Manned {
    pub fn identity(self) -> usize {
        civilian_identity(self.0 as usize)
    }
}

/// Coche del tráfico sacado de su ruta por un choque.
#[derive(Component, Debug)]
pub struct Knocked {
    pub sim: usize,
    /// Cota y medidas que tenía en la simulación.
    pub y: f32,
    pub size: Vec3,
    pub patrol: bool,
    pub still_s: f32,
    /// Dirección y velocidad del que viene, hasta que lo toca.
    pub coming: Option<Vec3>,
    /// Lo que queda de [`HEAVY_S`].
    pub heavy_s: f32,
}

impl Knocked {
    /// Para las pruebas.
    pub fn by(coming: Vec3) -> Self {
        Self { sim: 0, y: 0.75, size: Vec3::ONE, patrol: false, still_s: 0.0, coming: Some(coming), heavy_s: 0.0 }
    }

    /// Velocidad del que lo embiste, si aún no lo ha tocado.
    pub fn blow(&self) -> Vec3 {
        self.coming.unwrap_or(Vec3::ZERO)
    }
}

/// Devuelve al coche golpeado su peso y agarre: al subirse vuelve a ser normal.
pub fn restore(commands: &mut Commands, e: Entity, spec: VehicleSpec) {
    commands.entity(e).remove::<Knocked>().insert((spec, Mass(spec.mass_kg)));
}

/// Coche de la policía en persecución: físico y con conductor propio.
#[derive(Component, Debug, Default)]
pub struct Pursuer {
    pub order: usize,
    pub level: u8,
    pub route: Vec<[f32; 2]>,
    pub route_in_s: f32,
    pub stuck_s: f32,
    /// Marcha atrás para despegarse (s) y hacia dónde gira.
    pub back_s: f32,
    pub back_steer: f32,
    /// Sin control tras un toque (s), con signo del giro.
    pub spun_s: f32,
    pub spin: f32,
    pub ram_in_s: f32,
    pub lost_s: f32,
    pub flipped_s: f32,
    /// Lo que queda para que perderla cuente como tuyo (s).
    pub your_hit_s: f32,
    pub out: bool,
    /// Segundos que lleva sin salir de un sitio, aunque maniobre, y cuál es ([`Self::held`]).
    pub held_s: f32,
    pub held_at: Vec3,
}

/// Una patrulla que no sale de este radio (m) está atascada: adelante y atrás no es avanzar.
const HELD_M: f32 = 4.0;

impl Pursuer {
    /// Cuenta el tiempo que lleva sin avanzar, estando ahora en `at`.
    pub fn held(&mut self, at: Vec3, dt: f32) {
        if at.distance(self.held_at) > HELD_M {
            (self.held_at, self.held_s) = (at, 0.0);
        } else {
            self.held_s += dt;
        }
    }
}

/// Agentes por coche (decisión 2.37; nivel N: N coches, 2N agentes, como en la decisión 2.35).
pub const AGENTS_PER_CAR: u32 = 2;
